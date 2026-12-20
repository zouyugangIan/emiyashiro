//! Offscreen baseline only. Uses real time and the campaign camera, but no
//! window, display sync or input. Run with --release and compare like for like.
use bevy::{
    asset::AssetPlugin,
    camera::RenderTarget,
    diagnostic::{DiagnosticsStore, SystemInformationDiagnosticsPlugin},
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, save_to_disk},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use emiyashiro::{
    AudioSettings, GameState, LoadPhase, SaveFileManager, SaveManager, SkyLevelRuntime,
    plugins::EmiyaShiroClientPlugin, systems::camera::campaign_camera,
};
use std::time::{Duration, Instant};

fn main() {
    let (width, height) = match std::env::args().nth(1).as_deref() {
        None | Some("1080") => (1920, 1080),
        Some("2160") => (3840, 2160),
        _ => panic!("expected 1080 or 2160"),
    };
    let dir = std::env::temp_dir().join(format!("emi-probe-{}", uuid::Uuid::new_v4()));
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<WinitPlugin>(),
    )
    .insert_resource(AudioSettings {
        master_volume: 0.,
        music_enabled: false,
        ..default()
    })
    .insert_resource(SaveManager {
        save_file_path: dir.join("save.json").to_string_lossy().into_owned(),
        ..default()
    })
    .insert_resource(SaveFileManager {
        save_directory: dir.join("slots").to_string_lossy().into_owned(),
        ..default()
    })
    .add_plugins((SystemInformationDiagnosticsPlugin, EmiyaShiroClientPlugin));
    app.finish();
    app.cleanup();
    let target = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .add(Image::new_target_texture(
            width,
            height,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
    app.world_mut().spawn((
        campaign_camera(),
        IsDefaultUiCamera,
        RenderTarget::from(target.clone()),
    ));
    app.update();
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::Playing);
    let boot = Instant::now();
    loop {
        app.update();
        let level = app.world().resource::<SkyLevelRuntime>();
        assert!(
            level.loading != LoadPhase::Failed && boot.elapsed().as_secs() < 60,
            "load failed"
        );
        if level.ready() {
            break;
        }
    }
    let warm = Instant::now();
    while warm.elapsed() < Duration::from_secs(4) {
        app.update();
    }
    let start = Instant::now();
    let mut prev = start;
    let mut frames = Vec::new();
    while prev.duration_since(start) < Duration::from_secs(10) {
        app.update();
        let now = Instant::now();
        frames.push(now.duration_since(prev).as_secs_f64() * 1000.);
        prev = now;
    }
    assert_eq!(
        *app.world().resource::<State<GameState>>().get(),
        GameState::Playing
    );
    frames.sort_unstable_by(f64::total_cmp);
    let n = frames.len();
    let rss = app
        .world()
        .resource::<DiagnosticsStore>()
        .get(&SystemInformationDiagnosticsPlugin::PROCESS_MEM_USAGE)
        .and_then(|d| d.value())
        .map(|v| format!("{:.0} MiB", v * 1024.))
        .unwrap_or_else(|| "--".into());
    println!(
        "Offscreen {width}x{height} | {n} updates | {:.1} updates/s | P95 {:.2} ms | P99 {:.2} ms | Max {:.2} ms | RSS {rss}",
        n as f64 / prev.duration_since(start).as_secs_f64(),
        frames[(95 * n).div_ceil(100) - 1],
        frames[(99 * n).div_ceil(100) - 1],
        frames[n - 1]
    );
    // Verify the rendered scene without counting readback or PNG encoding.
    std::fs::create_dir_all(&dir).expect("create capture directory");
    let path = dir.join("coast.png");
    app.world_mut()
        .spawn(Screenshot::image(target))
        .observe(save_to_disk(path.clone()));
    let capture = Instant::now();
    while !path.exists() {
        assert!(capture.elapsed().as_secs() < 10, "capture timed out");
        app.update();
    }
    println!("Capture {}", path.display());
}
