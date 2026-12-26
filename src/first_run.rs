//! The screen the game opens on when it finds no first disc: it lists the game's discs and
//! their images it can see, mounted or lying in the user's usual folders, takes a path typed
//! in for others, and imports those picked into the game's discs folder, so that from then on
//! none need be there.

use crate::import::{self, Source};
use crate::menu::{self, FirstRunLayout};
use crate::platform::{Event, Key};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// The user's folders looked in for the discs' images, under the home folder, one folder down
/// too: the images often come in a folder of their own.
const LOOKED_IN: [&str; 6] = ["", "Downloads", "Desktop", "Documents", "Movies", "Games"];
/// What an image's name ends with, to open only those to look in.
const IMAGE_ENDS: [&str; 4] = ["iso", "bin", "mdf", "img"];

/// A disc the screen lists, and whether it is picked to be imported.
pub struct Found {
    pub source: Source,
    pub picked: bool,
}

/// How far an import has got, as its thread tells it: bytes done, of all, and the file on.
type Told = Arc<Mutex<(u64, u64, String)>>;

/// What the screen is doing.
pub enum Stage {
    /// Waiting for the discs to be picked; what went wrong last, if anything.
    Choosing(Option<String>),
    /// Copying the discs picked.
    Importing {
        told: Told,
        thread: JoinHandle<std::io::Result<Vec<PathBuf>>>,
    },
    /// All of it is in.
    Done,
}

pub struct FirstRun {
    pub width: f32,
    pub height: f32,
    mouse: (f32, f32),
    pub found: Vec<Found>,
    /// A path being typed, to look for discs at.
    pub typed: String,
    pub stage: Stage,
    pub quit: bool,
    /// Where the discs go.
    into: PathBuf,
}

impl FirstRun {
    /// The screen, with the discs found mounted or in the user's folders listed, all picked.
    pub fn new(width: f32, height: f32, into: PathBuf) -> Self {
        let found = look_around()
            .into_iter()
            .map(|source| Found {
                source,
                picked: true,
            })
            .collect();
        FirstRun {
            width,
            height,
            mouse: (0.0, 0.0),
            found,
            typed: String::new(),
            stage: Stage::Choosing(None),
            quit: false,
            into,
        }
    }

    pub fn layout(&self) -> FirstRunLayout {
        menu::first_run_layout(self.width, self.height, self.found.len())
    }

    /// Whether what is picked has the first disc, without which nothing can be imported.
    pub fn can_import(&self) -> bool {
        matches!(self.stage, Stage::Choosing(_))
            && self.found.iter().any(|f| f.picked && f.source.installs())
    }

    /// How far the import is: done of all, and the file on.
    pub fn progress(&self) -> Option<(u64, u64, String)> {
        match &self.stage {
            Stage::Importing { told, .. } => told.lock().ok().map(|told| told.clone()),
            _ => None,
        }
    }

    /// Whether the mouse is over this box.
    pub fn hovered(&self, (x, y, w, h): (f32, f32, f32, f32)) -> bool {
        let (mx, my) = self.mouse;
        mx >= x && mx < x + w && my >= y && my < y + h
    }

    pub fn handle(&mut self, event: Event) {
        match event {
            Event::Quit => self.quit = true,
            Event::Resize(width, height) => {
                (self.width, self.height) = (width as f32, height as f32)
            }
            Event::MouseMove(x, y) => self.mouse = (x, y),
            Event::MouseUp => self.click(),
            Event::KeyDown(key) => self.key(key),
            _ => {}
        }
    }

    fn click(&mut self) {
        let layout = self.layout();
        if self.hovered(layout.quit) {
            self.quit = true;
        }
        if !matches!(self.stage, Stage::Choosing(_)) {
            return;
        }
        if self.hovered(layout.import) && self.can_import() {
            self.start();
        }
        let hit = layout.rows.iter().position(|&row| self.hovered(row));
        if let Some(found) = hit.and_then(|row| self.found.get_mut(row)) {
            found.picked = !found.picked;
        }
    }

    fn key(&mut self, key: Key) {
        if !matches!(self.stage, Stage::Choosing(_)) {
            return;
        }
        match key {
            Key::Char(c) => self.typed.push(c),
            Key::Backspace => {
                self.typed.pop();
            }
            Key::Enter => self.look_at_typed(),
            Key::Escape => self.quit = true,
            _ => {}
        }
    }

    /// Lists the discs at the path typed, picked, if it has any; else tells it has none.
    fn look_at_typed(&mut self) {
        let path = home_expanded(self.typed.trim());
        let found: Vec<Source> = import::sources_in(&path)
            .into_iter()
            .filter(Source::is_the_games)
            .collect();
        if found.is_empty() {
            let told = format!("No disc of the game at {}", path.display());
            self.stage = Stage::Choosing(Some(told));
            return;
        }
        for source in found {
            self.found.retain(|f| f.source.path() != source.path());
            self.found.push(Found {
                source,
                picked: true,
            });
        }
        self.typed.clear();
        self.stage = Stage::Choosing(None);
    }

    /// Imports the discs picked on a thread of its own; those not picked stay listed.
    fn start(&mut self) {
        let (picked, left): (Vec<Found>, Vec<Found>) = std::mem::take(&mut self.found)
            .into_iter()
            .partition(|f| f.picked);
        self.found = left;
        let sources: Vec<Source> = picked.into_iter().map(|f| f.source).collect();
        let told: Told = Arc::default();
        let into = self.into.clone();
        let telling = Arc::clone(&told);
        let thread = std::thread::spawn(move || {
            import::import(&sources, &into, |progress| {
                if let Ok(mut told) = telling.lock() {
                    *told = (progress.done, progress.total, progress.file.to_string());
                }
            })
        });
        self.stage = Stage::Importing { told, thread };
    }

    /// Takes the import's end once its thread has finished.
    pub fn update(&mut self) {
        let finished =
            matches!(&self.stage, Stage::Importing { thread, .. } if thread.is_finished());
        if !finished {
            return;
        }
        let Stage::Importing { thread, .. } = std::mem::replace(&mut self.stage, Stage::Done)
        else {
            return;
        };
        let ended = thread
            .join()
            .unwrap_or_else(|_| Err(std::io::Error::other("it failed")));
        self.stage = match ended {
            Ok(_)
                if crate::discs::discs_in(&self.into)
                    .iter()
                    .any(|d| crate::discs::installs(d)) =>
            {
                Stage::Done
            }
            Ok(_) => Stage::Choosing(Some("The first disc did not come in whole".into())),
            Err(error) => {
                self.found = look_around()
                    .into_iter()
                    .map(|source| Found {
                        source,
                        picked: true,
                    })
                    .collect();
                Stage::Choosing(Some(format!("The import stopped: {error}")))
            }
        };
    }

    pub fn is_done(&self) -> bool {
        matches!(self.stage, Stage::Done)
    }
}

/// The game's discs to be seen: those mounted, then the images and disc folders in the user's
/// usual folders; each disc once, by its name, the first found of it.
fn look_around() -> Vec<Source> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let mounted = crate::platform::mounted_volumes()
        .into_iter()
        .filter(|volume| crate::discs::is_disc(volume))
        .map(Source::Folder);
    let folders: Vec<PathBuf> = home
        .iter()
        .flat_map(|home| LOOKED_IN.iter().map(move |name| home.join(name)))
        .collect();
    let lying: Vec<Source> = folders
        .iter()
        .flat_map(|folder| lying_in(folder, 1))
        .collect();
    let mut names = Vec::new();
    let mut found: Vec<Source> = mounted
        .chain(lying)
        .filter(|source| {
            let name = source.name();
            let new = !names.contains(&name);
            names.push(name);
            new
        })
        .collect();
    found.sort_by_key(Source::name);
    found
}

/// The game's discs lying in a folder, as images or disc folders, and in the folders in it
/// this many down.
fn lying_in(folder: &Path, down: usize) -> Vec<Source> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    let mut found = Vec::new();
    for path in paths {
        let image = path.extension().is_some_and(|end| {
            IMAGE_ENDS
                .iter()
                .any(|known| end.eq_ignore_ascii_case(known))
        });
        if path.is_dir() {
            if crate::discs::is_disc(&path) {
                found.push(Source::Folder(path));
            } else if down > 0 {
                found.extend(lying_in(&path, down - 1));
            }
        } else if image {
            found.extend(
                import::sources_in(&path)
                    .into_iter()
                    .filter(Source::is_the_games),
            );
        }
    }
    found
}

/// A path typed with `~` for the home folder.
fn home_expanded(typed: &str) -> PathBuf {
    match (typed.strip_prefix('~'), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest.trim_start_matches('/')),
        _ => PathBuf::from(typed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("oe-first-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A first disc's folder, with what the game reads of it.
    fn first_disc(at: &Path) -> PathBuf {
        let disc = at.join("EMPEROR1");
        std::fs::create_dir_all(disc.join("INSTALL/DATA")).unwrap();
        std::fs::write(disc.join("INSTALL/Game1.cab"), b"cabinet").unwrap();
        disc
    }

    fn screen(into: &Path) -> FirstRun {
        let mut screen = FirstRun::new(1920.0, 1080.0, into.to_path_buf());
        screen.found.clear();
        screen
    }

    fn click(screen: &mut FirstRun, (x, y, w, h): (f32, f32, f32, f32)) {
        screen.handle(Event::MouseMove(x + w / 2.0, y + h / 2.0));
        screen.handle(Event::MouseUp);
    }

    #[test]
    fn a_path_typed_in_lists_its_discs_and_importing_them_brings_the_first_in() {
        let from = folder("from");
        let into = folder("into");
        first_disc(&from);
        let mut screen = screen(&into);
        assert!(!screen.can_import(), "nothing to import yet");
        for c in from.display().to_string().chars() {
            screen.handle(Event::KeyDown(Key::Char(c)));
        }
        screen.handle(Event::KeyDown(Key::Enter));
        assert_eq!(screen.found.len(), 1);
        assert!(screen.typed.is_empty());
        // Unpicked, it is not imported; picked again, it is.
        let row = screen.layout().rows[0];
        click(&mut screen, row);
        assert!(!screen.can_import());
        click(&mut screen, row);
        assert!(screen.can_import());
        let import = screen.layout().import;
        click(&mut screen, import);
        while !screen.is_done() {
            assert!(
                matches!(screen.stage, Stage::Importing { .. }),
                "no failure"
            );
            screen.update();
        }
        assert!(into.join("EMPEROR1/INSTALL/Game1.cab").is_file());
    }

    #[test]
    fn a_path_with_no_disc_is_told_and_escape_quits() {
        let mut screen = screen(&folder("none"));
        for c in "/nowhere".chars() {
            screen.handle(Event::KeyDown(Key::Char(c)));
        }
        screen.handle(Event::KeyDown(Key::Enter));
        assert!(matches!(&screen.stage, Stage::Choosing(Some(told)) if told.contains("/nowhere")));
        screen.handle(Event::KeyDown(Key::Escape));
        assert!(screen.quit);
    }

    #[test]
    fn images_lying_in_a_folder_of_their_own_are_found() {
        let home = folder("home");
        let images = home.join("Emperor - Battle for Dune");
        std::fs::create_dir_all(&images).unwrap();
        std::fs::write(
            images.join("2. ATREIDES.iso"),
            crate::iso::tests::image_sectors(),
        )
        .unwrap();
        std::fs::write(images.join("notes.iso"), b"no image").unwrap();
        first_disc(&home);
        let found = lying_in(&home, 1);
        let names: Vec<String> = found.iter().map(Source::name).collect();
        assert_eq!(names, ["EMPEROR1", "EMPEROR2"]);
    }
}
