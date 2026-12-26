//! The game's four discs, whichever of them are there: the first installs the game and has
//! what every house shares; the second, third and fourth are a house's own, with its movies,
//! music and briefings. Each is a folder of the disc's files: one named to the game, one
//! imported into its own discs folder, or a disc or image the system has mounted.

use crate::archive::u32_at;
use std::path::{Path, PathBuf};

/// How many discs the game came on.
pub const DISCS: usize = 4;
/// What only the disc that installs the game has.
const INSTALL: &str = "INSTALL";
/// The first disc's bag of music, and a house disc's.
pub const SHARED_MUSIC: &str = "INSTALL/DATA/MUSIC/music.bag";
const HOUSE_MUSIC: &str = "MUSIC.BAG";
/// A house disc's archive of movies: its index, and the movies themselves.
const MOVIES_INDEX: &str = "MOVIES0001.RFH";
const MOVIES_DATA: &str = "MOVIES0001.RFD";
/// How long the head of an entry of an archive's index is, before its name: six numbers.
const ENTRY_HEAD: usize = 24;

/// The discs there are: those in the folder named, if any, then those imported into the game's
/// discs folder, then those mounted; each disc once, where it is found first, as the first
/// disc, then the house discs by the order of their folders' names.
pub fn found(named: Option<&Path>) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = named
        .into_iter()
        .map(Path::to_path_buf)
        .chain(crate::platform::discs_folder())
        .flat_map(|folder| discs_in(&folder))
        .chain(
            crate::platform::mounted_volumes()
                .into_iter()
                .filter(|v| is_disc(v)),
        )
        .collect();
    let mut seen = Vec::new();
    all.retain(|disc| {
        let which = identity(disc);
        let new = !seen.contains(&which);
        seen.push(which);
        new
    });
    all.sort_by_key(|disc| !installs(disc));
    all
}

/// A folder that is a disc, or the discs in it, by their names.
pub fn discs_in(folder: &Path) -> Vec<PathBuf> {
    if is_disc(folder) {
        return vec![folder.to_path_buf()];
    }
    let mut discs: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flat_map(|entries| entries.flatten().map(|entry| entry.path()))
        .filter(|path| is_disc(path))
        .collect();
    discs.sort();
    discs
}

/// Whether a folder holds one of the game's discs: the first, or a house's, with its movies.
pub fn is_disc(folder: &Path) -> bool {
    installs(folder) || folder.join(MOVIES_INDEX).is_file()
}

/// What tells one disc from another wherever it is: the first is the one that installs, and
/// each house disc's index of its movies is a size of its own.
fn identity(disc: &Path) -> Option<u64> {
    if installs(disc) {
        return Some(0);
    }
    Some(std::fs::metadata(disc.join(MOVIES_INDEX)).ok()?.len())
}

/// Every bag of music on these discs.
pub fn music_bags(discs: &[PathBuf]) -> Vec<PathBuf> {
    discs
        .iter()
        .flat_map(|disc| [disc.join(SHARED_MUSIC), disc.join(HOUSE_MUSIC)])
        .filter(|bag| bag.is_file())
        .collect()
}

/// Whether a disc is the one the game installs from.
pub fn installs(disc: &Path) -> bool {
    disc.join(INSTALL).is_dir()
}

/// Where FFmpeg finds the movie of this name in a house disc's archive of movies, if one of
/// these discs has it: the archive keeps its movies whole, one after another.
pub fn movie(discs: &[PathBuf], name: &str) -> Option<String> {
    discs.iter().find_map(|disc| {
        let index = std::fs::read(disc.join(MOVIES_INDEX)).ok()?;
        let (offset, size) = find_in_index(&index, name)?;
        let data = disc.join(MOVIES_DATA);
        Some(format!(
            "subfile,,start,{offset},end,{},,:{}",
            offset + size,
            data.display()
        ))
    })
}

/// Where the file of this name lies in an archive, by its index: how far in, and how long.
/// Each entry is six numbers, the first the length of the name that follows them, the fourth
/// the file's size and the sixth where it starts.
fn find_in_index(index: &[u8], name: &str) -> Option<(u64, u64)> {
    let mut at = 0;
    while at + ENTRY_HEAD <= index.len() {
        let field = |n: usize| u32_at(index, at + n * 4);
        let length = field(0)? as usize;
        let named = index.get(at + ENTRY_HEAD..at + ENTRY_HEAD + length)?;
        let end = named.iter().position(|&b| b == 0).unwrap_or(length);
        if named[..end].eq_ignore_ascii_case(name.as_bytes()) {
            return Some((u64::from(field(5)?), u64::from(field(3)?)));
        }
        at += ENTRY_HEAD + length;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_movie_is_found_in_an_archives_index_by_its_name_whatever_its_case() {
        let entry = |name: &str, size: u32, offset: u32| {
            let mut bytes = Vec::new();
            for field in [name.len() as u32 + 1, 0, 0, size, size, offset] {
                bytes.extend(field.to_le_bytes());
            }
            bytes.extend(name.as_bytes());
            bytes.push(0);
            bytes
        };
        let index = [
            entry("A00_F00E.BIK", 100, 0),
            entry("A01_F00E.BIK", 50, 100),
        ]
        .concat();
        assert_eq!(find_in_index(&index, "a01_f00e.bik"), Some((100, 50)));
        assert_eq!(find_in_index(&index, "A00_F00E.BIK"), Some((0, 100)));
        assert_eq!(find_in_index(&index, "A02_F00E.BIK"), None);
        assert_eq!(find_in_index(&index[..30], "A01_F00E.BIK"), None);
    }

    #[test]
    fn a_folder_of_discs_gives_each_once_the_one_that_installs_first() {
        let folder = std::env::temp_dir().join(format!("oe-discs-{}", std::process::id()));
        let make = |name: &str, file: &str, bytes: usize| {
            let disc = folder.join(name);
            std::fs::create_dir_all(disc.join(INSTALL)).unwrap();
            if file != INSTALL {
                std::fs::remove_dir(disc.join(INSTALL)).unwrap();
                std::fs::write(disc.join(file), vec![0; bytes]).unwrap();
            }
            disc
        };
        let ordos = make("4. ORDOS", MOVIES_INDEX, 40);
        let atreides = make("2. ATREIDES", MOVIES_INDEX, 20);
        let first = make("1. INSTALL", INSTALL, 0);
        std::fs::create_dir_all(folder.join("notes")).unwrap();
        assert_eq!(discs_in(&folder), [first.clone(), atreides.clone(), ordos]);
        assert_eq!(
            discs_in(&atreides),
            std::slice::from_ref(&atreides),
            "a disc itself"
        );
        let again = make("copy of 2", MOVIES_INDEX, 20);
        let found = found(Some(&folder));
        assert_eq!(found.first(), Some(&first));
        assert!(
            found.contains(&atreides) && !found.contains(&again),
            "each disc once"
        );
    }

    #[test]
    fn the_discs_there_are_found_and_the_first_is_the_one_that_installs() {
        let discs = found(None);
        for bag in music_bags(&discs) {
            assert!(crate::music::list(&bag).is_some(), "{}", bag.display());
        }
        if let Some(first) = discs.first().filter(|disc| disc.ends_with("EMPEROR1")) {
            assert!(installs(first));
        }
        assert!(discs.iter().filter(|disc| installs(disc)).count() <= 1);
        // The Atreides disc has their first movie, and it plays from inside its archive.
        if discs.iter().any(|disc| disc.ends_with("EMPEROR2")) {
            let found = movie(&discs, "A00_F00E.BIK").expect("on the disc");
            let opened = crate::video::Movie::open(Path::new(&found)).expect("it opens");
            assert!(opened.width > 0 && opened.height > 0);
        }
    }
}
