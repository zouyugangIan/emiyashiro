use bevy::{asset::AssetPlugin, prelude::*, window::PresentMode};
use emiyashiro::plugins::EmiyaShiroClientPlugin;
use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
fn resolve_asset_dir() -> PathBuf {
    // 1) 显式覆盖（CI/发布/容器最稳）
    if let Ok(v) = std::env::var("EMIYASHIRO_ASSET_DIR") {
        return PathBuf::from(v);
    }
    // 2) 运行时有 CARGO_MANIFEST_DIR（某些调试器会注入）
    if let Ok(v) = std::env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(v).join("assets");
    }
    // 3) 编译时回退（cargo build/run 场景稳定）
    if let Some(v) = option_env!("CARGO_MANIFEST_DIR") {
        return PathBuf::from(v).join("assets");
    }
    // 4) 最后回退（从 target/debug 启动时尝试回到项目根）
    if let Ok(exe) = std::env::current_exe()
        && let Some(root) = exe
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
    {
        let candidate = root.join("assets");
        if candidate.exists() {
            return candidate;
        }
    }
    PathBuf::from("assets")
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    let asset_dir = PathBuf::from(option_env!("EMIYASHIRO_WEB_ASSETS").unwrap_or("assets"));
    #[cfg(not(target_arch = "wasm32"))]
    let asset_dir = resolve_asset_dir()
        .canonicalize()
        .unwrap_or_else(|_| resolve_asset_dir());
    eprintln!("[bootstrap] asset_dir={}", asset_dir.display());

    let mut app = App::new();
    #[cfg(target_arch = "wasm32")]
    app.add_systems(Last, browser_title);
    if let Ok(number) = std::env::var("EMIYASHIRO_STAGE") {
        let stage = number
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| emiyashiro::Stage::ALL.get(i))
            .expect("EMIYASHIRO_STAGE must be in 1..=6");
        app.insert_resource(emiyashiro::systems::sky_level::StageSelection(*stage));
    }
    #[cfg(not(target_arch = "wasm32"))]
    emiyashiro::systems::save::desktop::configure(&mut app);
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                // No .meta sidecars are shipped. Avoid an extra 404 before every fetch.
                #[cfg(target_arch = "wasm32")]
                meta_check: bevy::asset::AssetMetaCheck::Never,
                file_path: asset_dir.to_string_lossy().into_owned(),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "EmiyaShiro (G-Engine)".into(),
                    resolution: (1920, 1024).into(),
                    resizable: true,
                    #[cfg(target_arch = "wasm32")]
                    fit_canvas_to_parent: true,
                    #[cfg(not(target_arch = "wasm32"))]
                    resize_constraints: WindowResizeConstraints {
                        min_width: 960.0,
                        min_height: 540.0,
                        ..default()
                    },
                    present_mode: PresentMode::AutoVsync,
                    ..default()
                }),
                ..default()
            }),
    );
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(bevy::diagnostic::SystemInformationDiagnosticsPlugin);
    app.add_plugins(EmiyaShiroClientPlugin).run();
}

/// Keep the browser tab useful while the canvas is loading or paused. No
/// personal save names or identifiers are exposed in the document title.
#[cfg(target_arch = "wasm32")]
fn browser_title(
    state: Res<State<emiyashiro::GameState>>,
    level: Res<emiyashiro::SkyLevelRuntime>,
    mut last: Local<String>,
) {
    use emiyashiro::{GameState, LoadPhase, PracticeStart};
    let caption = match state.get() {
        GameState::Playing if level.loading == LoadPhase::Failed => "Load failed".to_owned(),
        GameState::Playing if !level.ready() => "Loading".to_owned(),
        GameState::Playing if level.ascent.is_some() => {
            format!("Cinder Rise / Lantern {}", level.checkpoint_id + 1)
        }
        GameState::Playing if let Some(start) = level.boss_practice => format!(
            "{} / {}",
            level.stage.spec().title,
            match start {
                PracticeStart::Full => "Boss practice",
                PracticeStart::PhaseTwo => "Phase II practice",
            }
        ),
        GameState::Playing => format!(
            "{} / Lantern {}",
            level.stage.spec().title,
            level.checkpoint_id + 1
        ),
        GameState::Paused if !level.ready() => "Paused while loading".to_owned(),
        state => format!("{state:?}"),
    };
    if *last != caption
        && let Some(doc) = web_sys::window().and_then(|window| window.document())
    {
        doc.set_title(&format!("EmiyaShiro · {caption}"));
        *last = caption;
    }
}
