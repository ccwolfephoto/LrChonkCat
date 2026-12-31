use std::fmt;

/// Each variant has a code for `status.txt` and an exit code.
#[derive(Debug)]
pub enum Error {
    Usage(String),
    CatalogUnreadable(String),
    NoSpace(String),
    SnapshotUnstable,
    ReadInconsistent(String),
    Cancelled,
    Internal(String),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::Usage(_) => "usage",
            Error::CatalogUnreadable(_) => "catalog_unreadable",
            Error::NoSpace(_) => "no_space",
            Error::SnapshotUnstable => "snapshot_unstable",
            Error::ReadInconsistent(_) => "read_inconsistent",
            Error::Cancelled => "cancelled",
            Error::Internal(_) => "internal",
        }
    }

    pub fn exit_code(&self) -> u8 {
        match self {
            Error::Internal(_) => 1,
            Error::Usage(_) => 2,
            Error::CatalogUnreadable(_) => 3,
            Error::NoSpace(_) => 4,
            Error::SnapshotUnstable => 5,
            Error::ReadInconsistent(_) => 6,
            Error::Cancelled => 7,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Usage(m) | Error::Internal(m) => f.write_str(m),
            Error::CatalogUnreadable(m) => write!(f, "The catalog could not be read. {m}"),
            Error::NoSpace(m) => write!(f, "Not enough free space for a temporary copy. {m}"),
            Error::SnapshotUnstable => f.write_str(
                "The catalog kept changing while it was copied. Try again when Lightroom is idle.",
            ),
            Error::ReadInconsistent(m) => write!(
                f,
                "The data read was inconsistent. This is about this read, and does not show that \
                 your catalog is damaged. Try again, or use snapshot mode. ({m})"
            ),
            Error::Cancelled => f.write_str("Cancelled."),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Internal(e.to_string())
    }
}

impl From<csv::Error> for Error {
    fn from(e: csv::Error) -> Self {
        Error::Internal(e.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Internal(e.to_string())
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode::*;
        match e.sqlite_error_code() {
            Some(OperationInterrupted) => Error::Cancelled,
            Some(DatabaseCorrupt) => Error::ReadInconsistent(e.to_string()),
            Some(NotADatabase | CannotOpen | DatabaseBusy | PermissionDenied) => {
                Error::CatalogUnreadable(e.to_string())
            }
            _ => Error::Internal(e.to_string()),
        }
    }
}
