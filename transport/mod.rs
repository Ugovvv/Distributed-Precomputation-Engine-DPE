use hmac::{Hmac, Mac};
use openssl::ssl::{SslAcceptor, SslConnector, SslFiletype, SslMethod, SslVerifyMode, SslVersion};
use sha2::Sha256;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type HmacSha256 = Hmac<Sha256>;

pub struct RemoteRun {
    pub checksum: f64,
    pub execution_us: u128,
    pub round_trip_ms: f64,
}

fn tag(token: &str, challenge: &str) -> String {
    let mut mac =
        HmacSha256::new_from_slice(token.as_bytes()).expect("HMAC accepts any key length");
    mac.update(challenge.as_bytes());
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn line<S: Write>(stream: &mut S, value: &str) -> io::Result<()> {
    stream.write_all(value.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()
}
fn receive<S: Read>(stream: S) -> io::Result<(String, BufReader<S>)> {
    let mut reader = BufReader::new(stream);
    let mut value = String::new();
    reader.read_line(&mut value)?;
    Ok((value.trim().to_owned(), reader))
}

fn serve_session<S: Read + Write>(stream: S, token: &str) -> io::Result<()> {
    let (greeting, mut reader) = receive(stream)?;
    if greeting != "DCE1 HELLO" {
        return Ok(());
    }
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
    }
    line(reader.get_mut(), "OK dce-cpu-backend")?;
    let mut request = String::new();
    reader.read_line(&mut request)?;
    let parts: Vec<_> = request.split_whitespace().collect();
    match parts.as_slice() {
        ["CAPABILITIES"] => line(
            reader.get_mut(),
            &format!(
                "CAPS {}",
                crate::core::capabilities::CapabilityManifest::local().wire()
            ),
        ),
        ["BENCH", elements, rounds] => match (elements.parse(), rounds.parse()) {
            (Ok(elements), Ok(rounds)) => {
                let start = Instant::now();
                let checksum = crate::core::ffi::ffi::native_vector_fma(elements, rounds);
                line(
                    reader.get_mut(),
                    &format!("RESULT {checksum:.6} {}", start.elapsed().as_micros()),
                )
            }
            _ => line(reader.get_mut(), "ERR invalid-benchmark"),
        },
        _ => line(reader.get_mut(), "ERR unsupported-request"),
    }
}

pub fn serve(addr: &str, token: &str, tls: Option<(&str, &str)>) -> io::Result<()> {
    let listener = TcpListener::bind(addr)?;
    println!(
        "DCE node listening on {addr} ({})",
        if tls.is_some() {
            "TLS 1.3"
        } else {
            "authenticated TCP; not encrypted"
        }
    );
    let acceptor = if let Some((cert, key)) = tls {
        let mut b = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls_server())
            .map_err(io::Error::other)?;
        b.set_min_proto_version(Some(SslVersion::TLS1_3))
            .map_err(io::Error::other)?;
        b.set_private_key_file(key, SslFiletype::PEM)
            .map_err(io::Error::other)?;
        b.set_certificate_chain_file(cert)
            .map_err(io::Error::other)?;
        Some(b.build())
    } else {
        None
    };
    for incoming in listener.incoming() {
        let tcp = match incoming {
            Ok(v) => v,
            Err(e) => {
                eprintln!("connection error: {e}");
                continue;
            }
        };
        tcp.set_nodelay(true)?;
        tcp.set_read_timeout(Some(Duration::from_secs(15)))?;
        let result = match &acceptor {
            Some(a) => a
                .accept(tcp)
                .map_err(io::Error::other)
                .and_then(|s| serve_session(s, token)),
            None => serve_session(tcp, token),
        };
        if let Err(e) = result {
            eprintln!("node session failed: {e}");
        }
    }
    Ok(())
}

fn client_session<S: Read + Write>(
    mut stream: S,
    token: &str,
    command: &str,
) -> io::Result<String> {
    line(&mut stream, "DCE1 HELLO")?;
    let (challenge, mut reader) = receive(stream)?;
    let challenge = challenge
        .strip_prefix("CHALLENGE ")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "unexpected challenge"))?
        .to_owned();
    line(
        reader.get_mut(),
        &format!("AUTH {}", tag(token, &challenge)),
    )?;
    let mut ok = String::new();
    reader.read_line(&mut ok)?;
    if !ok.starts_with("OK ") {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "node rejected pairing token",
        ));
    }
    line(reader.get_mut(), command)?;
    let mut result = String::new();
    reader.read_line(&mut result)?;
    Ok(result.trim().to_owned())
}
fn tls_client(addr: &str, ca: &str, name: &str) -> io::Result<openssl::ssl::SslStream<TcpStream>> {
    let tcp = TcpStream::connect(addr)?;
    tcp.set_nodelay(true)?;
    tcp.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut b = SslConnector::builder(SslMethod::tls_client()).map_err(io::Error::other)?;
    b.set_min_proto_version(Some(SslVersion::TLS1_3))
        .map_err(io::Error::other)?;
    b.set_ca_file(ca).map_err(io::Error::other)?;
    b.set_verify(SslVerifyMode::PEER);
    b.build().connect(name, tcp).map_err(io::Error::other)
}

pub fn remote_benchmark(
    addr: &str,
    token: &str,
    elements: u64,
    rounds: u32,
    tls: Option<(&str, &str)>,
) -> io::Result<RemoteRun> {
    let start = Instant::now();
    let response = match tls {
        Some((ca, name)) => client_session(
            tls_client(addr, ca, name)?,
            token,
            &format!("BENCH {elements} {rounds}"),
        ),
        None => {
            let tcp = TcpStream::connect(addr)?;
            tcp.set_nodelay(true)?;
            client_session(tcp, token, &format!("BENCH {elements} {rounds}"))
        }
    }?;
    let p: Vec<_> = response.split_whitespace().collect();
    if p.len() != 3 || p[0] != "RESULT" {
        return Err(io::Error::new(io::ErrorKind::InvalidData, response));
    }
    Ok(RemoteRun {
        checksum: p[1]
            .parse()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "checksum"))?,
        execution_us: p[2]
            .parse()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "time"))?,
        round_trip_ms: start.elapsed().as_secs_f64() * 1000.,
    })
}
pub fn remote_capabilities(
    addr: &str,
    token: &str,
    tls: Option<(&str, &str)>,
) -> io::Result<String> {
    let response = match tls {
        Some((ca, name)) => client_session(tls_client(addr, ca, name)?, token, "CAPABILITIES"),
        None => {
            let tcp = TcpStream::connect(addr)?;
            tcp.set_nodelay(true)?;
            client_session(tcp, token, "CAPABILITIES")
        }
    }?;
    response
        .strip_prefix("CAPS ")
        .map(str::to_owned)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, response))
}
