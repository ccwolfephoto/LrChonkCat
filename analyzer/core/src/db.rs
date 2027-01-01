//! Table and page statistics from the catalog, through SQLite's `dbstat`.
use crate::ai;
use crate::folders::Breakdown;
use crate::history::{self, History};
use crate::previews;
use crate::run_dir::RunDir;
use crate::snapshot::fingerprint;
use crate::Error;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const SQL_TABLES: &str = "SELECT name, type, tbl_name FROM sqlite_schema \
    WHERE type IN ('table', 'index') \
    UNION ALL SELECT 'sqlite_schema', 'table', 'sqlite_schema'";
pub const SQL_DBSTAT: &str = "SELECT name, pageno AS pages, pgsize AS total_bytes, \
    payload AS payload_bytes, unused AS unused_bytes FROM dbstat WHERE aggregate = TRUE";
pub const SQL_ROWS: &str = "SELECT count(*) FROM \"<table>\"";
pub const SQL_PRAGMAS: &str = "PRAGMA page_size; PRAGMA page_count; PRAGMA freelist_count;";

#[derive(Serialize)]
pub struct Table {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub table_name: String,
    pub category: &'static str,
    pub rows: Option<i64>,
    pub pages: i64,
    pub total_bytes: i64,
    pub payload_bytes: i64,
    pub unused_bytes: i64,
}

#[derive(Serialize)]
pub struct Database {
    pub page_size: i64,
    pub page_count: i64,
    pub freelist_count: i64,
    pub wal_mode: bool,
    /// Whether this looks like a Lightroom catalog whose schema we know.
    pub recognized: bool,
    pub verified: Option<bool>,
    pub tables: Vec<Table>,
    /// The AI data and previews matched to this catalog, if both could be read.
    #[serde(skip)]
    pub ai: Option<Breakdown>,
    #[serde(skip)]
    pub previews: Option<Breakdown>,
    #[serde(skip)]
    pub history: Option<History>,
    /// Why a breakdown is missing.
    #[serde(skip)]
    pub problems: Vec<String>,
}

/// What was read from beside the catalog, to be matched to it.
pub struct Inputs {
    pub ai: Option<ai::Store>,
    /// The error is why `previews.db` could not be read.
    pub previews: Result<Option<previews::Listing>, String>,
    /// Whether to estimate what clearing history would purge, by folder.
    pub history: bool,
}

/// The catalog category a table belongs to.
pub fn category(kind: &str, table: &str) -> &'static str {
    if kind == "index" {
        return "indexes";
    }
    let starts = |prefixes: &[&str]| prefixes.iter().any(|p| table.starts_with(p));
    match table {
        "Adobe_libraryImageDevelopHistoryStep" => "develop_history",
        "Adobe_AdditionalMetadata" => "xmp",
        "Adobe_imageDevelopSettings" => "develop_settings",
        "Adobe_imageDevelopBeforeSettings" => "before_settings",
        "Adobe_libraryImageDevelopSnapshot" => "snapshots",
        "Adobe_faceProperties"
        | "Adobe_libraryImageFaceProcessHistory"
        | "AgLibraryKeywordFace" => "faces",
        _ if starts(&["AgLibraryFace"]) => "faces",
        _ if starts(&["AgLibraryKeyword"]) => "keywords",
        _ if starts(&["AgPhotoProperty", "AgSearchablePhotoProperty"]) => "plugin_data",
        _ if starts(&["AgLibraryPublished", "AgRemotePhoto", "AgPublish"]) => "publish",
        _ => "records",
    }
}

/// Fails unless the file starts like an SQLite database.
pub fn check_header(catalog: &Path) -> Result<bool, Error> {
    let mut header = [0u8; 20];
    File::open(catalog)
        .and_then(|mut f| f.read_exact(&mut header))
        .map_err(|e| Error::CatalogUnreadable(e.to_string()))?;
    if !header.starts_with(b"SQLite format 3\0") {
        return Err(Error::CatalogUnreadable(
            "It is not an SQLite database.".into(),
        ));
    }
    // Byte 18 is 2 in WAL mode. An immutable connection cannot report this itself.
    Ok(header[18] == 2)
}

/// Reads the temporary copy, which is the only database ever opened for writing.
pub fn read_copy(
    copy: &Path,
    inputs: &Inputs,
    verify: bool,
    run_dir: &RunDir,
) -> Result<Database, Error> {
    let wal_mode = check_header(copy)?;
    let connection = Connection::open(copy)?;
    read(&connection, wal_mode, inputs, verify, run_dir)
}

/// Reads the original file without locks, ignoring the WAL. The second value
/// is true if the file changed during every attempt.
pub fn read_live(
    catalog: &Path,
    inputs: &Inputs,
    verify: bool,
    run_dir: &RunDir,
    attempts: u32,
) -> Result<(Database, bool), Error> {
    let wal_mode = check_header(catalog)?;
    let mut attempt = 1;
    loop {
        let before = fingerprint(catalog)?;
        let result =
            open_immutable(catalog).and_then(|c| read(&c, wal_mode, inputs, verify, run_dir));
        // Only the main file is read, so changes to the WAL do not matter.
        let unchanged = fingerprint(catalog)?[0] == before[0];
        match result {
            Ok(database) if unchanged => return Ok((database, false)),
            Ok(database) if attempt == attempts => return Ok((database, true)),
            Err(e @ Error::Cancelled) => return Err(e),
            Err(e) if unchanged || attempt == attempts => return Err(e),
            _ => attempt += 1,
        }
    }
}

pub fn open_immutable(catalog: &Path) -> Result<Connection, Error> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI;
    let connection = Connection::open_with_flags(immutable_uri(catalog), flags)?;
    connection.pragma_update(None, "query_only", true)?;
    Ok(connection)
}

fn immutable_uri(path: &Path) -> String {
    let mut uri = String::from("file:");
    for &byte in path.to_string_lossy().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri.push_str("?immutable=1");
    uri
}

fn read(
    connection: &Connection,
    wal_mode: bool,
    inputs: &Inputs,
    verify: bool,
    run_dir: &RunDir,
) -> Result<Database, Error> {
    let cancel = run_dir.cancel_file();
    // Lets a long query be interrupted when the plugin asks to cancel.
    connection.progress_handler(100_000, Some(move || cancel.exists()))?;
    let pragma = |name: &str| connection.pragma_query_value(None, name, |r| r.get::<_, i64>(0));

    run_dir.progress(10, "Reading table sizes")?;
    let page_size = pragma("page_size")?;
    let page_count = pragma("page_count")?;
    let freelist_count = pragma("freelist_count")?;

    let mut schema = connection.prepare(SQL_TABLES)?;
    let schema: std::collections::BTreeMap<String, (String, String)> = schema
        .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<Result<_, _>>()?;

    // One table or index at a time gives the same numbers as the whole query,
    // and lets progress follow the share of the file that has been read.
    let mut statistics = connection.prepare(&format!("{SQL_DBSTAT} AND name = ?1"))?;
    let used_pages = (page_count - freelist_count).max(1);
    let mut read_pages = 0;
    let mut tables = Vec::new();
    for (name, (kind, table_name)) in &schema {
        let percent = 10 + (75 * read_pages / used_pages).min(75) as u32;
        run_dir.progress(percent, &format!("Reading table sizes: {table_name}"))?;
        // Views and virtual tables have no pages, so they give no row.
        let rows = statistics.query_map([name], |r| {
            Ok(Table {
                category: category(kind, table_name),
                name: name.clone(),
                kind: kind.clone(),
                table_name: table_name.clone(),
                rows: None,
                pages: r.get(1)?,
                total_bytes: r.get(2)?,
                payload_bytes: r.get(3)?,
                unused_bytes: r.get(4)?,
            })
        })?;
        for table in rows {
            let table = table?;
            read_pages += table.pages;
            tables.push(table);
        }
    }
    tables.sort_by(|a, b| b.total_bytes.cmp(&a.total_bytes).then(a.name.cmp(&b.name)));

    let count = tables.len().max(1);
    for (done, table) in tables.iter_mut().enumerate() {
        if table.kind != "table" {
            continue;
        }
        run_dir.progress(85 + (5 * done / count) as u32, "Counting rows")?;
        let quoted = table.name.replace('"', "\"\"");
        let sql = SQL_ROWS.replace("<table>", &quoted);
        table.rows = match connection.query_row(&sql, [], |r| r.get(0)) {
            Ok(n) => Some(n),
            // Some tables need code only Lightroom has; leave their count empty.
            Err(e) => match Error::from(e) {
                Error::Internal(_) => None,
                other => return Err(other),
            },
        };
    }

    let mut problems = Vec::new();
    let ai = optional(
        "AI data",
        inputs
            .ai
            .as_ref()
            .map(|store| ai::breakdown(connection, store, run_dir)),
        &mut problems,
    )?;
    let previews = optional(
        "previews",
        match &inputs.previews {
            Err(reason) => Some(Err(Error::Internal(reason.clone()))),
            Ok(listing) => listing
                .as_ref()
                .map(|listing| previews::breakdown(connection, listing, run_dir)),
        },
        &mut problems,
    )?;

    let history = optional(
        "history",
        inputs
            .history
            .then(|| history::breakdown(connection, run_dir)),
        &mut problems,
    )?;

    let verified = if verify {
        run_dir.progress(90, "Checking integrity")?;
        match connection.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0)) {
            Ok(answer) if answer == "ok" => Some(true),
            Ok(answer) => return Err(Error::ReadInconsistent(answer)),
            Err(e) => match Error::from(e) {
                Error::Internal(_) => Some(false),
                other => return Err(other),
            },
        }
    } else {
        None
    };

    Ok(Database {
        page_size,
        page_count,
        freelist_count,
        wal_mode,
        recognized: schema.contains_key("Adobe_images"),
        verified,
        tables,
        ai,
        previews,
        history,
        problems,
    })
}

/// A layout we do not know still gets total sizes, without a breakdown.
fn optional<T>(
    what: &str,
    result: Option<Result<T, Error>>,
    problems: &mut Vec<String>,
) -> Result<Option<T>, Error> {
    match result {
        Some(Ok(breakdown)) => Ok(Some(breakdown)),
        Some(Err(Error::Cancelled)) => Err(Error::Cancelled),
        Some(Err(reason)) => {
            problems.push(format!("The {what} could not be broken down: {reason}"));
            Ok(None)
        }
        None => Ok(None),
    }
}
