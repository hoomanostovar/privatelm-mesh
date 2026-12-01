# PrivateLM-Mesh

PrivateLM-Mesh is a Flutter app for running GGUF models on your own devices. You can run a model on one computer or use llama.cpp RPC workers to share the load across devices on a trusted network.

## Get started

1. See [GitHub Releases](https://github.com/hoomanostovar/privatelm-mesh/releases) for published downloads. The assets listed on each release are the builds available for that version.
2. On the device that will run inference, open **Mesh Network** and choose **Unified Mesh Pool**. On a device you want to use as a worker, choose **Passive Worker**.
3. Pair a worker and check its connection in Mesh Network. Then select a GGUF model in **Models** and load it on the device coordinating inference.

A successful connection check means the worker's port responded. It does not confirm that the model fits or that both devices run compatible versions of llama.cpp. The placement view is an estimate. For a first run, start with a small GGUF and one worker.

RPC splits a single model across devices. The app does not currently distribute separate chat requests across copies of a model. LiteRT models use Android's on-device runtime instead of the RPC pool.

Use RPC and the app's mesh ports only on a trusted network. The RPC protocol does not authenticate peers.

## Build from source

Use a Flutter SDK with the desktop or Android toolchain installed. The [build workflow](.github/workflows/build-and-release.yml) shows how the repository builds and packages its targets.

### Windows

Install the Visual Studio C++ desktop workload, CMake, and NuGet. Run these commands from the repository root:

```powershell
flutter pub get
flutter build windows --release
.\scripts\build_desktop_engine.ps1
Copy-Item bin\* build\windows\x64\runner\Release\ -Force
```

This stages the Flutter app and desktop engine together in `build/windows/x64/runner/Release/`. Run the app from that directory with its DLLs and data files. For an NVIDIA build, pass `-Cuda` to the engine script and install a compatible CUDA toolkit.

### Android

Install the Android SDK, NDK, and a JDK. Configure release signing using [android/key.properties.example](android/key.properties.example). The Android app also builds a Stable Diffusion plugin. If its native source directory is empty, fetch the revision used by CI before building:

```powershell
$sd = 'local_plugins/sd_flutter_android/android/src/main/cpp/stable-diffusion.cpp'
git clone https://github.com/leejet/stable-diffusion.cpp.git $sd
git -C $sd checkout 90e87bc846f17059771efb8aaa31e9ef0cab6f78
git -C $sd submodule update --init --recursive
```

```powershell
flutter pub get
flutter build apk --release
```

The APK is written to `build/app/outputs/flutter-apk/app-release.apk`. For a private test build without a release key, the Gradle configuration accepts `PRIVATELM_ALLOW_DEBUG_RELEASE_SIGNING=true`. A debug-signed APK needs the same signing key as an existing installation to update it in place.

The Android Vulkan build needs host shader tools, which the Linux CI job installs. For a build without the llama.cpp Vulkan backend, set `PRIVATELM_ANDROID_VULKAN=false` before building. ARM64 builds still include CPU inference and RPC in that configuration.

## Project notes

- [Architecture and network ports](ARCHITECTURE.md)
- [Build and run the headless Rust daemon](crates/privatelm-mesh-daemon/README.md)
- [MIT license](LICENSE)
