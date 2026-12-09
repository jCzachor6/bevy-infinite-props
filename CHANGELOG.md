# Changelog

## 1.1.0 (unreleased)

- The engine-free runtime is now its own crate, `infinite_props` 1.1.0, in this
  repository. It has no Bevy dependency, so tools and other engines can use it.
- `bevy_infinite_props::runtime` is that crate, re-exported. Its items did not
  change.
- The vendored C++ sources, `links = "iprop"` and the build script moved to
  `infinite_props`.

## 1.0.0 (2026-12-09)

The first release: Infinite Props 1.1.0 in Bevy 0.20.

- The runtime of Infinite Props 1.1.0 (C API 0.7, ABI 0.5), compiled from
  source by Cargo with the release's floating-point rules, and checked bit for
  bit against the official 1.1.0 tools on Linux, macOS and Windows.
- `IpropProgram` assets with a loader for `.iprop` files and hot reload.
- `IpropSprite`: a program drawn on a 2D sprite on the compute task pool,
  anchored at its origin; a newer request cancels the running one.
- `IpropGenerated` with the image and normal map, outputs (part outputs and
  their resources included), fuel and work; `IpropFailed` with the error.
- Feature `pbr`: `IpropQuad`, a lit quad with a `StandardMaterial` and the
  program's normal map, or one derived from its image.
- The engine-free `runtime` module: load, inspect and generate programs, with
  work limits, timeouts and cancellation.
