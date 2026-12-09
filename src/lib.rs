#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

#[cfg(feature = "pbr")]
mod lit;
mod plugin;

/// The engine-free runtime: the [`infinite_props`] crate.
pub use infinite_props as runtime;
#[cfg(feature = "pbr")]
pub use lit::{IpropQuad, quad_material, quad_mesh};
pub use plugin::{
    IpropFailed, IpropGenerated, IpropLoadError, IpropPlugin, IpropProgram, IpropProgramLoader,
    IpropSprite, color_image, data_image,
};
pub use runtime::{DerivedNormal, InputValue, Request};

/// The plugin, its components and the request types.
pub mod prelude {
    #[cfg(feature = "pbr")]
    pub use crate::IpropQuad;
    pub use crate::{
        DerivedNormal, InputValue, IpropFailed, IpropGenerated, IpropPlugin, IpropProgram,
        IpropSprite, Request,
    };
}
