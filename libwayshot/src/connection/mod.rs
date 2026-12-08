//! Wayland connection setup and screenshot capture orchestration.

#[cfg(feature = "dmabuf")]
use std::path::Path;
use std::{
    cell::RefCell, collections::HashSet, fs::File, os::fd::AsFd, sync::atomic::Ordering, thread,
};

#[cfg(feature = "dmabuf")]
use gbm::{BufferObject, BufferObjectFlags, Device as GBMDevice};
use image::DynamicImage;
use memmap2::MmapMut;
use tracing::debug;
use wayland_client::{
    Connection, EventQueue, Proxy,
    globals::{GlobalList, registry_queue_init},
    protocol::{
        wl_compositor::WlCompositor,
        wl_output::{Transform, WlOutput},
        wl_shm::{self, WlShm},
        wl_surface::WlSurface,
    },
};
#[cfg(feature = "dmabuf")]
use wayland_protocols::wp::linux_dmabuf::zv1::client::{
    zwp_linux_buffer_params_v1, zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1,
};
use wayland_protocols::{
    ext::{
        foreign_toplevel_list::v1::client::{
            ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
            ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1,
        },
        image_capture_source::v1::client::{
            ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1,
            ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
        },
        image_copy_capture::v1::client::{
            ext_image_copy_capture_frame_v1::ExtImageCopyCaptureFrameV1,
            ext_image_copy_capture_manager_v1::{ExtImageCopyCaptureManagerV1, Options},
        },
    },
    wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    xdg::xdg_output::zv1::client::{
        zxdg_output_manager_v1::ZxdgOutputManagerV1, zxdg_output_v1::ZxdgOutputV1,
    },
};
use wayland_protocols_wlr::{
    layer_shell::v1::client::{
        zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
        zwlr_layer_surface_v1::{Anchor, ZwlrLayerSurfaceV1},
    },
    screencopy::v1::client::{
        zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1,
        zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
    },
};

#[cfg(feature = "dmabuf")]
use crate::dispatch::{Card, DMABUFState};
#[cfg(feature = "egl")]
use crate::egl::EGLImageGuard;
#[cfg(feature = "dmabuf")]
use crate::screencopy::{DMAFrameFormat, DMAFrameGuard};
use crate::{
    dispatch::{
        CaptureFrameState, ExtSessionGuard, FrameState, LayerShellState, OutputCaptureState,
        WayshotState,
    },
    error::{Error, Result},
    image_util,
    output::{OutputInfo, ToOutputInfo, wl_transform_to_core},
    region::{
        self, AsExtForeignToplevel, EmbeddedRegion, LogicalRegion, Position, Region,
        RegionCapturer, TopLevel,
    },
    screencopy::{FrameCopy, FrameData, FrameFormat, FrameGuard, OnDrop, create_shm_fd},
};

#[cfg(all(test, unix))]
mod tests;

/// Holds the active Wayland connection, bound protocol globals, and discovered outputs/toplevels.
///
/// # Example usage
///
/// ```ignore
/// use libwayshot::WayshotConnection;
/// let wayshot_connection = WayshotConnection::new()?;
/// let image_buffer = wayshot_connection.screenshot_all(false)?;
/// ```
#[derive(Debug)]
pub struct WayshotConnection {
    /// Underlying Wayland client connection.
    pub conn: Connection,
    /// Registry globals advertised by the compositor.
    pub globals: GlobalList,
    output_infos: Vec<OutputInfo>,
    toplevel_infos: Vec<TopLevel>,
    #[cfg(feature = "dmabuf")]
    pub(crate) dmabuf_state: Option<DMABUFState>,
    toplevel_capture_support: bool,
    image_copy_support: bool,
    #[cfg(feature = "dmabuf")]
    pub(crate) find_dmabuf: bool,
    pub(crate) registers: WayshotRegisters,
}

/// An in-flight capture frame from either `wlr-screencopy` or `ext-image-copy-capture`.
pub enum WayshotFrame {
    /// Frame created via `zwlr_screencopy_manager_v1`.
    WlrScreenshot(ZwlrScreencopyFrameV1),
    /// Frame created via `ext_image_copy_capture_session_v1`.
    ExtImageCopy(ExtImageCopyCaptureFrameV1),
}

impl WayshotFrame {
    /// Destroy a frame that won't be copied (after reading the formats from
    /// its state). `wayland-client` doesn't destroy it when it is dropped.
    pub fn destroy(self) {
        match self {
            WayshotFrame::WlrScreenshot(frame) => frame.destroy(),
            WayshotFrame::ExtImageCopy(frame) => frame.destroy(),
        }
    }
}

/// Target for capture or screencast operations: either a whole output or a single toplevel window.
#[derive(Debug, Clone)]
pub enum WayshotTarget {
    /// Capture an entire Wayland output (`wl_output`).
    Screen(WlOutput),
    /// Capture a foreign toplevel window (`ext_foreign_toplevel_handle_v1`).
    Toplevel(ExtForeignToplevelHandleV1),
}

impl From<OutputInfo> for WayshotTarget {
    fn from(value: OutputInfo) -> Self {
        Self::Screen(value.wl_output.clone())
    }
}

impl From<TopLevel> for WayshotTarget {
    fn from(value: TopLevel) -> Self {
        Self::Toplevel(value.handle.clone())
    }
}

impl WayshotTarget {
    /// Check if the target is alive or dead.
    ///
    /// During screencast, this distinguishes a closed target from other capture failures.
    pub fn is_alive(&self) -> bool {
        match self {
            Self::Screen(screen) => screen.is_alive(),
            Self::Toplevel(toplevel) => toplevel.is_alive(),
        }
    }

    /// Returns `true` if this target is a [`WayshotTarget::Screen`].
    pub fn is_screen(&self) -> bool {
        matches!(self, WayshotTarget::Screen(_))
    }

    /// Returns `true` if this target is a [`WayshotTarget::Toplevel`].
    pub fn is_toplevel(&self) -> bool {
        matches!(self, WayshotTarget::Toplevel(_))
    }
}

pub(crate) struct WayshotRegisters {
    pub layer_event_queue: RefCell<EventQueue<LayerShellState>>,
    pub capture_event_queue: RefCell<EventQueue<CaptureFrameState>>,
    pub output_event_queue: RefCell<EventQueue<OutputCaptureState>>,
    pub zxdg_output_manager: ZxdgOutputManagerV1,
    #[allow(unused)]
    pub toplevel_list: Option<ExtForeignToplevelListV1>,
    pub layer_shell: Option<ZwlrLayerShellV1>,
    pub compositor: WlCompositor,
    pub viewporter: Option<WpViewporter>,
    pub shm: WlShm,
    pub screencopy_manager: Option<ZwlrScreencopyManagerV1>,
    pub image_copy_capture_manager: Option<ExtImageCopyCaptureManagerV1>,
    pub output_image_management: Option<ExtOutputImageCaptureSourceManagerV1>,
    pub toplevel_source_manager: Option<ExtForeignToplevelImageCaptureSourceManagerV1>,
}

impl std::fmt::Debug for WayshotRegisters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("wayshot_registers")
            .field(&format_args!("layer_event_queue"))
            .field(&format_args!("capture_event_queue"))
            .field(&format_args!("output_event_queue"))
            .field(&self.zxdg_output_manager)
            .field(&self.toplevel_list)
            .field(&self.layer_shell)
            .field(&self.compositor)
            .field(&self.viewporter)
            .field(&self.shm)
            .field(&self.screencopy_manager)
            .field(&self.image_copy_capture_manager)
            .field(&self.output_image_management)
            .field(&self.toplevel_source_manager)
            .finish()
    }
}

impl WayshotConnection {
    /// Connects to the default Wayland display from the environment (`WAYLAND_DISPLAY` / `WAYLAND_SOCKET`).
    pub fn new() -> Result<Self> {
        let conn = Connection::connect_to_env()?;

        Self::from_connection(conn)
    }

    fn check_toplevel_protocols(&mut self) {
        self.toplevel_capture_support = self.registers.image_copy_capture_manager.is_some()
            && self.registers.toplevel_source_manager.is_some();
    }

    fn check_ext_image_copy_protocols(&mut self) {
        self.image_copy_support = self.registers.image_copy_capture_manager.is_some();
    }

    fn init_bindings(conn: &Connection, globals: &GlobalList) -> Result<WayshotRegisters> {
        let layer_event_queue: EventQueue<LayerShellState> =
            conn.new_event_queue::<LayerShellState>();
        let capture_event_queue = conn.new_event_queue::<CaptureFrameState>();
        let output_event_queue = conn.new_event_queue::<OutputCaptureState>();
        // Bind to xdg_output global.
        let zxdg_output_manager = match globals.bind::<ZxdgOutputManagerV1, _, _>(
            &output_event_queue.handle(),
            3..=3,
            (),
        ) {
            Ok(x) => x,
            Err(e) => {
                tracing::error!(
                    "Failed to create ZxdgOutputManagerV1 version 3. Does your compositor implement ZxdgOutputManagerV1?"
                );
                return Err(Error::Bind(e));
            }
        };

        let toplevel_list = globals
            .bind::<ExtForeignToplevelListV1, _, _>(&capture_event_queue.handle(), 1..=1, ())
            .ok();
        let layer_shell = globals
            .bind::<ZwlrLayerShellV1, _, _>(&layer_event_queue.handle(), 1..=1, ())
            .ok();
        let compositor =
            match globals.bind::<WlCompositor, _, _>(&layer_event_queue.handle(), 3..=3, ()) {
                Ok(x) => x,
                Err(e) => {
                    tracing::error!(
                        "Failed to create compositor. Does your compositor implement WlCompositor?"
                    );
                    tracing::error!("err: {e}");
                    return Err(Error::ProtocolNotFound(
                        "WlCompositor not found".to_string(),
                    ));
                }
            };
        let viewporter = globals
            .bind::<WpViewporter, _, _>(&layer_event_queue.handle(), 1..=1, ())
            .ok();
        let screencopy_manager = globals
            .bind::<ZwlrScreencopyManagerV1, _, _>(&capture_event_queue.handle(), 3..=3, ())
            .ok();

        let image_copy_capture_manager = globals
            .bind::<ExtImageCopyCaptureManagerV1, _, _>(&capture_event_queue.handle(), 1..=1, ())
            .ok();

        let output_image_management = globals
            .bind::<ExtOutputImageCaptureSourceManagerV1, _, _>(
                &capture_event_queue.handle(),
                1..=1,
                (),
            )
            .ok();
        let toplevel_source_manager = globals
            .bind::<ExtForeignToplevelImageCaptureSourceManagerV1, _, _>(
                &capture_event_queue.handle(),
                1..=1,
                (),
            )
            .ok();
        let shm = globals.bind::<WlShm, _, _>(&capture_event_queue.handle(), 1..=1, ())?;

        Ok(WayshotRegisters {
            layer_event_queue: RefCell::new(layer_event_queue),
            capture_event_queue: RefCell::new(capture_event_queue),
            output_event_queue: RefCell::new(output_event_queue),
            zxdg_output_manager,
            toplevel_list,
            layer_shell,
            compositor,
            viewporter,
            shm,
            screencopy_manager,
            image_copy_capture_manager,
            output_image_management,
            toplevel_source_manager,
        })
    }

    /// Recommended if you already have a [`wayland_client::Connection`].
    pub fn from_connection(conn: Connection) -> Result<Self> {
        let (globals, _) = registry_queue_init::<WayshotState>(&conn)?;
        let registers = Self::init_bindings(&conn, &globals)?;

        let mut initial_state = Self {
            conn,
            globals,
            output_infos: Vec::new(),
            toplevel_infos: Vec::new(),
            #[cfg(feature = "dmabuf")]
            dmabuf_state: None,
            toplevel_capture_support: false,
            image_copy_support: false,
            #[cfg(feature = "dmabuf")]
            find_dmabuf: false,
            registers,
        };
        initial_state.check_ext_image_copy_protocols();
        initial_state.check_toplevel_protocols();

        initial_state.refresh_outputs()?;
        let _ = initial_state.refresh_toplevels();

        Ok(initial_state)
    }

    /// Clones this [`WayshotConnection`] sharing the underlying Wayland connection
    /// and bound protocol proxies, with fresh event queues and reset DMA-BUF state.
    pub fn try_clone(&self) -> Result<Self> {
        let conn = self.conn.clone();
        let (globals, _) = registry_queue_init::<WayshotState>(&conn)?;
        let layer_event_queue: EventQueue<LayerShellState> =
            conn.new_event_queue::<LayerShellState>();
        let capture_event_queue = conn.new_event_queue::<CaptureFrameState>();
        let output_event_queue = conn.new_event_queue::<OutputCaptureState>();
        let registers = WayshotRegisters {
            layer_event_queue: RefCell::new(layer_event_queue),
            capture_event_queue: RefCell::new(capture_event_queue),
            output_event_queue: RefCell::new(output_event_queue),
            zxdg_output_manager: self.registers.zxdg_output_manager.clone(),
            toplevel_list: self.registers.toplevel_list.clone(),
            layer_shell: self.registers.layer_shell.clone(),
            shm: self.registers.shm.clone(),
            compositor: self.registers.compositor.clone(),
            viewporter: self.registers.viewporter.clone(),
            screencopy_manager: self.registers.screencopy_manager.clone(),
            image_copy_capture_manager: self.registers.image_copy_capture_manager.clone(),
            output_image_management: self.registers.output_image_management.clone(),
            toplevel_source_manager: self.registers.toplevel_source_manager.clone(),
        };
        Ok(Self {
            conn,
            globals,
            output_infos: self.output_infos.clone(),
            toplevel_infos: self.toplevel_infos.clone(),
            #[cfg(feature = "dmabuf")]
            dmabuf_state: None,
            toplevel_capture_support: self.toplevel_capture_support,
            image_copy_support: self.image_copy_support,
            #[cfg(feature = "dmabuf")]
            find_dmabuf: false,
            registers,
        })
    }

    #[cfg(feature = "dmabuf")]
    fn has_gbm(&self) -> bool {
        self.dmabuf_state.is_some()
    }

    // NOTE: this function says if we need to try receive the gbm information from ext-image-copy
    #[cfg(feature = "dmabuf")]
    fn need_try_find_gbm(&self) -> bool {
        !self.has_gbm() && self.find_dmabuf
    }

    // Without the `dmabuf` feature there is no GBM/DRM device to negotiate, so we never
    // need to ask the compositor for dmabuf device information.
    #[cfg(not(feature = "dmabuf"))]
    fn need_try_find_gbm(&self) -> bool {
        false
    }

    /// Creates a [`WayshotConnection`] with DMA-BUF support initialized on `device_path`
    /// (for example `"/dev/dri/renderD128"`).
    #[cfg(feature = "dmabuf")]
    pub fn from_connection_with_dmabuf<P: AsRef<Path>>(
        conn: Connection,
        device_path: P,
    ) -> Result<Self> {
        let (globals, evq) = registry_queue_init::<WayshotState>(&conn)?;
        let registers = Self::init_bindings(&conn, &globals)?;
        let linux_dmabuf =
            globals.bind(&evq.handle(), 4..=ZwpLinuxDmabufV1::interface().version, ())?;
        let gpu = Card::open(device_path)?;
        // init a GBM device
        let gbm = GBMDevice::new(gpu)?;
        let mut initial_state = Self {
            conn,
            globals,
            output_infos: Vec::new(),
            toplevel_infos: vec![],
            dmabuf_state: Some(DMABUFState {
                linux_dmabuf,
                gbmdev: gbm,
            }),
            toplevel_capture_support: false,
            image_copy_support: false,
            find_dmabuf: false,
            registers,
        };
        initial_state.check_ext_image_copy_protocols();
        initial_state.check_toplevel_protocols();

        initial_state.refresh_outputs()?;
        let _ = initial_state.refresh_toplevels();

        Ok(initial_state)
    }

    /// Check if toplevel window capture is supported by the compositor.
    pub fn toplevel_capture_support(&self) -> bool {
        self.toplevel_capture_support
    }

    /// Check if `ext-image-copy-capture` is supported by the compositor.
    pub fn image_copy_support(&self) -> bool {
        self.image_copy_support
    }

    /// Outputs are captured through ext-image-copy when the compositor has
    /// it, else through wlr-screencopy. Only the latter can capture a region.
    fn uses_ext_image_copy(&self) -> bool {
        self.registers.image_copy_capture_manager.is_some()
    }

    /// Fetch all accessible Wayland outputs.
    pub fn get_all_outputs(&self) -> &[OutputInfo] {
        self.output_infos.as_slice()
    }

    /// Refresh the cached list of Wayland outputs from the compositor.
    pub fn refresh_outputs(&mut self) -> Result<()> {
        let mut state = OutputCaptureState {
            outputs: Vec::new(),
        };

        let event_queue = self.registers.output_event_queue.get_mut();
        let qh = event_queue.handle();
        let zxdg_output_manager = &self.registers.zxdg_output_manager;

        // Fetch all outputs; when their names arrive, add them to the list
        let _ = self.conn.display().get_registry(&qh, ());
        event_queue.roundtrip(&mut state)?;

        // We loop over each output and request its position data.
        let xdg_outputs: Vec<ZxdgOutputV1> = state
            .outputs
            .iter()
            .enumerate()
            .map(|(index, output)| {
                zxdg_output_manager.get_xdg_output(&output.wl_output, &qh, index)
            })
            .collect();

        event_queue.roundtrip(&mut state)?;

        for xdg_output in xdg_outputs {
            xdg_output.destroy();
        }

        if state.outputs.is_empty() {
            tracing::error!("Compositor did not advertise any wl_output devices!");
            return Err(Error::NoOutputs);
        }
        tracing::trace!("Outputs detected: {:#?}", state.outputs);
        self.output_infos = state.outputs;

        Ok(())
    }

    /// Fetch all cached foreign toplevel windows.
    pub fn get_all_toplevels(&self) -> &[TopLevel] {
        self.toplevel_infos.as_slice()
    }

    /// Refresh the cached list of foreign toplevel windows.
    pub fn refresh_toplevels(&mut self) -> Result<()> {
        let mut state = CaptureFrameState::new(self.need_try_find_gbm());

        let event_queue = self.registers.capture_event_queue.get_mut();
        event_queue.roundtrip(&mut state)?;

        self.toplevel_infos = state.toplevels;
        Ok(())
    }

    /// Query which `wl_shm::Format` values the compositor supports for `target`
    /// by performing a trial capture frame request.
    pub fn get_available_frame_formats(&self, target: &WayshotTarget) -> Result<Vec<FrameFormat>> {
        let state = match target {
            WayshotTarget::Screen(output) => {
                let (state, frame) = self.capture_output_frame_get_state(output, 0, None)?;
                frame.destroy();
                state
            }
            WayshotTarget::Toplevel(toplevel) => {
                let (state, frame) = self.capture_toplevel_frame_get_state(toplevel, false)?;
                frame.destroy();
                state
            }
        };

        Ok(state.formats)
    }

    /// Captures a screenshot into a shared memory buffer using a specified format, if available,
    /// and writes pixel data into the provided file descriptor.
    pub fn capture_output_frame_shm_fd_with_format<T: AsFd>(
        &self,
        output: &WlOutput,
        cursor_overlay: i32,
        fd: T,
        frame_format: wl_shm::Format,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<FrameGuard> {
        let (state, frame) =
            self.capture_output_frame_get_state(output, cursor_overlay, capture_region)?;
        if let Some(format) = state
            .formats
            .iter()
            .find(|f| f.format == frame_format)
            .copied()
        {
            let frame_guard: FrameGuard = self.image_copy_frame_inner(state, frame, format, fd)?;
            Ok(frame_guard)
        } else {
            frame.destroy();
            Err(Error::NoSupportedBufferFormat)
        }
    }

    /// Captures a screenshot into a shared memory buffer backed by `fd` using the first
    /// compositor-advertised supported format.
    pub fn capture_output_frame_shm_fd<T: AsFd>(
        &self,
        output: &WlOutput,
        cursor_overlay: i32,
        fd: T,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<(FrameFormat, FrameGuard)> {
        let (state, frame, frame_format) =
            self.capture_output_frame_get_state_shm(output, cursor_overlay, capture_region)?;
        let frame_guard = self.image_copy_frame_inner(state, frame, frame_format, fd)?;

        Ok((frame_format, frame_guard))
    }

    fn capture_output_frame_shm_from_file(
        &self,
        output: &WlOutput,
        cursor_overlay: bool,
        file: &File,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<(FrameFormat, FrameGuard)> {
        let (state, frame, frame_format) =
            self.capture_output_frame_get_state_shm(output, cursor_overlay as i32, capture_region)?;

        if let Err(e) = file.set_len(frame_format.byte_size()) {
            frame.destroy();
            return Err(e.into());
        }

        let frame_guard = self.image_copy_frame_inner(state, frame, frame_format, file)?;

        Ok((frame_format, frame_guard))
    }

    /// Captures `target` as an `EGLImage` and binds it to the currently bound `GL_TEXTURE_2D`
    /// via `OES_EGL_image`.
    #[cfg(feature = "egl")]
    pub fn bind_target_frame_to_gl_texture(
        &self,
        target: &WayshotTarget,
        cursor_overlay: bool,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<()> {
        let guard = self.capture_target_frame_eglimage(target, cursor_overlay, capture_region)?;
        crate::egl::bind_egl_image_to_gl_texture(&guard)
    }

    /// Obtains a capture of `target` as an [`EGLImageGuard`] on the Wayland connection's
    /// default EGL display.
    #[cfg(feature = "egl")]
    pub fn capture_target_frame_eglimage(
        &self,
        target: &WayshotTarget,
        cursor_overlay: bool,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<EGLImageGuard> {
        let egl_display = crate::egl::get_egl_display_wl(&self.conn.display())?;
        tracing::trace!("eglDisplay obtained from Wayland connection's display");
        crate::egl::initialize_egl(egl_display)?;
        self.capture_target_frame_eglimage_on_display(
            egl_display,
            target,
            cursor_overlay,
            capture_region,
        )
    }

    /// Obtains a capture of `target` as an [`EGLImageGuard`] on the given `egl_display`.
    #[cfg(feature = "egl")]
    pub fn capture_target_frame_eglimage_on_display(
        &self,
        egl_display: crate::egl::EglDisplay,
        target: &WayshotTarget,
        cursor_overlay: bool,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<EGLImageGuard> {
        let (frame_format, _guard, bo) =
            self.capture_target_frame_dmabuf(target, cursor_overlay, capture_region)?;
        crate::egl::create_egl_image_from_dmabuf(egl_display, &bo, &frame_format)
    }

    /// Obtains a capture of `target` in a GPU-backed GBM `BufferObject` via DMA-BUF.
    #[cfg(feature = "dmabuf")]
    pub fn capture_target_frame_dmabuf(
        &self,
        target: &WayshotTarget,
        cursor_overlay: bool,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<(DMAFrameFormat, DMAFrameGuard, BufferObject<()>)> {
        let Some(dmabuf_state) = &self.dmabuf_state else {
            return Err(Error::NoDMAStateError);
        };

        let (state, frame) =
            self.capture_target_frame_get_state(target, cursor_overlay, capture_region)?;
        if state.dmabuf_formats.is_empty() {
            frame.destroy();
            return Err(Error::NoSupportedBufferFormat);
        }

        let frame_format = state.dmabuf_formats[0];
        tracing::trace!("Selected frame buffer format: {:#?}", frame_format);
        let gbm = &dmabuf_state.gbmdev;
        let gbm_format = match gbm::Format::try_from(frame_format.format) {
            Ok(fmt) => fmt,
            Err(e) => {
                frame.destroy();
                return Err(e.into());
            }
        };
        let bo = match gbm.create_buffer_object::<()>(
            frame_format.size.width,
            frame_format.size.height,
            gbm_format,
            BufferObjectFlags::RENDERING | BufferObjectFlags::LINEAR,
        ) {
            Ok(bo) => bo,
            Err(e) => {
                frame.destroy();
                return Err(e.into());
            }
        };

        let stride = bo.stride();
        let modifier: u64 = bo.modifier().into();
        tracing::debug!(
            "Created GBM Buffer object with input frame format {:#?}, stride {:#?} and modifier {:#?} ",
            frame_format,
            stride,
            modifier
        );
        let fd = match bo.fd_for_plane(0) {
            Ok(fd) => fd,
            Err(e) => {
                frame.destroy();
                return Err(e.into());
            }
        };
        let frame_guard = self.capture_output_frame_inner_dmabuf(
            state,
            frame,
            frame_format,
            stride,
            modifier,
            fd,
        )?;

        Ok((frame_format, frame_guard, bo))
    }

    fn capture_output_frame_get_state_wlr(
        &self,
        mut state: CaptureFrameState,
        output: &WlOutput,
        cursor_overlay: i32,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<(CaptureFrameState, WayshotFrame)> {
        let mut event_queue = self.registers.capture_event_queue.borrow_mut();
        let qh = event_queue.handle();
        let screencopy_manager =
            self.registers
                .screencopy_manager
                .as_ref()
                .ok_or(Error::ProtocolNotFound(
                    "ZwlrScreencopyManagerV1".to_string(),
                ))?;

        tracing::debug!("Capturing output(shm buffer)...");
        let frame = if let Some(embedded_region) = capture_region {
            screencopy_manager.capture_output_region(
                cursor_overlay,
                output,
                embedded_region.inner.position.x,
                embedded_region.inner.position.y,
                embedded_region.inner.size.width as i32,
                embedded_region.inner.size.height as i32,
                &qh,
                (),
            )
        } else {
            screencopy_manager.capture_output(cursor_overlay, output, &qh, ())
        };

        // Empty internal event buffer until buffer_done is set to true which is when the Buffer done
        // event is fired, aka the capture from the compositor is successful.
        // A compositor may send `failed` instead (output gone, capture
        // refused): buffer_done never comes then.
        while !state.buffer_done.load(Ordering::SeqCst) {
            if state.state.is_some() {
                frame.destroy();
                tracing::error!("Frame capture failed before its buffer was described");
                return Err(Error::FramecopyFailed);
            }
            if let Err(e) = event_queue.blocking_dispatch(&mut state) {
                frame.destroy();
                return Err(e.into());
            }
        }

        tracing::trace!(
            "Received compositor frame buffer formats: {:#?}",
            state.formats
        );
        Ok((state, WayshotFrame::WlrScreenshot(frame)))
    }

    fn capture_output_frame_get_state_ext(
        &self,
        mut state: CaptureFrameState,
        cursor_overlay: i32,
        output: &WlOutput,
    ) -> Result<(CaptureFrameState, WayshotFrame)> {
        let mut event_queue = self.registers.capture_event_queue.borrow_mut();
        let manager =
            self.registers
                .image_copy_capture_manager
                .as_ref()
                .ok_or(Error::ProtocolNotFound(
                    "ExtImageCopyCaptureManagerV1".to_owned(),
                ))?;
        let qh = event_queue.handle();
        let output_management =
            self.registers
                .output_image_management
                .as_ref()
                .ok_or(Error::ProtocolNotFound(
                    "ExtOutputImageCaptureSourceManagerV1".to_string(),
                ))?;
        let source = output_management.create_source(output, &qh, ());
        let options = Options::from_bits(cursor_overlay.try_into().unwrap_or(0))
            .unwrap_or(Options::PaintCursors);
        let session = manager.create_session(&source, options, &qh, ());
        let frame = session.create_frame(&qh, ());
        state.ext_session = Some(ExtSessionGuard { session, source });
        while !state.session_done {
            if let Err(e) = event_queue.blocking_dispatch(&mut state) {
                frame.destroy();
                return Err(e.into());
            }
        }
        if state.state.is_some() {
            frame.destroy();
            tracing::error!("Capture session stopped before its buffer was described");
            return Err(Error::FramecopyFailed);
        }
        tracing::trace!(
            "Received compositor frame buffer formats: {:#?}",
            state.formats
        );

        Ok((state, WayshotFrame::ExtImageCopy(frame)))
    }

    fn capture_output_frame_get_state_shm(
        &self,
        output: &WlOutput,
        cursor_overlay: i32,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<(CaptureFrameState, WayshotFrame, FrameFormat)> {
        let (state, frame) =
            self.capture_output_frame_get_state(output, cursor_overlay, capture_region)?;
        // Filter advertised wl_shm formats and select the first one that matches.
        let Some(frame_format) = state
            .formats
            .iter()
            .find(|frame| {
                matches!(
                    frame.format,
                    wl_shm::Format::Xbgr2101010
                        | wl_shm::Format::Abgr2101010
                        | wl_shm::Format::Argb8888
                        | wl_shm::Format::Xrgb8888
                        | wl_shm::Format::Xbgr8888
                        | wl_shm::Format::Bgr888
                )
            })
            .copied()
        else {
            frame.destroy();
            tracing::error!("No suitable frame format found");
            return Err(Error::NoSupportedBufferFormat);
        };
        tracing::trace!("Selected frame buffer format: {:#?}", frame_format);

        Ok((state, frame, frame_format))
    }

    /// Starts a capture on `target` and waits for the compositor to advertise its buffer formats.
    pub fn capture_target_frame_get_state(
        &self,
        target: &WayshotTarget,
        cursor_overlay: bool,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<(CaptureFrameState, WayshotFrame)> {
        match target {
            WayshotTarget::Screen(output) => {
                self.capture_output_frame_get_state(output, cursor_overlay as i32, capture_region)
            }
            WayshotTarget::Toplevel(toplevel) => {
                self.capture_toplevel_frame_get_state(toplevel, cursor_overlay)
            }
        }
    }

    /// Starts an output capture and waits for the compositor to advertise its buffer formats.
    pub fn capture_output_frame_get_state(
        &self,
        output: &WlOutput,
        cursor_overlay: i32,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<(CaptureFrameState, WayshotFrame)> {
        let state = CaptureFrameState::new(self.need_try_find_gbm());
        if self.uses_ext_image_copy() {
            self.capture_output_frame_get_state_ext(state, cursor_overlay, output)
        } else {
            self.capture_output_frame_get_state_wlr(state, output, cursor_overlay, capture_region)
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[cfg(feature = "dmabuf")]
    fn capture_output_frame_inner_dmabuf<T: AsFd>(
        &self,
        state: CaptureFrameState,
        frame: WayshotFrame,
        frame_format: DMAFrameFormat,
        stride: u32,
        modifier: u64,
        fd: T,
    ) -> Result<DMAFrameGuard> {
        match frame {
            WayshotFrame::WlrScreenshot(frame) => self.capture_output_frame_inner_dmabuf_wlr(
                state,
                frame,
                frame_format,
                stride,
                modifier,
                fd,
            ),
            WayshotFrame::ExtImageCopy(frame) => self.capture_output_frame_inner_dmabuf_ext(
                state,
                frame,
                frame_format,
                stride,
                modifier,
                fd,
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[cfg(feature = "dmabuf")]
    fn capture_output_frame_inner_dmabuf_ext<T: AsFd>(
        &self,
        mut state: CaptureFrameState,
        frame: ExtImageCopyCaptureFrameV1,
        frame_format: DMAFrameFormat,
        stride: u32,
        modifier: u64,
        fd: T,
    ) -> Result<DMAFrameGuard> {
        let _destroy_frame = OnDrop(|| frame.destroy());
        let Some(dmabuf_state) = &self.dmabuf_state else {
            return Err(Error::NoDMAStateError);
        };
        let fd = fd.as_fd();

        let mut event_queue = self.registers.capture_event_queue.borrow_mut();
        let qh = event_queue.handle();

        let linux_dmabuf = &dmabuf_state.linux_dmabuf;
        let dma_width = frame_format.size.width;
        let dma_height = frame_format.size.height;

        let dma_params = linux_dmabuf.create_params(&qh, ());

        dma_params.add(
            fd.as_fd(),
            0,
            0,
            stride,
            (modifier >> 32) as u32,
            (modifier & 0xffffffff) as u32,
        );
        tracing::trace!("Called ZwpLinuxBufferParamsV1::create_params");
        let dmabuf_wlbuf = dma_params.create_immed(
            dma_width as i32,
            dma_height as i32,
            frame_format.format,
            zwp_linux_buffer_params_v1::Flags::empty(),
            &qh,
            (),
        );
        dma_params.destroy();
        // Destroyed on failure too.
        let guard = DMAFrameGuard {
            buffer: dmabuf_wlbuf,
        };
        frame.attach_buffer(&guard.buffer);
        frame.capture();
        loop {
            if let Some(frame_state) = state.state {
                match frame_state {
                    FrameState::Failed => {
                        tracing::error!("Frame copy failed");
                        return Err(Error::FramecopyFailed);
                    }
                    FrameState::FailedWithReason(reason) => {
                        tracing::error!("Frame copy failed");
                        return Err(Error::FramecopyFailedWithReason(reason));
                    }
                    FrameState::Finished => {
                        event_queue.roundtrip(&mut state)?;
                        tracing::trace!("Frame copy finished");
                        return Ok(guard);
                    }
                }
            }

            event_queue.blocking_dispatch(&mut state)?;
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[cfg(feature = "dmabuf")]
    fn capture_output_frame_inner_dmabuf_wlr<T: AsFd>(
        &self,
        mut state: CaptureFrameState,
        frame: ZwlrScreencopyFrameV1,
        frame_format: DMAFrameFormat,
        stride: u32,
        modifier: u64,
        fd: T,
    ) -> Result<DMAFrameGuard> {
        let _destroy_frame = OnDrop(|| frame.destroy());
        let Some(dmabuf_state) = &self.dmabuf_state else {
            return Err(Error::NoDMAStateError);
        };
        let fd = fd.as_fd();

        let mut event_queue = self.registers.capture_event_queue.borrow_mut();
        let qh = event_queue.handle();

        let linux_dmabuf = &dmabuf_state.linux_dmabuf;
        let dma_width = frame_format.size.width;
        let dma_height = frame_format.size.height;

        let dma_params = linux_dmabuf.create_params(&qh, ());

        dma_params.add(
            fd.as_fd(),
            0,
            0,
            stride,
            (modifier >> 32) as u32,
            (modifier & 0xffffffff) as u32,
        );
        tracing::trace!("Called ZwpLinuxBufferParamsV1::create_params");
        let dmabuf_wlbuf = dma_params.create_immed(
            dma_width as i32,
            dma_height as i32,
            frame_format.format,
            zwp_linux_buffer_params_v1::Flags::empty(),
            &qh,
            (),
        );
        dma_params.destroy();
        // Destroyed on failure too.
        let guard = DMAFrameGuard {
            buffer: dmabuf_wlbuf,
        };
        tracing::trace!("Called ZwpLinuxBufferParamsV1::create_immed to create WlBuffer");
        frame.copy(&guard.buffer);
        tracing::debug!("wlr-screencopy copy() with dmabuf complete");

        loop {
            if let Some(frame_state) = state.state {
                match frame_state {
                    FrameState::Failed => {
                        tracing::error!("Frame copy failed");
                        return Err(Error::FramecopyFailed);
                    }
                    FrameState::FailedWithReason(reason) => {
                        tracing::error!("Frame copy failed");
                        return Err(Error::FramecopyFailedWithReason(reason));
                    }
                    FrameState::Finished => {
                        event_queue.roundtrip(&mut state)?;
                        tracing::trace!("Frame copy finished");
                        return Ok(guard);
                    }
                }
            }

            event_queue.blocking_dispatch(&mut state)?;
        }
    }

    fn image_copy_frame_inner<T: AsFd>(
        &self,
        state: CaptureFrameState,
        frame: WayshotFrame,
        frame_format: FrameFormat,
        fd: T,
    ) -> Result<FrameGuard> {
        match frame {
            WayshotFrame::WlrScreenshot(frame) => {
                self.wlr_screencopy_inner(state, frame, frame_format, fd)
            }
            WayshotFrame::ExtImageCopy(frame) => {
                self.ext_image_copy_frame_inner(state, frame, frame_format, fd)
            }
        }
    }

    fn wlr_screencopy_inner<T: AsFd>(
        &self,
        mut state: CaptureFrameState,
        frame: ZwlrScreencopyFrameV1,
        frame_format: FrameFormat,
        fd: T,
    ) -> Result<FrameGuard> {
        let _destroy_frame = OnDrop(|| frame.destroy());
        let mut event_queue = self.registers.capture_event_queue.borrow_mut();
        let qh = event_queue.handle();

        let shm = &self.registers.shm;

        let shm_pool = shm.create_pool(
            fd.as_fd(),
            frame_format
                .byte_size()
                .try_into()
                .map_err(|_| Error::BufferTooSmall)?,
            &qh,
            (),
        );
        let buffer = shm_pool.create_buffer(
            0,
            frame_format.size.width as i32,
            frame_format.size.height as i32,
            frame_format.stride as i32,
            frame_format.format,
            &qh,
            (),
        );
        // Destroyed on failure too.
        let mut guard = FrameGuard {
            buffer,
            shm_pool,
            size: frame_format.size,
            transform: None,
        };

        frame.copy(&guard.buffer);
        loop {
            if let Some(frame_state) = state.state {
                match frame_state {
                    FrameState::Failed | FrameState::FailedWithReason(_) => {
                        tracing::error!("Frame copy failed");
                        return Err(Error::FramecopyFailed);
                    }
                    FrameState::Finished => {
                        event_queue.roundtrip(&mut state)?;
                        tracing::trace!("Frame copy finished");
                        guard.transform = state.transform;
                        return Ok(guard);
                    }
                }
            }

            event_queue.blocking_dispatch(&mut state)?;
        }
    }

    fn ext_image_copy_frame_inner<T: AsFd>(
        &self,
        mut state: CaptureFrameState,
        frame: ExtImageCopyCaptureFrameV1,
        frame_format: FrameFormat,
        fd: T,
    ) -> Result<FrameGuard> {
        let _destroy_frame = OnDrop(|| frame.destroy());
        let mut event_queue = self.registers.capture_event_queue.borrow_mut();
        let qh = event_queue.handle();

        let shm = &self.registers.shm;
        let shm_pool = shm.create_pool(
            fd.as_fd(),
            frame_format
                .byte_size()
                .try_into()
                .map_err(|_| Error::BufferTooSmall)?,
            &qh,
            (),
        );
        let buffer = shm_pool.create_buffer(
            0,
            frame_format.size.width as i32,
            frame_format.size.height as i32,
            frame_format.stride as i32,
            frame_format.format,
            &qh,
            (),
        );
        // Destroyed on failure too.
        let mut guard = FrameGuard {
            buffer,
            shm_pool,
            size: frame_format.size,
            transform: None,
        };

        frame.attach_buffer(&guard.buffer);
        frame.capture();
        loop {
            if let Some(frame_state) = state.state {
                match frame_state {
                    FrameState::Failed => {
                        tracing::error!("Frame copy failed");
                        return Err(Error::FramecopyFailed);
                    }
                    FrameState::FailedWithReason(reason) => {
                        tracing::error!("Frame copy failed");
                        return Err(Error::FramecopyFailedWithReason(reason));
                    }
                    FrameState::Finished => {
                        event_queue.roundtrip(&mut state)?;
                        tracing::trace!("Frame copy finished");
                        guard.transform = state.transform;
                        return Ok(guard);
                    }
                }
            }

            event_queue.blocking_dispatch(&mut state)?;
        }
    }

    /// Get a FrameCopy instance with screenshot pixel data for any wl_output object.
    #[tracing::instrument(skip_all, fields(output = format!("{output_info}"), region = capture_region.map(|r| format!("{r:}")).unwrap_or("fullscreen".to_string())))]
    fn capture_frame_copy(
        &self,
        output_info: &OutputInfo,
        cursor_overlay: bool,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<(FrameCopy, FrameGuard)> {
        let fd = create_shm_fd()?;
        let mem_file = File::from(fd);

        let (frame_format, frame_guard) = self.capture_output_frame_shm_from_file(
            &output_info.wl_output,
            cursor_overlay,
            &mem_file,
            capture_region,
        )?;

        #[allow(unsafe_code)]
        // SAFETY: `mem_file` is an anonymous SHM file created by `create_shm_fd` (sealed
        // against shrinking on Linux/FreeBSD) whose length was set to `frame_format.byte_size()`,
        // and the compositor has already finished writing to it before `capture_output_frame_shm_from_file`
        // returned. No other code mutates this mapping concurrently.
        let frame_mmap = unsafe { MmapMut::map_mut(&mem_file)? };

        let transform = frame_guard.transform.unwrap_or(output_info.transform);
        let rotated_physical_size = wl_transform_to_core(transform).rotated_size(frame_format.size);
        // ext-image-copy always returns the whole output: keep the region's part.
        let crop = capture_region
            .filter(|_| self.uses_ext_image_copy())
            .and_then(|region| region::physical_crop(&region, rotated_physical_size));
        let frame_copy = FrameCopy {
            frame_format,
            frame_color_type: image::ColorType::Rgb8,
            frame_data: FrameData::Mmap(frame_mmap),
            transform,
            logical_region: capture_region
                .map(|capture_region| capture_region.logical())
                .unwrap_or(output_info.logical_region),
            physical_size: crop.map_or(rotated_physical_size, |crop| crop.size),
            color_converted: false,
            crop,
        };
        tracing::debug!("Created frame copy: {:#?}", frame_copy);
        Ok((frame_copy, frame_guard))
    }

    /// Captures each `(OutputInfo, Option<EmbeddedRegion>)` entry into its own `FrameCopy`.
    pub fn capture_frame_copies(
        &self,
        output_capture_regions: &[(OutputInfo, Option<EmbeddedRegion>)],
        cursor_overlay: bool,
    ) -> Result<Vec<(FrameCopy, FrameGuard, OutputInfo)>> {
        output_capture_regions
            .iter()
            .map(|(output_info, capture_region)| {
                self.capture_frame_copy(output_info, cursor_overlay, *capture_region)
                    .map(|(frame_copy, frame_guard)| (frame_copy, frame_guard, output_info.clone()))
            })
            .collect()
    }

    /// Create a layer shell surface for each output, render the screen captures on them,
    /// and use `callback` to select a region from them.
    fn overlay_frames_and_select_region<F>(
        &self,
        frames: &[(FrameCopy, FrameGuard, OutputInfo)],
        callback: F,
    ) -> Result<LogicalRegion>
    where
        F: Fn(&WayshotConnection) -> Result<LogicalRegion, Error>,
    {
        let mut state = LayerShellState {
            configured_outputs: HashSet::new(),
        };
        let mut layer_event_queue = self.registers.layer_event_queue.borrow_mut();
        let qh = layer_event_queue.handle();

        let compositor = &self.registers.compositor;

        let layer_shell = match self.registers.layer_shell.clone() {
            Some(x) => x,
            None => {
                tracing::error!(
                    "Failed to create layer shell. Does your compositor implement WlrLayerShellV1?"
                );
                return Err(Error::ProtocolNotFound(
                    "WlrLayerShellV1 not found".to_string(),
                ));
            }
        };

        let viewporter = &self.registers.viewporter;
        if viewporter.is_none() {
            tracing::info!(
                "Compositor does not support wp_viewporter, display scaling may be inaccurate."
            );
        }

        struct FreezeOverlays(Vec<(WlSurface, ZwlrLayerSurfaceV1, Option<WpViewport>)>);

        impl Drop for FreezeOverlays {
            fn drop(&mut self) {
                debug!("Unmapping and destroying layer shell surfaces.");
                for (surface, layer_surface, viewport) in self.0.drain(..) {
                    if let Some(vp) = viewport {
                        vp.destroy();
                    }
                    surface.attach(None, 0, 0);
                    surface.commit(); // unmap surface by committing a null buffer
                    layer_surface.destroy();
                    surface.destroy();
                }
            }
        }

        let mut overlays = FreezeOverlays(Vec::with_capacity(frames.len()));

        for (frame_copy, frame_guard, output_info) in frames {
            tracing::span!(
                tracing::Level::DEBUG,
                "overlay_frames::surface",
                output = format!("{output_info}")
            )
            .in_scope(|| -> Result<()> {
                let surface = compositor.create_surface(&qh, ());

                let layer_surface = layer_shell.get_layer_surface(
                    &surface,
                    Some(&output_info.wl_output),
                    Layer::Overlay,
                    "wayshot".to_string(),
                    &qh,
                    output_info.wl_output.clone(),
                );

                layer_surface.set_exclusive_zone(-1);
                layer_surface.set_anchor(Anchor::all());

                // Track immediately so early returns still unmap and destroy this surface.
                overlays.0.push((surface, layer_surface, None));
                let (surface, _, viewport_slot) = overlays.0.last_mut().expect("just pushed");

                debug!("Committing surface creation changes.");
                surface.commit();

                debug!("Waiting for layer surface to be configured.");
                while !state.configured_outputs.contains(&output_info.wl_output) {
                    layer_event_queue.blocking_dispatch(&mut state)?;
                }

                surface.set_buffer_transform(frame_copy.transform);
                surface.attach(Some(&frame_guard.buffer), 0, 0);

                if let Some(viewporter) = viewporter.as_ref() {
                    let viewport = viewporter.get_viewport(surface, &qh, ());
                    viewport.set_destination(
                        output_info.logical_region.inner.size.width as i32,
                        output_info.logical_region.inner.size.height as i32,
                    );
                    *viewport_slot = Some(viewport);
                }

                debug!("Committing surface with attached buffer.");
                surface.commit();
                layer_event_queue.roundtrip(&mut state)?;

                Ok(())
            })?;
        }

        let callback_result = callback(self);

        drop(overlays);
        layer_event_queue.roundtrip(&mut state)?;

        callback_result
    }

    /// Take a screenshot from the specified region.
    #[tracing::instrument(skip_all, fields(max_scale = tracing::field::Empty))]
    fn screenshot_region_capturer(
        &self,
        region_capturer: RegionCapturer,
        cursor_overlay: bool,
    ) -> Result<DynamicImage> {
        let outputs_capture_regions: Vec<(OutputInfo, Option<EmbeddedRegion>)> =
            match region_capturer {
                RegionCapturer::Outputs(ref outputs) => outputs
                    .iter()
                    .map(|output_info| (output_info.clone(), None))
                    .collect(),
                RegionCapturer::Region(capture_region) => {
                    region::outputs_for_region(self.get_all_outputs(), capture_region)
                }
                RegionCapturer::Freeze(_) => self
                    .get_all_outputs()
                    .iter()
                    .map(|output_info| (output_info.clone(), None))
                    .collect(),
            };

        let frames = self.capture_frame_copies(&outputs_capture_regions, cursor_overlay)?;

        let capture_region: LogicalRegion = match region_capturer {
            RegionCapturer::Outputs(outputs) => region::outputs_bounding_box(&outputs)?,
            RegionCapturer::Region(region) => region,
            RegionCapturer::Freeze(callback) => {
                self.overlay_frames_and_select_region(&frames, callback)?
            }
        };

        // Frozen outputs were all captured for the overlay; only those the
        // selection touches go into the result, and set its scale.
        let frames: Vec<_> = frames
            .into_iter()
            .filter(|(_, _, output_info)| {
                EmbeddedRegion::new(capture_region, output_info.logical_region).is_some()
            })
            .collect();

        thread::scope(|scope| {
            let max_scale = frames
                .iter()
                .map(|(_, _, output_info)| output_info.scale())
                .fold(1.0, f64::max);

            tracing::Span::current().record("max_scale", max_scale);

            let rotate_join_handles = frames
                .into_iter()
                .map(|(mut frame_copy, _, _)| {
                    scope.spawn(move || {
                        let logical_region = frame_copy.logical_region;
                        let logical_size = logical_region.inner.size;
                        // Perform in-place color conversion directly on the mmap buffer
                        // to avoid cloning. Calling `get_image()` here would force an
                        // immediate clone.
                        let frame_color_type = frame_copy.convert_color_inplace()?;

                        let image = match frame_color_type {
                            image::ColorType::Rgba8 | image::ColorType::Rgb8 => {
                                let image: DynamicImage = (&frame_copy).try_into()?;
                                image_util::resize_image_buffer(image, logical_size, max_scale)
                            }
                            _ => return Err(Error::InvalidColor),
                        };

                        Ok((image, logical_region))
                    })
                })
                .collect::<Vec<_>>();

            // A panic in a worker is a bug: re-raise it rather than leave a
            // transparent hole where its output should be.
            let images = rotate_join_handles
                .into_iter()
                .map(|join_handle| {
                    join_handle
                        .join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                })
                .collect::<Result<Vec<_>>>()?;
            if images.is_empty() {
                tracing::error!("Provided capture region doesn't intersect with any outputs!");
                return Err(Error::NoOutputs);
            }

            let canvas_width = (capture_region.inner.size.width as f64 * max_scale) as u32;
            let canvas_height = (capture_region.inner.size.height as f64 * max_scale) as u32;

            // One frame exactly covering the result (one output, or a region
            // on one output) is the result: no canvas to copy it onto.
            let covers_canvas = |(image, frame_region): &(DynamicImage, LogicalRegion)| {
                frame_region.inner.position == capture_region.inner.position
                    && (image.width(), image.height()) == (canvas_width, canvas_height)
            };
            if let [only] = images.as_slice()
                && covers_canvas(only)
            {
                let (image, _) = images.into_iter().next().expect("one image");
                return Ok(DynamicImage::ImageRgba8(image.into_rgba8()));
            }

            // Default to a transparent image.
            let mut composite_image = DynamicImage::new_rgba8(canvas_width, canvas_height);
            for (image, frame_region) in images {
                let (x, y) = (
                    ((frame_region.inner.position.x as f64
                        - capture_region.inner.position.x as f64)
                        * max_scale) as i64,
                    ((frame_region.inner.position.y as f64
                        - capture_region.inner.position.y as f64)
                        * max_scale) as i64,
                );
                tracing::span!(
                    tracing::Level::DEBUG,
                    "replace",
                    frame_copy_region = format!("{}", frame_region),
                    capture_region = format!("{}", capture_region),
                    x = x,
                    y = y,
                )
                .in_scope(|| {
                    tracing::debug!("Replacing parts of the final image");
                    image::imageops::replace(&mut composite_image, &image, x, y);
                });
            }
            Ok(composite_image)
        })
    }

    /// Take a screenshot of the given logical region across all intersecting outputs.
    pub fn screenshot(
        &self,
        capture_region: LogicalRegion,
        cursor_overlay: bool,
    ) -> Result<DynamicImage> {
        self.screenshot_region_capturer(RegionCapturer::Region(capture_region), cursor_overlay)
    }

    /// Take a screenshot, overlay the screenshot on all outputs, run `callback`, and then
    /// unfreeze the outputs and return the selected region.
    pub fn screenshot_freeze<F>(&self, callback: F, cursor_overlay: bool) -> Result<DynamicImage>
    where
        F: Fn(&WayshotConnection) -> Result<LogicalRegion> + 'static,
    {
        self.screenshot_region_capturer(RegionCapturer::Freeze(Box::new(callback)), cursor_overlay)
    }

    /// Take a screenshot from a single output.
    pub fn screenshot_single_output<W>(
        &self,
        output_info: W,
        cursor_overlay: bool,
    ) -> Result<DynamicImage>
    where
        W: ToOutputInfo,
    {
        let output_info = &output_info.output_info();
        let (mut frame_copy, _) = self.capture_frame_copy(output_info, cursor_overlay, None)?;
        frame_copy.get_image()
    }

    /// Take a screenshot compositing all of the specified `outputs`.
    pub fn screenshot_outputs(
        &self,
        outputs: &[OutputInfo],
        cursor_overlay: bool,
    ) -> Result<DynamicImage> {
        if outputs.is_empty() {
            return Err(Error::NoOutputs);
        }

        self.screenshot_region_capturer(RegionCapturer::Outputs(outputs.to_owned()), cursor_overlay)
    }

    /// Take a screenshot compositing all accessible outputs.
    pub fn screenshot_all(&self, cursor_overlay: bool) -> Result<DynamicImage> {
        self.screenshot_outputs(self.get_all_outputs(), cursor_overlay)
    }

    /// Take a screenshot of a specific toplevel window.
    pub fn screenshot_toplevel<T: AsExtForeignToplevel>(
        &self,
        toplevel: T,
        cursor_overlay: bool,
    ) -> Result<DynamicImage> {
        let fd = create_shm_fd()?;
        let memfile = File::from(fd);
        let (frame_format, guard) = self.capture_toplevel_frame_shm_from_file(
            cursor_overlay,
            toplevel.toplevel(),
            &memfile,
        )?;

        #[allow(unsafe_code)]
        // SAFETY: `memfile` is an anonymous SHM file created by `create_shm_fd` (sealed
        // against shrinking on Linux/FreeBSD) whose length was set to `frame_format.byte_size()`,
        // and the compositor has already finished writing to it before `capture_toplevel_frame_shm_from_file`
        // returned. No other code mutates this mapping concurrently.
        let frame_mmap = unsafe { MmapMut::map_mut(&memfile)? };
        let mut frame_copy = FrameCopy {
            frame_format,
            frame_color_type: image::ColorType::Rgb8,
            frame_data: FrameData::Mmap(frame_mmap),
            transform: guard.transform.unwrap_or(Transform::Normal),
            logical_region: LogicalRegion {
                inner: Region {
                    position: Position { x: 0, y: 0 },
                    size: frame_format.size,
                },
            },
            physical_size: frame_format.size,
            color_converted: false,
            crop: None,
        };

        frame_copy.get_image()
    }

    fn capture_toplevel_frame_get_state(
        &self,
        toplevel: &ExtForeignToplevelHandleV1,
        cursor_overlay: bool,
    ) -> Result<(CaptureFrameState, WayshotFrame)> {
        let mut state = CaptureFrameState::new(self.need_try_find_gbm());
        let mut event_queue = self.registers.capture_event_queue.borrow_mut();
        let qh = event_queue.handle();

        let manager =
            self.registers
                .image_copy_capture_manager
                .as_ref()
                .ok_or(Error::ProtocolNotFound(
                    "ExtImageCopyCaptureManagerV1".to_string(),
                ))?;
        let toplevel_source_manager =
            self.registers
                .toplevel_source_manager
                .as_ref()
                .ok_or(Error::ProtocolNotFound(
                    "ExtForeignToplevelImageCaptureSourceManagerV1".to_string(),
                ))?;

        let source = toplevel_source_manager.create_source(toplevel, &qh, ());

        let options = if cursor_overlay {
            Options::PaintCursors
        } else {
            Options::empty()
        };
        let session = manager.create_session(&source, options, &qh, ());
        let frame = session.create_frame(&qh, ());
        state.ext_session = Some(ExtSessionGuard { session, source });
        while !state.session_done {
            if let Err(e) = event_queue.blocking_dispatch(&mut state) {
                frame.destroy();
                return Err(e.into());
            }
        }
        if state.state.is_some() {
            frame.destroy();
            tracing::error!("Toplevel capture session stopped before its buffer was described");
            return Err(Error::FramecopyFailed);
        }

        Ok((state, WayshotFrame::ExtImageCopy(frame)))
    }

    /// Captures a toplevel window into a shared memory buffer backed by `fd`.
    pub fn capture_toplevel_frame_shm_fd<T: AsFd>(
        &mut self,
        toplevel: &ExtForeignToplevelHandleV1,
        cursor_overlay: bool,
        fd: T,
    ) -> Result<(FrameFormat, FrameGuard)> {
        let (state, frame, frame_format) =
            self.capture_toplevel_frame_get_state_shm(toplevel, cursor_overlay)?;
        let WayshotFrame::ExtImageCopy(frame) = frame else {
            unreachable!()
        };
        let frame_guard = self.ext_image_copy_frame_inner(state, frame, frame_format, fd)?;
        Ok((frame_format, frame_guard))
    }

    /// Captures a toplevel window into a shared memory buffer backed by `fd` using `frame_format`.
    pub fn capture_toplevel_frame_shm_fd_with_format<T: AsFd>(
        &mut self,
        toplevel: &ExtForeignToplevelHandleV1,
        cursor_overlay: bool,
        fd: T,
        frame_format: wl_shm::Format,
    ) -> Result<FrameGuard> {
        let (state, frame) = self.capture_toplevel_frame_get_state(toplevel, cursor_overlay)?;

        let WayshotFrame::ExtImageCopy(frame) = frame else {
            unreachable!()
        };
        if let Some(format) = state
            .formats
            .iter()
            .find(|f| f.format == frame_format)
            .copied()
        {
            let frame_guard: FrameGuard =
                self.ext_image_copy_frame_inner(state, frame, format, fd)?;
            Ok(frame_guard)
        } else {
            frame.destroy();
            Err(Error::NoSupportedBufferFormat)
        }
    }

    fn capture_toplevel_frame_shm_from_file(
        &self,
        cursor_overlay: bool,
        toplevel: &ExtForeignToplevelHandleV1,
        file: &File,
    ) -> Result<(FrameFormat, FrameGuard)> {
        let (state, frame, frame_format) =
            self.capture_toplevel_frame_get_state_shm(toplevel, cursor_overlay)?;

        if let Err(e) = file.set_len(frame_format.byte_size()) {
            frame.destroy();
            return Err(e.into());
        }

        let WayshotFrame::ExtImageCopy(frame) = frame else {
            unreachable!()
        };
        let frame_guard = self.ext_image_copy_frame_inner(state, frame, frame_format, file)?;

        Ok((frame_format, frame_guard))
    }

    /// Starts a toplevel capture and selects the first supported SHM `FrameFormat`.
    pub fn capture_toplevel_frame_get_state_shm(
        &self,
        toplevel: &ExtForeignToplevelHandleV1,
        cursor_overlay: bool,
    ) -> Result<(CaptureFrameState, WayshotFrame, FrameFormat)> {
        let (state, frame) = self.capture_toplevel_frame_get_state(toplevel, cursor_overlay)?;
        let Some(frame_format) = state
            .formats
            .iter()
            .find(|frame| {
                matches!(
                    frame.format,
                    wl_shm::Format::Xbgr2101010
                        | wl_shm::Format::Abgr2101010
                        | wl_shm::Format::Argb8888
                        | wl_shm::Format::Xrgb8888
                        | wl_shm::Format::Xbgr8888
                        | wl_shm::Format::Bgr888
                )
            })
            .copied()
        else {
            frame.destroy();
            tracing::error!("No suitable frame format found");
            return Err(Error::NoSupportedBufferFormat);
        };

        Ok((state, frame, frame_format))
    }
}
