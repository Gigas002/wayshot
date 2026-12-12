//! The capture port on KDE: KWin's `org.kde.KWin.ScreenShot2` over D-Bus (screens, areas,
//! windows, the workspace), each image read raw from the pipe KWin writes it to.

mod error;
mod format;
mod kwin;
#[cfg(feature = "testing")]
pub mod testing;

pub use error::Error;
pub use kwin::{KWin, Shot, Target};
