//! Turns the measurements into findings and writes the result files.
use crate::ai;
use crate::db::{self, Database};
use crate::disk::Disk;
use crate::folders::Breakdown;
use crate::history::{self, History};
use crate::previews;
use crate::remedy::{nothing, remedy, Gravity, Remedy};
use crate::run_dir::{RunDir, FORMAT_VERSION};
use crate::{Error, Mode, Options};
use serde::Serialize;
use std::borrow::Cow;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const TEMPLATE: &str = include_str!("../report/template.html");
const SCRIPT: &str = include_str!("../report/report.js");
const CHARTS: &str = include_str!("../report/vendor/echarts.min.js");

#[derive(Serialize)]
struct Finding {
    finding_id: &'static str,
    kind: &'static str,
    title: &'static str,
    folder_count: u64,
    photo_count: u64,
    bytes: u64,
    purgeable_bytes: Option<u64>,
    confidence: &'static str,
    advice: Cow<'static, str>,
    consequences: &'static str,
    gravity: Gravity,
    actionable: bool,
}

#[derive(Serialize)]
struct Report<'a> {
    format_version: u32,
    generated_at: u64,
    mode: &'static str,
    unstable: bool,
    catalog_path: String,
    catalog_bytes: u64,
    catalog_modified: u64,
    wal_bytes: u64,
    backups_path: String,
    total_bytes: u64,
    notes: Vec<String>,
    /// Groups the overview leaves out, as their breakdown was not chosen.
    overview_omits: Vec<&'static str>,
    findings: Vec<Finding>,
    database: &'a Database,
    ai: Option<&'a Breakdown>,
    ai_kinds: [(&'static str, &'static str); 6],
    previews: Option<&'a Breakdown>,
    preview_kinds: [(&'static str, &'static str); 10],
    history: Option<&'a Breakdown>,
    history_kinds: [(&'static str, &'static str); 3],
    history_develop_known: bool,
    sql: [(&'static str, &'static str); 4],
}

fn finding(
    finding_id: &'static str,
    kind: &'static str,
    title: &'static str,
    bytes: u64,
    remedy: Remedy,
) -> Finding {
    // Sizes are measured, so confidence is high unless there is an estimate to doubt.
    Finding {
        finding_id,
        kind,
        title,
        folder_count: 0,
        photo_count: 0,
        bytes,
        purgeable_bytes: None,
        confidence: "high",
        advice: remedy.steps.into(),
        consequences: remedy.consequences,
        gravity: remedy.gravity,
        actionable: remedy.actionable,
    }
}

const CATALOG_TYPES: [(&str, &str, Remedy); 11] = [
    ("develop_history", "Develop history", remedy(
        "1. In Catalog, click All Photographs. In Grid view, choose Edit > Select All.\n2. Choose Photo > Clear History Steps (Lightroom 16.0 or later).\n3. Choose File > Optimize Catalog.",
        Gravity::Permanent,
        "Clearing cannot be undone: you can no longer step back to the cleared edits. The step kept as last is the newest, which may not be the one you went back to.",
    )),
    ("xmp", "XMP metadata copies", nothing("Nothing to do: a normal cost of each photo.")),
    ("develop_settings", "Develop settings", nothing("Nothing to do: a normal cost of each photo.")),
    ("before_settings", "Before settings", nothing("Nothing to do: no remedy is known.")),
    ("snapshots", "Develop snapshots", remedy(
        "1. Select a photo that has snapshots. No filter for finding them is known.\n2. In Develop, delete the ones you do not use in the Snapshots panel.",
        Gravity::Permanent,
        "A deleted snapshot, and the version of the edit it saved, may not be recoverable.",
    )),
    ("faces", "Face data", nothing("Nothing to do: People view uses it.")),
    ("keywords", "Keywords", remedy(
        "Choose Metadata > Purge Unused Keywords. No photos need selecting.",
        Gravity::Permanent,
        "Removed keywords, with their synonyms and place in the list, have to be entered again.",
    )),
    ("plugin_data", "Plug-in data", remedy(
        "Choose File > Plug-in Manager and remove those you no longer use. No photos need selecting.",
        Gravity::Permanent,
        "What a plug-in recorded about your photos may be lost. It is not known how much space this frees.",
    )),
    ("publish", "Publish services", remedy(
        "In Publish Services, right-click a service you no longer use and delete it. No photos need selecting.",
        Gravity::Permanent,
        "Lightroom may forget what was published through them, and setting one up again may not bring that back.",
    )),
    ("records", "Photo records and other tables", nothing("Nothing to do: needed by the catalog.")),
    ("indexes", "Indexes", nothing("Nothing to do: needed by the catalog.")),
];

fn findings(database: &Database, disk: &Disk) -> Vec<Finding> {
    let mut all = Vec::new();
    let mut accounted = 0;
    for (id, title, remedy) in CATALOG_TYPES {
        let bytes: u64 = database
            .tables
            .iter()
            .filter(|t| t.category == id)
            .map(|t| t.total_bytes as u64)
            .sum();
        accounted += bytes;
        let mut found = finding(id, "catalog", title, bytes, remedy);
        if let (true, Some(history)) = (id == "develop_history", &database.history) {
            estimate_history(history, &mut found);
        }
        all.push(found);
    }

    let page_size = database.page_size as u64;
    let free = database.freelist_count as u64 * page_size;
    let mut free_pages = finding(
        "free_pages",
        "catalog",
        "Free pages",
        free,
        remedy(
            "Choose File > Optimize Catalog.",
            Gravity::None,
            "Nothing is lost. Lightroom is busy while it runs.",
        ),
    );
    free_pages.purgeable_bytes = Some(free);
    all.push(free_pages);
    accounted += free;

    all.push(finding(
        "unclassified",
        "catalog",
        "Unclassified",
        disk.lrcat.saturating_sub(accounted),
        nothing("Nothing to do: database overhead not attributed to any table."),
    ));
    // Pages not yet written to the catalog file are counted in their tables above,
    // so take them off the WAL to keep the total equal to what is on disk.
    let in_wal = (database.page_count as u64 * page_size).saturating_sub(disk.lrcat);
    all.push(finding(
        "wal",
        "wal",
        "Write-ahead log",
        disk.wal.saturating_sub(in_wal),
        remedy(
            "Quit Lightroom normally.",
            Gravity::None,
            "Nothing is lost: pending changes are written into the catalog.",
        ),
    ));
    ai_findings(database.ai.as_ref(), disk.ai_data, &mut all);
    preview_findings(database.previews.as_ref(), disk, &mut all);
    all.push(finding(
        "helper",
        "other",
        "Helper data",
        disk.helper,
        nothing("Nothing to do: managed by Lightroom."),
    ));
    all.push(finding(
        "sync",
        "other",
        "Sync data",
        disk.sync,
        nothing("Nothing to do: managed by Lightroom."),
    ));
    let mut backups = finding(
        "backups",
        "backups",
        "Catalog backups",
        disk.backups,
        remedy(
            "Delete old backups. The estimate keeps the newest one.",
            Gravity::Permanent,
            "You can no longer return to the catalog as it was when a deleted backup was made.",
        ),
    );
    backups.purgeable_bytes = Some(disk.old_backups);
    backups.confidence = "medium";
    all.push(backups);

    all.retain(|f| f.bytes > 0);
    // Most purgeable first, then largest.
    all.sort_by_key(|f| std::cmp::Reverse((f.purgeable_bytes.unwrap_or(0), f.bytes)));
    all
}

/// Adds what Clear History Steps would remove to the history finding. The
/// size purged is for the choice that removes most; the advice gives both.
fn estimate_history(history: &History, found: &mut Finding) {
    let kinds = &history.breakdown.kinds;
    let all: u64 = kinds.iter().map(|k| k.purgeable).sum();
    found.purgeable_bytes = Some(all);
    found.confidence = "medium";
    found.photo_count = kinds.iter().map(|k| k.photos).max().unwrap_or(0);
    found.folder_count = kinds.iter().map(|k| k.folders).max().unwrap_or(0);
    let develop = if history.develop_known {
        format!(
            "Clear Develop History Steps Except Last: about {}.",
            size(kinds[0].purgeable)
        )
    } else {
        "The Develop choice is not estimated: no import or export step could be recognized."
            .to_string()
    };
    let note = if history.develop_known {
        String::new()
    } else {
        format!("\n{develop}")
    };
    let develop = if history.develop_known {
        format!(" {develop}")
    } else {
        String::new()
    };
    found.advice = format!(
        "1. In Catalog, click All Photographs, or pick a folder from the History tab. \
         In Grid view, choose Edit > Select All.\n\
         2. Choose Photo > Clear History Steps (Lightroom 16.0 or later). \
         Clear All History Steps Except Last: about {}.{develop}\n\
         3. Choose File > Optimize Catalog.{note}",
        size(all)
    )
    .into();
}

/// A size as the report page writes it.
fn size(bytes: u64) -> String {
    let mut n = bytes as f64;
    let mut unit = 0;
    let units = ["B", "KB", "MB", "GB", "TB"];
    while n >= 1000.0 && unit < units.len() - 1 {
        n /= 1000.0;
        unit += 1;
    }
    let digits = if unit == 0 || n >= 100.0 { 0 } else { 1 };
    format!("{n:.digits$} {}", units[unit])
}

/// One finding for each kind of AI data, or one for all of it if it could not
/// be broken down. The sizes add up to the folder on disk.
fn ai_findings(ai: Option<&Breakdown>, on_disk: u64, all: &mut Vec<Finding>) {
    let Some(ai) = ai else {
        all.push(finding(
            "ai_data",
            "ai_data",
            "AI data (Denoise, Remove, masks)",
            on_disk,
            remedy(
                "1. In Catalog, click All Photographs. In the Library Filter bar, filter by Develop > Has AI.\n2. Select the photos whose AI edits you do not need.\n3. In Develop, turn off or delete those edits.\n4. Choose Photo > Clear History Steps > Clear All History Steps Except Last.\n5. Choose File > Optimize Catalog.",
                Gravity::Permanent,
                "The deleted edits and earlier history steps are lost. Making an AI edit again takes time and may not give the same result.",
            ),
        ));
        return;
    };
    let mut entries = 0;
    for ((id, title, remedy), kind) in ai::KINDS.into_iter().zip(&ai.kinds) {
        let mut found = finding(id, "ai_data", title, kind.bytes, remedy);
        found.purgeable_bytes = Some(kind.purgeable);
        // Removing the edit itself releases all of its data, not only what
        // history alone still refers to.
        if removable_edit(id) {
            found.purgeable_bytes = Some(kind.bytes);
        }
        found.confidence = "medium";
        found.photo_count = kind.photos;
        found.folder_count = kind.folders;
        entries += kind.bytes;
        all.push(found);
    }
    all.push(finding(
        "ai_overhead",
        "ai_data",
        "AI: Database files and overhead",
        on_disk.saturating_sub(entries),
        nothing("Nothing to do: managed by Lightroom."),
    ));
}

/// Whether the user can remove the edit behind a kind of AI data.
fn removable_edit(id: &str) -> bool {
    matches!(
        id,
        "ai_denoise" | "ai_remove" | "ai_variations" | "ai_masks"
    )
}

/// One finding for each kind of preview data, or one for each folder if they
/// could not be broken down. The sizes add up to the folders on disk.
fn preview_findings(breakdown: Option<&Breakdown>, disk: &Disk, all: &mut Vec<Finding>) {
    let Some(breakdown) = breakdown else {
        all.push(finding(
            "previews",
            "previews",
            "Previews",
            disk.previews,
            remedy(
                discard_full!(),
                Gravity::Minor,
                "Lightroom builds previews again when it needs them, after a wait. Lower quality may look less sharp.",
            ),
        ));
        all.push(finding(
            "smart_previews",
            "smart_previews",
            "Smart previews",
            disk.smart_previews,
            remedy(
                discard_smart!(),
                Gravity::Moderate,
                "You cannot edit those photos while their originals are disconnected. Building smart previews again takes time.",
            ),
        ));
        return;
    };
    for ((id, group, title, remedy), kind) in previews::KINDS.into_iter().zip(&breakdown.kinds) {
        let mut found = finding(id, group, title, kind.bytes, remedy);
        if kind.purgeable > 0 {
            found.purgeable_bytes = Some(kind.purgeable);
            // There is no known way to remove the previews of removed photos.
            found.confidence = if id.ends_with("orphaned") {
                "low"
            } else {
                "medium"
            };
        }
        found.photo_count = kind.photos;
        found.folder_count = kind.folders;
        all.push(found);
    }
}

pub fn write(
    options: &Options,
    catalog: &Path,
    mut database: Database,
    disk: &Disk,
    unstable: bool,
    run_dir: &RunDir,
) -> Result<(), Error> {
    let findings = findings(&database, disk);
    let mut notes = Vec::new();
    if options.mode == Mode::Live {
        notes.push(
            "Live mode reads the catalog file only. Recent imports and edits still in the \
             write-ahead log are not in the table sizes."
                .to_string(),
        );
    }
    if unstable {
        notes.push("The catalog changed during every attempt, so numbers may be wrong. Run again when Lightroom is idle, or use snapshot mode.".into());
    }
    if !database.recognized {
        notes.push("This does not look like a catalog whose layout is known. Table sizes are shown as they are.".into());
    }
    if database.verified == Some(false) {
        notes.push("The integrity check could not run on this catalog.".into());
    }
    if disk.unreadable > 0 {
        notes.push(format!(
            "{} files or folders could not be read, so some sizes are low.",
            disk.unreadable
        ));
    }

    let skipped: Vec<&str> = [
        (options.skip_ai_data, "AI data"),
        (options.skip_previews, "previews"),
        (options.skip_history, "history"),
    ]
    .into_iter()
    .filter_map(|(skip, name)| skip.then_some(name))
    .collect();
    if !skipped.is_empty() {
        notes.push(format!(
            "Breakdowns not chosen for this run: {}. Their tabs are left out, and the purgeable total does not include them. The overview leaves out unchosen AI data and previews; the total on disk still counts them.",
            skipped.join(", ")
        ));
    }
    if database.ai.is_none() && disk.ai_data > 0 && !options.skip_ai_data {
        notes.push("The AI data could not be broken down, so only its total size is shown.".into());
    }
    // An error can name a file, so the reasons are left out of a redacted report.
    if !options.redact {
        notes.append(&mut database.problems);
    }
    if database.previews.is_none()
        && disk.previews + disk.smart_previews > 0
        && !options.skip_previews
    {
        notes.push(
            "The previews could not be broken down, so only their total sizes are shown.".into(),
        );
    }
    if options.redact {
        let history = database.history.as_mut().map(|h| &mut h.breakdown);
        for breakdown in [database.ai.as_mut(), database.previews.as_mut(), history]
            .into_iter()
            .flatten()
        {
            breakdown.redact();
        }
    }

    let path = |p: &Path, stand_in: &str| {
        if options.redact {
            stand_in.to_string()
        } else {
            p.display().to_string()
        }
    };
    let report = Report {
        format_version: FORMAT_VERSION,
        generated_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        mode: match options.mode {
            Mode::Snapshot => "snapshot",
            Mode::Live => "live",
        },
        unstable,
        catalog_path: path(catalog, "(redacted).lrcat"),
        catalog_bytes: disk.lrcat,
        catalog_modified: disk.lrcat_modified,
        wal_bytes: disk.wal,
        backups_path: path(&disk.backups_dir, "(redacted)"),
        total_bytes: findings.iter().map(|f| f.bytes).sum(),
        notes,
        overview_omits: [
            (options.skip_ai_data, &["ai_data"][..]),
            (options.skip_previews, &["previews", "smart_previews"]),
        ]
        .into_iter()
        .filter(|(skip, _)| *skip)
        .flat_map(|(_, kinds)| kinds.iter().copied())
        .collect(),
        findings,
        database: &database,
        ai: database.ai.as_ref(),
        ai_kinds: ai::KINDS.map(|k| (k.0, k.1)),
        previews: database.previews.as_ref(),
        preview_kinds: previews::KINDS.map(|k| (k.0, k.2)),
        history: database.history.as_ref().map(|h| &h.breakdown),
        history_kinds: history::KINDS,
        history_develop_known: database.history.as_ref().is_some_and(|h| h.develop_known),
        sql: [
            ("Sizes", db::SQL_DBSTAT),
            ("Table of each index", db::SQL_TABLES),
            ("Rows", db::SQL_ROWS),
            ("Pages", db::SQL_PRAGMAS),
        ],
    };

    write_findings(&report.findings, &run_dir.file("findings.csv"))?;
    write_tables(&report, &run_dir.file("tables.csv"))?;
    let json = serde_json::to_string(&report)?;
    std::fs::write(run_dir.file("report.json"), &json)?;
    std::fs::write(run_dir.file("report.html"), html(&json))?;
    Ok(())
}

fn csv_writer(path: &Path) -> Result<csv::Writer<std::fs::File>, Error> {
    Ok(csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_path(path)?)
}

fn write_findings(findings: &[Finding], path: &Path) -> Result<(), Error> {
    let mut out = csv_writer(path)?;
    for finding in findings {
        out.serialize(finding)?;
    }
    out.flush()?;
    Ok(())
}

fn write_tables(report: &Report, path: &Path) -> Result<(), Error> {
    let mut out = csv_writer(path)?;
    out.write_record([
        "name",
        "type",
        "table_name",
        "category",
        "rows",
        "pages",
        "total_bytes",
        "payload_bytes",
        "unused_bytes",
        "avg_row_bytes",
        "pct_of_file",
    ])?;
    let file_bytes = (report.database.page_count * report.database.page_size).max(1);
    for t in &report.database.tables {
        let average = t.rows.filter(|&n| n > 0).map(|n| t.total_bytes / n);
        let text = |n: Option<i64>| n.map(|n| n.to_string()).unwrap_or_default();
        out.write_record([
            &t.name,
            &t.kind,
            &t.table_name,
            t.category,
            &text(t.rows),
            &t.pages.to_string(),
            &t.total_bytes.to_string(),
            &t.payload_bytes.to_string(),
            &t.unused_bytes.to_string(),
            &text(average),
            &format!("{:.2}", t.total_bytes as f64 * 100.0 / file_bytes as f64),
        ])?;
    }
    out.flush()?;
    Ok(())
}

/// One self-contained page. `<` is escaped so no data can end the script element.
fn html(json: &str) -> String {
    let data = json.replace('<', "\\u003c");
    // Data goes in last, so nothing in it can be mistaken for a placeholder.
    TEMPLATE
        .replacen("/*CHARTS*/", CHARTS, 1)
        .replacen("/*SCRIPT*/", SCRIPT, 1)
        .replacen("/*DATA*/", &data, 1)
}
