//! What the user can do about a finding, and what doing it costs them.
use serde::Serialize;

/// Steps to discard the smart previews of originals that are online.
macro_rules! discard_smart {
    () => {
        "1. Connect the drives that hold your originals.\n2. Choose Library > Find All Missing Photos. If any are listed, choose Edit > Select All and give them the keyword \"missing original\".\n3. Make a smart collection with Has Smart Preview set to true, and Keywords not containing \"missing original\".\n4. Open it and, in Grid view, choose Edit > Select All.\n5. Choose Library > Previews > Discard Smart Previews."
    };
}

/// Steps to discard 1:1 previews.
macro_rules! discard_full {
    () => {
        "1. In Catalog, click All Photographs. In Grid view, choose Edit > Select All.\n2. Choose Library > Previews > Discard 1:1 Previews."
    };
}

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
