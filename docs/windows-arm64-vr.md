# Windows on ARM64 & Virtual Desktop (VDXR)

This fork extends **HorizonCraft VR** (`crates/horizon-xr`, `crates/horizon-client-render`, and `crates/horizon-client`) to run natively on **Windows on ARM64** (`aarch64-pc-windows-msvc`) and **Windows x64** with **Virtual Desktop (VDXR)** or any Vulkan-capable OpenXR runtime.

## Requirements

- **OS:** Windows 11 on ARM (e.g., Snapdragon X Elite / X Plus) or Windows 10/11 x64
- **OpenXR Runtime:** Virtual Desktop Streamer with **OpenXR Runtime** set to **VDXR** (or SteamVR / Oculus OpenXR)
- **OpenXR Loader:** `openxr_loader.dll` (ARM64 for Windows on ARM, x64 for x64) placed next to `horizon-client.exe`, on `PATH`, or pointed to via `HORIZON_OPENXR_LOADER`
- **Minecraft: Java Edition** account (same as standalone Quest). The
  one-click installer needs no local Minecraft or Java install: its final
  step runs `horizon-prepare device`, which downloads the pinned 26.3 files
  from Mojang (SHA-1 checked) and unpacks them with `horizon-derived.zip`
  from the release — the same split as Android's first-run setup.

## Building from source (Windows on ARM64)

Install stable Rust, the `aarch64-pc-windows-msvc` target, Visual Studio C++ Build Tools for ARM64, the Windows SDK (ARM64), and LLVM/Clang (`clang.exe` on `PATH` for `ring`):

```powershell
rustup target add aarch64-pc-windows-msvc
cargo build --release --locked --target aarch64-pc-windows-msvc `
  -p horizon-client -p horizon-client-lib --bin horizon-client --bin horizon-ctl `
  -p horizon-prepare --bin horizon-prepare -p horizon-server --bin horizon-server
```

The output binary is at `target/aarch64-pc-windows-msvc/release/horizon-client.exe`.

## Running with Virtual Desktop (VDXR)

1. Open **Virtual Desktop Streamer** on Windows and set **OpenXR Runtime** to **VDXR**.
2. Connect your Quest headset to your PC via Virtual Desktop.
3. Place the ARM64 `openxr_loader.dll` next to `horizon-client.exe` (or set `HORIZON_OPENXR_LOADER=C:\path\to\openxr_loader.dll`).
4. Launch `horizon-client.exe`.

When an OpenXR headset is detected, `horizon-client` automatically selects Vulkan (even when `Graphics API: Auto` defaults to DX12 on Windows ARM64), opens the OpenXR session, and streams stereo frames to Virtual Desktop. If no headset is connected, it falls back to flat desktop mode.

## Environment variables

| Variable | Description |
|---|---|
| `HORIZON_XR=0` | Force flat desktop mode even when Virtual Desktop / OpenXR is connected |
| `HORIZON_OPENXR_LOADER` | Explicit path to `openxr_loader.dll` |
| `HORIZON_XR_SCALE` | Render resolution scale (`0.4`–`1.4`, default `0.8`) |
| `HORIZON_XR_MSAA` | Set to `0` or `off` to disable 4x MSAA |
| `HORIZON_XR_SPACEWARP` | Set to `0` to disable `XR_FB_space_warp` if offered |
| `HORIZON_XR_CONTROLS` | Controller remapping string (e.g. `sticks=swap,snap=45`) |
