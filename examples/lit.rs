//! Props as lit quads: each wears its image and its normal map, authored or
//! derived, and a lamp that follows the pointer shades their relief. Press
//! Space for new seeds.
//!
//! ```sh
//! cargo run --release --example lit --features pbr
//! ```
//!
//! With `IPROP_SCREENSHOT` set to a PNG path it saves one frame, the lamp at
//! the upper left, once every prop is drawn, then quits.

mod shared;

use bevy::camera::ScalingMode;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_infinite_props::prelude::*;

/// Image pixels per world unit: the camera shows 720 / 22.5 = 32 screen
/// pixels per unit, so each image pixel covers 2 x 2 screen pixels.
const PIXELS_PER_UNIT: f32 = 16.0;
/// How far the lamp stands in front of the props, in world units.
const LAMP_HEIGHT: f32 = 10.0;

#[derive(Component)]
struct Column(u32);

#[derive(Component)]
struct Lamp;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Infinite Props: lit quads".into(),
                resolution: (1280, 720).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(IpropPlugin::default())
        .insert_resource(ClearColor(Color::srgb(0.05, 0.05, 0.07)))
        .insert_resource(GlobalAmbientLight {
            brightness: 60.0,
            ..default()
        })
        .add_systems(Startup, setup)
        .add_systems(Update, (follow_pointer, reroll, capture))
        .run();
}

fn setup(mut commands: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    let camera = commands
        .spawn((
            Camera3d::default(),
            Projection::from(OrthographicProjection {
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: 22.5,
                },
                ..OrthographicProjection::default_3d()
            }),
            Transform::from_xyz(0.0, 0.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
        ))
        .id();
    if let Some(target) = shared::screenshot_target(&mut commands, &mut images) {
        commands.entity(camera).insert(target);
    }
    commands.spawn((
        Lamp,
        PointLight {
            intensity: 12_000_000.0,
            range: 100.0,
            ..default()
        },
        Transform::from_xyz(-8.0, 8.0, LAMP_HEIGHT),
    ));

    let tree = assets.load("props/material-tree.iprop");
    let gem = assets.load("props/relief.iprop");
    let moth = assets.load("props/relief-parts.iprop");
    let walls = [
        assets.load("props/stone-wall.iprop"),
        assets.load("props/gap-bevel.iprop"),
    ];

    // Every prop's origin is its upper left corner, which stands at the
    // entity's translation.
    let mut place = |program: &Handle<IpropProgram>, column: u32, x: f32, y: f32| {
        let quad = IpropQuad::new(program.clone(), Request::seed(column))
            .with_pixels_per_unit(PIXELS_PER_UNIT);
        commands.spawn((quad, Transform::from_xyz(x, y, 0.0), Column(column)));
    };
    for column in 0..6 {
        let x = -18.5 + 6.4 * column as f32;
        place(&tree, column, x, 10.5);
        place(&gem, column, x + 0.5, 6.0);
        place(&moth, column, x + 0.5, 2.5);
    }
    for column in 0..4 {
        let x = -19.0 + 9.75 * column as f32;
        place(&walls[column as usize % 2], column, x, -1.0);
    }
}

fn follow_pointer(
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform)>,
    mut lamp: Single<&mut Transform, With<Lamp>>,
    shot: Option<Res<shared::Shot>>,
) {
    if shot.is_some() {
        return;
    }
    let (camera, camera_transform) = *camera;
    let Some(pointer) = window.cursor_position() else {
        return;
    };
    let Ok(ray) = camera.viewport_to_world(camera_transform, pointer) else {
        return;
    };
    if let Some(point) = ray.plane_intersection_point(Vec3::ZERO, InfinitePlane3d::new(Vec3::Z)) {
        lamp.translation = point.with_z(LAMP_HEIGHT);
    }
}

fn reroll(
    keys: Res<ButtonInput<KeyCode>>,
    mut seed: Local<u32>,
    mut quads: Query<(&mut IpropQuad, &Column)>,
) {
    if !keys.just_pressed(KeyCode::Space) {
        return;
    }
    *seed += 6;
    for (mut quad, column) in &mut quads {
        quad.request.seed = *seed + column.0;
    }
}

fn capture(
    mut commands: Commands,
    quads: Query<Option<&IpropGenerated>, With<IpropQuad>>,
    shot: Option<ResMut<shared::Shot>>,
    mut exit: MessageWriter<AppExit>,
) {
    let ready = quads.iter().all(|generated| generated.is_some());
    shared::save_when_ready(ready, &mut commands, shot, &mut exit);
}
