//! Sizes of the catalog and everything stored beside it. Only metadata is read.
use crate::run_dir::RunDir;
use crate::snapshot::wal_path;
use crate::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub struct Disk {
    pub lrcat: u64,
    pub lrcat_modified: u64,
    pub wal: u64,
    pub ai_data: u64,
    pub previews: u64,
    pub smart_previews: u64,
    pub helper: u64,
    pub sync: u64,
    pub backups: u64,
    /// All backups but the newest.
    pub old_backups: u64,
    pub backups_dir: PathBuf,
    /// Files or folders that could not be read, so totals may be low.
    pub unreadable: u64,
}

pub fn measure(
    catalog: &Path,
    backups_dir: Option<&Path>,
    run_dir: &RunDir,
) -> Result<Disk, Error> {
    let folder = catalog.parent().unwrap_or(Path::new("."));
    let mut disk = Disk::default();
    let metadata = fs::metadata(catalog)?;
    disk.lrcat = metadata.len();
    disk.lrcat_modified = seconds(metadata.modified()?);
    disk.wal = fs::metadata(wal_path(catalog)).map_or(0, |m| m.len());

    let mut data = catalog.as_os_str().to_owned();
    data.push("-data");
    let unreadable = &mut disk.unreadable;
    disk.ai_data = size_of(Path::new(&data), unreadable, run_dir)?;
    disk.previews = size_of(&beside(catalog, "Previews"), unreadable, run_dir)?;
    disk.smart_previews = size_of(&beside(catalog, "Smart Previews"), unreadable, run_dir)?;
    disk.helper = size_of(&beside(catalog, "Helper"), unreadable, run_dir)?;
    disk.sync = size_of(&beside(catalog, "Sync"), unreadable, run_dir)?;

    disk.backups_dir = backups_dir.map_or_else(|| folder.join("Backups"), Path::to_path_buf);
    // Lightroom makes one subfolder per backup.
    let mut newest: Option<(SystemTime, u64)> = None;
    if let Ok(entries) = fs::read_dir(&disk.backups_dir) {
        for entry in entries.flatten() {
            let size = size_of(&entry.path(), &mut disk.unreadable, run_dir)?;
            disk.backups += size;
            if let Ok(m) = entry.metadata() {
                let modified = m.modified().unwrap_or(UNIX_EPOCH);
                if m.is_dir() && newest.is_none_or(|(time, _)| modified > time) {
                    newest = Some((modified, size));
                }
            }
        }
    }
    disk.old_backups = newest.map_or(0, |(_, size)| disk.backups - size);
    Ok(disk)
}

/// One of the `.lrdata` folders beside the catalog, such as `<name> Previews.lrdata`.
pub fn beside(catalog: &Path, suffix: &str) -> PathBuf {
    let stem = catalog.file_stem().unwrap_or_default().to_string_lossy();
    catalog.with_file_name(format!("{stem} {suffix}.lrdata"))
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Total size of the files at or under `path`, without following links.
fn size_of(path: &Path, unreadable: &mut u64, run_dir: &RunDir) -> Result<u64, Error> {
    let mut total = 0;
    let mut pending = vec![path.to_path_buf()];
    while let Some(next) = pending.pop() {
        match fs::symlink_metadata(&next) {
            Ok(m) if m.is_dir() => {
                run_dir.check_cancelled()?;
                match fs::read_dir(&next) {
                    Ok(entries) => pending.extend(entries.flatten().map(|e| e.path())),
                    Err(_) => *unreadable += 1,
                }
            }
            Ok(m) if m.is_file() => total += m.len(),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => *unreadable += 1,
        }
    }
    Ok(total)
}
