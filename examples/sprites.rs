//! Rows of props drawn from seeds: trees, gems on stones in colours set by
//! an input, moths and stone walls. Press Space or click for new seeds.
//!
//! ```sh
//! cargo run --release --example sprites
//! ```
//!
//! With `IPROP_SCREENSHOT` set to a PNG path it saves one frame once every
//! prop is drawn, then quits.

mod shared;

use bevy::prelude::*;
use bevy_infinite_props::prelude::*;

const SCALE: f32 = 2.0;
const GEMS: [[u8; 3]; 6] = [
    [79, 195, 217],
    [220, 70, 90],
    [120, 210, 90],
    [240, 190, 60],
    [170, 110, 230],
    [240, 240, 250],
];

/// The first seed of every row; each prop adds its column.
#[derive(Resource, Default)]
struct Seeds(u32);

#[derive(Component)]
struct Column(u32);

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Infinite Props: sprites".into(),
                resolution: (1280, 720).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(IpropPlugin::default())
        .insert_resource(ClearColor(Color::srgb(0.13, 0.14, 0.17)))
        .init_resource::<Seeds>()
        .add_systems(Startup, setup)
        .add_systems(Update, (reroll, capture))
        .run();
}

fn setup(mut commands: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    let camera = commands.spawn(Camera2d).id();
    if let Some(target) = shared::screenshot_target(&mut commands, &mut images) {
        commands.entity(camera).insert(target);
    }
    let tree = assets.load("props/material-tree.iprop");
    let gem = assets.load("props/relief.iprop");
    let moth = assets.load("props/relief-parts.iprop");
    let wall = assets.load("props/stone-wall.iprop");

    // Every prop's origin is its upper left corner, so a cell's upper left
    // corner is where its entity stands.
    let mut place =
        |program: &Handle<IpropProgram>, column: u32, x: f32, y: f32, request: Request| {
            commands.spawn((
                IpropSprite::new(program.clone(), request),
                Transform::from_xyz(x, y, 0.0).with_scale(Vec3::splat(SCALE)),
                Column(column),
            ));
        };
    for column in 0..6 {
        let x = -600.0 + 205.0 * column as f32;
        place(&tree, column, x, 345.0, Request::seed(column));
        let [r, g, b] = GEMS[column as usize];
        let request = Request::seed(column).input("gem", InputValue::rgb(r, g, b));
        place(&gem, column, x + 20.0, 205.0, request);
        place(&moth, column, x + 20.0, 85.0, Request::seed(column));
    }
    for column in 0..4 {
        let x = -600.0 + 300.0 * column as f32;
        place(&wall, column, x, -40.0, Request::seed(column));
    }
}

fn reroll(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut seeds: ResMut<Seeds>,
    mut sprites: Query<(&mut IpropSprite, &Column)>,
) {
    if !keys.just_pressed(KeyCode::Space) && !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    seeds.0 += 6;
    for (mut sprite, column) in &mut sprites {
        // Changing the request draws the sprite again; its inputs stay.
        sprite.request.seed = seeds.0 + column.0;
    }
}

fn capture(
    mut commands: Commands,
    sprites: Query<Option<&IpropGenerated>, With<IpropSprite>>,
    shot: Option<ResMut<shared::Shot>>,
    mut exit: MessageWriter<AppExit>,
) {
    let ready = sprites.iter().all(|generated| generated.is_some());
    shared::save_when_ready(ready, &mut commands, shot, &mut exit);
}
