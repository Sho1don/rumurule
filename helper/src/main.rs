//! Privileged TUN helper: pkexec starts it, it validates the config, owns the root Xray process and forwards signals; the GUI never runs as root.

use std::{
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

/// Runtime directory owned by the helper.
const RUN_DIR: &str = "/run/rumurule";
/// Copy of the validated configuration handed to Xray.
const CONFIG_FILE: &str = "/run/rumurule/xray-tun.json";
/// Session description the GUI polls while it waits for the tunnel.
const STATE_FILE: &str = "/run/rumurule/tun.state";

static STOP: AtomicBool = AtomicBool::new(false);
/// Interface name fixed by the generated TUN config; cleanup must never touch anything else.
const TUN_INTERFACE: &str = "rumurule0";
const SOCKS_PORT: u16 = 10808;
const HTTP_PORT: u16 = 10809;
const TUN_GATEWAY: &str = "198.18.0.1/15";
const TUN_MTU: u64 = 1400;
/// Target used to prove that the tunnel carries traffic.
const DEFAULT_HEALTH: &str = "1.1.1.1:80";
/// How often the health check runs while the tunnel is up.
const HEALTH_INTERVAL: Duration = Duration::from_secs(10);
/// Failed checks in a row before the helper takes the tunnel down.
const HEALTH_FAILURES: u8 = 3;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("run") => run(&args[1..]),
        Some("probe") => probe(),
        Some("install") => install(),
        Some("cleanup") => cleanup_command(&args[1..]),
        _ => Err(usage()),
    };

    if let Err(error) = result {
        eprintln!("rumurule-helper: {error}");
        std::process::exit(1);
    }
}

fn usage() -> String {
    "usage: rumurule-helper run --config FILE --xray FILE --owner PID [--stop-file FILE] [--token ID] [--max-runtime SECONDS] [--health HOST:PORT]\n       \
     rumurule-helper probe\n       \
     rumurule-helper install\n       \
     rumurule-helper cleanup [INTERFACE]"
        .into()
}

fn cleanup_command(args: &[String]) -> Result<(), String> {
    require_root()?;
    if args.len() > 1 {
        return Err(usage());
    }
    let interface = args.first().map(String::as_str).unwrap_or(TUN_INTERFACE);
    if interface != TUN_INTERFACE {
        return Err(format!("refusing to clean up unexpected interface {interface}"));
    }
    let uid = invoking_uid()?;
    cleanup(TUN_INTERFACE, &stop_file(uid));
    Ok(())
}

fn require_root() -> Result<(), String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("root privileges are required".into());
    }
    Ok(())
}

/// Checks the helper can do its job; run through `pkexec` to pre-authorize.
fn probe() -> Result<(), String> {
    require_root()?;
    let report = serde_json::json!({
        "root": true,
        "ip": exists("/usr/bin/ip") || exists("/usr/sbin/ip") || exists("/bin/ip"),
        "tun": exists("/dev/net/tun"),
        "resolvectl": Command::new("resolvectl")
            .arg("--version")
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false),
    });
    println!("{report}");
    Ok(())
}

fn exists(path: &str) -> bool {
    Path::new(path).exists()
}

/// Where a packaged install keeps the privileged pieces.
const SYSTEM_HELPER: &str = "/usr/lib/rumurule/rumurule-helper";
const SYSTEM_POLICY: &str = "/usr/share/polkit-1/actions/slop.rumurule.tunnel.policy";
const SYSTEM_RULE: &str = "/etc/polkit-1/rules.d/50-rumurule.rules";
const SYSTEM_MARKER: &str = "/usr/lib/rumurule/setup.json";

const POLICY: &str = include_str!("../../packaging/slop.rumurule.tunnel.policy");

/// Grants the user who ran setup passwordless access to this one action; the uid placeholder is replaced at install time, so other accounts still get the prompt.
const RULE: &str = r#"// Installed by RumuRule. Allows the user who set up the tunnel to start it
// without a password; the helper still validates every configuration file.
polkit.addRule(function (action, subject) {
  if (action.id != "slop.rumurule.tunnel") {
    return null;
  }
  if (!subject.local || !subject.active || subject.uid != @UID@) {
    return null;
  }
  return polkit.Result.YES;
});
"#;

/// One-time setup: install the helper, the polkit action and a per-user rule, so later connects never ask for a password.
fn install() -> Result<(), String> {
    require_root()?;
    let uid = std::env::var("PKEXEC_UID")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .or_else(|| {
            std::env::var("SUDO_UID")
                .ok()
                .and_then(|value| value.parse::<u32>().ok())
        })
        .unwrap_or_else(|| unsafe { libc::getuid() });

    let exe = std::env::current_exe()
        .map_err(|e| format!("cannot locate the helper: {e}"))?;
    if exe != Path::new(SYSTEM_HELPER) {
        if let Some(dir) = Path::new(SYSTEM_HELPER).parent() {
            fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        fs::copy(&exe, SYSTEM_HELPER).map_err(|e| format!("cannot install helper: {e}"))?;
    }
    fs::set_permissions(SYSTEM_HELPER, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("cannot set helper permissions: {e}"))?;

    if let Some(dir) = Path::new(SYSTEM_POLICY).parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    fs::write(SYSTEM_POLICY, POLICY).map_err(|e| format!("cannot write policy: {e}"))?;
    fs::set_permissions(SYSTEM_POLICY, fs::Permissions::from_mode(0o644))
        .map_err(|e| format!("cannot set policy permissions: {e}"))?;

    if let Some(dir) = Path::new(SYSTEM_RULE).parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let rule = RULE.replace("@UID@", &uid.to_string());
    fs::write(SYSTEM_RULE, rule).map_err(|e| format!("cannot write polkit rule: {e}"))?;
    fs::set_permissions(SYSTEM_RULE, fs::Permissions::from_mode(0o644))
        .map_err(|e| format!("cannot set rule permissions: {e}"))?;

    let installed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    let marker = serde_json::json!({
        "uid": uid,
        "version": env!("CARGO_PKG_VERSION"),
        "installed": installed,
    });
    fs::write(SYSTEM_MARKER, marker.to_string())
        .map_err(|e| format!("cannot write setup marker: {e}"))?;

    println!(
        "{}",
        serde_json::json!({
            "helper": SYSTEM_HELPER,
            "policy": SYSTEM_POLICY,
            "rule": SYSTEM_RULE,
            "uid": uid,
        })
    );
    Ok(())
}

struct Options {
    config: PathBuf,
    xray: PathBuf,
    owner: i32,
    /// Accepted only when it matches the fixed path derived from the caller's uid.
    stop_file: Option<PathBuf>,
    /// Identifies the GUI request, so a stale session file is never trusted.
    token: String,
    /// Hard limit for the session; a dead-man's switch for unattended runs.
    max_runtime: Option<u64>,
    /// Endpoint probed through the tunnel; an empty value disables the check.
    health: String,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut config = None;
    let mut xray = None;
    let mut owner = None;
    let mut stop_file = None;
    let mut max_runtime = None;
    let mut health = DEFAULT_HEALTH.to_string();
    let mut token = String::new();
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        let value = iter.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--config" => config = Some(PathBuf::from(value)),
            "--xray" => xray = Some(PathBuf::from(value)),
            "--owner" => {
                owner = Some(
                    value
                        .parse::<i32>()
                        .map_err(|_| "--owner must be a process id".to_string())?,
                )
            }
            "--stop-file" => stop_file = Some(PathBuf::from(value)),
            "--token" => token = value.clone(),
            "--health" => health = value.clone(),
            "--max-runtime" => {
                max_runtime = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| "--max-runtime must be seconds".to_string())?,
                )
            }
            other => return Err(format!("unknown flag {other}")),
        }
    }
    Ok(Options {
        config: config.ok_or("--config is required")?,
        xray: xray.ok_or("--xray is required")?,
        owner: owner.ok_or("--owner is required")?,
        stop_file,
        token,
        max_runtime,
        health,
    })
}

/// The user who asked for the session: pkexec's real uid, or our own uid when root runs the helper directly.
fn invoking_uid() -> Result<u32, String> {
    match std::env::var("PKEXEC_UID") {
        Ok(raw) => raw
            .parse::<u32>()
            .map_err(|_| "PKEXEC_UID is not a user id".to_string()),
        Err(_) => Ok(unsafe { libc::geteuid() }),
    }
}

fn runtime_base(uid: u32) -> PathBuf {
    let run = PathBuf::from(format!("/run/user/{uid}"));
    if run.is_dir() {
        run
    } else {
        PathBuf::from("/tmp")
    }
}

/// Fixed stop path derived from the caller's uid; the command line cannot choose a file for root to delete.
fn stop_file(uid: u32) -> PathBuf {
    runtime_base(uid)
        .join(format!("rumurule-{uid}"))
        .join("stop")
}

/// The optional flag exists for compatibility with older GUIs and helpers; it can never redirect root cleanup.
fn resolve_stop_file(requested: Option<&Path>, uid: u32) -> Result<PathBuf, String> {
    let expected = stop_file(uid);
    if let Some(path) = requested
        && path != expected.as_path()
    {
        return Err(format!("--stop-file must be {}", expected.display()));
    }
    Ok(expected)
}

fn validate_owner(pid: i32, uid: u32) -> Result<(), String> {
    if pid <= 1 {
        return Err("--owner must be a user process id".into());
    }
    let meta = fs::metadata(format!("/proc/{pid}"))
        .map_err(|_| format!("owner process {pid} is not running"))?;
    if meta.uid() != uid {
        return Err("owner process belongs to another user".into());
    }
    Ok(())
}

/// Xray runs as root, so accept only a root-owned binary on a root-owned, non-writable path.
fn validate_xray(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("xray binary path must be absolute".into());
    }
    let canonical = fs::canonicalize(path)
        .map_err(|e| format!("xray binary is missing: {}: {e}", path.display()))?;
    let metadata = fs::symlink_metadata(&canonical)
        .map_err(|e| format!("cannot stat {}: {e}", canonical.display()))?;
    if !metadata.is_file() {
        return Err("xray binary is not a regular file".into());
    }
    if metadata.uid() != 0 {
        return Err("xray binary must be owned by root".into());
    }
    if metadata.mode() & 0o022 != 0 {
        return Err("xray binary is writable by group or others".into());
    }
    if metadata.mode() & 0o111 == 0 {
        return Err("xray binary is not executable".into());
    }
    for ancestor in canonical.ancestors().skip(1) {
        let meta = fs::symlink_metadata(ancestor)
            .map_err(|e| format!("cannot stat {}: {e}", ancestor.display()))?;
        if !meta.is_dir() {
            return Err("xray binary path contains a non-directory component".into());
        }
        if meta.uid() != 0 {
            return Err("xray binary directory must be owned by root".into());
        }
        if meta.mode() & 0o022 != 0 {
            return Err("xray binary directory is writable by group or others".into());
        }
    }
    Ok(canonical)
}

fn run(args: &[String]) -> Result<(), String> {
    require_root()?;
    let options = parse(args)?;
    let uid = invoking_uid()?;
    validate_owner(options.owner, uid)?;
    let config = validate(&options.config)?;
    let interface = TUN_INTERFACE.to_string();
    let socks_port = SOCKS_PORT;
    let xray = validate_xray(&options.xray)?;
    let stop_file = resolve_stop_file(options.stop_file.as_deref(), uid)?;

    install_signal_handlers();
    fs::create_dir_all(RUN_DIR).map_err(|e| format!("cannot create {RUN_DIR}: {e}"))?;
    let _ = fs::set_permissions(RUN_DIR, fs::Permissions::from_mode(0o755));

    let body = serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(CONFIG_FILE)
        .map_err(|e| format!("cannot write {CONFIG_FILE}: {e}"))?;
    file.write_all(&body).map_err(|e| e.to_string())?;
    drop(file);

    let write_state = || -> Result<(), String> {
        let state = serde_json::json!({
            "interface": interface,
            "owner": options.owner,
            "helper": std::process::id(),
            "config": CONFIG_FILE,
            "token": options.token,
        });
        fs::write(STATE_FILE, state.to_string()).map_err(|e| e.to_string())?;
        let _ = fs::set_permissions(STATE_FILE, fs::Permissions::from_mode(0o644));
        Ok(())
    };
    let mut child = match Command::new(&xray)
        .arg("run")
        .arg("-c")
        .arg(CONFIG_FILE)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            let _ = fs::remove_file(STATE_FILE);
            let _ = fs::remove_file(CONFIG_FILE);
            return Err(format!("cannot start {}: {error}", xray.display()));
        }
    };

    eprintln!("[tun] {} started on {interface}", xray.display());

    let health = Health {
        target: parse_target(&options.health),
        socks_port,
    };
    if wait_for_link(&interface, &mut child, &stop_file).is_none() {
        eprintln!("[tun] {interface} did not appear; stopping");
        shutdown(&mut child);
        cleanup(&interface, &stop_file);
        return exit_with(1);
    }
    if !startup_check(&health, &stop_file) {
        eprintln!("[tun] the tunnel does not pass traffic; stopping");
        shutdown(&mut child);
        cleanup(&interface, &stop_file);
        return exit_with(1);
    }
    eprintln!("[tun] the tunnel passes traffic");
    if let Err(error) = write_state() {
        shutdown(&mut child);
        cleanup(&interface, &stop_file);
        return Err(error);
    }

    let code = supervise(
        &mut child,
        options.owner,
        &stop_file,
        options.max_runtime,
        &interface,
        &health,
    );
    cleanup(&interface, &stop_file);
    exit_with(code)
}

fn exit_with(code: i32) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("xray exited with status {code}"))
    }
}

/// Waits for Xray, the GUI owner or a termination signal, whichever comes first.
fn supervise(
    child: &mut Child,
    owner: i32,
    stop_file: &Path,
    max_runtime: Option<u64>,
    interface: &str,
    health: &Health,
) -> i32 {
    let started = Instant::now();
    let link = Path::new("/sys/class/net").join(interface);
    let mut seen = false;
    let mut checked = Instant::now();
    let mut failures = 0u8;
    loop {
        // Something outside can remove the link (a manual `ip link delete`, a network manager) and Xray keeps running with a dead fd.
        let up = link.exists();
        if up {
            seen = true;
        } else if seen {
            eprintln!("[tun] {interface} disappeared");
            return shutdown(child);
        }
        if let Some(limit) = max_runtime
            && started.elapsed() >= Duration::from_secs(limit)
        {
            eprintln!("[tun] stopping after the {limit}s limit");
            return shutdown(child);
        }
        if STOP.load(Ordering::Relaxed) {
            eprintln!("[tun] stopping on signal");
            return shutdown(child);
        }
        if stop_file.exists() {
            eprintln!("[tun] stopping on request");
            return shutdown(child);
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                eprintln!("[tun] xray exited: {status}");
                return status_code(status);
            }
            Ok(None) => {}
            Err(error) => {
                eprintln!("[tun] cannot poll xray: {error}");
                return shutdown(child);
            }
        }
        if !owner_alive(owner) {
            eprintln!("[tun] GUI process {owner} is gone");
            return shutdown(child);
        }
        // A live tunnel can break later: the network changes or the server goes away, so never leave the machine routing into a dead tunnel.
        if health.target.is_some() && checked.elapsed() >= HEALTH_INTERVAL {
            checked = Instant::now();
            if healthy(health, Duration::from_secs(4)) {
                failures = 0;
            } else {
                failures += 1;
                eprintln!("[tun] health check failed ({failures}/{HEALTH_FAILURES})");
                if failures >= HEALTH_FAILURES {
                    eprintln!("[tun] the tunnel stopped passing traffic; stopping");
                    return shutdown(child);
                }
            }
        }
        thread::sleep(Duration::from_millis(200));
    }
}

struct Health {
    /// `None` when the check is disabled.
    target: Option<(Ipv4Addr, u16)>,
    socks_port: u16,
}

fn parse_target(value: &str) -> Option<(Ipv4Addr, u16)> {
    let (host, port) = value.rsplit_once(':')?;
    Some((host.parse().ok()?, port.parse().ok()?))
}

/// Waits for the interface Xray creates, or for Xray itself to give up or the session to be stopped.
fn wait_for_link(interface: &str, child: &mut Child, stop_file: &Path) -> Option<()> {
    let link = Path::new("/sys/class/net").join(interface);
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if link.exists() {
            return Some(());
        }
        if STOP.load(Ordering::Relaxed) || stop_file.exists() {
            return None;
        }
        if let Ok(Some(_)) = child.try_wait() {
            return None;
        }
        thread::sleep(Duration::from_millis(150));
    }
    None
}

/// Proves the tunnel works before the session is reported as running.
fn startup_check(health: &Health, stop_file: &Path) -> bool {
    if health.target.is_none() {
        return true;
    }
    // A dead server must fail fast: the window waits at ~68% while this runs, so keep a tight budget instead of stalling on retries.
    let deadline = Instant::now() + Duration::from_secs(12);
    for attempt in 0..4 {
        if STOP.load(Ordering::Relaxed) || stop_file.exists() {
            return false;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        // At most four seconds per dial; the rest is left for a retry, because the first one through a fresh tunnel is slow.
        if healthy(health, left.min(Duration::from_secs(4))) {
            return true;
        }
        eprintln!("[tun] waiting for traffic ({}/4)", attempt + 1);
        thread::sleep(Duration::from_millis(300));
    }
    false
}

/// One HTTP request through the tunnel's own SOCKS port, waiting for a byte back: a black-holed upstream answers nothing, and the budget keeps a silent server from holding the connect screen.
fn healthy(health: &Health, budget: Duration) -> bool {
    let Some((host, port)) = health.target else {
        return true;
    };
    let deadline = Instant::now() + budget;
    let left = || deadline.saturating_duration_since(Instant::now());
    let step = left();
    if step.is_zero() {
        return false;
    }
    let Ok(mut stream) = TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], health.socks_port)),
        step,
    ) else {
        return false;
    };
    if !arm(&stream, left()) {
        return false;
    }

    if stream.write_all(&[5, 1, 0]).is_err() {
        return false;
    }
    if !arm(&stream, left()) || !greeting(&mut stream) {
        return false;
    }

    let mut request = vec![5, 1, 0, 1];
    request.extend_from_slice(&host.octets());
    request.extend_from_slice(&port.to_be_bytes());
    if stream.write_all(&request).is_err() {
        return false;
    }
    if !arm(&stream, left()) || handshake(&mut stream).is_none() {
        return false;
    }

    let get = format!("GET / HTTP/1.0\r\nHost: {host}\r\n\r\n");
    if stream.write_all(get.as_bytes()).is_err() {
        return false;
    }
    if !arm(&stream, left()) {
        return false;
    }
    let mut byte = [0u8; 1];
    stream.read_exact(&mut byte).is_ok()
}

/// Applies the time left to the next read, refusing work past the deadline.
fn arm(stream: &TcpStream, budget: Duration) -> bool {
    if budget.is_zero() {
        return false;
    }
    stream.set_read_timeout(Some(budget)).is_ok()
        && stream.set_write_timeout(Some(budget)).is_ok()
}

/// Reads the two-byte answer to the method offer.
fn greeting(stream: &mut TcpStream) -> bool {
    let mut head = [0u8; 2];
    stream.read_exact(&mut head).is_ok() && head[0] == 5 && head[1] == 0
}

/// Reads a SOCKS5 reply and checks its status, skipping the bound address.
fn handshake(stream: &mut TcpStream) -> Option<()> {
    let mut head = [0u8; 4];
    stream.read_exact(&mut head).ok()?;
    if head[0] != 5 || head[1] != 0 {
        return None;
    }
    let skip = match head[3] {
        1 => 6,
        4 => 18,
        _ => return None,
    };
    let mut rest = vec![0u8; skip];
    stream.read_exact(&mut rest).ok()?;
    Some(())
}

fn status_code(status: ExitStatus) -> i32 {
    if status.success() {
        0
    } else {
        status.code().unwrap_or(1)
    }
}

fn owner_alive(pid: i32) -> bool {
    if pid <= 1 {
        return false;
    }
    let result = unsafe { libc::kill(pid, 0) };
    if result == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Asks Xray to stop, so it removes routes and DNS on its own.
fn shutdown(child: &mut Child) -> i32 {
    let _ = unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
    for _ in 0..25 {
        match child.try_wait() {
            Ok(Some(status)) => return status_code(status),
            Ok(None) => thread::sleep(Duration::from_millis(200)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    0
}

/// Best-effort removal of anything a killed Xray could leave behind.
fn cleanup(interface: &str, stop_file: &Path) {
    let _ = fs::remove_file(stop_file);
    let _ = Command::new("ip")
        .args(["link", "del", interface])
        .status();
    let _ = Command::new("resolvectl")
        .args(["revert", interface])
        .status();
    let _ = fs::remove_file(STATE_FILE);
    let _ = fs::remove_file(CONFIG_FILE);
}

fn validate(path: &Path) -> Result<Value, String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if !metadata.file_type().is_file() {
        return Err("configuration is not a regular file".into());
    }
    if let Ok(raw) = std::env::var("PKEXEC_UID") {
        let uid = raw
            .parse::<u32>()
            .map_err(|_| "PKEXEC_UID is not a user id".to_string())?;
        if metadata.uid() != uid {
            return Err("configuration file belongs to another user".into());
        }
    }
    if metadata.mode() & 0o022 != 0 {
        return Err("configuration file is writable by other users".into());
    }

    let raw = fs::read(path).map_err(|e| e.to_string())?;
    let config: Value = serde_json::from_slice(&raw).map_err(|e| format!("invalid JSON: {e}"))?;
    validate_json(&config)
}

/// Xray runs as root, so the helper keeps only safe config sections, forces the fixed TUN/loopback inbounds and safe logging, and strips TLS file references instead of trusting a caller-owned file.
fn validate_json(config: &Value) -> Result<Value, String> {
    let Some(raw) = config.as_object() else {
        return Err("configuration must be a JSON object".into());
    };
    let Some(raw_inbounds) = raw.get("inbounds").cloned() else {
        return Err("configuration has no inbounds".into());
    };
    let Some(raw_outbounds) = raw.get("outbounds").cloned() else {
        return Err("configuration has no outbounds".into());
    };
    let Some(outbounds) = raw_outbounds.as_array() else {
        return Err("outbounds must be a list".into());
    };
    if outbounds.is_empty() {
        return Err("configuration has no outbounds".into());
    }
    if outbounds.iter().any(|outbound| {
        !outbound.is_object()
            || outbound
                .get("protocol")
                .and_then(Value::as_str)
                .is_none_or(str::is_empty)
    }) {
        return Err("every outbound needs a protocol".into());
    }

    let mut object = serde_json::Map::new();
    object.insert(
        "log".into(),
        serde_json::json!({ "loglevel": "warning", "access": "none" }),
    );
    object.insert("inbounds".into(), raw_inbounds);
    object.insert("outbounds".into(), raw_outbounds);
    if let Some(dns) = raw.get("dns") {
        if !dns.is_object() {
            return Err("dns must be an object".into());
        }
        object.insert("dns".into(), dns.clone());
    }
    if let Some(routing) = raw.get("routing") {
        if !routing.is_object() {
            return Err("routing must be an object".into());
        }
        object.insert("routing".into(), routing.clone());
    }
    for key in ["observatory", "burstObservatory"] {
        if let Some(section) = raw.get(key) {
            if !section.is_object() {
                return Err(format!("{key} must be an object"));
            }
            object.insert(key.into(), section.clone());
        }
    }

    let mut normalized = Value::Object(object);
    strip_file_keys(&mut normalized);
    let Some(object) = normalized.as_object() else {
        return Err("configuration must be a JSON object".into());
    };
    let Some(inbounds) = object.get("inbounds").and_then(Value::as_array) else {
        return Err("inbounds must be a list".into());
    };
    if inbounds.len() != 3 {
        return Err("configuration must contain exactly the tun, socks and http inbounds".into());
    }
    let mut seen_tun = false;
    let mut seen_socks = false;
    let mut seen_http = false;
    for inbound in inbounds {
        let Some(map) = inbound.as_object() else {
            return Err("inbound is not an object".into());
        };
        match map.get("protocol").and_then(Value::as_str).unwrap_or("") {
            "tun" => {
                if seen_tun {
                    return Err("duplicate tun inbound".into());
                }
                validate_tun_inbound(map)?;
                seen_tun = true;
            }
            "socks" => {
                if seen_socks {
                    return Err("duplicate socks inbound".into());
                }
                validate_local_inbound(map, "socks", SOCKS_PORT, true)?;
                seen_socks = true;
            }
            "http" => {
                if seen_http {
                    return Err("duplicate http inbound".into());
                }
                validate_local_inbound(map, "http", HTTP_PORT, false)?;
                seen_http = true;
            }
            other => return Err(format!("unsupported inbound protocol: {other}")),
        }
    }
    if !(seen_tun && seen_socks && seen_http) {
        return Err("configuration needs tun, socks and http inbounds".into());
    }
    Ok(normalized)
}

/// Drop TLS client-certificate file references so a remote or older config cannot make Xray read local files.
fn strip_file_keys(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("certificateFile");
            map.remove("keyFile");
            for (key, child) in map.iter_mut() {
                if key == "certificates"
                    && let Some(items) = child.as_array_mut()
                {
                    items.retain(|item| !contains_file_key(item));
                }
                strip_file_keys(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                strip_file_keys(item);
            }
        }
        _ => {}
    }
}

fn contains_file_key(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            map.contains_key("certificateFile")
                || map.contains_key("keyFile")
                || map.values().any(contains_file_key)
        }
        Value::Array(items) => items.iter().any(contains_file_key),
        _ => false,
    }
}

fn validate_tun_inbound(map: &serde_json::Map<String, Value>) -> Result<(), String> {
    if map
        .keys()
        .any(|key| !matches!(key.as_str(), "tag" | "protocol" | "sniffing" | "settings"))
    {
        return Err("unsupported tun inbound option".into());
    }
    if map.get("tag").and_then(Value::as_str) != Some("tun") {
        return Err("tun inbound tag must be tun".into());
    }
    if let Some(sniffing) = map.get("sniffing") {
        let Some(sniffing) = sniffing.as_object() else {
            return Err("tun sniffing must be an object".into());
        };
        if sniffing
            .keys()
            .any(|key| !matches!(key.as_str(), "enabled" | "destOverride" | "routeOnly"))
        {
            return Err("unsupported tun sniffing option".into());
        }
        if let Some(overrides) = sniffing.get("destOverride") {
            let Some(list) = overrides.as_array() else {
                return Err("sniffing destOverride must be a list".into());
            };
            for item in list {
                if !matches!(item.as_str(), Some("http" | "tls" | "quic")) {
                    return Err("unsupported sniffing destination override".into());
                }
            }
        }
    }
    let Some(settings) = map.get("settings").and_then(Value::as_object) else {
        return Err("tun inbound has no settings".into());
    };
    if settings.keys().any(|key| {
        !matches!(
            key.as_str(),
            "name"
                | "mtu"
                | "gateway"
                | "autoSystemRoutingTable"
                | "autoOutboundsInterface"
                | "autoSystemDnsToGateway"
        )
    }) {
        return Err("unsupported tun setting".into());
    }
    if settings.get("name").and_then(Value::as_str) != Some(TUN_INTERFACE) {
        return Err(format!("tun interface must be {TUN_INTERFACE}"));
    }
    if settings.get("mtu").and_then(Value::as_u64) != Some(TUN_MTU) {
        return Err(format!("tun MTU must be {TUN_MTU}"));
    }
    let gateway = serde_json::json!([TUN_GATEWAY]);
    if settings.get("gateway") != Some(&gateway) {
        return Err("unexpected tun gateway".into());
    }
    let Some(routes) = settings
        .get("autoSystemRoutingTable")
        .and_then(Value::as_array)
    else {
        return Err("tun routing table is missing".into());
    };
    if routes.iter().any(|route| route.as_str().is_none()) {
        return Err("unexpected tun routes".into());
    }
    let routes: Vec<&str> = routes.iter().filter_map(Value::as_str).collect();
    if !(routes == ["0.0.0.0/0"] || routes == ["0.0.0.0/0", "::/0"]) {
        return Err("unexpected tun routes".into());
    }
    if settings.get("autoOutboundsInterface").and_then(Value::as_str) != Some("auto") {
        return Err("tun outbounds must bind to the physical interface".into());
    }
    if settings.get("autoSystemDnsToGateway").and_then(Value::as_bool) != Some(true) {
        return Err("tun DNS must target the gateway".into());
    }
    Ok(())
}

fn validate_local_inbound(
    map: &serde_json::Map<String, Value>,
    protocol: &str,
    port: u16,
    socks: bool,
) -> Result<(), String> {
    if map
        .keys()
        .any(|key| !matches!(key.as_str(), "tag" | "listen" | "port" | "protocol" | "settings"))
    {
        return Err(format!("unsupported {protocol} inbound option"));
    }
    if map.get("tag").and_then(Value::as_str) != Some(protocol) {
        return Err(format!("{protocol} inbound tag must be {protocol}"));
    }
    if map.get("protocol").and_then(Value::as_str) != Some(protocol) {
        return Err(format!("{protocol} inbound has the wrong protocol"));
    }
    if map.get("listen").and_then(Value::as_str) != Some("127.0.0.1") {
        return Err(format!("{protocol} inbound must listen on loopback"));
    }
    if map.get("port").and_then(Value::as_u64) != Some(port as u64) {
        return Err(format!("{protocol} inbound must use port {port}"));
    }
    let Some(settings) = map.get("settings").and_then(Value::as_object) else {
        return Err(format!("{protocol} inbound has no settings"));
    };
    if socks {
        if settings
            .keys()
            .any(|key| !matches!(key.as_str(), "auth" | "udp"))
            || settings.get("auth").and_then(Value::as_str) != Some("noauth")
        {
            return Err("socks inbound must use no-auth loopback settings".into());
        }
    } else if !settings.is_empty() {
        return Err("http inbound settings must be empty".into());
    }
    Ok(())
}

extern "C" fn handle_signal(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

fn install_signal_handlers() {
    for signal in [
        libc::SIGTERM,
        libc::SIGINT,
        libc::SIGHUP,
        libc::SIGQUIT,
    ] {
        unsafe {
            libc::signal(signal, handle_signal as *const () as libc::sighandler_t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({
            "log": { "loglevel": "warning", "access": "none" },
            "dns": { "servers": ["1.1.1.1"], "queryStrategy": "UseIP" },
            "inbounds": [
                {
                    "tag": "tun",
                    "protocol": "tun",
                    "sniffing": {
                        "enabled": true,
                        "destOverride": ["http", "tls", "quic"],
                        "routeOnly": true
                    },
                    "settings": {
                        "name": "rumurule0",
                        "mtu": 1400,
                        "gateway": ["198.18.0.1/15"],
                        "autoSystemRoutingTable": ["0.0.0.0/0"],
                        "autoOutboundsInterface": "auto",
                        "autoSystemDnsToGateway": true
                    }
                },
                {
                    "tag": "socks",
                    "listen": "127.0.0.1",
                    "port": 10808,
                    "protocol": "socks",
                    "settings": { "auth": "noauth", "udp": true }
                },
                {
                    "tag": "http",
                    "listen": "127.0.0.1",
                    "port": 10809,
                    "protocol": "http",
                    "settings": {}
                }
            ],
            "outbounds": [
                { "tag": "proxy", "protocol": "vless" },
                { "tag": "direct", "protocol": "freedom" },
                { "tag": "dns", "protocol": "dns" }
            ],
            "routing": { "domainStrategy": "IPIfNonMatch", "rules": [] }
        })
    }

    #[test]
    fn accepts_the_generated_tun_shape() {
        assert!(validate_json(&sample()).is_ok());
    }

    #[test]
    fn rejects_any_other_interface() {
        let mut config = sample();
        config["inbounds"][0]["settings"]["name"] = json!("eth0");
        assert!(validate_json(&config).is_err());
    }

    #[test]
    fn rejects_extra_inbounds() {
        let mut extra_inbound = sample();
        extra_inbound["inbounds"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "tag": "extra",
                "listen": "0.0.0.0",
                "port": 80,
                "protocol": "http",
                "settings": {}
            }));
        assert!(validate_json(&extra_inbound).is_err());
    }

    #[test]
    fn drops_unknown_sections_and_forces_safe_logging() {
        // Older GUI builds could forward top-level sections from a JSON subscription config.
        let mut config = sample();
        config["api"] = json!({ "tag": "api", "services": ["HandlerService"] });
        config["policy"] = json!({ "levels": {} });
        config["stats"] = json!({});
        config["remarks"] = json!("EU Auto");
        config["log"]["access"] = json!("/etc/shadow");
        let normalized = validate_json(&config).expect("old config is normalized");
        assert!(normalized.get("api").is_none());
        assert!(normalized.get("policy").is_none());
        assert!(normalized.get("stats").is_none());
        assert!(normalized.get("remarks").is_none());
        assert_eq!(normalized["log"]["access"], json!("none"));
        assert_eq!(normalized["log"]["loglevel"], json!("warning"));
    }

    #[test]
    fn strips_certificate_file_references() {
        let mut config = sample();
        config["outbounds"][0]["streamSettings"] = json!({
            "tlsSettings": {
                "certificates": [
                    { "usage": "verify", "certificateFile": "/etc/shadow", "keyFile": "/etc/shadow" }
                ]
            }
        });
        let normalized = validate_json(&config).expect("certificate file entry is removed");
        let text = normalized.to_string();
        assert!(!text.contains("certificateFile"));
        assert!(!text.contains("keyFile"));
        assert!(!text.contains("/etc/shadow"));
        assert_eq!(normalized["outbounds"][0]["tag"], json!("proxy"));
        assert_eq!(normalized["outbounds"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn rejects_writable_or_foreign_interfaces_in_config() {
        let mut gateway = sample();
        gateway["inbounds"][0]["settings"]["gateway"] = json!(["10.0.0.1/24"]);
        assert!(validate_json(&gateway).is_err());

        let mut listen = sample();
        listen["inbounds"][1]["listen"] = json!("0.0.0.0");
        assert!(validate_json(&listen).is_err());
    }

    #[test]
    fn stop_file_option_only_accepts_the_derived_path() {
        let args: Vec<String> = [
            "--config",
            "/tmp/c.json",
            "--xray",
            "/usr/lib/rumurule/xray",
            "--owner",
            "123",
            "--stop-file",
            "/tmp/stop",
        ]
        .iter()
        .map(|value| value.to_string())
        .collect();
        let parsed = parse(&args).expect("legacy flag parses");
        assert_eq!(parsed.stop_file.as_deref(), Some(Path::new("/tmp/stop")));

        let expected = stop_file(4242);
        assert_eq!(resolve_stop_file(None, 4242).unwrap(), expected);
        assert_eq!(resolve_stop_file(Some(&expected), 4242).unwrap(), expected);
        assert!(resolve_stop_file(Some(Path::new("/etc/shadow")), 4242).is_err());
    }

    #[test]
    fn stop_file_stays_in_the_users_runtime_directory() {
        let path = stop_file(4242);
        assert!(path.ends_with("rumurule-4242/stop"));
        assert!(path.starts_with("/run/user/4242") || path.starts_with("/tmp"));
    }

    #[test]
    fn owner_must_be_a_user_process() {
        let uid = unsafe { libc::geteuid() };
        assert!(validate_owner(1, uid).is_err());
        assert!(validate_owner(std::process::id() as i32, uid).is_ok());
    }
}
