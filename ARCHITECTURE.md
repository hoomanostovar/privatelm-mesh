# PrivateLM-Mesh architecture

## Inference

The device that opens a GGUF coordinates the inference session. On desktop, the Flutter app starts a local `llama-server` process and supplies the selected RPC endpoints. llama.cpp decides the actual placement. On supported mobile builds, the Flutter plugin configures the native llama.cpp runtime directly.

The app estimates how much memory a model and its buffers will need and uses that estimate to select workers. The desktop dashboard shows this planned split. Available memory, model architecture, runtime versions, and network quality all affect whether a load succeeds and how fast it runs.

## Discovery and model transfer

| Port | Protocol | Purpose |
| --- | --- | --- |
| 50051 | TCP, loopback | The app's desktop llama.cpp server |
| 50052 | TCP | RPC worker |
| 50053 | UDP | Flutter mesh discovery |
| 50054 | TCP | Flutter mesh status, coordination and model transfer |
| 50053 | TCP, loopback | Rust daemon control API |

The Flutter app offers LAN discovery and manual pairing. The Rust daemon separately advertises its workers using mDNS. The daemon can also discover other daemon workers and return a plan estimate via its control API. It does not start a model server.

Model Sync copies a GGUF file to another device. This is separate from sharing model layers during inference. The transferring device needs disk space for the copy, and a receiving device that loads the full file needs enough memory to run it.

RPC, discovery and the mesh HTTP endpoints are intended for trusted networks. A TCP probe checks that a connection can be opened. Protocol compatibility and memory allocation are checked during the load.
