# Best-effort resource preparation run by the HorizonCraft VR installer.
# Mirrors upstream `horizon-prepare vr-pack` (crates/horizon-prepare/src/vr_pack.rs):
# fetch the pinned Minecraft server jar from Mojang (SHA-1 checked by the
# preparation itself), then run horizon-prepare against the officially
# installed Minecraft 26.3. Always exits 0: machines without Minecraft 26.3
# played once via the official launcher, or without the pinned Java runtime,
# still get a successful install; PLAY.txt documents the manual step.
param(
    [string]$AppDir = $PSScriptRoot,
    [string]$ResourcesDir = ""
)
$ErrorActionPreference = "Continue"

try {
    if (-not $ResourcesDir) { $ResourcesDir = Join-Path $AppDir "resources" }
    $lockPath = Join-Path $AppDir "research-lock.json"
    $prepare = Join-Path $AppDir "horizon-prepare.exe"
    if (-not (Test-Path $lockPath)) { Write-Host "error: research-lock.json not found in $AppDir"; exit 0 }
    if (-not (Test-Path $prepare)) { Write-Host "error: horizon-prepare.exe not found in $AppDir"; exit 0 }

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
