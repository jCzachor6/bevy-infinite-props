//! The safe wrapper over the C API.

use std::ffi::{c_char, c_void};
use std::fmt;
use std::ptr::{self, NonNull};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::ffi;

// ---- errors ---------------------------------------------------------------------

/// The status of a failed call: the category of [`Error::status`].
pub mod status {
    /// Out of memory.
    pub const OUT_OF_MEMORY: u32 = 1;
    /// The bytes are not a valid `.iprop` file.
    pub const FORMAT: u32 = 2;
    /// The program trapped while it ran, or was cancelled.
    pub const TRAP: u32 = 3;
    /// A bad argument: an unknown input, a wrong type, a value out of range.
    pub const ARGUMENT: u32 = 4;
    /// An internal error of the runtime.
    pub const INTERNAL: u32 = 5;
    /// A feature this runtime does not support.
    pub const UNSUPPORTED: u32 = 6;
}

/// The stage a call failed in: [`Error::stage`].
pub mod stage {
    /// No stage.
    pub const NONE: u32 = 0;
    /// Reading the file.
    pub const LOAD: u32 = 1;
    /// Validating the program.
    pub const VALIDATE: u32 = 2;
    /// Checking the arguments of a call.
    pub const ARGUMENTS: u32 = 3;
    /// Running the program.
    pub const EXECUTE: u32 = 4;
}

/// Why a call failed: [`Error::reason`], the `IPROP_REASON_*` codes of
/// `iprop.h`. Codes never depend on the wording of a message.
pub mod reason {
    #![allow(missing_docs)]
    pub const NONE: u32 = 0;
    pub const INVALID_FORMAT: u32 = 1000;
    pub const TRUNCATED_INPUT: u32 = 1001;
    pub const BAD_MAGIC: u32 = 1002;
    pub const INVALID_HEADER: u32 = 1004;
    pub const COMPRESSION: u32 = 1005;
    pub const INVALID_LAYOUT: u32 = 1006;
    pub const INVALID_CONSTANTS: u32 = 1007;
    pub const INVALID_METADATA: u32 = 1008;
    pub const INVALID_CODE: u32 = 1009;
    pub const INVALID_DEBUG: u32 = 1010;
    pub const INVALID_INSTRUCTION: u32 = 2000;
    pub const INVALID_SIGNATURE: u32 = 2001;
    pub const PART_CYCLE: u32 = 2002;
    pub const RUNTIME_VIOLATION: u32 = 3000;
    pub const STACK_UNDERFLOW: u32 = 3002;
    pub const STACK_TYPE: u32 = 3003;
    pub const STACK_LIMIT: u32 = 3004;
    pub const CALL_DEPTH: u32 = 3005;
    pub const INDEX_RANGE: u32 = 3006;
    pub const INVALID_CONTROL: u32 = 3007;
    pub const DIVIDE_BY_ZERO: u32 = 3008;
    pub const INTEGER_OVERFLOW: u32 = 3009;
    pub const NUMERIC_RANGE: u32 = 3010;
    pub const INVALID_OUTPUT: u32 = 3011;
    pub const PART_OUTPUT_MISSING: u32 = 3012;
    pub const INVALID_PART: u32 = 3013;
    pub const STREAM_UNDERFLOW: u32 = 3014;
    pub const CANCELLED: u32 = 3016;
    pub const INVALID_ARGUMENT: u32 = 4000;
    pub const CANVAS_SIZE: u32 = 4003;
    pub const UNIFORM_TYPE: u32 = 4004;
    pub const UNKNOWN_PARAMETER: u32 = 4005;
    pub const DUPLICATE_PARAMETER: u32 = 4006;
    pub const FOREIGN_PARAMETERS: u32 = 4007;
    pub const UNSUPPORTED_FEATURE: u32 = 4008;
    pub const OUT_OF_MEMORY: u32 = 5000;
    pub const INTERNAL: u32 = 5001;
}

/// A failed call, with the structured status, reason and stage of the C API
/// and where in the program it happened, when known.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// The category, one of [`status`].
    pub status: u32,
    /// The cause, one of [`reason`].
    pub reason: u32,
    /// Where the call was, one of [`stage`].
    pub stage: u32,
    /// The byte in the file, for a load or validation error.
    pub byte_offset: Option<u64>,
    /// The function of the program that failed.
    pub function: Option<u32>,
    /// The instruction within [`Error::function`], counted from zero.
    pub pc: Option<u32>,
    /// The line of the source, when the file was compiled with `--debug`.
    pub debug_line: Option<u32>,
    /// The message, in English.
    pub message: String,
}

impl Error {
    fn argument(message: impl Into<String>) -> Error {
        Error {
            status: status::ARGUMENT,
            reason: reason::INVALID_ARGUMENT,
            stage: stage::ARGUMENTS,
            byte_offset: None,
            function: None,
            pc: None,
            debug_line: None,
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} (status {}, reason {}, stage {})",
            self.message, self.status, self.reason, self.stage
        )?;
        if let Some(line) = self.debug_line {
            write!(f, " at line {line}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

/// The result of a call that can fail with an [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

const MESSAGE_CAPACITY: usize = 1024;

// One checked call with an error descriptor and a message buffer.
fn call(f: impl FnOnce(*mut ffi::ErrorEx) -> ffi::Status) -> Result<()> {
    let mut buffer = [0u8; MESSAGE_CAPACITY];
    let mut error = ffi::ErrorEx {
        struct_size: size_of::<ffi::ErrorEx>() as u32,
        status: 0,
        reason: 0,
        stage: 0,
        byte_offset: 0,
        location_flags: 0,
        offset_space: 0,
        function_index: 0,
        pc: 0,
        debug_line: 0,
        message_buffer: buffer.as_mut_ptr() as *mut c_char,
        message_capacity: MESSAGE_CAPACITY as u32,
        message_required_bytes: 0,
        message_truncated: 0,
    };
    let status = f(&mut error);
    if status == ffi::OK {
        return Ok(());
    }
    let length = (error.message_required_bytes as usize).min(MESSAGE_CAPACITY - 1);
    let flags = error.location_flags;
    let has = |bit: u32| flags & (1 << bit) != 0;
    Err(Error {
        status,
        reason: error.reason,
        stage: error.stage,
        byte_offset: has(0).then_some(error.byte_offset),
        function: has(1).then_some(error.function_index),
        pc: has(2).then_some(error.pc),
        debug_line: has(3).then_some(error.debug_line),
        message: String::from_utf8_lossy(&buffer[..length]).into_owned(),
    })
}

// A zeroed sized descriptor: struct_size set, flags and every other field zero.
macro_rules! sized {
    ($kind:ty) => {{
        // SAFETY: every descriptor is plain data: integers, floats, nullable
        // pointers and an Option of a function pointer, all valid as zero.
        let mut value: $kind = unsafe { std::mem::zeroed() };
        value.struct_size = size_of::<$kind>() as u32;
        value
    }};
}

fn text(view: ffi::Utf8View) -> String {
    if view.data.is_null() || view.byte_count == 0 {
        return String::new();
    }
    // SAFETY: the library promises byte_count readable bytes behind data,
    // owned by a handle that outlives this call.
    let bytes =
        unsafe { std::slice::from_raw_parts(view.data as *const u8, view.byte_count as usize) };
    String::from_utf8_lossy(bytes).into_owned()
}

fn view(name: &str) -> Result<ffi::Utf8View> {
    Ok(ffi::Utf8View {
        data: name.as_ptr() as *const c_char,
        byte_count: u32::try_from(name.len())
            .map_err(|_| Error::argument("a name is longer than 4 GiB"))?,
    })
}

// SAFETY: data must point to count readable values (or be anything when count
// is zero).
unsafe fn copy<T: Copy>(data: *const T, count: usize) -> Vec<T> {
    if data.is_null() || count == 0 {
        return Vec::new();
    }
    unsafe { std::slice::from_raw_parts(data, count) }.to_vec()
}

fn point(value: ffi::PointValue) -> [f32; 2] {
    [value.x, value.y]
}

// ---- the library ----------------------------------------------------------------

/// The versions of the linked runtime.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Library {
    /// The Infinite Props release: `[2, 1, 1]`.
    pub product: [u32; 3],
    /// The C API: `[0, 9]`.
    pub api: [u32; 2],
    /// The C ABI: `[0, 6]`.
    pub abi: [u32; 2],
    /// `IPROP_CAP_*` bits of what the runtime implements.
    pub capabilities: u64,
}

/// The versions of the runtime compiled into this crate.
pub fn library() -> Library {
    let mut info = sized!(ffi::LibraryInfoEx);
    // SAFETY: info is a complete, writable descriptor.
    call(|e| unsafe { ffi::iprop_library_query_ex(&mut info, e) })
        .expect("the library query cannot fail");
    Library {
        product: [info.product_major, info.product_minor, info.product_patch],
        api: [info.api_major, info.api_minor],
        abi: [info.abi_major, info.abi_minor],
        capabilities: info.capabilities,
    }
}

// ---- inputs, limits and requests ------------------------------------------------

/// A value for an input a program declares. A source `i32` input is stored
/// as `U32`: pass its bits, or use [`InputValue::i32`].
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputValue {
    /// RGBA, 0-255 each, stored as given (sRGB like the image).
    Color([u8; 4]),
    /// A float; its bits are passed unchanged, negative zero and NaN included.
    F32(f32),
    /// An unsigned integer, or the bits of a signed one.
    U32(u32),
}

impl InputValue {
    /// The value of an `i32` input, by its bits.
    pub fn i32(value: i32) -> Self {
        InputValue::U32(value as u32)
    }

    /// An opaque colour.
    pub fn rgb(r: u8, g: u8, b: u8) -> Self {
        InputValue::Color([r, g, b, 255])
    }
}

/// One input a program declares, in declaration order, with its default.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    /// The position among the program's inputs.
    pub index: u32,
    /// The exact name; it may hold any UTF-8, NUL included.
    pub name: String,
    /// The value a generation uses unless the request sets one.
    pub default: InputValue,
}

/// A token that stops generations which use it, from any thread. Cancelling
/// is one-way: every later generation with the token fails as cancelled.
/// Clones share the token.
#[derive(Clone)]
pub struct Cancellation(Arc<CancellationToken>);

struct CancellationToken(NonNull<ffi::Cancellation>);

// SAFETY: the C API makes cancellation thread safe, and the token lives until
// the last clone drops it.
unsafe impl Send for CancellationToken {}
unsafe impl Sync for CancellationToken {}

impl Drop for CancellationToken {
    fn drop(&mut self) {
        // SAFETY: the token came from iprop_cancellation_create and is freed once.
        unsafe { ffi::iprop_cancellation_free(self.0.as_ptr()) }
    }
}

impl Cancellation {
    /// A new token, not cancelled.
    pub fn new() -> Self {
        let mut raw = ptr::null_mut();
        // SAFETY: raw is a writable handle slot.
        call(|e| unsafe { ffi::iprop_cancellation_create(&mut raw, e) })
            .expect("creating a cancellation token");
        Cancellation(Arc::new(CancellationToken(
            NonNull::new(raw).expect("the library returned a token"),
        )))
    }

    /// Stops every running and later generation that uses this token.
    pub fn cancel(&self) {
        // SAFETY: the token is alive while self is.
        unsafe { ffi::iprop_cancellation_cancel(self.0.0.as_ptr()) }
    }

    /// Whether [`Cancellation::cancel`] was called.
    pub fn is_cancelled(&self) -> bool {
        // SAFETY: the token is alive while self is.
        unsafe { ffi::iprop_cancellation_is_cancelled(self.0.0.as_ptr()) != 0 }
    }
}

impl Default for Cancellation {
    fn default() -> Self {
        Cancellation::new()
    }
}

impl fmt::Debug for Cancellation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cancellation")
            .field("cancelled", &self.is_cancelled())
            .finish()
    }
}

impl PartialEq for Cancellation {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// When a generation stops early. Nothing else limits how long a program runs:
/// without a timeout or a cancellation, a program that never ends runs forever.
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limits {
    /// Cancels the generation when it runs longer, measured from the start of
    /// the call; the error is [`reason::CANCELLED`].
    pub timeout: Option<Duration>,
    /// A token that can stop the generation from another thread.
    pub cancellation: Option<Cancellation>,
}

/// Settings for a normal map derived from the finished image, for a program
/// that publishes none: a pillow of the alpha plane blended with brightness.
/// A zero field selects its default. A program's own normal map always wins.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DerivedNormal {
    /// The height of full coverage in pixels; default: the longer side / 16.
    pub depth: f32,
    /// A Gaussian sigma in pixels, 0-64; default: the longer side / 32.
    pub rounding: f32,
    /// The share of brightness in the height, 0-1; default 0.5.
    pub detail: f32,
}

impl DerivedNormal {
    /// Settings with the given depth, rounding and detail.
    pub fn new(depth: f32, rounding: f32, detail: f32) -> Self {
        DerivedNormal {
            depth,
            rounding,
            detail,
        }
    }
}

/// One triangle of a [`HostMeshRegion`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HostMeshTriangle {
    /// The triangle's place in [`HostMesh::indices`], counted in triangles.
    pub index: u32,
    /// The `[u, v]` of its three corners on the region's canvas.
    pub uvs: [[f32; 2]; 3],
}

/// A named region of a [`HostMesh`]: the triangles one `draw(region)` of the
/// program paints, each placed on the region's own canvas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostMeshRegion {
    /// The name the program declares the region with.
    pub name: String,
    /// The region's triangles, each at most once.
    pub triangles: Vec<HostMeshTriangle>,
}

/// A host mesh for a program with a [`MeshContract`]. The generated image is
/// the atlas the mesh's UVs address, and every regional draw is mapped into
/// it through the triangles of its region.
///
/// UV `[0, 0]` is an image's upper left corner and `v` grows downward. Every
/// UV is finite and in `[0, 1]`, region names are unique, and two different
/// triangles of drawn regions do not cover one pixel of the image.
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostMesh {
    /// Three vertex indices per triangle.
    pub indices: Vec<u32>,
    /// One `[u, v]` on the generated image per index, in the same order.
    pub uvs: Vec<[f32; 2]>,
    /// The named regions. One the program does not declare is ignored.
    pub regions: Vec<HostMeshRegion>,
}

impl HostMesh {
    /// A mesh without regions yet.
    pub fn new(indices: Vec<u32>, uvs: Vec<[f32; 2]>) -> Self {
        HostMesh {
            indices,
            uvs,
            regions: Vec::new(),
        }
    }

    /// Adds a region.
    pub fn region(mut self, name: impl Into<String>, triangles: Vec<HostMeshTriangle>) -> Self {
        self.regions.push(HostMeshRegion {
            name: name.into(),
            triangles,
        });
        self
    }
}

// The C descriptor of a host mesh and the records it borrows beside the mesh's
// own buffers. Both must outlive the call that reads the descriptor.
type MeshRecords = (Vec<Vec<ffi::MeshTriangle>>, Vec<ffi::MeshRegion>);

fn mesh_descriptor(mesh: &HostMesh) -> Result<(ffi::MeshEx, MeshRecords)> {
    // The library reads two floats per index: it cannot see a shorter buffer.
    if mesh.uvs.len() != mesh.indices.len() {
        return Err(Error::argument("a mesh needs one UV per index"));
    }
    let triangles: Vec<Vec<ffi::MeshTriangle>> = mesh
        .regions
        .iter()
        .map(|region| {
            region
                .triangles
                .iter()
                .map(|triangle| {
                    let [a, b, c] = triangle.uvs;
                    ffi::MeshTriangle {
                        triangle_index: triangle.index,
                        local_uv: [a[0], a[1], b[0], b[1], c[0], c[1]],
                    }
                })
                .collect()
        })
        .collect();
    let mut regions = Vec::with_capacity(mesh.regions.len());
    for (region, triangles) in mesh.regions.iter().zip(&triangles) {
        regions.push(ffi::MeshRegion {
            name: view(&region.name)?,
            triangles: triangles.as_ptr(),
            triangle_count: triangles.len() as u64,
        });
    }
    let mut raw = sized!(ffi::MeshEx);
    raw.indices = mesh.indices.as_ptr();
    raw.index_count = mesh.indices.len() as u64;
    raw.global_uvs = mesh.uvs.as_ptr().cast();
    raw.regions = regions.as_ptr();
    raw.region_count = u32::try_from(regions.len())
        .map_err(|_| Error::argument("a mesh has more regions than the C API counts"))?;
    Ok((raw, (triangles, regions)))
}

/// What to generate: a seed, the canvas size, inputs by name, a derived
/// normal map, a host mesh and limits. Inputs the request leaves out keep
/// their defaults.
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Request {
    /// The seed; every seed is a different, reproducible prop.
    pub seed: u32,
    /// The canvas size in pixels; `None` keeps the program's own.
    pub size: Option<[u32; 2]>,
    /// Input values by exact name, set in order.
    pub inputs: Vec<(String, InputValue)>,
    /// Derive a normal map when the program publishes none.
    pub derive_normal: Option<DerivedNormal>,
    /// The host mesh whose regions a program with a [`MeshContract`] paints.
    pub mesh: Option<Arc<HostMesh>>,
    /// A timeout and a cancellation.
    pub limits: Limits,
}

impl Request {
    /// A request for one seed with the program's defaults.
    pub fn seed(seed: u32) -> Self {
        Request {
            seed,
            ..Default::default()
        }
    }

    /// Sets an input.
    pub fn input(mut self, name: impl Into<String>, value: InputValue) -> Self {
        self.inputs.push((name.into(), value));
        self
    }

    /// Draws on a canvas of another size; the program scales to it.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.size = Some([width, height]);
        self
    }

    /// Derives a normal map when the program publishes none.
    pub fn derive_normal(mut self, settings: DerivedNormal) -> Self {
        self.derive_normal = Some(settings);
        self
    }

    /// Paints the regions of `mesh`. The program must have a
    /// [`MeshContract`]: any other program refuses a mesh.
    pub fn mesh(mut self, mesh: impl Into<Arc<HostMesh>>) -> Self {
        self.mesh = Some(mesh.into());
        self
    }

    /// Cancels the generation when it runs longer than `timeout`.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.limits.timeout = Some(timeout);
        self
    }

    /// Lets `token` stop the generation.
    pub fn cancellation(mut self, token: Cancellation) -> Self {
        self.limits.cancellation = Some(token);
        self
    }
}

// ---- results --------------------------------------------------------------------

/// The kind of an auxiliary image.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageKind {
    /// A tangent-space normal map: R is x rightward, G is y upward and B is
    /// z toward the viewer, each byte `b` decoding as `b / 127.5 - 1`. The
    /// bytes are linear data, not colour; alpha is 255 everywhere.
    Normal,
    /// Roughness, one value in R, G and B: 0 a mirror, 255 matt. Linear data.
    Roughness,
    /// Metalness, one value in R, G and B: 0 not metal, 255 metal. Linear data.
    Metallic,
    /// Ambient occlusion, one value in R, G and B: 0 no ambient light, 255 all
    /// of it. Linear data.
    Ao,
    /// The colour of the glow, sRGB like the main image.
    Emission,
    /// Transmission, one value in R, G and B: 0 opaque, 255 all light passes
    /// through. Linear data.
    Transmission,
    /// Subsurface scattering, one value in R, G and B: 0 none, 255 all light
    /// scatters through. Linear data.
    Subsurface,
    /// Thickness, one value in R, G and B: 0 a thin film, 255 the full
    /// thickness. Linear data.
    Thickness,
    /// A clear coat, one value in R, G and B: 0 no coat, 255 a full coat.
    /// Linear data.
    Clearcoat,
    /// The coat's roughness, one value in R, G and B: 0 a mirror coat, 255 a
    /// matt coat. Linear data.
    ClearcoatRoughness,
    /// Specular strength, one value in R, G and B: 0 no reflection, 255 the
    /// usual reflection. Linear data.
    Specular,
    /// Anisotropy: a direction in R and G, decoded like a normal map's, and the
    /// strength in B. Linear data.
    Anisotropy,
    /// A kind this crate does not know, by its `iprop_aux_image_kind` number.
    Other(u32),
}

impl ImageKind {
    fn from_raw(kind: u32) -> Self {
        match kind {
            ffi::AUX_IMAGE_NORMAL => ImageKind::Normal,
            ffi::AUX_IMAGE_ROUGHNESS => ImageKind::Roughness,
            ffi::AUX_IMAGE_METALLIC => ImageKind::Metallic,
            ffi::AUX_IMAGE_AO => ImageKind::Ao,
            ffi::AUX_IMAGE_EMISSION => ImageKind::Emission,
            ffi::AUX_IMAGE_TRANSMISSION => ImageKind::Transmission,
            ffi::AUX_IMAGE_SUBSURFACE => ImageKind::Subsurface,
            ffi::AUX_IMAGE_THICKNESS => ImageKind::Thickness,
            ffi::AUX_IMAGE_CLEARCOAT => ImageKind::Clearcoat,
            ffi::AUX_IMAGE_CLEARCOAT_ROUGHNESS => ImageKind::ClearcoatRoughness,
            ffi::AUX_IMAGE_SPECULAR => ImageKind::Specular,
            ffi::AUX_IMAGE_ANISOTROPY => ImageKind::Anisotropy,
            other => ImageKind::Other(other),
        }
    }
}

/// Who made an auxiliary image.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageSource {
    /// The program drew it.
    Authored,
    /// The runtime derived it from the image, as a [`DerivedNormal`] asked.
    Derived,
    /// A source this crate does not know.
    Other(u32),
}

/// An auxiliary image a program can publish.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredImage {
    /// The position among the program's declared images.
    pub index: u32,
    /// What the image holds.
    pub kind: ImageKind,
    /// The name of the output in the source.
    pub name: String,
}

/// An image generated beside the main one: tight RGBA8 rows from the top,
/// with the main image's size.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuxImage {
    /// The position among the result's auxiliary images.
    pub index: u32,
    /// What the image holds.
    pub kind: ImageKind,
    /// Whether the program drew it or the runtime derived it.
    pub source: ImageSource,
    /// The name of the output in the source, or `normal` for a derived one.
    pub name: String,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

/// What an output slot holds.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutputKind {
    /// Points: x, y.
    Point,
    /// Rectangles: x, y, width, height.
    Rect,
    /// Circles: x, y, radius.
    Circle,
    /// Placed parts: [`PartSnapshot`]s.
    Part,
}

impl OutputKind {
    /// Floats per element in [`Output::values`]: 2, 4, 3, or 0 for parts.
    pub fn stride(self) -> usize {
        match self {
            OutputKind::Point => 2,
            OutputKind::Rect => 4,
            OutputKind::Circle => 3,
            OutputKind::Part => 0,
        }
    }
}

/// One placed part of a part output, as `iprop_part_snapshot_ex` reports it.
/// Geometry `q` of the shape maps to root pixels as
/// `d4(q * source_scale) + translation`; see the part export specification.
#[allow(missing_docs)]
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartSnapshot {
    pub output_index: u32,
    pub element_index: u32,
    pub id: i32,
    pub source_id: i32,
    /// 1 region, 2 mask, 3 layer.
    pub shape_kind: u32,
    /// 0 none, 1 fill, 2 texture, 3 source RGBA.
    pub appearance_kind: u32,
    /// A resource ID of the result, never zero.
    pub shape_resource: u32,
    /// `u32::MAX` for raster shapes.
    pub region_index: u32,
    /// A resource ID of the result, or zero.
    pub texture_resource: u32,
    pub tint: [u8; 4],
    /// The rotation and mirroring, 0-7.
    pub d4: u32,
    pub translation: [i32; 2],
    pub source_scale: [f32; 2],
    pub target_scale: [f32; 2],
    pub source_anchor: [f32; 2],
    pub center: [f32; 2],
    pub bounds_origin: [f32; 2],
    pub bounds_size: [f32; 2],
    pub source_d4: u32,
    pub source_origin: [i32; 2],
    pub texture_d4: u32,
    pub texture_origin: [i32; 2],
}

/// One output slot of a generation, in the program's order: root outputs
/// (owner 0), then each part's (owner N + 1 for part N). Every declared slot
/// is present, unset and empty ones too.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    /// The position among the program's output slots.
    pub index: u32,
    /// 0 for the root asset, N + 1 for part N.
    pub owner: u32,
    /// The exact name; names may repeat under different owners.
    pub name: String,
    /// What the slot holds.
    pub kind: OutputKind,
    /// Whether the slot is a list.
    pub list: bool,
    /// The number of elements: 0 or 1 for a single value.
    pub count: u32,
    /// `count * kind.stride()` floats, exactly as the program wrote them.
    pub values: Vec<f32>,
    /// The parts of a part slot.
    pub parts: Vec<PartSnapshot>,
}

impl Output {
    /// The elements' values: `kind.stride()` floats each. Empty for parts.
    pub fn elements(&self) -> std::slice::ChunksExact<'_, f32> {
        // A part slot has no values, so its stride of zero never divides.
        self.values.chunks_exact(self.kind.stride().max(1))
    }

    /// The first point, `[x, y]` in pixels from the upper left corner.
    pub fn point(&self) -> Option<[f32; 2]> {
        (self.kind == OutputKind::Point && self.count > 0).then(|| [self.values[0], self.values[1]])
    }

    /// The first rectangle, `[x, y, width, height]` in pixels.
    pub fn rect(&self) -> Option<[f32; 4]> {
        (self.kind == OutputKind::Rect && self.count > 0).then(|| {
            [
                self.values[0],
                self.values[1],
                self.values[2],
                self.values[3],
            ]
        })
    }

    /// The first circle, `[x, y, radius]` in pixels.
    pub fn circle(&self) -> Option<[f32; 3]> {
        (self.kind == OutputKind::Circle && self.count > 0)
            .then(|| [self.values[0], self.values[1], self.values[2]])
    }
}

/// One closed ring of a geometry resource.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    /// The position among the resource's rings.
    pub index: u32,
    /// The ring this one lies in.
    pub parent: Option<u32>,
    /// Whether the ring cuts a hole.
    pub hole: bool,
    /// The vertices in order, without repeating the first.
    pub vertices: Vec<[f32; 2]>,
}

/// One region of a geometry resource: an outer ring and its holes.
#[allow(missing_docs)]
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub index: u32,
    pub outer_ring: u32,
    pub holes: Vec<u32>,
    pub source_id: i32,
    pub area: f32,
    pub center: [f32; 2],
    pub bounds_origin: [f32; 2],
    pub bounds_size: [f32; 2],
}

/// What a resource holds.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    /// Rings and regions.
    Geometry,
    /// Pixels: A8 or RGBA8.
    Raster,
}

/// A shape or texture that part snapshots refer to by ID.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct Resource {
    /// The ID part snapshots use, counted from 1.
    pub id: u32,
    /// Geometry or raster.
    pub kind: ResourceKind,
    /// For a raster: 1 RGBA8 (straight alpha) or 2 A8.
    pub pixel_format: u32,
    /// Raster width in pixels.
    pub width: u32,
    /// Raster height in pixels.
    pub height: u32,
    /// Bytes per raster row.
    pub row_stride: u64,
    /// The raster's bytes, top row first; empty for geometry.
    pub data: Vec<u8>,
    /// Units of the resource per source unit.
    pub scale: [f32; 2],
    /// Geometry vertices in all rings.
    pub vertex_count: u32,
    /// Geometry edges in all rings.
    pub edge_count: u32,
    /// The geometry's rings.
    pub rings: Vec<Ring>,
    /// The geometry's regions.
    pub regions: Vec<Region>,
}

/// Counters of one generation.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Bytes of the main image.
    pub image_byte_count: u64,
    /// Output values over all slots.
    pub output_element_count: u64,
}

/// One generated prop: the image, its auxiliary images, outputs and
/// resources, and the counters.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct Generated {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Tight RGBA8 rows from the top: the exact bytes of the runtime. Draw
    /// them as straight alpha; RGB under zero alpha may be nonzero.
    pub rgba: Vec<u8>,
    /// Images beside the main one, such as the normal map.
    pub images: Vec<AuxImage>,
    /// Every output slot, in the program's order.
    pub outputs: Vec<Output>,
    /// The resources part snapshots refer to, ID 1 first.
    pub resources: Vec<Resource>,
    /// Sizes.
    pub stats: Stats,
}

impl Generated {
    /// The normal map, when the program published one or one was derived.
    pub fn normal(&self) -> Option<&AuxImage> {
        self.images
            .iter()
            .find(|image| image.kind == ImageKind::Normal)
    }

    /// A root output by name.
    pub fn output(&self, name: &str) -> Option<&Output> {
        self.output_of(0, name)
    }

    /// An output by owner (0 root, N + 1 part N) and name.
    pub fn output_of(&self, owner: u32, name: &str) -> Option<&Output> {
        self.outputs
            .iter()
            .find(|output| output.owner == owner && output.name == name)
    }

    /// A resource by its ID, counted from 1.
    pub fn resource(&self, id: u32) -> Option<&Resource> {
        id.checked_sub(1)
            .and_then(|index| self.resources.get(index as usize))
    }
}

// ---- programs -------------------------------------------------------------------

/// A program's prop emission: a light the binary format can carry. `ipc` 1.0
/// to 2.1 never writes one.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emission {
    /// The light's colour.
    pub color: [u8; 4],
    /// Its offset in pixels.
    pub offset: [f32; 2],
    /// Its radius in pixels.
    pub radius: f32,
}

/// What a program declares about itself.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgramInfo {
    /// The canvas width in pixels.
    pub width: u32,
    /// The canvas height in pixels.
    pub height: u32,
    /// Where the prop stands, in pixels from the upper left corner.
    pub origin: [f32; 2],
    /// The emission, when the file carries one.
    pub emission: Option<Emission>,
    /// The flags of the file's container: compression, debug lines.
    pub container_flags: u32,
}

/// A region a program paints on a host mesh.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeshRegionInfo {
    /// The name a [`HostMeshRegion`] supplies it by.
    pub name: String,
    /// Whether the program generates without it. A required region must be
    /// supplied with triangles; the draws of a missing optional one are
    /// skipped.
    pub optional: bool,
}

/// A regional draw of a program.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshDraw {
    /// The index of its region in [`MeshContract::regions`].
    pub region: u32,
    /// The size of its canvas in pixels; `None` is the image's size.
    pub size: Option<[u32; 2]>,
}

/// What a program that enables `mesh_regions` paints on a [`HostMesh`]: its
/// regions and its regional draws, in source order.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeshContract {
    /// The regions the program declares.
    pub regions: Vec<MeshRegionInfo>,
    /// The regional draws, each on a canvas of its own.
    pub draws: Vec<MeshDraw>,
}

/// A loaded, validated `.iprop` program.
///
/// `Program` is `Send` and `Sync`. The C API asks hosts to serialize calls on
/// one program, so generations of one program run one at a time; load the
/// bytes once per thread to generate one program in parallel. Different
/// programs generate in parallel freely.
pub struct Program {
    raw: NonNull<ffi::Program>,
    info: ProgramInfo,
    inputs: Vec<Input>,
    images: Vec<DeclaredImage>,
    mesh: Option<MeshContract>,
    lock: Mutex<()>,
}

// SAFETY: the native program is used under `lock` only; its results and
// parameter sets are independent handles.
unsafe impl Send for Program {}
unsafe impl Sync for Program {}

impl Drop for Program {
    fn drop(&mut self) {
        // SAFETY: the handle came from iprop_program_load_ex and is freed once.
        unsafe { ffi::iprop_program_free(self.raw.as_ptr()) }
    }
}

impl fmt::Debug for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Program")
            .field("info", &self.info)
            .field("inputs", &self.inputs)
            .finish_non_exhaustive()
    }
}

struct Parameters(NonNull<ffi::Parameters>);

impl Drop for Parameters {
    fn drop(&mut self) {
        // SAFETY: the set came from iprop_parameters_create and is freed once.
        unsafe { ffi::iprop_parameters_free(self.0.as_ptr()) }
    }
}

struct ResultHandle(NonNull<ffi::ResultHandle>);

impl Drop for ResultHandle {
    fn drop(&mut self) {
        // SAFETY: the result came from a generation and is freed once.
        unsafe { ffi::iprop_result_free(self.0.as_ptr()) }
    }
}

impl Program {
    /// Loads and validates a compiled program from its bytes.
    pub fn load(bytes: &[u8]) -> Result<Program> {
        let mut raw = ptr::null_mut();
        // The C API wants a non-null pointer even for empty input.
        let empty = [0u8; 1];
        let data = if bytes.is_empty() {
            empty.as_ptr()
        } else {
            bytes.as_ptr()
        };
        // SAFETY: data points to bytes.len() readable bytes; raw is writable.
        call(|e| unsafe { ffi::iprop_program_load_ex(data, bytes.len() as u64, &mut raw, e) })?;
        let raw =
            NonNull::new(raw).ok_or_else(|| Error::argument("the library returned no program"))?;
        let mut program = Program {
            raw,
            info: ProgramInfo {
                width: 0,
                height: 0,
                origin: [0.0; 2],
                emission: None,
                container_flags: 0,
            },
            inputs: Vec::new(),
            images: Vec::new(),
            mesh: None,
            lock: Mutex::new(()),
        };
        let handle = raw.as_ptr();

        let mut info = sized!(ffi::ProgramInfoEx);
        // SAFETY (this block): handle is a live program; every out pointer is
        // a complete, writable descriptor or counter.
        call(|e| unsafe { ffi::iprop_program_query(handle, &mut info, e) })?;
        let emission = (info.has_emission != 0).then_some(Emission {
            color: [
                info.emission_color.r,
                info.emission_color.g,
                info.emission_color.b,
                info.emission_color.a,
            ],
            offset: [info.emission_offset_x, info.emission_offset_y],
            radius: info.emission_radius,
        });
        program.info = ProgramInfo {
            width: info.size_x,
            height: info.size_y,
            origin: [info.origin_x, info.origin_y],
            emission,
            container_flags: info.container_flags,
        };

        let mut count = 0;
        call(|e| unsafe { ffi::iprop_program_input_count(handle, &mut count, e) })?;
        for index in 0..count {
            let mut input = sized!(ffi::InputInfoEx);
            call(|e| unsafe { ffi::iprop_program_input_get(handle, index, &mut input, e) })?;
            let default = match input.kind {
                ffi::INPUT_COLOR => {
                    let c = input.color_default;
                    InputValue::Color([c.r, c.g, c.b, c.a])
                }
                ffi::INPUT_F32 => InputValue::F32(input.f32_default),
                _ => InputValue::U32(input.u32_default),
            };
            program.inputs.push(Input {
                index: input.input_index,
                name: text(input.name),
                default,
            });
        }

        call(|e| unsafe { ffi::iprop_program_aux_image_count(handle, &mut count, e) })?;
        for index in 0..count {
            let mut image = sized!(ffi::AuxImageInfoEx);
            call(|e| unsafe { ffi::iprop_program_aux_image_get(handle, index, &mut image, e) })?;
            program.images.push(DeclaredImage {
                index: image.image_index,
                kind: ImageKind::from_raw(image.kind),
                name: text(image.name),
            });
        }

        let mut contract = sized!(ffi::MeshContractEx);
        call(|e| unsafe { ffi::iprop_program_mesh_contract(handle, &mut contract, e) })?;
        if contract.has_contract != 0 {
            let mut mesh = MeshContract {
                regions: Vec::new(),
                draws: Vec::new(),
            };
            for index in 0..contract.region_count {
                let mut region = sized!(ffi::MeshRegionInfoEx);
                call(|e| unsafe {
                    ffi::iprop_program_mesh_region_get(handle, index, &mut region, e)
                })?;
                mesh.regions.push(MeshRegionInfo {
                    name: text(region.name),
                    optional: region.optional != 0,
                });
            }
            for index in 0..contract.draw_count {
                let mut draw = sized!(ffi::MeshDrawInfoEx);
                call(|e| unsafe { ffi::iprop_program_mesh_draw_get(handle, index, &mut draw, e) })?;
                mesh.draws.push(MeshDraw {
                    region: draw.region_index,
                    size: (draw.width != 0 || draw.height != 0)
                        .then_some([draw.width, draw.height]),
                });
            }
            program.mesh = Some(mesh);
        }
        Ok(program)
    }

    /// Size, origin and emission.
    pub fn info(&self) -> &ProgramInfo {
        &self.info
    }

    /// The inputs a request can set, in declaration order.
    pub fn inputs(&self) -> &[Input] {
        &self.inputs
    }

    /// An input by exact name.
    pub fn input(&self, name: &str) -> Option<&Input> {
        self.inputs.iter().find(|input| input.name == name)
    }

    /// The auxiliary images the program can publish: a normal map and the
    /// material maps.
    pub fn images(&self) -> &[DeclaredImage] {
        &self.images
    }

    /// What the program paints on a host mesh: `None` unless it enables
    /// `mesh_regions`. A program with a contract takes a [`Request::mesh`];
    /// without one it generates as if no region was supplied.
    pub fn mesh(&self) -> Option<&MeshContract> {
        self.mesh.as_ref()
    }

    /// Generates one prop. A failed generation returns the runtime's error
    /// and changes nothing; the program stays usable.
    pub fn generate(&self, request: &Request) -> Result<Generated> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let program = self.raw.as_ptr();

        let mut parameters = ptr::null_mut();
        // SAFETY: program is live under the lock; parameters is writable.
        call(|e| unsafe { ffi::iprop_parameters_create(program, &mut parameters, e) })?;
        let parameters = Parameters(
            NonNull::new(parameters).ok_or_else(|| Error::argument("no parameter set"))?,
        );
        for (name, value) in &request.inputs {
            let mut raw = sized!(ffi::ParameterValueEx);
            match *value {
                InputValue::Color([r, g, b, a]) => {
                    raw.kind = ffi::INPUT_COLOR;
                    raw.color = ffi::Color { r, g, b, a };
                }
                InputValue::F32(v) => {
                    raw.kind = ffi::INPUT_F32;
                    raw.f32 = v;
                }
                InputValue::U32(v) => {
                    raw.kind = ffi::INPUT_U32;
                    raw.u32 = v;
                }
            }
            let name = view(name)?;
            // SAFETY: the set is live; name and raw are readable for the call.
            call(|e| unsafe {
                ffi::iprop_parameters_set_named(parameters.0.as_ptr(), name, &raw, e)
            })?;
        }

        let mut options = sized!(ffi::GenerateOptionsEx);
        options.flags = ffi::GENERATE_PART_OUTPUTS;
        options.seed = request.seed;
        if let Some([width, height]) = request.size {
            options.size_x = width;
            options.size_y = height;
        }
        let mut limits = sized!(ffi::ExecutionLimitsEx);
        // A timeout too far ahead for the clock is no timeout.
        let deadline = request
            .limits
            .timeout
            .and_then(|timeout| Instant::now().checked_add(timeout));
        if let Some(deadline) = &deadline {
            limits.poll = Some(past_deadline);
            limits.poll_context = ptr::from_ref(deadline).cast_mut().cast();
        }
        limits.cancellation = request
            .limits
            .cancellation
            .as_ref()
            .map_or(ptr::null(), |token| token.0.0.as_ptr());
        let derived = request.derive_normal.map(|settings| {
            let mut raw = sized!(ffi::DerivedNormalEx);
            raw.depth = settings.depth;
            raw.rounding = settings.rounding;
            raw.detail = settings.detail;
            raw
        });
        let mesh = request.mesh.as_deref().map(mesh_descriptor).transpose()?;

        let mut raw = ptr::null_mut();
        // SAFETY: every descriptor is complete and readable; the token and the
        // mesh, when set, are kept alive by the request, and the deadline and
        // the mesh's records by this frame, for the whole call.
        call(|e| unsafe {
            ffi::iprop_generate_mesh(
                program,
                &options,
                parameters.0.as_ptr(),
                &limits,
                derived.as_ref().map_or(ptr::null(), |d| d as *const _),
                mesh.as_ref()
                    .map_or(ptr::null(), |(descriptor, _)| descriptor as *const _),
                &mut raw,
                e,
            )
        })?;
        let result = ResultHandle(
            NonNull::new(raw).ok_or_else(|| Error::argument("the library returned no result"))?,
        );
        read_result(result.0.as_ptr())
    }
}

// The poll of a generation with a timeout. The runtime calls it on the
// generation's thread at least once every 1024 steps; a nonzero answer cancels.
unsafe extern "C" fn past_deadline(context: *mut c_void) -> u32 {
    // SAFETY: context is the deadline that `generate` keeps alive for the call.
    let deadline = unsafe { &*context.cast::<Instant>() };
    u32::from(Instant::now() >= *deadline)
}

// Copies everything out of a result handle.
fn read_result(r: *const ffi::ResultHandle) -> Result<Generated> {
    // SAFETY (this function): r is a live result; every out pointer is a
    // complete, writable descriptor; views are copied before r is freed.
    let mut image = sized!(ffi::ImageViewEx);
    call(|e| unsafe { ffi::iprop_result_query_image(r, &mut image, e) })?;
    if image.pixel_format != ffi::PIXEL_FORMAT_RGBA8
        || image.row_stride != u64::from(image.width) * 4
    {
        return Err(Error::argument("the image is not tight RGBA8"));
    }
    let rgba = unsafe { copy(image.pixels, image.byte_count as usize) };

    let mut stats = sized!(ffi::ResultStatsEx);
    call(|e| unsafe { ffi::iprop_result_query_stats(r, &mut stats, e) })?;

    let mut count = 0;
    call(|e| unsafe { ffi::iprop_result_aux_image_count(r, &mut count, e) })?;
    let mut images = Vec::with_capacity(count as usize);
    for index in 0..count {
        let mut view = sized!(ffi::AuxImageViewEx);
        call(|e| unsafe { ffi::iprop_result_aux_image_get(r, index, &mut view, e) })?;
        if view.pixel_format != ffi::PIXEL_FORMAT_RGBA8
            || view.row_stride != u64::from(view.width) * 4
        {
            return Err(Error::argument("an auxiliary image is not tight RGBA8"));
        }
        images.push(AuxImage {
            index: view.image_index,
            kind: ImageKind::from_raw(view.kind),
            source: match view.source {
                ffi::AUX_IMAGE_AUTHORED => ImageSource::Authored,
                ffi::AUX_IMAGE_DERIVED => ImageSource::Derived,
                other => ImageSource::Other(other),
            },
            name: text(view.name),
            width: view.width,
            height: view.height,
            rgba: unsafe { copy(view.pixels, view.byte_count as usize) },
        });
    }

    call(|e| unsafe { ffi::iprop_result_output_count(r, &mut count, e) })?;
    let mut outputs = Vec::with_capacity(count as usize);
    for index in 0..count {
        let mut slot = sized!(ffi::OutputSlotEx);
        call(|e| unsafe { ffi::iprop_result_output_slot(r, index, &mut slot, e) })?;
        let kind = match slot.kind {
            ffi::OUTPUT_POINT => OutputKind::Point,
            ffi::OUTPUT_RECT => OutputKind::Rect,
            ffi::OUTPUT_CIRCLE => OutputKind::Circle,
            ffi::OUTPUT_PART => OutputKind::Part,
            other => {
                return Err(Error::argument(format!(
                    "an output of unknown kind {other}"
                )));
            }
        };
        let mut values = Vec::new();
        let mut parts = Vec::new();
        if kind == OutputKind::Part {
            for element in 0..slot.element_count {
                let mut p = sized!(ffi::PartSnapshotEx);
                call(|e| unsafe { ffi::iprop_result_output_part(r, index, element, &mut p, e) })?;
                parts.push(PartSnapshot {
                    output_index: p.output_index,
                    element_index: p.element_index,
                    id: p.id,
                    source_id: p.source_id,
                    shape_kind: p.shape_kind,
                    appearance_kind: p.appearance_kind,
                    shape_resource: p.shape_resource,
                    region_index: p.region_index,
                    texture_resource: p.texture_resource,
                    tint: [p.tint.r, p.tint.g, p.tint.b, p.tint.a],
                    d4: p.d4,
                    translation: [p.translation_x, p.translation_y],
                    source_scale: point(p.source_scale),
                    target_scale: point(p.target_scale),
                    source_anchor: point(p.source_anchor),
                    center: point(p.center),
                    bounds_origin: point(p.bounds_origin),
                    bounds_size: point(p.bounds_size),
                    source_d4: p.source_d4,
                    source_origin: [p.source_origin_x, p.source_origin_y],
                    texture_d4: p.texture_d4,
                    texture_origin: [p.texture_origin_x, p.texture_origin_y],
                });
            }
        } else if slot.element_count > 0 {
            let mut view = sized!(ffi::ResultOutputViewEx);
            call(|e| unsafe { ffi::iprop_result_output_get(r, index, &mut view, e) })?;
            if view.stride_floats as usize != kind.stride() {
                return Err(Error::argument("an output has an unexpected stride"));
            }
            values = unsafe { copy(view.values, view.element_count as usize * kind.stride()) };
        }
        outputs.push(Output {
            index: slot.output_index,
            owner: slot.owner,
            name: text(slot.name),
            kind,
            list: slot.is_list != 0,
            count: slot.element_count,
            values,
            parts,
        });
    }

    call(|e| unsafe { ffi::iprop_result_resource_count(r, &mut count, e) })?;
    let mut resources = Vec::with_capacity(count as usize);
    for id in 1..=count {
        resources.push(read_resource(r, id)?);
    }

    Ok(Generated {
        width: image.width,
        height: image.height,
        rgba,
        images,
        outputs,
        resources,
        stats: Stats {
            image_byte_count: stats.image_byte_count,
            output_element_count: stats.output_element_count,
        },
    })
}

fn read_resource(r: *const ffi::ResultHandle, id: u32) -> Result<Resource> {
    // SAFETY (this function): as in read_result.
    let mut info = sized!(ffi::ResourceInfoEx);
    call(|e| unsafe { ffi::iprop_result_resource_get(r, id, &mut info, e) })?;
    let kind = match info.kind {
        ffi::RESOURCE_GEOMETRY => ResourceKind::Geometry,
        ffi::RESOURCE_RASTER => ResourceKind::Raster,
        other => {
            return Err(Error::argument(format!(
                "a resource of unknown kind {other}"
            )));
        }
    };
    let mut rings = Vec::new();
    let mut regions = Vec::new();
    if kind == ResourceKind::Geometry {
        for index in 0..info.ring_count {
            let mut ring = sized!(ffi::RingInfoEx);
            call(|e| unsafe { ffi::iprop_result_resource_ring(r, id, index, &mut ring, e) })?;
            let mut vertices = vec![ffi::PointValue::default(); ring.vertex_count as usize];
            let capacity = (vertices.len() * size_of::<ffi::PointValue>()) as u64;
            if !vertices.is_empty() {
                call(|e| unsafe {
                    ffi::iprop_result_resource_ring_copy_vertices(
                        r,
                        id,
                        index,
                        vertices.as_mut_ptr(),
                        capacity,
                        e,
                    )
                })?;
            }
            rings.push(Ring {
                index: ring.ring_index,
                parent: (ring.parent_ring != u32::MAX).then_some(ring.parent_ring),
                hole: ring.is_hole != 0,
                vertices: vertices.into_iter().map(point).collect(),
            });
        }
        for index in 0..info.region_count {
            let mut region = sized!(ffi::RegionInfoEx);
            call(|e| unsafe { ffi::iprop_result_resource_region(r, id, index, &mut region, e) })?;
            let mut holes = Vec::with_capacity(region.hole_count as usize);
            for hole in 0..region.hole_count {
                let mut ring = 0;
                call(|e| unsafe {
                    ffi::iprop_result_resource_region_hole(r, id, index, hole, &mut ring, e)
                })?;
                holes.push(ring);
            }
            regions.push(Region {
                index: region.region_index,
                outer_ring: region.outer_ring,
                holes,
                source_id: region.source_id,
                area: region.area,
                center: point(region.center),
                bounds_origin: point(region.bounds_origin),
                bounds_size: point(region.bounds_size),
            });
        }
    }
    Ok(Resource {
        id: info.resource_id,
        kind,
        pixel_format: info.pixel_format,
        width: info.width,
        height: info.height,
        row_stride: info.row_stride,
        data: unsafe { copy(info.data, info.byte_count as usize) },
        scale: point(info.scale),
        vertex_count: info.vertex_count,
        edge_count: info.edge_count,
        rings,
        regions,
    })
}
