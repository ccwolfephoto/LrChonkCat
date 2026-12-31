//! Sizes by kind over the folder tree as Lightroom shows it.
use rusqlite::{Connection, OptionalExtension, Statement};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// The totals of one kind of data.
#[derive(Clone, Default, Serialize)]
pub struct Kind {
    pub entries: u64,
    pub bytes: u64,
    pub recoverable: u64,
    pub photos: u64,
    pub folders: u64,
}

#[derive(Serialize)]
pub struct Folder {
    pub name: String,
    /// Index of the parent in the list; `None` for a root folder.
    pub parent: Option<usize>,
    /// Bytes by kind, including subfolders, and of this folder's own photos.
    pub bytes: Vec<u64>,
    pub own: Vec<u64>,
    pub recoverable: u64,
    pub own_recoverable: u64,
    pub photos: u64,
    pub own_photos: u64,
    /// History steps, and the most history of any one photo; 0 elsewhere.
    pub steps: u64,
    pub own_steps: u64,
    pub largest: u64,
    pub own_largest: u64,
}

#[derive(Serialize)]
pub struct Breakdown {
    pub kinds: Vec<Kind>,
    /// Every folder holding any of the data and the folders above it, parents first.
    pub folders: Vec<Folder>,
}

impl Breakdown {
    /// Counts one kind as part of another, which leaves the first empty.
    pub fn merge(&mut self, from: usize, into: usize) {
        let kind = std::mem::take(&mut self.kinds[from]);
        let target = &mut self.kinds[into];
        target.entries += kind.entries;
        target.bytes += kind.bytes;
        target.recoverable += kind.recoverable;
        target.photos = target.photos.max(kind.photos);
        target.folders = target.folders.max(kind.folders);
        for folder in &mut self.folders {
            folder.bytes[into] += std::mem::take(&mut folder.bytes[from]);
            folder.own[into] += std::mem::take(&mut folder.own[from]);
        }
    }

    pub fn redact(&mut self) {
        for (number, folder) in self.folders.iter_mut().enumerate() {
            folder.name = format!("Folder {}", number + 1);
        }
    }
}

/// Adds sizes up into a `Breakdown`.
pub struct Tree<'c> {
    place: Statement<'c>,
    folders: Vec<Folder>,
    found: HashMap<(Option<usize>, String), usize>,
    /// The full path of each root folder, by its place in the list.
    roots: HashMap<usize, String>,
    of_image: HashMap<i64, usize>,
    kinds: Vec<Kind>,
    photos: Vec<HashSet<i64>>,
    used_folders: Vec<HashSet<usize>>,
    /// Photos already counted in their folder.
    counted: HashSet<i64>,
}

impl<'c> Tree<'c> {
    pub fn new(connection: &'c Connection, kinds: usize) -> rusqlite::Result<Self> {
        let place = connection.prepare(
            "SELECT r.id_local, r.name, d.pathFromRoot, r.absolutePath FROM Adobe_images i \
             JOIN AgLibraryFile f ON f.id_local = i.rootFile \
             JOIN AgLibraryFolder d ON d.id_local = f.folder \
             JOIN AgLibraryRootFolder r ON r.id_local = d.rootFolder \
             WHERE i.id_local = ?1",
        )?;
        Ok(Tree {
            place,
            folders: Vec::new(),
            found: HashMap::new(),
            roots: HashMap::new(),
            of_image: HashMap::new(),
            kinds: vec![Kind::default(); kinds],
            photos: vec![HashSet::new(); kinds],
            used_folders: vec![HashSet::new(); kinds],
            counted: HashSet::new(),
        })
    }

    fn child(&mut self, parent: Option<usize>, id: String, name: &str) -> usize {
        let next = self.folders.len();
        let index = *self.found.entry((parent, id)).or_insert(next);
        if index == next {
            self.folders.push(Folder {
                name: name.to_string(),
                parent,
                bytes: vec![0; self.kinds.len()],
                own: vec![0; self.kinds.len()],
                recoverable: 0,
                own_recoverable: 0,
                photos: 0,
                own_photos: 0,
                steps: 0,
                own_steps: 0,
                largest: 0,
                own_largest: 0,
            });
        }
        index
    }

    fn unknown(&mut self) -> usize {
        self.child(None, String::new(), "Unknown folder")
    }

    /// The folder of a photo, or the unknown folder if it has none.
    fn folder_of(&mut self, image: i64) -> rusqlite::Result<usize> {
        if let Some(&folder) = self.of_image.get(&image) {
            return Ok(folder);
        }
        let row = self
            .place
            .query_row([image], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .optional()?;
        let folder = match row {
            Some((root, name, path, full)) => {
                let mut at = self.child(None, root.to_string(), &name);
                self.roots.insert(at, full);
                for part in path.split('/').filter(|p| !p.is_empty()) {
                    at = self.child(Some(at), part.to_string(), part);
                }
                at
            }
            None => self.unknown(),
        };
        self.of_image.insert(image, folder);
        Ok(folder)
    }

    /// Counts one item of a kind. Its size goes to the folder of the first
    /// photo (lowest id) using it, so that shared data counts once.
    pub fn add(
        &mut self,
        kind: usize,
        bytes: u64,
        recoverable: u64,
        images: &[i64],
    ) -> rusqlite::Result<()> {
        let folder = match images.iter().min() {
            Some(&image) => self.folder_of(image)?,
            None => self.unknown(),
        };
        self.kinds[kind].entries += 1;
        self.kinds[kind].bytes += bytes;
        self.kinds[kind].recoverable += recoverable;
        self.folders[folder].own[kind] += bytes;
        self.folders[folder].own_recoverable += recoverable;
        self.used_folders[kind].insert(folder);
        for &image in images {
            self.photos[kind].insert(image);
            let at = self.folder_of(image)?;
            if self.counted.insert(image) {
                self.folders[at].own_photos += 1;
            }
        }
        Ok(())
    }

    /// Counts the history steps of one photo, given as a number and size for
    /// each kind. Everything but the `kept` kind can be recovered.
    pub fn add_history(
        &mut self,
        image: i64,
        parts: &[(u64, u64)],
        kept: usize,
    ) -> rusqlite::Result<()> {
        let folder = self.folder_of(image)?;
        let (mut steps, mut total) = (0, 0);
        for (kind, &(count, bytes)) in parts.iter().enumerate() {
            if count == 0 {
                continue;
            }
            let recoverable = if kind == kept { 0 } else { bytes };
            self.kinds[kind].entries += count;
            self.kinds[kind].bytes += bytes;
            self.kinds[kind].recoverable += recoverable;
            self.photos[kind].insert(image);
            self.used_folders[kind].insert(folder);
            self.folders[folder].own[kind] += bytes;
            self.folders[folder].own_recoverable += recoverable;
            steps += count;
            total += bytes;
        }
        let folder = &mut self.folders[folder];
        folder.own_steps += steps;
        folder.own_largest = folder.own_largest.max(total);
        if self.counted.insert(image) {
            folder.own_photos += 1;
        }
        Ok(())
    }

    /// Counts an item that belongs to no folder, such as a database file.
    pub fn add_elsewhere(&mut self, kind: usize, bytes: u64) {
        self.kinds[kind].entries += 1;
        self.kinds[kind].bytes += bytes;
    }

    pub fn finish(mut self) -> Breakdown {
        // Root folders can share a name, or differ only in case; show their paths instead.
        let mut names: HashMap<String, u32> = HashMap::new();
        for &root in self.roots.keys() {
            let name = self.folders[root].name.to_lowercase();
            *names.entry(name).or_default() += 1;
        }
        for (&root, path) in &self.roots {
            if names[&self.folders[root].name.to_lowercase()] > 1 {
                self.folders[root].name = path.trim_end_matches('/').to_string();
            }
        }
        for (kind, total) in self.kinds.iter_mut().enumerate() {
            total.photos = self.photos[kind].len() as u64;
            total.folders = self.used_folders[kind].len() as u64;
        }
        // Children come after their parents, so going backwards adds each one once.
        for index in (0..self.folders.len()).rev() {
            let (above, rest) = self.folders.split_at_mut(index);
            let folder = &mut rest[0];
            for (sum, own) in folder.bytes.iter_mut().zip(&folder.own) {
                *sum += own;
            }
            folder.recoverable += folder.own_recoverable;
            folder.photos += folder.own_photos;
            folder.steps += folder.own_steps;
            folder.largest = folder.largest.max(folder.own_largest);
            if let Some(parent) = folder.parent {
                let parent = &mut above[parent];
                for (sum, add) in parent.bytes.iter_mut().zip(&folder.bytes) {
                    *sum += add;
                }
                parent.recoverable += folder.recoverable;
                parent.photos += folder.photos;
                parent.steps += folder.steps;
                parent.largest = parent.largest.max(folder.largest);
            }
        }
        Breakdown {
            kinds: self.kinds,
            folders: self.folders,
        }
    }
}
