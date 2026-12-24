//! End-to-end check of the app's core promise: indexing, thumbnails, export,
//! "open in another app", clearing the cache and removing a folder never
//! change a byte, a timestamp or the file list of the Takeout folder.

use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use crate::api;
use crate::export::{self, ExportOptions};
use crate::state::AppState;

/// A valid 1×1 GIF, small enough to inline and decodable everywhere.
const GIF: &[u8] = &[
    0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00,
    0x21, 0xF9, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2C, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02,
    0x02, 0x44, 0x01, 0x00, 0x3B,
];

/// Everything about every file and folder that a careless app could change:
/// contents, size, dates, permissions and, on Unix, the change time, which
/// moves on any write, rename, link or attribute change and can't be set back.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime, bool, i128)> {
    walkdir::WalkDir::new(root)
        .into_iter()
        .flatten()
        .map(|e| {
            let md = std::fs::symlink_metadata(e.path()).unwrap();
            let bytes = if md.is_file() { std::fs::read(e.path()).unwrap() } else { Vec::new() };
            #[cfg(unix)]
            let changed = {
                use std::os::unix::fs::MetadataExt;
                md.ctime() as i128 * 1_000_000_000 + md.ctime_nsec() as i128
            };
            #[cfg(not(unix))]
            let changed = 0;
            (e.path().to_path_buf(), (bytes, md.modified().unwrap(), md.permissions().readonly(), changed))
        })
        .collect()
}

fn fresh(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("tv-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

fn scanned(state: &AppState) {
    wait("scan", || !state.scan.lock().unwrap().running && !state.scan_again.load(Ordering::SeqCst));
}

fn ints(state: &AppState, sql: &str) -> Vec<i64> {
    state
        .db
        .read(|c| {
            let mut st = c.prepare(sql)?;
            let rows = st.query_map([], |r| r.get(0))?;
            rows.collect()
        })
        .unwrap()
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let t = Instant::now();
    while !done() {
        assert!(t.elapsed() < Duration::from_secs(60), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn export_to(state: &Arc<AppState>, ids: &[i64], dest: &Path, format: &str) -> Result<(), String> {
    let opts: ExportOptions = serde_json::from_value(json!({ "format": format, "includeMotion": true })).unwrap();
    export::start(state, ids.to_vec(), dest.to_path_buf(), opts)?;
    wait("export", || !state.export.lock().unwrap().running);
    Ok(())
}

#[test]
fn originals_are_never_modified() {
    let base = std::env::temp_dir().join(format!("tv-safety-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let takeout = base.join("Takeout");
    let photos = takeout.join("Google Photos");
    let y2020 = photos.join("Photos from 2020");
    let trip = photos.join("Trip");
    for d in [&y2020, &trip, &photos.join("Photos from 2021")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(y2020.join("IMG_1.gif"), GIF).unwrap();
    std::fs::write(
        y2020.join("IMG_1.gif.json"),
        r#"{"title":"IMG_1.gif","photoTakenTime":{"timestamp":"1600000000"},"favorited":true}"#,
    )
    .unwrap();
    std::fs::write(trip.join("IMG_1.gif"), GIF).unwrap();
    std::fs::write(trip.join("metadata.json"), r#"{"title":"Trip"}"#).unwrap();
    let mut other = GIF.to_vec();
    other.extend_from_slice(b"different");
    std::fs::write(photos.join("Photos from 2021/IMG_2.gif"), &other).unwrap();
    let before = snapshot(&takeout);

    let state = AppState::open(&base.join("data")).unwrap();
    api::add_source(&state, photos.to_str().unwrap()).unwrap();
    wait("scan", || !state.scan.lock().unwrap().running);
    assert_eq!(state.scan.lock().unwrap().error, None);
    let ids: Vec<i64> = state
        .db
        .read(|c| {
            let mut st = c.prepare("SELECT id FROM items WHERE hidden=0")?;
            let rows = st.query_map([], |r| r.get(0))?;
            rows.collect()
        })
        .unwrap();
    assert_eq!(ids.len(), 2, "the album copy is a duplicate of the year-folder photo");

    state.queue_all_thumbs();
    wait("thumbnails", || {
        let (done, total, _) = state.thumbs.progress();
        done >= total
    });

    let out = base.join("Exports");
    export_to(&state, &ids, &out, "original").unwrap();
    export_to(&state, &ids, &out, "original").unwrap();
    export_to(&state, &ids, &out, "png").unwrap();
    let exported: Vec<String> = std::fs::read_dir(&out)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(exported.contains(&"IMG_1 (2).gif".to_string()), "second export got new names: {exported:?}");
    assert!(!exported.iter().any(|n| n.ends_with(".partial")), "no leftovers: {exported:?}");
    assert_eq!(state.export.lock().unwrap().failed, 0);

    let inside = y2020.join("exported");
    assert!(export_to(&state, &ids, &inside, "original").is_err(), "exporting into the library is refused");
    assert!(!inside.exists());

    let copy = api::open_copy(&state, ids[0]).unwrap();
    assert!(copy.starts_with(state.open_copies_dir()));
    assert!(std::fs::metadata(&copy).unwrap().permissions().readonly());

    api::dispatch(&state, "clear_cache", json!({})).map(|_| ()).unwrap();
    let sid: i64 = state.db.read(|c| c.query_row("SELECT id FROM sources", [], |r| r.get(0))).unwrap();
    api::dispatch(&state, "remove_source", json!({ "id": sid })).map(|_| ()).unwrap();

    assert_eq!(before, snapshot(&takeout), "the Takeout folder must be untouched");
    state.clean_open_copies();
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn empty_looking_folder_keeps_its_index() {
    let base = std::env::temp_dir().join(format!("tv-mount-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let lib = base.join("Photos from 2019");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("a.gif"), GIF).unwrap();

    let state = AppState::open(&base.join("data")).unwrap();
    api::add_source(&state, base.to_str().unwrap()).unwrap_err(); // contains our data folder
    api::add_source(&state, lib.to_str().unwrap()).unwrap();
    wait("scan", || !state.scan.lock().unwrap().running);
    let count = |s: &AppState| -> i64 { s.db.read(|c| c.query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))).unwrap() };
    assert_eq!(count(&state), 1);

    // Simulate a drive that mounts with nothing readable on it.
    std::fs::rename(lib.join("a.gif"), base.join("a.gif")).unwrap();
    assert!(crate::scan::start(&state));
    wait("rescan", || !state.scan.lock().unwrap().running);
    assert_eq!(count(&state), 1, "entries are kept when a folder suddenly looks empty");
    let _ = std::fs::remove_dir_all(&base);
}

/// Two different photos that share a size and their first 128 KB are both
/// shown; only a true copy is folded away.
#[test]
fn look_alikes_are_not_hidden() {
    let base = fresh("alike");
    let year = base.join("lib/Photos from 2020");
    let trip = base.join("lib/Trip");
    std::fs::create_dir_all(&year).unwrap();
    std::fs::create_dir_all(&trip).unwrap();
    for big in [200 * 1024usize, 9 * 1024 * 1024] {
        let mut a = GIF.to_vec();
        a.resize(big, 0);
        let mut b = a.clone();
        b[big - 1000] = 1; // differs near the end only
        std::fs::write(year.join(format!("scan{big}_a.gif")), &a).unwrap();
        std::fs::write(year.join(format!("scan{big}_b.gif")), &b).unwrap();
        std::fs::write(trip.join(format!("scan{big}_a.gif")), &a).unwrap();
    }
    let state = AppState::open(&base.join("data")).unwrap();
    api::add_source(&state, base.join("lib").to_str().unwrap()).unwrap();
    scanned(&state);
    assert_eq!(state.scan.lock().unwrap().error, None);
    assert_eq!(ints(&state, "SELECT COUNT(*) FROM items WHERE hidden=0"), [4]);
    assert_eq!(ints(&state, "SELECT COUNT(*) FROM items WHERE hidden=1"), [2]);
    // Separate thumbnails, too.
    assert_eq!(ints(&state, "SELECT COUNT(DISTINCT fp) FROM items"), [4]);
    // A rescan keeps it that way.
    assert!(crate::scan::start(&state));
    scanned(&state);
    assert_eq!(ints(&state, "SELECT COUNT(*) FROM items WHERE hidden=0"), [4]);
    let _ = std::fs::remove_dir_all(&base);
}

/// Removing a folder while it is being scanned must not bring it back, and its
/// ids must never be handed to other photos.
#[test]
fn folders_changed_during_a_scan() {
    let base = fresh("midscan");
    let (one, two) = (base.join("one"), base.join("two"));
    for (dir, n) in [(&one, 400), (&two, 20)] {
        std::fs::create_dir_all(dir).unwrap();
        for i in 0..n {
            let mut g = GIF.to_vec();
            g.extend_from_slice(format!("{}{i}", dir.display()).as_bytes());
            std::fs::write(dir.join(format!("{i}.gif")), g).unwrap();
        }
    }
    let state = AppState::open(&base.join("data")).unwrap();
    let source = |s: &AppState| ints(s, "SELECT id FROM sources")[0];

    api::add_source(&state, one.to_str().unwrap()).unwrap();
    scanned(&state);
    let highest = ints(&state, "SELECT MAX(id) FROM items")[0];
    assert_eq!(highest, 400);
    api::dispatch(&state, "remove_source", json!({ "id": source(&state) })).map(|_| ()).unwrap();

    for _ in 0..5 {
        api::add_source(&state, one.to_str().unwrap()).unwrap();
        api::dispatch(&state, "remove_source", json!({ "id": source(&state) })).map(|_| ()).unwrap();
        scanned(&state);
        assert_eq!(ints(&state, "SELECT COUNT(*) FROM items"), [0]);
    }

    // A folder added mid-scan is picked up without pressing Rescan.
    api::add_source(&state, one.to_str().unwrap()).unwrap();
    api::add_source(&state, two.to_str().unwrap()).unwrap();
    scanned(&state);
    assert_eq!(ints(&state, "SELECT COUNT(*) FROM items"), [420]);
    assert!(ints(&state, "SELECT MIN(id) FROM items")[0] > highest);
    let _ = std::fs::remove_dir_all(&base);
}

/// An index made by v0.2.0 (without the `deep` column) opens and keeps its data.
#[test]
fn upgrades_an_older_index() {
    let base = fresh("upgrade");
    let state = AppState::open(&base).unwrap();
    state.db.set_setting("drive_mode", "gentle").unwrap();
    state.db.write(|c| c.execute_batch("ALTER TABLE items DROP COLUMN deep")).unwrap();
    drop(state);
    let state = AppState::open(&base).unwrap();
    assert_eq!(ints(&state, "SELECT COUNT(deep) FROM items"), [0]);
    assert_eq!(state.db.setting("drive_mode").as_deref(), Some("gentle"));
    let _ = std::fs::remove_dir_all(&base);
}

/// Every spelling of a path into the library is refused as an export folder.
#[test]
fn exports_stay_out_of_the_library() {
    let base = fresh("dest").canonicalize().unwrap();
    let lib = base.join("Takeout");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("a.gif"), GIF).unwrap();
    let state = AppState::open(&base.join("data")).unwrap();
    api::add_source(&state, lib.to_str().unwrap()).unwrap();
    scanned(&state);
    let mut bad = vec![
        lib.clone(),
        lib.join("new/deeper"),
        base.join("missing/../Takeout/new"),
        PathBuf::from("relative"),
        PathBuf::new(),
        base.join("data/exports"),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&lib, base.join("link")).unwrap();
        bad.push(base.join("link/new"));
    }
    #[cfg(target_os = "macos")]
    {
        bad.push(base.join("TAKEOUT/new"));
        bad.push(Path::new("/System/Volumes/Data").join(lib.strip_prefix("/").unwrap()).join("new"));
    }
    let before = snapshot(&lib);
    for dest in bad {
        assert!(export_to(&state, &[1], &dest, "original").is_err(), "{} must be refused", dest.display());
        assert!(!state.export.lock().unwrap().running);
    }
    assert_eq!(before, snapshot(&lib));
    export_to(&state, &[1], &base.join("ok"), "original").unwrap();
    assert_eq!(std::fs::read(base.join("ok/a.gif")).unwrap(), GIF);
    let _ = std::fs::remove_dir_all(&base);
}

/// A photo that can't be converted is reported and leaves nothing behind.
#[test]
fn failed_conversion_leaves_nothing() {
    let base = fresh("convert");
    let lib = base.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("broken.gif"), b"not a photo at all").unwrap();
    std::fs::write(lib.join("good.gif"), GIF).unwrap();
    let state = AppState::open(&base.join("data")).unwrap();
    api::add_source(&state, lib.to_str().unwrap()).unwrap();
    scanned(&state);
    let ids = ints(&state, "SELECT id FROM items");
    export_to(&state, &ids, &base.join("out"), "png").unwrap();
    let export = state.export.lock().unwrap().clone();
    assert_eq!((export.done, export.failed), (2, 1));
    assert!(export.errors[0].starts_with("broken.gif"), "{:?}", export.errors);
    let names: Vec<_> = std::fs::read_dir(base.join("out")).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(names, ["good.png"]);
    let _ = std::fs::remove_dir_all(&base);
}
