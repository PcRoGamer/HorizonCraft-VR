//! The part of preparation that needs no Java: everything read straight out of the pinned client
//! JAR. Used on a device (Android's first-run download), where there is no JVM; the files are the
//! same bytes `prepare` writes for them.
use crate::*;

/// The files and folders [`from_client_jar`] writes, relative to the resources folder. Everything
/// else a prepared folder holds comes from the vanilla exporters (Java).
pub const JAR_OUTPUTS: &[&str] = &[
    "assets",
    "data",
    "pack.png",
    "block-tags.json",
    "damage-types.json",
    "damage-tags.json",
    "worldgen/structure",
    "worldgen/noises.json",
    "worldgen/densities.json",
    "worldgen/rules.json",
    "worldgen/conditions.json",
    "worldgen/settings.json",
    "worldgen/carvers.json",
    "worldgen/biomes.json",
    "worldgen/world_presets.json",
    "worldgen/features.json",
    "worldgen/placed_features.json",
    "worldgen/state_providers.json",
    "worldgen/biome_tags.json",
    "worldgen/feature_tags.json",
    "worldgen/block_tags.json",
    "worldgen/fluid_tags.json",
    "worldgen/processor_lists.json",
    "worldgen/template_pools.json",
    "worldgen/structures.json",
    "worldgen/structure_sets.json",
];

/// Writes the client JAR's assets, data and `pack.png`, the block and damage tag bundles and the
/// world generator's JSON bundles and structure templates into `root`. Returns the number of
/// resource files (the manifest's `resource_files`). Indexed assets already in `root` with the
/// asset index's SHA-1 (`indexed`: name -> sha1) are kept, as `prepare` keeps them.
pub fn from_client_jar(
    client: &Path,
    root: &Path,
    indexed: &dyn Fn(&str) -> Option<String>,
    progress: &dyn Fn(usize, usize),
) -> Result<usize, String> {
    let mut jar = open_zip(client)?;
    let names = zip_names(&jar)?;
    let total = names.len();
    let mut count = 0;
    for (i, name) in names.iter().enumerate() {
        if i % 256 == 0 {
            progress(i, total);
        }
        if !(name.starts_with("assets/") || name.starts_with("data/") || name == "pack.png")
            || name.ends_with('/')
        {
            continue;
        }
        let relative = member_path(name, "Invalid resource path")?;
        count += 1;
        let target = root.join(&relative);
        if let Some(asset) = name.strip_prefix("assets/") {
            if let Some(hash) = indexed(asset) {
                if target.is_file() && digest(&target, "sha1")? == hash {
                    continue;
                }
            }
        }
        let member = jar.by_name(name).map_err(|e| e.to_string())?;
        let size = member.size();
        drop(member);
        if target.is_file() && fs::metadata(&target).map_err(|e| e.to_string())?.len() == size {
            // Same size: compare the CRC as `prepare` does.
            let crc = jar.by_name(name).map_err(|e| e.to_string())?.crc32();
            let data = read(&target)?;
            if crc32fast::hash(&data) == crc {
                continue;
            }
        }
        mkdir(target.parent().unwrap())?;
        write(&target, &zip_bytes(&mut jar, name)?)?;
    }
    progress(total, total);
    write_json(
        &root.join("block-tags.json"),
        &json_resources(&mut jar, "data/minecraft/tags/block/")?,
    )?;
    write_json(
        &root.join("damage-types.json"),
        &json_resources(&mut jar, "data/minecraft/damage_type/")?,
    )?;
    write_json(
        &root.join("damage-tags.json"),
        &json_resources(&mut jar, "data/minecraft/tags/damage_type/")?,
    )?;
    let out = root.join("worldgen");
    mkdir(&out)?;
    let prefix = "data/minecraft/structure/";
    for name in &names {
        if name.starts_with(prefix) && name.ends_with(".nbt") {
            let relative = member_path(&name[prefix.len()..], "Invalid structure path")?;
            let data = zip_bytes(&mut jar, name)?;
            write_if_changed(&out.join("structure/minecraft").join(relative), &data)?;
        }
    }
    for (name, path) in WORLDGEN_BUNDLES {
        let resources = json_resources(&mut jar, &format!("data/minecraft/{path}/"))?;
        if resources.as_object().is_none_or(<[_]>::is_empty) {
            return Err(format!("The client JAR has no {path}"));
        }
        write_text(
            &out.join(format!("{name}.json")),
            &pyjson::dumps(&resources, &pyjson::COMPACT),
        )?;
    }
    Ok(count)
}

/// Marks a resources folder whose device preparation has not finished; removed last
/// (the same marker Android's first-run setup uses).
pub const INCOMPLETE: &str = ".horizon-setup-incomplete";
const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const THREADS: usize = 8;

/// The asset-index entries a device preparation downloads into the assets
/// folder (sounds, fonts, languages, panorama, built-in packs). Kept in
/// step with android_setup.rs `wanted_asset`.
pub fn wanted_asset(name: &str) -> bool {
    name == "pack.mcmeta"
        || name == "minecraft/sounds.json"
        || name.starts_with("minecraft/sounds/")
        || name.starts_with("minecraft/font/")
        || name.starts_with("minecraft/lang/")
        || name.starts_with("minecraft/resourcepacks/")
        || name.starts_with("minecraft/textures/gui/title/background/panorama_")
}

fn sha1_bytes(data: &[u8]) -> String {
    hex(&<sha1::Sha1 as sha2::Digest>::digest(data))
}

/// Fetches `url` through curl (ships with Windows 10+, macOS and Linux),
/// as vr-pack does for the server jar.
fn get_bytes(url: &str) -> Result<Vec<u8>, String> {
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--retry", "3", "--connect-timeout", "20"])
        .arg(url)
        .output()
        .map_err(|e| format!("curl is needed to download from Mojang: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{url}: curl {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out.stdout)
}

/// Downloads `url` to `target`, resuming a `.part` file; checks `sha1` if given.
fn download(url: &str, target: &Path, sha1: Option<&str>) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let part = target.with_extension("part");
    let mut last = String::new();
    for attempt in 0..3u64 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        let mut cmd = std::process::Command::new("curl");
        cmd.args(["-fL", "--retry", "2", "--connect-timeout", "20"]);
        if fs::metadata(&part).is_ok_and(|m| m.len() > 0) {
            cmd.arg("-C").arg("-");
        }
        cmd.args(["-o"]).arg(&part).arg(url);
        let status = match cmd.status() {
            Ok(s) => s,
            Err(e) => return Err(format!("curl is needed to download from Mojang: {e}")),
        };
        if !status.success() {
            last = format!("{url}: curl {status}");
            continue;
        }
        if let Some(expected) = sha1 {
            if digest(&part, "sha1").ok().as_deref() != Some(expected) {
                let _ = fs::remove_file(&part);
                last = format!("{url}: SHA-1 mismatch");
                continue;
            }
        }
        if fs::rename(&part, target).is_err() {
            let _ = fs::remove_file(target);
            fs::rename(&part, target).map_err(|e| format!("{}: {e}", target.display()))?;
        }
        return Ok(());
    }
    Err(last)
}

fn version_json(lock: &serde_json::Value) -> Result<serde_json::Value, String> {
    let version = lock["minecraft"]["version"]
        .as_str()
        .ok_or("lock: no version")?;
    let mut accepted: Vec<String> = vec![lock["minecraft"]["manifest_sha1"]
        .as_str()
        .unwrap_or("")
        .into()];
    if let Some(list) = lock["minecraft"]["accepted_manifest_sha1"].as_array() {
        accepted.extend(list.iter().filter_map(|v| v.as_str().map(String::from)));
    }
    for sha in &accepted {
        if sha.is_empty() {
            continue;
        }
        let url = format!("https://piston-meta.mojang.com/v1/packages/{sha}/{version}.json");
        if let Ok(data) = get_bytes(&url) {
            if sha1_bytes(&data) == *sha {
                return serde_json::from_slice(&data).map_err(|e| e.to_string());
            }
        }
    }
    let manifest: serde_json::Value =
        serde_json::from_slice(&get_bytes(MANIFEST_URL)?).map_err(|e| e.to_string())?;
    let entry = manifest["versions"]
        .as_array()
        .and_then(|v| v.iter().find(|v| v["id"] == version))
        .ok_or_else(|| format!("Mojang lists no {version}"))?;
    let url = entry["url"].as_str().ok_or("no url")?;
    let data = get_bytes(url)?;
    if Some(sha1_bytes(&data).as_str()) != entry["sha1"].as_str() {
        return Err(format!("{url}: SHA-1 mismatch"));
    }
    serde_json::from_slice(&data).map_err(|e| e.to_string())
}

/// Unpacks a derived pack zip into `resources`, refusing paths that escape it.
pub fn unpack_derived(pack: &Path, resources: &Path) -> Result<usize, String> {
    use std::io::Read as _;
    let file = fs::File::open(pack).map_err(|e| format!("{}: {e}", pack.display()))?;
    let mut head = [0u8; 2];
    let looks_html = {
        let mut peek = &file;
        peek.read_exact(&mut head).is_ok() && head[0] == b'<'
    };
    let mut zip = zip::ZipArchive::new(file).map_err(|e| {
        if looks_html {
            "derived pack: not a zip (the link gives a web page)".to_string()
        } else {
            format!("derived pack: {e}")
        }
    })?;
    let mut count = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(relative) = entry.enclosed_name() else {
            return Err(format!("derived pack: bad path {:?}", entry.name()));
        };
        let target = resources.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        } else {
            if let Some(p) = target.parent() {
                fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let mut out =
                fs::File::create(&target).map_err(|e| format!("{}: {e}", target.display()))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    Ok(count)
}

/// Downloads the pinned game files from Mojang and unpacks the client
/// JAR's outputs plus the derived pack into `output`: a finished
/// preparation with no Java and no launcher install, as on Android
/// (android_setup.rs). `derived` is a zip path or an https URL; `None`
/// takes `<root>/horizon-derived.zip` when it exists. Downloads are
/// cached under `cache` (default `<root>/.local/horizon-device/<version>`).
pub fn prepare_device(
    root: &Path,
    output: &Path,
    derived: Option<&str>,
    cache: Option<&Path>,
    log: Log,
) -> Result<PathBuf, String> {
    use std::collections::HashSet;
    use std::io::Write as _;
    use std::sync::{Arc, Mutex};

    let lock_read = crate::artifacts::Lock::read(root)?;
    let version = lock_read.version.clone();
    let lock: serde_json::Value = serde_json::from_slice(
        &fs::read(root.join("research-lock.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let resources =
        std::path::absolute(output).map_err(|e| format!("{}: {e}", output.display()))?;
    let work = match cache {
        Some(c) => c.to_path_buf(),
        None => root.join(".local/horizon-device").join(&version),
    };
    fs::create_dir_all(&resources).map_err(|e| e.to_string())?;
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    fs::write(resources.join(INCOMPLETE), b"").map_err(|e| e.to_string())?;

    log("device: version");
    let version_doc = version_json(&lock)?;
    let client = &version_doc["downloads"]["client"];
    let client_sha1 = lock["minecraft"]["client_sha1"]
        .as_str()
        .ok_or("lock: no client_sha1")?;
    if client["sha1"].as_str() != Some(client_sha1) {
        return Err(format!(
            "Mojang's {version} client is not the pinned one"
        ));
    }
    let jar = work.join("client.jar");
    if digest(&jar, "sha1").ok().as_deref() != Some(client_sha1) {
        log("device: client");
        download(
            client["url"].as_str().ok_or("no client url")?,
            &jar,
            Some(client_sha1),
        )?;
    }

    log("device: index");
    let index_info = &version_doc["assetIndex"];
    let index_path = resources.join("asset-index.json");
    let index_sha1 = index_info["sha1"].as_str().ok_or("no asset index sha1")?;
    if digest(&index_path, "sha1").ok().as_deref() != Some(index_sha1) {
        download(
            index_info["url"].as_str().ok_or("no index url")?,
            &index_path,
            Some(index_sha1),
        )?;
    }
    let index: serde_json::Value =
        serde_json::from_slice(&fs::read(&index_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let objects: Vec<(String, String, u64)> = index["objects"]
        .as_object()
        .ok_or("asset index has no objects")?
        .iter()
        .filter(|(n, _)| wanted_asset(n))
        .filter_map(|(n, v)| {
            Some((
                n.clone(),
                v["hash"].as_str()?.to_string(),
                v["size"].as_u64()?,
            ))
        })
        .filter(|(n, h, _)| h.len() == 40 && !n.contains(".."))
        .collect();

    log("device: extract");
    let indexed: std::collections::HashMap<String, String> =
        objects.iter().map(|(n, h, _)| (n.clone(), h.clone())).collect();
    let extracted = from_client_jar(
        &jar,
        &resources,
        &|name| indexed.get(name).cloned(),
        &|_, _| {},
    )?;
    log(&format!(
        "device: extracted {extracted} files from the client JAR"
    ));

    log("device: assets");
    let done_path = work.join("objects.done");
    let verified: HashSet<String> = fs::read_to_string(&done_path)
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect();
    let mut queue = Vec::new();
    for (name, hash, size) in &objects {
        let target = resources.join("assets").join(name);
        let key = format!("{hash} {name}");
        let kept = verified.contains(&key)
            && fs::metadata(&target).is_ok_and(|m| m.len() == *size);
        if !kept {
            queue.push((target, hash.clone(), key));
        }
    }
    let queue = Arc::new(Mutex::new(queue));
    let done_file = Arc::new(Mutex::new(
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&done_path)
            .map_err(|e| e.to_string())?,
    ));
    let failure: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let workers: Vec<_> = (0..THREADS)
        .map(|_| {
            let (queue, done_file, failure) = (queue.clone(), done_file.clone(), failure.clone());
            std::thread::spawn(move || loop {
                if failure.lock().unwrap().is_some() {
                    return;
                }
                let Some((target, hash, key)) = queue.lock().unwrap().pop() else {
                    return;
                };
                if digest(&target, "sha1").ok().as_deref() != Some(hash.as_str()) {
                    let url =
                        format!("https://resources.download.minecraft.net/{}/{hash}", &hash[..2]);
                    if let Err(e) = download(&url, &target, Some(&hash)) {
                        std::thread::sleep(std::time::Duration::from_secs(5));
                        if let Err(e2) = download(&url, &target, Some(&hash)) {
                            *failure.lock().unwrap() = Some(format!("{e2} (first: {e})"));
                            return;
                        }
                    }
                }
                let _ = writeln!(done_file.lock().unwrap(), "{key}");
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
    if let Some(e) = failure.lock().unwrap().take() {
        return Err(e);
    }

    log("device: derived");
    let local = root.join("horizon-derived.zip");
    let pack = match derived.map(str::trim) {
        Some(url) if url.starts_with("https://") || url.starts_with("http://") => {
            let target = work.join("derived.zip");
            if !target.is_file() {
                download(url, &target, None)?;
            }
            target
        }
        Some(path) => PathBuf::from(path),
        None if local.is_file() => local,
        None => {
            return Err(
                "no derived pack: pass --derived PATH_OR_URL or place horizon-derived.zip \
                 beside horizon-prepare"
                    .into(),
            )
        }
    };
    let unpacked = unpack_derived(&pack, &resources)?;
    log(&format!("device: unpacked {unpacked} derived files"));
    if !resources.join("horizon-resources.json").is_file()
        || !resources.join("facts.json").is_file()
    {
        return Err("the derived pack lacks horizon-resources.json or facts.json".into());
    }
    fs::remove_file(resources.join(INCOMPLETE)).map_err(|e| e.to_string())?;
    log("device: done");
    Ok(resources)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn zip_with(entries: &[(&str, &[u8])]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("horizon-device-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pack.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for (name, data) in entries {
            zip.start_file(*name, options).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn unpack_derived_writes_files_and_refuses_escapes() {
        let dir = std::env::temp_dir().join(format!("horizon-device-out-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let pack = zip_with(&[("facts.json", b"{}")]);
        assert_eq!(unpack_derived(&pack, &dir).unwrap(), 1);
        assert!(dir.join("facts.json").is_file());

        let evil = zip_with(&[("../evil.txt", b"x")]);
        assert!(unpack_derived(&evil, &dir).is_err());
        assert!(!dir.parent().unwrap().join("evil.txt").exists());
    }

    #[test]
    fn wanted_assets_are_the_copied_ones() {
        assert!(wanted_asset("minecraft/sounds.json"));
        assert!(wanted_asset("minecraft/font/minecraft.json"));
        assert!(wanted_asset("pack.mcmeta"));
        assert!(!wanted_asset("minecraft/textures/block/stone.png"));
    }
}
