# Windows installer packaging

`HorizonCraft.iss` builds the one-click `HorizonCraft-VR-Setup-<arch>.exe`
installers published on this fork's GitHub Releases. CI
(`.github/workflows/windows-arm64-vr.yml`) compiles them; this page is the
contract between the staging layout and the script.

## Install behavior

- Per-user, no UAC: everything goes to `%LOCALAPPDATA%\HorizonCraft-VR\`
  (`PrivilegesRequired=lowest`). Silent installs work: `HorizonCraft-VR-Setup-x64.exe /VERYSILENT`.
- Desktop and Start Menu shortcuts (**HorizonCraft VR**) launch
  `horizon-client.exe` directly — no launcher, no console, no account prompt
  (the client uses `--name`-less offline identity via `horizon-player.txt`
  in the game dir) — with:
  - `--resources "%LOCALAPPDATA%\HorizonCraft-VR\resources"`
  - `--game-dir "%LOCALAPPDATA%\HorizonCraft-VR\game"`
  - working directory `%LOCALAPPDATA%\HorizonCraft-VR\`, so a bundled
    arch-matched `openxr_loader.dll` loads immediately.
- As the final step the installer runs `prepare-install.ps1`, which first
  runs `horizon-prepare.exe device` — the Android first-run flow: download
  the pinned Minecraft 26.3 files straight from Mojang (every SHA-1 checked
  against `research-lock.json`, ~700 MB) and unpack them with
  `horizon-derived.zip` from this fork's latest Windows release. **No Java
  runtime and no launcher install needed.** If that fails, it falls back to
  fetching the pinned server jar and running `--prepare` against your own
  Minecraft install (which then needs Minecraft 26.3 played once from the
  official launcher plus the Java runtime `research-lock.json` pins).
  Either way it is **best-effort**: preparation problems never fail the
  install, and `PLAY.txt` explains the manual step. Nothing of Mojang's is
  redistributed by the installer itself; the derived pack is published as a
  release asset like the Android builds' `HORIZON_DERIVED_URL` pack.
- Upgrades overwrite only program files; `resources\` and `game\` (saves,
  options) are preserved and also kept on uninstall.

## Staging layout (CI contract)

`iscc /DArch=<x64|arm64> /DSourceDir=<staging> /DOutputDir=<out> packaging\windows\HorizonCraft.iss`

`<staging>` must contain exactly:

| File | From |
|---|---|
| `horizon-client.exe`, `horizon-ctl.exe`, `horizon-prepare.exe`, `horizon-server.exe` | `cargo build --release --target <triple>` |
| `openxr_loader.dll` | Khronos `openxr_loader_windows-1.1.65.zip` (arch-matched) |
| `research-lock.json` | repo root |
| `PLAY.txt` | `packaging/PLAY.txt` |
| `README-WINDOWS-VR.md` | `docs/windows-arm64-vr.md` |

Output: `HorizonCraft-VR-Setup-x64.exe` / `HorizonCraft-VR-Setup-arm64.exe`.
`prepare-install.ps1` is taken from this folder (sibling of the `.iss`), not
from staging.
