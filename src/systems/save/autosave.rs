//! One writer per automatic slot. New checkpoints replace the waiting snapshot,
//! never a running write. Continue can use the newest snapshot during a retry.
use super::io;
use crate::{
    components::{BOSS_ARENA, SkyEncounterState, SkyLevelRuntime, SkyLevelWorld},
    resources::{CompleteGameState, GameStats, SaveFileData, SaveFileMetadata, SaveManager},
    states::CharacterSelection,
    systems::error_handling::SaveSystemError,
};
use bevy::{
    prelude::*,
    tasks::{IoTaskPool, Task, block_on, futures::check_ready},
};
use std::{path::Path, time::Duration};

type WriteResult = Result<SaveFileData, SaveSystemError>;

struct InFlight {
    snapshot: CompleteGameState,
    task: Task<WriteResult>,
}

#[derive(Default, Resource)]
pub struct Autosaves {
    active: Option<InFlight>,
    pending: Option<CompleteGameState>,
    retry_at: Duration,
    failures: u32,
    saved_until: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SaveStatus {
    Idle,
    Saving,
    Saved,
    Retrying,
}

impl Autosaves {
    fn latest(&self) -> Option<&CompleteGameState> {
        self.pending
            .as_ref()
            .or_else(|| self.active.as_ref().map(|job| &job.snapshot))
    }

    pub(crate) fn status(&self, now: Duration) -> SaveStatus {
        if self.failures > 0 {
            SaveStatus::Retrying
        } else if self.latest().is_some() {
            SaveStatus::Saving
        } else if now < self.saved_until {
            SaveStatus::Saved
        } else {
            SaveStatus::Idle
        }
    }

    fn dispatch(&mut self, path: String) {
        let Some(snapshot) = self.pending.take() else {
            return;
        };
        let state = snapshot.clone();
        let task = IoTaskPool::get().spawn(async move {
            let metadata = SaveFileMetadata {
                name: "autosave".into(),
                score: state.score,
                distance: state.distance_traveled,
                play_time: state.play_time,
                save_timestamp: state.save_timestamp,
                file_path: path.clone(),
                selected_character: state.selected_character.clone(),
            };
            let data = SaveFileData::new(metadata, state);
            io::replace_auto(Path::new(&path), &data)?;
            Ok(data)
        });
        self.active = Some(InFlight { snapshot, task });
    }

    fn finish(&mut self, result: WriteResult, saves: &mut SaveManager, now: Duration) {
        let job = self.active.take().expect("only an active write can finish");
        match result {
            Ok(data) => {
                saves.current_save = Some(data);
                self.failures = 0;
                self.retry_at = Duration::ZERO;
                self.saved_until = now + Duration::from_secs(2);
            }
            Err(error) => {
                self.pending.get_or_insert(job.snapshot);
                self.failures = (self.failures + 1).min(5);
                let delay = (1_u64 << self.failures).min(30);
                self.retry_at = now + Duration::from_secs(delay);
                warn!("Automatic save failed, retrying in {delay}s: {error}");
            }
        }
    }
}

/// Used by both the menu caption and its action, including on the frame
/// a write finishes. Disk state advances only after an atomic replace.
pub(crate) fn resume_snapshot<'a>(
    saves: &'a SaveManager,
    queue: Option<&'a Autosaves>,
) -> Option<&'a CompleteGameState> {
    queue
        .and_then(Autosaves::latest)
        .or_else(|| saves.current_save.as_ref().map(|s| &s.game_state))
}

/// Compare against the newest request, even if the disk hasn't caught up.
pub fn autosave_due(
    mut clock: Local<(Option<Entity>, f32)>,
    worlds: Query<Entity, With<SkyLevelWorld>>,
    time: Res<Time>,
    level: Res<SkyLevelRuntime>,
    encounters: Res<SkyEncounterState>,
    saves: Res<SaveManager>,
    queue: Res<Autosaves>,
) -> bool {
    if !level.can_save() || !level.active {
        return false;
    }
    let world = worlds.single().ok();
    if clock.0 != world {
        *clock = (world, 0.);
    }
    clock.1 += time.delta_secs();
    let previous = resume_snapshot(&saves, Some(&queue)).and_then(|s| s.campaign.as_ref());
    let progress = level.progress(&encounters);
    // A new voyage earns its first save on a real pickup, not when
    // selecting a later chapter pre-fills the earlier chapters' abilities.
    let discovered = !level.voyage.found.is_empty()
        || level
            .voyage
            .learned
            .as_ref()
            .is_some_and(|book| book.iter().any(|s| s.site().0 == level.stage));
    let archive_changed = resume_snapshot(&saves, Some(&queue))
        .and_then(|s| s.voyage.as_ref())
        .map_or(discovered, |v| {
            if v.id == level.voyage.id {
                v != &level.voyage
            } else {
                discovered
            }
        });
    let changed = previous.is_none_or(|p| *p != progress);
    let advanced = previous.is_some_and(|p| {
        p.stage.next() == Some(level.stage) && p.completed_arenas.contains(&BOSS_ARENA)
    });
    if clock.1 >= 30.
        || archive_changed
        || (previous.is_none() && level.lantern_lit_at.is_some())
        || (changed
            && (advanced || level.checkpoint_id > 0 || !encounters.completed_arenas.is_empty()))
    {
        clock.1 = 0.;
        return true;
    }
    false
}

pub fn save_game(
    stats: Res<GameStats>,
    character: Res<CharacterSelection>,
    mut queue: ResMut<Autosaves>,
    level: Option<Res<SkyLevelRuntime>>,
    encounters: Option<Res<SkyEncounterState>>,
) {
    if level.as_ref().is_some_and(|l| !l.can_save()) {
        return;
    }
    queue.pending = Some(CompleteGameState {
        selected_character: character.selected_character.clone(),
        voyage: level.as_ref().map(|l| l.voyage.clone()),
        campaign: level
            .zip(encounters)
            .map(|(level, arenas)| level.progress(&arenas)),
        distance_traveled: stats.distance_traveled,
        jump_count: stats.jump_count,
        play_time: stats.play_time,
        score: (stats.distance_traveled * 10.) as u32 + stats.jump_count * 50,
        save_timestamp: chrono::Utc::now(),
        ..default()
    });
}

pub(crate) fn poll_autosaves(
    mut queue: ResMut<Autosaves>,
    mut saves: ResMut<SaveManager>,
    time: Res<Time<Real>>,
) {
    let now = time.elapsed();
    if queue.active.is_some() {
        let Some(result) = queue
            .active
            .as_mut()
            .and_then(|job| check_ready(&mut job.task))
        else {
            return;
        };
        queue.finish(result, &mut saves, now);
    }
    if queue.pending.is_some() && now >= queue.retry_at {
        queue.dispatch(saves.save_file_path.clone());
    }
}

/// Only normal process exit waits. A failed drive gets at most one final
/// attempt, and an older write must finish before the last snapshot starts.
pub(crate) fn flush_on_exit(
    mut exits: MessageReader<AppExit>,
    mut queue: ResMut<Autosaves>,
    mut saves: ResMut<SaveManager>,
    time: Res<Time<Real>>,
) {
    if exits.read().next().is_none() {
        return;
    }
    if let Some(job) = queue.active.as_mut() {
        let result = block_on(&mut job.task);
        queue.finish(result, &mut saves, time.elapsed());
    }
    if queue.pending.is_some() {
        queue.dispatch(saves.save_file_path.clone());
        if let Some(job) = queue.active.as_mut() {
            let result = block_on(&mut job.task);
            queue.finish(result, &mut saves, time.elapsed());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        PauseManager,
        states::GameState,
        systems::{menu, ui},
    };
    use bevy::ecs::system::RunSystemOnce;
    use std::{fs, path::PathBuf, time::Instant};

    fn fixture() -> (App, PathBuf) {
        let file =
            std::env::temp_dir().join(format!("emiyashiro-auto-{}.json", uuid::Uuid::new_v4()));
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<GameStats>()
            .init_resource::<CharacterSelection>()
            .init_resource::<Autosaves>()
            .init_resource::<SkyEncounterState>()
            .insert_resource(SaveManager {
                save_file_path: file.to_string_lossy().into_owned(),
                ..default()
            })
            .insert_resource(SkyLevelRuntime {
                level_ready: true,
                player_initialized: true,
                checkpoint_id: 1,
                ..default()
            });
        (app, file)
    }

    fn finish_write(world: &mut World) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while world.resource::<Autosaves>().active.is_some() {
            assert!(Instant::now() < deadline, "autosave worker timed out");
            world.run_system_cached(poll_autosaves).unwrap();
            std::thread::yield_now();
        }
    }

    fn checkpoint(file: &Path) -> i32 {
        io::read_save_file(file)
            .unwrap()
            .game_state
            .campaign
            .unwrap()
            .checkpoint_id
    }

    #[test]
    fn failed_write_keeps_continue_in_memory_and_retries_the_newest_checkpoint() {
        let (mut app, file) = fixture();
        let world = app.world_mut();
        world.run_system_once(save_game).unwrap();
        world.run_system_once(poll_autosaves).unwrap();
        finish_write(world);
        assert_eq!(checkpoint(&file), 1);

        // A regular file cannot be a directory, even when tests run as root.
        world.resource_mut::<SaveManager>().save_file_path =
            file.join("blocked").to_string_lossy().into_owned();
        world.resource_mut::<SkyLevelRuntime>().checkpoint_id = 2;
        world.run_system_once(save_game).unwrap();
        world.run_system_once(poll_autosaves).unwrap();
        finish_write(world);
        assert_eq!(
            world.resource::<Autosaves>().status(Duration::ZERO),
            SaveStatus::Retrying
        );
        assert_eq!(checkpoint(&file), 1);
        assert!(!world.run_system_once(autosave_due).unwrap());

        world.resource_mut::<SaveManager>().save_file_path = file.to_string_lossy().into_owned();
        world.resource_mut::<SkyLevelRuntime>().checkpoint_id = 3;
        assert!(world.run_system_once(autosave_due).unwrap());
        world.run_system_once(save_game).unwrap();
        world
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs(1));
        world.run_system_once(poll_autosaves).unwrap();
        assert!(world.resource::<Autosaves>().active.is_none());

        world.init_resource::<ui::LoadedGameState>();
        world.init_resource::<PauseManager>();
        world.init_resource::<NextState<GameState>>();
        world.run_system_once(menu::setup_menu).unwrap();
        world.run_system_once(ui::update_autosave_notice).unwrap();
        let notice = world
            .query_filtered::<Entity, With<ui::AutosaveNotice>>()
            .single(world)
            .unwrap();
        assert!(world.get::<Text>(notice).unwrap().contains("Save failed"));
        let button = world
            .query_filtered::<Entity, With<menu::ContinueRun>>()
            .single(world)
            .unwrap();
        world.entity_mut(button).insert(Interaction::Pressed);
        world.run_system_once(menu::continue_run).unwrap();
        let restored = world
            .resource::<ui::LoadedGameState>()
            .state
            .as_ref()
            .unwrap();
        assert_eq!(restored.campaign.as_ref().unwrap().checkpoint_id, 3);

        world
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs(1));
        world.run_system_once(poll_autosaves).unwrap();
        finish_write(world);
        world.run_system_once(ui::update_autosave_notice).unwrap();
        assert_eq!(
            world.get::<Text>(notice).unwrap().as_str(),
            "Campaign saved"
        );
        assert_eq!(checkpoint(&file), 3);
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn exit_serializes_the_last_checkpoint_after_an_in_flight_save() {
        let (mut app, file) = fixture();
        let world = app.world_mut();
        world.run_system_once(save_game).unwrap();
        world.run_system_once(poll_autosaves).unwrap();
        assert!(world.resource::<SaveManager>().current_save.is_none());
        assert_eq!(
            world.resource::<Autosaves>().status(Duration::ZERO),
            SaveStatus::Saving
        );
        for id in 2..=7 {
            world.resource_mut::<SkyLevelRuntime>().checkpoint_id = id;
            world.run_system_once(save_game).unwrap();
        }
        world.resource_mut::<SkyLevelRuntime>().boss_practice =
            Some(crate::components::PracticeStart::Full);
        world.resource_mut::<SkyLevelRuntime>().checkpoint_id = 0;
        world.run_system_once(save_game).unwrap();
        world.write_message(AppExit::Success);
        world.run_system_once(flush_on_exit).unwrap();
        assert_eq!(checkpoint(&file), 7);
        assert!(world.resource::<Autosaves>().latest().is_none());
        fs::remove_file(file).unwrap();
    }
}
