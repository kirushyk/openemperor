//! Saved games: the original's `.igs` files, and what of ours goes into them.
//!
//! The original's file (written at 0x543c10 in GAME.EXE, read at 0x543ef0) is a header of 32
//! bytes, a table of named tags, each a stretch of one block of bytes, that block packed with
//! zlib, and a closing tag. What the original puts in its tags is its objects' memory as it
//! lies (`CWorld::Save`, 0x596ff0), which nothing but the original can read; ours puts what our
//! game is made of, each value written by `Saved`, under tags of its own.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

/// What a saved game is called on the disk: its name, then this.
pub const EXTENSION: &str = "igs";
/// The original's product id and version, in every header it writes (0x4ad040).
const PRODUCT: &[u8; 4] = b"DUN3";
const VERSION: (u16, u16) = (32, 0);
/// The tag the original closes its files with, misspelt as it is.
const CLOSING: &str = "CSTeminateTag";
/// Our tag, which tells our saves from the original's, and the version of what is in it.
pub const OURS: &str = "OpenEmperor";
pub const OURS_VERSION: u32 = 13;
/// The longest name a saved game can have, and the characters a name may not have, which no
/// file name can.
pub const NAME_MAX: usize = 32;
const NOT_IN_NAMES: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

/// The bytes a value is written as, from the first on.
#[derive(Default)]
pub struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    fn raw(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    /// A name, as an enum's variants are written: its length, then its letters.
    pub fn name(&mut self, name: &str) {
        (name.len() as u32).put(self);
        self.raw(name.as_bytes());
    }
}

/// Bytes being read back into values, from the first on.
pub struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Reader { bytes }
    }

    fn raw(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.bytes.split_at_checked(count)?;
        self.bytes = rest;
        Some(taken)
    }

    pub fn name(&mut self) -> Option<&'a str> {
        let length = u32::take(self)? as usize;
        std::str::from_utf8(self.raw(length)?).ok()
    }

    /// How many of something follow, as long as each takes a byte at least: no more than
    /// there are bytes left, so a broken file asks for no more room than it has.
    fn count(&mut self) -> Option<usize> {
        let count = u32::take(self)? as usize;
        (count <= self.bytes.len()).then_some(count)
    }

    /// Whether all of it has been read.
    pub fn is_done(&self) -> bool {
        self.bytes.is_empty()
    }
}

/// A value that can be written into a saved game and read back as it was.
pub trait Saved: Sized {
    fn put(&self, out: &mut Writer);
    fn take(from: &mut Reader) -> Option<Self>;
}

macro_rules! saved_numbers {
    ($($number:ty),*) => {$(
        impl Saved for $number {
            fn put(&self, out: &mut Writer) {
                out.raw(&self.to_le_bytes());
            }
            fn take(from: &mut Reader) -> Option<Self> {
                Some(<$number>::from_le_bytes(from.raw(size_of::<$number>())?.try_into().ok()?))
            }
        }
    )*};
}

saved_numbers!(u8, u16, u32, u64, i8, i16, i32, i64, f32, f64);

impl Saved for usize {
    fn put(&self, out: &mut Writer) {
        (*self as u64).put(out);
    }
    fn take(from: &mut Reader) -> Option<Self> {
        u64::take(from)?.try_into().ok()
    }
}

impl Saved for bool {
    fn put(&self, out: &mut Writer) {
        u8::from(*self).put(out);
    }
    fn take(from: &mut Reader) -> Option<Self> {
        match u8::take(from)? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

impl Saved for String {
    fn put(&self, out: &mut Writer) {
        out.name(self);
    }
    fn take(from: &mut Reader) -> Option<Self> {
        from.name().map(str::to_string)
    }
}

impl<T: Saved> Saved for Option<T> {
    fn put(&self, out: &mut Writer) {
        self.is_some().put(out);
        if let Some(value) = self {
            value.put(out);
        }
    }
    fn take(from: &mut Reader) -> Option<Self> {
        if bool::take(from)? {
            T::take(from).map(Some)
        } else {
            Some(None)
        }
    }
}

impl<T: Saved> Saved for Box<T> {
    fn put(&self, out: &mut Writer) {
        (**self).put(out);
    }
    fn take(from: &mut Reader) -> Option<Self> {
        T::take(from).map(Box::new)
    }
}

impl<T: Saved> Saved for Vec<T> {
    fn put(&self, out: &mut Writer) {
        (self.len() as u32).put(out);
        for value in self {
            value.put(out);
        }
    }
    fn take(from: &mut Reader) -> Option<Self> {
        let count = from.count()?;
        (0..count).map(|_| T::take(from)).collect()
    }
}

impl<T: Saved> Saved for VecDeque<T> {
    fn put(&self, out: &mut Writer) {
        (self.len() as u32).put(out);
        for value in self {
            value.put(out);
        }
    }
    fn take(from: &mut Reader) -> Option<Self> {
        Vec::take(from).map(VecDeque::from)
    }
}

impl<K: Saved + Eq + std::hash::Hash, V: Saved> Saved for HashMap<K, V> {
    /// Its entries in the order of their bytes, so that the same map is written the same way
    /// whatever order it holds them in.
    fn put(&self, out: &mut Writer) {
        let mut entries: Vec<Vec<u8>> = self
            .iter()
            .map(|entry| {
                let mut bytes = Writer::default();
                entry.0.put(&mut bytes);
                entry.1.put(&mut bytes);
                bytes.into_bytes()
            })
            .collect();
        entries.sort();
        (entries.len() as u32).put(out);
        for entry in entries {
            out.raw(&entry);
        }
    }
    fn take(from: &mut Reader) -> Option<Self> {
        let count = from.count()?;
        (0..count)
            .map(|_| Some((K::take(from)?, V::take(from)?)))
            .collect()
    }
}

impl<T: Saved, const N: usize> Saved for [T; N] {
    fn put(&self, out: &mut Writer) {
        for value in self {
            value.put(out);
        }
    }
    fn take(from: &mut Reader) -> Option<Self> {
        let values: Vec<T> = (0..N).map(|_| T::take(from)).collect::<Option<_>>()?;
        values.try_into().ok()
    }
}

macro_rules! saved_tuples {
    ($(($($part:ident),+)),*) => {$(
        impl<$($part: Saved),+> Saved for ($($part,)+) {
            #[allow(non_snake_case)]
            fn put(&self, out: &mut Writer) {
                let ($($part,)+) = self;
                $($part.put(out);)+
            }
            fn take(from: &mut Reader) -> Option<Self> {
                Some(($($part::take(from)?,)+))
            }
        }
    )*};
}

saved_tuples!((A, B), (A, B, C), (A, B, C, D));

/// Has the structs and enums listed be `Saved`, field by field and variant by variant. Each
/// struct is taken apart whole and each enum matched whole, so that a field or variant added
/// later must be added here too before the game builds. A variant is written by its name.
///
/// ```ignore
/// saved! {
///     struct Point { x, y }
///     struct Id(n)
///     enum Shape { Dot, Circle(radius), Box { w, h } }
/// }
/// ```
macro_rules! saved {
    () => {};
    (struct $type:ident { $($field:ident),* $(,)? } $($rest:tt)*) => {
        impl $crate::save::Saved for $type {
            fn put(&self, out: &mut $crate::save::Writer) {
                let $type { $($field),* } = self;
                $($crate::save::Saved::put($field, out);)*
            }
            fn take(from: &mut $crate::save::Reader) -> Option<Self> {
                $(let $field = $crate::save::Saved::take(from)?;)*
                Some($type { $($field),* })
            }
        }
        $crate::save::saved!($($rest)*);
    };
    (struct $type:ident ( $($field:ident),* $(,)? ) $($rest:tt)*) => {
        impl $crate::save::Saved for $type {
            fn put(&self, out: &mut $crate::save::Writer) {
                let $type($($field),*) = self;
                $($crate::save::Saved::put($field, out);)*
            }
            fn take(from: &mut $crate::save::Reader) -> Option<Self> {
                $(let $field = $crate::save::Saved::take(from)?;)*
                Some($type($($field),*))
            }
        }
        $crate::save::saved!($($rest)*);
    };
    (enum $type:ident {
        $($variant:ident $(( $($part:ident),* ))? $({ $($field:ident),* })?),* $(,)?
    } $($rest:tt)*) => {
        impl $crate::save::Saved for $type {
            fn put(&self, out: &mut $crate::save::Writer) {
                match self {
                    $($type::$variant $(($($part),*))? $({ $($field),* })? => {
                        out.name(stringify!($variant));
                        $($($crate::save::Saved::put($part, out);)*)?
                        $($($crate::save::Saved::put($field, out);)*)?
                    })*
                }
            }
            fn take(from: &mut $crate::save::Reader) -> Option<Self> {
                let name = from.name()?;
                $(if name == stringify!($variant) {
                    $($(let $part = $crate::save::Saved::take(from)?;)*)?
                    $($(let $field = $crate::save::Saved::take(from)?;)*)?
                    return Some($type::$variant $(($($part),*))? $({ $($field),* })?);
                })*
                None
            }
        }
        $crate::save::saved!($($rest)*);
    };
}

pub(crate) use saved;

/// A value as the bytes `Saved` writes it as.
pub fn bytes_of(value: &impl Saved) -> Vec<u8> {
    let mut out = Writer::default();
    value.put(&mut out);
    out.into_bytes()
}

/// A value read back from all of these bytes.
pub fn value_of<T: Saved>(bytes: &[u8]) -> Option<T> {
    let mut from = Reader::new(bytes);
    let value = T::take(&mut from)?;
    from.is_done().then_some(value)
}

/// The original's header of 32 bytes (0x4ad010, filled at 0x480b40 for a battle and 0x48f700
/// for the campaign): a 1, its product and version, a number of its build, the kind of game,
/// whether it is a battle, its random seed, and a sum of its co-op players' names. What we do
/// not know the original's meaning of, we write as 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub build: u32,
    pub game: u32,
    pub battle: bool,
    pub seed: u32,
    pub names: u32,
}

impl Header {
    fn to_bytes(self) -> [u8; 32] {
        let mut bytes = [0; 32];
        bytes[0..4].copy_from_slice(&1u32.to_le_bytes());
        bytes[4..8].copy_from_slice(PRODUCT);
        bytes[8..10].copy_from_slice(&VERSION.0.to_le_bytes());
        bytes[10..12].copy_from_slice(&VERSION.1.to_le_bytes());
        bytes[12..16].copy_from_slice(&self.build.to_le_bytes());
        bytes[16..20].copy_from_slice(&self.game.to_le_bytes());
        bytes[20] = u8::from(self.battle);
        bytes[24..28].copy_from_slice(&self.seed.to_le_bytes());
        bytes[28..32].copy_from_slice(&self.names.to_le_bytes());
        bytes
    }

    fn from_bytes(bytes: &[u8; 32]) -> Option<Self> {
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        (&bytes[4..8] == PRODUCT).then_some(Header {
            build: word(12),
            game: word(16),
            battle: bytes[20] != 0,
            seed: word(24),
            names: word(28),
        })
    }
}

/// A saved game as the file has it: its header and its tags, each a name and its bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub header: Header,
    pub tags: Vec<(String, Vec<u8>)>,
}

impl File {
    /// The bytes of a tag of this name, if the file has one.
    pub fn tag(&self, name: &str) -> Option<&[u8]> {
        self.tags
            .iter()
            .find(|(tag, _)| tag == name)
            .map(|(_, bytes)| bytes.as_slice())
    }

    /// Whether we wrote it, and in a version we read, rather than the original.
    pub fn is_ours(&self) -> bool {
        self.tag(OURS)
            .and_then(value_of::<u32>)
            .is_some_and(|version| version == OURS_VERSION)
    }

    /// The file as the original writes one (0x543c10): the header; the number of tags; each
    /// tag, the last added first, as its name's length and letters, its size and where it
    /// starts in the block; the block's size and the block, which is its unpacked size and
    /// then itself in zlib; and the closing tag's name, as a tag's name is.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut block = Vec::new();
        let mut table = Vec::new();
        for (name, bytes) in &self.tags {
            table.push((name, bytes.len() as u32, block.len() as u32));
            block.extend_from_slice(bytes);
        }
        let mut out = self.header.to_bytes().to_vec();
        out.extend((table.len() as u32).to_le_bytes());
        for (name, size, at) in table.iter().rev() {
            out.extend((name.len() as u32).to_le_bytes());
            out.extend(name.as_bytes());
            out.extend(size.to_le_bytes());
            out.extend(at.to_le_bytes());
        }
        let packed = crate::deflate::zlib(&block);
        out.extend((packed.len() as u32 + 4).to_le_bytes());
        out.extend((block.len() as u32).to_le_bytes());
        out.extend(packed);
        out.extend((CLOSING.len() as u32).to_le_bytes());
        out.extend(CLOSING.as_bytes());
        out
    }

    /// A file read back, the original's as well as ours.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut from = Reader::new(bytes);
        let header = Header::from_bytes(from.raw(32)?.try_into().ok()?)?;
        let count = from.count()?;
        let mut table = Vec::new();
        for _ in 0..count {
            let name = from.name()?.to_string();
            let size = u32::take(&mut from)? as usize;
            let at = u32::take(&mut from)? as usize;
            table.push((name, at, size));
        }
        let size = u32::take(&mut from)? as usize;
        let packed = from.raw(size)?;
        let (unpacked, packed) = packed.split_at_checked(4)?;
        let block = crate::inflate::unzlib(packed)?;
        if block.len() != u32::from_le_bytes(unpacked.try_into().ok()?) as usize
            || from.name()? != CLOSING
        {
            return None;
        }
        let mut tags = table
            .into_iter()
            .map(|(name, at, size)| Some((name, block.get(at..at.checked_add(size)?)?.to_vec())))
            .collect::<Option<Vec<_>>>()?;
        // In the order they were added, as they lie in the block.
        tags.reverse();
        Some(File { header, tags })
    }
}

/// A saved game in the folder: its name, and whether it is the original's, which we cannot
/// load.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub name: String,
    pub original: bool,
}

/// A name the player typed made one a file can have: no characters a file name cannot have,
/// no spaces at its ends, no longer than `NAME_MAX`.
pub fn cleaned_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| !NOT_IN_NAMES.contains(c) && !c.is_control())
        .take(NAME_MAX)
        .collect();
    kept.trim().trim_end_matches('.').to_string()
}

/// Whether a character may be typed into a saved game's name.
pub fn may_be_in_name(c: char) -> bool {
    !NOT_IN_NAMES.contains(&c) && !c.is_control()
}

fn path_of(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.{EXTENSION}"))
}

/// The saved games in a folder, by name as the original lists them: in order of their names,
/// whatever their case.
pub fn list(folder: &Path) -> Vec<Listed> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut listed: Vec<Listed> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let saved = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION));
            if !saved {
                return None;
            }
            let name = path.file_stem()?.to_str()?.to_string();
            let original = !read(folder, &name).is_some_and(|file| file.is_ours());
            Some(Listed { name, original })
        })
        .collect();
    listed.sort_by_key(|listed| listed.name.to_lowercase());
    listed
}

/// Whether there is a saved game of this name, whatever the case of its letters, as there
/// would be on a disk that does not tell them apart.
pub fn exists(folder: &Path, name: &str) -> bool {
    list(folder)
        .iter()
        .any(|listed| listed.name.eq_ignore_ascii_case(name))
}

pub fn read(folder: &Path, name: &str) -> Option<File> {
    File::from_bytes(&std::fs::read(path_of(folder, name)).ok()?)
}

/// Writes a saved game, in place of any of its name, first whole to a file of its own beside it
/// so that one cut off halfway leaves the old one as it was.
pub fn write(folder: &Path, name: &str, file: &File) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let path = path_of(folder, name);
    let part = path.with_extension("part");
    std::fs::write(&part, file.to_bytes())?;
    std::fs::rename(part, path)
}

pub fn delete(folder: &Path, name: &str) -> std::io::Result<()> {
    std::fs::remove_file(path_of(folder, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct Sample {
        id: u32,
        place: (f32, f32),
        name: String,
        kinds: Vec<Kind>,
        next: Option<Box<Sample>>,
        grid: [i8; 3],
    }

    #[derive(Clone, Debug, PartialEq)]
    enum Kind {
        Plain,
        Counted(u16),
        Placed { x: f32, z: f32 },
    }

    saved! {
        struct Sample { id, place, name, kinds, next, grid }
        enum Kind { Plain, Counted(count), Placed { x, z } }
    }

    fn sample() -> Sample {
        Sample {
            id: 7,
            place: (1.5, -2.25),
            name: "Arrakeen".to_string(),
            kinds: vec![
                Kind::Plain,
                Kind::Counted(12),
                Kind::Placed { x: 3.0, z: 4.0 },
            ],
            next: Some(Box::new(Sample {
                id: 8,
                place: (0.0, 0.0),
                name: String::new(),
                kinds: Vec::new(),
                next: None,
                grid: [0; 3],
            })),
            grid: [-1, 0, 1],
        }
    }

    #[test]
    fn a_value_is_read_back_as_it_was_written() {
        let value = sample();
        assert_eq!(value_of::<Sample>(&bytes_of(&value)), Some(value));
    }

    #[test]
    fn bytes_cut_short_or_left_over_are_not_a_value() {
        let bytes = bytes_of(&sample());
        assert_eq!(value_of::<Sample>(&bytes[..bytes.len() - 1]), None);
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(value_of::<Sample>(&longer), None);
        // A count far beyond what follows asks for no room.
        assert_eq!(value_of::<Vec<u8>>(&u32::MAX.to_le_bytes()), None);
    }

    fn file() -> File {
        File {
            header: Header {
                build: 0,
                game: 0,
                battle: true,
                seed: 12345,
                names: 0,
            },
            tags: vec![
                (OURS.to_string(), bytes_of(&OURS_VERSION)),
                ("Battle".to_string(), bytes_of(&sample())),
            ],
        }
    }

    #[test]
    fn a_file_is_laid_out_as_the_originals() {
        let bytes = file().to_bytes();
        assert_eq!(&bytes[0..4], &1u32.to_le_bytes());
        assert_eq!(&bytes[4..8], b"DUN3");
        assert_eq!(&bytes[8..12], &[32, 0, 0, 0]);
        assert_eq!(bytes[20], 1, "a battle");
        assert_eq!(&bytes[32..36], &2u32.to_le_bytes(), "two tags");
        // The last added first: its name's length and letters, its size, where it starts.
        assert_eq!(&bytes[36..40], &6u32.to_le_bytes());
        assert_eq!(&bytes[40..46], b"Battle");
        assert_eq!(
            &bytes[50..54],
            &4u32.to_le_bytes(),
            "after our tag's 4 bytes"
        );
        assert!(bytes.ends_with(b"\x0d\0\0\0CSTeminateTag"));
        assert_eq!(File::from_bytes(&bytes), Some(file()));
    }

    #[test]
    fn ours_are_told_from_the_originals() {
        assert!(file().is_ours());
        let mut original = file();
        original.tags.retain(|(name, _)| name != OURS);
        assert!(!original.is_ours());
        let mut broken = file().to_bytes();
        broken[4] = b'X';
        assert_eq!(File::from_bytes(&broken), None);
    }

    #[test]
    fn names_keep_only_what_a_file_name_can_have() {
        assert_eq!(cleaned_name("  My: Base?  "), "My Base");
        assert_eq!(cleaned_name("a/b\\c"), "abc");
        assert_eq!(cleaned_name("end."), "end");
        assert_eq!(cleaned_name(&"x".repeat(50)).len(), NAME_MAX);
    }

    #[test]
    fn saves_are_written_listed_by_name_and_deleted() {
        let folder = std::env::temp_dir().join(format!("oe-saves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        write(&folder, "beta", &file()).expect("written");
        write(&folder, "Alpha", &file()).expect("written");
        let mut original = file();
        original.tags.retain(|(name, _)| name != OURS);
        write(&folder, "gamma", &original).expect("written");
        let names: Vec<(String, bool)> = list(&folder)
            .into_iter()
            .map(|listed| (listed.name, listed.original))
            .collect();
        assert_eq!(
            names,
            [
                ("Alpha".to_string(), false),
                ("beta".to_string(), false),
                ("gamma".to_string(), true)
            ]
        );
        assert!(exists(&folder, "ALPHA"));
        assert_eq!(read(&folder, "beta"), Some(file()));
        delete(&folder, "beta").expect("deleted");
        assert!(!exists(&folder, "beta"));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
