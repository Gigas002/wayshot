//! Private headless sway harness for live integration tests (the `testing` feature).
//!
//! Each test starts its own `sway` in a private temporary runtime directory, so tests run
//! in parallel and never touch the desktop session (`WAYLAND_DISPLAY` is ignored). At most
//! one sway per two CPUs runs at once across test processes via lock files in a shared
//! slots directory (`CARGO_TARGET_TMPDIR`), and at most [`GPU_SLOTS`] GPU-rendered ones
//! (many at once have crashed an NVIDIA GPU, needing a reset). Without `sway`, tests skip unless a family's
//! live-test variable is `1` (`WAYSHOT_LIVE_TESTS` or `WAYSIP_LIVE_TESTS`, as in CI), where
//! missing `sway` fails the test.

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use wayland_client::Connection;

#[cfg(feature = "capture")]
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

/// Starts a GPU-rendered [`Sway`] ([`Sway::start_gpu`]) with these output config lines, or
/// returns early from the test when `sway` or a render node is unavailable.
#[macro_export]
macro_rules! sway_gpu_or_skip {
    ($outputs:expr) => {
        match $crate::testing::Sway::start_gpu($outputs, env!("CARGO_TARGET_TMPDIR").as_ref()) {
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

/// The first GPU render node (`/dev/dri/renderD*`) this user can open, if any.
pub fn render_node() -> Option<PathBuf> {
    let mut nodes: Vec<PathBuf> = std::fs::read_dir("/dev/dri")
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("renderD"))
        })
        .collect();
    nodes.sort();
    nodes.into_iter().find(|p| {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(p)
            .is_ok()
    })
}

/// Whether live tests must run rather than skip: `WAYSHOT_LIVE_TESTS=1` or
/// `WAYSIP_LIVE_TESTS=1`, as in CI.
pub fn live_tests_required() -> bool {
    ["WAYSHOT_LIVE_TESTS", "WAYSIP_LIVE_TESTS"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|v| v == "1"))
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

/// Whether `tool` runs (`tool --version`).
///
/// # Errors
///
/// When it can't be started or fails.
pub fn check_tool(tool: &str) -> std::io::Result<()> {
    Command::new(tool)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|_| ())
}

/// GPU-rendered sways running at once, across test processes.
pub const GPU_SLOTS: usize = 2;

#[derive(Debug)]
struct Slot {
    _lock: std::fs::File,
}

impl Slot {
    /// Takes one of `count` slots named `name-N` in `dir`, waiting when all are taken.
    fn take(dir: &Path, name: &str, count: usize) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);

        let open = |i: usize| {
            std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join(format!("{name}-{i}")))
                .expect("open live test slot file")
        };
        for i in 0..count {
            let file = open(i);
            if file.try_lock().is_ok() {
                return Self { _lock: file };
            }
        }
        let i = (std::process::id() as usize + NEXT.fetch_add(1, Ordering::Relaxed)) % count;
        let file = open(i);
        file.lock().expect("lock live test slot file");
        Self { _lock: file }
    }

    /// A slot for any sway: one per two CPUs.
    fn sway(dir: &Path) -> Self {
        let count = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(2));
        Self::take(dir, "live-slot", count)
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
    /// Held by a GPU-rendered sway; taken before `_slot`, so waiting never deadlocks.
    _gpu_slot: Option<Slot>,
}

impl Sway {
    /// Starts headless sway with `outputs` config lines, or returns `None` when `sway` is
    /// missing (unless [`live_tests_required`]).
    ///
    /// # Panics
    ///
    /// When sway exits early or times out, or when [`live_tests_required`] and `sway` is
    /// missing.
    pub fn start(outputs: &[&str], slots: &Path) -> Option<Self> {
        Self::start_with(outputs, slots, None)
    }

    /// Starts a sway like [`Sway::start`] that renders on the GPU, with `gles2` on the first
    /// render node, so clients get dmabuf capture formats and EGL works. Returns `None`
    /// (skips) on a machine without a render node, such as a CI runner.
    ///
    /// # Panics
    ///
    /// As [`Sway::start`].
    pub fn start_gpu(outputs: &[&str], slots: &Path) -> Option<Self> {
        let Some(node) = render_node() else {
            eprintln!("skipped: no /dev/dri/renderD* render node for GPU live tests");
            return None;
        };
        Self::start_with(outputs, slots, Some(&node))
    }

    fn start_with(outputs: &[&str], slots: &Path, gpu: Option<&Path>) -> Option<Self> {
        let required = live_tests_required();
        if let Err(err) = check_tool("sway") {
            assert!(
                !required,
                "live tests are required but sway could not run: {err}"
            );
            eprintln!("skipped: sway is needed for live tests ({err})");
            return None;
        }
        let gpu_slot = gpu.map(|_| Slot::take(slots, "gpu-slot", GPU_SLOTS));
        let slot = Slot::sway(slots);
        let runtime = tempfile::Builder::new()
            .prefix("wayshot-live")
            .tempdir()
            .expect("create runtime dir");
        let conf = runtime.path().join("sway.conf");
        std::fs::write(&conf, format!("{}\nxwayland disable\n", outputs.join("\n")))
            .expect("write sway.conf");
        let log = std::fs::File::create(runtime.path().join("sway.log")).expect("create sway.log");
        let mut command = Command::new("sway");
        match gpu {
            Some(node) => command
                .env("WLR_RENDERER", "gles2")
                .env("WLR_RENDER_DRM_DEVICE", node),
            None => command.env("WLR_RENDERER", "pixman"),
        };
        let child = command
            .arg("-c")
            .arg(&conf)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("DISPLAY")
            .env_remove("SWAYSOCK")
            .env("XDG_RUNTIME_DIR", runtime.path())
            .env("WLR_BACKENDS", "headless")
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
            _gpu_slot: gpu_slot,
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
            let described = self::outputs(&sway.try_connect()?)?;
            let ready = described.len() >= expected
                && described
                    .iter()
                    .all(|o| o.physical_size.width > 0 && o.logical_size().width > 0);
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
    #[cfg(feature = "capture")]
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

/// A mapped xdg-shell window in a private sway, shown until dropped: a toplevel for the
/// foreign-toplevel and toplevel-capture live tests.
pub struct Window {
    conn: Connection,
    queue: wayland_client::EventQueue<WindowState>,
    state: WindowState,
}

/// The outputs `conn`'s compositor describes now, read through smithay-client-toolkit;
/// `None` when the connection fails.
pub fn outputs(conn: &Connection) -> Option<Vec<waycapture_core::OutputInfo>> {
    let (globals, mut queue) =
        wayland_client::globals::registry_queue_init::<WindowState>(conn).ok()?;
    let qh = queue.handle();
    let mut state = WindowState {
        registry: smithay_client_toolkit::registry::RegistryState::new(&globals),
        shm: smithay_client_toolkit::shm::Shm::bind(&globals, &qh).ok()?,
        outputs: smithay_client_toolkit::output::OutputState::new(&globals, &qh),
        window: None,
        pool: None,
        buffer: None,
        size: (0, 0),
        configures: 0,
    };
    // The wl_output events, then the xdg-output ones they lead to.
    queue.roundtrip(&mut state).ok()?;
    queue.roundtrip(&mut state).ok()?;
    let outputs = state
        .outputs
        .outputs()
        .filter_map(|wl| state.outputs.info(&wl))
        .map(|info| crate::output::info(&info))
        .collect();
    Some(outputs)
}

struct WindowState {
    registry: smithay_client_toolkit::registry::RegistryState,
    shm: smithay_client_toolkit::shm::Shm,
    outputs: smithay_client_toolkit::output::OutputState,
    window: Option<smithay_client_toolkit::shell::xdg::window::Window>,
    pool: Option<smithay_client_toolkit::shm::slot::SlotPool>,
    buffer: Option<smithay_client_toolkit::shm::slot::Buffer>,
    size: (u32, u32),
    configures: u32,
}

impl Sway {
    /// Opens a window with `app_id` and `title`, and waits until sway has mapped it.
    ///
    /// # Panics
    ///
    /// If binding the globals or drawing the window fails.
    pub fn window(&self, app_id: &str, title: &str) -> Window {
        use smithay_client_toolkit::{
            compositor::CompositorState,
            registry::RegistryState,
            shell::{
                WaylandSurface,
                xdg::{XdgShell, window::WindowDecorations},
            },
            shm::Shm,
        };

        let conn = self.connect();
        let (globals, mut queue) =
            wayland_client::globals::registry_queue_init::<WindowState>(&conn).expect("registry");
        let qh = queue.handle();
        let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
        let xdg_shell = XdgShell::bind(&globals, &qh).expect("xdg_wm_base");
        let mut state = WindowState {
            registry: RegistryState::new(&globals),
            shm: Shm::bind(&globals, &qh).expect("wl_shm"),
            outputs: smithay_client_toolkit::output::OutputState::new(&globals, &qh),
            window: None,
            pool: None,
            buffer: None,
            size: (0, 0),
            configures: 0,
        };
        let window =
            xdg_shell.create_window(compositor.create_surface(&qh), WindowDecorations::None, &qh);
        window.set_app_id(app_id);
        window.set_title(title);
        window.commit();
        state.window = Some(window);
        while state.configures == 0 {
            queue
                .blocking_dispatch(&mut state)
                .expect("dispatch window events");
        }
        // The first buffer maps the window, and sway answers with the tiled size: redraw
        // until a roundtrip brings no new configure, so sway shows the last buffer.
        loop {
            let configures = state.configures;
            queue
                .roundtrip(&mut state)
                .expect("roundtrip after mapping");
            if state.configures == configures {
                break;
            }
        }
        Window { conn, queue, state }
    }
}

impl Window {
    /// The size sway gave the window, in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.state.size
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // Destroys the toplevel; the roundtrip makes sure sway has closed it before returning.
        self.state.window = None;
        self.state.buffer = None;
        self.state.pool = None;
        let _ = self.queue.roundtrip(&mut self.state);
        let _ = self.conn.flush();
    }
}

impl smithay_client_toolkit::shell::xdg::window::WindowHandler for WindowState {
    fn request_close(
        &mut self,
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
        _: &smithay_client_toolkit::shell::xdg::window::Window,
    ) {
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
        window: &smithay_client_toolkit::shell::xdg::window::Window,
        configure: smithay_client_toolkit::shell::xdg::window::WindowConfigure,
        _: u32,
    ) {
        use smithay_client_toolkit::shell::WaylandSurface;
        use wayland_client::protocol::wl_shm;

        let width = configure.new_size.0.map_or(320, |w| w.get());
        let height = configure.new_size.1.map_or(240, |h| h.get());
        let stride = width * 4;
        let len = (stride * height) as usize;
        let mut pool = smithay_client_toolkit::shm::slot::SlotPool::new(len, &self.shm)
            .expect("window shm pool");
        let (buffer, canvas) = pool
            .create_buffer(
                width as i32,
                height as i32,
                stride as i32,
                wl_shm::Format::Xrgb8888,
            )
            .expect("window buffer");
        // Opaque mid-grey: any capture of it is easy to tell from the black background.
        canvas.fill(0x80);
        let surface = window.wl_surface();
        buffer.attach_to(surface).expect("attach the window buffer");
        surface.damage_buffer(0, 0, width as i32, height as i32);
        window.commit();
        self.buffer = Some(buffer);
        self.pool = Some(pool);
        self.size = (width, height);
        self.configures += 1;
    }
}

impl smithay_client_toolkit::compositor::CompositorHandler for WindowState {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
        _: &wayland_client::protocol::wl_surface::WlSurface,
        _: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
        _: &wayland_client::protocol::wl_surface::WlSurface,
        _: wayland_client::protocol::wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
        _: &wayland_client::protocol::wl_surface::WlSurface,
        _: u32,
    ) {
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
        _: &wayland_client::protocol::wl_surface::WlSurface,
        _: &wayland_client::protocol::wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
        _: &wayland_client::protocol::wl_surface::WlSurface,
        _: &wayland_client::protocol::wl_output::WlOutput,
    ) {
    }
}

impl smithay_client_toolkit::output::OutputHandler for WindowState {
    fn output_state(&mut self) -> &mut smithay_client_toolkit::output::OutputState {
        &mut self.outputs
    }

    fn new_output(
        &mut self,
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
        _: wayland_client::protocol::wl_output::WlOutput,
    ) {
    }

    fn update_output(
        &mut self,
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
        _: wayland_client::protocol::wl_output::WlOutput,
    ) {
    }

    fn output_destroyed(
        &mut self,
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
        _: wayland_client::protocol::wl_output::WlOutput,
    ) {
    }
}

impl smithay_client_toolkit::shm::ShmHandler for WindowState {
    fn shm_state(&mut self) -> &mut smithay_client_toolkit::shm::Shm {
        &mut self.shm
    }
}

impl smithay_client_toolkit::registry::ProvidesRegistryState for WindowState {
    fn registry(&mut self) -> &mut smithay_client_toolkit::registry::RegistryState {
        &mut self.registry
    }

    smithay_client_toolkit::registry_handlers!(smithay_client_toolkit::output::OutputState);
}

smithay_client_toolkit::delegate_registry!(WindowState);
smithay_client_toolkit::delegate_dispatch2!(WindowState);
