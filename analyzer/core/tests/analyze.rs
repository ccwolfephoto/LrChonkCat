//! Runs whole analyses on made-up catalogs. No real photo data is used.
use chonkcat_core::{run, Error, Mode, Options};
use rusqlite::Connection;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A temporary folder holding a catalog folder; removed when dropped.
/// The names have a space, an apostrophe, `#`, `?`, `%` and non-ASCII letters.
struct Fixture {
    root: PathBuf,
    catalog: PathBuf,
}

impl Fixture {
    fn new(images: u32) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "chonkcat-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let folder = root.join("Zoë's catalog #1 100%?");
        fs::create_dir_all(&folder).unwrap();
        let catalog = folder.join("Été 2026.lrcat");
        let db = Connection::open(&catalog).unwrap();
        db.execute_batch(&format!(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE Adobe_images (id_local INTEGER PRIMARY KEY, id_global TEXT UNIQUE);
             CREATE TABLE Adobe_libraryImageDevelopHistoryStep
                 (id_local INTEGER PRIMARY KEY, image INTEGER, text BLOB);
             CREATE TABLE AgLibraryKeyword (id_local INTEGER PRIMARY KEY, name TEXT);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {images})
             INSERT INTO Adobe_images SELECT i, hex(randomblob(16)) FROM n;
             INSERT INTO Adobe_libraryImageDevelopHistoryStep
                 SELECT id_local, id_local, randomblob(200) FROM Adobe_images;"
        ))
        .unwrap();
        Fixture { root, catalog }
    }

    fn options(&self, out: &str, mode: Mode) -> Options {
        Options {
            catalog: self.catalog.clone(),
            out: self.root.join(out),
            mode,
            backups_dir: None,
            redact: false,
            verify: false,
        }
    }

    fn sidecar(&self, path: &str, bytes: usize) {
        let path = self.catalog.parent().unwrap().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0; bytes]).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.root));
    }
}

/// Every file at or under a folder, with its contents.
fn contents(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(contents(&path));
        } else {
            found.insert(path.clone(), fs::read(path).unwrap());
        }
    }
    found
}

/// The named column of the row of `tables.csv` for a table.
fn table_value(out: &Path, table: &str, column: &str) -> String {
    let mut reader = csv::Reader::from_path(out.join("tables.csv")).unwrap();
    let at = reader
        .headers()
        .unwrap()
        .iter()
        .position(|h| h == column)
        .unwrap();
    let row = reader
        .records()
        .map(Result::unwrap)
        .find(|r| &r[0] == table);
    row.unwrap()[at].to_string()
}

fn status(out: &Path) -> String {
    let text = fs::read_to_string(out.join("status.txt")).unwrap();
    text.lines().nth(1).unwrap().to_string()
}

#[test]
fn neither_mode_changes_the_catalog_folder() {
    let fixture = Fixture::new(100);
    fixture.sidecar("Été 2026.lrcat-data/000001.blob", 1000);
    fixture.sidecar("Été 2026 Previews.lrdata/A/AB/preview", 2000);
    fixture.sidecar("Été 2026 Smart Previews.lrdata/smart.dng", 3000);
    fixture.sidecar("Backups/2026-01-01/old.zip", 400);
    let folder = fixture.catalog.parent().unwrap().to_path_buf();
    let before = contents(&folder);

    for (out, mode) in [("snapshot", Mode::Snapshot), ("live", Mode::Live)] {
        let options = fixture.options(out, mode);
        assert_eq!(run(&options).unwrap(), "ok");
        assert_eq!(status(&options.out), "ok");
        assert!(contents(&folder) == before, "{mode:?} changed the folder");
        for name in ["report.html", "report.json", "findings.csv", "tables.csv"] {
            assert!(options.out.join(name).is_file(), "{name}");
        }
    }
}

#[test]
fn group_totals_add_up_to_the_files_on_disk() {
    let fixture = Fixture::new(500);
    fixture.sidecar("Été 2026.lrcat-data/000001.blob", 1000);
    fixture.sidecar("Été 2026 Previews.lrdata/preview", 2000);
    fixture.sidecar("Été 2026 Helper.lrdata/helper.db", 50);
    fixture.sidecar("Backups/a/first.zip", 400);
    fixture.sidecar("Unrelated Previews.lrdata/preview", 9999);
    let options = fixture.options("out", Mode::Snapshot);
    run(&options).unwrap();

    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(options.out.join("report.json")).unwrap()).unwrap();
    let lrcat = fs::metadata(&fixture.catalog).unwrap().len();
    assert_eq!(
        report["total_bytes"].as_u64().unwrap(),
        lrcat + 1000 + 2000 + 50 + 400
    );
}

#[test]
fn snapshot_sees_the_wal_and_live_does_not() {
    let fixture = Fixture::new(10);
    // Held open, so the new rows stay in the WAL like edits in a running Lightroom.
    let writer = Connection::open(&fixture.catalog).unwrap();
    writer
        .execute_batch(
            "PRAGMA wal_autocheckpoint = 0;
             INSERT INTO AgLibraryKeyword (name) VALUES ('one'), ('two'), ('three');",
        )
        .unwrap();

    let snapshot = fixture.options("snapshot", Mode::Snapshot);
    run(&snapshot).unwrap();
    assert_eq!(table_value(&snapshot.out, "AgLibraryKeyword", "rows"), "3");

    let live = fixture.options("live", Mode::Live);
    run(&live).unwrap();
    assert_eq!(table_value(&live.out, "AgLibraryKeyword", "rows"), "0");
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(live.out.join("report.json")).unwrap()).unwrap();
    assert!(report["wal_bytes"].as_u64().unwrap() > 0);
}

#[test]
fn twenty_thousand_images() {
    let fixture = Fixture::new(20_000);
    let options = fixture.options("out", Mode::Snapshot);
    run(&options).unwrap();
    assert_eq!(table_value(&options.out, "Adobe_images", "rows"), "20000");
}

#[test]
fn cancel_stops_the_run_and_leaves_no_copy() {
    let fixture = Fixture::new(10);
    let options = fixture.options("out", Mode::Snapshot);
    fs::create_dir_all(&options.out).unwrap();
    fs::write(options.out.join("cancel"), "").unwrap();

    assert!(matches!(run(&options), Err(Error::Cancelled)));
    assert_eq!(status(&options.out), "cancelled");
    assert!(!options.out.join("report.html").exists());
}

#[test]
fn out_inside_the_catalog_folder_is_refused_without_creating_it() {
    let fixture = Fixture::new(1);
    let mut options = fixture.options("unused", Mode::Snapshot);
    options.out = fixture.catalog.parent().unwrap().join("new/report");
    assert!(matches!(run(&options), Err(Error::Usage(_))));
    assert!(!fixture.catalog.parent().unwrap().join("new").exists());
}

#[test]
fn a_file_that_is_not_a_catalog_is_reported() {
    let fixture = Fixture::new(1);
    fs::write(&fixture.catalog, "not a database").unwrap();
    let options = fixture.options("out", Mode::Snapshot);
    assert_eq!(run(&options).unwrap_err().exit_code(), 3);
    assert_eq!(status(&options.out), "catalog_unreadable");
}

#[test]
fn redacted_reports_hold_no_paths() {
    let fixture = Fixture::new(1);
    let mut options = fixture.options("out", Mode::Snapshot);
    options.redact = true;
    run(&options).unwrap();
    for name in ["report.json", "report.html", "findings.csv", "tables.csv"] {
        let text = fs::read_to_string(options.out.join(name)).unwrap();
        assert!(!text.contains("chonkcat-test-"), "{name}");
        assert!(!text.contains("Été 2026"), "{name}");
    }
}
