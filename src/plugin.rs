//! The plugin: the `.iprop` asset and its loader, generation on Bevy's
//! compute task pool, and the 2D sprite.

use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext, RenderAssetUsages};
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use wgpu_types::{Extent3d, TextureDimension, TextureFormat};

use crate::runtime::{
    self, AuxImage, Cancellation, Generated, Output, Program, Request, Resource, Stats,
};

/// Adds Infinite Props to an app: the [`IpropProgram`] asset with its loader
/// for `.iprop` files, and the systems that generate [`IpropSprite`]s (and,
/// with the `pbr` feature, `IpropQuad`s).
///
/// Images are sampled with nearest filtering by default, which keeps pixel
/// art crisp; [`IpropPlugin::with_sampler`] picks another sampler.
#[non_exhaustive]
#[derive(Clone, Debug)]
pub struct IpropPlugin {
    /// The sampler of every generated image.
    pub sampler: ImageSampler,
}

impl Default for IpropPlugin {
    fn default() -> Self {
        IpropPlugin {
            sampler: ImageSampler::nearest(),
        }
    }
}

impl IpropPlugin {
    /// Samples generated images with `sampler`, such as
    /// [`ImageSampler::linear`] for smooth scaling.
    pub fn with_sampler(mut self, sampler: ImageSampler) -> Self {
        self.sampler = sampler;
        self
    }
}

#[derive(Resource, Clone)]
pub(crate) struct IpropSampler(pub(crate) ImageSampler);

impl Plugin for IpropPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<IpropProgram>()
            .register_asset_loader(IpropProgramLoader)
            .insert_resource(IpropSampler(self.sampler.clone()))
            .add_systems(
                Update,
                (
                    abandoned::<IpropSprite>,
                    request_changed::<IpropSprite>,
                    request_reloaded::<IpropSprite>,
                    start::<IpropSprite>,
                    finish_sprites,
                )
                    .chain(),
            );
        #[cfg(feature = "pbr")]
        crate::lit::build(app);
    }
}

// ---- the asset ------------------------------------------------------------------

/// A loaded `.iprop` program. It dereferences to [`runtime::Program`], so a
/// system can also generate from it directly.
#[derive(Asset, TypePath, Clone, Debug)]
pub struct IpropProgram {
    program: Arc<Program>,
}

impl IpropProgram {
    /// Wraps a program loaded without the asset server.
    pub fn new(program: Program) -> Self {
        IpropProgram {
            program: Arc::new(program),
        }
    }

    /// The shared program, for generating on another thread.
    pub fn program(&self) -> &Arc<Program> {
        &self.program
    }
}

impl std::ops::Deref for IpropProgram {
    type Target = Program;

    fn deref(&self) -> &Program {
        &self.program
    }
}

/// Why an `.iprop` file did not load.
#[derive(Debug)]
#[non_exhaustive]
pub enum IpropLoadError {
    /// The file could not be read.
    Io(std::io::Error),
    /// The runtime rejected the bytes.
    Program(runtime::Error),
}

impl fmt::Display for IpropLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IpropLoadError::Io(error) => write!(f, "cannot read the program: {error}"),
            IpropLoadError::Program(error) => write!(f, "invalid program: {error}"),
        }
    }
}

impl std::error::Error for IpropLoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            IpropLoadError::Io(error) => Some(error),
            IpropLoadError::Program(error) => Some(error),
        }
    }
}

/// Loads `.iprop` files as [`IpropProgram`]s and validates them.
#[derive(Default, TypePath)]
pub struct IpropProgramLoader;

impl AssetLoader for IpropProgramLoader {
    type Asset = IpropProgram;
    type Settings = ();
    type Error = IpropLoadError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _context: &mut LoadContext<'_>,
    ) -> Result<IpropProgram, IpropLoadError> {
        let mut bytes = Vec::new();
        reader
            .read_to_end(&mut bytes)
            .await
            .map_err(IpropLoadError::Io)?;
        Program::load(&bytes)
            .map(IpropProgram::new)
            .map_err(IpropLoadError::Program)
    }

    fn extensions(&self) -> &[&str] {
        &["iprop"]
    }
}

// ---- images ---------------------------------------------------------------------

fn rgba_image(
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    format: TextureFormat,
    sampler: &ImageSampler,
) -> Image {
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        format,
        RenderAssetUsages::default(),
    );
    image.sampler = sampler.clone();
    image
}

/// The generated image as a Bevy [`Image`]: sRGB RGBA8 with straight alpha,
/// as the runtime made it.
pub fn color_image(generated: &Generated, sampler: &ImageSampler) -> Image {
    rgba_image(
        generated.width,
        generated.height,
        generated.rgba.clone(),
        TextureFormat::Rgba8UnormSrgb,
        sampler,
    )
}

/// An auxiliary image, such as the normal map, as a Bevy [`Image`]: linear
/// RGBA8, since its bytes are data rather than colour.
pub fn data_image(image: &AuxImage, sampler: &ImageSampler) -> Image {
    rgba_image(
        image.width,
        image.height,
        image.rgba.clone(),
        TextureFormat::Rgba8Unorm,
        sampler,
    )
}

// ---- what a generation leaves on the entity -------------------------------------

/// What the last successful generation of an entity made: its images and its
/// outputs. It is replaced each time the entity generates again.
#[non_exhaustive]
#[derive(Component, Clone, Debug)]
pub struct IpropGenerated {
    /// The prop's image.
    pub image: Handle<Image>,
    /// Its normal map, when the program published one or one was derived.
    pub normal: Option<Handle<Image>>,
    /// Every output slot, with values in pixels from the image's upper left
    /// corner, +Y down: [`IpropGenerated::local`] maps them onto the entity.
    pub outputs: Vec<Output>,
    /// The resources part outputs refer to.
    pub resources: Vec<Resource>,
    /// The generation's counters.
    pub stats: Stats,
    /// The image size in pixels.
    pub size: UVec2,
    /// Where the prop stands in the image, in pixels from the upper left.
    pub origin: Vec2,
    /// Image pixels per world unit: 1 for a sprite.
    pub pixels_per_unit: f32,
}

impl IpropGenerated {
    /// A root output by name.
    pub fn output(&self, name: &str) -> Option<&Output> {
        self.outputs
            .iter()
            .find(|output| output.owner == 0 && output.name == name)
    }

    /// Maps a point in image pixels (from the upper left, +Y down) to the
    /// entity's local space (from the prop's origin, +Y up, in world units).
    pub fn local(&self, pixel: [f32; 2]) -> Vec2 {
        Vec2::new(pixel[0] - self.origin.x, self.origin.y - pixel[1]) / self.pixels_per_unit
    }

    pub(crate) fn new(
        generated: Generated,
        image: Handle<Image>,
        normal: Option<Handle<Image>>,
        origin: Vec2,
        scale: f32,
    ) -> Self {
        IpropGenerated {
            image,
            normal,
            outputs: generated.outputs,
            resources: generated.resources,
            stats: generated.stats,
            size: UVec2::new(generated.width, generated.height),
            origin,
            pixels_per_unit: scale,
        }
    }
}

/// The error of the last generation of an entity, which failed. The previous
/// image stays. Changing the request tries again.
#[derive(Component, Clone, Debug)]
pub struct IpropFailed(pub runtime::Error);

// ---- generation -----------------------------------------------------------------

/// A component that asks for a generation.
pub(crate) trait Source: Component {
    fn program(&self) -> &Handle<IpropProgram>;
    fn request(&self) -> Request;
}

// Marks an entity whose source changed or whose program (re)loaded.
#[derive(Component)]
pub(crate) struct Pending<C>(PhantomData<C>);

impl<C> Pending<C> {
    fn new() -> Self {
        Pending(PhantomData)
    }
}

pub(crate) struct Finished {
    pub(crate) result: runtime::Result<Generated>,
    /// The program's origin, scaled to the generated size.
    pub(crate) origin: Vec2,
}

// A generation in flight. Replacing or dropping it cancels the native call.
#[derive(Component)]
pub(crate) struct Generating<C> {
    pub(crate) task: Task<Finished>,
    cancel: Cancellation,
    marker: PhantomData<C>,
}

impl<C> Drop for Generating<C> {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

// An entity that lost its source drops its generation, which cancels the native
// call: nothing else would stop a program that never ends.
pub(crate) fn abandoned<C: Source>(
    mut commands: Commands,
    orphans: Query<Entity, (With<Generating<C>>, Without<C>)>,
) {
    for entity in &orphans {
        commands.entity(entity).remove::<Generating<C>>();
    }
}

pub(crate) fn request_changed<C: Source>(
    mut commands: Commands,
    changed: Query<Entity, Changed<C>>,
) {
    for entity in &changed {
        commands.entity(entity).insert(Pending::<C>::new());
    }
}

pub(crate) fn request_reloaded<C: Source>(
    mut commands: Commands,
    mut events: MessageReader<AssetEvent<IpropProgram>>,
    sources: Query<(Entity, &C)>,
) {
    for event in events.read() {
        let (AssetEvent::Modified { id } | AssetEvent::LoadedWithDependencies { id }) = *event
        else {
            continue;
        };
        for (entity, source) in &sources {
            if source.program().id() == id {
                commands.entity(entity).insert(Pending::<C>::new());
            }
        }
    }
}

pub(crate) fn start<C: Source>(
    mut commands: Commands,
    pending: Query<(Entity, &C), With<Pending<C>>>,
    programs: Res<Assets<IpropProgram>>,
) {
    for (entity, source) in &pending {
        // Wait for the program; a later load event or change asks again.
        let Some(program) = programs.get(source.program()) else {
            continue;
        };
        let program = Arc::clone(program.program());
        let mut request = source.request();
        let cancel = Cancellation::new();
        request.limits.cancellation = Some(cancel.clone());
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let result = program.generate(&request);
            let info = program.info();
            let origin = match &result {
                Ok(generated) if info.width > 0 && info.height > 0 => Vec2::new(
                    info.origin[0] * generated.width as f32 / info.width as f32,
                    info.origin[1] * generated.height as f32 / info.height as f32,
                ),
                _ => Vec2::from(info.origin),
            };
            Finished { result, origin }
        });
        commands
            .entity(entity)
            .remove::<Pending<C>>()
            .insert(Generating::<C> {
                task,
                cancel,
                marker: PhantomData,
            });
    }
}

// Takes the result of a finished generation, or logs and records its error.
pub(crate) fn take_finished<C: Source>(
    commands: &mut Commands,
    entity: Entity,
    generating: &mut Generating<C>,
) -> Option<(Generated, Vec2)> {
    let finished = check_ready(&mut generating.task)?;
    commands.entity(entity).remove::<Generating<C>>();
    match finished.result {
        Ok(generated) => {
            commands.entity(entity).remove::<IpropFailed>();
            Some((generated, finished.origin))
        }
        Err(error) => {
            warn!("Infinite Props generation failed on {entity}: {error}");
            commands.entity(entity).insert(IpropFailed(error));
            None
        }
    }
}

// ---- sprites --------------------------------------------------------------------

/// Draws a program on this entity as a 2D [`Sprite`], anchored at the
/// program's origin, one image pixel per world unit.
///
/// The sprite generates when it is added, whenever the component changes and
/// whenever its program reloads. Generation runs on Bevy's
/// [`AsyncComputeTaskPool`]; until it finishes the entity keeps its previous
/// image. Then [`IpropGenerated`] holds the images and outputs, or
/// [`IpropFailed`] the error.
#[derive(Component, Clone, Debug)]
#[require(Sprite)]
pub struct IpropSprite {
    /// The program to draw.
    pub program: Handle<IpropProgram>,
    /// The seed, inputs and limits.
    pub request: Request,
}

impl IpropSprite {
    /// A sprite of `program` generated for `request`.
    pub fn new(program: Handle<IpropProgram>, request: Request) -> Self {
        IpropSprite { program, request }
    }
}

impl Source for IpropSprite {
    fn program(&self) -> &Handle<IpropProgram> {
        &self.program
    }

    fn request(&self) -> Request {
        self.request.clone()
    }
}

fn finish_sprites(
    mut commands: Commands,
    mut sprites: Query<(Entity, &mut Generating<IpropSprite>, &mut Sprite)>,
    mut images: ResMut<Assets<Image>>,
    sampler: Res<IpropSampler>,
) {
    for (entity, mut generating, mut sprite) in &mut sprites {
        let Some((generated, origin)) = take_finished(&mut commands, entity, &mut generating)
        else {
            continue;
        };
        let image = images.add(color_image(&generated, &sampler.0));
        let normal = generated
            .normal()
            .map(|normal| images.add(data_image(normal, &sampler.0)));
        sprite.image = image.clone();
        // An anchor is relative to the centre, +Y up.
        let size = Vec2::new(generated.width as f32, generated.height as f32);
        let anchor = Vec2::new(origin.x / size.x - 0.5, 0.5 - origin.y / size.y);
        commands.entity(entity).insert((
            Anchor(anchor),
            IpropGenerated::new(generated, image, normal, origin, 1.0),
        ));
    }
}
