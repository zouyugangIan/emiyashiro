//! Real update intervals, independent of the 60 Hz gameplay clock and hit stop.
use crate::{GameAssets, GameState};
use bevy::{diagnostic::DiagnosticsStore, prelude::*};

#[derive(Component, Default)]
pub(crate) struct Performance {
    elapsed: f64,
    frames: Vec<f64>,
}

impl Performance {
    // Non-overlapping one-second windows. Keep long frames in the sample.
    fn sample(&mut self, seconds: f64) -> Option<(f64, f64, f64)> {
        if seconds <= 0. || !seconds.is_finite() {
            return None;
        }
        self.elapsed += seconds;
        self.frames.push(seconds * 1000.);
        if self.elapsed < 1. {
            return None;
        }
        self.frames.sort_unstable_by(f64::total_cmp);
        let n = self.frames.len();
        let fps = n as f64 / self.elapsed;
        let p95 = self.frames[(95 * n).div_ceil(100) - 1];
        let max = self.frames[n - 1];
        self.frames.clear();
        self.elapsed = 0.;
        Some((fps, p95, max))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn memory(store: Option<&DiagnosticsStore>) -> String {
    use bevy::diagnostic::SystemInformationDiagnosticsPlugin as Info;
    // Bevy 0.19's process measurement is in GiB, unlike system utilization (%).
    store
        .and_then(|s| s.get(&Info::PROCESS_MEM_USAGE))
        .and_then(|d| d.value())
        .filter(|gib| *gib > 0.)
        .map_or_else(
            || "RSS --".into(),
            |gib| format!("RSS {:.0} MiB", gib * 1024.),
        )
}

#[cfg(target_arch = "wasm32")]
fn memory(_: Option<&DiagnosticsStore>) -> String {
    // Linear memory capacity in 64 KiB pages, not live allocations or tab RSS.
    let pages = core::arch::wasm32::memory_size::<0>();
    format!("Wasm {:.1} MiB", pages as f64 / 16.)
}

fn output(size: UVec2) -> String {
    let label = if size.x >= 3840 && size.y >= 2160 {
        " 4K+"
    } else {
        ""
    };
    format!("{}x{}{label}", size.x, size.y)
}

pub(crate) fn spawn(mut commands: Commands, assets: Option<Res<GameAssets>>) {
    commands.spawn((
        Performance::default(),
        DespawnOnExit(GameState::Playing),
        Text::new("FPS --    F2"),
        TextFont {
            font: assets.map(|a| a.font.clone().into()).unwrap_or_default(),
            font_size: FontSize::Px(15.),
            ..default()
        },
        TextColor(super::theme::PAPER),
        BackgroundColor(Color::srgba(0.025, 0.06, 0.11, 0.86)),
        BorderColor::all(super::theme::GOLD),
        Node {
            position_type: PositionType::Absolute,
            right: px(18),
            bottom: px(18),
            padding: UiRect::axes(px(12), px(7)),
            border: UiRect::right(px(3)),
            ..default()
        },
        Pickable::IGNORE,
    ));
}

pub(crate) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    store: Option<Res<DiagnosticsStore>>,
    cameras: Query<&Camera, With<Camera2d>>,
    mut panel: Query<(&mut Performance, &mut Text, &mut Visibility)>,
    mut hidden: Local<bool>,
) {
    let Ok((mut sample, mut text, mut visibility)) = panel.single_mut() else {
        return;
    };
    let toggle = keys.just_pressed(KeyCode::F2);
    if toggle {
        *hidden = !*hidden;
    }
    if toggle || sample.is_added() {
        *visibility = if *hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        *sample = default();
        **text = "FPS --    F2".into();
        return;
    }
    if *hidden {
        return;
    }
    if let Some((fps, p95, max)) = sample.sample(time.delta_secs_f64()) {
        let size = cameras
            .single()
            .ok()
            .and_then(Camera::physical_viewport_size);
        let pixels = size.map(output).unwrap_or_else(|| "--".into());
        **text = format!(
            "{fps:.1} FPS    P95 {p95:.1} ms    Max {max:.1} ms\n{pixels}    {}    F2",
            memory(store.as_deref())
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervals_use_elapsed_time_and_include_hitches() {
        let mut meter = Performance::default();
        assert_eq!(meter.sample(0.), None);
        for _ in 0..19 {
            assert_eq!(meter.sample(0.03125), None);
        }
        assert_eq!(meter.sample(0.40625), Some((20., 31.25, 406.25)));
        assert_eq!(meter.sample(1.25), Some((0.8, 1250., 1250.)));
    }

    #[test]
    fn uhd_requires_both_dimensions() {
        assert_eq!(output(UVec2::new(3840, 1600)), "3840x1600");
        assert_eq!(output(UVec2::new(3840, 2160)), "3840x2160 4K+");
        assert_eq!(output(UVec2::new(5120, 2880)), "5120x2880 4K+");
    }

    #[test]
    fn f2_survives_recreating_the_hud_and_starts_a_fresh_sample() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time<Real>>()
            .add_systems(Update, update);
        let mut panel = app
            .world_mut()
            .spawn((Performance::default(), Text::default()))
            .id();
        let tick = |app: &mut App, toggle| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            if toggle {
                keys.press(KeyCode::F2);
            }
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(std::time::Duration::from_secs(1));
            app.update();
        };
        tick(&mut app, false);
        tick(&mut app, false);
        assert!(
            app.world()
                .get::<Text>(panel)
                .unwrap()
                .starts_with("1.0 FPS")
        );
        tick(&mut app, true);
        assert_eq!(
            app.world().get::<Visibility>(panel),
            Some(&Visibility::Hidden)
        );
        app.world_mut().despawn(panel);
        panel = app
            .world_mut()
            .spawn((Performance::default(), Text::default()))
            .id();
        tick(&mut app, false);
        assert_eq!(
            app.world().get::<Visibility>(panel),
            Some(&Visibility::Hidden)
        );
        tick(&mut app, true);
        assert_eq!(
            app.world().get::<Visibility>(panel),
            Some(&Visibility::Inherited)
        );
        assert!(
            app.world()
                .get::<Text>(panel)
                .unwrap()
                .starts_with("FPS --")
        );
    }
}
