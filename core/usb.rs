use std::{
    fs,
    net::{IpAddr, SocketAddr, TcpStream},
    time::Duration,
};

#[derive(Debug)]
pub struct Interface {
    pub name: String,
    pub driver: String,
    pub likely_usb_tether: bool,
}

pub fn interfaces() -> Vec<Interface> {
    let Ok(entries) = fs::read_dir("/sys/class/net") else {
        return vec![];
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if name == "lo" {
                return None;
            }
            let path = entry.path();
            let device = fs::canonicalize(path.join("device")).ok()?;
            let raw = device.to_string_lossy().to_lowercase();
            let driver = fs::read_link(device.join("driver"))
                .ok()
                .and_then(|p| p.file_name().map(|x| x.to_string_lossy().to_string()))
                .unwrap_or_else(|| "unknown".into());
            let likely = raw.contains("usb")
                || matches!(
                    driver.as_str(),
                    "rndis_host" | "cdc_ether" | "cdc_ncm" | "usbnet"
                );
            Some(Interface {
                name,
                driver,
                likely_usb_tether: likely,
            })
        })
        .collect()
}

pub fn gateway(interface: &str) -> Option<IpAddr> {
    let routes = fs::read_to_string("/proc/net/route").ok()?;
    routes.lines().skip(1).find_map(|line| {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() < 3 || fields[0] != interface || fields[1] != "00000000" {
            return None;
        }
        let raw = u32::from_str_radix(fields[2], 16).ok()?;
        Some(IpAddr::from(raw.to_le_bytes()))
    })
}

pub fn probe(ip: IpAddr, port: u16) -> String {
    match TcpStream::connect_timeout(&SocketAddr::new(ip, port), Duration::from_secs(2)) {
        Ok(_) => format!("{ip}:{port}: DCE port reachable"),
        Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => {
            format!("{ip}:{port}: port closed or Android agent unavailable")
        }
        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
            format!("{ip}:{port}: timeout (host reachable but service did not respond)")
        }
        Err(error) => format!("{ip}:{port}: connectivity failure: {error}"),
    }
}
