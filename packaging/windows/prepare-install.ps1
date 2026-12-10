# Best-effort resource preparation run by the HorizonCraft VR installer.
# First choice is the device flow (horizon-prepare device, as on Android):
# download the pinned Minecraft 26.3 files straight from Mojang (SHA-1
# checked against research-lock.json) and unpack them with
# horizon-derived.zip from this fork's latest Windows release — no Java
# runtime and no launcher install needed on this machine. If that fails
# (offline, link moved), fall back to preparing from the player's own
# Minecraft install with Java (mirrors upstream `horizon-prepare vr-pack`:
# fetch the pinned server jar, then --prepare).
# Always exits 0: machines without Minecraft 26.3 or without the pinned
# Java runtime still get a successful install; PLAY.txt documents the
# manual step.
param(
    [string]$AppDir = $PSScriptRoot,
    [string]$ResourcesDir = ""
)
$ErrorActionPreference = "Continue"

if (-not $ResourcesDir) { $ResourcesDir = Join-Path $AppDir "resources" }
$prepare = Join-Path $AppDir "horizon-prepare.exe"
if (-not (Test-Path $prepare)) {
    Write-Host "error: horizon-prepare.exe not found in $AppDir"
    exit 0
}

try {
    $derivedUrl = "https://github.com/PcRoGamer/HorizonCraft-VR/releases/latest/download/horizon-derived.zip"
    Write-Host "Preparing Horizon resources: downloading the pinned game files from Mojang and the derived pack..."
    Write-Host "(about 700 MB; no Java or Minecraft install needed)"
    & $prepare device --root $AppDir --output $ResourcesDir --derived $derivedUrl
    if ($LASTEXITCODE -eq 0) {
        Write-Host "Done: resources prepared in $ResourcesDir"
        exit 0
    }
    Write-Host "error: device preparation did not finish (exit $LASTEXITCODE); trying your Minecraft install instead..."
}
catch {
    Write-Host "error: device preparation skipped: $_; trying your Minecraft install instead..."
}

try {
    $lockPath = Join-Path $AppDir "research-lock.json"
    if (-not (Test-Path $lockPath)) { Write-Host "error: research-lock.json not found in $AppDir"; exit 0 }

    $lock = Get-Content $lockPath -Raw | ConvertFrom-Json
    $sha1 = $lock.minecraft.server_sha1
    if (-not $sha1) { Write-Host "error: research-lock.json has no minecraft.server_sha1"; exit 0 }

    $jar = Join-Path $AppDir "server.jar"
    $have = $false
    if (Test-Path $jar) {
        $have = (Get-FileHash $jar -Algorithm SHA1).Hash.ToLowerInvariant() -eq $sha1.ToLowerInvariant()
    }
    if (-not $have) {
        $url = "https://piston-data.mojang.com/v1/objects/$sha1/server.jar"
        $partial = "$jar.part"
        Write-Host "Downloading the pinned Minecraft server jar from Mojang ($url)"
        & curl.exe -fL --retry 3 -o $partial $url
        if ($LASTEXITCODE -ne 0) {
            Write-Host "error: could not download the server jar; skipping preparation (see PLAY.txt)"
            Remove-Item $partial -ErrorAction SilentlyContinue
            exit 0
        }
        Move-Item -Force $partial $jar
    }

    Write-Host "Preparing Horizon resources into $ResourcesDir"
    & $prepare --prepare --server-jar $jar --root $AppDir --output $ResourcesDir
    if ($LASTEXITCODE -ne 0) {
        Write-Host "error: preparation did not finish (Minecraft 26.3 played once from the official launcher, and its Java runtime, are required). Re-run later with: horizon-prepare.exe --prepare --server-jar server.jar --root . --output resources"
    }
}
catch {
    Write-Host "error: preparation skipped: $_"
}
exit 0
