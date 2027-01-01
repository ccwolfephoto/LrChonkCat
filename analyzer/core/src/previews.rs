//! What the previews and smart previews are, and which folders they belong to.
//!
//! `Previews.lrdata` holds one file per size, `<uuid>-<digest>_<long side>`,
//! described by `previews.db`. `Smart Previews.lrdata` holds `<uuid>.dng`,
//! named after the original's file in the catalog.
use crate::db::open_immutable;
use crate::disk::beside;
use crate::folders::{Breakdown, Tree};
use crate::remedy::{nothing, remedy, Gravity, Remedy};
use crate::run_dir::RunDir;
use crate::snapshot::Snapshot;
use crate::{Error, Mode};
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

/// The kinds of preview data: identifier, group, title and remedy.
pub const KINDS: [(&str, &str, &str, Remedy); 10] = [
    ("preview_standard", "previews", "Previews: standard", remedy(
        "Optional: choose a smaller preview size or lower quality in Catalog Settings.",
        Gravity::Minor,
        "These are needed for browsing. New previews are smaller, and may look less sharp.",
    )),
    ("preview_full", "previews", "Previews: 1:1", remedy(
        "1. Select the photos.\n2. Choose Library > Previews > Discard 1:1 Previews.",
        Gravity::Minor,
        "Lightroom builds them again when you zoom in, after a short wait. It needs the original or a smart preview.",
    )),
    ("preview_orphaned", "previews", "Previews: of removed photos", nothing(
        "Nothing to do. Their photos are not in the catalog, and Lightroom should remove them in time.",
    )),
    ("preview_other", "previews", "Previews: other files", nothing(
        "Nothing to do. These are files the preview database does not list, such as versions Lightroom has yet to delete.",
    )),
    ("preview_root_pixels", "previews", "Previews: small thumbnails", nothing("Nothing to do: managed by Lightroom.")),
    ("preview_database", "previews", "Previews: database", nothing("Nothing to do: managed by Lightroom.")),
    ("smart_online", "smart_previews", "Smart previews: original online", remedy(
        "Library > Previews > Discard Smart Previews.",
        Gravity::Moderate,
        "You cannot edit these photos while their originals are disconnected. Building smart previews again takes time and needs the originals connected.",
    )),
    ("smart_offline", "smart_previews", "Smart previews: original not found", nothing(
        "Keep these. If the originals are on a disconnected disk, connect it and run again.",
    )),
    ("smart_orphaned", "smart_previews", "Smart previews: of removed photos", nothing(
        "Nothing to do: their photos are not in the catalog, and no way to remove these is known.",
    )),
    ("smart_other", "smart_previews", "Smart previews: other files", nothing("Nothing to do: managed by Lightroom.")),
];
const STANDARD: usize = 0;
const FULL: usize = 1;
const ORPHANED: usize = 2;
const OTHER: usize = 3;
const ROOT_PIXELS: usize = 4;
const DATABASE: usize = 5;
const SMART_ONLINE: usize = 6;
const SMART_OFFLINE: usize = 7;
const SMART_ORPHANED: usize = 8;
const SMART_OTHER: usize = 9;

/// How often the copy of `previews.db` is tried while it keeps changing.
const ATTEMPTS: u32 = 3;

/// One size of one preview, as `previews.db` lists it.
struct Level {
    uuid: String,
    digest: String,
    long_side: f64,
    /// The long side of the whole photo, as cropped.
    full_side: f64,
    image: Option<i64>,
}

/// What is on disk, read before the catalog.
pub struct Listing {
    /// Name and size of every file.
    previews: Vec<(String, u64)>,
    smart: Vec<(String, u64)>,
    levels: Vec<Level>,
}

/// Lists both folders and reads `previews.db`. `None` if there is nothing to
/// break down.
pub fn read(catalog: &Path, mode: Mode, run_dir: &RunDir) -> Result<Option<Listing>, Error> {
    run_dir.progress(4, "Listing previews")?;
    let previews_dir = beside(catalog, "Previews");
    let previews = files(&previews_dir, run_dir)?;
    let smart = files(&beside(catalog, "Smart Previews"), run_dir)?;
    if previews.is_empty() && smart.is_empty() {
        return Ok(None);
    }

    let database = previews_dir.join("previews.db");
    let levels = if database.is_file() {
        levels(&database, catalog, mode, run_dir)?
    } else {
        Vec::new()
    };
    Ok(Some(Listing {
        previews,
        smart,
        levels,
    }))
}

fn files(folder: &Path, run_dir: &RunDir) -> Result<Vec<(String, u64)>, Error> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        run_dir.check_cancelled()?;
        // Unreadable entries are counted when the folders are measured.
        let Ok(entries) = fs::read_dir(next) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if metadata.is_dir() {
                pending.push(entry.path());
            } else if metadata.is_file() {
                let name = entry.file_name().to_string_lossy().into_owned();
                found.push((name, metadata.len()));
            }
        }
    }
    Ok(found)
}

/// Reads `previews.db` under the same rules as the catalog.
fn levels(
    database: &Path,
    catalog: &Path,
    mode: Mode,
    run_dir: &RunDir,
) -> Result<Vec<Level>, Error> {
    match mode {
        Mode::Live => query(&open_immutable(database)?),
        Mode::Snapshot => {
            let copy = Snapshot::take_beside(database, catalog, run_dir, ATTEMPTS)?;
            query(&Connection::open(copy.path())?)
        }
    }
}

fn query(connection: &Connection) -> Result<Vec<Level>, Error> {
    let levels = connection
        .prepare(
            "SELECT l.uuid, l.digest, l.longDimension, \
             max(p.croppedWidth, p.croppedHeight), CAST(e.imageId AS INTEGER) \
             FROM PyramidLevel l \
             JOIN Pyramid p ON p.uuid = l.uuid AND p.digest = l.digest \
             LEFT JOIN ImageCacheEntry e ON e.uuid = l.uuid AND e.digest = l.digest",
        )?
        .query_map([], |r| {
            Ok(Level {
                uuid: r.get(0)?,
                digest: r.get(1)?,
                long_side: r.get(2)?,
                full_side: r.get(3)?,
                image: r.get(4)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(levels)
}

/// The sizes that Discard 1:1 Previews removes, for each preview with a full
/// size level: all above the first that reaches the standard size.
fn discardable(levels: &[Level], standard: f64) -> HashSet<(&str, &str, u64)> {
    let mut previews: HashMap<(&str, &str), Vec<&Level>> = HashMap::new();
    for level in levels {
        previews
            .entry((&level.uuid, &level.digest))
            .or_default()
            .push(level);
    }
    let mut found = HashSet::new();
    for ((uuid, digest), sizes) in previews {
        if !sizes.iter().any(|l| l.long_side >= l.full_side) {
            continue;
        }
        let Some(keep) = sizes
            .iter()
            .map(|l| l.long_side)
            .filter(|&side| side >= standard)
            .min_by(f64::total_cmp)
        else {
            continue;
        };
        for level in sizes.iter().filter(|l| l.long_side > keep) {
            found.insert((uuid, digest, level.long_side as u64));
        }
    }
    found
}

/// Splits `<uuid>-<digest>_<long side>`.
fn parse_name(name: &str) -> Option<(&str, &str, u64)> {
    let (stem, side) = name.rsplit_once('_')?;
    let uuid = stem.get(..36)?;
    let digest = stem.get(36..)?.strip_prefix('-')?;
    Some((uuid, digest, side.parse().ok()?))
}

/// Matches the files to the photos in the catalog.
pub fn breakdown(
    connection: &Connection,
    listing: &Listing,
    run_dir: &RunDir,
) -> Result<Breakdown, Error> {
    run_dir.progress(89, "Matching previews to photos")?;
    // The photos of each original file, by the file's UUID.
    let mut of_file: HashMap<String, (Vec<i64>, String)> = HashMap::new();
    let mut known = HashSet::new();
    let mut statement = connection.prepare(
        "SELECT i.id_local, f.id_global, \
         r.absolutePath || d.pathFromRoot || f.idx_filename \
         FROM Adobe_images i JOIN AgLibraryFile f ON f.id_local = i.rootFile \
         LEFT JOIN AgLibraryFolder d ON d.id_local = f.folder \
         LEFT JOIN AgLibraryRootFolder r ON r.id_local = d.rootFolder \
         ORDER BY i.id_local",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let image: i64 = row.get(0)?;
        let path: Option<String> = row.get(2)?;
        known.insert(image);
        of_file
            .entry(row.get::<_, String>(1)?.to_uppercase())
            .or_insert_with(|| (Vec::new(), path.unwrap_or_default()))
            .0
            .push(image);
    }

    // Lightroom's own default, used if the setting is missing.
    let standard = connection
        .query_row(
            "SELECT CAST(value AS REAL) FROM Adobe_variablesTable \
             WHERE name = 'AgPreviewBuilder_standardSize'",
            [],
            |r| r.get::<_, f64>(0),
        )
        .unwrap_or(2048.0);
    let full = discardable(&listing.levels, standard);
    let listed: HashMap<(&str, &str, u64), &Level> = listing
        .levels
        .iter()
        .map(|l| ((l.uuid.as_str(), l.digest.as_str(), l.long_side as u64), l))
        .collect();

    let mut tree = Tree::new(connection, KINDS.len())?;
    for (done, (name, bytes)) in listing.previews.iter().enumerate() {
        if done % 10_000 == 0 {
            run_dir.progress(90, "Matching previews to photos")?;
        }
        let bytes = *bytes;
        if name.starts_with("previews.db") {
            tree.add_elsewhere(DATABASE, bytes);
            continue;
        }
        if name.starts_with("root-pixels.db") {
            tree.add_elsewhere(ROOT_PIXELS, bytes);
            continue;
        }
        let found = parse_name(name).and_then(|key| listed.get(&key).map(|l| (key, *l)));
        let Some((key, level)) = found else {
            tree.add_elsewhere(OTHER, bytes);
            continue;
        };
        // The entry for this preview, else the photos of the file it is named after.
        let images = match level.image.filter(|i| known.contains(i)) {
            Some(image) => vec![image],
            None => of_file
                .get(&level.uuid.to_uppercase())
                .map(|(images, _)| images[..1].to_vec())
                .unwrap_or_default(),
        };
        if images.is_empty() {
            tree.add(ORPHANED, bytes, bytes, &[])?;
        } else if full.contains(&key) {
            tree.add(FULL, bytes, bytes, &images)?;
        } else {
            tree.add(STANDARD, bytes, 0, &images)?;
        }
    }

    for (done, (name, bytes)) in listing.smart.iter().enumerate() {
        if done % 1_000 == 0 {
            run_dir.progress(91, "Matching smart previews to photos")?;
        }
        let bytes = *bytes;
        let Some(uuid) = name.strip_suffix(".dng") else {
            tree.add_elsewhere(SMART_OTHER, bytes);
            continue;
        };
        match of_file.get(&uuid.to_uppercase()) {
            // Only asks whether the original is there; it is not opened.
            Some((images, original)) if Path::new(original).is_file() => {
                tree.add(SMART_ONLINE, bytes, bytes, &images[..1])?;
            }
            Some((images, _)) => tree.add(SMART_OFFLINE, bytes, 0, &images[..1])?,
            None => tree.add(SMART_ORPHANED, bytes, bytes, &[])?,
        }
    }
    Ok(tree.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(uuid: &str, long_side: f64, full_side: f64) -> Level {
        Level {
            uuid: uuid.into(),
            digest: "d".into(),
            long_side,
            full_side,
            image: None,
        }
    }

    #[test]
    fn discarding_keeps_up_to_the_standard_size() {
        // As measured: standard size 1440, a 1:1 preview of an 8192 photo.
        let big = [320.0, 1024.0, 2048.0, 4096.0, 8192.0].map(|s| level("a", s, 8192.0));
        let mut sides: Vec<u64> = discardable(&big, 1440.0).iter().map(|k| k.2).collect();
        sides.sort();
        assert_eq!(sides, [4096, 8192]);
        // A small photo is full size at an ordinary level.
        let small = [320.0, 960.0].map(|s| level("b", s, 960.0));
        assert!(discardable(&small, 1440.0).is_empty());
    }
}
