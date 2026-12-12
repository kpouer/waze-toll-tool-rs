use log::{info, warn};
use std::fs;
use std::io::{Cursor, Read, Seek};
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

/// Max size of a single `.tsv` file (also applied to zip entries, as a zip-bomb guard).
const MAX_FILE_SIZE: u64 = 64 * 1024 * 1024;
/// Max size of a downloaded archive.
const MAX_ARCHIVE_SIZE: u64 = 256 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum PriceSourceError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("download error: {0}")]
    Http(String),
}

/// A price file read in memory. `path` is relative to the root of the prices tree
/// (e.g. `france/flat/2024_APRR-1,2,4,8.tsv`): file names carry metadata used by parsers.
#[derive(Debug, Clone)]
pub(crate) struct RawFile {
    pub(crate) path: PathBuf,
    pub(crate) content: String,
}

impl RawFile {
    pub(crate) fn new(path: impl Into<PathBuf>, content: String) -> Self {
        Self {
            path: path.into(),
            content,
        }
    }

    pub(crate) fn file_name(&self) -> Option<String> {
        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    }
}

/// Where the prices come from.
#[derive(Debug, Clone)]
pub enum PriceSource {
    Dir(PathBuf),
    /// A zip file on disk.
    ZipFile(PathBuf),
    /// A zip file downloaded over http(s).
    ZipUrl(String),
}

impl PriceSource {
    /// Whether the prices are downloaded (so a refresh makes sense).
    pub fn is_remote(&self) -> bool {
        matches!(self, Self::ZipUrl(_))
    }

    /// `http(s)://...` => `ZipUrl`, `*.zip` => `ZipFile`, anything else => `Dir`.
    pub fn parse(location: &str) -> Self {
        if location.starts_with("http://") || location.starts_with("https://") {
            Self::ZipUrl(location.to_string())
        } else if location.to_lowercase().ends_with(".zip") {
            Self::ZipFile(PathBuf::from(location))
        } else {
            Self::Dir(PathBuf::from(location))
        }
    }

    /// `WAZE_PRICES` (directory, `.zip` file or http(s) url of a zip), defaulting to `prices`.
    pub fn from_env() -> Self {
        std::env::var("WAZE_PRICES")
            .map_or_else(|_| Self::Dir("prices".into()), |v| Self::parse(&v))
    }

    /// With `refresh`, a downloaded source is fetched again even if a cached copy exists.
    pub(crate) fn load_with(&self, refresh: bool) -> Result<Vec<RawFile>, PriceSourceError> {
        match self {
            Self::Dir(dir) => load_from_dir(dir),
            Self::ZipFile(path) => load_from_zip(fs::File::open(path)?),
            Self::ZipUrl(url) => load_from_url(url, refresh),
        }
    }
}

/// Loads the prices from the local cache when there is one. The archive is downloaded (and the
/// cache updated) only when there is no usable cache, or when `refresh` is requested.
fn load_from_url(url: &str, refresh: bool) -> Result<Vec<RawFile>, PriceSourceError> {
    let cache_file = cache_path(url);
    match &cache_file {
        None => warn!("No cache directory available, prices cannot be cached"),
        Some(path) if refresh => info!("Refresh requested, ignoring cache {path:?}"),
        Some(path) if path.is_file() => info!("Cache found: {path:?}"),
        Some(path) => info!("No cache at {path:?}, downloading {url}"),
    }
    if !refresh && let Some(path) = cache_file.as_ref().filter(|p| p.is_file()) {
        match fs::File::open(path)
            .map_err(PriceSourceError::from)
            .and_then(load_from_zip)
        {
            Ok(files) => {
                info!("prices loaded from cache {path:?}");
                return Ok(files);
            }
            Err(e) => warn!("Unable to read cached prices {path:?}: {e}, downloading {url}"),
        }
    }
    info!("Downloading prices from {url}");
    let bytes = download(url)?;
    let files = load_from_zip(Cursor::new(&bytes))?;
    if let Some(path) = &cache_file {
        store_cache(path, &bytes);
    }
    Ok(files)
}

fn store_cache(path: &Path, bytes: &[u8]) {
    match write_cache(path, bytes) {
        Ok(()) => info!("prices cached in {path:?}"),
        Err(e) => warn!("Unable to cache prices in {path:?}: {e}"),
    }
}

fn write_cache(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // write then rename, so a crash never leaves a truncated archive
    let tmp = path.with_extension("zip.tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

/// Per-user cache directory, if the environment gives one.
fn cache_dir() -> Option<PathBuf> {
    let var = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(target_os = "windows") {
        var("LOCALAPPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Caches")
    } else {
        var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|h| h.join(".cache")))?
    };
    Some(base.join("waze-toll-tool-rs"))
}

/// Cache file of an url (stable FNV-1a hash of the url as file name).
fn cache_path(url: &str) -> Option<PathBuf> {
    let hash = url.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    Some(cache_dir()?.join(format!("prices-{hash:016x}.zip")))
}

fn is_tsv(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "tsv")
}

pub(crate) fn load_from_dir(root: &Path) -> Result<Vec<RawFile>, PriceSourceError> {
    info!("read prices from {root:?}");
    let mut files = Vec::new();
    visit(root, root, &mut files)?;
    Ok(files)
}

fn visit(root: &Path, dir: &Path, files: &mut Vec<RawFile>) -> Result<(), PriceSourceError> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            visit(root, &path, files)?;
        } else if is_tsv(&path) {
            match fs::read_to_string(&path) {
                Ok(content) => {
                    let relative = path.strip_prefix(root).unwrap_or(&path);
                    files.push(RawFile::new(relative, content));
                }
                Err(e) => warn!("Unable to read {path:?}: {e}"),
            }
        }
    }
    Ok(())
}

pub(crate) fn load_from_zip(reader: impl Read + Seek) -> Result<Vec<RawFile>, PriceSourceError> {
    let mut archive = zip::ZipArchive::new(reader)?;
    let mut files = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if !entry.is_file() {
            continue;
        }
        // enclosed_name rejects absolute paths and `..` (zip-slip)
        let Some(path) = entry.enclosed_name() else {
            warn!("Skipping unsafe zip entry {:?}", entry.name());
            continue;
        };
        if !is_tsv(&path) {
            continue;
        }
        let mut content = String::new();
        match entry.take(MAX_FILE_SIZE).read_to_string(&mut content) {
            Ok(_) => files.push(RawFile::new(strip_to_prices_root(&path), content)),
            Err(e) => warn!("Unable to read zip entry {path:?}: {e}"),
        }
    }
    Ok(files)
}

/// Archives (e.g. a GitHub repository zip) may wrap the tree in extra directories:
/// drop everything up to and including a `prices` component, if there is one.
fn strip_to_prices_root(path: &Path) -> PathBuf {
    let components: Vec<Component> = path.components().collect();
    let parent_count = components.len().saturating_sub(1);
    components[..parent_count]
        .iter()
        .position(|c| c.as_os_str() == "prices")
        .map_or_else(
            || path.to_path_buf(),
            |i| components[i + 1..].iter().collect(),
        )
}

fn download(url: &str) -> Result<Vec<u8>, PriceSourceError> {
    info!("download prices from {url}");
    ureq::get(url)
        .call()
        .map_err(|e| PriceSourceError::Http(e.to_string()))?
        .body_mut()
        .with_config()
        .limit(MAX_ARCHIVE_SIZE)
        .read_to_vec()
        .map_err(|e| PriceSourceError::Http(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn build_zip(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in entries {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(content.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn zip_strips_wrapping_dirs_and_ignores_non_tsv() {
        let data = build_zip(&[
            ("repo-main/prices/france/flat/a-1,2,3,4.tsv", "x"),
            ("repo-main/prices/alias.csv", "y"),
            ("repo-main/README.md", "z"),
        ]);
        let files = load_from_zip(Cursor::new(data)).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, PathBuf::from("france/flat/a-1,2,3,4.tsv"));
        assert_eq!(files[0].content, "x");
    }

    #[test]
    fn zip_without_prices_dir_keeps_path() {
        let data = build_zip(&[("france/flat/a.tsv", "x")]);
        let files = load_from_zip(Cursor::new(data)).unwrap();
        assert_eq!(files[0].path, PathBuf::from("france/flat/a.tsv"));
    }

    #[test]
    fn parse_location() {
        assert!(matches!(
            PriceSource::parse("https://x/y.zip"),
            PriceSource::ZipUrl(_)
        ));
        assert!(matches!(
            PriceSource::parse("a/b.ZIP"),
            PriceSource::ZipFile(_)
        ));
        assert!(matches!(PriceSource::parse("prices"), PriceSource::Dir(_)));
    }
}
