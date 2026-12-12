//! waysip's additions to `waycapture-wayland`'s headless sway for live tests (the
//! `testing` feature): output layouts, `grim` to read back what is on screen, and a
//! virtual pointer and keyboard to select with.
//!
//! Without `sway` or `grim` the tests are skipped, unless live tests are required
//! (`WAYSIP_LIVE_TESTS=1`, as in CI), where that is a failure.

use std::io::Write as _;
use std::os::fd::AsFd;
use std::path::Path;
use std::process::Command;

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

pub use waycapture_wayland::testing::{Sway, temp_home, wait_for};

/// One output, 1280 x 720 at scale 1.
pub const ONE: &[&str] = &["output HEADLESS-1 resolution 1280x720 position 0 0 scale 1"];
/// One 1920 x 1080 output at the fractional scale 1.5 (1280 x 720 logical).
pub const FRACTIONAL: &[&str] = &["output HEADLESS-1 resolution 1920x1080 position 0 0 scale 1.5"];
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

/// Start a [`Sway`] with these output lines, or return from the test when `sway` or `grim`
/// is missing. For integration tests: the slots are in cargo's `CARGO_TARGET_TMPDIR`.
#[macro_export]
macro_rules! sway_or_skip {
    ($outputs:expr) => {
        match $crate::testing::start($outputs, env!("CARGO_TARGET_TMPDIR").as_ref()) {
            Some(sway) => sway,
            None => return,
        }
    };
}

/// A sway with `outputs` (sway config lines) that `grim` can read back, or `None` without
/// `sway` or `grim`. `slots` is a directory every test process shares.
///
/// # Panics
///
/// As [`Sway::start`], and without `grim` when live tests are required.
pub fn start(outputs: &[&str], slots: &Path) -> Option<Sway> {
    if let Err(err) = waycapture_wayland::testing::check_tool("grim") {
        assert!(
            !waycapture_wayland::testing::live_tests_required(),
            "live tests are required but grim could not run: {err}"
        );
        eprintln!("skipped: grim is needed for waysip's live tests ({err})");
        return None;
    }
    let sway = Sway::start(outputs, slots)?;
    // Ready once grim reads the layout back.
    wait_for("grim to read sway back", || {
        try_screenshot(&sway).filter(|shot| shot.width > 0)
    });
    Some(sway)
}

/// What waysip's live tests do with a [`Sway`].
pub trait SwayExt {
    /// The whole layout, read back with `grim`.
    ///
    /// # Panics
    ///
    /// When grim fails.
    fn screenshot(&self) -> Image;

    /// Waits until the screen differs from `before`: an overlay was mapped (or unmapped).
    fn wait_for_change(&self, before: &Image);

    /// A virtual pointer and keyboard on this sway's seat.
    fn input(&self, layout: (u32, u32)) -> Input;
}

impl SwayExt for Sway {
    fn screenshot(&self) -> Image {
        try_screenshot(self).unwrap_or_else(|| panic!("grim failed; sway log:\n{}", self.log()))
    }

    fn wait_for_change(&self, before: &Image) {
        wait_for("the screen to change", || {
            (self.screenshot() != *before).then_some(())
        });
    }

    fn input(&self, layout: (u32, u32)) -> Input {
        Input::connect(self.connect(), layout)
    }
}

fn try_screenshot(sway: &Sway) -> Option<Image> {
    let out = Command::new("grim")
        .args(["-t", "ppm", "-"])
        .env_remove("WAYLAND_SOCKET")
        .env("XDG_RUNTIME_DIR", sway.runtime_dir())
        .env("WAYLAND_DISPLAY", &sway.display)
        .output()
        .ok()?;
    out.status.success().then(|| Image::from_ppm(&out.stdout))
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
