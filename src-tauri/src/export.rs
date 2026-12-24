//! Export selected items to a folder: as originals or converted to
//! JPEG / PNG / TIFF / HEIC / WebP, optionally resized, with capture dates
//! written to the file times.
//!
//! Safety rules: originals are only read. Every output is written to a
//! `.partial` file, flushed, read back and checked, and only then given its
//! final name. Taking that name is atomic and never replaces a file that is
//! already there, whoever made it. Exporting into a Takeout folder is refused.

use rayon::prelude::*;
use serde::Deserialize;
use std::fs::{File, FileTimes, OpenOptions};
use std::io::{Error, ErrorKind, Read, Seek, SeekFrom, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};
use xxhash_rust::xxh3::Xxh3;

use crate::diskio::{self, Prio, DRIVE};
use crate::state::AppState;
use crate::takeout;

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    pub format: String,
    pub quality: Option<f64>,
    pub max_px: Option<u32>,
    pub include_videos: Option<bool>,
    pub include_motion: Option<bool>,
    pub keep_dates: Option<bool>,
}

pub struct Format {
    pub id: &'static str,
    pub label: &'static str,
    pub uti: &'static str,
    pub ext: &'static str,
}

pub const FORMATS: &[Format] = &[
    Format { id: "jpeg", label: "JPEG", uti: "public.jpeg", ext: "jpg" },
    Format { id: "png", label: "PNG", uti: "public.png", ext: "png" },
    Format { id: "heic", label: "HEIC", uti: "public.heic", ext: "heic" },
    Format { id: "webp", label: "WebP", uti: "org.webmproject.webp", ext: "webp" },
    Format { id: "avif", label: "AVIF", uti: "public.avif", ext: "avif" },
    Format { id: "tiff", label: "TIFF", uti: "public.tiff", ext: "tif" },
];

/// Conversion formats available on this machine.
pub fn available_formats() -> Vec<&'static Format> {
    #[cfg(target_os = "macos")]
    {
        let types = crate::mac::writable_types();
        FORMATS.iter().filter(|f| types.iter().any(|t| t == f.uti)).collect()
    }
    #[cfg(not(target_os = "macos"))]
    {
        FORMATS.iter().filter(|f| matches!(f.id, "jpeg" | "png" | "tiff" | "webp")).collect()
    }
}

struct ExportItem {
    path: PathBuf,
    name: String,
    kind: i64,
    taken: i64,
    live_video: Option<(PathBuf, String)>,
    motion: bool,
    motion_offset: Option<i64>,
    id: i64,
}

fn load(state: &AppState, id: i64) -> Option<ExportItem> {
    let (path, name, kind, taken, live_id, motion, motion_offset): (String, String, i64, i64, Option<i64>, bool, Option<i64>) = state
        .db
        .read(|c| {
            c.query_row(
                "SELECT path, name, kind, taken_ts, live_video_id, motion, motion_offset FROM items WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )
        })
        .ok()?;
    let live_video = live_id.and_then(|v| {
        state
            .db
            .read(|c| {
                c.query_row("SELECT path, name FROM items WHERE id=?1", [v], |r| {
                    Ok((PathBuf::from(r.get::<_, String>(0)?), r.get::<_, String>(1)?))
                })
            })
            .ok()
    });
    Some(ExportItem { path: PathBuf::from(path), name, kind, taken, live_video, motion, motion_offset, id })
}

fn file_name(stem: &str, ext: &str, n: u32) -> String {
    let stem = if n == 1 { stem.to_string() } else { format!("{stem} ({n})") };
    if ext.is_empty() {
        stem
    } else {
        format!("{stem}.{ext}")
    }
}

/// Create an empty temporary file in `dir` under a name nobody else has.
pub fn scratch(dir: &Path) -> std::io::Result<PathBuf> {
    static N: AtomicU64 = AtomicU64::new(0);
    loop {
        let n = N.fetch_add(1, Ordering::Relaxed);
        let p = dir.join(format!("takeout-viewer-{}-{n}.partial", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(_) => return Ok(p),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Give the finished file `tmp` its final name in `dest` ("name (2).jpg" if
/// taken). A hard link fails when the name exists, so nothing is ever replaced
/// and the name only ever points at a complete file. Drives without hard links
/// (exFAT, many network shares) claim the name with an empty file instead and
/// rename over that.
fn publish(tmp: &Path, dest: &Path, stem: &str, ext: &str) -> std::io::Result<PathBuf> {
    for n in 1..100_000 {
        let p = dest.join(file_name(stem, ext, n));
        match std::fs::hard_link(tmp, &p) {
            Ok(()) => {
                let _ = std::fs::remove_file(tmp);
                return Ok(p);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(_) => {}
        }
        if claim_and_rename(tmp, &p)? {
            return Ok(p);
        }
    }
    Err(Error::new(ErrorKind::AlreadyExists, "too many files with this name"))
}

/// Move `tmp` to `p` unless something is there already (then `false`).
fn claim_and_rename(tmp: &Path, p: &Path) -> std::io::Result<bool> {
    match OpenOptions::new().write(true).create_new(true).open(p) {
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(false),
        Err(e) => return Err(e),
    }
    let empty = || std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.len() == 0);
    // Only our own empty placeholder may be replaced or removed.
    if !empty() {
        return Ok(false);
    }
    std::fs::rename(tmp, p).map(|_| true).inspect_err(|_| {
        if empty() {
            let _ = std::fs::remove_file(p);
        }
    })
}

/// Write one output file. `write` fills a temporary file, which is dated and
/// flushed to disk before it gets its final name; if anything goes wrong it is
/// removed, so no half-written photo is ever left looking like a real one.
fn write_new(
    dest: &Path,
    stem: &str,
    ext: &str,
    taken: Option<i64>,
    write: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<PathBuf> {
    let tmp = scratch(dest)?;
    let res = write(&tmp).and_then(|_| {
        let f = OpenOptions::new().write(true).open(&tmp)?;
        if let Some(ts) = taken {
            set_times(&f, ts);
        }
        f.sync_all()?;
        drop(f);
        publish(&tmp, dest, stem, ext)
    });
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Best effort: some drives can't store dates before 1980.
fn set_times(f: &File, ts: i64) {
    let d = Duration::from_secs(ts.unsigned_abs());
    let t = if ts >= 0 { UNIX_EPOCH.checked_add(d) } else { UNIX_EPOCH.checked_sub(d) };
    if let Some(t) = t {
        let _ = f.set_times(FileTimes::new().set_accessed(t).set_modified(t));
    }
}

/// Feed everything left in `f` to `each`, one block at a time.
fn read_blocks(f: &mut File, mut each: impl FnMut(&[u8]) -> std::io::Result<()>) -> std::io::Result<()> {
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match f.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => each(&buf[..n])?,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Copy `src` from `offset` to the end into the existing file `dst`, then read
/// the copy back and compare checksums, so a copy is only reported as good when
/// every byte matches. `stop` is polled so a long video can be cancelled.
pub fn copy_verified(src: &Path, offset: u64, dst: &Path, stop: &dyn Fn() -> bool) -> std::io::Result<()> {
    let mut f = File::open(src)?;
    let before = f.metadata()?;
    let expected = before.len().saturating_sub(offset);
    f.seek(SeekFrom::Start(offset))?;
    let mut out = OpenOptions::new().write(true).truncate(true).open(dst)?;
    let (mut copied, mut sum) = (0u64, Xxh3::new());
    read_blocks(&mut f, |b| {
        if stop() {
            return Err(cancelled());
        }
        sum.update(b);
        copied += b.len() as u64;
        out.write_all(b)
    })?;
    out.sync_all()?;
    drop(out);
    let after = f.metadata()?;
    if copied != expected || after.len() != before.len() || after.modified().ok() != before.modified().ok() {
        return Err(Error::other(format!("copy incomplete ({copied} of {expected} bytes)")));
    }
    let mut check = Xxh3::new();
    read_blocks(&mut File::open(dst)?, |b| {
        if stop() {
            return Err(cancelled());
        }
        check.update(b);
        Ok(())
    })?;
    if check.digest() != sum.digest() {
        return Err(Error::other("the copy doesn't match the original; the destination drive may be failing"));
    }
    Ok(())
}

const CANCELLED: &str = "export cancelled";

fn cancelled() -> Error {
    Error::other(CANCELLED)
}

/// A readable error, stopping the whole export when the destination is full.
fn io_fail(state: &AppState, what: &str, e: Error) -> String {
    if matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded) {
        state.export_cancel.store(true, Ordering::SeqCst);
        return "The destination is full, so the export was stopped.".into();
    }
    if e.to_string() == CANCELLED {
        return CANCELLED.into();
    }
    format!("{what}: {e}")
}

/// Convert, then make sure the result really opens as an image.
fn convert_checked(src: &Path, dst: &Path, fmt: &Format, quality: f64, max_px: Option<u32>) -> std::io::Result<()> {
    convert(src, dst, fmt, quality, max_px)?;
    #[cfg(target_os = "macos")]
    let size = crate::mac::image_props(dst).map(|(w, h, _)| (w, h));
    #[cfg(not(target_os = "macos"))]
    let size = image::ImageReader::open(dst)
        .and_then(|r| r.with_guessed_format())
        .ok()
        .and_then(|r| r.into_dimensions().ok());
    match size {
        Some((w, h)) if w > 0 && h > 0 => Ok(()),
        _ => Err(Error::other("the converted image can't be read back")),
    }
}

fn convert(src: &Path, dst: &Path, fmt: &Format, quality: f64, max_px: Option<u32>) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::fs::write(dst, crate::mac::convert(src, fmt.uti, quality, max_px).map_err(Error::other)?)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let img = crate::thumbs::portable::decode(src).ok_or_else(|| Error::other("could not decode image"))?;
        let img = match max_px {
            Some(px) if img.width().max(img.height()) > px => img.resize(px, px, image::imageops::FilterType::Lanczos3),
            _ => img,
        };
        let mut out = std::io::BufWriter::new(File::create(dst)?);
        match fmt.id {
            "jpeg" => {
                let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, (quality * 100.0) as u8);
                image::DynamicImage::ImageRgb8(img.to_rgb8()).write_with_encoder(enc)
            }
            "png" => img.write_to(&mut out, image::ImageFormat::Png),
            "tiff" => img.write_to(&mut out, image::ImageFormat::Tiff),
            "webp" => image::DynamicImage::ImageRgba8(img.to_rgba8()).write_to(&mut out, image::ImageFormat::WebP),
            _ => return Err(Error::other("format not supported")),
        }
        .map_err(|e| match e {
            image::ImageError::IoError(io) => io,
            e => Error::other(e.to_string()),
        })?;
        // Dropping a BufWriter hides write errors such as a full disk.
        out.flush()
    }
}

fn export_one(state: &AppState, it: &ExportItem, dest: &Path, o: &ExportOptions) -> Result<(), String> {
    let _drive = DRIVE.acquire(Prio::Background);
    if !it.path.exists() {
        return Err(format!("{}: the drive with this file isn't connected", it.name));
    }
    let src_ext = takeout::ext_of(&it.name);
    let stem = takeout::stem_of(&it.name);
    let taken = o.keep_dates.unwrap_or(true).then_some(it.taken);
    let fmt = FORMATS.iter().find(|f| f.id == o.format);
    if fmt.is_none() && o.format != "original" {
        return Err(format!("{}: unknown format {}", it.name, o.format));
    }
    let stop = || state.export_cancel.load(Ordering::SeqCst);
    // Copy a whole original, or the clip inside a motion photo.
    let copy = |src: &Path, offset: u64, ext: &str, what: &str| {
        write_new(dest, stem, ext, taken, |tmp| copy_verified(src, offset, tmp, &stop))
            .map(|_| ())
            .map_err(|e| io_fail(state, what, e))
    };

    if it.kind == 1 {
        return if o.include_videos.unwrap_or(true) { copy(&it.path, 0, &src_ext, &it.name) } else { Ok(()) };
    }

    let same_format = fmt.is_none_or(|f| {
        f.ext == src_ext || (f.id == "jpeg" && matches!(src_ext.as_str(), "jpeg" | "jpe" | "jfif"))
            || (f.id == "tiff" && src_ext == "tiff")
    });
    match fmt {
        Some(f) if !(same_format && o.max_px.is_none()) => {
            let quality = o.quality.unwrap_or(0.92).clamp(0.0, 1.0);
            write_new(dest, stem, f.ext, taken, |tmp| convert_checked(&it.path, tmp, f, quality, o.max_px))
                .map_err(|e| io_fail(state, &it.name, e))?;
        }
        _ => copy(&it.path, 0, &src_ext, &it.name)?,
    }

    if o.include_motion.unwrap_or(false) {
        if let Some((vpath, vname)) = &it.live_video {
            copy(vpath, 0, &takeout::ext_of(vname), vname)?;
        } else if it.motion {
            if let Some(off) = crate::protocol::motion_offset(state, it.id, &it.path, it.motion_offset) {
                copy(&it.path, off, "mp4", &it.name)?;
            }
        }
    }
    Ok(())
}

/// Exports go next to your library, never into it.
fn check_destination(state: &AppState, dest: &Path) -> Result<(), String> {
    if !dest.is_absolute() || dest.components().any(|c| c == Component::ParentDir) {
        return Err("Choose a folder to export to.".into());
    }
    let sources: Vec<String> = state.db.read(|c| {
        let mut st = c.prepare("SELECT path FROM sources")?;
        let rows = st.query_map([], |r| r.get(0))?;
        rows.collect()
    })?;
    if sources.iter().any(|s| diskio::inside(dest, Path::new(s))) {
        return Err("Choose a folder outside your Takeout folder. Takeout Viewer never writes into your originals.".into());
    }
    if diskio::inside(dest, &state.data_dir) {
        return Err("Choose another folder: that one holds Takeout Viewer's own index and thumbnails.".into());
    }
    Ok(())
}

/// Check the folder, create it, and check again now that it really exists.
fn prepare_destination(state: &AppState, dest: &Path) -> Result<(), String> {
    check_destination(state, dest)?;
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    check_destination(state, dest)
}

pub fn start(state: &Arc<AppState>, ids: Vec<i64>, dest: PathBuf, opts: ExportOptions) -> Result<(), String> {
    // Checked and set under one lock, so two exports can't start together.
    {
        let mut s = state.export.lock().unwrap();
        if s.running {
            return Err("An export is already running".into());
        }
        s.running = true;
    }
    if let Err(e) = prepare_destination(state, &dest) {
        state.update_export(|s| s.running = false);
        return Err(e);
    }
    state.export_cancel.store(false, Ordering::SeqCst);
    let total = ids.len();
    state.update_export(|s| {
        *s = crate::state::ExportStatus {
            running: true,
            total,
            dest: dest.to_string_lossy().to_string(),
            ..Default::default()
        }
    });
    let st = state.clone();
    std::thread::spawn(move || {
        // Whatever happens, the export must not stay "running" forever.
        let ran = catch_unwind(AssertUnwindSafe(|| run(&st, &ids, &dest, &opts)));
        #[cfg(unix)]
        let _ = File::open(&dest).and_then(|d| d.sync_all()); // the new names, too
        st.update_export(|s| {
            s.running = false;
            s.cancelled = s.done < s.total;
            if ran.is_err() {
                s.failed += 1;
                s.errors.push("The export stopped unexpectedly.".into());
            }
        });
        st.emit("export-done", serde_json::to_value(st.export.lock().unwrap().clone()).unwrap_or_default());
    });
    Ok(())
}

fn run(st: &AppState, ids: &[i64], dest: &Path, opts: &ExportOptions) {
    let done = AtomicUsize::new(0);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build().expect("export pool");
    pool.install(|| {
        ids.par_iter().for_each(|&id| {
            if st.export_cancel.load(Ordering::SeqCst) {
                return;
            }
            let res = match load(st, id) {
                // A damaged photo can crash a decoder; that costs one item, not the export.
                Some(it) => catch_unwind(AssertUnwindSafe(|| export_one(st, &it, dest, opts)))
                    .unwrap_or_else(|_| Err(format!("{}: the file is damaged", it.name)))
                    .map(|_| it.name),
                None => Err(format!("item {id} not found")),
            };
            if res.as_ref().is_err_and(|e| e == CANCELLED) {
                return;
            }
            let d = done.fetch_add(1, Ordering::SeqCst) + 1;
            st.update_export(|s| {
                s.done = s.done.max(d);
                match res {
                    Ok(name) => s.current = name,
                    Err(e) => {
                        s.failed += 1;
                        if s.errors.len() < 500 {
                            s.errors.push(e);
                        }
                    }
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tv-export-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn names(d: &Path) -> Vec<String> {
        let mut v: Vec<String> =
            std::fs::read_dir(d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        v.sort();
        v
    }

    #[test]
    fn never_overwrites() {
        let d = tmpdir("publish");
        std::fs::write(d.join("a.jpg"), b"precious").unwrap();
        for want in ["a (2).jpg", "a (3).jpg"] {
            let out = write_new(&d, "a", "jpg", Some(1_600_000_000), |tmp| std::fs::write(tmp, b"new")).unwrap();
            assert_eq!(out, d.join(want));
            assert_eq!(std::fs::read(&out).unwrap(), b"new");
        }
        assert_eq!(std::fs::read(d.join("a.jpg")).unwrap(), b"precious");
        assert_eq!(names(&d), ["a (2).jpg", "a (3).jpg", "a.jpg"]);
        std::fs::remove_dir_all(&d).ok();
    }

    /// The path used on drives without hard links (exFAT, network shares).
    #[test]
    fn never_overwrites_without_hard_links() {
        let d = tmpdir("claim");
        std::fs::write(d.join("a.jpg"), b"precious").unwrap();
        let tmp = scratch(&d).unwrap();
        std::fs::write(&tmp, b"new").unwrap();
        assert!(!claim_and_rename(&tmp, &d.join("a.jpg")).unwrap());
        assert_eq!(std::fs::read(d.join("a.jpg")).unwrap(), b"precious");
        assert!(claim_and_rename(&tmp, &d.join("b.jpg")).unwrap());
        assert_eq!(std::fs::read(d.join("b.jpg")).unwrap(), b"new");
        assert_eq!(names(&d), ["a.jpg", "b.jpg"]);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn failed_write_leaves_nothing() {
        let d = tmpdir("partial");
        let r = write_new(&d, "x", "jpg", None, |tmp| {
            std::fs::write(tmp, b"half").unwrap();
            Err(Error::other("boom"))
        });
        assert!(r.is_err());
        assert!(names(&d).is_empty());
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn verified_copy() {
        let d = tmpdir("copy");
        let src = d.join("src.bin");
        let data: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&src, &data).unwrap();
        let out = write_new(&d, "copy", "bin", None, |tmp| copy_verified(&src, 0, tmp, &|| false)).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), data);
        let clip = write_new(&d, "clip", "bin", None, |tmp| copy_verified(&src, 1000, tmp, &|| false)).unwrap();
        assert_eq!(std::fs::read(&clip).unwrap(), data[1000..]);
        assert!(write_new(&d, "stop", "bin", None, |tmp| copy_verified(&src, 0, tmp, &|| true)).is_err());
        assert_eq!(names(&d), ["clip.bin", "copy.bin", "src.bin"]);
        std::fs::remove_dir_all(&d).ok();
    }
}
