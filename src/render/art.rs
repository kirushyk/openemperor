//! What the original's `ArtIni.txt` gives everything to be drawn with: the model of each kind,
//! wall, crate, flash, shot, hit and piece of debris, by its `Xaf`, and the build buttons, by
//! `Icon` and `IconGrey`. Each is given as the disc has it: a model by its name in the models'
//! data file, in lower case, and a button by its picture's.

use crate::game::Faction;
use crate::rules::{Section, Tables, art, rules};
use crate::units::{HOUSES, Role, UnitKind, every_kind};
use crate::weapons::Superweapon;
use std::collections::HashMap;
use std::sync::LazyLock;

/// The folders of the models' data file, and the rules' list of the kinds whose models are in
/// each but the first two: what stands on the ground, and what goes about on it, whose models
/// have a letter for how close they are seen, and one for how damaged.
pub(super) const BUILDINGS: &str = "buildings\\";
const UNITS: &str = "units\\";
const SIGHTS: [(&str, &str); 5] = [
    ("explosion\\", "ExplosionTypes"),
    ("explosion\\", "SplatTypes"),
    ("bullets\\", "BulletTypes"),
    ("crates\\", "CrateTypes"),
    ("debris\\", "DebrisTypes"),
];
/// What the name of a whole model seen close ends with, but for its extension.
const WHOLE: &str = "_h0";
/// What comes between a wall's name and that, in the order of `WallPiece`.
const PIECES: [&str; 6] = ["", "_end", "_middle", "_corner", "_tjoin", "_cross"];

/// The pictures of a build button, lit and grey.
#[derive(Clone, Debug)]
struct Buttons {
    lit: String,
    grey: String,
}

/// What each kind is drawn with, for each house.
static MODELS: LazyLock<HashMap<(Role, Faction), String>> = LazyLock::new(|| {
    of_kinds(|role, section| {
        let standing = matches!(role.kind(), UnitKind::Building | UnitKind::Tower);
        model_in(if standing { BUILDINGS } else { UNITS }, section, WHOLE)
    })
});

/// The build button of each kind there is one for, for each house.
static BUTTONS: LazyLock<HashMap<(Role, Faction), Buttons>> =
    LazyLock::new(|| of_kinds(|_, section| buttons_in(section)));

/// The construction yard each house's MCV deploys into.
static YARDS: LazyLock<HashMap<Faction, String>> = LazyLock::new(|| {
    let yard = |house| {
        let section = art().section(&Role::Mcv.rules_section(house))?;
        Some((house, model_in(BUILDINGS, section, WHOLE)?))
    };
    HOUSES.into_iter().filter_map(yard).collect()
});

/// Each house's pieces of wall, in the order of `WallPiece`.
static WALLS: LazyLock<HashMap<Faction, [String; 6]>> = LazyLock::new(|| {
    let pieces = |house| {
        let section = art().section(&Role::Wall.rules_section(house))?;
        let piece = |piece: &str| model_in(BUILDINGS, section, &format!("{piece}{WHOLE}"));
        piece("")?;
        Some((house, PIECES.map(|name| piece(name).unwrap_or_default())))
    };
    HOUSES.into_iter().filter_map(pieces).collect()
});

/// The model of everything else, by its name in the rules in lower case.
static OTHERS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let sights = SIGHTS.into_iter().flat_map(|(folder, list)| {
        rules()
            .list(list)
            .filter_map(move |name| Some((name, model_in(folder, art().section(name)?, "")?)))
    });
    let machines = rules()
        .list("UnitTypes")
        .filter_map(|name| Some((name, model_in(UNITS, art().section(name)?, WHOLE)?)));
    sights
        .chain(machines)
        .map(|(name, model)| (name.to_lowercase(), model))
        .collect()
});

/// The buttons of the palaces' superweapons, and those only the Upgrades menu shows: each
/// house's pad for a refinery, and its construction yard.
static OTHER_BUTTONS: LazyLock<HashMap<String, Buttons>> = LazyLock::new(|| {
    let upgrades = HOUSES.map(|house| [pad(house), Role::Mcv.rules_section(house)]);
    HOUSES
        .map(|house| Superweapon::of(house).rules_name().to_string())
        .into_iter()
        .chain(upgrades.into_iter().flatten())
        .filter_map(|name| {
            let buttons = buttons_in(art().section(&name)?)?;
            Some((name, buttons))
        })
        .collect()
});

/// What the art names that the disc has not got: the shots of a flame thrower, a pistol and
/// machine guns, and the large
/// windtraps' buttons, which the original does not use.
const NOT_THERE: [&str; 7] = [
    "bullets\\lmgbullet.xbf",
    "bullets\\ptracer.xbf",
    "bullets\\flamethrower.xbf",
    "at_upgwtrap.tga",
    "grey_at_upgwtrap.tga",
    "grey_hk_upgwtrap.tga",
    "or_upgwtrap.tga",
];

/// What the art leaves out though the disc has it: the smelters, which are a remark in the
/// rules too. The Ordos' has no button there.
const LEFT_OUT: &str = "
[ATSmelter]
Xaf = AT_Smelter
Icon = AT_Smelter.tga
IconGrey = grey_AT_Smelter.tga
[HKSmelter]
Xaf = HK_Smelter
Icon = HK_Smelter.tga
IconGrey = grey_HK_Smelter.tga
[ORSmelter]
Xaf = OR_Smelter
";

/// What the art, or what it leaves out, gives each kind of each house the rules have.
fn of_kinds<T>(given: impl Fn(Role, &Section) -> Option<T>) -> HashMap<(Role, Faction), T> {
    let left_out = Tables::parse(LEFT_OUT);
    every_kind()
        .flat_map(|role| HOUSES.map(|house| (role, house)))
        .filter_map(|(role, house)| {
            // What every house shares goes without a house's letters.
            let name = role.figures_section(house);
            let name = [name.as_str(), name.get(2..)?]
                .into_iter()
                .find(|name| rules().section(name).is_some())?;
            let section = art().section(name).or_else(|| left_out.section(name))?;
            Some(((role, house), given(role, section)?))
        })
        .collect()
}

/// A file by its name in lower case, unless the disc has not got it.
fn there(name: String) -> Option<String> {
    Some(name.to_lowercase()).filter(|name| !NOT_THERE.contains(&name.as_str()))
}

/// A section's model in this folder of the data file: its `Xaf`, whose extension is the one the
/// artists' own files had.
fn model_in(folder: &str, section: &Section, ending: &str) -> Option<String> {
    let name = section.text("Xaf")?;
    let name = name.split_once('.').map_or(name, |(name, _)| name);
    there(format!("{folder}{name}{ending}.xbf"))
}

/// A section's build button, whose pictures are named with the folder the artists kept them in.
fn buttons_in(section: &Section) -> Option<Buttons> {
    let picture = |key| {
        let path = section.text(key)?;
        there(path.rsplit('\\').next().unwrap_or(path).to_string())
    };
    Some(Buttons {
        lit: picture("Icon")?,
        grey: picture("IconGrey")?,
    })
}

/// The section of the pad a refinery of this house gains.
fn pad(house: Faction) -> String {
    Role::Refinery.rules_section(house) + "Dock"
}

/// The model of a kind, for one of this house.
pub(super) fn model(role: Role, house: Faction) -> Option<&'static str> {
    MODELS.get(&(role, house)).map(String::as_str)
}

/// The model of a house's construction yard.
pub(super) fn yard(house: Faction) -> Option<&'static str> {
    YARDS.get(&house).map(String::as_str)
}

/// The models of a house's pieces of wall, in the order of `WallPiece`.
pub(super) fn walls(house: Faction) -> Option<&'static [String; 6]> {
    WALLS.get(&house)
}

/// The model of what the rules call this, of their explosions, bullets, crates, debris and
/// units.
pub(super) fn named(name: &str) -> Option<&'static str> {
    OTHERS.get(&name.to_lowercase()).map(String::as_str)
}

fn shown(buttons: &'static Buttons, grey: bool) -> &'static str {
    if grey { &buttons.grey } else { &buttons.lit }
}

/// The picture of a kind's build button for this house, grey while it cannot be made.
pub(super) fn button(role: Role, house: Faction, grey: bool) -> Option<&'static str> {
    let buttons = BUTTONS.get(&(role, house))?;
    Some(shown(buttons, grey))
}

/// The picture of a superweapon's button, grey while it charges.
pub(super) fn superweapon_button(weapon: Superweapon, grey: bool) -> Option<&'static str> {
    let buttons = OTHER_BUTTONS.get(weapon.rules_name())?;
    Some(shown(buttons, grey))
}

/// The picture of the Upgrades menu's button for a building of this role of this house: a
/// refinery's is the pad it gains, a deployed MCV's the construction yard, and any other
/// building's its own build button.
pub(super) fn upgrade_button(role: Role, house: Faction, grey: bool) -> Option<&'static str> {
    let name = match role {
        Role::Refinery => pad(house),
        Role::Mcv => role.rules_section(house),
        _ => return button(role, house, grey),
    };
    let buttons = OTHER_BUTTONS.get(&name)?;
    Some(shown(buttons, grey))
}

/// The models of all the kinds, yards and walls, each once.
pub(super) fn models() -> Vec<&'static str> {
    let mut names: Vec<&str> = MODELS
        .values()
        .chain(YARDS.values())
        .chain(WALLS.values().flatten())
        .map(String::as_str)
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// The pictures of all the buttons, each once.
pub(super) fn buttons() -> Vec<&'static str> {
    let mut names: Vec<&str> = BUTTONS
        .values()
        .chain(OTHER_BUTTONS.values())
        .flat_map(|buttons| [buttons.lit.as_str(), &buttons.grey])
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}
