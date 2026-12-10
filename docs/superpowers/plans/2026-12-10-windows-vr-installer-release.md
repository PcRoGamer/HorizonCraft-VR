# Windows VR Installer & Release — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Publish friction-free one-click Windows installers (`HorizonCraft-VR-Setup-x64.exe`, `HorizonCraft-VR-Setup-arm64.exe`) from the PcRoGamer fork's GitHub Releases, from the Windows x64 + Windows ARM64 / Virtual Desktop (VDXR/OpenXR) patch tree supplied as `HorizonCraft-VR-windows-arm64-vd.zip`.

**Architecture:** Fork `Boboetto/HorizonCraft-VR` (`vr` kept as default), commit the zip tree's real diff on `vr`, add an Inno Setup script under `packaging/windows/` parameterized by architecture, and extend `.github/workflows/windows-arm64-vr.yml` to build both arches, fetch the pinned Khronos OpenXR loader, compile installers, and publish/update a GitHub Release.

**Tech Stack:** Rust (cargo, `x86_64-pc-windows-msvc` + `aarch64-pc-windows-msvc`), Inno Setup (`iscc`, installed in CI), Khronos OpenXR loader (`openxr_loader_windows-1.1.65.zip`), GitHub Actions (`windows-latest`, `windows-11-vs2026-arm`), `gh` CLI.

**Spec:** User request `gemini-code-1796902551332.md` (design approved in chat 2026-12-10).

## Global Constraints

- `gh` account: `PcRoGamer` (verified logged in, scopes `repo` + `workflow`).
- Fork `PcRoGamer/HorizonCraft-VR`, branch `vr` (upstream default), base `61ecb8dddf`.
- No `.patch` file was provided; the zip is a full post-patch tree (5,774 files). Apply by committing its real diff vs upstream `vr`: verified 11 modified + 2 added files, everything else is CRLF/LF only.
- Never commit Mojang files (`tools/check_public_tree.py`); `.githooks` enforced via `core.hooksPath`.
- Install target `%LOCALAPPDATA%\HorizonCraft-VR\`, per-user, no UAC (`PrivilegesRequired=lowest`).
- Shortcuts: Desktop + Start Menu, `--resources "%LOCALAPPDATA%\HorizonCraft-VR\resources"` and `--game-dir "%LOCALAPPDATA%\HorizonCraft-VR\game"`, working dir = install dir.
- `horizon-prepare` needs the user's own Minecraft 26.3 (played once via the official launcher) + pinned Java; the installer's prepare step is best-effort and must not fail the install.
- Release assets: `HorizonCraft-VR-Setup-x64.exe`, `HorizonCraft-VR-Setup-arm64.exe`, `HorizonCraft-VR-windows-x64.zip`, `HorizonCraft-VR-windows-arm64.zip`. `fail-fast: false`; x64 publishes even if arm64 fails.

## Review Focus

- Installer run on a machine without Minecraft 26.3/Java: install still completes; prepare failure is non-fatal and visible in the log.
- Wrong-arch `openxr_loader.dll` next to `horizon-client.exe`: CI stages the arch-matched loader and the PE check runs on staged exes.
- Release job racing/duplicating on re-runs: update the existing `latest-windows-vr` release instead of creating duplicates; clobber assets.
- Inno silent install (`/VERYSILENT`) must not block on the prepare step or any prompt.
- Upgrading: reinstalling over an existing `%LOCALAPPDATA%\HorizonCraft-VR\game`/`resources` must not wipe saves.

---

### Task 1: Apply the supplied patch tree onto fork `vr`

**Files:**
- Modify: `crates/horizon-client-render/src/gfx.rs`, `crates/horizon-client/src/game.rs`, `crates/horizon-client/src/game/android_input.rs`, `crates/horizon-client/src/game/chat.rs`, `crates/horizon-client/src/game/creatures.rs`, `crates/horizon-client/src/game/options.rs`, `crates/horizon-client/src/game/pad.rs`, `crates/horizon-client/src/game/remote.rs`, `crates/horizon-client/src/game/render_tick.rs`, `crates/horizon-xr/Cargo.toml`, `crates/horizon-xr/src/lib.rs`
- Create: `.github/workflows/windows-arm64-vr.yml`, `docs/windows-arm64-vr.md`

**Interfaces:**
- Consumes: zip tree at `C:\Users\Admin\AppData\Local\Temp\opencode\hc-vr-work\HorizonCraft-VR-windows-arm64-vd`
- Produces: fork `vr` commit with the patch; exact filenames Task 3 modifies.

- [ ] Step 1: Reset EOL-only overlay noise (`git checkout -- .`), copy only the 11 modified + 2 added files from the zip tree.
- [ ] Step 2: Verify `git status --porcelain` lists exactly those 13 files; skim `git diff HEAD -- crates/horizon-xr/src/lib.rs`.
- [ ] Step 3: Run `python tools/check_public_tree.py` — Expected: exit 0 (no Mojang files).
- [ ] Step 4: Stage, commit `Windows ARM64 + Virtual Desktop (VDXR/OpenXR): apply supplied patch tree` with agent `Co-Authored-By:` trailer (repo AGENTS.md).

### Task 2: Inno Setup packaging (`packaging/windows/`)

**Files:**
- Create: `packaging/windows/HorizonCraft.iss`, `packaging/windows/README.md`

**Interfaces:**
- Consumes: CI staging dir `dist/horizoncraft-vr-windows-<arch>/` containing `horizon-client.exe`, `horizon-ctl.exe`, `horizon-prepare.exe`, `horizon-server.exe`, `openxr_loader.dll`, `research-lock.json`, `PLAY.txt`.
- Produces: `HorizonCraft-VR-Setup-<arch>.exe` compiled via `iscc /DArch=x64|arm64 /DSourceDir=<staging>`.

- [ ] Step 1: Write `.iss` — per-user install to `{localappdata}\HorizonCraft-VR`, arch-parameterized (`Arch` define selects output name + `ArchitecturesInstallIn64BitMode`/`ArchitecturesAllowed`), Desktop+StartMenu shortcuts with `--resources`/`--game-dir` args and `WorkingDir: {app}`, `[Run]` best-effort `horizon-prepare.exe --prepare --output "{localappdata}\HorizonCraft-VR\resources"` (and `--root "{app}"`), create `game`/`resources` dirs, preserve existing data on upgrade (`notiffer` on dirs via `Dirs` + only-if-missing files skipped by Inno default file overwrite for data dirs excluded from `[Files]`).
- [ ] Step 2: Static-verify required strings (`PrivilegesRequired=lowest`, shortcut params, prepare run) present; document staging layout in `packaging/windows/README.md`.
- [ ] Step 3: Commit `packaging/windows: Inno Setup one-click installer (per-user, x64/ARM64)`.

### Task 3: CI workflow — OpenXR loader, installer compile, Release publishing, README links

**Files:**
- Modify: `.github/workflows/windows-arm64-vr.yml`, `README.md` (top download block)

**Interfaces:**
- Consumes: Task 2 `.iss`; Task 1 workflow as base (matrix already `fail-fast: false`, PE checks via `tools/check_pe_arch.py` + `tools/check_imports.py`).
- Produces: Release (tag `latest-windows-vr`) assets named in Global Constraints; README links to `https://github.com/PcRoGamer/HorizonCraft-VR/releases/latest`.

- [ ] Step 1: Add `permissions: contents: write`; triggers `push: branches [vr, windows-arm64-vd], tags [v*]`, `pull_request`, `workflow_dispatch` (keep existing).
- [ ] Step 2: Download pinned `openxr_loader_windows-1.1.65.zip` from `KhronosGroup/OpenXR-SDK-Source` release `release-1.1.65`; extract arch-matched `openxr_loader.dll` into staging (verify zip internal paths in CI step output; fail loudly if missing).
- [ ] Step 3: Stage `research-lock.json` + `packaging/PLAY.txt` into staging; build portable zip; install Inno Setup in CI (`choco install innosetup` or downloaded official installer — whichever the runner supports, fallback documented in workflow comments); compile `HorizonCraft-VR-Setup-<arch>.exe` with `iscc`.
- [ ] Step 4: Add `release` job (`needs: build-windows`, `if: always()` + at least one arch succeeded, `fail-fast: false` matrix already set): download artifacts, publish/update `latest-windows-vr` release with `gh release create/upload --clobber` (or softprops action), only on non-PR events.
- [ ] Step 5: README top: Windows x64 / ARM64 download links to the fork's `releases/latest`.
- [ ] Step 6: Verify: YAML parses (`python -c yaml.safe_load`), asset names exact; commit.

### Task 4: Push, watch CI, fix to green, verify Release, report URLs

- [ ] Step 1: Push `vr` to fork; `gh run watch` / `gh run view --log-failed` on failure; fix locally with systematic debugging, push, re-run until green.
- [ ] Step 2: Verify release assets exist with expected names/sizes via `gh release view latest-windows-vr`.
- [ ] Step 3: Offline-launch evidence: confirm from built artifact + code (`--name`/`horizon-player.txt` in `crates/horizon-client/src/game.rs`, `offline_name.rs`) that no account gate exists on the client path; note runtime GUI launch needs a headset/Windows desktop session (CI PE/import checks + `--help` smoke if added).
- [ ] Step 4: Report direct download URLs for both Setup exes.

## Adoption addendum (2026-12-11): Android-style device preparation

Goal: Windows install needs no pre-installed Minecraft and no Java on the
user device — Mojang files download at install time, exporter outputs come
from a CI-built derived pack (the Android first-run split).

- [x] `horizon-prepare device` subcommand: Mojang downloads (SHA-1 vs lock,
  resumable via curl as in vr-pack), `device::from_client_jar` unpack,
  derived-zip unpack with path-escape refusal; unit tests.
- [x] `tools/assemble_minecraft.py`: launcher-layout Mojang folder
  (version JSON, client JAR, libraries, wanted assets, server JAR).
- [x] CI `derived-pack` job: assemble + JDK 25 + `vr-pack` ->
  `horizon-derived.zip` release asset (continue-on-error; installers fall
  back to Java preparation without it).
- [x] `prepare-install.ps1`: device mode first (derived pack from
  `releases/latest`), Java `--prepare` fallback; still always exits 0.
- [x] On-device verification (Snapdragon X Elite): assembled Mojang
  layout, vr-pack derived zip (35 files, 4.2 MB), `device` run into a
  fresh root (28,169 files), headless + windowed client launch on the
  produced resources (Adreno X1-85 DX12, first frame presented).
