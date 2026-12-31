//! The folder a run writes into: status, progress, cancel and results.
use crate::Error;
use std::fs;
use std::path::{Path, PathBuf};

/// Covers every file in the run folder; the plugin refuses a version it does not know.
pub const FORMAT_VERSION: u32 = 1;

pub struct RunDir(PathBuf);

impl RunDir {
    /// Accepts a new folder, or an empty one apart from `cancel`, outside the catalog folder.
    pub fn create(out: &Path, catalog: &Path) -> Result<Self, Error> {
        let catalog_dir = catalog.parent().unwrap_or(catalog);
        // Check before creating anything: nothing may appear beside the catalog.
        let mut existing = std::path::absolute(out)?;
        let mut missing = Vec::new();
        while !existing.exists() {
            match (existing.file_name(), existing.parent()) {
                (Some(name), Some(parent)) => {
                    missing.push(name.to_owned());
                    existing = parent.to_path_buf();
                }
                _ => break,
            }
        }
        let mut resolved = fs::canonicalize(&existing)?;
        resolved.extend(missing.iter().rev());
        if resolved.starts_with(catalog_dir) {
            return Err(Error::Usage(
                "--out must be outside the catalog folder".into(),
            ));
        }
        fs::create_dir_all(&resolved)?;
        for entry in fs::read_dir(&resolved)? {
            if entry?.file_name() != "cancel" {
                return Err(Error::Usage("--out must be a new or empty folder".into()));
            }
        }
        Ok(RunDir(resolved))
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn cancel_file(&self) -> PathBuf {
        self.file("cancel")
    }

    pub fn check_cancelled(&self) -> Result<(), Error> {
        if self.cancel_file().exists() {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }

    /// Replaces `progress.txt` atomically, and stops the run if cancel was requested.
    pub fn progress(&self, percent: u32, phase: &str) -> Result<(), Error> {
        self.check_cancelled()?;
        self.replace("progress.txt", &format!("{percent} {phase}\n"))
    }

    pub fn status(&self, code: &str, message: &str) -> Result<(), Error> {
        let message = message.replace(['\r', '\n'], " ");
        self.replace(
            "status.txt",
            &format!("{FORMAT_VERSION}\n{code}\n{message}\n"),
        )
    }

    fn replace(&self, name: &str, content: &str) -> Result<(), Error> {
        let temporary = self.file(&format!("{name}.tmp"));
        fs::write(&temporary, content)?;
        fs::rename(temporary, self.file(name))?;
        Ok(())
    }
}
