mod scene;
mod sound;
mod ui;
mod voice;

use bevy::prelude::*;
use bevy_egui::{EguiContextSettings, EguiPlugin};

fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "President • The Card Club".into(),
            resolution: (1160_f32, 800_f32).into(),
            fit_canvas_to_parent: true,
            canvas: Some("#game".into()),
            prevent_default_event_handling: true,
            ..default()
        }),
        ..default()
    }))
    .add_plugins(EguiPlugin {
        enable_multipass_for_primary_context: false,
    })
    .init_resource::<ui::Game>()
    .init_resource::<scene::Layout>()
    .add_systems(Startup, scene::setup)
    .add_systems(
        Update,
        (scale_ui, ui::draw, sound::play, scene::animate).chain(),
    );
    sound::install(&mut app);
    app.run();
}
fn scale_ui(
    mut q: Query<(&Window, &mut EguiContextSettings)>,
    mut camera: Single<&mut Projection, With<Camera3d>>,
) {
    let Ok((window, mut ui)) = q.single_mut() else {
        return;
    };
    let scale = (window.height() / 790.)
        .clamp(1., 1.55)
        .min(window.width() / 360.)
        .min(window.height() / 630.)
        .max(0.3);
    ui.scale_factor = scale;
    if let Projection::Orthographic(p) = camera.as_mut() {
        p.scale = 1. / scale;
    }
}
