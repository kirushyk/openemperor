#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod archive;
mod battlefield;
mod campaign;
mod deflate;
mod discs;
mod first_run;
mod fog;
mod font;
mod game;
mod hud;
mod import;
mod inflate;
mod iso;
mod maps;
mod menu;
mod mission;
#[cfg(target_os = "macos")]
mod music;
mod needed;
mod net;
mod original_ai;
mod platform;
mod render;
mod rules;
mod save;
#[cfg(target_os = "macos")]
mod sounds;
mod strategy;
mod tok;
mod units;
mod vector;
#[cfg(target_os = "macos")]
mod video;
mod weapons;
mod xbf;

use std::path::Path;
use std::thread::JoinHandle;
use std::time::Instant;

/// The intro movie on the disc that installs the game.
const INTRO_MOVIE: &str = "INSTALL/DATA/MOVIES/LEGALS.BIK";
/// Where the first disc keeps the movies installed with the game.
#[cfg(target_os = "macos")]
const MOVIES: &str = "INSTALL/DATA/MOVIES";
/// The movie on the disc that plays when a faction is picked for the campaign, before the
/// player is asked to play for it.
fn faction_movie(faction: game::Faction) -> &'static str {
    match faction {
        game::Faction::Atreides => "INSTALL/DATA/MOVIES/I00_F03E.BIK",
        game::Faction::Harkonnen => "INSTALL/DATA/MOVIES/I00_F04E.BIK",
        game::Faction::Ordos => "INSTALL/DATA/MOVIES/I00_F05E.BIK",
    }
}
/// The movie a house's campaign opens with, on the house's disc: the original's `Phase0a`.
#[cfg(target_os = "macos")]
fn opening_movie(house: game::Faction) -> &'static str {
    match house {
        game::Faction::Atreides => "A00_F00E.BIK",
        game::Faction::Ordos => "O00_F00E.BIK",
        game::Faction::Harkonnen => "H01_F00E.BIK",
    }
}

/// What `--help` prints.
const USAGE: &str = "\
Usage: openemperor [OPTIONS] [MOVIE]

Plays Emperor: Battle for Dune with the original game's data, read off its discs: those
imported with --import, else those mounted, discs or their images. The first, which installs
it, has to be there with all it holds: without it the game says what is missing and does not
start. The second to the fourth add each house's movies, music and speech.

Arguments:
  [MOVIE]            A movie to play in place of the disc's intro

Options:
  --import <PATH>    Copy what the game reads of the discs at a path into its own folder,
                     so that none need be mounted: a disc's folder, a disc's image (.iso,
                     .bin), or a folder of them; given again for each other path; then quit
  --data <PATH>      Read the discs in this folder, or the disc it is, before any other
  --campaign-maps    List the campaign's maps among the skirmish's
  --mission <NAME>   Go straight into a campaign territory's battle, by its script's name
                     on the disc (ATP1M7FR: Atreides, phase 1, attack (M) or defence (D),
                     territory 7, with the Fremen)
                     or a Heighliner's, as AtreidesHeighlinerMission
  --missions         List the battles --mission can go into, and quit
  --try-missions <HOUSE>
                     Fight each of a house's battles on the disc without a window: its
                     script run for three minutes, then its enemies wiped out; tell
                     whether each was won, and quit
  --try-campaign <HOUSE>
                     Play a house's campaign through without a window, each battle fought
                     as --try-missions fights it, once taking a jump point when it may
                     and twice only once nothing else is left, the first or the last,
                     and the Harkonnen civil war on each side; tell each
                     battle and the movies after it, whether the campaign was won, and
                     quit
  --original-ai      Start with the computer playing as the original's own opponent does,
                     not as ours; Options' Game tab switches between them
  --large-windtraps  Let the large windtrap be built, which the original's rules leave out
  --smelters         Let the smelter be built, which the original's rules leave out; it
                     only stands and uses power, as the rules give it no work
  -h, --help         Print this help and quit
";

/// What the command line asks for.
#[derive(Debug, Default, PartialEq)]
struct Options {
    help: bool,
    campaign_maps: bool,
    list_missions: bool,
    try_missions: Option<String>,
    try_campaign: Option<String>,
    original_ai: bool,
    large_windtraps: bool,
    smelters: bool,
    mission: Option<String>,
    movie: Option<std::path::PathBuf>,
    import: Vec<std::path::PathBuf>,
    data: Option<std::path::PathBuf>,
}

impl Options {
    fn parse(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Self, String> {
        let mut options = Options::default();
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("-h" | "--help") => options.help = true,
                Some("--campaign-maps") => options.campaign_maps = true,
                Some("--missions") => options.list_missions = true,
                Some("--try-missions") => {
                    let house = args.next().ok_or("--try-missions needs a house")?;
                    options.try_missions = Some(house.to_string_lossy().into_owned());
                }
                Some("--try-campaign") => {
                    let house = args.next().ok_or("--try-campaign needs a house")?;
                    options.try_campaign = Some(house.to_string_lossy().into_owned());
                }
                Some("--original-ai") => options.original_ai = true,
                Some("--large-windtraps") => options.large_windtraps = true,
                Some("--smelters") => options.smelters = true,
                Some("--import") => {
                    let path = args.next().ok_or("--import needs a path")?;
                    options.import.push(path.into());
                }
                Some("--data") => {
                    let path = args.next().ok_or("--data needs a path")?;
                    options.data = Some(path.into());
                }
                Some("--mission") => {
                    let name = args.next().ok_or("--mission needs a mission's name")?;
                    options.mission = Some(name.to_string_lossy().into_owned());
                }
                Some(other) if other.starts_with('-') => {
                    return Err(format!("Unknown option {other}; see --help"));
                }
                _ => options.movie = Some(arg.into()),
            }
        }
        Ok(options)
    }
}

/// Prints the battles `--mission` can go into: each script's name, and what it is.
fn list_missions() {
    let names = campaign::mission_names();
    // Quoted where it has spaces, as a shell wants it given.
    let shown = |name: &str| {
        if name.contains(' ') {
            format!("\"{name}\"")
        } else {
            name.to_string()
        }
    };
    let width = names
        .iter()
        .map(|name| shown(name).len())
        .max()
        .unwrap_or(0);
    for name in names {
        if let Some((house, phase, mission)) = campaign::named_mission(name) {
            let title = campaign::Campaign::new(house, 1).title(mission);
            let name = shown(name);
            println!("{name:<width$}  {}, phase {phase}: {title}", house.label());
        }
    }
}

/// Fights each battle on the disc of the house whose name has `house` in it, without a
/// window: in, its script run for three minutes of battle, then every enemy wiped out until
/// none comes back. Prints how each went; whether every one was won.
/// Steps a battle without a window are fought in, and how long its script is let run.
const TRY_STEP: f32 = 1.0 / units::UPDATES_PER_SECOND;
const TRY_SCRIPT_SECONDS: f32 = 180.0;

/// Fights the battle a game has gone into without a window: its script run for three minutes,
/// then its enemies wiped out. Whether it was won, and how.
fn fight_out(game: &mut game::Game) -> (bool, String) {
    let mut waited = 0.0;
    while game.screen != game::Screen::InGame && waited < 30.0 {
        game.update(TRY_STEP);
        waited += TRY_STEP;
    }
    let mut seconds = 0.0;
    while game.outcome.is_none() && seconds < TRY_SCRIPT_SECONDS {
        game.update(TRY_STEP);
        seconds += TRY_STEP;
    }
    let by_itself = game.outcome;
    for _ in 0..100 {
        if game.outcome.is_some() {
            break;
        }
        for unit in &mut game.units {
            if units::are_enemies(&game.teams, 0, unit.owner) {
                unit.alive = false;
            }
        }
        game.update(TRY_STEP);
    }
    let won = game.outcome == Some(game::Outcome::Victory);
    let how = match by_itself {
        Some(outcome) => format!("{outcome:?} by itself after {seconds:.0} s"),
        None => format!("{:?} once its enemies were gone", game.outcome),
    };
    (won, how)
}

/// Fights each of a house's battles on the disc without a window, and tells whether each
/// was won. Whether all were.
fn try_missions(house: &str, original_ai: bool) -> bool {
    let house = house.to_lowercase();
    let mut all_won = true;
    for name in campaign::mission_names() {
        let Some((of, _, _)) = campaign::named_mission(name) else {
            continue;
        };
        if !of.label().to_lowercase().contains(&house) {
            continue;
        }
        let mut game = game::Game::new(1024.0, 768.0).with_start_seed(1);
        game.settings.original_opponent = original_ai;
        game.play_mission(name);
        let (won, how) = fight_out(&mut game);
        all_won &= won;
        println!("{}  {name}: {how}", if won { "won " } else { "LOST" });
    }
    all_won
}

/// How a run through a campaign picks the territory it attacks next.
#[derive(Clone, Copy, Debug)]
enum Route {
    /// A jump point the moment one is offered.
    Jumping,
    /// Anything but a jump point while there is anything else, then the first jump point, or
    /// the last: each goes for another house's homeworld.
    LongWay,
    LongWayToTheLast,
}

/// Plays a house's campaign through without a window, each battle as `fight_out` fights it,
/// on each route, and the Harkonnen civil war on each side. Tells each battle, the movies
/// after it and how the campaign ended; whether it was won every time.
fn try_campaign(house: &str, original_ai: bool) -> bool {
    use campaign::{Campaign, Mission, Next, Side};
    /// More battles than any campaign takes: past these it is stuck.
    const MOST_BATTLES: usize = 300;
    let house = house.to_lowercase();
    let Some(of) = [
        game::Faction::Atreides,
        game::Faction::Harkonnen,
        game::Faction::Ordos,
    ]
    .into_iter()
    .find(|of| of.label().to_lowercase().contains(&house)) else {
        eprintln!("No house called {house}");
        return false;
    };
    let sides = match of {
        game::Faction::Harkonnen => vec![Side::Copec, Side::Gunseng],
        _ => vec![Side::Copec],
    };
    let mut all_won = true;
    let routes = sides.into_iter().flat_map(|side| {
        [Route::Jumping, Route::LongWay, Route::LongWayToTheLast].map(|route| (side, route))
    });
    for (side, route) in routes {
        let mut game = game::Game::new(1024.0, 768.0).with_start_seed(1);
        game.settings.original_opponent = original_ai;
        game.campaign = Some(Campaign::new(of, 1));
        let mut battles = 0;
        let end = loop {
            let Some(campaign) = game.campaign.as_mut() else {
                break None;
            };
            let mission = match campaign.next() {
                Next::Fight(mission) => mission,
                Next::Defend(at, by) => Mission::Defend(at, by),
                Next::Pick => {
                    let targets = campaign.targets();
                    let jump = matches!(route, Route::Jumping);
                    let at = targets
                        .iter()
                        .copied()
                        .find(|&at| campaign.is_jump_point(at) == jump);
                    let otherwise = match route {
                        Route::LongWayToTheLast => targets.last(),
                        _ => targets.first(),
                    };
                    match at.or(otherwise.copied()).and_then(|at| campaign.attack(at)) {
                        Some(mission) => mission,
                        None => break Some(Next::Pick),
                    }
                }
                Next::Side => {
                    campaign.take_side(side);
                    continue;
                }
                end @ (Next::Won | Next::Lost) => break Some(end),
            };
            if battles == MOST_BATTLES {
                break None;
            }
            battles += 1;
            let phase = campaign.phase;
            game.fight_in_campaign(mission);
            let (won, how) = fight_out(&mut game);
            println!(
                "{}  phase {phase} {mission:?}: {how}",
                if won { "won " } else { "LOST" }
            );
            if let Some(campaign) = game.campaign.as_mut() {
                campaign.finish(mission, won);
                let movies = campaign.interlude(phase);
                if !movies.is_empty() {
                    println!("      movies: {}", movies.join(", "));
                }
            }
        };
        let won = end == Some(Next::Won);
        all_won &= won;
        println!("{of:?} ({side:?} in a civil war, {route:?}): {end:?} after {battles} battles");
    }
    all_won
}

/// Everything the game cannot go on without off the disc that installs it, which its own lists
/// of what there is name: those must be read first.
fn needed() -> Vec<needed::Needed> {
    let movies = [
        INTRO_MOVIE,
        faction_movie(game::Faction::Atreides),
        faction_movie(game::Faction::Harkonnen),
        faction_movie(game::Faction::Ordos),
        discs::SHARED_MUSIC,
    ];
    let mut needed: Vec<needed::Needed> = movies
        .into_iter()
        .map(|name| (needed::Source::Disc, name.to_string()))
        .chain(maps::needed())
        .chain(campaign::needed())
        .chain(render::needed_originals())
        .collect();
    #[cfg(target_os = "macos")]
    needed.extend(sounds::needed());
    needed
}

/// What the disc at `disc` lacks of what the game cannot go on without. Reads the rules and the
/// art off it, or where it has none, those are what it lacks.
fn missing(disc: &Path) -> Vec<String> {
    if rules::load(disc) {
        needed::missing(disc, &needed())
    } else {
        needed::missing(disc, &rules::needed())
    }
}

/// Opens the game's window, with the system's monospace font taken for its console; ends the
/// game if it cannot.
fn open_window() -> (platform::Platform, i32, i32) {
    let opened = match platform::Platform::new(render::TITLE) {
        Ok(opened) => opened,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    };
    if let Some(font) = platform::system_mono_letters(render::CONSOLE_LETTER_CELL) {
        render::set_console_font(&font);
    }
    opened
}

/// Shows the screen that imports the discs until they are in, or the player quits; the
/// window's size then, if they are in.
fn first_run(platform: &mut platform::Platform, width: i32, height: i32) -> Option<(i32, i32)> {
    /// How long each frame of it waits, as it has nothing to keep moving.
    const FRAME: std::time::Duration = std::time::Duration::from_millis(15);
    let into = platform::discs_folder()?;
    platform.set_pictures(&render::pictures(0), render::PICTURE_SIDE as u32);
    let mut screen = first_run::FirstRun::new(width as f32, height as f32, into);
    while !screen.quit {
        while let Some(event) = platform.poll_event() {
            screen.handle(event);
        }
        screen.update();
        if screen.is_done() {
            return Some((screen.width as i32, screen.height as i32));
        }
        platform.draw(&render::build_first_run_frame(&screen), render::CLEAR);
        std::thread::sleep(FRAME);
    }
    None
}

/// Imports the discs at these paths into the game's discs folder, telling how far it has got
/// and then what of the game's data is still missing. Whether all the first disc's is there.
fn import_discs(paths: &[std::path::PathBuf]) -> bool {
    let sources: Vec<import::Source> = paths.iter().flat_map(|p| import::sources_in(p)).collect();
    if sources.is_empty() {
        eprintln!("No disc of the game, nor an image of one, at {paths:?}");
        return false;
    }
    let Some(into) = platform::discs_folder() else {
        eprintln!("There is no folder to import the discs into");
        return false;
    };
    for source in &sources {
        println!("Importing {}", source.path().display());
    }
    let mut shown = None;
    let imported = import::import(&sources, &into, |progress| {
        let percent = (progress.done * 100)
            .checked_div(progress.total)
            .unwrap_or(100);
        if shown != Some(percent) {
            shown = Some(percent);
            print!("\r{percent:3}% {:<40}", progress.file);
            let _ = std::io::Write::flush(&mut std::io::stdout());
        }
    });
    println!();
    let folders = match imported {
        Ok(folders) => folders,
        Err(error) => {
            eprintln!("The import stopped: {error}");
            return false;
        }
    };
    for folder in &folders {
        println!("Imported into {}", folder.display());
    }
    let Some(first) = discs::discs_in(&into)
        .into_iter()
        .find(|d| discs::installs(d))
    else {
        eprintln!("{NO_DISC}");
        return false;
    };
    let missing = missing(&first);
    if !missing.is_empty() {
        eprintln!("{}", lacking(&first, &missing));
        return false;
    }
    let houses = discs::discs_in(&into).len() - 1;
    println!(
        "All the game needs is there, with {houses} of the {} house discs",
        discs::DISCS - 1
    );
    true
}

/// Reads the maps and the campaign off the disc, once all the game needs is found on it.
/// What stops the game if it is not, in words for the player.
fn read_disc(disc: &Path, campaign_maps: bool) -> Result<(), String> {
    let lacks = |missing: Vec<String>| match missing.is_empty() {
        true => Ok(()),
        false => Err(lacking(disc, &missing)),
    };
    lacks(missing(disc))?;
    if !rules::is_read() {
        return Err(UNREADABLE.to_string());
    }
    // Neither goes by the other, and each takes a while.
    let (maps, campaign) = std::thread::scope(|scope| {
        let maps = scope.spawn(|| maps::load(disc, campaign_maps));
        let campaign = campaign::load(disc) && original_ai::load(disc);
        (maps.join().unwrap_or(false), campaign)
    });
    if !maps || !campaign {
        return Err(UNREADABLE.to_string());
    }
    let mut missing = maps::missing();
    missing.extend(needed::missing(disc, &render::needed_new_units()));
    lacks(missing)
}

/// What the player is told of files the disc lacks: the first of them by name.
fn lacking(disc: &Path, missing: &[String]) -> String {
    const NAMED: usize = 10;
    let mut message = format!(
        "The game needs the original's data, and the disc at {} lacks:\n",
        disc.display()
    );
    for name in missing.iter().take(NAMED) {
        message += &format!("\n{name}");
    }
    if missing.len() > NAMED {
        message += &format!("\nand {} more", missing.len() - NAMED);
    }
    message
}

/// What the player is told with no disc to read, and with one whose files make no sense.
const NO_DISC: &str = "The game needs the original's data, and Emperor: Battle for Dune's first \
    disc is not there. Mount the disc, or an image of it, or import the discs once with \
    --import and the folder of their images.";
const UNREADABLE: &str = "The game needs the original's data, and some of it on Emperor: Battle \
    for Dune's first disc cannot be read. The disc, or its image, may be damaged.";

/// Ends the game, telling why on the terminal and, if `shown`, in a window of the system's, as
/// a game is seldom started from a terminal.
fn refuse(message: &str, shown: bool) -> ! {
    eprintln!("{message}");
    if shown {
        platform::alert(render::TITLE, message);
    }
    std::process::exit(1);
}

fn main() {
    let options = match Options::parse(std::env::args_os().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    if options.help {
        print!("{USAGE}");
        return;
    }
    if !options.import.is_empty() {
        std::process::exit(i32::from(!import_discs(&options.import)));
    }

    // A different placing of the sides each run; the clock is all that is wanted of it.
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |since| since.subsec_nanos());
    // Whichever of the game's discs are mounted: the one that installs it has what every
    // house shares, the others a house's own music and movies. The maps it has are listed
    // before anything asks for one, the campaign's too if asked.
    let windowed =
        !options.list_missions && options.try_missions.is_none() && options.try_campaign.is_none();
    let mut all_discs = discs::found(options.data.as_deref());
    // With no first disc, the window opens on the screen that imports the discs, and the game
    // goes on in it once they are in.
    let mut window = None;
    if windowed && !all_discs.iter().any(|disc| discs::installs(disc)) {
        let (mut platform, width, height) = open_window();
        let Some((width, height)) = first_run(&mut platform, width, height) else {
            return;
        };
        all_discs = discs::found(options.data.as_deref());
        window = Some((platform, width, height));
    }
    let Some(disc) = all_discs.iter().find(|disc| discs::installs(disc)) else {
        refuse(NO_DISC, windowed);
    };
    if let Err(message) = read_disc(disc, options.campaign_maps) {
        refuse(&message, windowed);
    }
    if options.list_missions {
        list_missions();
        return;
    }
    if let Some(house) = &options.try_missions {
        let all_won = try_missions(house, options.original_ai);
        std::process::exit(i32::from(!all_won));
    }
    if let Some(house) = &options.try_campaign {
        let won = try_campaign(house, options.original_ai);
        std::process::exit(i32::from(!won));
    }
    // Known by the battle it names, so a Heighliner's name may be given without its spaces.
    let on_disc = |name: &str| {
        let battle = campaign::named_mission(name);
        battle.is_some()
            && campaign::mission_names()
                .iter()
                .any(|listed| campaign::named_mission(listed) == battle)
    };
    if let Some(name) = &options.mission
        && !on_disc(name)
    {
        eprintln!("No mission {name} on the disc; --missions lists them");
        std::process::exit(2);
    }
    let (mut platform, width, height) = window.unwrap_or_else(open_window);
    let mut game = game::Game::new(width as f32, height as f32).with_start_seed(seed);
    game.saves_folder = platform::saves_folder();
    game.settings.original_opponent = options.original_ai;
    game.cut_buildings = [
        (options.large_windtraps, units::Role::LaWindtrap),
        (options.smelters, units::Role::Smelter),
    ]
    .into_iter()
    .filter_map(|(asked, role)| asked.then_some(role))
    .collect();
    units::fire_from(render::original_muzzles);
    weapons::launch_from(render::original_launch_point);
    weapons::fire_with(render::original_firing_run);
    weapons::give_off_particles_with(render::original_model_particles());
    // All the menus show and sound, and what every battle does, is read while the intro
    // plays; the menus open once it is.
    let mut reading = Some({
        let disc = disc.clone();
        #[cfg(target_os = "macos")]
        let houses = all_discs.clone();
        std::thread::spawn(move || {
            #[cfg(target_os = "macos")]
            {
                sounds::load_house_dialog(&houses);
                if !sounds::load(&disc) {
                    return false;
                }
            }
            render::load_original_models(&disc)
        })
    });
    // The map whose ground is being read, which is done while the popup of its battle shows.
    let mut reading_land: Option<(usize, JoinHandle<bool>)> = None;
    // Which map's ground the pictures were given to the backend with, once they have been.
    let mut pictures_given = None;
    // Which of its lines a unit says, each time another.
    #[cfg(target_os = "macos")]
    let mut line_random = seed | 1;
    #[cfg(target_os = "macos")]
    let (mut movie, menu_music, battle_music) = {
        // A movie given on the command line plays in place of the disc's, and none before a
        // mission gone straight into.
        let path = options
            .movie
            .clone()
            .or_else(|| options.mission.is_none().then(|| disc.join(INTRO_MOVIE)));
        let intro = path.as_deref().and_then(video::Movie::open);
        if let Some(movie) = &intro {
            game.start_movie();
            platform.play_sound(
                movie.sound(),
                video::SOUND_CHANNELS,
                video::SOUND_RATE,
                false,
            );
        }
        // From every disc that is mounted: each house's has its own music.
        let bags = discs::music_bags(&all_discs);
        let menu_music = music::menu_tracks(&bags);
        let battle_music = music::battle_tracks(&bags);
        (intro, menu_music, battle_music)
    };
    // The mission to go straight into, once what its loading screen shows is read.
    let mut mission = options.mission;
    // The screen a movie was last looked for on, so that each faction's plays once per pick.
    #[cfg(target_os = "macos")]
    let mut movie_screen = game.screen;
    // When the menus' piece playing now is over, if one is.
    #[cfg(target_os = "macos")]
    let mut menu_track_ends: Option<Instant> = None;
    // When the battle track playing now is over, if one is.
    #[cfg(target_os = "macos")]
    let mut battle_track_ends: Option<Instant> = None;
    // The battlefield's sounds of firing and dying, waiting their turn and playing.
    #[cfg(target_os = "macos")]
    let mut effects = sounds::Effects::default();
    // The battle's time the units' own sounds have been heard up to.
    #[cfg(target_os = "macos")]
    let mut heard_until = 0.0;
    // Until when the mission's Mentat speaks, whom nothing else said cuts off; what the
    // Mentat says now; and the lines waiting their turn. A line already said or waiting is not
    // asked for again, as a script asks for one each update for as long as what it says holds.
    #[cfg(target_os = "macos")]
    let mut mentat_until = Instant::now();
    #[cfg(target_os = "macos")]
    let mut mentat_saying: Option<u16> = None;
    #[cfg(target_os = "macos")]
    let mut mentat_waiting: std::collections::VecDeque<u16> = Default::default();
    // The battle the Mentat speaks in: leaving it, for the menus or the next, silences him.
    #[cfg(target_os = "macos")]
    let mut mentat_battle = None;
    // Whether the line being said is held, as it is while the battle is paused.
    #[cfg(target_os = "macos")]
    let mut line_paused = false;
    // The volumes last given to the backend, to give them again only when they change.
    let mut volumes = None;
    let mut last = Instant::now();
    while !game.quit {
        while let Some(event) = platform.poll_event() {
            game.handle(event);
        }
        let now = Instant::now();
        let seconds = (now - last).as_secs_f32();
        // What the screens to come show is read ahead of them, and they wait for it.
        if let Some(thread) = reading.take_if(|thread| thread.is_finished())
            && !thread.join().unwrap_or(false)
        {
            drop(platform);
            refuse(UNREADABLE, true);
        }
        let map = game.battle_map;
        if reading.is_none() && pictures_given != Some(map) {
            let (_, thread) = reading_land
                .take_if(|(read, _)| *read == map)
                .unwrap_or_else(|| {
                    let thread = std::thread::spawn(move || render::load_original_land(map));
                    (map, thread)
                });
            if !thread.is_finished() {
                reading_land = Some((map, thread));
            } else if thread.join().unwrap_or(false) {
                platform.set_pictures(&render::pictures(map), render::PICTURE_SIDE as u32);
                let (wash, width, height) = render::original_wash(map).unwrap_or_default();
                platform.set_wash(wash, width as u32, height as u32);
                pictures_given = Some(map);
            } else {
                drop(platform);
                refuse(UNREADABLE, true);
            }
        }
        game.files_read = pictures_given == Some(map);
        if game.files_read
            && let Some(name) = mission.take()
        {
            game.play_mission(&name);
        }
        game.update(seconds);
        last = now;
        // What is heard on the battlefield, as the disc's models play it.
        #[cfg(target_os = "macos")]
        {
            for noise in game.take_noises() {
                effects.hear(render::original_noise_sounds(&noise));
            }
            // What the units in sight play as they go: engines, footsteps, a Buzzsaw's saw.
            let now = game.battle_time();
            if game.in_battle && now > heard_until {
                for unit in game.heard_units() {
                    effects.hear(render::original_unit_sounds(unit, heard_until, now));
                }
            }
            heard_until = now;
            for sign in game.worms.take_heard() {
                effects.hear(render::original_wormsign_sounds(sign));
            }
            for explosion in game.take_blasts_heard() {
                effects.hear(render::original_explosion_sounds(explosion));
            }
            for show in game.take_shows_heard() {
                effects.hear(render::original_spectacle_sounds(show));
            }
            let interface = game.take_ui_sounds().into_iter();
            effects.hear(interface.map(|name| (0.0, name.to_string())).collect());
            for effect in effects.due(seconds) {
                let line = &effect.line;
                platform.play_effect(&line.samples, line.channels, line.rate, effect.volume);
            }
        }
        // How loud the options say the music, the units and the battlefield are.
        let settings = &game.settings;
        let wanted = [
            settings.music_volume,
            settings.voice_volume,
            settings.sound_volume,
        ];
        if volumes != Some(wanted) {
            let [music, lines, effects] = wanted.map(|volume| volume as f32 / 100.0);
            platform.set_volumes(music, lines, effects);
            volumes = Some(wanted);
        }
        // While the battle is paused the line being said is held, and the Mentat's time with it.
        #[cfg(target_os = "macos")]
        {
            let paused = game.is_paused();
            if paused != line_paused {
                platform.pause_line(paused);
                line_paused = paused;
            }
            if paused {
                mentat_until += std::time::Duration::from_secs_f32(seconds);
            }
        }
        // What the battlefield tells the player is said over the music.
        #[cfg(target_os = "macos")]
        for speech in game.take_speeches() {
            if now < mentat_until {
                continue;
            }
            if let Some(line) = sounds::spoken(speech, game.faction_of(game.player)) {
                platform.play_line(&line.samples, line.channels, line.rate);
            }
        }
        // What the mission's Mentat says, off whichever disc has it.
        #[cfg(target_os = "macos")]
        if now >= mentat_until {
            mentat_saying = None;
        }
        #[cfg(target_os = "macos")]
        if game.battle() != mentat_battle {
            if mentat_battle.is_some() && mentat_saying.is_some() {
                platform.stop_line();
            }
            mentat_battle = game.battle();
            mentat_saying = None;
            mentat_until = now;
            mentat_waiting.clear();
        }
        for number in game.take_mission_lines() {
            if mentat_saying != Some(number) && !mentat_waiting.contains(&number) {
                mentat_waiting.push_back(number);
            }
        }
        while !line_paused
            && mentat_saying.is_none()
            && let Some(number) = mentat_waiting.pop_front()
        {
            if let Some(line) = sounds::mission_line(number) {
                platform.play_line(&line.samples, line.channels, line.rate);
                mentat_until = now + std::time::Duration::from_secs_f32(line.seconds());
                mentat_saying = Some(number);
            }
        }
        // What the player's units answer is said over the music.
        #[cfg(target_os = "macos")]
        if let Some((said, speakers)) = game.take_reply()
            && now >= mentat_until
        {
            let pick = (battlefield::next_random(&mut line_random) * 1024.0) as usize;
            if let Some(line) = sounds::reply(said, &speakers, pick) {
                platform.play_line(&line.samples, line.channels, line.rate);
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(playing) = &mut movie {
            if playing.advance(game.screen_elapsed()) {
                platform.set_backdrop(Some(platform::Image {
                    rgba: playing.frame(),
                    width: playing.width,
                    height: playing.height,
                }));
            }
            if playing.is_over() {
                game.end_movie();
            }
            // Over, or skipped with a key or a click.
            if !game.is_playing_movie() {
                movie = None;
                platform.set_backdrop(None);
                platform.stop_sound();
            }
        }
        // The menus' pieces of every mounted disc play one after another in the menus, and
        // only there.
        #[cfg(target_os = "macos")]
        if movie.is_none() {
            if game.is_in_menus() {
                if music::next_due(menu_track_ends, now, platform.sound_playing())
                    && let Ok(sound) = menu_music.try_recv()
                {
                    let lasts = std::time::Duration::from_secs_f32(music::seconds(&sound));
                    platform.play_sound(&sound, video::SOUND_CHANNELS, video::SOUND_RATE, false);
                    menu_track_ends = Some(now + lasts);
                }
            } else if menu_track_ends.take().is_some() {
                platform.stop_sound();
            }
        }
        // A faction's movie plays when its screen opens, after the menus' music has stopped.
        #[cfg(target_os = "macos")]
        if game.screen != movie_screen {
            movie_screen = game.screen;
            let opened = match game.screen {
                game::Screen::Movie(faction) => {
                    video::Movie::open(&disc.join(faction_movie(faction)))
                }
                // A house's opening movie is on its own disc.
                game::Screen::Opening(house) => discs::movie(&all_discs, opening_movie(house))
                    .and_then(|movie| video::Movie::open(std::path::Path::new(&movie))),
                // The campaign's movies between battles: on the first disc, as its credits,
                // or on the house's own.
                game::Screen::Interlude(_) => game.interlude_movie().and_then(|name| {
                    let installed = disc.join(format!("{MOVIES}/{}.BIK", name.to_uppercase()));
                    video::Movie::open(&installed).or_else(|| {
                        let movie = discs::movie(&all_discs, &format!("{name}.BIK"))?;
                        video::Movie::open(std::path::Path::new(&movie))
                    })
                }),
                _ => None,
            };
            if let Some(opened) = opened {
                game.start_movie();
                platform.play_sound(
                    opened.sound(),
                    video::SOUND_CHANNELS,
                    video::SOUND_RATE,
                    false,
                );
                movie = Some(opened);
                // Its sound takes over from the menus' piece, which starts again after it.
                menu_track_ends = None;
            }
        }
        // In battle the disc's long tracks play one after another, and stop when it is over.
        #[cfg(target_os = "macos")]
        {
            if game.in_battle {
                if music::next_due(battle_track_ends, now, platform.sound_playing())
                    && let Ok(sound) = battle_music.try_recv()
                {
                    let lasts = std::time::Duration::from_secs_f32(music::seconds(&sound));
                    platform.play_sound(&sound, video::SOUND_CHANNELS, video::SOUND_RATE, false);
                    battle_track_ends = Some(now + lasts);
                }
            } else if battle_track_ends.take().is_some() && menu_track_ends.is_none() {
                platform.stop_sound();
            }
        }
        platform.draw(&render::build_frame(&game), render::clear_color(&game));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, String> {
        Options::parse(args.iter().map(std::ffi::OsString::from))
    }

    #[test]
    fn the_command_line_reads_its_options_and_a_movie() {
        assert_eq!(parse(&[]), Ok(Options::default()));
        let options = parse(&["--mission", "ATP1M7FR", "--campaign-maps"]).unwrap();
        assert_eq!(options.mission.as_deref(), Some("ATP1M7FR"));
        assert!(options.campaign_maps && !options.list_missions);
        assert!(parse(&["--missions"]).unwrap().list_missions);
        assert!(parse(&["--original-ai"]).unwrap().original_ai);
        let options = parse(&["--import", "a.iso", "--import", "b", "--data", "d"]).unwrap();
        assert_eq!(options.import, ["a.iso", "b"].map(std::path::PathBuf::from));
        assert_eq!(options.data, Some("d".into()));
        assert!(parse(&["--import"]).is_err() && parse(&["--data"]).is_err());
        let options = parse(&["--large-windtraps", "--smelters"]).unwrap();
        assert!(options.large_windtraps && options.smelters);
        assert!(parse(&["-h"]).unwrap().help);
        let movie = parse(&["intro.bik"]).unwrap().movie;
        assert_eq!(movie, Some("intro.bik".into()));
        let options = parse(&["--try-campaign", "harkonnen"]).unwrap();
        assert_eq!(options.try_campaign.as_deref(), Some("harkonnen"));
        assert!(parse(&["--try-campaign"]).is_err());
        assert!(parse(&["--mission"]).is_err());
        assert!(parse(&["--nonsense"]).is_err());
    }

    #[test]
    fn the_disc_that_installs_the_game_has_all_it_needs_and_one_that_lacks_some_is_told_so() {
        let Some(disc) = discs::found(None)
            .into_iter()
            .find(|disc| discs::installs(disc))
        else {
            return;
        };
        let mut needed = needed();
        assert!(needed.len() > 300, "{}", needed.len());
        assert_eq!(needed::missing(&disc, &needed), [""; 0]);
        needed.push((needed::Source::Disc, "INSTALL/DATA/NONE.BAG".to_string()));
        let missing = needed::missing(&disc, &needed);
        assert_eq!(missing, ["INSTALL/DATA/NONE.BAG"]);
        assert!(lacking(&disc, &missing).ends_with("\nINSTALL/DATA/NONE.BAG"));
    }

    #[test]
    fn many_missing_files_are_told_by_the_first_ten_and_how_many_more() {
        let missing: Vec<String> = (1..=25).map(|n| format!("file {n}")).collect();
        let told = lacking(Path::new("/Volumes/EMPEROR1"), &missing);
        assert!(told.contains("/Volumes/EMPEROR1 lacks:"));
        assert!(told.contains("\nfile 10\n") && !told.contains("file 11"));
        assert!(told.ends_with("and 15 more"));
    }

    #[test]
    fn a_disc_with_nothing_on_it_stops_the_game_before_anything_is_read() {
        let disc = std::env::temp_dir().join(format!("oe-{}-empty", std::process::id()));
        std::fs::create_dir_all(&disc).unwrap();
        let told = read_disc(&disc, false).unwrap_err();
        assert!(told.ends_with(needed::CABINET), "{told}");
        std::fs::remove_dir_all(disc).unwrap();
    }
}
