//! Wayland connection setup and screenshot capture orchestration.

#[cfg(feature = "dmabuf")]
use std::path::Path;
use std::{cell::RefCell, os::fd::AsFd};

#[cfg(feature = "dmabuf")]
use gbm::{BufferObject, Device as GBMDevice};
use smithay_client_toolkit::shm::Shm;
use wayland_client::{
    Connection, EventQueue, Proxy,
    globals::{GlobalList, registry_queue_init},
    protocol::{
        wl_output::WlOutput,
        wl_shm::{self, WlShm},
    },
};
use wayland_protocols::ext::{
    foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
    image_capture_source::v1::client::{
        ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1,
        ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
    },
    image_copy_capture::v1::client::{
        ext_image_copy_capture_frame_v1::ExtImageCopyCaptureFrameV1,
        ext_image_copy_capture_manager_v1::{ExtImageCopyCaptureManagerV1, Options},
    },
};
#[cfg(feature = "dmabuf")]
use wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_buffer_params_v1;

#[cfg(feature = "dmabuf")]
use crate::dispatch::{Card, DMABUFState};
#[cfg(feature = "dmabuf")]
use crate::screencopy::{DMAFrameFormat, DMAFrameGuard};
use waycapture_core::Frame;

use crate::buffer::{CapturedBuffer, Memory};

use crate::{
    dispatch::{CaptureFrameState, ExtSessionGuard, FrameState},
    error::{Error, Result},
    output::{Output, ToOutput, wl_transform_to_core},
    region::{
        self, AsExtForeignToplevel, EmbeddedRegion, LogicalRegion, Position, Region,
        RegionCapturer, TopLevel,
    },
    registry::RegistryLists,
    screencopy::{FrameFormat, FrameGuard, FrameMemory, FramePool, OnDrop, shm_to_pixel_format},
};

#[cfg(all(test, unix))]
mod tests;

/// Holds the active Wayland connection, bound protocol globals, and discovered outputs/toplevels.
///
/// # Example usage
///
/// ```ignore
/// use waycapture_wayland::WayshotConnection;
/// let wayshot_connection = WayshotConnection::new()?;
/// // One frame per output; `waycapture_core::compose::compose` makes the image.
/// let shot = wayshot_connection.screenshot_all(false)?;
/// ```
#[derive(Debug)]
pub struct WayshotConnection {
    /// Underlying Wayland client connection.
    pub conn: Connection,
    /// Registry globals advertised by the compositor.
    pub globals: GlobalList,
    output_infos: Vec<Output>,
    toplevel_infos: Vec<TopLevel>,
    #[cfg(feature = "dmabuf")]
    pub(crate) dmabuf_state: Option<DMABUFState>,
    toplevel_capture_support: bool,
    #[cfg(feature = "dmabuf")]
    pub(crate) find_dmabuf: bool,
    pub(crate) registers: WayshotRegisters,
}

/// An in-flight capture frame from `ext-image-copy-capture`.
pub struct WayshotFrame(ExtImageCopyCaptureFrameV1);

impl WayshotFrame {
    /// Destroy a frame that won't be copied (after reading the formats from
    /// its state). `wayland-client` doesn't destroy it when it is dropped.
    pub fn destroy(self) {
        self.0.destroy();
    }
}

/// Target for capture: either a whole output or a single toplevel window.
#[derive(Debug, Clone)]
pub enum WayshotTarget {
    /// Capture an entire Wayland output (`wl_output`).
    Screen(WlOutput),
    /// Capture a foreign toplevel window (`ext_foreign_toplevel_handle_v1`).
    Toplevel(ExtForeignToplevelHandleV1),
}

impl From<Output> for WayshotTarget {
    fn from(value: Output) -> Self {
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
    /// After a failed capture, this tells a closed target from other failures.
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
    pub capture_event_queue: RefCell<EventQueue<CaptureFrameState>>,
    pub registry_queue: EventQueue<RegistryLists>,
    pub lists: RegistryLists,
    pub shm: Shm,
    pub image_copy_capture_manager: ExtImageCopyCaptureManagerV1,
    pub output_image_management: ExtOutputImageCaptureSourceManagerV1,
    pub toplevel_source_manager: Option<ExtForeignToplevelImageCaptureSourceManagerV1>,
}

impl std::fmt::Debug for WayshotRegisters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("wayshot_registers")
            .field(&format_args!("capture_event_queue"))
            .field(&format_args!("registry_queue"))
            .field(&self.lists.outputs)
            .field(&self.shm)
            .field(&self.image_copy_capture_manager)
            .field(&self.output_image_management)
            .field(&self.toplevel_source_manager)
            .finish()
    }
}

/// A screenshot of a region as captured: one frame per output it touches, to be composed
/// into one image (`waycapture_core::compose::compose(shot.frames, shot.region,
/// shot.max_scale)`, with `waycapture-core`'s `image` feature).
#[derive(Debug)]
pub struct Shot {
    /// One frame per output, each with its place in the layout.
    pub frames: Vec<Frame<FrameMemory>>,
    /// The captured part of the layout.
    pub region: LogicalRegion,
    /// The sharpest output's pixels per logical pixel: the image's scale.
    pub max_scale: f64,
}

impl WayshotConnection {
    /// Connects to the default Wayland display from the environment (`WAYLAND_DISPLAY` / `WAYLAND_SOCKET`).
    pub fn new() -> Result<Self> {
        Self::from_connection(crate::connect(None)?)
    }

    fn check_toplevel_protocols(&mut self) {
        self.toplevel_capture_support = self.registers.toplevel_source_manager.is_some();
    }

    /// The registry, its globals and the outputs, on one queue so outputs plugged in or out
    /// are seen at the next refresh.
    fn init_registry(
        conn: &Connection,
    ) -> Result<(GlobalList, EventQueue<RegistryLists>, RegistryLists)> {
        let (globals, registry_queue) = registry_queue_init::<RegistryLists>(conn)?;
        let has_xdg_output = globals.contents().with_list(|list| {
            list.iter()
                .any(|g| g.interface == "zxdg_output_manager_v1" && g.version >= 3)
        });
        if !has_xdg_output {
            tracing::error!(
                "Failed to create ZxdgOutputManagerV1 version 3. Does your compositor implement ZxdgOutputManagerV1?"
            );
            return Err(Error::ProtocolNotFound(
                "zxdg_output_manager_v1 version 3 not found".to_string(),
            ));
        }
        let lists = RegistryLists::new(&globals, &registry_queue.handle());
        Ok((globals, registry_queue, lists))
    }

    fn init_bindings(
        conn: &Connection,
        globals: &GlobalList,
        registry_queue: EventQueue<RegistryLists>,
        lists: RegistryLists,
    ) -> Result<WayshotRegisters> {
        let capture_event_queue = conn.new_event_queue::<CaptureFrameState>();

        // A missing global is named: the compositor can't capture without it.
        let missing = |name: &'static str| move |_| Error::ProtocolNotFound(name.to_string());
        let image_copy_capture_manager = globals
            .bind::<ExtImageCopyCaptureManagerV1, _, _>(&capture_event_queue.handle(), 1..=1, ())
            .map_err(missing("ext_image_copy_capture_manager_v1"))?;

        let output_image_management = globals
            .bind::<ExtOutputImageCaptureSourceManagerV1, _, _>(
                &capture_event_queue.handle(),
                1..=1,
                (),
            )
            .map_err(missing("ext_output_image_capture_source_manager_v1"))?;
        let toplevel_source_manager = globals
            .bind::<ExtForeignToplevelImageCaptureSourceManagerV1, _, _>(
                &capture_event_queue.handle(),
                1..=1,
                (),
            )
            .ok();
        let shm = Shm::from(
            globals
                .bind::<WlShm, _, _>(&capture_event_queue.handle(), 1..=1, ())
                .map_err(missing("wl_shm"))?,
        );

        Ok(WayshotRegisters {
            capture_event_queue: RefCell::new(capture_event_queue),
            registry_queue,
            lists,
            shm,
            image_copy_capture_manager,
            output_image_management,
            toplevel_source_manager,
        })
    }

    /// Recommended if you already have a [`wayland_client::Connection`].
    pub fn from_connection(conn: Connection) -> Result<Self> {
        let (globals, registry_queue, lists) = Self::init_registry(&conn)?;
        let registers = Self::init_bindings(&conn, &globals, registry_queue, lists)?;

        let mut initial_state = Self {
            conn,
            globals,
            output_infos: Vec::new(),
            toplevel_infos: Vec::new(),
            #[cfg(feature = "dmabuf")]
            dmabuf_state: None,
            toplevel_capture_support: false,
            #[cfg(feature = "dmabuf")]
            find_dmabuf: false,
            registers,
        };
        initial_state.check_toplevel_protocols();

        initial_state.refresh_outputs()?;
        let _ = initial_state.refresh_toplevels();

        Ok(initial_state)
    }

    /// Clones this [`WayshotConnection`] sharing the underlying Wayland connection
    /// and bound protocol proxies, with fresh event queues and reset DMA-BUF state.
    pub fn try_clone(&self) -> Result<Self> {
        let conn = self.conn.clone();
        let (globals, registry_queue, lists) = Self::init_registry(&conn)?;
        let capture_event_queue = conn.new_event_queue::<CaptureFrameState>();
        let registers = WayshotRegisters {
            capture_event_queue: RefCell::new(capture_event_queue),
            registry_queue,
            lists,
            shm: Shm::from(self.registers.shm.wl_shm().clone()),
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
            #[cfg(feature = "dmabuf")]
            find_dmabuf: false,
            registers,
        })
    }

    /// A `wl_buffer` over the dmabuf `fd` (one plane) in `format` with `modifier`.
    #[cfg(feature = "dmabuf")]
    pub(crate) fn dmabuf_buffer(
        &self,
        fd: std::os::fd::BorrowedFd<'_>,
        stride: u32,
        modifier: u64,
        format: &DMAFrameFormat,
    ) -> Result<wayland_client::protocol::wl_buffer::WlBuffer> {
        let qh = self.registers.registry_queue.handle();
        let params = self
            .registers
            .lists
            .dmabuf
            .create_params(&qh)
            .map_err(|e| Error::ProtocolNotFound(format!("zwp_linux_dmabuf_v1: {e}")))?;
        params.add(fd, 0, 0, stride, modifier);
        let (buffer, params) = params.create_immed(
            format.size.width as i32,
            format.size.height as i32,
            format.format,
            zwp_linux_buffer_params_v1::Flags::empty(),
            &qh,
        );
        params.destroy();
        Ok(buffer)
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
        let (globals, registry_queue, lists) = Self::init_registry(&conn)?;
        let registers = Self::init_bindings(&conn, &globals, registry_queue, lists)?;
        if registers.lists.dmabuf.version().is_none() {
            return Err(Error::ProtocolNotFound(
                "zwp_linux_dmabuf_v1 not found".to_string(),
            ));
        }
        let device_path = device_path.as_ref();
        let render_node = drm::node::DrmNode::from_path(device_path).map_or_else(
            |_| device_path.to_path_buf(),
            |node| crate::dispatch::render_node(&node, device_path),
        );
        let gpu = Card::open(device_path)?;
        // init a GBM device
        let gbm = GBMDevice::new(gpu)?;
        let mut initial_state = Self {
            conn,
            globals,
            output_infos: Vec::new(),
            toplevel_infos: vec![],
            dmabuf_state: Some(DMABUFState {
                gbmdev: gbm,
                render_node,
            }),
            toplevel_capture_support: false,
            find_dmabuf: false,
            registers,
        };
        initial_state.check_toplevel_protocols();

        initial_state.refresh_outputs()?;
        let _ = initial_state.refresh_toplevels();

        Ok(initial_state)
    }

    /// Check if toplevel window capture is supported by the compositor.
    pub fn toplevel_capture_support(&self) -> bool {
        self.toplevel_capture_support
    }

    /// The connection's `wl_shm`, for shared-memory buffers made elsewhere (a version 1
    /// `wl_shm` can't be released, so each bind would stay until the connection closes).
    pub fn wl_shm(&self) -> &WlShm {
        self.registers.shm.wl_shm()
    }

    /// Fetch all accessible Wayland outputs.
    pub fn get_all_outputs(&self) -> &[Output] {
        self.output_infos.as_slice()
    }

    /// Refresh the cached list of Wayland outputs from the compositor.
    pub fn refresh_outputs(&mut self) -> Result<()> {
        let registers = &mut self.registers;
        // The first roundtrip delivers outputs plugged in or out since the last one (and
        // binds the new ones); the second, the new outputs' descriptions.
        registers.registry_queue.roundtrip(&mut registers.lists)?;
        registers.registry_queue.roundtrip(&mut registers.lists)?;
        let outputs = registers.lists.outputs();

        if outputs.is_empty() {
            tracing::error!("Compositor did not advertise any wl_output devices!");
            return Err(Error::NoOutputs);
        }
        tracing::trace!("Outputs detected: {:#?}", outputs);
        self.output_infos = outputs;

        Ok(())
    }

    /// Fetch all cached foreign toplevel windows.
    pub fn get_all_toplevels(&self) -> &[TopLevel] {
        self.toplevel_infos.as_slice()
    }

    /// Refresh the cached list of foreign toplevel windows.
    pub fn refresh_toplevels(&mut self) -> Result<()> {
        let registers = &mut self.registers;
        // Delivers windows opened or closed since the last dispatch, described.
        registers.registry_queue.roundtrip(&mut registers.lists)?;
        self.toplevel_infos = registers.lists.toplevels();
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

    /// Captures `output` into a `wl_buffer` over shared memory, unread, to show as it is.
    pub fn capture_output_buffer_shm(
        &self,
        output: &Output,
        cursor_overlay: bool,
    ) -> Result<CapturedBuffer> {
        let (_, guard) =
            self.capture_output_frame_shm_owned(&output.wl_output, cursor_overlay, None)?;
        Ok(CapturedBuffer {
            transform: guard
                .transform
                .map_or(output.info.transform, wl_transform_to_core),
            memory: Memory::Shm(guard),
        })
    }

    /// Captures `output` into a GPU buffer (dmabuf), never copied to the CPU, to show as it
    /// is. Needs a dmabuf device ([`Self::use_compositor_dmabuf`] or
    /// [`Self::from_connection_with_dmabuf`]) and a compositor offering dmabuf formats.
    #[cfg(feature = "dmabuf")]
    pub fn capture_output_buffer_dmabuf(
        &self,
        output: &Output,
        cursor_overlay: bool,
    ) -> Result<CapturedBuffer> {
        let target = WayshotTarget::Screen(output.wl_output.clone());
        let (_, guard, bo) = self.capture_target_frame_dmabuf(&target, cursor_overlay, None)?;
        Ok(CapturedBuffer {
            transform: output.info.transform,
            memory: Memory::Dmabuf { guard, _memory: bo },
        })
    }

    /// Allocates a GPU buffer of `size` in `fourcc` with one of `modifiers` (those the
    /// compositor named; linear when it named none or only `DRM_FORMAT_MOD_INVALID`), and a
    /// `wl_buffer` over all its planes. Needs a dmabuf device
    /// ([`Self::use_compositor_dmabuf`] or [`Self::from_connection_with_dmabuf`]).
    ///
    /// # Errors
    ///
    /// [`Error::NoDMAStateError`] without a device; the GBM error when the device can't
    /// allocate it.
    #[cfg(feature = "dmabuf")]
    pub fn allocate_dmabuf_buffer(
        &self,
        fourcc: u32,
        size: (u32, u32),
        modifiers: &[u64],
    ) -> Result<crate::DmabufBuffer> {
        let Some(dmabuf_state) = &self.dmabuf_state else {
            return Err(Error::NoDMAStateError);
        };
        let format = DMAFrameFormat {
            format: fourcc,
            size: crate::Size {
                width: size.0,
                height: size.1,
            },
            modifiers: modifiers.to_vec(),
        };
        let bo = crate::screencopy::allocate_dmabuf(&dmabuf_state.gbmdev, &format)?;
        let modifier: u64 = bo.modifier().into();
        let count = bo.plane_count() as i32;
        let mut fds = Vec::new();
        let mut planes = Vec::new();
        for plane in 0..count {
            fds.push(bo.fd_for_plane(plane)?);
            planes.push((bo.offset(plane), bo.stride_for_plane(plane)));
        }
        let qh = self.registers.registry_queue.handle();
        let params = self
            .registers
            .lists
            .dmabuf
            .create_params(&qh)
            .map_err(|e| Error::ProtocolNotFound(format!("zwp_linux_dmabuf_v1: {e}")))?;
        for (plane, (fd, &(offset, stride))) in fds.iter().zip(&planes).enumerate() {
            params.add(
                std::os::fd::AsFd::as_fd(fd),
                plane as u32,
                offset,
                stride,
                modifier,
            );
        }
        let (wl_buffer, params) = params.create_immed(
            size.0 as i32,
            size.1 as i32,
            fourcc,
            zwp_linux_buffer_params_v1::Flags::empty(),
            &qh,
        );
        params.destroy();
        Ok(crate::DmabufBuffer {
            wl_buffer,
            fds,
            planes,
            fourcc,
            modifier,
            size,
            _memory: bo,
        })
    }

    /// Takes the GPU the compositor names for dmabuf captures (its `dmabuf_device`), unless a
    /// device is set already. `Ok(false)` when there is no output, no `zwp_linux_dmabuf_v1`
    /// or the compositor names no device (a software renderer): captures stay in shm.
    #[cfg(feature = "dmabuf")]
    pub fn use_compositor_dmabuf(&mut self) -> Result<bool> {
        if self.dmabuf_state.is_some() {
            return Ok(true);
        }
        if self.registers.lists.dmabuf.version().is_none() {
            return Ok(false);
        }
        let Some(output) = self.output_infos.first().map(|o| o.wl_output.clone()) else {
            return Ok(false);
        };
        let (mut state, frame) =
            self.capture_output_frame_get_state_ext(CaptureFrameState::new(true), 0, &output)?;
        frame.destroy();
        Ok(match state.gbm.take() {
            Some(dmabuf) => {
                self.dmabuf_state = Some(dmabuf);
                true
            }
            None => false,
        })
    }

    /// The render node (`/dev/dri/renderD128`) of the GPU this connection's dmabufs are
    /// on: the compositor's after [`WayshotConnection::use_compositor_dmabuf`], or the one
    /// given to [`WayshotConnection::from_connection_with_dmabuf`]. `None` before either.
    /// A GPU backend reading the buffers back belongs on it.
    #[cfg(feature = "dmabuf")]
    pub fn dmabuf_render_node(&self) -> Option<&Path> {
        self.dmabuf_state
            .as_ref()
            .map(|state| state.render_node.as_path())
    }

    /// Captures `output` into shared memory this crate creates, read with
    /// [`FrameGuard::map_owned`].
    fn capture_output_frame_shm_owned(
        &self,
        output: &WlOutput,
        cursor_overlay: bool,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<(FrameFormat, FrameGuard)> {
        let (state, frame, frame_format) =
            self.capture_output_frame_get_state_shm(output, cursor_overlay as i32, capture_region)?;
        let pool = match FramePool::owned(&self.registers.shm, &frame_format) {
            Ok(pool) => pool,
            Err(e) => {
                frame.destroy();
                return Err(e);
            }
        };
        let frame_guard = self.ext_image_copy_frame_inner(state, frame.0, frame_format, pool)?;

        Ok((frame_format, frame_guard))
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

        let frame_format = state.dmabuf_formats[0].clone();
        tracing::trace!("Selected frame buffer format: {:#?}", frame_format);
        let bo = match crate::screencopy::allocate_dmabuf(&dmabuf_state.gbmdev, &frame_format) {
            Ok(bo) => bo,
            Err(e) => {
                frame.destroy();
                return Err(e);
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
            frame_format.clone(),
            stride,
            modifier,
            fd,
        )?;

        Ok((frame_format, frame_guard, bo))
    }

    fn capture_output_frame_get_state_ext(
        &self,
        mut state: CaptureFrameState,
        cursor_overlay: i32,
        output: &WlOutput,
    ) -> Result<(CaptureFrameState, WayshotFrame)> {
        let mut event_queue = self.registers.capture_event_queue.borrow_mut();
        let manager = &self.registers.image_copy_capture_manager;
        let qh = event_queue.handle();
        let output_management = &self.registers.output_image_management;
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

        Ok((state, WayshotFrame(frame)))
    }

    fn capture_output_frame_get_state_shm(
        &self,
        output: &WlOutput,
        cursor_overlay: i32,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<(CaptureFrameState, WayshotFrame, FrameFormat)> {
        let (state, frame) =
            self.capture_output_frame_get_state(output, cursor_overlay, capture_region)?;
        let Some(frame_format) = pick_shm_format(&state.formats) else {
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
        _capture_region: Option<EmbeddedRegion>,
    ) -> Result<(CaptureFrameState, WayshotFrame)> {
        let state = CaptureFrameState::new(self.need_try_find_gbm());
        self.capture_output_frame_get_state_ext(state, cursor_overlay, output)
    }

    #[allow(clippy::too_many_arguments)]
    #[cfg(feature = "dmabuf")]
    fn capture_output_frame_inner_dmabuf<T: AsFd>(
        &self,
        mut state: CaptureFrameState,
        frame: WayshotFrame,
        frame_format: DMAFrameFormat,
        stride: u32,
        modifier: u64,
        fd: T,
    ) -> Result<DMAFrameGuard> {
        let frame = frame.0;
        let _destroy_frame = OnDrop(|| frame.destroy());
        if self.dmabuf_state.is_none() {
            return Err(Error::NoDMAStateError);
        }
        let fd = fd.as_fd();

        let mut event_queue = self.registers.capture_event_queue.borrow_mut();
        let dmabuf_wlbuf = self.dmabuf_buffer(fd, stride, modifier, &frame_format)?;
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

    /// A pool over the caller's `fd`, sized for `frame_format`.
    fn fd_pool<T: AsFd>(&self, fd: T, frame_format: &FrameFormat) -> Result<FramePool> {
        let size = frame_format
            .byte_size()
            .try_into()
            .map_err(|_| Error::BufferTooSmall)?;
        let qh = self.registers.capture_event_queue.borrow().handle();
        let pool = self
            .registers
            .shm
            .wl_shm()
            .create_pool(fd.as_fd(), size, &qh, ());
        Ok(FramePool::Fd(pool))
    }

    fn image_copy_frame_inner<T: AsFd>(
        &self,
        state: CaptureFrameState,
        frame: WayshotFrame,
        frame_format: FrameFormat,
        fd: T,
    ) -> Result<FrameGuard> {
        let pool = match self.fd_pool(fd, &frame_format) {
            Ok(pool) => pool,
            Err(e) => {
                frame.destroy();
                return Err(e);
            }
        };
        self.ext_image_copy_frame_inner(state, frame.0, frame_format, pool)
    }

    fn ext_image_copy_frame_inner(
        &self,
        mut state: CaptureFrameState,
        frame: ExtImageCopyCaptureFrameV1,
        frame_format: FrameFormat,
        mut pool: FramePool,
    ) -> Result<FrameGuard> {
        let _destroy_frame = OnDrop(|| frame.destroy());
        let mut event_queue = self.registers.capture_event_queue.borrow_mut();
        let qh = event_queue.handle();

        let buffer = pool.create_buffer(&frame_format, &qh);
        // Destroyed on failure too.
        let mut guard = FrameGuard {
            buffer,
            pool,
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

    /// Captures `output_info` (or `capture_region` of it) into a frame over the shared
    /// memory the compositor wrote.
    #[tracing::instrument(skip_all, fields(output = format!("{output_info}"), region = capture_region.map(|r| format!("{r:}")).unwrap_or("fullscreen".to_string())))]
    fn capture_frame(
        &self,
        output_info: &Output,
        cursor_overlay: bool,
        capture_region: Option<EmbeddedRegion>,
    ) -> Result<(Frame<FrameMemory>, FrameGuard)> {
        let (frame_format, frame_guard) = self.capture_output_frame_shm_owned(
            &output_info.wl_output,
            cursor_overlay,
            capture_region,
        )?;
        let transform = frame_guard
            .transform
            .map_or(output_info.info.transform, wl_transform_to_core);
        let rotated_physical_size = transform.rotated_size(frame_format.size);
        // ext-image-copy always returns the whole output: keep the region's part.
        let crop =
            capture_region.and_then(|region| region::physical_crop(&region, rotated_physical_size));
        let frame = Frame {
            format: shm_to_pixel_format(frame_format.format)
                .ok_or(Error::NoSupportedBufferFormat)?,
            size: frame_format.size,
            stride: frame_format.stride as usize,
            transform,
            logical_region: capture_region
                .map(|capture_region| capture_region.logical())
                .unwrap_or(output_info.info.logical_region),
            crop,
            data: FrameMemory(frame_guard.map_owned()?),
        };
        tracing::debug!(
            "Captured a {:?} frame of {}",
            frame.format,
            frame.logical_region
        );
        Ok((frame, frame_guard))
    }

    /// Captures each `(Output, Option<EmbeddedRegion>)` entry into its own frame.
    pub fn capture_frames(
        &self,
        output_capture_regions: &[(Output, Option<EmbeddedRegion>)],
        cursor_overlay: bool,
    ) -> Result<Vec<(Frame<FrameMemory>, FrameGuard, Output)>> {
        output_capture_regions
            .iter()
            .map(|(output_info, capture_region)| {
                self.capture_frame(output_info, cursor_overlay, *capture_region)
                    .map(|(frame, frame_guard)| (frame, frame_guard, output_info.clone()))
            })
            .collect()
    }

    /// Take a screenshot from the specified region.
    #[tracing::instrument(skip_all, fields(max_scale = tracing::field::Empty))]
    fn screenshot_region_capturer(
        &self,
        region_capturer: RegionCapturer,
        cursor_overlay: bool,
    ) -> Result<Shot> {
        // A region is clipped to the outputs' bounding box: what lies beyond every output
        // is empty, and a hand-typed `60000x60000` would otherwise allocate gigabytes.
        // Gaps between outputs inside the box stay, transparent.
        let region_capturer = match region_capturer {
            RegionCapturer::Region(region) => RegionCapturer::Region(
                EmbeddedRegion::new(
                    region,
                    region::outputs_bounding_box(self.get_all_outputs())?,
                )
                .map(|clipped| clipped.logical())
                .ok_or(Error::RegionOnNoOutput(region))?,
            ),
            outputs => outputs,
        };
        let outputs_capture_regions: Vec<(Output, Option<EmbeddedRegion>)> = match region_capturer {
            RegionCapturer::Outputs(ref outputs) => outputs
                .iter()
                .map(|output_info| (output_info.clone(), None))
                .collect(),
            RegionCapturer::Region(capture_region) => {
                region::outputs_for_region(self.get_all_outputs(), capture_region)
            }
        };

        let frames = self.capture_frames(&outputs_capture_regions, cursor_overlay)?;

        let capture_region: LogicalRegion = match region_capturer {
            RegionCapturer::Outputs(ref outputs) => region::outputs_bounding_box(outputs)?,
            RegionCapturer::Region(region) => region,
        };

        // Only the outputs the region touches go into the result, and set its scale.
        let frames: Vec<_> = frames
            .into_iter()
            .filter(|(_, _, output_info)| {
                EmbeddedRegion::new(capture_region, output_info.info.logical_region).is_some()
            })
            .collect();
        if frames.is_empty() {
            return Err(match region_capturer {
                RegionCapturer::Region(region) => Error::RegionOnNoOutput(region),
                RegionCapturer::Outputs(_) => Error::NoOutputs,
            });
        }
        let max_scale = frames
            .iter()
            .map(|(_, _, output_info)| output_info.info.pixel_scale())
            .fold(1.0, f64::max);
        tracing::Span::current().record("max_scale", max_scale);

        Ok(Shot {
            frames: frames.into_iter().map(|(frame, _, _)| frame).collect(),
            region: capture_region,
            max_scale,
        })
    }

    /// Take a screenshot of the given logical region across all intersecting outputs,
    /// clipped to the outputs' bounding box ([`Shot::region`] is the clipped region).
    pub fn screenshot(&self, capture_region: LogicalRegion, cursor_overlay: bool) -> Result<Shot> {
        self.screenshot_region_capturer(RegionCapturer::Region(capture_region), cursor_overlay)
    }

    /// Take a screenshot from a single output.
    pub fn screenshot_single_output<W>(
        &self,
        output_info: W,
        cursor_overlay: bool,
    ) -> Result<Frame<FrameMemory>>
    where
        W: ToOutput,
    {
        let output_info = &output_info.output();
        let (frame, _) = self.capture_frame(output_info, cursor_overlay, None)?;
        Ok(frame)
    }

    /// Take a screenshot compositing all of the specified `outputs`.
    pub fn screenshot_outputs(&self, outputs: &[Output], cursor_overlay: bool) -> Result<Shot> {
        if outputs.is_empty() {
            return Err(Error::NoOutputs);
        }

        self.screenshot_region_capturer(RegionCapturer::Outputs(outputs.to_owned()), cursor_overlay)
    }

    /// Take a screenshot compositing all accessible outputs.
    pub fn screenshot_all(&self, cursor_overlay: bool) -> Result<Shot> {
        self.screenshot_outputs(self.get_all_outputs(), cursor_overlay)
    }

    /// Take a screenshot of a specific toplevel window, at its own size.
    pub fn screenshot_toplevel<T: AsExtForeignToplevel>(
        &self,
        toplevel: T,
        cursor_overlay: bool,
    ) -> Result<Frame<FrameMemory>> {
        let (frame_format, guard) =
            self.capture_toplevel_frame_shm_owned(cursor_overlay, toplevel.toplevel())?;
        Ok(Frame {
            format: shm_to_pixel_format(frame_format.format)
                .ok_or(Error::NoSupportedBufferFormat)?,
            size: frame_format.size,
            stride: frame_format.stride as usize,
            transform: guard
                .transform
                .map_or(waycapture_core::Transform::Normal, wl_transform_to_core),
            logical_region: LogicalRegion {
                inner: Region {
                    position: Position { x: 0, y: 0 },
                    size: frame_format.size,
                },
            },
            crop: None,
            data: FrameMemory(guard.map_owned()?),
        })
    }

    fn capture_toplevel_frame_get_state(
        &self,
        toplevel: &ExtForeignToplevelHandleV1,
        cursor_overlay: bool,
    ) -> Result<(CaptureFrameState, WayshotFrame)> {
        let mut state = CaptureFrameState::new(self.need_try_find_gbm());
        let mut event_queue = self.registers.capture_event_queue.borrow_mut();
        let qh = event_queue.handle();

        let manager = &self.registers.image_copy_capture_manager;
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

        Ok((state, WayshotFrame(frame)))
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
        let frame_guard = self.image_copy_frame_inner(state, frame, frame_format, fd)?;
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

    /// Captures `toplevel` into shared memory this crate creates, read with
    /// [`FrameGuard::map_owned`].
    fn capture_toplevel_frame_shm_owned(
        &self,
        cursor_overlay: bool,
        toplevel: &ExtForeignToplevelHandleV1,
    ) -> Result<(FrameFormat, FrameGuard)> {
        let (state, frame, frame_format) =
            self.capture_toplevel_frame_get_state_shm(toplevel, cursor_overlay)?;
        let pool = match FramePool::owned(&self.registers.shm, &frame_format) {
            Ok(pool) => pool,
            Err(e) => {
                frame.destroy();
                return Err(e);
            }
        };
        let frame_guard = self.ext_image_copy_frame_inner(state, frame.0, frame_format, pool)?;

        Ok((frame_format, frame_guard))
    }

    /// Starts a toplevel capture and selects the first supported SHM `FrameFormat`.
    pub fn capture_toplevel_frame_get_state_shm(
        &self,
        toplevel: &ExtForeignToplevelHandleV1,
        cursor_overlay: bool,
    ) -> Result<(CaptureFrameState, WayshotFrame, FrameFormat)> {
        let (state, frame) = self.capture_toplevel_frame_get_state(toplevel, cursor_overlay)?;
        let Some(frame_format) = pick_shm_format(&state.formats) else {
            frame.destroy();
            tracing::error!("No suitable frame format found");
            return Err(Error::NoSupportedBufferFormat);
        };

        Ok((state, frame, frame_format))
    }
}

/// The shm format to capture in, from those the compositor offers: one already in the
/// image's byte order (RGBA or RGB) when there is one, so the frame needs no conversion,
/// else the first one waycapture can convert, in the compositor's order.
pub(crate) fn pick_shm_format(offered: &[FrameFormat]) -> Option<FrameFormat> {
    let as_is = |f: &&FrameFormat| {
        matches!(
            f.format,
            wl_shm::Format::Xbgr8888 | wl_shm::Format::Abgr8888 | wl_shm::Format::Bgr888
        )
    };
    let convertible = |f: &&FrameFormat| {
        matches!(
            f.format,
            wl_shm::Format::Xbgr2101010
                | wl_shm::Format::Abgr2101010
                | wl_shm::Format::Argb8888
                | wl_shm::Format::Xrgb8888
        )
    };
    offered
        .iter()
        .find(as_is)
        .or_else(|| offered.iter().find(convertible))
        .copied()
}
