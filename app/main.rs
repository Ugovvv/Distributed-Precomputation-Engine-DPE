#[path = "../core/mod.rs"]
mod core;
#[path = "../transport/mod.rs"]
mod transport;
mod ui;
use std::{
    env, io,
    process::{Command, ExitCode},
    time::Instant,
};

fn flag(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|p| p[0] == name).map(|p| p[1].clone())
}
fn number<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    flag(args, name)
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}
fn tls(args: &[String]) -> Option<(String, String)> {
    Some((flag(args, "--tls-ca")?, flag(args, "--tls-name")?))
}
fn endpoint(args: &[String]) -> io::Result<(String, String)> {
    let address = flag(args, "--connect").ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "--connect ADDRESS is required")
    })?;
    let token = flag(args, "--pair-token")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "--pair-token is required"))?;
    Ok((address, token))
}
fn local(elements: u64, rounds: u32) -> (f64, f64) {
    let t = Instant::now();
    let c = core::ffi::ffi::native_vector_fma(elements, rounds);
    (c, t.elapsed().as_secs_f64() * 1000.)
}
fn report(label: &str, times: Vec<f64>, elements: u64, checksum: f64) {
    let s = core::benchmark::summarize(times, elements);
    println!(
        "{label}\n  mean: {:.3} ms\n  median: {:.3} ms\n  p95: {:.3} ms\n  throughput: {:.0} elements/s\n  checksum: {checksum:.6}",
        s.mean_ms, s.median_ms, s.p95_ms, s.throughput
    )
}
fn benchmark(args: &[String]) -> io::Result<()> {
    let elements = number(args, "--elements", 1_000_000u64);
    let rounds = number(args, "--rounds", 20u32);
    let repeats = number(args, "--repeats", 7usize).max(3);
    let remote = args.iter().any(|a| a == "--remote") || args.iter().any(|a| a == "--compare");
    let compare = args.iter().any(|a| a == "--compare");
    let _ = local(elements, rounds); // warm-up
    let mut local_times = Vec::new();
    let mut checksum = 0.;
    for _ in 0..repeats {
        let (c, t) = local(elements, rounds);
        checksum = c;
        local_times.push(t)
    }
    report(
        "local CPU (end-to-end)",
        local_times.clone(),
        elements,
        checksum,
    );
    if !remote {
        return Ok(());
    }
    let (address, token) = endpoint(args)?;
    let crypto = tls(args);
    let crypto_ref = crypto
        .as_ref()
        .map(|(ca, name)| (ca.as_str(), name.as_str()));
    let _ = transport::remote_benchmark(&address, &token, elements, rounds, crypto_ref)?;
    let mut remote_times = Vec::new();
    let mut remote_exec = Vec::new();
    for _ in 0..repeats {
        let r = transport::remote_benchmark(&address, &token, elements, rounds, crypto_ref)?;
        checksum = r.checksum;
        remote_exec.push(r.execution_us as f64 / 1000.);
        remote_times.push(r.round_trip_ms)
    }
    report(
        "remote CPU (full transport overhead)",
        remote_times.clone(),
        elements,
        checksum,
    );
    report(
        "remote CPU (execution only)",
        remote_exec,
        elements,
        checksum,
    );
    if compare {
        let left = elements / 2;
        let right = elements - left;
        let mut distributed = Vec::new();
        for _ in 0..repeats {
            let begin = Instant::now();
            let address = address.clone();
            let token = token.clone();
            let tls_owned = crypto.as_ref().map(|(ca, n)| (ca.to_owned(), n.to_owned()));
            let worker = std::thread::spawn(move || {
                transport::remote_benchmark(
                    &address,
                    &token,
                    right,
                    rounds,
                    tls_owned.as_ref().map(|(ca, n)| (ca.as_str(), n.as_str())),
                )
            });
            let (lc, _) = local(left, rounds);
            let rr = worker
                .join()
                .map_err(|_| io::Error::other("remote worker panicked"))??;
            checksum = lc + rr.checksum;
            distributed.push(begin.elapsed().as_secs_f64() * 1000.);
        }
        report(
            "distributed CPU (safe 50/50 partition; full overhead)",
            distributed.clone(),
            elements,
            checksum,
        );
        let d = core::benchmark::summarize(distributed, elements);
        let l = core::benchmark::summarize(local_times, elements);
        println!(
            "comparison\n  speedup: {:.3}x\n  verdict: {}",
            l.mean_ms / d.mean_ms,
            if d.mean_ms < l.mean_ms {
                "distributed acceleration measured"
            } else {
                "distributed execution is slower including overhead"
            }
        );
    }
    Ok(())
}
fn help() {
    println!(
        "DPE — Distributed Computing Engineering\n\nCommands:\n  dpe devices\n  dpe node --listen ADDRESS --pair-token TOKEN [--tls-cert CERT --tls-key KEY]\n  dpe node capabilities --connect ADDRESS --pair-token TOKEN [--tls-ca CA --tls-name NAME]\n  dpe node status\n  dpe benchmark --local|--remote|--compare --connect ADDRESS --pair-token TOKEN [--elements N --rounds N --repeats N]\n  dpe network usb\n  dpe diagnostics\n\nTLS mode requires a trusted CA certificate and DNS/IP name matching the node certificate. Pair tokens authenticate DCE nodes; TLS provides transport encryption."
    );
}
fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("ui") => ui::run().map_err(io::Error::other),
        Some("diagnostics") => {
            println!(
                "DCE diagnostics\n  CPU backend: available\n  Rust/C++ bridge: available\n  Capability negotiation: available\n  TCP transport: available (authentication only)\n  TLS 1.3 transport: available (certificate configured)\n  Vulkan/OpenGL/OpenCL: not built\n  Android physical validation: not performed"
            );
            Ok(())
        }
        Some("devices") => {
            let m = core::capabilities::CapabilityManifest::local();
            println!(
                "local node\n  name: {}\n  architecture: {}\n  CPU: {}\n  SIMD: {}\n  memory: {} MiB\n  backends: {}",
                m.node_name,
                m.architecture,
                m.cpu,
                m.simd,
                m.memory_bytes / 1024 / 1024,
                m.backends.join(", ")
            );
            Ok(())
        }
        Some("network") if args.get(1).map(String::as_str) == Some("usb") => {
            let interfaces = core::usb::interfaces();
            if interfaces.is_empty() {
                println!("No network interfaces found.")
            } else {
                for i in interfaces {
                    println!(
                        "{}: driver={} usb-tether-candidate={}",
                        i.name, i.driver, i.likely_usb_tether
                    );
                    if args.iter().any(|arg| arg == "--probe") && i.likely_usb_tether {
                        match core::usb::gateway(&i.name) {
                            Some(gateway) => println!(
                                "  gateway candidate: {gateway}; {}",
                                core::usb::probe(gateway, number(&args, "--port", 4711u16))
                            ),
                            None => println!("  gateway candidate: unavailable"),
                        }
                    }
                }
            }
            Ok(())
        }
        Some("node") if args.get(1).map(String::as_str) == Some("status") => {
            println!(
                "node status: this process is not a persistent controller; use `dpe devices` for local capabilities or `dpe node capabilities --connect …` for a paired node."
            );
            Ok(())
        }
        Some("node") if args.get(1).map(String::as_str) == Some("capabilities") => {
            (|| -> io::Result<()> {
                let (a, t) = endpoint(&args)?;
                let crypto = tls(&args);
                let c = transport::remote_capabilities(
                    &a,
                    &t,
                    crypto
                        .as_ref()
                        .map(|(ca, name)| (ca.as_str(), name.as_str())),
                )?;
                println!("remote capability manifest\n  {}", c.replace('|', "\n  "));
                Ok(())
            })()
        }
        Some("node") if flag(&args, "--listen").is_some() => {
            let cert = flag(&args, "--tls-cert");
            let key = flag(&args, "--tls-key");
            if cert.is_some() != key.is_some() {
                Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "TLS needs both --tls-cert and --tls-key",
                ))
            } else {
                transport::serve(
                    &flag(&args, "--listen").unwrap(),
                    &flag(&args, "--pair-token").unwrap_or_default(),
                    cert.as_deref().zip(key.as_deref()),
                )
            }
        }
        Some("benchmark") => benchmark(&args),
        Some("launch") => {
            let p = args.iter().position(|v| v == "--");
            match p {
                Some(i) if args.len() > i + 1 => Command::new(&args[i + 1])
                    .args(&args[i + 2..])
                    .env("DCE_CONTROLLED_LAUNCH", "1")
                    .status()
                    .map(|_| ()),
                _ => Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "launch requires -- PROGRAM",
                )),
            }
        }
        Some("help") | Some("--help") | Some("-h") => {
            help();
            Ok(())
        }
        None => ui::run().map_err(io::Error::other),
        _ => {
            help();
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let detail = match e.kind() {
                io::ErrorKind::ConnectionRefused => "port closed or agent unavailable",
                io::ErrorKind::TimedOut => "connection timeout",
                io::ErrorKind::PermissionDenied => "pairing token rejected",
                io::ErrorKind::InvalidData => "protocol incompatible or malformed response",
                _ if e.to_string().to_lowercase().contains("ssl") => {
                    "TLS handshake or certificate validation failed"
                }
                _ => "transport failure",
            };
            eprintln!("DPE error ({detail}): {e}");
            ExitCode::FAILURE
        }
    }
}
