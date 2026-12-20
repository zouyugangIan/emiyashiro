//! Practice records live outside the campaign and manual slots. The clock runs
//! only on simulated duel steps, including the step that defeats the core.
use super::Duel;
use crate::{
    components::*,
    states::{CharacterSelection, CharacterType},
    systems::save,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Resource, Default)]
pub struct Attempt {
    ticks: u32,
    hits: u32,
    finished: bool,
    pub(crate) summary: Option<String>,
}

fn time(ticks: u32) -> String {
    let cs = (u64::from(ticks) * 100 + 30) / 60;
    format!("{:02}:{:02}.{:02}", cs / 6000, cs / 100 % 60, cs % 100)
}

impl Attempt {
    pub(crate) fn caption(&self) -> String {
        format!(
            "{}   /   {} hit{}",
            time(self.ticks),
            self.hits,
            if self.hits == 1 { "" } else { "s" }
        )
    }
}

pub fn measure(
    level: Res<SkyLevelRuntime>,
    mut run: ResMut<Attempt>,
    core: Query<&EnemyState, With<Duel>>,
    player: Query<&DamageInvulnerability, With<Player>>,
) {
    if level.boss_practice.is_none() || run.finished {
        return;
    }
    let Ok(boss) = core.single() else { return };
    run.ticks = run.ticks.saturating_add(1);
    // Guard ticks before damage. Only a newly accepted hostile hit starts a
    // full Hit window. Overedge, blocked bolts and revival do not count.
    if player.single().is_ok_and(DamageInvulnerability::just_hit) {
        run.hits += 1;
    }
    run.finished = !boss.is_alive;
}

#[derive(Serialize, Deserialize)]
struct Record {
    stage: Stage,
    character: CharacterType,
    start: PracticeStart,
    clears: u32,
    best: u32,
    clean: Option<u32>,
}

#[derive(Resource)]
pub struct Records {
    path: PathBuf,
    entries: Vec<Record>,
    readable: bool,
}

impl Default for Records {
    fn default() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let root = save::desktop::root();
        #[cfg(target_arch = "wasm32")]
        let root = PathBuf::new();
        Self::load(root.join("practice.json"))
    }
}

fn read(path: &Path) -> io::Result<Vec<Record>> {
    #[cfg(target_arch = "wasm32")]
    let json = save::web_storage::read_to_string(path)?;
    #[cfg(not(target_arch = "wasm32"))]
    let json = std::fs::read_to_string(path)?;
    serde_json::from_str(&json).map_err(io::Error::other)
}

impl Records {
    fn load(path: PathBuf) -> Self {
        let (entries, readable) = match read(&path) {
            Ok(entries) => (entries, true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Vec::new(), true),
            Err(e) => {
                warn!("Cannot read practice records, keeping original file: {e}");
                (Vec::new(), false)
            }
        };
        Self {
            path,
            entries,
            readable,
        }
    }

    fn save(&self) -> io::Result<()> {
        if !self.readable {
            return Err(io::Error::other("Existing records unavailable"));
        }
        save::atomic_write_file(&self.path, &serde_json::to_vec(&self.entries)?)
    }

    fn index(
        &self,
        stage: Stage,
        character: &CharacterType,
        start: PracticeStart,
    ) -> Option<usize> {
        self.entries
            .iter()
            .position(|r| r.stage == stage && &r.character == character && r.start == start)
    }

    pub(crate) fn caption(&self, stage: Stage, character: &CharacterType) -> String {
        let best = |start| {
            self.index(stage, character, start).map(|i| {
                let record = &self.entries[i];
                format!(
                    "{}{}",
                    time(record.best),
                    if record.clean.is_some() { " *" } else { "" }
                )
            })
        };
        let full = best(PracticeStart::Full);
        let phase = best(PracticeStart::PhaseTwo);
        if full.is_none() && phase.is_none() {
            return String::new();
        }
        format!(
            "Best    Full  {}      Phase II  {}",
            full.as_deref().unwrap_or("--"),
            phase.as_deref().unwrap_or("--")
        )
    }

    fn record(
        &mut self,
        stage: Stage,
        character: &CharacterType,
        start: PracticeStart,
        run: &Attempt,
    ) -> String {
        let index = self.index(stage, character, start).unwrap_or_else(|| {
            self.entries.push(Record {
                stage,
                character: character.clone(),
                start,
                clears: 0,
                best: run.ticks,
                clean: None,
            });
            self.entries.len() - 1
        });
        let entry = &mut self.entries[index];
        let result = if entry.clears == 0 {
            "First clear".into()
        } else if run.ticks < entry.best {
            format!("New best   /   {} faster", time(entry.best - run.ticks))
        } else {
            format!("Best   {}", time(entry.best))
        };
        entry.best = entry.best.min(run.ticks);
        entry.clears = entry.clears.saturating_add(1);
        if run.hits == 0 {
            entry.clean = Some(entry.clean.unwrap_or(u32::MAX).min(run.ticks));
        }
        let clean = entry.clean.map_or("--".to_owned(), time);
        format!(
            "{result}      ·      No-hit best   {clean}      ·      Clears   {}",
            entry.clears
        )
    }
}

pub fn complete(
    level: Res<SkyLevelRuntime>,
    character: Res<CharacterSelection>,
    mut run: ResMut<Attempt>,
    mut records: ResMut<Records>,
) {
    let Some(start) = level.boss_practice else {
        return;
    };
    if !run.finished || run.summary.is_some() {
        return;
    }
    let mut summary = records.record(level.stage, &character.selected_character, start, &run);
    if let Err(e) = records.save() {
        warn!("Practice record not saved: {e}");
        summary.push_str("     /     Not saved");
    }
    run.summary = Some(summary);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        events::*,
        states::GameState,
        systems::{combat, player, sky_level},
    };
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn practice_counts_live_ticks_and_accepted_hits_until_the_kill() {
        let mut app = App::new();
        app.init_resource::<Attempt>()
            .init_resource::<NextState<GameState>>()
            .init_resource::<SkyLevelRuntime>()
            .add_message::<DamageEvent>()
            .add_message::<CameraImpulseEvent>()
            .add_systems(
                Update,
                (
                    player::update_player_damage_invulnerability,
                    combat::apply_damage_events,
                    measure,
                )
                    .chain(),
            );
        let hero = app
            .world_mut()
            .spawn((Player, Health::default(), DamageInvulnerability::default()))
            .id();
        let mut level = app.world_mut().resource_mut::<SkyLevelRuntime>();
        level.boss_practice = Some(PracticeStart::Full);
        app.update();
        assert_eq!(app.world().resource::<Attempt>().ticks, 0);
        let core = app
            .world_mut()
            .spawn((
                Duel::new(
                    Stage::DuskCoast,
                    super::super::Arena {
                        left: 0.,
                        right: 800.,
                        floor: 320.,
                    },
                    Vec2::new(530., 360.),
                    Vec2::new(180., 350.),
                ),
                EnemyState::new(50, 0.),
            ))
            .id();
        for source in [
            DamageSource::ShroudDrain,
            DamageSource::EnemyContact,
            DamageSource::EnemyProjectile,
        ] {
            app.world_mut().write_message(DamageEvent {
                target: hero,
                amount: 5.,
                source,
            });
            app.update();
        }
        app.world_mut()
            .get_mut::<EnemyState>(core)
            .unwrap()
            .take_damage(50);
        app.update();
        app.update();
        let run = app.world().resource::<Attempt>();
        assert_eq!((run.ticks, run.hits, run.finished), (4, 1, true));
        app.world_mut()
            .run_system_once(sky_level::clear_combat_effects)
            .unwrap();
        let run = app.world().resource::<Attempt>();
        assert_eq!((run.ticks, run.hits, run.finished), (0, 0, false));
    }

    #[test]
    fn records_survive_restart_split_by_character_phase_and_stage_and_skip_campaign() {
        use PracticeStart::*;
        let path = std::env::temp_dir().join(format!("duels-{}.json", uuid::Uuid::new_v4()));
        let mut app = App::new();
        let w = app.world_mut();
        w.insert_resource(Records::load(path.clone()));
        w.init_resource::<SkyLevelRuntime>();
        w.init_resource::<CharacterSelection>();
        w.insert_resource(Attempt {
            ticks: 100,
            finished: true,
            ..default()
        });
        w.run_system_once(complete).unwrap();
        assert!(!path.exists());
        for (stage, character, start, ticks, hits) in [
            (Stage::DuskCoast, CharacterType::Shirou, Full, 230, 0),
            (Stage::DuskCoast, CharacterType::Shirou, Full, 167, 2),
            (Stage::DuskCoast, CharacterType::Shirou, Full, 300, 0),
            (Stage::DuskCoast, CharacterType::Shirou, PhaseTwo, 111, 1),
            (Stage::DuskCoast, CharacterType::Sakura, Full, 155, 3),
            (Stage::MoonCity, CharacterType::Sakura, Full, 248, 0),
        ] {
            let mut level = w.resource_mut::<SkyLevelRuntime>();
            level.stage = stage;
            level.boss_practice = Some(start);
            w.resource_mut::<CharacterSelection>().selected_character = character;
            w.insert_resource(Attempt {
                ticks,
                hits,
                finished: true,
                ..default()
            });
            w.run_system_once(complete).unwrap();
            w.run_system_once(complete).unwrap();
        }
        let saved = Records::load(path.clone());
        assert_eq!(saved.entries.len(), 4);
        let full = &saved.entries[0];
        assert_eq!((full.clears, full.best, full.clean), (3, 167, Some(230)));
        assert_eq!(
            saved.caption(Stage::DuskCoast, &CharacterType::Shirou),
            "Best    Full  00:02.78 *      Phase II  00:01.85"
        );
        assert!(
            saved
                .caption(Stage::MoonCity, &CharacterType::Shirou)
                .is_empty()
        );
        std::fs::write(&path, "broken").unwrap();
        let corrupt = Records::load(path.clone());
        assert!(corrupt.save().is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "broken");
    }
}
