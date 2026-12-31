//! A temporary copy of the catalog and its WAL, removed again afterwards.
use crate::run_dir::RunDir;
use crate::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const PREFIX: &str = "chonkcat-snapshot-";

/// Size and modification time of the catalog and WAL, to notice changes.
pub fn fingerprint(catalog: &Path) -> Result<[Option<(u64, SystemTime)>; 2], Error> {
    let one = |path: &Path| match fs::metadata(path) {
        Ok(m) => Ok(Some((m.len(), m.modified()?))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::from(e)),
    };
    Ok([one(catalog)?, one(&wal_path(catalog))?])
}

pub fn wal_path(catalog: &Path) -> PathBuf {
    let mut name = catalog.as_os_str().to_owned();
    name.push("-wal");
    PathBuf::from(name)
}

/// Places for the copy, preferring the catalog's volume so it can be a clone.
/// Neither is inside the catalog folder.
fn candidate_dirs(catalog: &Path) -> Vec<PathBuf> {
    let temp = std::env::temp_dir();
    let mut dirs = vec![temp.clone()];
    if let Some(above) = catalog.parent().and_then(Path::parent) {
        if !same_volume(&temp, catalog) && same_volume(above, catalog) {
            dirs.insert(0, above.to_path_buf());
        }
    }
    dirs
}

#[cfg(unix)]
fn same_volume(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    matches!((fs::metadata(a), fs::metadata(b)), (Ok(a), Ok(b)) if a.dev() == b.dev())
}

#[cfg(not(unix))]
fn same_volume(_: &Path, _: &Path) -> bool {
    false
}

#[cfg(unix)]
fn process_is_gone(pid: i32) -> bool {
    // Signal 0 only asks whether the process exists.
    let found = unsafe { libc::kill(pid, 0) } == 0;
    !found && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

#[cfg(not(unix))]
fn process_is_gone(_: i32) -> bool {
    false
}

/// Removes copies left behind by runs that crashed or were killed.
pub fn remove_leftovers(catalog: &Path) {
    for dir in candidate_dirs(catalog) {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let pid = name
                .to_str()
                .and_then(|n| n.strip_prefix(PREFIX))
                .and_then(|rest| rest.split('-').next())
                .and_then(|pid| pid.parse::<i32>().ok());
            if pid.is_some_and(|pid| pid > 0 && process_is_gone(pid)) {
                // Best effort: it will be tried again at the next run.
                drop(fs::remove_dir_all(entry.path()));
            }
        }
    }
}

pub struct Snapshot {
    dir: PathBuf,
    catalog: PathBuf,
}

impl Snapshot {
    pub fn path(&self) -> &Path {
        &self.catalog
    }

    pub fn take(catalog: &Path, run_dir: &RunDir, attempts: u32) -> Result<Self, Error> {
        Self::take_beside(catalog, catalog, run_dir, attempts)
    }

    /// Copies a database that belongs to `anchor`, the catalog. The copy goes
    /// where a copy of the catalog would, so never inside the catalog folder.
    pub fn take_beside(
        catalog: &Path,
        anchor: &Path,
        run_dir: &RunDir,
        attempts: u32,
    ) -> Result<Self, Error> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let name = format!("{PREFIX}{}-{nanos}", std::process::id());
        let mut created = None;
        for parent in candidate_dirs(anchor) {
            let dir = parent.join(&name);
            if fs::create_dir(&dir).is_ok() {
                created = Some(dir);
                break;
            }
        }
        let dir = created.ok_or_else(|| {
            Error::Internal("could not create a folder for the temporary copy".into())
        })?;
        let snapshot = Snapshot {
            catalog: dir.join("catalog.lrcat"),
            dir,
        };

        for _ in 0..attempts {
            run_dir.check_cancelled()?;
            let before = fingerprint(catalog)?;
            let copied = copy(catalog, &snapshot.catalog).and_then(|()| {
                let wal = wal_path(&snapshot.catalog);
                if before[1].is_some() {
                    copy(&wal_path(catalog), &wal)
                } else if wal.exists() {
                    fs::remove_file(&wal).map_err(Error::from)
                } else {
                    Ok(())
                }
            });
            // A file that vanished mid-copy is a change too, so compare first.
            if fingerprint(catalog)? == before {
                copied?;
                return Ok(snapshot);
            }
        }
        Err(Error::SnapshotUnstable)
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.dir));
    }
}

/// Clones on APFS, which costs no space; otherwise checks the space and copies.
fn copy(from: &Path, to: &Path) -> Result<(), Error> {
    if to.exists() {
        fs::remove_file(to)?;
    }
    if clone(from, to) {
        return Ok(());
    }
    let size = fs::metadata(from)?.len();
    if let Some(free) = free_space(to.parent().unwrap_or(to)) {
        if free < size {
            return Err(Error::NoSpace(format!(
                "{size} bytes are needed and {free} are free."
            )));
        }
    }
    fs::copy(from, to)?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn clone(from: &Path, to: &Path) -> bool {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c = |p: &Path| CString::new(p.as_os_str().as_bytes());
    match (c(from), c(to)) {
        (Ok(from), Ok(to)) => unsafe { libc::clonefile(from.as_ptr(), to.as_ptr(), 0) == 0 },
        _ => false,
    }
}

#[cfg(not(target_os = "macos"))]
fn clone(_: &Path, _: &Path) -> bool {
    false
}

#[cfg(unix)]
fn free_space(dir: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let dir = CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(dir.as_ptr(), &mut stat) } != 0 {
        return None;
    }
    // The field widths differ between platforms.
    #[allow(clippy::unnecessary_cast)]
    Some(stat.f_bavail as u64 * stat.f_frsize as u64)
}

#[cfg(not(unix))]
fn free_space(_: &Path) -> Option<u64> {
    None
}
