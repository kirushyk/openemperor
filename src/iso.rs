//! A disc's image, read as ISO 9660 lays a CD out: its volume's name and its files, with no
//! mounting. An `.iso` keeps 2048 bytes of each sector; a raw `.bin` (or `.mdf`) keeps all 2352,
//! each sector's 2048 bytes of data behind its sync pattern and header.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// How many bytes of data a sector holds.
const SECTOR: usize = 2048;
/// How long a raw sector is, and the 12 bytes it starts with.
const RAW_SECTOR: u64 = 2352;
const SYNC: [u8; 12] = [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];
/// The sector the primary volume descriptor is in, and what it starts with.
const DESCRIPTOR: u32 = 16;
const STANDARD: &[u8; 6] = b"\x01CD001";
/// What a supplementary volume descriptor's escape sequences start with when it is Joliet's,
/// whose names keep their case, and the last descriptor's type.
const JOLIET: &[u8; 2] = b"%/";
const LAST_DESCRIPTOR: u8 = 255;
/// Directory records lie deeper than this only in a broken image.
const DEEPEST: usize = 16;

/// How the image keeps its sectors.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Layout {
    /// 2048 bytes each, data only.
    Cooked,
    /// 2352 bytes each, the data this far into each.
    Raw { data_at: u64 },
}

/// A disc's image opened to read.
pub struct Image {
    file: File,
    layout: Layout,
    /// The volume's name, as `EMPEROR1`.
    pub volume: String,
    /// Its root directory's record, and whether it is Joliet's, of names in UCS-2.
    root: [u8; 34],
    joliet: bool,
}

/// One of an image's files: its path from the root, `/` between its folders, and where it lies.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub path: String,
    extent: u32,
    pub size: u64,
}

impl Image {
    /// The image at `path`, if it holds an ISO 9660 volume.
    pub fn open(path: &Path) -> Option<Self> {
        let file = File::open(path).ok()?;
        let mut start = [0; 16];
        (&file).read_exact(&mut start).ok()?;
        let layout = if start[..12] == SYNC {
            // Mode 1 has its data after the header; mode 2 form 1 after a subheader too.
            Layout::Raw {
                data_at: if start[15] == 2 { 24 } else { 16 },
            }
        } else {
            Layout::Cooked
        };
        let mut image = Image {
            file,
            layout,
            volume: String::new(),
            root: [0; 34],
            joliet: false,
        };
        let descriptor = image.sector(DESCRIPTOR).ok()?;
        if &descriptor[..6] != STANDARD {
            return None;
        }
        image.volume = text(&descriptor[40..72]);
        image.root.copy_from_slice(&descriptor[156..190]);
        // The names as the disc was made with them, case and all, where Joliet's are there.
        for number in DESCRIPTOR + 1..DESCRIPTOR + 16 {
            let Ok(other) = image.sector(number) else {
                break;
            };
            if other[0] == LAST_DESCRIPTOR || other[1..6] != STANDARD[1..] {
                break;
            }
            if other[0] == 2 && other[88..90] == *JOLIET {
                image.root.copy_from_slice(&other[156..190]);
                image.joliet = true;
                break;
            }
        }
        Some(image)
    }

    /// Every file it has, folders first-down as its directories list them.
    pub fn files(&self) -> Vec<Entry> {
        let mut found = Vec::new();
        if let Some(root) = Record::read(&self.root, self.joliet) {
            self.walk(&root, "", 0, &mut found);
        }
        found
    }

    /// Writes a file of it out.
    pub fn copy(&self, entry: &Entry, to: &mut impl Write) -> io::Result<()> {
        match self.layout {
            Layout::Cooked => {
                let mut file = &self.file;
                file.seek(SeekFrom::Start(u64::from(entry.extent) * SECTOR as u64))?;
                let copied = io::copy(&mut file.take(entry.size), to)?;
                if copied < entry.size {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                Ok(())
            }
            Layout::Raw { .. } => {
                let mut left = entry.size;
                let mut at = entry.extent;
                while left > 0 {
                    let sector = self.sector(at)?;
                    let take = left.min(SECTOR as u64) as usize;
                    to.write_all(&sector[..take])?;
                    left -= take as u64;
                    at += 1;
                }
                Ok(())
            }
        }
    }

    /// The data of a sector.
    fn sector(&self, number: u32) -> io::Result<[u8; SECTOR]> {
        let at = match self.layout {
            Layout::Cooked => u64::from(number) * SECTOR as u64,
            Layout::Raw { data_at } => u64::from(number) * RAW_SECTOR + data_at,
        };
        let mut file = &self.file;
        file.seek(SeekFrom::Start(at))?;
        let mut data = [0; SECTOR];
        file.read_exact(&mut data)?;
        Ok(data)
    }

    /// Adds a directory's files to `found`, and those of the directories in it.
    fn walk(&self, directory: &Record, path: &str, depth: usize, found: &mut Vec<Entry>) {
        if depth > DEEPEST {
            return;
        }
        let sectors = directory.size.div_ceil(SECTOR as u64) as u32;
        for number in directory.extent..directory.extent + sectors {
            let Ok(sector) = self.sector(number) else {
                return;
            };
            let mut at = 0;
            // A record never runs over into the next sector: a length of 0 ends this one's.
            while at < SECTOR && sector[at] != 0 {
                let length = usize::from(sector[at]);
                let record = sector.get(at..at + length);
                let Some(record) = record.and_then(|bytes| Record::read(bytes, self.joliet)) else {
                    break;
                };
                at += length;
                // Itself and its parent, named 0 and 1.
                if matches!(record.name.as_str(), "\0" | "\u{1}") {
                    continue;
                }
                let inside = if path.is_empty() {
                    record.name.clone()
                } else {
                    format!("{path}/{}", record.name)
                };
                if record.folder {
                    self.walk(&record, &inside, depth + 1, found);
                } else {
                    found.push(Entry {
                        path: inside,
                        extent: record.extent,
                        size: record.size,
                    });
                }
            }
        }
    }
}

/// A directory record: where what it names lies, how long that is, whether it is a folder, and
/// its name without its version.
struct Record {
    extent: u32,
    size: u64,
    folder: bool,
    name: String,
}

impl Record {
    fn read(bytes: &[u8], joliet: bool) -> Option<Self> {
        let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        let length = usize::from(*bytes.get(32)?);
        let raw = bytes.get(33..33 + length)?;
        // Joliet's names are UCS-2, high byte first; but a directory's own and its parent's,
        // a lone 0 and 1, are the same in both.
        let name = if joliet && length > 1 {
            let units = raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&pair| u16::from_be_bytes(pair));
            char::decode_utf16(units)
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect()
        } else {
            String::from_utf8_lossy(raw).into_owned()
        };
        // A file's name ends with its version, `;1`, and a name with no extension with a dot.
        let name = name.split(';').next().unwrap_or_default();
        let name = if name.len() > 1 {
            name.strip_suffix('.').unwrap_or(name)
        } else {
            name
        };
        Some(Record {
            extent: word(2)?,
            size: u64::from(word(10)?),
            folder: bytes.get(25)? & 2 != 0,
            name: name.to_string(),
        })
    }
}

/// A name padded out with spaces, or with zeros as some images have it, without them.
fn text(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.trim_end_matches([' ', '\0']).to_string()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A directory record naming this, as ISO 9660 writes one.
    fn record(name: &[u8], extent: u32, size: u32, folder: bool) -> Vec<u8> {
        let length = 33 + name.len() + (name.len() + 1) % 2;
        let mut bytes = vec![0; length];
        bytes[0] = length as u8;
        bytes[2..6].copy_from_slice(&extent.to_le_bytes());
        bytes[6..10].copy_from_slice(&extent.to_be_bytes());
        bytes[10..14].copy_from_slice(&size.to_le_bytes());
        bytes[14..18].copy_from_slice(&size.to_be_bytes());
        bytes[25] = if folder { 2 } else { 0 };
        bytes[32] = name.len() as u8;
        bytes[33..33 + name.len()].copy_from_slice(name);
        bytes
    }

    /// A small image's sectors, 2048 bytes each: `EMPEROR2` with `MOVIES0001.RFH` at its root and
    /// `INSTALL/DATA/A.RFD`, which runs over two sectors.
    pub fn image_sectors() -> Vec<u8> {
        const ROOT: u32 = 18;
        const INSTALL: u32 = 19;
        const DATA: u32 = 20;
        const BAG: u32 = 21;
        const RFD: u32 = 22;
        let mut sectors = vec![0; SECTOR * 24];
        let mut put = |sector: u32, at: usize, bytes: &[u8]| {
            let at = sector as usize * SECTOR + at;
            sectors[at..at + bytes.len()].copy_from_slice(bytes);
        };
        put(DESCRIPTOR, 0, STANDARD);
        put(DESCRIPTOR, 40, b"EMPEROR2\0\0\0\0                    ");
        put(DESCRIPTOR, 156, &record(b"\0", ROOT, SECTOR as u32, true));
        let directory = |entries: &[Vec<u8>]| entries.concat();
        put(
            ROOT,
            0,
            &directory(&[
                record(b"\0", ROOT, SECTOR as u32, true),
                record(b"\x01", ROOT, SECTOR as u32, true),
                record(b"INSTALL", INSTALL, SECTOR as u32, true),
                record(b"MOVIES0001.RFH;1", BAG, 5, false),
            ]),
        );
        put(
            INSTALL,
            0,
            &directory(&[
                record(b"\0", INSTALL, SECTOR as u32, true),
                record(b"\x01", ROOT, SECTOR as u32, true),
                record(b"DATA", DATA, SECTOR as u32, true),
            ]),
        );
        put(
            DATA,
            0,
            &directory(&[
                record(b"\0", DATA, SECTOR as u32, true),
                record(b"\x01", INSTALL, SECTOR as u32, true),
                record(b"A.RFD;1", RFD, SECTOR as u32 + 3, false),
            ]),
        );
        put(BAG, 0, b"music");
        put(RFD, 0, &[7; SECTOR]);
        put(RFD + 1, 0, b"end");
        sectors
    }

    /// The same sectors as a raw image keeps them, in mode 1.
    fn raw(cooked: &[u8]) -> Vec<u8> {
        cooked
            .chunks(SECTOR)
            .flat_map(|data| {
                let mut sector = SYNC.to_vec();
                sector.extend([0, 2, 0, 1]);
                sector.extend(data);
                sector.resize(RAW_SECTOR as usize, 0);
                sector
            })
            .collect()
    }

    fn written(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("oe-iso-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn an_image_cooked_or_raw_names_its_volume_lists_its_files_and_copies_them() {
        let cooked = image_sectors();
        for (name, bytes) in [("disc.iso", cooked.clone()), ("disc.bin", raw(&cooked))] {
            let image = Image::open(&written(name, &bytes)).expect(name);
            assert_eq!(image.volume, "EMPEROR2", "{name}");
            let files = image.files();
            let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
            assert_eq!(paths, ["INSTALL/DATA/A.RFD", "MOVIES0001.RFH"], "{name}");
            let mut out = Vec::new();
            image.copy(&files[0], &mut out).unwrap();
            assert_eq!(out.len(), SECTOR + 3);
            assert!(out[..SECTOR].iter().all(|&b| b == 7));
            assert_eq!(
                &out[SECTOR..],
                b"end",
                "{name}: it runs on into the next sector"
            );
            out.clear();
            image.copy(&files[1], &mut out).unwrap();
            assert_eq!(out, b"music");
        }
    }

    #[test]
    fn an_image_with_joliets_names_lists_them_case_and_all() {
        let mut sectors = image_sectors();
        let ucs2 =
            |name: &str| -> Vec<u8> { name.encode_utf16().flat_map(u16::to_be_bytes).collect() };
        let joliet_root = 23;
        let mut put = |sector: usize, at: usize, bytes: &[u8]| {
            let at = sector * SECTOR + at;
            sectors[at..at + bytes.len()].copy_from_slice(bytes);
        };
        put(17, 0, b"\x02CD001");
        put(17, 88, b"%/E");
        put(17, 156, &record(b"\0", joliet_root, SECTOR as u32, true));
        put(
            joliet_root as usize,
            0,
            &[
                record(b"\0", joliet_root, SECTOR as u32, true),
                record(b"\x01", joliet_root, SECTOR as u32, true),
                record(&ucs2("music.bag;1"), 21, 5, false),
            ]
            .concat(),
        );
        let image = Image::open(&written("joliet.iso", &sectors)).unwrap();
        let files = image.files();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "music.bag");
        let mut out = Vec::new();
        image.copy(&files[0], &mut out).unwrap();
        assert_eq!(out, b"music");
    }

    #[test]
    fn what_is_no_disc_image_is_not_opened() {
        assert!(Image::open(&written("notes.txt", &[b'x'; SECTOR * 20])).is_none());
        assert!(Image::open(&written("short.iso", b"CD001")).is_none());
    }
}
