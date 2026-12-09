//! Compiles the vendored Infinite Props runtime and C API (vendor/infinite-props)
//! into one static library, with the flags the upstream CMake build uses for
//! bit-exact results.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=vendor/infinite-props");
    println!("cargo:rerun-if-env-changed=DOCS_RS");

    // docs.rs only documents the crate: nothing links, so nothing is compiled.
    if env::var_os("DOCS_RS").is_some() {
        return;
    }

    let root =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let vendor = root.join("vendor/infinite-props");
    let runtime = vendor.join("runtime");
    let capi = vendor.join("backends/capi");

    let mut sources = Vec::new();
    collect_sources(&runtime, &mut sources);
    collect_sources(&capi, &mut sources);
    sources.sort();
    assert!(
        !sources.is_empty(),
        "vendor/infinite-props holds no sources"
    );

    let target = env::var("TARGET").expect("cargo sets TARGET");
    let msvc = target.contains("msvc");

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++20")
        .files(&sources)
        .include(&runtime)
        .include(&capi)
        .define("IPROP_CAPI_STATIC", None)
        .define("IPROP_CAPI_BUILD", None)
        .define("NDEBUG", None)
        .warnings(false);
    if let Some(zlib) = env::var_os("DEP_Z_INCLUDE") {
        build.include(zlib);
    }
    if msvc {
        // cmake/CompilerWarnings.cmake: strict IEEE floats and the standard
        // conformance mode the runtime is written against.
        build
            .flag("/fp:strict")
            .flag("/permissive-")
            .flag("/utf-8")
            .flag("/EHsc")
            .define("_CRT_SECURE_NO_WARNINGS", None);
    } else {
        // Spec section 13.2: no fused multiply-add, so f32 results are
        // bit-reproducible on every platform.
        build.flag("-ffp-contract=off");
    }
    // Generation must not crawl in a debug build of a game.
    if matches!(env::var("OPT_LEVEL").as_deref(), Ok("0") | Ok("1")) {
        build.opt_level(2);
    }
    build.compile("iprop");
}

fn collect_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|error| panic!("cannot read {}: {error}", dir.display()));
    for entry in entries {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            collect_sources(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "cpp") {
            out.push(path);
        }
    }
}
