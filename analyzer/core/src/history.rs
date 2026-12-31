//! What each Clear History Steps choice would remove, by folder.
//!
//! Every step "Clear Develop History Steps Except Last" removes is also removed
//! by "Clear All History Steps Except Last", so the steps fall into three parts.
use crate::folders::{Breakdown, Tree};
use crate::run_dir::RunDir;
use crate::Error;
use rusqlite::Connection;

/// The parts of the history: identifier and title.
pub const KINDS: [(&str, &str); 3] = [
    ("history_both", "Removed by either choice"),
    ("history_all", "Removed only by Clear All"),
    ("history_kept", "Kept by both"),
];
const BOTH: usize = 0;
const ALL_ONLY: usize = 1;
const KEPT: usize = 2;

pub struct History {
    pub breakdown: Breakdown,
    /// Whether the steps the Develop choice keeps could be told apart.
    pub develop_known: bool,
}

/// Steps and bytes of one photo, for each part.
type Parts = [(u64, u64); 3];

/// Whether a step records something done with the photo, such as an import,
/// export, virtual copy or external edit, rather than a develop change. The
/// Develop choice keeps these. Their names end with a date and time in
/// parentheses, whatever the language.
fn is_event(name: &str) -> bool {
    let Some(stamp) = name
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once('('))
        .map(|(_, stamp)| stamp.as_bytes())
    else {
        return false;
    };
    // Minutes and seconds: ":mm:ss".
    stamp.windows(6).any(|w| {
        matches!(w, [b':', a, b, b':', c, d] if [a, b, c, d].iter().all(|x| x.is_ascii_digit()))
    })
}

pub fn breakdown(connection: &Connection, run_dir: &RunDir) -> Result<History, Error> {
    run_dir.progress(89, "Measuring history")?;
    // Newest step of each photo first, in the order of the index.
    let mut statement = connection.prepare(
        "SELECT image, name, length(text) FROM Adobe_libraryImageDevelopHistoryStep \
         ORDER BY image DESC, dateCreated DESC, id_local DESC",
    )?;
    let mut rows = statement.query([])?;

    let mut tree = Tree::new(connection, KINDS.len())?;
    let mut photo: Option<i64> = None;
    let mut parts = Parts::default();
    let mut kept_develop_step = false;
    let mut recognized = false;
    let mut steps = 0u64;
    while let Some(row) = rows.next()? {
        let image: i64 = row.get::<_, Option<i64>>(0)?.unwrap_or(0);
        let name = row.get::<_, Option<String>>(1)?.unwrap_or_default();
        let bytes = row.get::<_, Option<i64>>(2)?.unwrap_or(0) as u64;
        let newest = photo != Some(image);
        if newest {
            if let Some(done) = photo.replace(image) {
                tree.add_history(done, &parts, KEPT)?;
            }
            parts = Parts::default();
            kept_develop_step = false;
        }
        let event = is_event(&name);
        recognized |= event;
        let kept_by_develop = event || !std::mem::replace(&mut kept_develop_step, true);
        let part = match (newest, kept_by_develop) {
            (true, _) => KEPT,
            (false, true) => ALL_ONLY,
            (false, false) => BOTH,
        };
        parts[part].0 += 1;
        parts[part].1 += bytes;
        steps += 1;
    }
    if let Some(done) = photo {
        tree.add_history(done, &parts, KEPT)?;
    }

    let mut breakdown = tree.finish();
    // Without a single dated name, the dates are probably written in a way not
    // known here, and imports would be counted as develop steps.
    let develop_known = recognized || steps == 0;
    if !develop_known {
        breakdown.merge(BOTH, ALL_ONLY);
    }
    Ok(History {
        breakdown,
        develop_known,
    })
}

#[cfg(test)]
mod tests {
    use super::is_event;

    #[test]
    fn dated_steps_are_told_from_develop_steps() {
        for name in [
            "Import (1/22/2008 12:04:27 AM)",
            "Importation (22/01/2008 00:04:27)",
            "Export - Hard Drive (9/2/2010 12:47:40 AM)",
            "Create Virtual Copy (12/31/26 3:38:49 PM)",
            "Edited in Adobe Photoshop (12/31/26 3:40:01 PM)",
            "Tethered Capture (10/18/26 2:02:31 PM)",
        ] {
            assert!(is_event(name), "{name}");
        }
        for name in ["Exposure", "Crop (16:9)", "Preset: Dusk (version 2)", ""] {
            assert!(!is_event(name), "{name}");
        }
    }
}
