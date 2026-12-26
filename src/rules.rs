//! The original's own tables of what everything is: `Rules.txt`, with the figures of every
//! unit, building, weapon and warhead, and `ArtIni.txt`, with the models and pictures each is
//! drawn with. Both are read off the disc as GAME.EXE reads them, and nothing in them is
//! written down again here: what asks for a figure asks the file.
//!
//! Each is lines of `Key = value` under `[Section]` headers, any case, `//` starting a remark.
//! Of a key given twice the last is what counts, except for those that are rows of something.
//! What follows a section's `VeterancyLevel` is that level's and no longer the kind's own.
//! Lists of kinds, such as `[UnitTypes]`, are names on lines of their own, and come in several
//! parts through the file. The art's first lines, the sides' colours, are under no header.

use crate::archive;
use crate::needed::{CABINET, Needed, Source};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// Where in the disc's cabinet both are.
const FILES: Source = Source::InCabinet {
    index: INDEX,
    data: DATA,
};
const INDEX: &str = "\\data\\MODEL0001.RFH";
const DATA: &str = "\\data\\MODEL0001.RFD";
const RULES: &str = "Rules.txt";
const ART: &str = "ArtIni.txt";
/// The key that starts a level of veterancy, with the score that reaches it.
const LEVEL: &str = "VeterancyLevel";

static READ: OnceLock<Files> = OnceLock::new();

struct Files {
    rules: Tables,
    art: Tables,
}

/// What the game needs of these off the disc.
pub fn needed() -> [Needed; 2] {
    [RULES, ART].map(|name| (FILES, name.to_string()))
}

/// Reads both off the disc mounted at `disc`, unless they are read already. Whether they are.
pub fn load(disc: &Path) -> bool {
    if let Some(files) = READ.get().is_none().then(|| read(disc)).flatten() {
        let _ = READ.set(files);
    }
    is_read()
}

/// Whether they have been read.
pub fn is_read() -> bool {
    READ.get().is_some()
}

fn read(disc: &Path) -> Option<Files> {
    let cabinet = std::fs::read(disc.join(CABINET)).ok()?;
    let index = archive::in_cabinet(&cabinet, INDEX)?;
    let data = archive::in_cabinet(&cabinet, DATA)?;
    let tables = |name: &str| {
        let bytes = archive::read_in(&index, &data, name)?;
        Some(Tables::parse(&String::from_utf8_lossy(&bytes)))
    };
    Some(Files {
        rules: tables(RULES)?,
        art: tables(ART)?,
    })
}

/// Both, once read: before anything of a battle is asked for. Tests read them off whichever of
/// the player's discs is there.
fn files() -> &'static Files {
    #[cfg(test)]
    return READ.get_or_init(|| {
        crate::discs::found(None)
            .iter()
            .find_map(|disc| read(disc))
            .expect("the tests go by the original's Rules.txt: mount or import its first disc")
    });
    #[cfg(not(test))]
    READ.get().expect("the rules are read before they are used")
}

/// `Rules.txt`.
pub fn rules() -> &'static Tables {
    &files().rules
}

/// `ArtIni.txt`.
pub fn art() -> &'static Tables {
    &files().art
}

/// The rules' `[General]` figure of this name.
pub fn general(key: &str) -> f32 {
    figure("General", key)
}

/// The figure a section of the rules gives a key.
pub fn figure(section: &str, key: &str) -> f32 {
    rules()
        .section(section)
        .and_then(|section| section.number(key))
        .unwrap_or(0.0)
}

/// One of the files, by its sections.
#[derive(Debug, Default)]
pub struct Tables {
    sections: HashMap<String, Section>,
}

/// A section's lines, each a key and its value, or a name alone, and its levels' own.
#[derive(Debug, Default)]
pub struct Section {
    /// Its name as the file writes it.
    name: String,
    lines: Vec<(String, String)>,
    levels: Vec<Section>,
}

/// A section with nothing in it, for a kind a file says nothing of.
pub static NOTHING: Section = Section {
    name: String::new(),
    lines: Vec::new(),
    levels: Vec::new(),
};

impl Tables {
    pub fn parse(text: &str) -> Self {
        let mut tables = Tables::default();
        tables.sections.insert(String::new(), Section::default());
        // Kinds the file has with every line of theirs made a remark, which only fill in for
        // those it does not otherwise have: the large windtraps and the smelters.
        let mut remarked = Tables::default();
        let mut section = Some(String::new());
        let mut off = None;
        for line in text.lines() {
            let line = line.trim();
            match line.strip_prefix("//") {
                Some(remark) => remarked.add(&mut off, remark),
                None => {
                    off = None;
                    tables.add(&mut section, line);
                }
            }
        }
        for (name, section) in remarked.sections {
            tables.sections.entry(name).or_insert(section);
        }
        tables
    }

    /// Adds a line to the section it is in, or starts the one it names.
    fn add(&mut self, within: &mut Option<String>, line: &str) {
        let line = line.split("//").next().unwrap_or_default().trim();
        if let Some((name, _)) = line.strip_prefix('[').and_then(|name| name.split_once(']')) {
            let key = name.to_lowercase();
            self.sections
                .entry(key.clone())
                .or_default()
                .name
                .replace_range(.., name);
            *within = Some(key);
            return;
        }
        let section = within.as_ref().and_then(|key| self.sections.get_mut(key));
        let Some(section) = section.filter(|_| !line.is_empty()) else {
            return;
        };
        // A few lines leave the `=` out, as the harvester's `AlertTimeOut 300`.
        let parted = line.split_once('=');
        let (key, value) = parted
            .or_else(|| line.split_once(char::is_whitespace))
            .unwrap_or((line, ""));
        let line = (
            key.trim().to_string(),
            value.trim().trim_matches('"').to_string(),
        );
        if line.0.eq_ignore_ascii_case(LEVEL) {
            section.levels.push(Section::default());
        }
        let section = match section.levels.last_mut() {
            Some(level) => level,
            None => section,
        };
        section.lines.push(line);
    }

    /// The section of this name.
    pub fn section(&self, name: &str) -> Option<&Section> {
        self.sections.get(&name.to_lowercase())
    }

    /// The colours it gives the sides, in order: each `Recolor (red, green, blue);`.
    pub fn sides(&self) -> impl Iterator<Item = [u8; 3]> {
        self.section("")
            .into_iter()
            .flat_map(|section| section.rows("Recolor"))
            .filter_map(|row| {
                let inside = row.trim_start_matches('(').split(')').next()?;
                let mut parts = inside.split(',').map(|part| part.trim().parse().ok());
                Some([parts.next()??, parts.next()??, parts.next()??])
            })
    }

    /// The names the lists of this name have, in the order of the file.
    pub fn list(&self, name: &str) -> impl Iterator<Item = &str> {
        self.section(name)
            .into_iter()
            .flat_map(|section| &section.lines)
            .map(|(name, _)| name.as_str())
    }
}

impl Section {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Every value this key is given, in order.
    pub fn rows(&self, key: &str) -> impl DoubleEndedIterator<Item = &str> {
        self.lines
            .iter()
            .filter(move |(given, _)| given.eq_ignore_ascii_case(key))
            .map(|(_, value)| value.as_str())
    }

    /// The value of this key, the last it is given.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.rows(key).next_back()
    }

    /// The parts of this key's value, which commas part.
    pub fn parts(&self, key: &str) -> impl Iterator<Item = &str> {
        self.text(key)
            .into_iter()
            .flat_map(|value| value.split(','))
            .map(str::trim)
            .filter(|part| !part.is_empty())
    }

    /// The figure this key gives, whatever comes after it.
    pub fn number(&self, key: &str) -> Option<f32> {
        self.text(key)?.split_whitespace().next()?.parse().ok()
    }

    /// Whether this key says so or not, if it is given.
    pub fn flag(&self, key: &str) -> Option<bool> {
        self.text(key)
            .map(|value| value.eq_ignore_ascii_case("true") || value == "1")
    }

    /// Whether this key says so.
    pub fn is(&self, key: &str) -> bool {
        self.flag(key) == Some(true)
    }

    /// Its levels of veterancy, the lowest first, each with what it sets: its `VeterancyLevel`
    /// and the rest.
    pub fn levels(&self) -> &[Section] {
        &self.levels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Side (0);\r\nRecolor (0,133, 226);\r\nSide (1);\r\nRecolor (175,36,22); // red\r\n\
         [General]\r\nDuration = 400\r\nDuration = 500 // the last\r\n\
         [Kinds]\r\nTank // a tank\r\nTrike and more\r\n\
         [Tank]\r\nSpeed = 5.0\r\nCrushes = TRUE\r\nPart =bb\r\nPart = nb\r\nFrom = AFactory, BFactory,\r\nWait 300\r\n\
        VeterancyLevel = 10\r\nExtraDamage = 50\r\nVeterancyLevel = 24\r\nSpeed = 7.0\r\n\
        // a remark = none\r\n[KINDS]\r\nMech\r\n\
        //[Trap]\r\n//Health = 350\r\n// Health = 4000\r\n [Trike]\r\nHealth = 1\r\n\
        //[Tank]\r\n//Speed = 99\r\n";

    #[test]
    fn a_section_is_read_as_the_original_reads_it() {
        let tables = Tables::parse(TEXT);
        let tank = tables.section("tank").unwrap();
        assert_eq!(tank.name(), "Tank");
        assert_eq!(tank.number("SPEED"), Some(5.0), "its own, not a level's");
        assert!(tank.is("Crushes") && !tank.is("Flies"));
        assert_eq!(tank.rows("Part").collect::<Vec<_>>(), ["bb", "nb"]);
        assert_eq!(
            tank.parts("From").collect::<Vec<_>>(),
            ["AFactory", "BFactory"]
        );
        assert_eq!(tank.number("Wait"), Some(300.0), "with no `=`");
        let general = tables.section("General").unwrap();
        assert_eq!(general.number("Duration"), Some(500.0));
        let levels = tank.levels();
        assert_eq!(levels.len(), 2);
        assert_eq!(levels[0].number(LEVEL), Some(10.0));
        assert_eq!(levels[1].number("Speed"), Some(7.0));
    }

    #[test]
    fn the_sides_colours_come_before_any_section() {
        let colors: Vec<[u8; 3]> = Tables::parse(TEXT).sides().collect();
        assert_eq!(colors, [[0, 133, 226], [175, 36, 22]]);
    }

    #[test]
    fn lists_go_on_through_the_file() {
        let tables = Tables::parse(TEXT);
        let kinds: Vec<&str> = tables.list("Kinds").collect();
        assert_eq!(kinds, ["Tank", "Trike", "Mech"]);
    }

    #[test]
    fn a_section_made_a_remark_is_read_only_where_there_is_no_other() {
        let tables = Tables::parse(TEXT);
        let trap = tables.section("Trap").unwrap();
        assert_eq!(trap.number("Health"), Some(4000.0));
        assert_eq!(tables.section("Trike").unwrap().number("Health"), Some(1.0));
    }

    #[test]
    fn the_disc_has_both_files() {
        let tank = rules().section("ATMinotaurus").unwrap();
        assert!(tank.number("Health").is_some_and(|health| health > 0.0));
        assert_eq!(tank.levels().len(), 3);
        assert!(art().section("ATMinotaurus").unwrap().text("Xaf").is_some());
    }
}
