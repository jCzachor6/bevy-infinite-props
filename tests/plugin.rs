//! The plugin in a headless app: programs load through the asset server,
//! generate on the compute task pool and land on their entities as the CLI
//! drew them.

use std::time::{Duration, Instant};

use bevy::image::{ImageFilterMode, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy_infinite_props::prelude::*;
use bevy_infinite_props::runtime::{self, Program, reason};
use wgpu_types::TextureFormat;

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("infinite_props/tests/fixtures")
            .join(name),
    )
    .unwrap()
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            file_path: "infinite_props/tests/fixtures".into(),
            ..default()
        },
    ))
    .init_asset::<Image>();
    #[cfg(feature = "pbr")]
    app.init_asset::<Mesh>().init_asset::<StandardMaterial>();
    app.add_plugins(IpropPlugin::default());
    app
}

// Updates until the entity has finished a generation that `done` accepts.
fn run_until(app: &mut App, entity: Entity, done: impl Fn(&World) -> bool) {
    let start = Instant::now();
    while !done(app.world()) {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "the generation did not finish"
        );
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(app.world().get_entity(entity).is_ok());
}

fn generated(world: &World, entity: Entity) -> Option<&IpropGenerated> {
    world.get::<IpropGenerated>(entity)
}

fn image<'a>(world: &'a World, handle: &Handle<Image>) -> &'a Image {
    world
        .resource::<Assets<Image>>()
        .get(handle)
        .expect("the image asset")
}

fn bindings_request() -> Request {
    Request::seed(0xffff_ffff)
        .input("tint", InputValue::rgb(18, 52, 86))
        .input("amount", InputValue::F32(-0.0))
        .input("offset", InputValue::i32(-7))
}

#[test]
fn a_sprite_shows_what_the_cli_drew() {
    let mut app = app();
    let program = app
        .world()
        .resource::<AssetServer>()
        .load::<IpropProgram>("bindings.iprop");
    let entity = app
        .world_mut()
        .spawn(IpropSprite::new(program.clone(), bindings_request()))
        .id();
    run_until(&mut app, entity, |world| generated(world, entity).is_some());

    let world = app.world();
    let result = generated(world, entity).unwrap();
    let picture = image(world, &result.image);
    assert_eq!(picture.data.as_deref(), Some(&fixture("bindings.rgba")[..]));
    assert_eq!(
        picture.texture_descriptor.format,
        TextureFormat::Rgba8UnormSrgb
    );
    let ImageSampler::Descriptor(sampler) = &picture.sampler else {
        panic!("a default sampler")
    };
    assert_eq!(
        (sampler.mag_filter, sampler.min_filter),
        (ImageFilterMode::Nearest, ImageFilterMode::Nearest)
    );
    assert_eq!(world.get::<Sprite>(entity).unwrap().image, result.image);
    assert!(result.normal.is_none());
    assert!(world.get::<IpropFailed>(entity).is_none());

    // The sprite stands on the program's origin, and outputs map onto it.
    let info = *world
        .resource::<Assets<IpropProgram>>()
        .get(&program)
        .unwrap()
        .info();
    assert_eq!(result.size, UVec2::new(8, 4));
    assert_eq!(result.origin, Vec2::from(info.origin));
    let anchor = world.get::<Anchor>(entity).unwrap().0;
    assert_eq!(
        anchor,
        Vec2::new(info.origin[0] / 8.0 - 0.5, 0.5 - info.origin[1] / 4.0)
    );
    assert_eq!(result.local(info.origin), Vec2::ZERO);
    let rect = result.output("box").unwrap().rect().unwrap();
    assert_eq!(rect, [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(
        result.local([rect[0], rect[1]]),
        Vec2::new(1.0 - info.origin[0], info.origin[1] - 2.0)
    );
    assert_eq!(result.stats.image_byte_count, 128);
}

#[test]
fn a_changed_request_draws_again_and_a_failure_keeps_the_image() {
    let mut app = app();
    let program = app
        .world()
        .resource::<AssetServer>()
        .load::<IpropProgram>("bindings.iprop");
    let entity = app
        .world_mut()
        .spawn(IpropSprite::new(program, bindings_request()))
        .id();
    run_until(&mut app, entity, |world| generated(world, entity).is_some());
    let first = generated(app.world(), entity).unwrap().image.clone();

    app.world_mut()
        .get_mut::<IpropSprite>(entity)
        .unwrap()
        .request = Request::seed(0);
    run_until(&mut app, entity, |world| {
        generated(world, entity).is_some_and(|g| g.image != first)
    });
    let expected = Program::load(&fixture("bindings.iprop"))
        .unwrap()
        .generate(&Request::seed(0))
        .unwrap()
        .rgba;
    let second = generated(app.world(), entity).unwrap().image.clone();
    assert_eq!(
        image(app.world(), &second).data.as_deref(),
        Some(&expected[..])
    );
    assert_ne!(expected, fixture("bindings.rgba"));

    app.world_mut()
        .get_mut::<IpropSprite>(entity)
        .unwrap()
        .request = Request::seed(1).input("missing", InputValue::U32(0));
    run_until(&mut app, entity, |world| {
        world.get::<IpropFailed>(entity).is_some()
    });
    let world = app.world();
    assert_eq!(
        world.get::<IpropFailed>(entity).unwrap().0.reason,
        reason::UNKNOWN_PARAMETER
    );
    assert_eq!(generated(world, entity).unwrap().image, second);
    assert_eq!(world.get::<Sprite>(entity).unwrap().image, second);

    // A good request clears the failure.
    app.world_mut()
        .get_mut::<IpropSprite>(entity)
        .unwrap()
        .request = Request::seed(2);
    run_until(&mut app, entity, |world| {
        world.get::<IpropFailed>(entity).is_none()
    });
}

#[test]
fn a_normal_map_comes_as_linear_data() {
    let mut app = app();
    let program = app
        .world()
        .resource::<AssetServer>()
        .load::<IpropProgram>("binding-normal.iprop");
    let entity = app
        .world_mut()
        .spawn(IpropSprite::new(program, Request::seed(5)))
        .id();
    run_until(&mut app, entity, |world| generated(world, entity).is_some());
    let world = app.world();
    let result = generated(world, entity).unwrap();
    assert_eq!(
        image(world, &result.image).data.as_deref(),
        Some(&fixture("binding-normal.rgba")[..])
    );
    let normal = image(world, result.normal.as_ref().unwrap());
    assert_eq!(
        normal.data.as_deref(),
        Some(&fixture("binding-normal.normal.rgba")[..])
    );
    assert_eq!(normal.texture_descriptor.format, TextureFormat::Rgba8Unorm);
}

#[test]
fn a_new_request_cancels_the_running_one() {
    let mut app = app();
    let program = app
        .world()
        .resource::<AssetServer>()
        .load::<IpropProgram>("execution-slow.iprop");
    // Without cancellation this scan runs for a long time.
    let slow = Request::seed(0);
    let entity = app.world_mut().spawn(IpropSprite::new(program, slow)).id();
    let start = Instant::now();
    for _ in 0..20 {
        app.update();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        generated(app.world(), entity).is_none(),
        "the slow scan finished too early"
    );
    assert!(
        app.world().get::<IpropFailed>(entity).is_none(),
        "the slow scan failed early"
    );
    app.world_mut()
        .get_mut::<IpropSprite>(entity)
        .unwrap()
        .request = Request::seed(0).input("enabled", InputValue::i32(0));
    run_until(&mut app, entity, |world| generated(world, entity).is_some());
    assert_eq!(
        generated(app.world(), entity).unwrap().size,
        UVec2::new(1, 1)
    );
    assert!(app.world().get::<IpropFailed>(entity).is_none());
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "the first generation was not cancelled"
    );
}

#[test]
fn removing_the_source_cancels_its_generation() {
    let mut app = app();
    let program = app
        .world()
        .resource::<AssetServer>()
        .load::<IpropProgram>("execution-slow.iprop");
    let slow = app
        .world_mut()
        .spawn(IpropSprite::new(program.clone(), Request::seed(0)))
        .id();
    for _ in 0..20 {
        app.update();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        generated(app.world(), slow).is_none(),
        "the slow scan finished too early"
    );
    app.world_mut().entity_mut(slow).remove::<IpropSprite>();
    // Generations of one program run one at a time: this one waits for the
    // slow scan unless removing its source cancelled it.
    let start = Instant::now();
    let quick = Request::seed(0).input("enabled", InputValue::i32(0));
    let entity = app.world_mut().spawn(IpropSprite::new(program, quick)).id();
    run_until(&mut app, entity, |world| generated(world, entity).is_some());
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "the abandoned generation was not cancelled"
    );
    assert!(generated(app.world(), slow).is_none());
}

#[test]
fn a_reloaded_program_draws_again() {
    let mut app = app();
    let program = app
        .world()
        .resource::<AssetServer>()
        .load::<IpropProgram>("bindings.iprop");
    let entity = app
        .world_mut()
        .spawn(IpropSprite::new(program.clone(), Request::seed(5)))
        .id();
    run_until(&mut app, entity, |world| generated(world, entity).is_some());
    assert!(generated(app.world(), entity).unwrap().normal.is_none());

    let replacement = IpropProgram::new(Program::load(&fixture("binding-normal.iprop")).unwrap());
    app.world_mut()
        .resource_mut::<Assets<IpropProgram>>()
        .insert(program.id(), replacement)
        .unwrap();
    run_until(&mut app, entity, |world| {
        generated(world, entity).is_some_and(|g| g.normal.is_some())
    });
    let world = app.world();
    let result = generated(world, entity).unwrap();
    assert_eq!(
        image(world, &result.image).data.as_deref(),
        Some(&fixture("binding-normal.rgba")[..])
    );
}

#[test]
fn sprites_generate_in_parallel_and_match_the_runtime() {
    let mut app = app();
    let program = app
        .world()
        .resource::<AssetServer>()
        .load::<IpropProgram>("bindings.iprop");
    let entities: Vec<Entity> = (0..32)
        .map(|seed| {
            app.world_mut()
                .spawn(IpropSprite::new(program.clone(), Request::seed(seed)))
                .id()
        })
        .collect();
    run_until(&mut app, entities[0], |world| {
        entities.iter().all(|&e| generated(world, e).is_some())
    });
    let direct = Program::load(&fixture("bindings.iprop")).unwrap();
    for (seed, &entity) in entities.iter().enumerate() {
        let expected = direct.generate(&Request::seed(seed as u32)).unwrap();
        let result = generated(app.world(), entity).unwrap();
        assert_eq!(
            image(app.world(), &result.image).data.as_deref(),
            Some(&expected.rgba[..])
        );
        assert_eq!(result.outputs, expected.outputs);
    }
    assert_eq!(runtime::library().product, [2, 1, 1]);
}

#[cfg(feature = "pbr")]
#[test]
fn a_quad_wears_the_image_and_a_normal_map() {
    use bevy::mesh::{Mesh3d, VertexAttributeValues};
    use bevy::pbr::MeshMaterial3d;

    let mut app = app();
    let program = app
        .world()
        .resource::<AssetServer>()
        .load::<IpropProgram>("bindings.iprop");
    let quad = IpropQuad::new(program, Request::seed(5)).with_pixels_per_unit(4.0);
    let entity = app.world_mut().spawn(quad).id();
    run_until(&mut app, entity, |world| generated(world, entity).is_some());

    let world = app.world();
    let result = generated(world, entity).unwrap();
    // A program without its own normal map gets the derived one.
    let normal = image(world, result.normal.as_ref().unwrap());
    assert_eq!(
        normal.data.as_deref(),
        Some(&fixture("bindings-derived.normal.rgba")[..])
    );
    let material = world
        .get::<MeshMaterial3d<StandardMaterial>>(entity)
        .unwrap();
    let material = world
        .resource::<Assets<StandardMaterial>>()
        .get(material)
        .unwrap();
    assert_eq!(material.base_color_texture.as_ref(), Some(&result.image));
    assert_eq!(material.normal_map_texture.as_ref(), result.normal.as_ref());
    assert_eq!(material.alpha_mode, AlphaMode::Mask(0.5));
    assert!(!material.flip_normal_map_y);

    let mesh = world.get::<Mesh3d>(entity).unwrap();
    let mesh = world.resource::<Assets<Mesh>>().get(mesh).unwrap();
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("positions")
    };
    // 8 x 4 pixels at 4 pixels per unit, the origin at the entity.
    let origin = result.origin / 4.0;
    assert_eq!(positions[0], [-origin.x, origin.y, 0.0]);
    assert_eq!(positions[2], [2.0 - origin.x, origin.y - 1.0, 0.0]);
    assert_eq!(
        result.local([8.0, 4.0]),
        Vec2::new(2.0 - origin.x, origin.y - 1.0)
    );
}
