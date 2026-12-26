//! Bringing the game's discs into its own discs folder, so it needs none of them mounted: from
//! a folder of a disc's files, or a disc's image, only what the game reads: the first disc's
//! cabinet and data, each house disc's archives and bags. Its installers, DirectX, autorun and
//! copy protection stay behind.

use crate::iso::Image;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

/// What the first disc has that the game reads: its cabinet, and its folder of data.
const CABINET: &str = "INSTALL/Game1.cab";
const DATA: &str = "INSTALL/DATA/";
/// What of a house disc's own files the game reads, by how their names end: its archives of
/// movies and the bags of its music and speech.
const HOUSE_FILES: [&str; 3] = [".RFD", ".RFH", ".BAG"];
/// What a disc's file is written as until all of it is, so that one cut off is never taken
/// for whole.
const PART: &str = "part";

/// Where a disc's files are read from.
pub enum Source {
    /// A folder of them, as a mounted disc is.
    Folder(PathBuf),
    /// A disc's image, and where it is.
    Image(Image, PathBuf),
}

/// How far an import has got: the bytes copied of all it copies, and the file it is on.
pub struct Progress<'a> {
    pub done: u64,
    pub total: u64,
    pub file: &'a str,
}

impl Source {
    /// What it is called, for the folder its files go into: a disc's volume name, as
    /// `EMPEROR1`, or else its folder's or image's.
    pub fn name(&self) -> String {
        let path = match self {
            Source::Image(image, _) if !image.volume.is_empty() => return image.volume.clone(),
            Source::Image(_, path) | Source::Folder(path) => path,
        };
        let stem = path.file_stem().unwrap_or(path.as_os_str());
        stem.to_string_lossy().into_owned()
    }

    /// Whether it is one of the game's discs, and whether the first, which installs it.
    pub fn is_the_games(&self) -> bool {
        is_the_games(&self.files())
    }

    pub fn installs(&self) -> bool {
        self.files()
            .iter()
            .any(|(path, _)| path.eq_ignore_ascii_case(CABINET))
    }

    /// Whether it is an image, not a folder.
    pub fn is_image(&self) -> bool {
        matches!(self, Source::Image(..))
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        match self {
            Source::Folder(path) | Source::Image(_, path) => path,
        }
    }

    /// Its files by their paths, `/` between folders, and their sizes.
    fn files(&self) -> Vec<(String, u64)> {
        match self {
            Source::Folder(folder) => {
                let mut found = Vec::new();
                walk(folder, "", &mut found);
                found
            }
            Source::Image(image, _) => image
                .files()
                .into_iter()
                .map(|entry| (entry.path, entry.size))
                .collect(),
        }
    }

    /// Writes one of its files out.
    fn copy(&self, path: &str, to: &mut impl Write) -> io::Result<()> {
        match self {
            Source::Folder(folder) => {
                io::copy(&mut File::open(folder.join(path))?, to)?;
                Ok(())
            }
            Source::Image(image, _) => {
                let entry = image
                    .files()
                    .into_iter()
                    .find(|entry| entry.path == path)
                    .ok_or(io::ErrorKind::NotFound)?;
                image.copy(&entry, to)
            }
        }
    }
}

/// Adds a folder's files to `found`, those in the folders in it too.
fn walk(folder: &Path, within: &str, found: &mut Vec<(String, u64)>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if within.is_empty() {
            name
        } else {
            format!("{within}/{name}")
        };
        match entry.metadata() {
            Ok(meta) if meta.is_dir() => walk(&entry.path(), &path, found),
            Ok(meta) => found.push((path, meta.len())),
            Err(_) => {}
        }
    }
}

/// The discs at a path: a folder that is a disc, a disc's image, or a folder of those.
pub fn sources_in(path: &Path) -> Vec<Source> {
    let one = |path: &Path| -> Option<Source> {
        if path.is_dir() {
            crate::discs::is_disc(path).then(|| Source::Folder(path.to_path_buf()))
        } else {
            Image::open(path).map(|image| Source::Image(image, path.to_path_buf()))
        }
    };
    if let Some(source) = one(path) {
        return vec![source];
    }
    let mut inside: Vec<PathBuf> = fs::read_dir(path)
        .into_iter()
        .flat_map(|entries| entries.flatten().map(|entry| entry.path()))
        .collect();
    inside.sort();
    inside.iter().filter_map(|path| one(path)).collect()
}

/// Whether the game reads a file of a disc: of the first, its cabinet and data; of a house
/// disc, its own archives and bags, which lie at its top.
fn wanted(path: &str) -> bool {
    let upper = path.to_ascii_uppercase();
    upper == CABINET.to_ascii_uppercase()
        || upper.starts_with(&DATA.to_ascii_uppercase())
        || !upper.contains('/') && HOUSE_FILES.iter().any(|end| upper.ends_with(end))
}

/// Whether a disc's files are those of one of the game's: the first's cabinet, or a house's
/// archive of movies.
fn is_the_games(files: &[(String, u64)]) -> bool {
    files.iter().any(|(path, _)| {
        path.eq_ignore_ascii_case(CABINET) || path.eq_ignore_ascii_case("MOVIES0001.RFH")
    })
}

/// Copies what the game reads of each of these discs into a folder of its own in `into`,
/// telling how far it has got as it goes; a file already there whole is kept. Returns the
/// folders the discs went into.
pub fn import(
    sources: &[Source],
    into: &Path,
    mut told: impl FnMut(Progress),
) -> io::Result<Vec<PathBuf>> {
    let plans: Vec<(&Source, Vec<(String, u64)>)> = sources
        .iter()
        .map(|source| (source, source.files()))
        .filter(|(_, files)| is_the_games(files))
        .map(|(source, files)| {
            (
                source,
                files.into_iter().filter(|(p, _)| wanted(p)).collect(),
            )
        })
        .collect();
    let total = plans
        .iter()
        .flat_map(|(_, files)| files.iter().map(|(_, size)| size))
        .sum();
    let mut done = 0;
    let mut folders = Vec::new();
    for (source, files) in plans {
        let disc = into.join(source.name());
        for (path, size) in files {
            told(Progress {
                done,
                total,
                file: &path,
            });
            let to = disc.join(&path);
            let whole = fs::metadata(&to).is_ok_and(|meta| meta.len() == size);
            if !whole {
                fs::create_dir_all(to.parent().unwrap_or(&disc))?;
                let part = to.with_extension(PART);
                let mut out = BufWriter::new(File::create(&part)?);
                source.copy(&path, &mut out)?;
                out.flush()?;
                drop(out);
                fs::rename(&part, &to)?;
            }
            done += size;
        }
        folders.push(disc);
    }
    told(Progress {
        done,
        total,
        file: "",
    });
    Ok(folders)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iso;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("oe-import-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn only_what_the_game_reads_of_a_disc_is_wanted() {
        for path in [
            "INSTALL/Game1.cab",
            "INSTALL/DATA/MAPS0001.RFD",
            "INSTALL/DATA/MUSIC/music.bag",
            "MOVIES0001.RFD",
            "DIALOG.BAG",
        ] {
            assert!(wanted(path), "{path}");
        }
        for path in [
            "AUTORUN.EXE",
            "INSTALL/EMPEROR.EXE",
            "SETUP/SETUP.MIX",
            "DXSETUP/DIRECTX.CAB",
            "Crack/EMPEROR.EXE",
            "secdrv.sys",
            "WOLAPI/x.RFD",
        ] {
            assert!(!wanted(path), "{path}");
        }
    }

    #[test]
    fn a_disc_folder_and_an_image_are_imported_each_into_a_folder_of_its_own() {
        let from = folder("from");
        let first = from.join("first");
        fs::create_dir_all(first.join("INSTALL/DATA")).unwrap();
        fs::write(first.join("INSTALL/Game1.cab"), b"cabinet").unwrap();
        fs::write(first.join("INSTALL/DATA/MAPS0001.RFD"), b"maps").unwrap();
        fs::write(first.join("INSTALL/EMPEROR.EXE"), b"exe").unwrap();
        fs::write(first.join("AUTORUN.EXE"), b"exe").unwrap();
        let image = from.join("2. ATREIDES DISK.iso");
        fs::write(&image, iso::tests::image_sectors()).unwrap();
        fs::write(from.join("readme.txt"), b"notes").unwrap();
        let sources = sources_in(&from);
        let names: Vec<String> = sources.iter().map(Source::name).collect();
        assert_eq!(
            names,
            ["EMPEROR2", "first"],
            "by their volumes' names, else their own"
        );
        let into = folder("into");
        let mut last = 0;
        let folders = import(&sources, &into, |progress| {
            assert!(progress.done >= last && progress.done <= progress.total);
            last = progress.done;
        })
        .unwrap();
        assert_eq!(folders, [into.join("EMPEROR2"), into.join("first")]);
        assert_eq!(
            fs::read(into.join("EMPEROR2/MOVIES0001.RFH")).unwrap(),
            b"music"
        );
        let disc = into.join("first");
        assert_eq!(
            fs::read(disc.join("INSTALL/Game1.cab")).unwrap(),
            b"cabinet"
        );
        assert_eq!(
            fs::read(disc.join("INSTALL/DATA/MAPS0001.RFD")).unwrap(),
            b"maps"
        );
        assert!(!disc.join("INSTALL/EMPEROR.EXE").exists());
        assert!(!disc.join("AUTORUN.EXE").exists());
        assert!(crate::discs::installs(&disc));
        // Again, all of it is there already and nothing is copied over it.
        fs::write(disc.join("INSTALL/DATA/MAPS0001.RFD"), b"MAPS").unwrap();
        import(&sources, &into, |_| {}).unwrap();
        assert_eq!(
            fs::read(disc.join("INSTALL/DATA/MAPS0001.RFD")).unwrap(),
            b"MAPS"
        );
    }
}
