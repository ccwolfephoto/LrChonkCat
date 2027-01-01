//! What the AI data in `.lrcat-data` is, and which folders it belongs to.
//!
//! `.lrcat-data` is a RocksDB database whose keys are 32 hex digits. The
//! catalog's develop settings, history, snapshots and before-settings refer to
//! those keys. The database is opened read-only, with its log kept elsewhere.
use crate::folders::{Breakdown, Tree};
use crate::remedy::{remedy, Gravity, Remedy};
use crate::run_dir::RunDir;
use crate::Error;
use flate2::read::ZlibDecoder;
use rocksdb::{Options, ReadOptions, DB};
use rusqlite::types::ValueRef;
use rusqlite::Connection;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;

/// The other way to be rid of an AI edit: keep its look and drop the raw.
macro_rules! as_jpeg {
    () => {
        "• Or keep the look as JPEGs\n1. Make a smart collection with Develop > Has AI set to true, and open it. The AI Data tab shows which folders to look in.\n2. Select the photos to replace.\n3. Copy any raw files you may want to edit again somewhere else.\n4. Choose File > Export: JPEG, quality 100, no resizing, All Metadata.\n5. Import the JPEGs and check them.\n6. Select the raws and their virtual copies, choose Photo > Remove Photos, then Delete from Disk.\n7. Choose File > Optimize Catalog."
    };
}
macro_rules! jpeg_cost {
    () => {
        "• Keeping JPEGs: the raw originals are deleted, so you cannot edit from raw again. History, virtual copies, snapshots and collection membership are lost, and flags may be."
    };
}

/// The kinds of AI data: identifier, title and remedy.
pub const KINDS: [(&str, &str, Remedy); 6] = [
    ("ai_denoise", "AI: Denoise", remedy(
        concat!("• Remove the edit\n1. Make a smart collection with Develop > Has AI set to true, and open it. The AI Data tab shows which folders to look in.\n2. Select the photos that do not need Denoise.\n3. In Develop, turn on Auto Sync and turn off Denoise in the Detail panel.\n4. Choose Photo > Clear History Steps > Clear All History Steps Except Last.\n5. Choose File > Optimize Catalog.\n", as_jpeg!()),
        Gravity::Permanent,
        concat!("• Removing the edit: Those photos lose noise reduction and their earlier history steps. Denoise can be run again while you have the original, but it takes time for each photo and the result may differ.\n", jpeg_cost!()),
    )),
    ("ai_remove", "AI: Remove, applied patches", remedy(
        concat!("• Remove the edit\n1. Make a smart collection with Develop > Has AI set to true, and open it. The AI Data tab shows which folders to look in.\n2. Select the photos whose Remove edits you do not need.\n3. In Develop, open each one and delete those edits with the Remove tool.\n4. Choose Photo > Clear History Steps > Clear All History Steps Except Last.\n5. Choose File > Optimize Catalog.\nThis frees the other results too.\n", as_jpeg!()),
        Gravity::Permanent,
        concat!("• Removing the edit: What was removed shows in the photo again, and earlier history steps are gone. Removing it again may not give the same result, and a generative Remove needs an internet connection.\n", jpeg_cost!()),
    )),
    ("ai_variations", "AI: Remove, other results", remedy(
        concat!("• Remove the edit\n1. Make a smart collection with Develop > Has AI set to true, and open it. The AI Data tab shows which folders to look in.\n2. Select the photos whose Remove edits you do not need.\n3. In Develop, open each one and delete those edits with the Remove tool.\n4. Choose Photo > Clear History Steps > Clear All History Steps Except Last.\n5. Choose File > Optimize Catalog.\nThis frees the applied patches too.\n", as_jpeg!()),
        Gravity::Permanent,
        concat!("• Removing the edit: What was removed shows in the photo again, and the alternative results and earlier history steps are gone. Removing it again may not give the same result, and a generative Remove needs an internet connection.\n", jpeg_cost!()),
    )),
    ("ai_masks", "AI: Masks", remedy(
        concat!("• Remove the edit\n1. Make a smart collection with Develop > Has AI set to true, and open it. The AI Data tab shows which folders to look in.\n2. Select the photos whose masks you do not need.\n3. In Develop, open each one and delete those masks in the Masking panel.\n4. Choose Photo > Clear History Steps > Clear All History Steps Except Last.\n5. Choose File > Optimize Catalog.\n", as_jpeg!()),
        Gravity::Permanent,
        concat!("• Removing the edit: The adjustments made through those masks are lost, with earlier history steps. A mask made again may not match, and brushed changes have to be painted again.\n", jpeg_cost!()),
    )),
    ("ai_other", "AI: Settings and other data", remedy(
        "1. In Catalog, click All Photographs. In Grid view, choose Edit > Select All.\n2. Choose Photo > Clear History Steps > Clear All History Steps Except Last.\n3. Choose File > Optimize Catalog.\nThis releases only what current settings no longer refer to.",
        Gravity::Permanent,
        "The cleared history steps are gone for good.",
    )),
    ("ai_unreferenced", "AI: Nothing refers to it", remedy(
        "Choose File > Optimize Catalog.",
        Gravity::None,
        "No photo should change, since nothing was found that uses this data.",
    )),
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

fn add_up(
    connection: &Connection,
    store: &Store,
    uses: &HashMap<u128, Use>,
    run_dir: &RunDir,
) -> Result<Breakdown, Error> {
    run_dir.progress(88, "Adding up AI data by folder")?;
    let mut tree = Tree::new(connection, COUNT)?;
    // In key order, so that the folders come out the same on every run.
    let mut keys: Vec<_> = store.iter().collect();
    keys.sort_unstable();
    for (key, &bytes) in keys {
        let used = uses.get(key);
        let kind = used.and_then(|u| u.kind).unwrap_or(UNREFERENCED);
        // Released by clearing all history but the newest step, or by Optimize.
        let purgeable = match used {
            Some(u) if u.current || u.newest => 0,
            _ => bytes,
        };
        let images = used.map_or(&[][..], |u| &u.images);
        tree.add(kind, bytes, purgeable, images)?;
    }
    Ok(tree.finish())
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
