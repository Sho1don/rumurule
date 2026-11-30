//! One process per desktop session.
//!
//! A second launch used to start a whole second copy: another Xray, another
//! tray icon and another pair of listening ports. Nothing stopped it, so a
//! user could stack copies until the ports ran out. The running copy now owns
//! a socket in the runtime directory; a later launch asks it to come forward
//! and exits before touching the network or the tray.

#[cfg(unix)]
mod platform {
    use std::io::Write;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;

    use tauri::{AppHandle, Manager};

    const SHOW: &[u8] = b"show";

    /// What a launch got from the socket.
    pub enum Claim {
        /// This process owns the socket and listens for later launches.
        Owner(UnixListener),
        /// A copy is already up and has been asked to show its window.
        AlreadyRunning,
        /// The socket could not be created. The app still starts: a rare
        /// extra copy is a smaller problem than refusing to run at all.
        Unavailable,
    }

    /// Where the running copy listens. The runtime directory is per user and
    /// is cleared at logout, so the socket never outlives the session.
    fn socket_path() -> PathBuf {
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        // SAFETY: getuid has no preconditions.
        let uid = unsafe { libc::getuid() };
        base.join(format!("rumurule-{uid}.sock"))
    }

    /// Asks the copy that is already running to show its window.
    fn ask_running() -> bool {
        let Ok(mut stream) = UnixStream::connect(socket_path()) else {
            return false;
        };
        stream.write_all(SHOW).is_ok()
    }

    /// Takes the socket for this process, or defers to the copy that has it.
    pub fn claim() -> Claim {
        if ask_running() {
            return Claim::AlreadyRunning;
        }
        let path = socket_path();
        // A socket left behind by a crash refuses connections, so it can go.
        let _ = std::fs::remove_file(&path);
        match UnixListener::bind(&path) {
            Ok(listener) => Claim::Owner(listener),
            Err(error) => {
                eprintln!("[single] {error}");
                Claim::Unavailable
            }
        }
    }

    /// Runs `on_show` whenever a later launch asks for the window.
    pub fn listen<F>(listener: UnixListener, on_show: F)
    where
        F: Fn() + Send + 'static,
    {
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stream.is_err() {
                    continue;
                }
                on_show();
            }
        });
    }

    /// Shows the window for a second launch.
    pub fn bring_forward(app: &AppHandle) {
        // Window creation belongs to the event loop thread; this runs on the
        // socket thread, so the work is handed over rather than done here.
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            // A copy started while this one is still on its splash has
            // nothing to show yet; the splash lifts in a moment anyway.
            if handle.state::<crate::splash::Splash>().is_up() {
                return;
            }
            crate::window::open(&handle);
        });
    }
}

#[cfg(unix)]
pub use platform::{bring_forward, claim, listen, Claim};

/// Other platforms have no socket to share, so every launch stands alone.
#[cfg(not(unix))]
mod portable {
    use tauri::AppHandle;

    pub enum Claim {
        Owner(()),
        AlreadyRunning,
        Unavailable,
    }

    pub fn claim() -> Claim {
        Claim::Owner(())
    }

    pub fn listen<F>(_: (), _: F)
    where
        F: Fn() + Send + 'static,
    {
    }

    pub fn bring_forward(_: &AppHandle) {}
}

#[cfg(not(unix))]
pub use portable::{bring_forward, claim, listen, Claim};
