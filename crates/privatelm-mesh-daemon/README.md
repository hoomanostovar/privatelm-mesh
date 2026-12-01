# PrivateLM-Mesh daemon

The Rust daemon starts and supervises a llama.cpp RPC worker. It can advertise the worker over mDNS and discover other daemon workers. Use a llama.cpp build with `GGML_RPC` enabled, and use matching versions of the coordinator and worker engines where possible.

## Build and start

```text
cd crates/privatelm-mesh-daemon
cargo build --release
```

The executable is in `target/release/`. On Windows, start it from PowerShell:

```powershell
.\target\release\privatelm-mesh-daemon.exe --role worker --rpc-server C:\llama.cpp\bin\rpc-server.exe
```

The path may also point to `ggml-rpc-server.exe`, depending on the engine build. The daemon searches for the worker executable when no path is supplied. `PRIVATELM_RPC_SERVER` sets the same option through the environment.

Use `--role coordinator` for discovery without starting a worker or `--role dual` to run a worker and browse for peers. Run the daemon with `--help` for the available settings. The worker's accelerator comes from the supplied RPC executable. The daemon's backend option is advertised as metadata.

## Local API

The control API uses loopback TCP port 50053 by default.

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/status` | Read the local worker's status |
| GET | `/workers` | List discovered daemon workers |
| POST | `/worker/start` | Start the local worker |
| POST | `/worker/stop` | Stop the local worker |
| POST | `/plan` | Estimate layer placement from supplied capacity data |

The planner returns an estimate and does not launch inference. The RPC worker listens on TCP port 50052 by default. Keep it on a trusted network.
