//! HTTP(S) and file:// fetching with hash verification and bounded parallelism.

use crate::progress::{Event, Reporter};
use crate::{fs_util, hash};
use anyhow::{bail, ensure, Context, Result};
use futures::{StreamExt, TryStreamExt};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tokio_util::io::{StreamReader, SyncIoBridge};
use url::Url;

pub const PARALLEL: usize = 12;

/// Lazily shared across launchers, account requests and the author CLI.
#[derive(Clone, Default)]
pub struct Http;

pub(crate) fn network_error(error: &anyhow::Error) -> bool {
    use std::io::ErrorKind::ConnectionAborted;
    error.is::<reqwest::Error>()
        || error.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == ConnectionAborted)
        || error.downcast_ref::<serde_json::Error>().is_some_and(|e| e.io_error_kind() == Some(ConnectionAborted))
}

impl Http {
    pub fn new() -> Self {
        Self
    }

    pub fn client(&self) -> Result<&'static reqwest::Client> {
        static CLIENT: OnceLock<reqwest::Result<reqwest::Client>> = OnceLock::new();
        CLIENT
            .get_or_init(|| {
                reqwest::Client::builder()
                    .user_agent(crate::USER_AGENT)
                    .connect_timeout(Duration::from_secs(15))
                    .read_timeout(Duration::from_secs(60))
                    .build()
            })
            .as_ref()
            .map_err(|e| anyhow::anyhow!("HTTP client: {e}"))
    }

    async fn get<T: Send + 'static>(&self, url: &str, read: impl Fn(&mut dyn Read) -> Result<T> + Clone + Send + 'static) -> Result<T> {
        let u = Url::parse(url).with_context(|| format!("bad url {url}"))?;
        if u.scheme() == "file" {
            let path = u.to_file_path().map_err(|_| anyhow::anyhow!("bad file url {url}"))?;
            return tokio::task::spawn_blocking(move || read(&mut std::fs::File::open(path)?)).await?.with_context(|| format!("reading {url}"));
        }
        let mut retries = 0;
        loop {
            let result = match self.client()?.get(u.clone()).send().await.and_then(reqwest::Response::error_for_status) {
                Ok(response) => read_response(response, read.clone()).await,
                Err(e) if e.status().is_some_and(|s| s.is_client_error()) => return Err(e).context("downloading"),
                Err(e) => Err(e.into()),
            };
            match result {
                Err(e) if retries < 2 && network_error(&e) => {
                    retries += 1;
                    tokio::time::sleep(Duration::from_millis(500 * retries)).await;
                }
                result => return result.with_context(|| format!("fetching {url}")),
            }
        }
    }

    pub async fn json<T: serde::de::DeserializeOwned + Send + 'static>(&self, url: &str) -> Result<T> {
        self.get(url, |input| fs_util::parse_json(input)).await
    }

    pub async fn to_file(&self, url: &str, dest: &Path, sha1: Option<&str>, size: Option<u64>) -> Result<()> {
        let dest = dest.to_owned();
        let sha1 = sha1.map(str::to_owned);
        self.get(url, move |input| {
            fs_util::atomic(&dest, |out| {
                let got = hash::transfer(input, out, size)?;
                if let Some(h) = &sha1 {
                    ensure!(got.eq_ignore_ascii_case(h), "hash mismatch (expected {h}, got {got})");
                }
                Ok(())
            })
        })
        .await
    }
}

// Pull the next HTTP chunk only as fast as the file writer or JSON decoder
// consumes it. Blocking filesystem and parser work stays off Tokio's workers.
async fn read_response<T: Send + 'static>(response: reqwest::Response, read: impl FnOnce(&mut dyn Read) -> Result<T> + Send + 'static) -> Result<T> {
    let chunks = response.bytes_stream().map_err(|e| std::io::Error::new(std::io::ErrorKind::ConnectionAborted, e));
    let mut input = SyncIoBridge::new(StreamReader::new(chunks));
    tokio::task::spawn_blocking(move || read(&mut input)).await?
}

pub async fn response_json<T: serde::de::DeserializeOwned + Send + 'static>(response: reqwest::Response) -> Result<T> {
    read_response(response, |input| fs_util::parse_json(input)).await
}

/// Resolves a possibly relative URL against a base URL.
pub fn resolve(base: &str, rel: &str) -> Result<String> {
    if let Ok(u) = Url::parse(rel) {
        return Ok(u.to_string());
    }
    let b = Url::parse(base).with_context(|| format!("bad base url {base}"))?;
    Ok(b.join(rel)?.to_string())
}

/// Turns a user-entered location (URL or local path) into a URL.
pub fn to_url(loc: &str) -> Result<String> {
    if let Ok(u) = Url::parse(loc) {
        if u.scheme().len() > 1 {
            return Ok(u.to_string());
        }
    }
    let p = std::fs::canonicalize(loc).with_context(|| format!("{loc} is neither a URL nor an existing path"))?;
    Url::from_file_path(&p).map(|u| u.to_string()).map_err(|_| anyhow::anyhow!("cannot turn {} into a URL", p.display()))
}

#[derive(Clone, Debug)]
pub struct Job {
    pub urls: Vec<String>,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

impl Job {
    fn present(&self) -> Result<bool> {
        let meta = match self.dest.metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e.into()),
        };
        if !meta.is_file() || self.size.is_some_and(|n| n != meta.len()) {
            return Ok(false);
        }
        let Some(h) = &self.sha1 else { return Ok(true) };
        Ok(hash::verified_hash(&self.dest, &meta)?.is_some_and(|g| g.eq_ignore_ascii_case(h)))
    }

    async fn fetch(self, http: &Http) -> Result<u64> {
        let (job, ok) = tokio::task::spawn_blocking(move || self.present().map(|ok| (self, ok))).await??;
        let size = job.size.unwrap_or_default();
        if ok {
            return Ok(size);
        }
        let mut urls = job.urls.iter().peekable();
        while let Some(url) = urls.next() {
            match http.to_file(url, &job.dest, job.sha1.as_deref(), job.size).await {
                Err(_) if urls.peek().is_some() => continue,
                result => return result.map(|_| size),
            }
        }
        bail!("{} is missing and has no download url", job.dest.display())
    }
}

/// Deliver phase boundaries immediately and coalesce intermediate byte totals.
pub async fn run_jobs(http: &Http, jobs: Vec<Job>, r: &Reporter) -> Result<()> {
    let total = jobs.iter().try_fold(0u64, |sum, j| sum.checked_add(j.size.unwrap_or_default())).context("download size overflow")?;
    let mut pending = futures::stream::iter(jobs.into_iter().map(|j| j.fetch(http))).buffer_unordered(PARALLEL);
    let mut last = Instant::now();
    let (mut done, mut sent) = (0, 0);
    r(Event::Progress { done, total });
    let mut error = None;
    while let Some(result) = pending.next().await {
        match result {
            Ok(n) => done += n,
            Err(e) => {
                error.get_or_insert(e);
            }
        }
        if done != sent && last.elapsed() >= Duration::from_millis(60) {
            r(Event::Progress { done, total });
            last = Instant::now();
            sent = done;
        }
    }
    if done != sent {
        r(Event::Progress { done, total });
    }
    error.map_or(Ok(()), Err)
}
