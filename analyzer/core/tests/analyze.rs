//! Runs whole analyses on made-up catalogs. No real photo data is used.
use chonkcat_core::{run, Error, Mode, Options};
use rusqlite::Connection;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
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
            skip_ai_data: false,
            skip_previews: false,
            skip_history: false,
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

/// A settings text as Lightroom stores history: a length, then a zlib stream.
fn compressed(text: &str) -> Vec<u8> {
    let mut out = (text.len() as u32).to_be_bytes().to_vec();
    let mut zip = flate2::write::ZlibEncoder::new(&mut out, flate2::Compression::default());
    zip.write_all(text.as_bytes()).unwrap();
    zip.finish().unwrap();
    out
}

fn key(n: u32) -> String {
    format!("{n:032X}")
}

/// Two photos in two folders, and AI data of each sort beside the catalog.
fn ai_fixture() -> Fixture {
    let fixture = Fixture::new(0);
    let db = Connection::open(&fixture.catalog).unwrap();
    db.execute_batch(
        "DROP TABLE Adobe_images;
         DROP TABLE Adobe_libraryImageDevelopHistoryStep;
         CREATE TABLE Adobe_images (id_local INTEGER PRIMARY KEY, rootFile INTEGER);
         CREATE TABLE AgLibraryFile
             (id_local INTEGER PRIMARY KEY, id_global TEXT, folder INTEGER, idx_filename TEXT);
         CREATE TABLE Adobe_variablesTable (name TEXT, value TEXT);
         CREATE TABLE AgLibraryFolder
             (id_local INTEGER PRIMARY KEY, rootFolder INTEGER, pathFromRoot TEXT);
         CREATE TABLE AgLibraryRootFolder
             (id_local INTEGER PRIMARY KEY, name TEXT, absolutePath TEXT);
         CREATE TABLE Adobe_libraryImageDevelopHistoryStep
             (id_local INTEGER PRIMARY KEY, image INTEGER, dateCreated REAL, text BLOB);
         CREATE TABLE Adobe_imageDevelopSettings
             (id_local INTEGER PRIMARY KEY, image INTEGER, text TEXT);
         CREATE TABLE Adobe_libraryImageDevelopSnapshot
             (id_local INTEGER PRIMARY KEY, image INTEGER, text BLOB);
         CREATE TABLE Adobe_imageDevelopBeforeSettings
             (id_local INTEGER PRIMARY KEY, developSettings INTEGER, beforeText TEXT);
         INSERT INTO AgLibraryRootFolder VALUES
             (1, 'Weddings', '/a/Weddings/'), (2, 'Recitals', '/a/Recitals/');
         INSERT INTO AgLibraryFolder VALUES (1, 1, '2024/June/'), (2, 2, '');
         INSERT INTO AgLibraryFile VALUES (1, 'AAAAAAAA-0000-0000-0000-000000000001', 1, 'one.dng'),
             (2, 'AAAAAAAA-0000-0000-0000-000000000002', 2, 'two.dng');
         INSERT INTO Adobe_variablesTable VALUES ('AgPreviewBuilder_standardSize', '1440.0');
         INSERT INTO Adobe_images VALUES (1, 1), (2, 2);",
    )
    .unwrap();

    // Key 1: Denoise, in current settings of photo 1.
    // Key 5: applied by both photos, so it counts once, with photo 1.
    let current = format!(
        "s = {{ OriginalInstanceDigest = \"{}\", pm_patch = \"{}\" }}",
        key(1),
        key(5)
    );
    db.execute(
        "INSERT INTO Adobe_imageDevelopSettings VALUES (1, 1, ?1), (2, 2, ?2)",
        [current, format!("s = {{ pm_patch = \"{}\" }}", key(5))],
    )
    .unwrap();
    // Key 2: only in an older step. Key 3: only in the newest step.
    for (id, when, text) in [
        (1, 1.0, format!("s = {{ MaskDigest = \"{}\" }}", key(2))),
        (
            2,
            2.0,
            format!("s = {{ pm_patch_variation = \"{}\" }}", key(3)),
        ),
    ] {
        db.execute(
            "INSERT INTO Adobe_libraryImageDevelopHistoryStep VALUES (?1, 1, ?2, ?3)",
            rusqlite::params![id, when, compressed(&text)],
        )
        .unwrap();
    }
    drop(db);

    // Key 4: nothing refers to it.
    let mut store = fixture.catalog.clone().into_os_string();
    store.push("-data");
    let mut options = rocksdb::Options::default();
    options.create_if_missing(true);
    let store = rocksdb::DB::open(&options, store).unwrap();
    for (n, bytes) in [(1, 10_000), (2, 2_000), (3, 300), (4, 40), (5, 5)] {
        store.put(key(n), vec![7; bytes]).unwrap();
    }
    fixture
}

fn report(out: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(out.join("report.json")).unwrap()).unwrap()
}

#[test]
fn ai_data_is_split_by_kind_and_folder() {
    let fixture = ai_fixture();
    let folder = fixture.catalog.parent().unwrap().to_path_buf();
    let before = contents(&folder);
    for (out, mode) in [("snapshot", Mode::Snapshot), ("live", Mode::Live)] {
        let options = fixture.options(out, mode);
        assert_eq!(run(&options).unwrap(), "ok");
        assert!(contents(&folder) == before, "{mode:?} changed the folder");
        assert!(!options.out.join("rocksdb-log").exists());
    }
    let report = report(&fixture.root.join("snapshot"));

    let kinds: Vec<(u64, u64)> = report["ai"]["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| {
            (
                k["bytes"].as_u64().unwrap(),
                k["purgeable"].as_u64().unwrap(),
            )
        })
        .collect();
    // Denoise, applied patch, variation, mask, other, unreferenced.
    assert_eq!(
        kinds,
        [
            (10_000, 0),
            (5, 0),
            (300, 0),
            (2_000, 2_000),
            (0, 0),
            (40, 40)
        ]
    );

    // The findings add up to the folder on disk.
    let on_disk: u64 = contents(&folder)
        .iter()
        .filter(|(path, _)| path.to_string_lossy().contains(".lrcat-data"))
        .map(|(_, bytes)| bytes.len() as u64)
        .sum();
    let found: u64 = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["kind"] == "ai_data")
        .map(|f| f["bytes"].as_u64().unwrap())
        .sum();
    assert_eq!(found, on_disk);

    // An AI edit the user can remove is purgeable in full.
    let denoise = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["finding_id"] == "ai_denoise")
        .unwrap();
    assert_eq!(denoise["purgeable_bytes"], denoise["bytes"]);
    assert_eq!(denoise["gravity"], "permanent");
    let consequences = denoise["consequences"].as_str().unwrap();
    assert!(consequences.contains("Denoise"), "{consequences}");
    // Every finding has steps and says what they cost.
    for finding in report["findings"].as_array().unwrap() {
        for field in ["advice", "consequences", "gravity"] {
            assert!(!finding[field].as_str().unwrap().is_empty(), "{finding}");
        }
    }
    assert_eq!(denoise["actionable"], true);
    let overhead = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["finding_id"] == "ai_overhead")
        .unwrap();
    assert_eq!(overhead["actionable"], false);
    let advice = denoise["advice"].as_str().unwrap();
    assert!(
        advice.starts_with("• Remove the edit\n1. In the Folders panel"),
        "{advice}"
    );
    assert!(
        advice.contains("• Or keep the look as JPEGs\n1."),
        "{advice}"
    );

    // Each folder is its own entries plus its subfolders.
    let total = |f: &serde_json::Value| -> u64 {
        f["bytes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap())
            .sum()
    };
    let folders = report["ai"]["folders"].as_array().unwrap();
    let named = |name: &str| folders.iter().find(|f| f["name"] == name).unwrap();
    assert_eq!(total(named("Weddings")), 12_305);
    assert_eq!(total(named("2024")), 12_305);
    assert_eq!(total(named("June")), 12_305);
    assert_eq!(total(named("Unknown folder")), 40);
    assert!(folders
        .iter()
        .all(|f| f["name"] != "Recitals" || total(f) == 0));
    assert_eq!(named("Weddings")["purgeable"], 2_000);
}

#[test]
fn redacted_reports_hold_no_folder_names() {
    let fixture = ai_fixture();
    let mut options = fixture.options("out", Mode::Snapshot);
    options.redact = true;
    run(&options).unwrap();
    for name in ["report.json", "report.html"] {
        let text = fs::read_to_string(options.out.join(name)).unwrap();
        assert!(!text.contains("Weddings"), "{name}");
    }
    assert_eq!(report(&options.out)["ai"]["folders"][0]["name"], "Folder 1");
}

/// The folders and originals of `ai_fixture`, with previews of photo 1 and 2.
fn preview_fixture() -> Fixture {
    let fixture = ai_fixture();
    let one = "AAAAAAAA-0000-0000-0000-000000000001";
    let two = "AAAAAAAA-0000-0000-0000-000000000002";
    let gone = "AAAAAAAA-0000-0000-0000-000000000009";

    // Photo 1's original exists; photo 2's does not.
    let originals = fixture.root.join("originals");
    fs::create_dir_all(originals.join("2024/June")).unwrap();
    fs::write(originals.join("2024/June/one.dng"), "raw").unwrap();
    let db = Connection::open(&fixture.catalog).unwrap();
    db.execute(
        "UPDATE AgLibraryRootFolder SET absolutePath = ?1 WHERE id_local = 1",
        [format!("{}/", originals.display())],
    )
    .unwrap();
    drop(db);

    let previews = "Été 2026 Previews.lrdata";
    fixture.sidecar(&format!("{previews}/root-pixels.db"), 7);
    // uuid, long side, the photo's long side, bytes, the photo if listed
    let levels = [
        (one, 1024, 8192, 100, Some(1)),
        (one, 2048, 8192, 200, Some(1)),
        (one, 4096, 8192, 400, Some(1)),
        (one, 8192, 8192, 800, Some(1)),
        // A small photo is full size at an ordinary level: not a 1:1 preview.
        (two, 960, 960, 30, Some(2)),
        (gone, 1024, 8192, 5, None),
    ];
    for (uuid, side, _, bytes, _) in levels {
        fixture.sidecar(&format!("{previews}/A/{uuid}-d_{side}"), bytes);
    }
    fixture.sidecar(&format!("{previews}/A/{one}-old_1024"), 3);

    let path = fixture.catalog.with_file_name(previews).join("previews.db");
    let db = Connection::open(path).unwrap();
    db.execute_batch(
        "PRAGMA journal_mode = WAL;
         CREATE TABLE Pyramid (uuid, digest, croppedWidth, croppedHeight);
         CREATE TABLE PyramidLevel (uuid, digest, longDimension);
         CREATE TABLE ImageCacheEntry (imageId, uuid, digest);",
    )
    .unwrap();
    for (uuid, side, full, _, image) in levels {
        db.execute(
            "INSERT INTO PyramidLevel VALUES (?1, 'd', ?2)",
            rusqlite::params![uuid, f64::from(side)],
        )
        .unwrap();
        let known: bool = db
            .query_row(
                "SELECT count(*) FROM Pyramid WHERE uuid = ?1",
                [uuid],
                |r| r.get::<_, i64>(0).map(|n| n > 0),
            )
            .unwrap();
        if !known {
            db.execute(
                "INSERT INTO Pyramid VALUES (?1, 'd', ?2, 10)",
                rusqlite::params![uuid, f64::from(full)],
            )
            .unwrap();
            if let Some(image) = image {
                db.execute(
                    "INSERT INTO ImageCacheEntry VALUES (?1, ?2, 'd')",
                    // Lightroom stores the id as a REAL.
                    rusqlite::params![f64::from(image), uuid],
                )
                .unwrap();
            }
        }
    }
    drop(db);

    let smart = "Été 2026 Smart Previews.lrdata";
    fixture.sidecar(&format!("{smart}/A/{one}.dng"), 1000);
    fixture.sidecar(&format!("{smart}/A/{two}.dng"), 2000);
    fixture.sidecar(&format!("{smart}/A/{gone}.dng"), 50);
    fixture
}

#[test]
fn previews_are_split_by_kind_and_folder() {
    let fixture = preview_fixture();
    let folder = fixture.catalog.parent().unwrap().to_path_buf();
    let before = contents(&folder);
    let size_of = |name: &str| -> u64 {
        contents(&folder)
            .iter()
            .filter(|(path, _)| path.to_string_lossy().contains(name))
            .map(|(_, bytes)| bytes.len() as u64)
            .sum()
    };

    for (out, mode) in [("snapshot", Mode::Snapshot), ("live", Mode::Live)] {
        let options = fixture.options(out, mode);
        assert_eq!(run(&options).unwrap(), "ok");
        assert!(contents(&folder) == before, "{mode:?} changed the folder");

        let report = report(&options.out);
        let kinds: Vec<(u64, u64)> = report["previews"]["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| {
                (
                    k["bytes"].as_u64().unwrap(),
                    k["purgeable"].as_u64().unwrap(),
                )
            })
            .collect();
        let database = size_of("previews.db");
        assert_eq!(
            kinds,
            [
                (330, 0),     // standard
                (1200, 1200), // 1:1
                (5, 5),       // of removed photos
                (3, 0),       // other files
                (7, 0),       // small thumbnails
                (database, 0),
                (1000, 1000), // smart, original online
                (2000, 0),    // smart, original not found
                (50, 50),     // smart, of removed photos
                (0, 0),
            ],
            "{mode:?}"
        );

        // The findings add up to the two folders on disk.
        for (group, name) in [
            ("previews", " Previews.lrdata"),
            ("smart_previews", " Smart Previews.lrdata"),
        ] {
            let found: u64 = report["findings"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|f| f["kind"] == group)
                .map(|f| f["bytes"].as_u64().unwrap())
                .sum();
            let on_disk = size_of(&format!("2026{name}"));
            assert_eq!(found, on_disk, "{group}");
        }

        let folders = report["previews"]["folders"].as_array().unwrap();
        let named = |name: &str| folders.iter().find(|f| f["name"] == name).unwrap();
        assert_eq!(named("June")["photos"], 1);
        assert_eq!(named("June")["purgeable"], 2200);
        assert_eq!(named("Recitals")["purgeable"], 0);
    }
}

#[test]
fn previews_without_a_readable_database_keep_their_totals() {
    let fixture = preview_fixture();
    let database = fixture
        .catalog
        .with_file_name("Été 2026 Previews.lrdata")
        .join("previews.db");
    fs::write(database, "not a database").unwrap();
    let options = fixture.options("out", Mode::Snapshot);
    assert_eq!(run(&options).unwrap(), "ok");
    let report = report(&options.out);
    assert!(report["previews"].is_null());
    assert!(report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["finding_id"] == "smart_previews" && f["bytes"] == 3050));
}

/// Photos 1 and 2 in a root folder's `2020/` and `2020/June/`, photo 3 in `2021/`.
/// Step sizes are powers of ten or two, so each sum shows which steps it holds.
fn history_fixture(import: &str) -> Fixture {
    let fixture = Fixture::new(1);
    let db = Connection::open(&fixture.catalog).unwrap();
    db.execute_batch(
        "DROP TABLE Adobe_images;
         DROP TABLE Adobe_libraryImageDevelopHistoryStep;
         CREATE TABLE Adobe_images (id_local INTEGER PRIMARY KEY, rootFile INTEGER);
         CREATE TABLE AgLibraryFile (id_local INTEGER PRIMARY KEY, folder INTEGER);
         CREATE TABLE AgLibraryFolder (id_local INTEGER PRIMARY KEY, pathFromRoot TEXT, rootFolder INTEGER);
         CREATE TABLE AgLibraryRootFolder (id_local INTEGER PRIMARY KEY, name TEXT, absolutePath TEXT);
         CREATE TABLE Adobe_libraryImageDevelopHistoryStep
             (id_local INTEGER PRIMARY KEY, image INTEGER, dateCreated REAL, name TEXT, text BLOB);
         INSERT INTO AgLibraryRootFolder VALUES (1, 'Pictures', '/Volumes/Pictures/');
         INSERT INTO AgLibraryFolder VALUES (1, '2020/', 1), (2, '2020/June/', 1), (3, '2021/', 1);
         INSERT INTO AgLibraryFile VALUES (1, 1), (2, 2), (3, 3);
         INSERT INTO Adobe_images VALUES (1, 1), (2, 2), (3, 3);",
    )
    .unwrap();
    // Photo, order, name, bytes.
    let steps = [
        (1, 1, import, 1),
        (1, 2, "Exposure", 10),
        (1, 3, "Contrast", 100),
        (1, 4, "Export - Hard Drive (9/2/2010 12:47:40 AM)", 1000),
        (2, 1, import, 2),
        (2, 2, "Crop", 20),
        (2, 3, "Tint", 200),
        (3, 1, import, 4),
    ];
    for (image, at, name, bytes) in steps {
        db.execute(
            "INSERT INTO Adobe_libraryImageDevelopHistoryStep (image, dateCreated, name, text) \
             VALUES (?1, ?2, ?3, zeroblob(?4))",
            (image, at, name, bytes),
        )
        .unwrap();
    }
    fixture
}

fn folder<'a>(report: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    let folders = report["history"]["folders"].as_array().unwrap();
    folders.iter().find(|f| f["name"] == name).unwrap()
}

#[test]
fn history_is_estimated_for_both_choices_by_folder() {
    let fixture = history_fixture("Import (1/22/2008 12:04:27 AM)");
    let options = fixture.options("out", Mode::Snapshot);
    run(&options).unwrap();
    let report = report(&options.out);

    // Develop removes 10 and 20; All also removes 1, 100, 2 (imports and the
    // newest develop step under an export).
    let kinds = &report["history"]["kinds"];
    assert_eq!(kinds[0]["purgeable"], 30);
    assert_eq!(kinds[1]["purgeable"], 103);
    assert_eq!(kinds[2]["bytes"], 1000 + 200 + 4);
    assert_eq!(report["history_develop_known"], true);

    let year = folder(&report, "2020");
    assert_eq!(year["purgeable"], 133);
    assert_eq!(year["own_purgeable"], 111);
    assert_eq!(year["steps"], 7);
    assert_eq!(year["photos"], 2);
    assert_eq!(year["largest"], 1111);
    let june = folder(&report, "June");
    assert_eq!(june["purgeable"], 22);
    assert_eq!(folder(&report, "Pictures")["purgeable"], 133);
    assert_eq!(
        folder(&report, "Pictures")["bytes"],
        serde_json::json!([30, 103, 1204])
    );

    let finding = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["finding_id"] == "develop_history")
        .unwrap();
    assert_eq!(finding["purgeable_bytes"], 133);
    assert_eq!(finding["photo_count"], 3);
    let advice = finding["advice"].as_str().unwrap();
    assert!(
        advice.contains("All History Steps Except Last: about 133 B"),
        "{advice}"
    );
    assert!(
        advice.contains("Develop History Steps Except Last: about 30 B"),
        "{advice}"
    );
}

#[test]
fn the_develop_choice_is_not_guessed_without_a_dated_step() {
    let fixture = history_fixture("Importation");
    let db = Connection::open(&fixture.catalog).unwrap();
    db.execute_batch("DELETE FROM Adobe_libraryImageDevelopHistoryStep WHERE name LIKE 'Export%'")
        .unwrap();
    let options = fixture.options("out", Mode::Snapshot);
    run(&options).unwrap();
    let report = report(&options.out);

    assert_eq!(report["history_develop_known"], false);
    assert_eq!(report["history"]["kinds"][0]["purgeable"], 0);
    assert_eq!(report["history"]["kinds"][1]["purgeable"], 1 + 10 + 2 + 20);
}

#[test]
fn redacted_history_holds_no_folder_names() {
    let fixture = history_fixture("Import (1/22/2008 12:04:27 AM)");
    let mut options = fixture.options("out", Mode::Snapshot);
    options.redact = true;
    run(&options).unwrap();
    let page = fs::read_to_string(options.out.join("report.json")).unwrap();
    assert!(!page.contains("Pictures") && !page.contains("June"));
    assert_eq!(
        report(&options.out)["history"]["folders"][0]["name"],
        "Folder 1"
    );
}

#[test]
fn history_of_twenty_thousand_photos_adds_up() {
    let fixture = history_fixture("Import (1/22/2008 12:04:27 AM)");
    let db = Connection::open(&fixture.catalog).unwrap();
    db.execute_batch(
        "WITH RECURSIVE n(i) AS (SELECT 4 UNION ALL SELECT i + 1 FROM n WHERE i < 20000)
         INSERT INTO Adobe_images SELECT i, 1 + i % 3 FROM n;
         INSERT INTO Adobe_libraryImageDevelopHistoryStep (image, dateCreated, name, text)
             SELECT id_local, k.column1, k.column2, zeroblob(100) FROM Adobe_images,
             (VALUES (1, 'Exposure'), (2, 'Contrast'), (3, 'Crop')) k WHERE id_local > 3;",
    )
    .unwrap();
    let options = fixture.options("out", Mode::Snapshot);
    run(&options).unwrap();
    let report = report(&options.out);

    let folders = report["history"]["folders"].as_array().unwrap();
    for (at, parent) in folders.iter().enumerate() {
        let children = folders.iter().filter(|f| f["parent"] == at);
        let below: u64 = children.map(|f| f["purgeable"].as_u64().unwrap()).sum();
        assert_eq!(
            parent["purgeable"].as_u64().unwrap(),
            below + parent["own_purgeable"].as_u64().unwrap()
        );
    }
    assert_eq!(folder(&report, "Pictures")["photos"], 20000);
    assert_eq!(folder(&report, "Pictures")["purgeable"], 133 + 19997 * 200);
}

#[test]
fn each_breakdown_can_be_left_out_without_changing_the_sizes() {
    let fixture = ai_fixture();
    // The history breakdown reads step names, which the AI tests have no use for.
    Connection::open(&fixture.catalog)
        .unwrap()
        .execute_batch("ALTER TABLE Adobe_libraryImageDevelopHistoryStep ADD COLUMN name TEXT")
        .unwrap();
    let mut total = None;
    for choice in 0..8 {
        let mut options = fixture.options(&format!("out{choice}"), Mode::Snapshot);
        options.skip_ai_data = choice & 1 != 0;
        options.skip_previews = choice & 2 != 0;
        options.skip_history = choice & 4 != 0;
        run(&options).unwrap();
        let report = report(&options.out);
        let bytes = report["total_bytes"].as_u64().unwrap();
        assert_eq!(*total.get_or_insert(bytes), bytes, "choice {choice}");
        assert_eq!(report["ai"].is_null(), options.skip_ai_data);
        assert_eq!(report["history"].is_null(), options.skip_history);
        if options.skip_previews {
            assert!(report["previews"].is_null());
        }
        let omits = report["overview_omits"].to_string();
        assert_eq!(omits.contains("ai_data"), options.skip_ai_data, "{omits}");
        assert_eq!(
            omits.contains("smart_previews"),
            options.skip_previews,
            "{omits}"
        );
        let notes = report["notes"].to_string();
        assert_eq!(notes.contains("not chosen"), choice != 0, "{notes}");
        // A skipped breakdown is not reported as one that failed.
        if options.skip_ai_data {
            assert!(!notes.contains("AI data could not"), "{notes}");
        }
        let history = report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["finding_id"] == "develop_history");
        if let Some(history) = history {
            assert_eq!(history["purgeable_bytes"].is_null(), options.skip_history);
        }
    }
}
