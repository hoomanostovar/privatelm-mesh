# PrivateLM-Mesh Daemon (`privatelm-mesh-daemon`)

A Rust daemon for advertising and supervising a local `ggml-rpc-server` worker on Windows, macOS, and Linux. The Flutter application has a separate mobile worker implementation.

---

## Capabilities

1. **Lightweight Headless Worker Node:**
   - Runs in the background as a system service or terminal command.
   - Consumes `< 10 MB` of idle RAM.
   - Starts `rpc-server` and reports the worker as ready only after its TCP port accepts connections.
   - Uses the accelerator backends compiled into the supplied `rpc-server` binary; `--backend` is currently a reported preference, not a backend selector.
2. **Zero-Configuration LAN Discovery:**
   - Automatically announces node availability on local Wi-Fi or Ethernet via mDNS (`_privatelm._tcp`).
   - Automatically discovers other participating nodes on the local network.
3. **Hardware Benchmarking & Telemetry:**
   - Measures multi-threaded host-memory bandwidth. This is informational and is not a token-speed measurement.
4. **Local REST Control API:**
   - Exposes `127.0.0.1:50053` for status, worker start/stop, peer listing, and a capacity-based layer allocation estimate.
   - This API does not launch model inference. The desktop Flutter client connects `llama-server` to selected RPC peers itself.

---

## Installation & Build

### Prerequisites
- [Rust & Cargo](https://rustup.rs/) (edition 2021+)
- A recent `llama.cpp` build with `GGML_RPC` enabled and its `rpc-server` executable. Build it with the accelerator backends you want the worker to expose.
- CMake & a C++ compiler if building `llama.cpp` / `rpc-server` from source.

### Build Release Binary
```bash
cd crates/privatelm-mesh-daemon
cargo build --release
```
The compiled binary will be located at:
`target/release/privatelm-mesh-daemon` (or `.exe` on Windows).

---

## Usage

### 1. Run as a Worker Node (Default)
Lends this computer's GPU/RAM to any coordinator on the network:
```bash
privatelm-mesh-daemon --role worker --port 50052 --rpc-server "C:\\llama.cpp\\build\\bin\\rpc-server.exe"
```
If `rpc-server` is on `PATH`, `--rpc-server` can be omitted. Worker startup fails with an explicit error if the executable is missing or does not bind to the requested port. RPC is an experimental, unauthenticated protocol; only expose it to trusted networks.

### 2. Run as a Coordinator
Discovers available worker advertisements (inference is started by the Flutter client):
```bash
privatelm-mesh-daemon --role coordinator
```

### 3. CLI Options
```
  -r, --role <ROLE>          [worker | coordinator | dual] [default: worker]
  -p, --port <PORT>          Listening port for RPC server [default: 50052]
      --control-port <PORT>  Listening port for control API [default: 50053]
  -t, --threads <THREADS>    CPU compute threads [default: 4]
  -b, --backend <BACKEND>    Compute accelerator (cuda, metal, rocm, vulkan, cpu) [default: auto]
  -n, --name <NAME>          Friendly display name (defaults to system hostname)
      --cache-dir <DIR>      Model weight cache directory [default: ./cluster_cache]
      --rpc-server <PATH>    Path to llama.cpp rpc-server (or PRIVATELM_RPC_SERVER)
  -v, --verbose              Enable debug logging
```

---

## Running as a Background Daemon

### Windows (PowerShell as Administrator)
```powershell
New-Service -Name "PrivateLMMesh" -BinaryPathName "C:\Path\To\privatelm-mesh-daemon.exe --role worker" -StartupType Automatic
Start-Service "PrivateLMMesh"
```

### Linux (Systemd Service)
Create `/etc/systemd/system/privatelm-mesh.service`:
```ini
[Unit]
Description=PrivateLM-Mesh Worker Node
After=network.target

[Service]
ExecStart=/usr/local/bin/privatelm-mesh-daemon --role worker --backend auto
Restart=always
User=nobody

[Install]
WantedBy=multi-user.target
```
Enable and start:
```bash
sudo systemctl daemon-reload
sudo systemctl enable --now privatelm-mesh
```

### macOS (LaunchAgent)
Create `~/Library/LaunchAgents/com.privatelm.mesh.plist` with `ProgramArguments` pointing to the binary, then run:
```bash
launchctl load ~/Library/LaunchAgents/com.privatelm.mesh.plist
```

