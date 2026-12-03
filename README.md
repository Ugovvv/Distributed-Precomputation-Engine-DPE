# DCE — Distributed Computing Engineering

`dpe` is a Rust + C++20 heterogeneous-computing foundation. The currently implemented operation is the typed `vector-fma-v1` CPU workload. It never executes arbitrary remote commands or transfers local driver handles.

## USB-first architecture

DCE now distinguishes physical discovery from authorization, transport and computation through the **DCE Device Transport Layer (DTL)**:

1. Physical USB enumeration discovers a device without claiming it is a compute node.
2. The DTL identifies the platform and exposes its state in the desktop application.
3. Explicit authorization and an implemented platform transport are required before the Scheduler can use a device.
4. The typed DCE protocol is transport-independent. TLS, message integrity and authorization remain required whenever a transport needs them.

On this workstation the Redmi Note 10S is detected physically as a Xiaomi USB device. Android/Termux does not expose a native USB bulk/accessory DTL channel to this project yet, so it is shown as **USB native unavailable**, not as an available executor. Its prior RNDIS/TLS route is retained only as an explicitly invoked compatibility bridge for the native Termux agent; it is not automatically discovered, selected, or treated as USB-native transport.

The desktop interface starts with `dpe` (or `dpe ui`) and is native Slint/Winit with Wayland support. It uses native compositor window controls rather than pretending to animate compositor-owned minimize/maximize behavior. Run `dpe help` for the retained diagnostic CLI.

## Build

```bash
cargo test
cargo build --release
./target/release/dpe devices
./target/release/dpe network usb
```

`network usb` reads the Linux network-interface sysfs tree and reports actual RNDIS/CDC candidates. It does not claim a tethered phone if one is not present.

To validate the physical tether topology and the DCE listener without assuming that the gateway is already an agent:

```bash
./target/release/dpe network usb --probe --port 4711
```

It distinguishes an unavailable agent/closed port from a timeout. Controller commands additionally distinguish rejected tokens, invalid protocol replies, TLS/certificate failures, and connection failures.

## Node pairing and capability negotiation

```bash
# Node
dpe node --listen 0.0.0.0:4711 --pair-token 'long-random-pairing-secret'

# Controller
dpe node capabilities --connect PHONE_OR_NODE_IP:4711 --pair-token 'long-random-pairing-secret'
```

The capability manifest includes architecture, OS, CPU, SIMD statement, available memory, implemented backends, operations, transport capabilities, and restrictions. CPU is the only backend currently advertised.

## TLS 1.3 transport

HMAC pairing authenticates the DCE protocol but does not encrypt traffic. Use TLS mode for encrypted transport. The controller verifies the node certificate against the supplied CA certificate and name.

```bash
dpe node --listen 0.0.0.0:4711 --pair-token 'secret' \
  --tls-cert node-cert.pem --tls-key node-key.pem

dpe node capabilities --connect phone.local:4711 --pair-token 'secret' \
  --tls-ca local-ca.pem --tls-name phone.local
```

The TLS implementation requires TLS 1.3 and does not fall back to plaintext when TLS flags are supplied.

## Comparative benchmark

```bash
dpe benchmark --compare --connect NODE_IP:4711 --pair-token 'secret' \
  --elements 1000000 --rounds 20 --repeats 7
```

The report performs a warm-up then measures local end-to-end CPU, remote total round trip, remote execution-only, and a safe 50/50 CPU partition. It reports mean, median, P95, throughput, checksums, and `speedup = T_local / T_distributed`; the acceleration verdict is positive only if complete distributed time is lower. The node connection is recreated per sample today, so the TLS handshake cost is deliberately included rather than hidden.

## Android DCE Node Agent

[`android-agent/`](android-agent/) is an Android ARM64 project containing Kotlin TLS 1.3 integration, a C++20 typed CPU backend, and a Rust static-core task validator reached through JNI. It serves the existing `DCE1 HELLO` / HMAC authentication / `CAPABILITIES` / `BENCH` protocol over TLS 1.3, so no incompatible Android-only protocol was introduced. It accepts only the typed benchmark operation, validates its bounds in Rust, and executes it in C++.

The user explicitly starts a foreground service, imports a PKCS#12 server certificate through Android's document picker, supplies a pairing token and certificate password, then starts port 4711. The controller must receive the matching CA certificate and use the Android gateway/IP as `--connect` only after `network usb --probe` reports the listener reachable.

```bash
# on the notebook after the Android app is running
dpe node capabilities --connect ANDROID_IP:4711 --pair-token 'secret' \
  --tls-ca android-ca.pem --tls-name android-node-name
dpe benchmark --compare --connect ANDROID_IP:4711 --pair-token 'secret' \
  --tls-ca android-ca.pem --tls-name android-node-name
```

Building requires Android SDK 35, NDK/CMake, `cargo-ndk`, and the Rust `aarch64-linux-android` target. Gradle invokes `cargo ndk` before CMake and statically links the Rust core into the ARM64 JNI library. This workspace has none of the Android SDK/NDK, ADB, `cargo-ndk`, or Android Rust target installed, so APK assembly and installation are not claimed.

## Verified on this workstation

- `cargo test`: context-versioning and scheduler tests passed.
- Release build: passed.
- Loopback node: capability exchange, authenticated remote execution, and safe CPU partitioning passed.
- Loopback TLS 1.3 node: certificate-verified capability exchange and remote benchmark passed.
- Physical USB tether: RNDIS interface and Android gateway connectivity passed (gateway `10.238.85.154`, ICMP round-trip ~0.35 ms); port 4711 was refused, therefore no Android agent was running and no physical remote task was executed.

Vulkan interception, OpenGL/EGL interception, OpenCL/PoCL, GPU execution, automatic discovery/persistent pairing, and the Wayland graphical UI are not implemented. Android execution remains unverified until the APK can be built, installed, and started. `dpe diagnostics` reports this status directly.

## Termux native node (Redmi Note 10S)

[`termux-node/`](termux-node/) adds a native `dce-node` target for Termux. It is not an APK and does not require ADB. The executable uses the unchanged DCE1 wire protocol over TLS 1.3: `DCE1 HELLO`, HMAC-SHA-256 pairing, `CAPABILITIES`, `BENCH`, and `RESULT`.

On the Redmi, copy this source tree to `~/dce-node`, then run:

```bash
cd ~/dce-node/termux-node
chmod +x install-termux.sh
./install-termux.sh
dce-node init
dce-node tls-init 10.238.85.154
dce-node start
dce-node status
```

`tls-init` creates a TLS 1.3 ECDSA server key and a self-signed certificate with an IP SAN. Copy the public `~/.dce-node/node-cert.pem` to the Nobara workstation (for example, via a user-controlled file transfer); do not copy `node-key.pem` or `pairing.token`.

```bash
# Nobara: the Android gateway already validated for this tether link
./target/release/dpe network usb --probe --port 4711
./target/release/dpe node capabilities \
  --connect 10.238.85.154:4711 \
  --pair-token "$(cat /path/to/redmi-pairing.token)" \
  --tls-ca /path/to/node-cert.pem --tls-name 10.238.85.154
./target/release/dpe benchmark --compare \
  --connect 10.238.85.154:4711 \
  --pair-token "$(cat /path/to/redmi-pairing.token)" \
  --tls-ca /path/to/node-cert.pem --tls-name 10.238.85.154
```

The token must be conveyed out of band and kept private. The native agent has a 512 MiB workload memory ceiling by default, bounds task sizes, accepts one typed task at a time, and reports the actual available memory in its manifest. There is no GPU backend, no arbitrary-command endpoint, and no claim of cancellation while C++ is executing: `stop` terminates the node between requests. Android/Termux may still stop a background process; keep Termux active or use its user-granted wake-lock facilities according to its documentation.

Verified here: the Termux target compiled on the workstation and interoperated with `dpe` over a loopback TLS 1.3 session, including capability exchange, HMAC pairing, checksum validation, and comparative benchmark. That binary is x86_64 and is not an ARM64 deliverable. The physical Redmi has confirmed USB tether connectivity at `10.238.85.154`, but no native DCE listener is currently active on port 4711, so this workspace cannot truthfully report a physical task or ARM64 binary build. Compile directly in its prepared Termux environment with the installer above to produce the real `aarch64` executable.
