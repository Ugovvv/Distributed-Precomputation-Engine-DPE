use crate::core::{capabilities::CapabilityManifest, dtl, telemetry};
use std::{cell::Cell, rc::Rc};

slint::include_modules!();

fn body(page: i32) -> (String, String) {
    let devices = dtl::discover();
    let local = CapabilityManifest::local();
    let usb = devices
        .iter()
        .map(|d| {
            format!(
                "{} — {} {} [{}:{}]\nPlatform: {}\nState: {}\n{}",
                d.sys_name,
                d.manufacturer,
                d.product,
                d.vendor_id,
                d.product_id,
                d.platform,
                dtl::state_label(&d.state),
                d.detail
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    match page {
        0 => ("Dashboard".into(), format!("Controller state: ready\n\nLocal CPU: {} ({} logical CPUs)\nMemory: {} MiB\nPhysical USB devices: {}\nAuthorized compute devices: 0\n\nThe Redmi is visible physically, but it is not authorized as a compute device until a native DTL channel and pairing are complete.", local.cpu, local.logical_cpus, local.memory_bytes / 1024 / 1024, devices.len())),
        1 => ("Devices".into(), if usb.is_empty() { "No physical USB devices were detected.".into() } else { usb }),
        2 => ("Hardware".into(), format!("Local backend\nCPU: {}\nArchitecture: {}\nSIMD: {}\nImplemented backends: {}\n\nGPU telemetry and GPU execution are unavailable and are not advertised.", local.cpu, local.architecture, local.simd, local.backends.join(", "))),
        3 => ("Computation".into(), "Application integration is not enabled. DCE does not inject into running applications or alter global graphics configuration. The current executable supports the typed CPU benchmark backend only.".into()),
        4 => ("Precomputation".into(), "No API adapter is active, therefore no speculative operation is queued. DPE never blocks the source application while waiting for a remote result.".into()),
        5 => ("Scheduler".into(), "Predictive scheduler: available in the core. No compatible authorized remote executor is currently attached, so every operation remains local. Profiles are retained in the core but no GPU capability is claimed.".into()),
        6 => ("Benchmarks".into(), "Run the CLI benchmark from a controlled test after a device is authorized. The report includes local time, full transport overhead, remote execution time, partitioned time, checksum, P95 and speedup. No result is shown here until it has been measured.".into()),
        7 => ("USB connections".into(), format!("DCE Device Transport Layer\n\n{}\n\nUSB-first policy: physical enumeration is automatic. USB native bulk/accessory transport is not implemented for Android yet. The previous RNDIS/TLS transport is retained as an explicitly invoked compatibility bridge; it is not auto-discovered or used as fallback.", usb)),
        8 => ("Agents".into(), "Available agent packages: Android app scaffold and native Termux dce-node. Automatic agent transfer or execution is not performed: Android requires explicit user authorization and currently has no native USB DTL channel.".into()),
        9 => ("Security".into(), "Security remains mandatory for every transport. Pairing uses explicit authorization and authenticated messages; encrypted transports retain certificate validation. A physical USB cable alone does not authorize a node.".into()),
        10 => ("Settings".into(), "Theme selection is active. CPU, memory and worker limits are enforced by each node configuration. Transport selection is USB-first; non-USB transports are disabled from automatic connection.".into()),
        _ => ("Logs & diagnostics".into(), format!("Last scan: {} physical USB device(s).\nRAM reported by Linux: {} MiB.\n\nDiagnostics distinguish: detected hardware, authorization requirement, unavailable native transport, and a usable compute executor.", devices.len(), telemetry::memory_total_bytes().unwrap_or(0) / 1024 / 1024)),
    }
}

fn apply(ui: &DceWindow, page: i32) {
    let (title, content) = body(page);
    let device_count = dtl::discover().len();
    ui.set_page(page);
    ui.set_content_title(title.into());
    ui.set_content_body(content.into());
    ui.set_headline("DCE USB-first controller".into());
    ui.set_status(
        if device_count == 0 {
            "No physical USB device detected".into()
        } else {
            format!("{device_count} physical USB device(s) detected; no executor authorized")
        }
        .into(),
    );
    ui.set_primary_metric("0".into());
    ui.set_primary_label("Authorized compute devices".into());
}

pub fn run() -> Result<(), slint::PlatformError> {
    slint::set_xdg_app_id("org.dce.DPE");
    let ui = DceWindow::new()?;
    let current = Rc::new(Cell::new(0));
    apply(&ui, 0);
    let weak = ui.as_weak();
    let selected = current.clone();
    ui.on_select_page(move |page| {
        if let Some(ui) = weak.upgrade() {
            selected.set(page);
            apply(&ui, page);
        }
    });
    let weak = ui.as_weak();
    let selected = current.clone();
    ui.on_refresh(move || {
        if let Some(ui) = weak.upgrade() {
            apply(&ui, selected.get());
        }
    });
    let weak = ui.as_weak();
    ui.on_toggle_theme(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_dark(!ui.get_dark());
        }
    });
    ui.on_request_close(|| slint::quit_event_loop().expect("quit DCE event loop"));
    ui.run()
}
