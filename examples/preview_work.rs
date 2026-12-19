use bevy::{
    asset::AssetPlugin,
    camera::RenderTarget,
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, save_to_disk},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use emiyashiro::{
    GameState, SaveFileManager, SaveManager, Stage, plugins::EmiyaShiroClientPlugin,
    systems::sky_level::StageSelection,
};
fn main() {
    let small = std::env::args().any(|s| s == "small");
    let (w, h) = if small { (960, 540) } else { (1440, 810) };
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
            .set(RenderPlugin {
                synchronous_pipeline_compilation: true,
                ..default()
            })
            .disable::<WinitPlugin>(),
    )
    .insert_resource(SaveManager {
        save_file_path: "/tmp/emi-check/autosave.json".into(),
        ..default()
    })
    .insert_resource(SaveFileManager {
        save_directory: "/tmp/emi-check/slots".into(),
        ..default()
    })
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(60),
    ))
    .add_plugins(EmiyaShiroClientPlugin);
    app.finish();
    app.cleanup();
    let target = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .add(Image::new_target_texture(
            w,
            h,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
    app.world_mut().spawn((
        Camera2d,
        IsDefaultUiCamera,
        RenderTarget::from(target.clone()),
    ));
    let snap = |app: &mut App, name: &str| {
        app.world_mut()
            .spawn(Screenshot::image(target.clone()))
            .observe(save_to_disk(format!("/tmp/emi-check/{name}-{w}.png")));
    };
    for i in 0..62 {
        match i {
            12 => snap(&mut app, "menu"),
            14 => app.world_mut().resource_mut::<StageSelection>().0 = Stage::SkyCityOfWinds,
            24 => snap(&mut app, "wind"),
            26 => {
                app.world_mut().resource_mut::<StageSelection>().0 = Stage::DuskCoast;
                app.world_mut()
                    .resource_mut::<NextState<GameState>>()
                    .set(GameState::Playing);
            }
            46 => snap(&mut app, "hud"),
            48 => app
                .world_mut()
                .resource_mut::<NextState<GameState>>()
                .set(GameState::Paused),
            52 => snap(&mut app, "pause"),
            54 => app
                .world_mut()
                .resource_mut::<NextState<GameState>>()
                .set(GameState::Victory),
            58 => snap(&mut app, "clear"),
            _ => (),
        }
        app.update();
    }
}
