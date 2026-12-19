//! Freecode Chat – gépindító (Windows launcher).
//!
//! A `tools\freecode-lan.ps1` helyett: elérhetővé teszi a telefont a gépen futó
//! Freecode számára, kiírja a párosítási címet és a telefonos párosításhoz
//! szükséges egyszer használatos kódot, illetve leállítja a kapcsolatot.
//!
//! Ha a gépen fut a Freecode asztali app (annak saját OpenCode motorja), akkor
//! a launcher egy továbbítót indít a 4096-os porton, ami a motorhoz
//! (127.0.0.1:49580) kapcsol. Így a telefon és a gépi app UGYANAZT a szervert
//! használja: a telefonon létrehozott vagy törölt beszélgetés azonnal
//! megjelenik, illetve eltűnik a gépi appban is. Ha nincs asztali app, a
//! launcher külön opencode szervert indít (a beszélgetések adatbázisa közös).
//!
//! Kapcsolók:
//!   --port N          A telefon felé nyitott port (alapértelmezés: 4096)
//!   --directory DIR   A szerver munkamappája (alapértelmezés: %USERPROFILE%)
//!   --only-code       Csak új párosító kódot kér a már futó szervertől
//!   --stop            Leállítja a szervert / a továbbítót
//!   --add-firewall    Tűzfalszabály a helyi hálózathoz (egyszeri UAC-kérés)
//!   --relay           (belső) továbbító mód: --upstream N portra továbbít

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const DEFAULT_PORT: u16 = 4096;
const FIREWALL_NAME: &str = "Freecode LAN (opencode)";
const RELAY_FIREWALL_NAME: &str = "Freecode LAN (Freecode Chat)";

struct Args {
    port: u16,
    directory: String,
    only_code: bool,
    stop: bool,
    add_firewall: bool,
    relay: bool,
    upstream: u16,
}

fn usage() -> ! {
    println!("Freecode Chat – gépindító");
    println!();
    println!("  freecode-launcher [--port N] [--directory DIR] [--only-code] [--stop] [--add-firewall]");
    std::process::exit(0);
}

fn parse_args() -> Args {
    let home = env::var("USERPROFILE")
        .or_else(|_| env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    let mut a = Args {
        port: DEFAULT_PORT,
        directory: home,
        only_code: false,
        stop: false,
        add_firewall: false,
        relay: false,
        upstream: 0,
    };
    let mut it = env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.to_lowercase().as_str() {
            "--port" | "-port" | "-p" => {
                let v = it.next().unwrap_or_default();
                match v.trim().parse::<u16>() {
                    Ok(p) if p > 0 => a.port = p,
                    _ => {
                        eprintln!("HIBA: érvénytelen port: {v}");
                        std::process::exit(2);
                    }
                }
            }
            "--directory" | "-directory" | "-d" => {
                if let Some(v) = it.next() {
                    a.directory = v;
                }
            }
            "--only-code" | "-onlycode" | "-only-code" => a.only_code = true,
            "--stop" | "-stop" => a.stop = true,
            "--add-firewall" | "-addfirewall" | "-add-firewall" => a.add_firewall = true,
            "--relay" => a.relay = true,
            "--upstream" => {
                if let Some(v) = it.next() {
                    a.upstream = v.trim().parse::<u16>().unwrap_or(0);
                }
            }
            "--help" | "-h" | "-?" => usage(),
            _ => {}
        }
    }
    if a.directory.trim().is_empty() {
        a.directory = env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
    }
    a
}

// ------------------------------------------------------------------ állapot

fn state_dir() -> PathBuf {
    match env::var("LOCALAPPDATA") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v).join("FreecodeLan"),
        _ => env::temp_dir().join("FreecodeLan"),
    }
}

fn password_file() -> PathBuf {
    state_dir().join("password.txt")
}

fn pid_file() -> PathBuf {
    state_dir().join("server.pid")
}

fn base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn basic_auth(password: &str) -> String {
    format!("Basic {}", base64(format!("opencode:{password}").as_bytes()))
}

#[cfg(windows)]
fn random_bytes(buf: &mut [u8]) -> bool {
    #[link(name = "advapi32")]
    extern "system" {
        fn SystemFunction036(pb_buffer: *mut u8, cb_buffer: u32) -> u8;
    }
    if buf.is_empty() {
        return true;
    }
    unsafe { SystemFunction036(buf.as_mut_ptr(), buf.len() as u32) != 0 }
}

#[cfg(not(windows))]
fn random_bytes(buf: &mut [u8]) -> bool {
    // Egyszerű tartalék (a launcher Windowsra készült).
    use std::time::{SystemTime, UNIX_EPOCH};
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        ^ (std::process::id() as u64).rotate_left(17);
    for b in buf.iter_mut() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        *b = (seed & 0xFF) as u8;
    }
    true
}

fn get_password() -> String {
    let pf = password_file();
    if let Ok(s) = fs::read_to_string(&pf) {
        let t = s.trim().to_string();
        if !t.is_empty() {
            return t;
        }
    }
    let mut bytes = [0u8; 24];
    let _ = random_bytes(&mut bytes);
    let pw: String = base64(&bytes)
        .chars()
        .filter(|c| *c != '+' && *c != '/' && *c != '=')
        .collect();
    if let Some(dir) = pf.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(&pf, pw.as_bytes());
    pw
}

// ----------------------------------------------------------------- hálózat

fn http_local(
    port: u16,
    method: &str,
    path: &str,
    auth: Option<&str>,
    body: Option<&str>,
) -> Option<(u16, String)> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(8)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(8)));
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nAccept: application/json\r\n"
    );
    if let Some(a) = auth {
        req.push_str(&format!("Authorization: {a}\r\n"));
    }
    if let Some(b) = body {
        req.push_str("Content-Type: application/json\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", b.len()));
    }
    req.push_str("\r\n");
    if let Some(b) = body {
        req.push_str(b);
    }
    stream.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    let (head, rest) = text.split_once("\r\n\r\n")?;
    let status = head
        .lines()
        .next()?
        .split_whitespace()
        .nth(1)?
        .parse::<u16>()
        .ok()?;
    let body = if head.to_lowercase().contains("transfer-encoding: chunked") {
        dechunk(rest)
    } else {
        rest.to_string()
    };
    Some((status, body))
}

fn dechunk(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    loop {
        let Some((size_line, after)) = rest.split_once("\r\n") else {
            break;
        };
        let size = usize::from_str_radix(
            size_line.split(';').next().unwrap_or("").trim(),
            16,
        )
        .unwrap_or(0);
        if size == 0 {
            break;
        }
        let bytes = after.as_bytes();
        if bytes.len() < size {
            out.push_str(after);
            break;
        }
        out.push_str(&after[..size]);
        rest = after[size..].strip_prefix("\r\n").unwrap_or(&after[size..]);
    }
    out
}

fn test_server(port: u16) -> bool {
    match http_local(port, "GET", "/api/info", None, None) {
        Some((code, _)) => code == 200 || code == 401,
        None => false,
    }
}

/// A gép LAN/Tailscale címe: a Tailscale cím az első, utána a normál útvonal.
fn lan_address() -> String {
    if let Some(ip) = tailscale_ip() {
        return ip;
    }
    if let Some(ip) = route_ip("100.100.100.100:80") {
        if ip.starts_with("100.") {
            return ip;
        }
    }
    if let Some(ip) = route_ip("8.8.8.8:80") {
        return ip;
    }
    "127.0.0.1".to_string()
}

fn tailscale_ip() -> Option<String> {
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Ok(pf) = env::var("ProgramFiles") {
        paths.push(PathBuf::from(pf).join("Tailscale").join("tailscale.exe"));
    }
    if let Ok(pf) = env::var("ProgramFiles(x86)") {
        paths.push(PathBuf::from(pf).join("Tailscale").join("tailscale.exe"));
    }
    paths.push(PathBuf::from(r"C:\Program Files\Tailscale\tailscale.exe"));
    for exe in paths {
        if !exe.exists() {
            continue;
        }
        let Ok(out) = Command::new(&exe).args(["ip", "-4"]).output() else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        if let Some(first) = text
            .lines()
            .map(|l| l.trim())
            .find(|l| !l.is_empty() && !l.starts_with('!'))
        {
            return Some(first.to_string());
        }
    }
    None
}

fn route_ip(target: &str) -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    let addr = target.to_socket_addrs().ok()?.next()?;
    sock.connect(addr).ok()?;
    match sock.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() && !ip.is_loopback() => Some(ip.to_string()),
        _ => None,
    }
}

// ------------------------------------------------------------------ szerver

fn find_opencode_exe() -> Result<PathBuf, String> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(out) = Command::new("where.exe").arg("opencode").output() {
        if out.status.success() {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let p = PathBuf::from(line.trim());
                if p.extension()
                    .map(|e| e.eq_ignore_ascii_case("exe"))
                    .unwrap_or(false)
                    && p.exists()
                {
                    return Ok(p);
                }
                if let Some(parent) = p.parent() {
                    if !dirs.iter().any(|d| d == parent) {
                        dirs.push(parent.to_path_buf());
                    }
                }
            }
        }
    }
    if let Ok(appdata) = env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("npm");
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    for dir in dirs {
        let exe = dir
            .join("node_modules")
            .join("@opencode")
            .join("cli")
            .join("bin")
            .join("opencode.exe");
        if exe.exists() {
            return Ok(exe);
        }
    }
    Err("Az 'opencode' parancs nem található. Telepítsd a Freecode-ot, vagy futtasd a programot a gépen, ahol elérhető.".to_string())
}

fn start_server(port: u16, directory: &str, password: &str) -> Result<u32, String> {
    let exe = find_opencode_exe()?;
    let mut cmd = Command::new(&exe);
    cmd.args(["serve", "--hostname", "0.0.0.0", "--port", &port.to_string()]);
    if !directory.trim().is_empty() && Path::new(directory).is_dir() {
        cmd.current_dir(directory);
    }
    cmd.env("OPENCODE_SERVER_PASSWORD", password);
    // Ugyanaz az adatbázis, amit a gépen futó Freecode használ: a beszélgetések
    // közösek, a telefonon indított chat a gépen is megjelenik.
    let home = env::var("USERPROFILE")
        .or_else(|_| env::var("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let data = home.join(".freecode").join("native").join("data");
    if data.exists() {
        let desktop = home.join(".freecode").join("native").join("desktop");
        cmd.env("XDG_DATA_HOME", &data);
        cmd.env("XDG_CONFIG_HOME", desktop.join("config"));
        cmd.env("XDG_STATE_HOME", desktop.join("state"));
        cmd.env("XDG_CACHE_HOME", desktop.join("cache"));
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let child = cmd
        .spawn()
        .map_err(|e| format!("A szerver nem indítható el: {e}"))?;
    let pid = child.id();
    let pf = pid_file();
    if let Some(dir) = pf.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(&pf, pid.to_string());
    Ok(pid)
}

fn stop_server(port: u16) {
    let pf = pid_file();
    if let Ok(s) = fs::read_to_string(&pf) {
        if let Ok(pid) = s.trim().parse::<u32>() {
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/F", "/T"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = fs::remove_file(&pf);
    }
    // A pid-fájltól függetlenül minden, ehhez a porthoz tartozó szerver és
    // továbbító leáll (az asztali app saját motorjához nem nyúlunk).
    let script = format!(
        "Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | Where-Object {{ ($_.Name -eq 'opencode.exe' -and $_.CommandLine -like '*serve*--port {port}*') -or ($_.Name -eq 'freecode-launcher.exe' -and $_.CommandLine -like '*--relay*--port {port}*') }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }}"
    );
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && test_server(port) {
        sleep(Duration::from_millis(150));
    }
}

fn firewall_rule_exists(name: &str, exe: &Path) -> bool {
    let exe_s = exe.to_string_lossy().replace('\'', "''");
    let name_s = name.replace('\'', "''");
    let check = format!(
        "$r = Get-NetFirewallRule -DisplayName '{name_s}' -ErrorAction SilentlyContinue; foreach ($x in $r) {{ if ($x.Direction -eq 'Inbound' -and $x.Action -eq 'Allow') {{ $p = ($x | Get-NetFirewallApplicationFilter -ErrorAction SilentlyContinue).Program; if ($p -ieq '{exe_s}') {{ exit 0 }} }} }}; exit 1"
    );
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &check])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Tűzfalszabály biztosítása a megadott programnak. Ha már van, nem kér
/// semmit; ha nincs, egyszeri UAC-kéréssel hozzáadja.
fn ensure_firewall(port: u16, name: &str, exe: &Path) -> bool {
    if firewall_rule_exists(name, exe) {
        return true;
    }
    println!("Tűzfalszabály hozzáadása a helyi hálózathoz (egyszeri UAC-kérés)...");
    let exe_s = exe.to_string_lossy().replace('\'', "''");
    let name_s = name.replace('\'', "''");
    let inner = format!(
        "New-NetFirewallRule -DisplayName '{name_s}' -Direction Inbound -Action Allow -Program '{exe_s}' -Profile Private,Domain -Protocol TCP -LocalPort {port} | Out-Null"
    );
    let script = format!(
        "Start-Process powershell -Verb RunAs -Wait -ArgumentList @('-NoProfile','-Command', \"{}\")",
        inner.replace('"', "`\"")
    );
    let ok = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        println!("  Nem sikerült: engedélyezd kézzel a(z) {port} portot a tűzfalon.");
    }
    ok
}

// ------------------------------------------------------- asztali motor + relay

fn desktop_state_dir() -> Option<PathBuf> {
    let home = env::var("USERPROFILE")
        .or_else(|_| env::var("HOME"))
        .ok()?;
    Some(
        PathBuf::from(home)
            .join(".freecode")
            .join("native")
            .join("desktop")
            .join("state")
            .join("opencode"),
    )
}

fn port_from_url(url: &str) -> Option<u16> {
    let rest = url.trim();
    let rest = rest
        .strip_prefix("http://")
        .or_else(|| rest.strip_prefix("https://"))
        .unwrap_or(rest);
    let hostport = rest.split('/').next().unwrap_or(rest);
    let (_, port) = hostport.rsplit_once(':')?;
    port.trim().parse::<u16>().ok()
}

/// A gépen futó Freecode asztali app saját OpenCode motorja, ha elérhető:
/// (port, motor jelszava). A `service.json`-t az asztali app írja.
fn desktop_engine() -> Option<(u16, String)> {
    let dir = desktop_state_dir()?;
    let text = fs::read_to_string(dir.join("service.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let port = port_from_url(v.get("url")?.as_str()?)?;
    let pw = v.get("password")?.as_str()?.trim().to_string();
    if pw.is_empty() {
        return None;
    }
    match http_local(port, "GET", "/api/info", Some(&basic_auth(&pw)), None) {
        Some((200, _)) => Some((port, pw)),
        _ => None,
    }
}

fn relay_connection(client: TcpStream, upstream_port: u16) {
    // Ha a gépi app újraindult és a motorja más portot kapott, a továbbító
    // kövesse az aktuális portot; ha nem olvasható, marad a korábbi.
    let target_port = desktop_engine().map(|(p, _)| p).unwrap_or(upstream_port);
    let Ok(upstream) = TcpStream::connect(("127.0.0.1", target_port)) else {
        return;
    };
    let _ = client.set_nodelay(true);
    let _ = upstream.set_nodelay(true);
    let (Ok(mut c_read), Ok(mut u_write)) = (client.try_clone(), upstream.try_clone()) else {
        return;
    };
    let up = std::thread::spawn(move || {
        let _ = std::io::copy(&mut c_read, &mut u_write);
        let _ = u_write.shutdown(Shutdown::Write);
    });
    let (mut u_read, mut c_write) = (upstream, client);
    let _ = std::io::copy(&mut u_read, &mut c_write);
    let _ = c_write.shutdown(Shutdown::Write);
    let _ = up.join();
}

fn run_relay(listen_port: u16, upstream_port: u16) -> Result<(), String> {
    if listen_port == 0 || upstream_port == 0 {
        return Err("Hiányzó port a továbbítóhoz.".to_string());
    }
    let listener = TcpListener::bind(("0.0.0.0", listen_port)).map_err(|e| {
        format!("A továbbító nem tud elindulni a(z) {listen_port} porton: {e}")
    })?;
    // A telefon és a gépi app közös szerverlistájának szinkronja.
    std::thread::spawn(sync_loop);
    for incoming in listener.incoming() {
        let Ok(client) = incoming else {
            continue;
        };
        std::thread::spawn(move || relay_connection(client, upstream_port));
    }
    Ok(())
}

// ------------------------------------------------- szinkron a gépi Freecode apppal

/// A gépi Freecode app az oldalsávját a saját helyi index-fájljából
/// (`~/.freecode/native/desktop/recent-projects/...`) rajzolja ki, nem a
/// szerver listájából. Ez a szál a motor listájához igazítja azt: a telefonon
/// létrehozott/átnevezett beszélgetés bekerül, a töröltek (fantomok)
/// eltűnnek, és új mappához új projekt is létrejön.
const SYNC_TICK: Duration = Duration::from_millis(1200);

fn desktop_root_dir() -> Option<PathBuf> {
    let home = env::var("USERPROFILE")
        .or_else(|_| env::var("HOME"))
        .ok()?;
    Some(PathBuf::from(home).join(".freecode").join("native").join("desktop"))
}

fn norm_dir(dir: &str) -> String {
    let mut d = dir.trim().replace('/', "\\");
    while d.len() > 3 && d.ends_with('\\') {
        d.pop();
    }
    d.to_lowercase()
}

fn uuid_v4() -> String {
    let mut b = [0u8; 16];
    let _ = random_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

fn write_json_atomic(path: &Path, text: &str) {
    let dir = match path.parent() {
        Some(d) => d,
        None => return,
    };
    let name = match path.file_name() {
        Some(n) => n.to_string_lossy().to_string(),
        None => return,
    };
    let tmp = dir.join(format!("{name}.sync.tmp"));
    if fs::write(&tmp, text.as_bytes()).is_err() {
        return;
    }
    for delay in [0u64, 50, 150, 400] {
        if delay > 0 {
            sleep(Duration::from_millis(delay));
        }
        if fs::rename(&tmp, path).is_ok() {
            return;
        }
    }
    let _ = fs::remove_file(&tmp);
}

#[derive(Clone)]
struct SyncSession {
    id: String,
    title: String,
    dir: String,
    dir_norm: String,
    updated: u64,
}

fn fetch_sync_sessions(port: u16, auth: &str) -> Option<Vec<SyncSession>> {
    let (code, body) = http_local(
        port,
        "GET",
        "/api/session?limit=100&order=desc&archived=false&parentID=null",
        Some(auth),
        None,
    )?;
    if code != 200 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let data = v.get("data")?.as_array()?;
    let mut out = Vec::new();
    for item in data {
        let Some(id) = item.get("id").and_then(|x| x.as_str()) else {
            continue;
        };
        if !id.starts_with("ses_") {
            continue;
        }
        let dir = item
            .get("location")
            .and_then(|l| l.get("directory"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        if dir.trim().is_empty() {
            continue;
        }
        let title = item
            .get("title")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let updated = item
            .get("time")
            .and_then(|t| t.get("updated"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        out.push(SyncSession {
            id: id.to_string(),
            title,
            dir_norm: norm_dir(&dir),
            dir,
            updated,
        });
    }
    Some(out)
}

fn session_exists(port: u16, auth: &str, id: &str) -> Option<bool> {
    let path = format!("/api/session/{}", percent_encode(id));
    let (code, _) = http_local(port, "GET", &path, Some(auth), None)?;
    Some(code != 404)
}

fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn group_dir(group: &serde_json::Value) -> String {
    group
        .get("project")
        .and_then(|p| p.get("location"))
        .and_then(|l| l.get("directory"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

fn chat_last_activity(chat: &serde_json::Value) -> u64 {
    chat.get("lastActivityAt")
        .and_then(|x| x.as_u64())
        .unwrap_or(0)
}

fn rewrite_group_chats(group: &mut serde_json::Value, sessions: &[SyncSession]) -> bool {
    let dir = norm_dir(&group_dir(group));
    if dir.is_empty() {
        return false;
    }
    let mut changed = false;
    let chats = match group.get_mut("chats").and_then(|c| c.as_array_mut()) {
        Some(c) => c,
        None => return false,
    };
    // Meglévő bejegyzések frissítése + új beszélgetések hozzáadása.
    for s in sessions.iter().filter(|s| s.dir_norm == dir) {
        match chats
            .iter_mut()
            .find(|c| c.get("id").and_then(|x| x.as_str()) == Some(s.id.as_str()))
        {
            Some(chat) => {
                if !s.title.trim().is_empty() {
                    let same = chat.get("title").and_then(|x| x.as_str()) == Some(s.title.as_str());
                    if !same {
                        chat["title"] = serde_json::Value::String(s.title.clone());
                        changed = true;
                    }
                }
                if s.updated > chat_last_activity(chat) {
                    chat["lastActivityAt"] = serde_json::Value::from(s.updated);
                    changed = true;
                }
            }
            None => {
                let mut chat = serde_json::Map::new();
                chat.insert(
                    "id".to_string(),
                    serde_json::Value::String(s.id.clone()),
                );
                if !s.title.trim().is_empty() {
                    chat.insert(
                        "title".to_string(),
                        serde_json::Value::String(s.title.clone()),
                    );
                }
                chat.insert("archived".to_string(), serde_json::Value::Bool(false));
                if s.updated > 0 {
                    chat.insert(
                        "lastActivityAt".to_string(),
                        serde_json::Value::from(s.updated),
                    );
                }
                chats.push(serde_json::Value::Object(chat));
                changed = true;
            }
        }
    }
    changed
}

/// Fantom-takarítás: a motorban már nem létező (törölt) beszélgetés
/// bejegyzését kiveszi az indexből.
fn prune_group_chats(
    port: u16,
    auth: &str,
    sessions: &[SyncSession],
    group: &mut serde_json::Value,
) -> bool {
    let known: std::collections::HashSet<&str> =
        sessions.iter().map(|s| s.id.as_str()).collect();
    let mut remove_idx: Vec<usize> = Vec::new();
    let chats = match group.get("chats").and_then(|c| c.as_array()) {
        Some(c) => c,
        None => return false,
    };
    for (i, chat) in chats.iter().enumerate() {
        let Some(id) = chat.get("id").and_then(|x| x.as_str()) else {
            continue;
        };
        if !id.starts_with("ses_") || known.contains(id) {
            continue;
        }
        if session_exists(port, auth, id) == Some(false) {
            remove_idx.push(i);
        }
    }
    if remove_idx.is_empty() {
        return false;
    }
    if let Some(chats) = group.get_mut("chats").and_then(|c| c.as_array_mut()) {
        for i in remove_idx.into_iter().rev() {
            chats.remove(i);
        }
    }
    true
}

fn sort_group_chats(group: &mut serde_json::Value) -> bool {
    let chats = match group.get_mut("chats").and_then(|c| c.as_array_mut()) {
        Some(c) => c,
        None => return false,
    };
    let before: Vec<Option<u64>> = chats.iter().map(chat_last_activity).map(Some).collect();
    chats.sort_by(|a, b| chat_last_activity(b).cmp(&chat_last_activity(a)));
    let after: Vec<Option<u64>> = chats.iter().map(chat_last_activity).map(Some).collect();
    before != after
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map(|e| e.eq_ignore_ascii_case("json")).unwrap_or(false) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn make_project_entry(directory: &str, now: u64) -> serde_json::Value {
    let win_dir = directory.replace('/', "\\");
    let title = Path::new(&win_dir)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| win_dir.clone());
    let mut p = serde_json::Map::new();
    p.insert(
        "id".to_string(),
        serde_json::Value::String(format!("local_{}", uuid_v4())),
    );
    p.insert("title".to_string(), serde_json::Value::String(title));
    p.insert(
        "location".to_string(),
        serde_json::json!({ "directory": win_dir }),
    );
    p.insert("projectOnly".to_string(), serde_json::Value::Bool(true));
    p.insert("archived".to_string(), serde_json::Value::Bool(false));
    p.insert("openedAt".to_string(), serde_json::Value::from(now));
    p.insert("createdAt".to_string(), serde_json::Value::from(now));
    serde_json::Value::Object(p)
}

fn sync_once(port: u16, password: &str) {
    let Some(root) = desktop_root_dir() else {
        return;
    };
    let projects_dir = root.join("recent-projects");
    let chats_dir = projects_dir.join("chats");
    if !chats_dir.is_dir() {
        return;
    }
    let auth = basic_auth(password);
    let Some(sessions) = fetch_sync_sessions(port, &auth) else {
        return;
    };
    let files = json_files(&chats_dir);
    if files.is_empty() {
        return;
    }
    let mut known_dirs: std::collections::HashSet<String> = std::collections::HashSet::new();
    for path in &files {
        let Ok(raw) = fs::read_to_string(path) else {
            continue;
        };
        let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let before = value.clone();
        let Some(groups) = value.as_array_mut() else {
            continue;
        };
        for group in groups.iter_mut() {
            let dir = norm_dir(&group_dir(group));
            if !dir.is_empty() {
                known_dirs.insert(dir);
            }
            let scratch = group
                .get("project")
                .and_then(|p| p.get("scratch"))
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            if scratch {
                continue;
            }
            let _ = rewrite_group_chats(group, &sessions);
            let _ = prune_group_chats(port, &auth, &sessions, group);
            let _ = sort_group_chats(group);
        }
        if value != before {
            if let Ok(text) = serde_json::to_string(&value) {
                write_json_atomic(path, &text);
            }
        }
    }
    // Ismeretlen mappába eső új beszélgetések: új projekt + csoport.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut new_dirs: Vec<&SyncSession> = Vec::new();
    for s in &sessions {
        if known_dirs.contains(&s.dir_norm) {
            continue;
        }
        if !new_dirs.iter().any(|x| x.dir_norm == s.dir_norm) {
            new_dirs.push(s);
        }
    }
    if new_dirs.is_empty() {
        return;
    }
    let projects_file = match json_files(&projects_dir).into_iter().next() {
        Some(p) => p,
        None => return,
    };
    let Ok(raw) = fs::read_to_string(&projects_file) else {
        return;
    };
    let Ok(mut projects) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return;
    };
    let Some(project_list) = projects.as_array_mut() else {
        return;
    };
    let mut new_groups: Vec<serde_json::Value> = Vec::new();
    for s in new_dirs {
        let entry = make_project_entry(&s.dir, now);
        let mut group = serde_json::Map::new();
        group.insert("project".to_string(), entry.clone());
        group.insert("rootArchived".to_string(), serde_json::Value::Bool(false));
        let mut chats: Vec<serde_json::Value> = Vec::new();
        for other in sessions.iter().filter(|x| x.dir_norm == s.dir_norm) {
            let mut chat = serde_json::Map::new();
            chat.insert("id".to_string(), serde_json::Value::String(other.id.clone()));
            if !other.title.trim().is_empty() {
                chat.insert(
                    "title".to_string(),
                    serde_json::Value::String(other.title.clone()),
                );
            }
            chat.insert("archived".to_string(), serde_json::Value::Bool(false));
            if other.updated > 0 {
                chat.insert(
                    "lastActivityAt".to_string(),
                    serde_json::Value::from(other.updated),
                );
            }
            chats.push(serde_json::Value::Object(chat));
        }
        group.insert("chats".to_string(), serde_json::Value::Array(chats));
        new_groups.push(serde_json::Value::Object(group));
        project_list.insert(0, entry);
    }
    if project_list.len() > 100 {
        project_list.truncate(100);
    }
    if let Ok(text) = serde_json::to_string(&projects) {
        write_json_atomic(&projects_file, &text);
    }
    // A csoportokat az első chats-fájlba tesszük.
    if let Some(path) = files.first() {
        let Ok(raw) = fs::read_to_string(path) else {
            return;
        };
        let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return;
        };
        if let Some(groups) = value.as_array_mut() {
            for g in new_groups {
                groups.insert(0, g);
            }
        }
        if let Ok(text) = serde_json::to_string(&value) {
            write_json_atomic(path, &text);
        }
    }
}

fn sync_loop() {
    loop {
        if let Some((port, pw)) = desktop_engine() {
            sync_once(port, &pw);
        }
        sleep(SYNC_TICK);
    }
}

fn start_relay(listen_port: u16, upstream_port: u16) -> Result<u32, String> {
    let exe = env::current_exe().map_err(|e| format!("A launcher útvonala nem állapítható meg: {e}"))?;
    let mut cmd = Command::new(&exe);
    cmd.args([
        "--relay",
        "--port",
        &listen_port.to_string(),
        "--upstream",
        &upstream_port.to_string(),
    ]);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let child = cmd
        .spawn()
        .map_err(|e| format!("A továbbító nem indítható el: {e}"))?;
    let pid = child.id();
    let pf = pid_file();
    if let Some(dir) = pf.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(&pf, pid.to_string());
    Ok(pid)
}

/// A pid-fájlból ismert továbbító (launcher) folyamat fut-e.
fn relay_alive() -> bool {
    let Ok(s) = fs::read_to_string(pid_file()) else {
        return false;
    };
    let Ok(pid) = s.trim().parse::<u32>() else {
        return false;
    };
    match Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output()
    {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .to_lowercase()
            .contains("freecode-launcher"),
        Err(_) => false,
    }
}

fn print_pair(ip: &str, port: u16, code: &str, expires_in: i64) {
    let minutes = ((expires_in as f64) / 60.0).round().max(1.0) as i64;
    println!();
    println!("  Freecode Chat  ·  párosítás a telefonnal");
    println!("  -----------------------------------------");
    println!();
    println!("  Szerver címe:  {ip}:{port}");
    println!("  Párosító kód:  {code}");
    println!();
    println!("  A kód {minutes} percig érvényes, és csak egyszer használható.");
    println!("  A telefonon a Tailscale legyen bekapcsolva (ugyanaz a fiók).");
    println!("  Ha nem megy, engedélyezd a(z) {port} portot a Windows tűzfalon.");
    println!("  Leállítás:  Leallitas.bat");
    println!();
}

fn request_pair(port: u16, password: &str) -> Option<(String, i64)> {
    let auth = basic_auth(password);
    let (code, body) = http_local(port, "POST", "/api/pair", Some(&auth), None)?;
    if !(200..300).contains(&code) {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let pair_code = v.get("code")?.as_str()?.to_string();
    let expires = v.get("expires_in").and_then(|x| x.as_i64()).unwrap_or(300);
    Some((pair_code, expires))
}

// -------------------------------------------------------------------- main

fn run(args: Args) -> Result<(), String> {
    if args.relay {
        return run_relay(args.port, args.upstream);
    }

    let port = args.port;
    let ip = lan_address();

    if args.stop {
        stop_server(port);
        println!("Szerver leállítva.");
        return Ok(());
    }

    let relay_exe = env::current_exe()
        .map_err(|e| format!("A launcher útvonala nem állapítható meg: {e}"))?;

    // 1) Ha fut a gépi Freecode asztali app motorja, a telefon hozzá kapcsolódik
    //    egy továbbítón át, így mindkettő ugyanazt a szervert használja.
    if let Some((up_port, up_pw)) = desktop_engine() {
        if !args.only_code {
            if !relay_alive() {
                if test_server(port) {
                    // Régi, külön opencode szerver fut a porton: leállítjuk.
                    stop_server(port);
                }
                println!("Freecode asztali motorra kapcsolódás (továbbító a(z) {port} porton)...");
                let pid = start_relay(port, up_port)?;
                let mut ok = false;
                for _ in 0..40 {
                    sleep(Duration::from_millis(150));
                    if relay_alive() && test_server(port) {
                        ok = true;
                        break;
                    }
                }
                if !ok {
                    return Err(format!(
                        "A továbbító nem indult el a(z) {port} porton. Lehet, hogy a port foglalt."
                    ));
                }
                println!("Továbbító fut (PID {pid}) -> gépi Freecode motor (127.0.0.1:{up_port}).");
            } else if !test_server(port) {
                // Elavult pid-fájl: újraindítjuk a továbbítót.
                stop_server(port);
                let pid = start_relay(port, up_port)?;
                let mut ok = false;
                for _ in 0..40 {
                    sleep(Duration::from_millis(150));
                    if relay_alive() && test_server(port) {
                        ok = true;
                        break;
                    }
                }
                if !ok {
                    return Err(format!(
                        "A továbbító nem indult el a(z) {port} porton."
                    ));
                }
                println!("Továbbító fut (PID {pid}) -> gépi Freecode motor (127.0.0.1:{up_port}).");
            } else {
                println!("A továbbító már fut a(z) {port} porton.");
            }
            if args.add_firewall || !firewall_rule_exists(RELAY_FIREWALL_NAME, &relay_exe) {
                ensure_firewall(port, RELAY_FIREWALL_NAME, &relay_exe);
            }
        }
        let Some((code, expires_in)) = request_pair(up_port, &up_pw) else {
            return Err("Nem sikerült párosító kódot kérni a gépi Freecode motortól. Indítsd újra a Freecode asztali appot, majd futtasd újra az Inditas.bat fájlt.".to_string());
        };
        print_pair(&ip, port, &code, expires_in);
        return Ok(());
    }

    // 2) Nincs asztali motor: önálló opencode szerver (a közös adatbázissal).
    let password = get_password();

    if !args.only_code {
        if test_server(port) && !relay_alive() {
            println!("A szerver már fut a(z) {port} porton.");
        } else {
            if test_server(port) {
                stop_server(port);
            }
            let _ = fs::remove_file(pid_file());
            println!("Freecode LAN-szerver indítása ({port})...");
            let pid = start_server(port, &args.directory, &password)?;
            let mut ok = false;
            for _ in 0..40 {
                sleep(Duration::from_millis(600));
                if test_server(port) {
                    ok = true;
                    break;
                }
            }
            if !ok {
                return Err(format!(
                    "A szerver nem indult el. Lehet, hogy a(z) {port} port foglalt."
                ));
            }
            println!("Szerver fut (PID {pid}).");
        }
    }

    if args.add_firewall {
        if let Ok(exe) = find_opencode_exe() {
            ensure_firewall(port, FIREWALL_NAME, &exe);
        }
    }

    if !test_server(port) {
        return Err(format!(
            "A szerver nem érhető el a(z) {port} porton. Indítsd el a programot kapcsolók nélkül."
        ));
    }

    let Some((code, expires_in)) = request_pair(port, &password) else {
        return Err("Nem sikerült párosító kódot kérni. Valószínűleg más jelszóval fut a szerver – állítsd le (Leallitas.bat), majd indítsd újra.".to_string());
    };
    print_pair(&ip, port, &code, expires_in);
    Ok(())
}

fn main() {
    let args = parse_args();
    if let Err(msg) = run(args) {
        eprintln!("HIBA: {msg}");
        std::process::exit(1);
    }
}
