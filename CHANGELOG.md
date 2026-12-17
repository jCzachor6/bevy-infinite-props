# Changelog

## 2.1.2 (2026-12-17)

Infinite Props 2.1.2 in Bevy 0.20, for both crates. Programs compiled by `ipc`
1.0 to 2.1.1 keep their images, outputs and random streams; a program whose
regional draw states `blend = surface.source_over` needs this version.

- The runtime of Infinite Props 2.1.2 (C API 0.9, ABI 0.6), checked bit for bit
  against the official 2.1.2 tools. A regional draw may state
  `blend = surface.source_over`, which lays its canvas over the image and keeps
  a translucent canvas's alpha over an empty image.

## 2.1.1 (2026-12-17)

Infinite Props 2.1.1 in Bevy 0.20, for both crates. Programs compiled by `ipc`
1.0 to 2.1.0 keep their images, outputs and random streams; a program whose
regional draw writes a normal or anisotropy map needs this version.

- The runtime of Infinite Props 2.1.1 (C API 0.9, ABI 0.6), checked bit for bit
  against the official 2.1.1 tools. A regional draw may write the normal and
  anisotropy maps, whose directions turn with each triangle of the region.

## 2.1.0 (2026-12-16)

Infinite Props 2.1 in Bevy 0.20, for both crates. Programs compiled by `ipc` 1.0
to 2.0 keep their images, outputs and random streams; a program that enables
mesh regions needs this version.

- The runtime of Infinite Props 2.1.0 (C API 0.9, ABI 0.6), checked bit for bit
  against the official 2.1.0 tools.
- Mesh regions. `Program::mesh` reports the regions and regional draws a
  program declares, as a `MeshContract`. `Request::mesh` supplies the
  `HostMesh` whose regions it paints; the image, with its maps, is then the
  atlas the mesh's UVs address.
- The examples and their props left the repository, and the examples the
  published `bevy_infinite_props` crate.

## 2.0.0 (2026-12-12)

Infinite Props 2.0 in Bevy 0.20, for both crates. Programs compiled by `ipc` 1.0
and 1.1 keep their images, outputs and random streams; programs compiled by 2.0
need this version.

- The runtime of Infinite Props 2.0.0 (C API 0.8, ABI 0.6), checked bit for bit
  against the official 2.0.0 tools.
- Nothing limits how long a program runs, as in the runtime itself. Fuel, the
  work limit and their counters are gone: `Limits::work_limit`,
  `Request::work_limit`, `DEFAULT_WORK_LIMIT`, the `fuel_*` and `work_*` fields
  of `Stats`, `ProgramInfo::fuel`, and the reasons `FUEL_EXHAUSTED`,
  `WORK_EXHAUSTED` and `DEADLINE_EXCEEDED`.
- `Request::timeout` stays. It now cancels the generation through the runtime's
  poll, so the error is `reason::CANCELLED`.
- `ImageKind` names the material maps a 2.0 program can publish beside its
  image: roughness, metallic, AO, emission, transmission, subsurface, thickness,
  clearcoat, clearcoat roughness, specular and anisotropy. They are in
  `Generated::images`; `IpropQuad` still uses only the normal map.
- Removing `IpropSprite` or `IpropQuad` while it generates cancels the
  generation, which used to run to its end.
- Both crates link the native library `iprop`, so a build cannot mix 1.x and
  2.x of them.

## 1.1.0 (2026-12-10)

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
