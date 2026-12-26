use log::{info, warn};
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
use std::io::{Cursor, Read, Seek};
use std::path::{Component, Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;
use thiserror::Error;
use zip::read::ZipFile;

/// Max size of a single `.tsv` file (also applied to zip entries, as a zip-bomb guard).
const MAX_FILE_SIZE: u64 = 64 * 1024 * 1024;
/// Default prices archive: the French prices published by the `publish-prices` workflow.
#[cfg(not(target_arch = "wasm32"))]
const DEFAULT_URL: &str =
    "https://github.com/kpouer/waze-toll-tool-rs/releases/download/prices-latest/france.zip";
/// Default prices archive on the web: GitHub release assets are not served with CORS headers, so
/// the `pages` workflow publishes the archive next to the application (same origin).
#[cfg(target_arch = "wasm32")]
const DEFAULT_URL: &str = "france.zip";
/// Max size of a downloaded archive.
#[cfg(not(target_arch = "wasm32"))]
const MAX_ARCHIVE_SIZE: u64 = 256 * 1024 * 1024;
/// Max size of the downloaded `index.json`.
#[cfg(not(target_arch = "wasm32"))]
const MAX_INDEX_SIZE: u64 = 1024 * 1024;
/// Max duration of the DNS lookup, and of the connection setup.
#[cfg(not(target_arch = "wasm32"))]
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Max time without receiving anything from the server. There is no limit on the whole download,
/// so that a big archive on a slow connection still goes through.
#[cfg(not(target_arch = "wasm32"))]
const READ_TIMEOUT: Duration = Duration::from_secs(30);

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
    pub(crate) fn file_name(&self) -> Option<String> {
        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    }
}

/// Where the prices come from.
#[derive(Debug, Clone)]
pub enum PriceSource {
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

    /// `http(s)://...` => `ZipUrl`, anything else => `ZipFile`.
    pub fn parse(location: &str) -> Self {
        if location.starts_with("http://") || location.starts_with("https://") {
            Self::ZipUrl(location.to_string())
        } else {
            Self::ZipFile(PathBuf::from(location))
        }
    }

    /// `WAZE_PRICES` (`.zip` file or http(s) url of a zip), defaulting to the published French prices.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_env() -> Self {
        std::env::var("WAZE_PRICES")
            .map_or_else(|_| Self::ZipUrl(DEFAULT_URL.into()), |v| Self::parse(&v))
    }

    /// On the web, the prices published next to the application.
    #[cfg(target_arch = "wasm32")]
    pub fn from_env() -> Self {
        Self::ZipUrl(DEFAULT_URL.into())
    }

    /// Loads the files without blocking the caller (background thread natively, `fetch` on the
    /// web) and gives them to `on_done`.
    pub(crate) fn load_async(
        &self,
        refresh: bool,
        on_done: impl FnOnce(Result<LoadResult, PriceSourceError>) + Send + 'static,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let source = self.clone();
            std::thread::spawn(move || on_done(source.load_with(refresh)));
        }
        #[cfg(target_arch = "wasm32")]
        match self {
            Self::ZipFile(path) => on_done(Err(PriceSourceError::Http(format!(
                "local files are not available on the web: {path:?}"
            )))),
            Self::ZipUrl(url) => fetch_zip(url, refresh, on_done),
        }
    }

    /// With `refresh`, a downloaded source is fetched again even if a cached copy exists.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn load_with(&self, refresh: bool) -> Result<LoadResult, PriceSourceError> {
        match self {
            Self::ZipFile(path) => load_from_zip(fs::File::open(path)?),
            Self::ZipUrl(url) => load_from_url(url, refresh),
        }
    }
}

/// Loads the prices from the local cache when it is up to date. The archive is downloaded (and the
/// cache updated) when there is no usable cache, when `refresh` is requested, or when the remote
/// `index.json` says the country was modified since the cached copy was downloaded.
/// Offline (index unreachable), a usable cache is kept as is. An outdated cache is also used if the
/// download fails, but not on `refresh`: the failure of an explicit request is reported.
#[cfg(not(target_arch = "wasm32"))]
fn load_from_url(url: &str, refresh: bool) -> Result<LoadResult, PriceSourceError> {
    let cache_file = cache_path(url);
    if cache_file.is_none() {
        warn!("No cache directory available, prices cannot be cached");
    }
    load_with_cache(url, refresh, cache_file.as_deref())
}

#[cfg(not(target_arch = "wasm32"))]
fn load_with_cache(
    url: &str,
    refresh: bool,
    cache_file: Option<&Path>,
) -> Result<LoadResult, PriceSourceError> {
    let remote_modified = match fetch_remote_modified(url) {
        Ok(modified) => modified,
        Err(e) => {
            warn!("Unable to read the prices index: {e}");
            None
        }
    };
    let mut outdated_cache = None;
    if refresh {
        info!("Refresh requested, ignoring cache");
    } else if let Some(path) = cache_file.filter(|p| p.is_file()) {
        let cached_modified = read_cached_modified(path);
        if remote_modified.is_some() && remote_modified != cached_modified {
            info!("Cache {path:?} is outdated ({cached_modified:?} => {remote_modified:?})");
            outdated_cache = Some(path);
        } else {
            match load_cache(path) {
                Ok(files) => return Ok(files),
                Err(e) => warn!("Unable to read cached prices {path:?}: {e}"),
            }
        }
    }
    info!("Downloading prices from {url}");
    let downloaded = download(url).and_then(|bytes| {
        let files = load_from_zip(Cursor::new(&bytes))?;
        Ok((bytes, files))
    });
    match downloaded {
        Ok((bytes, files)) => {
            if let Some(path) = cache_file {
                store_cache(path, &bytes);
                store_cached_modified(path, remote_modified.as_deref());
            }
            Ok(files)
        }
        Err(e) => {
            let Some(path) = outdated_cache else {
                return Err(e);
            };
            warn!("Unable to download prices, using the outdated cache: {e}");
            // the download error is the one to report if the cache is unusable too
            load_cache(path).map_err(|cache_error| {
                warn!("Unable to read cached prices {path:?}: {cache_error}");
                e
            })
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn load_cache(path: &Path) -> Result<LoadResult, PriceSourceError> {
    let files = load_from_zip(fs::File::open(path)?)?;
    info!("prices loaded from cache {path:?}");
    Ok(files)
}

/// HTTP client that gives up on a server that stops answering.
#[cfg(not(target_arch = "wasm32"))]
fn http_agent(read_timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_resolve(Some(CONNECT_TIMEOUT))
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(read_timeout))
        .build()
        .new_agent()
}

/// `index.json` is published next to the archives: `{"france": {"modified": "...", ...}, ...}`.
#[cfg(not(target_arch = "wasm32"))]
fn index_url_and_country(url: &str) -> Option<(String, String)> {
    let (base, file) = url.rsplit_once('/')?;
    let country = file.strip_suffix(".zip")?;
    Some((format!("{base}/index.json"), country.to_string()))
}

/// Last modification date of the country of `url` according to the remote index
/// (`None` if the index has no entry for it).
#[cfg(not(target_arch = "wasm32"))]
fn fetch_remote_modified(url: &str) -> Result<Option<String>, PriceSourceError> {
    let Some((index_url, country)) = index_url_and_country(url) else {
        return Ok(None);
    };
    info!("Reading prices index {index_url}");
    let body = http_agent(READ_TIMEOUT)
        .get(&index_url)
        .call()
        .map_err(|e| PriceSourceError::Http(e.to_string()))?
        .body_mut()
        .with_config()
        .limit(MAX_INDEX_SIZE)
        .read_to_string()
        .map_err(|e| PriceSourceError::Http(e.to_string()))?;
    parse_modified(&body, &country)
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_modified(index: &str, country: &str) -> Result<Option<String>, PriceSourceError> {
    let json: serde_json::Value =
        serde_json::from_str(index).map_err(|e| PriceSourceError::Http(e.to_string()))?;
    Ok(json
        .get(country)
        .and_then(|c| c.get("modified"))
        .and_then(|m| m.as_str())
        .map(str::to_string))
}

/// Sidecar file of a cached archive holding the `modified` date it was downloaded at.
#[cfg(not(target_arch = "wasm32"))]
fn modified_path(cache: &Path) -> PathBuf {
    cache.with_extension("modified")
}

#[cfg(not(target_arch = "wasm32"))]
fn read_cached_modified(cache: &Path) -> Option<String> {
    fs::read_to_string(modified_path(cache))
        .ok()
        .map(|s| s.trim().to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn store_cached_modified(cache: &Path, modified: Option<&str>) {
    let path = modified_path(cache);
    let result = match modified {
        Some(m) => fs::write(&path, m),
        None => fs::remove_file(&path).or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        }),
    };
    if let Err(e) = result {
        warn!("Unable to store cache version {path:?}: {e}");
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn store_cache(path: &Path, bytes: &[u8]) {
    match write_cache(path, bytes) {
        Ok(()) => info!("prices cached in {path:?}"),
        Err(e) => warn!("Unable to cache prices in {path:?}: {e}"),
    }
}

#[cfg(not(target_arch = "wasm32"))]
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
#[cfg(not(target_arch = "wasm32"))]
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
#[cfg(not(target_arch = "wasm32"))]
fn cache_path(url: &str) -> Option<PathBuf> {
    let hash = url.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    Some(cache_dir()?.join(format!("prices-{hash:016x}.zip")))
}

fn is_price_file(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "tsv")
}

fn is_alias_file(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "alias.csv")
}

#[derive(Debug, Default)]
pub(crate) struct LoadResult {
    pub(crate) alias_file: Option<RawFile>,
    pub(crate) price_files: Vec<RawFile>,
}

pub(crate) fn load_from_zip(reader: impl Read + Seek) -> Result<LoadResult, PriceSourceError> {
    let mut archive = zip::ZipArchive::new(reader)?;
    let mut load_result = LoadResult::default();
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
        if is_alias_file(&path) {
            load_result.alias_file = read_raw_file(entry, &path);
        } else if is_price_file(&path) {
            if let Some(raw_file) = read_raw_file(entry, &path) {
                load_result.price_files.push(raw_file);
            }
        }
    }
    Ok(load_result)
}

/// An entry bigger than [`MAX_FILE_SIZE`] is skipped: truncated prices would look valid.
fn read_raw_file(entry: ZipFile<impl Read + Seek>, path: &PathBuf) -> Option<RawFile> {
    match read_limited(entry, MAX_FILE_SIZE) {
        Ok(content) => Some(RawFile {
            path: strip_to_prices_root(&path),
            content,
        }),
        Err(e) => {
            warn!("Unable to read zip entry {path:?}: {e}");
            None
        }
    }
}

/// Reads the whole text, failing if it is longer than `limit` bytes.
fn read_limited(reader: impl Read, limit: u64) -> std::io::Result<String> {
    let mut bytes = Vec::new();
    // one byte more than allowed, to tell a file of exactly `limit` bytes from a longer one
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(std::io::Error::other(format!("bigger than {limit} bytes")));
    }
    String::from_utf8(bytes).map_err(std::io::Error::other)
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

#[cfg(not(target_arch = "wasm32"))]
fn download(url: &str) -> Result<Vec<u8>, PriceSourceError> {
    info!("download prices from {url}");
    http_agent(READ_TIMEOUT)
        .get(url)
        .call()
        .map_err(|e| PriceSourceError::Http(e.to_string()))?
        .body_mut()
        .with_config()
        .limit(MAX_ARCHIVE_SIZE)
        .read_to_vec()
        .map_err(|e| PriceSourceError::Http(e.to_string()))
}

/// The browser's HTTP cache handles caching; `refresh` bypasses it with a unique query.
#[cfg(target_arch = "wasm32")]
fn fetch_zip(
    url: &str,
    refresh: bool,
    on_done: impl FnOnce(Result<LoadResult, PriceSourceError>) + Send + 'static,
) {
    let url = if refresh {
        let sep = if url.contains('?') { '&' } else { '?' };
        format!("{url}{sep}t={}", chrono::Utc::now().timestamp_millis())
    } else {
        url.to_string()
    };
    info!("Downloading prices from {url}");
    ehttp::fetch(ehttp::Request::get(&url), move |response| {
        let result = response
            .map_err(PriceSourceError::Http)
            .and_then(|r| {
                if r.ok {
                    Ok(r.bytes)
                } else {
                    Err(PriceSourceError::Http(format!(
                        "{url}: {} {}",
                        r.status, r.status_text
                    )))
                }
            })
            .and_then(|bytes| load_from_zip(Cursor::new(bytes)));
        on_done(result);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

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
            ("repo-main/prices/france/alias.csv", "y"),
            ("repo-main/README.md", "z"),
        ]);
        let load_result = load_from_zip(Cursor::new(data)).unwrap();
        assert_eq!(load_result.price_files.len(), 1);
        assert_eq!(
            load_result.price_files[0].path,
            PathBuf::from("france/flat/a-1,2,3,4.tsv")
        );
        assert_eq!(load_result.price_files[0].content, "x");
    }

    #[test]
    fn zip_without_prices_dir_keeps_path() {
        let data = build_zip(&[("france/flat/a.tsv", "x")]);
        let load_result = load_from_zip(Cursor::new(data)).unwrap();
        assert_eq!(
            load_result.price_files[0].path,
            PathBuf::from("france/flat/a.tsv")
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn index_url_is_next_to_the_zip() {
        assert_eq!(
            index_url_and_country("https://h/r/prices-latest/france.zip"),
            Some((
                "https://h/r/prices-latest/index.json".into(),
                "france".into()
            ))
        );
        assert_eq!(index_url_and_country("https://h/r/prices"), None);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn modified_is_read_from_index() {
        let index = r#"{"france":{"modified":"2026-12-12T19:42:46Z","size":1}}"#;
        assert_eq!(
            parse_modified(index, "france").unwrap().as_deref(),
            Some("2026-12-12T19:42:46Z")
        );
        assert_eq!(parse_modified(index, "spain").unwrap(), None);
        assert!(parse_modified("nope", "france").is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn silent_server_times_out() {
        // the connection is accepted by the system but nothing is ever answered
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let result = http_agent(Duration::from_millis(200))
            .get(&url)
            .config()
            .proxy(None)
            .build()
            .call();
        assert!(matches!(result, Err(ureq::Error::Timeout(_))), "{result:?}");
    }

    /// Serves an index announcing a newer version, and fails on the archive.
    #[cfg(not(target_arch = "wasm32"))]
    fn broken_download_server() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/france.zip", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = [0; 1024];
                let read = stream.read(&mut request).unwrap();
                let response = if request[..read].starts_with(b"GET /index.json") {
                    let body = r#"{"france":{"modified":"new"}}"#;
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                } else {
                    "HTTP/1.1 500 Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into()
                };
                stream.write_all(response.as_bytes()).unwrap();
            }
        });
        url
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn outdated_cache_is_used_when_the_download_fails() {
        let url = broken_download_server();
        let cache = std::env::temp_dir().join(format!("waze-net02-{}.zip", std::process::id()));
        fs::write(&cache, build_zip(&[("france/flat/a.tsv", "x")])).unwrap();
        store_cached_modified(&cache, Some("old"));

        let loaded = load_with_cache(&url, false, Some(&cache));
        let refreshed = load_with_cache(&url, true, Some(&cache));
        let cached_modified = read_cached_modified(&cache);
        fs::remove_file(&cache).unwrap();
        fs::remove_file(modified_path(&cache)).unwrap();

        assert_eq!(loaded.unwrap().price_files.len(), 1);
        assert!(refreshed.is_err());
        // still outdated, so the download is tried again next time
        assert_eq!(cached_modified.as_deref(), Some("old"));
    }

    #[test]
    fn too_long_content_is_refused_not_truncated() {
        assert_eq!(read_limited(&b"abcd"[..], 4).unwrap(), "abcd");
        assert!(read_limited(&b"abcde"[..], 4).is_err());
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
        assert!(matches!(
            PriceSource::parse("prices"),
            PriceSource::ZipFile(_)
        ));
    }
}
