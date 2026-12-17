//! No internet or game installation required.
use anyhow::Result;
use easylauncher_core::{
    accounts::{offline, Accounts},
    download::{run_jobs, to_url, Http, Job},
    hash::{sha1_bytes, sha1_file},
    library::{Launcher, Settings},
    manifest::Server,
    manual::{self, Missing, Scanner},
    minecraft::servers::ensure_servers,
    paths::Paths,
    progress::{noop, Event, Reporter},
};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::sync::{Arc, Mutex};

#[tokio::test]
async fn streamed_http_and_file_transfers_commit_only_verified_bytes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let jar = dir.path().join("mod.jar");
    let archive = dir.path().join("mod.zip");
    let source = dir.path().join("source");
    let size = 8 << 20;
    fs::File::create(&source)?.set_len(size)?;
    let sha = sha1_file(&source)?.ok_or_else(|| anyhow::anyhow!("source disappeared"))?;
    let url = to_url(&source.to_string_lossy())?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let http_url = format!("http://{}/mod.jar", listener.local_addr()?);
    let response = std::thread::spawn(move || -> Result<()> {
        let (mut socket, _) = listener.accept()?;
        for line in BufReader::new(&socket).lines() {
            if line?.is_empty() {
                break;
            }
        }
        write!(socket, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n")?;
        for _ in 0..size / 8192 {
            socket.write_all(b"2000\r\n")?;
            socket.write_all(&[0; 8192])?;
            socket.write_all(b"\r\n")?;
        }
        socket.write_all(b"0\r\n\r\n")?;
        Ok(())
    });
    let http = Http::new();
    tokio::try_join!(http.to_file(&http_url, &jar, Some(&sha), Some(size)), http.to_file(&url, &archive, Some(&sha), Some(size)),)?;
    response.join().map_err(|_| anyhow::anyhow!("server failed"))??;
    assert_eq!(sha1_file(&jar)?, Some(sha.clone()));
    assert_eq!(sha1_file(&archive)?, Some(sha.clone()));
    fs::write(&source, b"wrong")?;
    assert!(http.to_file(&url, &jar, Some(&sha), None).await.is_err());
    assert!(http.to_file(&url, &jar, None, Some(4)).await.is_err());
    assert!(http.to_file(&url, &jar, None, Some(6)).await.is_err());
    assert_eq!(sha1_file(&jar)?, Some(sha));
    assert_eq!(fs::read_dir(dir.path())?.count(), 3, "no partial files left behind");
    Ok(())
}

#[tokio::test]
async fn four_thousand_jobs_report_monotonic_bounded_progress() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let dest = dir.path().join("existing");
    fs::write(&dest, b"x")?;
    let job = Job { urls: vec![], dest, sha1: Some(sha1_bytes(b"x")), size: Some(1) };
    let events = Arc::new(Mutex::new(Vec::new()));
    let output = events.clone();
    let report: Reporter = Arc::new(move |e| {
        if let Event::Progress { done, total } = e {
            output.lock().unwrap_or_else(|e| e.into_inner()).push((done, total));
        }
    });
    let start = std::time::Instant::now();
    run_jobs(&Http::new(), vec![job.clone(); 4000], &report).await?;
    let elapsed = start.elapsed();
    let events = events.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert_eq!(events.first(), Some(&(0, 4000)));
    assert_eq!(events.last(), Some(&(4000, 4000)));
    assert!(events.iter().zip(events.iter().skip(1)).all(|(a, b)| a.0 < b.0));
    assert!(events.len() as u128 <= 2 + elapsed.as_millis() / 60);
    println!("4000 jobs, {} progress events", events.len());
    let huge = Job { size: Some(u64::MAX), ..job };
    assert!(run_jobs(&Http::new(), vec![huge; 2], &noop()).await.is_err());
    Ok(())
}

#[test]
fn settings_cache_notices_external_edits_and_accounts_are_private() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let paths = Paths::new(dir.path());
    let launcher = Launcher::new(paths.clone());
    let settings = Settings::default();
    launcher.save_settings(&settings)?;
    let file = paths.settings_file();
    let before = file.metadata()?.modified()?;
    for _ in 0..100 {
        launcher.save_settings(&launcher.settings()?)?;
    }
    assert_eq!(file.metadata()?.modified()?, before);
    fs::write(&file, br#"{"defaultMemoryMb":2048}"#)?;
    assert_eq!(launcher.settings()?.default_memory_mb, 2048);
    fs::write(&file, b"{")?;
    assert!(launcher.settings().is_err());
    assert_eq!(fs::read(&file)?, b"{");
    assert!(launcher.uninstall("..").is_err());
    assert!(launcher.instance_settings("/tmp").is_err());
    let mut store = Accounts::default();
    store.upsert(offline("Player")?);
    store.save(&paths)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(paths.accounts_file().metadata()?.permissions().mode() & 0o777, 0o600);
    }
    fs::write(paths.accounts_file(), br#"{"accounts":["#)?;
    assert!(Accounts::load(&paths).is_err());
    Ok(())
}

#[test]
fn malformed_nbt_never_replaces_player_data() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("servers.dat");
    let server = Server { name: "test".into(), address: "localhost".into() };
    for bad in [vec![10, 0], vec![10, 0, 0, 7, 0, 0, 127, 255, 255, 255], [10, 0, 0].repeat(5000)] {
        fs::write(&file, &bad)?;
        assert!(ensure_servers(dir.path(), std::slice::from_ref(&server)).is_err());
        assert_eq!(fs::read(&file)?, bad);
    }
    Ok(())
}

#[test]
fn manual_rescan_finds_in_place_changes_and_rejects_bad_cache() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let paths = Paths::new(dir.path().join("data"));
    let dirs = [dir.path().join("downloads")];
    fs::create_dir(&dirs[0])?;
    let source = dirs[0].join("candidate.jar");
    let sha = sha1_bytes(b"right");
    let item = Missing { path: "mod.jar".into(), name: "mod".into(), page: String::new(), filename: None, sha1: sha.clone(), size: 5 };
    let mut scanner = Scanner::default();
    fs::write(&source, b"wrong")?;
    let wanted = std::slice::from_ref(&item);
    assert!(scanner.scan(&paths, &dirs, wanted)?.is_empty());
    assert!(scanner.scan(&paths, &dirs, wanted)?.is_empty());
    fs::write(&source, b"right")?;
    assert_eq!(scanner.scan(&paths, &dirs, wanted)?, vec![sha.clone()]);
    fs::write(paths.object(&sha)?, b"wrong")?;
    assert!(scanner.scan(&paths, &[], wanted)?.is_empty());
    assert_eq!(manual::import(&paths, &source, wanted)?, Some(sha));
    for h in ["", "é", "💥", "../escape"] {
        assert!(paths.object(h).is_err());
    }
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn local_play_prepares_once_and_offline_play_uses_the_installed_pack() -> Result<()> {
    use easylauncher_core::{library::InstanceSettings, minecraft::install::version_json_path};
    use std::sync::atomic::{AtomicUsize, Ordering};

    let dir = tempfile::tempdir()?;
    let paths = Paths::new(dir.path().join("data"));
    let launcher = Launcher::new(paths.clone());
    let mut store = Accounts::default();
    store.upsert(offline("Test")?);
    store.save(&paths)?;
    let pack = dir.path().join("pack.json");
    fs::write(&pack, br#"{"schema":1,"id":"local","name":"Local","version":"1","minecraft":{"version":"legacy"}}"#)?;
    let url = to_url(&pack.to_string_lossy())?;
    let version = version_json_path(&paths, "legacy")?;
    let index = paths.assets().join("indexes/legacy.json");
    let data = b"example sound";
    let hash = sha1_bytes(data);
    let sound = paths.assets().join("objects").join(easylauncher_core::hash::prefix(&hash)?).join(&hash);
    fs::create_dir_all(paths.versions().join("legacy"))?;
    fs::create_dir_all(paths.assets().join("indexes"))?;
    fs::create_dir_all(sound.parent().ok_or_else(|| anyhow::anyhow!("object directory"))?)?;
    fs::write(&sound, data)?;
    fs::write(
        &index,
        serde_json::to_string(&serde_json::json!({
            "virtual": true, "map_to_resources": true,
            "objects": {"sounds/sample.ogg": {"hash": hash, "size": data.len()}}
        }))?,
    )?;
    fs::write(&version, br#"{"id":"legacy","mainClass":"Example","assetIndex":{"id":"legacy","url":"file:///missing"}}"#)?;
    launcher.save_instance_settings("local", &InstanceSettings { java_path: Some("/usr/bin/true".into()), ..Default::default() })?;
    let prepares = Arc::new(AtomicUsize::new(0));
    let count = prepares.clone();
    let report: Reporter = Arc::new(move |e| {
        if matches!(e, Event::Stage { text } if text == "Preparing Minecraft") {
            count.fetch_add(1, Ordering::Relaxed);
        }
    });
    assert_eq!(launcher.play(&url, "local", &report).await?, 0);
    assert_eq!(prepares.load(Ordering::Relaxed), 1);
    assert_eq!(fs::read(paths.instance("local").join("resources/sounds/sample.ogg"))?, data);

    // A definite HTTP failure should fall back. Malformed input should not.
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let offline_url = format!("http://{}/pack.json", listener.local_addr()?);
    let server = std::thread::spawn(move || -> Result<()> {
        let (mut socket, _) = listener.accept()?;
        for line in BufReader::new(&socket).lines() {
            if line?.is_empty() {
                break;
            }
        }
        socket.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")?;
        Ok(())
    });
    assert_eq!(launcher.play(&offline_url, "local", &report).await?, 0);
    server.join().map_err(|_| anyhow::anyhow!("server failed"))??;
    assert_eq!(prepares.load(Ordering::Relaxed), 2);
    fs::write(pack, b"{")?;
    assert!(launcher.play(&url, "local", &report).await.is_err());
    assert_eq!(prepares.load(Ordering::Relaxed), 2);
    Ok(())
}

#[test]
fn manual_scan_sees_newly_added_file_and_skips_bad_entries() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let paths = Paths::new(dir.path().join("data"));
    let dl = dir.path().join("downloads");
    fs::create_dir(&dl)?;
    let sha = sha1_bytes(b"exact");
    let item = Missing { path: "m.jar".into(), name: "m".into(), page: String::new(), filename: None, sha1: sha.to_uppercase(), size: 5 };
    let mut scanner = Scanner::default();
    assert!(scanner.scan(&paths, std::slice::from_ref(&dl), std::slice::from_ref(&item))?.is_empty());
    // Immediately create the file in the same tick/second: Scanner must see it (no stale dir cache).
    fs::write(dl.join("new.jar"), b"exact")?;
    assert_eq!(scanner.scan(&paths, std::slice::from_ref(&dl), std::slice::from_ref(&item))?, vec![item.sha1.clone()]);
    Ok(())
}

#[test]
fn servers_preserves_first_duplicate_and_rejects_symlink() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let servers = [
        Server { name: "First".into(), address: "mc.example.org".into() },
        Server { name: "Second".into(), address: "MC.EXAMPLE.ORG".into() },
    ];
    ensure_servers(dir.path(), &servers)?;
    let root: std::collections::HashMap<String, fastnbt::Value> = fastnbt::from_bytes(&fs::read(dir.path().join("servers.dat"))?)?;
    let fastnbt::Value::List(list) = &root["servers"] else { panic!("expected list") };
    assert_eq!(list.len(), 1);
    let fastnbt::Value::Compound(entry) = &list[0] else { panic!("expected compound") };
    assert_eq!(entry.get("name"), Some(&fastnbt::Value::String("First".into())));
    #[cfg(unix)]
    {
        let dir2 = tempfile::tempdir()?;
        std::os::unix::fs::symlink(dir.path().join("servers.dat"), dir2.path().join("servers.dat"))?;
        assert!(ensure_servers(dir2.path(), &servers).is_err());
    }
    Ok(())
}
