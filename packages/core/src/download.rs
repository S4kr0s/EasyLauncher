//! HTTP(S) and file:// fetching with streaming hash verification and bounded parallelism.
use crate::progress::{Event, Reporter};
use crate::{fs_util, hash};
use anyhow::{anyhow, bail, ensure, Context, Result};
use futures::{StreamExt, TryStreamExt};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tokio_util::io::{StreamReader, SyncIoBridge};
use url::Url;

pub const PARALLEL: usize = 12;

#[derive(Clone, Default)]
pub struct Http;

pub(crate) fn network_error(e: &anyhow::Error) -> bool {
    use std::io::ErrorKind::ConnectionAborted;
    e.is::<reqwest::Error>()
        || e.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == ConnectionAborted)
        || e.downcast_ref::<serde_json::Error>().is_some_and(|e| e.io_error_kind() == Some(ConnectionAborted))
}

impl Http {
    pub fn new() -> Self { Self }

    pub fn client(&self) -> Result<&'static reqwest::Client> {
        static CLIENT: OnceLock<reqwest::Result<reqwest::Client>> = OnceLock::new();
        CLIENT.get_or_init(|| reqwest::Client::builder().user_agent(crate::USER_AGENT).connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(60)).build())
            .as_ref().map_err(|e| anyhow!("HTTP client: {e}"))
    }

    async fn get<T: Send + 'static>(&self, url: &str, read: impl Fn(&mut dyn Read) -> Result<T> + Clone + Send + 'static) -> Result<T> {
        let u = Url::parse(url).with_context(|| format!("bad url {url}"))?;
        if u.scheme() == "file" {
            let path = u.to_file_path().map_err(|_| anyhow!("bad file url {url}"))?;
            return tokio::task::spawn_blocking(move || read(&mut std::fs::File::open(path)?)).await?.with_context(|| format!("reading {url}"));
        }
        for retries in 0..=2u64 {
            let res = match self.client()?.get(u.clone()).send().await.and_then(reqwest::Response::error_for_status) {
                Ok(r) => read_response(r, read.clone()).await,
                Err(e) if e.status().is_some_and(|s| s.is_client_error()) => return Err(e).context("downloading"),
                Err(e) => Err(e.into()),
            };
            match res {
                Err(e) if retries < 2 && network_error(&e) => tokio::time::sleep(Duration::from_millis(500 * (retries + 1))).await,
                res => return res.with_context(|| format!("fetching {url}")),
            }
        }
        bail!("fetching {url}")
    }

    pub async fn json<T: serde::de::DeserializeOwned + Send + 'static>(&self, url: &str) -> Result<T> { self.get(url, |r| fs_util::parse_json(r)).await }

    pub async fn to_file(&self, url: &str, dest: &Path, sha1: Option<&str>, size: Option<u64>) -> Result<()> {
        let (dest, sha1) = (dest.to_owned(), sha1.map(str::to_owned));
        self.get(url, move |input| fs_util::atomic(&dest, |out| {
            let got = hash::transfer(input, out, size)?;
            ensure!(sha1.as_deref().is_none_or(|h| got.eq_ignore_ascii_case(h)), "hash mismatch (expected {}, got {got})", sha1.as_deref().unwrap_or_default());
            Ok(())
        })).await
    }
}

async fn read_response<T: Send + 'static>(r: reqwest::Response, read: impl FnOnce(&mut dyn Read) -> Result<T> + Send + 'static) -> Result<T> {
    let mut input = SyncIoBridge::new(StreamReader::new(r.bytes_stream().map_err(|e| std::io::Error::new(std::io::ErrorKind::ConnectionAborted, e))));
    tokio::task::spawn_blocking(move || read(&mut input)).await?
}

pub async fn response_json<T: serde::de::DeserializeOwned + Send + 'static>(r: reqwest::Response) -> Result<T> { read_response(r, |i| fs_util::parse_json(i)).await }

pub fn resolve(base: &str, rel: &str) -> Result<String> {
    if let Ok(u) = Url::parse(rel) { return Ok(u.to_string()); }
    Ok(Url::parse(base).with_context(|| format!("bad base url {base}"))?.join(rel)?.to_string())
}

pub fn to_url(loc: &str) -> Result<String> {
    if let Ok(u) = Url::parse(loc) { if u.scheme().len() > 1 { return Ok(u.to_string()); } }
    let p = std::fs::canonicalize(loc).with_context(|| format!("{loc} is neither a URL nor an existing path"))?;
    Url::from_file_path(&p).map(|u| u.to_string()).map_err(|_| anyhow!("cannot turn {} into a URL", p.display()))
}

#[derive(Clone, Debug)]
pub struct Job { pub urls: Vec<String>, pub dest: PathBuf, pub sha1: Option<String>, pub size: Option<u64> }

impl Job {
    fn present(&self) -> Result<bool> {
        let meta = match self.dest.metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e.into()),
        };
        if !meta.is_file() || self.size.is_some_and(|n| n != meta.len()) { return Ok(false); }
        self.sha1.as_deref().map_or(Ok(true), |h| hash::verified_hash(&self.dest, &meta).map(|g| g.is_some_and(|g| g.eq_ignore_ascii_case(h))))
    }

    async fn fetch(self, http: &Http) -> Result<u64> {
        let (job, ok) = tokio::task::spawn_blocking(move || self.present().map(|ok| (self, ok))).await??;
        let size = job.size.unwrap_or_default();
        if ok { return Ok(size); }
        let mut urls = job.urls.iter().peekable();
        while let Some(url) = urls.next() {
            match http.to_file(url, &job.dest, job.sha1.as_deref(), job.size).await {
                Err(_) if urls.peek().is_some() => continue,
                res => return res.map(|_| size),
            }
        }
        bail!("{} is missing and has no download url", job.dest.display())
    }
}

pub async fn run_jobs(http: &Http, jobs: Vec<Job>, r: &Reporter) -> Result<()> {
    let total = jobs.iter().try_fold(0u64, |sum, j| sum.checked_add(j.size.unwrap_or_default())).context("download size overflow")?;
    let mut pending = futures::stream::iter(jobs.into_iter().map(|j| j.fetch(http))).buffer_unordered(PARALLEL);
    let (mut last, mut done, mut sent) = (Instant::now(), 0, 0);
    r(Event::Progress { done, total });
    while let Some(res) = pending.next().await {
        done += res?;
        if done != sent && last.elapsed() >= Duration::from_millis(60) {
            r(Event::Progress { done, total });
            last = Instant::now();
            sent = done;
        }
    }
    if done != sent { r(Event::Progress { done, total }); }
    Ok(())
}
