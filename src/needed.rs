//! What the game cannot go on without of the original's data: each file by its name and where
//! it is kept, all looked for before the first screen opens.

use crate::archive::{self, Archive};
use std::collections::HashMap;
use std::path::Path;

/// The cabinet on the disc that installs the game, with the indexes of its data files and the
/// smaller ones whole.
pub const CABINET: &str = "INSTALL/Game1.cab";

/// Where a file the game needs is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// On the disc itself.
    Disc,
    /// Whole in the cabinet.
    Cabinet,
    /// In a data file in the cabinet, its index there too.
    InCabinet {
        index: &'static str,
        data: &'static str,
    },
    /// In a data file on the disc, its index in the cabinet.
    OnDisc {
        index: &'static str,
        data: &'static str,
    },
}

/// A file the game needs, by its name where it is kept.
pub type Needed = (Source, String);

/// A data file opened to look for what it holds.
enum Opened {
    InCabinet {
        index: Vec<u8>,
        data: Vec<u8>,
    },
    OnDisc(Archive),
    /// Not there, or no data file: named instead of all that is looked for in it.
    Missing(&'static str),
}

impl Opened {
    fn new(source: Source, disc: &Path, cabinet: &[u8]) -> Option<Self> {
        match source {
            Source::Disc | Source::Cabinet => None,
            Source::InCabinet { index, data } => Some(
                match (
                    archive::in_cabinet(cabinet, index),
                    archive::in_cabinet(cabinet, data),
                ) {
                    (Some(index), Some(data)) => Opened::InCabinet { index, data },
                    (None, _) => Opened::Missing(index),
                    (_, None) => Opened::Missing(data),
                },
            ),
            Source::OnDisc { index, data } => Some(match archive::in_cabinet(cabinet, index) {
                None => Opened::Missing(index),
                Some(index) => Archive::open(&index, &disc.join(data))
                    .map_or(Opened::Missing(data), Opened::OnDisc),
            }),
        }
    }
}

/// Which of these files the disc at `disc` lacks, each once. Where a data file is missing it
/// is named alone, and not what would be in it.
pub fn missing(disc: &Path, needed: &[Needed]) -> Vec<String> {
    let Ok(cabinet) = std::fs::read(disc.join(CABINET)) else {
        return vec![CABINET.to_string()];
    };
    let mut opened = HashMap::new();
    let mut missing: Vec<String> = Vec::new();
    for (source, name) in needed {
        let file = opened
            .entry(*source)
            .or_insert_with(|| Opened::new(*source, disc, &cabinet));
        let lacks = match file {
            None if *source == Source::Disc => {
                (!disc.join(name).is_file()).then_some(name.as_str())
            }
            None => archive::in_cabinet(&cabinet, name)
                .is_none()
                .then_some(name.as_str()),
            Some(Opened::Missing(whole)) => Some(*whole),
            Some(Opened::InCabinet { index, data }) => archive::read_in(index, data, name)
                .is_none()
                .then_some(name.as_str()),
            Some(Opened::OnDisc(archive)) => (!archive.holds(name)).then_some(name.as_str()),
        };
        if let Some(lacks) = lacks
            && !missing.iter().any(|known| known == lacks)
        {
            missing.push(lacks.to_string());
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::tests::cabinet;
    use std::path::PathBuf;

    const PACKED: Source = Source::InCabinet {
        index: "\\data\\ui.rfh",
        data: "\\data\\ui.rfd",
    };
    const BESIDE: Source = Source::OnDisc {
        index: "\\data\\models.rfh",
        data: "models.rfd",
    };

    /// An index of files lying one after another in their data, by their names and sizes.
    fn index(files: &[(&str, u32)]) -> Vec<u8> {
        let mut offset = 0;
        let mut bytes = Vec::new();
        for &(name, size) in files {
            for field in [name.len() as u32 + 1, 0, 0, size, size, offset] {
                bytes.extend(field.to_le_bytes());
            }
            bytes.extend(name.as_bytes());
            bytes.push(0);
            offset += size;
        }
        bytes
    }

    /// An empty folder of this test's own to stand for a disc.
    fn folder(name: &str) -> PathBuf {
        let disc = std::env::temp_dir().join(format!("oe-{}-{name}", std::process::id()));
        std::fs::create_dir_all(disc.join("INSTALL")).unwrap();
        disc
    }

    fn look(disc: &Path, needed: &[(Source, &str)]) -> Vec<String> {
        let needed: Vec<Needed> = needed
            .iter()
            .map(|&(source, name)| (source, name.to_string()))
            .collect();
        missing(disc, &needed)
    }

    #[test]
    fn a_disc_without_its_cabinet_is_said_to_lack_that_alone() {
        let disc = folder("bare");
        let lacks = look(&disc, &[(Source::Cabinet, "a.txt"), (PACKED, "b.xbf")]);
        assert_eq!(lacks, [CABINET]);
        std::fs::remove_dir_all(disc).unwrap();
    }

    #[test]
    fn what_is_there_passes_and_each_thing_that_is_not_is_named_once() {
        let disc = folder("holed");
        let files: [(&str, &[u8]); 4] = [
            ("\\data\\ui.rfh", &index(&[("menu.xbf", 4)])),
            ("\\data\\ui.rfd", b"menu"),
            (
                "\\data\\models.rfh",
                &index(&[("tank.xbf", 4), ("cut.xbf", 400)]),
            ),
            ("\\data\\sfx.txt", b"sounds"),
        ];
        std::fs::write(disc.join(CABINET), cabinet(&files)).unwrap();
        std::fs::write(disc.join("models.rfd"), b"tank, and little of the next").unwrap();
        std::fs::write(disc.join("intro.bik"), b"movie").unwrap();
        let there = [
            (Source::Disc, "intro.bik"),
            (Source::Cabinet, "\\DATA\\SFX.TXT"),
            (PACKED, "Menu.xbf"),
            (BESIDE, "TANK.XBF"),
        ];
        assert_eq!(look(&disc, &there), [""; 0]);
        let absent = [
            (Source::Disc, "end.bik"),
            (Source::Cabinet, "\\data\\speech.txt"),
            (PACKED, "options.xbf"),
            (PACKED, "options.xbf"),
            (BESIDE, "plane.xbf"),
            // Listed, but its data stops before its end.
            (BESIDE, "cut.xbf"),
        ];
        let named = [
            "end.bik",
            "\\data\\speech.txt",
            "options.xbf",
            "plane.xbf",
            "cut.xbf",
        ];
        assert_eq!(look(&disc, &absent), named);

        // Without the data file itself, that is all there is to say of what it would hold.
        std::fs::remove_file(disc.join("models.rfd")).unwrap();
        let lacks = look(&disc, &[(BESIDE, "tank.xbf"), (BESIDE, "plane.xbf")]);
        assert_eq!(lacks, ["models.rfd"]);
        std::fs::remove_dir_all(disc).unwrap();
    }
}
