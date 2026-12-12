//! A continuous capture session on one output.

use std::time::Instant;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use waycapture_wayland::{Output, WayshotConnection};
use waycast_core::{PixelFormat, Size};
use wayland_client::{Connection, EventQueue};
use wayland_protocols::ext::image_capture_source::v1::client::{
    ext_image_capture_source_v1::ExtImageCaptureSourceV1,
    ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
};
use wayland_protocols::ext::image_copy_capture::v1::client::{
    ext_image_copy_capture_manager_v1::{ExtImageCopyCaptureManagerV1, Options},
    ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1,
};

use crate::dispatch::State;
use crate::{Error, Result};

/// The buffers the compositor accepts for the session's frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Constraints {
    /// A frame's size in pixels, unrotated.
    pub size: Size,
    /// The shm formats waycast knows, in the compositor's order.
    pub shm_formats: Vec<PixelFormat>,
    /// Whether the compositor named a GPU for dmabufs.
    pub dmabuf_device: bool,
    /// DRM fourccs with the modifiers the compositor accepts for each.
    pub dmabuf_formats: Vec<(u32, Vec<u64>)>,
}

/// A capture session on one output: the compositor's constraints, then frame after frame.
#[derive(Debug)]
pub struct Session {
    conn: Connection,
    queue: EventQueue<State>,
    state: State,
    constraints: Constraints,
    manager: ExtImageCopyCaptureManagerV1,
    sources: ExtOutputImageCaptureSourceManagerV1,
    source: ExtImageCaptureSourceV1,
    session: ExtImageCopyCaptureSessionV1,
}

impl Session {
    /// Starts a session on `output` (with the cursor painted in when `cursor`) and waits for
    /// the compositor's buffer constraints.
    ///
    /// # Errors
    ///
    /// [`Error::MissingProtocol`] without `ext-image-copy-capture-v1` or output capture
    /// sources; [`Error::Stopped`] when the compositor stops the session at once; a
    /// connection error.
    pub fn new(capture: &WayshotConnection, output: &Output, cursor: bool) -> Result<Self> {
        let conn = capture.conn.clone();
        let queue = conn.new_event_queue::<State>();
        let qh = queue.handle();
        let manager: ExtImageCopyCaptureManagerV1 = capture
            .globals
            .bind(&qh, 1..=1, ())
            .map_err(|_| Error::MissingProtocol("ext_image_copy_capture_manager_v1"))?;
        let sources: ExtOutputImageCaptureSourceManagerV1 =
            match capture.globals.bind(&qh, 1..=1, ()) {
                Ok(sources) => sources,
                Err(_) => {
                    manager.destroy();
                    return Err(Error::MissingProtocol(
                        "ext_output_image_capture_source_manager_v1",
                    ));
                }
            };
        let source = sources.create_source(&output.wl_output, &qh, ());
        let options = if cursor {
            Options::PaintCursors
        } else {
            Options::empty()
        };
        let session = manager.create_session(&source, options, &qh, ());
        let mut this = Self {
            conn,
            queue,
            state: State::default(),
            constraints: Constraints::default(),
            manager,
            sources,
            source,
            session,
        };
        while this.state.done.is_none() {
            if this.state.stopped {
                return Err(Error::Stopped);
            }
            this.wait(None)?;
        }
        this.constraints = this.state.done.take().unwrap_or_default();
        Ok(this)
    }

    /// The buffers the compositor accepts.
    pub fn constraints(&self) -> &Constraints {
        &self.constraints
    }

    /// Dispatches the events that arrive until `deadline` (forever without one), returning
    /// after the first batch.
    pub(crate) fn wait(&mut self, deadline: Option<Instant>) -> Result<()> {
        if self.queue.dispatch_pending(&mut self.state)? > 0 {
            return Ok(());
        }
        self.conn.flush()?;
        let Some(guard) = self.queue.prepare_read() else {
            self.queue.dispatch_pending(&mut self.state)?;
            return Ok(());
        };
        let timeout = deadline.map(|deadline| {
            let left = deadline.saturating_duration_since(Instant::now());
            Timespec {
                tv_sec: left.as_secs() as _,
                tv_nsec: left.subsec_nanos().into(),
            }
        });
        let readable = {
            let fd = guard.connection_fd();
            let mut fds = [PollFd::new(&fd, PollFlags::IN)];
            match poll(&mut fds, timeout.as_ref()) {
                Ok(_) | Err(rustix::io::Errno::INTR) => {}
                Err(e) => return Err(Error::Wait(e.into())),
            }
            !fds[0].revents().is_empty()
        };
        if readable {
            match guard.read() {
                Ok(_) => {}
                Err(wayland_client::backend::WaylandError::Io(e))
                    if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
            }
        }
        self.queue.dispatch_pending(&mut self.state)?;
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.session.destroy();
        self.source.destroy();
        self.sources.destroy();
        self.manager.destroy();
        let _ = self.conn.flush();
    }
}
