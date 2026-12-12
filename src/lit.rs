//! Lit quads (feature `pbr`): a prop as a flat mesh with Bevy's
//! [`StandardMaterial`], its normal map lit by Bevy's own lights.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, Mesh3d, PrimitiveTopology};
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use bevy::prelude::*;

use crate::plugin::{
    Generating, IpropGenerated, IpropProgram, IpropSampler, Source, abandoned, color_image,
    data_image, request_changed, request_reloaded, start, take_finished,
};
use crate::runtime::{DerivedNormal, Request};

pub(crate) fn build(app: &mut App) {
    app.add_systems(
        Update,
        (
            abandoned::<IpropQuad>,
            request_changed::<IpropQuad>,
            request_reloaded::<IpropQuad>,
            start::<IpropQuad>,
            finish_quads,
        )
            .chain(),
    );
}

/// Draws a program on this entity as a lit quad in the XY plane, facing +Z:
/// a [`Mesh3d`] with a [`StandardMaterial`] that wears the prop's image and
/// normal map, so Bevy's lights shade its relief. The prop's origin sits at
/// the entity's translation.
///
/// A quad always has a normal map: the program's own when it publishes one,
/// otherwise one derived from the image with the request's
/// [`DerivedNormal`] settings, or the defaults.
///
/// Like [`IpropSprite`](crate::IpropSprite), it generates when added, changed
/// or reloaded, on Bevy's compute task pool, and leaves [`IpropGenerated`] or
/// [`IpropFailed`](crate::IpropFailed) behind.
#[derive(Component, Clone, Debug)]
#[require(Transform, Visibility)]
pub struct IpropQuad {
    /// The program to draw.
    pub program: Handle<IpropProgram>,
    /// The seed, inputs and limits.
    pub request: Request,
    /// Image pixels per world unit.
    pub pixels_per_unit: f32,
}

impl IpropQuad {
    /// A quad of `program` generated for `request`, 16 pixels per unit.
    pub fn new(program: Handle<IpropProgram>, request: Request) -> Self {
        IpropQuad {
            program,
            request,
            pixels_per_unit: 16.0,
        }
    }

    /// Sets the image pixels per world unit.
    pub fn with_pixels_per_unit(mut self, pixels_per_unit: f32) -> Self {
        self.pixels_per_unit = pixels_per_unit;
        self
    }
}

impl Source for IpropQuad {
    fn program(&self) -> &Handle<IpropProgram> {
        &self.program
    }

    fn request(&self) -> Request {
        let mut request = self.request.clone();
        request
            .derive_normal
            .get_or_insert_with(DerivedNormal::default);
        request
    }
}

/// A quad of `size` image pixels in the XY plane, facing +Z, with the pixel
/// `origin` (from the upper left, +Y down) at the local origin. UV (0, 0) is
/// the upper left of the image and the tangents follow +X, so a normal map
/// with +Y up shades as drawn.
pub fn quad_mesh(size: UVec2, origin: Vec2, pixels_per_unit: f32) -> Mesh {
    let left = -origin.x / pixels_per_unit;
    let right = (size.x as f32 - origin.x) / pixels_per_unit;
    let top = origin.y / pixels_per_unit;
    let bottom = (origin.y - size.y as f32) / pixels_per_unit;
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [left, top, 0.0],
            [right, top, 0.0],
            [right, bottom, 0.0],
            [left, bottom, 0.0],
        ],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0, 0.0, 0.0, 1.0]; 4])
    .with_inserted_indices(Indices::U16(vec![0, 3, 2, 0, 2, 1]))
}

/// The material of a lit quad: the image as base colour, the normal map, a
/// cutout at half alpha (crisp edges, no sorting), fully rough and seen from
/// both sides.
pub fn quad_material(image: Handle<Image>, normal: Option<Handle<Image>>) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(image),
        normal_map_texture: normal,
        alpha_mode: AlphaMode::Mask(0.5),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        reflectance: 0.0,
        double_sided: true,
        cull_mode: None,
        ..default()
    }
}

fn finish_quads(
    mut commands: Commands,
    mut quads: Query<(Entity, &mut Generating<IpropQuad>, &IpropQuad)>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    sampler: Res<IpropSampler>,
) {
    for (entity, mut generating, quad) in &mut quads {
        let Some((generated, origin)) = take_finished(&mut commands, entity, &mut generating)
        else {
            continue;
        };
        let image = images.add(color_image(&generated, &sampler.0));
        let normal = generated
            .normal()
            .map(|normal| images.add(data_image(normal, &sampler.0)));
        let size = UVec2::new(generated.width, generated.height);
        let mesh = meshes.add(quad_mesh(size, origin, quad.pixels_per_unit));
        let material = materials.add(quad_material(image.clone(), normal.clone()));
        commands.entity(entity).insert((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            IpropGenerated::new(generated, image, normal, origin, quad.pixels_per_unit),
        ));
    }
}
