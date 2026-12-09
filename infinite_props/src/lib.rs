//! The Infinite Props runtime for Rust, without an engine: load a compiled program
//! (`.iprop`), then generate it from a seed and inputs.
//!
//! A [`Program`] draws one RGBA8 image with its normal map, when it has one,
//! and its outputs: points, rectangles and circles in pixels, and the typed
//! part outputs with the resources they refer to. Every result is an owned
//! copy; nothing borrowed from the native library outlives the call that made
//! it.
//!
//! This is the runtime of Infinite Props 1.1.0 (C API 0.7, ABI 0.5), compiled
//! from source into this crate. It reads every `.iprop` file the 1.0 and 1.1
//! compilers write.

#![warn(missing_docs)]

// The runtime inflates compressed programs with zlib.
use libz_sys as _;

mod ffi;
mod runtime;

pub use runtime::*;
