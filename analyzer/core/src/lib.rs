//! Analyzes a Lightroom Classic catalog without ever writing to it.
//! The command line and the output files are described in
//! `context/local/interfaces/plugin-analyzer.md`.
#[macro_use]
mod remedy;
mod ai;
mod db;
mod disk;
mod error;
mod folders;
mod history;
mod previews;
mod report;
mod run_dir;
mod snapshot;

pub use error::Error;
pub use run_dir::FORMAT_VERSION;

use run_dir::RunDir;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Snapshot,
    Live,
}

pub struct Options {
    pub catalog: PathBuf,
    pub out: PathBuf,
    pub mode: Mode,
    pub backups_dir: Option<PathBuf>,
    pub redact: bool,
    pub verify: bool,
    /// Breakdowns that were not asked for. Sizes are measured all the same.
    pub skip_ai_data: bool,
    /// Covers smart previews too.
    pub skip_previews: bool,
    pub skip_history: bool,
}

/// How often a read that overlapped a change is retried.
const ATTEMPTS: u32 = 3;

/// Runs one analysis and writes the run folder. Returns the success code
/// written to `status.txt`: `ok`, `ok_unstable` or `ok_partial`.
pub fn run(options: &Options) -> Result<&'static str, Error> {
    let catalog = std::fs::canonicalize(&options.catalog)
        .map_err(|e| Error::CatalogUnreadable(format!("{}: {e}", options.catalog.display())))?;
    let run_dir = RunDir::create(&options.out, &catalog)?;
    let result = analyze(options, &catalog, &run_dir);
    match &result {
        Ok(code) => run_dir.status(code, "")?,
        // The original error matters more than a failure to record it.
        Err(e) => drop(run_dir.status(e.code(), &e.to_string())),
    }
    result
}

fn analyze(options: &Options, catalog: &Path, run_dir: &RunDir) -> Result<&'static str, Error> {
    run_dir.progress(1, "Checking the catalog")?;
    db::check_header(catalog)?;
    snapshot::remove_leftovers(catalog);

    // Read before the catalog, so an edit made meanwhile cannot leave an entry
    // looking unreferenced.
    let mut data = catalog.as_os_str().to_owned();
    data.push("-data");
    let ai = if options.skip_ai_data {
        None
    } else {
        run_dir.progress(3, "Reading AI data")?;
        ai::read_store(Path::new(&data), run_dir)?
    };
    let previews = if options.skip_previews {
        Ok(None)
    } else {
        match previews::read(catalog, options.mode, run_dir) {
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            // Sizes are still shown, without a breakdown.
            read => read.map_err(|e| e.to_string()),
        }
    };
    let inputs = db::Inputs {
        ai,
        previews,
        history: !options.skip_history,
    };

    let (database, unstable) = match options.mode {
        Mode::Snapshot => {
            run_dir.progress(5, "Copying the catalog")?;
            // The copy is deleted when `copy` goes out of scope, whatever happens.
            let copy = snapshot::Snapshot::take(catalog, run_dir, ATTEMPTS)?;
            (
                db::read_copy(copy.path(), &inputs, options.verify, run_dir)?,
                false,
            )
        }
        Mode::Live => db::read_live(catalog, &inputs, options.verify, run_dir, ATTEMPTS)?,
    };

    run_dir.progress(92, "Measuring folders")?;
    let disk = disk::measure(catalog, options.backups_dir.as_deref(), run_dir)?;

    run_dir.progress(97, "Writing the report")?;
    let status = if unstable {
        "ok_unstable"
    } else if !database.recognized {
        "ok_partial"
    } else {
        "ok"
    };
    report::write(options, catalog, database, &disk, unstable, run_dir)?;
    run_dir.progress(100, "Done")?;
    Ok(status)
}
