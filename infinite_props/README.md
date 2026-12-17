# infinite_props

The [Infinite Props](https://infiniteprops.dev) runtime for Rust, without an engine.
An Infinite Props program is a recipe written in `.ips` and compiled with `ipc` to one
`.iprop` file. Given a seed and its inputs it draws one image, often with a normal map,
and reports outputs such as points, rectangles and circles. The same program, seed and
inputs give the same bytes on every platform.

```rust,no_run
use infinite_props::{InputValue, Program, Request};

let program = Program::load(&std::fs::read("relief.iprop")?)?;
let prop = program.generate(&Request::seed(42).input("stone", InputValue::rgb(120, 110, 100)))?;
println!("{}x{} pixels, {} outputs", prop.width, prop.height, prop.outputs.len());
# Ok::<(), Box<dyn std::error::Error>>(())
```

The image is `prop.rgba`: tight RGBA8 rows from the top, sRGB with straight alpha.
`prop.images` holds the maps beside it, such as the normal map and the material maps,
by `ImageKind`. A generation runs until the program ends; `Request::timeout` and
`Request::cancellation` stop it earlier.

A program that enables mesh regions paints the named regions of a `HostMesh` given with
`Request::mesh`, and its image is the atlas the mesh's UVs address. `Program::mesh` lists
the regions and regional draws it declares.

For Bevy, use [`bevy_infinite_props`](https://crates.io/crates/bevy_infinite_props), which
loads `.iprop` assets and draws them on sprites and lit quads. It re-exports this crate as
`bevy_infinite_props::runtime`.

## Building

The runtime is C++20 (Infinite Props 2.1.1: C API 0.9, ABI 0.6). It reads programs
compiled by `ipc` 1.0 to 2.1. Its sources are part of
this crate and Cargo compiles them with the system's C++ compiler (GCC, Clang or MSVC),
with the floating-point rules of the official release. zlib comes from
[`libz-sys`](https://crates.io/crates/libz-sys). The runtime is always built optimized.

Linux, macOS and Windows are tested. Web (`wasm32`) and mobile targets are not supported yet.

## Licence

The [Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/) (`LICENSE`), like the
runtime it contains (`vendor/infinite-props`). Your own programs, the `.iprop` files
compiled from them and everything they generate are yours.
