//! Fetches paintings, checks them, and keeps as many as the person has room for.
use crate::{REPOSITORY, catalog, catalog::Painting, places};
use sha2::{Digest, Sha256};
use std::{io::Read, path::PathBuf, time::Duration};

pub fn path(id: &str) -> PathBuf {
    places::paintings().join(format!("{id}.jpg"))
}

pub fn has(id: &str) -> bool {
    catalog::get(id).is_some_and(|p| std::fs::metadata(path(id)).is_ok_and(|m| m.len() == p.bytes))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(180)))
        .user_agent(format!("Umber/{}", crate::VERSION))
        .build()
        .into()
}

/// Where the pictures come from. `UMBER_FROM` can be a folder or another address, for tests and mirrors.
fn fetch(name: &str, bytes: u64, sha256: &str) -> Result<Vec<u8>, String> {
    let from = std::env::var("UMBER_FROM").unwrap_or_else(|_| format!("{REPOSITORY}/releases/download/{}", catalog::release()));
    let mut data = Vec::with_capacity(bytes as usize);
    if from.starts_with("http") {
        let answer = agent().get(format!("{from}/{name}")).call().map_err(|e| format!("The painting could not be loaded: {e}"))?;
        answer.into_body().into_reader().take(bytes + 1).read_to_end(&mut data).map_err(|e| format!("The download stopped: {e}"))?;
    } else {
        data = std::fs::read(PathBuf::from(from).join(name)).map_err(|e| format!("{name}: {e}"))?;
    }
    let sum: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if sum != sha256 {
        return Err(format!("{name} did not arrive whole. Umber tries again later."));
    }
    Ok(data)
}

/// The file of a painting, from the internet if it isn't here yet.
pub fn get(p: &Painting) -> Result<PathBuf, String> {
    let file = path(&p.id);
    if has(&p.id) {
        // The date says when it was last used, so that the oldest can go first.
        if let Ok(f) = std::fs::File::options().append(true).open(&file) {
            let _ = f.set_modified(std::time::SystemTime::now());
        }
        return Ok(file);
    }
    let data = fetch(&format!("{}.jpg", p.id), p.bytes, &p.sha256)?;
    places::write_whole(&file, &data).map_err(|e| format!("The painting could not be saved: {e}"))?;
    Ok(file)
}

/// The small pictures for the window, all in one file: the length of each as 4 bytes, then the JPEG, in the order of the list.
pub fn thumbs() -> Result<Vec<u8>, String> {
    let (bytes, sum) = catalog::thumbs();
    let file = places::paintings().join(format!("small-{}.bin", &sum[..12]));
    if let Ok(data) = std::fs::read(&file)
        && data.len() as u64 == bytes
    {
        return Ok(data);
    }
    let data = fetch("small.bin", bytes, sum)?;
    for old in std::fs::read_dir(places::paintings()).into_iter().flatten().flatten() {
        if old.file_name().to_string_lossy().starts_with("small-") {
            let _ = std::fs::remove_file(old.path());
        }
    }
    places::write_whole(&file, &data).map_err(|e| e.to_string())?;
    Ok(data)
}

pub fn split_thumbs(data: &[u8]) -> Vec<&[u8]> {
    let (mut out, mut at) = (Vec::new(), 0);
    while let Some(n) = data.get(at..at + 4) {
        let n = u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize;
        let Some(piece) = data.get(at + 4..at + 4 + n) else { break };
        out.push(piece);
        at += 4 + n;
    }
    out
}

fn kept() -> Vec<(String, u64, std::time::SystemTime)> {
    let mut all: Vec<_> = std::fs::read_dir(places::paintings())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let id = f.file_name().to_string_lossy().strip_suffix(".jpg")?.to_string();
            catalog::get(&id)?;
            let m = f.metadata().ok()?;
            Some((id, m.len(), m.modified().ok()?))
        })
        .collect();
    all.sort_by_key(|f| f.2);
    all
}

/// How many paintings are on this computer, and how many bytes they take.
pub fn used() -> (usize, u64) {
    let k = kept();
    (k.len(), k.iter().map(|f| f.1).sum())
}

/// Removes those that were not shown for the longest time, until the rest fits. Never one from `keep`.
pub fn tidy(limit: u64, keep: &[&String]) {
    let all = kept();
    let mut sum: u64 = all.iter().map(|f| f.1).sum();
    for (id, bytes, _) in all {
        if sum <= limit {
            break;
        }
        if !keep.contains(&&id) && std::fs::remove_file(path(&id)).is_ok() {
            sum -= bytes;
        }
    }
}

/// The newest version on GitHub, if it is newer than this one.
pub fn newer_version() -> Result<Option<String>, String> {
    let url = REPOSITORY.replace("https://github.com/", "https://api.github.com/repos/") + "/releases/latest";
    let text = agent()
        .get(url)
        .call()
        .and_then(|a| a.into_body().read_to_string())
        .map_err(|e| format!("GitHub did not answer: {e}"))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    Ok(is_newer(&tag, crate::VERSION).then_some(tag))
}

fn is_newer(a: &str, b: &str) -> bool {
    let n = |t: &str| t.split('.').map(|p| p.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    matches!((n(a), n(b)), (Some(a), Some(b)) if a > b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("0.10.0", "0.9.9") && !is_newer("0.1.0", "0.1.0") && !is_newer("paintings-1", "0.1.0"));
    }

    #[test]
    fn small_pictures_come_apart_and_a_cut_off_file_is_no_trouble() {
        let mut d = vec![2, 0, 0, 0, 7, 8, 1, 0, 0, 0, 9];
        assert_eq!(split_thumbs(&d), [&[7, 8][..], &[9][..]]);
        d.pop();
        assert_eq!(split_thumbs(&d).len(), 1);
    }
}
