//! Private headless sway harness for live integration tests (the `testing` feature).
//!
//! Each test starts its own `sway` in a private temporary runtime directory, so tests run
//! in parallel and never touch the desktop session (`WAYLAND_DISPLAY` is ignored). At most
//! one sway per two CPUs runs at once across test processes via lock files in a shared
//! slots directory (`CARGO_TARGET_TMPDIR`). Without `sway`, tests skip unless
//! `WAYSHOT_LIVE_TESTS=1` (as in CI), where missing `sway` fails the test.

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use wayland_client::Connection;

use crate::WayshotConnection;

/// One output: 1280x720 at scale 1.
pub const ONE: &[&str] = &["output HEADLESS-1 resolution 1280x720 position 0 0 scale 1"];
/// Two outputs side by side: 1280x720 at scale 1, and 1280x720 at scale 2 (640x360 logical).
pub const TWO: &[&str] = &[
    "output HEADLESS-1 resolution 1280x720 position 0 0 scale 1",
    "output HEADLESS-2 resolution 1280x720 position 1280 0 scale 2",
];
/// One portrait output: 1920x1080 rotated 90 degrees at scale 2 (540x960 logical, 1080x1920 physical).
pub const ROTATED_HIDPI: &[&str] =
    &["output HEADLESS-1 resolution 1920x1080 position 0 0 scale 2 transform 90"];

/// Starts a [`Sway`] with these output config lines, or returns early from the test when
/// `sway` is unavailable.
#[macro_export]
macro_rules! sway_or_skip {
    ($outputs:expr) => {
        match $crate::testing::Sway::start($outputs, env!("CARGO_TARGET_TMPDIR").as_ref()) {
            Some(sway) => sway,
            None => return,
        }
    };
}

/// A fresh temporary home directory for isolated binary tests.
///
/// # Panics
///
/// If the temporary directory cannot be created.
pub fn temp_home() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix("wayshot-home")
        .tempdir()
        .expect("create temp home");
    let path = dir.path().to_path_buf();
    (dir, path)
}

/// Polls `f` until it returns `Some`, for up to 10 seconds.
///
/// # Panics
///
/// After 10 seconds, naming `what`.
pub fn wait_for<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn check_tool(tool: &str) -> std::io::Result<()> {
    Command::new(tool)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|_| ())
}

#[derive(Debug)]
struct Slot {
    _lock: std::fs::File,
}

impl Slot {
    fn take(dir: &Path) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);

        let slots = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(2));
        let open = |i: usize| {
            std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join(format!("live-slot-{i}")))
                .expect("open live test slot file")
        };
        for i in 0..slots {
            let file = open(i);
            if file.try_lock().is_ok() {
                return Self { _lock: file };
            }
        }
        let i = (std::process::id() as usize + NEXT.fetch_add(1, Ordering::Relaxed)) % slots;
        let file = open(i);
        file.lock().expect("lock live test slot file");
        Self { _lock: file }
    }
}

/// A private headless sway instance in a temporary runtime directory, killed on drop.
#[derive(Debug)]
pub struct Sway {
    child: Child,
    runtime: tempfile::TempDir,
    /// Socket name inside `runtime` (e.g. `wayland-1`).
    pub display: String,
    _slot: Slot,
}

impl Sway {
    /// Starts headless sway with `outputs` config lines, or returns `None` when `sway` is
    /// missing (unless `WAYSHOT_LIVE_TESTS=1`).
    ///
    /// # Panics
    ///
    /// When sway exits early or times out, or when `WAYSHOT_LIVE_TESTS=1` and `sway` is
    /// missing.
    pub fn start(outputs: &[&str], slots: &Path) -> Option<Self> {
        let required = std::env::var_os("WAYSHOT_LIVE_TESTS").is_some_and(|v| v == "1");
        if let Err(err) = check_tool("sway") {
            assert!(
                !required,
                "WAYSHOT_LIVE_TESTS=1 but sway could not run: {err}"
            );
            eprintln!("skipped: sway is needed for live tests ({err})");
            return None;
        }
        let slot = Slot::take(slots);
        let runtime = tempfile::Builder::new()
            .prefix("wayshot-live")
            .tempdir()
            .expect("create runtime dir");
        let conf = runtime.path().join("sway.conf");
        std::fs::write(&conf, format!("{}\nxwayland disable\n", outputs.join("\n")))
            .expect("write sway.conf");
        let log = std::fs::File::create(runtime.path().join("sway.log")).expect("create sway.log");
        let child = Command::new("sway")
            .arg("-c")
            .arg(&conf)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("DISPLAY")
            .env_remove("SWAYSOCK")
            .env("XDG_RUNTIME_DIR", runtime.path())
            .env("WLR_BACKENDS", "headless")
            .env("WLR_RENDERER", "pixman")
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .env("WLR_HEADLESS_OUTPUTS", outputs.len().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .expect("spawn sway");

        let mut sway = Self {
            child,
            runtime,
            display: String::new(),
            _slot: slot,
        };
        let dir = sway.runtime.path().to_owned();
        sway.display = wait_for("sway's socket", || {
            if let Ok(Some(status)) = sway.child.try_wait() {
                panic!("sway exited ({status}):\n{}", sway.log());
            }
            std::fs::read_dir(&dir)
                .ok()?
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .find(|n| n.starts_with("wayland-") && !n.ends_with(".lock"))
        });

        let expected = outputs.len();
        wait_for("sway's outputs", || {
            let conn = sway.try_connect()?;
            let ws = WayshotConnection::from_connection(conn).ok()?;
            let ready = ws.get_all_outputs().len() >= expected
                && ws
                    .get_all_outputs()
                    .iter()
                    .all(|o| o.physical_size.width > 0 && o.logical_region.inner.size.width > 0);
            ready.then_some(())
        });

        Some(sway)
    }

    /// Private `XDG_RUNTIME_DIR` for this compositor.
    pub fn runtime_dir(&self) -> &Path {
        self.runtime.path()
    }

    /// Contents of sway's stderr log.
    pub fn log(&self) -> String {
        std::fs::read_to_string(self.runtime.path().join("sway.log")).unwrap_or_default()
    }

    fn try_connect(&self) -> Option<Connection> {
        let stream = UnixStream::connect(self.runtime.path().join(&self.display)).ok()?;
        Connection::from_socket(stream).ok()
    }

    /// Opens a fresh Wayland [`Connection`] to this private sway.
    ///
    /// # Panics
    ///
    /// If the socket connection fails.
    pub fn connect(&self) -> Connection {
        self.try_connect()
            .unwrap_or_else(|| panic!("connect to sway failed; log:\n{}", self.log()))
    }

    /// Opens a [`WayshotConnection`] connected to this private sway.
    ///
    /// # Panics
    ///
    /// If connecting or binding Wayland protocols fails.
    pub fn wayshot(&self) -> WayshotConnection {
        WayshotConnection::from_connection(self.connect())
            .unwrap_or_else(|e| panic!("WayshotConnection failed: {e}\nsway log:\n{}", self.log()))
    }

    /// Builds a [`Command`] configured to talk only to this private sway, with an isolated
    /// `home` and forwarding `LLVM_PROFILE_FILE` when running under `cargo-llvm-cov`.
    pub fn command(&self, program: impl AsRef<std::ffi::OsStr>, home: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", home)
            .env("XDG_CACHE_HOME", home.join("cache"))
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_RUNTIME_DIR", self.runtime.path())
            .env("WAYLAND_DISPLAY", &self.display);
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            cmd.env("LLVM_PROFILE_FILE", profile);
        }
        cmd
    }

    /// Runs `swaymsg` against this private sway instance.
    ///
    /// # Panics
    ///
    /// When the IPC socket is missing or `swaymsg` fails.
    pub fn swaymsg(&self, args: &[&str]) {
        let sock = std::fs::read_dir(self.runtime.path())
            .expect("read runtime dir")
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("sway-ipc.") && n.ends_with(".sock"))
            })
            .expect("sway IPC socket");
        let out = Command::new("swaymsg")
            .args(args)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("SWAYSOCK", sock)
            .output()
            .expect("run swaymsg");
        assert!(
            out.status.success(),
            "swaymsg {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

impl Drop for Sway {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
