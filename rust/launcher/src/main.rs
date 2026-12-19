//! Freecode Chat – gépindító (Windows launcher).
//!
//! A `tools\freecode-lan.ps1` helyett: elindítja a gépen a Freecode (OpenCode)
//! LAN-szerverét jelszóval védve, kiírja a párosítási címet és a telefonos
//! párosításhoz szükséges egyszer használatos kódot, illetve leállítja a
//! szervert.
//!
//! Kapcsolók:
//!   --port N          A szerver portja (alapértelmezés: 4096)
//!   --directory DIR   A szerver munkamappája (alapértelmezés: %USERPROFILE%)
//!   --only-code       Csak új párosító kódot kér a már futó szervertől
//!   --stop            Leállítja a szervert
//!   --add-firewall    Tűzfalszabály a helyi hálózathoz (egyszeri UAC-kérés)

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const DEFAULT_PORT: u16 = 4096;
const FIREWALL_NAME: &str = "Freecode LAN (opencode)";

struct Args {
    port: u16,
    directory: String,
    only_code: bool,
    stop: bool,
    add_firewall: bool,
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
    // A pid-fájltól függetlenül minden, ehhez a porthoz tartozó szerver leáll.
    let script = format!(
        "Get-CimInstance Win32_Process -Filter \"Name='opencode.exe'\" -ErrorAction SilentlyContinue | Where-Object {{ $_.CommandLine -like '*serve*--port {port}*' }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }}"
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

fn ensure_firewall(port: u16) {
    let check = "if (Get-NetFirewallRule -DisplayName 'Freecode LAN*' -ErrorAction SilentlyContinue) { exit 0 } else { exit 1 }";
    if let Ok(st) = Command::new("powershell")
        .args(["-NoProfile", "-Command", check])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        if st.success() {
            return;
        }
    }
    println!("Tűzfalszabály hozzáadása a helyi hálózathoz (egyszeri UAC-kérés)...");
    let exe = match find_opencode_exe() {
        Ok(e) => e,
        Err(e) => {
            println!("  Nem sikerült: {e}");
            return;
        }
    };
    let exe_s = exe.to_string_lossy().replace('\'', "''");
    let inner = format!(
        "New-NetFirewallRule -DisplayName '{FIREWALL_NAME}' -Direction Inbound -Action Allow -Program '{exe_s}' -Profile Private,Domain | Out-Null"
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
    let port = args.port;
    let ip = lan_address();

    if args.stop {
        stop_server(port);
        println!("Szerver leállítva.");
        return Ok(());
    }

    let password = get_password();

    if !args.only_code {
        if test_server(port) {
            println!("A szerver már fut a(z) {port} porton.");
        } else {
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
        ensure_firewall(port);
    }

    if !test_server(port) {
        return Err(format!(
            "A szerver nem érhető el a(z) {port} porton. Indítsd el a programot kapcsolók nélkül."
        ));
    }

    let Some((code, expires_in)) = request_pair(port, &password) else {
        return Err("Nem sikerült párosító kódot kérni. Valószínűleg más jelszóval fut a szerver – állítsd le (Leallitas.bat), majd indítsd újra.".to_string());
    };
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
    Ok(())
}

fn main() {
    let args = parse_args();
    if let Err(msg) = run(args) {
        eprintln!("HIBA: {msg}");
        std::process::exit(1);
    }
}
