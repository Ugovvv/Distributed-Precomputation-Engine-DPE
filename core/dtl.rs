//! DCE Device Transport Layer: physical-device discovery stays separate from the
//! typed execution protocol and from any particular byte transport.
use std::{fs, path::Path};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportState {
    Detected,
    AuthorizationRequired,
    UsbNativeUnavailable,
    UsbNetworkBridge,
}

#[derive(Debug, Clone)]
pub struct PhysicalDevice {
    pub sys_name: String,
    pub vendor_id: String,
    pub product_id: String,
    pub manufacturer: String,
    pub product: String,
    pub platform: String,
    pub state: TransportState,
    pub detail: String,
}

fn read(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

pub fn discover() -> Vec<PhysicalDevice> {
    let Ok(entries) = fs::read_dir("/sys/bus/usb/devices") else {
        return vec![];
    };
    entries.filter_map(Result::ok).filter_map(|entry| {
        let path=entry.path(); let vendor_id=read(&path.join("idVendor")); if vendor_id.is_empty(){return None}
        let product_id=read(&path.join("idProduct")); let manufacturer=read(&path.join("manufacturer")); let product=read(&path.join("product"));
        let android = manufacturer.eq_ignore_ascii_case("Xiaomi") || product.to_ascii_lowercase().contains("android");
        let (platform,state,detail)=if android {
            ("Android".into(), TransportState::UsbNativeUnavailable, "Physical Android USB device detected. Native DTL agent channel is not implemented by Android/Termux; authorization and a platform transport are still required.".into())
        } else {("USB peripheral".into(),TransportState::Detected,"Detected physically; not a DCE compute agent.".into())};
        Some(PhysicalDevice{sys_name:entry.file_name().to_string_lossy().to_string(),vendor_id,product_id,manufacturer,product,platform,state,detail})
    }).collect()
}

pub fn state_label(state: &TransportState) -> &'static str {
    match state {
        TransportState::Detected => "Detected",
        TransportState::AuthorizationRequired => "Authorization required",
        TransportState::UsbNativeUnavailable => "USB native unavailable",
        TransportState::UsbNetworkBridge => "USB network bridge",
    }
}
