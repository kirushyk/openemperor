//! GAME.EXE's own computer opponent, as the disc's AI archive (`AI0001`) drives it, for the
//! sides the player chose it for in place of ours (`strategy`).
//!
//! Its settings come from `ai.ini`, overridden by its house's file and by the territory's
//! (`ai_harkonnen_t1.ini`), and per tech level from `ai_difficulty.ini`, where tech level 1
//! holds what the others do not redefine. Its construction manager builds the base by
//! `StartScript`, then by `BuildingConstructionRatios` over the rules' `AiCore`, `AiDefence`,
//! `AiManufacturing` and `AiResource` kinds, up to `NumBuildings`, a building every
//! `BuildingDelay` updates, with power kept `ExtraPower` ahead. Its units it makes by
//! `UnitConstructionRatios` over the `AiFoot`, `AiTank` and `AiAir` kinds, one every
//! `UnitDelay` updates up to `MaxAiUnits`, and before those what its scripts' teams lack.
//! It keeps `PercentageOfUnitsForDefence` of its army home, within the tech level's
//! `MinimumUnitsForDefence` and `MaximumUnitsForDefence`, chasing what comes within
//! `DefenceTacticWanderDistance` squares. From `FirstAttackDelay` on, every
//! `GapBetweenNewScripts` updates and while fewer than `MaxScriptsToRunAtOnce` run, it picks
//! one of the strategy scripts its tech level and house may run, by their `frequency`, forms
//! its teams from `objectsets.txt`, finds its targets and staging points and carries out its
//! steps: `SEND`, `WAIT` and `GOTO`, giving up once it has lost `losses` per cent of its
//! teams. It needs no base for any of that but building.
//!
//! What GAME.EXE works out from its own map of the battlefield (`AiMap`: cliffs, valleys,
//! routes by threat) is not read yet: routes are the plain way there, a cliff or valley a
//! script names is the way up onto the base's rock, and staging distances are guesses.

use crate::battlefield::{Terrain, next_random};
use crate::game::Faction;
use crate::rules::Section;
use crate::units::{self, BuildTerms, Crate, CrateKind, Relations, Role, Unit, UnitKind};
use std::sync::OnceLock;

/// Updates in a second of battle, as the AI's delays count them.
const TICKS_PER_SECOND: f32 = units::UPDATES_PER_SECOND;
/// Seconds between one look at the battle and the next.
const THINK_SECONDS: f32 = 1.0;
/// How near its destination a unit sent somewhere has to be to have got there.
const ARRIVED: f32 = 5.0 * crate::battlefield::CELL_SIDE;
/// How far from its target a staging point is, in squares, for each `distance`; guesses.
const STAGING_NEAR: f32 = 8.0;
const STAGING_MEDIUM: f32 = 14.0;
const STAGING_FAR: f32 = 22.0;
/// The side of the squares the threat a target of type `threat` is counted over: eight.
const MEGATILE: f32 = 8.0 * crate::battlefield::CELL_SIDE;

/// The construction and unit categories of the rules' `Ai…` flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Critical,
    Core,
    Defence,
    Manufacturing,
    Resource,
    Foot,
    Tank,
    Air,
    Special,
}

impl Category {
    const ALL: [Category; 9] = {
        use Category::*;
        [
            Critical,
            Core,
            Defence,
            Manufacturing,
            Resource,
            Foot,
            Tank,
            Air,
            Special,
        ]
    };

    fn named(name: &str) -> Option<Self> {
        Category::ALL
            .into_iter()
            .find(|category| format!("{category:?}").eq_ignore_ascii_case(name))
    }

    /// The one whose flag a kind's section of the rules has.
    pub fn of(section: &Section) -> Option<Self> {
        Category::ALL
            .into_iter()
            .find(|category| section.is(&format!("Ai{category:?}")))
    }
}

/// A section's keys and numbers, as an `.ini` of the AI's has them; the last wins.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values(Vec<(String, String, i32)>);

impl Values {
    /// Reads an `.ini`: `[Section]`, then `Key=number`, with `//` remarks.
    pub fn read(text: &str) -> Self {
        Values(
            sections(text)
                .into_iter()
                .flat_map(|(section, lines)| {
                    lines.into_iter().filter_map(move |line| {
                        let (key, value) = line.split_once('=')?;
                        let value = value.trim().trim_end_matches(',').trim();
                        Some((
                            section.clone(),
                            key.trim().to_ascii_lowercase(),
                            value.parse().ok()?,
                        ))
                    })
                })
                .collect(),
        )
    }

    /// The number of a key in a section, the last given.
    pub fn get(&self, section: &str, key: &str) -> Option<i32> {
        self.0
            .iter()
            .rev()
            .find(|(s, k, _)| s.eq_ignore_ascii_case(section) && k.eq_ignore_ascii_case(key))
            .map(|&(_, _, value)| value)
    }

    /// These, with another's on top.
    fn over(&self, other: &Values) -> Values {
        Values(self.0.iter().chain(&other.0).cloned().collect())
    }
}

/// An `.ini`'s sections in order, each with its lines, remarks and blank lines left out.
fn sections(text: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            out.push((name.trim().to_string(), Vec::new()));
        } else if let Some((_, lines)) = out.last_mut() {
            lines.push(line.to_string());
        }
    }
    out
}

/// What a team, target or staging point of a script is.
#[derive(Clone, Debug, PartialEq)]
pub struct Team {
    pub name: String,
    pub set: String,
    pub min: usize,
    pub max: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub name: String,
    pub kind: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flank {
    Front,
    Left,
    Right,
    Rear,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Staging {
    pub name: String,
    pub relative: String,
    pub flank: Flank,
    pub squares: f32,
}

/// What a step of a script has its teams do.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Sends `who` (a team, or all) to a staging point, target or home, turning on what they
    /// meet or not, and once there attacking, guarding or keeping away.
    Send {
        who: String,
        to: String,
        fight_on_the_way: bool,
        then_attack: bool,
    },
    Wait(u32),
    Goto(usize),
}

/// One of the strategy scripts.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    pub name: String,
    pub frequency: u32,
    pub tech: (u32, u32),
    pub house: Option<Faction>,
    pub losses: u32,
    pub reactive: bool,
    pub teams: Vec<Team>,
    pub targets: Vec<Target>,
    pub stagings: Vec<Staging>,
    pub steps: Vec<Step>,
}

impl Script {
    /// Reads a script file; none if it is not one.
    pub fn read(text: &str) -> Option<Self> {
        let words: Vec<Vec<String>> = text
            .lines()
            .map(|line| line.split("//").next().unwrap_or(""))
            .map(|line| {
                line.split(|c: char| c.is_whitespace() || c == '=')
                    .filter(|w| !w.is_empty())
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .filter(|words| !words.is_empty())
            .collect();
        let mut script = Script {
            name: String::new(),
            frequency: 1,
            tech: (1, 8),
            house: None,
            losses: 100,
            reactive: false,
            teams: Vec::new(),
            targets: Vec::new(),
            stagings: Vec::new(),
            steps: Vec::new(),
        };
        let mut block: Vec<(String, String)> = Vec::new();
        let mut started = false;
        for line in &words {
            let key = line[0].to_ascii_lowercase();
            // `endstate attack` is a key of `SEND`'s, not the end of a block.
            let ends_block = key.starts_with("end") && line.len() == 1;
            let value = line.get(1).cloned().unwrap_or_default();
            let number = || value.parse::<u32>().unwrap_or(0);
            let got = |block: &[(String, String)], key: &str| {
                block
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default()
            };
            match key.as_str() {
                "strategy" => started = true,
                "name" if block.is_empty() && script.name.is_empty() => script.name = value,
                "frequency" => script.frequency = number(),
                "mintech" => script.tech.0 = number(),
                "maxtech" => script.tech.1 = number(),
                "losses" => script.losses = number(),
                "reactive" => script.reactive = number() != 0,
                "house" => {
                    script.house = match value.to_ascii_lowercase().as_str() {
                        "atreides" => Some(Faction::Atreides),
                        "harkonnen" => Some(Faction::Harkonnen),
                        "ordos" => Some(Faction::Ordos),
                        _ => None,
                    }
                }
                "endteam" => script.teams.push(Team {
                    name: got(&block, "name").to_ascii_lowercase(),
                    set: got(&block, "teamtype").to_ascii_lowercase(),
                    min: got(&block, "minunits").parse().unwrap_or(1),
                    max: got(&block, "maxunits").parse().unwrap_or(1),
                }),
                "endtarget" => script.targets.push(Target {
                    name: got(&block, "name").to_ascii_lowercase(),
                    kind: got(&block, "targettype").to_ascii_lowercase(),
                }),
                "endstaging" => script.stagings.push(Staging {
                    name: got(&block, "name").to_ascii_lowercase(),
                    relative: got(&block, "relative").to_ascii_lowercase(),
                    flank: match got(&block, "stagingtype").to_ascii_lowercase().as_str() {
                        "lflank" => Flank::Left,
                        "rflank" => Flank::Right,
                        "rear" => Flank::Rear,
                        _ => Flank::Front,
                    },
                    squares: match got(&block, "distance").to_ascii_lowercase().as_str() {
                        "near" | "verynear" => STAGING_NEAR,
                        "far" => STAGING_FAR,
                        _ => STAGING_MEDIUM,
                    },
                }),
                "endsend" => script.steps.push(Step::Send {
                    who: got(&block, "who").to_ascii_lowercase(),
                    to: got(&block, "destination").to_ascii_lowercase(),
                    fight_on_the_way: !got(&block, "encounter").eq_ignore_ascii_case("avoid"),
                    then_attack: got(&block, "endstate").eq_ignore_ascii_case("attack"),
                }),
                "endwait" => script
                    .steps
                    .push(Step::Wait(got(&block, "ticks").parse().unwrap_or(0))),
                "endgoto" => script
                    .steps
                    .push(Step::Goto(got(&block, "value").parse().unwrap_or(0))),
                "team" | "target" | "staging" | "send" | "wait" | "goto" | "text" => block.clear(),
                "description" | "enddescription" | "step" | "endstep" | "endtext"
                | "endstrategy" | "defines" => {}
                _ => block.push((key, value.trim_end().to_string())),
            }
            if ends_block {
                block.clear();
            }
        }
        (started && !script.name.is_empty()).then_some(script)
    }
}

/// What the disc's AI archive gives the original's computer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// `ai.ini`.
    pub general: Values,
    /// The other `.ini`s by their name without `.ini`, lower case: the houses' own and the
    /// territories', and `ai_difficulty`.
    pub overrides: Vec<(String, Values)>,
    /// `objectsets.txt`: each set's name, lower case, with the rules' names of its kinds.
    pub sets: Vec<(String, Vec<String>)>,
    /// The kinds of each of `sets`, as roles.
    roles: Vec<Vec<Role>>,
    pub scripts: Vec<Script>,
    /// `ai.ini`'s `[StartScript]`: the categories it builds first, in order.
    pub start: Vec<Category>,
}

impl Data {
    /// Reads it from the archive's files, by name.
    pub fn read(files: &[(String, String)]) -> Self {
        let mut data = Data::default();
        for (name, text) in files {
            let lower = name.to_ascii_lowercase();
            if lower == "ai.ini" {
                data.general = Values::read(text);
                data.start = sections(text)
                    .into_iter()
                    .filter(|(section, _)| section.eq_ignore_ascii_case("StartScript"))
                    .flat_map(|(_, lines)| lines)
                    .filter_map(|line| Category::named(line.split_once('=')?.1.trim()))
                    .collect();
            } else if let Some(stem) = lower.strip_suffix(".ini") {
                data.overrides.push((stem.to_string(), Values::read(text)));
            } else if lower == "objectsets.txt" {
                data.sets = object_sets(text);
                data.roles = data
                    .sets
                    .iter()
                    .map(|(_, kinds)| {
                        let roles = kinds.iter().filter_map(|name| Role::named(name.trim()));
                        roles.map(|(role, _)| role).collect()
                    })
                    .collect();
            } else if let Some(script) = Script::read(text) {
                data.scripts.push(script);
            }
        }
        data
    }

    fn overrides(&self, stem: &str) -> Option<&Values> {
        self.overrides
            .iter()
            .find(|(name, _)| name == stem)
            .map(|(_, values)| values)
    }
}

/// `objectsets.txt`'s sets.
fn object_sets(text: &str) -> Vec<(String, Vec<String>)> {
    let mut sets: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_start_matches('=').trim().to_string();
        match key.trim().to_ascii_lowercase().as_str() {
            "name" => sets.push((value.to_ascii_lowercase(), Vec::new())),
            "object" => {
                if let Some((_, kinds)) = sets.last_mut() {
                    kinds.push(value);
                }
            }
            _ => {}
        }
    }
    sets
}

static DATA: OnceLock<Data> = OnceLock::new();

/// Reads the AI archive off the disc mounted at `disc`, once. Whether it could.
pub fn load(disc: &std::path::Path) -> bool {
    const CABINET: &str = "INSTALL/Game1.cab";
    const INDEX: &str = "\\data\\AI0001.RFH";
    const DATA_FILE: &str = "\\data\\AI0001.RFD";
    let Ok(cabinet) = std::fs::read(disc.join(CABINET)) else {
        return false;
    };
    let (Some(index), Some(data)) = (
        crate::archive::in_cabinet(&cabinet, INDEX),
        crate::archive::in_cabinet(&cabinet, DATA_FILE),
    ) else {
        return false;
    };
    let files: Vec<(String, String)> = crate::archive::names_in(&index)
        .into_iter()
        .filter_map(|name| {
            let bytes = crate::archive::read_in(&index, &data, &name)?;
            Some((name, String::from_utf8_lossy(&bytes).replace('\r', "\n")))
        })
        .collect();
    DATA.set(Data::read(&files)).is_ok()
}

/// The AI archive, once read. Tests have one of their own.
pub fn data() -> &'static Data {
    #[cfg(test)]
    return DATA.get_or_init(tests::data);
    #[cfg(not(test))]
    DATA.get_or_init(Data::default)
}

/// The settings a side plays by: `ai.ini`, its house's and its territory's on top, and its
/// tech level's from `ai_difficulty.ini`.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    values: Values,
    tech: u32,
}

impl Settings {
    pub fn new(data: &Data, house: Faction, territory: Option<&str>, tech: u32) -> Self {
        let house_name = match house {
            Faction::Atreides => "atreides",
            Faction::Harkonnen => "harkonnen",
            Faction::Ordos => "ordos",
        };
        let mut values = data.general.clone();
        if let Some(own) = data.overrides(&format!("ai_{house_name}")) {
            values = values.over(own);
        }
        if let Some(own) = territory.and_then(|t| data.overrides(&format!("ai_{house_name}_{t}"))) {
            values = values.over(own);
        }
        if let Some(difficulty) = data.overrides("ai_difficulty") {
            values = values.over(difficulty);
        }
        Settings {
            values,
            tech: tech.clamp(1, 8),
        }
    }

    /// A `[Strategy]` or `[UnitLevel]` number.
    fn strategy(&self, key: &str, default: i32) -> i32 {
        self.values
            .get("Strategy", key)
            .or_else(|| self.values.get("UnitLevel", key))
            .unwrap_or(default)
    }

    /// A ratio of `[BuildingConstructionRatios]` or `[UnitConstructionRatios]`.
    fn ratio(&self, section: &str, category: Category) -> i32 {
        self.values
            .get(section, &format!("{category:?}"))
            .unwrap_or(0)
    }

    /// The tech level's number of `ai_difficulty.ini`, tech level 1's if it has none.
    fn at_tech(&self, key: &str, default: i32) -> i32 {
        (1..=self.tech)
            .rev()
            .find_map(|tech| self.values.get(&format!("Tech{tech}"), key))
            .unwrap_or(default)
    }

    fn seconds(&self, ticks: i32) -> f32 {
        ticks as f32 / TICKS_PER_SECOND
    }
}

/// What a running script's tactic is doing.
#[derive(Clone, Debug, PartialEq)]
pub struct Tactic {
    /// Its script, by its place among the data's.
    script: usize,
    /// Each team's members' ids, by the script's teams.
    members: Vec<Vec<u32>>,
    /// How many its teams had when it set off.
    started_with: usize,
    /// The step it is on, if it has set off; while forming, none.
    step: Option<usize>,
    /// Seconds it has been forming, or waiting on its step.
    waited: f32,
    /// Where its targets and staging points are, by name.
    places: Vec<(String, (f32, f32))>,
    /// The enemy things its targets are, by name.
    things: Vec<(String, u32)>,
}

impl Tactic {
    /// Its script, if the data has one there with as many teams as it has: a saved game's
    /// tactic may come from data read otherwise.
    fn script<'a>(&self, data: &'a Data) -> Option<&'a Script> {
        data.scripts
            .get(self.script)
            .filter(|script| script.teams.len() == self.members.len())
    }
}

/// GAME.EXE's computer playing one side.
#[derive(Clone, Debug, PartialEq)]
pub struct OriginalAi {
    owner: usize,
    pub settings: Settings,
    pub terms: BuildTerms,
    /// Seconds of battle it has played.
    played: f32,
    think_in: f32,
    /// Seconds until it may start its next building, unit and script.
    building_in: f32,
    unit_in: f32,
    script_in: f32,
    /// What its yard is building and the seconds left.
    building: Option<(Role, f32)>,
    /// How far through `StartScript` it is.
    started: usize,
    /// Where it calls home: its buildings' middle, else where its units first stood.
    home: Option<(f32, f32)>,
    /// Ids of those it keeps home in defence.
    pub defence: Vec<u32>,
    pub tactics: Vec<Tactic>,
    /// Those it has sent after a crate, by id, and where to.
    fetching: Vec<(u32, (f32, f32))>,
    random: u32,
}

impl OriginalAi {
    pub fn new(owner: usize, settings: Settings, terms: BuildTerms) -> Self {
        let first_attack = settings.seconds(settings.at_tech("FirstAttackDelay", 5000));
        OriginalAi {
            owner,
            settings,
            terms,
            played: 0.0,
            think_in: THINK_SECONDS,
            building_in: 0.0,
            unit_in: 0.0,
            script_in: first_attack,
            building: None,
            started: 0,
            home: None,
            defence: Vec::new(),
            tactics: Vec::new(),
            fetching: Vec::new(),
            random: owner as u32 * 7 + 3,
        }
    }

    /// Where it calls home, once it knows.
    pub fn home(&self) -> Option<(f32, f32)> {
        self.home
    }

    fn chance(&mut self) -> f32 {
        next_random(&mut self.random)
    }

    /// Plays on: works on its base, paying out of `money`, and returns a building once one
    /// is done and has room; starts units; and leads its army, all but those `held` to a
    /// script's orders, some of it after the `crates` it may have.
    #[allow(clippy::too_many_arguments)]
    pub fn play(
        &mut self,
        units: &mut [Unit],
        terrain: &Terrain,
        teams: &Relations,
        money: &mut i32,
        held: &[u32],
        crates: &[Crate],
        dt: f32,
        id: u32,
    ) -> Option<Unit> {
        self.played += dt;
        self.building_in -= dt;
        self.unit_in -= dt;
        self.script_in -= dt;
        let built = self.construct(units, terrain, money, dt, id);
        self.think_in -= dt;
        if self.think_in <= 0.0 {
            self.think_in += THINK_SECONDS;
            self.home = self.base(units).or(self.home).or_else(|| {
                let mine = units
                    .iter()
                    .filter(|u| u.alive && u.owner == self.owner && !u.kind.is_building());
                middle(mine)
            });
            self.make_units(units, *money);
            self.lead(units, terrain, teams, held, crates);
        }
        built
    }

    fn house(&self, units: &[Unit]) -> Option<Faction> {
        units
            .iter()
            .find(|u| u.alive && u.owner == self.owner)
            .map(|u| u.house)
    }

    fn base(&self, units: &[Unit]) -> Option<(f32, f32)> {
        middle(
            units
                .iter()
                .filter(|u| u.alive && u.owner == self.owner && u.kind.is_building()),
        )
    }

    fn count(&self, units: &[Unit], fit: impl Fn(&Unit) -> bool) -> usize {
        units
            .iter()
            .filter(|u| u.alive && u.owner == self.owner && fit(u))
            .count()
    }

    /// Its construction manager: deploys its MCV where it stands, then builds what comes
    /// next, paying as it goes, and hands back the building once done and placed.
    fn construct(
        &mut self,
        units: &mut [Unit],
        terrain: &Terrain,
        money: &mut i32,
        dt: f32,
        id: u32,
    ) -> Option<Unit> {
        let owner = self.owner;
        let yard = crate::strategy::deployed_mcv(units, terrain, owner)?;
        let house = units[yard].house;
        let (role, left) = match self.building {
            Some(building) => building,
            None => {
                let minimum = self.settings.strategy("MinMoneyToConstructBuildings", 600);
                if self.building_in > 0.0 || *money < minimum {
                    return None;
                }
                let role = self.next_building(units, house)?;
                (role, role.build_seconds(house))
            }
        };
        let dt = dt * units::work_pace(units, owner, role, house);
        let left = units::work_and_pay((role, house), left, dt, money, self.terms);
        self.building = Some((role, left));
        if left > 0.0 {
            return None;
        }
        let maker = units[yard];
        let at = crate::strategy::spot_for(units, terrain, owner, role, house, (maker.x, maker.z))?;
        self.building = None;
        let standing = self.count(units, |u| counts_as_building(u.role, u.house));
        let delay = if standing < self.number_of_buildings() {
            "BuildingDelay"
        } else {
            "MaintenanceDelay"
        };
        self.building_in = self.settings.seconds(self.settings.at_tech(delay, 1200));
        let mut building = units::new_building(terrain, at, role, (owner, maker.color), id);
        building.join_house(house);
        building.start_construction();
        Some(building)
    }

    fn number_of_buildings(&self) -> usize {
        self.settings.at_tech("NumBuildings", 7).max(0) as usize
    }

    /// What it builds next: power first while what it makes is not `ExtraPower` ahead of
    /// what it uses; then `StartScript`'s categories in turn; then the category furthest
    /// below its share of `BuildingConstructionRatios`, while it has fewer than
    /// `NumBuildings`; and towers within their limits.
    fn next_building(&mut self, units: &[Unit], house: Faction) -> Option<Role> {
        let owner = self.owner;
        let can = |role: Role| {
            units.iter().any(|u| u.owner == owner && u.can_make(role))
                && role.needs().is_none_or(|needed| {
                    units
                        .iter()
                        .any(|u| u.alive && u.owner == owner && u.role == needed)
                })
        };
        let has = |role: Role| {
            units
                .iter()
                .filter(|u| u.alive && u.owner == owner && u.role == role)
                .count()
        };
        let (made, used) = units::power(units, owner);
        let extra = self.settings.strategy("ExtraPower", 20);
        let windtrap = Role::Windtrap;
        if can(windtrap) && (made < used + extra || made == 0) {
            return Some(windtrap);
        }
        let tech = self.settings.tech;
        let fits = |role: Role, category: Category| {
            role.ai_category(house) == Some(category)
                && can(role)
                && match category {
                    Category::Resource => {
                        has(role) < self.settings.strategy("MaxRefineries", 2).max(0) as usize
                    }
                    Category::Defence => {
                        let towers: usize = Role::towers_of(house).into_iter().map(has).sum();
                        let most = if tech < 5 {
                            self.settings
                                .strategy("MaxTurretsAtLowTech", 3)
                                .min(self.settings.at_tech("MaxTurretsAllowed", 0))
                        } else {
                            self.settings.at_tech("MaxTurretsAllowed", 0)
                        };
                        self.settings.strategy("AiBuildsDefences", 1) != 0
                            && tech as i32
                                >= self.settings.strategy("FirstTechLevelToBuildTurrets", 3)
                            && (towers as i32) < most
                    }
                    _ => has(role) == 0,
                }
        };
        let pick = |category: Category| {
            units::every_role()
                .filter(|&role| fits(role, category))
                .min_by_key(|&role| has(role))
        };
        while let Some(&category) = data().start.get(self.started) {
            self.started += 1;
            if let Some(role) = pick(category) {
                return Some(role);
            }
        }
        let standing = self.count(units, |u| counts_as_building(u.role, u.house));
        let towers_only = standing >= self.number_of_buildings();
        let section = "BuildingConstructionRatios";
        let built = |category: Category| {
            self.count(units, |u| {
                u.kind.is_building() && u.role.ai_category(u.house) == Some(category)
            }) as f32
        };
        let total: f32 = [
            Category::Core,
            Category::Defence,
            Category::Manufacturing,
            Category::Resource,
        ]
        .into_iter()
        .map(built)
        .sum::<f32>()
        .max(1.0);
        let mut order: Vec<(f32, Category)> = [
            Category::Core,
            Category::Defence,
            Category::Manufacturing,
            Category::Resource,
        ]
        .into_iter()
        .filter(|&c| !towers_only || c == Category::Defence)
        .map(|c| {
            let share = self.settings.ratio(section, c) as f32 / 100.0;
            (built(c) / total - share, c)
        })
        .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        order.into_iter().find_map(|(_, category)| pick(category))
    }

    /// Its unit construction: what its forming teams lack first, then the category of
    /// `UnitConstructionRatios` furthest below its share, one every `UnitDelay`, up to
    /// `MaxAiUnits`; and a harvester for each refinery short of one at any time.
    fn make_units(&mut self, units: &mut [Unit], money: i32) {
        let owner = self.owner;
        let Some(house) = self.house(units) else {
            return;
        };
        let terms = self.terms;
        let spare = money - units::still_owed(units, owner, terms);
        let affordable = |units: &[Unit], role: Role| {
            terms.cost_of(role, house) <= spare
                && units::has_free_maker(units, role, owner, None)
                && role.needs().is_none_or(|needed| {
                    units
                        .iter()
                        .any(|u| u.alive && u.owner == owner && u.role == needed)
                })
        };
        let has = |units: &[Unit], role: Role| {
            units
                .iter()
                .filter(|u| u.alive && u.owner == owner)
                .map(|u| usize::from(u.role == role) + u.orders_for(role))
                .sum::<usize>()
        };
        if has(units, Role::Harvester) < has(units, Role::Refinery)
            && affordable(units, Role::Harvester)
        {
            units::start_making(units, Role::Harvester, owner, None);
            return;
        }
        if self.unit_in > 0.0 {
            return;
        }
        let army = self.count(units, |u| !u.kind.is_building()) as i32;
        if army >= self.settings.at_tech("MaxAiUnits", 22) {
            return;
        }
        let wanted = self.wanted_by_teams(units);
        let role = wanted
            .into_iter()
            .find(|&role| affordable(units, role))
            .or_else(|| {
                let section = "UnitConstructionRatios";
                let of = |c: Category| {
                    self.count(units, |u| {
                        !u.kind.is_building() && u.role.ai_category(u.house) == Some(c)
                    }) as f32
                };
                let kinds = [
                    Category::Foot,
                    Category::Tank,
                    Category::Air,
                    Category::Special,
                ];
                let total = kinds.into_iter().map(of).sum::<f32>().max(1.0);
                let mut order: Vec<(f32, Category)> = kinds
                    .into_iter()
                    .filter(|&c| self.settings.ratio(section, c) > 0)
                    .map(|c| {
                        (
                            of(c) / total - self.settings.ratio(section, c) as f32 / 100.0,
                            c,
                        )
                    })
                    .collect();
                order.sort_by(|a, b| a.0.total_cmp(&b.0));
                let roll = next_random(&mut self.random);
                order.into_iter().find_map(|(_, c)| {
                    let can: Vec<Role> = units::every_role()
                        .filter(|&r| r.ai_category(house) == Some(c) && affordable(units, r))
                        .collect();
                    (!can.is_empty()).then(|| can[(roll * can.len() as f32) as usize % can.len()])
                })
            });
        if let Some(role) = role {
            units::start_making(units, role, owner, None);
            self.unit_in = self
                .settings
                .seconds(self.settings.at_tech("UnitDelay", 875));
        }
    }

    /// The kinds its forming tactics' teams still lack, the first team's first.
    fn wanted_by_teams(&self, units: &[Unit]) -> Vec<Role> {
        let data = data();
        let mut wanted = Vec::new();
        let forming = self.tactics.iter().filter(|t| t.step.is_none());
        for (tactic, script) in forming.filter_map(|t| Some((t, t.script(data)?))) {
            for (team, members) in script.teams.iter().zip(&tactic.members) {
                if members.len() < team.min {
                    wanted.extend(set_roles(data, &team.set));
                }
            }
        }
        wanted.retain(|&role| {
            units
                .iter()
                .any(|u| u.owner == self.owner && u.can_make(role))
        });
        wanted
    }

    /// Its army: the defence it keeps home, its tactics, and the rest home with the defence.
    fn lead(
        &mut self,
        units: &mut [Unit],
        terrain: &Terrain,
        teams: &Relations,
        held: &[u32],
        crates: &[Crate],
    ) {
        let Some(home) = self.home else {
            return;
        };
        let owner = self.owner;
        let alive = |units: &[Unit], id: u32| units.iter().any(|u| u.alive && u.id == id);
        self.defence.retain(|&id| alive(units, id));
        for tactic in &mut self.tactics {
            for team in &mut tactic.members {
                team.retain(|&id| alive(units, id));
            }
        }
        let soldier = |u: &Unit| {
            u.alive
                && u.owner == owner
                && !held.contains(&u.id)
                && !u.deployed
                && !u.kind.is_building()
                && u.weapon.is_armed()
                && u.role != Role::Harvester
        };
        let army: Vec<u32> = units.iter().filter(|u| soldier(u)).map(|u| u.id).collect();
        let busy = |ai: &Self, id: u32| {
            ai.fetching.iter().any(|&(fetcher, _)| fetcher == id)
                || ai
                    .tactics
                    .iter()
                    .any(|t| t.members.iter().any(|m| m.contains(&id)))
        };
        self.fetching
            .retain(|&(id, at)| alive(units, id) && crates.iter().any(|c| (c.x, c.z) == at));
        if let Some(at) = self.crate_to_fetch(units, crates) {
            let fast = set_roles(data(), "fast");
            let free = units
                .iter()
                .position(|u| soldier(u) && fast.contains(&u.role) && !busy(self, u.id));
            if let Some(i) = free {
                self.fetching.push((units[i].id, at));
                units::send_to_spot(units, i, at, terrain);
            }
        }

        // Defence: its share of the army, of the kinds the tech level lets defend.
        let tech = self.settings.tech;
        let defenders = set_roles(
            data(),
            if tech < 4 {
                "DefenceTUnitsB4"
            } else {
                "DefenceTUnitsA4"
            },
        );
        let share = self.settings.strategy("PercentageOfUnitsForDefence", 24) as f32 / 100.0;
        let low = self.settings.at_tech("MinimumUnitsForDefence", 2).max(0) as usize;
        let high = self.settings.at_tech("MaximumUnitsForDefence", 5).max(0) as usize;
        let wanted = ((army.len() as f32 * share).round() as usize).clamp(low, high.max(low));
        for &id in &army {
            if self.defence.len() >= wanted {
                break;
            }
            let unit = units.iter().find(|u| u.id == id).unwrap();
            if !self.defence.contains(&id) && !busy(self, id) && defenders.contains(&unit.role) {
                self.defence.push(id);
            }
        }
        self.defence.truncate(wanted);
        let wander = self.settings.strategy("DefenceTacticWanderDistance", 29) as f32
            * crate::battlefield::CELL_SIDE;
        for i in 0..units.len() {
            let unit = units[i];
            if !soldier(&unit) || busy(self, unit.id) {
                continue;
            }
            // The defence goes after enemies near home; it and the rest of those at home come
            // back once there are none.
            let defends = self.defence.contains(&unit.id);
            let intruder = nearest(units, home, |u| {
                defends && unit.can_attack(u, teams) && (u.x - home.0).hypot(u.z - home.1) <= wander
            });
            match intruder {
                Some(t) if unit.target.is_none() => {
                    let id = units[t].id;
                    units[i].go_after(id)
                }
                Some(_) => {}
                None => {
                    let off = (unit.destination.0 - home.0).hypot(unit.destination.1 - home.1);
                    if unit.target.is_none() && off > ARRIVED * 2.0 {
                        units::send_to_spot(units, i, home, terrain);
                    }
                }
            }
        }

        self.start_tactics(units, teams, home);
        // Each unit is in one team at most: those taken already are not free to form others.
        let mut taken: Vec<u32> = self
            .tactics
            .iter()
            .flat_map(|t| t.members.concat())
            .chain(self.fetching.iter().map(|&(id, _)| id))
            .collect();
        let free: Vec<u32> = army
            .into_iter()
            .filter(|id| !self.defence.contains(id))
            .collect();
        let mut tactics = std::mem::take(&mut self.tactics);
        tactics.retain_mut(|tactic| {
            self.carry_out(tactic, units, terrain, teams, home, &free, &mut taken)
        });
        self.tactics = tactics;
    }

    /// Where the first of the crates lies that hold anything, if it is to send someone there
    /// now: having enough things of its own, by a chance each update, and with none of its own
    /// going near there already (0x4504f0).
    fn crate_to_fetch(&mut self, units: &[Unit], crates: &[Crate]) -> Option<(f32, f32)> {
        const LEAST_THINGS: usize = 10;
        /// Its difficulty, in a skirmish, over 350.
        const CHANCE_EACH_UPDATE: f32 = 8.0 / 350.0;
        const APART: f32 = 8.0 * crate::battlefield::CELL_SIDE;
        let found = crates.iter().find(|c| c.kind == CrateKind::Plain)?;
        let gone_for = self
            .fetching
            .iter()
            .any(|&(_, (x, z))| (x - found.x).abs() <= APART && (z - found.z).abs() <= APART);
        let not_once = (1.0 - CHANCE_EACH_UPDATE).powf(THINK_SECONDS * TICKS_PER_SECOND);
        let sends =
            self.count(units, |_| true) >= LEAST_THINGS && !gone_for && self.chance() >= not_once;
        sends.then_some((found.x, found.z))
    }

    /// Picks a script to run once it may: by its tech level and house, at random by their
    /// `frequency`, of those whose targets it can find.
    fn start_tactics(&mut self, units: &[Unit], teams: &Relations, home: (f32, f32)) {
        let most = self.settings.at_tech("MaxScriptsToRunAtOnce", 2).max(0) as usize;
        if self.script_in > 0.0 || self.tactics.len() >= most {
            return;
        }
        if self.settings.strategy("AiPicksScripts", 1) == 0 {
            return;
        }
        self.script_in = self
            .settings
            .seconds(self.settings.at_tech("GapBetweenNewScripts", 1300));
        let Some(house) = self.house(units) else {
            return;
        };
        let tech = self.settings.tech;
        let data = data();
        let fit: Vec<usize> = (0..data.scripts.len())
            .filter(|&i| {
                let s = &data.scripts[i];
                !s.reactive
                    && (s.tech.0..=s.tech.1).contains(&tech)
                    && s.house.is_none_or(|h| h == house)
                    && !s.teams.is_empty()
            })
            .collect();
        let total: u32 = fit.iter().map(|&i| data.scripts[i].frequency).sum();
        if total == 0 {
            return;
        }
        let mut roll = (self.chance() * total as f32) as u32;
        let Some(&chosen) = fit.iter().find(|&&i| {
            let f = data.scripts[i].frequency;
            if roll < f {
                true
            } else {
                roll -= f;
                false
            }
        }) else {
            return;
        };
        let script = &data.scripts[chosen];
        let Some((places, things)) = self.find_places(script, units, teams, home) else {
            return;
        };
        self.tactics.push(Tactic {
            script: chosen,
            members: vec![Vec::new(); script.teams.len()],
            started_with: 0,
            step: None,
            waited: 0.0,
            places,
            things,
        });
    }

    /// Where a script's targets and staging points are, and what enemy thing each target
    /// is; none if a target cannot be found.
    #[allow(clippy::type_complexity)]
    fn find_places(
        &self,
        script: &Script,
        units: &[Unit],
        teams: &Relations,
        home: (f32, f32),
    ) -> Option<(Vec<(String, (f32, f32))>, Vec<(String, u32)>)> {
        let mut places = vec![("homebase".to_string(), home)];
        let mut things = Vec::new();
        for target in &script.targets {
            let thing = find_target(&target.kind, units, teams, self.owner, home)?;
            let unit = units.iter().find(|u| u.id == thing)?;
            places.push((target.name.clone(), (unit.x, unit.z)));
            things.push((target.name.clone(), thing));
        }
        for staging in &script.stagings {
            let relative = match staging.relative.as_str() {
                // Its own map's cliffs and valleys are not read yet: the way onto its base
                // stands for those of defence, the target's for those of attack.
                "defencecliff" | "defencevalley" => home,
                "attackcliff" | "attackvalley" => {
                    let enemy = find_target("enemybase", units, teams, self.owner, home)?;
                    let unit = units.iter().find(|u| u.id == enemy)?;
                    (unit.x, unit.z)
                }
                name => places.iter().find(|(n, _)| n == name)?.1,
            };
            places.push((staging.name.clone(), staging_point(relative, home, staging)));
        }
        Some((places, things))
    }

    /// Carries a tactic on, its teams forming of the `free` units none has `taken`; whether
    /// it goes on.
    #[allow(clippy::too_many_arguments)]
    fn carry_out(
        &mut self,
        tactic: &mut Tactic,
        units: &mut [Unit],
        terrain: &Terrain,
        teams: &Relations,
        home: (f32, f32),
        free: &[u32],
        taken: &mut Vec<u32>,
    ) -> bool {
        let data = data();
        let Some(script) = tactic.script(data) else {
            return false;
        };
        let Some(step) = tactic.step else {
            // Forming: its teams take what is free of the kinds they want.
            for (t, team) in script.teams.iter().enumerate() {
                let kinds = set_roles(data, &team.set);
                for &id in free {
                    if tactic.members[t].len() >= team.max {
                        break;
                    }
                    let fits = units
                        .iter()
                        .find(|u| u.id == id)
                        .is_some_and(|u| team.set == "all" || kinds.contains(&u.role));
                    if fits && !taken.contains(&id) {
                        tactic.members[t].push(id);
                        taken.push(id);
                    }
                }
            }
            let formed = script
                .teams
                .iter()
                .zip(&tactic.members)
                .all(|(team, members)| members.len() >= team.min);
            if formed {
                tactic.started_with = tactic.members.iter().map(Vec::len).sum();
                tactic.step = Some(0);
                tactic.waited = 0.0;
                self.begin_step(tactic, units, terrain, teams);
                return true;
            }
            tactic.waited += THINK_SECONDS;
            let abandon = self
                .settings
                .seconds(self.settings.strategy("TicksUntilAbandonForming", 1500));
            return tactic.waited < abandon;
        };
        // Lost too many: it gives up, and its teams come home.
        let left: usize = tactic.members.iter().map(Vec::len).sum();
        let lost = tactic.started_with.saturating_sub(left) * 100;
        if left == 0 || lost >= script.losses as usize * tactic.started_with.max(1) {
            self.send_home(tactic, units, terrain, home);
            return false;
        }
        tactic.waited += THINK_SECONDS;
        let done = match script.steps.get(step) {
            None => {
                self.send_home(tactic, units, terrain, home);
                return false;
            }
            Some(Step::Wait(ticks)) => tactic.waited >= *ticks as f32 / TICKS_PER_SECOND,
            Some(Step::Goto(_)) => true,
            Some(Step::Send {
                who,
                to,
                then_attack,
                ..
            }) => {
                let place = place_of(tactic, to, units);
                let members = who_of(script, tactic, who);
                let thing = tactic
                    .things
                    .iter()
                    .find(|(n, _)| n == to)
                    .map(|&(_, id)| id);
                let gone = thing.is_some_and(|id| !units.iter().any(|u| u.alive && u.id == id));
                let there = members.iter().all(|id| {
                    units.iter().find(|u| u.id == *id).is_none_or(|u| {
                        place.is_none_or(|p| (u.x - p.0).hypot(u.z - p.1) <= ARRIVED)
                            || (!u.is_moving() && u.target.is_none())
                    })
                });
                if *then_attack {
                    // Once there they go after what is near.
                    for id in &members {
                        let Some(i) = units.iter().position(|u| u.id == *id) else {
                            continue;
                        };
                        if units[i].target.is_some() {
                            continue;
                        }
                        let unit = units[i];
                        if let Some(t) = nearest(units, (unit.x, unit.z), |u| {
                            unit.can_attack(u, teams)
                                && (u.x - unit.x).hypot(u.z - unit.z) <= ARRIVED * 2.0
                        }) {
                            {
                                let id = units[t].id;
                                units[i].go_after(id)
                            };
                        }
                    }
                }
                gone || there || tactic.waited > 240.0
            }
        };
        if done {
            let next = match script.steps.get(step) {
                Some(Step::Goto(to)) => *to,
                _ => step + 1,
            };
            tactic.step = Some(next);
            tactic.waited = 0.0;
            if next >= script.steps.len() {
                self.send_home(tactic, units, terrain, home);
                return false;
            }
            self.begin_step(tactic, units, terrain, teams);
        }
        true
    }

    /// Starts a tactic's step: a `SEND` sends its units off.
    fn begin_step(
        &self,
        tactic: &Tactic,
        units: &mut [Unit],
        terrain: &Terrain,
        teams: &Relations,
    ) {
        let data = data();
        let Some(script) = tactic.script(data) else {
            return;
        };
        let Some(Step::Send {
            who,
            to,
            fight_on_the_way,
            ..
        }) = tactic.step.and_then(|s| script.steps.get(s))
        else {
            return;
        };
        let thing = tactic
            .things
            .iter()
            .find(|(n, _)| n == to)
            .map(|&(_, id)| id);
        let Some(place) = place_of(tactic, to, units) else {
            return;
        };
        for id in who_of(script, tactic, who) {
            let Some(i) = units.iter().position(|u| u.id == id) else {
                continue;
            };
            let target = thing
                .and_then(|t| units.iter().find(|u| u.alive && u.id == t))
                .copied();
            match target {
                Some(target) if units[i].can_attack(&target, teams) => units[i].go_after(target.id),
                _ => {
                    units::send_to_spot(units, i, place, terrain);
                    units[i].guard = fight_on_the_way.then_some(place);
                }
            }
        }
    }

    fn send_home(&self, tactic: &Tactic, units: &mut [Unit], terrain: &Terrain, home: (f32, f32)) {
        for &id in tactic.members.iter().flatten() {
            if let Some(i) = units.iter().position(|u| u.alive && u.id == id) {
                units[i].guard = None;
                units::send_to_spot(units, i, home, terrain);
            }
        }
    }
}

/// Whether a building counts towards `NumBuildings`: all but towers and walls.
fn counts_as_building(role: Role, house: Faction) -> bool {
    role.kind() == UnitKind::Building
        && role != Role::Wall
        && role.ai_category(house) != Some(Category::Defence)
}

/// The kinds of an object set, by their roles.
fn set_roles<'a>(data: &'a Data, set: &str) -> &'a [Role] {
    data.sets
        .iter()
        .position(|(name, _)| name.eq_ignore_ascii_case(set))
        .and_then(|at| data.roles.get(at))
        .map_or(&[], Vec::as_slice)
}

/// A team's members, or all of the tactic's.
fn who_of(script: &Script, tactic: &Tactic, who: &str) -> Vec<u32> {
    match script.teams.iter().position(|t| t.name == who) {
        Some(t) => tactic.members[t].clone(),
        None => tactic.members.iter().flatten().copied().collect(),
    }
}

/// Where a destination is: a target where its thing is now, a staging point or home.
fn place_of(tactic: &Tactic, to: &str, units: &[Unit]) -> Option<(f32, f32)> {
    if let Some(&(_, id)) = tactic.things.iter().find(|(n, _)| n == to)
        && let Some(unit) = units.iter().find(|u| u.alive && u.id == id)
    {
        return Some((unit.x, unit.z));
    }
    tactic
        .places
        .iter()
        .find(|(n, _)| n == to)
        .map(|&(_, at)| at)
}

/// A staging point: so many squares from what it is relative to, on the side towards home
/// for the front, away for the rear, or to either flank.
fn staging_point(of: (f32, f32), home: (f32, f32), staging: &Staging) -> (f32, f32) {
    let (dx, dz) = (home.0 - of.0, home.1 - of.1);
    let away = dx.hypot(dz).max(1.0);
    let (fx, fz) = (dx / away, dz / away);
    let (x, z) = match staging.flank {
        Flank::Front => (fx, fz),
        Flank::Rear => (-fx, -fz),
        Flank::Left => (-fz, fx),
        Flank::Right => (fz, -fx),
    };
    let reach = staging.squares * crate::battlefield::CELL_SIDE;
    (of.0 + x * reach, of.1 + z * reach)
}

/// The enemy thing a target of this type is: the nearest to home of its kind, or for a
/// threat what stands in the megatile of most threat.
fn find_target(
    kind: &str,
    units: &[Unit],
    teams: &Relations,
    owner: usize,
    home: (f32, f32),
) -> Option<u32> {
    let enemy = |u: &Unit| {
        u.alive && u.owner != units::NEUTRAL && units::are_enemies(teams, owner, u.owner)
    };
    let fit = |u: &Unit| -> bool {
        match kind {
            "enemybase" | "importantbuildings" => u.kind.is_building() && u.role != Role::Wall,
            "tanks" | "t5tanks" | "enemytanks" => u.kind == UnitKind::Vehicle,
            "infantry" | "enemyinf" => u.kind == UnitKind::Infantry,
            "harvester" | "usersharvesters" => u.role == Role::Harvester,
            "turrets" | "enemyturrets" => u.kind == UnitKind::Tower,
            "userengineers" => u.role == Role::Engineer,
            "threat" => u.role.ai_threat(u.house) > 0,
            _ => !u.kind.is_building() || u.role != Role::Wall,
        }
    };
    if kind == "threat" {
        let tile = |u: &Unit| ((u.x / MEGATILE).floor(), (u.z / MEGATILE).floor());
        let worth = |t: (f32, f32)| -> u32 {
            units
                .iter()
                .filter(|u| enemy(u) && fit(u) && tile(u) == t)
                .map(|u| u32::from(u.role.ai_threat(u.house)))
                .sum()
        };
        return units
            .iter()
            .filter(|u| enemy(u) && fit(u))
            .max_by_key(|u| worth(tile(u)))
            .map(|u| u.id);
    }
    nearest(units, home, |u| enemy(u) && fit(u)).map(|i| units[i].id)
}

fn middle<'a>(units: impl Iterator<Item = &'a Unit>) -> Option<(f32, f32)> {
    let (count, x, z) = units.fold((0, 0.0, 0.0), |(n, x, z), u| (n + 1, x + u.x, z + u.z));
    (count > 0).then(|| (x / count as f32, z / count as f32))
}

fn nearest(units: &[Unit], (x, z): (f32, f32), fit: impl Fn(&Unit) -> bool) -> Option<usize> {
    (0..units.len())
        .filter(|&i| units[i].alive && fit(&units[i]))
        .min_by(|&a, &b| {
            let away = |u: &Unit| (u.x - x).hypot(u.z - z);
            away(&units[a]).total_cmp(&away(&units[b]))
        })
}

// What of this goes into a saved game: see `crate::save`.
crate::save::saved! {
    enum Category { Critical, Core, Defence, Manufacturing, Resource, Foot, Tank, Air, Special }
    struct Settings { values, tech }
    struct Values(a)
    struct Tactic { script, members, started_with, step, waited, places, things }
    struct OriginalAi { owner, settings, terms, played, think_in, building_in, unit_in, script_in, building, started, home, defence, tactics, fetching, random }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const AI_INI: &str = "[BuildingConstructionRatios]\nCore=17\nDefence=17\nManufacturing=40\nResource=26\n\
        [UnitConstructionRatios]\nFoot=20\nTank=80\nAir=0\nSpecial=0\n\
        [StartScript]\nNext=Resource\nNext=Manufacturing\n\
        [Strategy]\nPercentageOfUnitsForDefence=24 // remark\nDefenceTacticWanderDistance=29\n\
        MinMoneyToStartBuildingWalls=3800,\nTicksUntilAbandonForming=1500\n";
    const DIFFICULTY: &str = "[Tech1]\nMaxAiUnits=22\nNumBuildings=7\nBuildingDelay=1200\n\
        FirstAttackDelay=5000\nGapBetweenNewScripts=1300\nUnitDelay=875\nMaxScriptsToRunAtOnce=2\n\
        MinimumUnitsForDefence=2\nMaximumUnitsForDefence=5\n[Tech2]\nMaxAiUnits=23\n";
    const SETS: &str = "OBJECTSET\nName=Infantry\nObject=ATInfantry\nObject=HKLightInf\nENDOBJECTSET\n\
        OBJECTSET\nName= Tanks\nObject=ATTrike \nObject=HKAssault\nENDOBJECTSET\n\
        OBJECTSET\nName=DefenceTUnitsB4\nObject=HKLightInf\nObject=ATInfantry\nENDOBJECTSET\n\
        OBJECTSET\nName=OREITS\nObject= =OREITS\nENDOBJECTSET\n\
        OBJECTSET\nName=fast\nObject=ATTrike\nENDOBJECTSET\n";
    pub const SCRIPT: &str = "STRATEGY\nDESCRIPTION\nName=InfantryThreatAttackT1\nfrequency=1\n\
        mintech=1\nmaxtech=1\nhouse=all\nlosses=200\nreactive=0\nENDDESCRIPTION\n\
        TEAM\nname InfantryTeam\nteamtype Infantry\nminunits 4\nmaxunits 10\nENDTEAM\n\
        TARGET\nname Enemy\ntargettype enemybase\nENDTARGET\n\
        STAGING\nname stagFront\nrelative Enemy\nstagingtype front\ndistance medium\nthreat lowthreat\nENDSTAGING\n\
        STEP\nSEND\nwho all\ndestination stagFront\nroute quickest\nencounter attack\nendstate attack\nENDSEND\nENDSTEP\n\
        STEP\nWAIT\nticks 50\nENDWAIT\nENDSTEP\n\
        STEP\nSEND\nwho InfantryTeam\ndestination Enemy\nroute quickest\nencounter avoid\nendstate guard\nENDSEND\nENDSTEP\n\
        STEP\nGOTO\nvalue 0\nENDGOTO\nENDSTEP\nENDSTRATEGY\n";

    pub fn data() -> Data {
        Data::read(&[
            ("ai.ini".into(), AI_INI.into()),
            ("ai_difficulty.ini".into(), DIFFICULTY.into()),
            (
                "ai_harkonnen_t1.ini".into(),
                "[Strategy]\nAiBuildsDefences=0\n".into(),
            ),
            ("objectsets.txt".into(), SETS.into()),
            ("1\\Gen_InfantryThreatAttack.txt".into(), SCRIPT.into()),
        ])
    }

    /// A side's units of these kinds and owners at these places, all of Atreides.
    fn at(placed: &[(Role, UnitKind, usize, (f32, f32))]) -> Vec<Unit> {
        (1..)
            .zip(placed)
            .map(|(id, &(role, kind, owner, (x, z)))| {
                let mut unit = Unit::for_test(x, z, kind);
                (unit.id, unit.owner, unit.role) = (id, owner, role);
                unit.house = Faction::Atreides;
                unit.deployed = role == Role::Mcv;
                unit.weapon = crate::weapons::WeaponKind::Cannon;
                unit
            })
            .collect()
    }

    fn computer(tech: u32) -> OriginalAi {
        let settings = Settings::new(&data(), Faction::Atreides, None, tech);
        OriginalAi::new(1, settings, BuildTerms::NORMAL)
    }

    fn play(ai: &mut OriginalAi, units: &mut [Unit], seconds: usize) {
        let terrain = crate::battlefield::terrain(0);
        let teams = Relations::of_teams(&[0, 1]);
        let mut money = 0;
        for _ in 0..seconds {
            ai.play(
                units,
                terrain,
                &teams,
                &mut money,
                &[],
                &[],
                THINK_SECONDS,
                99,
            );
        }
    }

    #[test]
    fn its_base_goes_up_power_first_then_by_its_start_script_then_by_the_ratios() {
        let mut units = at(&[(Role::Mcv, UnitKind::Building, 1, (0.0, 0.0))]);
        let mut ai = computer(8);
        let house = Faction::Atreides;
        assert_eq!(ai.next_building(&units, house), Some(Role::Windtrap));
        units.extend(at(&[(Role::Windtrap, UnitKind::Building, 1, (400.0, 0.0))]));
        assert_eq!(
            ai.next_building(&units, house),
            Some(Role::Refinery),
            "Resource"
        );
        units.extend(at(&[(Role::Refinery, UnitKind::Building, 1, (800.0, 0.0))]));
        let next = ai.next_building(&units, house).unwrap();
        assert_eq!(next.ai_category(house), Some(Category::Manufacturing));
        assert_eq!(ai.started, 2, "past its start script");
        // Then the category furthest below its share: none of the core yet.
        units.extend(at(&[(next, UnitKind::Building, 1, (1200.0, 0.0))]));
        let next = ai.next_building(&units, house).unwrap();
        assert_ne!(next.ai_category(house), Some(Category::Resource));
    }

    #[test]
    fn a_script_forms_its_team_and_sends_it_off_even_without_a_base() {
        let infantry = |x| (Role::AtInfantry, UnitKind::Infantry, 1, (x, 1000.0));
        let enemy_base = (Role::Factory, UnitKind::Building, 0, (8000.0, 1000.0));
        let mut units = at(&[
            infantry(1000.0),
            infantry(1050.0),
            infantry(1100.0),
            infantry(1150.0),
            infantry(1200.0),
            infantry(1250.0),
            enemy_base,
        ]);
        let mut ai = computer(1);
        ai.script_in = 0.0;
        play(&mut ai, &mut units, 2);
        assert_eq!(ai.defence.len(), 2, "MinimumUnitsForDefence");
        let [tactic] = &ai.tactics[..] else {
            panic!("one tactic: {:?}", ai.tactics);
        };
        assert_eq!(tactic.step, Some(0), "formed of the four left");
        assert_eq!(tactic.members[0].len(), 4);
        // Off to stand in front of the enemy's base, on the way from home.
        let sent = units.iter().find(|u| u.id == tactic.members[0][0]).unwrap();
        let reach = STAGING_MEDIUM * crate::battlefield::CELL_SIDE;
        assert!(
            (sent.destination.0 - (8000.0 - reach)).abs() < 200.0,
            "{:?}",
            sent.destination
        );
        assert!(sent.guard.is_some(), "fighting on the way");
        let home = units.iter().find(|u| u.id == ai.defence[0]).unwrap();
        assert!(home.destination.0 < 2000.0, "the defence stays home");
    }

    #[test]
    fn one_fast_unit_goes_after_a_crate_and_no_other_while_it_does() {
        let trike = |x| (Role::AtTrike, UnitKind::Vehicle, 1, (x, 1000.0));
        let mut units = at(&(0..10)
            .map(|n| trike(1000.0 + 50.0 * n as f32))
            .collect::<Vec<_>>());
        let terrain = crate::battlefield::terrain(0);
        let at = (3000.0, 1000.0);
        let lying = [Crate::new(CrateKind::Plain, at, units::Gift::Bomb)];
        let mut ai = computer(1);
        let mut lead = |units: &mut [Unit], crates: &[Crate]| {
            ai.home = Some((1000.0, 1000.0));
            for _ in 0..60 {
                ai.lead(units, terrain, &Relations::of_teams(&[0, 1]), &[], crates);
            }
            ai.fetching.clone()
        };
        assert!(lead(&mut units[..9], &lying).is_empty(), "too few things");
        let [(id, to)] = lead(&mut units, &lying)[..] else {
            panic!("one goes");
        };
        assert_eq!(to, at);
        let sent = units.iter().find(|u| u.id == id).unwrap();
        assert!((sent.destination.0 - at.0).abs() < 100.0);
        assert!(lead(&mut units, &[]).is_empty(), "done once it is gone");
    }

    #[test]
    fn a_saved_tactic_that_fits_no_script_of_the_data_is_let_go() {
        let mut units = at(&[(Role::AtInfantry, UnitKind::Infantry, 1, (1000.0, 1000.0))]);
        let mut ai = computer(1);
        ai.home = Some((1000.0, 1000.0));
        let stale = |script, teams| Tactic {
            script,
            members: vec![vec![1]; teams],
            started_with: 4,
            step: Some(1),
            waited: 0.0,
            places: Vec::new(),
            things: Vec::new(),
        };
        // One past the scripts, and one with more teams than its script has.
        ai.tactics = vec![stale(data().scripts.len(), 1), stale(0, 2)];
        play(&mut ai, &mut units, 1);
        assert!(ai.tactics.is_empty());
    }

    #[test]
    fn a_tactic_ends_once_its_teams_are_gone() {
        let mut units = at(&[(Role::AtInfantry, UnitKind::Infantry, 1, (1000.0, 1000.0))]);
        let mut ai = computer(1);
        ai.home = Some((1000.0, 1000.0));
        ai.tactics.push(Tactic {
            script: 0,
            members: vec![vec![1]],
            started_with: 4,
            step: Some(1),
            waited: 0.0,
            places: Vec::new(),
            things: Vec::new(),
        });
        play(&mut ai, &mut units, 1);
        assert_eq!(
            ai.tactics.len(),
            1,
            "a quarter left of it is not losses of 200%"
        );
        units[0].alive = false;
        play(&mut ai, &mut units, 1);
        assert!(ai.tactics.is_empty());
    }

    #[test]
    fn the_defence_goes_after_an_enemy_near_home_and_no_one_else() {
        let mut units = at(&[
            (Role::AtInfantry, UnitKind::Infantry, 1, (1000.0, 1000.0)),
            (Role::AtInfantry, UnitKind::Infantry, 0, (1500.0, 1000.0)),
        ]);
        let mut ai = computer(1);
        play(&mut ai, &mut units, 1);
        assert_eq!(units[0].target, Some(units::Target::Unit(2)));

        // A kind the defence takes none of, such as the Tleilaxu's, waits.
        units[0].role = Role::TlLeech;
        units[0].target = None;
        let mut ai = computer(1);
        play(&mut ai, &mut units, 1);
        assert!(ai.defence.is_empty());
        assert_eq!(units[0].target, None);
    }

    #[test]
    fn the_ini_files_read_with_their_remarks_and_trailing_commas() {
        let data = data();
        assert_eq!(
            data.general.get("Strategy", "PercentageOfUnitsForDefence"),
            Some(24)
        );
        assert_eq!(
            data.general.get("strategy", "minmoneytostartbuildingwalls"),
            Some(3800)
        );
        assert_eq!(data.start, [Category::Resource, Category::Manufacturing]);
    }

    #[test]
    fn a_tech_level_has_tech_level_ones_settings_but_what_it_redefines() {
        let data = data();
        let at = |tech| Settings::new(&data, Faction::Atreides, None, tech);
        assert_eq!(at(1).at_tech("MaxAiUnits", 0), 22);
        assert_eq!(at(2).at_tech("MaxAiUnits", 0), 23);
        assert_eq!(at(2).at_tech("NumBuildings", 0), 7, "tech 1's");
        assert_eq!(at(5).at_tech("MaxAiUnits", 0), 23, "the nearest below");
    }

    #[test]
    fn a_territorys_own_settings_go_over_the_general_ones() {
        let data = data();
        let hk = |territory| Settings::new(&data, Faction::Harkonnen, territory, 1);
        assert_eq!(hk(None).strategy("AiBuildsDefences", 1), 1);
        assert_eq!(hk(Some("t1")).strategy("AiBuildsDefences", 1), 0);
        assert_eq!(
            Settings::new(&data, Faction::Ordos, Some("t1"), 1).strategy("AiBuildsDefences", 1),
            1,
            "another house's territory file is not its"
        );
    }

    #[test]
    fn object_sets_read_with_their_odd_spacing() {
        let data = data();
        let kinds = |set: &str| {
            data.sets
                .iter()
                .find(|(name, _)| name == set)
                .unwrap()
                .1
                .clone()
        };
        assert_eq!(kinds("tanks"), ["ATTrike", "HKAssault"]);
        assert_eq!(kinds("oreits"), ["OREITS"]);
        assert_eq!(set_roles(&data, "Infantry").len(), 2);
    }

    #[test]
    fn a_strategy_script_reads_into_its_teams_targets_staging_and_steps() {
        let script = Script::read(SCRIPT).unwrap();
        assert_eq!(script.name, "InfantryThreatAttackT1");
        assert_eq!(
            (script.tech, script.losses, script.house),
            ((1, 1), 200, None)
        );
        assert_eq!(
            script.teams,
            [Team {
                name: "infantryteam".into(),
                set: "infantry".into(),
                min: 4,
                max: 10
            }]
        );
        assert_eq!(script.targets[0].kind, "enemybase");
        assert_eq!(script.stagings[0].relative, "enemy");
        assert_eq!(script.stagings[0].flank, Flank::Front);
        assert_eq!(
            script.steps,
            [
                Step::Send {
                    who: "all".into(),
                    to: "stagfront".into(),
                    fight_on_the_way: true,
                    then_attack: true
                },
                Step::Wait(50),
                Step::Send {
                    who: "infantryteam".into(),
                    to: "enemy".into(),
                    fight_on_the_way: false,
                    then_attack: false
                },
                Step::Goto(0),
            ]
        );
    }

    #[test]
    fn the_rules_categories_name_their_kinds() {
        assert_eq!(
            Role::Refinery.ai_category(Faction::Ordos),
            Some(Category::Resource)
        );
        assert_eq!(
            Role::Harvester.ai_category(Faction::Ordos),
            Some(Category::Critical)
        );
        assert_eq!(
            Role::HkAssault.ai_category(Faction::Harkonnen),
            Some(Category::Tank)
        );
        assert_eq!(
            Role::HkMissile.ai_category(Faction::Harkonnen),
            Some(Category::Special)
        );
        assert_eq!(
            Role::AtSonicTank.ai_category(Faction::Atreides),
            Some(Category::Special)
        );
    }

    #[test]
    fn a_staging_point_stands_off_its_target_to_the_front_flanks_or_rear() {
        let at = |flank| {
            let staging = Staging {
                name: "s".into(),
                relative: "t".into(),
                flank,
                squares: 10.0,
            };
            staging_point((0.0, 0.0), (1000.0, 0.0), &staging)
        };
        let reach = 10.0 * crate::battlefield::CELL_SIDE;
        assert_eq!(at(Flank::Front), (reach, 0.0));
        assert_eq!(at(Flank::Rear), (-reach, 0.0));
        assert!(at(Flank::Left).0.abs() < 1e-3 && at(Flank::Right).0.abs() < 1e-3);
    }
}
