//! A private headless KWin for live tests (the `testing` feature).
//!
//! Each test starts its own `dbus-daemon` (a minimal config: no service activation) and
//! `kwin_wayland --virtual` in a private temporary runtime directory, so tests run in
//! parallel and never touch the desktop session's bus or compositor. A KWin takes one of
//! the slots `waycapture_wayland::testing`'s sways take (lock files `live-slot-N` in the
//! shared slots directory, `CARGO_TARGET_TMPDIR`), so at most one compositor per two CPUs
//! runs at once across test processes, KWin or sway. Programs run with [`KWin::command`] find a `.desktop`
//! file granting them ScreenShot2, as an installed program has (the headless KWin 6.8.4
//! answers without one). Without
//! `kwin_wayland` or `dbus-daemon`, tests skip unless `WAYSHOT_KWIN_TESTS=1`, where they
//! fail.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Starts a [`KWin`] with one 1280 x 720 output, or returns early from the test when KWin
/// can't run here.
#[macro_export]
macro_rules! kwin_or_skip {
    () => {
        match $crate::testing::KWin::start(env!("CARGO_TARGET_TMPDIR").as_ref()) {
            Some(kwin) => kwin,
            None => return,
        }
    };
}

/// The output's name and size.
pub const OUTPUT: (&str, u32, u32) = ("Virtual-0", 1280, 720);

/// Whether KWin live tests must run rather than skip: `WAYSHOT_KWIN_TESTS=1`.
pub fn kwin_tests_required() -> bool {
    std::env::var("WAYSHOT_KWIN_TESTS").is_ok_and(|v| v == "1")
}

/// Waits up to 20 seconds for `f` to give a value.
///
/// # Panics
///
/// When it doesn't.
pub fn wait_for<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[derive(Debug)]
struct Slot {
    _lock: std::fs::File,
}

impl Slot {
    /// One of a slot per two CPUs, named `live-slot-N` in `dir` as sway's, waiting when all
    /// are taken.
    fn take(dir: &Path) -> Self {
        let count = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(2));
        let open = |i: usize| {
            std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join(format!("live-slot-{i}")))
                .expect("open live test slot file")
        };
        for i in 0..count {
            let file = open(i);
            if file.try_lock().is_ok() {
                return Self { _lock: file };
            }
        }
        let file = open(std::process::id() as usize % count);
        file.lock().expect("lock live test slot file");
        Self { _lock: file }
    }
}

/// A child process killed and waited for on drop.
#[derive(Debug)]
struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A private headless KWin on a private D-Bus, both stopped on drop.
#[derive(Debug)]
pub struct KWin {
    // Dropped in order: KWin before its bus, the directory last.
    _kwin: Killed,
    _bus: Killed,
    dir: tempfile::TempDir,
    /// The bus's address (`unix:path=…`).
    pub bus: String,
    /// The Wayland socket's name in the runtime directory.
    pub display: String,
    _slot: Slot,
}

impl KWin {
    /// Starts a bus and KWin with one [`OUTPUT`], waiting until KWin is on the bus, or `None`
    /// when they aren't installed (and [`kwin_tests_required`] isn't set).
    ///
    /// # Panics
    ///
    /// When they fail to start, or are missing while required.
    pub fn start(slots: &Path) -> Option<Self> {
        let installed = ["kwin_wayland", "dbus-daemon"].iter().all(|tool| {
            Command::new(tool)
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        });
        if !installed {
            assert!(
                !kwin_tests_required(),
                "WAYSHOT_KWIN_TESTS=1 but kwin_wayland or dbus-daemon is missing"
            );
            eprintln!("skipped: no kwin_wayland or dbus-daemon for KWin live tests");
            return None;
        }
        let slot = Slot::take(slots);
        let dir = tempfile::Builder::new()
            .prefix("kwin-")
            .tempdir()
            .expect("temp dir");
        let runtime = dir.path().join("run");
        let home = dir.path().join("home");
        for d in [&runtime, &home] {
            std::fs::create_dir(d).expect("make dir");
        }
        std::fs::set_permissions(
            &runtime,
            std::os::unix::fs::PermissionsExt::from_mode(0o700),
        )
        .expect("runtime dir mode");
        let socket = dir.path().join("bus");
        let config = dir.path().join("bus.conf");
        std::fs::write(
            &config,
            format!(
                "<busconfig><type>session</type><listen>unix:path={}</listen>\
                 <policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/>\
                 <allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>",
                socket.display()
            ),
        )
        .expect("bus config");
        let bus = Killed(
            Command::new("dbus-daemon")
                .arg("--nofork")
                .arg(format!("--config-file={}", config.display()))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("start dbus-daemon"),
        );
        let address = format!("unix:path={}", socket.display());
        wait_for("the D-Bus socket", || socket.exists().then_some(()));
        let display = "kwin-test".to_string();
        let log = std::fs::File::create(dir.path().join("kwin.log")).expect("kwin log");
        let kwin = Killed(
            Self::env(Command::new("kwin_wayland"), dir.path(), &address)
                .args([
                    "--virtual",
                    "--no-lockscreen",
                    "--no-global-shortcuts",
                    "--no-kactivities",
                    "--width",
                    &OUTPUT.1.to_string(),
                    "--height",
                    &OUTPUT.2.to_string(),
                    "--socket",
                    &display,
                ])
                .stdout(Stdio::null())
                .stderr(log)
                .spawn()
                .expect("start kwin_wayland"),
        );
        let kwin = Self {
            _kwin: kwin,
            _bus: bus,
            dir,
            bus: address,
            display,
            _slot: slot,
        };
        let conn = kwin.connect_bus();
        wait_for("KWin's ScreenShot2 on the bus", || {
            let has: bool = conn
                .call_method(
                    Some("org.freedesktop.DBus"),
                    "/org/freedesktop/DBus",
                    Some("org.freedesktop.DBus"),
                    "NameHasOwner",
                    &("org.kde.KWin",),
                )
                .ok()?
                .body()
                .deserialize()
                .ok()?;
            has.then_some(())
        });
        Some(kwin)
    }

    /// The environment of a program on this KWin and bus, in `dir`.
    fn env(mut command: Command, dir: &Path, bus: &str) -> Command {
        command
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("XDG_RUNTIME_DIR", dir.join("run"))
            .env("HOME", dir.join("home"))
            .env("XDG_CONFIG_HOME", dir.join("home/.config"))
            .env(
                "XDG_DATA_DIRS",
                format!("{}:/usr/local/share:/usr/share", dir.join("data").display()),
            )
            .env("DBUS_SESSION_BUS_ADDRESS", bus)
            .env("QT_QPA_PLATFORM", "offscreen");
        // Under cargo-llvm-cov, the programs' coverage counts too.
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile);
        }
        command
    }

    /// A connection to the private bus.
    ///
    /// # Panics
    ///
    /// When it can't be made.
    pub fn connect_bus(&self) -> zbus::blocking::Connection {
        zbus::blocking::connection::Builder::address(self.bus.as_str())
            .and_then(|b| b.build())
            .expect("connect to the private bus")
    }

    /// The runtime directory, with the Wayland socket.
    pub fn runtime(&self) -> PathBuf {
        self.dir.path().join("run")
    }

    /// `program` on this KWin and bus (`WAYLAND_DISPLAY`, `DBUS_SESSION_BUS_ADDRESS`), with
    /// a `.desktop` file granting it ScreenShot2, forwarding `LLVM_PROFILE_FILE` under
    /// cargo-llvm-cov.
    ///
    /// # Panics
    ///
    /// When the `.desktop` file can't be written.
    pub fn command(&self, program: impl AsRef<Path>) -> Command {
        let program = program.as_ref();
        let apps = self.dir.path().join("data/applications");
        std::fs::create_dir_all(&apps).expect("applications dir");
        let name = program
            .file_name()
            .map_or("program".into(), |n| n.to_string_lossy().into_owned());
        std::fs::write(
            apps.join(format!("{name}.desktop")),
            format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec={}\nNoDisplay=true\n\
                 X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2\n",
                program.display()
            ),
        )
        .expect("write .desktop");
        let mut command = Self::env(Command::new(program), self.dir.path(), &self.bus);
        command.env("WAYLAND_DISPLAY", &self.display);
        command
    }
}
