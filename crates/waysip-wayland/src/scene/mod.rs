//! A frame shown as parts the compositor puts together: solid rectangles (single-pixel
//! buffers stretched by viewports) and small images, each on a subsurface of its own, so a
//! moving selection only moves subsurfaces.

use std::collections::HashMap;

use smithay_client_toolkit::compositor::Region;
use smithay_client_toolkit::shm::slot::{Buffer as SlotBuffer, SlotPool};
use smithay_client_toolkit::subcompositor::SubcompositorState;
use wayland_client::protocol::{
    wl_buffer::WlBuffer, wl_shm, wl_subsurface::WlSubsurface, wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::wp::single_pixel_buffer::v1::client::wp_single_pixel_buffer_manager_v1::WpSinglePixelBufferManagerV1;
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};
use waysip_core::{Color, Rect};

use crate::WaylandError;
use crate::connection::State;

#[cfg(test)]
mod tests;

/// A solid rectangle of a scene, in the surface's logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solid {
    /// Where it is.
    pub rect: Rect,
    /// Its colour (not premultiplied).
    pub color: Color,
}

/// An image of a scene: `size` logical pixels at `at`, drawn at `pixels`, premultiplied
/// ARGB in native order row by row (`pixels.0 * 4` bytes a row).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Image<'a> {
    /// Its top-left corner, in the surface's logical pixels.
    pub at: (i32, i32),
    /// Its size in logical pixels.
    pub size: (i32, i32),
    /// Its size in pixels.
    pub pixels: (i32, i32),
    /// The pixels.
    pub data: &'a [u8],
}

/// What a surface shows: solids under images, each list bottom first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene<'a> {
    /// The solid rectangles, which should not overlap (`waysip_core::paint`).
    pub solids: Vec<Solid>,
    /// The images, over the solids.
    pub images: Vec<Image<'a>>,
}

/// A single-pixel buffer's colour: premultiplied, each channel scaled to `u32`.
pub(crate) fn premultiplied(color: Color) -> [u32; 4] {
    let channel = |v: f64| (v.clamp(0.0, 1.0) * f64::from(u32::MAX)).round() as u32;
    let a = color.a.clamp(0.0, 1.0);
    [
        channel(color.r * a),
        channel(color.g * a),
        channel(color.b * a),
        channel(a),
    ]
}

/// A single-pixel buffer's user data: the compositor's releases of it mean nothing, it is
/// shown on any number of surfaces.
#[derive(Debug)]
pub(crate) struct SinglePixel;

impl Dispatch<WlBuffer, SinglePixel> for State {
    fn event(
        _: &mut Self,
        _: &WlBuffer,
        _: wayland_client::protocol::wl_buffer::Event,
        _: &SinglePixel,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

wayland_client::delegate_noop!(State: ignore WpViewporter);
wayland_client::delegate_noop!(State: ignore WpViewport);
wayland_client::delegate_noop!(State: ignore WpSinglePixelBufferManagerV1);
wayland_client::delegate_noop!(State: ignore wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1);

impl Dispatch<wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1, WlSurface> for State {
    fn event(
        state: &mut Self,
        _: &wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::Event,
        surface: &WlSurface,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            state.raw.push_back(crate::connection::Raw::Scale {
                surface: surface.clone(),
                preferred: scale,
            });
        }
    }
}

/// One part of a scene: a subsurface with its viewport, taking no input.
#[derive(Debug)]
pub(crate) struct Part {
    pub surface: WlSurface,
    subsurface: WlSubsurface,
    viewport: WpViewport,
    /// Whether it shows a buffer.
    shown: bool,
    /// The image it shows, kept until the compositor lets go of it.
    image: Option<SlotBuffer>,
}

impl Drop for Part {
    fn drop(&mut self) {
        self.viewport.destroy();
        self.subsurface.destroy();
        self.surface.destroy();
    }
}

impl Part {
    /// Whether it shows a buffer.
    pub(crate) fn is_shown(&self) -> bool {
        self.shown
    }

    /// Shows nothing until shown again.
    fn hide(&mut self) {
        if self.shown {
            self.surface.attach(None, 0, 0);
            self.surface.commit();
            self.shown = false;
        }
    }
}

/// What a scene is made with: the protocols, the single-pixel buffers by colour, and the
/// images' memory.
#[derive(Debug)]
pub(crate) struct Parts {
    subcompositor: SubcompositorState,
    pub viewporter: WpViewporter,
    single_pixel: WpSinglePixelBufferManagerV1,
    no_input: Region,
    shm: smithay_client_toolkit::shm::Shm,
    solid_buffers: HashMap<[u32; 4], WlBuffer>,
    pool: Option<SlotPool>,
}

impl Parts {
    pub(crate) fn new(
        subcompositor: SubcompositorState,
        viewporter: WpViewporter,
        single_pixel: WpSinglePixelBufferManagerV1,
        no_input: Region,
        shm: smithay_client_toolkit::shm::Shm,
    ) -> Self {
        Self {
            subcompositor,
            viewporter,
            single_pixel,
            no_input,
            shm,
            solid_buffers: HashMap::new(),
            pool: None,
        }
    }

    /// The single-pixel buffer of `color`, made once.
    pub(crate) fn solid(&mut self, color: Color, qh: &QueueHandle<State>) -> WlBuffer {
        let key = premultiplied(color);
        self.solid_buffers
            .entry(key)
            .or_insert_with(|| {
                let [r, g, b, a] = key;
                self.single_pixel
                    .create_u32_rgba_buffer(r, g, b, a, qh, SinglePixel)
            })
            .clone()
    }

    /// A new part over `parent`, below `below` when given (else on top).
    fn part(&self, parent: &WlSurface, below: Option<&WlSurface>, qh: &QueueHandle<State>) -> Part {
        let (subsurface, surface) = self.subcompositor.create_subsurface(parent.clone(), qh);
        surface.set_input_region(Some(self.no_input.wl_region()));
        if let Some(sibling) = below {
            subsurface.place_below(sibling);
        }
        let viewport = self.viewporter.get_viewport(&surface, qh, ());
        Part {
            surface,
            subsurface,
            viewport,
            shown: false,
            image: None,
        }
    }

    /// Shows `scene` on `parent`'s parts, making the parts it needs; the caller commits
    /// `parent` to show it all at once.
    pub(crate) fn show(
        &mut self,
        parent: &WlSurface,
        solids: &mut Vec<Part>,
        images: &mut Vec<Part>,
        scene: &Scene<'_>,
        qh: &QueueHandle<State>,
    ) -> Result<(), WaylandError> {
        while solids.len() < scene.solids.len() {
            let part = self.part(parent, images.first().map(|p| &p.surface), qh);
            solids.push(part);
        }
        while images.len() < scene.images.len() {
            let part = self.part(parent, None, qh);
            images.push(part);
        }
        for (part, solid) in solids.iter_mut().zip(&scene.solids) {
            let buffer = self.solid(solid.color, qh);
            part.subsurface.set_position(solid.rect.x, solid.rect.y);
            part.viewport
                .set_destination(solid.rect.width.max(1), solid.rect.height.max(1));
            part.surface.attach(Some(&buffer), 0, 0);
            part.surface.damage_buffer(0, 0, 1, 1);
            part.surface.commit();
            part.shown = true;
        }
        for part in solids.iter_mut().skip(scene.solids.len()) {
            part.hide();
        }
        for (part, image) in images.iter_mut().zip(&scene.images) {
            let buffer = self.image(image)?;
            part.subsurface.set_position(image.at.0, image.at.1);
            part.viewport
                .set_destination(image.size.0.max(1), image.size.1.max(1));
            buffer
                .attach_to(&part.surface)
                .map_err(|e| WaylandError::Buffer {
                    width: image.pixels.0,
                    height: image.pixels.1,
                    source: std::io::Error::other(e.to_string()),
                })?;
            part.surface
                .damage_buffer(0, 0, image.pixels.0, image.pixels.1);
            part.surface.commit();
            part.shown = true;
            part.image = Some(buffer);
        }
        for part in images.iter_mut().skip(scene.images.len()) {
            part.hide();
        }
        Ok(())
    }

    /// Hides every part.
    pub(crate) fn hide(parts: &mut [Part]) {
        for part in parts {
            part.hide();
        }
    }

    /// A buffer holding `image`'s pixels.
    fn image(&mut self, image: &Image<'_>) -> Result<SlotBuffer, WaylandError> {
        let (width, height) = image.pixels;
        let error = |source: std::io::Error| WaylandError::Buffer {
            width,
            height,
            source,
        };
        let stride = width
            .checked_mul(4)
            .ok_or_else(|| error(std::io::Error::other("too big")))?;
        let len = usize::try_from(stride)
            .ok()
            .zip(usize::try_from(height).ok())
            .map(|(s, h)| s * h)
            .filter(|&len| len > 0 && len <= image.data.len())
            .ok_or_else(|| error(std::io::Error::other("the image's data is short")))?;
        let pool = match &mut self.pool {
            Some(pool) => pool,
            None => self.pool.insert(
                SlotPool::new(len, &self.shm)
                    .map_err(|e| error(std::io::Error::other(e.to_string())))?,
            ),
        };
        let (buffer, canvas) = pool
            .create_buffer(width, height, stride, wl_shm::Format::Argb8888)
            .map_err(|e| error(std::io::Error::other(e.to_string())))?;
        canvas[..len].copy_from_slice(&image.data[..len]);
        Ok(buffer)
    }
}
