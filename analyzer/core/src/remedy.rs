//! What the user can do about a finding, and what doing it costs them.
use serde::Serialize;

/// How serious the consequences are, by their worst outcome.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Gravity {
    /// Nothing to do, or nothing changes.
    None,
    /// Lightroom rebuilds it by itself, with at most a short wait.
    Minor,
    /// Can be rebuilt, but takes real time, effort or connected drives.
    Moderate,
    /// Something is lost for good.
    Permanent,
}

#[derive(Clone, Copy)]
pub struct Remedy {
    pub steps: &'static str,
    pub gravity: Gravity,
    pub consequences: &'static str,
    /// Whether there is anything for the user to do.
    pub actionable: bool,
}

pub const fn remedy(steps: &'static str, gravity: Gravity, consequences: &'static str) -> Remedy {
    Remedy {
        steps,
        gravity,
        consequences,
        actionable: true,
    }
}

/// For data there is no reason, or no way, to remove.
pub const fn nothing(steps: &'static str) -> Remedy {
    Remedy {
        actionable: false,
        ..remedy(steps, Gravity::None, "Nothing changes.")
    }
}
