//! The declarations of `iprop.h` (Infinite Props 2.1.0: C API 0.9, ABI 0.6)
//! that this crate calls. Records mirror the header field for field; the unit
//! test at the end pins every size and offset to what a C compiler gives.

#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_void};

pub type Status = u32;
pub const OK: Status = 0;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Utf8View {
    pub data: *const c_char,
    pub byte_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct PointValue {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
pub struct ErrorEx {
    pub struct_size: u32,
    pub status: u32,
    pub reason: u32,
    pub stage: u32,
    pub byte_offset: u64,
    pub location_flags: u32,
    pub offset_space: u32,
    pub function_index: u32,
    pub pc: u32,
    pub debug_line: u32,
    pub message_buffer: *mut c_char,
    pub message_capacity: u32,
    pub message_required_bytes: u64,
    pub message_truncated: u32,
}

#[repr(C)]
pub struct LibraryInfoEx {
    pub struct_size: u32,
    pub product_major: u32,
    pub product_minor: u32,
    pub product_patch: u32,
    pub api_major: u32,
    pub api_minor: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub format_major: u32,
    pub format_minor_min: u32,
    pub format_minor_max: u32,
    pub capabilities: u64,
}

#[repr(C)]
pub struct ProgramInfoEx {
    pub struct_size: u32,
    pub size_x: u32,
    pub size_y: u32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub has_emission: u32,
    pub emission_color: Color,
    pub emission_offset_x: f32,
    pub emission_offset_y: f32,
    pub emission_radius: f32,
    pub format_major: u32,
    pub format_minor: u32,
    pub container_flags: u32,
}

pub const INPUT_COLOR: u32 = 0;
pub const INPUT_F32: u32 = 1;
pub const INPUT_U32: u32 = 2;

#[repr(C)]
pub struct InputInfoEx {
    pub struct_size: u32,
    pub flags: u32,
    pub input_index: u32,
    pub kind: u32,
    pub name: Utf8View,
    pub color_default: Color,
    pub f32_default: f32,
    pub u32_default: u32,
}

#[repr(C)]
pub struct ParameterValueEx {
    pub struct_size: u32,
    pub flags: u32,
    pub kind: u32,
    pub color: Color,
    pub f32: f32,
    pub u32: u32,
}

/// `IPROP_GENERATE_PART_OUTPUTS`: required for any program that declares
/// part outputs.
pub const GENERATE_PART_OUTPUTS: u32 = 1;

#[repr(C)]
pub struct GenerateOptionsEx {
    pub struct_size: u32,
    pub flags: u32,
    pub seed: u32,
    pub size_x: u32,
    pub size_y: u32,
}

pub enum Cancellation {}

#[repr(C)]
pub struct ExecutionLimitsEx {
    pub struct_size: u32,
    pub flags: u32,
    pub cancellation: *const Cancellation,
    pub poll: Option<unsafe extern "C" fn(*mut c_void) -> u32>,
    pub poll_context: *mut c_void,
}

#[repr(C)]
pub struct ResultStatsEx {
    pub struct_size: u32,
    pub flags: u32,
    pub image_byte_count: u64,
    pub output_element_count: u64,
}

pub const PIXEL_FORMAT_RGBA8: u32 = 1;
pub const PIXEL_FORMAT_A8: u32 = 2;

#[repr(C)]
pub struct ImageViewEx {
    pub struct_size: u32,
    pub flags: u32,
    pub width: u32,
    pub height: u32,
    pub byte_count: u64,
    pub row_stride: u64,
    pub pixel_format: u32,
    pub alpha_mode: u32,
    pub origin: u32,
    pub pixels: *const u8,
}

pub const OUTPUT_POINT: u32 = 0;
pub const OUTPUT_RECT: u32 = 1;
pub const OUTPUT_CIRCLE: u32 = 2;
pub const OUTPUT_PART: u32 = 3;

#[repr(C)]
pub struct ResultOutputViewEx {
    pub struct_size: u32,
    pub flags: u32,
    pub output_index: u32,
    pub owner: u32,
    pub kind: u32,
    pub is_list: u32,
    pub element_count: u32,
    pub stride_floats: u32,
    pub name: Utf8View,
    pub values: *const f32,
}

#[repr(C)]
pub struct OutputSlotEx {
    pub struct_size: u32,
    pub flags: u32,
    pub output_index: u32,
    pub owner: u32,
    pub kind: u32,
    pub is_list: u32,
    pub element_count: u32,
    pub name: Utf8View,
}

#[repr(C)]
pub struct PartSnapshotEx {
    pub struct_size: u32,
    pub flags: u32,
    pub output_index: u32,
    pub element_index: u32,
    pub id: i32,
    pub source_id: i32,
    pub shape_kind: u32,
    pub appearance_kind: u32,
    pub shape_resource: u32,
    pub region_index: u32,
    pub texture_resource: u32,
    pub tint: Color,
    pub d4: u32,
    pub translation_x: i32,
    pub translation_y: i32,
    pub source_scale: PointValue,
    pub target_scale: PointValue,
    pub source_anchor: PointValue,
    pub center: PointValue,
    pub bounds_origin: PointValue,
    pub bounds_size: PointValue,
    pub source_d4: u32,
    pub source_origin_x: i32,
    pub source_origin_y: i32,
    pub texture_d4: u32,
    pub texture_origin_x: i32,
    pub texture_origin_y: i32,
}

pub const RESOURCE_GEOMETRY: u32 = 1;
pub const RESOURCE_RASTER: u32 = 2;

#[repr(C)]
pub struct ResourceInfoEx {
    pub struct_size: u32,
    pub flags: u32,
    pub resource_id: u32,
    pub kind: u32,
    pub pixel_format: u32,
    pub width: u32,
    pub height: u32,
    pub row_stride: u64,
    pub byte_count: u64,
    pub data: *const u8,
    pub scale: PointValue,
    pub vertex_count: u32,
    pub edge_count: u32,
    pub ring_count: u32,
    pub region_count: u32,
}

#[repr(C)]
pub struct RingInfoEx {
    pub struct_size: u32,
    pub flags: u32,
    pub ring_index: u32,
    pub vertex_count: u32,
    pub parent_ring: u32,
    pub is_hole: u32,
}

#[repr(C)]
pub struct RegionInfoEx {
    pub struct_size: u32,
    pub flags: u32,
    pub region_index: u32,
    pub outer_ring: u32,
    pub hole_count: u32,
    pub source_id: i32,
    pub area: f32,
    pub center: PointValue,
    pub bounds_origin: PointValue,
    pub bounds_size: PointValue,
}

pub const AUX_IMAGE_NORMAL: u32 = 1;
pub const AUX_IMAGE_ROUGHNESS: u32 = 2;
pub const AUX_IMAGE_METALLIC: u32 = 3;
pub const AUX_IMAGE_AO: u32 = 4;
pub const AUX_IMAGE_EMISSION: u32 = 5;
pub const AUX_IMAGE_TRANSMISSION: u32 = 6;
pub const AUX_IMAGE_SUBSURFACE: u32 = 7;
pub const AUX_IMAGE_THICKNESS: u32 = 8;
pub const AUX_IMAGE_CLEARCOAT: u32 = 9;
pub const AUX_IMAGE_CLEARCOAT_ROUGHNESS: u32 = 10;
pub const AUX_IMAGE_SPECULAR: u32 = 11;
pub const AUX_IMAGE_ANISOTROPY: u32 = 12;
pub const AUX_IMAGE_AUTHORED: u32 = 1;
pub const AUX_IMAGE_DERIVED: u32 = 2;

#[repr(C)]
pub struct AuxImageInfoEx {
    pub struct_size: u32,
    pub flags: u32,
    pub image_index: u32,
    pub kind: u32,
    pub name: Utf8View,
}

#[repr(C)]
pub struct AuxImageViewEx {
    pub struct_size: u32,
    pub flags: u32,
    pub image_index: u32,
    pub kind: u32,
    pub source: u32,
    pub width: u32,
    pub height: u32,
    pub byte_count: u64,
    pub row_stride: u64,
    pub pixel_format: u32,
    pub alpha_mode: u32,
    pub origin: u32,
    pub name: Utf8View,
    pub pixels: *const u8,
}

#[repr(C)]
pub struct DerivedNormalEx {
    pub struct_size: u32,
    pub flags: u32,
    pub depth: f32,
    pub rounding: f32,
    pub detail: f32,
}

#[repr(C)]
pub struct MeshContractEx {
    pub struct_size: u32,
    pub flags: u32,
    pub has_contract: u32,
    pub region_count: u32,
    pub draw_count: u32,
}

#[repr(C)]
pub struct MeshRegionInfoEx {
    pub struct_size: u32,
    pub flags: u32,
    pub region_index: u32,
    pub optional: u32,
    pub name: Utf8View,
}

#[repr(C)]
pub struct MeshDrawInfoEx {
    pub struct_size: u32,
    pub flags: u32,
    pub draw_index: u32,
    pub region_index: u32,
    pub width: u32,
    pub height: u32,
}

// The two leaf records of a host mesh are frozen: they carry no struct_size.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MeshTriangle {
    pub triangle_index: u32,
    pub local_uv: [f32; 6],
}

#[repr(C)]
pub struct MeshRegion {
    pub name: Utf8View,
    pub triangles: *const MeshTriangle,
    pub triangle_count: u64,
}

#[repr(C)]
pub struct MeshEx {
    pub struct_size: u32,
    pub flags: u32,
    pub indices: *const u32,
    pub index_count: u64,
    pub global_uvs: *const f32,
    pub regions: *const MeshRegion,
    pub region_count: u32,
}

pub enum Program {}
pub enum Parameters {}
pub enum ResultHandle {}

unsafe extern "C" {
    pub fn iprop_library_query_ex(out: *mut LibraryInfoEx, error: *mut ErrorEx) -> Status;

    pub fn iprop_program_load_ex(
        bytes: *const u8,
        byte_count: u64,
        out: *mut *mut Program,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_program_free(program: *mut Program);
    pub fn iprop_program_query(
        program: *const Program,
        out: *mut ProgramInfoEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_program_input_count(
        program: *const Program,
        out: *mut u32,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_program_input_get(
        program: *const Program,
        index: u32,
        out: *mut InputInfoEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_program_aux_image_count(
        program: *const Program,
        out: *mut u32,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_program_aux_image_get(
        program: *const Program,
        index: u32,
        out: *mut AuxImageInfoEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_program_mesh_contract(
        program: *const Program,
        out: *mut MeshContractEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_program_mesh_region_get(
        program: *const Program,
        region_index: u32,
        out: *mut MeshRegionInfoEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_program_mesh_draw_get(
        program: *const Program,
        draw_index: u32,
        out: *mut MeshDrawInfoEx,
        error: *mut ErrorEx,
    ) -> Status;

    pub fn iprop_parameters_create(
        program: *const Program,
        out: *mut *mut Parameters,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_parameters_free(parameters: *mut Parameters);
    pub fn iprop_parameters_set_named(
        parameters: *mut Parameters,
        name: Utf8View,
        value: *const ParameterValueEx,
        error: *mut ErrorEx,
    ) -> Status;

    pub fn iprop_cancellation_create(out: *mut *mut Cancellation, error: *mut ErrorEx) -> Status;
    pub fn iprop_cancellation_cancel(token: *mut Cancellation);
    pub fn iprop_cancellation_is_cancelled(token: *const Cancellation) -> u32;
    pub fn iprop_cancellation_free(token: *mut Cancellation);

    pub fn iprop_generate_mesh(
        program: *const Program,
        options: *const GenerateOptionsEx,
        parameters: *const Parameters,
        limits: *const ExecutionLimitsEx,
        derived: *const DerivedNormalEx,
        mesh: *const MeshEx,
        out: *mut *mut ResultHandle,
        error: *mut ErrorEx,
    ) -> Status;

    pub fn iprop_result_free(result: *mut ResultHandle);
    pub fn iprop_result_query_image(
        result: *const ResultHandle,
        out: *mut ImageViewEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_query_stats(
        result: *const ResultHandle,
        out: *mut ResultStatsEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_output_count(
        result: *const ResultHandle,
        out: *mut u32,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_output_slot(
        result: *const ResultHandle,
        index: u32,
        out: *mut OutputSlotEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_output_get(
        result: *const ResultHandle,
        index: u32,
        out: *mut ResultOutputViewEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_output_part(
        result: *const ResultHandle,
        index: u32,
        element: u32,
        out: *mut PartSnapshotEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_resource_count(
        result: *const ResultHandle,
        out: *mut u32,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_resource_get(
        result: *const ResultHandle,
        resource_id: u32,
        out: *mut ResourceInfoEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_resource_ring(
        result: *const ResultHandle,
        resource_id: u32,
        ring_index: u32,
        out: *mut RingInfoEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_resource_ring_copy_vertices(
        result: *const ResultHandle,
        resource_id: u32,
        ring_index: u32,
        out: *mut PointValue,
        out_capacity: u64,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_resource_region(
        result: *const ResultHandle,
        resource_id: u32,
        region_index: u32,
        out: *mut RegionInfoEx,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_resource_region_hole(
        result: *const ResultHandle,
        resource_id: u32,
        region_index: u32,
        hole_index: u32,
        out_ring: *mut u32,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_aux_image_count(
        result: *const ResultHandle,
        out: *mut u32,
        error: *mut ErrorEx,
    ) -> Status;
    pub fn iprop_result_aux_image_get(
        result: *const ResultHandle,
        index: u32,
        out: *mut AuxImageViewEx,
        error: *mut ErrorEx,
    ) -> Status;
}

#[cfg(test)]
mod layout {
    use super::*;
    use std::mem::{offset_of, size_of};

    // Sizes and offsets a C compiler gives the header's records on 64-bit
    // targets (pointers of eight bytes, natural alignment).
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn records_match_the_c_header() {
        include!("layout_pins.rs");
    }
}
