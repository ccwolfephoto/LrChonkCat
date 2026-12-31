//! What the AI data in `.lrcat-data` is, and which folders it belongs to.
//!
//! `.lrcat-data` is a RocksDB database whose keys are 32 hex digits. The
//! catalog's develop settings, history, snapshots and before-settings refer to
//! those keys. The database is opened read-only, with its log kept elsewhere.
use crate::run_dir::RunDir;
use crate::Error;
use flate2::read::ZlibDecoder;
use rocksdb::{Options, ReadOptions, DB};
use rusqlite::types::ValueRef;
use rusqlite::Connection;
use serde::Serialize;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::path::Path;

/// The kinds of AI data: identifier, title and advice.
pub const KINDS: [(&str, &str, &str); 6] = [
    ("ai_denoise", "AI: Denoise", "Turn off Denoise where you do not need it, clear the history that refers to it, then Optimize Catalog and restart Lightroom."),
    ("ai_remove", "AI: Remove, applied patches", "Delete Remove edits you do not need, clear the history that refers to them, then Optimize Catalog and restart Lightroom."),
    ("ai_variations", "AI: Remove, other results", "Alternatives to the applied result. History cleanup releases only those that current settings no longer refer to."),
    ("ai_masks", "AI: Masks", "Delete masks you do not need, clear the history that refers to them, then Optimize Catalog and restart Lightroom."),
    ("ai_other", "AI: Settings and other data", "Settings, depth maps and other data. History cleanup releases those that current settings no longer refer to."),
    ("ai_unreferenced", "AI: Nothing refers to it", "Run Optimize Catalog and restart Lightroom."),
];
const COUNT: usize = KINDS.len();
const OTHER: usize = 4;
const UNREFERENCED: usize = 5;

/// How often a read that failed, such as during compaction, is tried.
const ATTEMPTS: u32 = 3;
/// A settings text larger than this is taken to be damaged.
const MAX_TEXT: u64 = 256 << 20;

/// The size of every entry, by key.
pub type Store = HashMap<u128, u64>;

/// Reads the size of every entry. `None` if the folder cannot be read as the
/// database we expect.
pub fn read_store(folder: &Path, run_dir: &RunDir) -> Result<Option<Store>, Error> {
    if !folder.join("CURRENT").is_file() {
        return Ok(None);
    }
    let logs = run_dir.file("rocksdb-log");
    std::fs::create_dir_all(&logs)?;
    let mut result = Ok(None);
    for _ in 0..ATTEMPTS {
        result = entries(folder, &logs, run_dir);
        if !matches!(result, Ok(None)) {
            break;
        }
    }
    // The log names the folder's full path, so it is not left with the results.
    drop(std::fs::remove_dir_all(&logs));
    result
}

fn entries(folder: &Path, logs: &Path, run_dir: &RunDir) -> Result<Option<Store>, Error> {
    let mut options = Options::default();
    options.create_if_missing(false);
    options.set_db_log_dir(logs);
    let Ok(db) = DB::open_for_read_only(&options, folder, false) else {
        return Ok(None);
    };
    let mut read = ReadOptions::default();
    read.fill_cache(false);
    let mut iterator = db.raw_iterator_opt(read);
    iterator.seek_to_first();
    let mut store = Store::new();
    let mut seen = 0u32;
    while iterator.valid() {
        if seen.is_multiple_of(500) {
            run_dir.progress(3, "Reading AI data")?;
        }
        seen += 1;
        if let (Some(key), Some(value)) = (iterator.key(), iterator.value()) {
            // RocksDB's own entries have other keys; they count as overhead.
            if let Some(key) = parse_key(key) {
                store.insert(key, value.len() as u64);
            }
        }
        iterator.next();
    }
    Ok(iterator.status().is_ok().then_some(store))
}

fn parse_key(text: &[u8]) -> Option<u128> {
    if text.len() != 32 || !text.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    u128::from_str_radix(std::str::from_utf8(text).ok()?, 16).ok()
}

#[derive(Default, Serialize)]
pub struct Kind {
    pub entries: u64,
    pub bytes: u64,
    pub recoverable: u64,
    pub photos: u64,
    pub folders: u64,
}

#[derive(Serialize)]
pub struct Folder {
    pub name: String,
    /// Index of the parent in the list; `None` for a root folder.
    pub parent: Option<usize>,
    /// Bytes by kind, including subfolders, and of this folder's own photos.
    pub bytes: [u64; COUNT],
    pub own: [u64; COUNT],
    pub recoverable: u64,
    pub own_recoverable: u64,
    pub photos: u64,
    pub own_photos: u64,
}

#[derive(Serialize)]
pub struct Breakdown {
    /// In the order of `KINDS`.
    pub kinds: [Kind; COUNT],
    /// Every folder holding AI data and the folders above it, parents first.
    pub folders: Vec<Folder>,
}

impl Breakdown {
    pub fn redact(&mut self) {
        for (number, folder) in self.folders.iter_mut().enumerate() {
            folder.name = format!("Folder {}", number + 1);
        }
    }
}

/// What refers to one entry.
#[derive(Clone, Default)]
struct Use {
    /// The kind from the field name; the lowest wins.
    kind: Option<usize>,
    /// Current settings, a snapshot or before-settings.
    current: bool,
    history: bool,
    /// The newest history step of a photo, which history cleanup keeps.
    newest: bool,
    images: Vec<i64>,
}

fn kind_of(field: &[u8]) -> usize {
    match field {
        b"OriginalInstanceDigest" => 0,
        b"pm_patch" => 1,
        b"pm_patch_variation" => 2,
        b"MaskDigest" | b"pm_patch_mask" => 3,
        _ => OTHER,
    }
}

/// Settings text, decompressed if it is stored as a length and a zlib stream.
fn decompressed(text: &[u8]) -> Option<Cow<'_, [u8]>> {
    if text.len() < 6 || text[4] != 0x78 || !matches!(text[5], 0x01 | 0x5e | 0x9c | 0xda) {
        return Some(Cow::Borrowed(text));
    }
    let mut out = Vec::new();
    ZlibDecoder::new(&text[4..])
        .take(MAX_TEXT)
        .read_to_end(&mut out)
        .ok()?;
    Some(Cow::Owned(out))
}

/// The field name in `name = "` just before position `at`.
fn field_before(text: &[u8], at: usize) -> &[u8] {
    let mut end = at;
    if end > 0 && text[end - 1] == b'"' {
        end -= 1;
    }
    while end > 0 && text[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    if end == 0 || text[end - 1] != b'=' {
        return b"";
    }
    end -= 1;
    while end > 0 && text[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && (text[start - 1].is_ascii_alphanumeric() || text[start - 1] == b'_') {
        start -= 1;
    }
    &text[start..end]
}

/// Calls `found` for each run of exactly 32 hex digits, with its field name.
fn for_each_key(text: &[u8], mut found: impl FnMut(u128, &[u8])) {
    let mut start = 0;
    for at in 0..=text.len() {
        if at < text.len() && text[at].is_ascii_hexdigit() {
            continue;
        }
        if at - start == 32 {
            if let Some(key) = parse_key(&text[start..at]) {
                found(key, field_before(text, start));
            }
        }
        start = at + 1;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Current,
    History,
}

/// Matches the entries to the catalog rows that refer to them.
pub fn breakdown(
    connection: &Connection,
    store: &Store,
    run_dir: &RunDir,
) -> Result<Breakdown, Error> {
    run_dir.progress(86, "Matching AI data to photos")?;
    let newest: HashSet<i64> = connection
        .prepare(
            "SELECT id_local FROM (SELECT id_local, row_number() OVER \
             (PARTITION BY image ORDER BY dateCreated DESC, id_local DESC) AS n \
             FROM Adobe_libraryImageDevelopHistoryStep) WHERE n = 1",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;

    let mut uses: HashMap<u128, Use> = HashMap::new();
    // Each query gives the row, the photo and the settings text.
    let sources = [
        (
            Source::Current,
            "SELECT id_local, image, text FROM Adobe_imageDevelopSettings",
        ),
        (
            Source::History,
            "SELECT id_local, image, text FROM Adobe_libraryImageDevelopHistoryStep",
        ),
        (
            Source::Current,
            "SELECT id_local, image, text FROM Adobe_libraryImageDevelopSnapshot",
        ),
        (
            Source::Current,
            "SELECT b.id_local, s.image, b.beforeText FROM Adobe_imageDevelopBeforeSettings b \
             LEFT JOIN Adobe_imageDevelopSettings s ON s.id_local = b.developSettings",
        ),
    ];
    for (source, sql) in sources {
        let mut statement = connection.prepare(sql)?;
        let mut rows = statement.query([])?;
        let mut seen = 0u32;
        while let Some(row) = rows.next()? {
            if seen.is_multiple_of(10_000) {
                run_dir.progress(87, "Matching AI data to photos")?;
            }
            seen += 1;
            let id: i64 = row.get(0)?;
            let image: Option<i64> = row.get(1)?;
            let text = match row.get_ref(2)? {
                ValueRef::Text(t) | ValueRef::Blob(t) => t,
                _ => continue,
            };
            let Some(text) = decompressed(text) else {
                continue;
            };
            for_each_key(&text, |key, field| {
                if !store.contains_key(&key) {
                    return;
                }
                let used = uses.entry(key).or_default();
                let kind = kind_of(field);
                used.kind = Some(used.kind.map_or(kind, |k| k.min(kind)));
                match source {
                    Source::Current => used.current = true,
                    Source::History => {
                        used.history = true;
                        used.newest |= newest.contains(&id);
                    }
                }
                if let Some(image) = image {
                    if !used.images.contains(&image) {
                        used.images.push(image);
                    }
                }
            });
        }
    }
    add_up(connection, store, &uses, run_dir)
}

/// Folder tree as LrC shows it: a root folder, then each part of the path.
struct Tree {
    folders: Vec<Folder>,
    found: HashMap<(Option<usize>, String), usize>,
}

impl Tree {
    fn child(&mut self, parent: Option<usize>, id: String, name: &str) -> usize {
        let next = self.folders.len();
        let index = *self.found.entry((parent, id)).or_insert(next);
        if index == next {
            self.folders.push(Folder {
                name: name.to_string(),
                parent,
                bytes: [0; COUNT],
                own: [0; COUNT],
                recoverable: 0,
                own_recoverable: 0,
                photos: 0,
                own_photos: 0,
            });
        }
        index
    }
}

fn add_up(
    connection: &Connection,
    store: &Store,
    uses: &HashMap<u128, Use>,
    run_dir: &RunDir,
) -> Result<Breakdown, Error> {
    run_dir.progress(89, "Adding up AI data by folder")?;
    let mut place = connection.prepare(
        "SELECT r.id_local, r.name, d.pathFromRoot, r.absolutePath FROM Adobe_images i \
         JOIN AgLibraryFile f ON f.id_local = i.rootFile \
         JOIN AgLibraryFolder d ON d.id_local = f.folder \
         JOIN AgLibraryRootFolder r ON r.id_local = d.rootFolder \
         WHERE i.id_local = ?1",
    )?;
    let mut tree = Tree {
        folders: Vec::new(),
        found: HashMap::new(),
    };
    let mut folder_of: BTreeMap<i64, usize> = BTreeMap::new();
    // The full path of each root folder, by its place in the tree.
    let mut roots: HashMap<usize, String> = HashMap::new();
    let images: std::collections::BTreeSet<i64> = uses
        .values()
        .flat_map(|u| u.images.iter().copied())
        .collect();
    for image in images {
        let mut rows = place.query([image])?;
        let folder = match rows.next()? {
            Some(row) => {
                let (root, name, path): (i64, String, String) =
                    (row.get(0)?, row.get(1)?, row.get(2)?);
                let mut at = tree.child(None, root.to_string(), &name);
                roots.insert(at, row.get(3)?);
                for part in path.split('/').filter(|p| !p.is_empty()) {
                    at = tree.child(Some(at), part.to_string(), part);
                }
                at
            }
            None => tree.child(None, String::new(), "Unknown folder"),
        };
        folder_of.insert(image, folder);
    }

    // Root folders can share a name, or differ only in case; show their paths instead.
    let mut names: HashMap<String, u32> = HashMap::new();
    for &root in roots.keys() {
        *names
            .entry(tree.folders[root].name.to_lowercase())
            .or_default() += 1;
    }
    for (&root, path) in &roots {
        if names[&tree.folders[root].name.to_lowercase()] > 1 {
            tree.folders[root].name = path.trim_end_matches('/').to_string();
        }
    }

    let mut kinds: [Kind; COUNT] = Default::default();
    let mut photos: [HashSet<i64>; COUNT] = Default::default();
    let mut folders_by_kind: [HashSet<usize>; COUNT] = Default::default();
    for (key, &bytes) in store {
        let used = uses.get(key);
        let kind = used.and_then(|u| u.kind).unwrap_or(UNREFERENCED);
        // Released by clearing all history but the newest step, or by Optimize.
        let recoverable = match used {
            Some(u) if u.current || u.newest => 0,
            _ => bytes,
        };
        kinds[kind].entries += 1;
        kinds[kind].bytes += bytes;
        kinds[kind].recoverable += recoverable;
        // A shared entry counts once, with the first photo that refers to it.
        let owner = used.and_then(|u| u.images.iter().min());
        let folder = match owner.and_then(|i| folder_of.get(i)) {
            Some(&folder) => folder,
            None => tree.child(None, String::new(), "Unknown folder"),
        };
        tree.folders[folder].own[kind] += bytes;
        tree.folders[folder].own_recoverable += recoverable;
        folders_by_kind[kind].insert(folder);
        if let Some(used) = used {
            photos[kind].extend(used.images.iter().copied());
        }
    }
    for (kind, total) in kinds.iter_mut().enumerate() {
        total.photos = photos[kind].len() as u64;
        total.folders = folders_by_kind[kind].len() as u64;
    }
    for &folder in folder_of.values() {
        tree.folders[folder].own_photos += 1;
    }
    // Children come after their parents, so going backwards adds each one once.
    for index in (0..tree.folders.len()).rev() {
        let folder = &mut tree.folders[index];
        for kind in 0..COUNT {
            folder.bytes[kind] += folder.own[kind];
        }
        folder.recoverable += folder.own_recoverable;
        folder.photos += folder.own_photos;
        let (bytes, recoverable, photos, parent) = (
            folder.bytes,
            folder.recoverable,
            folder.photos,
            folder.parent,
        );
        if let Some(parent) = parent {
            let above = &mut tree.folders[parent];
            for (sum, add) in above.bytes.iter_mut().zip(bytes) {
                *sum += add;
            }
            above.recoverable += recoverable;
            above.photos += photos;
        }
    }
    Ok(Breakdown {
        kinds,
        folders: tree.folders,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_runs_of_exactly_32_hex_digits() {
        let key = "0123456789ABCDEF0123456789abcdef";
        let text =
            format!("{{ pm_patch = \"{key}\", MaskDigest=\"{key}0\", other = {{ \"{key}\" }} }}");
        let mut found = Vec::new();
        for_each_key(text.as_bytes(), |_, field| found.push(field.to_vec()));
        assert_eq!(found, [b"pm_patch".to_vec(), Vec::new()]);
    }
}
