#!/usr/bin/env python3
"""Assemble a launcher-layout Minecraft folder from Mojang's public CDN.

For CI (and local testing) to run horizon-prepare without a player's
launcher install: downloads the pinned version JSON, client JAR, client
libraries, the wanted asset objects and the server JAR for the version
research-lock.json pins, verifying every SHA-1. Layout produced:

    <dir>/versions/<v>/<v>.json, <v>.jar
    <dir>/libraries/<artifact paths from the version JSON>
    <dir>/assets/indexes/<index id>.json, assets/objects/<aa>/<hash>

Existing files with the right SHA-1 are kept, so reruns are cheap.
"""

import argparse
import concurrent.futures
import hashlib
import json
import sys
import urllib.request
from pathlib import Path

UA = {"User-Agent": "Horizon-CI-Prepare/1"}

# The asset entries a prepared folder copies (kept in step with
# android_setup.rs wanted_asset): sounds, fonts, languages, the built-in
# packs and the title panoramas.
def wanted_asset(name: str) -> bool:
    return (
        name == "pack.mcmeta"
        or name == "minecraft/sounds.json"
        or name.startswith("minecraft/sounds/")
        or name.startswith("minecraft/font/")
        or name.startswith("minecraft/lang/")
        or name.startswith("minecraft/resourcepacks/")
        or name.startswith("minecraft/textures/gui/title/background/panorama_")
    )


def sha1_of(path: Path) -> str:
    h = hashlib.sha1()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def fetch(url: str) -> bytes:
    req = urllib.request.Request(url, headers=UA)
    with urllib.request.urlopen(req) as r:
        return r.read()


def download(url: str, target: Path, sha1: str | None, size: int | None) -> str:
    target.parent.mkdir(parents=True, exist_ok=True)
    if target.is_file() and (sha1 is None or sha1_of(target) == sha1):
        return "kept"
    part = target.with_suffix(target.suffix + ".part")
    data = fetch(url)
    if size is not None and len(data) != size:
        raise SystemExit(f"{url}: {len(data)} bytes, expected {size}")
    if sha1 is not None and hashlib.sha1(data).hexdigest() != sha1:
        raise SystemExit(f"{url}: SHA-1 mismatch")
    part.write_bytes(data)
    part.replace(target)
    return "got"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--dir", required=True, help="output Minecraft folder")
    ap.add_argument("--lock", default="research-lock.json")
    ap.add_argument("--server-jar", help="also download the pinned server JAR here")
    ap.add_argument("--assets", choices=["wanted", "none"], default="wanted")
    args = ap.parse_args()

    lock = json.loads(Path(args.lock).read_text(encoding="utf-8"))["minecraft"]
    version = lock["version"]
    out = Path(args.dir)
    accepted = [lock.get("manifest_sha1", "")] + list(lock.get("accepted_manifest_sha1") or [])

    version_json = None
    for sha in accepted:
        url = f"https://piston-meta.mojang.com/v1/packages/{sha}/{version}.json"
        try:
            data = fetch(url)
        except Exception:
            continue
        if hashlib.sha1(data).hexdigest() == sha:
            version_json = data
            break
    if version_json is None:
        manifest = json.loads(fetch("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"))
        entry = next((v for v in manifest["versions"] if v["id"] == version), None)
        if entry is None:
            raise SystemExit(f"Mojang lists no {version}")
        data = fetch(entry["url"])
        if hashlib.sha1(data).hexdigest() != entry["sha1"]:
            raise SystemExit("version JSON SHA-1 mismatch (manifest fallback)")
        version_json = data
    doc = json.loads(version_json)

    vdir = out / "versions" / version
    (vdir / f"{version}.json").parent.mkdir(parents=True, exist_ok=True)
    (vdir / f"{version}.json").write_bytes(version_json)
    client = doc["downloads"]["client"]
    if client["sha1"] != lock["client_sha1"]:
        raise SystemExit("Mojang's client JAR is not the pinned one")
    print("client:", download(client["url"], vdir / f"{version}.jar", client["sha1"], client.get("size")))

    libs = []
    for lib in doc.get("libraries", []):
        art = (lib.get("downloads") or {}).get("artifact")
        if art and art.get("url") and art.get("path"):
            libs.append((art["url"], out / "libraries" / art["path"], art.get("sha1"), art.get("size")))
    counts = {"kept": 0, "got": 0}
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as ex:
        for r in ex.map(lambda t: download(*t), libs):
            counts[r] += 1
    print(f"libraries: {counts['got']} downloaded, {counts['kept']} kept, {len(libs)} total")

    if args.assets == "wanted":
        info = doc["assetIndex"]
        index_path = out / "assets" / "indexes" / f"{info['id']}.json"
        print("asset index:", download(info["url"], index_path, info["sha1"], info.get("size")))
        index = json.loads(index_path.read_text(encoding="utf-8"))
        jobs = []
        for name, obj in sorted(index.get("objects", {}).items()):
            if wanted_asset(name):
                h = obj["hash"]
                jobs.append((
                    f"https://resources.download.minecraft.net/{h[:2]}/{h}",
                    out / "assets" / "objects" / h[:2] / h,
                    h,
                    obj.get("size"),
                ))
        counts = {"kept": 0, "got": 0}
        with concurrent.futures.ThreadPoolExecutor(max_workers=8) as ex:
            for r in ex.map(lambda t: download(*t), jobs):
                counts[r] += 1
        print(f"asset objects: {counts['got']} downloaded, {counts['kept']} kept, {len(jobs)} wanted")

    if args.server_jar:
        sha = lock["server_sha1"]
        url = f"https://piston-data.mojang.com/v1/objects/{sha}/server.jar"
        print("server jar:", download(url, Path(args.server_jar), sha, None))
    print(f"assembled {version} into {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
