//! The runtime against the shared host-binding fixtures of Infinite Props
//! 2.1.2, rendered by the release's own ipc and ipgen (scripts/fixtures.sh).
//! The assertions follow the Python binding's tests, so this crate answers
//! exactly as every other binding does.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use infinite_props::{
    self as runtime, Cancellation, DeclaredImage, DerivedNormal, Generated, HostMesh,
    HostMeshTriangle, ImageKind, ImageSource, InputValue, OutputKind, Program, Request,
    ResourceKind, reason, stage, status,
};
use serde_json::{Value, json};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn bytes(name: &str) -> Vec<u8> {
    std::fs::read(fixtures().join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn load(name: &str) -> Program {
    Program::load(&bytes(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

#[test]
fn the_library_is_infinite_props_2_1_0() {
    let library = runtime::library();
    assert_eq!(library.product, [2, 1, 2]);
    assert_eq!(library.api, [0, 9]);
    assert_eq!(library.abi, [0, 6]);
    // Cancellation, auxiliary images, derived normal maps, material maps and
    // mesh regions.
    for bit in [20, 21, 22, 23, 24] {
        assert_ne!(library.capabilities & (1 << bit), 0, "capability bit {bit}");
    }
}

// Every check of bindings.iprop against what ipgen printed for it in `dir`.
fn matches_the_cli(dir: &Path) {
    let read = |name: &str| {
        std::fs::read(dir.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
    };
    let program = Program::load(&read("bindings.iprop")).unwrap();
    let info = program.info();
    assert_eq!((info.width, info.height, info.origin[0]), (8, 4, 2.0));
    assert_eq!(info.emission, None);
    let names: Vec<&str> = program
        .inputs()
        .iter()
        .map(|input| input.name.as_str())
        .collect();
    assert_eq!(names, ["tint", "amount", "offset"]);
    assert_eq!(
        program.input("amount").unwrap().default,
        InputValue::F32(0.5)
    );
    assert_eq!(
        program.input("tint").unwrap().default,
        InputValue::Color([0xaa, 0xbb, 0xcc, 0xff])
    );
    assert_eq!(program.input("offset").unwrap().default, InputValue::U32(3));

    let request = Request::seed(0xffff_ffff)
        .input("tint", InputValue::rgb(18, 52, 86))
        .input("amount", InputValue::F32(-0.0))
        .input("offset", InputValue::i32(-7));
    let result = program.generate(&request).unwrap();
    assert_eq!(result.rgba, read("bindings.rgba"));
    assert_eq!((result.width, result.height), (8, 4));

    // Every output, bit for bit, as ipgen --float-bits printed them.
    let cli: Value = serde_json::from_slice(&read("bindings.json")).unwrap();
    let expected = cli["outputs"].as_array().unwrap();
    assert_eq!(result.outputs.len(), expected.len());
    for (output, expected) in result.outputs.iter().zip(expected) {
        assert_eq!(output.name, expected["name"].as_str().unwrap());
        let kind = match output.kind {
            OutputKind::Point => "point",
            OutputKind::Rect => "rect",
            OutputKind::Circle => "circle",
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(kind, expected["kind"].as_str().unwrap());
        assert_eq!(output.list, expected["list"].as_bool().unwrap());
        let keys: &[&str] = match output.kind {
            OutputKind::Point => &["x", "y"],
            OutputKind::Rect => &["x", "y", "w", "h"],
            _ => &["x", "y", "r"],
        };
        let values: Vec<u32> = expected["values"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|element| keys.iter().map(|key| element[key].as_u64().unwrap() as u32))
            .collect();
        assert_eq!(bits(&output.values), values, "{}", output.name);
        assert_eq!(output.count as usize, output.elements().count());
    }
    assert_eq!(
        bits(&result.output("anchor").unwrap().values),
        [0x8000_0000, 0xc0e0_0000]
    );
    assert_eq!(
        result.output("box").unwrap().rect(),
        Some([1.0, 2.0, 3.0, 4.0])
    );
    assert_eq!(
        result.output("zone").unwrap().circle(),
        Some([2.0, 1.0, 0.5])
    );
    assert_eq!(result.output("marks").unwrap().count, 2);
    assert_eq!(result.output("unset").unwrap().count, 0);
    assert_eq!(result.output("unset").unwrap().point(), None);
    assert_eq!(result.stats.image_byte_count, 128);
    assert!(result.images.is_empty() && result.resources.is_empty());

    assert_ne!(
        program.generate(&Request::seed(0)).unwrap().rgba,
        result.rgba
    );
    let large = program.generate(&Request::seed(0).size(16, 8)).unwrap();
    assert_eq!((large.width, large.height, large.rgba.len()), (16, 8, 512));

    for (name, value, code) in [
        ("missing", InputValue::U32(0), reason::UNKNOWN_PARAMETER),
        ("tint", InputValue::F32(1.0), reason::UNIFORM_TYPE),
    ] {
        let error = program
            .generate(&Request::seed(0).input(name, value))
            .unwrap_err();
        assert_eq!(
            (error.status, error.reason, error.stage),
            (status::ARGUMENT, code, stage::ARGUMENTS)
        );
    }

    // The result owns its data after the program is gone.
    drop(program);
    assert_eq!(result.rgba.len(), 128);
}

#[test]
fn generation_matches_the_cli() {
    matches_the_cli(&fixtures());
}

// A program compiled by ipc 1.1 keeps the image, outputs and random streams
// that the 1.1.0 tools printed for it.
#[test]
fn a_program_compiled_by_1_1_matches_its_cli() {
    matches_the_cli(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compiled-by-1.1"));
}

#[test]
fn material_maps_match_the_cli() {
    let program = load("binding-maps.iprop");
    let result = program.generate(&Request::seed(5)).unwrap();
    assert_eq!(result.rgba, bytes("binding-maps.rgba"));
    let kinds = [
        (ImageKind::Normal, "normal"),
        (ImageKind::Roughness, "roughness"),
        (ImageKind::Metallic, "metallic"),
        (ImageKind::Ao, "ao"),
        (ImageKind::Emission, "emission"),
        (ImageKind::Transmission, "transmission"),
        (ImageKind::Subsurface, "subsurface"),
        (ImageKind::Thickness, "thickness"),
        (ImageKind::Clearcoat, "clearcoat"),
        (ImageKind::ClearcoatRoughness, "clearcoat_roughness"),
        (ImageKind::Specular, "specular"),
        (ImageKind::Anisotropy, "anisotropy"),
    ];
    // One image of every kind, in kind order, each with ipgen's bytes.
    let published: Vec<ImageKind> = result.images.iter().map(|image| image.kind).collect();
    assert_eq!(published, kinds.map(|(kind, _)| kind));
    for (image, (_, name)) in result.images.iter().zip(kinds) {
        assert_eq!(
            image.rgba,
            bytes(&format!("binding-maps.{name}.rgba")),
            "{name}"
        );
        assert_eq!(
            (image.width, image.height),
            (result.width, result.height),
            "{name}"
        );
    }
}

#[test]
fn one_program_from_many_threads_gives_the_same_bytes() {
    let program = Arc::new(load("bindings.iprop"));
    let expected = program.generate(&Request::seed(17)).unwrap();
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let program = Arc::clone(&program);
            std::thread::spawn(move || {
                (0..5)
                    .map(|_| program.generate(&Request::seed(17)).unwrap())
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    for thread in threads {
        for result in thread.join().unwrap() {
            assert_eq!(result, expected);
        }
    }
}

#[test]
fn unicode_names_and_a_located_trap() {
    let program = load("binding-unicode.iprop");
    assert_eq!(program.inputs()[0].name, "pł\0suffix");
    let result = program
        .generate(&Request::seed(0).input("pł\0suffix", InputValue::rgb(18, 52, 86)))
        .unwrap();
    assert_eq!(result.rgba, [18, 52, 86, 255]);
    let result = program
        .generate(
            &Request::seed(0)
                .input("é", InputValue::F32(1.0))
                .input("e\u{301}", InputValue::F32(2.0)),
        )
        .unwrap();
    assert_eq!(result.output("anchor").unwrap().point(), Some([1.0, 2.0]));
    let error = program
        .generate(&Request::seed(0).input("pł\0suffix\0extra", InputValue::rgb(0, 0, 0)))
        .unwrap_err();
    assert_eq!(error.reason, reason::UNKNOWN_PARAMETER);

    let program = load("binding-trap.iprop");
    let error = program.generate(&Request::seed(0)).unwrap_err();
    assert_eq!(
        (error.status, error.reason, error.stage),
        (status::TRAP, reason::DIVIDE_BY_ZERO, stage::EXECUTE)
    );
    assert!(error.debug_line.is_some_and(|line| line > 0), "{error:?}");
    assert!(error.function.is_some() && error.pc.is_some());
    assert!(!error.message.is_empty());
    let result = program
        .generate(&Request::seed(0).input("divisor", InputValue::i32(1)))
        .unwrap();
    assert_eq!(result.output("value").unwrap().point(), Some([1.0, 0.0]));
}

#[test]
fn exact_names_bits_and_empty_slots() {
    let result = load("backend-raw-values.iprop")
        .generate(&Request::seed(0))
        .unwrap();
    let owners: Vec<u32> = result.outputs.iter().map(|output| output.owner).collect();
    assert_eq!(owners, [0, 0, 0, 2, 2, 2]);
    let names: Vec<&str> = result.outputs[..3]
        .iter()
        .map(|output| output.name.as_str())
        .collect();
    assert_eq!(names, ["pł\0suffix", "", "\0c\0\0"]);
    let values: Vec<u32> = result.outputs[..3]
        .iter()
        .flat_map(|output| bits(&output.values))
        .collect();
    assert_eq!(
        values,
        [
            0x8000_0000,
            1,
            0x7fc1_2345,
            0xff80_0000,
            0x7f80_0000,
            0xffc1_2345,
            0x8000_0001,
            0x3f80_0000,
            0x8000_0000
        ]
    );
    assert!(result.outputs[3..].iter().all(|output| output.count == 0));

    let result = load("backend-empty-values.iprop")
        .generate(&Request::seed(0))
        .unwrap();
    assert!(
        result
            .outputs
            .iter()
            .all(|output| output.count == 0 && output.values.is_empty())
    );

    // Names that normalize alike stay distinct.
    let result = load("backend-normalized-names.iprop")
        .generate(&Request::seed(0))
        .unwrap();
    let names: Vec<&str> = result
        .outputs
        .iter()
        .map(|output| output.name.as_str())
        .collect();
    assert!(
        names.contains(&"é") && names.contains(&"e\u{301}"),
        "{names:?}"
    );
}

#[test]
fn invalid_files_fail_as_format_errors() {
    for data in [&b""[..], b"not a program", &bytes("bindings.iprop")[..20]] {
        let error = Program::load(data).unwrap_err();
        assert_eq!(error.status, status::FORMAT, "{error}");
    }
}

#[test]
fn an_authored_normal_map_matches_the_cli() {
    let program = load("binding-normal.iprop");
    let declared: Vec<(u32, ImageKind, &str)> = program
        .images()
        .iter()
        .map(
            |DeclaredImage {
                 index, kind, name, ..
             }| (*index, *kind, name.as_str()),
        )
        .collect();
    assert_eq!(declared, [(0, ImageKind::Normal, "relief")]);
    let result = program.generate(&Request::seed(5)).unwrap();
    assert_eq!(result.rgba, bytes("binding-normal.rgba"));
    assert_eq!(result.images.len(), 1);
    let normal = result.normal().unwrap();
    assert_eq!(
        (
            normal.index,
            normal.kind,
            normal.source,
            normal.name.as_str()
        ),
        (0, ImageKind::Normal, ImageSource::Authored, "relief")
    );
    assert_eq!((normal.width, normal.height), (8, 4));
    assert_eq!(normal.rgba, bytes("binding-normal.normal.rgba"));
    assert!(normal.rgba.chunks(4).all(|pixel| pixel[3] == 255));

    assert_ne!(
        program
            .generate(&Request::seed(6))
            .unwrap()
            .normal()
            .unwrap()
            .rgba,
        normal.rgba
    );
    let scaled = program.generate(&Request::seed(5).size(16, 8)).unwrap();
    let scaled = scaled.normal().unwrap();
    assert_eq!(
        (scaled.width, scaled.height, scaled.rgba.len()),
        (16, 8, 512)
    );
    // The program's own map wins over a derive request.
    let derived = program
        .generate(&Request::seed(5).derive_normal(DerivedNormal::default()))
        .unwrap();
    assert_eq!(derived.images, result.images);
    let derived = program
        .generate(&Request::seed(5).derive_normal(DerivedNormal::new(9.0, 0.0, 0.0)))
        .unwrap();
    assert_eq!(derived.normal(), result.normal());
}

#[test]
fn a_derived_normal_map_is_opt_in() {
    let program = load("bindings.iprop");
    assert!(program.images().is_empty());
    let plain = program.generate(&Request::seed(5)).unwrap();
    assert!(plain.normal().is_none());
    for (settings, name) in [
        (DerivedNormal::default(), "bindings-derived"),
        (
            DerivedNormal::new(2.0, 0.5, 0.25),
            "bindings-derived-custom",
        ),
    ] {
        let result = program
            .generate(&Request::seed(5).derive_normal(settings))
            .unwrap();
        let normal = result.normal().unwrap();
        assert_eq!(
            (normal.kind, normal.source, normal.name.as_str()),
            (ImageKind::Normal, ImageSource::Derived, "normal")
        );
        assert_eq!(normal.rgba, bytes(&format!("{name}.normal.rgba")));
        assert_eq!((normal.width, normal.height), (8, 4));
        // The image and outputs stay.
        assert_eq!(
            (&result.rgba, &result.outputs),
            (&plain.rgba, &plain.outputs)
        );
    }

    for settings in [
        DerivedNormal::new(-1.0, 0.0, 0.0),
        DerivedNormal::new(f32::INFINITY, 0.0, 0.0),
        DerivedNormal::new(0.0, 64.5, 0.0),
        DerivedNormal::new(0.0, -0.5, 0.0),
        DerivedNormal::new(0.0, 0.0, 1.5),
        DerivedNormal::new(0.0, 0.0, f32::NAN),
    ] {
        let error = program
            .generate(&Request::seed(5).derive_normal(settings))
            .unwrap_err();
        assert_eq!(
            (error.status, error.stage),
            (status::ARGUMENT, stage::ARGUMENTS),
            "{settings:?}"
        );
        assert!(error.message.contains("out of range"), "{error}");
    }
}

// The observation of the Python binding's part-output test, field for field.
fn observe(result: &Generated) -> Value {
    let point = |p: [f32; 2]| json!([p[0].to_bits(), p[1].to_bits()]);
    let outputs: Vec<Value> = result
        .outputs
        .iter()
        .enumerate()
        .map(|(index, slot)| {
            assert_eq!(slot.index as usize, index);
            let stride = slot.kind.stride();
            assert_eq!(slot.count as usize, slot.values.len().checked_div(stride).unwrap_or(slot.parts.len()));
            let parts: Vec<Value> = slot
                .parts
                .iter()
                .map(|p| {
                    assert!(result.resource(p.shape_resource).is_some());
                    assert!(p.texture_resource == 0 || result.resource(p.texture_resource).is_some());
                    json!({
                        "slot": p.output_index, "entry": p.element_index, "id": p.id, "source_id": p.source_id,
                        "shape": [p.shape_kind, p.shape_resource, p.region_index],
                        "appearance": [p.appearance_kind, p.texture_resource, p.tint[0], p.tint[1], p.tint[2], p.tint[3]],
                        "source_mapping": [p.source_d4, p.source_origin[0], p.source_origin[1]],
                        "texture_mapping": [p.texture_d4, p.texture_origin[0], p.texture_origin[1]],
                        "transform": [p.d4, p.translation[0], p.translation[1]],
                        "source_scale": point(p.source_scale), "target_scale": point(p.target_scale),
                        "anchor": point(p.source_anchor), "center": point(p.center),
                        "bounds_origin": point(p.bounds_origin), "bounds_size": point(p.bounds_size),
                    })
                })
                .collect();
            let values: Vec<Value> = slot.elements().map(|element| json!(bits(element))).collect();
            let kind = match slot.kind {
                OutputKind::Point => 0,
                OutputKind::Rect => 1,
                OutputKind::Circle => 2,
                _ => 3,
            };
            json!({"name": slot.name, "owner": slot.owner, "kind": kind, "list": slot.list, "values": values, "parts": parts})
        })
        .collect();
    let resources: Vec<Value> = result
        .resources
        .iter()
        .enumerate()
        .map(|(index, resource)| {
            assert_eq!(resource.id as usize, index + 1);
            match resource.kind {
                ResourceKind::Raster => {
                    assert!(resource.rings.is_empty() && resource.regions.is_empty());
                    json!({"kind": "raster", "format": resource.pixel_format, "size": [resource.width, resource.height],
                        "scale": point(resource.scale), "stride": resource.row_stride, "bytes": resource.data})
                }
                _ => {
                    assert!(resource.data.is_empty());
                    let rings: Vec<Value> = resource
                        .rings
                        .iter()
                        .map(|ring| {
                            let vertices: Vec<Value> = ring.vertices.iter().map(|&v| point(v)).collect();
                            json!({"parent": ring.parent.unwrap_or(u32::MAX), "hole": ring.hole, "vertices": vertices})
                        })
                        .collect();
                    let regions: Vec<Value> = resource
                        .regions
                        .iter()
                        .map(|region| {
                            json!({"outer": region.outer_ring, "holes": region.holes, "source_id": region.source_id,
                                "area": region.area.to_bits(), "center": point(region.center),
                                "bounds_origin": point(region.bounds_origin), "bounds_size": point(region.bounds_size)})
                        })
                        .collect();
                    json!({"kind": "geometry", "vertex_count": resource.vertex_count, "edge_count": resource.edge_count,
                        "rings": rings, "regions": regions})
                }
            }
        })
        .collect();
    json!({"schema": 1, "size": [result.width, result.height], "rgba": result.rgba, "outputs": outputs, "resources": resources})
}

struct PartCase {
    name: String,
    directory: PathBuf,
    seed: u32,
    size: [u32; 2],
}

fn part_cases() -> Vec<PartCase> {
    let manifest: Value = serde_json::from_slice(&bytes("part-bindings.json")).unwrap();
    let cases: Vec<PartCase> = manifest
        .as_array()
        .unwrap()
        .iter()
        .map(|case| PartCase {
            name: case["name"].as_str().unwrap().to_owned(),
            directory: fixtures().join(case["directory"].as_str().unwrap()),
            seed: case["seed"].as_u64().unwrap() as u32,
            size: [
                case["size"][0].as_u64().unwrap() as u32,
                case["size"][1].as_u64().unwrap() as u32,
            ],
        })
        .collect();
    assert_eq!(cases.len(), 23);
    cases
}

#[test]
fn part_outputs_match_the_cpp_and_c_api_reference() {
    for case in part_cases() {
        let expected: Value =
            serde_json::from_slice(&std::fs::read(case.directory.join("expected.json")).unwrap())
                .unwrap();
        let program =
            Program::load(&std::fs::read(case.directory.join("root.iprop")).unwrap()).unwrap();
        let request = Request::seed(case.seed).size(case.size[0], case.size[1]);
        let result = program.generate(&request).unwrap();
        assert!(observe(&result) == expected, "{}", case.name);
        program
            .generate(&Request::seed(case.seed ^ 0xffff_ffff).size(case.size[0], case.size[1]))
            .unwrap();
        drop(program);
        assert!(
            observe(&result) == expected,
            "{}: the result owns its resources",
            case.name
        );
        assert_eq!(
            result.stats.output_element_count,
            result
                .outputs
                .iter()
                .map(|output| u64::from(output.count))
                .sum::<u64>()
        );
        assert!(result.resource(0).is_none());
        assert!(result.resource(result.resources.len() as u32 + 1).is_none());
    }
}

#[test]
fn a_timeout_keeps_results_exact_or_cancels() {
    for case in part_cases() {
        let program =
            Program::load(&std::fs::read(case.directory.join("root.iprop")).unwrap()).unwrap();
        let request = Request::seed(case.seed).size(case.size[0], case.size[1]);
        let reference = program.generate(&request).unwrap();
        let timed = program
            .generate(&request.clone().timeout(Duration::from_secs(60)))
            .unwrap();
        assert!(observe(&timed) == observe(&reference), "{}", case.name);
        // The runtime polls when the generation starts, so a timeout that has
        // passed cancels before the program runs.
        let error = program
            .generate(&request.clone().timeout(Duration::ZERO))
            .unwrap_err();
        assert_eq!(
            (error.reason, error.stage),
            (reason::CANCELLED, stage::EXECUTE),
            "{}",
            case.name
        );
        assert!(observe(&program.generate(&request).unwrap()) == observe(&reference));
    }
}

#[test]
fn a_timeout_stops_a_long_generation() {
    let program = load("execution-slow.iprop");
    let start = Instant::now();
    let error = program
        .generate(&Request::seed(0).timeout(Duration::from_millis(20)))
        .unwrap_err();
    assert_eq!(
        (error.reason, error.stage),
        (reason::CANCELLED, stage::EXECUTE)
    );
    assert!(error.pc.is_some(), "cancelled inside the running scan");
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_token_cancels_from_another_thread() {
    let program = load("execution-slow.iprop");
    let token = Cancellation::new();
    assert!(!token.is_cancelled());
    let remote = token.clone();
    let canceller = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(10));
        remote.cancel();
    });
    // The timeout only keeps a broken token from hanging the test: it would
    // stop the scan after a minute, and the elapsed time would show it.
    let start = Instant::now();
    let error = program
        .generate(
            &Request::seed(0)
                .timeout(Duration::from_secs(60))
                .cancellation(token.clone()),
        )
        .unwrap_err();
    assert!(
        start.elapsed() < Duration::from_secs(30),
        "the token did not stop the scan"
    );
    canceller.join().unwrap();
    assert_eq!(
        (error.reason, error.stage),
        (reason::CANCELLED, stage::EXECUTE)
    );
    assert!(error.pc.is_some(), "cancelled inside the running scan");
    assert!(token.is_cancelled());
    token.cancel();
    let quick = Request::seed(0).input("enabled", InputValue::i32(0));
    for _ in 0..32 {
        let error = program
            .generate(&quick.clone().cancellation(token.clone()))
            .unwrap_err();
        assert_eq!(error.reason, reason::CANCELLED);
    }
    let reference = program.generate(&quick).unwrap();
    assert_eq!(reference.width, 1);
    drop(token);
    assert_eq!(program.generate(&quick).unwrap().rgba, reference.rgba);
}

// A region's whole canvas on two triangles.
const CANVAS: [[[f32; 2]; 3]; 2] = [
    [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
    [[0.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
];

// The image UVs of two triangles over u in [x0, x1].
fn quad(x0: f32, x1: f32) -> [[f32; 2]; 6] {
    [
        [x0, 0.0],
        [x1, 0.0],
        [x1, 1.0],
        [x0, 0.0],
        [x1, 1.0],
        [x0, 1.0],
    ]
}

// The mesh of binding-mesh.ips: `left` on the left half of the image and
// `right` over `right`, each of the named regions on a quad of its own.
fn host_mesh(regions: &[&str], right: [f32; 2]) -> HostMesh {
    let uvs = [quad(0.0, 0.5), quad(right[0], right[1])].concat();
    let mut mesh = HostMesh::new((0..12).collect(), uvs);
    for (first, name) in [(0, "left"), (2, "right")] {
        if regions.contains(&name) {
            let triangles = [0, 1].map(|at| HostMeshTriangle {
                index: first + at,
                uvs: CANVAS[at as usize],
            });
            mesh = mesh.region(name, triangles.to_vec());
        }
    }
    mesh
}

#[test]
fn the_mesh_contract_lists_regions_and_draws_in_source_order() {
    let program = load("binding-mesh.iprop");
    let contract = program.mesh().unwrap();
    let regions: Vec<(&str, bool)> = contract
        .regions
        .iter()
        .map(|region| (region.name.as_str(), region.optional))
        .collect();
    assert_eq!(regions, [("left", false), ("right", true)]);
    let draws: Vec<(u32, Option<[u32; 2]>)> = contract
        .draws
        .iter()
        .map(|draw| (draw.region, draw.size))
        .collect();
    assert_eq!(draws, [(0, None), (1, Some([2, 2]))]);
    assert_eq!(load("bindings.iprop").mesh(), None);
}

// ipgen takes no host mesh, so the pixels are pinned as every binding pins
// them: the left half red with a roughness of 0x40, the right half green with
// the roughness background.
#[test]
fn each_region_paints_its_half_of_the_image_and_the_map() {
    let program = load("binding-mesh.iprop");
    let whole = Request::seed(3).mesh(host_mesh(&["left", "right"], [0.5, 1.0]));
    let result = program.generate(&whole).unwrap();
    assert_eq!((result.width, result.height), (8, 4));
    let rough = result
        .images
        .iter()
        .find(|image| image.kind == ImageKind::Roughness)
        .unwrap();
    let pixels = result.rgba.as_chunks::<4>().0.iter();
    for (at, (pixel, roughness)) in pixels.zip(rough.rgba.as_chunks::<4>().0).enumerate() {
        let (red, green) = ([255, 0, 0, 255], [0, 255, 0, 255]);
        let (dull, background) = ([0x40, 0x40, 0x40, 255], [255; 4]);
        let left = at % 8 < 4;
        assert_eq!(*pixel, if left { red } else { green }, "pixel {at}");
        assert_eq!(*roughness, if left { dull } else { background }, "map {at}");
    }

    // Without the optional region its half stays empty.
    let half = Request::seed(0)
        .mesh(host_mesh(&["left"], [0.5, 1.0]))
        .derive_normal(DerivedNormal::default());
    let half = program.generate(&half).unwrap();
    assert_eq!((half.rgba[3], half.rgba[(8 + 6) * 4 + 3]), (255, 0));
    assert!(half.normal().is_some());
}

#[test]
fn mesh_errors_are_argument_errors() {
    let program = load("binding-mesh.iprop");
    let overlapping = host_mesh(&["left", "right"], [0.0, 0.5]);
    let short = HostMesh::new(vec![0, 1, 2], vec![[0.0, 0.0]]);
    for (request, message) in [
        (
            Request::seed(0),
            "mesh region 'left' is required but was not supplied",
        ),
        (
            Request::seed(0).mesh(overlapping),
            "cover the same atlas texel",
        ),
        (
            Request::seed(0).mesh(short),
            "a mesh needs one UV per index",
        ),
    ] {
        let error = program.generate(&request).unwrap_err();
        assert!(error.message.contains(message), "{error}");
        assert_eq!(
            (error.status, error.reason, error.stage),
            (status::ARGUMENT, reason::INVALID_ARGUMENT, stage::ARGUMENTS),
            "{message}"
        );
    }
    let mesh = host_mesh(&["left", "right"], [0.5, 1.0]);
    let error = load("bindings.iprop")
        .generate(&Request::seed(0).mesh(mesh))
        .unwrap_err();
    assert!(
        error.message.contains("does not enable mesh_regions"),
        "{error}"
    );
}
