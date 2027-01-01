//! Command-line wrapper around the analyzer library.
use chonkcat_core::{run, Mode, Options};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "chonkcat", about = "Where Lightroom Classic's disk space goes")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Analyze a catalog and write a report
    Analyze {
        /// The .lrcat file
        #[arg(long)]
        catalog: PathBuf,
        /// A new or empty folder for the results, outside the catalog folder
        #[arg(long)]
        out: PathBuf,
        /// snapshot reads a temporary copy; live reads the catalog file itself
        #[arg(long, value_enum, default_value = "snapshot")]
        mode: ModeArg,
        /// Backups folder [default: "Backups" beside the catalog]
        #[arg(long)]
        backups_dir: Option<PathBuf>,
        /// Replace paths and names in the report files
        #[arg(long)]
        redact: bool,
        /// Run SQLite's quick_check (slow)
        #[arg(long)]
        verify: bool,
        /// Do not break AI data down by kind and folder
        #[arg(long)]
        skip_ai_data: bool,
        /// Do not break previews and smart previews down
        #[arg(long)]
        skip_previews: bool,
        /// Do not estimate purgeable develop history by folder
        #[arg(long)]
        skip_history: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Snapshot,
    Live,
}

fn main() -> ExitCode {
    // clap exits with code 2 on bad arguments, which matches the interface's "usage".
    let Command::Analyze {
        catalog,
        out,
        mode,
        backups_dir,
        redact,
        verify,
        skip_ai_data,
        skip_previews,
        skip_history,
    } = Cli::parse().command;
    let mode = match mode {
        ModeArg::Snapshot => Mode::Snapshot,
        ModeArg::Live => Mode::Live,
    };
    let options = Options {
        catalog,
        out,
        mode,
        backups_dir,
        redact,
        verify,
        skip_ai_data,
        skip_previews,
        skip_history,
    };
    match run(&options) {
        Ok(status) => {
            println!("{}", options.out.join("report.html").display());
            if status != "ok" {
                eprintln!("chonkcat: {status}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("chonkcat: {error}");
            ExitCode::from(error.exit_code())
        }
    }
}
