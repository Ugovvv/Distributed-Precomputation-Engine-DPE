use hmac::{Hmac, Mac};
use openssl::{
    pkey::PKey,
    ssl::{SslAcceptor, SslMethod, SslVersion},
    x509::X509,
};
use sha2::Sha256;
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::TcpListener,
    path::PathBuf,
    process::{Command, ExitCode, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type HmacSha256 = Hmac<Sha256>;
static RUNNING: AtomicBool = AtomicBool::new(true);
unsafe extern "C" {
    fn dce_vector_fma(elements: u64, rounds: u32) -> f64;
}

#[derive(Clone)]
struct Config {
    listen: String,
    token_file: PathBuf,
    cert: PathBuf,
    key: PathBuf,
    max_elements: u64,
    max_rounds: u32,
    memory_limit: u64,
}
fn home() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}
fn root() -> PathBuf {
    env::var_os("DCE_NODE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".dce-node"))
}
fn config_path() -> PathBuf {
    root().join("node.conf")
}
fn pid_path() -> PathBuf {
    root().join("dce-node.pid")
}
fn log_path() -> PathBuf {
    root().join("dce-node.log")
}
fn default_config() -> Config {
    let r = root();
    Config {
        listen: "0.0.0.0:4711".into(),
        token_file: r.join("pairing.token"),
        cert: r.join("node-cert.pem"),
        key: r.join("node-key.pem"),
        max_elements: 20_000_000,
        max_rounds: 10_000,
        memory_limit: 512 * 1024 * 1024,
    }
}
fn config() -> io::Result<Config> {
    let mut c = default_config();
    let file = config_path();
    if !file.exists() {
        return Ok(c);
    }
    for line in fs::read_to_string(file)?.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k {
            "listen" => c.listen = v.into(),
            "token_file" => c.token_file = v.into(),
            "cert" => c.cert = v.into(),
            "key" => c.key = v.into(),
            "max_elements" => c.max_elements = v.parse().unwrap_or(c.max_elements),
            "max_rounds" => c.max_rounds = v.parse().unwrap_or(c.max_rounds),
            "memory_limit_bytes" => c.memory_limit = v.parse().unwrap_or(c.memory_limit),
            _ => {}
        }
    }
    Ok(c)
}
fn write_default_config() -> io::Result<()> {
    let c = default_config();
    fs::create_dir_all(root())?;
    fs::write(
        config_path(),
        format!(
            "listen={}\ntoken_file={}\ncert={}\nkey={}\nmax_elements={}\nmax_rounds={}\nmemory_limit_bytes={}\n",
            c.listen,
            c.token_file.display(),
            c.cert.display(),
            c.key.display(),
            c.max_elements,
            c.max_rounds,
            c.memory_limit
        ),
    )
}
#[cfg(unix)]
fn private_file(path: &PathBuf) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}
#[cfg(not(unix))]
fn private_file(_: &PathBuf) -> io::Result<()> {
    Ok(())
}
fn tag(token: &str, challenge: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(token.as_bytes()).expect("hmac key");
    mac.update(challenge.as_bytes());
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn line<S: Write>(s: &mut S, value: &str) -> io::Result<()> {
    s.write_all(value.as_bytes())?;
    s.write_all(b"\n")?;
    s.flush()
}
fn memory_available() -> u64 {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|v| {
            v.lines().find_map(|l| {
                l.strip_prefix("MemAvailable:")?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()
            })
        })
        .unwrap_or(0)
        * 1024
}
fn cpu_name() -> String {
    fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|v| {
            v.lines().find_map(|l| {
                l.split_once(':')
                    .filter(|(k, _)| k.trim() == "Hardware" || k.trim() == "model name")
                    .map(|(_, v)| v.trim().to_owned())
            })
        })
        .unwrap_or_else(|| "AArch64 CPU".into())
}
fn manifest() -> String {
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let simd = if env::consts::ARCH == "aarch64" {
        "NEON ASIMD baseline (AArch64)"
    } else {
        "native C++ backend; ARM SIMD unavailable on this build"
    };
    format!(
        "name=termux-dce-node|arch={}|os=Android/Termux|cpu={}|cpus={cpus}|simd={simd}|memory={}|backends=cpu-cpp20-fma|operations=vector-fma-v1|transports=tls1.3-tcp|restrictions=no GPU backend advertised; single task at a time; background execution may be stopped by Android",
        env::consts::ARCH,
        cpu_name().replace('|', " "),
        memory_available()
    )
}
fn task_valid(c: &Config, e: u64, r: u32) -> bool {
    e > 0
        && e <= c.max_elements
        && r > 0
        && r <= c.max_rounds
        && e.saturating_mul(4) <= c.memory_limit
        && memory_available() >= c.memory_limit / 4
}
fn serve_session<S: Read + Write>(stream: S, token: &str, c: &Config) -> io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut hello = String::new();
    reader.read_line(&mut hello)?;
    if hello.trim() != "DCE1 HELLO" {
        return Ok(());
    };
    let challenge = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .to_string();
    line(reader.get_mut(), &format!("CHALLENGE {challenge}"))?;
    let mut auth = String::new();
    reader.read_line(&mut auth)?;
    if auth.trim() != format!("AUTH {}", tag(token, &challenge)) {
        line(reader.get_mut(), "ERR authentication")?;
        return Ok(());
    };
    line(reader.get_mut(), "OK termux-cpu-cpp20")?;
    let mut request = String::new();
    reader.read_line(&mut request)?;
    let p: Vec<_> = request.split_whitespace().collect();
    match p.as_slice() {
        ["CAPABILITIES"] => line(reader.get_mut(), &format!("CAPS {}", manifest())),
        ["BENCH", e, r] => match (e.parse(), r.parse()) {
            (Ok(e), Ok(r)) if task_valid(c, e, r) => {
                let started = Instant::now();
                let checksum = unsafe { dce_vector_fma(e, r) };
                line(
                    reader.get_mut(),
                    &format!("RESULT {checksum:.6} {}", started.elapsed().as_micros()),
                )
            }
            _ => line(reader.get_mut(), "ERR invalid-benchmark"),
        },
        _ => line(reader.get_mut(), "ERR unsupported-request"),
    }
}
fn serve(c: Config) -> io::Result<()> {
    let token = fs::read_to_string(&c.token_file)
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "pairing token missing; run dce-node init",
            )
        })?
        .trim()
        .to_owned();
    if token.len() < 16 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "pairing token must contain at least 16 characters",
        ));
    };
    let certificate = X509::from_pem(&fs::read(&c.cert)?).map_err(io::Error::other)?;
    let private_key = PKey::private_key_from_pem(&fs::read(&c.key)?).map_err(io::Error::other)?;
    let mut builder =
        SslAcceptor::mozilla_intermediate_v5(SslMethod::tls_server()).map_err(io::Error::other)?;
    builder
        .set_min_proto_version(Some(SslVersion::TLS1_3))
        .map_err(io::Error::other)?;
    builder
        .set_certificate(&certificate)
        .map_err(io::Error::other)?;
    builder
        .set_private_key(&private_key)
        .map_err(io::Error::other)?;
    builder.check_private_key().map_err(io::Error::other)?;
    let acceptor = builder.build();
    let listener = TcpListener::bind(&c.listen)?;
    listener.set_nonblocking(true)?;
    fs::write(pid_path(), std::process::id().to_string())?;
    println!("dce-node listening on {} (TLS 1.3)", c.listen);
    while RUNNING.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((tcp, _)) => {
                tcp.set_nodelay(true)?;
                tcp.set_read_timeout(Some(Duration::from_secs(15)))?;
                if let Ok(s) = acceptor.accept(tcp).map_err(io::Error::other) {
                    let _ = serve_session(s, &token, &c);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100))
            }
            Err(e) => return Err(e),
        }
    }
    let _ = fs::remove_file(pid_path());
    Ok(())
}
fn init() -> io::Result<()> {
    write_default_config()?;
    let c = config()?;
    if !c.token_file.exists() {
        let mut data = [0u8; 32];
        openssl::rand::rand_bytes(&mut data).map_err(io::Error::other)?;
        fs::write(
            &c.token_file,
            data.iter().map(|v| format!("{v:02x}")).collect::<String>(),
        )?;
        private_file(&c.token_file)?;
    }
    println!(
        "Initialized {}\nCreate a TLS server certificate and key at:\n  {}\n  {}\nCopy its CA certificate to Nobara for --tls-ca.",
        root().display(),
        c.cert.display(),
        c.key.display()
    );
    Ok(())
}
fn tls_init(name: &str) -> io::Result<()> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-'))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "certificate name must be an IP address or simple host name",
        ));
    }
    let c = config()?;
    fs::create_dir_all(root())?;
    let san = if name.parse::<std::net::IpAddr>().is_ok() {
        format!("IP:{name}")
    } else {
        format!("DNS:{name}")
    };
    let status = Command::new("openssl")
        .args([
            "req",
            "-x509",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:prime256v1",
            "-nodes",
            "-keyout",
            c.key.to_string_lossy().as_ref(),
            "-out",
            c.cert.to_string_lossy().as_ref(),
            "-days",
            "365",
            "-subj",
            &format!("/CN={name}"),
            "-addext",
            &format!("subjectAltName={san}"),
        ])
        .status()?;
    if !status.success() {
        return Err(io::Error::other("openssl certificate generation failed"));
    }
    private_file(&c.key)?;
    println!(
        "TLS certificate generated. Copy this public certificate to Nobara as the trust anchor:\n  {}",
        c.cert.display()
    );
    Ok(())
}
fn start() -> io::Result<()> {
    let exe = env::current_exe()?;
    fs::create_dir_all(root())?;
    let log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path())?;
    Command::new(exe)
        .arg("serve")
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()?;
    std::thread::sleep(Duration::from_millis(250));
    status()
}
fn status() -> io::Result<()> {
    let c = config()?;
    let pid = fs::read_to_string(pid_path())
        .ok()
        .unwrap_or_else(|| "not running".into());
    println!(
        "dce-node status\n  pid: {}\n  listen: {}\n  memory available: {} MiB\n  certificate: {}\n  token: {}",
        pid.trim(),
        c.listen,
        memory_available() / 1024 / 1024,
        if c.cert.exists() {
            "configured"
        } else {
            "missing"
        },
        if c.token_file.exists() {
            "configured"
        } else {
            "missing"
        }
    );
    Ok(())
}
fn stop() -> io::Result<()> {
    let pid: i32 = fs::read_to_string(pid_path())?
        .trim()
        .parse()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid PID"))?;
    let result = Command::new("kill")
        .arg("-TERM")
        .arg(pid.to_string())
        .status()?;
    if !result.success() {
        return Err(io::Error::other("kill failed"));
    };
    println!("stop signal sent to {pid}");
    Ok(())
}
fn benchmark() -> io::Result<()> {
    let c = config()?;
    let e = 1_000_000;
    let r = 20;
    if !task_valid(&c, e, r) {
        return Err(io::Error::other(
            "benchmark exceeds current resource policy",
        ));
    };
    let _ = unsafe { dce_vector_fma(e, r) };
    let mut v = Vec::new();
    let mut sum = 0.;
    for _ in 0..7 {
        let s = Instant::now();
        sum = unsafe { dce_vector_fma(e, r) };
        v.push(s.elapsed().as_secs_f64() * 1000.)
    }
    v.sort_by(f64::total_cmp);
    println!(
        "Termux CPU benchmark\n  mean: {:.3} ms\n  median: {:.3} ms\n  p95: {:.3} ms\n  checksum: {sum:.6}\n  operation: vector-fma-v1",
        v.iter().sum::<f64>() / v.len() as f64,
        v[v.len() / 2],
        v[(v.len() - 1) * 95 / 100]
    );
    Ok(())
}
fn main() -> ExitCode {
    let result = match env::args().nth(1).as_deref() {
        Some("init") => init(),
        Some("start") => start(),
        Some("serve") => serve(config().unwrap_or_else(|_| default_config())),
        Some("status") => status(),
        Some("capabilities") => {
            println!("{}", manifest().replace('|', "\n"));
            Ok(())
        }
        Some("benchmark") => benchmark(),
        Some("tls-init") => tls_init(&env::args().nth(2).unwrap_or_default()),
        Some("stop") => stop(),
        Some("logs") => {
            println!(
                "{}",
                fs::read_to_string(log_path()).unwrap_or_else(|_| "no logs".into())
            );
            Ok(())
        }
        _ => {
            println!(
                "Usage: dce-node init|tls-init NAME|start|status|capabilities|benchmark|stop|logs"
            );
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("dce-node error: {e}");
            ExitCode::FAILURE
        }
    }
}
