//! The fake compositor for live tests (the `testing` feature): a headless sway to select
//! on, a virtual pointer and keyboard to select with, and `grim` to read back what is on
//! screen.
//!
//! Each test starts its own sway in a private runtime directory, so tests run in parallel
//! and never touch the session they are started from (`WAYLAND_DISPLAY` is ignored). At
//! most one sway per two CPUs runs at once, across every test process (a slot, a lock
//! file), so the waits below time a compositor, not a saturated machine. Without `sway` or
//! `grim` the tests are skipped, unless `WAYSIP_LIVE_TESTS=1` (as in CI), where that is a
//! failure.

use std::io::Write as _;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use wayland_client::protocol::{wl_pointer, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

/// One output, 1280 x 720 at scale 1.
pub const ONE: &[&str] = &["output HEADLESS-1 resolution 1280x720 position 0 0 scale 1"];
/// Two outputs side by side: 1280 x 720 at scale 1, then 1280 x 720 at scale 2 (640 x 360
/// logical) at x = 1280.
pub const TWO: &[&str] = &[
    "output HEADLESS-1 resolution 1280x720 position 0 0 scale 1",
    "output HEADLESS-2 resolution 1280x720 position 1280 0 scale 2",
];

/// The evdev code of Esc.
pub const KEY_ESC: u32 = 1;
/// The evdev code of Enter.
pub const KEY_ENTER: u32 = 28;
/// The evdev code of Space.
pub const KEY_SPACE: u32 = 57;

/// Start a [`Sway`] with these output lines, or return from the test when the tools are
/// missing. For integration tests: the slots are in cargo's `CARGO_TARGET_TMPDIR`.
#[macro_export]
macro_rules! sway_or_skip {
    ($outputs:expr) => {
        match $crate::testing::Sway::start($outputs, env!("CARGO_TARGET_TMPDIR").as_ref()) {
            Some(sway) => sway,
            None => return,
        }
    };
}

/// Poll `f` until it returns `Some`, for up to 10 s.
///
/// # Panics
///
/// After 10 s, naming `what`.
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

/// One of a few lock files in a directory shared by the tests (cargo's temp directory):
/// holding one is permission to run a sway. Waiting for it is not timed.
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
                .expect("a slot file")
        };
        for i in 0..slots {
            let file = open(i);
            if file.try_lock().is_ok() {
                return Self { _lock: file };
            }
        }
        // All taken: queue on one, spread by process and test.
        let i = (std::process::id() as usize + NEXT.fetch_add(1, Ordering::Relaxed)) % slots;
        let file = open(i);
        file.lock().expect("a slot");
        Self { _lock: file }
    }
}

/// A headless sway in a temporary runtime directory, killed on drop.
#[derive(Debug)]
pub struct Sway {
    child: Child,
    runtime: tempfile::TempDir,
    /// The socket's name in the runtime directory (`wayland-1`).
    pub display: String,
    /// Held until sway is gone (fields drop after `Drop::drop`).
    _slot: Slot,
}

impl Sway {
    /// Starts sway with `outputs` (sway config lines), or `None` without sway and grim.
    /// `slots` is a directory every test process shares.
    ///
    /// # Panics
    ///
    /// When sway exits or doesn't start in time, and without sway or grim when
    /// `WAYSIP_LIVE_TESTS=1`.
    pub fn start(outputs: &[&str], slots: &Path) -> Option<Self> {
        let required = std::env::var_os("WAYSIP_LIVE_TESTS").is_some_and(|v| v == "1");
        if let Err(err) = check_tool("sway").and_then(|()| check_tool("grim")) {
            assert!(
                !required,
                "WAYSIP_LIVE_TESTS=1 but sway or grim could not run: {err}"
            );
            eprintln!("skipped: sway and grim are needed for live tests ({err})");
            return None;
        }
        let slot = Slot::take(slots);
        let runtime = tempfile::Builder::new()
            .prefix("waysip-live")
            .tempdir()
            .unwrap();
        let conf = runtime.path().join("sway.conf");
        std::fs::write(&conf, format!("{}\nxwayland disable\n", outputs.join("\n"))).unwrap();
        let log = std::fs::File::create(runtime.path().join("sway.log")).unwrap();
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
        // Ready once every output is there to capture.
        let n = outputs.len();
        wait_for("sway's outputs", || {
            let shot = sway.try_screenshot()?;
            (shot.width > 0 && n > 0).then_some(())
        });
        Some(sway)
    }

    /// The private runtime directory (`XDG_RUNTIME_DIR` for clients).
    pub fn runtime_dir(&self) -> &Path {
        self.runtime.path()
    }

    /// sway's log so far.
    pub fn log(&self) -> String {
        std::fs::read_to_string(self.runtime.path().join("sway.log")).unwrap_or_default()
    }

    /// A new client connection to this sway.
    ///
    /// # Panics
    ///
    /// When the socket refuses.
    pub fn connect(&self) -> Connection {
        let stream = UnixStream::connect(self.runtime.path().join(&self.display)).unwrap();
        Connection::from_socket(stream).unwrap()
    }

    /// A command that runs as a client of this sway only, with `home` as its home.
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

    fn try_screenshot(&self) -> Option<Image> {
        let out = Command::new("grim")
            .args(["-t", "ppm", "-"])
            .env_remove("WAYLAND_SOCKET")
            .env("XDG_RUNTIME_DIR", self.runtime.path())
            .env("WAYLAND_DISPLAY", &self.display)
            .output()
            .ok()?;
        out.status.success().then(|| Image::from_ppm(&out.stdout))
    }

    /// The whole layout, read back with `grim`.
    ///
    /// # Panics
    ///
    /// When grim fails.
    pub fn screenshot(&self) -> Image {
        self.try_screenshot()
            .unwrap_or_else(|| panic!("grim failed; sway log:\n{}", self.log()))
    }

    /// Waits until the screen differs from `before`: an overlay was mapped (or unmapped).
    pub fn wait_for_change(&self, before: &Image) {
        wait_for("the screen to change", || {
            (self.screenshot() != *before).then_some(())
        });
    }

    /// A virtual pointer and keyboard on this sway's seat.
    pub fn input(&self, layout: (u32, u32)) -> Input {
        Input::connect(self.connect(), layout)
    }

    /// Runs `swaymsg` against this private sway instance.
    ///
    /// # Panics
    ///
    /// When the IPC socket is missing or `swaymsg` fails.
    pub fn swaymsg(&self, args: &[&str]) {
        let sock = std::fs::read_dir(self.runtime.path())
            .unwrap()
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

/// An RGB image read back with `grim`.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Three bytes a pixel, row by row.
    pub rgb: Vec<u8>,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Image({}x{})", self.width, self.height)
    }
}

impl Image {
    fn from_ppm(data: &[u8]) -> Self {
        // P6\n<w> <h>\n<max>\n<data>, fields separated by any whitespace.
        let mut fields = Vec::new();
        let mut pos = 0;
        while fields.len() < 4 {
            while data[pos].is_ascii_whitespace() {
                pos += 1;
            }
            let start = pos;
            while !data[pos].is_ascii_whitespace() {
                pos += 1;
            }
            fields.push(std::str::from_utf8(&data[start..pos]).unwrap().to_owned());
        }
        assert_eq!(fields[0], "P6");
        Self {
            width: fields[1].parse().unwrap(),
            height: fields[2].parse().unwrap(),
            rgb: data[pos + 1..].to_vec(),
        }
    }

    /// The colour at `(x, y)`.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * self.width + x) * 3) as usize;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }
}

#[derive(Debug, Default)]
struct InputState {
    pointers: Option<ZwlrVirtualPointerManagerV1>,
    keyboards: Option<ZwpVirtualKeyboardManagerV1>,
    seat: Option<wl_seat::WlSeat>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for InputState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "zwlr_virtual_pointer_manager_v1" => {
                    state.pointers = Some(registry.bind(name, version.min(2), qh, ()));
                }
                "zwp_virtual_keyboard_manager_v1" => {
                    state.keyboards = Some(registry.bind(name, 1, qh, ()));
                }
                "wl_seat" => state.seat = Some(registry.bind(name, 1, qh, ())),
                _ => {}
            }
        }
    }
}
delegate_noop!(InputState: ignore ZwlrVirtualPointerManagerV1);
delegate_noop!(InputState: ignore ZwlrVirtualPointerV1);
delegate_noop!(InputState: ignore ZwpVirtualKeyboardManagerV1);
delegate_noop!(InputState: ignore ZwpVirtualKeyboardV1);
delegate_noop!(InputState: ignore wl_seat::WlSeat);

/// The smallest keymap with the keys the tests press.
const KEYMAP: &str = r#"xkb_keymap {
  xkb_keycodes "waysip-tests" { minimum = 8; maximum = 255; <ESC> = 9; <RTRN> = 36; <SPCE> = 65; };
  xkb_types "waysip-tests" { type "ONE_LEVEL" { modifiers = none; level_name[Level1] = "Any"; }; };
  xkb_compat "waysip-tests" { };
  xkb_symbols "waysip-tests" {
    key <ESC> { [ Escape ] }; key <RTRN> { [ Return ] }; key <SPCE> { [ space ] };
  };
};
"#;

/// A `zwlr_virtual_pointer_v1` and a `zwp_virtual_keyboard_v1` on the compositor's seat.
/// Event times advance 16 ms per call, so they don't depend on the machine's speed.
#[derive(Debug)]
pub struct Input {
    conn: Connection,
    queue: EventQueue<InputState>,
    state: InputState,
    pointer: ZwlrVirtualPointerV1,
    keyboard: ZwpVirtualKeyboardV1,
    layout: (u32, u32),
    time: u32,
}

impl Input {
    fn connect(conn: Connection, layout: (u32, u32)) -> Self {
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        conn.display().get_registry(&qh, ());
        let mut state = InputState::default();
        queue.roundtrip(&mut state).unwrap();
        let pointer = state
            .pointers
            .as_ref()
            .expect("no zwlr_virtual_pointer_manager_v1")
            .create_virtual_pointer(state.seat.as_ref(), &qh, ());
        let keyboard = state
            .keyboards
            .as_ref()
            .expect("no zwp_virtual_keyboard_manager_v1")
            .create_virtual_keyboard(state.seat.as_ref().expect("a seat"), &qh, ());
        let fd = rustix::fs::memfd_create("keymap", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
        let mut file = std::fs::File::from(fd);
        file.write_all(KEYMAP.as_bytes()).unwrap();
        file.write_all(&[0]).unwrap();
        keyboard.keymap(1, file.as_fd(), KEYMAP.len() as u32 + 1);
        let mut this = Self {
            conn,
            queue,
            state,
            pointer,
            keyboard,
            layout,
            time: 1000,
        };
        this.sync();
        this
    }

    fn sync(&mut self) {
        self.conn.flush().unwrap();
        self.queue.roundtrip(&mut self.state).unwrap();
    }

    fn tick(&mut self) -> u32 {
        self.time += 16;
        self.time
    }

    /// Moves the pointer to `(x, y)` in the layout (logical pixels).
    pub fn move_to(&mut self, x: u32, y: u32) {
        let t = self.tick();
        self.pointer
            .motion_absolute(t, x, y, self.layout.0, self.layout.1);
        self.pointer.frame();
        self.sync();
    }

    fn button(&mut self, state: wl_pointer::ButtonState) {
        let t = self.tick();
        self.pointer.button(t, 0x110, state);
        self.pointer.frame();
        self.sync();
    }

    /// Presses the left button.
    pub fn down(&mut self) {
        self.button(wl_pointer::ButtonState::Pressed);
    }

    /// Releases the left button.
    pub fn up(&mut self) {
        self.button(wl_pointer::ButtonState::Released);
    }

    /// Presses and releases the left button.
    pub fn click(&mut self) {
        self.down();
        self.up();
    }

    /// Drags with the left button from `from` to `to`, in three moves.
    pub fn drag(&mut self, from: (u32, u32), to: (u32, u32)) {
        self.move_to(from.0, from.1);
        self.down();
        for i in 1..=3 {
            let x = from.0 as i64 + (to.0 as i64 - from.0 as i64) * i / 3;
            let y = from.1 as i64 + (to.1 as i64 - from.1 as i64) * i / 3;
            self.move_to(x as u32, y as u32);
        }
        self.up();
    }

    /// Presses and releases the key with this evdev code.
    pub fn key(&mut self, code: u32) {
        let t = self.tick();
        self.keyboard.key(t, code, 1);
        self.keyboard.key(t + 1, code, 0);
        self.sync();
    }
}

/// Where tests keep files: a temp dir per test.
///
/// # Panics
///
/// When it can't be made.
pub fn temp_home() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_owned();
    (dir, path)
}
