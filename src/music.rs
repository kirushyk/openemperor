//! The music on the game's disc: tracks packed one after another into a `.bag` file, behind an
//! index that starts with "GABA". The disc's other sounds are kept in bags too.

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;

/// Only tracks lasting longer than this, in seconds, play in battle, which leaves out the short
/// pieces for the menus and the score.
pub const LEAST_BATTLE_SECONDS: f32 = 60.0;

const MAGIC: &[u8; 4] = b"GABA";
/// The index's head: the magic, its version, how many tracks, and how long each entry is.
const HEAD: usize = 16;
/// How much of an entry its name takes, and where its offset, size, rate, format and block
/// follow.
const NAME: usize = 32;
const LEAST_ENTRY: usize = NAME + 20;
/// More tracks than this means it is not an index at all.
const MOST_TRACKS: usize = 4096;

/// Where one track lies in the bag, in bytes from its start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    pub name: String,
    pub offset: u32,
    pub size: u32,
    /// Samples a second.
    pub rate: u32,
    /// How its sound is kept: `Track::STEREO` and the others.
    pub format: u32,
    /// How many bytes each block of a packed sound takes.
    pub block: u32,
}

impl Track {
    /// What its format marks.
    pub const STEREO: u32 = 1;
    pub const SIXTEEN_BITS: u32 = 4;
    /// Packed four bits to a sample, as IMA ADPCM.
    pub const PACKED: u32 = 8;
    /// Kept as MP3, its first frame's head in place of a block's size: most of the
    /// Mentat's lines on the house discs are.
    pub const MP3: u32 = 32;

    /// Where FFmpeg finds this track inside the bag at `bag`.
    pub fn location(&self, bag: &Path) -> String {
        let end = u64::from(self.offset) + u64::from(self.size);
        format!(
            "subfile,,start,{},end,{end},,:{}",
            self.offset,
            bag.display()
        )
    }
}

/// Every track in the bag at `path`, if it is there and is a bag.
pub fn list(path: &Path) -> Option<Vec<Track>> {
    let mut file = File::open(path).ok()?;
    let mut head = [0; HEAD];
    file.read_exact(&mut head).ok()?;
    let (count, entry) = size_of_index(&head)?;
    let mut index = head.to_vec();
    index.resize(HEAD + count * entry, 0);
    file.read_exact(&mut index[HEAD..]).ok()?;
    tracks(&index)
}

/// How long decoded sound lasts, in seconds.
pub fn seconds(sound: &[f32]) -> f32 {
    sound.len() as f32 / (crate::video::SOUND_RATE * crate::video::SOUND_CHANNELS) as f32
}

/// Whether the next track is due: none has played yet, the one playing has had its time, or
/// it has stopped sooner, as it may over the machine's sleep, which the clock does not count.
pub fn next_due(ends: Option<std::time::Instant>, now: std::time::Instant, playing: bool) -> bool {
    ends.is_none_or(|ends| now >= ends) || !playing
}

/// The battle music of the bags at these paths, every disc's that is mounted: their tracks
/// longer than `LEAST_BATTLE_SECONDS`, bag after bag in each one's order and round again, each
/// decoded on a thread of its own before it is wanted. Nothing comes if no track is long
/// enough.
pub fn battle_tracks(bags: &[std::path::PathBuf]) -> Receiver<Vec<f32>> {
    let located: Vec<(Track, std::path::PathBuf)> = bags
        .iter()
        .flat_map(|bag| {
            let tracks = list(bag).unwrap_or_default();
            tracks.into_iter().map(move |track| (track, bag.clone()))
        })
        .collect();
    let tracks = located.iter().map(|(track, _)| track.clone()).collect();
    round_robin(
        tracks,
        move |track| {
            let bag = located
                .iter()
                .find(|(of, _)| of == track)
                .map(|(_, bag)| bag);
            bag.map_or_else(Vec::new, |bag| {
                crate::video::decode_sound(&track.location(bag))
            })
        },
        |sound| seconds(sound) > LEAST_BATTLE_SECONDS,
    )
}

/// What the menus' music is called in a bag: the main disc's `IN_Menu`, a house disc's
/// `AT_Menu1` and so on.
const MENU: &str = "_Menu";

/// The menus' music of the bags at these paths, every disc's that is mounted: each one's
/// pieces for the menus, bag after bag and round again, each decoded on a thread of its own
/// before it is wanted.
pub fn menu_tracks(bags: &[std::path::PathBuf]) -> Receiver<Vec<f32>> {
    let located: Vec<(Track, std::path::PathBuf)> = bags
        .iter()
        .flat_map(|bag| {
            let tracks = list(bag).unwrap_or_default();
            tracks
                .into_iter()
                .filter(|track| track.name.contains(MENU))
                .map(move |track| (track, bag.clone()))
        })
        .collect();
    let tracks = located.iter().map(|(track, _)| track.clone()).collect();
    round_robin(
        tracks,
        move |track| {
            let bag = located
                .iter()
                .find(|(of, _)| of == track)
                .map(|(_, bag)| bag);
            bag.map_or_else(Vec::new, |bag| {
                crate::video::decode_sound(&track.location(bag))
            })
        },
        |sound| !sound.is_empty(),
    )
}

/// Decodes the tracks in turn, over and over, and sends on those that `long` keeps. A track
/// it leaves out once is not decoded again, and the thread ends when none is kept or nobody
/// is receiving.
fn round_robin<S: Send + 'static>(
    tracks: Vec<Track>,
    decode: impl Fn(&Track) -> S + Send + 'static,
    long: impl Fn(&S) -> bool + Send + 'static,
) -> Receiver<S> {
    // Sending waits until the track before is taken, so at most one is held decoded ahead.
    let (send, receive) = mpsc::sync_channel(0);
    thread::spawn(move || {
        let mut kept = vec![true; tracks.len()];
        while kept.contains(&true) {
            for (track, kept) in tracks.iter().zip(&mut kept) {
                if !*kept {
                    continue;
                }
                let sound = decode(track);
                *kept = long(&sound);
                if *kept && send.send(sound).is_err() {
                    return;
                }
            }
        }
    });
    receive
}

/// How many tracks the index holds and how long each entry is, from its head.
fn size_of_index(head: &[u8]) -> Option<(usize, usize)> {
    if head.get(..4)? != MAGIC {
        return None;
    }
    let count = word(head, 8)? as usize;
    let entry = word(head, 12)? as usize;
    (count <= MOST_TRACKS && entry >= LEAST_ENTRY).then_some((count, entry))
}

/// Every track an index lists.
fn tracks(index: &[u8]) -> Option<Vec<Track>> {
    let (count, entry) = size_of_index(index)?;
    (0..count)
        .map(|i| {
            let at = HEAD + i * entry;
            let name = index.get(at..at + NAME)?;
            let name = &name[..name.iter().position(|&b| b == 0).unwrap_or(NAME)];
            Some(Track {
                name: String::from_utf8_lossy(name).into_owned(),
                offset: word(index, at + NAME)?,
                size: word(index, at + NAME + 4)?,
                rate: word(index, at + NAME + 8)?,
                format: word(index, at + NAME + 12)?,
                block: word(index, at + NAME + 16)?,
            })
        })
        .collect()
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_next_track_comes_when_one_has_had_its_time_or_stopped_sooner() {
        use std::time::{Duration, Instant};
        let now = Instant::now();
        assert!(super::next_due(None, now, false), "the first");
        let ends = Some(now + Duration::from_secs(120));
        assert!(!super::next_due(ends, now, true), "still playing");
        assert!(super::next_due(ends, now, false), "stopped over a sleep");
        assert!(super::next_due(ends, now + Duration::from_secs(121), true));
    }

    use super::*;

    fn entry(name: &str, offset: u32, size: u32) -> Vec<u8> {
        let mut bytes = vec![0; 64];
        bytes[..name.len()].copy_from_slice(name.as_bytes());
        bytes[32..36].copy_from_slice(&offset.to_le_bytes());
        bytes[36..40].copy_from_slice(&size.to_le_bytes());
        bytes
    }

    fn index(entries: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        for number in [4, entries.len() as u32, 64] {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend(entries.concat());
        bytes
    }

    #[test]
    fn a_bag_lists_its_tracks_by_name_with_where_they_lie() {
        let bag = index(&[
            entry("IN_Menu", 528, 512_000),
            entry("IN_Score", 512_528, 9),
        ]);
        let found = tracks(&bag).unwrap();
        assert_eq!(
            found,
            [
                Track {
                    name: "IN_Menu".into(),
                    offset: 528,
                    size: 512_000,
                    rate: 0,
                    format: 0,
                    block: 0,
                },
                Track {
                    name: "IN_Score".into(),
                    offset: 512_528,
                    size: 9,
                    rate: 0,
                    format: 0,
                    block: 0,
                },
            ]
        );
        assert_eq!(
            found[0].location(Path::new("/disc/music.bag")),
            "subfile,,start,528,end,512528,,:/disc/music.bag"
        );
    }

    #[test]
    fn the_menus_music_of_every_mounted_disc_plays_in_turn() {
        let discs = [
            Path::new("/Volumes/EMPEROR1"),
            Path::new("/Volumes/EMPEROR2"),
        ];
        if !discs.iter().all(|disc| disc.exists()) {
            return;
        }
        let bags = crate::discs::music_bags(&discs.map(Path::to_path_buf));
        let tracks = menu_tracks(&bags);
        let lasting = |sound: Vec<f32>| sound.len() as f32 / (crate::video::SOUND_RATE * 2) as f32;
        let first = lasting(tracks.recv().unwrap());
        assert!(
            (first - 32.0).abs() < 0.5,
            "the main disc's IN_Menu: {first} seconds"
        );
        let second = lasting(tracks.recv().unwrap());
        assert!(
            (second - 41.0).abs() < 1.5,
            "the Atreides disc's AT_Menu1: {second}"
        );
    }

    #[test]
    fn battle_music_plays_only_the_long_tracks_round_and_round() {
        let lengths = [
            ("IN_Menu", 32.0),
            ("War", 274.0),
            ("Sting", 60.0),
            ("Worm", 61.0),
        ];
        let tracks = lengths
            .iter()
            .map(|&(name, _)| Track {
                name: name.into(),
                offset: 0,
                size: 0,
                rate: 0,
                format: 0,
                block: 0,
            })
            .collect();
        let played = round_robin(
            tracks,
            move |track| {
                lengths
                    .iter()
                    .find(|(name, _)| *name == track.name)
                    .copied()
            },
            |found| found.is_some_and(|(_, seconds)| seconds > LEAST_BATTLE_SECONDS),
        );
        let names: Vec<_> = played
            .iter()
            .take(5)
            .map(|found| found.unwrap().0)
            .collect();
        assert_eq!(names, ["War", "Worm", "War", "Worm", "War"]);
    }

    #[test]
    fn battle_music_ends_when_no_track_is_long_enough() {
        let short = Track {
            name: "IN_Menu".into(),
            offset: 0,
            size: 0,
            rate: 0,
            format: 0,
            block: 0,
        };
        let played = round_robin(vec![short], |_| 32.0, |&s| s > LEAST_BATTLE_SECONDS);
        assert!(played.recv().is_err());
    }

    #[test]
    fn what_is_not_a_bag_or_is_cut_short_lists_nothing() {
        assert_eq!(tracks(b"RIFF....WAVEfmt "), None);
        let mut bag = index(&[entry("IN_Menu", 528, 512_000)]);
        bag.truncate(40);
        assert_eq!(tracks(&bag), None);
    }
}
