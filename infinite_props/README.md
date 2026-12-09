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
println!("{}x{} pixels, {} fuel", prop.width, prop.height, prop.stats.fuel_used);
# Ok::<(), Box<dyn std::error::Error>>(())
```

The image is `prop.rgba`: tight RGBA8 rows from the top, sRGB with straight alpha.

For Bevy, use [`bevy_infinite_props`](https://crates.io/crates/bevy_infinite_props), which
loads `.iprop` assets and draws them on sprites and lit quads. It re-exports this crate as
`bevy_infinite_props::runtime`.

## Building

The runtime is C++20 (Infinite Props 1.1.0: C API 0.7, ABI 0.5). Its sources are part of
this crate and Cargo compiles them with the system's C++ compiler (GCC, Clang or MSVC),
with the floating-point rules of the official release. zlib comes from
[`libz-sys`](https://crates.io/crates/libz-sys). The runtime is always built optimized.

Linux, macOS and Windows are tested. Web (`wasm32`) and mobile targets are not supported yet.

## Licence

The [Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/) (`LICENSE`), like the
runtime it contains (`vendor/infinite-props`). Your own programs, the `.iprop` files
compiled from them and everything they generate are yours.
