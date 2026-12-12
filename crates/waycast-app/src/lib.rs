//! waycast's use case: frames from a capture session, through a GPU backend only when one
//! is needed, to a sink.

mod error;
mod raw;
mod stream;

pub use error::Error;
pub use raw::{NoGpu, RawSink};
pub use stream::{Request, connect, raw_stream_format, stream};
pub use waycast_core::{
    FrameSink, GpuBackend, LogicalRegion, Pacing, Region, StreamFormat, StreamParams,
};
#[cfg(feature = "egl")]
pub use waycast_egl::EglBackend;
#[cfg(feature = "pipewire")]
pub use waycast_pipewire::PipeWireSink;
pub use waycast_wayland::{ConnectError, WayshotConnection};
