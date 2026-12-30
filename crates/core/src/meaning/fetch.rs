// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fetching a tier's files (ADR 0025). Each file is written under a
//! temporary name and gets its own only once its size and SHA-256 match,
//! so a broken or interrupted download is never used. The model folder is
//! Steward's own (`$XDG_DATA_HOME/steward/model`), not the user's files.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{Model, RUNTIME, RUNTIME_FILE, RUNTIME_LIBRARY, Remote, Tier};

/// Where the files come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The pinned upstream addresses.
    Internet,
    /// A local folder with the files under their kept names and a
    /// `manifest.json` of `{"file": {"size": n, "sha256": "…"}}` (tests).
    Folder(PathBuf),
}

impl Source {
    /// `STEWARD_MEANING_SOURCE` names a local folder (tests); otherwise the
    /// internet.
    pub fn from_env() -> Source {
        std::env::var_os("STEWARD_MEANING_SOURCE")
            .map(|p| Source::Folder(PathBuf::from(p)))
            .unwrap_or(Source::Internet)
    }

    /// The size and checksum a file must have.
    fn expected(&self, remote: &Remote) -> Result<(u64, String), String> {
        match self {
            Source::Internet => Ok((remote.size, remote.sha256.to_string())),
            Source::Folder(dir) => {
                let text = std::fs::read_to_string(dir.join("manifest.json"))
                    .map_err(|e| format!("no manifest in {}: {e}", dir.display()))?;
                let v: serde_json::Value =
                    serde_json::from_str(&text).map_err(|e| e.to_string())?;
                let entry = v
                    .get(remote.file)
                    .ok_or(format!("{} is not in the manifest", remote.file))?;
                Ok((
                    entry.get("size").and_then(|n| n.as_u64()).unwrap_or(0),
                    entry
                        .get("sha256")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string(),
                ))
            }
        }
    }

    fn open(&self, remote: &Remote) -> Result<Box<dyn Read>, String> {
        match self {
            Source::Internet => {
                let response = crate::update::agent(remote.url, Duration::from_secs(1800), false)
                    .get(remote.url)
                    .call()
                    .map_err(|e| e.to_string())?;
                Ok(Box::new(
                    response
                        .into_body()
                        .into_with_config()
                        .limit(1024 * 1024 * 1024)
                        .reader(),
                ))
            }
            Source::Folder(dir) => std::fs::File::open(dir.join(remote.file))
                .map(|f| Box::new(f) as Box<dyn Read>)
                .map_err(|e| e.to_string()),
        }
    }
}

/// Why a fetch stopped.
#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    /// `keep_going` said no (battery, a metered connection, switched off):
    /// try again later; the partial file is dropped.
    Paused,
    Failed(String),
}

/// Fetches one file into `dir` (or finds it already there and intact).
/// `progress` gets the bytes of this file done so far.
pub fn fetch(
    remote: &Remote,
    dir: &Path,
    source: &Source,
    progress: &mut dyn FnMut(u64),
    keep_going: &dyn Fn() -> bool,
) -> Result<PathBuf, Stop> {
    let (size, sha256) = source.expected(remote).map_err(Stop::Failed)?;
    let path = dir.join(remote.file);
    if intact(&path, size, &sha256) {
        progress(size);
        return Ok(path);
    }
    std::fs::create_dir_all(dir).map_err(|e| Stop::Failed(e.to_string()))?; // E2-13 allow: Steward's model folder
    let partial = dir.join(format!("{}.part", remote.file));
    let result = (|| {
        let mut reader = source.open(remote).map_err(Stop::Failed)?;
        let mut file = std::fs::File::create(&partial).map_err(|e| Stop::Failed(e.to_string()))?; // E2-13 allow: Steward's model folder
        let mut buffer = vec![0u8; 256 * 1024];
        let mut done = 0u64;
        loop {
            if !keep_going() {
                return Err(Stop::Paused);
            }
            let read = reader
                .read(&mut buffer)
                .map_err(|e| Stop::Failed(e.to_string()))?;
            if read == 0 {
                break;
            }
            done += read as u64;
            if done > size {
                return Err(Stop::Failed(format!(
                    "{} is larger than expected",
                    remote.file
                )));
            }
            file.write_all(&buffer[..read])
                .map_err(|e| Stop::Failed(e.to_string()))?;
            progress(done);
        }
        file.flush().map_err(|e| Stop::Failed(e.to_string()))?;
        Ok(())
    })();
    if let Err(stop) = result {
        let _ = std::fs::remove_file(&partial); // E2-13 allow: Steward's model folder
        return Err(stop);
    }
    if !intact(&partial, size, &sha256) {
        let _ = std::fs::remove_file(&partial); // E2-13 allow: Steward's model folder
        return Err(Stop::Failed(format!(
            "{} does not match its checksum",
            remote.file
        )));
    }
    std::fs::rename(&partial, &path).map_err(|e| Stop::Failed(e.to_string()))?; // E2-13 allow: Steward's model folder
    Ok(path)
}

fn intact(path: &Path, size: u64, sha256: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.len() == size)
        && crate::update::sha256_file(path).is_ok_and(|actual| actual.eq_ignore_ascii_case(sha256))
}

/// Takes ONNX Runtime's library out of its downloaded archive (with
/// `bsdtar`, which Steward already needs for Extract Here). The archive is
/// removed afterwards.
pub fn unpack_runtime(archive: &Path, dir: &Path) -> Result<PathBuf, Stop> {
    let library = dir.join(RUNTIME_FILE);
    if library.exists() {
        return Ok(library);
    }
    let partial = dir.join(format!("{RUNTIME_FILE}.part"));
    let out = std::fs::File::create(&partial).map_err(|e| Stop::Failed(e.to_string()))?; // E2-13 allow: Steward's model folder
    let status = std::process::Command::new("bsdtar")
        .arg("-xOf")
        .arg(archive)
        .arg(RUNTIME_LIBRARY)
        .stdout(out)
        .status()
        .map_err(|e| Stop::Failed(format!("bsdtar: {e}")))?;
    if !status.success() || std::fs::metadata(&partial).map_or(0, |m| m.len()) == 0 {
        let _ = std::fs::remove_file(&partial); // E2-13 allow: Steward's model folder
        return Err(Stop::Failed(
            "the ONNX Runtime archive has no library".into(),
        ));
    }
    std::fs::rename(&partial, &library).map_err(|e| Stop::Failed(e.to_string()))?; // E2-13 allow: Steward's model folder
    let _ = std::fs::remove_file(archive); // E2-13 allow: Steward's model folder
    Ok(library)
}

/// The files a tier needs, once fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub runtime: PathBuf,
    /// The model's graph; its weights sit beside it, where it names them.
    pub graph: PathBuf,
    /// The SentencePiece vocabulary.
    pub tokenizer: PathBuf,
}

/// Fetches everything `tier` needs into `dir`. `progress` gets (bytes done,
/// bytes in all).
pub fn install(
    tier: Tier,
    dir: &Path,
    source: &Source,
    progress: &mut dyn FnMut(u64, u64),
    keep_going: &dyn Fn() -> bool,
) -> Result<Installed, Stop> {
    let model = tier
        .model()
        .ok_or(Stop::Failed("this tier has no model".into()))?;
    let total = tier.download_size();
    let mut before = 0u64;
    let runtime = if dir.join(RUNTIME_FILE).exists() {
        dir.join(RUNTIME_FILE)
    } else {
        let archive = fetch(
            &RUNTIME,
            dir,
            source,
            &mut |d| progress(before + d, total),
            keep_going,
        )?;
        unpack_runtime(&archive, dir)?
    };
    before += RUNTIME.size;
    let mut paths = Vec::new();
    for remote in [&model.graph, &model.weights, &model.tokenizer] {
        paths.push(fetch(
            remote,
            dir,
            source,
            &mut |d| progress(before + d, total),
            keep_going,
        )?);
        before += remote.size;
    }
    // The files of the format before P14-T99 go once the new ones are in.
    for old in crate::meaning::OLD_FILES {
        let _ = std::fs::remove_file(dir.join(old)); // E2-13 allow: Steward's model folder
    }
    let tokenizer = paths.pop().unwrap_or_default();
    let _weights = paths.pop();
    let graph = paths.pop().unwrap_or_default();
    Ok(Installed {
        runtime,
        graph,
        tokenizer,
    })
}

/// After a switch to another model, the other model's files go; the engine
/// is shared and stays.
pub fn remove_others(dir: &Path, keep: &Model) {
    for other in [&crate::meaning::E5_SMALL, &crate::meaning::E5_BASE] {
        if other.id == keep.id {
            continue;
        }
        let kept = [keep.graph.file, keep.weights.file, keep.tokenizer.file];
        for file in [other.graph.file, other.weights.file, other.tokenizer.file] {
            if !kept.contains(&file) {
                let removed = std::fs::remove_file(dir.join(file)); // E2-13 allow: Steward's model folder
                let _ = removed;
            }
        }
    }
}

/// Bytes the model folder takes, 0 when there is none.
pub fn size_on_disk(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| e.metadata().ok())
                .filter(|m| m.is_file())
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0)
}

/// Turning the feature off: the whole model folder goes.
pub fn remove(dir: &Path) -> std::io::Result<()> {
    let removed = std::fs::remove_dir_all(dir); // E2-13 allow: Steward's model folder
    match removed {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meaning::E5_SMALL;

    fn sha(bytes: &[u8]) -> String {
        let mut sum = glib::Checksum::new(glib::ChecksumType::Sha256).unwrap();
        sum.update(bytes);
        sum.string().unwrap().to_string()
    }

    /// A source folder holding `files`, with a manifest; `lie` gives one
    /// file a wrong checksum.
    fn source(files: &[(&str, &[u8])], lie: Option<&str>) -> (tempfile_dir::Dir, Source) {
        let dir = tempfile_dir::Dir::new();
        let mut manifest = serde_json::Map::new();
        for (name, bytes) in files {
            std::fs::write(dir.path().join(name), bytes).unwrap();
            let sum = if lie == Some(*name) {
                "0".repeat(64)
            } else {
                sha(bytes)
            };
            manifest.insert(
                name.to_string(),
                serde_json::json!({"size": bytes.len(), "sha256": sum}),
            );
        }
        std::fs::write(
            dir.path().join("manifest.json"),
            serde_json::Value::Object(manifest).to_string(),
        )
        .unwrap();
        let src = Source::Folder(dir.path().to_path_buf());
        (dir, src)
    }

    mod tempfile_dir {
        pub struct Dir(std::path::PathBuf);
        impl Dir {
            pub fn new() -> Dir {
                let path = std::env::temp_dir().join(format!(
                    "steward-meaning-{}-{}",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_nanos()
                ));
                std::fs::create_dir_all(&path).unwrap();
                Dir(path)
            }
            pub fn path(&self) -> &std::path::Path {
                &self.0
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    #[test]
    fn a_good_file_is_kept_and_a_bad_one_never_is() {
        let weights: &[u8] = b"weights";
        let tokenizer: &[u8] = b"tokenizer";
        let (_src, good) = source(
            &[
                (E5_SMALL.weights.file, weights),
                (E5_SMALL.tokenizer.file, tokenizer),
            ],
            None,
        );
        let out = tempfile_dir::Dir::new();
        let mut seen = 0;
        let path = fetch(
            &E5_SMALL.weights,
            out.path(),
            &good,
            &mut |d| seen = d,
            &|| true,
        )
        .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), weights);
        assert_eq!(seen, weights.len() as u64);

        let (_src2, bad) = source(
            &[(E5_SMALL.tokenizer.file, tokenizer)],
            Some(E5_SMALL.tokenizer.file),
        );
        let stop = fetch(&E5_SMALL.tokenizer, out.path(), &bad, &mut |_| {}, &|| true).unwrap_err();
        assert!(
            matches!(stop, Stop::Failed(ref m) if m.contains("checksum")),
            "{stop:?}"
        );
        assert!(!out.path().join(E5_SMALL.tokenizer.file).exists());
        assert!(
            !out.path()
                .join(format!("{}.part", E5_SMALL.tokenizer.file))
                .exists()
        );
    }

    #[test]
    fn a_pause_leaves_nothing_behind() {
        let (_src, good) = source(&[(E5_SMALL.weights.file, b"weights")], None);
        let out = tempfile_dir::Dir::new();
        let stop = fetch(&E5_SMALL.weights, out.path(), &good, &mut |_| {}, &|| false).unwrap_err();
        assert_eq!(stop, Stop::Paused);
        assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
    }

    #[test]
    fn removing_an_absent_folder_is_fine() {
        let out = tempfile_dir::Dir::new();
        let model = out.path().join("model");
        std::fs::create_dir(&model).unwrap();
        std::fs::write(model.join("x"), b"x").unwrap();
        remove(&model).unwrap();
        assert!(!model.exists());
        remove(&model).unwrap();
    }
}
