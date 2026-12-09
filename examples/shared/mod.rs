//! Screenshot mode of the examples: with `IPROP_SCREENSHOT` set to a PNG path,
//! the camera draws into an offscreen 1280x720 image, which works even where
//! the window is hidden or the screen is locked. Once the scene is ready the
//! image is saved and the app quits.

use std::path::PathBuf;

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

#[derive(Resource)]
pub struct Shot {
    image: Handle<Image>,
    path: PathBuf,
    frames: u32,
}

/// In screenshot mode, the target for the camera: an offscreen image.
pub fn screenshot_target(
    commands: &mut Commands,
    images: &mut Assets<Image>,
) -> Option<RenderTarget> {
    let path = std::env::var_os("IPROP_SCREENSHOT")?;
    let image = Image::new_target_texture(
        1280,
        720,
        TextureFormat::Rgba8Unorm,
        Some(TextureFormat::Rgba8UnormSrgb),
    );
    let image = images.add(image);
    commands.insert_resource(Shot {
        image: image.clone(),
        path: path.into(),
        frames: 0,
    });
    Some(RenderTarget::Image(image.into()))
}

/// Counts frames once `ready`, saves the image, then quits.
pub fn save_when_ready(
    ready: bool,
    commands: &mut Commands,
    shot: Option<ResMut<Shot>>,
    exit: &mut MessageWriter<AppExit>,
) {
    let Some(mut shot) = shot else {
        return;
    };
    if !ready {
        return;
    }
    shot.frames += 1;
    if shot.frames == 10 {
        commands
            .spawn(Screenshot::image(shot.image.clone()))
            .observe(save_to_disk(shot.path.clone()));
    }
    if shot.frames == 40 {
        exit.write(AppExit::Success);
    }
}
