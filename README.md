# bevy_infinite_props

[Infinite Props](https://infiniteprops.dev) in [Bevy](https://bevy.org): seeded
procedural pixel-art props, drawn at run time from compiled `.iprop` programs.

An Infinite Props program is a recipe written in `.ips` and compiled with `ipc`.
Given a seed and its inputs it draws one image, often with a normal map, and
reports outputs such as points, rectangles and circles, all deterministic: the
same program, seed and inputs give the same bytes on every platform. This crate
runs the official runtime inside a Bevy app:

- `.iprop` files load through the `AssetServer` and hot-reload;
- an `IpropSprite` draws a program on a 2D sprite, on Bevy's compute task pool;
- with the `pbr` feature, an `IpropQuad` draws it on a lit 3D quad whose
  normal map Bevy's lights shade;
- the engine-free `runtime` module generates images directly.

| bevy_infinite_props | Bevy | Infinite Props runtime     | Reads `.iprop` from |
| ------------------- | ---- | -------------------------- | ------------------- |
| 1.0, 1.1            | 0.20 | 1.1.0 (C API 0.7, ABI 0.5) | `ipc` 1.0 and 1.1   |
| 2.0                 | 0.20 | 2.0.0 (C API 0.8, ABI 0.6) | `ipc` 1.0 to 2.0    |
| 2.1                 | 0.20 | 2.1.1 (C API 0.9, ABI 0.6) | `ipc` 1.0 to 2.1    |

## Installing

```sh
cargo add bevy_infinite_props
```

The runtime is C++20. Its sources are part of the `infinite_props` crate, which
this crate depends on, and Cargo compiles
them with the system's C++ compiler (GCC, Clang or MSVC), so a C++ toolchain
must be installed. zlib comes from [`libz-sys`](https://crates.io/crates/libz-sys).
The runtime is always built optimized, so props generate quickly in debug
builds too.

## Sprites

```rust,no_run
use bevy::prelude::*;
use bevy_infinite_props::prelude::*;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, IpropPlugin::default()))
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(Camera2d);
    let request = Request::seed(7).input("gem", InputValue::rgb(220, 70, 90));
    commands.spawn((
        IpropSprite::new(assets.load("props/relief.iprop"), request),
        Transform::from_scale(Vec3::splat(4.0)),
    ));
}
```

An `IpropSprite` generates when it is added, whenever it changes and whenever
its program reloads. Until a generation finishes, the entity keeps its previous
image. A newer request cancels the one still running, and so does removing the
`IpropSprite` or the entity. Then:

- `IpropGenerated` holds the image and normal map handles, the outputs, the
  resources of part outputs, the counters, the size and the origin;
- or `IpropFailed` holds the error (and a warning is logged). The previous
  image stays, and changing the request tries again.

Change `request` to draw another variant:

```rust,no_run
# use bevy::prelude::*;
# use bevy_infinite_props::prelude::*;
fn reroll(keys: Res<ButtonInput<KeyCode>>, mut sprites: Query<&mut IpropSprite>) {
    if keys.just_pressed(KeyCode::Space) {
        for mut sprite in &mut sprites {
            sprite.request.seed += 1;
        }
    }
}
```

### Outputs

Outputs are in image pixels from the upper left corner, +Y down, as the program
wrote them. `IpropGenerated::local` maps a pixel into the entity's local space,
so a child can sit exactly on a point the prop reports:

```rust,no_run
# use bevy::prelude::*;
# use bevy_infinite_props::prelude::*;
fn attach(mut commands: Commands, props: Query<(Entity, &IpropGenerated), Changed<IpropGenerated>>) {
    for (entity, generated) in &props {
        if let Some(point) = generated.output("handle").and_then(|output| output.point()) {
            let at = generated.local(point);
            commands.spawn((Transform::from_translation(at.extend(1.0)), ChildOf(entity)));
        }
    }
}
```

Outputs of parts are there too, with their owner, and part outputs carry the
parts' placements and the geometry and raster resources they refer to.

## Lit quads (feature `pbr`)

Bevy has no lighting for 2D sprites. With the `pbr` feature, an `IpropQuad`
draws the prop on a quad in the XY plane facing +Z, with a `StandardMaterial`
that wears its image and normal map. When the program publishes no normal map,
one is derived from the image (`Request::derive_normal` sets how).

```toml
bevy_infinite_props = { version = "2", features = ["pbr"] }
```

```rust,ignore
commands.spawn((
    IpropQuad::new(assets.load("props/relief.iprop"), Request::seed(3))
        .with_pixels_per_unit(16.0),
    Transform::from_xyz(0.0, 2.0, 0.0),
));
commands.spawn((PointLight::default(), Transform::from_xyz(-4.0, 6.0, 8.0)));
```

## Without the engine

`bevy_infinite_props::runtime` is the runtime with a safe Rust API and no Bevy
types. It is the [`infinite_props`](https://crates.io/crates/infinite_props) crate,
re-exported; a tool or another engine can depend on that crate alone:

```rust,no_run
use bevy_infinite_props::runtime::{InputValue, Program, Request};

let program = Program::load(&std::fs::read("relief.iprop")?)?;
let prop = program.generate(&Request::seed(42).input("stone", InputValue::rgb(120, 110, 100)))?;
println!("{}x{} pixels, {} outputs", prop.width, prop.height, prop.outputs.len());
# Ok::<(), Box<dyn std::error::Error>>(())
```

`color_image` and `data_image` turn its images into Bevy `Image`s for games
that place props themselves.

## Mesh regions

A program that enables `mesh_regions` paints the named regions of a mesh: each
`draw(region)` draws on a canvas of its own, which the runtime maps into the
image through the region's triangles. The image, with its maps, is then the
atlas the mesh's UVs address. `Program::mesh` lists the regions and regional
draws a program declares, and `Request::mesh` supplies the mesh:

```rust,no_run
use bevy_infinite_props::runtime::{HostMesh, HostMeshTriangle, Program, Request};

let program = Program::load(&std::fs::read("bottle.iprop")?)?;
// One triangle: the upper left half of the image and of the canvas of `label`.
let corners = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
let label = HostMeshTriangle { index: 0, uvs: corners };
let mesh = HostMesh::new(vec![0, 1, 2], corners.to_vec()).region("label", vec![label]);
let atlas = program.generate(&Request::seed(7).mesh(mesh))?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

A mesh has three indices per triangle and one UV per index, in index order. A
Bevy `Mesh` has one UV per vertex, so look each index up in its
`ATTRIBUTE_UV_0`. `[0, 0]` is the upper left corner of an image and `v` grows
downward, as in Bevy. `color_image` and `data_image` turn the atlas and its
maps into `Image`s for the material of your own mesh.

## Conventions

- **Images** are `Rgba8UnormSrgb` with straight alpha. The plugin samples them
  with nearest filtering for crisp pixels; `IpropPlugin::with_sampler` changes
  that.
- **Normal maps** are linear `Rgba8Unorm`: red is X to the right, green Y up,
  blue Z toward the viewer. That is Bevy's own convention, so
  `flip_normal_map_y` stays off.
- **Placement.** A program's origin is where the prop stands. A sprite is
  anchored there, one image pixel per world unit; a quad puts it at the
  entity's translation, `pixels_per_unit` pixels per world unit (16 by
  default).
- **Determinism.** The runtime is compiled with the same floating-point rules
  as the official release (`-ffp-contract=off`, MSVC `/fp:strict`). This
  crate's tests check that its output matches the official 2.1.1 tools bit for
  bit, and that a program compiled by `ipc` 1.1 keeps what the 1.1.0 tools drew,
  on Linux, macOS and Windows.

## Threads and limits

Generation runs on Bevy's `AsyncComputeTaskPool`. Different programs generate in
parallel. One program generates one request at a time, as the runtime requires,
so many sprites of the same program queue behind each other. They are small, so
this is rarely felt.

Nothing limits how long a program runs. A request may have a timeout and a
cancellation token, `Request::timeout` and `cancellation`; either stops the
generation with `reason::CANCELLED`.

## Platforms

Linux, macOS and Windows, which CI tests. Web (`wasm32`) and mobile targets
are not supported yet.

## Versioning

2.x supports Bevy 0.20 with the Infinite Props 2.0 and 2.1 runtimes; 1.x had the
1.1 runtime. A newer runtime that only adds to what this crate offers, as 2.1
added mesh regions, comes in a minor version. A runtime that takes something
away, as 2.0 took fuel and the work limit, and a newer Bevy are major versions.
Both major versions link the same native library (`links = "iprop"`), so one
build holds only one of them.

## Licence

The [Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/) (`LICENSE`), like the runtime it contains
(`infinite_props/vendor/infinite-props`, from Infinite Props 2.1.1). Your own programs, the
`.iprop` files compiled from them and everything they generate are yours.
