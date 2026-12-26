//! Placeholder units, buildings among them, and the geometry of selecting them.

use crate::battlefield::{
    CELL_SIDE, Going, Ground, Obstacle, RouteStep, Terrain, grid_to_world, next_random,
    world_to_grid,
};
use crate::game::{Faction, TeamColor};
use crate::weapons::WeaponKind;
use std::cmp::Ordering;
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, PI, SQRT_2, TAU};

/// About how tall a unit stands, in world units.
pub const HEIGHT: f32 = 22.63;
/// How far apart the units of a starting group stand: a little over two tiles, room for a
/// machine.
#[cfg(test)]
const SPACING: f32 = 70.0;
/// A unit this close to its destination has reached it.
const ARRIVED: f32 = 5.431;
/// The same in the air, where carryalls take three tiles.
const AIR_SLOT_SPACING: f32 = 3.5 * CELL_SIDE;
/// How far from the clicked point to look for free destinations, in slots.
const SLOT_SEARCH_RINGS: i32 = 40;
/// The longest simulation step, in seconds; longer frames are divided up.
const MAX_STEP: f32 = 0.05;
/// How many times a second the original game updates at its usual game speed. A second of
/// battle here is that many of its updates.
pub const UPDATES_PER_SECOND: f32 = 25.0;

/// A point in the world: x east, y up, z south.
pub type Point = (f32, f32, f32);

/// Where the ends of a unit's weapons are on the battlefield, by their numbers, as the models it
/// is drawn with mark them: none for one without such a model.
pub type Muzzles = fn(&Unit) -> Vec<Point>;

static MUZZLES: std::sync::OnceLock<Muzzles> = std::sync::OnceLock::new();

/// Has shots come from the ends of the weapons that the models units are drawn with mark,
/// where they have them, once those models are there to say.
pub fn fire_from(muzzles: Muzzles) {
    let _ = MUZZLES.set(muzzles);
}

pub fn distance(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1).hypot(a.2 - b.2)
}

/// How to divide a frame of `dt` seconds: the number of steps and how long each one is.
pub fn substeps(dt: f32) -> (usize, f32) {
    let steps = (dt / MAX_STEP).ceil().max(1.0);
    (steps as usize, dt / steps)
}
/// A vehicle must point this close to its way, in radians, before it drives.
const DRIVE_ALIGNMENT: f32 = 0.15;
/// How far ahead, beyond touching, a unit starts to steer around another.
const AVOID_MARGIN: f32 = 40.73;
/// The same for a building: only right by it, as its route already keeps it clear of those.
const BUILDING_MARGIN: f32 = CELL_SIDE / 4.0;
/// How long a unit keeps pressing against water, lava or a ruin without getting any nearer
/// before it gives up, in seconds.
const BLOCKED_PATIENCE: f32 = 8.0;
/// Getting this much nearer counts as progress.
const PROGRESS: f32 = 2.263;
/// How often a unit on its way is looked at, to see that it is getting somewhere.
const STALL_LOOK_SECONDS: f32 = 1.2;
/// How much of what it could cover between looks it must have covered.
const STALL_SHARE: f32 = 0.25;
/// How many looks in a row finding it has got nowhere before it gives up altogether.
const STALL_LOOKS_AT_MOST: u8 = 10;
/// How far a heavy unit will swerve to run down enemy infantry.
const SQUASH_LURE: f32 = 181.0;
/// How nearly ahead that infantry must be, as the cosine of the angle off its way: it will
/// not turn back for anyone behind it.
const SQUASH_LURE_AHEAD: f32 = 0.3;
/// A unit told to attack closes to this share of its weapon's range, so that a target
/// shifting about a little does not keep it starting and stopping.
const ATTACK_REACH: f32 = 0.9;
/// An engineer this far beyond touching a building takes it over.
const CAPTURE_MARGIN: f32 = 13.58;
/// How high something must stand for its first and second level of height advantage:
/// GAME.EXE's `HeightBonusLevel1` and `2`, 64 and 96, which the rules leave as they are.
const HEIGHT_BONUS_LEVELS: [f32; 2] = [64.0, 96.0];
/// How many tiles farther each level of height advantage lets it fire and see: the rules'
/// `HeightRangeBonus`.
const HEIGHT_RANGE_BONUS: f32 = 1.0;

/// A unit after a target that covers less than this share of its usual step is wedged.
const WEDGED_SHARE: f32 = 0.25;
/// Rounds of separating overlapping units per step.
const SEPARATION_ROUNDS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitKind {
    /// Sets off in any direction at once.
    Infantry,
    /// Must turn to face its way before it drives.
    Vehicle,
    /// Stays in the air, passing over water, lava, ruins and anyone on the ground.
    Aircraft,
    /// A building that fights: it never moves, turns its two tubes by itself, and can be told
    /// what to fire on.
    Tower,
    /// A large building that makes units and fights no one.
    Building,
}

impl UnitKind {
    /// The radius of the sphere it collides with: half the tiles across the original gives
    /// it, one for a soldier and two for most machines and for a tower.
    pub fn radius(self) -> f32 {
        match self {
            UnitKind::Infantry => CELL_SIDE / 2.0,
            UnitKind::Vehicle | UnitKind::Aircraft | UnitKind::Tower => CELL_SIDE,
            UnitKind::Building => BUILDING_RADIUS,
        }
    }

    pub fn is_building(self) -> bool {
        matches!(self, UnitKind::Tower | UnitKind::Building)
    }

    pub fn flies(self) -> bool {
        self == UnitKind::Aircraft
    }

    /// How it gets about: infantry climb the stairs machines have to drive around.
    fn going(self) -> Going {
        match self {
            UnitKind::Infantry => Going::OnFoot,
            UnitKind::Aircraft => Going::Flying,
            _ => Going::Driving,
        }
    }

    /// How it gets about on the ground, should it come down.
    fn going_on_the_ground(self) -> Going {
        match self {
            UnitKind::Infantry => Going::OnFoot,
            _ => Going::Driving,
        }
    }

    /// Its height above the ground. High enough for its sphere to clear everything down there.
    fn altitude(self) -> f32 {
        if self.flies() { CRUISE_ALTITUDE } else { 0.0 }
    }

    /// What a unit made for a test with nothing but its kind can take: as much as the role
    /// such a unit has.
    #[cfg(test)]
    pub fn max_health(self) -> f32 {
        match self {
            UnitKind::Infantry => 600.0,
            UnitKind::Vehicle => 2400.0,
            UnitKind::Aircraft => 900.0,
            UnitKind::Tower => 4000.0,
            UnitKind::Building => 2500.0,
        }
    }
}

const BUILDING_RADIUS: f32 = 54.31;
/// How much of what hits them soldiers on infantry rock take, as their rules' `Armour`'s
/// `50, InfRock` has it, and how many tiles farther they reach there: `InfRockRangeBonus`.
const INF_ROCK_HARM: f32 = 0.5;
const INF_ROCK_RANGE_BONUS: f32 = 2.0;
/// How near beyond touching a saboteur or infiltrator sent at something comes before it
/// blows itself up: well inside its blast.
const BOMB_MARGIN: f32 = 16.0;
/// Seconds what the deviator's gas hits fights for the deviator's side: the rules'
/// `DeviateDuration`. They give it twice in `[General]`, 400 and then 500 updates, and GAME.EXE
/// keeps the last it reads.
const DEVIATE_SECONDS: f32 = 500.0 / UPDATES_PER_SECOND;
/// How much of a shield comes back each second: the rules' `CanSelfRepairShield` of 1 an
/// update, for each of the kinds that have one.
const SHIELD_REPAIR: f32 = UPDATES_PER_SECOND;
/// Seconds a projector's replica takes to come into sight, its rules' `ReplicaProjectionTime`
/// of 20 updates, and to fade away, `ReplicaVanishTime` of 5; and how long it lasts, the
/// projector's `Lifespan` of 6000.
pub const REPLICA_APPEARS_SECONDS: f32 = 20.0 / UPDATES_PER_SECOND;
pub const REPLICA_FADES_SECONDS: f32 = 5.0 / UPDATES_PER_SECOND;
pub const REPLICA_LIFESPAN_SECONDS: f32 = 6000.0 / UPDATES_PER_SECOND;
/// What a replica's shots do, whatever it fires: the rules' `ReplicaBulletDamage`, which they
/// leave at GAME.EXE's 100.
pub const REPLICA_BULLET_DAMAGE: f32 = 100.0;
/// How far ahead of a deployed projector, along +z where it faces, its replicas come up: 3
/// tiles, right before it (0x56fdb6). Once there they go on to where their nearest tile is 5
/// ahead (0x56ff30).
const REPLICA_AHEAD: f32 = 3.0 * CELL_SIDE;
const REPLICA_GOES_AHEAD: f32 = 5.0 * CELL_SIDE;
/// Seconds what the Atreides' hawk strikes flees the battle, and what the Ordos' lightning
/// strikes turns on its own side: the rules' `HawkStrikeDuration` of 500 updates and
/// `LightningDuration` of 300.
pub const HAWK_STRIKE_SECONDS: f32 = 500.0 / UPDATES_PER_SECOND;
pub const LIGHTNING_SECONDS: f32 = 300.0 / UPDATES_PER_SECOND;
/// How near the edge of the map what flees has to come to be gone over it.
const FLED_REACH: f32 = CELL_SIDE;
/// How many tiles a building sees: the rules' `ViewRange` of every one but the turrets.
const BUILDING_VIEW: f32 = 10.0;
/// How much substance a harvester holds when full.
pub const HARVESTER_LOAD: f32 = 100.0;
/// Seconds of eating the sand it takes a harvester to fill up, and how long it eats each spot
/// before it moves on to the next: our guesses, as the rules give no rate.
const HARVEST_SECONDS: f32 = 30.0;
pub const EAT_SECONDS: f32 = 6.0;
/// What each unit of substance is worth at a refinery, in credits.
const CREDITS_PER_SUBSTANCE: f32 = 7.0;
/// Seconds a harvester takes to empty a full load at a refinery.
pub const DUMP_SECONDS: f32 = 30.0;
/// How far around where it found the sand a harvester roams, and the least it goes each time.
const HARVEST_ROAM: f32 = 158.4;
const HARVEST_LEAST_STEP: f32 = 67.88;
/// How near the sand a harvester has to stop to go back to harvesting by itself.
const BY_THE_SAND: f32 = 2.0 * CELL_SIDE;
/// Where the middles of a refinery's three pads are, left, middle and right, as (across,
/// ahead) of its middle with its front ahead, before it is turned the way it faces: the
/// middles of each house's model's pads, the side ones slid out. The Ordos' stand further
/// out.
const REFINERY_PADS: [(Faction, [(f32, f32); 3]); 3] = [
    (
        Faction::Atreides,
        [(-121.65, 5.86), (-0.91, 45.43), (121.24, 7.26)],
    ),
    (
        Faction::Harkonnen,
        [(-121.58, 5.81), (-0.91, 45.43), (119.7, 4.88)],
    ),
    (
        Faction::Ordos,
        [(-121.68, 15.25), (-0.93, 54.31), (122.47, 16.12)],
    ),
];
/// Where a harvester stands to unload on each of a refinery's pads, left, middle and right, as
/// (across, ahead) like the pads: the middle of the six lights each house's model rings the
/// pad with, the side ones slid out, so that its back only comes up to the refinery.
const DOCKS: [(Faction, [(f32, f32); 3]); 3] = [
    (
        Faction::Atreides,
        [(-134.8, 18.68), (0.43, 83.96), (135.5, 16.03)],
    ),
    (
        Faction::Harkonnen,
        [(-134.8, 18.68), (0.17, 81.9), (135.5, 16.03)],
    ),
    (
        Faction::Ordos,
        [(-134.8, 28.05), (0.52, 81.52), (135.5, 25.4)],
    ),
];
/// The sub-houses' refineries, extras the rules make refineries all the same (`Refinery =
/// true`): the Ix', whose model is the Atreides refinery without its pads, and the Guild's.
const IX_REFINERY: &str = "IXRefinery";
const GUILD_REFINERY: &str = "GURefinery";
/// Where a harvester stands on the Guild refinery's one pad, as (across, ahead) like the docks:
/// as far on from the pad's middle, its model's apron at (1.5, 44.6), as on the Atreides
/// refinery's middle pad, the model having no lights round it to say. The side pads its rules
/// list lie off its squares, copied from the houses'.
const GUILD_DOCK: (f32, f32) = (2.84, 83.1);
/// How far each of a refinery's pads is turned from straight ahead: the side ones 54 degrees
/// out, as the models have them.
pub const REFINERY_PAD_TURNS: [f32; 3] = [-0.942_477_8, 0.0, 0.942_477_8];
/// The order a refinery comes by its pads: the middle one it is built with, then those its
/// model slides out as its first and its second upgrade, the right one and the left one.
const REFINERY_PAD_ORDER: [usize; 3] = [1, 2, 0];
/// Seconds one that goes invisible only standing still takes to, once it stops: the rules'
/// `StealthDelay` of 30 updates.
const STEALTH_DELAY: f32 = 1.2;
/// Seconds a refinery's pad takes to slide out once its upgrade is done: the ten frames of
/// its model's `Refinery Pad` sequences.
const REFINERY_PAD_SLIDES: f32 = 0.4;
/// How far in front of its pad a harvester stops to come round before it backs on, how fast it
/// backs on, and how close to its pad it has to come.
const PAD_APPROACH: f32 = 135.8;
const BACKING_SPEED: f32 = 45.25;
const ON_PAD: f32 = 0.9051;
/// How far out in front of a refinery a full harvester waits when all of its pads are taken.
const REFINERY_WAITS: f32 = 294.2;
/// How high a landing pad's deck stands, where a machine on it sits: its `RoofHeight` in the
/// rules, where the original's models of it have their decks.
pub fn pad_top() -> f32 {
    PAD_ROOF
}
const PAD_ROOF: f32 = 72.0;
/// Where on a landing pad what lands on it comes down, in the original's model of the pad as
/// its x and z: the middle of the ring of lights on its deck, ahead of the pad's middle, the
/// trolley behind it. The Harkonnen pad's ring lies a little farther back; a house with no
/// pad of its own on the disc has the Atreides'.
const PAD_LANDING: [(Faction, (f32, f32)); 2] = [
    (Faction::Atreides, (-0.49, -21.6)),
    (Faction::Harkonnen, (-1.27, -18.92)),
];
/// How far above where it stands an aircraft's model is: the rules' `HeightOffset` of every
/// ornithopter and gunship, which the original adds to the ground, or to a pad's
/// `RoofHeight`, to set one down (0x441a1a, 0x569385).
pub const AIRCRAFT_HEIGHT_OFFSET: f32 = 8.0;
/// How long a landing pad takes to load one rocket, in seconds: the rules' `RearmRate` of 50
/// updates, every which GAME.EXE gives each weapon of what stands on it a shot back.
const RELOAD_SECONDS: f32 = 50.0 / UPDATES_PER_SECOND;
/// How far from its pad a machine with rockets left no longer counts as using it.
const LEAVES_PAD: f32 = 67.88;
/// How close above its pad a machine has come to settle on it.
const OVER_PAD: f32 = 22.63;
/// How close to a pad a machine short of rockets gets a full one to make way, or goes to it.
const PAD_NEARBY: f32 = 452.5;
/// How far out, in rings so far apart, an MCV on the sand looks for upper ground to deploy on.
const DEPLOY_SEARCH_RINGS: usize = 60;
const DEPLOY_SEARCH_STEP: f32 = 54.31;
/// How far from its base's MCV a machine home from a mission sits down.
const HOME_BESIDE: f32 = 144.8;
/// How far out, in rings so far apart, a machine looks for higher ground to sit down on.
const HIGHER_GROUND_RINGS: usize = 10;
const HIGHER_GROUND_STEP: f32 = 67.88;
/// How far from a pad a machine waits for it to be free.
const PAD_BESIDE: f32 = 126.7;
/// How far from a pad a machine waiting for it no longer counts as beside it.
const PAD_WAITS: f32 = 203.6;
/// How far to one side of a group's middle its landing pad stands, and how far ahead of it.
#[cfg(test)]
const PAD_ALONG: f32 = -226.3;
#[cfg(test)]
const PAD_AHEAD: f32 = 99.56;
/// How far to the other side its MCV stands.
#[cfg(test)]
const MCV_ALONG: f32 = 362.0;
/// How much of its health something must have lost to smoke, to show black stains, and to burn.
pub const SMOKES_PAST: f32 = 0.25;
pub const STAINS_PAST: f32 = 0.4;
pub const BURNS_PAST: f32 = 0.7;
/// How many units a building can have waiting behind the one it is making.
const QUEUE_ROOM: usize = 30;
/// How far beyond its side the door of a building is.
const DOOR_MARGIN: f32 = 9.051;
/// How far out of a factory's door a new vehicle drives.
const DRIVE_OUT: f32 = 113.1;
/// How far behind a group's middle its buildings stand, and how far apart.
#[cfg(test)]
const BUILDINGS_BEHIND: f32 = 250.0;
#[cfg(test)]
const BUILDING_SPREAD: f32 = 208.2;
/// How high aircraft fly, in world units.
const CRUISE_ALTITUDE: f32 = 181.0;
/// World units per second that whatever lands goes up and comes down.
const CLIMB_SPEED: f32 = 113.1;
/// How near right above a vehicle a carryall must be to pick it up.
const LIFT_REACH: f32 = 13.58;
/// World units per second a carried vehicle is pulled up or let down, and how high it hangs.
const WINCH_SPEED: f32 = 135.8;
/// How far under a carryall the top of what it carries hangs, so that it clears it, and how far
/// under it even the lowest vehicle's feet are.
const HANGS_CLEAR: f32 = 12.22;
const HANGS_BELOW: f32 = 27.15;
/// How long an enemy vehicle fights a carryall that has hold of it before it can be lifted: the
/// rules' `AdvCarryallPickupEnemyDelay` of 60 updates, which GAME.EXE counts over it.
pub const STRUGGLE_SECONDS: f32 = 60.0 / UPDATES_PER_SECOND;
/// Radians it leans into the sharpest turn, and how quickly it gets there, per second.
const MOST_BANK: f32 = 0.6;
const BANK_RATE: f32 = 4.0;

/// One of the three levels of veterancy a kind of unit can reach, as its block in the rules
/// sets it: the score that reaches it, and what it changes. A level keeps what the levels
/// below it set, unless it sets that again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// The score that reaches it: the rules' `VeterancyLevel`.
    score: u32,
    /// Its `Health`, the most it has.
    health: Option<f32>,
    /// Its `Speed`, in the original's coordinates per update.
    speed: Option<f32>,
    /// Its `ExtraDamage`, the share more harm every weapon of it does, in hundredths.
    damage: Option<f32>,
    /// Its `ExtraArmour`, the share less harm it takes, in hundredths.
    armour: Option<f32>,
    /// Its `ExtraRange`, the share farther it fires, in hundredths.
    range: Option<f32>,
    /// Its `CanSelfRepair`, the health it wins back each update.
    repair: Option<f32>,
    /// Its `StealthedWhenStill`: it goes invisible.
    stealthed: bool,
}

impl Level {
    /// The score that reaches it.
    pub fn score(&self) -> u32 {
        self.score
    }

    const fn at(score: u32) -> Self {
        Level {
            score,
            health: None,
            speed: None,
            damage: None,
            armour: None,
            range: None,
            repair: None,
            stealthed: false,
        }
    }

    const fn health(self, health: f32) -> Self {
        Level {
            health: Some(health),
            ..self
        }
    }

    const fn speed(self, speed: f32) -> Self {
        Level {
            speed: Some(speed),
            ..self
        }
    }

    const fn damage(self, damage: f32) -> Self {
        Level {
            damage: Some(damage),
            ..self
        }
    }

    const fn armour(self, armour: f32) -> Self {
        Level {
            armour: Some(armour),
            ..self
        }
    }

    const fn range(self, range: f32) -> Self {
        Level {
            range: Some(range),
            ..self
        }
    }

    /// The rules give every unit that repairs itself `CanSelfRepair = 1`.
    const fn repairs(self) -> Self {
        Level {
            repair: Some(1.0),
            ..self
        }
    }

    const fn stealthed(self) -> Self {
        Level {
            stealthed: true,
            ..self
        }
    }
}

/// The levels most of the Harkonnen's and the Emperor's tank take: more damage, then repair,
/// then more damage still and armour.
const fn harder_then_mended(scores: [u32; 3]) -> [Level; 3] {
    [
        Level::at(scores[0]).damage(25.0),
        Level::at(scores[1]).repairs(),
        Level::at(scores[2]).damage(50.0).armour(50.0),
    ]
}

/// The levels the sub-houses', the Fremen and the Guild's take: more damage, then armour, then
/// repair.
const fn harder_then_armoured(scores: [u32; 3]) -> [Level; 3] {
    [
        Level::at(scores[0]).damage(50.0),
        Level::at(scores[1]).armour(50.0),
        Level::at(scores[2]).repairs(),
    ]
}

/// The levels the Ordos soldiers take: repair, then armour, then more damage.
const fn mended_then_armoured(scores: [u32; 3]) -> [Level; 3] {
    [
        Level::at(scores[0]).repairs(),
        Level::at(scores[1]).armour(50.0),
        Level::at(scores[2]).damage(50.0),
    ]
}

/// The levels the carriers take: armour, then speed, then more armour.
const fn carrier(speed: f32) -> [Level; 3] {
    [
        Level::at(8).armour(50.0),
        Level::at(20).speed(speed),
        Level::at(40).armour(75.0),
    ]
}

const VEHICLE_SCORES: [u32; 3] = [10, 24, 48];
const HK_TANK: [Level; 3] = harder_then_mended(VEHICLE_SCORES);
const AT_KINDJAL: [Level; 3] = [
    Level::at(2).health(800.0).damage(50.0),
    Level::at(10).repairs(),
    Level::at(20).damage(100.0),
];
const AT_INFANTRY: [Level; 3] = [
    Level::at(5).health(800.0).damage(50.0),
    Level::at(10).repairs(),
    Level::at(20).armour(50.0),
];
const AT_SNIPER: [Level; 3] = [
    Level::at(4).armour(50.0),
    Level::at(12).repairs(),
    Level::at(30).stealthed(),
];
const HK_LIGHT_INF: [Level; 3] = harder_then_mended([3, 10, 20]);
const HK_INFANTRY: [Level; 3] = harder_then_mended([4, 10, 20]);
const HK_ENGINEER: [Level; 3] = [
    Level::at(2).armour(25.0),
    Level::at(6).armour(50.0),
    Level::at(12).armour(75.0),
];
const OR_MORTAR: [Level; 3] = mended_then_armoured([4, 10, 20]);
const OR_CHEMICAL: [Level; 3] = mended_then_armoured([3, 10, 20]);
const GENERAL: [Level; 3] = harder_then_mended([5, 10, 20]);
const HK_DEVASTATOR: [Level; 3] = harder_then_mended([13, 30, 60]);
const HK_BUZZSAW: [Level; 3] = [
    Level::at(8).speed(12.0),
    Level::at(20).repairs(),
    Level::at(40).damage(50.0).armour(50.0),
];
const AT_TRIKE: [Level; 3] = [
    Level::at(8).armour(50.0),
    Level::at(20).speed(20.0),
    Level::at(40).damage(50.0).range(50.0),
];
const AT_MONGOOSE: [Level; 3] = [
    Level::at(10).damage(50.0).armour(50.0),
    Level::at(24).range(50.0),
    Level::at(48).damage(75.0),
];
const AT_ORNI: [Level; 3] = [
    Level::at(10).damage(25.0),
    Level::at(24).speed(30.0),
    Level::at(48).damage(50.0).armour(50.0),
];
/// The Atreides air drone's, and the Guild's NIAP's after it.
const AT_ADP: [Level; 3] = [
    Level::at(10).damage(25.0).armour(50.0),
    Level::at(24).range(50.0),
    Level::at(48).damage(50.0),
];
const AT_SONIC_TANK: [Level; 3] = [
    Level::at(13).damage(50.0),
    Level::at(30).armour(50.0),
    Level::at(60).damage(25.0).range(50.0),
];
const AT_MINOTAURUS: [Level; 3] = [
    Level::at(10).armour(50.0).damage(50.0),
    Level::at(24).armour(75.0),
    Level::at(48).damage(75.0),
];
const OR_LASER_TANK: [Level; 3] = [
    Level::at(10).armour(50.0),
    Level::at(24).range(50.0),
    Level::at(48).damage(50.0),
];
const OR_DUST_SCOUT: [Level; 3] = [
    Level::at(8).armour(50.0),
    Level::at(20).armour(75.0),
    Level::at(40).damage(50.0).range(50.0),
];
const OR_KOBRA: [Level; 3] = [
    Level::at(13).armour(50.0),
    Level::at(30).damage(50.0),
    Level::at(60).speed(12.0).damage(75.0),
];
const OR_DEVIATOR: [Level; 3] = [
    Level::at(10).armour(50.0),
    Level::at(24).range(25.0),
    Level::at(48).armour(75.0),
];
const TL_CONTAMINATOR: [Level; 3] = [
    Level::at(4).armour(25.0),
    Level::at(10).armour(50.0),
    Level::at(20).armour(75.0),
];
const SUB_HOUSE_SMALL: [Level; 3] = harder_then_armoured([4, 8, 16]);
const SARDAUKAR: [Level; 3] = harder_then_armoured([6, 16, 32]);
const ADV_SARDAUKAR: [Level; 3] = [
    Level::at(6).damage(50.0),
    Level::at(16).armour(50.0),
    Level::at(32).repairs(),
];
const FREMEN: [Level; 3] = harder_then_armoured([4, 14, 28]);
const GU_NIAB_TANK: [Level; 3] = harder_then_armoured([18, 20, 40]);
/// What the machines that mend themselves from the first mend by each update, their rules'
/// `CanSelfRepair`: every Ordos machine, the Ix ones and the NIAB tank.
const SELF_REPAIR: f32 = 1.0;
const SM_QUAD: [Level; 3] = harder_then_armoured([6, 14, 28]);

/// How much a computer's side makes of each kind as a threat, the rules' `AIThreat`, the last
/// a kind's entry gives as GAME.EXE reads them (0x528110).
const AI_THREATS: [(&str, u8); 78] = [
    ("HKFlameTurret", 80),
    ("HKGunTurret", 100),
    ("ATPillBox", 80),
    ("ATRocketTurret", 100),
    ("ORPopUpTurret", 100),
    ("ORGasTurret", 80),
    ("IXMegaCannon", 100),
    ("GUMegaCannon", 100),
    ("Harvester", 5),
    ("MCV", 5),
    ("ATKindjal", 50),
    ("ATInfantry", 20),
    ("ATScout", 0),
    ("ATSniper", 30),
    ("ATEngineer", 100),
    ("HKLightInf", 20),
    ("HKFlamer", 40),
    ("HKTrooper", 40),
    ("HKScout", 0),
    ("HKEngineer", 100),
    ("ORMortar", 40),
    ("ORChemical", 20),
    ("ORScout", 0),
    ("ORAATrooper", 40),
    ("ORSaboteur", 50),
    ("OREngineer", 100),
    ("ORGeneral", 60),
    ("ATGeneral", 60),
    ("DukeAchillus", 60),
    ("HKGeneral", 60),
    ("IMGeneral", 60),
    ("IXScientist", 60),
    ("GUAdvisor", 60),
    ("TLScientist", 60),
    ("IXSlave", 40),
    ("CubScout", 40),
    ("ATMilitia", 40),
    ("HKDevastator", 100),
    ("HKFlame", 80),
    ("HKMissile", 85),
    ("HKAssault", 70),
    ("HKBuzzsaw", 50),
    ("HKGunship", 80),
    ("HKADP", 80),
    ("HKInkVine", 70),
    ("HKADVCarryall", 70),
    ("ATTrike", 50),
    ("ATAPC", 70),
    ("ATRepairUnit", 10),
    ("ATMongoose", 80),
    ("ATOrni", 80),
    ("ATADP", 60),
    ("ATSonicTank", 100),
    ("ATMinotaurus", 90),
    ("ATADVCarryall", 70),
    ("ORLaserTank", 60),
    ("ORDustScout", 50),
    ("ORAPC", 70),
    ("ORKobra", 90),
    ("OREITS", 80),
    ("ORADP", 70),
    ("ORDeviator", 100),
    ("ORADVCarryall", 70),
    ("TLLeech", 90),
    ("TLContaminator", 70),
    ("IXProjector", 50),
    ("IXInfiltrator", 80),
    ("IMSardaukar", 70),
    ("IMTank", 60),
    ("IMADVSardaukar", 70),
    ("FRFremen", 70),
    ("FRADVFremen", 70),
    ("StoryFRFremen", 70),
    ("StoryFRADVFremen", 70),
    ("GUNIABTank", 100),
    ("GUMaker", 70),
    ("GUNIAP", 70),
    ("SMQuad", 60),
];

/// How many tiles out the range shown round each of these stands when it is selected, the
/// rules' `RangeIndicator`: what the rules give none, GAME.EXE shows none of (0x525ba5).
const RANGE_INDICATORS: [(&str, u8); 9] = [
    ("HKFlameTurret", 8),
    ("HKGunTurret", 10),
    ("ATPillBox", 9),
    ("ATRocketTurret", 12),
    ("ORPopUpTurret", 9),
    ("ORGasTurret", 14),
    ("TLTurret", 10),
    ("HKADP", 10),
    ("ORADP", 10),
];

/// What killing one of these earns, the rules' `Score`, for those the rules name and that are
/// no part of ours.
const SCORES: [(&str, u32); 32] = [
    ("HKFactoryFrigate", 3),
    ("ATFactoryFrigate", 3),
    ("ORFactoryFrigate", 3),
    ("TLTurret", 3),
    ("IXMegaCannon", 3),
    ("GUMegaCannon", 3),
    ("IXRefinery", 4),
    ("GPINSpotlight", 3),
    ("INBuggyWreck", 3),
    ("INHarvesterWreck", 3),
    ("INMedicalWreck", 3),
    ("INSandCrawlerWreck", 3),
    ("IXWindtrap", 2),
    ("INTLWindtrap", 2),
    ("ORGeneral", 4),
    ("ATGeneral", 4),
    ("DukeAchillus", 4),
    ("IMGeneral", 4),
    ("IXScientist", 4),
    ("GUAdvisor", 4),
    ("TLScientist", 4),
    ("IXSlave", 2),
    ("CubScout", 1),
    ("ATMilitia", 2),
    ("StuntFrigate", 3),
    ("TLINFlyer", 3),
    ("GUScavenger", 3),
    ("IMAPC", 3),
    ("IMTank", 4),
    ("GUNIAP", 2),
    ("SMQuad", 3),
    ("StuntATADVCarryall", 3),
];

/// Every role but the palaces, which are one a house.
const ALL_ROLES: [Role; 74] = [
    Role::AtInfantry,
    Role::Scout,
    Role::AtSniper,
    Role::Engineer,
    Role::AtKindjal,
    Role::HkAssault,
    Role::AtRepairUnit,
    Role::Mcv,
    Role::Harvester,
    Role::HkInkVine,
    Role::HkMissile,
    Role::AtMongoose,
    Role::AtMinotaurus,
    Role::AdvCarryall,
    Role::Carryall,
    Role::HkAdp,
    Role::AtAdp,
    Role::AtOrni,
    Role::HkGunship,
    Role::OrAdp,
    Role::OrEits,
    Role::HkLightInf,
    Role::HkTrooper,
    Role::OrSaboteur,
    Role::OrMortar,
    Role::AtTrike,
    Role::HkBuzzsaw,
    Role::HkFlame,
    Role::HkDevastator,
    Role::OrDustScout,
    Role::OrLaserTank,
    Role::OrKobra,
    Role::OrApc,
    Role::AtApc,
    Role::HkFlamer,
    Role::OrChemical,
    Role::AtRocketTurret,
    Role::HkFlameTurret,
    Role::HkGunTurret,
    Role::AtPillbox,
    Role::OrGasTurret,
    Role::OrPopUpTurret,
    Role::Outpost,
    Role::Barracks,
    Role::Factory,
    Role::Hanger,
    Role::Helipad,
    Role::Refinery,
    Role::Wall,
    Role::Windtrap,
    Role::LaWindtrap,
    Role::Smelter,
    Role::Starport,
    Role::TlFleshVat,
    Role::IxResCentre,
    Role::GuPalace,
    Role::ImBarracks,
    Role::FrCamp,
    Role::FrFremen,
    Role::FrAdvFremen,
    Role::HkGeneral,
    Role::ImSardaukar,
    Role::TlContaminator,
    Role::IxInfiltrator,
    Role::GuMaker,
    Role::GuNiabTank,
    Role::OrDeviator,
    Role::IxProjector,
    Role::OrAaTrooper,
    Role::AtSonicTank,
    Role::ImAdvSardaukar,
    Role::TlLeech,
    Role::WormRider,
    Role::SurfaceWorm,
];

/// Every kind there is: our roles, the props and scenery, and the extras.
pub fn every_role() -> impl Iterator<Item = Role> {
    ALL_ROLES
        .into_iter()
        .chain(Prop::ALL.into_iter().map(Role::Prop))
        .chain((0..SCENERY.len() as u8).map(|i| Role::Prop(Prop::Scenery(Scenery(i)))))
        .chain((0..EXTRAS.len() as u8).map(|i| Role::Extra(Extra(i))))
}

/// Every name `Role::named` knows a kind by, as the rules write it, sorted, each once: a kind
/// each house has under each house's, and the rules' own sections' names for ours, such as
/// `MCV` and `HKSmWindtrap`.
pub fn rules_names() -> Vec<String> {
    const HOUSES: [Faction; 3] = [Faction::Atreides, Faction::Harkonnen, Faction::Ordos];
    let mut names: Vec<String> = every_role()
        .flat_map(|role| HOUSES.map(|house| role.rules_section(house)))
        .chain(FIGURES.iter().map(|&(section, ..)| section.to_string()))
        .filter(|name| Role::named(name).is_some())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The units GAME.EXE buys a territory battle's starting forces from (its
/// AddStartingUnitsToWorld): each of the three houses' that the rules give a
/// `ReinforcementValue`, by its rules name, with its `TechLevel` and that value.
const STARTING_UNITS: [(&str, u32, i32); 27] = [
    ("ATInfantry", 1, 1),
    ("ATSniper", 2, 2),
    ("ATTrike", 2, 5),
    ("ATMongoose", 3, 6),
    ("ATKindjal", 4, 3),
    ("ATAPC", 4, 6),
    ("ATRepairUnit", 5, 6),
    ("ATMinotaurus", 5, 7),
    ("ATSonicTank", 7, 10),
    ("HKLightInf", 1, 1),
    ("HKTrooper", 2, 2),
    ("HKBuzzsaw", 2, 5),
    ("HKAssault", 3, 6),
    ("HKFlamer", 4, 3),
    ("HKFlame", 4, 6),
    ("HKMissile", 5, 7),
    ("HKInkVine", 5, 7),
    ("HKDevastator", 7, 10),
    ("ORChemical", 1, 1),
    ("ORAATrooper", 2, 2),
    ("ORDustScout", 2, 5),
    ("ORLaserTank", 3, 6),
    ("ORMortar", 4, 3),
    ("ORAPC", 4, 6),
    ("ORSaboteur", 5, 6),
    ("ORKobra", 5, 7),
    ("ORDeviator", 7, 10),
];

/// The units a side of this house starts a territory's battle with, as GAME.EXE buys them
/// for the worth the rules give it: each picked at random among the house's units up to its
/// tech level and paid for with its `ReinforcementValue`, one that would take the worth left
/// below -1 passed over, until none is left.
pub fn starting_units(
    house: Faction,
    tech: u32,
    mut worth: i32,
    random: &mut u32,
) -> Vec<(Role, Faction)> {
    let offered: Vec<((Role, Faction), i32)> = STARTING_UNITS
        .iter()
        .filter(|&&(_, level, _)| level <= tech)
        .filter_map(|&(name, _, value)| Some((Role::named(name)?, value)))
        .filter(|&((_, of), _)| of == house)
        .collect();
    let mut bought = Vec::new();
    while worth > 0 && !offered.is_empty() {
        let (unit, value) = offered[crate::battlefield::xorshift(random) as usize % offered.len()];
        if worth - value >= -1 {
            worth -= value;
            bought.push(unit);
        }
    }
    bought
}

/// A line of one of the rules' tables, by what of ours, and whose, its section's name means.
fn named<T>((name, value): (&str, T)) -> Option<((Role, Faction), T)> {
    Some((Role::named(name)?, value))
}

/// What one of the rules' tables gives a kind for one of a house's: the house's own line for
/// it if the houses' differ, else the first the table gives it.
fn houses_own<T>(
    lines: impl IntoIterator<Item = ((Role, Faction), T)>,
    role: Role,
    house: Faction,
) -> Option<T> {
    let mut first = None;
    for ((_, of), value) in lines.into_iter().filter(|&((r, _), _)| r == role) {
        if of == house {
            return Some(value);
        }
        first = first.or(Some(value));
    }
    first
}

/// Who owns what is no side's, as a map's barrels and wrecks: no side's index, so nobody's
/// friend or enemy. It is attacked only when ordered to.
pub const NEUTRAL: usize = 15;

/// Whether a townsperson is a man or a woman, as the original has a model of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gender {
    Male,
    Female,
}

/// What a map has standing on it besides the sides' bases: the original's incidentals, which
/// are no side's, and the factory frigates that have come down on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Barrel,
    Drum,
    FactoryFrigate,
    Spotlight,
    GreenSmoke,
    CrawlerWreck,
    HarvesterWreck,
    BuggyWreck,
    HungFigure,
    /// The rest of what stands about the maps: towns' houses, trees, tents, wrecks, smoke.
    Scenery(Scenery),
}

/// One of the kinds of scenery the maps stand about, as the original's rules have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scenery(u8);

/// What the rules say of a kind of scenery: its name in them, what it is called, its
/// `Health`, the squares across and deep its `Occupy` has, and its `RoofHeight` where it has
/// one, else as high as a wreck's.
struct SceneryKind {
    rules_name: &'static str,
    name: &'static str,
    health: f32,
    plot: (i32, i32),
    roof: f32,
}

#[rustfmt::skip]
const SCENERY: [SceneryKind; 60] = [
    SceneryKind { rules_name: "AKINDrKynes", name: "Kynes's Station", health: 1000.0, plot: (3, 4), roof: 80.0 },
    SceneryKind { rules_name: "AKINNoddingDonkey", name: "Pump", health: 1000.0, plot: (2, 7), roof: 80.0 },
    SceneryKind { rules_name: "AKINhungfigure", name: "Hanged Figure", health: 1000.0, plot: (1, 1), roof: 80.0 },
    SceneryKind { rules_name: "AKINhungfigure3", name: "Hanged Figure", health: 1000.0, plot: (1, 1), roof: 80.0 },
    SceneryKind { rules_name: "AKINhungfigure4", name: "Hanged Figure", health: 1000.0, plot: (2, 3), roof: 80.0 },
    SceneryKind { rules_name: "ATINHouse2", name: "House", health: 1000.0, plot: (4, 3), roof: 80.0 },
    SceneryKind { rules_name: "ATINHouse3", name: "House", health: 1000.0, plot: (4, 4), roof: 80.0 },
    SceneryKind { rules_name: "ATINHouse4", name: "House", health: 1000.0, plot: (6, 2), roof: 80.0 },
    SceneryKind { rules_name: "ATINStPauls", name: "Cathedral", health: 1000.0, plot: (7, 5), roof: 80.0 },
    SceneryKind { rules_name: "ATINSultan", name: "Palace", health: 1000.0, plot: (7, 5), roof: 80.0 },
    SceneryKind { rules_name: "BirdBuilding", name: "Vultures", health: 1000.0, plot: (1, 1), roof: 80.0 },
    SceneryKind { rules_name: "CNINATTree", name: "Tree", health: 1000.0, plot: (1, 1), roof: 80.0 },
    SceneryKind { rules_name: "CNINATTree2", name: "Tree", health: 1000.0, plot: (1, 1), roof: 80.0 },
    SceneryKind { rules_name: "CNINATTree3", name: "Tree", health: 1000.0, plot: (1, 1), roof: 80.0 },
    SceneryKind { rules_name: "CNINATTree4", name: "Tree", health: 1000.0, plot: (1, 1), roof: 80.0 },
    SceneryKind { rules_name: "GPSFXGreensmokeNL", name: "Smoke", health: 100000.0, plot: (1, 1), roof: 30.0 },
    SceneryKind { rules_name: "GPSFXLavasmoke", name: "Smoke", health: 100000.0, plot: (1, 1), roof: 30.0 },
    SceneryKind { rules_name: "GPSFXLavasmokeNL", name: "Smoke", health: 100000.0, plot: (1, 1), roof: 30.0 },
    SceneryKind { rules_name: "HKINApartments", name: "Apartments", health: 1000.0, plot: (3, 3), roof: 80.0 },
    SceneryKind { rules_name: "HKINGiediRef", name: "House", health: 1000.0, plot: (4, 4), roof: 80.0 },
    SceneryKind { rules_name: "HKINHouse", name: "House", health: 1000.0, plot: (7, 4), roof: 80.0 },
    SceneryKind { rules_name: "HKINHouse2", name: "House", health: 1000.0, plot: (5, 4), roof: 80.0 },
    SceneryKind { rules_name: "HKINHouse3", name: "House", health: 1000.0, plot: (5, 3), roof: 80.0 },
    SceneryKind { rules_name: "HKINHouse5", name: "House", health: 1000.0, plot: (4, 2), roof: 80.0 },
    SceneryKind { rules_name: "HKINHut", name: "Hut", health: 1000.0, plot: (3, 4), roof: 80.0 },
    SceneryKind { rules_name: "HKINMossPalace", name: "Palace", health: 1000.0, plot: (3, 3), roof: 80.0 },
    SceneryKind { rules_name: "HKINSultan", name: "Palace", health: 1000.0, plot: (7, 5), roof: 80.0 },
    SceneryKind { rules_name: "HKINTYower", name: "Tower", health: 1000.0, plot: (2, 2), roof: 80.0 },
    SceneryKind { rules_name: "HKINTennament", name: "Tenement", health: 1000.0, plot: (3, 2), roof: 80.0 },
    SceneryKind { rules_name: "HKINTennament2", name: "Tenement", health: 1000.0, plot: (2, 3), roof: 80.0 },
    SceneryKind { rules_name: "HKINTownhall", name: "Town Hall", health: 1000.0, plot: (4, 4), roof: 80.0 },
    SceneryKind { rules_name: "HKINTrafford", name: "Hall", health: 1000.0, plot: (5, 4), roof: 80.0 },
    SceneryKind { rules_name: "HKINTwafford", name: "Hall", health: 1000.0, plot: (5, 4), roof: 80.0 },
    SceneryKind { rules_name: "HLINElectricVent", name: "Vent", health: 1000.0, plot: (6, 6), roof: 80.0 },
    SceneryKind { rules_name: "HLINLighGate", name: "Lightning Gate", health: 1000.0, plot: (5, 1), roof: 80.0 },
    SceneryKind { rules_name: "HLINMHut2", name: "Hut", health: 1000.0, plot: (3, 2), roof: 80.0 },
    SceneryKind { rules_name: "HLINMhut", name: "Hut", health: 1000.0, plot: (4, 3), roof: 80.0 },
    SceneryKind { rules_name: "HLINOxygen", name: "Oxygen Plant", health: 3000.0, plot: (8, 7), roof: 80.0 },
    SceneryKind { rules_name: "INCrash", name: "Crash Wreckage", health: 10.0, plot: (3, 3), roof: 80.0 },
    SceneryKind { rules_name: "INFRCampFire", name: "Camp Fire", health: 1000.0, plot: (1, 1), roof: 80.0 },
    SceneryKind { rules_name: "INFRTent", name: "Tent", health: 1000.0, plot: (3, 3), roof: 80.0 },
    SceneryKind { rules_name: "INFRTent2", name: "Tent", health: 1000.0, plot: (3, 3), roof: 80.0 },
    SceneryKind { rules_name: "INHouse", name: "House", health: 1000.0, plot: (2, 3), roof: 80.0 },
    SceneryKind { rules_name: "INMartHouse", name: "House", health: 1000.0, plot: (5, 3), roof: 80.0 },
    SceneryKind { rules_name: "INMartHouse2", name: "House", health: 1000.0, plot: (5, 3), roof: 80.0 },
    SceneryKind { rules_name: "INMedicalWreck", name: "Wrecked Medical Vehicle", health: 2000.0, plot: (2, 2), roof: 80.0 },
    SceneryKind { rules_name: "INPalace", name: "Palace", health: 1000.0, plot: (5, 4), roof: 80.0 },
    SceneryKind { rules_name: "INStore", name: "Store", health: 1000.0, plot: (2, 2), roof: 80.0 },
    SceneryKind { rules_name: "INStore2", name: "Store", health: 1000.0, plot: (2, 2), roof: 80.0 },
    SceneryKind { rules_name: "INWorkshop", name: "Workshop", health: 1000.0, plot: (1, 3), roof: 80.0 },
    SceneryKind { rules_name: "IXTransport", name: "Wreck", health: 1000.0, plot: (2, 4), roof: 80.0 },
    SceneryKind { rules_name: "ORINBubbleHouse", name: "House", health: 1000.0, plot: (3, 3), roof: 80.0 },
    SceneryKind { rules_name: "ORINIndi", name: "Factory", health: 1000.0, plot: (7, 6), roof: 80.0 },
    SceneryKind { rules_name: "ORINTower", name: "Tower", health: 1000.0, plot: (2, 2), roof: 80.0 },
    SceneryKind { rules_name: "ORINTower2", name: "Tower", health: 1000.0, plot: (2, 2), roof: 80.0 },
    SceneryKind { rules_name: "ORINTownhall", name: "Town Hall", health: 1000.0, plot: (5, 4), roof: 80.0 },
    SceneryKind { rules_name: "ORINhall", name: "Hall", health: 1000.0, plot: (9, 6), roof: 80.0 },
    SceneryKind { rules_name: "SMStarport", name: "Starport", health: 1000.0, plot: (8, 11), roof: 70.0 },
    SceneryKind { rules_name: "Seaguls", name: "Seagulls", health: 1000.0, plot: (1, 1), roof: 80.0 },
    SceneryKind { rules_name: "TLTransport", name: "Wreck", health: 1000.0, plot: (2, 4), roof: 80.0 },
];

impl Scenery {
    /// The kind of scenery of this name in the rules, if it is one.
    fn named(name: &str) -> Option<Self> {
        let at = SCENERY.iter().position(|kind| kind.rules_name == name)?;
        Some(Scenery(at as u8))
    }

    fn kind(self) -> &'static SceneryKind {
        &SCENERY[usize::from(self.0)]
    }

    /// What the original's rules call it.
    pub fn rules_name(self) -> &'static str {
        self.kind().rules_name
    }
}

/// A kind of the rules' that the maps and the missions' scripts put down and that has no
/// part of its own here: the incidental vehicles, folk, beasts and buildings, the sub-houses'
/// units and buildings, and the like; by its entry in `EXTRAS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Extra(u8);

/// An extra kind as the original's rules have it, its speed and turn per update as they give
/// them, and how many cells it covers across and down as its `Occupy` rows do. A great house's
/// is that house's, a sub-house's none's; an incidental one is nobody's. The rules give the
/// Fremen biker and the Tleilaxu walker no `Health`: they have the other incidental
/// vehicles' 1500.
struct ExtraKind {
    rules_name: &'static str,
    name: &'static str,
    kind: UnitKind,
    house: Option<Faction>,
    incidental: bool,
    health: f32,
    speed: f32,
    turn: f32,
    armour: Armour,
    view: f32,
    crushes: bool,
    weapon: WeaponKind,
    plot: (i32, i32),
    roof: f32,
}

#[rustfmt::skip]
const EXTRAS: [ExtraKind; 64] = [
    ExtraKind { rules_name: "INYak", name: "Yak", kind: UnitKind::Vehicle, house: None, incidental: true, health: 500.0, speed: 2.0, turn: 0.05, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "INYakHauder", name: "Yak Hauler", kind: UnitKind::Vehicle, house: None, incidental: true, health: 500.0, speed: 2.0, turn: 0.05, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "INYakRider", name: "Yak Rider", kind: UnitKind::Vehicle, house: None, incidental: true, health: 500.0, speed: 2.0, turn: 0.05, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "ATGeneral", name: "Atreides General", kind: UnitKind::Infantry, house: Some(Faction::Atreides), incidental: false, health: 1000.0, speed: 6.0, turn: 0.2, armour: Armour::Earplugs, view: 7.0, crushes: false, weapon: WeaponKind::Bullet, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "ATMilitia", name: "Militia", kind: UnitKind::Infantry, house: Some(Faction::Atreides), incidental: false, health: 300.0, speed: 6.0, turn: 0.2, armour: Armour::None, view: 7.0, crushes: false, weapon: WeaponKind::Bullet, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "ATINBrancastle", name: "Bran Castle", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (6, 6), roof: 80.0 },
    ExtraKind { rules_name: "BeaconFlare", name: "Beacon Flare", kind: UnitKind::Building, house: None, incidental: true, health: 3200.0, speed: 0.0, turn: 0.0, armour: Armour::Heavy, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "FakeHarvester", name: "Harvester", kind: UnitKind::Vehicle, house: None, incidental: false, health: 4500.0, speed: 4.0, turn: 0.15, armour: Armour::Harvester, view: 4.0, crushes: true, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "GURefinery", name: "Guild Refinery", kind: UnitKind::Building, house: None, incidental: false, health: 3000.0, speed: 0.0, turn: 0.0, armour: Armour::Heavy, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (7, 9), roof: 80.0 },
    ExtraKind { rules_name: "GUWormhead", name: "Worm Head", kind: UnitKind::Building, house: None, incidental: false, health: 50000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (7, 19), roof: 80.0 },
    ExtraKind { rules_name: "GUbubble", name: "Guild Bubble", kind: UnitKind::Building, house: None, incidental: false, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 5), roof: 80.0 },
    ExtraKind { rules_name: "Guglasstank", name: "Glass Tank", kind: UnitKind::Building, house: None, incidental: false, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 6), roof: 80.0 },
    ExtraKind { rules_name: "GUMegaCannon", name: "Mega Cannon", kind: UnitKind::Tower, house: None, incidental: false, health: 2700.0, speed: 0.0, turn: 0.0, armour: Armour::Heavy, view: 10.0, crushes: false, weapon: WeaponKind::MegaPlasma, plot: (4, 4), roof: 20.0 },
    ExtraKind { rules_name: "GUNIAP", name: "NIAP", kind: UnitKind::Aircraft, house: None, incidental: false, health: 1200.0, speed: 6.0, turn: 0.05, armour: Armour::Aircraft, view: 4.0, crushes: false, weapon: WeaponKind::Missile, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "GUpyramid", name: "Guild Pyramid", kind: UnitKind::Building, house: None, incidental: false, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (6, 6), roof: 80.0 },
    ExtraKind { rules_name: "IMGeneral", name: "Imperial General", kind: UnitKind::Infantry, house: None, incidental: false, health: 750.0, speed: 4.0, turn: 0.2, armour: Armour::None, view: 7.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "IMMonument", name: "Monument", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (4, 4), roof: 80.0 },
    ExtraKind { rules_name: "INBuggy", name: "Buggy", kind: UnitKind::Vehicle, house: None, incidental: true, health: 1500.0, speed: 3.0, turn: 0.05, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "INFRBiker", name: "Fremen Biker", kind: UnitKind::Vehicle, house: None, incidental: true, health: 1500.0, speed: 12.0, turn: 0.3, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "INGUJackelHouse", name: "Jackal House", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 2), roof: 80.0 },
    ExtraKind { rules_name: "INIMShed", name: "Shed", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 3), roof: 80.0 },
    ExtraKind { rules_name: "INIMShed2", name: "Shed", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 3), roof: 80.0 },
    ExtraKind { rules_name: "INIXDome", name: "Dome", kind: UnitKind::Building, house: None, incidental: true, health: 100.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 3), roof: 80.0 },
    ExtraKind { rules_name: "INIXTower", name: "Tower", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 3), roof: 80.0 },
    ExtraKind { rules_name: "INIXTower2", name: "Tower", kind: UnitKind::Building, house: None, incidental: true, health: 100.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (2, 2), roof: 80.0 },
    ExtraKind { rules_name: "INIXTransport", name: "Ix Transport", kind: UnitKind::Vehicle, house: None, incidental: true, health: 1500.0, speed: 3.0, turn: 0.05, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "INMedicalVehicle", name: "Medical Vehicle", kind: UnitKind::Vehicle, house: None, incidental: true, health: 1500.0, speed: 4.0, turn: 0.05, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "INSandCrawler", name: "Sand Crawler", kind: UnitKind::Vehicle, house: None, incidental: true, health: 1500.0, speed: 3.0, turn: 0.05, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "INTLTransport", name: "Tleilaxu Transport", kind: UnitKind::Vehicle, house: None, incidental: true, health: 1500.0, speed: 3.0, turn: 0.05, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "INTLWalker", name: "Tleilaxu Walker", kind: UnitKind::Vehicle, house: None, incidental: true, health: 1500.0, speed: 3.0, turn: 0.05, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "INTLWindtrap", name: "Windtrap", kind: UnitKind::Building, house: None, incidental: true, health: 1500.0, speed: 0.0, turn: 0.0, armour: Armour::Building, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (2, 2), roof: 70.0 },
    ExtraKind { rules_name: "IXMegaCannon", name: "Mega Cannon", kind: UnitKind::Tower, house: None, incidental: false, health: 2700.0, speed: 0.0, turn: 0.0, armour: Armour::Heavy, view: 10.0, crushes: false, weapon: WeaponKind::MegaPlasma, plot: (4, 4), roof: 20.0 },
    ExtraKind { rules_name: "IXWall", name: "Wall", kind: UnitKind::Building, house: None, incidental: false, health: 2000.0, speed: 0.0, turn: 0.0, armour: Armour::Building, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "IXRefinery", name: "Ix Refinery", kind: UnitKind::Building, house: None, incidental: false, health: 3000.0, speed: 0.0, turn: 0.0, armour: Armour::Building, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (11, 10), roof: 80.0 },
    ExtraKind { rules_name: "IXScientist", name: "Ix Scientist", kind: UnitKind::Infantry, house: None, incidental: false, health: 700.0, speed: 2.0, turn: 0.2, armour: Armour::None, view: 7.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "IXSlave", name: "Slave", kind: UnitKind::Infantry, house: None, incidental: false, health: 300.0, speed: 2.0, turn: 0.2, armour: Armour::None, view: 7.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "IXWindtrap", name: "Windtrap", kind: UnitKind::Building, house: None, incidental: false, health: 3000.0, speed: 0.0, turn: 0.0, armour: Armour::Building, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (2, 2), roof: 70.0 },
    ExtraKind { rules_name: "SMQuad", name: "Quad", kind: UnitKind::Vehicle, house: None, incidental: true, health: 1000.0, speed: 6.0, turn: 0.175, armour: Armour::Light, view: 4.0, crushes: false, weapon: WeaponKind::TowerRockets, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "StuntATADVCarryall", name: "Carryall", kind: UnitKind::Vehicle, house: Some(Faction::Atreides), incidental: false, health: 900.0, speed: 17.0, turn: 0.1, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "TLINGreenhouse", name: "Greenhouse", kind: UnitKind::Building, house: None, incidental: true, health: 10.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 0.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (4, 4), roof: 80.0 },
    ExtraKind { rules_name: "TLScientist", name: "Tleilaxu Scientist", kind: UnitKind::Infantry, house: None, incidental: false, health: 700.0, speed: 2.0, turn: 0.2, armour: Armour::None, view: 7.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "TLTurret", name: "Tleilaxu Turret", kind: UnitKind::Tower, house: None, incidental: false, health: 3000.0, speed: 0.0, turn: 0.0, armour: Armour::Heavy, view: 10.0, crushes: false, weapon: WeaponKind::TowerGun, plot: (2, 2), roof: 80.0 },
    ExtraKind { rules_name: "Whale", name: "Whale", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },    // Last, as a saved battle keeps an extra kind by its place here.
    ExtraKind { rules_name: "DukeAchillus", name: "Duke Achillus", kind: UnitKind::Infantry, house: Some(Faction::Atreides), incidental: false, health: 3500.0, speed: 6.0, turn: 0.2, armour: Armour::Earplugs, view: 7.0, crushes: false, weapon: WeaponKind::Bullet, plot: (1, 1), roof: 80.0 },
    // Put down by no map or script, but there for the console's `add`: the rest of the
    // rules' units and buildings that the disc has a model of. A view range the rules do not
    // give is a flyer's 4.
    ExtraKind { rules_name: "GUScavenger", name: "Guild Flyer", kind: UnitKind::Aircraft, house: None, incidental: false, health: 2000.0, speed: 20.0, turn: 0.1, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "IMTank", name: "Imperial Sardaukar Tank", kind: UnitKind::Vehicle, house: None, incidental: false, health: 2000.0, speed: 6.0, turn: 0.175, armour: Armour::Heavy, view: 4.0, crushes: true, weapon: WeaponKind::Cannon, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "IMAPC", name: "Imperial Sardaukar APC", kind: UnitKind::Vehicle, house: None, incidental: false, health: 1200.0, speed: 8.0, turn: 0.1, armour: Armour::Medium, view: 4.0, crushes: true, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "ORGeneral", name: "Ordos General", kind: UnitKind::Infantry, house: Some(Faction::Ordos), incidental: false, health: 700.0, speed: 2.0, turn: 0.2, armour: Armour::None, view: 7.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "GUAdvisor", name: "Spacing Guild Operative", kind: UnitKind::Infantry, house: None, incidental: false, health: 700.0, speed: 2.0, turn: 0.2, armour: Armour::None, view: 7.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "CubScout", name: "Cub Scout", kind: UnitKind::Infantry, house: None, incidental: true, health: 200.0, speed: 6.0, turn: 0.2, armour: Armour::None, view: 20.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "IMDropShip", name: "Dropship", kind: UnitKind::Aircraft, house: None, incidental: false, health: 3000.0, speed: 8.0, turn: 0.1, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "TLINFlyer", name: "Tleilaxu Flyer", kind: UnitKind::Aircraft, house: None, incidental: false, health: 2000.0, speed: 20.0, turn: 0.1, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "StuntFrigate", name: "Frigate", kind: UnitKind::Aircraft, house: None, incidental: false, health: 2000.0, speed: 20.0, turn: 0.1, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "Frigate", name: "Frigate", kind: UnitKind::Aircraft, house: None, incidental: false, health: 100000.0, speed: 12.0, turn: 0.1, armour: Armour::Medium, view: 4.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (1, 1), roof: 80.0 },
    ExtraKind { rules_name: "HKINStepHouse", name: "Civilian Building", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (5, 4), roof: 80.0 },
    ExtraKind { rules_name: "HKINRockHouse", name: "Civilian Building", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 3), roof: 80.0 },
    ExtraKind { rules_name: "HKINPyramid", name: "Civilian Building", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 3), roof: 80.0 },
    ExtraKind { rules_name: "HKINHexhouse", name: "Civilian Building", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 3), roof: 80.0 },
    ExtraKind { rules_name: "HKINHammock", name: "Civilian Building", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 3), roof: 80.0 },
    ExtraKind { rules_name: "ORINOuthouse", name: "Civilian Building", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (4, 3), roof: 80.0 },
    ExtraKind { rules_name: "ORINSnakehouse", name: "Civilian Building", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (5, 7), roof: 80.0 },
    ExtraKind { rules_name: "ATINEagleHouse", name: "Civilian Building", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (3, 4), roof: 80.0 },
    ExtraKind { rules_name: "Ship", name: "Ship", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (2, 3), roof: 80.0 },
    ExtraKind { rules_name: "AKINSilo", name: "Civilian Building", kind: UnitKind::Building, house: None, incidental: true, health: 1000.0, speed: 0.0, turn: 0.0, armour: Armour::Light, view: 10.0, crushes: false, weapon: WeaponKind::Unarmed, plot: (2, 2), roof: 80.0 },
];

impl Extra {
    /// The extra kind of this name in the rules, if it is one.
    fn named(name: &str) -> Option<Self> {
        let at = EXTRAS
            .iter()
            .position(|kind| kind.rules_name.eq_ignore_ascii_case(name))?;
        Some(Extra(at as u8))
    }

    fn kind(self) -> &'static ExtraKind {
        &EXTRAS[usize::from(self.0)]
    }

    /// What the original's rules call it.
    pub fn rules_name(self) -> &'static str {
        self.kind().rules_name
    }

    /// Whether it is nobody's, as the rules' `Incidental` house is.
    pub fn is_incidental(self) -> bool {
        self.kind().incidental
    }

    /// The great house it is of, if it is one's.
    pub fn house(self) -> Option<Faction> {
        self.kind().house
    }
}

impl Prop {
    pub const ALL: [Prop; 9] = [
        Prop::Barrel,
        Prop::Drum,
        Prop::FactoryFrigate,
        Prop::Spotlight,
        Prop::GreenSmoke,
        Prop::CrawlerWreck,
        Prop::HarvesterWreck,
        Prop::BuggyWreck,
        Prop::HungFigure,
    ];

    /// The one the original's rules call by this name. Each house has a factory frigate.
    pub fn named(name: &str) -> Option<Self> {
        if ["ATFactoryFrigate", "ORFactoryFrigate"].contains(&name) {
            return Some(Prop::FactoryFrigate);
        }
        Self::ALL
            .into_iter()
            .find(|prop| prop.rules_name() == name)
            .or_else(|| Scenery::named(name).map(Prop::Scenery))
    }

    /// What the original's rules call it.
    pub fn rules_name(self) -> &'static str {
        match self {
            Prop::Scenery(scenery) => scenery.rules_name(),
            Prop::Barrel => "INBarrel1",
            Prop::Drum => "INBarrel2",
            Prop::FactoryFrigate => "HKFactoryFrigate",
            Prop::Spotlight => "GPINSpotlight",
            Prop::GreenSmoke => "GPSFXGreensmoke",
            Prop::CrawlerWreck => "INSandCrawlerWreck",
            Prop::HarvesterWreck => "INHarvesterWreck",
            Prop::BuggyWreck => "INBuggyWreck",
            Prop::HungFigure => "AKINhungfigure2",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Prop::Barrel | Prop::Drum => "Barrel",
            Prop::FactoryFrigate => "Factory Frigate",
            Prop::Spotlight => "Spotlight",
            Prop::GreenSmoke => "Smoke",
            // The game's `ObjectTips` for each.
            Prop::CrawlerWreck => "Wrecked Sandcrawler",
            Prop::HarvesterWreck => "Wrecked Harvester",
            Prop::BuggyWreck => "Wrecked Sand Buggy",
            Prop::HungFigure => "Hanged Figure",
            Prop::Scenery(scenery) => scenery.kind().name,
        }
    }

    /// The original's `Health` for it.
    fn health(self) -> f32 {
        match self {
            Prop::Barrel | Prop::Drum => 10.0,
            Prop::FactoryFrigate => 1500.0,
            Prop::Spotlight => 3000.0,
            Prop::GreenSmoke => 100_000.0,
            Prop::CrawlerWreck | Prop::HarvesterWreck | Prop::BuggyWreck => 2000.0,
            Prop::HungFigure => 1000.0,
            Prop::Scenery(scenery) => scenery.kind().health,
        }
    }

    /// The squares it stands on across and deep, as the original's `Occupy` has them: the
    /// Atreides' and Ordos' frigates are deeper than the Harkonnen's.
    fn plot_size(self, house: Faction) -> (i32, i32) {
        match self {
            Prop::Scenery(scenery) => scenery.kind().plot,
            Prop::FactoryFrigate if house == Faction::Harkonnen => (18, 6),
            Prop::FactoryFrigate => (18, 8),
            Prop::Spotlight | Prop::CrawlerWreck | Prop::HarvesterWreck | Prop::BuggyWreck => {
                (2, 2)
            }
            Prop::Barrel | Prop::Drum | Prop::GreenSmoke | Prop::HungFigure => (1, 1),
        }
    }

    /// How tall it is, in the original's coordinates: its `RoofHeight` where it has one.
    fn roof_height(self, house: Faction) -> f32 {
        match self {
            Prop::Scenery(scenery) => scenery.kind().roof,
            Prop::FactoryFrigate => match house {
                Faction::Atreides => 135.0,
                Faction::Ordos => 115.0,
                _ => 145.0,
            },
            Prop::Spotlight | Prop::CrawlerWreck | Prop::HarvesterWreck | Prop::BuggyWreck => 80.0,
            Prop::HungFigure => 60.0,
            Prop::Barrel | Prop::Drum | Prop::GreenSmoke => 30.0,
        }
    }

    /// Whether it blows up when destroyed, as the original's barrels do with their
    /// `BarrelBomb`.
    pub fn blows_up(self) -> bool {
        matches!(self, Prop::Barrel | Prop::Drum)
    }

    /// Whether it is no side's: all but a frigate, which is its house's.
    pub fn is_incidental(self) -> bool {
        self != Prop::FactoryFrigate
    }
}

/// What a unit is, beyond how it moves: this names it and decides what it starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    AtInfantry,
    /// Fast and unarmed.
    Scout,
    /// Fires slowly, but far and hard.
    AtSniper,
    /// Takes enemy buildings over by reaching them.
    Engineer,
    /// Fires a pistol, or stands deployed and fires a cannon.
    AtKindjal,
    HkAssault,
    /// Unarmed, and fixes friendly vehicles nearby.
    AtRepairUnit,
    /// The huge main vehicle on four tracks. It deploys into the building that lets its owner
    /// build buildings, and packs up again to drive somewhere else.
    Mcv,
    /// Unarmed, on four tracks, with its cockpit up on a beam out in front: it drives over
    /// the sand scooping up substance, and takes it to a refinery once it is full.
    Harvester,
    /// Lobs shells in a ballistic arc.
    HkInkVine,
    /// Fires a salvo of rockets from its two racks, then reloads for a long time.
    HkMissile,
    /// Walks on two legs and fires missiles.
    AtMongoose,
    /// Walks on two big legs and fires its four cannons in turn, then has to calm down.
    AtMinotaurus,
    /// Hangs in the air, unarmed, and carries friendly vehicles to where it is told.
    AdvCarryall,
    /// Unarmed, and goes about by itself, never told where: it circles until a harvester has a
    /// long way to go, then carries it there, out to the sand or back to a refinery.
    Carryall,
    /// Hangs in the air and fires an automatic gun at the air and the ground alike.
    HkAdp,
    /// A delta wing that can never stop: it circles where it was sent, and fires its missiles
    /// at enemy aircraft only.
    AtAdp,
    /// Sits on the ground until sent somewhere: it goes up, turns, flies there and sits again.
    AtOrni,
    /// A heavier, slower ornithopter whose rockets do far more harm.
    HkGunship,
    /// House Ordos's: cheap, unarmed and hanging in the air, it bursts into six rockets chasing the
    /// first enemy aircraft that comes near.
    OrAdp,
    /// House Ordos's: hangs in the air, unarmed, until deployed. Then it lets six heavy bombs fall,
    /// hard on buildings, and a saboteur come down after them by parachute.
    OrEits,
    /// House Harkonnen's rifleman: tougher than Atreides infantry.
    HkLightInf,
    /// House Harkonnen's soldier with a shoulder launcher firing missiles.
    HkTrooper,
    /// House Ordos's: unarmed, and deploying sets off a huge explosion that takes it and everyone
    /// around with it.
    OrSaboteur,
    /// House Ordos's: a pistol on the move, and deployed a mortar lobbing shells in an arc.
    OrMortar,
    /// House Atreides's fast bike: a flat teardrop with a rifle that only really hurts infantry.
    AtTrike,
    /// House Harkonnen's: a huge spinning buzzsaw in front that cuts down infantry it reaches, and
    /// twin rifles.
    HkBuzzsaw,
    /// House Harkonnen's tank with two flamethrowers, at ten and at two o'clock.
    HkFlame,
    /// House Harkonnen's huge tank with twin cannons.
    HkDevastator,
    /// House Ordos's quick scouting machine on four long insect legs.
    OrDustScout,
    /// House Ordos's laser tank, gliding over the ground: it goes any way at once, turning slowly
    /// towards where it is going.
    OrLaserTank,
    /// House Ordos's tank on two tracks with a cannon longer than itself. Deployed, it stands
    /// still and raises the cannon on a leg to shell what is far off.
    OrKobra,
    /// House Ordos's armored carrier for up to five soldiers, gliding like a laser tank and firing
    /// twin rockets.
    OrApc,
    /// House Atreides's armored carrier for up to five soldiers: invisible, with twin rapid guns.
    AtApc,
    /// Sprays fire at the ground in front of it.
    HkFlamer,
    /// Sprays green gas at the ground in front of it.
    OrChemical,
    AtRocketTurret,
    /// A tower that throws fire.
    HkFlameTurret,
    /// A tower with two machine guns side by side, firing fast at the ground and the air.
    HkGunTurret,
    /// A short-reaching post with one machine gun, for what is on the ground.
    AtPillbox,
    /// A low round turret that pops up to throw cisterns of gas at infantry.
    OrGasTurret,
    /// A low round turret nobody sees until it fires, popping up with a quick laser.
    OrPopUpTurret,
    /// Sees the whole map with its radar, and shows enemies on the minimap.
    Outpost,
    /// Makes infantry.
    Barracks,
    /// Makes ground vehicles.
    Factory,
    /// Makes aircraft.
    Hanger,
    /// A deck where one ornithopter at a time lands to load rockets.
    Helipad,
    /// Takes the substance harvesters bring, on three pads they back onto, and turns it into
    /// credits for its owner.
    Refinery,
    /// A house's own seat of power, without which its superweapon cannot fire.
    Palace(Faction),
    /// One square of wall, joined to the walls beside it.
    Wall,
    /// Something standing on a map that nobody builds.
    Prop(Prop),
    /// Makes the power the other buildings use.
    Windtrap,
    /// A larger windtrap the original's rules leave commented out, built only when asked for.
    LaWindtrap,
    /// A building the original's rules leave commented out, built only when asked for. They
    /// give it no work, so it only stands and uses power.
    Smelter,
    /// Where what is ordered from off the planet is set down.
    Starport,
    /// The main building of the Tleilaxu, for a house allied with them.
    TlFleshVat,
    /// The main building of the house of Ix, for a house allied with them.
    IxResCentre,
    /// The main building of the Guild, for a house allied with them.
    GuPalace,
    /// The main building of the Sardaukar, for a house allied with them.
    ImBarracks,
    /// The main building of the Fremen, for a house allied with them.
    FrCamp,
    /// The Fremen's warrior: nobody sees it until it fires its long rifle.
    FrFremen,
    /// The Fremen's better armed fighters, who see further.
    FrAdvFremen,
    /// Townsfolk, men or women, unarmed: the prisoners of the Harkonnen camp on Bilar Slopes.
    Civilian(Gender),
    /// A Harkonnen officer, unarmed, who guards prisoners.
    HkGeneral,
    /// One of the rules' other kinds, as the maps and scripts put them down.
    Extra(Extra),
    /// The Emperor's own soldier, with a heavy machine gun.
    ImSardaukar,
    /// The Tleilaxu's slow walker, that stabs infantry up close.
    TlContaminator,
    /// The house of Ix's small machine: nobody sees it, and deployed it blows itself up.
    IxInfiltrator,
    /// The Guild's machine, lobbing a heavy shell far off.
    GuMaker,
    /// The Guild's hover tank: an electrical bolt, and deployed, a portal that takes it
    /// anywhere on the map.
    GuNiabTank,
    /// House Ordos's shielded machine, whose gas has what it hits fight for its side a while.
    OrDeviator,
    /// The house of Ix's machine: a machine gun on the move, and deployed, it projects
    /// replicas of the units it is sent at.
    IxProjector,
    /// House Ordos's soldier with homing missiles, its rules' `ORAATrooper`, made to bring
    /// down aircraft.
    OrAaTrooper,
    /// House Atreides's slow tank whose sonic wave hurts all it passes through.
    AtSonicTank,
    /// The Emperor's elite Sardaukar, `IMADVSardaukar`: an infantry laser, and a knife for
    /// soldiers that come near.
    ImAdvSardaukar,
    /// The Tleilaxu's machine whose leeches feed on vehicles and breed in them.
    TlLeech,
    /// A Fedaykin riding the worm his thumper called: through the sand only, biting.
    WormRider,
    /// The body of a sandworm going about on the surface, nobody's: what is fired at and
    /// hurts it, as the original's `SurfaceWorm` is a unit. The worm itself goes its own way.
    SurfaceWorm,
}

/// What a unit is made of, as the original's `[ArmourTypes]`, in its order: each warhead
/// hurts each of them by its own share. Concrete, walls and the invulnerable are there for
/// that order: nothing of ours is made of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Armour {
    None,
    Earplugs,
    Bpv,
    Light,
    Medium,
    Heavy,
    Concrete,
    Walls,
    Building,
    Cy,
    Harvester,
    Invulnerable,
    Aircraft,
}

/// The grid squares a building takes up, lined up with the map's grid: `cols` squares along x
/// and `rows` along z.
/// Which of the map's four edges the front of a building looks towards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Facing {
    #[default]
    LeftBottom,
    LeftTop,
    RightTop,
    RightBottom,
}

impl Facing {
    /// The one a mission script or a map gives by its number, a quarter turn each from the
    /// front out along +z: out along +x, -z, then -x.
    pub fn numbered(number: i32) -> Self {
        [
            Facing::LeftBottom,
            Facing::RightBottom,
            Facing::RightTop,
            Facing::LeftTop,
        ][number.rem_euclid(4) as usize]
    }

    /// The one a drag across the screen points to.
    pub fn of_drag(dx: f32, dy: f32) -> Self {
        match (dx < 0.0, dy < 0.0) {
            (true, false) => Facing::LeftBottom,
            (true, true) => Facing::LeftTop,
            (false, true) => Facing::RightTop,
            (false, false) => Facing::RightBottom,
        }
    }

    /// How far a building's model is turned, from how it is made, to look this way.
    pub fn turn(self) -> f32 {
        let quarters = match self {
            Facing::LeftBottom => 0.0,
            Facing::LeftTop => 1.0,
            Facing::RightTop => 2.0,
            Facing::RightBottom => 3.0,
        };
        quarters * FRAC_PI_2
    }

    /// The way out of the front of a building, on the ground.
    pub fn way_out(self) -> (f32, f32) {
        self.turned((0.0, 1.0))
    }

    /// A way given as (across, ahead) of a building with its front ahead, turned to look this
    /// way.
    pub fn turned(self, (across, ahead): (f32, f32)) -> (f32, f32) {
        let (sin, cos) = self.turn().sin_cos();
        (across * cos - ahead * sin, across * sin + ahead * cos)
    }

    /// Whether a building's width and depth are swapped on the grid.
    fn swaps_sides(self) -> bool {
        matches!(self, Facing::LeftTop | Facing::RightBottom)
    }
}

/// How far along getting ready to work an MCV is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Deployment {
    #[default]
    Idle,
    /// Coming round to face the map's left-bottom edge.
    Turning,
    /// Its construction yard putting itself together where it stands.
    Drilling,
    /// A deployed one's yard folding back into an MCV.
    Packing,
}

/// Where a NIAB tank is with going through its portal, which it has open while deployed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Teleport {
    /// Ready to go wherever it is sent.
    #[default]
    Ready,
    /// Going into its portal, this many seconds in, to come out here.
    Leaving { to: (f32, f32), since: f32 },
    /// Coming out of it where it was sent, this many seconds in.
    Arriving(f32),
    /// Come through, it cannot be used again for this many seconds more.
    Asleep(f32),
}

/// How much of its shield one that has one has lost, of its rules' `ShieldHealth`, and whether
/// the shield is up. It starts whole and up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shield {
    pub spent: f32,
    pub down: bool,
    /// Whether it has just gone down or come up, and is still to be heard doing so.
    pub flipped: bool,
}

/// A projector's replica of a unit: the projector that made it, by id, how it looks, how far it
/// is with coming into sight or fading away, and how long it has left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Replica {
    pub projector: u32,
    /// The colours it is drawn in: those of what it copies, as GAME.EXE's replica answers
    /// what it copies' house for its looks.
    pub looks: TeamColor,
    pub phase: Projection,
    /// Seconds more it lasts, shown as its health.
    pub left: f32,
    /// Whether it has just come and is still to be heard doing so.
    pub fresh: bool,
}

/// How far a Fedaykin is with riding a worm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum WormRide {
    #[default]
    Off,
    /// His thumper planted, a worm is this many seconds off; and whether its sign is up yet.
    Thumping { left: f32, signed: bool },
    /// Riding it, this many seconds now.
    Riding(f32),
}

/// How long a Fedaykin's thumper calls before a worm comes for him: the rules'
/// `MinWormRideWaitDelay` of 100 updates, and up to `MaxWormRideWaitDelay`, 2000, more by
/// chance; how long before it comes its sign shows, 100 updates, as his `ObjectTypeWhenGone`
/// `WormSign0` comes up (0x56636a); and how long he rides it, `WormRiderLifespan`, 1000.
const THUMP_LEAST: f32 = 100.0 / UPDATES_PER_SECOND;
const THUMP_MORE: f32 = 2000.0 / UPDATES_PER_SECOND;
pub const WORMSIGN_AHEAD: f32 = 100.0 / UPDATES_PER_SECOND;
const RIDE_SECONDS: f32 = 1000.0 / UPDATES_PER_SECOND;

/// A Tleilaxu leech feeding on a vehicle: whose it is, in what colour, and how much more it
/// takes from the vehicle's own side's fire before it dies. Once it has drained the vehicle, a
/// new leech comes out of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leech {
    pub owner: usize,
    pub color: TeamColor,
    pub life: f32,
    /// Whether it has drained its vehicle to death, to come out of it.
    pub drained: bool,
}

/// How far a replica is with coming into sight or fading away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// Coming into sight, this many seconds in.
    Appearing(f32),
    Steady,
    /// Fading away, this many seconds in, to be gone at the end.
    Fading(f32),
}

/// How long a NIAB tank takes going into its portal and coming out, as its model's "Enter
/// Portal" and "Exit Portal" play, 16 and 26 frames; and how long after it cannot be used,
/// the rules' `TeleportSleepTime` of 93 updates.
pub const PORTAL_IN_SECONDS: f32 = 16.0 / UPDATES_PER_SECOND;
pub const PORTAL_OUT_SECONDS: f32 = 26.0 / UPDATES_PER_SECOND;
const TELEPORT_SLEEP_SECONDS: f32 = 93.0 / UPDATES_PER_SECOND;

/// The rules' `Occupy` rows of the buildings whose squares are not all solid, by the rules'
/// names, front row first, each from the square at the least x when the building faces +z. Only
/// a `b` square keeps what is on the ground off it: `n` is open ground, `d` and `p` the decks
/// and pads machines drive onto, and `s` room kept clear. A building's plot is its last rows,
/// as many as it is deep; any before them are room kept clear in front of it.
#[rustfmt::skip]
const OCCUPY: [(&str, &[&str]); 47] = [
    ("ATBarracks", &["nbbbn", "nbbbn", "bbbbb", "bbbbb"]),
    ("ATConYard", &["nbbbn", "nbbbn", "bbbbb", "bbbbb", "bbbbb", "bbbbb", "nbbbb"]),
    ("ATFactory", &["nbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb"]),
    ("ATINBrancastle", &["ddbbdd", "ddbbbd", "bbbbbb", "bbbbbb", "dbbbbb", "dbbbbd"]),
    ("ATINHouse2", &["bbbb", "bbbb", "ddbb"]),
    ("ATINHouse3", &["bbbb", "bbbb", "bbbb", "ddbb"]),
    ("ATINStPauls", &["ddbbbdd", "bbbbbbb", "bbbbbbb", "bbbbbbb", "ddbbbdd"]),
    ("ATINSultan", &["ddbbbdd", "bbbbbbb", "bbbbbbb", "bbbbbbb", "ddbbbdd"]),
    ("ATPalace", &["nnbbbnn", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb"]),
    ("ATRefinery", &["sssssssssss", "sssssssssss", "sssssssssss", "ddddddddddd", "pppdddddppp", "pppdddddppp", "pppbbbbbppp", "nnbbbbbbbnn", "nnbbbbbbbnn", "nnnnbbbnnnn"]),
    ("ATSmelter", &["ssss", "ssss", "ssss", "nbbn", "bbbb", "bbbb", "nbbb", "nbbb"]),
    ("ATStarport", &["sssbsbsss", "sssbbbsss", "ddddddddd", "ddddddddd", "ddddddddd", "nnbbbbbnn", "nnnbbbbnn"]),
    ("FRCamp", &["ddbbdd", "dbbbbb", "dbbbbb", "bbbbbb", "dbbbbd", "ddbbdd"]),
    ("GUPalace", &["sdsssds", "bdbbbdb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "ddbbbdd", "bbdbdbb"]),
    ("HKINStepHouse", &["dbbbd", "bbbbb", "bbbbb", "bbbbb"]),
    ("ORINSnakehouse", &["bbbbb", "bbbbb", "bbbbb", "bbbbb", "dbbbd", "dbbbd", "ddbdd"]),
    ("GURefinery", &["sssssss", "sssssss", "sssssss", "nbdddbn", "nbdddbn", "nbdddbn", "bbbbbbb", "bbbbbbb", "bbbbbbb"]),
    ("HKBarracks", &["bbbbb", "bbbbb", "bbbbb", "bbbbb", "bbbbb", "nnbnn"]),
    ("HKConYard", &["nbbbn", "nbbbn", "nbbbn", "nbbbn", "bbbbb", "bbbbb", "bbbbb", "nbbbb"]),
    ("HKFactory", &["bbbbbbbb", "bbbbbbbb", "bbbbbbbb", "bbbbbbbb", "bbbbbbbb", "nbbbbbbb", "nbbbbbbb", "nnbbbbbb"]),
    ("HKHanger", &["bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "nbbbbbb", "nbbbbbb", "nnbbbnn"]),
    ("HKINGiediRef", &["bbbb", "bbbb", "bbbb", "bddb"]),
    ("HKINHouse", &["bbbbbdd", "bbbbbbb", "bbbbbbb", "bbbbbdd"]),
    ("HKINHouse2", &["dbbbb", "bbbbb", "bbbbb", "dbbbb"]),
    ("HKINSultan", &["ddbbbdd", "bbbbbbb", "bbbbbbb", "bbbbbbb", "ddbbbdd"]),
    ("HKINTownhall", &["bddb", "dbbd", "dbbd", "bddb"]),
    ("HKPalace", &["nnbbnnnnn", "nbbbbnnnn", "bbbbbbbbb", "bbbbbbbbb", "bbbbbbbbb", "bbbbbbnnn", "nbbbbnnnn"]),
    ("HKRefinery", &["sssssssssss", "sssssssssss", "sssssssssss", "ddddddddddd", "pppdddddppp", "pppdddddppp", "pppbbbbbppp", "nnbbbbbbbnn", "nnbbbbbbbnn", "nnnnbbbnnnn"]),
    ("HKSmelter", &["ssss", "ssss", "ssss", "nbbn", "bbbb", "bbbb", "nbbb", "nbbb"]),
    ("HKStarport", &["sssbsbsss", "sssbbbsss", "ddddddddd", "ddddddddd", "ddddddddd", "nnbbbbbnn", "nnnbbbbnn"]),
    ("HLINElectricVent", &["dbbbbd", "bbbbbb", "bbbbbb", "bbbbbb", "bbbbbb", "dbbbbd"]),
    ("HLINMHut", &["dbdd", "bbbb", "bdbb"]),
    ("HLINOxygen", &["ddbbbbbb", "ddbbbbbb", "bbbbbbbb", "bbbbbbbb", "bbbbbbdd", "bbbbbbdd", "ddbbdddd"]),
    ("IXRefinery", &["sssssssssss", "sssssssssss", "sssssssssss", "ddddddddddd", "pppdddddppp", "pppdddddppp", "pppbbbbbppp", "nnbbbbbbbnn", "nnbbbbbbbnn", "nnnnbbbnnnn"]),
    ("IXResCentre", &["dbbbddd", "dbbbddd", "dbbbbbd", "bbbbbbd", "bbbbbbb", "bbbbbbb", "dbbbbdd"]),
    ("ORBarracks", &["nbbbn", "bbbbb", "bbbbb", "bbbbb", "bbbbb"]),
    ("ORConYard", &["nbbbn", "nbbbn", "bbbbb", "bbbbb", "bbbbb", "bbbbb", "nbbbn"]),
    ("ORHanger", &["nbbbbbn", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb", "bbbbbbb"]),
    ("ORINHall", &["nnbbbbbnn", "nnbbbbbnn", "bbbbbbbbb", "nnbbbbbnn", "nnnbbbnnn", "nnnbbbnnn"]),
    ("ORINIndi", &["dbbbbbd", "dbbbbbd", "bbbbbbb", "bbbbbbb", "bbbbbbb", "dbbbbbb"]),
    ("ORINTownHall", &["bbbbb", "bbbbb", "bbbbb", "dbdbd"]),
    ("ORPalace", &["nnbbbbbnn", "nnbbbbbnn", "bbbbbbbbb", "nnbbbbbnn", "nnnbbbnnn", "nnnbbbnnn"]),
    ("ORRefinery", &["sssssssssss", "sssssssssss", "sssssssssss", "ddddddddddd", "pppdddddppp", "pppdddddppp", "pppbbbbbppp", "nnbbbbbbbnn", "nnbbbbbbbnn", "nnnnbbbnnnn"]),
    ("ORSmelter", &["ssss", "ssss", "ssss", "nbbn", "bbbb", "bbbb", "nbbb", "nbbb"]),
    ("ORStarport", &["ssdbbbdss", "sddbbbdds", "ddddddddd", "ddddddddd", "ddddddddd", "nnbdddbnn", "nnbbbbbnn", "nnbbbbnnn"]),
    ("SMStarport", &["ssssssss", "ssssssss", "ssssssss", "dddddddd", "dddddddd", "dddddddd", "bdddddbb", "bdddddbb", "bdddddbb", "bbbbbbbb", "bbbbbbbb"]),
    ("TLFleshVat", &["bdb", "bbb", "bbb", "bbb", "bbb", "bbb"]),
];

/// The most rows any of `OCCUPY`'s grids has.
const MOST_OCCUPY_ROWS: i32 = {
    let mut most = 0;
    let mut i = 0;
    while i < OCCUPY.len() {
        if OCCUPY[i].1.len() > most {
            most = OCCUPY[i].1.len();
        }
        i += 1;
    }
    most as i32
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plot {
    pub u: i32,
    pub v: i32,
    pub cols: i32,
    pub rows: i32,
}

impl Plot {
    /// Each of its squares, by the grid corner nearest the map's north.
    pub fn cells(self) -> impl Iterator<Item = (i32, i32)> {
        (self.v..self.v + self.rows)
            .flat_map(move |v| (self.u..self.u + self.cols).map(move |u| (u, v)))
    }

    /// Where its middle is in the world.
    pub fn center(self) -> (f32, f32) {
        grid_to_world(
            self.u as f32 + self.cols as f32 / 2.0,
            self.v as f32 + self.rows as f32 / 2.0,
        )
    }

    /// How far a point in the world is from its squares, in world units: 0 on them. A grid
    /// step is a square's side in the world along either axis, so the grid keeps distances.
    pub fn distance_from(self, (x, z): (f32, f32)) -> f32 {
        let (u, v) = world_to_grid(x, z);
        let off = |at: f32, start: i32, size: i32| {
            (start as f32 - at).max(at - (start + size) as f32).max(0.0)
        };
        off(u, self.u, self.cols).hypot(off(v, self.v, self.rows)) * CELL_SIDE
    }

    pub fn contains(self, (u, v): (i32, i32)) -> bool {
        (self.u..self.u + self.cols).contains(&u) && (self.v..self.v + self.rows).contains(&v)
    }

    /// How many empty squares lie between it and another, along whichever axis has the most.
    fn gap_to(self, other: Plot) -> i32 {
        let gap = |a: i32, a_size: i32, b: i32, b_size: i32| {
            (b - (a + a_size)).max(a - (b + b_size)).max(0)
        };
        gap(self.u, self.cols, other.u, other.cols).max(gap(self.v, self.rows, other.v, other.rows))
    }
}

impl Role {
    pub fn kind(self) -> UnitKind {
        match self {
            Role::Extra(extra) => extra.kind().kind,
            Role::AtInfantry
            | Role::Scout
            | Role::AtSniper
            | Role::Engineer
            | Role::AtKindjal
            | Role::HkFlamer
            | Role::OrChemical
            | Role::HkLightInf
            | Role::HkTrooper
            | Role::OrAaTrooper
            | Role::OrSaboteur
            | Role::OrMortar
            | Role::FrFremen
            | Role::FrAdvFremen
            | Role::Civilian(_)
            | Role::HkGeneral
            | Role::ImSardaukar
            | Role::TlContaminator
            | Role::ImAdvSardaukar => UnitKind::Infantry,
            Role::HkAssault
            | Role::AtRepairUnit
            | Role::Mcv
            | Role::Harvester
            | Role::AtTrike
            | Role::HkBuzzsaw
            | Role::HkFlame
            | Role::HkDevastator
            | Role::OrDustScout
            | Role::OrLaserTank
            | Role::OrKobra
            | Role::OrApc
            | Role::AtApc
            | Role::HkInkVine
            | Role::HkMissile
            | Role::AtMongoose
            | Role::AtMinotaurus
            | Role::IxInfiltrator
            | Role::GuMaker
            | Role::GuNiabTank
            | Role::OrDeviator
            | Role::IxProjector
            | Role::AtSonicTank
            | Role::TlLeech
            | Role::WormRider
            | Role::SurfaceWorm => UnitKind::Vehicle,
            Role::AdvCarryall
            | Role::Carryall
            | Role::HkAdp
            | Role::AtAdp
            | Role::AtOrni
            | Role::HkGunship
            | Role::OrAdp
            | Role::OrEits => UnitKind::Aircraft,
            Role::AtRocketTurret
            | Role::HkFlameTurret
            | Role::HkGunTurret
            | Role::AtPillbox
            | Role::OrGasTurret
            | Role::OrPopUpTurret => UnitKind::Tower,
            Role::Barracks
            | Role::Factory
            | Role::Hanger
            | Role::Helipad
            | Role::Refinery
            | Role::Outpost
            | Role::Palace(_)
            | Role::TlFleshVat
            | Role::IxResCentre
            | Role::GuPalace
            | Role::ImBarracks
            | Role::FrCamp
            | Role::Wall
            | Role::Prop(_)
            | Role::Windtrap
            | Role::LaWindtrap
            | Role::Smelter
            | Role::Starport => UnitKind::Building,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Role::Extra(extra) => extra.kind().name,
            Role::AtInfantry => "Infantry",
            Role::Scout => "Scout",
            Role::AtSniper => "Sniper",
            Role::Engineer => "Engineer",
            Role::AtKindjal => "Kindjal Infantry",
            Role::HkAssault => "Assault Tank",
            Role::AtRepairUnit => "Repair Vehicle",
            Role::Mcv => "MCV",
            Role::Harvester => "Harvester",
            Role::HkInkVine => "Inkvine Catapult",
            Role::HkMissile => "Missile Tank",
            Role::AtMongoose => "Mongoose",
            Role::AtMinotaurus => "Minotaurus",
            Role::AdvCarryall => "Advanced Carryall",
            Role::Carryall => "Carryall",
            Role::HkAdp => "Air Defense Platform",
            Role::AtAdp => "Air Drone",
            Role::AtOrni => "Ornithopter",
            Role::HkGunship => "Gunship",
            Role::OrAdp => "Anti-Aircraft Mine",
            Role::OrEits => "Eye in the Sky",
            Role::HkFlamer => "Flamethrower Infantry",
            Role::HkLightInf => "Light Infantry",
            Role::HkTrooper => "Trooper",
            Role::OrAaTrooper => "AA Trooper",
            Role::AtSonicTank => "Sonic Tank",
            Role::TlLeech => "Leech",
            Role::WormRider => "Worm Rider",
            Role::SurfaceWorm => "Sandworm",
            Role::OrSaboteur => "Saboteur",
            Role::OrMortar => "Mortar Infantry",
            Role::AtTrike => "Sand Bike",
            Role::HkBuzzsaw => "Buzzsaw",
            Role::HkFlame => "Flame Tank",
            Role::HkDevastator => "Devastator",
            Role::OrDustScout => "Dust Scout",
            Role::OrLaserTank => "Laser Tank",
            Role::OrKobra => "Kobra",
            Role::OrApc => "APC",
            Role::AtApc => "APC",
            Role::OrChemical => "Chemical Trooper",
            Role::AtRocketTurret => "Rocket Turret",
            Role::HkFlameTurret => "Flame-Turret",
            Role::HkGunTurret => "Gun-Turret",
            Role::AtPillbox => "Machinegun Post",
            Role::OrGasTurret => "Gas Turret",
            Role::OrPopUpTurret => "Pop-up Turret",
            Role::Outpost => "Outpost",
            Role::Barracks => "Barracks",
            Role::Factory => "Factory",
            Role::Hanger => "Hangar",
            Role::Helipad => "Landing Pad",
            Role::Refinery => "Refinery",
            Role::Palace(Faction::Atreides) => "Atreides Palace",
            Role::Palace(Faction::Harkonnen) => "Harkonnen Palace",
            Role::Palace(Faction::Ordos) => "Ordos Palace",
            Role::TlFleshVat => "Tleilaxu Flesh Vat",
            Role::IxResCentre => "House of Ix",
            Role::GuPalace => "Guild Palace",
            Role::ImBarracks => "Sardaukar Barracks",
            Role::FrCamp => "Fremen Camp",
            Role::Wall => "Wall",
            Role::Prop(prop) => prop.name(),
            Role::Windtrap => "Windtrap",
            Role::LaWindtrap => "Large Windtrap",
            Role::Smelter => "Smelter",
            Role::Starport => "Starport",
            Role::FrFremen => "Fremen Warrior",
            Role::FrAdvFremen => "Fremen Fedaykin",
            Role::Civilian(_) => "Civilian",
            Role::HkGeneral => "Harkonnen General",
            Role::ImSardaukar => "Imperial Sardaukar",
            Role::ImAdvSardaukar => "Elite Sardaukar",
            Role::TlContaminator => "Tleilaxu Contaminator",
            Role::IxInfiltrator => "Ixian Infiltrator",
            Role::GuMaker => "Guild Maker",
            Role::GuNiabTank => "NIAB Tank",
            Role::OrDeviator => "Deviator",
            Role::IxProjector => "Projector",
        }
    }

    fn weapon(self) -> WeaponKind {
        match self {
            Role::Extra(extra) => extra.kind().weapon,
            Role::AtInfantry
            | Role::HkLightInf
            | Role::AtTrike
            | Role::HkBuzzsaw
            | Role::AtApc
            | Role::OrDustScout => WeaponKind::Bullet,
            Role::OrApc => WeaponKind::TowerRockets,
            Role::OrLaserTank => WeaponKind::Laser,
            Role::OrKobra => WeaponKind::Cannon,
            Role::HkTrooper | Role::OrAaTrooper => WeaponKind::Missile,
            Role::OrMortar => WeaponKind::Pistol,
            Role::HkFlame => WeaponKind::Flame,
            Role::HkDevastator => WeaponKind::Plasma,
            Role::Scout
            | Role::Outpost
            | Role::Mcv
            | Role::Harvester
            | Role::OrSaboteur
            | Role::Barracks
            | Role::Factory
            | Role::Hanger
            | Role::Helipad
            | Role::Refinery
            | Role::Palace(_)
            | Role::TlFleshVat
            | Role::IxResCentre
            | Role::GuPalace
            | Role::ImBarracks
            | Role::FrCamp
            | Role::Wall
            | Role::Prop(_)
            | Role::Windtrap
            | Role::LaWindtrap
            | Role::Smelter
            | Role::Starport
            | Role::IxInfiltrator => WeaponKind::Unarmed,
            Role::FrFremen => WeaponKind::Sniper,
            Role::FrAdvFremen | Role::AtSonicTank => WeaponKind::Sonic,
            Role::Civilian(_) | Role::HkGeneral => WeaponKind::Unarmed,
            Role::ImSardaukar => WeaponKind::Bullet,
            Role::ImAdvSardaukar => WeaponKind::Laser,
            Role::TlLeech => WeaponKind::Leech,
            Role::WormRider => WeaponKind::Bullet,
            Role::SurfaceWorm => WeaponKind::Unarmed,
            Role::TlContaminator => WeaponKind::Pistol,
            Role::GuMaker => WeaponKind::Mortar,
            Role::GuNiabTank | Role::IxProjector => WeaponKind::Bullet,
            Role::OrDeviator => WeaponKind::Deviate,
            Role::AtSniper => WeaponKind::Sniper,
            Role::Engineer | Role::AtKindjal => WeaponKind::Pistol,
            Role::HkAssault => WeaponKind::Cannon,
            Role::AtRepairUnit => WeaponKind::Repair,
            Role::HkInkVine => WeaponKind::Mortar,
            Role::HkMissile | Role::AtOrni => WeaponKind::Rockets,
            Role::HkGunship => WeaponKind::HeavyRockets,
            Role::AtMongoose => WeaponKind::Missile,
            Role::AtRocketTurret => WeaponKind::TowerRockets,
            Role::AtMinotaurus => WeaponKind::Bombard,
            Role::AdvCarryall | Role::Carryall | Role::OrAdp | Role::OrEits => WeaponKind::Unarmed,
            Role::HkAdp => WeaponKind::AutoGun,
            Role::HkGunTurret => WeaponKind::TowerGun,
            Role::AtPillbox => WeaponKind::PostGun,
            Role::OrGasTurret => WeaponKind::Cistern,
            Role::OrPopUpTurret => WeaponKind::RapidLaser,
            Role::AtAdp => WeaponKind::AirMissile,
            Role::HkFlamer | Role::HkFlameTurret => WeaponKind::Flame,
            Role::OrChemical => WeaponKind::Gas,
        }
    }

    /// Whether it fires and sees farther from high ground: unless it flies, or its rules say
    /// `GetsHeightAdvantage = FALSE`, as they do for these.
    fn gets_height_advantage(self, house: Faction) -> bool {
        const NOT: [&str; 6] = [
            "IMGeneral",
            "IXSlave",
            "ATMilitia",
            "IMAPC",
            "IMTank",
            "GUNIAP",
        ];
        match self {
            Role::Engineer => house != Faction::Harkonnen,
            Role::Extra(extra) => {
                extra.kind().kind != UnitKind::Aircraft && !NOT.contains(&extra.rules_name())
            }
            Role::HkFlameTurret
            | Role::AtPillbox
            | Role::AtRocketTurret
            | Role::OrPopUpTurret
            | Role::OrGasTurret
            | Role::AtInfantry
            | Role::HkLightInf
            | Role::HkFlamer
            | Role::OrChemical
            | Role::OrSaboteur
            | Role::HkFlame
            | Role::HkAssault
            | Role::HkBuzzsaw
            | Role::AtTrike
            | Role::AtApc
            | Role::AtRepairUnit
            | Role::AtSonicTank
            | Role::OrLaserTank
            | Role::OrDustScout
            | Role::TlContaminator
            | Role::IxInfiltrator
            | Role::ImAdvSardaukar
            | Role::GuNiabTank
            | Role::GuMaker => false,
            role => role.kind() != UnitKind::Aircraft,
        }
    }

    /// How many tiles a machine sees onto infantry rock: the second figure its `ViewRange`
    /// gives with `InfRock`. None for what has none.
    fn rock_view_range(self) -> Option<f32> {
        match self {
            Role::Harvester => Some(6.0),
            Role::Mcv => Some(14.0),
            Role::HkMissile => Some(14.0),
            Role::HkInkVine | Role::OrKobra | Role::OrEits => Some(16.0),
            Role::Extra(extra) => match extra.rules_name() {
                "SMQuad" => Some(14.0),
                "FakeHarvester" => Some(6.0),
                _ => (self.kind() == UnitKind::Vehicle).then_some(8.0),
            },
            role => (role.kind() == UnitKind::Vehicle).then_some(8.0),
        }
    }

    /// How many tiles it sees, as the first figure of the original's `ViewRange`. A machine's
    /// second, given with `InfRock`, is how far it sees onto infantry rock.
    fn view_range(self) -> f32 {
        match self {
            Role::Extra(extra) => extra.kind().view,
            Role::Scout => 20.0,
            Role::AtSniper => 15.0,
            Role::OrGasTurret => 14.0,
            Role::HkTrooper
            | Role::HkFlamer
            | Role::FrFremen
            | Role::FrAdvFremen
            | Role::Civilian(_)
            | Role::ImSardaukar
            | Role::ImAdvSardaukar
            | Role::TlContaminator
            | Role::Mcv
            | Role::AtRocketTurret => 12.0,
            Role::AtKindjal | Role::AtAdp | Role::OrAdp => 10.0,
            Role::OrMortar | Role::OrSaboteur | Role::OrChemical | Role::OrAaTrooper => 8.0,
            Role::AtInfantry | Role::HkGeneral => 7.0,
            Role::Engineer | Role::HkLightInf => 6.0,
            role if role.kind().is_building() => BUILDING_VIEW,
            _ => 4.0,
        }
    }

    /// How much it takes to destroy one of this house's: its rules' `Health`.
    fn max_health(self, house: Faction) -> f32 {
        match self {
            Role::Extra(extra) => extra.kind().health,
            Role::Prop(prop) => prop.health(),
            _ => self.figures(house).health.unwrap_or(1.0),
        }
    }

    /// What killing one earns its killer: the rules' `Score`. What the rules give none earns
    /// nothing.
    pub fn score(self) -> u32 {
        let named = |name: &str| {
            SCORES
                .iter()
                .find(|(named, _)| *named == name)
                .map_or(0, |&(_, score)| score)
        };
        match self {
            Role::Extra(extra) => named(extra.rules_name()),
            Role::Prop(prop) => named(prop.rules_name()),
            Role::Scout => 1,
            Role::Windtrap
            | Role::Helipad
            | Role::AtKindjal
            | Role::AtInfantry
            | Role::AtSniper
            | Role::Engineer
            | Role::HkLightInf
            | Role::HkFlamer
            | Role::HkTrooper
            | Role::OrMortar
            | Role::OrChemical
            | Role::OrSaboteur
            | Role::OrAaTrooper
            | Role::HkBuzzsaw
            | Role::HkAdp
            | Role::AtTrike
            | Role::AtAdp
            | Role::OrDustScout
            | Role::OrAdp => 2,
            Role::Barracks
            | Role::HkFlameTurret
            | Role::HkGunTurret
            | Role::Outpost
            | Role::AtPillbox
            | Role::AtRocketTurret
            | Role::OrPopUpTurret
            | Role::OrGasTurret
            | Role::Carryall
            | Role::AdvCarryall
            | Role::HkFlame
            | Role::HkMissile
            | Role::HkGunship
            | Role::HkInkVine
            | Role::AtApc
            | Role::AtRepairUnit
            | Role::AtMongoose
            | Role::AtOrni
            | Role::OrLaserTank
            | Role::OrApc
            | Role::OrEits
            | Role::LaWindtrap => 3,
            Role::Mcv
            | Role::Harvester
            | Role::Refinery
            | Role::Factory
            | Role::Hanger
            | Role::Starport
            | Role::Palace(_)
            | Role::TlFleshVat
            | Role::IxResCentre
            | Role::GuPalace
            | Role::ImBarracks
            | Role::FrCamp
            | Role::HkGeneral
            | Role::HkDevastator
            | Role::HkAssault
            | Role::AtMinotaurus
            | Role::OrKobra
            | Role::OrDeviator
            | Role::AtSonicTank => 4,
            _ => 0,
        }
    }

    /// The three levels of veterancy one of this house's can reach, as the rules give them, if
    /// it has any: only the Harkonnen's engineer does of the engineers.
    pub fn veterancy(self, house: Faction) -> Option<&'static [Level; 3]> {
        Some(match self {
            Role::AtKindjal => &AT_KINDJAL,
            Role::AtInfantry => &AT_INFANTRY,
            Role::AtSniper => &AT_SNIPER,
            Role::HkLightInf => &HK_LIGHT_INF,
            Role::HkFlamer | Role::HkTrooper => &HK_INFANTRY,
            Role::Engineer if house == Faction::Harkonnen => &HK_ENGINEER,
            // The AA trooper's levels come at the same scores and bring the same.
            Role::OrMortar | Role::OrAaTrooper => &OR_MORTAR,
            Role::OrChemical => &OR_CHEMICAL,
            Role::HkDevastator => &HK_DEVASTATOR,
            Role::HkFlame
            | Role::HkMissile
            | Role::HkAssault
            | Role::HkGunship
            | Role::HkAdp
            | Role::HkInkVine => &HK_TANK,
            Role::HkBuzzsaw => &HK_BUZZSAW,
            Role::AtTrike => &AT_TRIKE,
            Role::AtApc => const { &carrier(12.0) },
            Role::OrApc => const { &carrier(20.0) },
            Role::AtMongoose => &AT_MONGOOSE,
            Role::AtOrni => &AT_ORNI,
            Role::AtAdp => &AT_ADP,
            Role::AtMinotaurus => &AT_MINOTAURUS,
            Role::OrLaserTank => &OR_LASER_TANK,
            Role::OrDustScout => &OR_DUST_SCOUT,
            Role::OrKobra => &OR_KOBRA,
            Role::TlContaminator => &TL_CONTAMINATOR,
            Role::ImSardaukar => &SARDAUKAR,
            Role::ImAdvSardaukar => &ADV_SARDAUKAR,
            Role::FrFremen | Role::FrAdvFremen => &FREMEN,
            Role::GuMaker => &SARDAUKAR,
            Role::GuNiabTank => &GU_NIAB_TANK,
            Role::OrDeviator => &OR_DEVIATOR,
            Role::AtSonicTank => &AT_SONIC_TANK,
            Role::TlLeech => &SUB_HOUSE_SMALL,
            Role::IxProjector => &SUB_HOUSE_SMALL,
            Role::Extra(extra) => match extra.rules_name() {
                "ATGeneral" | "DukeAchillus" => &GENERAL,
                "IMTank" => &HK_TANK,
                "GUNIAP" => &AT_ADP,
                "SMQuad" => &SM_QUAD,
                _ => return None,
            },
            _ => return None,
        })
    }

    /// What one of this house's is made of, which decides how much each warhead hurts it: the
    /// original's `Armour`.
    pub fn armour(self) -> Armour {
        match self {
            Role::Extra(extra) => extra.kind().armour,
            Role::HkFlamer | Role::ImSardaukar | Role::ImAdvSardaukar => Armour::Bpv,
            Role::WormRider | Role::SurfaceWorm => Armour::None,
            Role::FrFremen | Role::FrAdvFremen => Armour::Earplugs,
            _ if self.kind() == UnitKind::Infantry => Armour::None,
            Role::HkAssault
            | Role::Mcv
            | Role::HkInkVine
            | Role::HkMissile
            | Role::AtMinotaurus
            | Role::HkDevastator
            | Role::OrKobra => Armour::Heavy,
            Role::AtRepairUnit
            | Role::AtMongoose
            | Role::AdvCarryall
            | Role::Carryall
            | Role::HkFlame
            | Role::OrLaserTank
            | Role::AtApc
            | Role::GuMaker
            | Role::GuNiabTank
            | Role::AtSonicTank => Armour::Medium,
            Role::Harvester => Armour::Harvester,
            Role::HkAdp | Role::AtAdp | Role::AtOrni | Role::HkGunship => Armour::Aircraft,
            Role::Palace(_) | Role::GuPalace => Armour::Cy,
            Role::Smelter => Armour::Light,
            _ if self.kind() == UnitKind::Tower => Armour::Heavy,
            _ if self.kind() == UnitKind::Building => Armour::Building,
            _ => Armour::Light,
        }
    }

    /// World units per second: the original's speed for it, in its coordinates per update.
    /// Walkers go as fast as their legs carry them.
    pub fn speed(self, house: Faction) -> f32 {
        let per_update = match self {
            Role::Scout => match house {
                Faction::Atreides => 7.0,
                Faction::Harkonnen => 6.0,
                Faction::Ordos => 8.0,
            },
            Role::AtInfantry
            | Role::AtSniper
            | Role::OrChemical
            | Role::OrSaboteur
            | Role::FrFremen
            | Role::FrAdvFremen
            | Role::ImSardaukar => 6.0,
            Role::Civilian(_) | Role::HkGeneral => 2.0,
            Role::ImAdvSardaukar => 7.0,
            Role::TlContaminator => 3.5,
            Role::IxInfiltrator => 7.0,
            Role::GuMaker => 4.0,
            Role::GuNiabTank => 12.0,
            Role::OrDeviator => 8.0,
            Role::IxProjector => 14.0,
            Role::AtSonicTank => 4.0,
            Role::TlLeech => 14.0,
            Role::WormRider => 6.0,
            Role::Engineer
            | Role::AtKindjal
            | Role::HkLightInf
            | Role::HkTrooper
            | Role::HkFlamer
            | Role::OrAaTrooper
            | Role::OrMortar => 4.0,
            Role::Mcv | Role::Harvester => 4.0,
            Role::AtTrike | Role::OrLaserTank => 12.0,
            Role::OrDustScout => 14.0,
            Role::HkAssault | Role::OrKobra => 5.0,
            Role::HkFlame | Role::HkMissile => 6.0,
            Role::AtApc | Role::AtRepairUnit | Role::HkBuzzsaw | Role::HkInkVine => 8.0,
            Role::OrApc => 10.0,
            Role::HkDevastator => 1.0,
            Role::AtMinotaurus => 2.0,
            Role::AtMongoose => 3.0,
            Role::Carryall | Role::AtOrni | Role::AtAdp => 20.0,
            Role::AdvCarryall => 17.0,
            Role::HkGunship => 10.0,
            Role::OrEits => 7.0,
            Role::OrAdp => 6.0,
            Role::HkAdp => 2.0,
            Role::Extra(extra) => extra.kind().speed,
            _ => 0.0,
        };
        per_update * UPDATES_PER_SECOND
    }

    /// How fast it turns, in radians per second: the original's turn per update.
    pub fn turn_rate(self) -> f32 {
        let per_update = match self {
            Role::AtTrike | Role::OrDustScout => 0.3,
            Role::AtMongoose | Role::HkBuzzsaw | Role::OrEits => 0.2,
            Role::OrAdp | Role::HkAdp => 0.2,
            Role::HkDevastator | Role::AtMinotaurus | Role::Harvester => 0.15,
            Role::OrLaserTank
            | Role::Carryall
            | Role::AdvCarryall
            | Role::IxProjector
            | Role::AtSonicTank => 0.1,
            Role::OrApc
            | Role::AtOrni
            | Role::AtAdp
            | Role::HkGunship
            | Role::OrDeviator
            | Role::WormRider => 0.05,
            Role::Extra(extra) => extra.kind().turn,
            _ => 0.175,
        };
        per_update * UPDATES_PER_SECOND
    }

    /// How long it takes its building to make one of this house's, in seconds: its rules'
    /// `BuildTime` in updates. A smelter's rules give it none: it takes a refinery's, which
    /// costs the same. What nobody makes takes none.
    pub fn build_seconds(self, house: Faction) -> f32 {
        let updates = match self {
            Role::Extra(_) | Role::Prop(_) | Role::WormRider | Role::SurfaceWorm => None,
            Role::Smelter => Role::Refinery.figures(house).build_time,
            _ => self.figures(house).build_time,
        };
        updates.map_or(0.0, |updates| updates as f32 / UPDATES_PER_SECOND)
    }

    /// What one of this house's costs to make, in credits, paid bit by bit while it is being
    /// made: its rules' `Cost`.
    /// How many seconds it takes to go up once put down: as long as the Construct run of its
    /// construction model, its `_HC` one, plays at 25 frames a second, as GAME.EXE starts that
    /// run as a building is put down and keeps the building busy until it ends (0x485480,
    /// 0x486650). Most runs are 70 frames; those of windtraps, helipads, towers and walls are
    /// shorter.
    pub fn construction_seconds(self, house: Faction) -> f32 {
        let frames: u8 = match self {
            Role::Wall => 5,
            Role::Windtrap if house == Faction::Ordos => 40,
            Role::Windtrap | Role::LaWindtrap => 35,
            Role::Helipad => 45,
            Role::AtPillbox => 60,
            Role::OrGasTurret => 25,
            Role::OrPopUpTurret => 50,
            Role::AtRocketTurret | Role::HkGunTurret | Role::HkFlameTurret => 40,
            _ => 70,
        };
        f32::from(frames) / 25.0
    }

    pub fn cost(self, house: Faction) -> i32 {
        match self {
            Role::Extra(_) | Role::Prop(_) | Role::SurfaceWorm => 0,
            _ => self.figures(house).cost.unwrap_or(0),
        }
    }

    /// Its rules' `Cost`, `Health` and `BuildTime` for one of this house's, from `FIGURES`:
    /// by its own section, the MCV by its own and not its yard's, the windtrap by the small
    /// one's, a civilian by its gender's, and the harvester and carryall, which every house
    /// shares, by their names without a house's letters.
    fn figures(self, house: Faction) -> Figures {
        // Asked for each unit many times an update, so each answer is looked up once only.
        thread_local! {
            static FOUND: std::cell::RefCell<Vec<((Role, Faction), Figures)>> =
                const { std::cell::RefCell::new(Vec::new()) };
        }
        FOUND.with_borrow_mut(|found| {
            if let Some(&(_, figures)) = found.iter().find(|(of, _)| *of == (self, house)) {
                return figures;
            }
            let section = self.figures_section(house);
            let bare = section.get(2..).unwrap_or_default();
            let named = |name: &str| {
                FIGURES
                    .iter()
                    .find(|(section, ..)| section.eq_ignore_ascii_case(name))
            };
            let figures = named(&section).or_else(|| named(bare)).map_or(
                Figures::default(),
                |&(_, cost, health, build_time)| Figures {
                    cost,
                    health: health.map(|health| health as f32),
                    build_time,
                },
            );
            found.push(((self, house), figures));
            figures
        })
    }

    /// The section of the rules its figures are in: its own, the MCV's and not its yard's, the
    /// small windtrap's for the windtrap, and a civilian's its gender's.
    fn figures_section(self, house: Faction) -> String {
        match self {
            Role::Mcv => "MCV".to_string(),
            Role::Windtrap => house_letters(house).to_string() + "SmWindtrap",
            Role::Civilian(Gender::Male) => "INMaleCiv".to_string(),
            Role::Civilian(Gender::Female) => "INFemaleCiv".to_string(),
            _ => self.rules_section(house),
        }
    }

    /// The campaign's tech level from which one of this house's can be made, its rules'
    /// `TechLevel`, by the section its figures are in; what the rules give none, from the
    /// first.
    pub fn tech_level(self, house: Faction) -> u32 {
        tech_levels(&self.figures_section(house)).map_or(0, |(tech, _)| tech)
    }

    /// The campaign's tech level from which a building of this house's can be upgraded, its
    /// rules' `UpgradeTechLevel`: the construction yard's for the yard, the refinery dock's for
    /// a refinery's further pad. What the rules give none, from the first.
    pub fn upgrade_tech_level(self, house: Faction) -> u32 {
        let section = match self {
            Role::Refinery => house_letters(house).to_string() + "RefineryDock",
            Role::Mcv => self.rules_section(house),
            _ => self.figures_section(house),
        };
        tech_levels(&section)
            .and_then(|(_, upgrade)| upgrade)
            .unwrap_or(0)
    }

    /// What else its builder must have standing besides a construction yard, as the original's
    /// `Rules.txt` has it: armed towers a barracks, a hangar a factory, a landing pad a hangar,
    /// a mini-house's main building a factory, or one that trains soldiers a barracks. A palace
    /// needs a starport, and a starport a hangar. Of what is made, the Devastator, the deviator
    /// and the Atreides and Ordos air defence platforms need a starport, their
    /// `SecondaryBuilding`.
    pub fn needs(self) -> Option<Role> {
        match self {
            Role::HkDevastator
            | Role::AtAdp
            | Role::OrAdp
            | Role::OrDeviator
            | Role::AtSonicTank => Some(Role::Starport),
            Role::TlFleshVat | Role::IxResCentre | Role::GuPalace | Role::Hanger => {
                Some(Role::Factory)
            }
            Role::ImBarracks | Role::FrCamp => Some(Role::Barracks),
            Role::Barracks | Role::Refinery | Role::Factory | Role::Outpost => Some(Role::Windtrap),
            Role::LaWindtrap => Some(Role::Barracks),
            Role::Smelter => Some(Role::Hanger),
            role if role.kind() == UnitKind::Tower => Some(Role::Barracks),
            Role::Helipad | Role::Starport => Some(Role::Hanger),
            Role::Palace(_) => Some(Role::Starport),
            _ => None,
        }
    }

    /// How many soldiers come out of it as it is destroyed, its rules' `NumInfantryWhenGone`,
    /// for one of this house.
    pub fn infantry_when_gone(self, house: Faction) -> usize {
        match self {
            Role::Mcv | Role::Refinery | Role::Factory | Role::Hanger | Role::Starport => 3,
            Role::Barracks if house == Faction::Harkonnen => 2,
            Role::Barracks => 3,
            Role::Palace(_) => 4,
            Role::Outpost | Role::TlFleshVat | Role::ImBarracks | Role::FrCamp => 2,
            Role::Windtrap | Role::Helipad => 1,
            Role::Extra(extra) if extra.rules_name() == IX_REFINERY => 3,
            Role::Extra(extra) if extra.rules_name() == "IXWindtrap" => 1,
            role if role.kind() == UnitKind::Tower => 1,
            _ => 0,
        }
    }

    /// The soldier who comes out of it as it is destroyed, for one of this house: the cheapest
    /// armed infantry of the rules' `House` of the building itself, whoever has it (0x484f10).
    /// The Guild and the incidental buildings have none.
    pub fn survivor(self, house: Faction) -> Option<Role> {
        match self {
            Role::TlFleshVat => Some(Role::TlContaminator),
            Role::ImBarracks => Some(Role::ImSardaukar),
            Role::FrCamp => Some(Role::FrFremen),
            Role::Extra(extra) => match extra.rules_name() {
                "TLTurret" => Some(Role::TlContaminator),
                IX_REFINERY | "IXWindtrap" => Extra::named("IXSlave").map(Role::Extra),
                _ => None,
            },
            Role::IxResCentre | Role::GuPalace | Role::Prop(_) => None,
            _ => Some(match house {
                Faction::Atreides => Role::AtInfantry,
                Faction::Harkonnen => Role::HkLightInf,
                Faction::Ordos => Role::OrChemical,
            }),
        }
    }

    /// Whether a side with nothing else left still stands in a skirmish while it has one: not
    /// so those the original's rules mark `ExcludeFromSkirmishLose`, nor what is nobody's.
    pub fn counts_for_losing(self) -> bool {
        match self {
            Role::Wall
            | Role::Windtrap
            | Role::Harvester
            | Role::Scout
            | Role::Carryall
            | Role::AdvCarryall
            | Role::HkGunship
            | Role::AtOrni
            | Role::AtAdp
            | Role::OrAdp
            | Role::OrEits
            | Role::Prop(_) => false,
            Role::Extra(extra) => {
                !extra.is_incidental()
                    && !matches!(
                        extra.rules_name(),
                        "FakeHarvester"
                            | "Frigate"
                            | "GUNIAP"
                            | "GUScavenger"
                            | "IMDropShip"
                            | "IXWindtrap"
                            | "StuntATADVCarryall"
                            | "StuntFrigate"
                            | "TLINFlyer"
                    )
            }
            _ => !self.is_incidental(),
        }
    }

    /// Whether a side with nothing else left still stands in a battle of the campaign while it
    /// has one, as GAME.EXE has it (0x57aa80): an MCV, or a building the rules do not mark
    /// `ExcludeFromCampaignLose`, which are the walls and windtraps. No other unit does.
    pub fn counts_for_losing_in_campaign(self) -> bool {
        self == Role::Mcv || self.kind().is_building() && self.counts_for_losing()
    }

    /// The crate it leaves where it stood once destroyed, of those we have: the rules'
    /// `ObjectTypeWhenGone`, a money crate for each wreck, a projector's crate, holding an
    /// infiltrator, for an Ixian transport, and a leech's for a Tleilaxu one.
    pub fn crate_when_gone(self) -> Option<CrateKind> {
        let name = match self {
            Role::Prop(prop) => prop.rules_name(),
            Role::Extra(extra) => extra.rules_name(),
            _ => return None,
        };
        match name {
            "INBuggyWreck" | "INHarvesterWreck" | "INMedicalWreck" | "INSandCrawlerWreck" => {
                Some(CrateKind::Money)
            }
            "IXTransport" => Some(CrateKind::Infiltrator),
            "TLTransport" => Some(CrateKind::Leech),
            _ => None,
        }
    }

    /// How fast, in radians a second, it swings its weapon round on its own while its body
    /// goes its way, if it does: a Mongoose's launcher, the rules' `ATMongooseMissile` turret,
    /// 3° an update all the way round.
    pub fn turret_swing(self) -> Option<f32> {
        match self {
            Role::AtMongoose => Some(3.0_f32.to_radians() * UPDATES_PER_SECOND),
            _ => None,
        }
    }

    /// Whether it is nobody's: a prop or an extra kind of no side's, as a map puts it down.
    /// Whether harvesters empty their loads at it: ours, and the sub-houses' the rules make
    /// refineries too.
    pub fn is_refinery(self) -> bool {
        match self {
            Role::Refinery => true,
            Role::Extra(extra) => [IX_REFINERY, GUILD_REFINERY].contains(&extra.rules_name()),
            _ => false,
        }
    }

    pub fn is_incidental(self) -> bool {
        match self {
            Role::Prop(prop) => prop.is_incidental(),
            Role::Extra(extra) => extra.is_incidental(),
            Role::SurfaceWorm => true,
            _ => false,
        }
    }

    /// How much power one makes, as the original's `PowerGenerated`.
    pub fn power_made(self) -> i32 {
        match self {
            Role::Windtrap => 100,
            Role::LaWindtrap => 500,
            _ => 0,
        }
    }

    /// How much power one uses, as the original's `PowerUsed`. A refinery's every further pad
    /// uses its own, counted with `Unit::power_used`.
    pub fn power_used(self) -> i32 {
        match self {
            Role::Barracks => 20,
            Role::Refinery | Role::Factory => 40,
            Role::Outpost | Role::TlFleshVat | Role::IxResCentre => 60,
            Role::Hanger => 50,
            Role::Starport => 100,
            Role::Helipad | Role::ImBarracks | Role::Smelter => 30,
            Role::Palace(_) => 150,
            Role::GuPalace => 180,
            Role::AtRocketTurret | Role::HkGunTurret | Role::OrPopUpTurret => 75,
            _ => 0,
        }
    }

    /// What one upgrade of it costs, as the original's `UpgradeCost`, for what can be
    /// upgraded: an MCV deployed, as the construction yard; a refinery, each further pad.
    pub fn upgrade_cost(self) -> Option<i32> {
        match self {
            Role::Mcv => Some(600),
            Role::Barracks => Some(800),
            Role::Factory | Role::Hanger | Role::Refinery => Some(1200),
            Role::TlFleshVat | Role::IxResCentre => Some(1500),
            Role::GuPalace => Some(1600),
            Role::ImBarracks | Role::FrCamp => Some(1000),
            _ => None,
        }
    }

    /// What one upgrade of one of this house's costs, and how long it takes.
    fn upgrade_price(self, house: Faction) -> (i32, f32) {
        (
            self.upgrade_cost().unwrap_or(0),
            self.upgrade_seconds(house),
        )
    }

    /// How many times it can be upgraded: a refinery to its third pad, anything else once.
    pub fn most_upgrades(self) -> u8 {
        match self {
            Role::Refinery => 2,
            role if role.upgrade_cost().is_some() => 1,
            _ => 0,
        }
    }

    /// How long one upgrade of one of this house's takes, in seconds: a refinery pad's
    /// `UpgradeBuildTime` of 720 updates. The original gives no other building one: they take
    /// as long as building them does.
    pub fn upgrade_seconds(self, house: Faction) -> f32 {
        match self {
            Role::Refinery => 720.0 / UPDATES_PER_SECOND,
            _ => self.build_seconds(house),
        }
    }

    /// Whether what makes it has to be upgraded first, as the original's
    /// `UpgradedPrimaryRequired`: the advanced turrets need the construction yard's upgrade.
    pub fn needs_upgraded_maker(self) -> bool {
        matches!(
            self,
            Role::AtRocketTurret
                | Role::HkGunTurret
                | Role::OrPopUpTurret
                | Role::AtKindjal
                | Role::Engineer
                | Role::HkFlamer
                | Role::OrMortar
                | Role::OrSaboteur
                | Role::HkFlame
                | Role::HkMissile
                | Role::HkInkVine
                | Role::AtApc
                | Role::AtRepairUnit
                | Role::AtMinotaurus
                | Role::OrApc
                | Role::OrKobra
                | Role::HkGunship
                | Role::AtOrni
                | Role::OrEits
                | Role::AdvCarryall
                | Role::GuNiabTank
                | Role::IxProjector
                | Role::FrAdvFremen
                | Role::ImAdvSardaukar
                | Role::TlLeech
        )
    }

    /// Whether it stops working while its owner is short of power, as the original's
    /// `DisableWithLowPower`: the advanced turrets.
    pub fn needs_power_to_work(self) -> bool {
        matches!(
            self,
            Role::AtRocketTurret | Role::HkGunTurret | Role::OrPopUpTurret
        )
    }

    /// Whether the battle's statistics count it, and the chat says when it is lost: not a
    /// wall, as the original's `CountsForStats`.
    pub fn counts_for_stats(self) -> bool {
        self != Role::Wall
    }

    /// Whether it is a building whose units can be sent on to a gathering point: one that
    /// makes them, or a starport they are delivered to. A windtrap, a refinery and such make
    /// nothing to send.
    pub fn takes_gathering_point(self) -> bool {
        self.makes_units() || self == Role::Starport
    }

    /// Whether it is a building that makes units.
    pub fn makes_units(self) -> bool {
        matches!(
            self,
            Role::Barracks
                | Role::Factory
                | Role::Hanger
                | Role::TlFleshVat
                | Role::IxResCentre
                | Role::GuPalace
                | Role::ImBarracks
                | Role::FrCamp
        )
    }

    /// How many seconds it takes to set up what it deploys and to pack that up again, for one
    /// that cannot fire until set up nor move until packed.
    fn sets_up(self) -> Option<(f32, f32)> {
        match self {
            Role::OrKobra => Some(OR_KOBRA_SETS_UP),
            Role::AtKindjal => Some(AT_KINDJAL_SETS_UP),
            Role::GuNiabTank => Some(GU_NIAB_SETS_UP),
            _ => None,
        }
    }

    /// Whether it goes invisible only while it stands still, as the rules' scouts and the
    /// Atreides APC are `StealthedWhenStill`.
    fn stealthed_when_still(self) -> bool {
        matches!(self, Role::Scout | Role::AtApc)
    }

    /// Whether it can dig in where it stands.
    pub fn can_deploy(self) -> bool {
        matches!(
            self,
            Role::AtKindjal
                | Role::OrMortar
                | Role::OrSaboteur
                | Role::OrKobra
                | Role::HkDevastator
                | Role::Mcv
                | Role::OrEits
                | Role::IxInfiltrator
                | Role::GuNiabTank
                | Role::IxProjector
                | Role::FrAdvFremen
        )
    }

    /// How much its shield takes, the rules' `ShieldHealth`, for the kinds with one: House
    /// Ordos's deviator, laser tank and APC.
    pub fn shield_health(self) -> Option<f32> {
        match self {
            Role::OrDeviator => Some(800.0),
            Role::OrApc => Some(500.0),
            Role::OrLaserTank => Some(300.0),
            _ => None,
        }
    }

    /// Whether a building of this house can make it. Every barracks makes scouts and
    /// engineers, every factory MCVs and missile tanks, which no house has been given yet,
    /// and every hangar the same aircraft.
    pub fn made_by(self, house: Faction) -> bool {
        match self {
            Role::AtPillbox | Role::AtRocketTurret => house == Faction::Atreides,
            Role::HkFlameTurret | Role::HkGunTurret => house == Faction::Harkonnen,
            Role::OrGasTurret | Role::OrPopUpTurret => house == Faction::Ordos,
            Role::AtInfantry | Role::AtKindjal | Role::AtSniper => house == Faction::Atreides,
            Role::HkLightInf | Role::HkTrooper | Role::HkFlamer => house == Faction::Harkonnen,
            Role::OrChemical | Role::OrSaboteur | Role::OrMortar | Role::OrAaTrooper => {
                house == Faction::Ordos
            }
            Role::AtTrike
            | Role::AtRepairUnit
            | Role::AtMongoose
            | Role::AtMinotaurus
            | Role::AtApc
            | Role::AtSonicTank => house == Faction::Atreides,
            Role::OrDustScout
            | Role::OrLaserTank
            | Role::OrKobra
            | Role::OrApc
            | Role::OrAdp
            | Role::OrEits
            | Role::OrDeviator => house == Faction::Ordos,
            Role::Palace(of) => house == of,
            Role::HkAssault
            | Role::HkBuzzsaw
            | Role::HkFlame
            | Role::HkDevastator
            | Role::HkInkVine
            | Role::HkMissile
            | Role::HkGunship
            | Role::HkAdp => house == Faction::Harkonnen,
            Role::AtAdp | Role::AtOrni => house == Faction::Atreides,
            // The original gives Ordos no landing pad.
            Role::Helipad => house != Faction::Ordos,
            _ => true,
        }
    }

    /// The armed towers a house builds, the lesser tier first.
    pub fn towers_of(house: Faction) -> [Role; 2] {
        match house {
            Faction::Atreides => [Role::AtPillbox, Role::AtRocketTurret],
            Faction::Harkonnen => [Role::HkFlameTurret, Role::HkGunTurret],
            Faction::Ordos => [Role::OrGasTurret, Role::OrPopUpTurret],
        }
    }

    /// Whether it lies sunk in the ground until it has something to fire at.
    pub fn pops_up(self) -> bool {
        matches!(self, Role::OrGasTurret | Role::OrPopUpTurret)
    }

    /// The radius of the sphere it collides with, as it comes out.
    pub fn radius(self) -> f32 {
        match self {
            // The biggest machines take three tiles across.
            Role::Mcv
            | Role::Harvester
            | Role::OrKobra
            | Role::Carryall
            | Role::AdvCarryall
            | Role::IxProjector
            | Role::WormRider
            | Role::SurfaceWorm => CELL_SIDE * SURFACE_WORM_SIZE / 2.0,
            Role::Refinery => 126.7,
            // Extras of the rules' `Size` 3, as big as a harvester.
            Role::Extra(extra)
                if ["StuntATADVCarryall", "FakeHarvester"].contains(&extra.rules_name()) =>
            {
                CELL_SIDE * 1.5
            }
            Role::Palace(Faction::Harkonnen) => 117.7,
            Role::Outpost => 67.88,
            Role::Barracks => 90.51,
            Role::Factory | Role::Hanger | Role::FrCamp => 99.56,
            Role::TlFleshVat | Role::ImBarracks => 67.88,
            Role::IxResCentre => 117.7,
            Role::GuPalace => 126.7,
            _ => self.kind().radius(),
        }
    }

    /// How many grid squares a building takes up along the map's two grid axes, across its
    /// front and from front to back: the original's, without the room left clear before it.
    pub fn plot_size(self, house: Faction) -> (i32, i32) {
        use Faction::{Atreides, Harkonnen, Ordos};
        match (self, house) {
            (Role::Barracks, Atreides) => (5, 4),
            (Role::Barracks, Harkonnen) => (5, 6),
            (Role::Barracks, Ordos) => (5, 5),
            (Role::Factory, Atreides) => (7, 6),
            (Role::Factory, Harkonnen) => (8, 8),
            (Role::Factory, Ordos) => (7, 7),
            (Role::Hanger, Atreides) => (5, 7),
            (Role::Hanger, Harkonnen) => (7, 7),
            (Role::Hanger, Ordos) => (7, 6),
            (Role::Outpost, Atreides) => (5, 4),
            (Role::Outpost, Harkonnen) => (4, 4),
            (Role::Outpost, Ordos) => (4, 3),
            (Role::Palace(Atreides), _) => (7, 7),
            (Role::Palace(Harkonnen), _) => (9, 7),
            (Role::Palace(Ordos), _) => (9, 6),
            (Role::Refinery, _) => (11, 7),
            (Role::TlFleshVat, _) => (3, 6),
            (Role::IxResCentre, _) => (7, 7),
            (Role::GuPalace, _) => (7, 13),
            (Role::ImBarracks, _) => (3, 5),
            (Role::FrCamp, _) => (6, 6),
            (Role::Helipad, _) => (2, 3),
            (Role::LaWindtrap, Harkonnen) => (3, 2),
            (Role::Smelter, _) => (4, 5),
            (Role::Wall, _) => (1, 1),
            (Role::Prop(prop), house) => prop.plot_size(house),
            (Role::Extra(extra), _) => extra.kind().plot,
            (Role::Starport, Ordos) => (9, 8),
            (Role::Starport, _) => (9, 7),
            // Deployed, as big as the original's construction yard.
            (Role::Mcv, Harkonnen) => (5, 8),
            (Role::Mcv, _) => (5, 7),
            _ => (2, 2),
        }
    }

    /// The name of its section in the rules, for one of this house: a construction yard's is
    /// the yard's, a palace its house's, a prop's or an extra's its own.
    pub fn rules_section(self, house: Faction) -> String {
        match self {
            Role::Mcv => house_letters(house).to_string() + "ConYard",
            Role::Palace(owner) => house_letters(owner).to_string() + "Palace",
            Role::Prop(prop) => prop.rules_name().to_string(),
            Role::Extra(extra) => extra.rules_name().to_string(),
            _ => self.rules_name(house),
        }
    }

    /// Whether an engineer can take one of this house over: the rules mark it
    /// `CanBeEngineered`, and nothing else they do not.
    pub fn can_be_engineered(self, house: Faction) -> bool {
        let bare = |name: &str| name.replace("SmWindtrap", "Windtrap");
        let section = bare(&self.rules_section(house));
        CAN_BE_ENGINEERED
            .iter()
            .any(|name| bare(name).eq_ignore_ascii_case(&section))
    }

    /// The rules' `Occupy` rows for it, for one whose squares are not all solid: see
    /// `OCCUPY`. A construction yard goes by the yard's name, a palace by its house's.
    fn occupy(self, house: Faction) -> Option<&'static [&'static str]> {
        type Found = ((Role, Faction), Option<&'static [&'static str]>);
        // Placing a building asks this for each square near each building, so each answer is
        // looked up once only, not by making up its rules name every time.
        thread_local! {
            static FOUND: std::cell::RefCell<Vec<Found>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        FOUND.with_borrow_mut(|found| {
            if let Some(&(_, rows)) = found.iter().find(|(of, _)| *of == (self, house)) {
                return rows;
            }
            let name = self.rules_section(house);
            let rows = OCCUPY
                .iter()
                .find(|(rules_name, _)| rules_name.eq_ignore_ascii_case(&name))
                .map(|&(_, rows)| rows);
            found.push(((self, house), rows));
            rows
        })
    }

    /// How tall the original's building is, in its coordinates.
    fn roof_height(self, house: Faction) -> f32 {
        use Faction::{Atreides, Harkonnen, Ordos};
        match (self, house) {
            (Role::Barracks, Ordos) => 120.0,
            (Role::Barracks, _) => 125.0,
            (Role::Factory | Role::Hanger, Atreides) => 135.0,
            (Role::Factory, Harkonnen) => 145.0,
            (Role::Hanger, Harkonnen) => 125.0,
            (Role::Factory | Role::Hanger, Ordos) => 115.0,
            (Role::Palace(Atreides), _) => 220.0,
            (Role::Palace(Harkonnen), _) => 285.0,
            (Role::Palace(Ordos), _) => 200.0,
            (Role::TlFleshVat, _) => 120.0,
            (Role::IxResCentre, _) => 180.0,
            (Role::GuPalace, _) => 260.0,
            (Role::ImBarracks, _) => 80.0,
            (Role::OrGasTurret, _) => 20.0,
            (Role::OrPopUpTurret, _) => 50.0,
            (
                Role::AtRocketTurret | Role::HkFlameTurret | Role::HkGunTurret | Role::AtPillbox,
                _,
            ) => 80.0,
            (Role::Helipad, _) => 72.0,
            (Role::Wall, _) => 48.0,
            (Role::Windtrap | Role::Starport, _) => 70.0,
            (Role::Mcv, _) => 107.0,
            (Role::Extra(extra), _) => extra.kind().roof,
            _ => 100.0,
        }
    }

    /// What the original's rules call it, for a unit of this house: its own name, which our
    /// name for it is in Rust's case, or for one every house has, its house's letters before it.
    pub fn rules_name(self, house: Faction) -> String {
        match self {
            Role::GuNiabTank => return "GUNIABTank".to_string(),
            Role::OrAaTrooper => return "ORAATrooper".to_string(),
            Role::ImAdvSardaukar => return "IMADVSardaukar".to_string(),
            Role::WormRider => return "WormRider".to_string(),
            Role::SurfaceWorm => return "SurfaceWorm".to_string(),
            _ => {}
        }
        let name = format!("{self:?}");
        match name.get(..2) {
            Some(own @ ("At" | "Hk" | "Or" | "Tl" | "Ix" | "Gu" | "Im" | "Fr")) => {
                own.to_uppercase() + &name[2..]
            }
            _ => house_letters(house).to_string() + &name,
        }
    }

    /// How much a computer's side makes of one as a threat, the rules' `AIThreat`, its house's
    /// own where the houses' differ. What the rules give none is none (0x439e12).
    pub fn ai_threat(self, house: Faction) -> u8 {
        // Worked out once: hunting asks for it of every unit, every update.
        static THREATS: std::sync::OnceLock<Vec<((Role, Faction), u8)>> =
            std::sync::OnceLock::new();
        let threats =
            THREATS.get_or_init(|| AI_THREATS.iter().copied().filter_map(named).collect());
        houses_own(threats.iter().copied(), self, house).unwrap_or(0)
    }

    /// How many tiles out its range is shown when it is selected, the rules' `RangeIndicator`.
    pub fn range_indicator(self) -> Option<u8> {
        RANGE_INDICATORS
            .iter()
            .find(|&&(name, _)| Role::named(name).is_some_and(|(role, _)| role == self))
            .map(|&(_, tiles)| tiles)
    }

    /// The rules' explosion it goes up in, its house's own if the houses' differ.
    pub fn explosion(self, house: Faction) -> Option<Explosion> {
        houses_own(EXPLOSIONS.iter().copied().filter_map(named), self, house)
    }

    /// The rules' `Debris` it throws when it is destroyed, its house's own if the houses' differ.
    pub fn debris(self, house: Faction) -> Option<Debris> {
        houses_own(DEBRIS.iter().copied().filter_map(named), self, house)
    }

    /// What of ours the original's rules mean by this name, and whose: a construction yard is
    /// an MCV dug in, and the small windtrap our windtrap. A name with no house's letters in
    /// front is the Atreides'.
    pub fn named(name: &str) -> Option<(Role, Faction)> {
        const HOUSES: [Faction; 3] = [Faction::Atreides, Faction::Harkonnen, Faction::Ordos];
        if let Some(prop) = Prop::named(name) {
            let house = HOUSES
                .into_iter()
                .find(|&house| name.starts_with(house_letters(house)));
            return Some((Role::Prop(prop), house.unwrap_or(Faction::Harkonnen)));
        }
        if let Some(extra) = Extra::named(name) {
            return Some((
                Role::Extra(extra),
                extra.house().unwrap_or(Faction::Harkonnen),
            ));
        }
        // A mission's own of a kind, such as its `StoryFRFremen`, is that kind.
        let name = name.strip_prefix("Story").unwrap_or(name);
        match name {
            "INMaleCiv" => return Some((Role::Civilian(Gender::Male), Faction::Atreides)),
            "INFemaleCiv" => return Some((Role::Civilian(Gender::Female), Faction::Atreides)),
            _ => {}
        }
        let name = name.replace("SmWindtrap", "Windtrap");
        let house_of = |name: &str| {
            HOUSES
                .into_iter()
                .find(|&house| name.starts_with(house_letters(house)))
        };
        if let Some(house) = house_of(&name) {
            match &name[2..] {
                "ConYard" => return Some((Role::Mcv, house)),
                "Palace" => return Some((Role::Palace(house), house)),
                _ => {}
            }
        }
        ALL_ROLES.into_iter().find_map(|role| {
            let house = HOUSES
                .into_iter()
                .find(|&house| role.rules_name(house).eq_ignore_ascii_case(&name));
            house
                .or_else(|| {
                    format!("{role:?}")
                        .eq_ignore_ascii_case(&name)
                        .then_some(Faction::Atreides)
                })
                .map(|house| (role, house_of(&name).unwrap_or(house)))
        })
    }

    /// How big the original's model of it is, in its coordinates, as [along, up, across] of a
    /// machine (to its nose, its top, to its right) or [across, up, ahead] of a building: the
    /// box the original selects it by, and a building's squares. An aircraft's up is how thick
    /// it is. Infantry with no such box have their figure's height and a usual breadth.
    pub fn original_size(self, house: Faction) -> [f32; 3] {
        match self {
            Role::Extra(extra) if self.kind().is_building() => {
                let (cols, rows) = extra.kind().plot;
                [
                    cols as f32 * CELL_SIDE,
                    extra.kind().roof,
                    rows as f32 * CELL_SIDE,
                ]
            }
            Role::Extra(_)
            | Role::GuNiabTank
            | Role::OrDeviator
            | Role::IxProjector
            | Role::AtSonicTank
            | Role::TlLeech
            | Role::WormRider
            | Role::SurfaceWorm => [1.0, 1.0, 1.0],
            Role::Prop(prop) => {
                let (cols, rows) = prop.plot_size(house);
                [
                    cols as f32 * CELL_SIDE,
                    prop.roof_height(house),
                    rows as f32 * CELL_SIDE,
                ]
            }
            Role::AtInfantry => [14.0, 35.0, 14.0],
            Role::Scout => [14.0, 36.3, 14.0],
            Role::AtSniper => [14.0, 32.4, 14.0],
            Role::Engineer => [14.0, 35.1, 14.0],
            Role::AtKindjal => [22.1, 37.3, 21.5],
            Role::HkFlamer => [14.0, 43.6, 14.0],
            Role::OrChemical | Role::OrAaTrooper => [16.1, 33.6, 13.9],
            Role::HkLightInf => [13.2, 34.4, 13.5],
            Role::HkTrooper => [15.7, 37.1, 15.4],
            Role::OrSaboteur => [12.6, 30.6, 12.0],
            Role::OrMortar => [14.0, 40.3, 14.0],
            Role::HkAssault => [61.1, 31.7, 47.7],
            Role::AtRepairUnit => [66.7, 33.1, 37.0],
            Role::Mcv => [88.6, 46.7, 64.9],
            Role::Harvester => [99.1, 53.4, 69.0],
            Role::AtTrike => [52.7, 16.1, 30.8],
            Role::HkBuzzsaw => [58.7, 50.7, 49.6],
            Role::HkFlame => [51.0, 23.7, 40.5],
            Role::HkDevastator => [89.7, 85.3, 76.6],
            Role::OrDustScout => [69.6, 20.3, 23.1],
            Role::OrLaserTank => [67.4, 34.6, 37.6],
            // Its box stands as tall as its howitzer raised: it keeps its proportions.
            Role::OrKobra => [79.4, 33.3, 45.9],
            Role::OrApc => [54.5, 49.1, 30.6],
            Role::AtApc => [43.9, 27.0, 40.5],
            Role::HkInkVine => [71.2, 23.8, 59.6],
            Role::HkMissile => [56.9, 37.6, 47.0],
            Role::AtMongoose => [41.0, 43.8, 26.4],
            Role::AtMinotaurus => [66.7, 46.6, 44.0],
            Role::AdvCarryall => [104.1, 24.5, 86.2],
            Role::Carryall => [83.9, 17.4, 82.8],
            Role::HkAdp => [69.5, 14.5, 56.6],
            Role::AtAdp => [63.8, 7.7, 71.5],
            Role::AtOrni => [52.7, 34.0, 49.5],
            Role::HkGunship => [62.0, 27.2, 84.7],
            Role::OrAdp => [18.5, 32.4, 24.6],
            Role::OrEits => [69.3, 22.5, 38.3],
            Role::FrFremen | Role::FrAdvFremen => [23.1, 35.9, 20.5],
            Role::Civilian(_) | Role::HkGeneral => [14.0, 35.0, 14.0],
            Role::ImSardaukar | Role::ImAdvSardaukar => [15.3, 38.0, 20.7],
            Role::TlContaminator => [19.1, 33.4, 16.3],
            Role::IxInfiltrator => [51.7, 12.8, 20.6],
            Role::GuMaker => [61.2, 28.8, 28.9],
            Role::Barracks
            | Role::Factory
            | Role::Hanger
            | Role::Refinery
            | Role::Outpost
            | Role::Palace(_)
            | Role::TlFleshVat
            | Role::IxResCentre
            | Role::GuPalace
            | Role::ImBarracks
            | Role::FrCamp
            | Role::Wall
            | Role::Windtrap
            | Role::LaWindtrap
            | Role::Smelter
            | Role::Starport
            | Role::Helipad
            | Role::AtRocketTurret
            | Role::HkFlameTurret
            | Role::HkGunTurret
            | Role::AtPillbox
            | Role::OrGasTurret
            | Role::OrPopUpTurret => {
                let (cols, rows) = self.plot_size(house);
                [
                    cols as f32 * CELL_SIDE,
                    self.roof_height(house),
                    rows as f32 * CELL_SIDE,
                ]
            }
        }
    }

    /// How big its own model is as it is made, in world units, measured the same way as
    /// `original_size`. Drawing tests keep these up to date with the models.
    pub fn made_size(self) -> [f32; 3] {
        match self {
            Role::AtInfantry
            | Role::FrFremen
            | Role::FrAdvFremen
            | Role::Civilian(_)
            | Role::HkGeneral
            | Role::ImSardaukar
            | Role::ImAdvSardaukar
            | Role::TlContaminator => [0.415, 0.664, 0.2685],
            Role::Scout => [0.31, 0.7703, 0.2685],
            Role::AtSniper => [0.645, 0.656, 0.2685],
            Role::Engineer => [0.4359, 0.675, 0.3266],
            Role::AtKindjal => [0.3509, 0.671, 0.2952],
            Role::HkFlamer | Role::OrChemical | Role::OrAaTrooper => [0.545, 0.666, 0.2685],
            Role::HkLightInf => [0.415, 0.671, 0.2685],
            Role::HkTrooper => [0.6017, 0.671, 0.2842],
            Role::OrSaboteur => [0.2787, 0.664, 0.3125],
            Role::OrMortar => [0.4697, 0.6645, 0.2952],
            Role::HkAssault => [1.1142, 0.66, 0.582],
            Role::AtRepairUnit => [0.8637, 0.532, 0.52],
            Role::Mcv => [3.844, 1.398, 1.64],
            Role::Harvester => [1.6096, 0.88, 1.0271],
            Role::AtTrike => [0.9226, 0.33, 0.4],
            Role::HkBuzzsaw => [1.06, 1.07, 0.74],
            Role::HkFlame => [0.9072, 0.5008, 0.6358],
            Role::HkDevastator => [2.9914, 2.98, 3.0655],
            Role::OrDustScout => [1.2179, 0.53, 0.7774],
            Role::OrLaserTank => [0.946, 0.585, 0.6],
            Role::OrKobra => [1.77, 0.5808, 0.8],
            Role::OrApc => [1.058, 0.5366, 0.78],
            Role::AtApc | Role::IxInfiltrator => [1.128, 0.5, 0.6],
            Role::HkInkVine | Role::GuMaker => [0.9416, 0.46, 0.524],
            Role::HkMissile => [0.886, 0.439, 0.53],
            Role::AtMongoose => [0.776, 0.95, 0.4258],
            Role::AtMinotaurus => [1.87, 1.3, 0.9511],
            Role::AdvCarryall => [1.12, 0.2205, 1.006],
            Role::Carryall => [1.226, 0.3213, 0.908],
            Role::HkAdp => [0.9, 0.25, 0.73],
            Role::AtAdp => [0.92, 0.273, 1.0],
            Role::AtOrni => [0.79, 0.25, 1.0048],
            Role::HkGunship => [1.14, 0.377, 1.6076],
            Role::OrAdp => [0.74, 0.3, 0.6409],
            Role::OrEits => [1.34, 0.53, 1.08],
            Role::Barracks => [2.0, 0.69, 1.424],
            Role::Factory => [2.1, 1.5, 1.724],
            // The plain block drawn for a building with no model of its own.
            Role::Hanger
            | Role::TlFleshVat
            | Role::IxResCentre
            | Role::GuPalace
            | Role::ImBarracks
            | Role::FrCamp => [2.2, 0.86, 1.824],
            Role::Refinery => [6.8307, 4.0, 5.7356],
            Role::Outpost => [2.3, 1.95, 2.324],
            Role::Palace(Faction::Atreides) => [2.4, 1.5, 2.0],
            Role::Palace(Faction::Harkonnen) => [3.92, 4.7, 3.934],
            Role::Palace(Faction::Ordos) => [2.6, 2.2, 1.424],
            Role::Helipad => [1.36, 1.57, 2.0],
            Role::AtRocketTurret | Role::HkGunTurret => [1.0, 1.52, 1.0],
            Role::HkFlameTurret => [1.0, 1.4, 1.0],
            Role::AtPillbox => [1.24, 1.4, 1.24],
            // Risen, with its gun out.
            Role::OrGasTurret => [1.0, 0.645, 1.0],
            Role::OrPopUpTurret => [1.0, 0.63, 1.0],
            Role::Wall
            | Role::Prop(_)
            | Role::Extra(_)
            | Role::GuNiabTank
            | Role::OrDeviator
            | Role::IxProjector
            | Role::AtSonicTank
            | Role::TlLeech
            | Role::WormRider
            | Role::SurfaceWorm => [1.0, 1.0, 1.0],
            Role::Windtrap => [1.0, 1.4, 1.0],
            // The plain block drawn for a building with no model of its own.
            Role::Starport | Role::LaWindtrap | Role::Smelter => [2.2, 0.86, 1.824],
        }
    }

    /// How big an MCV's model is deployed, as it is made, as [along, up, across].
    fn deployed_size(house: Faction) -> [f32; 3] {
        let up = match house {
            Faction::Atreides => 2.252,
            Faction::Harkonnen => 2.122,
            Faction::Ordos => 1.952,
        };
        [3.986, up, 2.2]
    }

    /// How many times its model is stretched along each of its own three axes, as given in
    /// `original_size`, to be as big as the original's. Infantry are stretched along by as much
    /// as across, so that what they hold out in front keeps its length.
    pub fn stretch(self, house: Faction) -> [f32; 3] {
        let (wanted, made) = (self.original_size(house), self.made_size());
        let [along, up, across] = std::array::from_fn(|i| wanted[i] / made[i]);
        if self.kind() == UnitKind::Infantry {
            [across, up, across]
        } else {
            [along, up, across]
        }
    }

    /// The squares it would take up with its middle as near this place as the grid allows,
    /// looking the usual way.
    pub fn plot_at(self, house: Faction, at: (f32, f32)) -> Plot {
        self.plot_facing(house, at, Facing::default())
    }

    /// The squares it would take up with its middle as near this place as the grid allows,
    /// looking this way.
    pub fn plot_facing(self, house: Faction, (x, z): (f32, f32), facing: Facing) -> Plot {
        let (cols, rows) = self.plot_size(house);
        let (cols, rows) = if facing.swaps_sides() {
            (rows, cols)
        } else {
            (cols, rows)
        };
        let (u, v) = world_to_grid(x, z);
        Plot {
            u: (u - cols as f32 / 2.0).round() as i32,
            v: (v - rows as f32 / 2.0).round() as i32,
            cols,
            rows,
        }
    }

    /// The grid squares of a building of this house on this plot, looking this way, that its
    /// rules' `Occupy` marks with one of these letters: all of them for one whose squares are
    /// all solid.
    pub fn squares_marked_on(
        self,
        house: Faction,
        plot: Plot,
        facing: Facing,
        marks: &'static [u8],
    ) -> impl Iterator<Item = (i32, i32)> {
        let (cols, rows) = self.plot_size(house);
        let grid = self.occupy(house);
        let (middle_u, middle_v) = (
            plot.u as f32 + plot.cols as f32 / 2.0,
            plot.v as f32 + plot.rows as f32 / 2.0,
        );
        (0..rows).flat_map(move |row| {
            (0..cols).filter_map(move |col| {
                let solid = grid.is_none_or(|grid| {
                    let back = grid.len().saturating_sub(rows as usize);
                    grid.get(back + row as usize)
                        .and_then(|line| line.as_bytes().get(col as usize))
                        .is_some_and(|mark| marks.contains(mark))
                });
                let across = col as f32 + 0.5 - cols as f32 / 2.0;
                let ahead = rows as f32 / 2.0 - row as f32 - 0.5;
                let (du, dv) = facing.turned((across, ahead));
                solid.then(|| {
                    (
                        (middle_u + du).floor() as i32,
                        (middle_v + dv).floor() as i32,
                    )
                })
            })
        })
    }

    /// How many rows its rules' `Occupy` has in front of its plot, kept clear.
    fn rows_kept_clear(self, house: Faction) -> usize {
        let (_, rows) = self.plot_size(house);
        self.occupy(house)
            .map_or(0, |grid| grid.len().saturating_sub(rows as usize))
    }

    /// The grid squares in front of a building of this house on this plot, looking this way,
    /// that its rules' `Occupy` keeps clear, `s`.
    pub fn squares_kept_clear_on(
        self,
        house: Faction,
        plot: Plot,
        facing: Facing,
    ) -> impl Iterator<Item = (i32, i32)> {
        let (cols, rows) = self.plot_size(house);
        let grid = self.occupy(house).unwrap_or(&[]);
        let front = self.rows_kept_clear(house);
        let (middle_u, middle_v) = (
            plot.u as f32 + plot.cols as f32 / 2.0,
            plot.v as f32 + plot.rows as f32 / 2.0,
        );
        (0..front).flat_map(move |row| {
            (0..cols).filter_map(move |col| {
                let line = grid[row].as_bytes();
                let across = col as f32 + 0.5 - cols as f32 / 2.0;
                let ahead = rows as f32 / 2.0 + (front - row) as f32 - 0.5;
                let (du, dv) = facing.turned((across, ahead));
                (line.get(col as usize) == Some(&b's')).then(|| {
                    (
                        (middle_u + du).floor() as i32,
                        (middle_v + dv).floor() as i32,
                    )
                })
            })
        })
    }

    /// The grid squares that must be free for a building of this house to go up on this plot,
    /// looking this way, as GAME.EXE checks them before placing it (`0x595f60`): those its
    /// rules' `Occupy` marks as the building, `b`, `d` and `p`, and the room it keeps clear in
    /// front, `s`. Open ground it marks `n` is not its.
    pub fn plan_squares(
        self,
        house: Faction,
        plot: Plot,
        facing: Facing,
    ) -> impl Iterator<Item = (i32, i32)> {
        self.squares_marked_on(house, plot, facing, b"bdp")
            .chain(self.squares_kept_clear_on(house, plot, facing))
    }

    /// Whether this square of its plot is where what it makes comes out: the middle of the
    /// side its door is on.
    pub fn is_exit(self, house: Faction, plot: Plot, facing: Facing, (u, v): (i32, i32)) -> bool {
        let middle_u = plot.u + plot.cols / 2;
        let middle_v = plot.v + plot.rows / 2;
        let along_u = (middle_u - 1..=middle_u).contains(&u);
        let along_v = (middle_v - 1..=middle_v).contains(&v);
        let exit = self.makes_units()
            && match facing {
                Facing::LeftBottom => v == plot.v + plot.rows - 1 && along_u,
                Facing::RightTop => v == plot.v && along_u,
                Facing::RightBottom => u == plot.u + plot.cols - 1 && along_v,
                Facing::LeftTop => u == plot.u && along_v,
            };
        exit || self.is_under_pad(house, plot, facing, (u, v))
    }

    /// Whether the middle of this grid cell of its plot lies on one of a refinery's pads,
    /// where harvesters come in.
    fn is_under_pad(self, house: Faction, plot: Plot, facing: Facing, (u, v): (i32, i32)) -> bool {
        let (x, z) = grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
        let (middle_x, middle_z) = plot.center();
        let (half_across, half_along) = (35.3, 56.57);
        self == Role::Refinery
            && (0..REFINERY_PAD_TURNS.len()).any(|pad| {
                let (middle, way) = refinery_pad(house, pad);
                let (pad_x, pad_z) = facing.turned(middle);
                let (out_x, out_z) = facing.turned(way);
                let (dx, dz) = (x - middle_x - pad_x, z - middle_z - pad_z);
                (dx * out_x + dz * out_z).abs() <= half_along
                    && (dx * out_z - dz * out_x).abs() <= half_across
            })
    }

    /// Whether it runs on wheels or tracks, and so raises dust on sand.
    pub fn rolls(self) -> bool {
        self.kind() == UnitKind::Vehicle
            && !matches!(
                self,
                Role::AtMongoose
                    | Role::AtMinotaurus
                    | Role::HkDevastator
                    | Role::OrDustScout
                    | Role::OrLaserTank
                    | Role::OrApc
            )
    }

    /// Whether it glides over the ground, going any way at once and turning its nose slowly.
    pub fn glides(self) -> bool {
        matches!(self, Role::OrLaserTank | Role::OrApc)
    }

    /// Whether infantry can get in it, to be carried about.
    pub fn carries_infantry(self) -> bool {
        matches!(self, Role::OrApc | Role::AtApc)
    }

    /// How high a building reaches, as it is drawn: as high as the original's roof.
    pub fn building_top(self, house: Faction) -> f32 {
        self.roof_height(house)
    }

    /// Whether it sits on the ground when it has nowhere to go.
    pub fn lands(self) -> bool {
        matches!(self, Role::AtOrni | Role::HkGunship)
    }

    /// How many rockets it can carry, if it must go back to a landing pad for more.
    pub fn rocket_load(self) -> Option<u8> {
        match self {
            Role::AtOrni => Some(12),
            Role::HkGunship => Some(6),
            _ => None,
        }
    }

    /// Whether it must keep flying forward, unable to hang in the air.
    fn never_stops(self) -> bool {
        match self {
            Role::AtAdp => true,
            // The others the rules mark `Circles`, but for the carryalls.
            Role::Extra(extra) => {
                ["GUNIAP", "GUScavenger", "TLINFlyer", "StuntFrigate"].contains(&extra.rules_name())
            }
            _ => false,
        }
    }

    /// Whether the player can send it anywhere: a carryall goes about by itself.
    pub fn goes_where_told(self) -> bool {
        self != Role::Carryall
    }

    /// Its height above the ground when it first appears.
    fn starting_altitude(self) -> f32 {
        if self.lands() {
            0.0
        } else {
            self.kind().altitude()
        }
    }

    /// The building that makes it, if anything does: a mini-house's own for its units.
    pub fn made_in(self) -> Option<Role> {
        match (self, self.kind()) {
            (Role::FrFremen | Role::FrAdvFremen, _) => Some(Role::FrCamp),
            (Role::ImSardaukar | Role::ImAdvSardaukar, _) => Some(Role::ImBarracks),
            (Role::TlContaminator | Role::TlLeech, _) => Some(Role::TlFleshVat),
            (Role::IxInfiltrator | Role::IxProjector, _) => Some(Role::IxResCentre),
            (Role::GuMaker | Role::GuNiabTank, _) => Some(Role::GuPalace),
            (_, UnitKind::Infantry) => Some(Role::Barracks),
            (_, UnitKind::Vehicle) => Some(Role::Factory),
            (_, UnitKind::Aircraft) => Some(Role::Hanger),
            (_, UnitKind::Tower | UnitKind::Building) => None,
        }
    }

    /// Whether it squashes the enemy's infantry it drives over, as the original's `Crushes`
    /// has it: not a sand bike, a dust scout, a laser tank or the Ordos' APC.
    pub fn crushes(self) -> bool {
        matches!(
            self,
            Role::Harvester
                | Role::Mcv
                | Role::HkDevastator
                | Role::HkFlame
                | Role::HkMissile
                | Role::HkAssault
                | Role::HkBuzzsaw
                | Role::HkInkVine
                | Role::AtApc
                | Role::AtRepairUnit
                | Role::AtMongoose
                | Role::AtMinotaurus
                | Role::OrKobra
                | Role::AtSonicTank
        ) || matches!(self, Role::Extra(extra) if extra.kind().crushes)
    }

    #[cfg(test)]
    fn for_kind(kind: UnitKind) -> Self {
        match kind {
            UnitKind::Infantry => Role::AtInfantry,
            UnitKind::Vehicle => Role::HkAssault,
            UnitKind::Aircraft => Role::AdvCarryall,
            UnitKind::Tower => Role::AtRocketTurret,
            UnitKind::Building => Role::Barracks,
        }
    }
}

/// How fast a soldier comes down by parachute.
const PARACHUTE_SPEED: f32 = 54.31;
/// How many soldiers an APC has room for.
pub const APC_ROOM: usize = 5;
/// How near a soldier has to come to the edge of an APC to get in.
const BOARDING_REACH: f32 = 22.63;
/// Where an Ordos APC's rockets leave its pods, and an Atreides APC's gunfire its guns, as
/// (ahead, up, to either side) of its middle.
pub const APC_ROCKET_TIP: [f32; 3] = [0.36, 0.47, 0.32];
pub const APC_GUN_TIP: [f32; 3] = [0.62, 0.45, 0.04];
/// How far a dust scout's legs step for each radian it turns on the spot.
const LEGS_PER_TURN: f32 = 20.36;
/// Which place for a base holds the player's second group in a battle set up for tests: off to
/// the east, a long scroll from the first.
#[cfg(test)]
const SECOND_GROUP_SPOT: usize = 2;
/// A block of the player's this deep has a row of aircraft.
#[cfg(test)]
const ROWS_WITH_AIRCRAFT: usize = 4;
/// How far to the side of its group's middle the player's tower stands.
#[cfg(test)]
const PLAYER_TOWER_OFFSET: f32 = -153.9;
/// How far to the side of its group's middle an opponent's tower stands. Not so far that it
/// leaves the land kept clear around the ring.
#[cfg(test)]
const OPPONENT_TOWER_OFFSET: f32 = 158.4;
/// How high a tower's tubes are.
pub const TUBE_HEIGHT: f32 = 1.26;
/// How far ahead of a tower's middle its tubes end, and how far apart they stand from it.
const TUBE_REACH: f32 = 0.7;
/// How far ahead of a tower's middle its tubes are hinged, and how long they are from there.
pub const TUBE_HINGE: f32 = 0.1;
pub const TUBE_LENGTH: f32 = TUBE_REACH - TUBE_HINGE;
pub const TUBE_SPREAD: f32 = 0.18;
/// How far a pop-up turret's middle rises out of its base to fire.
pub const TURRET_RISE: f32 = 0.32;
/// How high a pop-up turret's gun is while it is sunk.
const TURRET_MUZZLE_UP: f32 = 0.2;
/// Where a Devastator's plasma guns end, as (ahead, up, to the side).
pub const WALKER_PLASMA_TIP: (f32, f32, f32) = (1.45, 2.05, 0.82);
/// Where its rocket tubes end, and how far to each side the three of them are.
pub const WALKER_ROCKET_AHEAD: f32 = 0.05;
pub const WALKER_ROCKET_UP: f32 = 2.82;
pub const WALKER_ROCKET_SIDES: [f32; 3] = [-0.24, 0.0, 0.24];
/// Where a missile tank's rockets lie from its middle, in the order they are fired: the left
/// rack's three, then the right rack's.
pub const ROCKET_SIDES: [f32; 6] = [-0.21, -0.14, -0.07, 0.07, 0.14, 0.21];
/// How high a missile tank's rockets lie, and how far ahead of its middle they end.
pub const ROCKET_HEIGHT: f32 = 0.35;
const ROCKET_REACH: f32 = 0.3;
/// Where a Heavy Strider's cannons lie from its middle, in the order they fire.
pub const CANNON_SIDES: [f32; 4] = [-0.3, -0.14, 0.14, 0.3];
/// How high its cannons are, and how far ahead of its middle they end.
pub const CANNON_HEIGHT: f32 = 1.05;
pub const CANNON_REACH: f32 = 1.45;
/// What its gun platform tilts about to aim, as [along, up] from its middle; how far ahead
/// its cannons are hinged on the platform; and how much of the aim the platform's tilt takes,
/// the cannons elevating through the rest.
pub const PLATFORM_PIVOT: [f32; 2] = [0.0, 0.92];
pub const CANNON_HINGE: f32 = 0.43;
pub const PLATFORM_SHARE_OF_PITCH: f32 = 0.4;
/// The longest a building takes to go up once it has been put down: most buildings'
/// construction models' Construct runs, 70 frames at 25 a second.
#[cfg(test)]
pub const CONSTRUCTION_SECONDS: f32 = 70.0 / 25.0;
/// The way an MCV faces to deploy, and a projector: along +z, to the map's left-bottom edge.
const MCV_DEPLOY_HEADING: f32 = FRAC_PI_2;
/// How long a construction yard takes to put itself together out of an MCV, and to fold back
/// into one: its `_HC` model's Construct and Deconstruct, 192 frames each at 25 a second.
pub const YARD_ASSEMBLES: f32 = 192.0 / 25.0;
/// How many empty squares may lie between a new building and the nearest of its owner's: the
/// rules' `MaxBuildingPlacementTileDist` of 6 squares from one of its squares to one of theirs,
/// either way across (0x595c90).
pub const BUILD_REACH: i32 = 5;

/// Where a Kobra's cannon tip is, as [along, up], on its tracks and raised when deployed.
pub const OR_KOBRA_TIP: [f32; 2] = [1.05, 0.5];
pub const OR_KOBRA_RAISED_TIP: [f32; 2] = [0.97, 2.1];
/// How many seconds a Kobra takes to raise its cannon all the way, and to lower it again: the
/// original's "Deploy Gun" and "Undeploy Gun", 50 and 40 frames at 25 a second.
const OR_KOBRA_SETS_UP: (f32, f32) = (2.0, 1.6);
/// How many seconds a Kindjal takes to set its gun up, and to pack it up again: 62 and 74
/// frames.
const AT_KINDJAL_SETS_UP: (f32, f32) = (2.48, 2.96);
/// How many seconds a NIAB tank takes to open its portal, and to close it again: its
/// "Deploy Gun" and "Undeploy Gun", 4 and 8 frames.
const GU_NIAB_SETS_UP: (f32, f32) = (4.0 / UPDATES_PER_SECOND, 8.0 / UPDATES_PER_SECOND);

/// How far ahead of a Kobra's middle the top of its leg is, which its raised cannon swings
/// round on.
pub const OR_KOBRA_SWIVEL: f32 = 0.1;
/// How fast a deployed Kobra swings its cannon round: the original's 4° each update.
pub const OR_KOBRA_GUN_TURN: f32 = 4.0 * std::f32::consts::PI / 180.0 * UPDATES_PER_SECOND;

/// Where a point given as (ahead, side) on a Kobra comes to once its cannon has swung this far
/// round on the top of its leg.
pub fn or_kobra_swung((ahead, side): (f32, f32), turn: f32) -> (f32, f32) {
    let (sin, cos) = turn.sin_cos();
    let ahead = ahead - OR_KOBRA_SWIVEL;
    (
        OR_KOBRA_SWIVEL + ahead * cos - side * sin,
        ahead * sin + side * cos,
    )
}

/// Where a Kobra's cannon tip is with the cannon raised this far, from 0 to 1.
pub fn or_kobra_tip(raised: f32) -> [f32; 2] {
    let ease = raised * raised * (3.0 - 2.0 * raised);
    [0, 1].map(|i| OR_KOBRA_TIP[i] + (OR_KOBRA_RAISED_TIP[i] - OR_KOBRA_TIP[i]) * ease)
}
/// How high a Strider's missiles leave from.
const STRIDER_MUZZLE_HEIGHT: f32 = 0.86;

/// How big a mark a palace's superweapon puts on what it strikes, as the rules' `SmallHawkFX`,
/// `MediumChaosFX` and so on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Small,
    Medium,
    Large,
}

/// What a unit was told to go after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// By id: an enemy to fight, or for a repair vehicle a friendly vehicle to look after.
    Unit(u32),
    /// By id: any unit at all it was forced to fire on, friendly or not.
    Forced(u32),
    /// A place on the map (x, z) to fire at until told otherwise.
    Place(f32, f32),
    /// By id: a hurt friend a repair vehicle went to by itself, until it is mended.
    Rescue(u32),
    /// By id: infantry attacking a vehicle with no other answer to it, to drive over.
    RunOver(u32),
}

/// Which of the rules' `[DebrisTypes]` a kind throws when it is destroyed, by its `Debris`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Debris {
    Large,
    Medium,
    Small,
}

/// Which of the rules' `[ExplosionTypes]` a kind goes up in when it is destroyed, by its
/// `ExplosionType`, followed through a bullet's where it names one (`BarrelBomb`,
/// `SabotuerDeath`): each is a model of the disc's, as `ArtIni.txt` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Explosion {
    /// `SmExplosion`.
    Small,
    /// `Explosion`.
    Normal,
    /// `MidExplosion`.
    Mid,
    /// `BigExplosion`.
    Big,
    /// `AerialExplosion`.
    Aerial,
}

/// The rules' `ExplosionType` of every kind that goes up in one of `Explosion`'s, by the
/// rules' name for it.
const EXPLOSIONS: [(&str, Explosion); 187] = [
    ("AKINDrKynes", Explosion::Mid),
    ("AKINNoddingDonkey", Explosion::Mid),
    ("AKINSilo", Explosion::Mid),
    ("ATADP", Explosion::Aerial),
    ("ATADVCarryall", Explosion::Aerial),
    ("ATAPC", Explosion::Normal),
    ("ATBarracks", Explosion::Mid),
    ("ATConYard", Explosion::Big),
    ("ATFactory", Explosion::Big),
    ("ATFactoryFrigate", Explosion::Big),
    ("ATHanger", Explosion::Big),
    ("ATHelipad", Explosion::Mid),
    ("ATINBrancastle", Explosion::Mid),
    ("ATINEagleHouse", Explosion::Mid),
    ("ATINHouse2", Explosion::Mid),
    ("ATINHouse3", Explosion::Mid),
    ("ATINHouse4", Explosion::Mid),
    ("ATINStPauls", Explosion::Mid),
    ("ATINSultan", Explosion::Mid),
    ("ATMinotaurus", Explosion::Normal),
    ("ATMongoose", Explosion::Normal),
    ("ATOrni", Explosion::Aerial),
    ("ATOutpost", Explosion::Mid),
    ("ATPalace", Explosion::Big),
    ("ATPillBox", Explosion::Small),
    ("ATRefinery", Explosion::Big),
    ("ATRepairUnit", Explosion::Normal),
    ("ATRocketTurret", Explosion::Small),
    ("ATSmWindtrap", Explosion::Normal),
    ("ATSonicTank", Explosion::Normal),
    ("ATStarport", Explosion::Mid),
    ("ATTrike", Explosion::Small),
    ("ATWall", Explosion::Small),
    ("BarrelBomb", Explosion::Normal),
    ("Carryall", Explosion::Aerial),
    ("FRCamp", Explosion::Mid),
    ("FakeHarvester", Explosion::Normal),
    ("Frigate", Explosion::Normal),
    ("GPINSpotlight", Explosion::Small),
    ("GUMaker", Explosion::Normal),
    ("GUMegaCannon", Explosion::Big),
    ("GUNIABTank", Explosion::Normal),
    ("GUNIAP", Explosion::Normal),
    ("GUPalace", Explosion::Big),
    ("GURefinery", Explosion::Big),
    ("GUScavenger", Explosion::Normal),
    ("GUWormCatcher", Explosion::Normal),
    ("GUbubble", Explosion::Mid),
    ("GUglasstank", Explosion::Mid),
    ("GUpyramid", Explosion::Big),
    ("HKADP", Explosion::Aerial),
    ("HKADVCarryall", Explosion::Aerial),
    ("HKAssault", Explosion::Normal),
    ("HKBarracks", Explosion::Mid),
    ("HKBuzzsaw", Explosion::Normal),
    ("HKConYard", Explosion::Big),
    ("HKDevastator", Explosion::Normal),
    ("HKFactory", Explosion::Big),
    ("HKFactoryFrigate", Explosion::Big),
    ("HKFlame", Explosion::Normal),
    ("HKFlameTurret", Explosion::Small),
    ("HKGunTurret", Explosion::Small),
    ("HKGunship", Explosion::Aerial),
    ("HKHanger", Explosion::Mid),
    ("HKHelipad", Explosion::Mid),
    ("HKINApartments", Explosion::Mid),
    ("HKINGiediRef", Explosion::Mid),
    ("HKINHammock", Explosion::Mid),
    ("HKINHexHouse", Explosion::Mid),
    ("HKINHouse", Explosion::Mid),
    ("HKINHouse2", Explosion::Mid),
    ("HKINHouse3", Explosion::Mid),
    ("HKINHouse5", Explosion::Mid),
    ("HKINHut", Explosion::Mid),
    ("HKINMossPalace", Explosion::Mid),
    ("HKINPyramid", Explosion::Mid),
    ("HKINRockHouse", Explosion::Mid),
    ("HKINStephouse", Explosion::Mid),
    ("HKINSultan", Explosion::Mid),
    ("HKINTYower", Explosion::Mid),
    ("HKINTennament", Explosion::Mid),
    ("HKINTennament2", Explosion::Mid),
    ("HKINTownhall", Explosion::Mid),
    ("HKINTrafford", Explosion::Mid),
    ("HKINTwafford", Explosion::Mid),
    ("HKInkVine", Explosion::Normal),
    ("HKMissile", Explosion::Normal),
    ("HKOutpost", Explosion::Mid),
    ("HKPalace", Explosion::Big),
    ("HKRefinery", Explosion::Big),
    ("HKSmWindtrap", Explosion::Normal),
    ("HKStarport", Explosion::Mid),
    ("HKWall", Explosion::Small),
    ("HLINElectricVent", Explosion::Mid),
    ("HLINLighGate", Explosion::Mid),
    ("HLINMHut", Explosion::Mid),
    ("HLINMHut2", Explosion::Mid),
    ("HLINOxygen", Explosion::Mid),
    ("Harvester", Explosion::Normal),
    ("IMAPC", Explosion::Normal),
    ("IMBarracks", Explosion::Mid),
    ("IMDropShip", Explosion::Aerial),
    ("IMMonument", Explosion::Small),
    ("IMTank", Explosion::Normal),
    ("INBarrel1", Explosion::Normal),
    ("INBarrel2", Explosion::Normal),
    ("INBuggy", Explosion::Normal),
    ("INBuggyWreck", Explosion::Normal),
    ("INCrash", Explosion::Small),
    ("INFRBiker", Explosion::Normal),
    ("INFRTent", Explosion::Mid),
    ("INFRTent2", Explosion::Mid),
    ("INGUCyclopseHouse", Explosion::Mid),
    ("INGUJackelHouse", Explosion::Mid),
    ("INHarvesterWreck", Explosion::Normal),
    ("INHouse", Explosion::Mid),
    ("INIMShed", Explosion::Mid),
    ("INIMShed2", Explosion::Mid),
    ("INIXDome", Explosion::Mid),
    ("INIXTower", Explosion::Mid),
    ("INIXTower2", Explosion::Mid),
    ("INIXTransport", Explosion::Normal),
    ("INMartHouse", Explosion::Mid),
    ("INMartHouse2", Explosion::Mid),
    ("INMedicalVehicle", Explosion::Normal),
    ("INMedicalWreck", Explosion::Normal),
    ("INPalace", Explosion::Big),
    ("INSandCrawler", Explosion::Normal),
    ("INSandCrawlerWreck", Explosion::Normal),
    ("INStore", Explosion::Mid),
    ("INStore2", Explosion::Mid),
    ("INTLTransport", Explosion::Normal),
    ("INTLWalker", Explosion::Normal),
    ("INTLWindtrap", Explosion::Normal),
    ("INWorkshop", Explosion::Mid),
    ("IXInfiltrator", Explosion::Normal),
    ("IXMegaCannon", Explosion::Big),
    ("IXProjector", Explosion::Normal),
    ("IXRefinery", Explosion::Big),
    ("IXResCentre", Explosion::Big),
    ("IXTransport", Explosion::Small),
    ("IXWall", Explosion::Small),
    ("IXWindtrap", Explosion::Normal),
    ("InfiltratorDeath", Explosion::Normal),
    ("MCV", Explosion::Normal),
    ("ORADP", Explosion::Aerial),
    ("ORADVCarryall", Explosion::Aerial),
    ("ORAPC", Explosion::Normal),
    ("ORBarracks", Explosion::Mid),
    ("ORConYard", Explosion::Big),
    ("ORDeviator", Explosion::Normal),
    ("ORDustScout", Explosion::Small),
    ("OREITS", Explosion::Aerial),
    ("ORFactory", Explosion::Big),
    ("ORFactoryFrigate", Explosion::Big),
    ("ORGasTurret", Explosion::Small),
    ("ORHanger", Explosion::Mid),
    ("ORINBubbleHouse", Explosion::Mid),
    ("ORINHall", Explosion::Big),
    ("ORINIndi", Explosion::Mid),
    ("ORINOuthouse", Explosion::Mid),
    ("ORINSnakeHouse", Explosion::Mid),
    ("ORINTower", Explosion::Mid),
    ("ORINTower2", Explosion::Mid),
    ("ORINTownHall", Explosion::Mid),
    ("ORKobra", Explosion::Normal),
    ("ORLaserTank", Explosion::Normal),
    ("OROutpost", Explosion::Mid),
    ("ORPalace", Explosion::Big),
    ("ORPopUpTurret", Explosion::Small),
    ("ORRefinery", Explosion::Big),
    ("ORSaboteur", Explosion::Normal),
    ("ORSmWindtrap", Explosion::Small),
    ("ORStarport", Explosion::Mid),
    ("ORWall", Explosion::Small),
    ("SMQuad", Explosion::Normal),
    ("SMStarport", Explosion::Big),
    ("SaboteurBomb", Explosion::Normal),
    ("SabotuerDeath", Explosion::Normal),
    ("Ship", Explosion::Mid),
    ("StuntATADVCarryall", Explosion::Aerial),
    ("StuntFrigate", Explosion::Big),
    ("TLFleshVat", Explosion::Mid),
    ("TLINFlyer", Explosion::Normal),
    ("TLINGreenhouse", Explosion::Mid),
    ("TLTransport", Explosion::Small),
    ("TLTurret", Explosion::Normal),
];

/// A kind's rules' `Cost`, `Health` and `BuildTime`, those it has.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Figures {
    cost: Option<i32>,
    health: Option<f32>,
    build_time: Option<u32>,
}

/// The rules' `Cost`, `Health` and `BuildTime` (in updates) of every kind of ours, by the
/// name of its section: the last of a key a section gives twice before its first
/// `VeterancyLevel`, as GAME.EXE reads the file line by line, and the commented-out large
/// windtraps' and smelters'. What follows a `VeterancyLevel` is that level's.
#[rustfmt::skip]
const FIGURES: [(&str, Option<i32>, Option<u32>, Option<u32>); 106] = [
    ("ATADP", Some(800), Some(1200), Some(499)),
    ("ATADVCarryall", Some(1800), Some(900), Some(648)),
    ("ATAPC", Some(600), Some(1200), Some(499)),
    ("ATBarracks", Some(225), Some(2500), Some(309)),
    ("ATEngineer", Some(400), Some(400), Some(350)),
    ("ATFactory", Some(1000), Some(4000), Some(864)),
    ("ATHanger", Some(1300), Some(3500), Some(540)),
    ("ATHelipad", Some(800), Some(2000), Some(240)),
    ("ATInfantry", Some(60), Some(600), Some(87)),
    ("ATKindjal", Some(150), Some(600), Some(144)),
    ("ATLaWindtrap", Some(300), Some(4000), Some(309)),
    ("ATMinotaurus", Some(1300), Some(2500), Some(589)),
    ("ATMongoose", Some(800), Some(1600), Some(460)),
    ("ATOrni", Some(1000), Some(1600), Some(499)),
    ("ATOutpost", Some(400), Some(2500), Some(240)),
    ("ATPalace", Some(1600), Some(3000), Some(1080)),
    ("ATPillBox", Some(550), Some(2700), Some(240)),
    ("ATRefinery", Some(1500), Some(3000), Some(720)),
    ("ATRepairUnit", Some(650), Some(1100), Some(589)),
    ("ATRocketTurret", Some(1200), Some(4000), Some(309)),
    ("ATScout", Some(30), Some(200), Some(65)),
    ("ATSmelter", Some(1500), Some(3000), None),
    ("ATSmWindtrap", Some(225), Some(1500), Some(240)),
    ("ATSniper", Some(150), Some(600), Some(99)),
    ("ATSonicTank", Some(1400), Some(2000), Some(648)),
    ("ATStarport", Some(1500), Some(2500), Some(720)),
    ("ATTrike", Some(300), Some(1200), Some(150)),
    ("ATWall", Some(20), Some(1000), Some(60)),
    ("Carryall", Some(1100), Some(1600), Some(450)),
    ("FRADVFremen", Some(250), Some(1000), Some(589)),
    ("FRCamp", Some(600), Some(2000), Some(540)),
    ("FRFremen", Some(150), Some(800), Some(432)),
    ("GUMaker", Some(1000), Some(1000), Some(589)),
    ("GUNIABTank", Some(2000), Some(3000), Some(720)),
    ("GUPalace", Some(2000), Some(5000), Some(1080)),
    ("Harvester", Some(1000), Some(3500), Some(504)),
    ("HKADP", Some(1500), Some(1200), Some(750)),
    ("HKADVCarryall", Some(1800), Some(900), Some(648)),
    ("HKAssault", Some(900), Some(2400), Some(492)),
    ("HKBarracks", Some(225), Some(2500), Some(309)),
    ("HKBuzzsaw", Some(350), Some(1300), Some(180)),
    ("HKDevastator", Some(1750), Some(5000), Some(648)),
    ("HKEngineer", Some(400), Some(600), Some(350)),
    ("HKFactory", Some(1000), Some(4000), Some(864)),
    ("HKFlame", Some(900), Some(1800), Some(499)),
    ("HKFlamer", Some(150), Some(800), Some(144)),
    ("HKFlameTurret", Some(550), Some(2700), Some(240)),
    ("HKGeneral", Some(40), Some(700), None),
    ("HKGunship", Some(1000), Some(2600), Some(499)),
    ("HKGunTurret", Some(1200), Some(3000), Some(309)),
    ("HKHanger", Some(1300), Some(3500), Some(540)),
    ("HKHelipad", Some(800), Some(2000), Some(240)),
    ("HKInkVine", Some(1000), Some(2000), Some(589)),
    ("HKLaWindtrap", Some(300), Some(4000), Some(309)),
    ("HKLightInf", Some(50), Some(600), Some(87)),
    ("HKMissile", Some(1200), Some(1100), Some(589)),
    ("HKOutpost", Some(400), Some(2500), Some(240)),
    ("HKPalace", Some(1600), Some(3000), Some(1080)),
    ("HKRefinery", Some(1500), Some(3000), Some(720)),
    ("HKScout", Some(30), Some(200), Some(86)),
    ("HKSmelter", Some(1500), Some(3000), None),
    ("HKSmWindtrap", Some(225), Some(1500), Some(240)),
    ("HKStarport", Some(1500), Some(2500), Some(720)),
    ("HKTrooper", Some(90), Some(300), Some(99)),
    ("HKWall", Some(20), Some(1000), Some(60)),
    ("IMADVSardaukar", Some(350), Some(1800), Some(689)),
    ("IMBarracks", Some(700), Some(3200), Some(540)),
    ("IMSardaukar", Some(300), Some(900), Some(432)),
    ("INFemaleCiv", Some(150), Some(400), None),
    ("INMaleCiv", Some(150), Some(400), None),
    ("IXInfiltrator", Some(500), Some(800), Some(432)),
    ("IXProjector", Some(1500), Some(1000), Some(589)),
    ("IXResCentre", Some(1000), Some(4000), Some(864)),
    ("MCV", Some(2000), Some(4500), Some(864)),
    ("ORAATrooper", Some(100), Some(300), Some(99)),
    ("ORADP", Some(600), Some(1100), Some(499)),
    ("ORADVCarryall", Some(1800), Some(900), Some(648)),
    ("ORAPC", Some(900), Some(500), Some(499)),
    ("ORBarracks", Some(225), Some(2500), Some(309)),
    ("ORChemical", Some(50), Some(575), Some(87)),
    ("ORDeviator", Some(950), Some(1300), Some(648)),
    ("ORDustScout", Some(350), Some(1100), Some(150)),
    ("OREITS", Some(2000), Some(1750), Some(499)),
    ("OREngineer", Some(400), Some(400), Some(350)),
    ("ORFactory", Some(1000), Some(4000), Some(864)),
    ("ORGasTurret", Some(550), Some(2700), Some(240)),
    ("ORHanger", Some(1300), Some(3500), Some(540)),
    ("ORKobra", Some(1200), Some(3000), Some(589)),
    ("ORLaserTank", Some(700), Some(800), Some(432)),
    ("ORLaWindtrap", Some(350), Some(4000), Some(309)),
    ("ORMortar", Some(100), Some(700), Some(144)),
    ("OROutpost", Some(400), Some(2500), Some(240)),
    ("ORPalace", Some(1600), Some(3000), Some(1080)),
    ("ORPopUpTurret", Some(1200), Some(3000), Some(309)),
    ("ORRefinery", Some(1500), Some(3000), Some(720)),
    ("ORSaboteur", Some(150), Some(600), Some(260)),
    ("ORScout", Some(30), Some(200), Some(65)),
    ("ORSmelter", Some(1500), Some(3000), None),
    ("ORSmWindtrap", Some(225), Some(1500), Some(240)),
    ("ORStarport", Some(1500), Some(2500), Some(720)),
    ("ORWall", Some(20), Some(1000), Some(60)),
    ("SurfaceWorm", None, Some(5000), None),
    ("TLContaminator", Some(300), Some(1000), Some(432)),
    ("TLFleshVat", Some(1000), Some(4000), Some(864)),
    ("TLLeech", Some(800), Some(1000), Some(589)),
    ("WormRider", Some(150), Some(10000), None),
];

/// The rules' `TechLevel` and `UpgradeTechLevel` of every kind of ours that gives one, by the
/// name of its section, read as `FIGURES` are; the construction yards' and refinery docks'
/// for their upgrades.
#[rustfmt::skip]
const TECH_LEVELS: [(&str, u32, Option<u32>); 104] = [
    ("ATADP", 6, None),
    ("ATADVCarryall", 6, None),
    ("ATAPC", 4, None),
    ("ATBarracks", 1, Some(3)),
    ("ATConYard", 0, Some(4)),
    ("ATEngineer", 3, None),
    ("ATFactory", 2, Some(4)),
    ("ATHanger", 5, Some(5)),
    ("ATHelipad", 5, None),
    ("ATInfantry", 1, None),
    ("ATKindjal", 4, None),
    ("ATMinotaurus", 5, None),
    ("ATMongoose", 3, None),
    ("ATOrni", 5, None),
    ("ATOutpost", 1, None),
    ("ATPalace", 8, None),
    ("ATPillBox", 2, None),
    ("ATRefinery", 1, None),
    ("ATRefineryDock", 3, Some(3)),
    ("ATRepairUnit", 5, None),
    ("ATRocketTurret", 4, None),
    ("ATScout", 1, None),
    ("ATSmWindtrap", 1, None),
    ("ATSniper", 2, None),
    ("ATSonicTank", 7, None),
    ("ATStarport", 7, None),
    ("ATTrike", 2, None),
    ("ATWall", 1, None),
    ("Carryall", 5, None),
    ("FRADVFremen", 5, None),
    ("FRCamp", 3, Some(5)),
    ("FRFremen", 3, None),
    ("GUMaker", 4, None),
    ("GUNIABTank", 5, None),
    ("GUPalace", 4, Some(5)),
    ("HKADP", 6, None),
    ("HKADVCarryall", 6, None),
    ("HKAssault", 3, None),
    ("HKBarracks", 1, Some(3)),
    ("HKBuzzsaw", 2, None),
    ("HKConYard", 0, Some(4)),
    ("HKDevastator", 7, None),
    ("HKEngineer", 3, None),
    ("HKFactory", 2, Some(4)),
    ("HKFlame", 4, None),
    ("HKFlameTurret", 2, None),
    ("HKFlamer", 4, None),
    ("HKGeneral", 1, None),
    ("HKGunTurret", 4, None),
    ("HKGunship", 5, None),
    ("HKHanger", 5, Some(5)),
    ("HKHelipad", 5, None),
    ("HKInkVine", 5, None),
    ("HKLightInf", 1, None),
    ("HKMissile", 5, None),
    ("HKOutpost", 1, None),
    ("HKPalace", 8, None),
    ("HKRefinery", 1, None),
    ("HKRefineryDock", 3, Some(3)),
    ("HKScout", 1, None),
    ("HKSmWindtrap", 1, None),
    ("HKStarport", 7, None),
    ("HKTrooper", 2, None),
    ("HKWall", 1, None),
    ("Harvester", 2, None),
    ("IMADVSardaukar", 5, None),
    ("IMBarracks", 3, Some(5)),
    ("IMSardaukar", 3, None),
    ("INFemaleCiv", 1, None),
    ("INMaleCiv", 1, None),
    ("IXInfiltrator", 4, None),
    ("IXProjector", 5, None),
    ("IXResCentre", 4, Some(5)),
    ("MCV", 2, None),
    ("ORAATrooper", 2, None),
    ("ORADP", 6, None),
    ("ORADVCarryall", 6, None),
    ("ORAPC", 4, None),
    ("ORBarracks", 1, Some(3)),
    ("ORChemical", 1, None),
    ("ORConYard", 0, Some(4)),
    ("ORDeviator", 7, None),
    ("ORDustScout", 2, None),
    ("OREITS", 5, None),
    ("OREngineer", 3, None),
    ("ORFactory", 2, Some(4)),
    ("ORGasTurret", 2, None),
    ("ORHanger", 5, Some(5)),
    ("ORKobra", 5, None),
    ("ORLaserTank", 3, None),
    ("ORMortar", 4, None),
    ("OROutpost", 1, None),
    ("ORPalace", 8, None),
    ("ORPopUpTurret", 4, None),
    ("ORRefinery", 1, None),
    ("ORRefineryDock", 3, Some(3)),
    ("ORSaboteur", 5, None),
    ("ORScout", 1, None),
    ("ORSmWindtrap", 1, None),
    ("ORStarport", 7, None),
    ("ORWall", 1, None),
    ("TLContaminator", 3, None),
    ("TLFleshVat", 4, Some(5)),
    ("TLLeech", 5, None),
];

/// A section's `TechLevel` and `UpgradeTechLevel` in `TECH_LEVELS`, by its own name or, for
/// what every house shares, its name without a house's letters.
fn tech_levels(section: &str) -> Option<(u32, Option<u32>)> {
    let named = |name: &str| {
        TECH_LEVELS
            .iter()
            .find(|(of, ..)| of.eq_ignore_ascii_case(name))
            .map(|&(_, tech, upgrade)| (tech, upgrade))
    };
    named(section).or_else(|| named(section.get(2..)?))
}

/// The rules' `Debris` of every kind of ours that has one, by the rules' name for it.
const DEBRIS: [(&str, Debris); 184] = [
    ("AKINDrKynes", Debris::Small),
    ("AKINNoddingDonkey", Debris::Small),
    ("AKINhungfigure", Debris::Small),
    ("AKINhungfigure2", Debris::Small),
    ("AKINhungfigure3", Debris::Small),
    ("AKINhungfigure4", Debris::Small),
    ("ATADP", Debris::Large),
    ("ATADVCarryall", Debris::Large),
    ("ATAPC", Debris::Medium),
    ("ATBarracks", Debris::Medium),
    ("ATConYard", Debris::Large),
    ("ATFactory", Debris::Large),
    ("ATFactoryFrigate", Debris::Large),
    ("ATHanger", Debris::Medium),
    ("ATHelipad", Debris::Medium),
    ("ATINBrancastle", Debris::Small),
    ("ATINHouse2", Debris::Small),
    ("ATINHouse3", Debris::Small),
    ("ATINHouse4", Debris::Small),
    ("ATINStPauls", Debris::Small),
    ("ATINSultan", Debris::Small),
    ("ATMinotaurus", Debris::Large),
    ("ATOrni", Debris::Medium),
    ("ATOutpost", Debris::Medium),
    ("ATPalace", Debris::Medium),
    ("ATPillBox", Debris::Small),
    ("ATLaWindtrap", Debris::Medium),
    ("ATRefinery", Debris::Large),
    ("ATSmelter", Debris::Small),
    ("ATRepairUnit", Debris::Medium),
    ("ATRocketTurret", Debris::Small),
    ("ATSmWindtrap", Debris::Small),
    ("ATStarport", Debris::Large),
    ("ATTrike", Debris::Small),
    ("BirdBuilding", Debris::Small),
    ("CNINATTree", Debris::Small),
    ("CNINATTree2", Debris::Small),
    ("CNINATTree3", Debris::Small),
    ("CNINATTree4", Debris::Small),
    ("Carryall", Debris::Medium),
    ("FRCamp", Debris::Small),
    ("FakeHarvester", Debris::Large),
    ("GPINSpotlight", Debris::Small),
    ("GPSFXGreensmoke", Debris::Small),
    ("GPSFXGreensmokeNL", Debris::Small),
    ("GPSFXLavasmoke", Debris::Small),
    ("GPSFXLavasmokeNL", Debris::Small),
    ("GUMaker", Debris::Medium),
    ("GUMegaCannon", Debris::Small),
    ("GUNIABTank", Debris::Medium),
    ("GUNIAP", Debris::Medium),
    ("GUPalace", Debris::Large),
    ("GURefinery", Debris::Large),
    ("GUScavenger", Debris::Large),
    ("IMTank", Debris::Large),
    ("IMAPC", Debris::Medium),
    ("IMDropShip", Debris::Medium),
    ("TLINFlyer", Debris::Large),
    ("StuntFrigate", Debris::Large),
    ("Frigate", Debris::Large),
    ("HKINStepHouse", Debris::Small),
    ("HKINRockHouse", Debris::Small),
    ("HKINPyramid", Debris::Small),
    ("HKINHexhouse", Debris::Small),
    ("HKINHammock", Debris::Small),
    ("ORINOuthouse", Debris::Small),
    ("ORINSnakehouse", Debris::Small),
    ("ATINEagleHouse", Debris::Small),
    ("Ship", Debris::Small),
    ("AKINSilo", Debris::Small),
    ("GUWormhead", Debris::Small),
    ("GUbubble", Debris::Small),
    ("GUpyramid", Debris::Small),
    ("HKADP", Debris::Medium),
    ("HKADVCarryall", Debris::Large),
    ("HKAssault", Debris::Large),
    ("HKBuzzsaw", Debris::Medium),
    ("HKConYard", Debris::Large),
    ("HKDevastator", Debris::Medium),
    ("HKFactory", Debris::Medium),
    ("HKFactoryFrigate", Debris::Large),
    ("HKFlameTurret", Debris::Small),
    ("HKGunTurret", Debris::Small),
    ("HKGunship", Debris::Medium),
    ("HKHelipad", Debris::Small),
    ("HKINApartments", Debris::Small),
    ("HKINGiediRef", Debris::Small),
    ("HKINHouse", Debris::Small),
    ("HKINHouse2", Debris::Small),
    ("HKINHouse3", Debris::Small),
    ("HKINHouse5", Debris::Small),
    ("HKINHut", Debris::Small),
    ("HKINMossPalace", Debris::Small),
    ("HKINSultan", Debris::Small),
    ("HKINTYower", Debris::Small),
    ("HKINTennament", Debris::Small),
    ("HKINTennament2", Debris::Small),
    ("HKINTownhall", Debris::Small),
    ("HKINTrafford", Debris::Small),
    ("HKINTwafford", Debris::Small),
    ("HKMissile", Debris::Medium),
    ("HKOutpost", Debris::Medium),
    ("HKPalace", Debris::Large),
    ("HKLaWindtrap", Debris::Medium),
    ("HKRefinery", Debris::Large),
    ("HKSmelter", Debris::Medium),
    ("HKSmWindtrap", Debris::Medium),
    ("HKStarport", Debris::Large),
    ("HLINElectricVent", Debris::Small),
    ("HLINLighGate", Debris::Small),
    ("HLINMHut2", Debris::Small),
    ("HLINOxygen", Debris::Small),
    ("Harvester", Debris::Large),
    ("IMBarracks", Debris::Small),
    ("IMMonument", Debris::Small),
    ("INBarrel1", Debris::Small),
    ("INBarrel2", Debris::Small),
    ("INBuggy", Debris::Medium),
    ("INBuggyWreck", Debris::Small),
    ("INCrash", Debris::Small),
    ("INFRBiker", Debris::Medium),
    ("INFRTent", Debris::Small),
    ("INFRTent2", Debris::Small),
    ("INGUJackelHouse", Debris::Small),
    ("INHarvesterWreck", Debris::Small),
    ("INHouse", Debris::Small),
    ("INIMShed", Debris::Small),
    ("INIMShed2", Debris::Small),
    ("INIXDome", Debris::Small),
    ("INIXTower", Debris::Small),
    ("INIXTower2", Debris::Small),
    ("INIXTransport", Debris::Medium),
    ("INMartHouse", Debris::Small),
    ("INMartHouse2", Debris::Small),
    ("INMedicalVehicle", Debris::Medium),
    ("INMedicalWreck", Debris::Small),
    ("INPalace", Debris::Small),
    ("INSandCrawler", Debris::Medium),
    ("INSandCrawlerWreck", Debris::Small),
    ("INStore", Debris::Small),
    ("INStore2", Debris::Small),
    ("INTLTransport", Debris::Medium),
    ("INTLWalker", Debris::Medium),
    ("INTLWindtrap", Debris::Small),
    ("INWorkshop", Debris::Small),
    ("IXInfiltrator", Debris::Small),
    ("IXMegaCannon", Debris::Small),
    ("IXProjector", Debris::Small),
    ("IXRefinery", Debris::Large),
    ("IXResCentre", Debris::Small),
    ("IXTransport", Debris::Small),
    ("IXWindtrap", Debris::Small),
    ("MCV", Debris::Large),
    ("ORADP", Debris::Medium),
    ("ORADVCarryall", Debris::Large),
    ("ORAPC", Debris::Medium),
    ("ORConYard", Debris::Large),
    ("ORDustScout", Debris::Small),
    ("ORFactory", Debris::Large),
    ("ORFactoryFrigate", Debris::Large),
    ("ORGasTurret", Debris::Small),
    ("ORHanger", Debris::Medium),
    ("ORINBubbleHouse", Debris::Small),
    ("ORINIndi", Debris::Small),
    ("ORINTower", Debris::Small),
    ("ORINTower2", Debris::Small),
    ("ORLaserTank", Debris::Medium),
    ("OROutpost", Debris::Medium),
    ("ORPalace", Debris::Medium),
    ("ORPopUpTurret", Debris::Small),
    ("ORLaWindtrap", Debris::Medium),
    ("ORRefinery", Debris::Large),
    ("ORSmelter", Debris::Medium),
    ("ORSmWindtrap", Debris::Medium),
    ("ORStarport", Debris::Large),
    ("SMQuad", Debris::Medium),
    ("SMStarport", Debris::Small),
    ("Seaguls", Debris::Small),
    ("StuntATADVCarryall", Debris::Large),
    ("TLFleshVat", Debris::Small),
    ("TLINGreenhouse", Debris::Small),
    ("TLTransport", Debris::Small),
    ("TLTurret", Debris::Small),
    ("Whale", Debris::Small),
];

/// How a unit was last hurt, which is how a soldier dies if that kills it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wound {
    #[default]
    Shot,
    BlownUp,
    Burnt,
    Gassed,
    RunOver,
    /// Swallowed by a worm, gone whole.
    Eaten,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit {
    pub role: Role,
    /// Its score: what killing enemies earned it, which decides its level of veterancy.
    pub experience: u32,
    /// Whether Kindjal infantry has dug in with its cannon, unable to move.
    pub deployed: bool,
    /// Stays the same for life, so that a missile can keep chasing the same unit.
    pub id: u32,
    pub health: f32,
    pub weapon: WeaponKind,
    /// Seconds until it can fire again.
    pub cooldown: f32,
    /// Seconds until a Devastator's rocket launcher, its second weapon, can fire again.
    pub rocket_reload: f32,
    /// Seconds since a building last let out something it made, its door opening for it, or
    /// since a palace last fired its superweapon.
    pub let_out: f32,
    /// Seconds until a palace's superweapon is ready: infinite for anything else, and for a
    /// palace with none to fire.
    pub charge_left: f32,
    /// Height above the ground: 0 for all but aircraft.
    pub altitude: f32,
    pub x: f32,
    /// Height of the ground it stands on.
    pub y: f32,
    pub z: f32,
    /// 0 is the player; opponents count up from 1.
    pub owner: usize,
    pub color: TeamColor,
    /// The great house that built it, which decides what a building of it can make and how a
    /// house's own machines look.
    pub house: Faction,
    pub selected: bool,
    pub kind: UnitKind,
    /// Facing, in radians: 0 points east and a quarter turn points south.
    pub heading: f32,
    /// Where its owner last sent it (x, z). This is never forgotten: being pushed aside
    /// only delays the unit, which then walks back.
    pub destination: (f32, f32),
    /// What its owner told it to go after. It keeps at this until a target unit dies or
    /// a new order replaces it.
    pub target: Option<Target>,
    /// A heavy unit squashes enemy infantry it drives over. Every vehicle is heavy for now.
    pub heavy: bool,
    pub alive: bool,
    /// Which of a tower's two tubes fires next.
    pub second_tube: bool,
    /// How far a rocket turret's tubes, or a Minotaurus's cannons, are raised, in radians:
    /// below level if negative.
    pub tube_pitch: f32,
    /// What a building is making and the seconds left: one thing at a time.
    pub making: Option<(Role, f32)>,
    /// What it makes after that, in order, with the empty places at the end.
    queue: [Option<Role>; QUEUE_ROOM],
    /// Where a building that makes units sends them, if the player has said.
    pub gathering: Option<(f32, f32)>,
    /// How many shots of its salvo have gone: they stay gone until it has reloaded.
    pub salvo_fired: usize,
    /// How far back each of a Heavy Strider's cannons has recoiled, from 1 when it fires to 0.
    pub recoil: [f32; 4],
    /// How far it has walked, which is what moves a strider's legs.
    pub stride: f32,
    /// How far it leans into a turn along its length, in radians: positive to its right.
    pub bank: f32,
    /// How a machine on the ground lies along the slope under it, in radians: its nose up, and
    /// its right side down.
    pub lean: [f32; 2],
    /// How it was last hurt.
    pub wound: Wound,
    /// Whether what sits on the ground has an enemy near enough to go up and fire on.
    alerted: bool,
    /// Whether a carryall holds a vehicle.
    pub carrying: bool,
    /// Whether a carryall is to put down what it holds when it gets where it is going.
    unloading: bool,
    blocked_for: f32,
    /// Its nearest approach to the destination since it set off.
    best_remaining: f32,
    /// Where it heads for first, to get around what lies between it and its destination.
    way: Option<Way>,
    /// How many of the rockets it carries are gone.
    pub rockets_fired: u8,
    /// The landing pad it is going to or sitting on.
    pad: Option<Pad>,
    /// Seconds an invisible unit stays seen after it last fired.
    pub revealed: f32,
    /// What last hurt it, until the battle has noted it for its script.
    pub attacked_by: Option<u32>,
    /// Seconds one that goes invisible only standing still stays seen after it last moved.
    seen_moving: f32,
    /// Seconds a harvester has been eating the spot it stands on.
    pub eating: f32,
    /// Whether it is a soldier standing on infantry rock, dug in there: harder to hurt, able
    /// to reach farther, and not to be run over.
    pub on_inf_rock: bool,
    /// For one the deviator's gas has turned: whose it was, in what color, and how many
    /// seconds more it fights for its new side.
    deviated: Option<(usize, TeamColor, f32)>,
    /// Seconds more it flees the battle, struck by the Atreides' hawk: nobody can tell it
    /// anything, and it makes for the nearest edge of the map to leave over it.
    pub fleeing: f32,
    /// Seconds more it turns on its own side, struck by the Ordos' lightning: nobody can tell
    /// it anything, and it goes after its side's units and buildings near it.
    pub berserk: f32,
    /// Whether a soldier is cheering his side's win.
    pub cheering: bool,
    /// How far a pop-up turret has come up: 0 sunk in the ground, 1 ready to fire. For a
    /// Kobra, how far its cannon is raised: 0 resting on its tracks, 1 high on its leg. For a
    /// refinery, how far the pad its last upgrade brought has slid out.
    pub popped: f32,
    /// How far a deployed Kobra has swung its raised cannon round from its nose, in radians.
    pub gun_turn: f32,
    /// For a square of wall, which of its sides another of its owner's walls joins it on:
    /// towards +x, +z, -x and -z.
    pub wall_joins: [bool; 4],
    /// How many times a building has been upgraded: for a refinery, how many pads it has
    /// beyond its first.
    pub upgrades: u8,
    /// The seconds left of the upgrade a building is having, if it is having one.
    pub upgrading: Option<f32>,
    /// Whether it is a turret standing idle because its owner is short of power.
    pub unpowered: bool,
    /// Whether a building is being repaired, paid for as it goes.
    pub repairing: bool,
    /// Where it stands guard, if it was put in guard mode: it goes after enemies that come
    /// near there, and comes back.
    pub guard: Option<(f32, f32)>,
    /// Seconds left until a building just placed is finished, and works.
    pub constructing: f32,
    /// Which way a building looks.
    pub facing: Facing,
    /// How far along an MCV is with deploying.
    pub deployment: Deployment,
    /// Where a yard sent somewhere goes once it has folded up into an MCV.
    pub packing_for: Option<(f32, f32)>,
    /// How far a NIAB tank is with going through its portal.
    pub teleport: Teleport,
    /// How its shield is, for the kinds with one.
    pub shield: Shield,
    /// For a projector's replica, all that makes it one.
    pub replica: Option<Replica>,
    /// For a deployed projector, the unit it was sent at, by id, to project a replica of.
    pub projecting: Option<u32>,
    /// The leech feeding on it, if one is.
    pub leech: Option<Leech>,
    /// How far a Fedaykin is with calling a worm and riding it.
    pub worm_ride: WormRide,
    /// Seconds since a worm coming up from below caught it: it stands still where it is,
    /// sinking, until the worm swallows it.
    pub caught: Option<f32>,
    /// Whether what lands has had something to go after since it was last sent anywhere: once
    /// that is over, it goes home instead of sitting down where it is.
    on_mission: bool,
    /// How far along a pad is with loading its next rocket, in seconds.
    reloading: f32,
    /// The carryall that has hold of it, if one has: an enemy's stealing it, or for a
    /// harvester one of its own side's carrying it.
    pub theft: Option<Theft>,
    /// Whether it is the primary of its owner's buildings of its kind and house: the one that
    /// makes what they make. Where none is, the first of them put down is.
    pub primary: bool,
    /// How it is getting on with going somewhere.
    stall: Stall,
    /// The most it goes at while marching with others, at the pace of the slowest of them.
    pace: Option<f32>,
    /// How much substance a harvester has on board.
    pub load: f32,
    /// What a harvester is doing by itself.
    pub harvest: Harvest,
    /// Where on the sand a harvester harvests, and goes back to from the refinery.
    field: (f32, f32),
    /// What a carryall is doing with a harvester, if anything.
    pub lift: Option<Lift>,
    /// Who an APC has on board, out of sight until they get out.
    pub passengers: [Option<Passenger>; APC_ROOM],
    /// The APC a soldier is on its way to get into.
    boarding: Option<u32>,
}

/// A soldier on board an APC: all of them that is kept until they get out again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passenger {
    pub role: Role,
    pub id: u32,
    health: f32,
    experience: u32,
    house: Faction,
}

impl Passenger {
    #[cfg(test)]
    pub fn for_test(role: Role) -> Self {
        Passenger {
            role,
            id: u32::MAX,
            health: role.max_health(Faction::Atreides),
            experience: 0,
            house: Faction::Atreides,
        }
    }
}

/// What a carryall is getting on with by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lift {
    /// On its way to pick up this harvester, which waits once it is near, to put it down there.
    Fetch { harvester: u32, to: (f32, f32) },
    /// Holding a harvester, on its way to put it down. Then it flies off the map if it only
    /// came to bring it, and otherwise circles there.
    Deliver { then_leaves: bool },
    /// Flying off the map, to be gone once it is past the edge.
    Leave,
}

/// A house's refinery's pad, before the refinery is turned the way it faces: its middle and
/// the way out along it, each as (across, ahead).
pub fn refinery_pad(house: Faction, pad: usize) -> ((f32, f32), (f32, f32)) {
    let pads = REFINERY_PADS
        .iter()
        .find(|&&(of, _)| of == house)
        .unwrap_or(&REFINERY_PADS[0])
        .1;
    (pads[pad], REFINERY_PAD_TURNS[pad].sin_cos())
}

/// What a harvester is getting on with by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Harvest {
    /// Left where it was sent: it starts harvesting once it stands there on the sand.
    #[default]
    Idle,
    /// On its way to the sand.
    Seeking,
    /// Roaming over the sand, scooping up substance as it drives.
    Collecting,
    /// Looking for a free pad of one of its owner's refineries to empty its load at, and
    /// waiting by one while they are all taken.
    Returning,
    /// On its way to the place in front of a refinery's pad.
    ToPad(Dock),
    /// Coming round there, to face away from the refinery.
    Turning(Dock),
    /// Backing onto the pad.
    Backing(Dock),
    /// On the pad, emptying its load into the refinery.
    Dumping(Dock),
}

impl Harvest {
    /// The refinery's pad it is going to or using.
    pub fn dock(self) -> Option<Dock> {
        match self {
            Harvest::ToPad(dock)
            | Harvest::Turning(dock)
            | Harvest::Backing(dock)
            | Harvest::Dumping(dock) => Some(dock),
            Harvest::Idle | Harvest::Seeking | Harvest::Collecting | Harvest::Returning => None,
        }
    }

    /// Whether it is at the pad, out of everyone's way and moving only by itself.
    fn is_docked(self) -> bool {
        matches!(
            self,
            Harvest::Turning(_) | Harvest::Backing(_) | Harvest::Dumping(_)
        )
    }
}

/// One of the three pads of a refinery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dock {
    pub refinery: u32,
    pub pad: usize,
}

impl Unit {
    /// Whether it still has somewhere to go, or can never stop anyway.
    pub fn is_moving(&self) -> bool {
        self.alive && self.is_under_way()
    }

    /// Whether it was on its way somewhere, alive or just shot down.
    pub fn is_under_way(&self) -> bool {
        self.remaining() > ARRIVED || self.circles()
    }

    /// Whether it keeps flying round where it was sent: an air drone always, and a carryall
    /// while it has no harvester to see to.
    fn circles(&self) -> bool {
        self.role.never_stops() || (self.role == Role::Carryall && self.lift.is_none())
    }

    /// How many of this role it is making or has waiting.
    pub fn orders_for(&self, role: Role) -> usize {
        let making = self.making.iter().filter(|(making, _)| *making == role);
        let waiting = self.queue.iter().flatten().filter(|&&waits| waits == role);
        making.count() + waiting.count()
    }

    /// Moves on to the next unit waiting, if there is one.
    fn start_next(&mut self) {
        self.making = self.queue[0].map(|role| (role, role.build_seconds(self.house)));
        self.queue.rotate_left(1);
        self.queue[QUEUE_ROOM - 1] = None;
    }

    /// Whether it has a fight to be up in the air for: an order, or an enemy nearby.
    fn has_a_fight(&self) -> bool {
        self.target.is_some() || self.alerted
    }

    /// Which way a machine is turning on the spot before it sets off, the shortest turn to the
    /// way it is going, if it is: it drives only once it faces near enough that way.
    pub fn turning_on_the_spot(&self) -> Option<f32> {
        if self.kind != UnitKind::Vehicle || self.role.glides() || !self.is_moving() {
            return None;
        }
        let (x, z) = self.way.map_or(self.destination, |way| way.through);
        let turn = turn_between(self.heading, (z - self.z).atan2(x - self.x));
        (turn.abs() > DRIVE_ALIGNMENT).then_some(turn)
    }

    /// For what lands, whether it is coming down rather than going up, and how far up it is
    /// as a share of its cruising height, while it is between the ground and that height.
    pub fn landing(&self) -> Option<(bool, f32)> {
        let between = self.role.lands() && self.altitude > 0.0 && self.altitude < CRUISE_ALTITUDE;
        between.then(|| (self.is_settling(), self.altitude / CRUISE_ALTITUDE))
    }

    /// Whether it is up in the air but would rather sit, having nothing to go after.
    fn is_settling(&self) -> bool {
        self.alive
            && self.role.lands()
            && self.altitude > 0.0
            && !self.is_on_pad()
            && !self.has_a_fight()
            && !self.is_moving()
    }

    /// Whether it is low down with a fight within reach, and must go up to fire.
    fn is_rising_to_fight(&self) -> bool {
        self.alive
            && self.role.lands()
            && self.altitude < CRUISE_ALTITUDE
            && self.has_a_fight()
            && !self.is_moving()
    }

    /// Whether it is high enough to fire. What lands cannot launch anything until it is up.
    pub fn can_launch(&self) -> bool {
        (!self.role.lands() || self.altitude >= CRUISE_ALTITUDE)
            && !self.is_setting_up_or_packing()
            && !self.is_half_there()
    }

    /// How far set up what it deploys should be, as it is deployed or not: a Kobra's cannon
    /// raised, a Kindjal's gun on its tripod.
    fn set_up_wanted(&self) -> f32 {
        if self.deployed { 1.0 } else { 0.0 }
    }

    /// Whether it is still setting up what it deploys, or packing it up, which it can neither
    /// fire nor move with meanwhile.
    pub fn is_setting_up_or_packing(&self) -> bool {
        self.role.sets_up().is_some() && self.popped != self.set_up_wanted()
    }

    /// Whether it has no need of a spot on the ground: what lands needs one, and so does
    /// whatever has a vehicle to put down.
    fn keeps_to_the_air(&self) -> bool {
        self.kind.flies() && !self.role.lands() && !self.carrying
    }

    /// How it gets to a spot of its own: in the air unless it needs one on the ground.
    fn going_to_a_spot(&self) -> Going {
        if self.keeps_to_the_air() {
            Going::Flying
        } else if self.role == Role::WormRider {
            Going::Burrowing
        } else {
            self.kind.going_on_the_ground()
        }
    }

    /// How it gets about: a worm rider only through the sand.
    pub fn going(&self) -> Going {
        if self.role == Role::WormRider {
            Going::Burrowing
        } else {
            self.kind.going()
        }
    }

    fn remaining(&self) -> f32 {
        (self.destination.0 - self.x).hypot(self.destination.1 - self.z)
    }

    pub fn name(&self) -> &'static str {
        match (self.role, self.weapon) {
            (Role::AtInfantry, WeaponKind::Missile) => "Missile Infantry",
            (Role::AtInfantry, WeaponKind::Laser) => "Laser Infantry",
            (role, _) => role.name(),
        }
    }

    /// How far it sees along the ground: its rules' `ViewRange`, and always as far as it can hit.
    pub fn sight(&self) -> f32 {
        // Dug in, an MCV is a construction yard, which sees as far as the other buildings.
        let tiles = if self.role == Role::Mcv && self.deployed {
            BUILDING_VIEW
        } else {
            self.role.view_range()
        };
        ((tiles + self.height_bonus()) * CELL_SIDE).max(self.range() + 45.25)
    }

    /// The way a landing pad's deck lies lengthwise, from its front to its back, as a heading.
    fn deck_heading(&self) -> f32 {
        self.facing.turn() + FRAC_PI_2
    }

    /// Where on this landing pad what lands on it comes down.
    #[cfg(test)]
    pub fn landing_spot(&self) -> (f32, f32) {
        let pad = self.as_pad();
        (pad.x, pad.z)
    }

    /// This landing pad as what lands on it is sent to: where on its deck it comes down, as
    /// its model has it turned the way the pad faces, and the way the deck lies.
    fn as_pad(&self) -> Pad {
        let (x, z) = PAD_LANDING
            .iter()
            .find(|&&(house, _)| house == self.house)
            .map_or(PAD_LANDING[0].1, |&(_, at)| at);
        // The model's -z is along the deck, its x across it.
        let (sin, cos) = self.deck_heading().sin_cos();
        let (along, across) = (-z, x);
        Pad {
            id: self.id,
            x: self.x + cos * along - sin * across,
            z: self.z + sin * along + cos * across,
            deck: self.deck_heading(),
        }
    }

    /// How far from where it was sent it circles, if it never stops: as tight as it can turn.
    fn circle_radius(&self) -> f32 {
        self.speed() / self.role.turn_rate()
    }

    /// How far it fires: as far as its weapon does, or as far as the original lets this kind
    /// of unit fire it, and farther with its levels' extra range and from high ground.
    pub fn range(&self) -> f32 {
        let tiles = match (self.role, self.weapon) {
            (Role::AtTrike | Role::OrDustScout, WeaponKind::Bullet) => Some(7.0),
            (Role::HkTrooper | Role::OrAaTrooper, WeaponKind::Missile) => Some(8.0),
            (Role::OrApc, WeaponKind::TowerRockets) => Some(10.0),
            (Role::AtOrni, WeaponKind::Rockets) => Some(12.0),
            (Role::OrKobra, WeaponKind::Cannon) => Some(8.0),
            (Role::AtKindjal, WeaponKind::Cannon) => Some(12.0),
            (Role::HkFlameTurret, WeaponKind::Flame) => Some(8.0),
            (Role::OrMortar, WeaponKind::Mortar) => Some(15.0),
            (Role::HkBuzzsaw, WeaponKind::Bullet) => Some(7.0),
            (Role::ImSardaukar, WeaponKind::Bullet) => Some(9.0),
            (Role::ImAdvSardaukar, WeaponKind::Laser) => Some(10.0),
            // Its knife, `Stab_B`.
            (Role::ImAdvSardaukar, WeaponKind::Pistol) => Some(1.0),
            (Role::TlContaminator, WeaponKind::Pistol) => Some(1.0),
            (Role::FrAdvFremen, WeaponKind::Sonic) => Some(5.0),
            (Role::GuMaker, WeaponKind::Mortar) => Some(9.0),
            (Role::GuNiabTank, WeaponKind::Bullet) => Some(9.0),
            (Role::IxProjector, WeaponKind::Bullet) => Some(5.0),
            // `Worm_b`'s `MaxRange` of 1 past its own half, three tiles across.
            (Role::WormRider, WeaponKind::Bullet) => Some(2.5),
            (Role::Extra(extra), WeaponKind::Missile) if extra.rules_name() == "GUNIAP" => {
                Some(7.0)
            }
            (Role::Extra(extra), _) => match extra.rules_name() {
                "ATGeneral" | "DukeAchillus" => Some(9.0),
                "SMQuad" => Some(10.0),
                _ => None,
            },
            _ => None,
        };
        let range = tiles.map_or(self.weapon.range(), |tiles| tiles * CELL_SIDE);
        // What it lobs reaches only as far as its bullet's `MaxRange`, as GAME.EXE has it.
        if crate::weapons::lob_of(self).is_some() {
            return range;
        }
        let extra = self.highest_level_set(|level| level.range).unwrap_or(0.0);
        // Dug in on infantry rock, a soldier reaches the rules' `InfRockRangeBonus` farther;
        // the contaminator, which only touches, not (`GetsInfRockRangeBonus`).
        let rock =
            if self.on_inf_rock && self.weapon.is_armed() && self.role != Role::TlContaminator {
                INF_ROCK_RANGE_BONUS * CELL_SIDE
            } else {
                0.0
            };
        range * (1.0 + extra / 100.0) + rock + self.height_bonus() * CELL_SIDE
    }

    /// Whether the deviator's gas can turn it, as the rules' `CanBeDeviated`: a machine, but
    /// not the Tleilaxu leech nor the Guild maker, nor a replica. They give
    /// `CanBeDeviated = FALSE` to every soldier, and the gas only hurts buildings.
    pub fn can_be_deviated(&self) -> bool {
        self.kind == UnitKind::Vehicle
            && !self.is_replica()
            && self.role != Role::GuMaker
            && !matches!(
                self.role,
                Role::TlLeech | Role::WormRider | Role::SurfaceWorm
            )
    }

    /// Turns it to fight for another side for the rules' `DeviateDuration`, as the deviator's
    /// gas does; hit again meanwhile, the time starts over, and it still goes back to whose it
    /// was at first. Turned by its own side's gas, it is home for good. It drops what it was
    /// doing.
    pub fn deviate(&mut self, (owner, color): (usize, TeamColor)) {
        let first = self
            .deviated
            .map_or((self.owner, self.color), |(o, c, _)| (o, c));
        self.deviated = (owner != first.0).then_some((first.0, first.1, DEVIATE_SECONDS));
        (self.owner, self.color) = (owner, color);
        self.stand_down();
        self.selected = false;
    }

    /// Takes harm on its shield, if its kind has one and it is up: all of it, as GAME.EXE's
    /// shield takes even the hit that breaks it. What is out to destroy it whatever it is goes
    /// through. Returns whether the shield took it.
    pub fn shield_takes(&mut self, harm: f32) -> bool {
        let Some(whole) = self.role.shield_health() else {
            return false;
        };
        if self.shield.down || !harm.is_finite() {
            return false;
        }
        if whole - self.shield.spent > harm {
            self.shield.spent += harm;
        } else {
            self.shield = Shield {
                spent: whole,
                down: true,
                flipped: true,
            };
        }
        true
    }

    /// Whether it has a shield up: its kind has one, it has not been broken, and it is no
    /// replica.
    pub fn shield_is_up(&self) -> bool {
        self.role.shield_health().is_some() && !self.shield.down && !self.is_replica()
    }

    /// How much of its shield it has, as a share of a whole one, and whether that is up: none
    /// for a kind with no shield.
    pub fn shield_share(&self) -> Option<(f32, bool)> {
        let whole = self.role.shield_health()?;
        Some((1.0 - self.shield.spent / whole, !self.shield.down))
    }

    /// Wins back its shield bit by bit, `CanSelfRepairShield`, and puts it up once it is whole
    /// again.
    fn mend_shield(&mut self, dt: f32) {
        if self.role.shield_health().is_none() || self.is_replica() {
            return;
        }
        self.shield.spent = (self.shield.spent - SHIELD_REPAIR * dt).max(0.0);
        if self.shield.spent <= 0.0 && self.shield.down {
            self.shield.down = false;
            self.shield.flipped = true;
        }
    }

    /// Whether a leech could feed on it: a vehicle on the ground with none on it already, not
    /// one of the rules' `CantBeLeeched` (the leech itself and the Buzzsaw), nor a replica.
    pub fn can_be_leeched(&self) -> bool {
        self.alive
            && self.kind == UnitKind::Vehicle
            && self.altitude <= 0.0
            && self.leech.is_none()
            && !self.is_replica()
            && !matches!(
                self.role,
                Role::TlLeech | Role::HkBuzzsaw | Role::WormRider | Role::SurfaceWorm
            )
    }

    /// Whether it is a projector's replica of a unit.
    pub fn is_replica(&self) -> bool {
        self.replica.is_some()
    }

    /// Whether it is a replica still coming into sight or fading away, which neither goes
    /// anywhere nor fires meanwhile (0x570dc0).
    pub fn is_half_there(&self) -> bool {
        self.replica
            .is_some_and(|replica| replica.phase != Projection::Steady)
    }

    /// Whether another side's machine or soldier on the ground is within as many tiles of this
    /// as its rules' `Size`, which a replica does not outlast (0x55ee70).
    fn is_come_upon_by(&self, other: &Unit) -> bool {
        let nearest_tile = other.radius() - CELL_SIDE / 2.0;
        other.alive
            && other.owner != self.owner
            && matches!(other.kind, UnitKind::Vehicle | UnitKind::Infantry)
            && (other.x - self.x).hypot(other.z - self.z) - nearest_tile <= 2.0 * self.radius()
    }

    /// Has a replica fade away, as GAME.EXE's does once it is hit, struck by a superweapon,
    /// worn out, come upon by another side's unit, or left without its projector.
    pub fn fade(&mut self) {
        if let Some(replica) = &mut self.replica
            && !matches!(replica.phase, Projection::Fading(_))
        {
            replica.phase = Projection::Fading(0.0);
        }
    }

    /// The colours it is drawn in: its side's, or for a replica, those of what it copies.
    pub fn looks(&self) -> TeamColor {
        self.replica.map_or(self.color, |replica| replica.looks)
    }

    /// How big it is drawn, against its own size: a replica swells up past that as it comes,
    /// then settles to it, and shrinks away as it fades, as GAME.EXE scales it, by the sine of
    /// half again the way through, a quarter turn at its end.
    pub fn projection_scale(&self) -> f32 {
        let through = match self.replica.map(|replica| replica.phase) {
            Some(Projection::Appearing(since)) => since / REPLICA_APPEARS_SECONDS,
            Some(Projection::Fading(since)) => 1.0 - since / REPLICA_FADES_SECONDS,
            _ => return 1.0,
        };
        let swell = |through: f32| (1.5 * through.clamp(0.0, 1.0) * FRAC_PI_2).sin();
        swell(through) / swell(1.0) + 0.01
    }

    /// The share of its health it has left, as its health bar shows it to this side: for a
    /// replica, the share of its life, as GAME.EXE gives it its `Lifespan` for health, but to
    /// any side but its own a whole unit's (0x4c72bc).
    pub fn health_share(&self, viewer: usize) -> f32 {
        match self.replica {
            Some(_) if self.owner != viewer => 1.0,
            Some(replica) => replica.left / REPLICA_LIFESPAN_SECONDS,
            None => self.health / self.max_health(),
        }
    }

    /// Whether it could project a replica of this, as GAME.EXE's projector checks: a deployed
    /// projector, of another unit that is a machine or a soldier, not flying, and not a
    /// replica. The rules' only units not `Projectable`, the carryall and the worms, fly or
    /// are no units of ours.
    pub fn can_project(&self, other: &Unit) -> bool {
        self.role == Role::IxProjector
            && self.alive
            && self.deployed
            && other.alive
            && other.id != self.id
            && matches!(other.kind, UnitKind::Vehicle | UnitKind::Infantry)
            && !other.is_replica()
            && other.role != Role::SurfaceWorm
    }

    /// Whether a palace's superweapon has it in its power: its owner cannot tell it anything.
    pub fn is_stricken(&self) -> bool {
        self.fleeing > 0.0 || self.berserk > 0.0
    }

    /// Has it flee the battle for the rules' `HawkStrikeDuration`, if the rules give its kind
    /// the hawk's mark (`HawkEffect`): what moves, and not a building or a tower. Struck again,
    /// the time starts over.
    pub fn strike_with_hawk(&mut self) {
        if self.is_replica() {
            self.fade();
        } else if self.mark().is_some() && !self.kind.is_building() {
            self.fleeing = HAWK_STRIKE_SECONDS;
            self.berserk = 0.0;
            self.stand_down();
            self.selected = false;
        }
    }

    /// Has it turn on its own side for the rules' `LightningDuration`, if the rules give its
    /// kind the lightning's mark (`ChaosEffect`): what moves, and towers.
    pub fn strike_with_chaos(&mut self) {
        if self.is_replica() {
            self.fade();
        } else if self.mark().is_some() {
            self.berserk = LIGHTNING_SECONDS;
            self.fleeing = 0.0;
            self.stand_down();
            self.selected = false;
        }
    }

    /// How big a mark a palace's superweapon puts on it, as the rules' `HawkEffect` and
    /// `ChaosEffect` give its kind: small for soldiers, large for towers and the biggest
    /// machines; none for buildings, which neither weapon marks.
    pub fn mark(&self) -> Option<Mark> {
        match self.kind {
            UnitKind::Building => None,
            UnitKind::Infantry => Some(Mark::Small),
            UnitKind::Tower => Some(Mark::Large),
            _ if matches!(
                self.role,
                Role::Harvester | Role::Mcv | Role::AdvCarryall | Role::Carryall | Role::OrKobra
            ) =>
            {
                Some(Mark::Large)
            }
            _ => Some(Mark::Medium),
        }
    }

    /// Counts down how long a palace's superweapon has it in its power, and lets it be once
    /// that is over, with nothing to do.
    fn wear_off(&mut self, dt: f32) {
        if !self.is_stricken() {
            return;
        }
        self.fleeing = (self.fleeing - dt).max(0.0);
        self.berserk = (self.berserk - dt).max(0.0);
        if !self.is_stricken() {
            self.stand_down();
        }
    }

    /// Counts down a deviated unit's time with its new side, and gives it back once it is up.
    fn come_back(&mut self, dt: f32) {
        let Some((owner, color, left)) = self.deviated else {
            return;
        };
        if left > dt {
            self.deviated = Some((owner, color, left - dt));
            return;
        }
        self.deviated = None;
        (self.owner, self.color) = (owner, color);
        self.stand_down();
        self.selected = false;
    }

    /// How far a machine sees onto infantry rock, if farther than it sees elsewhere: the second
    /// figure of its `ViewRange`, and farther from high ground.
    pub fn rock_sight(&self) -> Option<f32> {
        let tiles = self.role.rock_view_range().filter(|_| !self.deployed)?;
        let sight = (tiles + self.height_bonus()) * CELL_SIDE;
        (sight > self.sight()).then_some(sight)
    }

    /// How many tiles farther it fires and sees from where it stands: the rules'
    /// `HeightRangeBonus` for each of GAME.EXE's height levels it stands at or above, unless
    /// its rules say it `GetsHeightAdvantage = FALSE` or it flies.
    fn height_bonus(&self) -> f32 {
        if !self.role.gets_height_advantage(self.house) {
            return 0.0;
        }
        let levels = HEIGHT_BONUS_LEVELS.iter().filter(|&&h| self.y >= h).count();
        levels as f32 * HEIGHT_RANGE_BONUS
    }

    /// From 0, with no medal, up to 3: how many of its levels its score has reached.
    pub fn rank(&self) -> u32 {
        self.levels().len() as u32
    }

    /// The levels of veterancy it has reached.
    fn levels(&self) -> &'static [Level] {
        self.role.veterancy(self.house).map_or(&[], |levels| {
            let reached = levels
                .iter()
                .take_while(|level| self.experience >= level.score)
                .count();
            &levels[..reached]
        })
    }

    /// What the highest of its levels to set it sets.
    fn highest_level_set<T>(&self, set: impl Fn(&Level) -> Option<T>) -> Option<T> {
        self.levels().iter().rev().find_map(set)
    }

    pub fn max_health(&self) -> f32 {
        self.highest_level_set(|level| level.health)
            .unwrap_or(self.role.max_health(self.house))
    }

    /// Makes it one of this house's: whole as one of that house's is, if it was whole.
    pub fn join_house(&mut self, house: Faction) {
        let whole = self.health >= self.max_health();
        self.house = house;
        if whole {
            self.health = self.max_health();
        }
    }

    /// What harm done to it is multiplied by: less with its levels' extra armour.
    pub fn harm_taken(&self) -> f32 {
        let rock = if self.on_inf_rock { INF_ROCK_HARM } else { 1.0 };
        rock * (1.0 - self.highest_level_set(|level| level.armour).unwrap_or(0.0) / 100.0)
    }

    /// The health it wins back by itself each second: its rules' `CanSelfRepair`, or what its
    /// levels give it.
    pub fn self_repair(&self) -> f32 {
        let own = match self.role {
            Role::OrLaserTank
            | Role::OrDustScout
            | Role::OrApc
            | Role::OrKobra
            | Role::OrEits
            | Role::OrDeviator
            | Role::IxProjector
            | Role::IxInfiltrator
            | Role::TlLeech
            | Role::GuNiabTank => SELF_REPAIR,
            // Only `ORADVCarryall` of the houses' advanced carryalls.
            Role::AdvCarryall if self.house == Faction::Ordos => SELF_REPAIR,
            _ => 0.0,
        };
        let levels = self.highest_level_set(|level| level.repair).unwrap_or(0.0);
        own.max(levels) * UPDATES_PER_SECOND
    }

    /// What it is made of: a deployed MCV as the original's construction yard. It keeps the
    /// MCV's health, 4500 against the yard's 4000, so as not to change it on deploying.
    pub fn armour(&self) -> Armour {
        if self.role == Role::Mcv && self.deployed {
            Armour::Cy
        } else {
            self.role.armour()
        }
    }

    /// What its damage is multiplied by: more with its levels' extra damage.
    pub fn attack_power(&self) -> f32 {
        1.0 + self.highest_level_set(|level| level.damage).unwrap_or(0.0) / 100.0
    }

    pub fn speed(&self) -> f32 {
        let speed = self
            .highest_level_set(|level| level.speed)
            .map_or(self.role.speed(self.house), |per_update| {
                per_update * UPDATES_PER_SECOND
            });
        self.pace.map_or(speed, |pace| speed.min(pace))
    }

    /// Whether it is any use going after this one by itself: not if that one is faster, as it
    /// would only be chased round the map. What stays put can always be caught.
    pub fn can_catch(&self, other: &Unit) -> bool {
        other.speed() <= self.speed()
    }

    /// Adds to its score. Reaching a new level keeps the share of its health it had.
    pub fn gain_experience(&mut self, points: u32) {
        let share = self.health / self.max_health();
        self.experience += points;
        self.health = self.max_health() * share;
    }

    /// Raises it one level, its score made the one that reaches it, keeping the share of its
    /// health it had, as the original's script does; `false` if it has no level above.
    pub fn raise_rank(&mut self) -> bool {
        let next = self
            .role
            .veterancy(self.house)
            .and_then(|levels| levels.get(self.rank() as usize).map(Level::score));
        let Some(score) = next else {
            return false;
        };
        self.gain_experience(score.saturating_sub(self.experience));
        true
    }

    /// Puts it at this level, 0 for none, its score made the one that reaches it, keeping the
    /// share of its health it had; `false` if it has no such level.
    pub fn set_rank(&mut self, rank: u32) -> bool {
        let score = match rank.checked_sub(1) {
            None => 0,
            Some(at) => {
                let levels = self.role.veterancy(self.house);
                match levels.and_then(|levels| levels.get(at as usize)) {
                    Some(level) => level.score,
                    None => return false,
                }
            }
        };
        let share = self.health / self.max_health();
        self.experience = score;
        self.health = self.max_health() * share;
        true
    }

    /// Whether a repair vehicle can work on it: a vehicle, or an aircraft while it is grounded.
    pub fn can_be_repaired(&self) -> bool {
        self.kind == UnitKind::Vehicle || (self.kind.flies() && self.is_grounded())
    }

    /// Whether it is down: on the ground, or for what lands, sitting on the deck of a pad.
    /// Whether it is a soldier still coming down by parachute, unable to go anywhere yet.
    pub fn is_parachuting(&self) -> bool {
        self.kind == UnitKind::Infantry && self.altitude > 0.0
    }

    pub fn is_grounded(&self) -> bool {
        self.altitude <= 0.0 || (self.role.lands() && self.is_on_pad())
    }

    /// How high it counts as being for what can reach it: what is down is on the ground.
    pub fn height_as_target(&self) -> f32 {
        if self.is_grounded() {
            0.0
        } else {
            self.altitude
        }
    }

    /// Whether it stands idle on the ground, free to step out of the way of this side's.
    fn can_step_aside(&self, owner: usize) -> bool {
        self.alive
            && self.owner == owner
            && !self.kind.is_building()
            && self.altitude <= 0.0
            && !self.deployed
            && !self.is_moving()
            && self.target.is_none()
            && self.theft.is_none()
            && self.harvest.dock().is_none()
    }

    /// Forgets any target and stays where it is.
    fn stand_down(&mut self) {
        self.target = None;
        self.destination = (self.x, self.z);
        self.pace = None;
        self.boarding = None;
    }

    fn reset_progress(&mut self) {
        self.stall = Stall::NOT_STALLED;
        self.blocked_for = 0.0;
        self.best_remaining = f32::INFINITY;
    }

    /// The radius of the sphere it collides with: a deployed MCV's is a building's.
    pub fn radius(&self) -> f32 {
        if self.kind == self.role.kind() {
            self.role.radius()
        } else {
            self.kind.radius()
        }
    }

    /// Whether it can make this: a building makes the units made in it, and a deployed MCV
    /// makes buildings and towers.
    pub fn can_make(&self, role: Role) -> bool {
        self.alive
            && !self.is_under_construction()
            && role.made_by(self.house)
            && (self.upgrades > 0 || !role.needs_upgraded_maker())
            && match role.made_in() {
                Some(maker) => self.role == maker,
                None => self.role == Role::Mcv && self.deployed,
            }
    }

    /// Sits it on a landing pad right under it.
    #[cfg(test)]
    pub fn sit_on_pad(&mut self, id: u32) {
        self.pad = Some(Pad {
            id,
            x: self.x,
            z: self.z,
            deck: 0.0,
        });
        self.altitude = pad_top();
    }

    /// How much power it uses: a refinery its own and each further pad's 20.
    pub fn power_used(&self) -> i32 {
        let pads = if self.role == Role::Refinery {
            20 * i32::from(self.upgrades)
        } else {
            0
        };
        self.role.power_used() + pads
    }

    /// Which of a refinery's pads harvesters can use: its middle one, and one more for each
    /// time it was upgraded, in the order of the original's `DeployTile`. The sub-houses'
    /// refineries, never upgraded, have their middle one only.
    pub fn working_pads(&self) -> impl Iterator<Item = usize> + use<> {
        REFINERY_PAD_ORDER
            .into_iter()
            .take(1 + usize::from(self.upgrades))
    }

    /// Whether it is a standing building that can be upgraded now: one with an upgrade left
    /// that is not having one, and for an MCV, deployed.
    pub fn can_be_upgraded(&self) -> bool {
        self.alive
            && !self.is_under_construction()
            && self.upgrading.is_none()
            && self.upgrades < self.role.most_upgrades()
            && (self.role != Role::Mcv || self.deployed)
    }

    /// Whether it is a building still going up.
    pub fn is_under_construction(&self) -> bool {
        self.constructing > 0.0
    }

    /// Starts it going up, as it is put down.
    pub fn start_construction(&mut self) {
        self.constructing = self.role.construction_seconds(self.house);
    }

    /// How far along its construction is, from 0 to 1.
    pub fn construction_done(&self) -> f32 {
        let takes = self.role.construction_seconds(self.house);
        1.0 - (self.constructing / takes).clamp(0.0, 1.0)
    }

    /// Whether an MCV's yard is putting itself together or folding up, when it is told nothing.
    pub fn yard_is_changing(&self) -> bool {
        matches!(self.deployment, Deployment::Drilling | Deployment::Packing)
    }

    /// How far an MCV's yard has put itself together, from 0 to 1, deploying or packing up.
    pub fn yard_assembled(&self) -> f32 {
        let left = (self.constructing / YARD_ASSEMBLES).clamp(0.0, 1.0);
        match self.deployment {
            Deployment::Drilling => 1.0 - left,
            Deployment::Packing => left,
            _ if self.deployed => 1.0,
            _ => 0.0,
        }
    }

    /// The grid squares it takes up, if it is a building.
    pub fn plot(&self) -> Option<Plot> {
        self.kind.is_building().then(|| {
            self.role
                .plot_facing(self.house, (self.x, self.z), self.facing)
        })
    }

    /// The grid squares of a building that keep what is on the ground off them: those its
    /// rules' `Occupy` marks `b`, all of them for one that has no other kind.
    pub fn blocking_squares(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.squares_marked(b"b")
    }

    /// The grid squares of a building its rules' `Occupy` marks with one of these letters, all
    /// of them for one whose squares are all solid.
    fn squares_marked(&self, marks: &'static [u8]) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.plot().into_iter().flat_map(move |plot| {
            self.role
                .squares_marked_on(self.house, plot, self.facing, marks)
        })
    }

    /// How many rows its rules' `Occupy` has in front of its plot, kept clear.
    fn rows_kept_clear(&self) -> usize {
        self.role.rows_kept_clear(self.house)
    }

    /// The grid squares in front of a building its rules' `Occupy` keeps clear, `s`: room left
    /// for what comes and goes, as harvesters coming round to back onto a refinery's pads.
    /// Another building may not go up on them.
    pub fn squares_kept_clear(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.plot().into_iter().flat_map(move |plot| {
            self.role
                .squares_kept_clear_on(self.house, plot, self.facing)
        })
    }

    /// The middle of the solid square of a building nearest this place, and how far it is.
    fn nearest_blocking_middle(&self, (x, z): (f32, f32)) -> Option<((f32, f32), f32)> {
        self.blocking_squares()
            .map(|(u, v)| {
                let middle = grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
                (middle, (middle.0 - x).hypot(middle.1 - z))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The nearest point to this place of the squares a building keeps the ground off, and
    /// how far that is: 0 inside one. `None` for what is not a building.
    fn nearest_blocking(&self, at: (f32, f32)) -> Option<((f32, f32), f32)> {
        self.nearest_marked(b"b", at)
    }

    /// The nearest point to this place of a building's squares marked with one of these
    /// letters, and how far that is: 0 inside one.
    fn nearest_marked(
        &self,
        marks: &'static [u8],
        (x, z): (f32, f32),
    ) -> Option<((f32, f32), f32)> {
        self.squares_marked(marks)
            .map(|(u, v)| {
                let (low_x, low_z) = grid_to_world(u as f32, v as f32);
                let near = (
                    x.clamp(low_x, low_x + CELL_SIDE),
                    z.clamp(low_z, low_z + CELL_SIDE),
                );
                (near, (near.0 - x).hypot(near.1 - z))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Whether it can go invisible: a scout, an Atreides APC, and what its levels make
    /// stealthy, as a sniper with all three medals.
    pub fn can_cloak(&self) -> bool {
        matches!(
            self.role,
            Role::Scout | Role::AtApc | Role::FrFremen | Role::FrAdvFremen | Role::IxInfiltrator
        ) || self.levels().iter().any(|level| level.stealthed)
    }

    /// Whether it is invisible now: it shows for a while each time it opens fire, and one the
    /// rules make `StealthedWhenStill` while it moves and for a while after.
    pub fn is_cloaked(&self) -> bool {
        self.alive && self.can_cloak() && self.revealed <= 0.0 && self.seen_moving <= 0.0
    }

    /// Whether this owner cannot see it at all: an invisible unit is hidden from its enemies,
    /// though it can still be caught in a blast or driven over.
    pub fn hidden_from(&self, owner: usize, teams: &Relations) -> bool {
        self.is_cloaked() && are_enemies(teams, owner, self.owner)
    }

    /// Tells it to go after a unit by id, as a click on that unit would.
    pub fn go_after(&mut self, id: u32) {
        if self.target != Some(Target::Unit(id)) {
            set_target(self, Target::Unit(id));
        }
    }

    /// Whether it has something to fire: everything does but a machine that has run out of the
    /// rockets it carries.
    pub fn has_rockets(&self) -> bool {
        self.rockets_left().is_none_or(|left| left > 0)
    }

    /// How many rockets it has left, if it is the kind that runs out.
    pub fn rockets_left(&self) -> Option<u8> {
        let load = self.role.rocket_load()?;
        Some(load.saturating_sub(self.rockets_fired))
    }

    /// Whether it is sitting on its landing pad.
    fn is_on_pad(&self) -> bool {
        self.pad.is_some_and(|pad| {
            (pad.x - self.x).hypot(pad.z - self.z) < OVER_PAD && self.altitude <= pad_top() + 0.4525
        })
    }

    /// How much of its health it has lost, if it is the kind to show that: a vehicle, an
    /// aircraft or a building. Otherwise 0.
    pub fn wear(&self) -> f32 {
        if self.kind == UnitKind::Infantry || !self.alive {
            0.0
        } else {
            (1.0 - self.health / self.max_health()).clamp(0.0, 1.0)
        }
    }

    /// How far past dead it was hit, as a share of all the health it can have.
    pub fn overkill(&self) -> f32 {
        (-self.health / self.max_health()).max(0.0)
    }

    /// Whether it can be forced to fire on another unit, whoever that is.
    pub fn can_fire_on(&self, other: &Unit) -> bool {
        self.has_rockets()
            && self.alive
            && other.alive
            && self.id != other.id
            && self.weapon.goes_for(other.kind)
            && self.can_aim_at(other.height_as_target())
    }

    /// Whether anything it fires reaches this high: a Devastator's plasma stays on the
    /// ground, but its rockets go up after aircraft too.
    pub fn can_aim_at(&self, altitude: f32) -> bool {
        self.weapon.can_target(altitude)
            // Its `InfLaser_B` is `AntiAircraft`, as the laser tank's is not.
            || (self.role == Role::ImAdvSardaukar && self.weapon == WeaponKind::Laser)
            || (self.role == Role::HkDevastator && WeaponKind::Rockets.can_target(altitude))
    }

    /// Whether it can be told to fire at a place on the ground.
    pub fn can_fire_at_ground(&self) -> bool {
        self.alive && self.weapon.can_target(0.0)
    }

    /// Whether it can look after another unit: a repair vehicle fixes friendly vehicles.
    pub fn can_fix(&self, other: &Unit, teams: &Relations) -> bool {
        self.weapon == WeaponKind::Repair
            && self.alive
            && other.alive
            && self.id != other.id
            && other.can_be_repaired()
            && are_friends(teams, self.owner, other.owner)
    }

    /// Whether it could pick this vehicle up: a carryall with nothing in hand can take
    /// friendly vehicles.
    pub fn can_lift(&self, other: &Unit, teams: &Relations) -> bool {
        self.role == Role::AdvCarryall
            && !self.carrying
            && self.alive
            && other.alive
            && other.kind == UnitKind::Vehicle
            && !other.deployed
            && !other.is_setting_up_or_packing()
            && other.theft.is_none()
            && are_friends(teams, self.owner, other.owner)
    }

    /// Whether it would go to another unit to fix it, pick it up or blow itself up beside it.
    pub fn can_tend(&self, other: &Unit, teams: &Relations) -> bool {
        !self.is_replica()
            && !other.is_replica()
            && (self.can_fix(other, teams)
                || self.can_lift(other, teams)
                || self.can_steal(other, teams)
                || self.can_bomb(other, teams)
                || self.can_mend(other))
    }

    /// Whether it could go up to this enemy and blow itself up beside it: a saboteur or an
    /// Ixian infiltrator, at what stands on the ground.
    pub fn can_bomb(&self, other: &Unit, teams: &Relations) -> bool {
        matches!(self.role, Role::OrSaboteur | Role::IxInfiltrator)
            && self.alive
            && !self.deployed
            && other.alive
            && other.altitude <= 0.0
            && !other.hidden_from(self.owner, teams)
            && are_enemies(teams, self.owner, other.owner)
    }

    /// Whether it could take hold of this enemy vehicle and carry it off.
    pub fn can_steal(&self, other: &Unit, teams: &Relations) -> bool {
        self.role == Role::AdvCarryall
            && !self.carrying
            && self.alive
            && other.alive
            && other.kind == UnitKind::Vehicle
            && !other.deployed
            && !other.is_setting_up_or_packing()
            && other.theft.is_none()
            && are_enemies(teams, self.owner, other.owner)
    }

    /// The APC it is on its way to get into, if any.
    pub fn boarding(&self) -> Option<u32> {
        self.boarding
    }

    /// Whether it could take this building over.
    pub fn can_capture(&self, other: &Unit, teams: &Relations) -> bool {
        self.role == Role::Engineer
            && !self.is_replica()
            && self.alive
            && other.alive
            && other.kind.is_building()
            && other.role.can_be_engineered(other.house)
            && are_enemies(teams, self.owner, other.owner)
    }

    /// Whether it could go into this damaged building of its own side and mend it fully, as
    /// GAME.EXE's engineer does at one of its own (0x568b45).
    pub fn can_mend(&self, other: &Unit) -> bool {
        self.role == Role::Engineer
            && !self.is_replica()
            && self.alive
            && other.alive
            && other.kind.is_building()
            && other.role.can_be_engineered(other.house)
            && other.owner == self.owner
            && other.health < other.max_health()
    }

    /// Whether it would go into this building: to take it over, or to mend it.
    pub fn can_go_into(&self, other: &Unit, teams: &Relations) -> bool {
        self.can_capture(other, teams) || self.can_mend(other)
    }

    /// Whether its weapon can be turned on another unit of its own accord: an enemy's.
    /// What a palace's superweapon has in its power goes after nobody of its own accord.
    pub fn can_attack(&self, other: &Unit, teams: &Relations) -> bool {
        // A sandworm on the surface eats anyone's, and anyone's fire on it.
        (other.owner != NEUTRAL || other.role == Role::SurfaceWorm)
            && !self.is_stricken()
            && self.can_attack_when_told(other, teams)
    }

    /// Whether it can be told to attack another unit: an enemy's, or one that is nobody's,
    /// as a barrel or a prisoner.
    pub fn can_attack_when_told(&self, other: &Unit, teams: &Relations) -> bool {
        self.alive
            && other.alive
            && other.caught.is_none()
            && !other.hidden_from(self.owner, teams)
            && self.has_rockets()
            && (are_enemies(teams, self.owner, other.owner) || other.owner == NEUTRAL)
            && self.weapon.goes_for(other.kind)
            && self.can_aim_at(other.height_as_target())
    }

    /// Whether it opens fire on another unit in range unprompted: what it can attack, and an
    /// enemy scout too, which nobody can point out to it but which does not get past its guns.
    pub fn fires_on_sight(&self, other: &Unit, teams: &Relations) -> bool {
        self.can_attack(other, teams)
            || (other.role == Role::Scout
                && !self.is_stricken()
                && are_enemies(teams, self.owner, other.owner)
                && self.can_fire_on(other))
    }

    /// Whether it could be at this spot. Aircraft only have to stay on the map.
    fn can_enter(&self, terrain: &Terrain, x: f32, z: f32) -> bool {
        terrain.can_go(self.going(), x, z)
    }

    /// Its collision sphere's center height.
    fn sphere_y(&self) -> f32 {
        self.y + self.altitude + self.radius()
    }

    /// Its collision sphere's center, where shots aim.
    pub fn center(&self) -> (f32, f32, f32) {
        (self.x, self.sphere_y(), self.z)
    }

    /// Which of the ends of its weapons its model marks the next shot comes from, if it has
    /// any: what deploys fires from its second deployed and from its first otherwise, a
    /// Devastator's plasma from those past its rockets', and anyone else from each in turn.
    fn marked_muzzle(&self) -> Option<Point> {
        let ends = MUZZLES.get().map(|muzzles| muzzles(self))?;
        let fired =
            self.salvo_fired + usize::from(self.rockets_fired) + usize::from(self.second_tube);
        let end = match self.role {
            _ if ends.is_empty() => return None,
            Role::OrKobra | Role::AtKindjal | Role::OrMortar if ends.len() > 1 => {
                usize::from(self.deployed)
            }
            // One socket a rocket, from the last along to the first.
            Role::HkMissile if ends.len() >= ROCKET_SIDES.len() => {
                ROCKET_SIDES.len() - 1 - self.salvo_fired % ROCKET_SIDES.len()
            }
            Role::HkDevastator if ends.len() > WALKER_ROCKET_SIDES.len() => {
                let rockets = WALKER_ROCKET_SIDES.len();
                rockets + fired % (ends.len() - rockets)
            }
            _ => fired % ends.len(),
        };
        ends.get(end).copied()
    }

    /// Where an Atreides rocket turret's next two rockets leave together, if its model marks
    /// its four tubes: the upper and the lower of one side, `>>0` and `>>2`, then of the other,
    /// `>>1` and `>>3`, in turn.
    pub fn twin_muzzles(&self) -> Option<[Point; 2]> {
        if self.role != Role::AtRocketTurret {
            return None;
        }
        let ends = MUZZLES.get().map(|muzzles| muzzles(self))?;
        let side = self.salvo_fired % 2;
        Some([*ends.get(side)?, *ends.get(side + 2)?])
    }

    /// Where its shots come from: where its model marks the ends of its weapons, or else a
    /// tower takes turns with the ends of its two tubes or guns, and a missile tank goes along
    /// its racks.
    pub fn muzzle(&self) -> (f32, f32, f32) {
        if let Some(end) = self.marked_muzzle() {
            return end;
        }
        if self.role.pops_up() {
            let up = TURRET_MUZZLE_UP + TURRET_RISE * self.popped;
            return self.on_body((0.45, up, 0.0));
        }
        if self.role == Role::OrKobra {
            let [ahead, up] = or_kobra_tip(self.popped);
            let (ahead, side) = or_kobra_swung((ahead, 0.0), self.gun_turn);
            return self.on_body((ahead, up, side));
        }
        if self.role == Role::OrLaserTank {
            // The crystal on top of its dome.
            return self.on_body((0.0, 0.54, 0.0));
        }
        if self.role == Role::AtMongoose {
            return self.on_body((0.0, STRIDER_MUZZLE_HEIGHT, 0.0));
        }
        if self.role == Role::AtMinotaurus {
            let side = CANNON_SIDES.get(self.salvo_fired).copied().unwrap_or(0.0);
            let (ahead, up) = self.cannon_tip();
            return self.on_body((ahead, up, side));
        }
        if self.role == Role::OrApc {
            let [ahead, up, side] = APC_ROCKET_TIP;
            return self.on_body((ahead, up, self.side_in_turn(side)));
        }
        if self.role == Role::HkMissile {
            let side = ROCKET_SIDES.get(self.salvo_fired).copied().unwrap_or(0.0);
            return self.on_body((ROCKET_REACH, ROCKET_HEIGHT, side));
        }
        if self.kind.is_building() {
            let side = match self.role {
                Role::HkFlameTurret | Role::AtPillbox | Role::OrGasTurret | Role::OrPopUpTurret => {
                    0.0
                }
                _ => self.side_in_turn(TUBE_SPREAD),
            };
            let (rise, out) = self.tube_pitch.sin_cos();
            let reach = TUBE_HINGE + TUBE_LENGTH * out;
            return self.on_body((reach, TUBE_HEIGHT + TUBE_LENGTH * rise, side));
        }
        (self.x, self.y + self.altitude + HEIGHT * 0.8, self.z)
    }

    /// A point given as (ahead, up, to its right) of where it stands in its model as made,
    /// stretched with its model and turned its way.
    fn on_body(&self, (ahead, up, side): (f32, f32, f32)) -> (f32, f32, f32) {
        let [stretch_ahead, stretch_up, stretch_side] = self.stretch();
        let (ahead, up, side) = (ahead * stretch_ahead, up * stretch_up, side * stretch_side);
        let (sin, cos) = self.heading.sin_cos();
        (
            self.x + cos * ahead - sin * side,
            self.y + up,
            self.z + sin * ahead + cos * side,
        )
    }

    /// Which of two twin barrels this far to each side fires next: they take turns.
    fn side_in_turn(&self, side: f32) -> f32 {
        if self.second_tube { side } else { -side }
    }

    /// Where a Minotaurus's cannons end, as [along, up] from its middle: its platform tilted
    /// about its pivot, and the cannons elevated on it about their hinge.
    fn cannon_tip(&self) -> (f32, f32) {
        let turn = |(a, u): (f32, f32), angle: f32| {
            let (sin, cos) = angle.sin_cos();
            (a * cos - u * sin, a * sin + u * cos)
        };
        let [pivot_a, pivot_u] = PLATFORM_PIVOT;
        let tilt = self.tube_pitch * PLATFORM_SHARE_OF_PITCH;
        let hinge = turn((CANNON_HINGE - pivot_a, CANNON_HEIGHT - pivot_u), tilt);
        let barrel = turn((CANNON_REACH - CANNON_HINGE, 0.0), self.tube_pitch);
        (pivot_a + hinge.0 + barrel.0, pivot_u + hinge.1 + barrel.1)
    }

    /// Where a sprayer's nozzle pointing this way from its nose is: a flame tank has one at
    /// each front corner, and anyone else sprays from its muzzle.
    pub fn nozzle(&self, way: f32) -> (f32, f32, f32) {
        if self.role != Role::HkFlame {
            return self.muzzle();
        }
        let (sin, cos) = way.sin_cos();
        self.on_body((cos * 0.5, 0.3, sin * 0.5))
    }

    /// Where a Devastator's rockets leave its rack, one to each tube: the first ends its model
    /// marks, if it has them.
    pub fn walker_rocket_tubes(&self) -> [(f32, f32, f32); 3] {
        let ends = MUZZLES
            .get()
            .map(|muzzles| muzzles(self))
            .unwrap_or_default();
        match ends.get(..WALKER_ROCKET_SIDES.len()) {
            Some(&[a, b, c]) => [a, b, c],
            _ => WALKER_ROCKET_SIDES
                .map(|side| self.on_body((WALKER_ROCKET_AHEAD, WALKER_ROCKET_UP, side))),
        }
    }

    /// How many times its model is stretched along its own three axes.
    pub fn stretch(&self) -> [f32; 3] {
        if self.role == Role::Mcv && self.deployed {
            // Deployed, it fills the original construction yard's squares, its length from
            // front to back.
            let (cols, rows) = self.role.plot_size(self.house);
            let wanted = [
                rows as f32 * CELL_SIDE,
                self.role.roof_height(self.house),
                cols as f32 * CELL_SIDE,
            ];
            let made = Role::deployed_size(self.house);
            return std::array::from_fn(|i| wanted[i] / made[i]);
        }
        self.role.stretch(self.house)
    }

    /// Where a harvester stands on each of a refinery's pads, amid the pad's lights.
    pub fn refinery_pads(&self) -> [(f32, f32); 3] {
        let docks = self.refinery_docks();
        std::array::from_fn(|pad| {
            let (x, z) = self.facing.turned(docks[pad]);
            (self.x + x, self.z + z)
        })
    }

    /// Where a harvester stands on each of a refinery's pads, as (across, ahead): amid the pad's
    /// lights, but all of it on the refinery's own ground, as the rules' side `DeployTile`s
    /// (the ninth and the first of its eleven squares across) have it, so that what stands
    /// right beside the refinery does not keep it off. The Ix refinery's are the Atreides', the
    /// Guild's its one pad's.
    fn refinery_docks(&self) -> [(f32, f32); 3] {
        let house = match self.role {
            Role::Extra(extra) if extra.rules_name() == GUILD_REFINERY => return [GUILD_DOCK; 3],
            Role::Extra(_) => Faction::Atreides,
            _ => self.house,
        };
        let docks = DOCKS
            .iter()
            .find(|&&(of, _)| of == house)
            .unwrap_or(&DOCKS[0])
            .1;
        let (cols, _) = self.role.plot_size(self.house);
        let most = cols as f32 * CELL_SIDE / 2.0 - Role::Harvester.radius();
        docks.map(|(across, ahead)| (across.clamp(-most, most), ahead))
    }

    /// Where a harvester comes round before backing onto each of a refinery's pads, and drives
    /// off to once it is empty: out along the pad, up to `PAD_APPROACH`, but no farther than the
    /// refinery's own ground and the rows its `Occupy` keeps clear in front of it, so that
    /// what stands beside the refinery is not in its way.
    pub fn refinery_pad_fronts(&self) -> [(f32, f32); 3] {
        let docks = self.refinery_docks();
        let (cols, rows) = self.role.plot_size(self.house);
        // The whole of a harvester stays inside, out of the way of whatever stands beside.
        let body = Role::Harvester.radius();
        let side = cols as f32 * CELL_SIDE / 2.0 - body;
        let room = self.rows_kept_clear() as f32;
        let front = (rows as f32 / 2.0 + room) * CELL_SIDE - body;
        std::array::from_fn(|pad| {
            let (across, ahead) = docks[pad];
            let (out_across, out_ahead) = refinery_pad(self.house, pad).1;
            let mut reach = PAD_APPROACH;
            if out_across.abs() > f32::EPSILON {
                reach = reach.min((side - across * out_across.signum()) / out_across.abs());
            }
            if out_ahead > f32::EPSILON {
                reach = reach.min((front - ahead) / out_ahead);
            }
            let reach = reach.max(0.0);
            let (x, z) = self
                .facing
                .turned((across + out_across * reach, ahead + out_ahead * reach));
            (self.x + x, self.z + z)
        })
    }

    /// Which way is out along each of a refinery's pads, away from it.
    pub fn refinery_pad_ways(&self) -> [(f32, f32); 3] {
        std::array::from_fn(|pad| self.facing.turned(refinery_pad(self.house, pad).1))
    }

    /// Whether a harvester stands on the sand eating it, its scoop down.
    pub fn is_harvesting(&self) -> bool {
        self.alive && self.harvest == Harvest::Collecting && !self.is_moving() && self.eating > 0.0
    }

    /// Where gunfire comes out: at the end of the barrel, outside its body.
    pub fn gun_tip(&self) -> (f32, f32, f32) {
        if let Some(end) = self.marked_muzzle() {
            return end;
        }
        if matches!(
            self.role,
            Role::HkGunTurret | Role::AtPillbox | Role::OrKobra
        ) {
            return self.muzzle();
        }
        // Twin guns side by side, firing in turn.
        let twin = match self.role {
            Role::HkBuzzsaw => Some((0.5, 0.36, 0.3)),
            Role::AtApc => Some(APC_GUN_TIP.into()),
            Role::HkDevastator => Some(WALKER_PLASMA_TIP),
            _ => None,
        };
        if let Some((ahead, up, side)) = twin {
            return self.on_body((ahead, up, self.side_in_turn(side)));
        }
        let (ahead, up) = match (self.role, self.deployed) {
            (Role::AtKindjal, true) => (0.75, 0.18),
            (Role::AtKindjal, false) => (0.2, 0.42),
            (Role::AtSniper, _) => (0.56, 0.42),
            (Role::AtTrike, _) => (0.5, 0.2),
            (Role::HkAdp, _) => (0.5, 0.175),
            _ if self.kind == UnitKind::Infantry => (0.33, 0.4),
            _ if self.kind == UnitKind::Vehicle => (0.65, 0.375),
            _ => (0.3, 0.4),
        };
        let (x, y, z) = self.on_body((ahead, up, 0.0));
        (x, y + self.altitude, z)
    }

    /// The height on screen that a click aims at.
    pub fn pick_height(&self) -> f32 {
        let above_feet = if self.kind.is_building() {
            39.91
        } else {
            match self.role {
                Role::AtMongoose => 22.63,
                Role::AtMinotaurus => 40.73,
                Role::HkDevastator => 90.51,
                Role::Harvester => HEIGHT * 0.75,
                _ => HEIGHT / 2.0,
            }
        };
        self.y + self.altitude + above_feet
    }

    /// The corners of the box the original selects it by, where it stands and looking its way:
    /// its four at its feet, then the four over them.
    pub fn selection_box(&self) -> [Point; 8] {
        let [along, up, across] = self.role.original_size(self.house);
        let (sin, cos) = self.heading.sin_cos();
        let feet = self.y + self.altitude;
        std::array::from_fn(|i| {
            let (ahead, side) = [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)][i % 4];
            let (ahead, side) = (ahead * along / 2.0, side * across / 2.0);
            (
                self.x + cos * ahead - sin * side,
                feet + if i < 4 { 0.0 } else { up },
                self.z + sin * ahead + cos * side,
            )
        })
    }

    /// Whether a player can select it, and so give it orders.
    pub fn is_selectable(&self, player: usize) -> bool {
        // Walls never are, as the original's `Selectable`.
        self.owner == player
            && self.theft.is_none()
            && self.role != Role::Wall
            && !self.is_stricken()
    }

    /// Whether a box or the select-all key takes it. Buildings, towers among them, are only
    /// ever picked by a single click of their own.
    pub fn is_selected_in_groups(&self, player: usize) -> bool {
        self.is_selectable(player) && !self.kind.is_building()
    }

    /// A lone player's unit standing at a point, ready to fire with bullets.
    #[cfg(test)]
    pub fn for_test(x: f32, z: f32, kind: UnitKind) -> Self {
        Unit {
            role: Role::for_kind(kind),
            experience: 0,
            deployed: false,
            id: 0,
            health: kind.max_health(),
            weapon: WeaponKind::Bullet,
            cooldown: 0.0,
            rocket_reload: 0.0,
            let_out: f32::INFINITY,
            charge_left: f32::INFINITY,
            altitude: kind.altitude(),
            x,
            y: 0.0,
            z,
            owner: 0,
            color: TeamColor::Blue,
            house: Faction::Atreides,
            selected: false,
            kind,
            heading: -FRAC_PI_2,
            destination: (x, z),
            target: None,
            heavy: kind == UnitKind::Vehicle,
            alive: true,
            second_tube: false,
            tube_pitch: 0.0,
            making: None,
            queue: [None; QUEUE_ROOM],
            gathering: None,
            salvo_fired: 0,
            recoil: [0.0; 4],
            stride: 0.0,
            bank: 0.0,
            lean: [0.0; 2],
            wound: Wound::Shot,
            alerted: false,
            carrying: false,
            unloading: false,
            blocked_for: 0.0,
            best_remaining: f32::INFINITY,
            way: None,
            rockets_fired: 0,
            pad: None,
            on_mission: false,
            pace: None,
            revealed: 0.0,
            attacked_by: None,
            seen_moving: 0.0,
            eating: 0.0,
            on_inf_rock: false,
            deviated: None,
            fleeing: 0.0,
            berserk: 0.0,
            cheering: false,
            popped: 0.0,
            gun_turn: 0.0,
            wall_joins: [false; 4],
            upgrades: 0,
            upgrading: None,
            unpowered: false,
            repairing: false,
            guard: None,
            constructing: 0.0,
            facing: Facing::default(),
            deployment: Deployment::Idle,
            packing_for: None,
            teleport: Teleport::Ready,
            shield: Shield::default(),
            replica: None,
            projecting: None,
            leech: None,
            worm_ride: WormRide::Off,
            caught: None,
            reloading: 0.0,
            theft: None,
            primary: false,
            stall: Stall::NOT_STALLED,
            load: 0.0,
            harvest: Harvest::Idle,
            field: (x, z),
            lift: None,
            passengers: [None; APC_ROOM],
            boarding: None,
        }
    }
}

/// What a block's infantry carries: the player's mixes the three small arms by column, so
/// that all of them are on the field, and opponents' have bullets.
#[cfg(test)]
fn infantry_weapon(owner: usize, column: usize) -> WeaponKind {
    match (owner, column % 3) {
        (0, 1) => WeaponKind::Missile,
        (0, 2) => WeaponKind::Laser,
        _ => WeaponKind::Bullet,
    }
}

/// How one side stands towards another. GAME.EXE keeps it one way for each pair of its
/// sides, so that one may count another its enemy while that one counts it nothing (0x53b480).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Friend,
    Enemy,
    Neutral,
}

/// How each owner stands towards each other, one way, and which owners people play, the rest
/// being the computer's. An owner not in it stands neutral towards all, and all towards it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Relations {
    stances: Vec<Vec<Stance>>,
    people: Vec<usize>,
}

impl Relations {
    /// Each owner on the team its place holds: friends with those on its own, and the
    /// enemy of the rest. The first is played by a person.
    pub fn of_teams(teams: &[usize]) -> Self {
        let towards = |a| {
            let stance = |b| {
                if a == b {
                    Stance::Friend
                } else {
                    Stance::Enemy
                }
            };
            teams.iter().map(stance).collect()
        };
        Self {
            stances: teams.iter().map(towards).collect(),
            people: vec![0],
        }
    }

    /// The owners people play, in the order they sit in.
    pub fn people(&self) -> &[usize] {
        &self.people
    }

    pub fn set_people(&mut self, people: Vec<usize>) {
        self.people = people;
    }

    /// Whether a person plays an owner, and not the computer.
    pub fn is_played(&self, owner: usize) -> bool {
        self.people.contains(&owner)
    }

    /// How many owners it holds.
    pub fn len(&self) -> usize {
        self.stances.len()
    }

    /// How `a` stands towards `b`.
    pub fn stance(&self, a: usize, b: usize) -> Stance {
        self.stances
            .get(a)
            .and_then(|towards| towards.get(b))
            .copied()
            .unwrap_or(Stance::Neutral)
    }

    /// `a` stands so towards `b` from now on; an owner stays its own friend.
    pub fn set(&mut self, a: usize, b: usize, stance: Stance) {
        if let Some(held) = self
            .stances
            .get_mut(a)
            .and_then(|towards| towards.get_mut(b))
            && a != b
        {
            *held = stance;
        }
    }

    /// Adds an owner, as GAME.EXE makes a side (0x53b220): its own friend, neutral towards
    /// all the others, as they are towards it. Gives the new owner's number.
    pub fn add(&mut self) -> usize {
        let added = self.stances.len();
        for towards in &mut self.stances {
            towards.push(Stance::Neutral);
        }
        let mut towards = vec![Stance::Neutral; added + 1];
        towards[added] = Stance::Friend;
        self.stances.push(towards);
        added
    }
}

/// Whether owner `a` fights `b`: counts it its enemy.
pub fn are_enemies(teams: &Relations, a: usize, b: usize) -> bool {
    teams.stance(a, b) == Stance::Enemy
}

/// Who stands where in a block. Only the player has vehicles, in the block's last row, so
/// that a skirmish's enemies can all be run over, and aircraft, in the first row of a block
/// deep enough to spare one.
#[cfg(test)]
fn kind_in_block(owner: usize, row: usize, rows: usize) -> UnitKind {
    if owner != 0 {
        UnitKind::Infantry
    } else if row + 1 == rows {
        UnitKind::Vehicle
    } else if row == 0 && rows >= ROWS_WITH_AIRCRAFT {
        UnitKind::Aircraft
    } else {
        UnitKind::Infantry
    }
}

/// Whether owner `a` is `b` or counts it a friend. An unknown owner is nobody's friend.
pub fn are_friends(teams: &Relations, a: usize, b: usize) -> bool {
    teams.stance(a, b) == Stance::Friend
}

/// Places a block of units centered on a world point, its rows along the screen.
#[cfg(test)]
fn spawn_group(
    units: &mut Vec<Unit>,
    terrain: &Terrain,
    (cx, cz): (f32, f32),
    (cols, rows): (usize, usize),
    (owner, color): (usize, TeamColor),
) {
    for row in 0..rows {
        for col in 0..cols {
            let kind = kind_in_block(owner, row, rows);
            // Carryalls, three tiles across, need more room along their row.
            let along = if kind.flies() { 2.0 * SPACING } else { SPACING };
            let (dx, dz) = crate::battlefield::world_at_across_and_down(
                (col as f32 - (cols - 1) as f32 / 2.0) * along,
                (row as f32 - (rows - 1) as f32 / 2.0) * SPACING,
            );
            let (x, z) = (cx + dx, cz + dz);
            // A row of vehicles ends in an inkvine catapult, and the rest are tanks.
            let (role, weapon) = match kind {
                UnitKind::Infantry => (Role::AtInfantry, infantry_weapon(owner, col)),
                UnitKind::Vehicle if col + 1 == cols => (Role::HkInkVine, Role::HkInkVine.weapon()),
                kind => (Role::for_kind(kind), Role::for_kind(kind).weapon()),
            };
            place_unit(
                units,
                terrain,
                (x, z),
                role,
                weapon,
                (owner, color),
                units.len() as u32,
            );
        }
    }
}

fn place_unit(
    units: &mut Vec<Unit>,
    terrain: &Terrain,
    (x, z): (f32, f32),
    role: Role,
    weapon: WeaponKind,
    (owner, color): (usize, TeamColor),
    id: u32,
) {
    let kind = role.kind();
    units.push(Unit {
        role,
        experience: 0,
        deployed: false,
        id,
        // Its house's until it is given one: see `Unit::join_house`.
        health: role.max_health(Faction::Atreides),
        weapon,
        cooldown: 0.0,
        rocket_reload: 0.0,
        let_out: f32::INFINITY,
        charge_left: f32::INFINITY,
        altitude: role.starting_altitude(),
        x,
        y: terrain.height_at(x, z),
        z,
        owner,
        color,
        house: Faction::Atreides,
        selected: false,
        kind,
        // Facing the top of the screen.
        heading: -3.0 * FRAC_PI_4,
        destination: (x, z),
        target: None,
        heavy: kind == UnitKind::Vehicle,
        alive: true,
        second_tube: false,
        tube_pitch: 0.0,
        making: None,
        queue: [None; QUEUE_ROOM],
        gathering: None,
        salvo_fired: 0,
        recoil: [0.0; 4],
        stride: 0.0,
        bank: 0.0,
        lean: [0.0; 2],
        wound: Wound::Shot,
        alerted: false,
        carrying: false,
        unloading: false,
        blocked_for: 0.0,
        best_remaining: f32::INFINITY,
        way: None,
        rockets_fired: 0,
        pad: None,
        on_mission: false,
        pace: None,
        revealed: 0.0,
        attacked_by: None,
        seen_moving: 0.0,
        eating: 0.0,
        on_inf_rock: false,
        deviated: None,
        fleeing: 0.0,
        berserk: 0.0,
        cheering: false,
        popped: 0.0,
        gun_turn: 0.0,
        wall_joins: [false; 4],
        upgrades: 0,
        upgrading: None,
        unpowered: false,
        repairing: false,
        guard: None,
        constructing: 0.0,
        facing: Facing::default(),
        deployment: Deployment::Idle,
        packing_for: None,
        teleport: Teleport::Ready,
        shield: Shield::default(),
        replica: None,
        projecting: None,
        leech: None,
        worm_ride: WormRide::Off,
        caught: None,
        reloading: 0.0,
        theft: None,
        primary: false,
        stall: Stall::NOT_STALLED,
        load: 0.0,
        harvest: if role == Role::Harvester {
            Harvest::Seeking
        } else {
            Harvest::Idle
        },
        field: (x, z),
        lift: None,
        passengers: [None; APC_ROOM],
        boarding: None,
    });
    if let Some(unit) = units.last_mut() {
        unit.lean = lean_on(terrain, unit);
    }
}

#[cfg(test)]
fn place_building(
    units: &mut Vec<Unit>,
    terrain: &Terrain,
    at: (f32, f32),
    role: Role,
    side: (usize, TeamColor),
) {
    let id = units.len() as u32;
    place_unit(units, terrain, at, role, role.weapon(), side, id);
}

/// The building of this owner that can make this role, if they have one.
#[cfg(test)]
pub fn maker_of(units: &[Unit], role: Role, owner: usize) -> Option<&Unit> {
    role.made_in()?;
    units.iter().find(|u| u.owner == owner && u.can_make(role))
}

/// Adds a new unit for an owner, if they have the building that makes it and there is a free
/// spot by its door, on its south side. Returns whether it did. Infantry and aircraft appear
/// at that spot, and a vehicle comes out of the door and drives there.
#[cfg(test)]
fn produce(units: &mut Vec<Unit>, terrain: &Terrain, role: Role, owner: usize, id: u32) -> bool {
    let Some(&maker) = maker_of(units, role, owner) else {
        return false;
    };
    produce_at(units, terrain, role, &maker, id)
}

/// Whether an owner's primary building of the right kind, of this house if one is given, has
/// nothing to do.
pub fn has_free_maker(units: &[Unit], role: Role, owner: usize, house: Option<Faction>) -> bool {
    role.made_in().is_some()
        && primary_maker(units, role, owner, house).is_some_and(|at| units[at].making.is_none())
}

/// Which of an owner's buildings makes a role, of this house if one is given: of those that
/// can, the one made primary, or else the first put down. Only it makes them; the others of
/// its kind stand by.
pub fn primary_maker(
    units: &[Unit],
    role: Role,
    owner: usize,
    house: Option<Faction>,
) -> Option<usize> {
    (0..units.len())
        .filter(|&i| {
            let u = &units[i];
            u.owner == owner && u.can_make(role) && house.is_none_or(|house| u.house == house)
        })
        .min_by_key(|&i| (!units[i].primary, units[i].id))
}

/// Whether a building is the primary of two or more of its owner's of its kind and house that
/// make units.
pub fn is_primary_of_several(units: &[Unit], unit: &Unit) -> bool {
    let mut kin = units.iter().filter(|u| {
        u.alive
            && !u.is_under_construction()
            && u.owner == unit.owner
            && u.role == unit.role
            && u.house == unit.house
            && u.role.makes_units()
    });
    let first = kin.clone().min_by_key(|u| (!u.primary, u.id));
    kin.nth(1).is_some() && first.is_some_and(|first| first.id == unit.id)
}

/// Makes a building the primary of its owner's of its kind and house.
pub fn make_primary(units: &mut [Unit], index: usize) {
    let chosen = units[index];
    for unit in units
        .iter_mut()
        .filter(|u| u.owner == chosen.owner && u.role == chosen.role && u.house == chosen.house)
    {
        unit.primary = unit.id == chosen.id;
    }
}

/// Gives a role to the owner's primary building of the right kind, of this house if one is
/// given: at once if it is free, otherwise at the end of its queue. Returns whether it could
/// take it.
pub fn start_making(units: &mut [Unit], role: Role, owner: usize, house: Option<Faction>) -> bool {
    if role.made_in().is_none() {
        return false;
    }
    let Some(at) = primary_maker(units, role, owner, house) else {
        return false;
    };
    let building = &mut units[at];
    if building.making.is_none() {
        building.making = Some((role, role.build_seconds(building.house)));
        return true;
    }
    let Some(place) = building.queue.iter_mut().find(|place| place.is_none()) else {
        return false;
    };
    *place = Some(role);
    true
}

/// Calls off one order of a role from the owner's building with the most waiting: the last of
/// them waiting, wherever it is in the queue, or else the one being made, whose money so far
/// comes back, and then the next one starts. Returns whether there was one.
pub fn cancel_making(
    units: &mut [Unit],
    role: Role,
    (owner, house): (usize, Option<Faction>),
    money: &mut i32,
) -> bool {
    let building = units
        .iter_mut()
        .filter(|u| u.alive && u.owner == owner && u.orders_for(role) > 0)
        .filter(|u| house.is_none_or(|house| u.house == house))
        .max_by_key(|u| u.orders_for(role));
    let Some(building) = building else {
        return false;
    };
    match building
        .queue
        .iter()
        .rposition(|&place| place == Some(role))
    {
        Some(place) => {
            building.queue[place..].rotate_left(1);
            building.queue[QUEUE_ROOM - 1] = None;
        }
        None => {
            if let Some((making, left)) = building.making {
                *money += paid_for(making, building.house, left, BuildTerms::NORMAL);
            }
            building.start_next();
        }
    }
    true
}

/// How long a side takes to make things and what it pays for them, as shares of their own
/// build time and cost: the rules' `EasyBuildTime` to `HardBuildTime` and `EasyBuildCost` to
/// `HardBuildCost` for its difficulty, as GAME.EXE takes a side's (0x53c8b0, 0x53c930).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuildTerms {
    pub time: f32,
    pub cost: f32,
}

impl BuildTerms {
    pub const NORMAL: BuildTerms = BuildTerms {
        time: 1.0,
        cost: 1.0,
    };

    /// A computer's side's terms when the player picks this difficulty: those of the other
    /// end of the rules' figures, as their comments have it, "for the AI when the player
    /// selects HARD" the easy ones, so that it gives a better fight.
    pub fn for_computer(difficulty: crate::game::Difficulty) -> Self {
        use crate::game::Difficulty;
        let (time, cost) = match difficulty {
            Difficulty::Easy => (125.0, 125.0),
            Difficulty::Normal => (100.0, 100.0),
            Difficulty::Hard => (75.0, 50.0),
        };
        BuildTerms {
            time: time / 100.0,
            cost: cost / 100.0,
        }
    }

    /// What making one of this house's costs on these terms, and its own build time.
    fn price(self, role: Role, house: Faction) -> (i32, f32) {
        (
            (role.cost(house) as f32 * self.cost).round() as i32,
            role.build_seconds(house),
        )
    }

    /// What making one of this house's costs on these terms.
    pub fn cost_of(self, role: Role, house: Faction) -> i32 {
        self.price(role, house).0
    }
}

/// How much of what it costs to make this has been paid with these seconds of it left: the
/// share of the work done.
pub fn paid_for(role: Role, house: Faction, left: f32, terms: BuildTerms) -> i32 {
    paid_of(terms.price(role, house), left)
}

/// Works `dt` seconds more on making this, which needed `left` seconds more, paying for each
/// bit of it out of `money` as it goes: the work stops where the money runs out. Returns the
/// seconds still left. The work goes at the pace its side's terms give.
pub fn work_and_pay(
    (role, house): (Role, Faction),
    left: f32,
    dt: f32,
    money: &mut i32,
    terms: BuildTerms,
) -> f32 {
    pay_as_it_goes(terms.price(role, house), left, dt / terms.time, money)
}

/// What has been paid so far of something costing this much over this many seconds, with
/// `left` seconds still to go.
fn paid_of((cost, seconds): (i32, f32), left: f32) -> i32 {
    let done = 1.0 - (left / seconds.max(0.001)).clamp(0.0, 1.0);
    (cost as f32 * done).floor() as i32
}

/// Works `dt` seconds more on something costing this much over this many seconds, as
/// `work_and_pay` does.
fn pay_as_it_goes(price: (i32, f32), left: f32, dt: f32, money: &mut i32) -> f32 {
    let (cost, seconds) = price;
    let paid = paid_of(price, left);
    let can_pay = (*money).max(0);
    // As far as the money goes, short of where the work would get to.
    let affordable = seconds * (1.0 - (paid + can_pay) as f32 / cost as f32);
    let left_now = (left - dt).max(0.0).max(affordable).min(left);
    *money -= (paid_of(price, left_now) - paid).min(can_pay);
    left_now
}

/// How much slower an owner short of power builds, makes and upgrades.
const LOW_POWER_PACE: f32 = 0.5;

/// The power an owner's standing buildings make and use. A building makes its share of its
/// power by what is left of its health, as GAME.EXE counts it (0x53eb60).
pub fn power(units: &[Unit], owner: usize) -> (i32, i32) {
    units
        .iter()
        .filter(|u| u.alive && u.owner == owner && !u.is_under_construction())
        .fold((0, 0), |(made, used), u| {
            let made_here = (u.role.power_made() as f32 * u.health / u.max_health()) as i32;
            (made + made_here, used + u.power_used())
        })
}

/// GAME.EXE's power figure for an owner (0x53ee90): 100 less 50 times what its standing
/// buildings use over what they make, from 0 to 100, and 0 while they make and use nothing.
pub fn power_figure(units: &[Unit], owner: usize) -> f32 {
    match power(units, owner) {
        (0, 0) => 0.0,
        (made, used) => (100.0 - 50.0 * used as f32 / made as f32).clamp(0.0, 100.0),
    }
}

/// The power figure from which an owner is powered: GAME.EXE's power level 2 (0x53ede0).
const POWERED_FIGURE: f32 = 50.0;

/// Whether an owner is powered, as GAME.EXE's power level of 2 or more: its buildings make at
/// least what they use, and make some. Its superweapon charges and the turrets that need
/// power work only then.
pub fn is_powered(units: &[Unit], owner: usize) -> bool {
    power_figure(units, owner) >= POWERED_FIGURE
}

/// Whether an owner's buildings use more power than they make.
pub fn is_short_of_power(units: &[Unit], owner: usize) -> bool {
    let (made, used) = power(units, owner);
    used > made
}

/// How fast an owner's work goes: slower while short of power.
pub fn work_pace(units: &[Unit], owner: usize) -> f32 {
    if is_short_of_power(units, owner) {
        LOW_POWER_PACE
    } else {
        1.0
    }
}

/// Stops the turrets that need power of every owner short of it, and lets the others work.
pub fn settle_power(units: &mut [Unit]) {
    let owners = units.iter().map(|u| u.owner + 1).max().unwrap_or(0);
    let short: Vec<bool> = (0..owners).map(|o| !is_powered(units, o)).collect();
    for unit in units.iter_mut() {
        unit.unpowered = unit.role.needs_power_to_work() && short[unit.owner];
    }
}

/// How many seconds a building takes to be repaired from nothing, and what share of its
/// price that costs.
/// How much health a building being repaired wins back each second, the rules' `RepairRate`
/// of 12 every 10 updates (0x485880), and what share of its price a whole repair costs,
/// GAME.EXE's own `RepairCostPercent` of 50, which the rules leave as it is.
const REPAIR_PER_SECOND: f32 = 12.0 * UPDATES_PER_SECOND / 10.0;
const REPAIR_SHARE_OF_COST: f32 = 0.5;

/// Mends every building being repaired, paid for from each owner's `money` as it goes: it
/// stops where the money runs out, and is over once the building is whole.
pub fn work_on_repairs(units: &mut [Unit], money: &mut [i32], dt: f32) {
    for unit in units.iter_mut().filter(|u| u.alive && u.repairing) {
        let Some(money) = money.get_mut(unit.owner) else {
            continue;
        };
        let (whole, price) = (
            unit.max_health(),
            unit.role.cost(unit.house) as f32 * REPAIR_SHARE_OF_COST,
        );
        let wanted = (REPAIR_PER_SECOND * dt).min(whole - unit.health);
        // What each credit mends; a whole credit at a time.
        let per_credit = whole / price.max(1.0);
        let cost = (wanted / per_credit).ceil() as i32;
        let paid = cost.min((*money).max(0));
        *money -= paid;
        unit.health = (unit.health + paid as f32 * per_credit).min(whole);
        if unit.health >= whole {
            unit.repairing = false;
        }
    }
}

/// How far from where it stands guard a unit goes after an enemy: the original's
/// `GuardTileRange` of 12 tiles.
pub const GUARD_RANGE: f32 = 12.0 * CELL_SIDE;

/// Puts every selected unit of the player's that can fight in guard mode where it stands, or
/// takes them all out of it if they all are in it already.
pub fn toggle_guard(units: &mut [Unit]) {
    let guards = |u: &Unit| u.selected && !u.kind.is_building() && u.weapon.is_armed();
    let all = units
        .iter()
        .filter(|u| guards(u))
        .all(|u| u.guard.is_some());
    for unit in units.iter_mut().filter(|u| guards(u)) {
        unit.guard = if all { None } else { Some((unit.x, unit.z)) };
    }
}

/// Sends each unit in guard mode with nothing to go after at the nearest enemy it can attack
/// within its guard range of its post, and back to its post once that one is gone or has
/// drawn it too far off.
fn keep_guard(units: &mut [Unit], teams: &Relations) {
    for i in 0..units.len() {
        let unit = units[i];
        let Some(post) = unit.guard.filter(|_| unit.alive) else {
            continue;
        };
        let from_post = |u: &Unit| (u.x - post.0).hypot(u.z - post.1);
        match unit.target {
            Some(Target::Unit(id)) => {
                let chased = units.iter().find(|u| u.alive && u.id == id);
                if chased.is_none_or(|u| from_post(u) > GUARD_RANGE) {
                    units[i].target = None;
                    units[i].destination = post;
                }
            }
            Some(_) => {}
            None => {
                let near = units
                    .iter()
                    .filter(|u| {
                        u.alive
                            && from_post(u) <= GUARD_RANGE
                            && !u.hidden_from(unit.owner, teams)
                            && unit.can_attack(u, teams)
                    })
                    .min_by(|a, b| from_post(a).total_cmp(&from_post(b)));
                match near {
                    Some(enemy) => units[i].go_after(enemy.id),
                    None if !unit.is_moving() && from_post(&unit) > CELL_SIDE => {
                        units[i].destination = post;
                    }
                    None => {}
                }
            }
        }
    }
}

/// Starts upgrading the first of an owner's standing buildings of this role that can still be
/// upgraded and is not being. Returns whether one was started.
pub fn start_upgrade(units: &mut [Unit], owner: usize, role: Role) -> bool {
    let building = units
        .iter_mut()
        .find(|u| u.owner == owner && u.role == role && u.can_be_upgraded());
    building.is_some_and(|building| {
        building.upgrading = Some(role.upgrade_seconds(building.house));
        true
    })
}

/// Calls off the upgrade an owner's building of this role is having, giving back what was
/// paid for it. Returns whether there was one.
pub fn cancel_upgrade(units: &mut [Unit], owner: usize, role: Role, money: &mut i32) -> bool {
    let building = units
        .iter_mut()
        .find(|u| u.alive && u.owner == owner && u.role == role && u.upgrading.is_some());
    building.is_some_and(|building| {
        let left = building.upgrading.take().unwrap_or(0.0);
        *money += paid_of(role.upgrade_price(building.house), left);
        true
    })
}

/// Counts down every building's upgrade, paid for from each owner's `money`. Returns the
/// buildings whose upgrade is done, already counted on them.
pub fn work_on_upgrades(units: &mut [Unit], money: &mut [i32], dt: f32) -> Vec<usize> {
    let paces: Vec<f32> = (0..money.len()).map(|o| work_pace(units, o)).collect();
    let mut done = Vec::new();
    for (i, unit) in units.iter_mut().enumerate().filter(|(_, u)| u.alive) {
        let (Some(money), Some(left)) = (money.get_mut(unit.owner), unit.upgrading) else {
            continue;
        };
        let dt = dt * paces[unit.owner];
        let left = pay_as_it_goes(unit.role.upgrade_price(unit.house), left, dt, money);
        unit.upgrading = Some(left);
        if left <= 0.0 {
            unit.upgrading = None;
            unit.upgrades += 1;
            if unit.role == Role::Refinery {
                unit.popped = 0.0;
            }
            done.push(i);
        }
    }
    done
}

/// Counts down what every building is making, paid for from each owner's `money`. Returns the
/// buildings done with theirs.
pub fn work_on_making(
    units: &mut [Unit],
    money: &mut [i32],
    dt: f32,
    terms: &[BuildTerms],
) -> Vec<usize> {
    let paces: Vec<f32> = (0..money.len()).map(|o| work_pace(units, o)).collect();
    let mut done = Vec::new();
    for (i, unit) in units.iter_mut().enumerate().filter(|(_, u)| u.alive) {
        let Some(money) = money.get_mut(unit.owner) else {
            continue;
        };
        let dt = dt * paces[unit.owner];
        if let Some((role, left)) = &mut unit.making {
            let terms = terms.get(unit.owner).copied().unwrap_or(BuildTerms::NORMAL);
            *left = work_and_pay((*role, unit.house), *left, dt, money, terms);
            if *left <= 0.0 {
                done.push(i);
            }
        }
    }
    done
}

/// What an owner has still to pay for what their buildings are making and have waiting.
pub fn still_owed(units: &[Unit], owner: usize, terms: BuildTerms) -> i32 {
    units
        .iter()
        .filter(|u| u.alive && u.owner == owner)
        .map(|u| {
            let making = u.making.map_or(0, |(role, left)| {
                terms.cost_of(role, u.house) - paid_for(role, u.house, left, terms)
            });
            let waiting: i32 = u
                .queue
                .iter()
                .flatten()
                .map(|&role| terms.cost_of(role, u.house))
                .sum();
            making + waiting
        })
        .sum()
}

/// Lets a building's finished unit out. Returns the new unit's index, or nothing if there is no
/// room for it yet, in which case it stays finished and tries again.
pub fn finish_making(
    units: &mut Vec<Unit>,
    terrain: &Terrain,
    index: usize,
    id: u32,
) -> Option<usize> {
    let maker = units[index];
    let (role, _) = maker.making?;
    if !produce_at(units, terrain, role, &maker, id) {
        return None;
    }
    units[index].start_next();
    units[index].let_out = 0.0;
    Some(units.len() - 1)
}

/// Sets down a new unit of this role by a building, as one it had made: at its door, sent
/// on to its gathering point. Returns whether there was room for it.
pub fn deliver_at(
    units: &mut Vec<Unit>,
    terrain: &Terrain,
    role: Role,
    building: usize,
    id: u32,
) -> bool {
    let maker = units[building];
    let delivered = produce_at(units, terrain, role, &maker, id);
    if delivered {
        units[building].let_out = 0.0;
    }
    delivered
}

fn produce_at(units: &mut Vec<Unit>, terrain: &Terrain, role: Role, maker: &Unit, id: u32) -> bool {
    let owner = maker.owner;
    // Out along the grid, the way the building's door faces.
    let (out_x, out_z) = maker.facing.way_out();
    let out = maker.radius() + role.radius() + DOOR_MARGIN;
    let door = (maker.x + out_x * out, maker.z + out_z * out);
    let vehicle = role.kind() == UnitKind::Vehicle;
    let near = if vehicle {
        (door.0 + out_x * DRIVE_OUT, door.1 + out_z * DRIVE_OUT)
    } else {
        door
    };
    let taken = spots_taken(units, false);
    let on_the_ground = role.kind().going_on_the_ground();
    let Some(&spot) = find_slots(terrain, units, near, 1, &taken, on_the_ground).first() else {
        return false;
    };
    let side = (owner, maker.color);
    // Sent on to the gathering point if there is one, to a spot there of its own.
    let flying = role.kind().flies() && !role.lands();
    let gathers_at = maker.gathering.and_then(|point| {
        let taken = spots_taken(units, flying);
        let going = if flying { Going::Flying } else { on_the_ground };
        find_slots(terrain, units, point, 1, &taken, going)
            .first()
            .copied()
    });
    // A soldier with nowhere to go stands on the square by the door, those there before him
    // stepping a square aside for him.
    let at_door = (role.kind() == UnitKind::Infantry && gathers_at.is_none())
        .then(|| door_square(maker))
        .flatten()
        .filter(|&(x, z)| terrain.can_go(on_the_ground, x, z));
    let stepping = at_door.map_or_else(Vec::new, |square| make_way_at_door(units, maker, square));
    // With anyone else on it, who will not step aside, it takes the nearest free spot.
    let room = role.radius();
    let at_door = at_door.filter(|&(x, z)| {
        units
            .iter()
            .enumerate()
            .filter(|(i, u)| {
                u.alive && u.altitude <= 0.0 && !u.kind.is_building() && !stepping.contains(i)
            })
            .all(|(_, u)| (u.x - x).hypot(u.z - z) >= room + u.radius() - 0.04525)
    });
    let appears_at = match at_door {
        Some(square) => square,
        None if vehicle => door,
        None => spot,
    };
    place_unit(units, terrain, appears_at, role, role.weapon(), side, id);
    if let Some(new) = units.last_mut() {
        new.join_house(maker.house);
        if vehicle {
            new.heading = out_z.atan2(out_x);
        }
        if let Some(way) = gathers_at.or(vehicle.then_some(spot)) {
            new.destination = way;
        }
    }
    true
}

/// The middle of the square just out from the middle of a building's front, if it is one.
fn door_square(maker: &Unit) -> Option<(f32, f32)> {
    let plot = maker.plot()?;
    let (_, rows) = maker.role.plot_size(maker.house);
    let (out_x, out_z) = maker.facing.way_out();
    let (x, z) = plot.center();
    let out = (rows as f32 / 2.0 + 0.5) * CELL_SIDE;
    let (u, v) = world_to_grid(x + out_x * out, z + out_z * out);
    Some(grid_to_world(u.floor() + 0.5, v.floor() + 0.5))
}

/// Those of a building's owner standing idle on the square by its door step a square aside
/// along its front, and whoever stands idle where each steps steps aside with them. Says who
/// is stepping.
fn make_way_at_door(units: &mut [Unit], maker: &Unit, square: (f32, f32)) -> Vec<usize> {
    let (aside_x, aside_z) = maker.facing.turned((CELL_SIDE, 0.0));
    let idle_on = |units: &[Unit], (x, z): (f32, f32)| {
        units.iter().position(|u| {
            u.alive
                && u.owner == maker.owner
                && u.kind == UnitKind::Infantry
                && !u.is_moving()
                && u.target.is_none()
                && (u.x - x).abs() < CELL_SIDE / 2.0
                && (u.z - z).abs() < CELL_SIDE / 2.0
        })
    };
    let mut at = square;
    let mut stepping = Vec::new();
    while let Some(i) = idle_on(units, at).filter(|i| !stepping.contains(i)) {
        stepping.push(i);
        at = (at.0 + aside_x, at.1 + aside_z);
    }
    for &i in &stepping {
        let (x, z) = units[i].destination;
        units[i].destination = (x + aside_x, z + aside_z);
    }
    stepping
}

/// How many of a scripted construction yard's rows lie behind the point it is put at.
const YARD_ROWS_BEHIND: f32 = 3.0;

/// Puts a map's or a mission script's unit or building on the map for a side, and says its
/// id: a building where it is put, dug in if it is a construction yard, an MCV dug in; a unit
/// at the free spot nearest. A building's squares, as it faces, start at the point's across
/// and down, as `anchor` has it, or a construction yard a script digs in has the middle of
/// its fourth row from the back there; a unit looks the way it faces.
pub fn put(
    units: &mut Vec<Unit>,
    terrain: &Terrain,
    at: (f32, f32),
    (role, house): (Role, Faction),
    side: (usize, TeamColor),
    (dug_in, facing, anchor): (bool, Option<Facing>, Anchor),
    id: u32,
) -> Option<u32> {
    let kind = role.kind();
    let stands = kind.is_building() || dug_in;
    let spot = if stands && anchor == Anchor::Yard {
        // A construction yard a script digs in, an MCV, has the point in its middle across,
        // and on its fourth row from the back, its depth running ahead from there.
        let (cols, rows) = role.plot_size(house);
        let across = (cols / 2) as f32 - (cols - 1) as f32 / 2.0;
        let ahead = (rows - 1) as f32 / 2.0 - YARD_ROWS_BEHIND;
        let (dx, dz) = facing
            .unwrap_or_default()
            .turned((across * CELL_SIDE, ahead * CELL_SIDE));
        (at.0 + dx, at.1 + dz)
    } else if stands && anchor == Anchor::Nearest {
        let facing = facing.unwrap_or_default();
        free_plot_near(units, terrain, (role, house), facing, at)
            .unwrap_or_else(|| role.plot_facing(house, at, facing))
            .center()
    } else if stands {
        // Its squares as it faces, from the one the point is in across and down, or round it;
        // a building that would reach past the map's edge stands in from it.
        let plot = role.plot_facing(house, (0.0, 0.0), facing.unwrap_or_default());
        let (u, v) = world_to_grid(at.0, at.1);
        let (u, v) = match anchor {
            Anchor::Middle => (
                u.floor() - (plot.cols / 2) as f32,
                v.floor() - (plot.rows / 2) as f32,
            ),
            _ => (u.floor(), v.floor()),
        };
        let (cells_u, cells_v) = terrain.cells();
        let within = |at: f32, size: i32, cells: usize| {
            if matches!(role, Role::Prop(_)) {
                at
            } else {
                at.min(cells as f32 - size as f32).max(0.0)
            }
        };
        grid_to_world(
            within(u, plot.cols, cells_u) + plot.cols as f32 / 2.0,
            within(v, plot.rows, cells_v) + plot.rows as f32 / 2.0,
        )
    } else {
        let taken = spots_taken(units, kind.flies());
        *find_slots(terrain, units, at, 1, &taken, kind.going_on_the_ground()).first()?
    };
    place_unit(units, terrain, spot, role, role.weapon(), side, id);
    let unit = units.last_mut()?;
    unit.join_house(house);
    if let Some(facing) = facing {
        unit.facing = facing;
        let (x, z) = facing.way_out();
        unit.heading = z.atan2(x);
    }
    if dug_in {
        switch_deployed(unit);
    }
    Some(id)
}

/// Which of a building's squares the point it is put at is: as maps give them, the first
/// across and down of its squares as it faces; as scripts put them, the middle one, the next
/// past the middle where it has two, as the walls they put round them have it (a camp's gate
/// in the gap of its wall); or for a construction yard a script digs in, the middle of its
/// back row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Corner,
    Middle,
    Yard,
    /// The free squares nearest the point, for what a script brings in rather than puts.
    Nearest,
}

/// How many squares out from a point a building is looked for room for, ring by ring, and
/// how many squares it leaves between itself and the buildings around it.
const ROOM_RINGS: i32 = 16;
const BROUGHT_LANE: i32 = 2;

/// The free squares nearest a point that a building facing this way fits on, on rock if
/// there are such within `ROOM_RINGS`, else on any ground it can stand on there.
fn free_plot_near(
    units: &[Unit],
    terrain: &Terrain,
    (role, house): (Role, Faction),
    facing: Facing,
    (x, z): (f32, f32),
) -> Option<Plot> {
    let first = role.plot_facing(house, (x, z), facing);
    let away = |plot: &Plot| {
        let (cx, cz) = plot.center();
        (cx - x).hypot(cz - z)
    };
    let clear = |plot: Plot| {
        plot.cells().all(|(u, v)| {
            let (cx, cz) = grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
            terrain.can_walk(cx, cz)
                && units
                    .iter()
                    .filter(|unit| unit.alive)
                    .filter_map(Unit::plot)
                    .all(|theirs| !theirs.contains((u, v)))
        })
    };
    let nearest = |fits: &dyn Fn(Plot) -> bool| {
        (0..=ROOM_RINGS).find_map(|ring| {
            let around = (-ring..=ring).flat_map(|du| (-ring..=ring).map(move |dv| (du, dv)));
            around
                .filter(|&(du, dv)| du.abs() == ring || dv.abs() == ring)
                .map(|(du, dv)| Plot {
                    u: first.u + du,
                    v: first.v + dv,
                    ..first
                })
                .filter(|&plot| fits(plot))
                .min_by(|a, b| away(a).total_cmp(&away(b)))
        })
    };
    let roomy = |plot: Plot| leaves_lanes(units, plot, BROUGHT_LANE);
    nearest(&|plot| can_place_building(units, terrain, role, house, plot, facing) && roomy(plot))
        .or_else(|| nearest(&|plot| clear(plot) && roomy(plot)))
}

/// Sends a unit to its own free spot near a point, if there is one.
pub fn send_to_spot(units: &mut [Unit], index: usize, point: (f32, f32), terrain: &Terrain) {
    let flying = units[index].keeps_to_the_air();
    let taken = spots_taken(units, flying);
    let going = units[index].going_to_a_spot();
    if let Some(&spot) = find_slots(terrain, units, point, 1, &taken, going).first() {
        units[index].destination = spot;
    }
}

/// Paces these on the ground so that all come to where they are headed at once, the slowest
/// at its own speed: a side the script sends somewhere goes as one team (0x44efc0), closing
/// up on the way. Those there already, or flying, go at their own pace.
pub fn arrive_together(units: &mut [Unit], team: &[usize]) {
    for &i in team {
        units[i].pace = None;
    }
    let walking: Vec<usize> = team
        .iter()
        .copied()
        .filter(|&i| !units[i].keeps_to_the_air() && units[i].is_moving())
        .collect();
    let way = |unit: &Unit| (unit.destination.0 - unit.x).hypot(unit.destination.1 - unit.z);
    let longest = walking
        .iter()
        .map(|&i| way(&units[i]) / units[i].speed())
        .fold(0.0, f32::max);
    if longest <= 0.0 {
        return;
    }
    for i in walking {
        units[i].pace = Some(way(&units[i]) / longest);
    }
}

/// What each house starts a skirmish with, the first as many as the setup's `Units` of
/// these, by the rules' names: the original's lists at 0x5f02e0, 0x5f0308 and 0x5f0330 that
/// its `AddSkirmishGameStartingUnits` takes them from. Past its ten, ours goes round the list
/// again.
const SKIRMISH_UNITS: [(Faction, [&str; 10]); 3] = [
    (
        Faction::Atreides,
        [
            "ATMinotaurus",
            "ATKindjal",
            "ATKindjal",
            "ATTrike",
            "ATSniper",
            "ATInfantry",
            "ATMongoose",
            "ATKindjal",
            "ATMongoose",
            "ATSniper",
        ],
    ),
    (
        Faction::Ordos,
        [
            "ORKobra",
            "ORAATrooper",
            "ORAATrooper",
            "ORDustScout",
            "ORMortar",
            "ORChemical",
            "ORLaserTank",
            "ORAATrooper",
            "ORLaserTank",
            "ORMortar",
        ],
    ),
    (
        Faction::Harkonnen,
        [
            "HKMissile",
            "HKTrooper",
            "HKTrooper",
            "HKBuzzsaw",
            "HKFlamer",
            "HKLightInf",
            "HKAssault",
            "HKTrooper",
            "HKAssault",
            "HKFlamer",
        ],
    ),
];
/// How far past its start a side's starting units are put down, along z, and how much
/// further each at random, short of: 4 squares, and 2 more (0x481217).
const SKIRMISH_UNITS_OUT: f32 = 128.0;
const SKIRMISH_UNITS_SPREAD: u32 = 64;

/// The first `count` of the units a house starts a skirmish with.
pub fn skirmish_units(house: Faction, count: usize) -> Vec<(Role, Faction)> {
    SKIRMISH_UNITS
        .iter()
        .find(|&&(of, _)| of == house)
        .map_or(&[][..], |(_, names)| &names[..])
        .iter()
        .cycle()
        .take(count)
        .filter_map(|&name| Role::named(name))
        .collect()
}

/// Where a side's starting unit is put down, near its start: 4 squares on along z and up to 2
/// more at random, on the nearest free spot (0x481217).
pub fn skirmish_unit_spot((x, z): (f32, f32), random: &mut u32) -> (f32, f32) {
    let more = (next_random(random) * SKIRMISH_UNITS_SPREAD as f32).floor();
    (x, z + SKIRMISH_UNITS_OUT + more)
}

/// A place someone stands or is headed, and how wide they are about it.
type Taken = ((f32, f32), f32);

/// Where a new unit must not go: where everyone in its layer stands or is headed. Buildings
/// keep it off their squares themselves.
fn spots_taken(units: &[Unit], flying: bool) -> Vec<Taken> {
    units
        .iter()
        .filter(|u| u.alive && u.keeps_to_the_air() == flying && !u.kind.is_building())
        .flat_map(|u| [((u.x, u.z), u.radius()), (u.destination, u.radius())])
        .collect()
}

/// Whether the squares of an MCV of this house deployed here lie all on rock: nothing is built
/// on the sand.
fn footprint_is_rock(terrain: &Terrain, house: Faction, at: (f32, f32)) -> bool {
    Role::Mcv.plot_at(house, at).cells().all(|(u, v)| {
        let (x, z) = grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
        terrain.can_walk(x, z) && terrain.is_rock(x, z)
    })
}

/// Whether it could deploy where it stands: an MCV only on rock, as a building.
pub fn can_deploy_here(unit: &Unit, terrain: &Terrain) -> bool {
    match unit.role {
        _ if unit.deployed => true,
        Role::Mcv => footprint_is_rock(terrain, unit.house, (unit.x, unit.z)),
        // A Fedaykin's thumper only on sand, his rules' `SpecialGround`.
        Role::FrAdvFremen => terrain.ground_at(unit.x, unit.z) == Ground::Sand,
        _ => true,
    }
}

/// The nearest place around a point where an MCV of this house could deploy, ring by ring,
/// clear of what stands there already for good.
pub fn deploy_spot_near(
    units: &[Unit],
    terrain: &Terrain,
    house: Faction,
    (x, z): (f32, f32),
) -> Option<(f32, f32)> {
    // As far as its squares reach from their middle, along their longer side.
    let (cols, rows) = Role::Mcv.plot_size(house);
    let reach = cols.max(rows) as f32 * CELL_SIDE / 2.0;
    let clear = |(x, z): (f32, f32)| {
        units.iter().all(|u| {
            !(u.alive && (u.kind.is_building() || u.deployed))
                || (u.x - x).hypot(u.z - z) > u.radius() + reach
        })
    };
    (0..=DEPLOY_SEARCH_RINGS).find_map(|ring| {
        let reach = ring as f32 * DEPLOY_SEARCH_STEP;
        let tries = (6 * ring).max(1);
        (0..tries).find_map(|n| {
            let angle = n as f32 / tries as f32 * TAU;
            let at = (x + reach * angle.cos(), z + reach * angle.sin());
            (footprint_is_rock(terrain, house, at) && clear(at)).then_some(at)
        })
    })
}

/// Whether a building could stand on this grid square: on rock, clear of other buildings'
/// squares and the room they keep clear in front, and of everyone on the ground.
pub fn cell_is_free(units: &[Unit], terrain: &Terrain, (u, v): (i32, i32)) -> bool {
    let (x, z) = grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
    let on_land = terrain.can_walk(x, z) && terrain.is_rock(x, z);
    on_land
        && units
            .iter()
            .filter(|unit| unit.alive && unit.altitude <= 0.0)
            .all(|unit| match unit.plot() {
                // What a building keeps clear lies in front of it, no more rows out than its
                // `Occupy` has.
                Some(plot) => {
                    let cell = Plot {
                        u,
                        v,
                        cols: 1,
                        rows: 1,
                    };
                    !plot.contains((u, v))
                        && (plot.gap_to(cell) >= MOST_OCCUPY_ROWS
                            || !unit.squares_kept_clear().any(|cell| cell == (u, v)))
                }
                None => (unit.x - x).hypot(unit.z - z) > unit.radius() + CELL_SIDE / 2.0,
            })
}

/// Whether a new building of this house could go up on this plot, looking this way: all the
/// squares its plan has being free.
pub fn can_place_building(
    units: &[Unit],
    terrain: &Terrain,
    role: Role,
    house: Faction,
    plot: Plot,
    facing: Facing,
) -> bool {
    role.plan_squares(house, plot, facing)
        .all(|cell| cell_is_free(units, terrain, cell))
}

/// Whether these squares are close enough to one of this owner's buildings to build on.
pub fn is_near_building_of(units: &[Unit], plot: Plot, owner: usize) -> bool {
    units
        .iter()
        .filter(|u| u.alive && u.owner == owner)
        .filter_map(Unit::plot)
        .any(|theirs| plot.gap_to(theirs) <= BUILD_REACH)
}

/// The original's pieces of wall, by how a square of it joins the walls beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallPiece {
    /// Joined to none.
    Single,
    /// Joined on one side.
    End,
    /// Joined on two opposite sides.
    Middle,
    /// Joined on two sides at a right angle.
    Corner,
    /// Joined on three sides.
    TJoin,
    /// Joined on all four.
    Cross,
}

impl WallPiece {
    /// The piece for a square joined on these sides, towards +x, +z, -x and -z, and how many
    /// quarter turns from +x towards +z the piece is turned: as it is made, an end joins
    /// towards +x, a middle towards ±x, a corner towards +x and +z, and a T towards ±x and +z.
    pub fn of(joins: [bool; 4]) -> (WallPiece, usize) {
        const MADE: [(WallPiece, [bool; 4]); 6] = [
            (WallPiece::Single, [false; 4]),
            (WallPiece::End, [true, false, false, false]),
            (WallPiece::Middle, [true, false, true, false]),
            (WallPiece::Corner, [true, true, false, false]),
            (WallPiece::TJoin, [true, true, true, false]),
            (WallPiece::Cross, [true; 4]),
        ];
        MADE.iter()
            .find_map(|&(piece, made)| {
                (0..4)
                    .find(|&turns| (0..4).all(|side| made[side] == joins[(side + turns) % 4]))
                    .map(|turns| (piece, turns))
            })
            .unwrap_or((WallPiece::Single, 0))
    }
}

/// Sets which sides each square of wall is joined on, by its owner's walls beside it.
pub fn join_walls(units: &mut [Unit]) {
    const SIDES: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    let square = |unit: &Unit| unit.plot().map(|plot| (plot.u, plot.v));
    let walls: std::collections::HashSet<(usize, (i32, i32))> = units
        .iter()
        .filter(|u| u.alive && u.role == Role::Wall)
        .filter_map(|u| Some((u.owner, square(u)?)))
        .collect();
    for unit in units.iter_mut().filter(|u| u.role == Role::Wall) {
        if let Some((u, v)) = square(unit) {
            unit.wall_joins = SIDES.map(|(du, dv)| walls.contains(&(unit.owner, (u + du, v + dv))));
        }
    }
}

/// How far beyond the box round its two ends a wall's way may go round what is in the way, in
/// grid squares.
const WALL_DETOUR: i32 = 12;

/// The squares a wall runs along from one square to another, one after another, both ends
/// among them: as short as it can be over squares `can` takes, and of those, as straight,
/// turning as few times as it can. `None` if it cannot get there.
pub fn wall_route(
    from: (i32, i32),
    to: (i32, i32),
    can: impl Fn((i32, i32)) -> bool,
) -> Option<Vec<(i32, i32)>> {
    const WAYS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    if !can(from) || !can(to) {
        return None;
    }
    let low = (
        from.0.min(to.0) - WALL_DETOUR,
        from.1.min(to.1) - WALL_DETOUR,
    );
    let high = (
        from.0.max(to.0) + WALL_DETOUR,
        from.1.max(to.1) + WALL_DETOUR,
    );
    let (width, height) = (high.0 - low.0 + 1, high.1 - low.1 + 1);
    let index =
        |(u, v): (i32, i32), way: usize| (((v - low.1) * width + (u - low.0)) * 4) as usize + way;
    // For each square and the way it was come into: its cost, squares then turns, and whence.
    let mut best = vec![(u32::MAX, u32::MAX); (width * height * 4) as usize];
    let mut came = vec![usize::MAX; best.len()];
    let mut open = std::collections::BinaryHeap::new();
    for way in 0..WAYS.len() {
        best[index(from, way)] = (0, 0);
        open.push(std::cmp::Reverse(((0, 0), from, way)));
    }
    let mut end = None;
    while let Some(std::cmp::Reverse((cost, at, way))) = open.pop() {
        if cost > best[index(at, way)] {
            continue;
        }
        if at == to {
            end = Some(index(at, way));
            break;
        }
        for (next_way, (du, dv)) in WAYS.iter().enumerate() {
            let next = (at.0 + du, at.1 + dv);
            if next.0 < low.0 || next.1 < low.1 || next.0 > high.0 || next.1 > high.1 || !can(next)
            {
                continue;
            }
            let turns = cost.1 + u32::from(next_way != way && at != from);
            let next_cost = (cost.0 + 1, turns);
            let i = index(next, next_way);
            if next_cost < best[i] {
                best[i] = next_cost;
                came[i] = index(at, way);
                open.push(std::cmp::Reverse((next_cost, next, next_way)));
            }
        }
    }
    let mut at = end?;
    let square = |i: usize| {
        let cell = (i / 4) as i32;
        (low.0 + cell % width, low.1 + cell / width)
    };
    let mut route = vec![square(at)];
    while came[at] != usize::MAX {
        at = came[at];
        route.push(square(at));
    }
    route.reverse();
    Some(route)
}

/// Whether these squares leave at least this many empty squares between them and every other
/// building, for what drives about a base to get through.
pub fn leaves_lanes(units: &[Unit], plot: Plot, lane: i32) -> bool {
    units
        .iter()
        .filter(|u| u.alive)
        .filter_map(Unit::plot)
        .all(|theirs| plot.gap_to(theirs) >= lane)
}

/// How much of the way to lying along the ground under it a machine comes each second.
const LEAN_RATE: f32 = 8.0;
/// The most a machine leans, in radians, so that it does not stand up against a cliff.
const MOST_LEAN: f32 = 0.5;

/// How a unit would lie along the ground under it: a machine on the ground with its nose up as
/// much higher the ground is under its front than its back, and its right side down as much
/// lower it is there than on its left. Anything else stays upright.
fn lean_on(terrain: &Terrain, unit: &Unit) -> [f32; 2] {
    if unit.kind != UnitKind::Vehicle || unit.altitude > 0.0 {
        return [0.0; 2];
    }
    let [along, _, across] = unit.role.original_size(unit.house);
    let (sin, cos) = unit.heading.sin_cos();
    let ground = |ahead: f32, side: f32| {
        terrain.height_at(
            unit.x + cos * ahead - sin * side,
            unit.z + sin * ahead + cos * side,
        )
    };
    let (front, back) = (ground(along / 2.0, 0.0), ground(-along / 2.0, 0.0));
    let (right, left) = (ground(0.0, across / 2.0), ground(0.0, -across / 2.0));
    [
        (front - back).atan2(along).clamp(-MOST_LEAN, MOST_LEAN),
        (left - right).atan2(across).clamp(-MOST_LEAN, MOST_LEAN),
    ]
}

/// Brings a unit's lean nearer to how the ground under it lies, as it goes over it.
fn settle_lean(unit: &mut Unit, terrain: &Terrain, dt: f32) {
    let wanted = lean_on(terrain, unit);
    let share = (LEAN_RATE * dt).min(1.0);
    for (lean, wanted) in unit.lean.iter_mut().zip(wanted) {
        *lean += (wanted - *lean) * share;
    }
}

/// The letters the original's rules put before the names of a house's units.
pub fn house_letters(house: Faction) -> &'static str {
    match house {
        Faction::Atreides => "AT",
        Faction::Harkonnen => "HK",
        Faction::Ordos => "OR",
    }
}

/// A new building that has not been put anywhere yet.
pub fn new_building(
    terrain: &Terrain,
    at: (f32, f32),
    role: Role,
    side: (usize, TeamColor),
    id: u32,
) -> Unit {
    let mut built = Vec::with_capacity(1);
    place_unit(&mut built, terrain, at, role, role.weapon(), side, id);
    built[0]
}

/// How far behind a group's middle the windtraps of its base stand.
#[cfg(test)]
const WINDTRAPS_BEHIND: f32 = BUILDINGS_BEHIND + 260.0;

/// How far behind a group's middle the starport of its base stands.
#[cfg(test)]
const STARPORT_BEHIND: f32 = WINDTRAPS_BEHIND + 280.0;

/// Puts up an owner's three buildings in a row behind a group's middle, a windtrap behind
/// each and a starport behind those, all of them upgraded as far as they go.
#[cfg(test)]
fn place_base(
    units: &mut Vec<Unit>,
    terrain: &Terrain,
    center: (f32, f32),
    behind: (f32, f32),
    side: (usize, TeamColor),
) {
    let (across_x, across_z) = (-behind.1, behind.0);
    for (role, along) in [
        (Role::Hanger, -BUILDING_SPREAD),
        (Role::Factory, 0.0),
        (Role::Barracks, BUILDING_SPREAD),
    ] {
        let at = (
            center.0 + behind.0 * BUILDINGS_BEHIND + across_x * along,
            center.1 + behind.1 * BUILDINGS_BEHIND + across_z * along,
        );
        place_building(units, terrain, at, role, side);
        // Behind each, a windtrap: enough power for all of it.
        let trap = (
            center.0 + behind.0 * WINDTRAPS_BEHIND + across_x * along,
            center.1 + behind.1 * WINDTRAPS_BEHIND + across_z * along,
        );
        place_building(units, terrain, trap, Role::Windtrap, side);
    }
    let pad = (
        center.0 - behind.0 * PAD_AHEAD + across_x * PAD_ALONG,
        center.1 - behind.1 * PAD_AHEAD + across_z * PAD_ALONG,
    );
    place_building(units, terrain, pad, Role::Helipad, side);
    // The MCV stands deployed at the other end of the row: it is what makes this a base.
    let mcv = (
        center.0 + across_x * MCV_ALONG,
        center.1 + across_z * MCV_ALONG,
    );
    place_building(units, terrain, mcv, Role::Mcv, side);
    if let Some(mcv) = units.last_mut() {
        switch_deployed(mcv);
    }
    // Behind the windtraps, a starport, with one more windtrap for it.
    for (role, along) in [
        (Role::Starport, 0.0),
        (Role::Windtrap, BUILDING_SPREAD * 1.6),
    ] {
        let at = (
            center.0 + behind.0 * STARPORT_BEHIND + across_x * along,
            center.1 + behind.1 * STARPORT_BEHIND + across_z * along,
        );
        place_building(units, terrain, at, role, side);
    }
    for building in units.iter_mut().filter(|u| u.owner == side.0) {
        building.upgrades = building.role.most_upgrades();
    }
}

/// Deploys every selected unit that can, or packs it up again, and selected APCs let out
/// everyone they have on board. Returns whether an MCV could not deploy where it stands.
pub fn toggle_deploy(units: &mut Vec<Unit>, terrain: &Terrain) -> bool {
    let mut refused = false;
    for unit in units.iter_mut().filter(|u| {
        u.selected && u.role.can_deploy() && u.teleport == Teleport::Ready && !u.is_replica()
    }) {
        if can_deploy_here(unit, terrain) {
            start_deploying(unit);
        } else {
            refused = true;
        }
    }
    for apc in 0..units.len() {
        if units[apc].selected && units[apc].role.carries_infantry() && !units[apc].is_replica() {
            unload(units, terrain, apc);
        }
    }
    refused
}

/// Lets everyone on board an APC out onto free spots around it, as far as there is room.
pub fn unload(units: &mut Vec<Unit>, terrain: &Terrain, apc: usize) {
    let carrier = units[apc];
    for (seat, passenger) in carrier.passengers.iter().enumerate() {
        let Some(passenger) = passenger else {
            continue;
        };
        let taken = spots_taken(units, false);
        let out = passenger.role.kind().going_on_the_ground();
        let Some(&spot) =
            find_slots(terrain, units, (carrier.x, carrier.z), 1, &taken, out).first()
        else {
            return;
        };
        let side = (carrier.owner, carrier.color);
        let role = passenger.role;
        place_unit(
            units,
            terrain,
            spot,
            role,
            role.weapon(),
            side,
            passenger.id,
        );
        if let Some(out) = units.last_mut() {
            out.health = passenger.health;
            out.experience = passenger.experience;
            out.house = passenger.house;
            out.heading = carrier.heading;
        }
        units[apc].passengers[seat] = None;
    }
}

/// Sends the selected machines that load at landing pads to this one: the nearest of them lands
/// on it, unless another machine has it already, and the rest wait beside it.
pub fn order_land(units: &mut [Unit], pad: usize) {
    let pad_unit = units[pad];
    let pad = pad_unit.as_pad();
    let mut taken = units
        .iter()
        .any(|u| u.alive && !u.selected && u.pad.is_some_and(|used| used.id == pad.id));
    let away = |u: &Unit| (u.x - pad.x).hypot(u.z - pad.z);
    let mut chosen: Vec<usize> = (0..units.len())
        .filter(|&i| {
            let u = &units[i];
            u.alive && u.selected && u.owner == pad_unit.owner && u.role.lands()
        })
        .collect();
    chosen.sort_by(|&a, &b| away(&units[a]).total_cmp(&away(&units[b])));
    for i in chosen {
        let unit = &mut units[i];
        unit.target = None;
        if taken {
            unit.pad = None;
            unit.destination = beside_pad(pad, unit.id);
        } else {
            unit.pad = Some(pad);
            unit.destination = (pad.x, pad.z);
            taken = true;
        }
        unit.reset_progress();
    }
}

/// Switches one Kindjal infantry between its pistol and, standing still, its cannon.
/// Sends the selected yards that are told nothing else somewhere: each folds up into an MCV
/// and then drives there.
pub fn pack_up_and_go(units: &mut [Unit], to: (f32, f32)) {
    for unit in units.iter_mut().filter(|u| {
        u.selected && u.alive && u.role == Role::Mcv && u.deployed && !u.yard_is_changing()
    }) {
        start_deploying(unit);
        unit.packing_for = Some(to);
    }
}

/// Tells a unit to deploy or pack up: an MCV turns and takes its time about deploying, and
/// its yard about packing up; a projector turns first, and all else is done at once.
pub fn start_deploying(unit: &mut Unit) {
    match (unit.role, unit.deployed, unit.deployment) {
        (Role::Mcv | Role::IxProjector, false, Deployment::Idle) => {
            unit.deployment = Deployment::Turning;
        }
        (Role::Mcv, false, _) => {}
        // Its yard folds back up first, and builds nothing meanwhile.
        (Role::Mcv, true, Deployment::Idle) => {
            unit.deployment = Deployment::Packing;
            unit.constructing = YARD_ASSEMBLES;
        }
        (Role::Mcv, true, _) => {}
        _ => switch_deployed(unit),
    }
}

pub fn switch_deployed(unit: &mut Unit) {
    unit.deployed = !unit.deployed;
    // A Fedaykin's thumper calls a worm while it is down.
    if unit.role == Role::FrAdvFremen {
        unit.worm_ride = if unit.deployed {
            WormRide::Thumping {
                left: thumping_seconds(unit),
                signed: false,
            }
        } else {
            WormRide::Off
        };
    }
    unit.destination = (unit.x, unit.z);
    if unit.role == Role::Mcv {
        // Deployed, it is a building in every way, until it packs up again.
        unit.kind = if unit.deployed {
            UnitKind::Building
        } else {
            UnitKind::Vehicle
        };
        unit.heavy = !unit.deployed;
        unit.target = None;
        return;
    }
    unit.weapon = match (unit.role, unit.deployed) {
        (Role::AtKindjal, true) => WeaponKind::Cannon,
        (Role::OrMortar, true) => WeaponKind::Mortar,
        (Role::OrKobra, true) => WeaponKind::Siege,
        (Role::OrKobra, false) => WeaponKind::Cannon,
        (Role::OrSaboteur | Role::HkDevastator | Role::OrEits | Role::IxInfiltrator, _) => {
            WeaponKind::Unarmed
        }
        // His thumper down, his gun is off, as `TurretDisableIfUnitDeployed` has it.
        (Role::FrAdvFremen, true) => WeaponKind::Unarmed,
        (Role::FrAdvFremen, false) => WeaponKind::Sonic,
        // Its gun is off while its portal is open, as `TurretDisableIfUnitDeployed` has it.
        (Role::GuNiabTank, true) => WeaponKind::Unarmed,
        (Role::GuNiabTank, false) => WeaponKind::Bullet,
        // Deployed, it projects instead, its `IXProjectorTurretGun` held as GAME.EXE's
        // `CanFire` holds it.
        (Role::IxProjector, true) => WeaponKind::Unarmed,
        (Role::IxProjector, false) => WeaponKind::Bullet,
        _ => WeaponKind::Pistol,
    };
    unit.destination = (unit.x, unit.z);
}

/// Which of a map's `places` for bases each side starts on, the player's first, all picked at
/// random. Sides past the places there are get none.
pub fn start_slots(sides: usize, places: usize, random: &mut u32) -> Vec<usize> {
    let mut slots: Vec<usize> = (0..places).collect();
    for i in (1..slots.len()).rev() {
        let j = (next_random(random) * (i + 1) as f32) as usize % (i + 1);
        slots.swap(i, j);
    }
    slots.truncate(sides);
    slots
}

/// Each side starts with nothing but its MCV, packed up and ready to drive, on a place for a
/// base. `colors` holds the player's, then the opponents'.
pub fn spawn(terrain: &Terrain, colors: &[TeamColor], random: &mut u32) -> Vec<Unit> {
    let mut units = Vec::new();
    let spots = terrain.starts();
    let slots = start_slots(colors.len(), spots.len(), random);
    for (owner, (&color, slot)) in colors.iter().zip(slots).enumerate() {
        let id = units.len() as u32;
        place_unit(
            &mut units,
            terrain,
            spots[slot],
            Role::Mcv,
            WeaponKind::Unarmed,
            (owner, color),
            id,
        );
    }
    units
}

/// A battle well under way, for tests: the player gets a block between two towers at the map's
/// middle and another block on a place for a base, a long scroll away. Each opponent gets
/// one block between two towers, on the others. `colors` holds the player's, then the opponents'.
#[cfg(test)]
pub fn spawn_bases(terrain: &Terrain, colors: &[TeamColor]) -> Vec<Unit> {
    let mut units = Vec::new();
    let player = (0, colors[0]);
    use crate::battlefield::world_at_across_and_down;
    let add = |(x, z): (f32, f32), (dx, dz): (f32, f32)| (x + dx, z + dz);
    let (right, bottom) = terrain.extent();
    let middle = (right / 2.0, bottom / 2.0);
    let spots = terrain.starts();
    let second_group = spots[SECOND_GROUP_SPOT];
    let opposing = (0..spots.len()).filter(|&spot| spot != SECOND_GROUP_SPOT);
    spawn_group(&mut units, terrain, middle, (4, ROWS_WITH_AIRCRAFT), player);
    place_building(
        &mut units,
        terrain,
        add(middle, world_at_across_and_down(PLAYER_TOWER_OFFSET, 0.0)),
        Role::AtRocketTurret,
        player,
    );
    place_building(
        &mut units,
        terrain,
        add(middle, world_at_across_and_down(-PLAYER_TOWER_OFFSET, 0.0)),
        Role::HkFlameTurret,
        player,
    );
    place_base(
        &mut units,
        terrain,
        middle,
        world_at_across_and_down(0.0, 1.0),
        player,
    );
    spawn_group(&mut units, terrain, second_group, (4, 2), player);
    for ((i, &color), spot) in colors[1..].iter().enumerate().zip(opposing) {
        let center = spots[spot];
        let (to_x, to_z) = (middle.0 - center.0, middle.1 - center.1);
        let far = to_x.hypot(to_z);
        let (sin, cos) = (-to_x / far, to_z / far);
        spawn_group(&mut units, terrain, center, (3, 2), (i + 1, color));
        let tower = (
            center.0 + OPPONENT_TOWER_OFFSET * cos,
            center.1 + OPPONENT_TOWER_OFFSET * sin,
        );
        place_building(
            &mut units,
            terrain,
            tower,
            Role::AtRocketTurret,
            (i + 1, color),
        );
        let flame = (
            center.0 - OPPONENT_TOWER_OFFSET * cos,
            center.1 - OPPONENT_TOWER_OFFSET * sin,
        );
        place_building(
            &mut units,
            terrain,
            flame,
            Role::HkFlameTurret,
            (i + 1, color),
        );
        // On the side towards the middle of the map, where the ring leaves the most room.
        place_base(&mut units, terrain, center, (-sin, cos), (i + 1, color));
        // Above the block: something for the player's anti-air to go after.
        for (role, side) in [(Role::AdvCarryall, -SPACING), (Role::AtAdp, SPACING)] {
            let at = (center.0 + side * cos, center.1 + side * sin);
            let id = units.len() as u32;
            place_unit(
                &mut units,
                terrain,
                at,
                role,
                role.weapon(),
                (i + 1, color),
                id,
            );
        }
    }
    units
}

/// How wide a spot is about its middle for what goes this way: a square across for soldiers
/// and two for machines, as the rules' `Size` of each, and room for a carryall in the air.
fn slot_radius(going: Going) -> f32 {
    match going {
        Going::Flying => AIR_SLOT_SPACING / 2.0,
        Going::OnFoot => CELL_SIDE / 2.0,
        _ => CELL_SIDE,
    }
}

/// Up to `count` free spots near a point, nearest first, each far enough from the others
/// and from every point in `taken`. Spots on the ground must be walkable the way they go, so a
/// click on water finds the nearest land, and leave a machine room clear of the buildings'
/// solid squares and of their decks and pads, which are no place to be left standing. Spots in
/// the air only have to be on the map.
fn find_slots(
    terrain: &Terrain,
    units: &[Unit],
    target: (f32, f32),
    count: usize,
    taken: &[Taken],
    going: Going,
) -> Vec<(f32, f32)> {
    let flying = going == Going::Flying;
    // Sent into a mountain or a pit, they go to the edge of it.
    let target = terrain.nearest_walkable(going, target).unwrap_or(target);
    let room = slot_radius(going);
    let spacing = room * 2.0;
    let mut offsets = Vec::new();
    for j in -SLOT_SEARCH_RINGS..=SLOT_SEARCH_RINGS {
        for i in -SLOT_SEARCH_RINGS..=SLOT_SEARCH_RINGS {
            offsets.push((i as f32 * spacing, j as f32 * spacing));
        }
    }
    offsets.sort_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
    let is_free = |spot: (f32, f32)| {
        taken
            .iter()
            .all(|&((x, z), r)| (x - spot.0).hypot(z - spot.1) >= room + r - 0.04525)
    };
    let mut slots: Vec<(f32, f32)> = Vec::with_capacity(count);
    for (dx, dz) in offsets {
        if slots.len() == count {
            break;
        }
        let spot = (target.0 + dx, target.1 + dz);
        let off_buildings = || {
            flying
                || units
                    .iter()
                    .filter(|u| u.alive && u.kind.is_building())
                    .filter(|u| u.plot().is_some_and(|plot| plot.distance_from(spot) < room))
                    .all(|u| {
                        u.nearest_marked(b"bdp", spot)
                            .is_none_or(|(_, away)| away >= room)
                    })
        };
        if terrain.can_go(going, spot.0, spot.1)
            && terrain.joins(going, target, spot)
            && is_free(spot)
            && slots
                .iter()
                .all(|s| (s.0 - spot.0).hypot(s.1 - spot.1) >= spacing - 0.04525)
            && off_buildings()
        {
            slots.push(spot);
        }
    }
    slots
}

/// Sends every selected unit to its own reserved spot near a point. Friendly destinations stay
/// reserved. Enemies' only do if nobody heavy was sent: heavy units may aim right at them.
/// The air and the ground reserve their spots separately, since they cannot get in each
/// other's way. What lands needs a spot on the ground.
pub fn order_move(units: &mut [Unit], target: (f32, f32), terrain: &Terrain, teams: &Relations) {
    teleport_selected(units, target);
    for flying in [false, true] {
        order_layer(units, target, terrain, teams, flying);
    }
    // A tower cannot go anywhere, but it does give up what it was told to fire on.
    for tower in units
        .iter_mut()
        .filter(|u| u.selected && u.kind == UnitKind::Tower)
    {
        tower.target = None;
    }
}

fn order_layer(
    units: &mut [Unit],
    target: (f32, f32),
    terrain: &Terrain,
    teams: &Relations,
    flying: bool,
) {
    let in_layer = |u: &Unit| u.keeps_to_the_air() == flying;
    let any_heavy = units.iter().any(|u| in_layer(u) && u.selected && u.heavy);
    let taken: Vec<Taken> = units
        .iter()
        .filter(|u| {
            let can_be_run_over = any_heavy && are_enemies(teams, 0, u.owner);
            in_layer(u) && !u.selected && u.alive && !u.kind.is_building() && !can_be_run_over
        })
        .map(|u| (u.destination, u.radius()))
        .collect();
    // Deployed units are dug in and stay put.
    let mut chosen: Vec<usize> = (0..units.len())
        .filter(|&i| {
            let unit = &units[i];
            in_layer(unit)
                && unit.selected
                && !unit.deployed
                && !unit.kind.is_building()
                && unit.role.goes_where_told()
        })
        .collect();
    // On foot only if all of them are: the stairs are no place to send a tank to.
    let going = if flying {
        Going::Flying
    } else if chosen.iter().all(|&i| units[i].kind == UnitKind::Infantry) {
        Going::OnFoot
    } else if chosen.iter().any(|&i| units[i].role == Role::WormRider) {
        // A worm is kept to the sand, and those with it are sent there too.
        Going::Burrowing
    } else {
        Going::Driving
    };
    let mut slots = find_slots(terrain, units, target, chosen.len(), &taken, going);
    // Farthest first, so that those with the longest walk are not left the leftover spots.
    let distance = |unit: &Unit, spot: (f32, f32)| (unit.x - spot.0).hypot(unit.z - spot.1);
    chosen.sort_by(|&a, &b| distance(&units[b], target).total_cmp(&distance(&units[a], target)));
    for i in chosen {
        let nearest = (0..slots.len()).min_by(|&a, &b| {
            distance(&units[i], slots[a]).total_cmp(&distance(&units[i], slots[b]))
        });
        let Some(nearest) = nearest else { return };
        units[i].destination = slots.swap_remove(nearest);
        units[i].target = None;
        units[i].pace = None;
        units[i].boarding = None;
        // Sent somewhere, it sits down there.
        units[i].on_mission = false;
        units[i].unloading = units[i].carrying;
        // A harvester gives up its pad, and harvests there if it is sand.
        units[i].harvest = Harvest::Idle;
        units[i].reset_progress();
    }
}

/// Has the selected carryalls keep hold of what they carry where they were just sent, rather
/// than put it down there.
pub fn keep_hold(units: &mut [Unit]) {
    for unit in units.iter_mut().filter(|u| u.selected && u.carrying) {
        unit.unloading = false;
    }
}

/// Marches the selected on the ground there together. Each keeps its place in the group, or
/// the nearest free spot to it, the one in the middle going first so that it gets its own, and
/// all go at the pace of the slowest. What flies is sent there as by `order_move`.
pub fn order_march(units: &mut [Unit], target: (f32, f32), terrain: &Terrain, teams: &Relations) {
    order_move(units, target, terrain, teams);
    let marching: Vec<usize> = (0..units.len())
        .filter(|&i| {
            let unit = &units[i];
            unit.selected
                && !unit.keeps_to_the_air()
                && !unit.deployed
                && !unit.kind.is_building()
                && unit.role.goes_where_told()
        })
        .collect();
    if marching.is_empty() {
        return;
    }
    let count = marching.len() as f32;
    let middle = marching.iter().fold((0.0, 0.0), |(x, z), &i| {
        (x + units[i].x / count, z + units[i].z / count)
    });
    let pace = marching
        .iter()
        .map(|&i| units[i].speed())
        .fold(f32::INFINITY, f32::min);
    let mut taken: Vec<Taken> = units
        .iter()
        .filter(|u| u.alive && !u.keeps_to_the_air() && !u.selected && !u.kind.is_building())
        .map(|u| (u.destination, u.radius()))
        .collect();
    let others = taken.clone();
    let mut by_middle = marching;
    let from_middle = |unit: &Unit| (unit.x - middle.0).hypot(unit.z - middle.1);
    by_middle.sort_by(|&a, &b| from_middle(&units[a]).total_cmp(&from_middle(&units[b])));
    for i in by_middle {
        let place = (
            target.0 + units[i].x - middle.0,
            target.1 + units[i].z - middle.1,
        );
        // Its own place in the group if that is free of the rest, however near it is to the
        // others marching; or else the nearest free spot to it.
        let going = units[i].going_to_a_spot();
        let room = slot_radius(going);
        let free = terrain.can_go(going, place.0, place.1)
            && others
                .iter()
                .all(|&((x, z), r)| (x - place.0).hypot(z - place.1) >= room + r - 0.04525);
        let spot = if free {
            place
        } else {
            let Some(&spot) = find_slots(terrain, units, place, 1, &taken, going).first() else {
                continue;
            };
            spot
        };
        taken.push((spot, room));
        units[i].destination = spot;
        units[i].pace = Some(pace);
    }
}

/// Stops the selected right where they are, giving up where they were going and what they were
/// going after, so that they only fight back at what comes for them.
/// How near an entrance a unit leaving the map must come to go off it.
const EXIT_REACH: f32 = 3.0 * CELL_SIDE;

/// Of a map's entrances, the one nearest a place.
pub fn nearest_exit(entrances: &[(f32, f32)], (x, z): (f32, f32)) -> Option<(f32, f32)> {
    let far = |&(ex, ez): &(f32, f32)| (ex - x).hypot(ez - z);
    entrances
        .iter()
        .copied()
        .min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// Whether a unit leaving the map has come to an entrance, near enough to go off it.
pub fn at_an_exit(unit: &Unit, entrances: &[(f32, f32)]) -> bool {
    unit.alive
        && !unit.kind.is_building()
        && nearest_exit(entrances, (unit.x, unit.z))
            .is_some_and(|(ex, ez)| (ex - unit.x).hypot(ez - unit.z) <= EXIT_REACH)
}

pub fn order_stop(units: &mut [Unit]) {
    for unit in units.iter_mut().filter(|u| u.selected) {
        unit.stop();
    }
}

impl Unit {
    /// Stops where it is, with nothing to do: what goes where it is told, alive.
    pub fn stop(&mut self) {
        if !self.alive || !self.role.goes_where_told() {
            return;
        }
        self.stand_down();
        self.on_mission = false;
        self.way = None;
        self.reset_progress();
        if self.role == Role::Harvester {
            self.harvest = Harvest::Idle;
        }
    }
}

/// Turns a unit into one of another role where it stands, whole, with nothing to do: as a
/// mission's freed prisoners become Fremen.
pub fn turn_into(unit: &mut Unit, role: Role) {
    unit.role = role;
    unit.kind = role.kind();
    unit.weapon = role.weapon();
    unit.health = role.max_health(unit.house);
    unit.heavy = unit.kind == UnitKind::Vehicle;
    unit.target = None;
    unit.destination = (unit.x, unit.z);
}

/// Has the soldiers of the sides that have won stop where they are and cheer.
pub fn cheer(units: &mut [Unit], won: impl Fn(usize) -> bool) {
    for unit in units
        .iter_mut()
        .filter(|u| u.alive && u.kind == UnitKind::Infantry && won(u.owner))
    {
        unit.stand_down();
        unit.on_mission = false;
        unit.way = None;
        unit.reset_progress();
        unit.cheering = true;
    }
}

/// Whether this soldier could get into this APC: one of its own side's, with room left.
pub fn can_board(soldier: &Unit, apc: &Unit) -> bool {
    soldier.kind == UnitKind::Infantry
        && !soldier.is_replica()
        && !apc.is_replica()
        && apc.alive
        && apc.role.carries_infantry()
        && apc.owner == soldier.owner
        && apc.passengers.iter().any(Option::is_none)
}

/// Sends the selected soldiers that could get into this APC there to get in, the nearest
/// first, as many as it has room for.
pub fn order_board(units: &mut [Unit], apc: usize) {
    let carrier = units[apc];
    let away = |u: &Unit| (u.x - carrier.x).hypot(u.z - carrier.z);
    let mut chosen: Vec<usize> = (0..units.len())
        .filter(|&i| units[i].alive && units[i].selected && can_board(&units[i], &carrier))
        .collect();
    chosen.sort_by(|&a, &b| away(&units[a]).total_cmp(&away(&units[b])));
    let room = carrier.passengers.iter().filter(|p| p.is_none()).count();
    for i in chosen.into_iter().take(room) {
        let unit = &mut units[i];
        unit.stand_down();
        unit.deployed = false;
        unit.boarding = Some(carrier.id);
        unit.destination = (carrier.x, carrier.z);
        unit.reset_progress();
    }
}

/// Has a soldier get into an APC from where the APC stands, as a script puts one straight in:
/// it is aboard once APCs next take on who is boarding.
pub fn put_aboard(units: &mut [Unit], soldier: u32, apc: u32) {
    let Some(at) = units.iter().find(|u| u.id == apc).map(|u| (u.x, u.z)) else {
        return;
    };
    if let Some(unit) = units.iter_mut().find(|u| u.id == soldier) {
        (unit.x, unit.z) = at;
        unit.destination = at;
        unit.boarding = Some(apc);
    }
}

/// Brings soldiers on their way to an APC up to where it is now, and takes on board those who
/// have reached it: they are gone from the battlefield until it lets them out.
pub fn board_apcs(units: &mut Vec<Unit>) {
    let mut boarded = Vec::new();
    for i in 0..units.len() {
        let Some(id) = units[i].boarding.filter(|_| units[i].alive) else {
            continue;
        };
        let apc = units.iter().position(|u| u.id == id);
        let Some(apc) = apc.filter(|&apc| can_board(&units[i], &units[apc])) else {
            units[i].boarding = None;
            continue;
        };
        let (soldier, carrier) = (units[i], units[apc]);
        let gap = (soldier.x - carrier.x).hypot(soldier.z - carrier.z);
        if gap > carrier.radius() + soldier.radius() + BOARDING_REACH {
            let (to_x, to_z) = soldier.destination;
            if (to_x - carrier.x).hypot(to_z - carrier.z) > BOARDING_REACH {
                units[i].destination = (carrier.x, carrier.z);
                units[i].reset_progress();
            }
            continue;
        }
        if let Some(seat) = units[apc].passengers.iter_mut().find(|p| p.is_none()) {
            *seat = Some(Passenger {
                role: soldier.role,
                id: soldier.id,
                health: soldier.health,
                experience: soldier.experience,
                house: soldier.house,
            });
            boarded.push(soldier.id);
        }
    }
    if !boarded.is_empty() {
        units.retain(|u| !boarded.contains(&u.id));
    }
}

/// Engineers that have reached the building they were sent at go into it and are gone from
/// the battlefield, as GAME.EXE's engineer does (0x568b45): one of their own side's is at
/// its full health, an enemy's is their side's. Those that went in.
pub fn enter_buildings(units: &mut Vec<Unit>, teams: &Relations) -> Vec<u32> {
    let mut entered = Vec::new();
    for i in 0..units.len() {
        let Some(Target::Unit(id)) = units[i].target else {
            continue;
        };
        let Some(building) = units.iter().position(|u| u.id == id) else {
            continue;
        };
        let (engineer, other) = (units[i], units[building]);
        // Up against its solid squares, however big it is.
        let away = other
            .nearest_blocking((engineer.x, engineer.z))
            .map_or(f32::INFINITY, |(_, away)| away);
        if !engineer.can_go_into(&other, teams) || away > engineer.radius() + CAPTURE_MARGIN {
            continue;
        }
        entered.push(engineer.id);
        if engineer.can_mend(&other) {
            units[building].health = other.max_health();
            continue;
        }
        let taken = &mut units[building];
        (taken.owner, taken.color) = (engineer.owner, engineer.color);
        taken.selected = false;
        taken.primary = false;
        taken.gathering = None;
        taken.making = None;
        taken.queue = [None; QUEUE_ROOM];
    }
    if !entered.is_empty() {
        units.retain(|u| !entered.contains(&u.id));
    }
    entered
}

/// Each deployed Eye in the Sky is gone, and a saboteur of its side jumps from it, to
/// come down by parachute, selected if it was. Returns them as they were, to let their bombs
/// go from there.
pub fn release_eyes(units: &mut Vec<Unit>, terrain: &Terrain, next_id: &mut u32) -> Vec<Unit> {
    let mut released = Vec::new();
    for i in 0..units.len() {
        let eye = units[i];
        if !(eye.alive && eye.deployed && eye.role == Role::OrEits) {
            continue;
        }
        units[i].health = -eye.max_health();
        units[i].alive = false;
        units[i].selected = false;
        let role = Role::OrSaboteur;
        let side = (eye.owner, eye.color);
        place_unit(
            units,
            terrain,
            (eye.x, eye.z),
            role,
            role.weapon(),
            side,
            *next_id,
        );
        *next_id += 1;
        if let Some(jumper) = units.last_mut() {
            jumper.altitude = eye.altitude;
            jumper.house = eye.house;
            jumper.heading = eye.heading;
            jumper.selected = eye.selected;
        }
        released.push(eye);
    }
    released
}

/// Sends the selected there, and the harvesters among them to harvest the sand there.
pub fn order_harvest(units: &mut [Unit], target: (f32, f32), terrain: &Terrain, teams: &Relations) {
    order_move(units, target, terrain, teams);
    for unit in units
        .iter_mut()
        .filter(|u| u.selected && u.role == Role::Harvester)
    {
        unit.field = unit.destination;
        unit.harvest = Harvest::Seeking;
    }
}

/// Sends the selected harvesters with anything on board to empty it at this refinery: each to
/// a free pad of it, or to wait for one by it, or failing that by another.
pub fn order_dump(units: &mut [Unit], refinery: usize) {
    let refinery = units[refinery];
    for i in 0..units.len() {
        let unit = units[i];
        if !unit.selected || unit.role != Role::Harvester || unit.load <= 0.0 {
            continue;
        }
        let taken = |dock: Dock| {
            units
                .iter()
                .any(|u| u.alive && u.id != unit.id && u.harvest.dock() == Some(dock))
        };
        let away = |(x, z): (f32, f32)| (x - unit.x).hypot(z - unit.z);
        let pads = refinery.refinery_pads();
        let free = (0..pads.len())
            .map(|pad| Dock {
                refinery: refinery.id,
                pad,
            })
            .filter(|&dock| !taken(dock))
            .min_by(|a, b| away(pads[a.pad]).total_cmp(&away(pads[b.pad])));
        units[i].harvest = free.map_or(Harvest::Returning, Harvest::ToPad);
        units[i].target = None;
        units[i].reset_progress();
    }
}

/// Sends the selected home: each to its own spot about the base, as `order_move` does; but a
/// harvester goes on with its work, back to a refinery to unload what it carries, and then
/// out to its sand again.
pub fn order_home(units: &mut [Unit], home: (f32, f32), terrain: &Terrain, teams: &Relations) {
    let harvesters: Vec<usize> = (0..units.len())
        .filter(|&i| units[i].selected && units[i].role == Role::Harvester)
        .collect();
    for &i in &harvesters {
        units[i].selected = false;
        if units[i].load > 0.0 && !units[i].harvest.is_docked() {
            units[i].harvest = Harvest::Returning;
            units[i].target = None;
            units[i].reset_progress();
        }
    }
    order_move(units, home, terrain, teams);
    for i in harvesters {
        units[i].selected = true;
    }
}

/// Tells every selected building that makes units where to send them.
pub fn set_gathering(units: &mut [Unit], point: (f32, f32)) {
    for unit in units
        .iter_mut()
        .filter(|u| u.selected && u.kind == UnitKind::Building && u.role.takes_gathering_point())
    {
        unit.gathering = Some(point);
    }
}

fn set_target(unit: &mut Unit, target: Target) {
    unit.target = Some(target);
    unit.boarding = None;
    unit.reset_progress();
}

/// Tells every selected unit able to fight this enemy, or fix this friend, to go after it.
/// The others carry on with what they were doing. With projectors among them that can project
/// it, whoever's it is, only they do anything, as GAME.EXE has it (0x4ba9d0, 0x4bc859).
pub fn order_attack(units: &mut [Unit], chosen: usize, teams: &Relations) {
    let chosen = units[chosen];
    let projects = |u: &Unit| u.selected && u.can_project(&chosen);
    if units.iter().any(projects) {
        for unit in units.iter_mut().filter(|u| projects(u)) {
            unit.projecting = Some(chosen.id);
        }
        return;
    }
    for unit in units.iter_mut().filter(|u| u.selected) {
        if unit.can_attack_when_told(&chosen, teams) || unit.can_tend(&chosen, teams) {
            set_target(unit, Target::Unit(chosen.id));
        }
    }
}

/// Like `order_attack`, but those able to fire on it do so even if it is a friend, and no
/// projector projects it.
pub fn order_force_attack(units: &mut [Unit], chosen: usize, teams: &Relations) {
    let chosen = units[chosen];
    for unit in units.iter_mut().filter(|u| u.selected) {
        if unit.can_attack_when_told(&chosen, teams) || unit.can_tend(&chosen, teams) {
            set_target(unit, Target::Unit(chosen.id));
        } else if unit.can_fire_on(&chosen) {
            set_target(unit, Target::Forced(chosen.id));
        }
    }
}

/// Tells every selected unit able to fire at the ground to fire at this place.
pub fn order_attack_place(units: &mut [Unit], (x, z): (f32, f32)) {
    for unit in units
        .iter_mut()
        .filter(|u| u.selected && u.can_fire_at_ground())
    {
        set_target(unit, Target::Place(x, z));
    }
}

/// Points everyone with a target at it, or stops them once it is within reach. A unit whose
/// target unit is gone, or no longer fit for its order, is free and stays where it is. An
/// engineer that reaches its target building takes it over.
fn chase_targets(units: &mut [Unit], terrain: &Terrain, teams: &Relations) {
    for i in 0..units.len() {
        let Some(target) = units[i].target else {
            continue;
        };
        if !units[i].alive || units[i].caught.is_some() {
            continue;
        }
        let (x, z) = (units[i].x, units[i].z);
        let goal = match target {
            Target::Place(place_x, place_z) => {
                (place_x, terrain.height_at(place_x, place_z), place_z)
            }
            Target::Unit(id) | Target::Forced(id) | Target::Rescue(id) | Target::RunOver(id) => {
                let fit = |u: &Unit| match target {
                    Target::Forced(_) => units[i].can_fire_on(u),
                    Target::Rescue(_) => units[i].can_fix(u, teams) && u.health < u.max_health(),
                    Target::RunOver(_) => can_run_over(&units[i], u, teams),
                    _ => {
                        units[i].can_attack_when_told(u, teams)
                            || units[i].can_tend(u, teams)
                            || units[i].can_go_into(u, teams)
                    }
                };
                let Some(other_index) = units.iter().position(|u| u.alive && u.id == id && fit(u))
                else {
                    units[i].stand_down();
                    continue;
                };
                let other = units[other_index];
                if matches!(target, Target::Unit(_)) && units[i].can_go_into(&other, teams) {
                    // Up to its nearest side, a way being found to that much better than
                    // to its middle: `enter_buildings` hands it over once it is there.
                    units[i].destination = other
                        .nearest_blocking((x, z))
                        .map_or((other.x, other.z), |(near, _)| near);
                    continue;
                }
                if matches!(target, Target::Unit(_)) && units[i].can_bomb(&other, teams) {
                    // Up to it, and there it blows itself up.
                    let touching = units[i].radius() + other.radius() + BOMB_MARGIN;
                    if (other.x - x).hypot(other.z - z) <= touching {
                        units[i].stand_down();
                        switch_deployed(&mut units[i]);
                    } else {
                        units[i].destination = (other.x, other.z);
                    }
                    continue;
                }
                if matches!(target, Target::RunOver(_)) {
                    // Right over it: it is no use stopping short.
                    units[i].destination = (other.x, other.z);
                    continue;
                }
                other.center()
            }
        };
        if units[i].deployed || units[i].kind.is_building() {
            continue;
        }
        let away = distance(goal, units[i].center());
        let in_reach = away <= units[i].range() * ATTACK_REACH;
        // What never stops circles its target, firing as it goes.
        units[i].destination = if in_reach && !units[i].circles() {
            (x, z)
        } else {
            (goal.0, goal.2)
        };
    }
}

/// Whether it could go after this one to drive over it: a heavy unit the rules have crush,
/// enemy infantry.
pub fn can_run_over(squasher: &Unit, victim: &Unit, teams: &Relations) -> bool {
    squasher.heavy
        && squasher.role.crushes()
        && squasher.alive
        && victim.alive
        && victim.kind == UnitKind::Infantry
        && !victim.on_inf_rock
        && !victim.hidden_from(squasher.owner, teams)
        && are_enemies(teams, squasher.owner, victim.owner)
}

/// How near an enemy soldier has to be for a machine that crushes to go and drive over him
/// rather than stand and fire: four tiles, the original's units.
pub const RUN_DOWN_REACH: f32 = 4.0 * CELL_SIDE;

/// Sends machines that crush, standing with nothing to do, to drive over the nearest enemy
/// soldier close by: quicker than shooting a few of them down one by one. Harvesters and
/// MCVs keep to their work.
fn run_down_the_near(units: &mut [Unit], teams: &Relations) {
    for i in 0..units.len() {
        let unit = units[i];
        if !unit.alive
            || unit.kind != UnitKind::Vehicle
            || matches!(unit.role, Role::Harvester | Role::Mcv)
            || unit.target.is_some()
            || unit.is_moving()
            || unit.deployed
            || unit.theft.is_some()
        {
            continue;
        }
        let away = |u: &Unit| (u.x - unit.x).hypot(u.z - unit.z);
        let prey = units
            .iter()
            .filter(|u| can_run_over(&unit, u, teams) && away(u) <= RUN_DOWN_REACH)
            .min_by(|a, b| away(a).total_cmp(&away(b)));
        if let Some(prey) = prey {
            units[i].target = Some(Target::RunOver(prey.id));
            units[i].reset_progress();
        }
    }
}

/// Sends repair vehicles with nothing to do to the nearest hurt friend close by.
fn rush_to_the_hurt(units: &mut [Unit], teams: &Relations) {
    /// How far off a repair vehicle notices a friend that is hurt: the rules'
    /// `RepairTileRange` of 10 tiles, as GAME.EXE's looks for the nearest within it (0x5706f0).
    const NOTICES: f32 = 10.0 * CELL_SIDE;
    for i in 0..units.len() {
        let unit = units[i];
        if unit.weapon != WeaponKind::Repair
            || !unit.alive
            || unit.target.is_some()
            || unit.is_moving()
        {
            continue;
        }
        let away = |u: &Unit| (u.x - unit.x).hypot(u.z - unit.z);
        let hurt = units
            .iter()
            .filter(|u| unit.can_fix(u, teams) && u.health < u.max_health() && away(u) <= NOTICES)
            .min_by(|a, b| away(a).total_cmp(&away(b)));
        if let Some(friend) = hurt {
            units[i].target = Some(Target::Rescue(friend.id));
            units[i].reset_progress();
        }
    }
}

/// Whether a moving unit would squash another by touching it.
fn can_squash(squasher: &Unit, victim: &Unit, teams: &Relations) -> bool {
    squasher.heavy
        && squasher.role.crushes()
        && squasher.is_moving()
        && victim.kind == UnitKind::Infantry
        && !victim.on_inf_rock
        && are_enemies(teams, squasher.owner, victim.owner)
}

/// The nearest infantry a heavy unit could run down close ahead of it, as a unit vector.
fn prey_direction(
    units: &[Unit],
    index: usize,
    teams: &Relations,
    ahead: (f32, f32),
) -> Option<(f32, f32)> {
    let unit = &units[index];
    let mut best = None;
    let mut best_distance = SQUASH_LURE;
    for other in units
        .iter()
        .filter(|o| o.alive && can_squash(unit, o, teams))
    {
        let (dx, dz) = (other.x - unit.x, other.z - unit.z);
        let distance = dx.hypot(dz).max(0.004525);
        let (dir_x, dir_z) = (dx / distance, dz / distance);
        if distance < best_distance && dir_x * ahead.0 + dir_z * ahead.1 > SQUASH_LURE_AHEAD {
            best = Some((dir_x, dir_z));
            best_distance = distance;
        }
    }
    best
}

/// Which way to head: straight for the destination, bending around whatever is close ahead.
/// Everyone keeps right of those on the move, so two units meeting head-on pass each other,
/// and passes what stands still on the side it is already on, as its route has it. Heavy
/// units go out of their way for infantry they can squash, then carry on. The air and the
/// ground ignore each other.
fn steering(units: &[Unit], index: usize, teams: &Relations) -> (f32, f32) {
    let unit = &units[index];
    let goal = unit.way.map_or(unit.destination, |way| way.through);
    let (to_x, to_z) = (goal.0 - unit.x, goal.1 - unit.z);
    let length = to_x.hypot(to_z).max(0.004525);
    let toward_destination = (to_x / length, to_z / length);
    let (want_x, want_z) =
        prey_direction(units, index, teams, toward_destination).unwrap_or(toward_destination);
    let (right_x, right_z) = (-want_z, want_x);
    let mut sideways = 0.0;
    for (other_index, other) in units.iter().enumerate() {
        let other_layer = (other.altitude > 0.0) != (unit.altitude > 0.0);
        let building_to_capture =
            unit.target == Some(Target::Unit(other.id)) && unit.can_go_into(other, teams);
        if other_index == index
            || !other.alive
            || other_layer
            || building_to_capture
            || can_squash(unit, other, teams)
        {
            continue;
        }
        // A building is skirted by its solid squares, the nearest of them, each as round
        // about its middle as the route around it has it.
        let ((dx, dz), distance, range) = if other.kind.is_building() {
            let range = unit.radius() + CELL_SIDE * FRAC_1_SQRT_2 + BUILDING_MARGIN;
            let near = other
                .plot()
                .filter(|plot| plot.distance_from((unit.x, unit.z)) < range)
                .and_then(|_| other.nearest_blocking_middle((unit.x, unit.z)));
            let Some(((x, z), distance)) = near else {
                continue;
            };
            ((x - unit.x, z - unit.z), distance, range)
        } else {
            let (dx, dz) = (other.x - unit.x, other.z - unit.z);
            let range = unit.radius() + other.radius() + AVOID_MARGIN;
            ((dx, dz), dx.hypot(dz), range)
        };
        // Only what stands between it and where it is going is in its way.
        if distance < range && distance < length && dx * want_x + dz * want_z > 0.0 {
            let stands = other.kind.is_building() || !other.is_moving();
            let to_its_left = stands && dx * right_x + dz * right_z > 0.0;
            let side = if to_its_left { -1.0 } else { 1.0 };
            sideways += (1.0 - distance / range) * 2.0 * side;
        }
    }
    let (x, z) = (want_x + right_x * sideways, want_z + right_z * sideways);
    let length = x.hypot(z).max(0.0001);
    (x / length, z / length)
}

/// The shortest signed turn from one heading to another.
pub fn turn_between(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Moves a unit along its way, sliding along whatever it cannot enter along the map's grid,
/// which cliffs follow. Returns whether those got in its way.
fn walk(unit: &mut Unit, terrain: &Terrain, (dir_x, dir_z): (f32, f32), dt: f32) -> bool {
    let distance = (unit.speed() * dt).min(unit.remaining());
    let (dx, dz) = (dir_x * distance, dir_z * distance);
    let tries = [(dx, dz), (dx, 0.0), (0.0, dz)];
    match tries
        .iter()
        .find(|(tx, tz)| unit.can_enter(terrain, unit.x + tx, unit.z + tz))
    {
        Some(&(tx, tz)) => {
            unit.x += tx;
            unit.z += tz;
            tx != dx || tz != dz
        }
        None => true,
    }
}

/// An enemy carryall's hold on a vehicle, which stays in the battle meanwhile: up in the air it
/// is a target like any other. It does nothing of its own until it is put down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theft {
    pub carrier: u32,
    /// How many more seconds it fights before it can be lifted.
    pub struggle: f32,
}

/// How a unit on the ground is getting on with going somewhere, looked at now and then.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stall {
    /// Where it was when last looked at.
    at: (f32, f32),
    /// How long until it is looked at again.
    wait: f32,
    /// How many looks in a row found it no nearer to getting there.
    looks: u8,
    /// Whether it has got nearer since the last look: closer to where it is going, or to the
    /// next point on a route there.
    got_nearer: bool,
    /// Whether it should find a new way around what is holding it up.
    rethink: bool,
}

impl Stall {
    const NOT_STALLED: Stall = Stall {
        at: (f32::MAX, f32::MAX),
        wait: STALL_LOOK_SECONDS,
        looks: 0,
        got_nearer: false,
        rethink: false,
    };
}

/// A landing pad, and where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pad {
    id: u32,
    x: f32,
    z: f32,
    /// The way its deck lies, as a heading.
    deck: f32,
}

/// A point to pass through, and the destination it was found for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Way {
    through: (f32, f32),
    to: (f32, f32),
    /// Whether it is only a step to one side, with no route to go by.
    aside: bool,
}

/// Heavy units on the move kill enemy infantry whose spheres they touch.
fn squash(units: &mut [Unit], teams: &Relations) {
    for a in 0..units.len() {
        for b in 0..units.len() {
            if a == b
                || !units[a].alive
                || !units[b].alive
                || !can_squash(&units[a], &units[b], teams)
            {
                continue;
            }
            let (dx, dz) = (units[b].x - units[a].x, units[b].z - units[a].z);
            let dy = units[b].sphere_y() - units[a].sphere_y();
            if dx.hypot(dz).hypot(dy) < units[a].radius() + units[b].radius() {
                units[b].wound = Wound::RunOver;
                units[b].alive = false;
                units[b].selected = false;
                let value = units[b].role.score();
                units[a].gain_experience(value);
            }
        }
    }
}

/// Which way, out from a building, and how far a unit must go to be off its solid squares;
/// `None` if it is clear of them. One right inside a square goes out of its nearest side.
fn off_squares(building: &Unit, unit: &Unit) -> Option<(f32, f32, f32)> {
    let radius = unit.radius();
    let here = (unit.x, unit.z);
    if building.plot()?.distance_from(here) >= radius {
        return None;
    }
    let ((near_x, near_z), distance) = building.nearest_blocking(here)?;
    if distance >= radius {
        return None;
    }
    if distance > 0.0 {
        let (dx, dz) = (unit.x - near_x, unit.z - near_z);
        return Some((dx / distance, dz / distance, radius - distance));
    }
    let (u, v) = world_to_grid(unit.x, unit.z);
    let (low_x, low_z) = grid_to_world(u.floor(), v.floor());
    let sides = [
        (unit.x - low_x, (-1.0, 0.0)),
        (low_x + CELL_SIDE - unit.x, (1.0, 0.0)),
        (unit.z - low_z, (0.0, -1.0)),
        (low_z + CELL_SIDE - unit.z, (0.0, 1.0)),
    ];
    let (inside, (nx, nz)) = sides
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((0.0, (1.0, 0.0)));
    Some((nx, nz, inside + radius))
}

/// Pushes overlapping spheres apart, sharing the push evenly between equals, and what stands
/// by a building off its solid squares.
fn separate(units: &mut [Unit], terrain: &Terrain) {
    // How far out from its middle each can touch anything: its sphere, and a building's plot.
    let reach: Vec<f32> = units
        .iter()
        .map(|unit| {
            let sphere = unit.radius();
            unit.plot().map_or(sphere, |plot| {
                let (x, z) = plot.center();
                let corner = (plot.cols as f32).hypot(plot.rows as f32) * CELL_SIDE / 2.0;
                sphere.max(corner + (x - unit.x).hypot(z - unit.z))
            })
        })
        .collect();
    for _ in 0..SEPARATION_ROUNDS {
        for a in 0..units.len() {
            for b in a + 1..units.len() {
                // Those too far apart to touch are passed over at once.
                let near = reach[a] + reach[b];
                if (units[a].x - units[b].x).abs() >= near
                    || (units[a].z - units[b].z).abs() >= near
                {
                    continue;
                }
                // A carryall and the vehicle it has hold of are meant to be together, and once
                // that is off the ground it is out of everyone's way.
                let held_by =
                    |held: &Unit, by: &Unit| held.theft.is_some_and(|theft| theft.carrier == by.id);
                let hangs = |unit: &Unit| unit.theft.is_some() && unit.altitude > 0.0;
                // And what flies goes over buildings, however big.
                let over = |flier: &Unit, below: &Unit| {
                    flier.kind.flies() && flier.altitude > 0.0 && below.kind.is_building()
                };
                // And so are a machine and the pad it is using, and a harvester and the
                // refinery whose pad it is going to, which lies within the refinery's sphere.
                let using = |machine: &Unit, pad: &Unit| {
                    machine.pad.is_some_and(|used| used.id == pad.id)
                        || machine.harvest.dock().is_some_and(|d| d.refinery == pad.id)
                };
                if !units[a].alive
                    || !units[b].alive
                    || held_by(&units[a], &units[b])
                    || held_by(&units[b], &units[a])
                    || hangs(&units[a])
                    || hangs(&units[b])
                    || over(&units[a], &units[b])
                    || over(&units[b], &units[a])
                    || using(&units[a], &units[b])
                    || using(&units[b], &units[a])
                {
                    continue;
                }
                // What stands by a building is kept off its solid squares, the way out
                // from a building to it.
                let pushed = match (units[a].kind.is_building(), units[b].kind.is_building()) {
                    (true, false) => Some(off_squares(&units[a], &units[b])),
                    (false, true) => Some(
                        off_squares(&units[b], &units[a]).map(|(nx, nz, deep)| (-nx, -nz, deep)),
                    ),
                    _ => None,
                };
                let (nx, nz, overlap) = match pushed {
                    Some(Some(push)) => push,
                    Some(None) => continue,
                    None => {
                        let (dx, dz) = (units[b].x - units[a].x, units[b].z - units[a].z);
                        let dy = units[b].sphere_y() - units[a].sphere_y();
                        let touching = units[a].radius() + units[b].radius();
                        let flat = dx.hypot(dz);
                        if flat.hypot(dy) >= touching {
                            continue;
                        }
                        // Exactly on top of each other, any fixed direction will do.
                        let (nx, nz) = if flat > 0.004525 {
                            (dx / flat, dz / flat)
                        } else {
                            (1.0, 0.0)
                        };
                        (nx, nz, touching - flat.hypot(dy))
                    }
                };
                // Infantry cannot shove something heavy: it takes the whole push itself. Nothing
                // shoves a building, or what is sitting or coming down.
                let solid = |unit: &Unit| {
                    let going_up_or_down = unit.role.lands() && unit.altitude < CRUISE_ALTITUDE;
                    (
                        unit.kind.is_building()
                            || unit.deployed
                            || going_up_or_down
                            || unit.harvest.is_docked(),
                        unit.heavy,
                    )
                };
                let (share_a, share_b) = match solid(&units[a]).cmp(&solid(&units[b])) {
                    Ordering::Greater => (0.0, 1.0),
                    Ordering::Less => (1.0, 0.0),
                    Ordering::Equal => (0.5, 0.5),
                };
                for (i, sign, share) in [(a, -1.0, share_a), (b, 1.0, share_b)] {
                    // Nothing at all moves a building, however solid the other is.
                    if units[i].kind.is_building() {
                        continue;
                    }
                    let push = overlap * share;
                    let (x, z) = (units[i].x + nx * push * sign, units[i].z + nz * push * sign);
                    if units[i].can_enter(terrain, x, z) {
                        units[i].x = x;
                        units[i].z = z;
                    }
                }
            }
        }
    }
}

/// How far a point is from the nearest point of a line between two others.
fn distance_to_segment((x, z): (f32, f32), from: (f32, f32), to: (f32, f32)) -> f32 {
    let (dx, dz) = (to.0 - from.0, to.1 - from.1);
    let long = dx * dx + dz * dz;
    let t = if long > 0.0 {
        (((x - from.0) * dx + (z - from.1) * dz) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (x - from.0 - dx * t).hypot(z - from.1 - dz * t)
}

/// Close enough to a point on its way to go on to the next.
const THROUGH: f32 = 18.1;

/// Something on the ground that is not going anywhere, which units find their way round.
#[derive(Clone, Copy, Debug)]
struct Standing {
    /// What it takes up, reaching no farther than it does itself.
    place: Obstacle,
    /// The unit it is, or whose square of a building.
    id: u32,
    /// Whether nothing gets it out of the way: a building's square, or who is dug in.
    solid: bool,
    soldier: bool,
}

/// What stands still on the ground: the middles of the buildings' solid squares, and who is
/// not going anywhere.
fn what_stands(units: &[Unit]) -> Vec<Standing> {
    let squares = units
        .iter()
        .filter(|u| u.alive && u.kind.is_building())
        .flat_map(|u| u.blocking_squares().map(move |square| (u.id, square)))
        .map(|(id, (u, v))| {
            let (x, z) = grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
            Standing {
                place: Obstacle {
                    x,
                    z,
                    half: CELL_SIDE / 2.0,
                    reach: 0.0,
                },
                id,
                solid: true,
                soldier: false,
            }
        });
    let idle = units
        .iter()
        .filter(|u| u.alive && u.altitude <= 0.0 && !u.kind.is_building() && !u.is_moving())
        .map(Standing::of);
    squares.chain(idle).collect()
}

impl Standing {
    /// A unit on the ground where it is.
    fn of(unit: &Unit) -> Standing {
        Standing {
            place: Obstacle {
                x: unit.x,
                z: unit.z,
                half: 0.0,
                reach: unit.radius(),
            },
            id: unit.id,
            solid: unit.deployed,
            soldier: unit.kind == UnitKind::Infantry,
        }
    }

    /// What a unit keeps its own middle clear of, not to touch it.
    fn clear_of(&self, unit: &Unit) -> Obstacle {
        Obstacle {
            reach: self.place.reach + unit.radius(),
            ..self.place
        }
    }
}

/// The next leg of a unit's route to where it is going round what stands about. Not round what
/// it is going after, nor round soldiers in a heavy machine's way, who go under it or out of
/// it.
fn route_round(unit: &Unit, terrain: &Terrain, standing: &[Standing]) -> Option<RouteStep> {
    /// How much more room than it takes up it would rather have beside what is solid.
    const ELBOW_ROOM: f32 = CELL_SIDE / 4.0;
    let (mut solid, mut costly) = (Vec::new(), Vec::new());
    for thing in in_the_way(unit, standing) {
        let place = thing.clear_of(unit);
        if thing.solid {
            // A lane it only just fits into is for want of a better way: there is no room in it
            // to pass anyone. What is wider than two squares may fit into one with none of the
            // grid's points in its middle.
            solid.push(Obstacle {
                reach: place.reach.min(CELL_SIDE),
                ..place
            });
            costly.push(Obstacle {
                reach: place.reach + ELBOW_ROOM,
                ..place
            });
        } else {
            costly.push(place);
        }
    }
    let here = (unit.x, unit.z);
    terrain.next_on_route_around(unit.going(), here, unit.destination, &solid, &costly)
}

/// What a unit has to go round of what stands about.
fn in_the_way<'a>(
    unit: &'a Unit,
    standing: &'a [Standing],
) -> impl Iterator<Item = &'a Standing> + 'a {
    let to = unit.destination;
    standing.iter().filter(move |thing| {
        let place = thing.clear_of(unit);
        thing.id != unit.id && !(thing.soldier && unit.heavy) && !place.covers(to)
    })
}

/// Finds a way around what stands between a unit on the ground and where it is going, unless
/// it has one or goes straight there. With no way all the way, it goes as near as it can and
/// stops. Returns whether it had to look for a route.
fn plan_way(unit: &mut Unit, terrain: &Terrain, standing: &[Standing], may_search: bool) -> bool {
    /// How far a destination may have moved for a route to it to still be good.
    const STILL_GOOD: f32 = 45.25;
    let here = (unit.x, unit.z);
    if let Some(way) = unit.way {
        let moved = (way.to.0 - unit.destination.0).hypot(way.to.1 - unit.destination.1);
        let there = (way.through.0 - unit.x).hypot(way.through.1 - unit.z) < THROUGH;
        if there {
            unit.blocked_for = 0.0;
            // A step aside gets it no nearer, for all that it got there.
            unit.stall.got_nearer |= !way.aside;
        }
        if !there && moved < STILL_GOOD || !may_search {
            return false;
        }
        unit.way = None;
    }
    if !may_search {
        return false;
    }
    let to = unit.destination;
    let blocked = in_the_way(unit, standing).any(|thing| {
        let place = thing.clear_of(unit);
        let (dx, dz) = (place.x - here.0, place.z - here.1);
        let ahead = (dx * (to.0 - here.0) + dz * (to.1 - here.1)) / unit.remaining();
        let (away, reach) = (dx.hypot(dz), place.half * SQRT_2 + place.reach);
        // One it touches is in its way only if it would have to push it along.
        (away >= reach || ahead > away * FRAC_1_SQRT_2)
            && distance_to_segment((place.x, place.z), here, to) < reach
    });
    if !blocked && terrain.line_is_clear(unit.going(), here, to) {
        return false;
    }
    // Round what stands about even when the straight line misses it all, as the route it
    // takes instead may not: a way through a row of barrels one moment and round it the next
    // would have it go back and forth between them.
    let route = route_round(unit, terrain, standing);
    let at_its_end = route.is_some_and(|step| {
        let (x, z) = step.through;
        step.is_last && (x - here.0).hypot(z - here.1) < THROUGH
    });
    if at_its_end && route.is_some_and(|step| !step.gets_there) {
        // This is as near as it can get.
        unit.stand_down();
        return true;
    }
    unit.way = Some(Way {
        through: route
            .filter(|_| !at_its_end)
            .map_or(to, |step| step.through),
        to,
        aside: false,
    });
    true
}

/// Sees whether a unit on the ground is getting anywhere. One that is not tries a new way, and
/// after long enough gives up: nobody is left pressing against a wall for ever.
fn watch_for_stall(unit: &mut Unit, dt: f32) {
    if !unit.is_moving() {
        unit.stall = Stall::NOT_STALLED;
        return;
    }
    unit.stall.wait -= dt;
    if unit.stall.wait > 0.0 {
        return;
    }
    let (x, z) = unit.stall.at;
    let covered = (unit.x - x).hypot(unit.z - z);
    let enough = unit.speed() * STALL_LOOK_SECONDS * STALL_SHARE;
    // A long leg of a route may well lead away from where it is going.
    if let Some(way) = unit.way.filter(|way| !way.aside) {
        let (through_x, through_z) = way.through;
        let was = (through_x - x).hypot(through_z - z);
        let left = (through_x - unit.x).hypot(through_z - unit.z);
        unit.stall.got_nearer |= x < f32::MAX && was - left >= enough;
    }
    unit.stall.at = (unit.x, unit.z);
    unit.stall.wait = STALL_LOOK_SECONDS;
    let got_nearer = std::mem::take(&mut unit.stall.got_nearer);
    unit.stall.looks = if got_nearer { 0 } else { unit.stall.looks + 1 };
    if unit.stall.looks > STALL_LOOKS_AT_MOST {
        unit.stand_down();
        unit.stall = Stall::NOT_STALLED;
    } else if covered < enough {
        unit.stall.rethink = true;
    }
}

/// Finds a new way for a stalled unit, round those on their way who are stalled as well too.
/// Of two holding each other up in a lane, one goes round first, and the other only if that
/// has not helped. With no way, it tries stepping aside, a different way each time.
fn find_new_way(units: &mut [Unit], i: usize, terrain: &Terrain, standing: &[Standing]) {
    /// How many looks in a row must find it held up before it goes round whoever it is.
    const PATIENT_LOOKS: u8 = 3;
    let unit = units[i];
    let held_up = |u: &&Unit| {
        u.alive
            && u.altitude <= 0.0
            && !u.kind.is_building()
            && u.is_moving()
            && u.stall.looks > 0
            && (u.id < unit.id || unit.stall.looks >= PATIENT_LOOKS)
    };
    let standing: Vec<Standing> = standing
        .iter()
        .copied()
        .chain(units.iter().filter(held_up).map(Standing::of))
        .collect();
    let unit = &mut units[i];
    // A route on from right where it stands would only bring it back to the same stall.
    let route = route_round(unit, terrain, &standing).filter(|step| {
        let (x, z) = step.through;
        (x - unit.x).hypot(z - unit.z) >= THROUGH
    });
    let through = route.map_or_else(
        || {
            let (sin, cos) = (unit.heading + FRAC_PI_2 * f32::from(unit.stall.looks)).sin_cos();
            (unit.x + cos * 90.51, unit.z + sin * 90.51)
        },
        |step| step.through,
    );
    unit.way = Some(Way {
        through,
        to: unit.destination,
        aside: route.is_none(),
    });
    unit.stall.rethink = false;
}

/// Has a side's idle units on the ground step out of the way of its others whose route leads
/// through them, there being no better way, once these come right up to them: to the nearest
/// free place off that way.
fn make_way_for_friends(units: &mut [Unit], terrain: &Terrain) {
    const RINGS: usize = 12;
    const PER_RING: usize = 16;
    /// How far into someone a way round them may cut, by where the grid's points lie: they
    /// stand where they are for that unless it holds the other up.
    const GRAZING: f32 = CELL_SIDE * FRAC_1_SQRT_2;
    /// How near where it is going a unit is only settling into its place.
    const SETTLING: f32 = 3.0 * CELL_SIDE;
    for m in 0..units.len() {
        let mover = units[m];
        let Some(way) = mover.way.filter(|way| !way.aside) else {
            continue;
        };
        // Nobody shifts for one only settling into its place among them.
        if !mover.is_moving() || mover.remaining() < SETTLING {
            continue;
        }
        let held_up = mover.stall.looks > 0;
        let here = (mover.x, mover.z);
        let (dx, dz) = (way.through.0 - here.0, way.through.1 - here.1);
        let long = dx.hypot(dz).max(f32::EPSILON);
        // On past the next point of its route, as far as someone there would step.
        let on = RINGS as f32 * CELL_SIDE / 2.0;
        let to = (here.0 + dx / long * on, here.1 + dz / long * on);
        for i in 0..units.len() {
            let unit = units[i];
            let touching = mover.radius() + unit.radius();
            let let_by = if held_up { 0.0 } else { GRAZING };
            if i == m
                || !unit.can_step_aside(mover.owner)
                || (unit.x - here.0).hypot(unit.z - here.1) > touching + CELL_SIDE
                || distance_to_segment((unit.x, unit.z), here, way.through) >= touching - let_by
                || (unit.x - here.0) * dx + (unit.z - here.1) * dz <= 0.0
            {
                continue;
            }
            // Not across the front of the one it makes room for.
            let clear_by = touching.min((unit.x - here.0).hypot(unit.z - here.1)) - PROGRESS;
            let free = |&(x, z): &(f32, f32)| {
                unit.can_enter(terrain, x, z)
                    && terrain.joins(unit.going(), (unit.x, unit.z), (x, z))
                    && distance_to_segment((x, z), here, to) >= touching
                    && distance_to_segment(here, (unit.x, unit.z), (x, z)) >= clear_by
                    && units.iter().enumerate().all(|(j, other)| {
                        let room = unit.radius() + other.radius();
                        j == i
                            || !other.alive
                            || other.altitude > 0.0
                            || (other.destination.0 - x).hypot(other.destination.1 - z) >= room
                                && other
                                    .plot()
                                    .is_none_or(|plot| plot.distance_from((x, z)) >= unit.radius())
                    })
            };
            let spot = (1..=RINGS)
                .flat_map(|ring| (0..PER_RING).map(move |k| (ring, k)))
                .map(|(ring, k)| {
                    let (sin, cos) = (k as f32 / PER_RING as f32 * TAU).sin_cos();
                    let reach = ring as f32 * CELL_SIDE / 2.0;
                    (unit.x + cos * reach, unit.z + sin * reach)
                })
                .find(free);
            if let Some(spot) = spot {
                units[i].destination = spot;
                units[i].reset_progress();
            }
        }
    }
}

fn step(units: &mut [Unit], terrain: &Terrain, teams: &Relations, dt: f32) {
    /// Routes looked for per step, so that a big order is spread over a few frames.
    const SEARCHES: usize = 6;
    let mut searches = SEARCHES;
    let mut held_back = vec![false; units.len()];
    let started_at: Vec<(f32, f32)> = units.iter().map(|u| (u.x, u.z)).collect();
    make_way_for_friends(units, terrain);
    let standing = what_stands(units);
    for i in 0..units.len() {
        if units[i].is_settling() {
            settle(&mut units[i], terrain, dt);
        } else if units[i].is_rising_to_fight() {
            units[i].altitude = (units[i].altitude + CLIMB_SPEED * dt).min(CRUISE_ALTITUDE);
        }
        if units[i].is_parachuting() {
            let unit = &mut units[i];
            unit.altitude = (unit.altitude - PARACHUTE_SPEED * dt).max(0.0);
            continue;
        }
        if !units[i].is_moving() {
            units[i].way = None;
            units[i].pace = None;
            continue;
        }
        // Told to go while still packing up, it sets off once it has.
        if units[i].is_setting_up_or_packing() || units[i].is_half_there() {
            continue;
        }
        if units[i].circles() {
            let dodge = dodge_fliers(units, i);
            fly_on(&mut units[i], terrain, dodge, dt);
            continue;
        }
        if units[i].role == Role::Carryall {
            swoop(&mut units[i], dt);
            continue;
        }
        if !units[i].kind.flies() {
            if units[i].stall.rethink && searches > 0 {
                find_new_way(units, i, terrain, &standing);
                searches -= 1;
            } else if plan_way(&mut units[i], terrain, &standing, searches > 0) {
                searches -= 1;
            }
        }
        let (dir_x, dir_z) = steering(units, i, teams);
        let way = dir_z.atan2(dir_x);
        let unit = &mut units[i];
        let turn = turn_between(unit.heading, way);
        let most = unit.role.turn_rate() * dt;
        match unit.kind {
            UnitKind::Infantry => {
                unit.heading = way;
                held_back[i] = walk(unit, terrain, (dir_x, dir_z), dt);
            }
            // A glider goes any way at once, slowly turning its nose that way meanwhile.
            UnitKind::Vehicle if unit.role.glides() => {
                unit.heading += turn.clamp(-most, most);
                held_back[i] = walk(unit, terrain, (dir_x, dir_z), dt);
            }
            UnitKind::Vehicle => {
                let turned = turn.clamp(-most, most);
                unit.heading += turned;
                if unit.role == Role::OrDustScout {
                    // Its legs step as it turns on the spot as well.
                    unit.stride += turned.abs() * LEGS_PER_TURN;
                }
                if turn.abs() <= DRIVE_ALIGNMENT {
                    held_back[i] = walk(unit, terrain, (dir_x, dir_z), dt);
                }
            }
            // It goes straight up, then turns on the spot, then sets off.
            UnitKind::Aircraft if unit.role.lands() => {
                if unit.altitude < CRUISE_ALTITUDE {
                    unit.altitude = (unit.altitude + CLIMB_SPEED * dt).min(CRUISE_ALTITUDE);
                    unit.blocked_for = 0.0;
                } else if turn.abs() > DRIVE_ALIGNMENT {
                    unit.heading += turn.clamp(-most, most);
                    unit.blocked_for = 0.0;
                } else {
                    unit.heading += turn;
                    held_back[i] = walk(unit, terrain, (dir_x, dir_z), dt);
                }
            }
            // Nothing holds it back from setting off while its nose comes around.
            UnitKind::Aircraft => {
                unit.heading += turn.clamp(-most, most);
                held_back[i] = walk(unit, terrain, (dir_x, dir_z), dt);
            }
            UnitKind::Tower | UnitKind::Building => {}
        }
    }
    squash(units, teams);
    separate(units, terrain);
    for (i, unit) in units.iter_mut().enumerate() {
        if !unit.alive {
            continue;
        }
        // Wedged against those who stay put, a chaser would otherwise press on forever.
        let moved = (unit.x - started_at[i].0).hypot(unit.z - started_at[i].1);
        unit.stride += moved;
        let barely = moved < unit.speed() * dt * WEDGED_SHARE;
        // Held up within its own width of where it is going, by whoever stands on the rest of
        // it, it is there as near as it can be.
        if unit.is_moving() && unit.target.is_none() && barely && unit.remaining() < unit.radius() {
            unit.stand_down();
        }
        held_back[i] |= unit.target.is_some() && barely;
        unit.y = terrain.height_at(unit.x, unit.z);
        if unit.kind.flies() {
            // What flies keeps above the land's level over a pit.
            unit.y = unit.y.max(0.0);
        }
        settle_lean(unit, terrain, dt);
        give_up_if_stuck(unit, held_back[i], dt);
        if !unit.kind.flies() {
            watch_for_stall(unit, dt);
        }
    }
}

/// Comes down to sit, if the ground right below it can take it. Otherwise it stays up.
fn settle(unit: &mut Unit, terrain: &Terrain, dt: f32) {
    let spot = (unit.x, unit.z);
    if terrain.can_walk(spot.0, spot.1) {
        let is_over_pad = unit
            .pad
            .is_some_and(|pad| (pad.x - unit.x).hypot(pad.z - unit.z) < OVER_PAD);
        let lowest = if is_over_pad { pad_top() } else { 0.0 };
        unit.altitude = (unit.altitude - CLIMB_SPEED * dt).max(lowest);
        if is_over_pad {
            // Coming down, it lines itself up with the deck, whichever way round is nearer.
            let deck = unit.pad.map_or(0.0, |pad| pad.deck);
            let along = turn_between(unit.heading, deck);
            let turn = if along.abs() <= FRAC_PI_2 {
                along
            } else {
                turn_between(unit.heading, deck + PI)
            };
            let most = unit.role.turn_rate() * dt;
            unit.heading += turn.clamp(-most, most);
        }
    }
}

/// How far to its right what flies on along its nose bears off, in radians, for the others in
/// the air just ahead of it: up to a quarter turn the nearer they are. Two meeting nose to nose
/// both bear right, and so pass each other.
fn dodge_fliers(units: &[Unit], index: usize) -> f32 {
    let unit = &units[index];
    let ahead = (unit.heading.cos(), unit.heading.sin());
    let crowding: f32 = units
        .iter()
        .enumerate()
        .filter(|&(i, other)| {
            i != index && other.alive && other.kind.flies() && other.altitude > 0.0
        })
        .map(|(_, other)| {
            let (dx, dz) = (other.x - unit.x, other.z - unit.z);
            let reach = 2.0 * (unit.radius() + other.radius() + AVOID_MARGIN);
            let away = dx.hypot(dz);
            if away < reach && dx * ahead.0 + dz * ahead.1 > 0.0 {
                1.0 - away / reach
            } else {
                0.0
            }
        })
        .sum();
    FRAC_PI_2 * crowding.min(1.0)
}

/// Flies on along its nose, turning to come to where it was sent and then to circle it, and
/// leaning into the turn, bearing off this much to its right for others in its way.
fn fly_on(unit: &mut Unit, terrain: &Terrain, dodge: f32, dt: f32) {
    let (to_x, to_z) = (unit.destination.0 - unit.x, unit.destination.1 - unit.z);
    let away = to_x.hypot(to_z);
    // Straight at it from far away, along the circle on it, and outward from inside it.
    let circle = unit.circle_radius();
    let off_its_way = if away >= circle {
        FRAC_PI_2 * circle / away
    } else {
        FRAC_PI_2 * (2.0 - away / circle)
    };
    let most = unit.role.turn_rate() * dt;
    let turned = bank_into_turn(unit, to_z.atan2(to_x) + off_its_way + dodge, dt);
    let step = unit.speed() * dt;
    let ahead = (unit.heading.cos(), unit.heading.sin());
    // At the map's edge it glides along it at full speed, the way its nose is nearer to, or
    // the way it is turning if it meets the edge head on. The edges run along the grid.
    let left = (-ahead.1, ahead.0);
    let turning = if turned >= 0.0 { 1.0 } else { -1.0 };
    let mut glides = [(1.0, 0.0), (0.0, 1.0)].map(|(ex, ez): (f32, f32)| {
        let along = ahead.0 * ex + ahead.1 * ez;
        let side = left.0 * ex + left.1 * ez;
        let sign = (along + 0.1 * turning * side).signum();
        (along.abs(), (ex * sign, ez * sign))
    });
    glides.sort_by(|a, b| b.0.total_cmp(&a.0));
    // In a corner it can only glide back out along one of the edges.
    let back = glides.map(|(_, (wx, wz))| (-wx, -wz));
    let ways = std::iter::once(ahead)
        .chain(glides.map(|(_, way)| way))
        .chain(back);
    let free = ways
        .map(|(wx, wz)| (wx * step, wz * step))
        .enumerate()
        .find(|(_, (tx, tz))| unit.can_enter(terrain, unit.x + tx, unit.z + tz));
    if let Some((way, (tx, tz))) = free {
        unit.x += tx;
        unit.z += tz;
        if way > 0 {
            // Its nose comes round to the way it glides.
            unit.heading += turn_between(unit.heading, tz.atan2(tx)).clamp(-most, most);
        }
    }
}

/// Turns its nose as far as it can towards a way, leaning into the turn. Returns how far it
/// turned.
fn bank_into_turn(unit: &mut Unit, way: f32, dt: f32) -> f32 {
    let most = unit.role.turn_rate() * dt;
    let turned = turn_between(unit.heading, way).clamp(-most, most);
    unit.heading += turned;
    let lean = MOST_BANK * turned / most;
    unit.bank += (lean - unit.bank) * (BANK_RATE * dt).min(1.0);
    turned
}

/// Flies on along its nose like what circles, but straight for where it is going, easing off
/// while it has to turn hard and as it comes near, so that it ends up right over the spot.
/// Nothing keeps it on the map: a carryall bringing a harvester comes from past its edge.
fn swoop(unit: &mut Unit, dt: f32) {
    /// How near it starts to ease off, and how slow it gets.
    const EASE_FROM: f32 = 113.1;
    const SLOWEST: f32 = 0.15;
    /// How near it only drifts straight onto the spot, whichever way it faces.
    const DRIFT: f32 = 22.63;
    let (to_x, to_z) = (unit.destination.0 - unit.x, unit.destination.1 - unit.z);
    let away = to_x.hypot(to_z);
    bank_into_turn(unit, to_z.atan2(to_x), dt);
    let facing = turn_between(unit.heading, to_z.atan2(to_x))
        .cos()
        .max(SLOWEST);
    let easing = (away / EASE_FROM).clamp(SLOWEST, 1.0);
    let step = (unit.speed() * facing * easing * dt).min(away);
    if away < DRIFT {
        unit.x += to_x / away.max(0.004525) * step;
        unit.z += to_z / away.max(0.004525) * step;
    } else {
        unit.x += unit.heading.cos() * step;
        unit.z += unit.heading.sin() * step;
    }
}

/// Crowds only delay a unit, so its order stands. If water, lava or a ruin keeps it from
/// getting any nearer, or it is wedged on its way to a target, for all the new ways it has
/// tried meanwhile, there is no way through: it settles for here and forgets the target.
fn give_up_if_stuck(unit: &mut Unit, held_back: bool, dt: f32) {
    if !unit.is_moving() {
        unit.reset_progress();
        return;
    }
    if unit.remaining() < unit.best_remaining - PROGRESS {
        unit.best_remaining = unit.remaining();
        unit.blocked_for = 0.0;
        unit.stall.got_nearer = true;
    } else if held_back {
        unit.blocked_for += dt;
        if unit.blocked_for > BLOCKED_PATIENCE {
            unit.stand_down();
            unit.blocked_for = 0.0;
        }
    }
}

/// A vehicle on its way up or down under a carryall, or hanging there. It is out of the battle
/// meanwhile: nothing can hit it, and it does nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carried {
    pub carrier: u32,
    /// Its `y` is how high it hangs right now, for drawing.
    pub vehicle: Unit,
    /// How far above the ground.
    height: f32,
}

/// Picks up vehicles that carryalls have reached, moves those carried along, and puts them
/// down where they were sent. A vehicle whose carryall is gone is left marked as not alive.
pub fn carry(
    units: &mut Vec<Unit>,
    carried: &mut Vec<Carried>,
    terrain: &Terrain,
    teams: &Relations,
    dt: f32,
) {
    for i in 0..units.len() {
        let Some(Target::Unit(id)) = units[i].target else {
            continue;
        };
        let carrier = units[i];
        let in_reach = |u: &Unit| (u.x - carrier.x).hypot(u.z - carrier.z) <= LIFT_REACH;
        if let Some(index) = units
            .iter()
            .position(|u| u.id == id && carrier.can_steal(u, teams) && in_reach(u))
        {
            let vehicle = &mut units[index];
            vehicle.theft = Some(Theft {
                carrier: carrier.id,
                struggle: STRUGGLE_SECONDS,
            });
            vehicle.selected = false;
            vehicle.target = None;
            vehicle.stand_down();
            units[i].carrying = true;
            units[i].stand_down();
            break;
        }
        let Some(index) = units.iter().position(|u| {
            u.id == id && carrier.can_lift(u, teams) && {
                (u.x - carrier.x).hypot(u.z - carrier.z) <= LIFT_REACH
            }
        }) else {
            continue;
        };
        let mut vehicle = units.remove(index);
        vehicle.selected = false;
        vehicle.target = None;
        carried.push(Carried {
            carrier: carrier.id,
            vehicle,
            height: 0.0,
        });
        // Everything after the removed vehicle has moved down one.
        let carrier = units
            .iter_mut()
            .find(|u| u.id == carrier.id)
            .expect("the carrier is not the vehicle");
        carrier.carrying = true;
        carrier.stand_down();
        break;
    }
    let mut still_carried = Vec::with_capacity(carried.len());
    for mut load in std::mem::take(carried) {
        let carrier = units
            .iter_mut()
            .find(|u| u.id == load.carrier)
            .filter(|u| u.alive);
        let Some(carrier) = carrier else {
            load.vehicle.alive = false;
            load.vehicle.selected = false;
            units.push(load.vehicle);
            continue;
        };
        let spot = (carrier.x, carrier.z);
        move_to_ground(carrier, terrain);
        let lowering =
            carrier.unloading && !carrier.is_moving() && terrain.can_walk(spot.0, spot.1);
        let vehicle = &mut load.vehicle;
        (vehicle.x, vehicle.z, vehicle.heading) = (spot.0, spot.1, carrier.heading);
        let winch = if lowering { -WINCH_SPEED } else { WINCH_SPEED };
        load.height = (load.height + winch * dt).clamp(0.0, hang_height(vehicle));
        vehicle.y = carrier.y + load.height;
        if lowering && load.height <= 0.0 {
            carrier.carrying = false;
            carrier.unloading = false;
            vehicle.y = terrain.height_at(spot.0, spot.1);
            vehicle.lean = lean_on(terrain, vehicle);
            vehicle.destination = spot;
            vehicle.reset_progress();
            units.push(load.vehicle);
        } else {
            still_carried.push(load);
        }
    }
    *carried = still_carried;
    work_on_thefts(units, terrain, dt);
}

/// Sends a carryall that has stopped to put its load down where no machine can stand, on a
/// cliff or a rock only soldiers can climb, on to the nearest ground that one can.
fn move_to_ground(carrier: &mut Unit, terrain: &Terrain) {
    let spot = (carrier.x, carrier.z);
    if carrier.unloading
        && !carrier.is_moving()
        && !terrain.can_walk(spot.0, spot.1)
        && let Some(ground) = terrain.nearest_walkable(Going::Driving, spot)
    {
        carrier.destination = ground;
    }
}

/// Holds stolen vehicles to their carryalls: fighting at first, the carryall staying where it is
/// as it winches the vehicle up off the ground, then along with it until it puts them down,
/// when they are free again. A
/// vehicle whose carryall is gone goes with it, and a carryall whose vehicle is gone has its
/// hands free.
fn work_on_thefts(units: &mut [Unit], terrain: &Terrain, dt: f32) {
    for i in 0..units.len() {
        let Some(mut theft) = units[i].theft else {
            continue;
        };
        let held = units.iter().position(|u| u.id == theft.carrier && u.alive);
        let Some(c) = held else {
            units[i].alive = false;
            units[i].selected = false;
            units[i].theft = None;
            continue;
        };
        if !units[i].alive {
            units[c].carrying = false;
            units[c].unloading = false;
            units[i].theft = None;
            continue;
        }
        if theft.struggle > 0.0 {
            // Neither can go anywhere yet, whatever they have been told.
            theft.struggle -= dt;
            let spot = (units[i].x, units[i].z);
            (units[c].x, units[c].z) = spot;
            units[c].destination = spot;
            units[c].unloading = false;
            let height = (units[i].altitude + WINCH_SPEED * dt).min(hang_height(&units[i]));
            units[i].altitude = height;
            units[i].destination = spot;
            units[i].theft = Some(theft);
            continue;
        }
        let spot = (units[c].x, units[c].z);
        move_to_ground(&mut units[c], terrain);
        let lowering =
            units[c].unloading && !units[c].is_moving() && terrain.can_walk(spot.0, spot.1);
        let winch = if lowering { -WINCH_SPEED } else { WINCH_SPEED };
        let height = (units[i].altitude + winch * dt).clamp(0.0, hang_height(&units[i]));
        let heading = units[c].heading;
        let vehicle = &mut units[i];
        (vehicle.x, vehicle.z, vehicle.heading) = (spot.0, spot.1, heading);
        vehicle.y = terrain.height_at(spot.0, spot.1);
        vehicle.altitude = height;
        vehicle.destination = spot;
        if lowering && height <= 0.0 {
            vehicle.theft = None;
            vehicle.reset_progress();
            units[c].carrying = false;
            units[c].unloading = false;
        }
    }
}

/// Tells whatever lands whether an enemy is within reach of where it would fire from, up at its
/// cruising height. It goes up for one and comes back down once none is left.
fn alert_landers(units: &mut [Unit], teams: &Relations) {
    for i in 0..units.len() {
        if !units[i].role.lands() {
            continue;
        }
        let lander = units[i];
        let up_there = (
            lander.x,
            lander.y + CRUISE_ALTITUDE + lander.radius(),
            lander.z,
        );
        // What is being loaded stays down until it is done, unless told otherwise.
        let is_loading = lander.is_on_pad() && lander.rockets_fired > 0;
        units[i].alerted = !is_loading
            && units.iter().any(|other| {
                lander.fires_on_sight(other, teams)
                    && other.kind != UnitKind::Building
                    && distance(up_there, other.center()) <= lander.range()
            });
    }
}

/// Sends machines out of rockets to a free landing pad of their owner's, loads those sitting on
/// one, and lets go of a pad once they have left it with rockets on board. One out of rockets
/// that has been sent elsewhere goes there first, then back. With no pad free it waits beside
/// the nearest. A full one on a pad makes way for a friend near it that is short of rockets.
fn tend_pads(units: &mut [Unit], terrain: &Terrain, dt: f32) {
    for i in 0..units.len() {
        if !units[i].alive || !units[i].role.lands() {
            continue;
        }
        let unit = units[i];
        let out = !unit.has_rockets();
        let idle = !unit.is_moving() && unit.target.is_none();
        match unit.pad {
            Some(pad)
                if !units
                    .iter()
                    .any(|u| u.id == pad.id && is_pad_of(u, unit.owner)) =>
            {
                units[i].pad = None;
            }
            Some(_) if unit.is_on_pad() && unit.rockets_fired > 0 => {
                units[i].reloading += dt;
                if units[i].reloading >= RELOAD_SECONDS {
                    units[i].reloading = 0.0;
                    units[i].rockets_fired -= 1;
                }
            }
            Some(pad) if unit.is_on_pad() => {
                // Full, it makes way for a friend close by that is not.
                let is_short_nearby = |u: &Unit| {
                    u.id != unit.id
                        && u.alive
                        && u.owner == unit.owner
                        && u.role.lands()
                        && u.rockets_fired > 0
                        && u.pad.is_none()
                        && (u.x - pad.x).hypot(u.z - pad.z) <= PAD_NEARBY
                };
                if idle && units.iter().any(is_short_nearby) {
                    units[i].pad = None;
                    units[i].destination = beside_pad(pad, unit.id);
                    units[i].reset_progress();
                }
            }
            Some(pad) if !out => {
                // It lets go of it if it has been sent off somewhere else.
                let heading_there = unit.destination == (pad.x, pad.z);
                if !heading_there && (pad.x - unit.x).hypot(pad.z - unit.z) > LEAVES_PAD {
                    units[i].pad = None;
                }
            }
            Some(pad) => {
                if idle {
                    units[i].destination = (pad.x, pad.z);
                    units[i].reset_progress();
                }
            }
            // With rockets left, even all of them, it sits down on a free pad of its owner's
            // rather than on the ground or in the air, with no enemy to go up for.
            None if idle && (out || !unit.alerted) => {
                let taken = |id: u32| {
                    units
                        .iter()
                        .any(|u| u.alive && u.pad.is_some_and(|pad| pad.id == id))
                };
                let away = |u: &Unit| (u.x - unit.x).hypot(u.z - unit.z);
                let as_pad = Unit::as_pad;
                let nearest_of = |free: bool| {
                    units
                        .iter()
                        .filter(|u| is_pad_of(u, unit.owner) && (!free || !taken(u.id)))
                        .min_by(|a, b| away(a).total_cmp(&away(b)))
                };
                // Left with nothing to do, it goes on to land, however far its pads are.
                let free = nearest_of(true);
                if let Some(pad) = free.map(as_pad) {
                    units[i].pad = Some(pad);
                    units[i].destination = (pad.x, pad.z);
                    units[i].reset_progress();
                } else if out && let Some(busy) = nearest_of(false).filter(|u| away(u) > PAD_WAITS)
                {
                    // All taken: it waits by the nearest, looking again every step.
                    units[i].destination = beside_pad(as_pad(busy), unit.id);
                    units[i].reset_progress();
                }
            }
            _ => {}
        }
        go_home_after_a_mission(units, i, terrain);
    }
}

/// Once what lands has nothing more to go after and no enemy close by, it goes to a free pad of its owner's, or
/// beside one if they are all taken, or else back to its base by the MCV, or at least to the
/// nearest higher ground off the sand, rather than sitting down wherever it is.
fn go_home_after_a_mission(units: &mut [Unit], i: usize, terrain: &Terrain) {
    let unit = units[i];
    if unit.target.is_some() {
        units[i].on_mission = true;
        return;
    }
    // With more enemies close by, its mission is not over yet.
    if !unit.on_mission
        || unit.alerted
        || unit.is_moving()
        || unit.pad.is_some()
        || !unit.has_rockets()
    {
        return;
    }
    units[i].on_mission = false;
    let away = |u: &Unit| (u.x - unit.x).hypot(u.z - unit.z);
    let taken = |id: u32| {
        units
            .iter()
            .any(|u| u.alive && u.pad.is_some_and(|pad| pad.id == id))
    };
    let pads = || units.iter().filter(|u| is_pad_of(u, unit.owner));
    let as_pad = Unit::as_pad;
    let nearest = |of: &mut dyn Iterator<Item = &Unit>| {
        of.min_by(|a, b| away(a).total_cmp(&away(b))).copied()
    };
    if let Some(pad) = nearest(&mut pads().filter(|u| !taken(u.id))) {
        units[i].pad = Some(as_pad(&pad));
        units[i].destination = (pad.x, pad.z);
    } else if let Some(pad) = nearest(&mut pads()) {
        units[i].destination = beside_pad(as_pad(&pad), unit.id);
    } else if let Some(base) = nearest(
        &mut units
            .iter()
            .filter(|u| u.alive && u.owner == unit.owner && u.role == Role::Mcv && u.deployed),
    )
    .or_else(|| {
        nearest(
            &mut units
                .iter()
                .filter(|u| u.alive && u.owner == unit.owner && u.kind.is_building()),
        )
    }) {
        let (sin, cos) = (unit.id as f32 * 2.4).sin_cos();
        units[i].destination = (base.x + cos * HOME_BESIDE, base.z + sin * HOME_BESIDE);
    } else if let Some(high) = higher_ground_near(terrain, (unit.x, unit.z)) {
        units[i].destination = high;
    } else {
        return;
    }
    units[i].reset_progress();
}

/// The nearest place around a point on the higher ground above the sand, if the sand is
/// where it would otherwise sit down.
fn higher_ground_near(terrain: &Terrain, (x, z): (f32, f32)) -> Option<(f32, f32)> {
    let high = |(x, z): (f32, f32)| terrain.can_walk(x, z) && terrain.is_rock(x, z);
    if high((x, z)) {
        return None;
    }
    (1..=HIGHER_GROUND_RINGS).find_map(|ring| {
        let reach = ring as f32 * HIGHER_GROUND_STEP;
        let tries = 6 * ring;
        (0..tries).find_map(|n| {
            let angle = n as f32 / tries as f32 * TAU;
            let at = (x + reach * angle.cos(), z + reach * angle.sin());
            high(at).then_some(at)
        })
    })
}

/// Whether it is a landing pad of this owner's still standing.
fn is_pad_of(u: &Unit, owner: usize) -> bool {
    u.alive && u.role == Role::Helipad && u.owner == owner
}

/// A spot beside a landing pad to wait or to make way at, its own for each machine.
fn beside_pad(pad: Pad, id: u32) -> (f32, f32) {
    let (sin, cos) = (id as f32 * 2.4).sin_cos();
    (pad.x + cos * PAD_BESIDE, pad.z + sin * PAD_BESIDE)
}

/// Puts it in the middle of the grid squares it stands on, as a building is.
fn settle_on_its_squares(unit: &mut Unit) {
    (unit.x, unit.z) = unit
        .role
        .plot_facing(unit.house, (unit.x, unit.z), unit.facing)
        .center();
}

/// Sets up bit by bit what a deployed Kobra or Kindjal deploys, or packs it up again once it is
/// not.
fn set_up_or_pack(unit: &mut Unit, dt: f32) {
    if let Some((up, down)) = unit.role.sets_up() {
        let wanted = unit.set_up_wanted();
        let most = dt / if wanted > unit.popped { up } else { down };
        let was = unit.popped;
        unit.popped += (wanted - unit.popped).clamp(-most, most);
        // Packing up, what it aimed comes down with it, and swings back over its nose.
        if unit.popped < was {
            unit.tube_pitch *= unit.popped / was;
            unit.gun_turn *= unit.popped / was;
        }
    }
}

/// Brings an MCV that was told to deploy round to the way it deploys facing, and then through
/// the time its yard takes to put itself together, and a yard told to pack up through the
/// time it takes to fold up; a projector round to its way, along +z as GAME.EXE's
/// `UnitProjector.CPP` turns it, and deployed there.
fn go_on_deploying(unit: &mut Unit, dt: f32) {
    match unit.deployment {
        Deployment::Idle => return,
        Deployment::Turning => {
            let turn = turn_between(unit.heading, MCV_DEPLOY_HEADING);
            let most = unit.role.turn_rate() * dt;
            if turn.abs() <= most && unit.role == Role::IxProjector {
                unit.heading = MCV_DEPLOY_HEADING;
                unit.deployment = Deployment::Idle;
                switch_deployed(unit);
            } else if turn.abs() <= most {
                unit.heading = MCV_DEPLOY_HEADING;
                unit.deployment = Deployment::Drilling;
                unit.constructing = YARD_ASSEMBLES;
                settle_on_its_squares(unit);
            } else {
                unit.heading += turn.clamp(-most, most);
            }
        }
        Deployment::Drilling if unit.constructing <= 0.0 => {
            unit.deployment = Deployment::Idle;
            settle_on_its_squares(unit);
            switch_deployed(unit);
        }
        Deployment::Packing if unit.constructing <= 0.0 => {
            unit.deployment = Deployment::Idle;
            switch_deployed(unit);
            // Sent somewhere, it sets off now.
            if let Some(to) = unit.packing_for.take() {
                unit.destination = to;
            }
            return;
        }
        Deployment::Drilling | Deployment::Packing => {}
    }
    // It has started: nothing it is told meanwhile moves it.
    unit.destination = (unit.x, unit.z);
    unit.target = None;
}

/// Whether a place is on one of the map's fields of substance, where harvesters harvest.
pub fn has_substance(terrain: &Terrain, (x, z): (f32, f32)) -> bool {
    terrain.can_walk(x, z) && terrain.has_substance(x, z)
}

/// The place itself if it has substance, or else the middle of the nearest cell with
/// substance that a harvester can drive onto.
fn sand_near(terrain: &Terrain, at: (f32, f32), claims: &Claims) -> Option<(f32, f32)> {
    if has_substance(terrain, at) && !claims.taken(at) {
        return Some(at);
    }
    let (width, height) = terrain.extent();
    let away = |&(x, z): &(f32, f32)| (x - at.0).hypot(z - at.1);
    let sand: Vec<(f32, f32)> = terrain
        .fields_within(at, width.max(height))
        .into_iter()
        .filter(|&cell| has_substance(terrain, cell))
        .collect();
    claims.free_first(sand, away)
}

/// Where the other harvesters are working, or going to work: each the spot it heads for on
/// the sand, and where it stands there, so that harvesters share out a field between them,
/// each to its own spot, rather than all making for one.
struct Claims {
    /// Each spot, how far its harvester still is from it, and its harvester's id.
    spots: Vec<((f32, f32), f32, u32)>,
    /// How near another's spot one is taken.
    reach: f32,
}

impl Claims {
    /// Those of the harvesters but this one that are on the sand or on their way to it.
    fn of_others(units: &[Unit], harvester: &Unit) -> Self {
        let others = units.iter().filter(|u| {
            u.alive
                && u.id != harvester.id
                && u.role == Role::Harvester
                && matches!(u.harvest, Harvest::Seeking | Harvest::Collecting)
        });
        let to_go = |u: &Unit| (u.destination.0 - u.x).hypot(u.destination.1 - u.z);
        // Nobody stops to eat where harvesters line up to back onto a refinery's pads.
        let approaches = units
            .iter()
            .filter(|u| u.alive && u.role.is_refinery())
            .flat_map(|refinery| {
                let (pads, ways) = (refinery.refinery_pads(), refinery.refinery_pad_ways());
                refinery.working_pads().map(move |pad| {
                    let ((x, z), (out_x, out_z)) = (pads[pad], ways[pad]);
                    let front = (x + out_x * PAD_APPROACH, z + out_z * PAD_APPROACH);
                    (front, 0.0, refinery.id)
                })
            });
        Claims {
            spots: others
                .flat_map(|u| [(u.destination, to_go(u), u.id), ((u.x, u.z), 0.0, u.id)])
                .chain(approaches)
                .collect(),
            reach: harvester.radius() * 2.0,
        }
    }

    #[cfg(test)]
    fn none() -> Self {
        Claims {
            spots: Vec::new(),
            reach: 0.0,
        }
    }

    fn taken(&self, at: (f32, f32)) -> bool {
        self.near(at).next().is_some()
    }

    /// Whether a harvester this far from this spot, of this id, is to leave it to another
    /// making for it too: one nearer, or as near and come first.
    fn yields(&self, at: (f32, f32), to_go: f32, id: u32) -> bool {
        self.near(at)
            .any(|&(_, theirs, other)| (theirs, other) < (to_go, id))
    }

    fn near(&self, (x, z): (f32, f32)) -> impl Iterator<Item = &((f32, f32), f32, u32)> {
        self.spots
            .iter()
            .filter(move |((sx, sz), _, _)| (sx - x).hypot(sz - z) < self.reach)
    }

    /// The nearest of these spots, by `away`, that no other has taken; or if they all are, the
    /// nearest of them all.
    fn free_first(
        &self,
        spots: Vec<(f32, f32)>,
        away: impl Fn(&(f32, f32)) -> f32,
    ) -> Option<(f32, f32)> {
        let nearest = |spots: &mut dyn Iterator<Item = (f32, f32)>| {
            spots.min_by(|a, b| away(a).total_cmp(&away(b)))
        };
        nearest(&mut spots.iter().copied().filter(|&spot| !self.taken(spot)))
            .or_else(|| nearest(&mut spots.into_iter()))
    }
}

/// Somewhere else on the sand for a harvester to drive to next: the nearest of the cells with
/// substance around where it harvests, ahead of it if it can, or once there are none far
/// enough from it there, the nearest elsewhere.
fn roam(terrain: &Terrain, unit: &Unit, claims: &Claims) -> Option<(f32, f32)> {
    let away = |&(x, z): &(f32, f32)| (x - unit.x).hypot(z - unit.z);
    let usable = |at: &(f32, f32)| away(at) >= HARVEST_LEAST_STEP && has_substance(terrain, *at);
    let around: Vec<(f32, f32)> = terrain
        .fields_within(unit.field, HARVEST_ROAM)
        .into_iter()
        .filter(|&(x, z)| (x - unit.field.0).hypot(z - unit.field.1) <= HARVEST_ROAM)
        .filter(usable)
        .filter(|&at| !claims.taken(at))
        .collect();
    // The nearest spot a short way on, ahead of it where there is one, so that it works its
    // way across the field rather than darting about it.
    let (sin, cos) = unit.heading.sin_cos();
    let ahead = |&(x, z): &&(f32, f32)| (x - unit.x) * cos + (z - unit.z) * sin > 0.0;
    let nearest = |spots: &mut dyn Iterator<Item = &(f32, f32)>| {
        spots.min_by(|a, b| away(a).total_cmp(&away(b))).copied()
    };
    if let Some(next) = nearest(&mut around.iter().filter(ahead)).or(nearest(&mut around.iter())) {
        return Some(next);
    }
    let (width, height) = terrain.extent();
    let elsewhere: Vec<(f32, f32)> = terrain
        .fields_within((unit.x, unit.z), width.max(height))
        .into_iter()
        .filter(usable)
        .collect();
    claims.free_first(elsewhere, away)
}

/// Whether it is a finished refinery of this owner's still standing.
fn is_refinery_of(u: &Unit, owner: usize) -> bool {
    u.alive && u.role.is_refinery() && u.owner == owner && !u.is_under_construction()
}

/// The nearest pad of its owner's refineries that no other harvester is using or going to.
fn free_dock(units: &[Unit], harvester: &Unit) -> Option<Dock> {
    let taken = |dock: Dock| {
        units
            .iter()
            .any(|u| u.alive && u.id != harvester.id && u.harvest.dock() == Some(dock))
    };
    let away = |(x, z): (f32, f32)| (x - harvester.x).hypot(z - harvester.z);
    units
        .iter()
        .filter(|u| is_refinery_of(u, harvester.owner))
        .flat_map(|refinery| {
            let id = refinery.id;
            refinery
                .working_pads()
                .map(move |pad| (Dock { refinery: id, pad }, refinery))
        })
        .filter(|&(dock, _)| !taken(dock))
        .min_by(|(a, from_a), (b, from_b)| {
            away(from_a.refinery_pads()[a.pad]).total_cmp(&away(from_b.refinery_pads()[b.pad]))
        })
        .map(|(dock, _)| dock)
}

/// Sends a unit somewhere, unless it is already headed there.
fn head_for(unit: &mut Unit, to: (f32, f32)) {
    if unit.destination != to {
        unit.destination = to;
        unit.reset_progress();
    }
}

/// Harvesters go about their work by themselves: out to the sand, roaming over it scooping up
/// substance as they drive, once full to a free pad of one of their owner's refineries, round
/// in front of it and backing onto it, and there emptying their load, which pays the
/// refinery's owner as it goes, before going back to the sand. `money` is each owner's.
pub fn tend_harvesters(units: &mut [Unit], terrain: &Terrain, money: &mut [i32], dt: f32) {
    let credits = |load: f32| (load * CREDITS_PER_SUBSTANCE) as i32;
    // Those a carryall is coming for leave it to the carryall.
    let fetched = fetched_by_carryalls(units);
    for i in 0..units.len() {
        let unit = units[i];
        if !unit.alive
            || unit.role != Role::Harvester
            || unit.is_replica()
            || unit.theft.is_some()
            || unit.is_stricken()
            || fetched.contains(&unit.id)
        {
            continue;
        }
        let here = (unit.x, unit.z);
        let on_sand = has_substance(terrain, here);
        let claims = Claims::of_others(units, &unit);
        // Its pad, where it is, and which way is out from it, while the refinery still stands.
        let pad = unit.harvest.dock().map(|dock| {
            units
                .iter()
                .find(|u| u.id == dock.refinery && is_refinery_of(u, unit.owner))
                .map(|refinery| {
                    let way = refinery.refinery_pad_ways()[dock.pad];
                    let front = refinery.refinery_pad_fronts()[dock.pad];
                    (
                        refinery.owner,
                        refinery.refinery_pads()[dock.pad],
                        way,
                        front,
                    )
                })
        });
        let unit = &mut units[i];
        match (unit.harvest, pad.flatten()) {
            // Stopped by the sand, it gets back to work: harvesting, or once full, emptying.
            (Harvest::Idle, _) if !unit.is_moving() => {
                if unit.load >= HARVESTER_LOAD {
                    unit.harvest = Harvest::Returning;
                } else if on_sand {
                    unit.field = here;
                    unit.harvest = Harvest::Collecting;
                } else if let Some(sand) = sand_near(terrain, here, &claims)
                    .filter(|&(x, z)| (x - here.0).hypot(z - here.1) <= BY_THE_SAND)
                {
                    unit.field = sand;
                    unit.harvest = Harvest::Seeking;
                }
            }
            // Making for where another nearer is making for too, it leaves that to the other
            // and picks a spot of its own.
            (Harvest::Seeking, _)
                if unit.is_moving()
                    && claims.yields(
                        unit.destination,
                        (unit.destination.0 - here.0).hypot(unit.destination.1 - here.1),
                        unit.id,
                    ) =>
            {
                if let Some(sand) = sand_near(terrain, unit.destination, &claims) {
                    head_for(unit, sand);
                }
            }
            (Harvest::Seeking, _) if !unit.is_moving() => {
                if on_sand {
                    unit.field = here;
                    unit.harvest = Harvest::Collecting;
                } else if let Some(sand) = sand_near(terrain, unit.field, &claims) {
                    head_for(unit, sand);
                } else {
                    unit.harvest = Harvest::Idle;
                }
            }
            (Harvest::Collecting, _) if unit.load >= HARVESTER_LOAD => {
                unit.harvest = Harvest::Returning;
            }
            (Harvest::Returning, _) if unit.load <= 0.0 => {
                unit.harvest = Harvest::Seeking;
            }
            (Harvest::Returning, _) => {
                let unit = *unit;
                if let Some(dock) = free_dock(units, &unit) {
                    units[i].harvest = Harvest::ToPad(dock);
                } else if let Some(refinery) = units
                    .iter()
                    .filter(|u| is_refinery_of(u, unit.owner))
                    .min_by(|a, b| {
                        let away = |u: &Unit| (u.x - unit.x).hypot(u.z - unit.z);
                        away(a).total_cmp(&away(b))
                    })
                {
                    // All taken: it waits out in front of the nearest, its own spot for each.
                    let (out_x, out_z) = refinery.facing.way_out();
                    let (sin, cos) = (unit.id as f32 * 2.4).sin_cos();
                    let wait = (
                        refinery.x + out_x * REFINERY_WAITS + cos * 67.88,
                        refinery.z + out_z * REFINERY_WAITS + sin * 67.88,
                    );
                    head_for(&mut units[i], wait);
                }
            }
            // On its way to the next spot, its scoop up.
            (Harvest::Collecting, _) if unit.is_moving() => unit.eating = 0.0,
            (Harvest::Collecting, _) if !on_sand => {
                unit.eating = 0.0;
                unit.harvest = Harvest::Seeking;
            }
            // Stopped on the sand, it lowers its scoop, eats the spot and raises it again.
            (Harvest::Collecting, _) if unit.eating < EAT_SECONDS => {
                unit.eating += dt;
                let rate = HARVESTER_LOAD / HARVEST_SECONDS;
                unit.load = (unit.load + rate * dt).min(HARVESTER_LOAD);
            }
            (Harvest::Collecting, _) => {
                unit.eating = 0.0;
                if let Some(next) = roam(terrain, unit, &claims) {
                    // Off to another field: it harvests about that one from now on.
                    if (next.0 - unit.field.0).hypot(next.1 - unit.field.1) > HARVEST_ROAM {
                        unit.field = next;
                    }
                    head_for(unit, next);
                }
            }
            // Its refinery is gone, or someone else's now: it looks for another.
            (
                Harvest::ToPad(_) | Harvest::Turning(_) | Harvest::Backing(_) | Harvest::Dumping(_),
                None,
            ) => {
                unit.harvest = Harvest::Returning;
                unit.destination = here;
            }
            (Harvest::ToPad(dock), Some((_, _, _, front))) => {
                if unit.is_moving() {
                    head_for(unit, front);
                } else if (front.0 - unit.x).hypot(front.1 - unit.z) < 22.63 {
                    unit.harvest = Harvest::Turning(dock);
                } else {
                    // Held up on its way: it sets off again.
                    unit.destination = front;
                    unit.reset_progress();
                }
            }
            (Harvest::Turning(dock), Some((_, _, (out_x, out_z), _))) => {
                let turn = turn_between(unit.heading, out_z.atan2(out_x));
                let most = unit.role.turn_rate() * dt;
                unit.heading += turn.clamp(-most, most);
                if turn.abs() <= most {
                    unit.harvest = Harvest::Backing(dock);
                }
                unit.destination = here;
            }
            (Harvest::Backing(dock), Some((_, (x, z), _, _))) => {
                let (dx, dz) = (x - unit.x, z - unit.z);
                let left = dx.hypot(dz);
                let step = BACKING_SPEED * dt;
                if left <= step + ON_PAD {
                    (unit.x, unit.z) = (x, z);
                    unit.harvest = Harvest::Dumping(dock);
                } else {
                    unit.x += dx / left * step;
                    unit.z += dz / left * step;
                }
                // Its tracks run backwards.
                unit.stride -= step.min(left);
                unit.y = terrain.height_at(unit.x, unit.z);
                settle_lean(unit, terrain, dt);
                unit.destination = (unit.x, unit.z);
            }
            (Harvest::Dumping(_), Some((owner, _, _, front))) => {
                let before = unit.load;
                unit.load = (unit.load - HARVESTER_LOAD / DUMP_SECONDS * dt).max(0.0);
                if let Some(money) = money.get_mut(owner) {
                    *money += credits(before) - credits(unit.load);
                }
                unit.destination = here;
                if unit.load <= 0.0 {
                    // Empty: it drives off its pad, and back to the sand.
                    unit.harvest = Harvest::Seeking;
                    unit.destination = front;
                    unit.reset_progress();
                }
            }
            _ => {}
        }
    }
    make_way_for_harvesters(units, terrain);
}

/// How far ahead of a harvester on its way to a refinery its owner's units give way to it.
const GIVE_WAY_AHEAD: f32 = 8.0 * CELL_SIDE;

/// Those of a harvester's owner standing idle on the ground in its way to a refinery, and so
/// onto its pad, step off it to the nearer side, as far as it takes to let it by, once it comes
/// within `GIVE_WAY_AHEAD` of them.
fn make_way_for_harvesters(units: &mut [Unit], terrain: &Terrain) {
    for h in 0..units.len() {
        let harvester = units[h];
        if !harvester.alive || harvester.role != Role::Harvester {
            continue;
        }
        let here = (harvester.x, harvester.z);
        let pad = harvester.harvest.dock().and_then(|dock| {
            units
                .iter()
                .find(|u| u.id == dock.refinery && is_refinery_of(u, harvester.owner))
                .map(|refinery| refinery.refinery_pads()[dock.pad])
        });
        let legs = match (harvester.harvest, pad) {
            (Harvest::ToPad(_), Some(pad)) => {
                vec![(here, harvester.destination), (harvester.destination, pad)]
            }
            (Harvest::Turning(_) | Harvest::Backing(_), Some(pad)) => vec![(here, pad)],
            (Harvest::Returning, _) if harvester.is_moving() => vec![(here, harvester.destination)],
            _ => continue,
        };
        for i in 0..units.len() {
            let unit = units[i];
            if i == h
                || !unit.can_step_aside(harvester.owner)
                || (unit.x - here.0).hypot(unit.z - here.1) > GIVE_WAY_AHEAD
            {
                continue;
            }
            let clear = harvester.radius() + unit.radius() + AVOID_MARGIN / 2.0;
            let Some((from, to)) = legs
                .iter()
                .copied()
                .find(|&(from, to)| distance_to_segment((unit.x, unit.z), from, to) < clear)
            else {
                continue;
            };
            // The nearest point of its way, and which way is off it from there.
            let (dx, dz) = (to.0 - from.0, to.1 - from.1);
            let long = dx.hypot(dz).max(f32::EPSILON);
            let t =
                (((unit.x - from.0) * dx + (unit.z - from.1) * dz) / (long * long)).clamp(0.0, 1.0);
            let near = (from.0 + dx * t, from.1 + dz * t);
            let side = if (unit.x - from.0) * dz - (unit.z - from.1) * dx >= 0.0 {
                1.0
            } else {
                -1.0
            };
            let off = (dz / long * side, -dx / long * side);
            let Some(spot) = [1.0, -1.0]
                .into_iter()
                .map(|way| (near.0 + off.0 * way * clear, near.1 + off.1 * way * clear))
                .find(|&(x, z)| unit.can_enter(terrain, x, z))
            else {
                continue;
            };
            units[i].destination = spot;
            units[i].reset_progress();
        }
    }
}

/// How long a harvester's way has to be for a carryall to take it there instead: the rules'
/// `MinCarryTileDist` of 10 tiles, past which GAME.EXE's harvester calls for one (0x56b37c).
const LIFT_WORTH: f32 = 10.0 * CELL_SIDE;
/// How near a carryall coming for a harvester has to be for the harvester to stop for it.
const WAIT_FOR_LIFT: f32 = 135.8;
/// How far past the map's edge a carryall bringing a harvester comes from and goes back to.
const PAST_THE_EDGE: f32 = 271.5;

/// Whether this carryall would get this harvester where it is going sooner than it would drive
/// there itself, counting flying over for it and winching it up and down.
fn lift_is_quicker(carrier: &Unit, harvester: &Unit) -> bool {
    let away = (harvester.x - carrier.x).hypot(harvester.z - carrier.z);
    let way = harvester.remaining();
    let winching = 2.0 * hang_height(harvester) / WINCH_SPEED;
    (away + way) / carrier.speed() + winching < way / harvester.speed()
}

/// Whether this harvester of this owner's has a long way to go, wherever it is going, and could
/// be carried there.
fn wants_a_lift(unit: &Unit, owner: usize) -> bool {
    could_be_lifted(unit, owner) && unit.remaining() > LIFT_WORTH
}

/// Whether this is a harvester of this owner's that a carryall could pick up now: anywhere but
/// on or onto a refinery's pad.
fn could_be_lifted(unit: &Unit, owner: usize) -> bool {
    unit.alive
        && unit.owner == owner
        && unit.role == Role::Harvester
        && unit.theft.is_none()
        && !unit.harvest.is_docked()
}

/// How high above the ground a vehicle hangs under a carryall.
fn hang_height(vehicle: &Unit) -> f32 {
    let [_, height, _] = vehicle.role.original_size(vehicle.house);
    CRUISE_ALTITUDE - (height + HANGS_CLEAR).max(HANGS_BELOW)
}

/// The ids of the harvesters carryalls are on their way to pick up.
fn fetched_by_carryalls(units: &[Unit]) -> Vec<u32> {
    units
        .iter()
        .filter(|u| u.alive)
        .filter_map(|u| match u.lift {
            Some(Lift::Fetch { harvester, .. }) => Some(harvester),
            _ => None,
        })
        .collect()
}

/// Carryalls see to their owner's harvesters by themselves. One with nothing to do circles
/// where it is until a harvester has a long way to go and it is nearer to that harvester than
/// the harvester is to where it is going. Then it goes for it, the harvester waiting once it is
/// near, picks it up and puts it down where it was going, and circles there. Each takes the
/// nearest of the harvesters no other carryall is going for, one after another. One that only
/// came to bring a harvester flies off the map once it has, and is gone.
pub fn tend_carryalls(units: &mut Vec<Unit>, terrain: &Terrain) {
    for i in 0..units.len() {
        let carrier = units[i];
        if !carrier.alive || carrier.role != Role::Carryall {
            continue;
        }
        let here = (carrier.x, carrier.z);
        let away = |u: &Unit| (u.x - here.0).hypot(u.z - here.1);
        match carrier.lift {
            None => {
                let gone_for = fetched_by_carryalls(units);
                let wanted = units
                    .iter()
                    .filter(|u| {
                        wants_a_lift(u, carrier.owner)
                            && lift_is_quicker(&carrier, u)
                            && !gone_for.contains(&u.id)
                    })
                    .min_by(|a, b| away(a).total_cmp(&away(b)))
                    .copied();
                if let Some(harvester) = wanted {
                    units[i].lift = Some(Lift::Fetch {
                        harvester: harvester.id,
                        to: harvester.destination,
                    });
                    units[i].destination = (harvester.x, harvester.z);
                }
            }
            Some(Lift::Fetch { harvester, to }) => {
                let found = units
                    .iter()
                    .position(|u| u.id == harvester && could_be_lifted(u, carrier.owner));
                let nearly_there =
                    |h: usize| (to.0 - units[h].x).hypot(to.1 - units[h].z) < LIFT_WORTH / 2.0;
                let Some(h) = found.filter(|&h| !nearly_there(h)) else {
                    // Gone, no longer on its way anywhere, or nearly there: it is not needed.
                    units[i].lift = None;
                    units[i].destination = here;
                    continue;
                };
                let over = (units[h].x, units[h].z);
                units[i].destination = over;
                let near = away(&units[h]);
                if near > WAIT_FOR_LIFT {
                    // It may have been sent somewhere else meanwhile; but once it has stopped
                    // to wait, coming round again does not make it think it is there.
                    if units[h].is_moving() {
                        let to = units[h].destination;
                        units[i].lift = Some(Lift::Fetch { harvester, to });
                    }
                } else if near > LIFT_REACH {
                    units[h].destination = over;
                } else {
                    units[h].theft = Some(Theft {
                        carrier: carrier.id,
                        struggle: 0.0,
                    });
                    units[h].selected = false;
                    units[h].stand_down();
                    let carrier = &mut units[i];
                    (carrier.carrying, carrier.unloading) = (true, true);
                    carrier.destination = to;
                    carrier.lift = Some(Lift::Deliver { then_leaves: false });
                }
            }
            Some(Lift::Deliver { then_leaves }) if !carrier.carrying => {
                (units[i].lift, units[i].destination) = if then_leaves {
                    (Some(Lift::Leave), past_the_edge(terrain, here))
                } else {
                    (None, here)
                };
            }
            Some(Lift::Deliver { .. } | Lift::Leave) => {}
        }
    }
    units.retain(|u| u.lift != Some(Lift::Leave) || u.is_moving());
}

/// The nearest point to this one a little past the map's edge, out along the grid.
fn past_the_edge(terrain: &Terrain, (x, z): (f32, f32)) -> (f32, f32) {
    let (u, v) = world_to_grid(x, z);
    let (last_u, last_v) = terrain.cells();
    let (last_u, last_v) = (last_u as f32, last_v as f32);
    let past = PAST_THE_EDGE / CELL_SIDE;
    let edges = [
        (u, (-past, v)),
        (last_u - u, (last_u + past, v)),
        (v, (u, -past)),
        (last_v - v, (u, last_v + past)),
    ];
    let (_, (u, v)) = edges
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("there are four edges");
    grid_to_world(u, v)
}

/// How many free spots in front of a refinery a carryall looks over for one clear of buildings.
const DROP_TRIES: usize = 60;

/// Brings the owner of a refinery a harvester for it, for nothing: a carryall with the
/// harvester under it flies in from past the nearest edge of the map and puts it down in front
/// of the refinery. Then the carryall either stays, its owner's from then on, or flies off
/// again. The harvester goes out to the nearest sand. `ids` are the carryall's and the
/// harvester's.
pub fn deliver_harvester(
    units: &mut Vec<Unit>,
    terrain: &Terrain,
    (refinery, stays): (usize, bool),
    ids: (u32, u32),
) {
    let refinery = units[refinery];
    let (out_x, out_z) = refinery.facing.way_out();
    let front = (
        refinery.x + out_x * REFINERY_WAITS,
        refinery.z + out_z * REFINERY_WAITS,
    );
    let side = (refinery.owner, refinery.color);
    let what = (Role::Harvester, refinery.house);
    let drop = deliver_by_carryall(units, terrain, what, side, (front, stays), ids);
    if let Some(harvester) = units.last_mut().filter(|u| u.id == ids.1) {
        harvester.field = terrain.nearest_field(drop).unwrap_or(drop);
    }
}

/// Has a carryall fly in from past the nearest edge of the map with a new unit of this role
/// and house under it, for this owner and color, and put it down as near this place as there
/// is room. Then the carryall either stays, its owner's from then on, or flies off again.
/// `ids` are the carryall's and the unit's. Returns where it puts it down.
pub fn deliver_by_carryall(
    units: &mut Vec<Unit>,
    terrain: &Terrain,
    (role, house): (Role, Faction),
    side: (usize, TeamColor),
    (to, stays): ((f32, f32), bool),
    ids: (u32, u32),
) -> (f32, f32) {
    // Put down as near there as there is room, clear of everyone, of every building's
    // squares and of the map's edge, which the carryall would otherwise stop short of.
    let taken = spots_taken(units, false);
    let room = role.radius();
    let clear = |spot: (f32, f32)| {
        let inside = [(-room, 0.0), (room, 0.0), (0.0, -room), (0.0, room)]
            .iter()
            .all(|&(dx, dz)| terrain.on_map(spot.0 + dx, spot.1 + dz));
        inside
            && units
                .iter()
                .filter(|u| u.alive)
                .filter_map(Unit::plot)
                .all(|plot| plot.distance_from(spot) > room)
    };
    let drop = find_slots(terrain, units, to, DROP_TRIES, &taken, Going::Driving)
        .into_iter()
        .find(|&spot| clear(spot))
        .or_else(|| terrain.nearest_walkable(Going::Driving, to))
        .unwrap_or(to);
    let from = past_the_edge(terrain, to);
    place_unit(
        units,
        terrain,
        from,
        Role::Carryall,
        WeaponKind::Unarmed,
        side,
        ids.0,
    );
    place_unit(units, terrain, from, role, role.weapon(), side, ids.1);
    let [.., carrier, carried] = &mut units[..] else {
        return drop;
    };
    carrier.join_house(house);
    carrier.heading = (drop.1 - from.1).atan2(drop.0 - from.0);
    (carrier.carrying, carrier.unloading) = (true, true);
    carrier.destination = drop;
    carrier.lift = Some(Lift::Deliver {
        then_leaves: !stays,
    });
    carried.join_house(house);
    carried.heading = carrier.heading;
    carried.altitude = hang_height(carried);
    carried.theft = Some(Theft {
        carrier: ids.0,
        struggle: 0.0,
    });
    drop
}

/// The first of this owner's finished refineries, if they have fewer harvesters than
/// refineries, counting those on their way under carryalls.
pub fn short_of_harvesters(units: &[Unit], owner: usize) -> Option<(usize, usize)> {
    let harvesters = units
        .iter()
        .filter(|u| u.alive && u.owner == owner && u.role == Role::Harvester)
        .count();
    let mut refineries = (0..units.len()).filter(|&i| is_refinery_of(&units[i], owner));
    let first = refineries.next()?;
    let wanted = 1 + refineries.count();
    (harvesters < wanted).then(|| (first, wanted - harvesters))
}

/// A crate lying on the battlefield, for whoever reaches it first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crate {
    pub x: f32,
    pub z: f32,
    pub kind: CrateKind,
    /// What is in it.
    pub gift: Gift,
    /// Seconds until it is gone, if nobody reaches it first.
    pub left: f32,
}

/// What a crate holds: credits, or a unit that steps out of it for whoever opened it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gift {
    Money(i32),
    Unit(Role),
}

/// The kinds of crate the original's rules have, each looking as it does and holding its own
/// gift. A leech's and a NIAB tank's are left out, having no units of ours to hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrateKind {
    /// A bunch of boxes of credits.
    Money,
    /// An Imperial sarcophagus with a Sardaukar in it.
    Sardaukar,
    /// A Tleilaxu egg with a contaminator in it.
    Contaminator,
    /// An Ixian pod with an infiltrator in it.
    Infiltrator,
    /// A Tleilaxu transport's crate with a leech in it.
    Leech,
}

impl CrateKind {
    /// Each kind with the rules' names for crates of it.
    const NAMED: [(CrateKind, &'static [&'static str]); 5] = [
        (CrateKind::Money, &["MoneyCrate"]),
        (
            CrateKind::Sardaukar,
            &["SardaukarCrate", "ADVSardaukarCrate"],
        ),
        (CrateKind::Contaminator, &["ContaminatorCrate"]),
        // The rules hand a projector's crate an infiltrator too.
        (
            CrateKind::Infiltrator,
            &["InfiltratorCrate", "ProjectorCrate"],
        ),
        (CrateKind::Leech, &["LeechCrate"]),
    ];

    /// The kind of crate of this name in the rules, if it is one of ours.
    pub fn named(name: &str) -> Option<Self> {
        Self::NAMED
            .into_iter()
            .find(|(_, names)| names.contains(&name))
            .map(|(kind, _)| kind)
    }

    /// What one of the map's own holds, as the rules' `CrateGiftObject` says: a money crate
    /// their `CASH2000`.
    pub fn gift(self) -> Gift {
        match self {
            CrateKind::Money => Gift::Money(2000),
            CrateKind::Sardaukar => Gift::Unit(Role::ImSardaukar),
            CrateKind::Contaminator => Gift::Unit(Role::TlContaminator),
            CrateKind::Infiltrator => Gift::Unit(Role::IxInfiltrator),
            CrateKind::Leech => Gift::Unit(Role::TlLeech),
        }
    }
}

/// How near a unit on the ground has to come to a crate to pick it up.
const CRATE_REACH: f32 = 36.2;

/// Opens the crates that a unit on the ground has reached, paying each one's money to that
/// unit's owner, and takes away those left lying too long. Returns the crates opened and by
/// whose unit, in turn, for what else is in them to be let out.
pub fn open_crates(
    units: &[Unit],
    crates: &mut Vec<Crate>,
    money: &mut [i32],
    dt: f32,
) -> Vec<(usize, Crate)> {
    let mut opened = Vec::new();
    crates.retain_mut(|found| {
        found.left -= dt;
        if found.left <= 0.0 {
            return false;
        }
        let finder = units.iter().find(|u| {
            u.alive
                && matches!(u.kind, UnitKind::Infantry | UnitKind::Vehicle)
                && u.theft.is_none()
                && (u.x - found.x).hypot(u.z - found.z) <= CRATE_REACH + u.radius()
        });
        let Some(finder) = finder else {
            return true;
        };
        if let (Gift::Money(credits), Some(money)) = (found.gift, money.get_mut(finder.owner)) {
            *money += credits;
        }
        opened.push((finder.owner, *found));
        false
    });
    opened
}

/// Has each Fedaykin with his thumper down call his worm, and each worm rider ride on: once
/// the thumper's wait is over he is the worm's rider, in his place, as GAME.EXE swaps him for
/// his `Resource` (0x5662a9); once the ride is over he is a Fedaykin again where the worm sank
/// (0x5720ba). A rider with nothing to do wanders off to sand somewhere, as the original's
/// heads for a place on the map by chance.
fn ride_worms(units: &mut [Unit], terrain: &Terrain, dt: f32) {
    for unit in units.iter_mut().filter(|u| u.alive) {
        unit.worm_ride = match unit.worm_ride {
            WormRide::Off => WormRide::Off,
            WormRide::Thumping { left, .. } if left <= dt => {
                become_role(unit, Role::WormRider);
                WormRide::Riding(0.0)
            }
            WormRide::Thumping { left, signed } => WormRide::Thumping {
                left: left - dt,
                signed,
            },
            WormRide::Riding(since) if since + dt >= RIDE_SECONDS => {
                become_role(unit, Role::FrAdvFremen);
                WormRide::Off
            }
            WormRide::Riding(since) => {
                if unit.target.is_none() && !unit.is_moving() {
                    wander(unit, terrain);
                }
                WormRide::Riding(since + dt)
            }
        };
    }
}

/// Sends a worm rider off to sand by chance, a few tries at a place on the map.
fn wander(unit: &mut Unit, terrain: &Terrain) {
    let (width, height) = terrain.extent();
    let mut random = unit.id.wrapping_mul(2_654_435_761) ^ unit.x.to_bits() ^ unit.z.to_bits();
    for _ in 0..8 {
        let at = (
            next_random(&mut random) * width,
            next_random(&mut random) * height,
        );
        if terrain.can_go(Going::Burrowing, at.0, at.1) {
            unit.destination = at;
            unit.reset_progress();
            return;
        }
    }
}

/// Makes it a unit of another kind where it stands, whole, as GAME.EXE puts one in another's
/// place: a Fedaykin and the worm he rides.
fn become_role(unit: &mut Unit, role: Role) {
    unit.role = role;
    unit.kind = role.kind();
    unit.heavy = unit.kind == UnitKind::Vehicle;
    unit.deployed = false;
    unit.weapon = role.weapon();
    unit.health = unit.max_health();
    unit.cooldown = 0.0;
    unit.target = None;
    unit.destination = (unit.x, unit.z);
}

/// How long a Fedaykin's thumper calls for, by chance, from his id and where he stands.
fn thumping_seconds(unit: &Unit) -> f32 {
    let mut random = unit.id.wrapping_mul(2_246_822_519) ^ unit.x.to_bits() ^ unit.z.to_bits();
    THUMP_LEAST + next_random(&mut random) * THUMP_MORE
}

/// What a leech takes from the vehicle it feeds on each second, the `ShieldHealth` its
/// `Leech_B` gives for it: 2 an update. And how much of its vehicle's own side's fire it takes
/// before it dies, its `Health` of 200.
const LEECH_DRAIN: f32 = 2.0 * UPDATES_PER_SECOND;
pub const LEECH_LIFE: f32 = 200.0;

/// Has each leech feed on its vehicle, its own health going, as GAME.EXE's (0x55ec80): drained
/// to nothing, the vehicle dies, to bring out a new leech.
fn feed_leeches(units: &mut [Unit], dt: f32) {
    for unit in units.iter_mut().filter(|u| u.alive) {
        let Some(leech) = &mut unit.leech else {
            continue;
        };
        unit.health -= LEECH_DRAIN * dt;
        if unit.health <= 0.0 {
            leech.drained = true;
            unit.alive = false;
            unit.selected = false;
        }
    }
}

/// Each vehicle a leech drained to death brings out a new leech, of the leech's side, where it
/// stood and facing its way, as GAME.EXE's does.
pub fn hatch_leeches(units: &mut Vec<Unit>, terrain: &Terrain, next_id: &mut u32) {
    for i in 0..units.len() {
        let host = units[i];
        let Some(leech) = host.leech.filter(|leech| leech.drained && !host.alive) else {
            continue;
        };
        units[i].leech = None;
        let role = Role::TlLeech;
        let side = (leech.owner, leech.color);
        place_unit(
            units,
            terrain,
            (host.x, host.z),
            role,
            role.weapon(),
            side,
            *next_id,
        );
        *next_id += 1;
        if let Some(hatched) = units.last_mut() {
            hatched.heading = host.heading;
        }
    }
}

/// How near an enemy soldier has to be for an elite Sardaukar to take its knife to him: its
/// rules' own `MaxRange` of 5 tiles.
const KNIFE_REACH: f32 = 5.0 * CELL_SIDE;

/// Has each elite Sardaukar draw its knife on the enemy soldier it is after, or on the nearest
/// it sees within `KNIFE_REACH` if it is after nobody, and go up to him; and take up its laser
/// otherwise. GAME.EXE's own class for it (0x5664b0) has its knife used, and its gun held, on
/// a soldier that near.
fn draw_knives(units: &mut [Unit], teams: &Relations) {
    for i in 0..units.len() {
        let unit = units[i];
        if unit.role != Role::ImAdvSardaukar || !unit.alive || unit.is_stricken() {
            continue;
        }
        let near = |other: &Unit| {
            other.alive
                && other.kind == UnitKind::Infantry
                && are_enemies(teams, unit.owner, other.owner)
                && !other.hidden_from(unit.owner, teams)
                && (other.x - unit.x).hypot(other.z - unit.z) <= KNIFE_REACH
        };
        let after = match unit.target {
            Some(Target::Unit(id) | Target::Forced(id)) => units.iter().find(|u| u.id == id),
            _ => None,
        };
        let blade = match (unit.target, after) {
            (Some(_), after) => after.filter(|u| near(u)).map(|u| u.id),
            (None, _) => units
                .iter()
                .filter(|u| near(u))
                .min_by(|a, b| {
                    let away = |u: &&Unit| (u.x - unit.x).hypot(u.z - unit.z);
                    away(a).total_cmp(&away(b))
                })
                .map(|u| u.id),
        };
        let fighter = &mut units[i];
        match blade {
            Some(id) => {
                fighter.weapon = WeaponKind::Pistol;
                fighter.go_after(id);
            }
            None => fighter.weapon = WeaponKind::Laser,
        }
    }
}

/// Takes each replica on through its life: it comes into sight, lasts its time, and fades away
/// once that is up, its projector is gone or another side's unit comes upon it, to be gone
/// itself at the end.
fn age_replicas(units: &mut [Unit], dt: f32) {
    for i in 0..units.len() {
        let Some(mut replica) = units[i].replica else {
            continue;
        };
        let projector = replica.projector;
        let projected = units.iter().any(|u| u.alive && u.id == projector);
        replica.left -= dt;
        replica.phase = match replica.phase {
            Projection::Appearing(since) if since + dt >= REPLICA_APPEARS_SECONDS => {
                Projection::Steady
            }
            Projection::Appearing(since) => Projection::Appearing(since + dt),
            Projection::Steady
                if replica.left <= 0.0
                    || !projected
                    || units.iter().any(|u| units[i].is_come_upon_by(u)) =>
            {
                Projection::Fading(0.0)
            }
            Projection::Steady => Projection::Steady,
            Projection::Fading(since) => Projection::Fading(since + dt),
        };
        let unit = &mut units[i];
        unit.replica = Some(replica);
        if matches!(replica.phase, Projection::Fading(since) if since >= REPLICA_FADES_SECONDS) {
            unit.alive = false;
            unit.selected = false;
        }
    }
}

/// Where a projector's replica of a unit comes up, right before it, and where it then goes, to
/// stand clear of the next one: further on the more tiles it takes (0x56ff30).
fn replica_places(projector: &Unit, copied: &Unit) -> [(f32, f32); 2] {
    let beyond = copied.radius() - CELL_SIDE / 2.0;
    [REPLICA_AHEAD, REPLICA_GOES_AHEAD + beyond].map(|ahead| (projector.x, projector.z + ahead))
}

/// Whether anything of a unit is in the box about `at` reaching `across` along x and `along`
/// along z: a building's solid squares, or what a unit on the ground takes, a tenth of a tile
/// in from its edges as GAME.EXE has it (0x55cdd0).
fn is_in_box(unit: &Unit, at: (f32, f32), (across, along): (f32, f32)) -> bool {
    const EDGE: f32 = 0.1 * CELL_SIDE;
    let touches = |(x, z): (f32, f32), reach: f32| {
        (x - at.0).abs() < across + reach && (z - at.1).abs() < along + reach
    };
    if unit.kind.is_building() {
        unit.blocking_squares().any(|(u, v)| {
            touches(
                grid_to_world(u as f32 + 0.5, v as f32 + 0.5),
                CELL_SIDE / 2.0,
            )
        })
    } else {
        unit.altitude <= 0.0 && touches((unit.x, unit.z), unit.radius() - EDGE)
    }
}

/// Whether a projector has room for a replica of this unit, as GAME.EXE's looks: nothing on
/// the three tiles by three before it, which it could drive on itself (0x56fe90), and where the
/// replica goes on to, nothing that will not make way: no building, enemy, or unit dug in
/// (0x56ff30).
pub fn has_room_to_project(
    units: &[Unit],
    terrain: &Terrain,
    teams: &Relations,
    projector: &Unit,
    copied: &Unit,
) -> bool {
    let [up, on] = replica_places(projector, copied);
    let reach = projector.radius();
    let drivable = (-1..=1).all(|across| {
        (-1..=1).all(|along| {
            let (across, along) = (across as f32 * CELL_SIDE, along as f32 * CELL_SIDE);
            terrain.can_go(projector.kind.going(), up.0 + across, up.1 + along)
        })
    });
    let stays = |u: &Unit| {
        u.kind.is_building() || u.deployed || are_enemies(teams, projector.owner, u.owner)
    };
    drivable
        && terrain.on_map(on.0, on.1 + copied.radius())
        && !units
            .iter()
            .filter(|u| u.alive && u.id != projector.id)
            .any(|u| {
                is_in_box(u, up, (reach, reach))
                    || (stays(u) && is_in_box(u, on, (reach, copied.radius())))
            })
}

/// Each deployed projector sent at a unit projects a replica of it, if it still can and there
/// is room for it: a unit of the same kind and house, its owner's, facing its way, drawn in the
/// colors of what it copies, which comes out of it and goes on past, as GAME.EXE's projector
/// makes one (0x57018e). Each is sent once.
pub fn project_replicas(
    units: &mut Vec<Unit>,
    terrain: &Terrain,
    teams: &Relations,
    next_id: &mut u32,
) {
    for i in 0..units.len() {
        let Some(id) = units[i].projecting.take() else {
            continue;
        };
        let projector = units[i];
        let Some(&copied) = units
            .iter()
            .find(|u| u.id == id && projector.can_project(u))
        else {
            continue;
        };
        if !has_room_to_project(units, terrain, teams, &projector, &copied) {
            continue;
        }
        let [up, on] = replica_places(&projector, &copied);
        let role = copied.role;
        let side = (projector.owner, projector.color);
        place_unit(units, terrain, up, role, role.weapon(), side, *next_id);
        *next_id += 1;
        if let Some(replica) = units.last_mut() {
            replica.house = copied.house;
            replica.heading = projector.heading;
            // It stops once this near, and is to be clear of the next one there.
            replica.destination = (on.0, on.1 + ARRIVED);
            replica.replica = Some(Replica {
                projector: projector.id,
                looks: copied.color,
                phase: Projection::Appearing(0.0),
                left: REPLICA_LIFESPAN_SECONDS,
                fresh: true,
            });
        }
    }
}

/// Advances every unit by `dt` seconds. Units killed meanwhile are left marked as not alive.
pub fn advance(units: &mut [Unit], terrain: &Terrain, teams: &Relations, dt: f32) {
    age_replicas(units, dt);
    draw_knives(units, teams);
    feed_leeches(units, dt);
    ride_worms(units, terrain, dt);
    for unit in units.iter_mut() {
        // What a worm has caught goes nowhere and does nothing, whatever it is told.
        if unit.caught.is_some() {
            unit.destination = (unit.x, unit.z);
            unit.target = None;
            unit.guard = None;
            unit.way = None;
        }
        unit.constructing = (unit.constructing - dt).max(0.0);
        unit.let_out += dt;
        go_on_deploying(unit, dt);
        set_up_or_pack(unit, dt);
        unit.mend_shield(dt);
        unit.come_back(dt);
        unit.wear_off(dt);
        unit.on_inf_rock = unit.kind == UnitKind::Infantry
            && unit.altitude <= 0.0
            && terrain.ground_at(unit.x, unit.z) == Ground::InfRock;
        unit.seen_moving = if unit.role.stealthed_when_still() && unit.is_moving() {
            STEALTH_DELAY
        } else {
            (unit.seen_moving - dt).max(0.0)
        };
        if unit.role == Role::Refinery {
            unit.popped = (unit.popped + dt / REFINERY_PAD_SLIDES).min(1.0);
        }
    }
    go_through_portals(units, terrain, dt);
    // What lands looks out for enemies first, so as not to set off for a pad with one by it.
    alert_landers(units, teams);
    tend_pads(units, terrain, dt);
    rush_to_the_hurt(units, teams);
    run_down_the_near(units, teams);
    keep_guard(units, teams);
    drive_the_stricken(units, terrain, teams);
    chase_targets(units, terrain, teams);
    // Spheres only start to overlap when something moves.
    if !units
        .iter()
        .any(|u| u.is_moving() || u.is_settling() || u.is_rising_to_fight())
    {
        return;
    }
    let (steps, step_seconds) = substeps(dt);
    for _ in 0..steps {
        step(units, terrain, teams, step_seconds);
        chase_targets(units, terrain, teams);
    }
}

/// What a palace's superweapon has in its power does as that has it do, whatever it was told:
/// what the hawk struck makes for the nearest edge of the map, and what the lightning struck
/// goes after the nearest of its own side's units and buildings it can see and fire on.
fn drive_the_stricken(units: &mut [Unit], terrain: &Terrain, teams: &Relations) {
    for i in 0..units.len() {
        let unit = units[i];
        if !unit.alive {
            continue;
        }
        if unit.fleeing > 0.0 {
            units[i].target = None;
            units[i].guard = None;
            units[i].destination = nearest_edge(terrain, (unit.x, unit.z));
        } else if unit.berserk > 0.0 {
            let going_after = |u: &Unit| {
                u.id != unit.id
                    && u.owner != NEUTRAL
                    && are_friends(teams, unit.owner, u.owner)
                    && unit.can_fire_on(u)
            };
            let on_one = matches!(unit.target, Some(Target::Forced(id))
                if units.iter().any(|u| u.id == id && going_after(u)));
            if on_one {
                continue;
            }
            let reach = if unit.kind.is_building() {
                unit.range()
            } else {
                unit.sight()
            };
            let nearest = units
                .iter()
                .filter(|u| going_after(u))
                .map(|u| (u.id, (u.x - unit.x).hypot(u.z - unit.z) - u.radius()))
                .filter(|&(_, away)| away <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            units[i].guard = None;
            match nearest {
                Some((id, _)) => units[i].target = Some(Target::Forced(id)),
                None => units[i].stand_down(),
            }
        }
    }
}

/// The point on the map nearest a point on it, just inside its nearest edge.
fn nearest_edge(terrain: &Terrain, (x, z): (f32, f32)) -> (f32, f32) {
    let (width, depth) = terrain.extent();
    let inside = FLED_REACH / 2.0;
    [
        (x, inside, z),
        (x, depth - inside, depth - z),
        (inside, z, x),
        (width - inside, z, width - x),
    ]
    .into_iter()
    .min_by(|a, b| a.2.total_cmp(&b.2))
    .map_or((x, z), |(x, z, _)| (x, z))
}

/// The units fleeing the battle that have come to the edge of the map, by id: they go over it
/// and are gone.
pub fn fled_off_the_map(units: &[Unit], terrain: &Terrain) -> Vec<u32> {
    let (width, depth) = terrain.extent();
    units
        .iter()
        .filter(|u| {
            let edge = u.x.min(width - u.x).min(u.z).min(depth - u.z);
            u.alive && u.fleeing > 0.0 && edge <= FLED_REACH
        })
        .map(|u| u.id)
        .collect()
}

/// NIAB tanks go on through their portals: into it, then out of it where they were sent, as
/// long as they can stand there, its portal shut then, and asleep for a while.
fn go_through_portals(units: &mut [Unit], terrain: &Terrain, dt: f32) {
    for unit in units.iter_mut().filter(|u| u.alive) {
        unit.teleport = match unit.teleport {
            Teleport::Leaving { to, since } if since + dt >= PORTAL_IN_SECONDS => {
                if terrain.can_walk(to.0, to.1) {
                    (unit.x, unit.z) = to;
                    unit.y = terrain.height_at(to.0, to.1);
                }
                unit.destination = (unit.x, unit.z);
                unit.reset_progress();
                Teleport::Arriving(0.0)
            }
            Teleport::Leaving { to, since } => Teleport::Leaving {
                to,
                since: since + dt,
            },
            // Out, it has its portal shut again.
            Teleport::Arriving(since) if since + dt >= PORTAL_OUT_SECONDS => {
                if unit.deployed {
                    switch_deployed(unit);
                }
                Teleport::Asleep(TELEPORT_SLEEP_SECONDS)
            }
            Teleport::Arriving(since) => Teleport::Arriving(since + dt),
            Teleport::Asleep(left) if left <= dt => Teleport::Ready,
            Teleport::Asleep(left) => Teleport::Asleep(left - dt),
            Teleport::Ready => Teleport::Ready,
        };
    }
}

/// Sends the selected NIAB tanks with their portals open there at once, through them, if they
/// are ready; and says whether any was sent.
fn teleport_selected(units: &mut [Unit], target: (f32, f32)) -> bool {
    let mut sent = false;
    for unit in units
        .iter_mut()
        .filter(|u| u.alive && u.selected && u.role == Role::GuNiabTank && u.deployed)
    {
        if unit.teleport == Teleport::Ready {
            unit.teleport = Teleport::Leaving {
                to: target,
                since: 0.0,
            };
            sent = true;
        }
    }
    sent
}

/// Whether a point on the ground, as far across the screen and down it as
/// `Camera::across_and_down` has it, is inside a rectangle lined up with the screen: (left,
/// top, right, bottom).
pub fn in_rectangle((west, north, east, south): (f32, f32, f32, f32), (x, z): (f32, f32)) -> bool {
    x >= west && x <= east && z >= north && z <= south
}

fn scramble(mut value: u32) -> u32 {
    value = value.wrapping_mul(0x9E37_79B1) ^ 0x5BD1_E995;
    value ^= value >> 15;
    value = value.wrapping_mul(0x85EB_CA77);
    value ^ (value >> 13)
}

/// A jagged line from `a` to `b`, the same for the same seed. Its ends stay exactly on `a`
/// and `b`, and its points stray at most `reach` from the straight line between them.
pub fn lightning_points(
    a: (f32, f32),
    b: (f32, f32),
    seed: u32,
    spacing: f32,
    reach: f32,
) -> Vec<(f32, f32)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx.hypot(dy);
    let steps = ((length / spacing) as usize).max(1);
    let (nx, ny) = if length > 0.0 {
        (-dy / length, dx / length)
    } else {
        (0.0, 0.0)
    };
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let stray = if i == 0 || i == steps {
                0.0
            } else {
                let hash = scramble(seed.wrapping_add(i as u32 * 7919));
                ((hash & 0xFFFF) as f32 / 65535.0 * 2.0 - 1.0) * reach
            };
            (a.0 + dx * t + nx * stray, a.1 + dy * t + ny * stray)
        })
        .collect()
}

/// The starport's frigate, as the rules' `[Frigate]` has it: `Speed` 12 and `TurnRate` 0.1 an
/// update, and a `HeightOffset` of 50 where other aircraft have 8, so it flies that much
/// higher than they do.
const FRIGATE_SPEED: f32 = 12.0 * UPDATES_PER_SECOND;
const FRIGATE_TURN: f32 = 0.1 * UPDATES_PER_SECOND;
const FRIGATE_ALTITUDE: f32 = CRUISE_ALTITUDE * 50.0 / 8.0;
/// How long the stages of its visit its model plays take, at 25 frames a second: `FlyToHover`
/// and `HoverToFly` 10 frames, `Land` and `Takeoff` 21.
const FRIGATE_SLOWING_SECONDS: f32 = 0.4;
const FRIGATE_LANDING_SECONDS: f32 = 0.84;
/// How far below its middle the frigate's legs reach once down, and how high the starports'
/// decks are, all three alike: both from their models.
const FRIGATE_LEGS: f32 = 27.3;
const STARPORT_DECK_HEIGHT: f32 = 8.0;
/// Where the middle of a starport's deck is in its model, across and along it: before its
/// tower.
const STARPORT_DECK: (f32, f32) = (0.0, -16.0);
/// How long it takes to let each of what it brings out.
const FRIGATE_RELEASE_SECONDS: f32 = 1.0;
/// How far off the map it comes from and goes back to.
const FRIGATE_OFF_MAP: f32 = 4.0 * CELL_SIDE;

/// Where the frigate is in its visit, in the order of its model's sequences.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flight {
    /// Flying in from off the map to over the starport.
    Coming,
    /// Coming to a hover over it.
    Slowing,
    /// Hovering down onto its deck.
    Descending,
    /// Setting its legs down.
    Landing,
    /// Standing on the deck, letting out what it brought.
    Down,
    /// Taking its legs up.
    TakingOff,
    /// Hovering up again.
    Climbing,
    /// Getting under way.
    Speeding,
    /// Flying off the map.
    Leaving,
}

/// The frigate that brings what was bought at a starport: it flies in from the nearest edge
/// of the map, comes down onto the starport's deck, lets out what it brings one by one, and
/// flies off the way it came. It is nobody's to command and cannot be hurt.
#[derive(Clone, Debug, PartialEq)]
pub struct Frigate {
    pub at: [f32; 3],
    pub heading: f32,
    pub flight: Flight,
    /// Seconds into the stage of its flight.
    pub stage: f32,
    /// What it brings, still on board.
    pub cargo: Vec<Role>,
    /// The starport it comes to, by id, and whose it is.
    pub starport: u32,
    pub owner: usize,
    pub color: TeamColor,
    /// Where it stands once down, and facing which way: the starport's way.
    deck: [f32; 3],
    deck_heading: f32,
    /// Where off the map it comes from and goes back to.
    away: (f32, f32),
    /// Where it was as it began to slow down.
    slowing_from: [f32; 3],
    /// Until the next of its cargo is let out.
    release_in: f32,
}

impl Frigate {
    /// A frigate setting out for this starport with what it brings, from off the edge of the
    /// map nearest it.
    pub fn bound_for(starport: &Unit, cargo: Vec<Role>, terrain: &Terrain) -> Self {
        let deck_heading = starport.facing.turn() + FRAC_PI_2;
        let (sin, cos) = deck_heading.sin_cos();
        let (across, along) = STARPORT_DECK;
        let (x, z) = (
            starport.x + cos * across - sin * along,
            starport.z + sin * across + cos * along,
        );
        let deck = [
            x,
            terrain.height_at(x, z) + STARPORT_DECK_HEIGHT + FRIGATE_LEGS,
            z,
        ];
        let mut frigate =
            Frigate::coming_to(deck, (starport.owner, starport.color), cargo, terrain);
        frigate.deck_heading = deck_heading;
        frigate.starport = starport.id;
        frigate
    }

    /// A frigate setting out for a place on the ground with what it brings for an owner, from
    /// off the edge of the map nearest it, as a script's delivery comes (0x4ee0c0): it lands
    /// there facing the way it came, and has no starport.
    pub fn landing_at(
        (x, z): (f32, f32),
        (owner, color): (usize, TeamColor),
        cargo: Vec<Role>,
        terrain: &Terrain,
    ) -> Self {
        let deck = [x, terrain.height_at(x, z) + FRIGATE_LEGS, z];
        Frigate::coming_to(deck, (owner, color), cargo, terrain)
    }

    /// One coming in to stand at `deck`, facing the way it comes.
    fn coming_to(
        deck: [f32; 3],
        (owner, color): (usize, TeamColor),
        cargo: Vec<Role>,
        terrain: &Terrain,
    ) -> Self {
        let away = nearest_way_off(terrain, (deck[0], deck[2]));
        let heading = (deck[2] - away.1).atan2(deck[0] - away.0);
        Frigate {
            at: [away.0, deck[1].max(FRIGATE_ALTITUDE), away.1],
            heading,
            flight: Flight::Coming,
            stage: 0.0,
            cargo,
            starport: u32::MAX,
            owner,
            color,
            deck,
            deck_heading: heading,
            away,
            slowing_from: [0.0; 3],
            release_in: FRIGATE_RELEASE_SECONDS,
        }
    }

    /// Where it stands once down, on the ground.
    pub fn deck(&self) -> (f32, f32) {
        (self.deck[0], self.deck[2])
    }

    /// Seconds from setting out until it is down on the starport's deck.
    pub fn seconds_to_land(&self) -> f32 {
        let (dx, dz) = (self.deck[0] - self.at[0], self.deck[2] - self.at[2]);
        let coming = (dx.hypot(dz) - self.slowing_distance()).max(0.0) / FRIGATE_SPEED;
        let down = (self.at[1] - self.deck[1]).max(0.0) / CLIMB_SPEED;
        coming + FRIGATE_SLOWING_SECONDS + down + FRIGATE_LANDING_SECONDS
    }

    /// How far out it begins to slow down, to come to a stop over the deck.
    fn slowing_distance(&self) -> f32 {
        FRIGATE_SPEED * FRIGATE_SLOWING_SECONDS / 2.0
    }

    /// How far through a stage its model plays out is, from 0 to 1.
    pub fn share(&self) -> f32 {
        let length = match self.flight {
            Flight::Slowing | Flight::Speeding => FRIGATE_SLOWING_SECONDS,
            Flight::Landing | Flight::TakingOff => FRIGATE_LANDING_SECONDS,
            _ => return 0.0,
        };
        (self.stage / length).min(1.0)
    }

    /// Whether the next of its cargo is to be let out now, and which: once down, one each
    /// `FRIGATE_RELEASE_SECONDS`.
    pub fn release(&mut self) -> Option<Role> {
        if self.flight != Flight::Down || self.release_in > 0.0 || self.cargo.is_empty() {
            return None;
        }
        self.release_in = FRIGATE_RELEASE_SECONDS;
        Some(self.cargo.remove(0))
    }

    /// Flies on for `dt` seconds. Once down with nothing left on board it takes off again.
    /// Returns whether it is still about, not gone off the map.
    pub fn fly(&mut self, dt: f32) -> bool {
        self.stage += dt;
        let next = |frigate: &mut Frigate, flight: Flight| {
            frigate.flight = flight;
            frigate.stage = 0.0;
        };
        match self.flight {
            Flight::Coming => {
                let (dx, dz) = (self.deck[0] - self.at[0], self.deck[2] - self.at[2]);
                let to_go = dx.hypot(dz) - self.slowing_distance();
                if to_go <= 0.0 {
                    self.slowing_from = self.at;
                    next(self, Flight::Slowing);
                } else {
                    self.head_for(dz.atan2(dx), dt);
                    self.go_on((FRIGATE_SPEED * dt).min(to_go));
                }
            }
            Flight::Slowing => {
                // Slowing evenly to a stop over the deck.
                let share = self.share();
                let eased = share * (2.0 - share);
                for k in [0, 2] {
                    self.at[k] =
                        self.slowing_from[k] + (self.deck[k] - self.slowing_from[k]) * eased;
                }
                if share >= 1.0 {
                    next(self, Flight::Descending);
                }
            }
            Flight::Descending => {
                self.head_for(self.deck_heading, dt);
                self.at[1] = (self.at[1] - CLIMB_SPEED * dt).max(self.deck[1]);
                if self.at[1] <= self.deck[1] {
                    self.heading = self.deck_heading;
                    next(self, Flight::Landing);
                }
            }
            Flight::Landing => {
                if self.share() >= 1.0 {
                    next(self, Flight::Down);
                }
            }
            Flight::Down => {
                self.release_in -= dt;
                if self.cargo.is_empty() && self.release_in <= 0.0 {
                    next(self, Flight::TakingOff);
                }
            }
            Flight::TakingOff => {
                if self.share() >= 1.0 {
                    next(self, Flight::Climbing);
                }
            }
            Flight::Climbing => {
                let (dx, dz) = (self.away.0 - self.at[0], self.away.1 - self.at[2]);
                self.head_for(dz.atan2(dx), dt);
                self.at[1] = (self.at[1] + CLIMB_SPEED * dt).min(FRIGATE_ALTITUDE);
                if self.at[1] >= FRIGATE_ALTITUDE {
                    next(self, Flight::Speeding);
                }
            }
            Flight::Speeding => {
                let (dx, dz) = (self.away.0 - self.at[0], self.away.1 - self.at[2]);
                self.head_for(dz.atan2(dx), dt);
                let share = self.share();
                self.go_on(FRIGATE_SPEED * share * dt);
                if share >= 1.0 {
                    next(self, Flight::Leaving);
                }
            }
            Flight::Leaving => {
                let (dx, dz) = (self.away.0 - self.at[0], self.away.1 - self.at[2]);
                if dx.hypot(dz) <= FRIGATE_SPEED * dt {
                    return false;
                }
                self.head_for(dz.atan2(dx), dt);
                self.go_on(FRIGATE_SPEED * dt);
            }
        }
        true
    }

    /// Gives up on landing, with what is still on board: the starport is gone.
    pub fn turn_back(&mut self) -> Vec<Role> {
        if !matches!(
            self.flight,
            Flight::TakingOff | Flight::Climbing | Flight::Speeding | Flight::Leaving
        ) {
            self.flight = if self.flight == Flight::Down || self.flight == Flight::Landing {
                Flight::TakingOff
            } else {
                Flight::Climbing
            };
            self.stage = 0.0;
        }
        std::mem::take(&mut self.cargo)
    }

    /// Turns towards a heading as fast as it turns.
    fn head_for(&mut self, heading: f32, dt: f32) {
        let most = FRIGATE_TURN * dt;
        self.heading += turn_between(self.heading, heading).clamp(-most, most);
    }

    /// Goes this far along its heading.
    fn go_on(&mut self, distance: f32) {
        let (sin, cos) = self.heading.sin_cos();
        self.at[0] += cos * distance;
        self.at[2] += sin * distance;
    }
}

/// The point just off the edge of the map nearest a point on it.
fn nearest_way_off(terrain: &Terrain, (x, z): (f32, f32)) -> (f32, f32) {
    let (width, depth) = terrain.extent();
    let ways = [
        (x, -FRIGATE_OFF_MAP, z),
        (x, depth + FRIGATE_OFF_MAP, depth - z),
        (-FRIGATE_OFF_MAP, z, x),
        (width + FRIGATE_OFF_MAP, z, width - x),
    ];
    let (wx, wz, _) = ways
        .into_iter()
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .unwrap_or((x, z, 0.0));
    (wx, wz)
}

/// The rules' sandworms: how many surface worms are about at most at once
/// (`MaximumSurfaceWorms`), and the one-in chances, each update, of one surfacing and of one
/// coming up from below (`ChanceOfSurfaceWorm`, `ChanceOfVerticalWorm`), which the worm
/// manager (0x46d780) rolls only from `MinimumTicksWormCanAppear` updates into the battle.
const MOST_SURFACE_WORMS: usize = 1;
const SURFACE_WORM_CHANCE: u32 = 6000;
const VERTICAL_WORM_CHANCE: u32 = 5000;
const WORMS_FROM_UPDATE: u32 = 1000;
/// How many updates a surface worm stays up, from `SurfaceWormMinLife` up to short of
/// `SurfaceWormMaxLife` (0x451120), and the share of its health below which it goes down
/// early (`SurfaceWormDisappearHealth`).
const SURFACE_WORM_LIFE: (u32, u32) = (600, 1000);
const SURFACE_WORM_GOES_BELOW: f32 = 0.25;
/// How far what is tasty draws a surface worm (`WormAttractionRadius`, in squares), and how
/// much more what is moving draws it (0x4517a0).
const WORM_ATTRACTION_REACH: f32 = 32.0 * CELL_SIDE;
const MOVING_PULL: f32 = 2.0;
/// The rules' `[SurfaceWorm]`: its `Health`, `Size` in squares, `Speed` and `TurnRate` per
/// update, and its `ViewRange`, four times which in squares it goes after what is tasty
/// (0x451490).
pub const SURFACE_WORM_HEALTH: f32 = 5000.0;
const SURFACE_WORM_SIZE: f32 = 3.0;
const SURFACE_WORM_SPEED: f32 = 5.0;
const SURFACE_WORM_TURN: f32 = 0.05;
const SURFACE_WORM_HUNTS: f32 = 4.0 * 12.0 * CELL_SIDE;
/// How far ahead a surface worm drawn one way looks for sand to go to: from 4 squares up to
/// 15, the first it can be on (0x451a00).
const WORM_STEPS: std::ops::RangeInclusive<u8> = 4..=15;
/// Its bite, as its `WormRiderGun` fires `Worm_B`: `Damage`, a `HEAT_W` warhead, reaching
/// `MaxRange` squares past its own half, once every `ReloadCount` updates.
const WORM_BITE_DAMAGE: f32 = 1000.0;
const WORM_BITE_REACH: f32 = 1.0;
const WORM_BITE_RELOAD: u32 = 100;
/// How many squares across the worms that come up from below are: `[BigWorm]`, and
/// `[SmallWorm]` where the big one has no room. Only the big one has an `ExplosionType`, its
/// `WormSign3`; the original calls up no small one by itself, and one a script calls up
/// swallows unseen (0x46cc50, 0x46d420).
pub const BIG_WORM_SIZE: f32 = 12.0;
pub const SMALL_WORM_SIZE: f32 = 5.0;
/// How many updates into coming up a worm from below closes its mouth on all in its square
/// (0x566f10, 0x566fd0), and how far what it caught sinks each update meanwhile (0x55f446).
const SWALLOWS_AT_UPDATE: u32 = 100;
const SINKS_PER_UPDATE: f32 = 0.3;
/// The squares of the map a worm from below sizes up what is tasty in, 8 a side (0x46cb70),
/// and how strongly what it picks must draw it (0x46cd70).
const PULL_CELL: f32 = 8.0 * CELL_SIDE;
const LEAST_PULL: i32 = 10;
/// One update in this many, a surface worm on its way leaves one of its wormsigns behind it
/// (0x5716a4).
const WORMSIGN_TRAIL_CHANCE: u32 = 30;
/// How long the original's models play: the big worm's `Stationary` run of 400 frames, the
/// surface worm's `Surface`, `Fire 0` and `Sink` runs, and each wormsign's, at 25 a second.
pub const BIG_WORM_SECONDS: f32 = 401.0 / 25.0;
const SURFACING_SECONDS: f32 = 21.0 / 25.0;
const BITING_SECONDS: f32 = 61.0 / 25.0;
const SINKING_SECONDS: f32 = 51.0 / 25.0;
const WORMSIGN_SECONDS: [f32; 4] = [26.0 / 25.0, 26.0 / 25.0, 26.0 / 25.0, 101.0 / 25.0];

/// What draws worms, as the rules' `TastyToWorms` kinds have it, by their sections: each
/// kind's `WormAttraction`. What is not here is not tasty.
const TASTY: [(&str, i32); 62] = [
    ("ATADP", 7),
    ("ATAPC", 5),
    ("ATEngineer", 3),
    ("ATInfantry", 3),
    ("ATKindjal", 3),
    ("ATMilitia", 3),
    ("ATMinotaurus", 7),
    ("ATRepairUnit", 6),
    ("ATScout", 3),
    ("ATSniper", 3),
    ("ATTrike", 4),
    ("FRADVFremen", 1),
    ("FRFremen", 1),
    ("FakeHarvester", 2),
    ("GUMaker", -20),
    ("GUNIABTank", 8),
    ("GUWormCatcher", 4),
    ("HKAssault", 7),
    ("HKBuzzsaw", 5),
    ("HKDevastator", 7),
    ("HKEngineer", 4),
    ("HKInkVine", 7),
    ("HKLightInf", 4),
    ("HKMissile", 6),
    ("HKScout", 4),
    ("HKTrooper", 4),
    ("IMADVSardaukar", 4),
    ("IMAPC", 5),
    ("IMGeneral", 4),
    ("IMSardaukar", 4),
    ("IMTank", 7),
    ("INBuggy", 4),
    ("INFRBiker", 4),
    ("INFemaleCiv", 2),
    ("INIXTransport", 4),
    ("INMaleCiv", 2),
    ("INMedicalVehicle", 4),
    ("INSandCrawler", 4),
    ("INTLTransport", 4),
    ("INTLWalker", 4),
    ("INYak", 4),
    ("INYakHauder", 4),
    ("INYakRider", 4),
    ("IXInfiltrator", 4),
    ("IXProjector", 7),
    ("MCV", 1),
    ("ORAATrooper", 3),
    ("ORADP", 6),
    ("ORAPC", 6),
    ("ORDustScout", 4),
    ("OREngineer", 3),
    ("ORKobra", 7),
    ("ORLaserTank", 7),
    ("ORMortar", 3),
    ("ORSaboteur", 3),
    ("ORScout", 3),
    ("SMQuad", 6),
    ("StoryFRADVFremen", 1),
    ("StoryFRFremen", 1),
    ("TLContaminator", 4),
    ("TLLeech", 5),
    ("Harvester", 2),
];

/// The kinds the rules mark `CanBeEngineered`, the only ones an engineer takes over.
const CAN_BE_ENGINEERED: [&str; 38] = [
    "HKConYard",
    "HKSmWindtrap",
    "HKOutpost",
    "HKRefinery",
    "HKFactory",
    "HKHelipad",
    "HKStarport",
    "HKPalace",
    "ATConYard",
    "ATSmWindtrap",
    "ATBarracks",
    "ATRefinery",
    "ATOutpost",
    "ATFactory",
    "ATHanger",
    "ATHelipad",
    "ATStarport",
    "ATPalace",
    "ORConYard",
    "ORSmWindtrap",
    "ORRefinery",
    "OROutpost",
    "ORFactory",
    "ORStarport",
    "ORPalace",
    "ORHanger",
    "TLFleshVat",
    "IXResCentre",
    "IXMegaCannon",
    "GUMegaCannon",
    "GUPalace",
    "IMBarracks",
    "FRCamp",
    "IXRefinery",
    "HLINOxygen",
    "IXWindtrap",
    "GURefinery",
    "INTLWindtrap",
];

/// The kinds the rules have always `Stealthed`, which worms do not find.
const STEALTHED: [&str; 3] = ["FRFremen", "FRADVFremen", "IXInfiltrator"];

impl Unit {
    /// The rules' names it may go by: its own section, then without its house's letters, as
    /// the rules name the harvester, and the MCV by its own name.
    fn rules_names(&self) -> [String; 2] {
        let section = self.role.rules_section(self.house);
        let bare = match self.role {
            Role::Mcv => "MCV".to_string(),
            _ => section.get(2..).unwrap_or_default().to_string(),
        };
        [section, bare]
    }

    /// How much it draws worms, if it is tasty to them.
    fn worm_attraction(&self) -> Option<i32> {
        let names = self.rules_names();
        TASTY
            .iter()
            .find(|(name, _)| names.iter().any(|n| n == name))
            .map(|&(_, pull)| pull)
    }

    /// How hard it pulls a worm: its attraction, twice that while it moves (0x46cd70).
    fn worm_pull(&self) -> Option<i32> {
        let pull = self.worm_attraction()?;
        Some(if self.is_moving() && pull > 0 {
            pull * 2
        } else {
            pull
        })
    }
}

/// What a surface worm is doing, which its model plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WormDoing {
    Surfacing,
    Roaming,
    Biting,
    Sinking,
}

/// A sandworm going about on the surface, nobody's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceWorm {
    /// The id of its body among the units, which is what is fired at, once it has one.
    pub body: Option<u32>,
    pub x: f32,
    pub z: f32,
    pub heading: f32,
    pub health: f32,
    pub doing: WormDoing,
    /// Seconds into what it is doing.
    pub since: f32,
    /// Updates left before it goes down.
    life: u32,
    /// Where it is going.
    goal: Option<(f32, f32)>,
    /// Updates until it can bite again.
    reload: u32,
}

impl SurfaceWorm {
    /// A worm roaming here, whole, for its longest life.
    #[cfg(test)]
    pub fn at(x: f32, z: f32) -> Self {
        SurfaceWorm {
            body: None,
            x,
            z,
            heading: 0.0,
            health: SURFACE_WORM_HEALTH,
            doing: WormDoing::Roaming,
            since: 0.0,
            life: SURFACE_WORM_LIFE.1,
            goal: None,
            reload: 0,
        }
    }
}

/// The worm come up from below, as its model plays out where it struck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RisingWorm {
    pub at: (f32, f32),
    pub age: f32,
    /// Updates since it struck.
    updates: u32,
}

/// A worm's sign in the sand: the rules' `WormSign0` to `WormSign3`, by number, where it
/// shows and how many seconds since.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wormsign {
    pub sign: usize,
    pub at: (f32, f32),
    pub age: f32,
}

/// What the worms did that the battlefield is told of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WormNews {
    /// A worm came up here: the original says "Wormsign" and flashes it on the radar
    /// (0x46d830, 0x46d8d0).
    Sign((f32, f32)),
    /// A worm ate one of this owner's units here: "Worm attack" to its player (0x55d163).
    Ate(usize, (f32, f32)),
}

/// The battlefield's worms, as the original's worm manager keeps them: the surface worms, the
/// one come up from below, the signs they leave, and the owners whose units they leave alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Worms {
    pub surface: Vec<SurfaceWorm>,
    pub rising: Option<RisingWorm>,
    pub signs: Vec<Wormsign>,
    /// The signs that came up since they were last heard.
    heard: Vec<usize>,
    repelling: Vec<usize>,
    pub updates: u32,
    owed: f32,
    random: u32,
}

/// Whether a worm this many squares across fits here: all the squares under it are sand.
pub fn worm_fits(terrain: &Terrain, (x, z): (f32, f32), size: f32) -> bool {
    let half = size * CELL_SIDE / 2.0;
    let cells = size as i32;
    (0..cells).all(|i| {
        (0..cells).all(|j| {
            let cx = x - half + (i as f32 + 0.5) * CELL_SIDE;
            let cz = z - half + (j as f32 + 0.5) * CELL_SIDE;
            terrain.ground_at(cx, cz) == Ground::Sand
        })
    })
}

/// Whether a worm this many squares across, here, has this under it: what stands on the
/// ground, not a building, within the square it takes (0x46cf40, 0x566fd0).
fn in_square(unit: &Unit, (x, z): (f32, f32), size: f32) -> bool {
    let half = size * CELL_SIDE / 2.0;
    unit.alive
        && !unit.kind.is_building()
        && !unit.kind.flies()
        && (unit.x - x).abs() < half
        && (unit.z - z).abs() < half
}

/// A surface worm on its way swallows whatever it goes over: what is on the ground nearer it
/// than its half and the thing's own half, as the original's worm runs things over (0x55cf80),
/// but for what is of an owner it shuns.
fn swallow_under(
    worm: &SurfaceWorm,
    units: &mut [Unit],
    shunned: &[usize],
    news: &mut Vec<WormNews>,
) {
    let reach = SURFACE_WORM_SIZE * CELL_SIDE / 2.0;
    for unit in units.iter_mut().filter(|u| {
        u.alive
            && !shunned.contains(&u.owner)
            && !u.kind.is_building()
            && !u.kind.flies()
            && u.is_grounded()
            && (u.x - worm.x).hypot(u.z - worm.z) < reach + u.radius()
    }) {
        eat(unit, news);
    }
}

/// A worm swallows this unit: it is gone whole, with no wreck.
fn eat(unit: &mut Unit, news: &mut Vec<WormNews>) {
    unit.health = 0.0;
    unit.alive = false;
    unit.selected = false;
    unit.wound = Wound::Eaten;
    news.push(WormNews::Ate(unit.owner, (unit.x, unit.z)));
}

impl Worms {
    /// Worms for a battle, their dice set going by this seed.
    pub fn new(seed: u32) -> Self {
        Worms {
            random: seed | 1,
            ..Worms::default()
        }
    }

    /// Whether worms go after this owner's units, as the original's side flag has it, which
    /// is set unless a script's `SideRepelsWorms` cleared it (0x53f700).
    pub fn attract(&mut self, owner: usize, attract: bool) {
        self.repelling.retain(|&o| o != owner);
        if !attract {
            self.repelling.push(owner);
        }
    }

    /// Has each surface worm take what its body was hurt by since it was last given one: what
    /// is fired at a worm hits its body.
    pub fn feel_bodies(&mut self, units: &[Unit]) {
        for worm in &mut self.surface {
            let body = units.iter().find(|u| Some(u.id) == worm.body);
            if let Some(body) = body {
                worm.health = body.health.max(0.0).min(worm.health);
            }
        }
    }

    /// Gives each surface worm a body among the units where it is now, as hurt as it is, and
    /// takes away those of worms gone below. A body is nobody's, and nothing else of it is drawn
    /// but its health.
    pub fn embody(&mut self, units: &mut Vec<Unit>, terrain: &Terrain, next_id: &mut u32) {
        let bodies: Vec<u32> = self.surface.iter().filter_map(|w| w.body).collect();
        units.retain(|u| u.role != Role::SurfaceWorm || bodies.contains(&u.id));
        for worm in &mut self.surface {
            let at = units.iter().position(|u| Some(u.id) == worm.body);
            let index = match at {
                Some(index) => index,
                // Beaten, it is going below and has no more body to fire at.
                None if worm.health <= 0.0 => continue,
                None => {
                    let role = Role::SurfaceWorm;
                    let side = (NEUTRAL, TeamColor::Blue);
                    place_unit(
                        units,
                        terrain,
                        (worm.x, worm.z),
                        role,
                        role.weapon(),
                        side,
                        *next_id,
                    );
                    worm.body = Some(*next_id);
                    *next_id += 1;
                    units.len() - 1
                }
            };
            let body = &mut units[index];
            (body.x, body.z, body.heading) = (worm.x, worm.z, worm.heading);
            body.y = terrain.height_at(worm.x, worm.z);
            body.destination = (worm.x, worm.z);
            body.health = worm.health;
            body.heavy = false;
            body.alive = worm.health > 0.0;
        }
    }

    /// The signs that came up since the last call, by number, for their sounds.
    pub fn take_heard(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.heard)
    }

    fn roll(&mut self, one_in: u32) -> u32 {
        crate::battlefield::xorshift(&mut self.random) % one_in.max(1)
    }

    pub fn sign(&mut self, sign: usize, at: (f32, f32)) {
        self.signs.push(Wormsign { sign, at, age: 0.0 });
        self.heard.push(sign);
    }

    /// Whether a worm goes for this unit: alive, tasty, not flying, not always stealthed, on
    /// the ground on sand, and of an owner worms are drawn to (0x451b50).
    fn is_prey(&self, unit: &Unit, terrain: &Terrain) -> bool {
        unit.alive
            && unit.caught.is_none()
            && !unit.kind.is_building()
            && !unit.kind.flies()
            && unit.is_grounded()
            && !self.repelling.contains(&unit.owner)
            && unit.worm_attraction().is_some()
            && !unit
                .rules_names()
                .iter()
                .any(|n| STEALTHED.contains(&n.as_str()))
            && terrain.ground_at(unit.x, unit.z) == Ground::Sand
    }

    /// Lets this many seconds go by, update by update as the original's worm manager runs.
    pub fn advance(&mut self, units: &mut [Unit], terrain: &Terrain, dt: f32) -> Vec<WormNews> {
        let mut news = Vec::new();
        let seconds = 1.0 / UPDATES_PER_SECOND;
        for sign in &mut self.signs {
            sign.age += dt;
        }
        self.signs
            .retain(|sign| sign.age < WORMSIGN_SECONDS[sign.sign.min(3)]);
        if let Some(rising) = &mut self.rising {
            rising.age += dt;
            if rising.age >= BIG_WORM_SECONDS {
                self.rising = None;
            }
        }
        self.owed += dt * UPDATES_PER_SECOND;
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            self.updates += 1;
            self.swallow(units, seconds, &mut news);
            if self.updates >= WORMS_FROM_UPDATE {
                if self.roll(SURFACE_WORM_CHANCE) == 0 {
                    self.surface_one(terrain, &mut news);
                }
                if self.roll(VERTICAL_WORM_CHANCE) == 0 && self.rising.is_none() {
                    self.call_up(units, terrain, &mut news);
                }
            }
            for at in 0..self.surface.len() {
                self.tend(at, units, terrain, seconds, &mut news);
            }
            self.surface
                .retain(|w| w.doing != WormDoing::Sinking || w.since < SINKING_SECONDS);
        }
        news
    }

    /// One update of what a worm from below caught: it sinks, and once the worm has been up
    /// its 100 updates, the worm swallows all in its square. What the small worm caught, which
    /// does not come up, goes as long after.
    fn swallow(&mut self, units: &mut [Unit], seconds: f32, news: &mut Vec<WormNews>) {
        let closing = self.rising.as_mut().and_then(|rising| {
            rising.updates += 1;
            (rising.updates == SWALLOWS_AT_UPDATE).then_some(rising.at)
        });
        let after = SWALLOWS_AT_UPDATE as f32 * seconds;
        for unit in units.iter_mut() {
            let Some(caught) = unit.caught.filter(|_| unit.alive) else {
                continue;
            };
            unit.caught = Some(caught + seconds);
            unit.y -= SINKS_PER_UPDATE;
            if caught + seconds >= after - seconds / 2.0 {
                eat(unit, news);
            }
        }
        if let Some(at) = closing {
            for unit in units.iter_mut().filter(|u| in_square(u, at, BIG_WORM_SIZE)) {
                eat(unit, news);
            }
        }
    }

    /// A surface worm comes up somewhere in the middle half of the map, if there is room for
    /// another and sand there (0x46d830, 0x451120).
    fn surface_one(&mut self, terrain: &Terrain, news: &mut Vec<WormNews>) {
        if self.surface.len() >= MOST_SURFACE_WORMS {
            return;
        }
        let (across, down) = terrain.cells();
        let (across, down) = (across.max(4) as u32, down.max(4) as u32);
        let u = self.roll(across / 2) + across / 4;
        let v = self.roll(down / 2) + down / 4;
        let at = ((u as f32 + 0.5) * CELL_SIDE, (v as f32 + 0.5) * CELL_SIDE);
        if terrain.ground_at(at.0, at.1) != Ground::Sand {
            return;
        }
        let (least, most) = SURFACE_WORM_LIFE;
        let life = self.roll(most - least) + least;
        let heading = self.roll(360) as f32 * TAU / 360.0;
        self.surface.push(SurfaceWorm {
            body: None,
            x: at.0,
            z: at.1,
            heading,
            health: SURFACE_WORM_HEALTH,
            doing: WormDoing::Surfacing,
            since: 0.0,
            life,
            goal: None,
            reload: 0,
        });
        self.sign(0, at);
        news.push(WormNews::Sign(at));
    }

    /// One update of a surface worm: it goes down at the end of its life or hurt enough, else
    /// it goes after the first tasty thing it sees, is drawn by those near, or wanders, and
    /// bites what it reaches (0x4510a0).
    fn tend(
        &mut self,
        at: usize,
        units: &mut [Unit],
        terrain: &Terrain,
        seconds: f32,
        news: &mut Vec<WormNews>,
    ) {
        let mut worm = self.surface[at];
        worm.since += seconds;
        worm.reload = worm.reload.saturating_sub(1);
        match worm.doing {
            WormDoing::Sinking => {}
            _ if worm.life <= 1 || worm.health <= SURFACE_WORM_HEALTH * SURFACE_WORM_GOES_BELOW => {
                worm.doing = WormDoing::Sinking;
                worm.since = 0.0;
                self.sign(0, (worm.x, worm.z));
            }
            WormDoing::Surfacing if worm.since < SURFACING_SECONDS => worm.life -= 1,
            WormDoing::Biting if worm.since < BITING_SECONDS => worm.life -= 1,
            _ => {
                worm.life -= 1;
                if worm.doing != WormDoing::Roaming {
                    worm.doing = WormDoing::Roaming;
                    worm.since = 0.0;
                }
                self.hunt(&mut worm, units, terrain, news);
                if worm.doing == WormDoing::Roaming {
                    let was = (worm.x, worm.z);
                    self.crawl(&mut worm, terrain);
                    if (worm.x, worm.z) != was {
                        swallow_under(&worm, units, &self.repelling, news);
                    }
                }
            }
        }
        self.surface[at] = worm;
    }

    /// Where a roaming worm heads: for the first tasty thing it sees, biting it once in
    /// reach; else the way what is tasty near draws it; else anywhere on sand.
    fn hunt(
        &mut self,
        worm: &mut SurfaceWorm,
        units: &mut [Unit],
        terrain: &Terrain,
        news: &mut Vec<WormNews>,
    ) {
        let seen = units.iter().position(|u| {
            self.is_prey(u, terrain) && (u.x - worm.x).hypot(u.z - worm.z) < SURFACE_WORM_HUNTS
        });
        if let Some(prey) = seen {
            let unit = &mut units[prey];
            let reach = (SURFACE_WORM_SIZE / 2.0 + WORM_BITE_REACH) * CELL_SIDE + unit.radius();
            worm.goal = Some((unit.x, unit.z));
            if (unit.x - worm.x).hypot(unit.z - worm.z) <= reach && worm.reload == 0 {
                worm.doing = WormDoing::Biting;
                worm.since = 0.0;
                worm.reload = WORM_BITE_RELOAD;
                worm.heading = (unit.z - worm.z).atan2(unit.x - worm.x);
                let share = crate::weapons::Warhead::Heat.share_against(unit.armour());
                unit.health -= WORM_BITE_DAMAGE * share * unit.harm_taken();
                unit.wound = Wound::Shot;
                if unit.health <= 0.0 {
                    unit.alive = false;
                    unit.selected = false;
                    news.push(WormNews::Ate(unit.owner, (unit.x, unit.z)));
                }
            }
            return;
        }
        let mut pull = (0.0, 0.0);
        for unit in units.iter().filter(|u| self.is_prey(u, terrain)) {
            let (dx, dz) = (unit.x - worm.x, unit.z - worm.z);
            let far = dx * dx + dz * dz;
            let reach = WORM_ATTRACTION_REACH * WORM_ATTRACTION_REACH;
            let Some(attraction) = unit.worm_attraction().filter(|&a| a != 0 && far < reach) else {
                continue;
            };
            let length = far.sqrt().max(f32::EPSILON);
            let moving = if unit.is_moving() && attraction > 0 {
                MOVING_PULL
            } else {
                1.0
            };
            let weight = attraction as f32 * moving * (1.0 - far / reach);
            pull.0 += dx / length * weight;
            pull.1 += dz / length * weight;
        }
        let length = pull.0.hypot(pull.1);
        if length > 0.0 {
            let (dx, dz) = (pull.0 / length, pull.1 / length);
            let ahead = WORM_STEPS.map(f32::from).find_map(|steps| {
                let to = (
                    worm.x + dx * steps * CELL_SIDE,
                    worm.z + dz * steps * CELL_SIDE,
                );
                (terrain.ground_at(to.0, to.1) == Ground::Sand).then_some(to)
            });
            if ahead.is_some() {
                worm.goal = ahead;
                return;
            }
        }
        if worm.goal.is_none() {
            let (across, down) = terrain.cells();
            for _ in 0..16 {
                let u = self.roll(across as u32);
                let v = self.roll(down as u32);
                let to = ((u as f32 + 0.5) * CELL_SIDE, (v as f32 + 0.5) * CELL_SIDE);
                if terrain.ground_at(to.0, to.1) == Ground::Sand {
                    worm.goal = Some(to);
                    break;
                }
            }
        }
    }

    /// A roaming worm turns toward where it heads and goes on over the sand, leaving its
    /// sign behind it now and then; it stops short of anything else.
    fn crawl(&mut self, worm: &mut SurfaceWorm, terrain: &Terrain) {
        let Some((gx, gz)) = worm.goal else {
            return;
        };
        let (dx, dz) = (gx - worm.x, gz - worm.z);
        let far = dx.hypot(dz);
        if far <= SURFACE_WORM_SPEED {
            worm.goal = None;
            return;
        }
        let turn = turn_between(worm.heading, dz.atan2(dx));
        worm.heading += turn.clamp(-SURFACE_WORM_TURN, SURFACE_WORM_TURN);
        let (sin, cos) = worm.heading.sin_cos();
        let to = (
            worm.x + cos * SURFACE_WORM_SPEED,
            worm.z + sin * SURFACE_WORM_SPEED,
        );
        if terrain.ground_at(to.0, to.1) != Ground::Sand {
            worm.goal = None;
            return;
        }
        (worm.x, worm.z) = to;
        if self.roll(WORMSIGN_TRAIL_CHANCE) == 0 {
            let sign = self.roll(3) as usize;
            self.sign(sign, to);
        }
    }

    /// A worm from below sizes up the map for where it is most drawn, and strikes at the one
    /// thing there that draws it most, if that draws it enough (0x46cc50, 0x46cd70).
    fn call_up(&mut self, units: &mut [Unit], terrain: &Terrain, news: &mut Vec<WormNews>) {
        let cell = |u: &Unit| ((u.x / PULL_CELL) as i32, (u.z / PULL_CELL) as i32);
        let drawn: Vec<(usize, i32)> = units
            .iter()
            .enumerate()
            .filter(|(_, u)| {
                self.is_prey(u, terrain) && worm_fits(terrain, (u.x, u.z), SMALL_WORM_SIZE)
            })
            .filter_map(|(i, u)| Some((i, u.worm_pull()?)))
            .collect();
        let mut cells: Vec<((i32, i32), i32)> = Vec::new();
        for &(i, pull) in &drawn {
            let at = cell(&units[i]);
            match cells.iter_mut().find(|(c, _)| *c == at) {
                Some((_, sum)) => *sum += pull,
                None => cells.push((at, pull)),
            }
        }
        let Some(&(most, _)) = cells.iter().max_by_key(|&&(_, sum)| sum) else {
            return;
        };
        let best = drawn
            .iter()
            .filter(|&&(i, _)| cell(&units[i]) == most)
            .max_by_key(|&&(_, pull)| pull);
        if let Some(&(i, pull)) = best
            && pull > LEAST_PULL
            && worm_fits(terrain, (units[i].x, units[i].z), BIG_WORM_SIZE)
        {
            let at = (units[i].x, units[i].z);
            self.strike(units, terrain, at, news);
        }
    }

    /// A worm comes up from below here, as the original's `ForceWormStrike` calls one up
    /// (0x46d420): its big one where there is sand enough, else its small one, swallowing
    /// what is on the ground within the square it takes (0x46cf40). Only the big one is seen
    /// and heard, with its wormsign.
    pub fn strike(
        &mut self,
        units: &mut [Unit],
        terrain: &Terrain,
        (x, z): (f32, f32),
        news: &mut Vec<WormNews>,
    ) {
        let big = worm_fits(terrain, (x, z), BIG_WORM_SIZE);
        let size = if big { BIG_WORM_SIZE } else { SMALL_WORM_SIZE };
        for unit in units
            .iter_mut()
            .filter(|u| in_square(u, (x, z), size) && u.caught.is_none())
        {
            unit.caught = Some(0.0);
            unit.selected = false;
            unit.stop();
        }
        if big {
            self.sign(3, (x, z));
            self.rising = Some(RisingWorm {
                at: (x, z),
                age: 0.0,
                updates: 0,
            });
            news.push(WormNews::Sign((x, z)));
        }
    }
}

// What of this goes into a saved game: see `crate::save`.
crate::save::saved! {
    enum Stance { Friend, Enemy, Neutral }
    struct Relations { stances, people }
    enum UnitKind { Infantry, Vehicle, Aircraft, Tower, Building }
    enum Gender { Male, Female }
    enum Prop { Barrel, Drum, FactoryFrigate, Spotlight, GreenSmoke, CrawlerWreck, HarvesterWreck, BuggyWreck, HungFigure, Scenery(a) }
    struct Scenery(a)
    struct Extra(a)
    enum Role { AtInfantry, Scout, AtSniper, Engineer, AtKindjal, HkAssault, AtRepairUnit, Mcv, Harvester, HkInkVine, HkMissile, AtMongoose, AtMinotaurus, AdvCarryall, Carryall, HkAdp, AtAdp, AtOrni, HkGunship, OrAdp, OrEits, HkLightInf, HkTrooper, OrSaboteur, OrMortar, AtTrike, HkBuzzsaw, HkFlame, HkDevastator, OrDustScout, OrLaserTank, OrKobra, OrApc, AtApc, HkFlamer, OrChemical, AtRocketTurret, HkFlameTurret, HkGunTurret, AtPillbox, OrGasTurret, OrPopUpTurret, Outpost, Barracks, Factory, Hanger, Helipad, Refinery, Palace(a), Wall, Prop(a), Windtrap, LaWindtrap, Smelter, Starport, TlFleshVat, IxResCentre, GuPalace, ImBarracks, FrCamp, FrFremen, FrAdvFremen, Civilian(a), HkGeneral, Extra(a), ImSardaukar, TlContaminator, IxInfiltrator, GuMaker, GuNiabTank, OrDeviator, IxProjector, OrAaTrooper, AtSonicTank, ImAdvSardaukar, TlLeech, WormRider, SurfaceWorm }
    struct Plot { u, v, cols, rows }
    enum Facing { LeftBottom, LeftTop, RightTop, RightBottom }
    enum Deployment { Idle, Turning, Drilling, Packing }
    enum Teleport { Ready, Leaving { to, since }, Arriving(a), Asleep(a) }
    struct Shield { spent, down, flipped }
    struct Replica { projector, looks, phase, left, fresh }
    enum WormRide { Off, Thumping { left, signed }, Riding(a) }
    struct Leech { owner, color, life, drained }
    enum Projection { Appearing(a), Steady, Fading(a) }
    enum Target { Unit(a), Forced(a), Place(a, b), Rescue(a), RunOver(a) }
    enum Wound { Shot, BlownUp, Burnt, Gassed, RunOver, Eaten }
    struct Unit { role, experience, deployed, id, health, weapon, cooldown, rocket_reload, let_out, charge_left, altitude, x, y, z, owner, color, house, selected, kind, heading, destination, target, heavy, alive, second_tube, tube_pitch, making, queue, gathering, salvo_fired, recoil, stride, bank, lean, wound, alerted, carrying, unloading, blocked_for, best_remaining, way, rockets_fired, pad, revealed, attacked_by, seen_moving, eating, on_inf_rock, deviated, fleeing, berserk, cheering, popped, gun_turn, wall_joins, upgrades, upgrading, unpowered, repairing, guard, constructing, facing, deployment, packing_for, teleport, shield, replica, projecting, leech, worm_ride, caught, on_mission, reloading, theft, primary, stall, pace, load, harvest, field, lift, passengers, boarding }
    struct Passenger { role, id, health, experience, house }
    enum Lift { Fetch { harvester, to }, Deliver { then_leaves }, Leave }
    enum Harvest { Idle, Seeking, Collecting, Returning, ToPad(a), Turning(a), Backing(a), Dumping(a) }
    struct Dock { refinery, pad }
    struct BuildTerms { time, cost }
    struct Theft { carrier, struggle }
    struct Stall { at, wait, looks, got_nearer, rethink }
    struct Pad { id, x, z, deck }
    struct Way { through, to, aside }
    struct Carried { carrier, vehicle, height }
    struct Crate { x, z, kind, gift, left }
    enum Gift { Money(a), Unit(a) }
    enum CrateKind { Money, Sardaukar, Contaminator, Infiltrator, Leech }
    enum Flight { Coming, Slowing, Descending, Landing, Down, TakingOff, Climbing, Speeding, Leaving }
    struct Frigate { at, heading, flight, stage, cargo, starport, owner, color, deck, deck_heading, away, slowing_from, release_in }
    enum WormDoing { Surfacing, Roaming, Biting, Sinking }
    struct SurfaceWorm { x, z, heading, health, doing, since, life, goal, reload, body }
    struct RisingWorm { at, age, updates }
    struct Wormsign { sign, at, age }
    struct Worms { surface, rising, signs, heard, repelling, updates, owed, random }
    enum Debris { Large, Medium, Small }
    enum Explosion { Small, Normal, Mid, Big, Aerial }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_towers_the_rules_give_a_range_indicator_show_their_range_and_no_others() {
        for (name, tiles) in RANGE_INDICATORS {
            let (role, _) = Role::named(name).unwrap();
            assert_eq!(role.range_indicator(), Some(tiles), "{name}");
        }
        assert_eq!(Role::AtAdp.range_indicator(), None);
        assert_eq!(Role::Harvester.range_indicator(), None);
    }
    use crate::battlefield::{Camera, Ground, MAP_MIDDLE, View, terrain};

    const MAP_MIDDLE_X: f32 = MAP_MIDDLE.0;
    const MAP_MIDDLE_Z: f32 = MAP_MIDDLE.1;

    const COLORS: [TeamColor; 4] = [
        TeamColor::Blue,
        TeamColor::Red,
        TeamColor::Cyan,
        TeamColor::Green,
    ];

    fn unit_at(x: f32, z: f32, kind: UnitKind) -> Unit {
        Unit::for_test(x, z, kind)
    }

    #[test]
    fn the_power_figure_is_game_exes() {
        let figure = |roles: &[Role]| {
            let built: Vec<Unit> = roles.iter().map(|&role| produced(role)).collect();
            power_figure(&built, 0)
        };
        assert_eq!(figure(&[]), 0.0, "nothing made or used");
        assert_eq!(figure(&[Role::Barracks]), 0.0, "used with nothing made");
        assert_eq!(figure(&[Role::Windtrap]), 100.0);
        assert_eq!(figure(&[Role::Windtrap, Role::Refinery]), 80.0);
        assert_eq!(
            figure(&[Role::Windtrap, Role::Palace(Faction::Atreides)]),
            25.0
        );
    }

    #[test]
    fn a_damaged_windtrap_makes_power_by_what_is_left_of_its_health() {
        let mut built = vec![produced(Role::Windtrap), produced(Role::Refinery)];
        assert_eq!(power(&built, 0), (100, 40));
        built[0].health = built[0].max_health() * 0.4;
        assert_eq!(power(&built, 0), (40, 40));
        assert_eq!(power_figure(&built, 0), 50.0);
    }

    #[test]
    fn a_team_sent_somewhere_is_paced_to_get_there_all_at_once() {
        let mut units = vec![
            unit_at(0.0, 0.0, UnitKind::Infantry),
            unit_at(0.0, 600.0, UnitKind::Infantry),
            unit_at(0.0, 300.0, UnitKind::Vehicle),
        ];
        for unit in &mut units {
            unit.destination = (900.0, 0.0);
        }
        let speeds: Vec<f32> = units.iter().map(Unit::speed).collect();
        arrive_together(&mut units, &[0, 1, 2]);
        let times: Vec<f32> = units
            .iter()
            .map(|u| (u.destination.0 - u.x).hypot(u.destination.1 - u.z) / u.speed())
            .collect();
        for time in &times {
            assert!((time - times[1]).abs() < 1e-3, "{times:?}");
        }
        assert!(units.iter().zip(&speeds).all(|(u, &s)| u.speed() <= s));
        let slowest = [0.0f32, 600.0, 300.0]
            .iter()
            .zip(&speeds)
            .map(|(&z, s)| 900.0f32.hypot(z) / s)
            .fold(0.0, f32::max);
        assert!(
            (times[1] - slowest).abs() < 1e-3,
            "the last there goes at its own speed"
        );
    }

    #[test]
    fn a_harvester_stands_out_past_a_refinerys_ramp_on_its_middle_pad() {
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            let mut refinery = unit_at(1000.0, 1000.0, UnitKind::Building);
            (refinery.role, refinery.house) = (Role::Refinery, house);
            let docks = refinery.refinery_pads();
            let (x, z) = docks[REFINERY_PAD_ORDER[0]];
            let out = (x - 1000.0).hypot(z - 1000.0);
            assert!(
                (81.0..85.0).contains(&out),
                "{house:?}: amid its pad's lights, {out}"
            );
            // Out along a side pad from its middle too, amid its lights.
            let ((px, pz), (wx, wz)) = refinery_pad(house, 0);
            let (dx, dz) = (DOCKS[0].1[0].0 - px, DOCKS[0].1[0].1 - pz);
            assert!(
                dx * wx + dz * wz > 10.0,
                "{house:?}: past the slid pad's middle"
            );
            assert_ne!(docks[0], docks[2]);
        }
    }

    #[test]
    fn a_harvester_sent_home_goes_on_with_its_work_as_the_rest_go_home() {
        let terrain = &Terrain::open();
        let mut full = unit_at(1000.0, 1000.0, UnitKind::Vehicle);
        turn_into(&mut full, Role::Harvester);
        (full.load, full.harvest, full.selected) = (500.0, Harvest::Collecting, true);
        let mut empty = full;
        (empty.id, empty.x, empty.load) = (2, 1200.0, 0.0);
        let mut tank = unit_at(1400.0, 1000.0, UnitKind::Vehicle);
        (tank.id, tank.selected) = (3, true);
        let mut units = [full, empty, tank];
        order_home(
            &mut units,
            (3000.0, 3000.0),
            terrain,
            &Relations::of_teams(&[0]),
        );
        assert_eq!(
            units[0].harvest,
            Harvest::Returning,
            "to unload what it carries"
        );
        assert_eq!(
            units[1].harvest,
            Harvest::Collecting,
            "and an empty one goes on"
        );
        assert!(units[0].selected && units[1].selected, "still picked");
        assert!((units[2].destination.0 - 3000.0).hypot(units[2].destination.1 - 3000.0) < 300.0);
    }

    #[test]
    fn every_unit_has_a_weapon_and_all_of_them_are_on_the_players_side() {
        let units = spawn_bases(terrain(0), &COLORS);
        let own: Vec<_> = units.iter().filter(|u| u.owner == 0).collect();
        for weapon in [
            WeaponKind::Bullet,
            WeaponKind::Missile,
            WeaponKind::Laser,
            WeaponKind::Mortar,
        ] {
            assert!(own.iter().any(|u| u.weapon == weapon), "{weapon:?}");
        }
        assert!(
            own.iter()
                .any(|u| u.role == Role::HkAssault && u.weapon == WeaponKind::Cannon)
        );
        assert!(
            own.iter()
                .any(|u| u.role == Role::HkInkVine && u.weapon == WeaponKind::Mortar)
        );
        assert!(
            units
                .iter()
                .filter(|u| u.kind == UnitKind::Infantry && u.owner != 0)
                .all(|u| u.weapon == WeaponKind::Bullet)
        );
    }

    #[test]
    fn every_unit_has_its_own_id_and_full_health() {
        let units = spawn_bases(terrain(0), &COLORS);
        for (i, a) in units.iter().enumerate() {
            assert_eq!(a.health, a.max_health());
            assert!(units[i + 1..].iter().all(|b| b.id != a.id));
        }
    }

    fn enemy_at(x: f32, z: f32, kind: UnitKind) -> Unit {
        Unit {
            owner: 1,
            color: TeamColor::Red,
            ..unit_at(x, z, kind)
        }
    }

    const TWO_SIDES: [usize; 2] = [0, 1];

    #[test]
    fn only_what_the_rules_mark_can_be_engineered_can_be_taken_over() {
        for name in CAN_BE_ENGINEERED {
            let (role, house) = Role::named(name).unwrap();
            assert!(role.can_be_engineered(house), "{name}");
        }
        assert!(Role::Barracks.can_be_engineered(Faction::Atreides));
        assert!(!Role::Barracks.can_be_engineered(Faction::Harkonnen));
        assert!(!Role::HkGunTurret.can_be_engineered(Faction::Harkonnen));
        assert!(!Role::Prop(Prop::FactoryFrigate).can_be_engineered(Faction::Ordos));
        let teams = Relations::of_teams(&[0, 1]);
        let engineer = produced(Role::Engineer);
        let mut tower = produced(Role::HkGunTurret);
        tower.owner = 1;
        assert!(!engineer.can_capture(&tower, &teams));
        let mut windtrap = produced(Role::Windtrap);
        windtrap.owner = 1;
        assert!(engineer.can_capture(&windtrap, &teams));
    }

    #[test]
    fn an_engineer_at_a_big_buildings_side_goes_into_it_and_is_gone() {
        let teams = Relations::of_teams(&[0, 1]);
        let (plant, _) = Role::named("HLINOxygen").unwrap();
        let mut building = produced(plant);
        (building.owner, building.id) = (1, 1);
        let mut engineer = produced(Role::Engineer);
        engineer.id = 7;
        engineer.target = Some(Target::Unit(building.id));
        // Beyond a common building's reach of its middle, at this one's side.
        let ((near_x, near_z), _) = building.nearest_blocking((building.x, 0.0)).unwrap();
        (engineer.x, engineer.z) = (near_x, near_z - 20.0);
        assert!(building.z - engineer.z > BUILDING_RADIUS + engineer.radius() + CAPTURE_MARGIN);
        let mut units = vec![building, engineer];
        assert_eq!(enter_buildings(&mut units, &teams), [7]);
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].owner, 0);
        // Not before it gets there.
        let mut engineer = produced(Role::Engineer);
        engineer.target = Some(Target::Unit(1));
        (engineer.x, engineer.z) = (near_x, near_z - 100.0);
        let mut units = vec![building, engineer];
        assert!(enter_buildings(&mut units, &teams).is_empty());
    }

    #[test]
    fn a_moving_heavy_vehicle_squashes_enemy_infantry_in_its_way() {
        let mut units = [
            unit_at(MAP_MIDDLE_X - 135.8, 2715.0, UnitKind::Vehicle),
            enemy_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry),
        ];
        units[0].heading = 0.0;
        units[0].destination = (MAP_MIDDLE_X + 135.8, 2715.0);
        for _ in 0..100 {
            advance(
                &mut units,
                open_ground(),
                &Relations::of_teams(&TWO_SIDES),
                0.05,
            );
        }
        assert!(!units[1].alive, "run over");
        assert_eq!(units[1].wound, Wound::RunOver);
        assert!(units[0].alive);
        assert!(
            (units[0].x - (MAP_MIDDLE_X + 135.8)).abs() < 9.051,
            "and it drove on straight: {:?}",
            units[0]
        );
        assert!(
            (units[0].z - 2715.0).abs() < 9.051,
            "it did not swerve: {:?}",
            units[0]
        );
    }

    #[test]
    fn only_heavy_moving_units_squash_and_only_enemy_infantry_dies() {
        let run_into = |driver: Unit, target: Unit, teams: &Relations| {
            let mut units = [driver, target];
            units[0].heading = 0.0;
            units[0].destination = (MAP_MIDDLE_X + 135.8, 2715.0);
            for _ in 0..100 {
                advance(&mut units, open_ground(), teams, 0.05);
            }
            units[1].alive
        };
        let vehicle = unit_at(MAP_MIDDLE_X - 135.8, 2715.0, UnitKind::Vehicle);
        let infantry = unit_at(MAP_MIDDLE_X - 135.8, 2715.0, UnitKind::Infantry);
        let light = Unit {
            heavy: false,
            ..vehicle
        };
        let target = enemy_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);

        assert!(
            run_into(infantry, target, &Relations::of_teams(&TWO_SIDES)),
            "infantry cannot squash"
        );
        assert!(
            run_into(light, target, &Relations::of_teams(&TWO_SIDES)),
            "nor a vehicle that is not heavy"
        );
        let bike = Unit {
            role: Role::AtTrike,
            ..vehicle
        };
        assert!(
            run_into(bike, target, &Relations::of_teams(&TWO_SIDES)),
            "nor a sand bike, which the rules do not have crush"
        );
        assert!(
            run_into(
                vehicle,
                enemy_at(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle),
                &Relations::of_teams(&TWO_SIDES)
            ),
            "nor crush vehicles"
        );
        assert!(
            run_into(
                vehicle,
                unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry),
                &Relations::of_teams(&TWO_SIDES)
            ),
            "own infantry lives"
        );
        assert!(
            run_into(vehicle, target, &Relations::of_teams(&[0, 0])),
            "and so do allies"
        );
    }

    #[test]
    fn a_vehicle_goes_out_of_its_way_to_squash_enemy_infantry_then_carries_on() {
        let mut units = [
            unit_at(MAP_MIDDLE_X - 271.5, 2715.0, UnitKind::Vehicle),
            enemy_at(MAP_MIDDLE_X, 2828.0, UnitKind::Infantry),
        ];
        units[0].heading = 0.0;
        units[0].destination = (MAP_MIDDLE_X + 362.0, 2715.0);
        for _ in 0..400 {
            advance(
                &mut units,
                open_ground(),
                &Relations::of_teams(&TWO_SIDES),
                0.05,
            );
        }
        assert!(
            !units[1].alive,
            "it swerved and got them, though they stood off its way"
        );
        assert_eq!(
            units[0].destination,
            (MAP_MIDDLE_X + 362.0, 2715.0),
            "its order stands"
        );
        assert!(
            !units[0].is_moving(),
            "and it finished the trip: {:?}",
            units[0]
        );
    }

    #[test]
    fn a_vehicle_does_not_swerve_for_anyone_behind_it_or_too_far_or_friendly() {
        for (target, teams) in [
            (
                enemy_at(MAP_MIDDLE_X - 407.3, 2715.0, UnitKind::Infantry),
                TWO_SIDES,
            ),
            (
                enemy_at(MAP_MIDDLE_X, 2987.0, UnitKind::Infantry),
                TWO_SIDES,
            ),
            (enemy_at(MAP_MIDDLE_X, 2828.0, UnitKind::Infantry), [0, 0]),
        ] {
            let mut units = [
                unit_at(MAP_MIDDLE_X - 271.5, 2715.0, UnitKind::Vehicle),
                target,
            ];
            units[0].heading = 0.0;
            units[0].destination = (MAP_MIDDLE_X + 362.0, 2715.0);
            for _ in 0..400 {
                advance(
                    &mut units,
                    open_ground(),
                    &Relations::of_teams(&teams),
                    0.05,
                );
            }
            assert!(units[1].alive, "{target:?}");
        }
    }

    #[test]
    fn a_vehicle_standing_still_squashes_nobody() {
        // A soldier who has come right up against it is not squashed by its touch alone.
        let mut units = [
            unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle),
            enemy_at(MAP_MIDDLE_X - 9.05, 2715.0, UnitKind::Infantry),
        ];
        squash(&mut units, &Relations::of_teams(&TWO_SIDES));
        assert!(units[1].alive);
    }

    #[test]
    fn a_machine_that_crushes_drives_over_a_soldier_close_by_rather_than_shoot_him() {
        let near = |role: Role, away: f32| {
            let mut tank = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle);
            tank.role = role;
            let soldier = enemy_at(MAP_MIDDLE_X + away, 2715.0, UnitKind::Infantry);
            let mut units = [tank, soldier];
            for _ in 0..100 {
                advance(
                    &mut units,
                    open_ground(),
                    &Relations::of_teams(&TWO_SIDES),
                    0.05,
                );
            }
            units[1].alive
        };
        assert!(!near(Role::HkAssault, 90.5), "run over");
        assert!(
            near(Role::HkAssault, RUN_DOWN_REACH + 90.5),
            "too far to go after"
        );
        assert!(near(Role::AtTrike, 90.5), "a sand bike does not crush");
    }

    #[test]
    fn aircraft_fly_straight_over_cliffs_water_and_units_on_the_ground() {
        let terrain = map_with_impassable_lower_terrain();
        let (water_x, water_z) = (-40..=40)
            .flat_map(|x| (30..=100).map(move |z| (x as f32, z as f32)))
            .find(|&(x, z)| terrain.on_map(x, z) && !terrain.can_walk(x, z))
            .expect("this map has water");
        let mut plane = unit_at(MAP_MIDDLE_X, MAP_MIDDLE_Z, UnitKind::Aircraft);
        plane.destination = (water_x, water_z);
        let mut units = [plane];
        for _ in 0..400 {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.05);
        }
        assert_eq!(
            units[0].destination,
            (water_x, water_z),
            "it did not give up"
        );
        assert!(
            !units[0].is_moving(),
            "it hovers over the water: {:?}",
            units[0]
        );

        let walled = walled(&[(MAP_MIDDLE_X, 2715.0, 22.63, 135.8)]);
        let tank = unit_at(MAP_MIDDLE_X + 90.51, 2715.0, UnitKind::Vehicle);
        let mut units = [
            unit_at(MAP_MIDDLE_X - 226.3, 2715.0, UnitKind::Aircraft),
            tank,
        ];
        units[0].heading = 0.0;
        units[0].destination = (MAP_MIDDLE_X + 226.3, 2715.0);
        for _ in 0..40 {
            advance(&mut units, &walled, &Relations::of_teams(&[0]), 0.05);
            assert_eq!(units[0].z, 2715.0, "never strays: {:?}", units[0]);
            assert_eq!(
                (units[1].x, units[1].z),
                (MAP_MIDDLE_X + 90.51, 2715.0),
                "the tank is not pushed"
            );
        }
        assert!(!units[0].is_moving(), "{:?}", units[0]);
    }

    #[test]
    fn aircraft_keep_clear_of_each_other() {
        let mut units = [
            unit_at(MAP_MIDDLE_X - 226.3, 2715.0, UnitKind::Aircraft),
            unit_at(MAP_MIDDLE_X + 226.3, 2715.0, UnitKind::Aircraft),
        ];
        units[0].destination = (MAP_MIDDLE_X + 226.3, 2715.0);
        units[1].destination = (MAP_MIDDLE_X - 226.3, 2715.0);
        for _ in 0..200 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[]), 0.05);
            assert!(largest_overlap(&units) < 2.263);
        }
        assert!(!units[0].is_moving() && !units[1].is_moving(), "{units:?}");
    }

    #[test]
    fn nothing_on_the_ground_squashes_or_is_squashed_by_aircraft() {
        let mut units = [
            unit_at(MAP_MIDDLE_X - 135.8, 2715.0, UnitKind::Vehicle),
            enemy_at(MAP_MIDDLE_X, 2715.0, UnitKind::Aircraft),
        ];
        units[0].heading = 0.0;
        units[0].destination = (MAP_MIDDLE_X + 135.8, 2715.0);
        for _ in 0..100 {
            advance(
                &mut units,
                open_ground(),
                &Relations::of_teams(&TWO_SIDES),
                0.05,
            );
        }
        assert!(units[1].alive);
        assert_eq!(
            (units[1].x, units[1].z),
            (MAP_MIDDLE_X, 2715.0),
            "the vehicle passed under it"
        );
    }

    #[test]
    fn the_air_and_the_ground_may_be_sent_to_the_same_spot() {
        let mut units = [
            unit_at(MAP_MIDDLE_X - 135.8, 2715.0, UnitKind::Infantry),
            unit_at(MAP_MIDDLE_X + 135.8, 2715.0, UnitKind::Aircraft),
        ];
        units[0].selected = true;
        units[1].selected = true;
        order_move(
            &mut units,
            (MAP_MIDDLE_X, 2263.0),
            open_ground(),
            &Relations::of_teams(&[]),
        );
        assert_eq!(units[0].destination, (MAP_MIDDLE_X, 2263.0));
        assert_eq!(units[1].destination, (MAP_MIDDLE_X, 2263.0));
    }

    #[test]
    fn aircraft_may_be_sent_over_cliffs_and_water_but_not_off_the_map() {
        let walled = walled(&[(MAP_MIDDLE_X, 2715.0, 45.25, 45.25)]);
        let mut units = [unit_at(MAP_MIDDLE_X - 362.0, 2715.0, UnitKind::Aircraft)];
        units[0].selected = true;
        order_move(
            &mut units,
            (MAP_MIDDLE_X, 2715.0),
            &walled,
            &Relations::of_teams(&[0]),
        );
        assert_eq!(
            units[0].destination,
            (MAP_MIDDLE_X, 2715.0),
            "right over the cliff"
        );

        let terrain = map_with_impassable_lower_terrain();
        let water = (-40..=40)
            .flat_map(|x| (30..=100).map(move |z| (x as f32, z as f32)))
            .find(|&(x, z)| terrain.on_map(x, z) && !terrain.can_walk(x, z))
            .expect("this map has water");
        order_move(&mut units, water, terrain, &Relations::of_teams(&[0]));
        assert_eq!(units[0].destination, water, "right over the water");

        order_move(
            &mut units,
            (0.0, -1358.0),
            terrain,
            &Relations::of_teams(&[0]),
        );
        assert!(
            terrain.on_map(units[0].destination.0, units[0].destination.1),
            "{:?}",
            units[0].destination
        );
    }

    #[test]
    fn everyone_starts_with_aircraft_in_the_air() {
        let units = spawn_bases(terrain(0), &COLORS);
        let planes: Vec<_> = units
            .iter()
            .filter(|u| u.kind == UnitKind::Aircraft)
            .collect();
        assert!(!planes.is_empty());
        assert!(
            planes
                .iter()
                .all(|u| u.altitude == CRUISE_ALTITUDE && !u.heavy)
        );
        assert!(
            planes
                .iter()
                .filter(|u| u.owner == 0)
                .all(|u| u.role == Role::AdvCarryall && u.weapon == WeaponKind::Unarmed)
        );
        assert!(
            units
                .iter()
                .filter(|u| !u.kind.flies())
                .all(|u| u.altitude == 0.0)
        );
    }

    fn attacker_and_enemy(enemy_x: f32) -> [Unit; 2] {
        let mut units = [
            unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry),
            enemy_at(MAP_MIDDLE_X + enemy_x, 2715.0, UnitKind::Infantry),
        ];
        units[1].id = 7;
        units[0].selected = true;
        units[0].weapon = WeaponKind::Bullet;
        units
    }

    #[test]
    fn a_unit_told_to_attack_closes_to_within_range_and_stops_there() {
        let mut units = attacker_and_enemy(905.1);
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        assert_eq!(units[0].target, Some(Target::Unit(7)));
        for _ in 0..400 {
            advance(
                &mut units,
                open_ground(),
                &Relations::of_teams(&TWO_SIDES),
                0.05,
            );
        }
        assert!(!units[0].is_moving());
        let away = units[1].x - units[0].x;
        assert!(away <= WeaponKind::Bullet.range(), "in range: {away}");
        assert!(
            away > WeaponKind::Bullet.range() * 0.8,
            "and no nearer than needed: {away}"
        );
        assert_eq!(units[0].target, Some(Target::Unit(7)), "it remembers");
    }

    #[test]
    fn a_unit_follows_a_target_that_moves_away() {
        let mut units = attacker_and_enemy(135.8);
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        advance(
            &mut units,
            open_ground(),
            &Relations::of_teams(&TWO_SIDES),
            0.05,
        );
        assert!(!units[0].is_moving(), "already in range");
        units[1].x = MAP_MIDDLE_X + 1131.0;
        units[1].destination = (MAP_MIDDLE_X + 1131.0, 2715.0);
        for _ in 0..400 {
            advance(
                &mut units,
                open_ground(),
                &Relations::of_teams(&TWO_SIDES),
                0.05,
            );
        }
        assert!(
            units[0].x > MAP_MIDDLE_X + 678.8,
            "it went after it: {:?}",
            units[0]
        );
    }

    #[test]
    fn a_unit_stops_where_it_is_when_its_target_dies() {
        let mut units = attacker_and_enemy(905.1);
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        for _ in 0..10 {
            advance(
                &mut units,
                open_ground(),
                &Relations::of_teams(&TWO_SIDES),
                0.05,
            );
        }
        units[1].alive = false;
        let at = units[0].x;
        advance(
            &mut units,
            open_ground(),
            &Relations::of_teams(&TWO_SIDES),
            0.05,
        );
        assert_eq!(units[0].target, None);
        assert!(!units[0].is_moving());
        assert_eq!(units[0].x, at);
    }

    #[test]
    fn a_move_order_replaces_the_target() {
        let mut units = attacker_and_enemy(905.1);
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        order_move(
            &mut units,
            (MAP_MIDDLE_X - 226.3, 2715.0),
            open_ground(),
            &Relations::of_teams(&TWO_SIDES),
        );
        assert_eq!(units[0].target, None);
        for _ in 0..100 {
            advance(
                &mut units,
                open_ground(),
                &Relations::of_teams(&TWO_SIDES),
                0.05,
            );
        }
        assert!(units[0].x < MAP_MIDDLE_X - 181.0, "{:?}", units[0]);
    }

    #[test]
    fn only_selected_units_able_to_fight_it_take_the_order() {
        let plane = Unit {
            id: 7,
            ..enemy_at(MAP_MIDDLE_X + 905.1, 2715.0, UnitKind::Aircraft)
        };
        let mut mortar = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle);
        mortar.selected = true;
        mortar.weapon = WeaponKind::Mortar;
        let mut idle = unit_at(MAP_MIDDLE_X, 2806.0, UnitKind::Infantry);
        idle.weapon = WeaponKind::Bullet;
        let mut gunner = unit_at(MAP_MIDDLE_X, 2896.0, UnitKind::Infantry);
        gunner.selected = true;
        gunner.weapon = WeaponKind::Missile;
        let mut units = [mortar, idle, gunner, plane];
        order_attack(&mut units, 3, &Relations::of_teams(&TWO_SIDES));
        assert_eq!(units[0].target, None, "mortars cannot aim up");
        assert_eq!(units[1].target, None, "not selected");
        assert_eq!(units[2].target, Some(Target::Unit(7)));
    }

    #[test]
    fn a_unit_cut_off_from_its_target_gives_up_on_it() {
        let terrain = walled(&[
            (MAP_MIDDLE_X, 2534.0, 181.0, 9.051),
            (MAP_MIDDLE_X, 2896.0, 181.0, 9.051),
            (MAP_MIDDLE_X - 181.0, 2715.0, 9.051, 181.0),
            (MAP_MIDDLE_X + 181.0, 2715.0, 9.051, 181.0),
        ]);
        let mut units = attacker_and_enemy(905.1);
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        for _ in 0..1200 {
            advance(&mut units, &terrain, &Relations::of_teams(&TWO_SIDES), 0.05);
        }
        assert_eq!(units[0].target, None);
        assert!(!units[0].is_moving(), "{:?}", units[0]);
    }

    #[test]
    fn a_unit_wedged_behind_others_gives_up_on_its_target() {
        // A row of parked vehicles too tight to pass, across the way to the target.
        let mut units = vec![
            unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry),
            enemy_at(MAP_MIDDLE_X + 905.1, 2715.0, UnitKind::Infantry),
        ];
        units[1].id = 7;
        units[0].selected = true;
        units[0].weapon = WeaponKind::Bullet;
        for i in -8..=8 {
            units.push(unit_at(
                MAP_MIDDLE_X + 67.88,
                2715.0 + i as f32 * 40.73,
                UnitKind::Vehicle,
            ));
        }
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        for _ in 0..1200 {
            advance(
                &mut units,
                open_ground(),
                &Relations::of_teams(&TWO_SIDES),
                0.05,
            );
        }
        assert!(!units[0].is_moving(), "{:?}", units[0]);
    }

    #[test]
    fn everyone_starts_with_a_flame_turret_as_well_in_their_color() {
        let units = spawn_bases(terrain(0), &COLORS);
        for (owner, &color) in COLORS.iter().enumerate() {
            let flame: Vec<_> = units
                .iter()
                .filter(|u| u.owner == owner && u.role == Role::HkFlameTurret)
                .collect();
            assert_eq!(flame.len(), 1);
            assert_eq!(flame[0].color, color);
            assert_eq!(flame[0].weapon, WeaponKind::Flame);
            assert!(!flame[0].is_selected_in_groups(0));
        }
    }

    #[test]
    fn everyone_starts_with_one_tower_of_their_color_with_missiles() {
        let units = spawn_bases(terrain(0), &COLORS);
        for (owner, &color) in COLORS.iter().enumerate() {
            let towers: Vec<_> = units
                .iter()
                .filter(|u| u.owner == owner && u.role == Role::AtRocketTurret)
                .collect();
            assert_eq!(towers.len(), 1);
            assert_eq!(towers[0].color, color);
            assert_eq!(towers[0].weapon, WeaponKind::TowerRockets);
            assert_eq!(towers[0].health, UnitKind::Tower.max_health());
            assert!(!towers[0].is_selected_in_groups(0));
        }
    }

    #[test]
    fn nothing_moves_a_tower_or_runs_it_over() {
        let mut units = [
            unit_at(MAP_MIDDLE_X - 181.0, 2715.0, UnitKind::Vehicle),
            enemy_at(MAP_MIDDLE_X, 2715.0, UnitKind::Tower),
        ];
        units[0].heading = 0.0;
        units[0].destination = (MAP_MIDDLE_X + 181.0, 2715.0);
        for _ in 0..400 {
            advance(
                &mut units,
                open_ground(),
                &Relations::of_teams(&TWO_SIDES),
                0.05,
            );
        }
        assert!(units[1].alive, "not squashed");
        assert_eq!(
            (units[1].x, units[1].z),
            (MAP_MIDDLE_X, 2715.0),
            "not pushed"
        );
        assert!(
            !units[0].is_moving(),
            "and the vehicle drove around it: {:?}",
            units[0]
        );
    }

    #[test]
    fn no_order_sends_anyone_right_onto_a_tower() {
        let mut units = [
            unit_at(MAP_MIDDLE_X - 362.0, 2715.0, UnitKind::Vehicle),
            enemy_at(MAP_MIDDLE_X, 2715.0, UnitKind::Tower),
        ];
        units[0].selected = true;
        order_move(
            &mut units,
            (MAP_MIDDLE_X, 2715.0),
            open_ground(),
            &Relations::of_teams(&TWO_SIDES),
        );
        assert_ne!(units[0].destination, (MAP_MIDDLE_X, 2715.0));
    }

    #[test]
    fn a_towers_two_tubes_stand_side_by_side_ahead_of_it_where_it_is_aimed() {
        let mut tower = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Tower);
        tower.heading = 0.0;
        let first = tower.muzzle();
        tower.second_tube = true;
        let second = tower.muzzle();
        assert!(first.0 > 0.0 && second.0 > 0.0, "ahead of it, to the east");
        assert_eq!(first.0, second.0);
        assert!((first.2 - second.2).abs() > 9.051, "side by side");
    }

    fn produced(role: Role) -> Unit {
        let mut units = Vec::new();
        let side = (0, TeamColor::Blue);
        place_unit(
            &mut units,
            open_ground(),
            (MAP_MIDDLE_X, 2715.0),
            role,
            role.weapon(),
            side,
            99,
        );
        units[0]
    }

    #[test]
    fn production_makes_each_role_with_its_own_equipment_and_names() {
        let expected = [
            (Role::Scout, WeaponKind::Unarmed, "Scout"),
            (Role::AtInfantry, WeaponKind::Bullet, "Infantry"),
            (Role::AtSniper, WeaponKind::Sniper, "Sniper"),
            (Role::Engineer, WeaponKind::Pistol, "Engineer"),
            (Role::AtKindjal, WeaponKind::Pistol, "Kindjal Infantry"),
            (Role::HkAssault, WeaponKind::Cannon, "Assault Tank"),
            (Role::AtRepairUnit, WeaponKind::Repair, "Repair Vehicle"),
            (Role::HkInkVine, WeaponKind::Mortar, "Inkvine Catapult"),
            (Role::AtMongoose, WeaponKind::Missile, "Mongoose"),
            (Role::AtMinotaurus, WeaponKind::Bombard, "Minotaurus"),
            (Role::HkMissile, WeaponKind::Rockets, "Missile Tank"),
            (Role::HkAdp, WeaponKind::AutoGun, "Air Defense Platform"),
            (Role::AdvCarryall, WeaponKind::Unarmed, "Advanced Carryall"),
            (Role::AtAdp, WeaponKind::AirMissile, "Air Drone"),
            (Role::AtOrni, WeaponKind::Rockets, "Ornithopter"),
            (Role::HkGunship, WeaponKind::HeavyRockets, "Gunship"),
            (Role::HkFlamer, WeaponKind::Flame, "Flamethrower Infantry"),
            (Role::OrChemical, WeaponKind::Gas, "Chemical Trooper"),
        ];
        for (role, weapon, name) in expected {
            let unit = produced(role);
            assert_eq!((unit.weapon, unit.name()), (weapon, name));
            assert_eq!(unit.health, unit.max_health());
            assert_eq!((unit.id, unit.owner), (99, 0));
        }
    }

    #[test]
    fn production_never_stacks_units_on_each_other() {
        let mut units = base_of(0);
        for id in 0..12 {
            assert!(produce(&mut units, open_ground(), Role::Scout, 0, 10 + id));
        }
        // Those already by the door step aside for each new one.
        for _ in 0..200 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        }
        assert!(
            largest_overlap(&units) <= 1.0,
            "{}",
            largest_overlap(&units)
        );
    }

    #[test]
    fn soldiers_out_of_the_barracks_take_its_door_square_the_earlier_stepping_aside() {
        let mut units = base_of(0);
        let barracks = *units.iter().find(|u| u.role == Role::Barracks).unwrap();
        let door = door_square(&barracks).unwrap();
        let (aside_x, aside_z) = barracks.facing.turned((CELL_SIDE, 0.0));
        let soldiers = |units: &[Unit]| -> Vec<(f32, f32)> {
            units
                .iter()
                .filter(|u| u.role == Role::AtInfantry)
                .map(|u| (u.x, u.z))
                .collect()
        };
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) < ARRIVED * 2.0;
        for id in 0..3 {
            assert!(produce(
                &mut units,
                open_ground(),
                Role::AtInfantry,
                0,
                100 + id
            ));
            for _ in 0..100 {
                advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
            }
        }
        let stood = soldiers(&units);
        let square = |n: f32| (door.0 + aside_x * n, door.1 + aside_z * n);
        assert!(
            near(stood[2], square(0.0)),
            "the last by the door: {stood:?} {door:?}"
        );
        assert!(
            near(stood[1], square(1.0)),
            "the one before a square aside: {stood:?}"
        );
        assert!(
            near(stood[0], square(2.0)),
            "the first two squares aside: {stood:?}"
        );
    }

    #[test]
    fn vehicles_made_in_a_hurry_sort_themselves_out_beyond_the_door() {
        let mut units = base_of(0);
        for unit in &mut units {
            unit.house = Faction::Harkonnen;
        }
        for id in 0..12 {
            assert!(produce(
                &mut units,
                open_ground(),
                Role::HkMissile,
                0,
                10 + id
            ));
        }
        // Out between the real shapes of a crowded base, packed a machine's width apart, a
        // dozen at once take three quarters of a minute.
        for _ in 0..900 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        }
        // Packed a machine's width apart, those pressed between others rest touching.
        assert!(
            largest_overlap(&units) <= 1.0,
            "{}",
            largest_overlap(&units)
        );
        assert!(units.iter().all(|u| !u.is_moving()));
    }

    #[test]
    fn the_platform_and_the_drone_stay_in_the_air() {
        for role in [Role::HkAdp, Role::AtAdp] {
            assert_eq!(role.kind(), UnitKind::Aircraft);
            assert_eq!(produced(role).altitude, CRUISE_ALTITUDE);
        }
    }

    #[test]
    fn the_drone_can_be_told_to_attack_only_aircraft_and_the_platform_anything() {
        let (plane, tank) = (
            enemy_at(MAP_MIDDLE_X + 45.25, 2715.0, UnitKind::Aircraft),
            enemy_at(MAP_MIDDLE_X + 45.25, 2715.0, UnitKind::Vehicle),
        );
        let (drone, platform) = (produced(Role::AtAdp), produced(Role::HkAdp));
        assert!(drone.can_attack(&plane, &Relations::of_teams(&TWO_SIDES)));
        assert!(!drone.can_attack(&tank, &Relations::of_teams(&TWO_SIDES)));
        assert!(platform.can_attack(&plane, &Relations::of_teams(&TWO_SIDES)));
        assert!(platform.can_attack(&tank, &Relations::of_teams(&TWO_SIDES)));
    }

    #[test]
    fn flamethrower_infantry_and_chemical_troopers_can_be_told_to_attack_the_ground_but_not_aircraft()
     {
        let (plane, tank) = (
            enemy_at(MAP_MIDDLE_X + 45.25, 2715.0, UnitKind::Aircraft),
            enemy_at(MAP_MIDDLE_X + 45.25, 2715.0, UnitKind::Vehicle),
        );
        for role in [Role::HkFlamer, Role::OrChemical] {
            let unit = produced(role);
            assert!(
                unit.can_attack(&tank, &Relations::of_teams(&TWO_SIDES)),
                "{role:?}"
            );
            assert!(
                !unit.can_attack(&plane, &Relations::of_teams(&TWO_SIDES)),
                "{role:?}"
            );
        }
    }

    #[test]
    fn scouts_run_fast_and_can_attack_nobody() {
        let scout = produced(Role::Scout);
        assert!(scout.speed() > Role::AtInfantry.speed(scout.house));
        let enemy = enemy_at(MAP_MIDDLE_X + 45.25, 2715.0, UnitKind::Infantry);
        assert!(!scout.can_attack(&enemy, &Relations::of_teams(&TWO_SIDES)));
    }

    #[test]
    fn kindjal_infantry_deploys_into_a_cannon_stays_put_and_can_pack_up_again() {
        let mut units = vec![produced(Role::AtKindjal)];
        units[0].selected = true;
        toggle_deploy(&mut units, open_ground());
        assert!(units[0].deployed);
        assert_eq!(units[0].weapon, WeaponKind::Cannon);

        let at = (units[0].x, units[0].z);
        order_move(
            &mut units,
            (MAP_MIDDLE_X + 452.5, 2715.0),
            open_ground(),
            &Relations::of_teams(&[0]),
        );
        for _ in 0..40 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        }
        assert_eq!((units[0].x, units[0].z), at, "dug in");

        toggle_deploy(&mut units, open_ground());
        assert_eq!(units[0].weapon, WeaponKind::Pistol);
        order_move(
            &mut units,
            (MAP_MIDDLE_X + 452.5, 2715.0),
            open_ground(),
            &Relations::of_teams(&[0]),
        );
        advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        assert_eq!((units[0].x, units[0].z), at, "packing its gun up first");
        assert!(units[0].is_setting_up_or_packing());
        for _ in 0..60 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        }
        assert_ne!((units[0].x, units[0].z), at, "on the move again");
    }

    #[test]
    fn deploying_stops_a_unit_and_only_selected_kindjal_infantry_takes_the_order() {
        let mut units = vec![
            produced(Role::AtKindjal),
            produced(Role::AtSniper),
            produced(Role::AtKindjal),
        ];
        units[0].selected = true;
        units[1].selected = true;
        units[0].destination = (MAP_MIDDLE_X + 452.5, 2715.0);
        toggle_deploy(&mut units, open_ground());
        assert!(!units[0].is_moving());
        assert!(!units[1].deployed);
        assert!(!units[2].deployed);
    }

    #[test]
    fn a_deployed_unit_told_to_attack_does_not_walk_off_after_its_target() {
        let mut units = vec![
            produced(Role::AtKindjal),
            enemy_at(MAP_MIDDLE_X + 1131.0, 2715.0, UnitKind::Infantry),
        ];
        units[1].id = 7;
        units[0].selected = true;
        toggle_deploy(&mut units, open_ground());
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        for _ in 0..40 {
            advance(
                &mut units,
                open_ground(),
                &Relations::of_teams(&TWO_SIDES),
                0.05,
            );
        }
        assert_eq!(units[0].target, Some(Target::Unit(7)));
        assert!(!units[0].is_moving());
    }

    fn engineer_and_building() -> Vec<Unit> {
        let mut engineer = produced(Role::Engineer);
        engineer.selected = true;
        engineer.x = MAP_MIDDLE_X - 362.0;
        engineer.destination = (engineer.x, engineer.z);
        let mut building = produced(Role::Windtrap);
        (building.x, building.owner, building.id) = (MAP_MIDDLE_X, 1, 7);
        building.destination = (building.x, building.z);
        vec![engineer, building]
    }

    /// Lets these go on for 10 seconds, engineers going into buildings as they reach them.
    fn advance_with_engineers(units: &mut Vec<Unit>) {
        let teams = Relations::of_teams(&TWO_SIDES);
        for _ in 0..200 {
            advance(units, open_ground(), &teams, 0.05);
            enter_buildings(units, &teams);
        }
    }

    #[test]
    fn an_engineer_that_reaches_an_enemy_building_goes_into_it_and_takes_it_in_its_colour() {
        let mut units = engineer_and_building();
        let (color, health) = (units[0].color, units[1].health);
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        advance_with_engineers(&mut units);
        assert_eq!(units.len(), 1, "the engineer went in");
        assert_eq!((units[0].owner, units[0].color), (0, color));
        assert_eq!(units[0].health, health, "unharmed");
    }

    #[test]
    fn an_engineer_sent_into_its_own_damaged_building_mends_it_fully_and_is_gone() {
        let teams = Relations::of_teams(&TWO_SIDES);
        let mut units = engineer_and_building();
        units[1].owner = 0;
        assert!(
            !units[0].can_go_into(&units[1], &teams),
            "not when unharmed"
        );
        units[1].health = units[1].max_health() / 3.0;
        assert!(units[0].can_mend(&units[1]) && !units[0].can_capture(&units[1], &teams));
        order_attack(&mut units, 1, &teams);
        advance_with_engineers(&mut units);
        assert_eq!(units.len(), 1, "the engineer went in");
        assert_eq!(units[0].owner, 0);
        assert_eq!(units[0].health, units[0].max_health());
    }

    #[test]
    fn engineers_sent_at_a_building_the_first_takes_whole_stop_and_stay() {
        let teams = Relations::of_teams(&TWO_SIDES);
        let mut units = engineer_and_building();
        let mut second = units[0];
        (second.id, second.x) = (8, units[0].x - 400.0);
        second.destination = (second.x, second.z);
        units.push(second);
        order_attack(&mut units, 1, &teams);
        advance_with_engineers(&mut units);
        let building = units.iter().find(|u| u.id == 7).unwrap();
        assert_eq!(building.owner, 0, "taken");
        assert!(
            units.iter().any(|u| u.id == 8),
            "the second is not used up: {units:?}"
        );
    }

    #[test]
    fn a_dead_engineer_captures_nothing_and_only_engineers_capture() {
        let mut units = engineer_and_building();
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        units[0].alive = false;
        advance_with_engineers(&mut units);
        assert_eq!(units[1].owner, 1);

        let mut units = engineer_and_building();
        units[0].role = Role::AtInfantry;
        units[0].weapon = WeaponKind::Bullet;
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        advance_with_engineers(&mut units);
        assert_eq!(units[1].owner, 1);
    }

    #[test]
    fn those_attacking_a_building_stop_when_it_changes_sides() {
        let mut gunner = produced(Role::AtInfantry);
        gunner.selected = true;
        gunner.x = MAP_MIDDLE_X - 905.1;
        let mut tower = enemy_at(0.0, gunner.z, UnitKind::Tower);
        tower.id = 7;
        let mut units = [gunner, tower];
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        advance(
            &mut units,
            open_ground(),
            &Relations::of_teams(&TWO_SIDES),
            0.05,
        );
        assert!(units[0].is_moving());
        (units[1].owner, units[1].color) = (0, TeamColor::Blue);
        advance(
            &mut units,
            open_ground(),
            &Relations::of_teams(&TWO_SIDES),
            0.05,
        );
        assert_eq!(units[0].target, None);
        assert!(!units[0].is_moving());
    }

    #[test]
    fn a_unit_told_to_attack_a_place_closes_to_within_range_and_stays_on_the_order() {
        let mut units = [unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry)];
        units[0].selected = true;
        order_attack_place(&mut units, (MAP_MIDDLE_X + 905.1, 2715.0));
        assert_eq!(
            units[0].target,
            Some(Target::Place(MAP_MIDDLE_X + 905.1, 2715.0))
        );
        for _ in 0..400 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        }
        assert!(!units[0].is_moving());
        let away = MAP_MIDDLE_X + 905.1 - units[0].x;
        assert!(
            away <= WeaponKind::Bullet.range() && away > 135.8,
            "it did not go all the way: {away}"
        );
        assert_eq!(
            units[0].target,
            Some(Target::Place(MAP_MIDDLE_X + 905.1, 2715.0)),
            "the order stands"
        );

        order_move(
            &mut units,
            (MAP_MIDDLE_X, 2715.0),
            open_ground(),
            &Relations::of_teams(&[0]),
        );
        assert_eq!(units[0].target, None, "until a move order replaces it");
    }

    #[test]
    fn a_unit_already_in_range_of_a_place_does_not_move() {
        let mut units = [unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry)];
        units[0].selected = true;
        order_attack_place(&mut units, (MAP_MIDDLE_X + 135.8, 2715.0));
        advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        assert_eq!(units[0].x, MAP_MIDDLE_X);
    }

    #[test]
    fn those_unable_to_hit_the_ground_take_no_order_to_attack_a_place() {
        let mut scout = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        scout.weapon = WeaponKind::Unarmed;
        let mut drone = unit_at(MAP_MIDDLE_X, 2806.0, UnitKind::Aircraft);
        drone.weapon = WeaponKind::AirMissile;
        let mut fixer = unit_at(MAP_MIDDLE_X, 2896.0, UnitKind::Vehicle);
        fixer.weapon = WeaponKind::Repair;
        let mut units = [scout, drone, fixer];
        for unit in &mut units {
            unit.selected = true;
        }
        order_attack_place(&mut units, (MAP_MIDDLE_X + 226.3, 2715.0));
        assert!(units.iter().all(|u| u.target.is_none()));
    }

    fn with_ids<const N: usize>(mut units: [Unit; N]) -> [Unit; N] {
        for (i, unit) in units.iter_mut().enumerate() {
            unit.id = i as u32 + 1;
        }
        units
    }

    #[test]
    fn a_forced_target_is_remembered_even_if_it_is_a_friend_and_its_death_frees_the_unit() {
        let mut gunner = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        gunner.selected = true;
        let mut units = with_ids([
            gunner,
            unit_at(MAP_MIDDLE_X + 905.1, 2715.0, UnitKind::Infantry),
        ]);
        order_force_attack(&mut units, 1, &Relations::of_teams(&[0]));
        assert_eq!(units[0].target, Some(Target::Forced(2)));
        for _ in 0..400 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        }
        assert!(
            units[0].x > MAP_MIDDLE_X + 452.5,
            "it went after its friend: {:?}",
            units[0]
        );
        assert_eq!(units[0].target, Some(Target::Forced(2)));

        units[1].alive = false;
        advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        assert_eq!(units[0].target, None, "free");
        assert!(!units[0].is_moving());
    }

    #[test]
    fn no_unit_is_forced_to_target_itself() {
        let mut gunner = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        gunner.selected = true;
        let mut units = with_ids([gunner]);
        order_force_attack(&mut units, 0, &Relations::of_teams(&[0]));
        assert_eq!(units[0].target, None);
    }

    #[test]
    fn forcing_an_attack_on_an_enemy_is_an_ordinary_attack() {
        let mut gunner = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        gunner.selected = true;
        let mut units = with_ids([
            gunner,
            enemy_at(MAP_MIDDLE_X + 226.3, 2715.0, UnitKind::Infantry),
        ]);
        order_force_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        assert_eq!(units[0].target, Some(Target::Unit(2)));
    }

    fn fixer_at(x: f32, z: f32) -> Unit {
        let mut fixer = unit_at(x, z, UnitKind::Vehicle);
        fixer.role = Role::AtRepairUnit;
        fixer.weapon = WeaponKind::Repair;
        fixer.selected = true;
        fixer
    }

    #[test]
    fn a_repair_vehicle_goes_to_a_friendly_vehicle_it_was_sent_to_and_its_death_frees_it() {
        let mut units = with_ids([
            fixer_at(MAP_MIDDLE_X, 2715.0),
            unit_at(MAP_MIDDLE_X + 905.1, 2715.0, UnitKind::Vehicle),
        ]);
        order_attack(&mut units, 1, &Relations::of_teams(&[0]));
        assert_eq!(units[0].target, Some(Target::Unit(2)));
        for _ in 0..400 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        }
        let away = units[1].x - units[0].x;
        assert!(away <= WeaponKind::Repair.range(), "within reach: {away}");
        assert!(!units[0].is_moving());

        units[1].alive = false;
        advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        assert_eq!(units[0].target, None);
    }

    #[test]
    fn a_repair_vehicle_can_be_sent_only_to_friendly_vehicles_other_than_itself() {
        let ally = Unit {
            owner: 1,
            ..unit_at(MAP_MIDDLE_X + 226.3, 2715.0, UnitKind::Vehicle)
        };
        let fixer = fixer_at(MAP_MIDDLE_X, 2715.0);
        let id = |mut unit: Unit| {
            unit.id = 9;
            unit
        };
        assert!(fixer.can_fix(
            &id(unit_at(MAP_MIDDLE_X + 226.3, 2715.0, UnitKind::Vehicle)),
            &Relations::of_teams(&[0])
        ));
        assert!(
            fixer.can_fix(&id(ally), &Relations::of_teams(&[0, 0])),
            "an ally"
        );
        assert!(
            !fixer.can_fix(&id(ally), &Relations::of_teams(&TWO_SIDES)),
            "an enemy"
        );
        assert!(
            !fixer.can_fix(
                &id(unit_at(MAP_MIDDLE_X + 226.3, 2715.0, UnitKind::Infantry)),
                &Relations::of_teams(&[0])
            ),
            "infantry"
        );
        assert!(!fixer.can_fix(&fixer, &Relations::of_teams(&[0])), "itself");
    }

    #[test]
    fn a_repair_vehicle_fixes_aircraft_only_while_they_are_grounded() {
        let fixer = fixer_at(MAP_MIDDLE_X, 2715.0);
        let mut plane = unit_at(MAP_MIDDLE_X + 226.3, 2715.0, UnitKind::Aircraft);
        plane.id = 9;
        assert!(
            !fixer.can_fix(&plane, &Relations::of_teams(&[0])),
            "in the air"
        );
        plane.altitude = 0.0;
        assert!(
            fixer.can_fix(&plane, &Relations::of_teams(&[0])),
            "on the ground"
        );
    }

    #[test]
    fn a_unit_climbs_the_three_levels_its_rules_give_it_and_keeps_what_each_set() {
        // The rules' Atreides infantry: 800 health and half as much damage again at a score
        // of 5, repair at 10, and half the harm at 20.
        let mut unit = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        assert_eq!(unit.role, Role::AtInfantry);
        let steps = [(0, 0, 600.0, 1.0, 0.0, 1.0), (4, 0, 600.0, 1.0, 0.0, 1.0)];
        let levels = [
            (5, 1, 800.0, 1.5, 0.0, 1.0),
            (10, 2, 800.0, 1.5, UPDATES_PER_SECOND, 1.0),
            (20, 3, 800.0, 1.5, UPDATES_PER_SECOND, 0.5),
            (1000, 3, 800.0, 1.5, UPDATES_PER_SECOND, 0.5),
        ];
        for (score, rank, health, power, repair, harm) in steps.into_iter().chain(levels) {
            unit.experience = score;
            assert_eq!(unit.rank(), rank, "at {score}");
            assert_eq!(unit.max_health(), health, "at {score}");
            assert_eq!(unit.attack_power(), power, "at {score}");
            assert_eq!(unit.self_repair(), repair, "at {score}");
            assert_eq!(unit.harm_taken(), harm, "at {score}");
        }
    }

    #[test]
    fn levels_set_speed_and_range_where_the_rules_say_and_some_units_have_none() {
        let mut trike = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle);
        trike.role = Role::AtTrike;
        trike.weapon = WeaponKind::Bullet;
        let (speed, range) = (trike.speed(), trike.range());
        trike.experience = 20;
        assert_eq!(trike.speed(), 20.0 * UPDATES_PER_SECOND);
        assert_eq!(trike.range(), range);
        trike.experience = 40;
        assert_eq!(trike.range(), range * 1.5);
        assert!(trike.speed() > speed);
        let mut scout = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        scout.role = Role::Scout;
        scout.experience = 1000;
        assert_eq!(scout.rank(), 0, "scouts have no levels");
        assert_eq!(Role::Engineer.veterancy(Faction::Atreides), None);
        assert!(Role::Engineer.veterancy(Faction::Harkonnen).is_some());
    }

    #[test]
    fn a_kill_scores_what_the_rules_give_the_one_killed() {
        assert_eq!(Role::Scout.score(), 1);
        assert_eq!(Role::AtInfantry.score(), 2);
        assert_eq!(Role::HkAssault.score(), 4);
        assert_eq!(Role::Refinery.score(), 4);
        assert_eq!(Role::Wall.score(), 0, "the rules give walls none");
    }

    #[test]
    fn a_kind_is_as_much_of_a_threat_to_the_computer_as_the_rules_last_say() {
        use Faction::{Atreides, Harkonnen, Ordos};
        assert_eq!(Role::AtTrike.ai_threat(Atreides), 50);
        assert_eq!(Role::AtAdp.ai_threat(Atreides), 60, "the last of its two");
        assert_eq!(Role::Mcv.ai_threat(Ordos), 5);
        assert_eq!(Role::Scout.ai_threat(Harkonnen), 0, "given none");
        let scientist = Role::named("IXScientist").unwrap().0;
        assert_eq!(scientist.ai_threat(Atreides), 60);
        let civilian = Role::Civilian(Gender::Male);
        assert_eq!(civilian.ai_threat(Atreides), 0, "the rules give none");
        assert_eq!(Role::Wall.ai_threat(Atreides), 0);
    }

    #[test]
    fn a_side_stands_one_way_towards_another_and_a_new_one_is_nothing_to_anyone() {
        let mut teams = Relations::of_teams(&[0, 1, 0]);
        assert!(are_enemies(&teams, 0, 1) && are_enemies(&teams, 1, 0));
        assert!(are_friends(&teams, 0, 2) && are_friends(&teams, 2, 0));
        let added = teams.add();
        assert_eq!((added, teams.len()), (3, 4));
        assert_eq!(teams.stance(3, 0), Stance::Neutral);
        assert_eq!(teams.stance(1, 3), Stance::Neutral);
        assert!(are_friends(&teams, 3, 3));
        teams.set(0, 3, Stance::Enemy);
        assert!(are_enemies(&teams, 0, 3));
        assert!(!are_enemies(&teams, 3, 0), "one way");
        teams.set(3, 3, Stance::Enemy);
        assert!(are_friends(&teams, 3, 3), "always its own friend");
        assert_eq!(teams.stance(NEUTRAL, 0), Stance::Neutral, "nobody's");
    }

    #[test]
    fn units_see_as_far_as_the_rules_view_range_or_their_reach() {
        let mut scout = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        scout.role = Role::Scout;
        assert_eq!(scout.sight(), 20.0 * CELL_SIDE);
        let mut yard = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Building);
        yard.role = Role::Refinery;
        assert_eq!(yard.sight(), 10.0 * CELL_SIDE);
        let mut mortar = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        mortar.role = Role::OrMortar;
        mortar.weapon = WeaponKind::Mortar;
        assert!(
            mortar.sight() > 8.0 * CELL_SIDE,
            "it sees as far as it shells"
        );
    }

    #[test]
    fn a_unit_raised_a_level_has_the_score_that_reaches_it_and_none_past_the_last() {
        let mut unit = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        unit.health = 300.0;
        assert!(unit.raise_rank());
        assert_eq!((unit.rank(), unit.experience), (1, 5));
        assert_eq!(unit.health, 400.0, "the share of its health kept");
        assert!(unit.raise_rank() && unit.raise_rank());
        assert_eq!(unit.rank(), 3);
        let score = unit.experience;
        assert!(!unit.raise_rank(), "no level past the third");
        assert_eq!((unit.rank(), unit.experience), (3, score));
    }

    #[test]
    fn a_unit_leaves_by_the_nearest_entrance_once_it_comes_to_it() {
        let entrances = [(0.0, 3000.0), (8000.0, 3000.0)];
        assert_eq!(
            nearest_exit(&entrances, (7000.0, 0.0)),
            Some((8000.0, 3000.0))
        );
        assert_eq!(nearest_exit(&[], (7000.0, 0.0)), None);
        let mut unit = unit_at(4000.0, 3000.0, UnitKind::Vehicle);
        assert!(!at_an_exit(&unit, &entrances), "in the middle");
        unit.x = 8000.0 - 2.0 * CELL_SIDE;
        assert!(at_an_exit(&unit, &entrances));
        assert!(!at_an_exit(&unit, &[]), "no entrances");
        unit.alive = false;
        assert!(!at_an_exit(&unit, &entrances), "the dead stay");
    }

    #[test]
    fn a_new_level_keeps_the_share_of_health_it_had() {
        let mut unit = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        unit.health = 300.0;
        unit.gain_experience(4);
        assert_eq!(unit.health, 300.0, "no new level yet");
        unit.gain_experience(1);
        assert_eq!(unit.rank(), 1);
        assert_eq!(unit.health, 400.0, "half of 800, as it had half of 600");
    }

    #[test]
    fn experienced_units_get_there_faster() {
        let run_for = |experience: u32| {
            let mut units = [unit_at(MAP_MIDDLE_X - 905.1, 2715.0, UnitKind::Vehicle)];
            units[0].role = Role::HkBuzzsaw;
            units[0].experience = experience;
            units[0].heading = 0.0;
            units[0].destination = (MAP_MIDDLE_X + 905.1, 2715.0);
            for _ in 0..40 {
                advance(&mut units, open_ground(), &Relations::of_teams(&[]), 0.05);
            }
            units[0].x
        };
        assert!(run_for(8) > run_for(0));
    }

    #[test]
    fn running_over_infantry_earns_experience() {
        let mut units = [
            unit_at(MAP_MIDDLE_X - 135.8, 2715.0, UnitKind::Vehicle),
            enemy_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry),
        ];
        units[0].heading = 0.0;
        units[0].destination = (MAP_MIDDLE_X + 135.8, 2715.0);
        for _ in 0..100 {
            advance(
                &mut units,
                open_ground(),
                &Relations::of_teams(&TWO_SIDES),
                0.05,
            );
        }
        assert!(!units[1].alive);
        assert_eq!(units[0].experience, Role::AtInfantry.score());
    }

    #[test]
    fn a_unit_sees_farther_than_it_can_hit_and_scouts_see_farthest_of_the_infantry() {
        for role in [
            Role::AtInfantry,
            Role::AtSniper,
            Role::HkAssault,
            Role::HkInkVine,
            Role::HkMissile,
            Role::AdvCarryall,
            Role::AtRocketTurret,
        ] {
            let unit = produced(role);
            assert!(unit.sight() > unit.weapon.range(), "{role:?}");
        }
        assert!(produced(Role::Scout).sight() > produced(Role::AtInfantry).sight());
    }

    fn drone_at(x: f32, z: f32) -> Unit {
        let mut drone = Unit::for_test(x, z, UnitKind::Aircraft);
        drone.role = Role::AtAdp;
        drone.weapon = WeaponKind::AirMissile;
        drone
    }

    #[test]
    fn a_drone_never_stops_it_comes_to_where_it_was_sent_and_circles_there_leaning_in() {
        let terrain = crate::battlefield::terrain(0);
        let start = (MAP_MIDDLE_X, MAP_MIDDLE_Z);
        let mut units = [drone_at(start.0 + 678.8, start.1)];
        units[0].destination = start;
        for _ in 0..200 {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.05);
        }
        let drone = units[0];
        assert_eq!(drone.altitude, CRUISE_ALTITUDE, "it cannot land");
        let mut least = f32::MAX;
        let mut most = 0.0_f32;
        let mut headings = 0.0;
        for _ in 0..200 {
            let before = (units[0].x, units[0].z, units[0].heading);
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.05);
            let moved = (units[0].x - before.0).hypot(units[0].z - before.1);
            assert!(moved > 13.58, "always on the move: {moved}");
            headings += turn_between(before.2, units[0].heading);
            let away = (units[0].x - start.0).hypot(units[0].z - start.1);
            least = least.min(away);
            most = most.max(away);
        }
        assert!(
            least > drone.circle_radius() * 0.5 && most < drone.circle_radius() * 1.5,
            "{least}..{most}"
        );
        assert!(headings.abs() > TAU, "round and round: {headings}");
        assert_eq!(units[0].bank.signum(), headings.signum(), "into the turn");
        assert!(units[0].bank.abs() > 0.2, "{}", units[0].bank);
    }

    #[test]
    fn a_drone_sent_to_the_edge_or_a_corner_of_the_map_glides_along_the_edge_and_never_sticks() {
        let terrain = crate::battlefield::terrain(0);
        let last = terrain.cells().0 as f32;
        for (u, v) in [
            (last - 0.5, last / 2.0),
            (last / 2.0, 0.5),
            (last - 0.5, last - 0.5),
        ] {
            let edge = crate::battlefield::grid_to_world(u, v);
            let mut units = [drone_at(MAP_MIDDLE_X, MAP_MIDDLE_Z)];
            units[0].destination = edge;
            for _ in 0..800 {
                let before = (units[0].x, units[0].z);
                advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.05);
                let moved = (units[0].x - before.0).hypot(units[0].z - before.1);
                assert!(moved > 13.58, "stuck at {before:?} going to {edge:?}");
                assert!(terrain.on_map(units[0].x, units[0].z));
            }
            let away = (units[0].x - edge.0).hypot(units[0].z - edge.1);
            assert!(
                away < units[0].circle_radius() * 2.5,
                "still about where it was sent: {away}"
            );
        }
    }

    #[test]
    fn a_drone_ordered_to_attack_circles_its_target_and_does_not_stand_still_at_range() {
        let terrain = crate::battlefield::terrain(0);
        let mut enemy = Unit::for_test(MAP_MIDDLE_X, MAP_MIDDLE_Z, UnitKind::Aircraft);
        enemy.owner = 1;
        enemy.id = 7;
        let mut drone = drone_at(MAP_MIDDLE_X + 407.3, MAP_MIDDLE_Z);
        drone.id = 1;
        drone.target = Some(Target::Unit(7));
        let mut units = [drone, enemy];
        for _ in 0..200 {
            advance(&mut units, terrain, &Relations::of_teams(&[0, 1]), 0.05);
        }
        assert_eq!(units[0].destination, (MAP_MIDDLE_X, MAP_MIDDLE_Z));
        let circle = units[0].circle_radius();
        assert!((units[0].x - MAP_MIDDLE_X).hypot(units[0].z - MAP_MIDDLE_Z) < circle * 1.6);
    }

    fn ornithopter_at(x: f32, z: f32) -> Unit {
        let mut unit = Unit::for_test(x, z, UnitKind::Aircraft);
        unit.role = Role::AtOrni;
        unit.weapon = WeaponKind::Rockets;
        unit.altitude = 0.0;
        unit.selected = true;
        unit
    }

    #[test]
    fn an_ornithopter_starts_on_the_ground_goes_up_turns_flies_and_then_sits() {
        assert_eq!(produced(Role::AtOrni).altitude, 0.0);
        let terrain = crate::battlefield::terrain(0);
        let goal = (MAP_MIDDLE_X + 362.0, MAP_MIDDLE_Z);
        let mut units = [ornithopter_at(MAP_MIDDLE_X, MAP_MIDDLE_Z)];
        assert!(units[0].can_be_repaired(), "while it sits");
        order_move(&mut units, goal, terrain, &Relations::of_teams(&[0]));
        let heading = units[0].heading;
        let at_goal = units[0].destination;
        // First only up.
        advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.5);
        assert!(units[0].altitude > 0.0);
        assert!(!units[0].can_be_repaired());
        assert_eq!((units[0].x, units[0].heading), (MAP_MIDDLE_X, heading));
        while units[0].altitude < CRUISE_ALTITUDE {
            assert_eq!(units[0].x, MAP_MIDDLE_X, "not off yet");
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.05);
        }
        // Then it turns on the spot.
        let (mut turned, mut ticks) = (false, 0);
        while units[0].x == MAP_MIDDLE_X && ticks < 100 {
            turned |= units[0].heading != heading;
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.05);
            ticks += 1;
        }
        assert!(turned, "before it sets off");
        assert_eq!(units[0].altitude, CRUISE_ALTITUDE);
        // Then there, and down.
        for _ in 0..200 {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.05);
        }
        assert!((units[0].x - at_goal.0).hypot(units[0].z - at_goal.1) <= ARRIVED);
        assert_eq!(units[0].altitude, 0.0, "it sits");
        assert!(!units[0].is_moving());
    }

    #[test]
    fn an_ornithopter_told_to_attack_goes_up_stays_up_to_fire_and_sits_again_once_it_is_over() {
        let terrain = crate::battlefield::terrain(0);
        let mut enemy = Unit::for_test(MAP_MIDDLE_X + 226.3, MAP_MIDDLE_Z, UnitKind::Infantry);
        enemy.owner = 1;
        enemy.id = 7;
        let mut sitting = ornithopter_at(MAP_MIDDLE_X, MAP_MIDDLE_Z);
        sitting.id = 1;
        let mut units = [sitting, enemy];
        order_attack(&mut units, 1, &Relations::of_teams(&[0, 1]));
        assert!(!units[0].can_launch());
        for _ in 0..60 {
            advance(&mut units, terrain, &Relations::of_teams(&[0, 1]), 0.05);
        }
        assert_eq!(units[0].altitude, CRUISE_ALTITUDE, "the target is in reach");
        assert_eq!(units[0].x, MAP_MIDDLE_X, "so it stays where it is");
        assert!(units[0].can_launch());
        units[1].alive = false;
        for _ in 0..60 {
            advance(&mut units, terrain, &Relations::of_teams(&[0, 1]), 0.05);
        }
        assert_eq!(units[0].altitude, 0.0);
    }

    #[test]
    fn a_sitting_ornithopter_takes_off_for_an_enemy_nearby_and_sits_back_once_it_is_safe() {
        let terrain = crate::battlefield::terrain(0);
        let teams = [0, 1];
        let mut enemy = Unit::for_test(MAP_MIDDLE_X + 226.3, MAP_MIDDLE_Z, UnitKind::Infantry);
        enemy.owner = 1;
        enemy.id = 7;
        let mut sitting = ornithopter_at(MAP_MIDDLE_X, MAP_MIDDLE_Z);
        sitting.id = 1;
        let mut units = [sitting, enemy];
        for _ in 0..60 {
            advance(&mut units, terrain, &Relations::of_teams(&teams), 0.05);
        }
        assert_eq!(units[0].altitude, CRUISE_ALTITUDE, "up to fight");
        assert!(units[0].can_launch());
        assert_eq!(units[0].target, None, "by itself, with no order");
        assert_eq!(units[0].x, MAP_MIDDLE_X, "and it stays where it is");

        units[1].alive = false;
        for _ in 0..60 {
            advance(&mut units, terrain, &Relations::of_teams(&teams), 0.05);
        }
        assert_eq!(units[0].altitude, 0.0, "safe, so it sits back");
    }

    #[test]
    fn a_sitting_ornithopter_stays_down_beside_an_enemy_building_that_makes_units() {
        let terrain = crate::battlefield::terrain(0);
        let mut barracks = Unit::for_test(MAP_MIDDLE_X + 181.0, MAP_MIDDLE_Z, UnitKind::Building);
        barracks.owner = 1;
        let mut units = [ornithopter_at(MAP_MIDDLE_X, MAP_MIDDLE_Z), barracks];
        for _ in 0..40 {
            advance(&mut units, terrain, &Relations::of_teams(&[0, 1]), 0.05);
        }
        assert_eq!(units[0].altitude, 0.0);
    }

    #[test]
    fn a_sitting_ornithopter_stays_down_for_far_off_enemies_and_friends() {
        let terrain = crate::battlefield::terrain(0);
        let mut far = Unit::for_test(MAP_MIDDLE_X + 905.1, MAP_MIDDLE_Z, UnitKind::Infantry);
        far.owner = 1;
        let mut friend = Unit::for_test(MAP_MIDDLE_X + 135.8, MAP_MIDDLE_Z, UnitKind::Infantry);
        friend.owner = 2;
        let mut units = [ornithopter_at(MAP_MIDDLE_X, MAP_MIDDLE_Z), far, friend];
        for _ in 0..40 {
            advance(&mut units, terrain, &Relations::of_teams(&[0, 1, 0]), 0.05);
        }
        assert_eq!(units[0].altitude, 0.0);
    }

    #[test]
    fn an_ornithopter_going_up_for_a_distant_enemy_really_has_it_in_reach_from_up_there() {
        let terrain = crate::battlefield::terrain(0);
        let reach = WeaponKind::Rockets.range();
        let mut ornithopter = ornithopter_at(MAP_MIDDLE_X, MAP_MIDDLE_Z);
        ornithopter.id = 1;
        let mut enemy = Unit::for_test(
            MAP_MIDDLE_X + reach - 90.51,
            MAP_MIDDLE_Z,
            UnitKind::Infantry,
        );
        enemy.owner = 1;
        enemy.id = 7;
        let mut units = [ornithopter, enemy];
        for unit in &mut units {
            unit.y = terrain.height_at(unit.x, unit.z);
        }
        for _ in 0..60 {
            advance(&mut units, terrain, &Relations::of_teams(&[0, 1]), 0.05);
        }
        let up_there = distance(units[0].center(), units[1].center());
        assert_eq!(units[0].altitude, CRUISE_ALTITUDE, "{up_there}");
        assert!(up_there <= reach, "{up_there}");
    }

    #[test]
    fn nobody_shoves_a_sitting_ornithopter() {
        let terrain = crate::battlefield::terrain(0);
        let tank_at = 18.1;
        let mut tank = Unit::for_test(tank_at, MAP_MIDDLE_Z, UnitKind::Vehicle);
        tank.destination = (MAP_MIDDLE_X + 226.3, MAP_MIDDLE_Z);
        let mut units = [ornithopter_at(MAP_MIDDLE_X, MAP_MIDDLE_Z), tank];
        units[0].selected = false;
        advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.05);
        assert_eq!(units[0].x, MAP_MIDDLE_X);
    }

    #[test]
    fn every_opponent_has_aircraft_at_the_start_and_they_stay_up() {
        let terrain = crate::battlefield::terrain(0);
        let colors = [TeamColor::Blue, TeamColor::Red];
        let units = spawn_bases(terrain, &colors);
        let of_opponent = |role| units.iter().any(|u| u.owner == 1 && u.role == role);
        assert!(of_opponent(Role::AdvCarryall) && of_opponent(Role::AtAdp));
    }

    fn open_map() -> Terrain {
        Terrain::open()
    }

    fn carry_scene() -> (Vec<Unit>, Vec<Carried>) {
        let mut carryall = Unit::for_test(MAP_MIDDLE_X, MAP_MIDDLE_Z, UnitKind::Aircraft);
        carryall.role = Role::AdvCarryall;
        carryall.weapon = WeaponKind::Unarmed;
        carryall.id = 1;
        carryall.selected = true;
        let mut tank = Unit::for_test(MAP_MIDDLE_X + 181.0, MAP_MIDDLE_Z, UnitKind::Vehicle);
        tank.id = 2;
        tank.health = 123.0;
        (vec![carryall, tank], Vec::new())
    }

    fn run_carry(units: &mut Vec<Unit>, carried: &mut Vec<Carried>, seconds: f32) {
        let terrain = crate::battlefield::terrain(0);
        for _ in 0..(seconds / 0.05) as usize {
            advance(units, terrain, &Relations::of_teams(&[0]), 0.05);
            carry(units, carried, terrain, &Relations::of_teams(&[0]), 0.05);
        }
    }

    /// An enemy tank on open ground, and a player's carryall sent to steal it.
    fn theft_scene() -> Vec<Unit> {
        let (mut units, _) = carry_scene();
        units[1].owner = 1;
        order_attack(&mut units, 1, &Relations::of_teams(&[0, 1]));
        units
    }

    fn run_theft(units: &mut Vec<Unit>, terrain: &Terrain, seconds: f32) {
        let mut carried = Vec::new();
        for _ in 0..(seconds / 0.05) as usize {
            advance(units, terrain, &Relations::of_teams(&[0, 1]), 0.05);
            carry(
                units,
                &mut carried,
                terrain,
                &Relations::of_teams(&[0, 1]),
                0.05,
            );
        }
        assert!(carried.is_empty(), "a stolen vehicle stays in the battle");
    }

    /// Runs a theft until the carryall has hold of the tank.
    fn seized(terrain: &Terrain) -> Vec<Unit> {
        let mut units = theft_scene();
        for _ in 0..200 {
            run_theft(&mut units, terrain, 0.05);
            if units[1].theft.is_some() {
                return units;
            }
        }
        panic!("it never got hold: {units:?}");
    }

    #[test]
    fn two_carryalls_flying_at_each_other_pass_and_get_where_they_were_sent() {
        let terrain = open_ground();
        let flier = |id: u32, x: f32, heading: f32, to: f32| {
            let mut carryall = Unit::for_test(x, 2715.0, UnitKind::Aircraft);
            (carryall.id, carryall.role, carryall.heading) = (id, Role::Carryall, heading);
            carryall.altitude = CRUISE_ALTITUDE;
            carryall.destination = (to, 2715.0);
            carryall
        };
        let (west, east) = (MAP_MIDDLE_X - 600.0, MAP_MIDDLE_X + 600.0);
        let mut units = [flier(1, west, 0.0, east), flier(2, east, PI, west)];
        for _ in 0..200 {
            advance(&mut units, terrain, &Relations::of_teams(&TWO_SIDES), 0.05);
        }
        assert!(
            units[0].x > MAP_MIDDLE_X + 300.0,
            "the first got by: {}",
            units[0].x
        );
        assert!(
            units[1].x < MAP_MIDDLE_X - 300.0,
            "the second got by: {}",
            units[1].x
        );
    }

    #[test]
    fn a_carryall_takes_hold_of_an_enemy_vehicle_and_fights_it_up_in_the_air() {
        let terrain = open_map();
        let units = theft_scene();
        assert_eq!(units[0].target, Some(Target::Unit(units[1].id)));
        let mut units = seized(&terrain);
        assert!(units[0].carrying);
        let spot = (units[1].x, units[1].z);
        run_theft(&mut units, &terrain, STRUGGLE_SECONDS - 0.5);
        assert!(units[1].altitude > 0.0, "up it goes as they fight");
        assert!(units[1].theft.is_some_and(|theft| theft.struggle > 0.0));
        assert_eq!((units[1].x, units[1].z), spot, "going nowhere meanwhile");
        run_theft(&mut units, &terrain, 2.0);
        assert!(units[1].alive);
        assert_eq!(units[1].owner, 1, "it is still the enemy's");
    }

    #[test]
    fn what_a_carryall_carries_hangs_with_its_top_under_it_however_tall_it_is() {
        for role in [
            Role::HkDevastator,
            Role::Harvester,
            Role::Mcv,
            Role::AtTrike,
        ] {
            let (mut units, mut carried) = carry_scene();
            (units[1].role, units[1].house) = (role, Faction::Harkonnen);
            units[0].altitude = CRUISE_ALTITUDE;
            (units[1].x, units[1].z) = (units[0].x, units[0].z);
            units[0].target = Some(Target::Unit(units[1].id));
            run_carry(&mut units, &mut carried, 3.0);
            let [load] = carried[..] else {
                panic!("{role:?} was not picked up");
            };
            let [_, height, _] = role.original_size(Faction::Harkonnen);
            assert!(load.height > 0.0);
            assert!(load.height + height < CRUISE_ALTITUDE, "{role:?}: {load:?}");
        }
    }

    #[test]
    fn a_carryall_lifts_and_steals_no_deployed_machine() {
        let teams = [0, 1];
        let mut carryall = Unit::for_test(0.0, 0.0, UnitKind::Aircraft);
        (carryall.role, carryall.id) = (Role::AdvCarryall, 1);
        let mut kobra = Unit::for_test(0.0, 0.0, UnitKind::Vehicle);
        (kobra.role, kobra.id, kobra.deployed) = (Role::OrKobra, 2, true);
        assert!(!carryall.can_lift(&kobra, &Relations::of_teams(&teams)));
        kobra.owner = 1;
        assert!(!carryall.can_steal(&kobra, &Relations::of_teams(&teams)));
        kobra.deployed = false;
        assert!(carryall.can_steal(&kobra, &Relations::of_teams(&teams)));
    }

    #[test]
    fn a_carryall_told_to_keep_hold_flies_its_load_there_without_putting_it_down() {
        let terrain = open_map();
        let mut units = seized(&terrain);
        run_theft(&mut units, &terrain, STRUGGLE_SECONDS + 1.0);
        units[0].selected = true;
        order_move(
            &mut units,
            (MAP_MIDDLE_X - 452.5, MAP_MIDDLE_Z),
            &terrain,
            &Relations::of_teams(&[0, 1]),
        );
        keep_hold(&mut units);
        run_theft(&mut units, &terrain, 9.0);
        assert!(units[0].carrying, "still holding it");
        assert!(units[1].theft.is_some() && units[1].altitude > 0.0);
        assert!(
            units[1].x < MAP_MIDDLE_X - 362.0,
            "over there: {:?}",
            units[1]
        );
    }

    #[test]
    fn what_a_carryall_has_hold_of_goes_nowhere_and_neither_does_it_until_the_fight_is_over() {
        let terrain = open_map();
        let mut units = seized(&terrain);
        let spot = (units[1].x, units[1].z);
        units[1].destination = (spot.0 + 226.3, spot.1);
        units[0].selected = true;
        order_move(
            &mut units,
            (MAP_MIDDLE_X - 452.5, MAP_MIDDLE_Z),
            &terrain,
            &Relations::of_teams(&[0, 1]),
        );
        run_theft(&mut units, &terrain, 1.0);
        assert_eq!((units[1].x, units[1].z), spot);
        assert!((units[0].x - spot.0).hypot(units[0].z - spot.1) < 0.04525);
        assert!(!units[1].is_selectable(0));
    }

    #[test]
    fn a_stolen_vehicle_goes_along_and_is_put_down_where_sent_free_again_and_still_the_enemys() {
        let terrain = open_map();
        let mut units = seized(&terrain);
        run_theft(&mut units, &terrain, STRUGGLE_SECONDS + 1.0);
        units[0].selected = true;
        order_move(
            &mut units,
            (MAP_MIDDLE_X - 452.5, MAP_MIDDLE_Z),
            &terrain,
            &Relations::of_teams(&[0, 1]),
        );
        run_theft(&mut units, &terrain, 1.0);
        assert!(units[1].altitude > 0.0, "it hangs on the way");
        assert_eq!((units[1].x, units[1].z), (units[0].x, units[0].z));
        run_theft(&mut units, &terrain, 8.0);
        assert_eq!(units[1].theft, None);
        assert_eq!(units[1].altitude, 0.0);
        assert!(!units[0].carrying);
        assert_eq!(units[1].owner, 1);
        assert!(units[1].x < MAP_MIDDLE_X - 362.0, "{:?}", units[1]);
    }

    #[test]
    fn a_stolen_vehicle_dies_with_its_carryall_whether_held_or_up_in_the_air() {
        let terrain = open_map();
        let mut units = seized(&terrain);
        units[0].alive = false;
        run_theft(&mut units, &terrain, 0.1);
        assert!(!units[1].alive, "while they fight");

        let mut units = seized(&terrain);
        run_theft(&mut units, &terrain, STRUGGLE_SECONDS + 1.0);
        units[0].alive = false;
        run_theft(&mut units, &terrain, 0.1);
        assert!(!units[1].alive, "up in the air");
    }

    #[test]
    fn a_carryall_whose_stolen_vehicle_is_destroyed_has_its_hands_free() {
        let terrain = open_map();
        let mut units = seized(&terrain);
        run_theft(&mut units, &terrain, STRUGGLE_SECONDS + 1.0);
        units[1].alive = false;
        run_theft(&mut units, &terrain, 0.1);
        assert!(units[0].alive);
        assert!(!units[0].carrying);
    }

    #[test]
    fn a_carryall_steals_only_enemy_ground_vehicles_one_at_a_time() {
        let (units, _) = carry_scene();
        let carryall = units[0];
        let enemy_tank = Unit {
            owner: 1,
            ..units[1]
        };
        let teams = [0, 1];
        assert!(carryall.can_steal(&enemy_tank, &Relations::of_teams(&teams)));
        assert!(
            !carryall.can_steal(&units[1], &Relations::of_teams(&teams)),
            "a friend is lifted, not stolen"
        );
        let soldier = Unit {
            kind: UnitKind::Infantry,
            ..enemy_tank
        };
        assert!(!carryall.can_steal(&soldier, &Relations::of_teams(&teams)));
        let plane = Unit {
            kind: UnitKind::Aircraft,
            ..enemy_tank
        };
        assert!(!carryall.can_steal(&plane, &Relations::of_teams(&teams)));
        let busy = Unit {
            carrying: true,
            ..carryall
        };
        assert!(!busy.can_steal(&enemy_tank, &Relations::of_teams(&teams)));
        let tank_of_ours = units[1];
        assert!(!tank_of_ours.can_steal(&enemy_tank, &Relations::of_teams(&teams)));
    }

    #[test]
    fn a_carryall_goes_to_a_friendly_vehicle_picks_it_up_and_puts_it_down_where_sent() {
        let terrain = crate::battlefield::terrain(0);
        let (mut units, mut carried) = carry_scene();
        assert_eq!(units[0].weapon, Role::AdvCarryall.weapon());
        order_attack(&mut units, 1, &Relations::of_teams(&[0]));
        assert_eq!(units[0].target, Some(Target::Unit(2)));
        run_carry(&mut units, &mut carried, 2.0);
        assert_eq!(units.len(), 1, "out of the battle");
        assert_eq!(carried.len(), 1);
        assert!(units[0].carrying && units[0].target.is_none());
        assert!(carried[0].vehicle.y > 90.51, "hauled up");
        assert_eq!(
            (carried[0].vehicle.x, carried[0].vehicle.z),
            (units[0].x, units[0].z)
        );

        // It stays up until it is told where to put it.
        run_carry(&mut units, &mut carried, 2.0);
        assert_eq!(carried.len(), 1);

        let goal = (MAP_MIDDLE_X + 407.3, MAP_MIDDLE_Z + 90.51);
        order_move(&mut units, goal, terrain, &Relations::of_teams(&[0]));
        run_carry(&mut units, &mut carried, 4.0);
        assert!(carried.is_empty());
        assert!(!units[0].carrying);
        let tank = units
            .iter()
            .find(|u| u.id == 2)
            .expect("back on the ground");
        assert!((tank.x - goal.0).hypot(tank.z - goal.1) < 9.051, "{tank:?}");
        assert_eq!(tank.y, terrain.height_at(tank.x, tank.z));
        assert_eq!(tank.health, 123.0, "as it was");
        assert!(!tank.selected);
        assert!(!tank.is_moving(), "it stays where it was put");

        // And flying on with nothing, it does not try to put anything down.
        order_move(
            &mut units,
            (MAP_MIDDLE_X, MAP_MIDDLE_Z),
            terrain,
            &Relations::of_teams(&[0]),
        );
        assert!(!units.iter().any(|u| u.unloading));
    }

    #[test]
    fn a_vehicle_dies_with_the_carryall_carrying_it() {
        let (mut units, mut carried) = carry_scene();
        order_attack(&mut units, 1, &Relations::of_teams(&[0]));
        run_carry(&mut units, &mut carried, 2.0);
        units[0].alive = false;
        run_carry(&mut units, &mut carried, 0.05);
        assert!(carried.is_empty());
        let tank = units
            .iter()
            .find(|u| u.id == 2)
            .expect("left to be counted");
        assert!(!tank.alive);
    }

    #[test]
    fn a_carryall_only_lifts_friendly_vehicles_one_at_a_time() {
        let (units, _) = carry_scene();
        let (carryall, tank) = (units[0], units[1]);
        assert!(carryall.can_lift(&tank, &Relations::of_teams(&[0])));
        assert!(
            carryall.can_lift(&Unit { owner: 1, ..tank }, &Relations::of_teams(&[0, 0])),
            "an ally"
        );
        assert!(
            !carryall.can_lift(&Unit { owner: 1, ..tank }, &Relations::of_teams(&[0, 1])),
            "an enemy"
        );
        let soldier = Unit::for_test(MAP_MIDDLE_X + 45.25, 2715.0, UnitKind::Infantry);
        assert!(!carryall.can_lift(&soldier, &Relations::of_teams(&[0])));
        assert!(!carryall.can_lift(&carryall, &Relations::of_teams(&[0])));
        let full = Unit {
            carrying: true,
            ..carryall
        };
        assert!(!full.can_lift(&tank, &Relations::of_teams(&[0])));
        assert!(!tank.can_lift(&carryall, &Relations::of_teams(&[0])));
        assert!(!full.keeps_to_the_air(), "it wants a spot on the ground");
    }

    fn base_of(owner: usize) -> Vec<Unit> {
        let terrain = open_ground();
        let mut units = Vec::new();
        place_base(
            &mut units,
            terrain,
            (MAP_MIDDLE_X, 2715.0),
            (0.0, 1.0),
            (owner, TeamColor::Red),
        );
        units
    }

    #[test]
    fn each_building_makes_its_own_kind_of_unit_for_its_owner_only() {
        let mut units = base_of(1);
        assert!(
            !produce(&mut units, open_ground(), Role::AtTrike, 0, 50),
            "not theirs"
        );
        for (role, kind, maker) in [
            (Role::Scout, UnitKind::Infantry, Role::Barracks),
            (Role::AtTrike, UnitKind::Vehicle, Role::Factory),
            (Role::AtAdp, UnitKind::Aircraft, Role::Hanger),
        ] {
            assert_eq!(role.kind(), kind);
            assert_eq!(maker_of(&units, role, 1).map(|u| u.role), Some(maker));
            assert!(produce(&mut units, open_ground(), role, 1, 50));
            let new = units.last().unwrap();
            assert_eq!((new.role, new.owner, new.color), (role, 1, TeamColor::Red));
        }
        assert_eq!(Role::Barracks.made_in(), None);
    }

    #[test]
    fn a_building_makes_what_its_house_makes_and_every_barracks_scouts_and_engineers() {
        for (house, own, other) in [
            (
                Faction::Atreides,
                [Role::AtInfantry, Role::AtTrike],
                Role::HkAssault,
            ),
            (
                Faction::Harkonnen,
                [Role::HkTrooper, Role::HkBuzzsaw],
                Role::AtTrike,
            ),
            (
                Faction::Ordos,
                [Role::OrSaboteur, Role::OrKobra],
                Role::AtKindjal,
            ),
        ] {
            let mut units = base_of(0);
            for unit in &mut units {
                unit.house = house;
            }
            for role in own
                .into_iter()
                .chain([Role::Scout, Role::Engineer, Role::Mcv])
            {
                assert!(has_free_maker(&units, role, 0, None), "{house:?} {role:?}");
            }
            assert!(
                !has_free_maker(&units, other, 0, None),
                "{house:?} {other:?}"
            );
            assert!(!start_making(&mut units, other, 0, None));
            let new = units.len();
            assert!(produce(&mut units, open_ground(), own[1], 0, 70));
            assert_eq!(units[new].house, house, "made by its house");
        }
    }

    #[test]
    fn with_its_building_gone_nothing_of_that_kind_can_be_made() {
        for (role, maker) in [
            (Role::AtSniper, Role::Barracks),
            (Role::HkInkVine, Role::Factory),
            (Role::AtOrni, Role::Hanger),
        ] {
            let mut units = base_of(0);
            let before = units.len();
            units.iter_mut().find(|u| u.role == maker).unwrap().alive = false;
            assert!(!produce(&mut units, open_ground(), role, 0, 50), "{role:?}");
            assert_eq!(units.len(), before);
        }
    }

    #[test]
    fn a_vehicle_comes_out_of_the_factory_door_and_drives_away_from_it() {
        let mut units = base_of(0);
        let factory = *units.iter().find(|u| u.role == Role::Factory).unwrap();
        assert!(produce(&mut units, open_ground(), Role::AtTrike, 0, 50));
        let tank = *units.last().unwrap();
        let touching = factory.radius() + tank.radius();
        let away = (tank.x - factory.x).hypot(tank.z - factory.z);
        assert!((away - touching).abs() < 22.63, "at the door");
        assert!(
            (tank.x - factory.x).abs().min((tank.z - factory.z).abs()) < 0.4525,
            "out along the grid"
        );
        assert!(tank.is_moving(), "on its way out");
        assert!(tank.destination.1 > tank.z);
        for _ in 0..100 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        }
        assert!(!units.last().unwrap().is_moving(), "it gets there");
    }

    #[test]
    fn infantry_appears_by_the_barracks_without_touching_it() {
        let mut units = base_of(0);
        let barracks = *units.iter().find(|u| u.role == Role::Barracks).unwrap();
        assert!(produce(&mut units, open_ground(), Role::Scout, 0, 50));
        let scout = units.last().unwrap();
        let away = (scout.x - barracks.x).hypot(scout.z - barracks.z);
        assert!(
            off_squares(&barracks, scout).is_none(),
            "clear of its walls"
        );
        assert!(away < 226.3, "{away}");
        assert!(!scout.is_moving());
    }

    #[test]
    fn nobody_is_sent_to_a_spot_inside_a_building() {
        let mut units = base_of(1);
        let barracks = *units.iter().find(|u| u.role == Role::Barracks).unwrap();
        let mut tank = unit_at(barracks.x + 362.0, barracks.z, UnitKind::Vehicle);
        tank.selected = true;
        units.push(tank);
        order_move(
            &mut units,
            (barracks.x, barracks.z),
            open_ground(),
            &Relations::of_teams(&[0, 1]),
        );
        let sent = units.last().unwrap().destination;
        let away = (sent.0 - barracks.x).hypot(sent.1 - barracks.z);
        assert!(
            away > barracks.radius() + UnitKind::Vehicle.radius(),
            "{away}"
        );
    }

    #[test]
    fn everyone_starts_with_all_three_buildings_on_land_and_an_engineer_can_take_them() {
        let terrain = terrain(0);
        let units = spawn_bases(terrain, &COLORS);
        for owner in 0..COLORS.len() {
            for role in [Role::Barracks, Role::Factory, Role::Hanger, Role::Helipad] {
                let building = units.iter().find(|u| u.owner == owner && u.role == role);
                let building = building.expect("all four");
                assert!(terrain.can_walk(building.x, building.z));
                assert_eq!(building.weapon, WeaponKind::Unarmed);
                assert_eq!(building.is_selectable(0), owner == 0);
                assert!(!building.is_selected_in_groups(0));
            }
        }
        let mut engineer = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        engineer.role = Role::Engineer;
        let enemy = units
            .iter()
            .find(|u| u.owner == 1 && u.role == Role::Factory);
        assert!(engineer.can_capture(enemy.unwrap(), &Relations::of_teams(&[0, 1])));
    }

    #[test]
    fn striders_are_vehicles_made_in_a_factory_whose_stride_grows_as_they_walk() {
        for role in [Role::AtMongoose, Role::AtMinotaurus] {
            assert_eq!(role.kind(), UnitKind::Vehicle);
            assert_eq!(role.made_in(), Some(Role::Factory));
            let mut unit = produced(role);
            unit.destination = (unit.x + 226.3, unit.z);
            unit.heading = 0.0;
            let mut units = [unit];
            advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.5);
            assert!(units[0].stride > 22.63, "{role:?} {}", units[0].stride);
            assert!(
                units[0].pick_height() > HEIGHT / 2.0,
                "the body is up on its legs"
            );
        }
    }

    #[test]
    fn new_units_go_on_to_their_buildings_gathering_point_each_to_its_own_spot() {
        let mut units = base_of(0);
        let point = (MAP_MIDDLE_X + 271.5, 2353.0);
        for building in &mut units {
            building.selected = building.role == Role::Barracks;
        }
        set_gathering(&mut units, point);
        let barracks = units.iter().find(|u| u.role == Role::Barracks).unwrap();
        assert_eq!(barracks.gathering, Some(point));
        let factory = units.iter().find(|u| u.role == Role::Factory).unwrap();
        assert_eq!(factory.gathering, None, "not selected");
        let mut windtrap = [unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Building)];
        windtrap[0].role = Role::Windtrap;
        windtrap[0].selected = true;
        set_gathering(&mut windtrap, point);
        assert_eq!(
            windtrap[0].gathering, None,
            "a windtrap makes nothing to send"
        );
        assert!(produce(&mut units, open_ground(), Role::Scout, 0, 50));
        assert!(produce(&mut units, open_ground(), Role::Scout, 0, 51));
        let [.., first, second] = &units[..] else {
            panic!()
        };
        assert!(first.is_moving() && second.is_moving());
        assert_eq!(first.destination, point);
        assert_ne!(second.destination, point);
        let near = |u: &Unit| (u.destination.0 - point.0).hypot(u.destination.1 - point.1);
        assert!(near(second) < 135.8, "{second:?}");
        assert!(first.z > 2715.0, "they set off from the building");
    }

    #[test]
    fn a_selected_tower_takes_no_move_order_but_fires_on_what_it_is_told() {
        let mut tower = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Tower);
        tower.selected = true;
        tower.id = 1;
        tower.weapon = WeaponKind::Missile;
        let mut enemy = enemy_at(MAP_MIDDLE_X + 1358.0, 2715.0, UnitKind::Infantry);
        enemy.id = 2;
        let mut units = [tower, enemy];
        order_move(
            &mut units,
            (MAP_MIDDLE_X + 226.3, 2715.0),
            open_ground(),
            &Relations::of_teams(&TWO_SIDES),
        );
        assert_eq!(units[0].destination, (MAP_MIDDLE_X, 2715.0));
        order_attack(&mut units, 1, &Relations::of_teams(&TWO_SIDES));
        assert_eq!(units[0].target, Some(Target::Unit(2)));
        advance(
            &mut units,
            open_ground(),
            &Relations::of_teams(&TWO_SIDES),
            0.5,
        );
        assert_eq!(
            units[0].destination,
            (MAP_MIDDLE_X, 2715.0),
            "not even after a far target"
        );
        assert!(!units[0].is_moving());
        assert_eq!(units[0].x, MAP_MIDDLE_X);

        order_move(
            &mut units,
            (MAP_MIDDLE_X + 226.3, 2715.0),
            open_ground(),
            &Relations::of_teams(&TWO_SIDES),
        );
        assert_eq!(units[0].target, None, "a plain click calls it off");
    }

    #[test]
    fn nobody_is_sent_inside_a_building_that_happens_to_be_selected() {
        let mut units = base_of(0);
        let barracks = *units.iter().find(|u| u.role == Role::Barracks).unwrap();
        units[0].selected = true;
        units
            .iter_mut()
            .find(|u| u.role == Role::Barracks)
            .unwrap()
            .selected = true;
        let mut tank = unit_at(barracks.x + 362.0, barracks.z, UnitKind::Vehicle);
        tank.selected = true;
        units.push(tank);
        order_move(
            &mut units,
            (barracks.x, barracks.z),
            open_ground(),
            &Relations::of_teams(&[0]),
        );
        let sent = units.last().unwrap().destination;
        let away = (sent.0 - barracks.x).hypot(sent.1 - barracks.z);
        assert!(
            away > barracks.radius() + UnitKind::Vehicle.radius(),
            "{away}"
        );
    }

    #[test]
    fn a_building_makes_one_thing_at_a_time_and_lets_it_out_when_it_is_done() {
        let mut units = base_of(0);
        let barracks = units.iter().position(|u| u.role == Role::Barracks).unwrap();
        let known = units.len();
        assert!(start_making(&mut units, Role::Scout, 0, None));
        assert!(
            start_making(&mut units, Role::AtSniper, 0, None),
            "it waits its turn"
        );
        assert_eq!(units[barracks].orders_for(Role::AtSniper), 1);
        assert!(
            start_making(&mut units, Role::AtTrike, 0, None),
            "the factory is not"
        );
        assert_eq!(units.len(), known, "nothing appears yet");
        assert_eq!(units[barracks].making.unwrap().0, Role::Scout);

        let seconds = Role::Scout.build_seconds(Faction::Atreides);
        assert!(work_on_making(&mut units, &mut [100_000; 8], seconds / 2.0, &[]).is_empty());
        assert_eq!(
            work_on_making(&mut units, &mut [100_000; 8], seconds / 2.0, &[]),
            [barracks]
        );
        let new = finish_making(&mut units, open_ground(), barracks, 50).unwrap();
        assert_eq!(units[new].role, Role::Scout);
        assert_eq!(
            units[barracks].making.map(|(role, _)| role),
            Some(Role::AtSniper),
            "the next one starts"
        );
        assert_eq!(units[barracks].orders_for(Role::AtSniper), 1);
        assert!(units[barracks].queue.iter().all(Option::is_none));
        assert!(!has_free_maker(&units, Role::Scout, 0, None));
        work_on_making(
            &mut units,
            &mut [100_000; 8],
            Role::AtSniper.build_seconds(Faction::Atreides),
            &[],
        );
        finish_making(&mut units, open_ground(), barracks, 51).unwrap();
        assert_eq!(units[barracks].making, None, "nothing left");
        assert!(has_free_maker(&units, Role::Scout, 0, None));
    }

    #[test]
    fn a_queue_is_kept_in_the_order_given_and_has_an_end() {
        let mut units = base_of(0);
        let barracks = units.iter().position(|u| u.role == Role::Barracks).unwrap();
        let order = [
            Role::Scout,
            Role::AtSniper,
            Role::Scout,
            Role::Engineer,
            Role::AtSniper,
        ];
        for role in order {
            assert!(start_making(&mut units, role, 0, None));
        }
        let mut made = Vec::new();
        for id in 0..order.len() as u32 {
            let role = units[barracks].making.unwrap().0;
            work_on_making(
                &mut units,
                &mut [100_000; 8],
                role.build_seconds(Faction::Atreides),
                &[],
            );
            let new = finish_making(&mut units, open_ground(), barracks, 50 + id).unwrap();
            made.push(units[new].role);
        }
        assert_eq!(made, order);

        assert!(start_making(&mut units, Role::Scout, 0, None), "making it");
        for _ in 0..QUEUE_ROOM {
            assert!(start_making(&mut units, Role::Scout, 0, None));
        }
        assert!(
            !start_making(&mut units, Role::Scout, 0, None),
            "no more room"
        );
    }

    #[test]
    fn cancelling_takes_one_of_that_type_from_anywhere_and_leaves_the_rest_in_order() {
        let mut units = base_of(0);
        let barracks = units.iter().position(|u| u.role == Role::Barracks).unwrap();
        let order = [
            Role::Scout,
            Role::AtSniper,
            Role::Engineer,
            Role::AtSniper,
            Role::Engineer,
        ];
        for role in order {
            start_making(&mut units, role, 0, None);
        }
        work_on_making(&mut units, &mut [100_000; 8], 1.0, &[]);
        let left = units[barracks].making.unwrap().1;

        // From the middle of the queue, with what is being made carrying on.
        assert!(cancel_making(&mut units, Role::AtSniper, (0, None), &mut 0));
        assert_eq!(units[barracks].orders_for(Role::AtSniper), 1);
        assert_eq!(units[barracks].making, Some((Role::Scout, left)));
        assert_eq!(
            units[barracks].queue[..4],
            [
                Some(Role::AtSniper),
                Some(Role::Engineer),
                Some(Role::Engineer),
                None
            ]
        );

        // The one being made: the next starts from the beginning.
        assert!(cancel_making(&mut units, Role::Scout, (0, None), &mut 0));
        assert_eq!(
            units[barracks].making,
            Some((
                Role::AtSniper,
                Role::AtSniper.build_seconds(Faction::Atreides)
            ))
        );
        assert_eq!(units[barracks].orders_for(Role::Scout), 0);

        assert!(
            !cancel_making(&mut units, Role::Scout, (0, None), &mut 0),
            "none left"
        );
        assert!(cancel_making(&mut units, Role::AtSniper, (0, None), &mut 0));
        assert!(cancel_making(&mut units, Role::Engineer, (0, None), &mut 0));
        assert!(cancel_making(&mut units, Role::Engineer, (0, None), &mut 0));
        assert_eq!(units[barracks].making, None);
        assert!(has_free_maker(&units, Role::Scout, 0, None));
    }

    #[test]
    fn with_two_buildings_of_a_kind_only_the_primary_makes_and_the_first_is_it_until_another_is() {
        let mut units = base_of(0);
        let first = units.iter().position(|u| u.role == Role::Barracks).unwrap();
        let mut second = units[first];
        second.x += 452.5;
        second.id = 40;
        units.push(second);
        let second = units.len() - 1;
        let orders =
            |units: &[Unit]| [first, second].map(|at: usize| units[at].orders_for(Role::Scout));
        for _ in 0..4 {
            assert!(start_making(&mut units, Role::Scout, 0, None));
        }
        assert_eq!(orders(&units), [4, 0], "the first put down");
        assert!(is_primary_of_several(&units, &units[first]));
        make_primary(&mut units, second);
        assert!(!is_primary_of_several(&units, &units[first]));
        assert!(start_making(&mut units, Role::Scout, 0, None));
        assert_eq!(orders(&units), [4, 1], "the one made primary");
        units[second].alive = false;
        assert_eq!(
            primary_maker(&units, Role::Scout, 0, None),
            Some(first),
            "taking over"
        );
        assert!(!is_primary_of_several(&units, &units[first]), "alone now");
    }

    #[test]
    fn a_sides_starting_units_are_its_houses_up_to_its_tech_bought_for_their_worth() {
        for (name, _, _) in STARTING_UNITS {
            assert!(Role::named(name).is_some(), "{name}");
        }
        let mut random = 7;
        for _ in 0..50 {
            let bought = starting_units(Faction::Atreides, 2, 20, &mut random);
            let worth: i32 = bought
                .iter()
                .map(|&(role, house)| {
                    assert_eq!(house, Faction::Atreides);
                    match role {
                        Role::AtInfantry => 1,
                        Role::AtSniper => 2,
                        Role::AtTrike => 5,
                        other => panic!("{other:?} is past tech level 2"),
                    }
                })
                .sum();
            assert!((20..=21).contains(&worth), "{worth}");
        }
        assert!(starting_units(Faction::Ordos, 0, 5, &mut random).is_empty());
    }

    #[test]
    fn every_role_a_building_makes_takes_time_and_a_heavy_one_takes_longer() {
        for role in [
            Role::Scout,
            Role::AtInfantry,
            Role::HkAssault,
            Role::AtAdp,
            Role::AdvCarryall,
        ] {
            assert!(role.build_seconds(Faction::Atreides) > 0.0, "{role:?}");
        }
        assert!(
            Role::AtMinotaurus.build_seconds(Faction::Atreides)
                > Role::HkAssault.build_seconds(Faction::Atreides)
        );
        assert!(
            Role::HkAssault.build_seconds(Faction::Atreides)
                > Role::Scout.build_seconds(Faction::Atreides)
        );
    }

    #[test]
    fn a_building_snaps_to_grid_squares_jumping_a_whole_square_at_a_time() {
        let (x, z) = (MAP_MIDDLE_X + 452.5, 2715.0);
        let plot = Role::AtRocketTurret.plot_at(Faction::Atreides, (x, z));
        assert_eq!(plot.cells().count(), 4, "a tower takes two by two");
        assert_eq!(
            plot,
            Role::AtRocketTurret.plot_at(Faction::Atreides, (x + 2.263, z + 2.263)),
            "no gliding"
        );
        let next = Role::AtRocketTurret.plot_at(Faction::Atreides, (x + CELL_SIDE, z));
        assert_eq!((next.u, next.v), (plot.u + 1, plot.v), "a whole square on");
        assert_eq!(
            Role::AtRocketTurret.plot_at(Faction::Atreides, plot.center()),
            plot,
            "and back"
        );
        assert_eq!(
            Role::Factory
                .plot_at(Faction::Atreides, (x, z))
                .cells()
                .count(),
            42
        );
    }

    #[test]
    fn a_new_building_can_be_at_most_six_squares_from_the_nearest_building() {
        let mut tower = Unit::for_test(MAP_MIDDLE_X, 2715.0, UnitKind::Tower);
        tower.role = Role::AtRocketTurret;
        let mine = tower.plot().unwrap();
        let units = [tower];
        let at = |du: i32, dv: i32| Plot {
            u: mine.u + du,
            v: mine.v + dv,
            cols: 2,
            rows: 2,
        };
        let near = |plot: Plot| is_near_building_of(&units, plot, 0);
        assert!(near(at(2, 0)), "right beside it");
        // MaxBuildingPlacementTileDist: 6 squares from one of its squares to one of theirs.
        assert!(near(at(7, 0)), "five empty squares between");
        assert!(!near(at(8, 0)), "six is too far");
        assert!(near(at(-7, 0)), "the other way too");
        assert!(!near(at(-8, 0)));
        assert!(
            near(at(0, 7)) && !near(at(0, 8)),
            "and along the other axis"
        );
        assert!(near(at(7, 7)), "any dimension counts, diagonally as well");
        assert!(!near(at(8, 7)));
        assert!(
            !is_near_building_of(&units, at(2, 0), 1),
            "only its owner's"
        );
    }

    #[test]
    fn a_buildings_plan_is_its_occupy_rows_less_their_open_ground() {
        let house = Faction::Atreides;
        let plot = Role::Refinery.plot_at(house, (MAP_MIDDLE_X, 2715.0));
        let plan: Vec<_> = Role::Refinery
            .plan_squares(house, plot, Facing::default())
            .collect();
        // `ATRefinery`: three rows of 11 kept clear, then 7 rows of the building, 16 of whose
        // squares are open ground.
        assert_eq!(plan.len(), 3 * 11 + 7 * 11 - 16);
        let open: Vec<_> = Role::Refinery
            .squares_marked_on(house, plot, Facing::default(), b"n")
            .collect();
        assert_eq!(open.len(), 16);
        assert!(open.iter().all(|square| !plan.contains(square)));
        let clear: Vec<_> = Role::Refinery
            .squares_kept_clear_on(house, plot, Facing::default())
            .collect();
        assert!(
            clear
                .iter()
                .all(|square| !plot.contains(*square) && plan.contains(square))
        );
    }

    #[test]
    fn a_new_building_needs_clear_land() {
        assert!(
            !can_place_building(
                &[],
                open_ground(),
                Role::Barracks,
                Faction::Atreides,
                Role::Barracks.plot_at(Faction::Atreides, (MAP_MIDDLE_X, 2715.0)),
                Facing::default()
            ),
            "not on the sand"
        );
        let upland = Terrain::open_rock();
        let terrain = &upland;
        let units = base_of(0);
        let barracks = units.iter().find(|u| u.role == Role::Barracks).unwrap();
        assert!(!can_place_building(
            &units,
            terrain,
            Role::Barracks,
            Faction::Atreides,
            Role::Barracks.plot_at(Faction::Atreides, (barracks.x, barracks.z)),
            Facing::default()
        ));
        assert!(!can_place_building(
            &units,
            terrain,
            Role::Barracks,
            Faction::Atreides,
            Role::Barracks.plot_at(Faction::Atreides, (barracks.x + 67.88, barracks.z)),
            Facing::default()
        ));
        assert!(can_place_building(
            &units,
            terrain,
            Role::Barracks,
            Faction::Atreides,
            Role::Barracks.plot_at(Faction::Atreides, (barracks.x - 633.6, barracks.z)),
            Facing::default()
        ));
        let mut plane = Unit::for_test(barracks.x + 362.0, barracks.z, UnitKind::Aircraft);
        plane.alive = true;
        assert!(
            can_place_building(
                &[plane],
                terrain,
                Role::Barracks,
                Faction::Atreides,
                Role::Barracks.plot_at(Faction::Atreides, (plane.x, plane.z)),
                Facing::default()
            ),
            "what flies is not in the way"
        );
        let sitting = Unit {
            altitude: 0.0,
            ..plane
        };
        assert!(!can_place_building(
            &[sitting],
            terrain,
            Role::Barracks,
            Faction::Atreides,
            Role::Barracks.plot_at(Faction::Atreides, (plane.x, plane.z)),
            Facing::default()
        ));
        assert!(
            !can_place_building(
                &[],
                terrain,
                Role::Barracks,
                Faction::Atreides,
                Role::Barracks.plot_at(Faction::Atreides, (MAP_MIDDLE_X - 45250.0, 2715.0)),
                Facing::default()
            ),
            "off the map"
        );
    }

    #[test]
    fn enemies_are_told_apart_by_team() {
        assert!(are_enemies(&Relations::of_teams(&[0, 1, 2]), 0, 1));
        assert!(
            !are_enemies(&Relations::of_teams(&[0, 1, 0]), 0, 2),
            "the same team is allied"
        );
        assert!(!are_enemies(&Relations::of_teams(&[0, 1]), 1, 1));
        assert!(
            !are_enemies(&Relations::of_teams(&[]), 0, 1),
            "no teams, no fights"
        );
    }

    #[test]
    fn opponents_have_no_vehicles_and_the_player_has_vehicles_that_are_heavy() {
        let units = spawn_bases(terrain(0), &COLORS);
        assert!(
            units
                .iter()
                .filter(|u| u.owner != 0)
                .all(|u| u.kind != UnitKind::Vehicle)
        );
        assert!(
            units
                .iter()
                .any(|u| u.owner == 0 && u.kind == UnitKind::Vehicle)
        );
        assert!(
            units
                .iter()
                .all(|u| u.heavy == (u.kind == UnitKind::Vehicle))
        );
    }

    #[test]
    fn a_unit_boxed_in_by_cliffs_gives_up_instead_of_pressing_forever() {
        let terrain = walled(&[
            (MAP_MIDDLE_X, 2534.0, 181.0, 9.051),
            (MAP_MIDDLE_X, 2896.0, 181.0, 9.051),
            (MAP_MIDDLE_X - 181.0, 2715.0, 9.051, 181.0),
            (MAP_MIDDLE_X + 181.0, 2715.0, 9.051, 181.0),
        ]);
        let mut units = [unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry)];
        units[0].destination = (MAP_MIDDLE_X + 543.1, 2715.0);
        for _ in 0..1200 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            assert!(
                units[0].x < MAP_MIDDLE_X + 181.0 && units[0].x > MAP_MIDDLE_X - 181.0,
                "stays inside: {:?}",
                units[0]
            );
        }
        assert!(!units[0].is_moving(), "gave up: {:?}", units[0]);
    }

    #[test]
    fn heavy_units_may_be_ordered_right_onto_an_enemy() {
        let mut units = [
            unit_at(MAP_MIDDLE_X - 362.0, 2715.0, UnitKind::Vehicle),
            enemy_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry),
        ];
        units[0].selected = true;
        order_move(
            &mut units,
            (MAP_MIDDLE_X, 2715.0),
            open_ground(),
            &Relations::of_teams(&TWO_SIDES),
        );
        assert_eq!(units[0].destination, (MAP_MIDDLE_X, 2715.0));

        let mut units = [
            unit_at(MAP_MIDDLE_X - 362.0, 2715.0, UnitKind::Infantry),
            enemy_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry),
        ];
        units[0].selected = true;
        order_move(
            &mut units,
            (MAP_MIDDLE_X, 2715.0),
            open_ground(),
            &Relations::of_teams(&TWO_SIDES),
        );
        assert_ne!(
            units[0].destination,
            (MAP_MIDDLE_X, 2715.0),
            "infantry keeps off it"
        );
    }

    /// Flat sand with walls of cliff on it, each given as its middle and how far it reaches
    /// each way along x and z.
    fn walled(walls: &[(f32, f32, f32, f32)]) -> Terrain {
        walls
            .iter()
            .fold(Terrain::open(), |terrain, &(x, z, half_x, half_z)| {
                let (u0, v0) = world_to_grid(x - half_x, z - half_z);
                let (u1, v1) = world_to_grid(x + half_x, z + half_z);
                let (u0, v0) = (u0.floor().max(0.0), v0.floor().max(0.0));
                let cells = ((u1.ceil() - u0) as usize, (v1.ceil() - v0) as usize);
                terrain.with_ground(Ground::Cliff, (u0 as usize, v0 as usize), cells)
            })
    }

    /// Flat sand with nothing on it.
    fn open_ground() -> &'static Terrain {
        static OPEN: std::sync::OnceLock<Terrain> = std::sync::OnceLock::new();
        OPEN.get_or_init(Terrain::open)
    }

    #[test]
    fn what_the_hawk_strikes_makes_for_the_nearest_edge_whatever_it_is_told_then_comes_back() {
        let terrain = open_ground();
        let (width, _) = terrain.extent();
        let mut tank = Unit::for_test(width - 300.0, 2715.0, UnitKind::Vehicle);
        tank.id = 1;
        tank.selected = true;
        tank.strike_with_hawk();
        assert!(
            !tank.selected && !tank.is_selectable(0),
            "nobody can tell it anything"
        );
        let mut units = [tank];
        units[0].destination = (0.0, 2715.0);
        advance(&mut units, terrain, &Relations::of_teams(&TWO_SIDES), 0.05);
        assert!(
            units[0].destination.0 > width - CELL_SIDE,
            "{:?}",
            units[0].destination
        );
        for _ in 0..200 {
            advance(&mut units, terrain, &Relations::of_teams(&TWO_SIDES), 0.05);
            if !fled_off_the_map(&units, terrain).is_empty() {
                break;
            }
        }
        assert_eq!(
            fled_off_the_map(&units, terrain),
            [1],
            "it gets to the edge"
        );
        // Not there by the end of HawkStrikeDuration, it is its own again.
        units[0].x = width / 2.0;
        units[0].fleeing = 0.04;
        advance(&mut units, terrain, &Relations::of_teams(&TWO_SIDES), 0.05);
        assert!(units[0].is_selectable(0));
        assert!(fled_off_the_map(&units, terrain).is_empty());
    }

    #[test]
    fn what_the_lightning_strikes_goes_after_its_own_side_and_not_the_enemy() {
        let terrain = open_ground();
        let mut tank = Unit::for_test(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle);
        tank.id = 1;
        let mut friend = Unit::for_test(MAP_MIDDLE_X + 150.0, 2715.0, UnitKind::Vehicle);
        friend.id = 2;
        let mut enemy = Unit::for_test(MAP_MIDDLE_X - 100.0, 2715.0, UnitKind::Vehicle);
        (enemy.id, enemy.owner) = (3, 1);
        tank.strike_with_chaos();
        assert!(tank.berserk > 0.0 && !tank.is_selectable(0));
        assert!(
            !tank.can_attack(&enemy, &Relations::of_teams(&TWO_SIDES)),
            "the enemy is left alone"
        );
        let mut units = [tank, friend, enemy];
        advance(&mut units, terrain, &Relations::of_teams(&TWO_SIDES), 0.05);
        assert_eq!(
            units[0].target,
            Some(Target::Forced(2)),
            "it turns on its friend"
        );
        units[0].berserk = 0.04;
        advance(&mut units, terrain, &Relations::of_teams(&TWO_SIDES), 0.05);
        assert_eq!(units[0].target, None, "and lets it be once it wears off");
        assert!(units[0].is_selectable(0));
    }

    #[test]
    fn neither_superweapon_marks_a_building_and_only_the_lightning_a_tower() {
        let mut building = Unit::for_test(0.0, 0.0, UnitKind::Building);
        building.strike_with_hawk();
        building.strike_with_chaos();
        assert!(!building.is_stricken());
        let mut tower = Unit::for_test(0.0, 0.0, UnitKind::Tower);
        tower.strike_with_hawk();
        assert!(!tower.is_stricken());
        tower.strike_with_chaos();
        assert!(tower.berserk > 0.0);
        assert_eq!(tower.mark(), Some(Mark::Large));
        assert_eq!(
            Unit::for_test(0.0, 0.0, UnitKind::Infantry).mark(),
            Some(Mark::Small)
        );
    }

    #[test]
    fn a_laser_tank_glides_off_sideways_at_once_turning_its_nose_slowly_meanwhile() {
        let mut glider = Unit::for_test(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle);
        glider.role = Role::OrLaserTank;
        glider.heading = 0.0;
        glider.destination = (MAP_MIDDLE_X, 2987.0);
        let mut tank = Unit::for_test(MAP_MIDDLE_X + 452.5, 2715.0, UnitKind::Vehicle);
        tank.role = Role::HkAssault;
        tank.heading = 0.0;
        tank.destination = (MAP_MIDDLE_X + 452.5, 2987.0);
        let mut units = [glider, tank];
        advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.25);
        assert!(units[0].z > 2738.0, "off at once: {}", units[0].z);
        assert!(units[1].z < 2720.0, "a tank turns first");
        assert!(
            units[0].heading > 0.1 && units[0].heading < 1.0,
            "{}",
            units[0].heading
        );
    }

    /// An Atreides APC with seven of its side's soldiers standing in a row nearby, all selected
    /// but the APC.
    fn apc_and_soldiers() -> Vec<Unit> {
        let mut apc = Unit::for_test(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle);
        apc.role = Role::AtApc;
        apc.id = 100;
        let soldiers = (0..7).map(|n| {
            let x = MAP_MIDDLE_X + 135.8 + n as f32;
            let mut soldier = Unit::for_test(x, 2715.0, UnitKind::Infantry);
            soldier.id = n;
            soldier.selected = true;
            soldier
        });
        std::iter::once(apc).chain(soldiers).collect()
    }

    fn ride_for(units: &mut Vec<Unit>, seconds: f32) {
        for _ in 0..(seconds / 0.05) as usize {
            advance(units, open_ground(), &Relations::of_teams(&[0]), 0.05);
            board_apcs(units);
        }
    }

    #[test]
    fn the_nearest_five_selected_soldiers_get_into_an_apc_and_are_gone_from_the_field() {
        let mut units = apc_and_soldiers();
        units[3].health = 50.0;
        order_board(&mut units, 0);
        ride_for(&mut units, 8.0);
        let aboard: Vec<u32> = units[0].passengers.iter().flatten().map(|p| p.id).collect();
        assert_eq!(aboard.len(), APC_ROOM);
        assert!((0..5).all(|id| aboard.contains(&id)), "{aboard:?}");
        assert_eq!(units.len(), 3, "the APC and the two left over");
        assert!(units[1..].iter().all(|u| u.id >= 5 && u.boarding.is_none()));
    }

    #[test]
    fn a_new_order_calls_a_soldier_off_getting_in() {
        let mut units = apc_and_soldiers();
        order_board(&mut units, 0);
        order_move(
            &mut units,
            (MAP_MIDDLE_X + 905.1, 3168.0),
            open_ground(),
            &Relations::of_teams(&[0]),
        );
        ride_for(&mut units, 1.0);
        assert!(units[1..].iter().all(|u| u.boarding.is_none()));
        assert!(units[0].passengers.iter().all(Option::is_none));
    }

    #[test]
    fn deploying_an_apc_lets_everyone_out_as_they_were() {
        let mut units = apc_and_soldiers();
        units[1].health = 50.0;
        units[1].experience = 7;
        order_board(&mut units, 0);
        ride_for(&mut units, 8.0);
        assert_eq!(units.len(), 3);
        units[0].selected = true;
        toggle_deploy(&mut units, open_ground());
        assert!(units[0].passengers.iter().all(Option::is_none));
        assert_eq!(units.len(), 8);
        let first = units.iter().find(|u| u.id == 0).unwrap();
        assert_eq!((first.health, first.experience), (50.0, 7));
        assert!(!units[0].deployed, "an APC does not dig in");
        for soldier in units.iter().filter(|u| u.id < 5) {
            let gap = (soldier.x - units[0].x).hypot(soldier.z - units[0].z);
            assert!(gap < 181.0, "out by the APC: {gap}");
        }
    }

    #[test]
    fn a_scout_shows_while_it_moves_and_goes_invisible_once_it_has_stood_still_a_while() {
        let terrain = open_ground();
        let mut scout = Unit::for_test(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        scout.role = Role::Scout;
        scout.destination = (MAP_MIDDLE_X + 600.0, 2715.0);
        let mut units = vec![scout];
        assert!(units[0].is_cloaked(), "standing");
        advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.1);
        assert!(
            units[0].is_moving() && !units[0].is_cloaked(),
            "on the move"
        );
        units[0].destination = (units[0].x, units[0].z);
        for _ in 0..10 {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.1);
        }
        assert!(
            !units[0].is_moving() && !units[0].is_cloaked(),
            "just stopped"
        );
        for _ in 0..3 {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.1);
        }
        assert!(units[0].is_cloaked(), "still for 30 updates");
    }

    #[test]
    fn an_apc_belongs_to_one_house_and_only_its_side_can_get_in() {
        assert!(Role::OrApc.made_by(Faction::Ordos));
        assert!(!Role::OrApc.made_by(Faction::Atreides));
        assert!(Role::AtApc.made_by(Faction::Atreides));
        assert!(!Role::AtApc.made_by(Faction::Harkonnen));
        let units = apc_and_soldiers();
        let mut enemy = units[1];
        enemy.owner = 1;
        assert!(can_board(&units[1], &units[0]));
        assert!(!can_board(&enemy, &units[0]));
        assert!(!can_board(&units[0], &units[0]), "only soldiers get in");
        let mut stealth = units[0];
        stealth.revealed = 0.0;
        assert!(stealth.is_cloaked());
    }

    #[test]
    fn a_deployed_eye_in_the_sky_is_gone_and_its_soldier_comes_down_by_parachute() {
        let mut eye = Unit::for_test(MAP_MIDDLE_X, 2715.0, UnitKind::Aircraft);
        eye.role = Role::OrEits;
        eye.house = Faction::Ordos;
        eye.selected = true;
        eye.altitude = 181.0;
        let mut units = vec![eye];
        toggle_deploy(&mut units, open_ground());
        let mut next_id = 10;
        let released = release_eyes(&mut units, open_ground(), &mut next_id);
        assert_eq!(released.len(), 1);
        assert!(!units[0].alive);
        assert!(units[0].overkill() > 0.3, "it goes up in pieces");
        let jumper = units[1];
        assert_eq!(
            (jumper.role, jumper.id, next_id),
            (Role::OrSaboteur, 10, 11)
        );
        assert!(jumper.selected && jumper.is_parachuting());
        units[1].destination = (MAP_MIDDLE_X + 226.3, 2715.0);
        advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 1.0);
        assert!(units[1].altitude > 0.0 && units[1].altitude < 181.0);
        assert_eq!(units[1].x, MAP_MIDDLE_X, "it cannot go anywhere yet");
        for _ in 0..40 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.1);
        }
        assert!(!units[1].is_parachuting());
        assert!(
            units[1].x > MAP_MIDDLE_X + 22.63,
            "down, it goes where it was sent"
        );
        assert!(Role::OrSaboteur.can_deploy(), "and can blow itself up");
    }

    #[test]
    fn a_dust_scouts_legs_step_as_it_turns_on_the_spot() {
        let mut dust_scout = Unit::for_test(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle);
        dust_scout.role = Role::OrDustScout;
        dust_scout.heading = 0.0;
        dust_scout.destination = (MAP_MIDDLE_X - 271.5, 2715.0);
        let mut units = [dust_scout];
        advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.2);
        assert!(units[0].x > MAP_MIDDLE_X - 0.4525, "still turning around");
        assert!(units[0].stride > 4.525, "{}", units[0].stride);
    }

    #[test]
    fn infantry_cannot_shove_a_heavy_vehicle() {
        let mut units = [
            unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle),
            unit_at(MAP_MIDDLE_X - 135.8, 2715.0, UnitKind::Infantry),
        ];
        units[1].destination = (MAP_MIDDLE_X + 135.8, 2715.0);
        for _ in 0..200 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[0]), 0.05);
        }
        assert_eq!(
            (units[0].x, units[0].z),
            (MAP_MIDDLE_X, 2715.0),
            "the vehicle stays put"
        );
        assert!(
            !units[1].is_moving(),
            "the infantry walked around it: {:?}",
            units[1]
        );
    }

    fn run(units: &mut [Unit], seconds: f32) {
        for _ in 0..(seconds / 0.05) as usize {
            advance(units, open_ground(), &Relations::of_teams(&[]), 0.05);
        }
    }

    fn largest_overlap(units: &[Unit]) -> f32 {
        let mut largest = 0.0_f32;
        for (i, a) in units.iter().enumerate() {
            for b in &units[i + 1..] {
                // What stands by a building is kept off its solid squares.
                let overlap = match (a.kind.is_building(), b.kind.is_building()) {
                    (true, false) => off_squares(a, b).map_or(0.0, |(_, _, deep)| deep),
                    (false, true) => off_squares(b, a).map_or(0.0, |(_, _, deep)| deep),
                    _ => {
                        let distance = (a.x - b.x)
                            .hypot(a.z - b.z)
                            .hypot(a.sphere_y() - b.sphere_y());
                        a.radius() + b.radius() - distance
                    }
                };
                largest = largest.max(overlap);
            }
        }
        largest
    }

    #[test]
    fn infantry_sets_off_at_once_in_any_direction() {
        for destination in [
            (MAP_MIDDLE_X + 226.3, 2715.0),
            (MAP_MIDDLE_X - 226.3, 2715.0),
            (MAP_MIDDLE_X, 2489.0),
            (MAP_MIDDLE_X, 2942.0),
        ] {
            let mut units = [unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry)];
            units[0].destination = destination;
            advance(&mut units, open_ground(), &Relations::of_teams(&[]), 0.05);
            let moved = (units[0].x - (MAP_MIDDLE_X)).hypot(units[0].z - 2715.0);
            assert!(
                (moved - units[0].speed() * 0.05).abs() < 0.04525,
                "{destination:?}: moved {moved}"
            );
        }
    }

    #[test]
    fn a_vehicle_turns_first_and_only_then_drives() {
        // Facing north, sent south: a half turn away.
        let mut units = [unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle)];
        units[0].destination = (MAP_MIDDLE_X, 2987.0);
        let start_heading = units[0].heading;
        advance(&mut units, open_ground(), &Relations::of_teams(&[]), 0.2);
        assert_eq!(
            (units[0].x, units[0].z),
            (MAP_MIDDLE_X, 2715.0),
            "still in place"
        );
        assert_ne!(units[0].heading, start_heading, "but turning");

        run(&mut units, 1.5);
        assert!(units[0].z > 2715.0, "drives once it faces the way");
        assert!(
            units[0].heading.sin() > 0.9,
            "facing south: {}",
            units[0].heading
        );
    }

    #[test]
    fn a_vehicle_facing_its_way_needs_no_turn() {
        let mut units = [unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle)];
        units[0].destination = (MAP_MIDDLE_X, 2263.0);
        advance(&mut units, open_ground(), &Relations::of_teams(&[]), 0.05);
        assert!(units[0].z < 2715.0);
    }

    #[test]
    fn vehicles_turn_the_short_way() {
        assert!((turn_between(3.0, -3.0) - (TAU - 6.0)).abs() < 0.001);
        assert!((turn_between(-3.0, 3.0) + (TAU - 6.0)).abs() < 0.001);
        assert!(turn_between(1.0, 1.0).abs() < 0.001);
    }

    #[test]
    fn units_arrive_and_stop() {
        for kind in [UnitKind::Infantry, UnitKind::Vehicle] {
            let mut units = [unit_at(MAP_MIDDLE_X, 2715.0, kind)];
            units[0].destination = (MAP_MIDDLE_X + 271.5, 2806.0);
            run(&mut units, 8.0);
            assert!(!units[0].is_moving(), "{kind:?} arrived");
            let settled = (units[0].x, units[0].z);
            run(&mut units, 1.0);
            assert_eq!((units[0].x, units[0].z), settled, "{kind:?} stays");
        }
    }

    #[test]
    fn units_follow_the_terrain_height_as_they_walk() {
        let mut units = [unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry)];
        units[0].destination = (MAP_MIDDLE_X + 905.1, 2036.0);
        for _ in 0..100 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[]), 0.05);
            assert_eq!(units[0].y, open_ground().height_at(units[0].x, units[0].z));
        }
    }

    #[test]
    fn an_order_reserves_separate_spots_near_the_click() {
        let mut units: Vec<Unit> = (0..12)
            .map(|i| {
                let x = MAP_MIDDLE_X + i as f32 * 54.31 - 271.5;
                let mut unit = unit_at(x, 2715.0, UnitKind::Infantry);
                unit.selected = true;
                unit
            })
            .collect();
        order_move(
            &mut units,
            (MAP_MIDDLE_X, 2263.0),
            open_ground(),
            &Relations::of_teams(&[]),
        );
        for (i, a) in units.iter().enumerate() {
            let from_click = (a.destination.0 - MAP_MIDDLE_X).hypot(a.destination.1 - 2263.0);
            assert!(from_click < CELL_SIDE * 3.0, "near the click: {from_click}");
            for b in &units[i + 1..] {
                let apart =
                    (a.destination.0 - b.destination.0).hypot(a.destination.1 - b.destination.1);
                // A square apart, each soldier on his own.
                assert!(apart >= CELL_SIDE - 0.4525, "too close: {apart}");
            }
        }
    }

    #[test]
    fn an_order_keeps_off_spots_others_have_reserved() {
        let mut units = vec![
            unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry),
            unit_at(MAP_MIDDLE_X + 90.51, 2715.0, UnitKind::Infantry),
        ];
        units[0].destination = (MAP_MIDDLE_X, 2263.0);
        units[1].selected = true;
        order_move(
            &mut units,
            (MAP_MIDDLE_X, 2263.0),
            open_ground(),
            &Relations::of_teams(&[]),
        );
        assert_ne!(units[1].destination, units[0].destination);
        let apart = (units[1].destination.0 - MAP_MIDDLE_X).hypot(units[1].destination.1 - 2263.0);
        assert!(apart >= CELL_SIDE - 0.4525);
        assert_eq!(
            units[0].destination,
            (MAP_MIDDLE_X, 2263.0),
            "unselected units keep their orders"
        );
    }

    #[test]
    fn a_group_ordered_again_may_reuse_its_own_spots() {
        let mut units = vec![unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry)];
        units[0].selected = true;
        order_move(
            &mut units,
            (MAP_MIDDLE_X, 2263.0),
            open_ground(),
            &Relations::of_teams(&[]),
        );
        let first = units[0].destination;
        order_move(
            &mut units,
            (MAP_MIDDLE_X, 2263.0),
            open_ground(),
            &Relations::of_teams(&[]),
        );
        assert_eq!(units[0].destination, first);
    }

    #[test]
    fn head_on_units_pass_each_other_and_both_arrive() {
        for kind in [UnitKind::Infantry, UnitKind::Vehicle] {
            let mut units = [
                unit_at(MAP_MIDDLE_X - 226.3, 2715.0, kind),
                unit_at(MAP_MIDDLE_X + 226.3, 2715.0, kind),
            ];
            units[0].destination = (MAP_MIDDLE_X + 226.3, 2715.0);
            units[1].destination = (MAP_MIDDLE_X - 226.3, 2715.0);
            for _ in 0..400 {
                advance(&mut units, open_ground(), &Relations::of_teams(&[]), 0.05);
                assert!(largest_overlap(&units) < 2.263, "{kind:?} overlap");
            }
            assert!(
                !units[0].is_moving() && !units[1].is_moving(),
                "{kind:?}: {units:?}"
            );
        }
    }

    #[test]
    fn a_large_crowd_crossing_another_never_overlaps_and_everyone_arrives() {
        let mut units = Vec::new();
        for i in 0..10 {
            for (side, kind) in [(-45.25, UnitKind::Infantry), (45.25, UnitKind::Vehicle)] {
                let mut unit = unit_at(side * 362.0, 2489.0 + i as f32 * 58.83, kind);
                unit.destination = (-side * 362.0, 2489.0 + i as f32 * 58.83);
                units.push(unit);
            }
        }
        for _ in 0..1600 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[]), 0.05);
            assert!(
                largest_overlap(&units) < 5.431,
                "overlap {}",
                largest_overlap(&units)
            );
        }
        let stuck: Vec<_> = units.iter().filter(|u| u.is_moving()).collect();
        assert!(stuck.is_empty(), "still going: {stuck:?}");
    }

    /// Has the first of these go somewhere, for this long at most, and says whether it got
    /// within two squares of it.
    fn gets_there(units: &mut [Unit], terrain: &Terrain, to: (f32, f32), seconds: f32) -> bool {
        for (id, unit) in (1..).zip(units.iter_mut()) {
            unit.id = id;
        }
        units[0].destination = to;
        (0..(seconds / 0.05) as usize).any(|_| {
            advance(units, terrain, &Relations::of_teams(&[0]), 0.05);
            (units[0].x - to.0).hypot(units[0].z - to.1) < 2.0 * CELL_SIDE
        })
    }

    #[test]
    fn a_unit_passes_a_building_on_whichever_side_its_way_round_is_shorter() {
        let middle = grid_to_world(80.0, 80.0);
        let factory = new_building(
            open_ground(),
            middle,
            Role::Factory,
            (0, TeamColor::Blue),
            0,
        );
        for kind in [UnitKind::Infantry, UnitKind::Vehicle] {
            for off in [-2.0, -1.0, 0.0, 1.0, 2.0].map(|squares| squares * CELL_SIDE) {
                for way in [-1.0, 1.0] {
                    let far = way * 12.0 * CELL_SIDE;
                    let mut units = [unit_at(middle.0 - far, middle.1 + off, kind), factory];
                    let to = (middle.0 + far, middle.1 + off);
                    let seconds = 2.0 * 2.0 * far.abs() / units[0].speed();
                    assert!(
                        gets_there(&mut units, open_ground(), to, seconds),
                        "{kind:?} {off} aside, going {way}: {:?}",
                        (units[0].x - middle.0, units[0].z - middle.1)
                    );
                }
            }
        }
    }

    #[test]
    fn units_going_both_ways_through_a_base_all_get_through() {
        for kind in [UnitKind::Infantry, UnitKind::Vehicle] {
            for seed in 0..12 {
                let mut random = 99 + seed * 6151;
                let mut units: Vec<Unit> = (0..8)
                    .map(|i| {
                        let side = if i % 2 == 0 { -15.0 } else { 15.0 };
                        let along = 73.0 + i as f32 * 2.1;
                        let (x, z) = grid_to_world(80.0 + side, along);
                        let mut unit = unit_at(x, z, kind);
                        unit.id = i;
                        unit.destination = grid_to_world(80.0 - side, along);
                        unit
                    })
                    .collect();
                let to: Vec<(f32, f32)> = units.iter().map(|u| u.destination).collect();
                let roles = [
                    Role::Barracks,
                    Role::Windtrap,
                    Role::Refinery,
                    Role::Factory,
                ];
                for (i, id) in (0..12).zip(100..) {
                    let (across, down) = ((i % 4) as f32 * 6.0, (i / 4) as f32 * 7.0);
                    let at = grid_to_world(
                        71.0 + across + next_random(&mut random) * 1.5,
                        71.0 + down + next_random(&mut random) * 1.5,
                    );
                    let side = (0, TeamColor::Blue);
                    units.push(new_building(open_ground(), at, roles[i % 4], side, id));
                }
                let mut came = [false; 8];
                for _ in 0..2400 {
                    advance(&mut units, open_ground(), &Relations::of_teams(&[]), 0.05);
                    for ((came, unit), to) in came.iter_mut().zip(&units).zip(&to) {
                        *came |= (unit.x - to.0).hypot(unit.z - to.1) < 2.0 * CELL_SIDE;
                    }
                }
                assert_eq!(came, [true; 8], "{kind:?}, base {seed}");
            }
        }
    }

    #[test]
    fn a_unit_right_beside_a_row_of_standing_ones_goes_round_them() {
        let (x, z) = grid_to_world(80.0, 80.0);
        for kind in [UnitKind::Infantry, UnitKind::Vehicle] {
            let mut units = vec![unit_at(x, z + 66.0, kind)];
            units.extend((-4..=4).map(|i| unit_at(x + i as f32 * 62.0, z, UnitKind::Vehicle)));
            let row: Vec<(f32, f32)> = units[1..].iter().map(|u| (u.x, u.z)).collect();
            assert!(
                gets_there(&mut units, open_ground(), (x, z - 320.0), 30.0),
                "{:?}",
                units[0]
            );
            for (unit, (x, z)) in units[1..].iter().zip(row) {
                assert!(
                    (unit.x - x).hypot(unit.z - z) < CELL_SIDE,
                    "round them, not through: {unit:?}"
                );
            }
        }
    }

    #[test]
    fn a_friend_standing_in_the_only_way_through_a_cliff_steps_out_of_it() {
        // A cliff right across the map, with a way through two squares wide a good way aside.
        let terrain = &Terrain::open()
            .with_ground(Ground::Cliff, (0, 80), (90, 2))
            .with_ground(Ground::Cliff, (92, 80), (200, 2));
        let (from, to) = (grid_to_world(80.0, 90.0), grid_to_world(80.0, 72.0));
        let gap = grid_to_world(91.0, 81.0);
        for kind in [UnitKind::Infantry, UnitKind::Vehicle] {
            let mut units = [
                unit_at(from.0, from.1, kind),
                unit_at(gap.0, gap.1, UnitKind::Vehicle),
            ];
            assert!(gets_there(&mut units, terrain, to, 40.0), "{:?}", units[0]);
        }
    }

    #[test]
    fn a_unit_sent_among_standing_ones_all_round_its_place_gets_there() {
        let (x, z) = grid_to_world(80.0, 70.0);
        for kind in [UnitKind::Infantry, UnitKind::Vehicle] {
            let mut units = vec![unit_at(x, z + 640.0, kind)];
            units.extend((0..12).map(|i| {
                let (sin, cos) = (i as f32 / 12.0 * TAU).sin_cos();
                unit_at(x + cos * 115.2, z + sin * 115.2, UnitKind::Vehicle)
            }));
            assert!(
                gets_there(&mut units, open_ground(), (x, z), 40.0),
                "{:?}",
                units[0]
            );
        }
    }

    #[test]
    fn a_unit_pushed_aside_remembers_where_it_was_sent_and_walks_back() {
        // The second starts touching the first and sets off through it, so it must shove it.
        let mut units = [
            unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry),
            unit_at(MAP_MIDDLE_X - 13.58, 2715.0, UnitKind::Vehicle),
        ];
        let home = units[0].destination;
        units[1].heading = 0.0;
        units[1].destination = (MAP_MIDDLE_X + 271.5, 2715.0);
        let mut displaced = 0.0_f32;
        for _ in 0..400 {
            advance(&mut units, open_ground(), &Relations::of_teams(&[]), 0.05);
            displaced = displaced.max((units[0].x - home.0).hypot(units[0].z - home.1));
        }
        assert!(displaced > 2.263, "it really was pushed: {displaced}");
        assert_eq!(units[0].destination, home, "the order is not forgotten");
        assert!(
            !units[0].is_moving(),
            "back where it was sent: {:?}",
            units[0]
        );
        assert!(
            !units[1].is_moving(),
            "and the vehicle got past: {:?}",
            units[1]
        );
    }

    #[test]
    fn a_blocked_unit_presses_on_for_a_while_without_losing_its_order() {
        // A wall of waiting units across its way only delays it.
        let mut units = vec![unit_at(MAP_MIDDLE_X, 2942.0, UnitKind::Infantry)];
        units[0].destination = (MAP_MIDDLE_X, 2489.0);
        for i in -4..=4 {
            units.push(unit_at(i as f32 * 27.15, 2715.0, UnitKind::Infantry));
        }
        let sent_to = units[0].destination;
        run(&mut units, 2.0);
        assert_eq!(units[0].destination, sent_to);
    }

    /// Flat sand with a sea to the north that nobody walks into, where cliff stands for it.
    fn map_with_impassable_lower_terrain() -> &'static Terrain {
        static SEA: std::sync::OnceLock<Terrain> = std::sync::OnceLock::new();
        SEA.get_or_init(|| Terrain::open().with_ground(Ground::Cliff, (0, 0), (256, 60)))
    }

    #[test]
    fn orders_on_water_go_to_the_nearest_land() {
        let terrain = map_with_impassable_lower_terrain();
        // Find a spot of open water.
        let mut water = None;
        'search: for x in -40..=40 {
            for z in 30..=100 {
                if !terrain.can_walk(x as f32 * 45.25, z as f32 * 45.25)
                    && (x as f32 * 45.25).abs() + ((z as f32 * 45.25) - 2896.0).abs() < 2263.0
                {
                    water = Some(((x as f32 * 45.25), (z as f32 * 45.25)));
                    break 'search;
                }
            }
        }
        let water = water.expect("this map has water");
        let mut unit = unit_at(MAP_MIDDLE_X, 2896.0, UnitKind::Infantry);
        unit.selected = true;
        let mut units = [unit];
        order_move(&mut units, water, terrain, &Relations::of_teams(&[]));
        assert!(terrain.can_walk(units[0].destination.0, units[0].destination.1));
    }

    #[test]
    fn a_soldier_dug_in_on_infantry_rock_is_harder_to_hurt_reaches_farther_and_is_not_run_over() {
        // A band of infantry rock across the map at rows 50 to 53.
        let terrain = &Terrain::open().with_ground(Ground::InfRock, (0, 50), (256, 4));
        let (x, z) = grid_to_world(128.5, 51.5);
        let mut soldier = unit_at(x, z, UnitKind::Infantry);
        soldier.weapon = WeaponKind::Bullet;
        soldier.owner = 1;
        let plain = soldier;
        let mut units = [soldier];
        advance(&mut units, terrain, &Relations::of_teams(&[0, 1]), 0.02);
        let soldier = units[0];
        assert!(soldier.on_inf_rock);
        assert_eq!(soldier.harm_taken(), plain.harm_taken() * 0.5);
        assert_eq!(soldier.range() - plain.range(), 2.0 * CELL_SIDE);
        let mut tank = unit_at(x + 40.0, z, UnitKind::Vehicle);
        tank.role = Role::HkAssault;
        tank.heavy = true;
        assert!(can_run_over(&tank, &plain, &Relations::of_teams(&[0, 1])));
        assert!(!can_run_over(
            &tank,
            &soldier,
            &Relations::of_teams(&[0, 1])
        ));
        tank.destination = (x - 400.0, z);
        assert!(!can_squash(&tank, &soldier, &Relations::of_teams(&[0, 1])));
        assert!(can_squash(&tank, &plain, &Relations::of_teams(&[0, 1])));
    }

    #[test]
    fn a_machine_sees_onto_infantry_rock_as_far_as_the_second_figure_of_its_view_range() {
        let mut tank = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle);
        tank.role = Role::AtMongoose;
        tank.weapon = WeaponKind::Missile;
        let sight = tank.sight();
        assert_eq!(
            tank.rock_sight(),
            Some(8.0 * CELL_SIDE).filter(|&r| r > sight)
        );
        let mut soldier = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        soldier.role = Role::HkLightInf;
        assert_eq!(soldier.rock_sight(), None);
    }

    #[test]
    fn infantry_climb_the_stairs_across_the_map_that_stop_a_tank() {
        let terrain = &Terrain::open().with_ground(Ground::InfRock, (0, 50), (256, 4));
        let mut soldier = unit_at(MAP_MIDDLE_X, 1403.0, UnitKind::Infantry);
        soldier.destination = (MAP_MIDDLE_X, 2000.0);
        let mut tank = unit_at(MAP_MIDDLE_X + 90.51, 1403.0, UnitKind::Vehicle);
        tank.destination = (MAP_MIDDLE_X + 90.51, 2000.0);
        let mut units = [soldier, tank];
        for _ in 0..4000 {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.02);
            assert!(terrain.can_walk(units[1].x, units[1].z), "{:?}", units[1]);
        }
        assert!(
            (units[0].x - MAP_MIDDLE_X).hypot(units[0].z - 2000.0) < 22.63,
            "over the stairs: {:?}",
            units[0]
        );
        assert!(
            units[1].z < 1600.0,
            "the tank stays this side: {:?}",
            units[1]
        );
    }

    #[test]
    fn units_walk_around_a_mountain_and_aircraft_go_straight_over_it() {
        let terrain = &Terrain::open_with_cliff(MAP_MIDDLE_X, 1810.0, 226.3);
        let mut tank = unit_at(MAP_MIDDLE_X, 1403.0, UnitKind::Vehicle);
        tank.destination = (MAP_MIDDLE_X, 2217.0);
        let mut plane = unit_at(MAP_MIDDLE_X + 45.25, 1403.0, UnitKind::Aircraft);
        plane.altitude = 90.51;
        plane.destination = (MAP_MIDDLE_X + 45.25, 2217.0);
        let mut units = [tank, plane];
        let mut plane_crossed = false;
        for _ in 0..4000 {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.02);
            assert!(terrain.can_walk(units[0].x, units[0].z), "{:?}", units[0]);
            plane_crossed |=
                (units[1].z - 1810.0).abs() < 22.63 && (units[1].x - MAP_MIDDLE_X).abs() < 67.88;
        }
        assert!(plane_crossed, "right over it: {:?}", units[1]);
        assert!(
            (units[0].x - (MAP_MIDDLE_X)).hypot(units[0].z - 2217.0) < 22.63,
            "it got there: {:?}",
            units[0]
        );
    }

    /// A flat map with a pad at its middle and a machine out of rockets some way off.
    fn machine_and_pad(role: Role) -> [Unit; 2] {
        let mut machine = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Aircraft);
        machine.role = role;
        machine.weapon = role.weapon();
        machine.id = 1;
        machine.altitude = CRUISE_ALTITUDE;
        machine.rockets_fired = role.rocket_load().unwrap();
        let mut pad = unit_at(MAP_MIDDLE_X + 362.0, 2263.0, UnitKind::Building);
        pad.role = Role::Helipad;
        pad.weapon = WeaponKind::Unarmed;
        pad.id = 2;
        [machine, pad]
    }

    /// A machine up in the air on a mission against an enemy that is then gone.
    fn after_a_mission(units: &mut [Unit], terrain: &Terrain) {
        units[0].rockets_fired = 0;
        units[0].target = Some(Target::Unit(999));
        for _ in 0..600 {
            advance(units, terrain, &Relations::of_teams(&[0]), 0.05);
        }
    }

    #[test]
    fn after_a_mission_a_machine_goes_to_its_pad_however_far_off() {
        let terrain = open_map();
        let mut units = machine_and_pad(Role::AtOrni);
        units[1].x = PAD_NEARBY + 543.1;
        after_a_mission(&mut units, &terrain);
        assert!(
            (units[0].x - units[1].x).hypot(units[0].z - 2263.0) < OVER_PAD,
            "{:?}",
            units[0]
        );
        assert_eq!(units[0].altitude, pad_top(), "on its deck");
    }

    #[test]
    fn after_a_mission_with_no_pad_a_machine_goes_back_to_its_base_by_the_mcv() {
        let terrain = open_map();
        let mut units = machine_and_pad(Role::HkGunship);
        units[1].role = Role::Mcv;
        units[1].deployed = true;
        units[1].x = MAP_MIDDLE_X - 633.6;
        after_a_mission(&mut units, &terrain);
        let away = (units[0].x - units[1].x).hypot(units[0].z - units[1].z);
        assert!(away < HOME_BESIDE + 45.25, "{away}");
        assert_eq!(units[0].altitude, 0.0, "sitting there");
    }

    #[test]
    fn after_a_mission_with_no_home_a_machine_sits_down_on_higher_ground_than_the_sand() {
        let terrain = crate::battlefield::terrain(0);
        // Sand with higher ground close by.
        let sand = (0..200)
            .flat_map(|i| (0..200).map(move |j| (i as f32 * 22.63 - 2263.0, j as f32 * 22.63)))
            .find(|&(x, z)| {
                terrain.can_walk(x, z)
                    && terrain.height_at(x, z) < 2.263
                    && higher_ground_near(terrain, (x, z))
                        .is_some_and(|(hx, hz)| (hx - x).hypot(hz - z) > 135.8)
            })
            .unwrap();
        let mut units = [machine_and_pad(Role::AtOrni)[0]];
        (units[0].x, units[0].z) = sand;
        units[0].destination = sand;
        after_a_mission(&mut units, terrain);
        let unit = units[0];
        assert!(terrain.is_rock(unit.x, unit.z), "{unit:?}");
        assert_eq!(unit.altitude, 0.0);
    }

    #[test]
    fn a_machine_sent_somewhere_goes_on_to_land_on_its_pad_however_far() {
        let terrain = open_map();
        let mut units = machine_and_pad(Role::AtOrni);
        units[0].selected = true;
        units[0].rockets_fired = 0;
        units[0].target = Some(Target::Unit(999));
        advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        let far = (MAP_MIDDLE_X - 1500.0, 2263.0);
        order_move(&mut units, far, &terrain, &Relations::of_teams(&[0]));
        let mut got_there = false;
        for _ in 0..2000 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            got_there |= (units[0].x - far.0).hypot(units[0].z - far.1) < 67.88;
        }
        assert!(got_there, "it goes where it is sent");
        assert!(
            units[0].is_on_pad(),
            "and then lands on its pad: {:?}",
            units[0]
        );
    }

    #[test]
    fn a_machine_out_of_rockets_flies_to_a_pad_lands_on_its_deck_and_loads_up_again() {
        let terrain = open_map();
        let mut units = machine_and_pad(Role::AtOrni);
        assert!(!units[0].has_rockets());
        for _ in 0..1000 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            if units[0].rockets_fired == 0 {
                break;
            }
        }
        assert_eq!(units[0].rockets_fired, 0, "loaded: {:?}", units[0]);
        assert!((units[0].x - (MAP_MIDDLE_X + 362.0)).hypot(units[0].z - 2263.0) < OVER_PAD);
        assert_eq!(units[0].altitude, pad_top(), "sitting on the deck");
        assert!(units[0].has_rockets());
    }

    #[test]
    fn a_repair_vehicle_goes_by_itself_to_a_hurt_friend_close_by_mends_it_and_is_free_again() {
        let terrain = open_map();
        let mut fixer = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Vehicle);
        fixer.role = Role::AtRepairUnit;
        fixer.weapon = WeaponKind::Repair;
        fixer.id = 1;
        // Within the rules' RepairTileRange of 10 tiles.
        let mut hurt = unit_at(MAP_MIDDLE_X + 288.0, 2263.0, UnitKind::Vehicle);
        hurt.id = 2;
        hurt.health = hurt.max_health() - 30.0;
        hurt.weapon = WeaponKind::Unarmed;
        let mut far = unit_at(MAP_MIDDLE_X - 1358.0, 2263.0, UnitKind::Vehicle);
        far.id = 3;
        far.health = 1.0;
        far.weapon = WeaponKind::Unarmed;
        let mut units = [fixer, hurt, far];
        let mut combat = crate::weapons::Combat::default();
        advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        assert_eq!(
            units[0].target,
            Some(Target::Rescue(2)),
            "not the one out of reach"
        );
        for _ in 0..400 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            combat.advance(&mut units, &Relations::of_teams(&[0]), &terrain, 0.05);
        }
        assert_eq!(units[1].health, units[1].max_health(), "mended");
        assert_eq!(units[0].target, None, "and free again");
        assert!(!units[0].is_moving());
        assert_eq!(units[2].health, 1.0);
    }

    #[test]
    fn a_repair_vehicle_on_its_way_somewhere_or_with_a_job_does_not_rush_off() {
        let terrain = open_map();
        let mut fixer = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Vehicle);
        fixer.role = Role::AtRepairUnit;
        fixer.weapon = WeaponKind::Repair;
        fixer.id = 1;
        fixer.destination = (MAP_MIDDLE_X - 905.1, 2263.0);
        let mut hurt = unit_at(MAP_MIDDLE_X + 226.3, 2263.0, UnitKind::Vehicle);
        hurt.id = 2;
        hurt.health = 10.0;
        let mut enemy = hurt;
        enemy.id = 3;
        enemy.owner = 1;
        enemy.z = 2489.0;
        let mut units = [fixer, hurt, enemy];
        advance(&mut units, &terrain, &Relations::of_teams(&[0, 1]), 0.05);
        assert_eq!(units[0].target, None, "told to go");
        units[0].destination = (units[0].x, units[0].z);
        units[1].alive = false;
        advance(&mut units, &terrain, &Relations::of_teams(&[0, 1]), 0.05);
        assert_eq!(units[0].target, None, "no help for an enemy");
    }

    #[test]
    fn a_machine_sitting_on_a_pad_counts_as_grounded_and_one_up_in_the_air_does_not() {
        let mut machine = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Aircraft);
        machine.role = Role::HkGunship;
        machine.sit_on_pad(99);
        assert!(machine.is_grounded() && machine.can_be_repaired());
        assert_eq!(machine.height_as_target(), 0.0);
        machine.altitude = pad_top() + 45.25;
        assert!(!machine.is_grounded() && !machine.can_be_repaired());
        assert_eq!(machine.height_as_target(), pad_top() + 45.25);
        // What does not land is in the air even that low.
        let mut carryall = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Aircraft);
        carryall.sit_on_pad(99);
        assert!(!carryall.is_grounded());
    }

    #[test]
    fn a_repair_vehicle_mends_a_machine_sitting_on_a_pad() {
        let terrain = open_map();
        let [mut machine, pad] = machine_and_pad(Role::AtOrni);
        machine.rockets_fired = 0;
        machine.x = pad.x;
        machine.z = pad.z;
        machine.destination = (pad.x, pad.z);
        machine.altitude = pad_top();
        machine.pad = Some(Pad {
            id: pad.id,
            x: pad.x,
            z: pad.z,
            deck: 0.0,
        });
        machine.health = 20.0;
        let mut fixer = unit_at(pad.x - 316.8, pad.z, UnitKind::Vehicle);
        fixer.role = Role::AtRepairUnit;
        fixer.weapon = WeaponKind::Repair;
        fixer.id = 3;
        let mut units = [machine, pad, fixer];
        let mut combat = crate::weapons::Combat::default();
        for _ in 0..600 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            combat.advance(&mut units, &Relations::of_teams(&[0]), &terrain, 0.05);
        }
        assert_eq!(units[0].health, units[0].max_health(), "{:?}", units[2]);
        assert!(units[0].is_on_pad(), "it stayed put");
    }

    /// Runs units until the first has got where it was going, or for a minute at most.
    fn go(units: &mut [Unit], terrain: &Terrain) {
        for _ in 0..1200 {
            advance(units, terrain, &Relations::of_teams(&[0]), 0.05);
            if !units[0].is_moving() {
                break;
            }
        }
    }

    #[test]
    fn a_unit_gets_around_a_building_in_its_way() {
        let terrain = open_map();
        let mut tank = unit_at(MAP_MIDDLE_X, 2036.0, UnitKind::Vehicle);
        tank.id = 1;
        tank.destination = (MAP_MIDDLE_X, 2489.0);
        let mut building = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Building);
        building.id = 2;
        let mut units = [tank, building];
        go(&mut units, &terrain);
        let left = (units[0].x - MAP_MIDDLE_X).hypot(units[0].z - 2489.0);
        assert!(left < 22.63, "it got there: {:?}", units[0]);
    }

    #[test]
    fn a_unit_gets_around_a_row_of_others_that_are_standing_still() {
        let terrain = open_map();
        let mut tank = unit_at(MAP_MIDDLE_X, 2036.0, UnitKind::Vehicle);
        tank.id = 1;
        tank.destination = (MAP_MIDDLE_X, 2489.0);
        let mut units = vec![tank];
        for i in 0..11 {
            let mut guard = unit_at(i as f32 - 226.3, 2263.0, UnitKind::Vehicle);
            guard.id = 2 + i;
            guard.weapon = WeaponKind::Unarmed;
            units.push(guard);
        }
        go(&mut units, &terrain);
        let left = (units[0].x - MAP_MIDDLE_X).hypot(units[0].z - 2489.0);
        assert!(left < 45.25, "it got there: {:?}", units[0]);
    }

    #[test]
    fn a_unit_gets_around_a_cliff_wall_and_out_of_a_corner_of_one() {
        let terrain = walled(&[
            (MAP_MIDDLE_X, 2263.0, 226.3, 4.525),
            (MAP_MIDDLE_X - 226.3, 2127.0, 4.525, 135.8),
            (MAP_MIDDLE_X + 226.3, 2127.0, 4.525, 135.8),
        ]);
        let mut soldier = unit_at(MAP_MIDDLE_X, 2172.0, UnitKind::Infantry);
        soldier.destination = (MAP_MIDDLE_X, 2534.0);
        let mut units = [soldier];
        go(&mut units, &terrain);
        let left = (units[0].x - MAP_MIDDLE_X).hypot(units[0].z - 2534.0);
        assert!(left < 22.63, "it got there: {:?}", units[0]);
    }

    #[test]
    fn a_unit_boxed_in_gives_up_rather_than_pressing_on_for_ever() {
        let terrain = open_map();
        let mut soldier = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Infantry);
        soldier.id = 1;
        soldier.destination = (MAP_MIDDLE_X, 2715.0);
        let mut units = vec![soldier];
        for i in 0..12 {
            let (sin, cos) = (i as f32 / 12.0 * TAU).sin_cos();
            let mut wall = unit_at(
                MAP_MIDDLE_X + cos * 76.93,
                2263.0 + sin * 76.93,
                UnitKind::Building,
            );
            wall.id = 2 + i;
            units.push(wall);
        }
        for _ in 0..1200 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        }
        assert!(!units[0].is_moving(), "{:?}", units[0]);
    }

    #[test]
    fn a_unit_getting_on_fine_is_not_looked_at_twice() {
        let terrain = open_map();
        let mut tank = unit_at(MAP_MIDDLE_X, 1358.0, UnitKind::Vehicle);
        tank.destination = (MAP_MIDDLE_X, 4073.0);
        let mut units = [tank];
        for _ in 0..200 {
            advance(&mut units, &terrain, &Relations::of_teams(&[]), 0.05);
            assert_eq!(units[0].way, None);
            assert!(!units[0].stall.rethink);
            assert_eq!(units[0].stall.looks.min(1), units[0].stall.looks);
        }
    }

    #[test]
    fn a_machine_fires_all_it_has_then_flies_back_lands_on_the_unmoved_deck_and_loads_up() {
        let terrain = open_map();
        for role in [Role::AtOrni, Role::HkGunship] {
            let [mut machine, pad] = machine_and_pad(role);
            machine.rockets_fired = 0;
            machine.heading = std::f32::consts::PI;
            // Far enough from the pad that it will not rise for this enemy once loaded.
            machine.x = MAP_MIDDLE_X - 1131.0;
            machine.destination = (MAP_MIDDLE_X - 1131.0, 2263.0);
            let mut enemy = enemy_at(MAP_MIDDLE_X - 1290.0, 2263.0, UnitKind::Vehicle);
            enemy.id = 9;
            enemy.health = 1e7;
            enemy.weapon = WeaponKind::Unarmed;
            let spot = (pad.x, pad.z);
            let mut units = [machine, pad, enemy];
            let mut combat = crate::weapons::Combat::default();
            let (mut ran_out, mut landed) = (false, false);
            for _ in 0..6000 {
                advance(&mut units, &terrain, &Relations::of_teams(&[0, 1]), 0.05);
                combat.advance(&mut units, &Relations::of_teams(&[0, 1]), &terrain, 0.05);
                assert_eq!((units[1].x, units[1].z), spot, "the pad stays put");
                ran_out |= !units[0].has_rockets();
                let over = (units[0].x - spot.0).hypot(units[0].z - spot.1);
                landed |= ran_out && over < OVER_PAD && units[0].altitude == pad_top();
                if landed && units[0].rockets_fired == 0 {
                    break;
                }
            }
            assert!(ran_out, "{role:?} used them all: {:?}", units[0]);
            assert!(
                landed,
                "{role:?} came back and sat on the deck: {:?}",
                units[0]
            );
            assert_eq!(units[0].rockets_fired, 0, "{role:?} is loaded");
        }
    }

    #[test]
    fn nothing_shoves_a_building_not_even_another_building_or_a_machine_coming_down() {
        let terrain = open_map();
        let mut hangar = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Building);
        hangar.id = 1;
        let mut pad = unit_at(MAP_MIDDLE_X + 45.25, 2263.0, UnitKind::Building);
        pad.role = Role::Helipad;
        pad.id = 2;
        let mut machine = unit_at(MAP_MIDDLE_X + 90.51, 2263.0, UnitKind::Aircraft);
        machine.role = Role::AtOrni;
        machine.id = 3;
        machine.altitude = 22.63;
        machine.destination = (MAP_MIDDLE_X + 90.51, 2353.0);
        let mut units = [hangar, pad, machine];
        for _ in 0..40 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        }
        assert_eq!((units[0].x, units[0].z), (MAP_MIDDLE_X, 2263.0));
        assert_eq!((units[1].x, units[1].z), (MAP_MIDDLE_X + 45.25, 2263.0));
    }

    #[test]
    fn a_tank_and_a_soldier_go_around_a_landing_pad_on_its_tower() {
        /// How far its shaft reaches from its middle.
        const SHAFT: f32 = 1.0;
        let terrain = open_map();
        for kind in [UnitKind::Vehicle, UnitKind::Infantry] {
            let [_, mut pad] = machine_and_pad(Role::AtOrni);
            pad.x = MAP_MIDDLE_X;
            let mut crossing = unit_at(MAP_MIDDLE_X - 181.0, 2263.0, kind);
            crossing.id = 5;
            crossing.destination = (MAP_MIDDLE_X + 181.0, 2263.0);
            let mut units = [pad, crossing];
            for _ in 0..400 {
                advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
                let unit = units[1];
                let from_shaft = (unit.x - MAP_MIDDLE_X).hypot(unit.z - 2263.0);
                assert!(from_shaft > SHAFT, "around it: {unit:?}");
                assert_eq!(unit.y, terrain.height_at(unit.x, unit.z), "on the ground");
            }
            assert_eq!(
                (units[0].x, units[0].z),
                (MAP_MIDDLE_X, 2263.0),
                "the pad stays put"
            );
            let unit = units[1];
            assert!(
                (unit.x - (MAP_MIDDLE_X + 181.0)).hypot(unit.z - 2263.0) < 13.58,
                "got past: {unit:?}"
            );
        }
    }

    #[test]
    fn machines_landing_on_a_pad_line_themselves_up_with_it() {
        let terrain = open_map();
        for role in [Role::AtOrni, Role::HkGunship] {
            let [mut machine, pad] = machine_and_pad(role);
            // Coming in slantwise to the deck.
            (machine.x, machine.z) = (pad.x - 256.0, pad.z - 256.0);
            machine.heading = 1.415;
            machine.selected = true;
            let mut units = [machine, pad];
            order_land(&mut units, 1);
            for _ in 0..1000 {
                advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            }
            assert!(units[0].is_grounded(), "{:?}", units[0]);
            let off = (units[0].heading - units[1].deck_heading()).sin().abs();
            assert!(off < 0.02, "{role:?} is {off} off: {:?}", units[0]);
        }
    }

    #[test]
    fn a_pad_is_landed_on_at_the_ring_of_lights_ahead_of_its_middle_as_its_house_has_it() {
        let [_, mut pad] = machine_and_pad(Role::AtOrni);
        for (house, ahead) in [(Faction::Atreides, 21.6), (Faction::Harkonnen, 18.92)] {
            pad.house = house;
            for facing in [Facing::numbered(0), Facing::numbered(2)] {
                pad.facing = facing;
                let (x, z) = pad.landing_spot();
                let (sin, cos) = pad.deck_heading().sin_cos();
                let along = (x - pad.x) * cos + (z - pad.z) * sin;
                assert!(
                    (along - ahead).abs() < 0.01,
                    "{house:?} {facing:?}: {along}"
                );
                assert!((x - pad.x).hypot(z - pad.z) < ahead + 1.5);
            }
        }
    }

    #[test]
    fn a_machine_sent_to_a_pad_lands_there_and_loads_and_the_next_waits_beside_it() {
        let terrain = open_map();
        let [mut first, pad] = machine_and_pad(Role::AtOrni);
        first.rockets_fired = 1;
        first.selected = true;
        let mut second = first;
        second.id = 3;
        second.z = 2715.0;
        let mut units = [first, pad, second];
        order_land(&mut units, 1);
        assert_eq!(
            units[0].destination,
            units[1].landing_spot(),
            "the nearer lands"
        );
        assert_ne!(
            units[2].destination,
            (MAP_MIDDLE_X + 362.0, 2263.0),
            "the other waits beside"
        );
        for _ in 0..1000 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            if units[0].rockets_fired == 0 {
                break;
            }
        }
        assert_eq!(units[0].rockets_fired, 0, "loaded: {:?}", units[0]);
    }

    #[test]
    fn a_pad_takes_one_machine_and_the_other_waits_for_it_to_be_free() {
        let terrain = open_map();
        let [first, pad] = machine_and_pad(Role::AtOrni);
        let mut second = first;
        second.id = 3;
        second.z = 2399.0;
        second.destination = (MAP_MIDDLE_X, 2399.0);
        let mut units = [first, pad, second];
        advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        let using = units.iter().filter(|u| u.pad.is_some()).count();
        assert_eq!(using, 1, "only one goes for it");
        let waiting = units
            .iter()
            .find(|u| u.role.lands() && u.pad.is_none())
            .unwrap();
        assert!(waiting.is_moving(), "it comes to wait beside the pad");
    }

    #[test]
    fn a_machine_with_no_free_pad_waits_beside_one_and_a_full_one_makes_way_for_it() {
        let terrain = open_map();
        let [mut full, pad] = machine_and_pad(Role::AtOrni);
        full.rockets_fired = 0;
        full.x = pad.x;
        full.z = pad.z;
        full.destination = (pad.x, pad.z);
        full.altitude = pad_top();
        full.pad = Some(Pad {
            id: pad.id,
            x: pad.x,
            z: pad.z,
            deck: 0.0,
        });
        let spot = (pad.x, pad.z);
        // Far off at first, so it has to come and wait.
        let mut empty = machine_and_pad(Role::HkGunship)[0];
        empty.id = 3;
        empty.x = MAP_MIDDLE_X - 905.1;
        empty.destination = (MAP_MIDDLE_X - 905.1, 2263.0);
        let mut loading = full;
        loading.rockets_fired = 11;
        let mut units = [loading, pad, empty];
        for _ in 0..200 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        }
        assert!(units[0].is_on_pad(), "still loading");
        let waits = (units[2].x - spot.0).hypot(units[2].z - spot.1);
        assert!(waits < PAD_WAITS + 22.63, "it came to wait: {waits}");
        assert!(units[2].rockets_fired > 0);
        // The one on the pad finishes loading first, then gives way, and the other gets it.
        for _ in 0..700 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        }
        assert_eq!(units[0].rockets_fired, 0);
        assert_eq!(units[0].pad, None, "it made way");
        assert!((units[0].x - spot.0).hypot(units[0].z - spot.1) > OVER_PAD);
        assert_eq!(units[0].altitude, 0.0, "and sat down beside it");
        assert_eq!(
            units[2].rockets_fired, 0,
            "the other loaded up: {:?}",
            units[2]
        );
        assert_eq!((units[1].x, units[1].z), spot);
    }

    #[test]
    fn a_full_machine_does_not_make_way_for_one_that_is_full_or_far_off() {
        let terrain = open_map();
        let [mut sitting, pad] = machine_and_pad(Role::AtOrni);
        sitting.rockets_fired = 0;
        sitting.x = pad.x;
        sitting.z = pad.z;
        sitting.destination = (pad.x, pad.z);
        sitting.altitude = pad_top();
        sitting.pad = Some(Pad {
            id: pad.id,
            x: pad.x,
            z: pad.z,
            deck: 0.0,
        });
        let mut full = sitting;
        full.id = 3;
        full.pad = None;
        full.altitude = 0.0;
        full.x = pad.x + 181.0;
        full.destination = (full.x, full.z);
        let mut short_far = full;
        short_far.id = 4;
        short_far.rockets_fired = 1;
        short_far.x = pad.x + PAD_NEARBY + 362.0;
        short_far.destination = (short_far.x, short_far.z);
        let mut units = [sitting, pad, full, short_far];
        for _ in 0..40 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        }
        assert!(units[0].is_on_pad(), "{:?}", units[0]);
    }

    #[test]
    fn a_machine_with_some_rockets_left_tops_up_at_a_free_pad_close_by() {
        let terrain = open_map();
        let [mut machine, pad] = machine_and_pad(Role::AtOrni);
        machine.rockets_fired = 2;
        machine.x = pad.x - 226.3;
        machine.destination = (machine.x, machine.z);
        let mut units = [machine, pad];
        for _ in 0..400 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            if units[0].rockets_fired == 0 {
                break;
            }
        }
        assert_eq!(units[0].rockets_fired, 0, "{:?}", units[0]);
    }

    #[test]
    fn a_vehicle_driving_into_a_cliff_along_the_grid_slides_along_it() {
        // A cliff running along the grid, just to the west of here, driven into slantwise.
        let terrain = &walled(&[(MAP_MIDDLE_X - 64.0, 2715.0, 16.0, 640.0)]);
        let mut tank = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle);
        tank.destination = (MAP_MIDDLE_X - 973.0, 3688.0);
        assert!(terrain.can_walk(tank.x, tank.z) && !terrain.can_walk(tank.x - 45.25, tank.z));
        let start = (tank.x, tank.z);
        let slantwise = std::f32::consts::FRAC_1_SQRT_2;
        for _ in 0..20 {
            walk(&mut tank, terrain, (-slantwise, slantwise), 0.05);
        }
        let slid = (tank.x - start.0).hypot(tank.z - start.1);
        assert!(slid > 22.63, "it got stuck, sliding {slid}");
        assert!(terrain.can_walk(tank.x, tank.z));
    }

    #[test]
    fn a_kobra_raises_its_cannon_bit_by_bit_and_lowers_it_again() {
        let mut kobra = Unit::for_test(MAP_MIDDLE_X, 2715.0, UnitKind::Vehicle);
        kobra.role = Role::OrKobra;
        switch_deployed(&mut kobra);
        let mut units = [kobra];
        advance(&mut units, &open_map(), &Relations::of_teams(&[0]), 0.5);
        let partway = units[0].popped;
        assert!(partway > 0.0 && partway < 1.0, "{partway}");
        assert!(units[0].is_setting_up_or_packing());
        let tip = or_kobra_tip(partway);
        assert!(tip[1] > OR_KOBRA_TIP[1] && tip[1] < OR_KOBRA_RAISED_TIP[1]);
        for _ in 0..40 {
            advance(&mut units, &open_map(), &Relations::of_teams(&[0]), 0.1);
        }
        assert_eq!(units[0].popped, 1.0);
        assert!(!units[0].is_setting_up_or_packing());
        units[0].gun_turn = 2.0;
        switch_deployed(&mut units[0]);
        advance(&mut units, &open_map(), &Relations::of_teams(&[0]), 0.5);
        assert!(units[0].popped < 1.0, "on its way down");
        let swung = units[0].gun_turn;
        assert!(
            swung > 0.0 && swung < 2.0,
            "swinging back over its nose: {swung}"
        );
        for _ in 0..40 {
            advance(&mut units, &open_map(), &Relations::of_teams(&[0]), 0.1);
        }
        assert_eq!(units[0].gun_turn, 0.0, "down on its tracks, facing ahead");
    }

    #[test]
    fn a_full_machine_with_nothing_to_do_sits_down_on_a_free_pad_close_by() {
        let terrain = open_map();
        for role in [Role::AtOrni, Role::HkGunship] {
            let [mut machine, pad] = machine_and_pad(role);
            machine.x = pad.x - 226.3;
            machine.destination = (machine.x, machine.z);
            let mut units = [machine, pad];
            for _ in 0..400 {
                advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            }
            assert!(units[0].is_on_pad(), "{role:?} {:?}", units[0]);
        }
    }

    #[test]
    fn a_machine_out_of_rockets_with_no_pad_sits_down_and_cannot_be_sent_to_attack() {
        let terrain = open_map();
        let [machine, _] = machine_and_pad(Role::HkGunship);
        let mut enemy = unit_at(MAP_MIDDLE_X + 135.8, 2263.0, UnitKind::Vehicle);
        enemy.owner = 1;
        enemy.id = 9;
        let mut units = [machine, enemy];
        units[0].selected = true;
        order_attack(&mut units, 1, &Relations::of_teams(&[0, 1]));
        assert_eq!(units[0].target, None);
        for _ in 0..200 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0, 1]), 0.05);
        }
        assert_eq!(units[0].altitude, 0.0, "it sat down");
    }

    #[test]
    fn a_pad_of_someone_else_or_destroyed_is_no_use() {
        let terrain = open_map();
        let mut units = machine_and_pad(Role::AtOrni);
        units[1].owner = 1;
        advance(&mut units, &terrain, &Relations::of_teams(&[0, 1]), 0.05);
        assert_eq!(units[0].pad, None);

        let mut units = machine_and_pad(Role::AtOrni);
        advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        assert!(units[0].pad.is_some());
        units[1].alive = false;
        advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        assert_eq!(units[0].pad, None);
    }

    #[test]
    fn a_machine_ordered_elsewhere_while_out_of_rockets_obeys_then_goes_back_for_more() {
        let terrain = open_map();
        let mut units = machine_and_pad(Role::AtOrni);
        advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        units[0].destination = (MAP_MIDDLE_X - 452.5, 2263.0);
        let mut went_there = false;
        for _ in 0..200 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            went_there |= units[0].x < MAP_MIDDLE_X - 407.3;
        }
        assert!(went_there, "it went where it was told first");
        for _ in 0..1000 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
        }
        assert_eq!(units[0].rockets_fired, 0, "then loaded up: {:?}", units[0]);
    }

    #[test]
    fn a_machine_that_leaves_its_pad_with_rockets_gives_it_up_and_does_not_rise_until_loaded() {
        let terrain = open_map();
        let mut units = machine_and_pad(Role::AtOrni);
        for _ in 0..400 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            if units[0].is_on_pad() {
                break;
            }
        }
        assert!(units[0].is_on_pad());
        let mut enemy = unit_at(MAP_MIDDLE_X + 407.3, 2353.0, UnitKind::Vehicle);
        enemy.owner = 1;
        enemy.id = 9;
        let mut with_enemy = [units[0], units[1], enemy];
        for _ in 0..5 {
            advance(
                &mut with_enemy,
                &terrain,
                &Relations::of_teams(&[0, 1]),
                0.05,
            );
        }
        assert!(with_enemy[0].is_on_pad(), "it stays to load");
        with_enemy[0].rockets_fired = 1;
        with_enemy[0].destination = (MAP_MIDDLE_X - 452.5, 2263.0);
        let mut given_up = false;
        for _ in 0..200 {
            advance(
                &mut with_enemy,
                &terrain,
                &Relations::of_teams(&[0, 1]),
                0.05,
            );
            given_up |= with_enemy[0].pad.is_none();
        }
        assert!(given_up, "it gives its pad up once away");
    }

    #[test]
    fn a_gunship_is_heavier_and_slower_and_carries_fewer_rockets_than_an_ornithopter() {
        let (d, o) = (Role::HkGunship, Role::AtOrni);
        assert!(d.max_health(Faction::Atreides) > o.max_health(Faction::Atreides));
        assert!(d.speed(Faction::Atreides) < o.speed(Faction::Atreides));
        assert!(d.rocket_load() < o.rocket_load());
        assert!(d.lands());
        assert_eq!(d.made_in(), Some(Role::Hanger));
        assert_eq!(Role::HkAssault.rocket_load(), None);
    }

    #[test]
    fn only_what_is_not_infantry_shows_wear_and_it_grows_with_what_it_lost() {
        let mut tank = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Vehicle);
        assert_eq!(tank.wear(), 0.0);
        tank.health = tank.max_health() * 0.25;
        assert!((tank.wear() - 0.75).abs() < 0.04525);
        let mut soldier = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Infantry);
        soldier.health = 1.0;
        assert_eq!(soldier.wear(), 0.0);
    }

    #[test]
    fn an_mcv_comes_round_to_face_the_left_bottom_edge_then_its_yard_puts_itself_together() {
        let terrain = Terrain::open_rock();
        let mut mcv = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Vehicle);
        mcv.role = Role::Mcv;
        mcv.heading = 0.1;
        mcv.selected = true;
        let mut units = vec![mcv];
        toggle_deploy(&mut units, &terrain);
        assert!(!units[0].deployed, "not at once");
        assert_eq!(units[0].deployment, Deployment::Turning);
        for _ in 0..200 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.02);
            if units[0].deployment == Deployment::Drilling {
                break;
            }
        }
        assert_eq!(units[0].heading, MCV_DEPLOY_HEADING);
        assert!(units[0].is_under_construction(), "in its scaffolding");
        let mut seconds = 0.0;
        while !units[0].deployed {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.02);
            seconds += 0.02;
            assert!(seconds < 9.0);
            // Orders make no difference to it meanwhile.
            units[0].destination = (MAP_MIDDLE_X + 407.3, 2715.0);
        }
        // As long as its yard's Construct, 192 frames at 25 a second.
        assert!((seconds - YARD_ASSEMBLES).abs() < 0.05, "{seconds}");
        assert_eq!(units[0].kind, UnitKind::Building);
        assert!(units[0].can_make(Role::Windtrap), "a yard at work");
        let plot = units[0].plot().unwrap();
        assert_eq!((units[0].x, units[0].z), plot.center(), "on the grid");
    }

    #[test]
    fn a_yard_folds_up_as_long_as_its_deconstruct_runs_and_builds_nothing_meanwhile() {
        let terrain = Terrain::open_rock();
        let mut mcv = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Vehicle);
        mcv.role = Role::Mcv;
        switch_deployed(&mut mcv);
        mcv.selected = true;
        let mut units = vec![mcv];
        assert!(units[0].can_make(Role::Windtrap));
        toggle_deploy(&mut units, &terrain);
        assert_eq!(units[0].deployment, Deployment::Packing);
        assert!(units[0].deployed, "still a yard while it folds up");
        let mut seconds = 0.0;
        while units[0].deployed {
            assert!(!units[0].can_make(Role::Windtrap), "builds nothing");
            let done = units[0].yard_assembled();
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.02);
            assert!(units[0].yard_assembled() <= done, "comes apart");
            seconds += 0.02;
            assert!(seconds < 9.0);
        }
        assert!((seconds - YARD_ASSEMBLES).abs() < 0.05, "{seconds}");
        assert_eq!(units[0].kind, UnitKind::Vehicle);
        assert_eq!(units[0].deployment, Deployment::Idle);
        // Deploying again, it builds nothing until its yard has put itself together.
        units[0].deployment = Deployment::Drilling;
        units[0].constructing = YARD_ASSEMBLES / 2.0;
        assert_eq!(units[0].yard_assembled(), 0.5);
        assert!(!units[0].can_make(Role::Windtrap));
    }

    #[test]
    fn a_refinerys_squares_show_its_pads_out_in_front_whichever_way_it_looks() {
        let at = (MAP_MIDDLE_X, 2715.0);
        for facing in [Facing::LeftBottom, Facing::RightTop, Facing::RightBottom] {
            let plot = Role::Refinery.plot_facing(Faction::Atreides, at, facing);
            let pads: Vec<_> = plot
                .cells()
                .filter(|&cell| Role::Refinery.is_exit(Faction::Atreides, plot, facing, cell))
                .collect();
            assert!(pads.len() >= 3 * 4, "{facing:?}: {pads:?}");
            let (out_x, out_z) = facing.way_out();
            let (x, z) = plot.center();
            assert!(pads.iter().all(|&(u, v)| {
                let (cx, cz) = grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
                (cx - x) * out_x + (cz - z) * out_z > -45.25
            }));
        }
    }

    #[test]
    fn a_building_turned_to_face_another_edge_changes_its_squares_and_its_way_out() {
        let at = (MAP_MIDDLE_X, 2715.0);
        let plain = Role::Factory.plot_facing(Faction::Atreides, at, Facing::LeftBottom);
        assert_eq!((plain.cols, plain.rows), (7, 6));
        let turned = Role::Factory.plot_facing(Faction::Atreides, at, Facing::RightBottom);
        assert_eq!((turned.cols, turned.rows), (6, 7));
        assert_eq!(
            Role::Factory.plot_facing(Faction::Atreides, turned.center(), Facing::RightBottom),
            turned
        );
        let exits = |facing: Facing| -> Vec<(i32, i32)> {
            let plot = Role::Factory.plot_facing(Faction::Atreides, at, facing);
            plot.cells()
                .filter(|&cell| Role::Factory.is_exit(Faction::Atreides, plot, facing, cell))
                .collect()
        };
        let plot = |facing| Role::Factory.plot_facing(Faction::Atreides, at, facing);
        assert!(
            exits(Facing::LeftBottom)
                .iter()
                .all(|c| c.1 == plot(Facing::LeftBottom).v + 5)
        );
        assert!(
            exits(Facing::RightTop)
                .iter()
                .all(|c| c.1 == plot(Facing::RightTop).v)
        );
        assert!(
            exits(Facing::RightBottom)
                .iter()
                .all(|c| c.0 == plot(Facing::RightBottom).u + 5)
        );
        assert!(
            exits(Facing::LeftTop)
                .iter()
                .all(|c| c.0 == plot(Facing::LeftTop).u)
        );
        for facing in [
            Facing::LeftBottom,
            Facing::LeftTop,
            Facing::RightTop,
            Facing::RightBottom,
        ] {
            assert_eq!(exits(facing).len(), 2, "{facing:?}");
        }
        assert_eq!(Facing::of_drag(-5.0, 5.0), Facing::LeftBottom);
        assert_eq!(Facing::of_drag(-5.0, -5.0), Facing::LeftTop);
        assert_eq!(Facing::of_drag(5.0, -5.0), Facing::RightTop);
        assert_eq!(Facing::of_drag(5.0, 5.0), Facing::RightBottom);
        let (x, z) = Facing::RightTop.way_out();
        let (right, down) = crate::battlefield::across_and_down(x, z);
        assert!(right > 0.5 && down < -0.5, "{x} {z}");
    }

    #[test]
    fn each_side_starts_on_its_own_place_picked_at_random() {
        for seed in [1, 3, 5, 7, 11, 99, 1234] {
            let mut random = seed;
            for sides in 1..=8 {
                let mut all = start_slots(sides, 8, &mut random);
                assert_eq!(all.len(), sides);
                all.sort();
                all.dedup();
                assert_eq!(all.len(), sides, "each its own place");
            }
            assert_eq!(
                start_slots(5, 3, &mut random).len(),
                3,
                "as many as there are"
            );
        }
        let mut random = 17;
        let firsts: Vec<usize> = (0..40).map(|_| start_slots(2, 8, &mut random)[0]).collect();
        assert!(firsts.iter().any(|&f| f != firsts[0]), "picked at random");
    }

    #[test]
    fn everyone_starts_with_an_mcv_that_can_deploy_where_it_stands_and_nobody_in_the_middle() {
        let colors = [TeamColor::Blue; 4];
        let terrain = &Terrain::open_rock();
        for sides in 2..=4 {
            let mut random = 5 + sides as u32;
            let units = spawn(terrain, &colors[..sides], &mut random);
            assert_eq!(units.len(), sides);
            for unit in &units {
                assert!(can_deploy_here(unit, terrain), "{unit:?}");
                let from_middle = (unit.x - MAP_MIDDLE.0).hypot(unit.z - MAP_MIDDLE.1);
                assert!(from_middle > 1810.0, "{unit:?}");
            }
        }
    }

    #[test]
    fn an_order_into_a_mountain_goes_to_its_edge() {
        let terrain = &Terrain::open_with_cliff(MAP_MIDDLE_X, 1810.0, 226.3);
        let mut tank = unit_at(MAP_MIDDLE_X, 1358.0, UnitKind::Vehicle);
        tank.selected = true;
        let mut units = [tank];
        order_move(
            &mut units,
            (MAP_MIDDLE_X, 1810.0),
            terrain,
            &Relations::of_teams(&[]),
        );
        let spot = units[0].destination;
        assert!(terrain.can_walk(spot.0, spot.1), "{spot:?}");
    }

    #[test]
    fn units_never_enter_water_and_give_up_when_it_blocks_them() {
        let terrain = map_with_impassable_lower_terrain();
        let mut units = [unit_at(MAP_MIDDLE_X, 2896.0, UnitKind::Infantry)];
        // Straight across whatever lies to the far north, past the land ring.
        units[0].destination = (0.0, 90.51);
        for _ in 0..2000 {
            advance(&mut units, terrain, &Relations::of_teams(&[]), 0.05);
            assert!(terrain.can_walk(units[0].x, units[0].z), "{:?}", units[0]);
        }
        assert!(
            !units[0].is_moving(),
            "it does not press on forever: {:?}",
            units[0]
        );
    }

    #[test]
    fn everyone_gets_units_in_their_own_color_on_the_map() {
        let units = spawn_bases(terrain(0), &COLORS);
        for (owner, &color) in COLORS.iter().enumerate() {
            let own: Vec<_> = units.iter().filter(|u| u.owner == owner).collect();
            assert!(!own.is_empty());
            assert!(own.iter().all(|u| u.color == color));
        }
        let terrain = terrain(0);
        for unit in &units {
            assert!(terrain.on_map(unit.x, unit.z), "off the map: {unit:?}");
        }
    }

    #[test]
    fn units_do_not_overlap_with_seven_opponents() {
        let mut colors = vec![TeamColor::Blue];
        colors.extend([
            TeamColor::Red,
            TeamColor::Cyan,
            TeamColor::Orange,
            TeamColor::Green,
            TeamColor::Violet,
            TeamColor::Yellow,
            TeamColor::LightPink,
        ]);
        let units = spawn_bases(terrain(1), &colors);
        for (i, a) in units.iter().enumerate() {
            for b in units[i + 1..].iter().filter(|b| b.altitude == a.altitude) {
                assert!(
                    (a.x - b.x).hypot(a.z - b.z) > a.radius() + b.radius(),
                    "{a:?} and {b:?}"
                );
            }
        }
    }

    #[test]
    fn units_stand_on_the_terrain() {
        let terrain = terrain(0);
        for unit in spawn_bases(terrain, &COLORS) {
            assert_eq!(unit.y, terrain.height_at(unit.x, unit.z));
        }
    }

    #[test]
    fn the_players_groups_are_more_than_a_screen_apart() {
        let view = View::new(Camera::centered(), 2880.0, 1800.0);
        let units = spawn_bases(terrain(0), &COLORS);
        let far = units
            .iter()
            .find(|u| u.owner == 0 && (u.x - MAP_MIDDLE_X).hypot(u.z - MAP_MIDDLE_Z) > 1810.0)
            .unwrap();
        let (x, _) = view.project(far.x, far.y, far.z).unwrap();
        assert!(x > 2880.0, "starts off screen: {x}");
    }

    #[test]
    fn selection_is_tested_on_the_ground_including_its_borders() {
        use crate::battlefield::{across_and_down, world_at_across_and_down};
        let unit = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        let (across, down) = across_and_down(unit.x, unit.z);
        let rectangle = (across - 135.8, down - 452.5, across + 362.0, down + 452.5);
        let at = |right: f32, lower: f32| {
            let (x, z) = world_at_across_and_down(across + right, down + lower);
            Unit { x, z, ..unit }
        };
        let in_selection =
            |rectangle, unit: &Unit| in_rectangle(rectangle, across_and_down(unit.x, unit.z));
        assert!(in_selection(rectangle, &unit));
        assert!(in_selection(rectangle, &at(361.9, -452.4)), "on the border");
        assert!(!in_selection(rectangle, &at(-140.3, 0.0)), "left of it");
        assert!(!in_selection(rectangle, &at(366.6, 0.0)), "right of it");
        assert!(!in_selection(rectangle, &at(0.0, -457.0)), "above it");
        assert!(
            !in_selection(rectangle, &at(MAP_MIDDLE_X, 457.0)),
            "below it"
        );
    }

    #[test]
    fn lightning_starts_and_ends_exactly_on_the_edge_and_stays_near_it() {
        let (a, b) = ((MAP_MIDDLE_X + 100.0, 200.0), (MAP_MIDDLE_X + 700.0, 200.0));
        let points = lightning_points(a, b, 42, 30.0, 9.0);
        assert_eq!(points[0], a);
        assert_eq!(*points.last().unwrap(), b);
        assert!(points.len() > 10);
        assert!(points.iter().all(|p| (p.1 - 200.0).abs() <= 9.0));
        assert!(
            points.iter().any(|p| (p.1 - 200.0).abs() > 1.0),
            "it is jagged"
        );
    }

    #[test]
    fn lightning_flickers_with_the_seed_but_is_stable_for_one_seed() {
        let bolt = |seed| lightning_points((0.0, 0.0), (500.0, 500.0), seed, 30.0, 9.0);
        assert_eq!(bolt(1), bolt(1));
        assert_ne!(bolt(1), bolt(2));
    }

    #[test]
    fn a_zero_length_bolt_is_harmless() {
        let points = lightning_points((5.0, 5.0), (5.0, 5.0), 1, 30.0, 9.0);
        assert_eq!(points, [(5.0, 5.0), (5.0, 5.0)]);
    }

    fn refinery_and_harvesters(harvesters: usize) -> Vec<Unit> {
        let mut refinery = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Building);
        refinery.role = Role::Refinery;
        refinery.weapon = WeaponKind::Unarmed;
        // With all three of its pads.
        refinery.upgrades = Role::Refinery.most_upgrades();
        let mut units = vec![refinery];
        for n in 0..harvesters {
            let x = MAP_MIDDLE_X + 181.0 + 90.51 * n as f32;
            let mut harvester = unit_at(x, 3077.0, UnitKind::Vehicle);
            harvester.role = Role::Harvester;
            harvester.weapon = WeaponKind::Unarmed;
            harvester.id = 1 + n as u32;
            harvester.harvest = Harvest::Collecting;
            harvester.load = HARVESTER_LOAD;
            units.push(harvester);
        }
        units
    }

    fn work(units: &mut [Unit], money: &mut [i32], seconds: f32) {
        const DT: f32 = 0.05;
        for _ in 0..(seconds / DT) as usize {
            advance(units, open_ground(), &Relations::of_teams(&[0]), DT);
            tend_harvesters(units, open_ground(), money, DT);
        }
    }

    #[test]
    fn each_rules_occupy_grid_is_as_wide_as_its_plot_and_deep_enough() {
        let houses = [Faction::Atreides, Faction::Harkonnen, Faction::Ordos];
        let roles = every_role();
        let mut found = 0;
        for role in roles {
            for house in houses {
                let Some(grid) = role.occupy(house) else {
                    continue;
                };
                found += 1;
                let (cols, rows) = role.plot_size(house);
                assert!(grid.len() >= rows as usize, "{role:?} {house:?}");
                assert!(
                    grid.iter().all(|line| line.len() == cols as usize),
                    "{role:?} {house:?}"
                );
            }
        }
        assert!(found >= OCCUPY.len(), "each is some building's");
    }

    #[test]
    fn a_building_keeps_units_off_only_its_solid_squares_as_it_faces() {
        let (x, z) = (MAP_MIDDLE_X, 2715.0);
        let mut palace = unit_at(x, z, UnitKind::Building);
        (palace.role, palace.house) = (Role::Palace(Faction::Harkonnen), Faction::Harkonnen);
        let plot = palace.plot().unwrap();
        let solid: Vec<_> = palace.blocking_squares().collect();
        assert_eq!(solid.len(), 43, "as many as its rules' Occupy has b");
        // Its front row, out along +z, is solid only in its third and fourth squares.
        let front = plot.v + plot.rows - 1;
        assert_eq!(
            (plot.u..plot.u + plot.cols)
                .filter(|&u| solid.contains(&(u, front)))
                .collect::<Vec<_>>(),
            [plot.u + 2, plot.u + 3]
        );
        // Turned about, its squares are the same turned about its middle.
        let mut turned = palace;
        turned.facing = Facing::RightTop;
        let turned_plot = turned.plot().unwrap();
        assert_eq!(turned_plot, plot);
        let mut about: Vec<_> = solid
            .iter()
            .map(|&(u, v)| {
                (
                    2 * plot.u + plot.cols - 1 - u,
                    2 * plot.v + plot.rows - 1 - v,
                )
            })
            .collect();
        let mut theirs: Vec<_> = turned.blocking_squares().collect();
        about.sort();
        theirs.sort();
        assert_eq!(theirs, about);
        // A soldier may stand on an open square of it, but is pushed off a solid one.
        let on = |(u, v): (i32, i32)| {
            let (x, z) = grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
            unit_at(x, z, UnitKind::Infantry)
        };
        let open = (plot.u + plot.cols - 1, front);
        assert!(!solid.contains(&open));
        let mut units = vec![palace, on(open), on((plot.u + 2, front))];
        units[2].id = 2;
        separate(&mut units, open_ground());
        let (open_x, open_z) = grid_to_world(open.0 as f32 + 0.5, open.1 as f32 + 0.5);
        assert_eq!((units[1].x, units[1].z), (open_x, open_z), "left be");
        assert!(off_squares(&units[0], &units[2]).is_none(), "pushed off");
    }

    #[test]
    fn a_full_harvester_backs_onto_a_refinery_pad_empties_in_thirty_seconds_and_goes_back() {
        let mut units = refinery_and_harvesters(1);
        let mut money = [0];
        for _ in 0..600 {
            work(&mut units, &mut money, 0.05);
            if matches!(units[1].harvest, Harvest::Dumping(_)) {
                break;
            }
        }
        let (harvester, refinery) = (units[1], units[0]);
        assert!(
            matches!(harvester.harvest, Harvest::Dumping(_)),
            "{harvester:?}"
        );
        let dock = harvester.harvest.dock().unwrap().pad;
        let pad = refinery.refinery_pads()[dock];
        assert!((harvester.x - pad.0).hypot(harvester.z - pad.1) < 2.263);
        let (out_x, out_z) = refinery.refinery_pad_ways()[dock];
        assert!(
            turn_between(harvester.heading, out_z.atan2(out_x)).abs() < 0.05,
            "its back to the refinery"
        );
        work(&mut units, &mut money, DUMP_SECONDS - 1.0);
        assert!(
            matches!(units[1].harvest, Harvest::Dumping(_)),
            "still at it"
        );
        assert!(money[0] > 600 && money[0] < 700, "paid as it goes");
        work(&mut units, &mut money, 1.5);
        assert_eq!(money[0], 700, "a full load is worth so much");
        assert!(
            !matches!(units[1].harvest, Harvest::Dumping(_)),
            "emptied, and off its pad"
        );
        assert_ne!(units[1].harvest, Harvest::Idle);
        work(&mut units, &mut money, 10.0);
        assert_eq!(units[1].harvest, Harvest::Collecting, "back on the sand");
        assert!(units[1].load > 0.0, "and filling up");
    }

    #[test]
    fn a_full_harvester_empties_at_the_ix_and_the_guild_refineries_on_their_middle_pad() {
        for name in [IX_REFINERY, GUILD_REFINERY] {
            let (role, house) = Role::named(name).unwrap();
            assert!(role.is_refinery(), "{name}");
            let mut units = refinery_and_harvesters(1);
            units[0].role = role;
            units[0].house = house;
            units[0].upgrades = 0;
            let mut money = [0];
            for _ in 0..600 {
                work(&mut units, &mut money, 0.05);
                if matches!(units[1].harvest, Harvest::Dumping(_)) {
                    break;
                }
            }
            let (harvester, refinery) = (units[1], units[0]);
            let dock = harvester.harvest.dock();
            assert_eq!(dock.map(|dock| dock.pad), Some(1), "{name}: {harvester:?}");
            let pad = refinery.refinery_pads()[1];
            assert!(
                (harvester.x - pad.0).hypot(harvester.z - pad.1) < 2.263,
                "{name}"
            );
            work(&mut units, &mut money, DUMP_SECONDS + 0.5);
            assert_eq!(money[0], 700, "{name}");
        }
        let atreides = refinery_and_harvesters(0)[0];
        let mut ix = atreides;
        ix.role = Role::named(IX_REFINERY).unwrap().0;
        ix.house = Faction::Harkonnen;
        assert_eq!(
            ix.refinery_pads(),
            atreides.refinery_pads(),
            "the Atreides building's"
        );
    }

    #[test]
    fn its_owners_idle_units_in_a_harvesters_way_to_its_pad_step_aside_for_it() {
        let mut units = refinery_and_harvesters(1);
        // Tanks standing on every pad, and out in front of each.
        let refinery = units[0];
        let spots: Vec<_> = (0..3)
            .flat_map(|pad| {
                let (x, z) = refinery.refinery_pads()[pad];
                let (out_x, out_z) = refinery.refinery_pad_ways()[pad];
                [
                    (x, z),
                    (
                        x + out_x * PAD_APPROACH / 2.0,
                        z + out_z * PAD_APPROACH / 2.0,
                    ),
                ]
            })
            .collect();
        for (n, &(x, z)) in spots.iter().enumerate() {
            let mut tank = unit_at(x, z, UnitKind::Vehicle);
            tank.id = 10 + n as u32;
            units.push(tank);
        }
        let mut money = [0];
        let mut brushed = false;
        for _ in 0..600 {
            work(&mut units, &mut money, 0.05);
            let harvester = units[1];
            brushed |= units[2..].iter().any(|tank| {
                (tank.x - harvester.x).hypot(tank.z - harvester.z)
                    < tank.radius() + harvester.radius()
            });
            if matches!(harvester.harvest, Harvest::Dumping(_)) {
                break;
            }
        }
        assert!(
            matches!(units[1].harvest, Harvest::Dumping(_)),
            "it got onto a pad: {:?}",
            units[1]
        );
        assert!(!brushed, "nobody stood in its way");
    }

    #[test]
    fn harvesters_get_onto_every_pad_of_a_refinery_with_buildings_right_beside_it() {
        let mut units = refinery_and_harvesters(3);
        // Factories against both its sides, as near as they may be put up.
        let (cols, _) = Role::Refinery.plot_size(Faction::Atreides);
        let (factory_cols, _) = Role::Factory.plot_size(Faction::Atreides);
        let apart = (cols + factory_cols) as f32 * CELL_SIDE / 2.0;
        for (n, x) in [MAP_MIDDLE_X - apart, MAP_MIDDLE_X + apart]
            .into_iter()
            .enumerate()
        {
            let mut factory = unit_at(x, 2715.0, UnitKind::Building);
            (factory.role, factory.weapon, factory.id) =
                (Role::Factory, WeaponKind::Unarmed, 10 + n as u32);
            units.push(factory);
        }
        let mut money = [0];
        let mut docked = [false; 3];
        for _ in 0..1200 {
            work(&mut units, &mut money, 0.05);
            for harvester in &units[1..4] {
                if let Harvest::Dumping(dock) = harvester.harvest {
                    docked[dock.pad] = true;
                }
            }
        }
        assert_eq!(docked, [true; 3], "each pad was got onto");
    }

    #[test]
    fn harvesters_dock_at_a_refinery_hemmed_in_but_for_a_lane_to_the_room_it_keeps_clear() {
        let mut units = refinery_and_harvesters(3);
        let house = Faction::Atreides;
        let (cols, rows) = Role::Refinery.plot_size(house);
        let (factory_cols, factory_rows) = Role::Factory.plot_size(house);
        let mut put = |x: f32, z: f32, id: u32| {
            let mut factory = unit_at(x, z, UnitKind::Building);
            (factory.role, factory.weapon, factory.id) = (Role::Factory, WeaponKind::Unarmed, id);
            units.push(factory);
        };
        // Against both its sides, and in front just past the rows it keeps clear, but for a
        // lane three squares wide in the middle.
        let apart = (cols + factory_cols) as f32 * CELL_SIDE / 2.0;
        put(MAP_MIDDLE_X - apart, 2715.0, 10);
        put(MAP_MIDDLE_X + apart, 2715.0, 11);
        let ahead = (rows as f32 / 2.0 + 3.0 + factory_rows as f32 / 2.0) * CELL_SIDE;
        let aside = (1.5 + factory_cols as f32 / 2.0) * CELL_SIDE;
        put(MAP_MIDDLE_X - aside, 2715.0 + ahead, 12);
        put(MAP_MIDDLE_X + aside, 2715.0 + ahead, 13);
        for (n, harvester) in units[1..4].iter_mut().enumerate() {
            harvester.x = MAP_MIDDLE_X + (n as f32 - 1.0) * 90.51;
            harvester.z = 2715.0 + ahead + 1086.0;
        }
        let mut money = [0];
        let mut docked = [false; 3];
        for _ in 0..2400 {
            work(&mut units, &mut money, 0.05);
            for harvester in &units[1..4] {
                if let Harvest::Dumping(dock) = harvester.harvest {
                    docked[dock.pad] = true;
                }
            }
        }
        assert_eq!(docked, [true; 3], "each pad was got onto");
    }

    #[test]
    fn harvesters_dock_at_a_refinery_with_cliffs_all_round_but_for_a_way_to_its_clear_rows() {
        // The refinery's own squares and the rows it keeps clear are room enough.
        let mut units = refinery_and_harvesters(4);
        let refinery = units[0];
        let plot = refinery.plot().unwrap();
        let clear: Vec<_> = refinery.squares_kept_clear().collect();
        let (mid_u, mid_v) = (plot.u + plot.cols / 2, plot.v + plot.rows / 2);
        let (clear_u, clear_v) = (
            clear.iter().map(|c| c.0).sum::<i32>() / clear.len() as i32,
            clear.iter().map(|c| c.1).sum::<i32>() / clear.len() as i32,
        );
        let out = ((clear_u - mid_u).signum(), (clear_v - mid_v).signum());
        let mut open: Vec<(i32, i32)> = plot.cells().chain(clear.iter().copied()).collect();
        for step in 0..24 {
            for side in -1..=1 {
                let (along_u, along_v) = (clear_u + out.0 * step, clear_v + out.1 * step);
                open.push((along_u + side * out.1.abs(), along_v + side * out.0.abs()));
            }
        }
        let mut terrain = Terrain::open_rock().with_ground(
            Ground::Cliff,
            ((plot.u - 12) as usize, (plot.v - 12) as usize),
            (plot.cols as usize + 24, plot.rows as usize + 24),
        );
        for &(u, v) in &open {
            terrain = terrain.with_ground(Ground::Rock, (u as usize, v as usize), (1, 1));
        }
        let (far_u, far_v) = (clear_u + out.0 * 22, clear_v + out.1 * 22);
        for (n, harvester) in units[1..5].iter_mut().enumerate() {
            let n = n % 3;
            let (x, z) = grid_to_world(
                far_u as f32 + 0.5 + out.1.abs() as f32 * (n as f32 - 1.0),
                far_v as f32 + 0.5 + out.0.abs() as f32 * (n as f32 - 1.0),
            );
            // The fourth behind the others.
            (harvester.x, harvester.z) = (x, z);
        }
        units[4].x += out.0 as f32 * 2.0 * CELL_SIDE;
        units[4].z += out.1 as f32 * 2.0 * CELL_SIDE;
        let mut money = [0];
        let mut emptied = [false; 4];
        for _ in 0..4800 {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            tend_harvesters(&mut units, &terrain, &mut money, 0.05);
            for (n, harvester) in units[1..5].iter().enumerate() {
                emptied[n] |= matches!(harvester.harvest, Harvest::Dumping(_));
            }
        }
        assert_eq!(
            emptied, [true; 4],
            "each emptied its load, the last after waiting"
        );
    }

    #[test]
    fn a_refinery_takes_three_harvesters_at_once_and_the_fourth_waits() {
        let mut units = refinery_and_harvesters(4);
        let mut money = [0];
        work(&mut units, &mut money, 30.0);
        let dumping = |units: &[Unit]| {
            units
                .iter()
                .filter(|u| matches!(u.harvest, Harvest::Dumping(_)))
                .count()
        };
        assert_eq!(dumping(&units), 3);
        let pads: Vec<_> = units.iter().filter_map(|u| u.harvest.dock()).collect();
        assert_eq!(pads.len(), 3, "each its own pad: {pads:?}");
        assert!(
            pads.iter()
                .all(|a| pads.iter().filter(|b| *b == a).count() == 1)
        );
        let waiting = units
            .iter()
            .position(|u| u.role == Role::Harvester && u.harvest.dock().is_none())
            .unwrap();
        assert_eq!(units[waiting].load, HARVESTER_LOAD, "it waits full");
        work(&mut units, &mut money, 45.0);
        assert!(
            units[waiting].load < HARVESTER_LOAD,
            "and then gets its turn"
        );
    }

    #[test]
    fn a_harvester_fills_up_only_eating_the_sand_and_stops_harvesting_when_sent_off() {
        let mut units = refinery_and_harvesters(1);
        units[1].load = 0.0;
        let mut money = [0];
        work(&mut units, &mut money, 4.0);
        assert!(units[1].load > 0.0);
        assert!(units[1].is_harvesting() || units[1].harvest == Harvest::Collecting);
        units[1].selected = true;
        order_move(
            &mut units,
            (MAP_MIDDLE_X + 905.1, 3168.0),
            open_ground(),
            &Relations::of_teams(&[0]),
        );
        assert_eq!(units[1].harvest, Harvest::Idle);
        let load = units[1].load;
        work(&mut units, &mut money, 0.5);
        assert_eq!(units[1].load, load, "not while it goes where it was sent");

        let mut high = units[1];
        high.load = 0.0;
        high.harvest = Harvest::Collecting;
        let mut alone = [high];
        for _ in 0..20 {
            tend_harvesters(&mut alone, &Terrain::open_rock(), &mut money, 0.05);
        }
        assert_eq!(alone[0].load, 0.0, "nothing on the upper ground");
    }

    #[test]
    fn a_harvester_eats_one_spot_after_another_standing_and_moves_on_a_short_way_each_time() {
        let mut units = refinery_and_harvesters(1);
        units[1].load = 0.0;
        let mut money = [0];
        let (mut eating, mut spots) = (0.0, vec![(units[1].x, units[1].z)]);
        const DT: f32 = 0.05;
        while units[1].load < HARVESTER_LOAD {
            work(&mut units, &mut money, DT);
            if units[1].is_harvesting() {
                eating += DT;
                let at = (units[1].x, units[1].z);
                if spots.last() != Some(&at) {
                    spots.push(at);
                }
            }
            assert!(eating < 60.0, "it fills up");
        }
        assert!(
            (eating - HARVEST_SECONDS).abs() < 1.0,
            "full after {eating} s of eating"
        );
        assert!(spots.len() >= 4, "{} spots", spots.len());
        for pair in spots[1..].windows(2) {
            let hop = (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
            assert!(hop < 4.0 * CELL_SIDE, "a short way on: {hop}");
        }
    }

    #[test]
    fn making_pays_bit_by_bit_and_waits_while_the_money_runs_short() {
        let mut units = base_of(0);
        let barracks = units.iter().position(|u| u.role == Role::Barracks).unwrap();
        let (cost, seconds) = (
            Role::Engineer.cost(Faction::Atreides),
            Role::Engineer.build_seconds(Faction::Atreides),
        );
        start_making(&mut units, Role::Engineer, 0, None);
        let mut money = [cost / 4];
        work_on_making(&mut units, &mut money, seconds / 2.0, &[]);
        assert_eq!(money[0], 0, "it spends what there is");
        let left = units[barracks].making.unwrap().1;
        assert!(
            (left - seconds * 0.75).abs() < 0.01,
            "and gets that far: {left}"
        );
        assert!(work_on_making(&mut units, &mut money, seconds, &[]).is_empty());
        assert_eq!(units[barracks].making.unwrap().1, left, "then it waits");
        money[0] = 10_000;
        assert_eq!(
            work_on_making(&mut units, &mut money, seconds, &[]),
            [barracks]
        );
        assert_eq!(
            money[0],
            10_000 - cost * 3 / 4,
            "the rest is paid as it goes on"
        );
        assert_eq!(still_owed(&units, 0, BuildTerms::NORMAL), 0);
    }

    #[test]
    fn calling_off_what_is_being_made_gives_back_what_was_paid_for_it() {
        let mut units = base_of(0);
        start_making(&mut units, Role::Engineer, 0, None);
        start_making(&mut units, Role::Scout, 0, None);
        let mut money = [10_000];
        work_on_making(
            &mut units,
            &mut money,
            Role::Engineer.build_seconds(Faction::Atreides) / 2.0,
            &[],
        );
        let paid = 10_000 - money[0];
        assert_eq!(paid, Role::Engineer.cost(Faction::Atreides) / 2);
        let owed =
            Role::Engineer.cost(Faction::Atreides) - paid + Role::Scout.cost(Faction::Atreides);
        assert_eq!(still_owed(&units, 0, BuildTerms::NORMAL), owed);
        assert!(cancel_making(
            &mut units,
            Role::Scout,
            (0, None),
            &mut money[0]
        ));
        assert_eq!(money[0], 10_000 - paid, "nothing was paid for what waited");
        assert!(cancel_making(
            &mut units,
            Role::Engineer,
            (0, None),
            &mut money[0]
        ));
        assert_eq!(money[0], 10_000);
    }

    #[test]
    fn everything_that_can_be_made_costs_something() {
        let mut house_roles = Vec::new();
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            house_roles.push(Role::Palace(house));
            house_roles.extend(Role::towers_of(house));
        }
        let roles = [
            Role::AtInfantry,
            Role::Engineer,
            Role::Harvester,
            Role::Mcv,
            Role::Carryall,
            Role::AdvCarryall,
            Role::HkDevastator,
            Role::Refinery,
            Role::Barracks,
        ];
        for role in roles.into_iter().chain(house_roles) {
            assert!(role.cost(Faction::Atreides) > 0, "{role:?}");
        }
        assert!(Role::Carryall.cost(Faction::Atreides) < Role::AdvCarryall.cost(Faction::Atreides));
    }

    #[test]
    fn cost_health_and_build_time_are_each_houses_own_in_the_rules() {
        use Faction::{Atreides, Harkonnen, Ordos};
        assert_eq!(Role::LaWindtrap.cost(Atreides), 300);
        assert_eq!(Role::LaWindtrap.cost(Ordos), 350);
        assert_eq!(Role::Engineer.max_health(Atreides), 400.0);
        assert_eq!(Role::Engineer.max_health(Harkonnen), 600.0);
        // `BuildTime` in updates: the Atreides scout's 65, the Harkonnen one's 86.
        assert_eq!(Role::Scout.build_seconds(Atreides), 2.6);
        assert_eq!(Role::Scout.build_seconds(Harkonnen), 3.44);
        // The small windtrap's section, and the shared harvester's and the MCV's own.
        assert_eq!(Role::Windtrap.build_seconds(Ordos), 9.6);
        assert_eq!(Role::Harvester.cost(Harkonnen), 1000);
        assert_eq!(Role::Mcv.max_health(Ordos), 4500.0);
        // Not its first level's 800.
        assert_eq!(Role::AtInfantry.max_health(Atreides), 600.0);
        // A smelter's rules give it no `BuildTime`: it takes a refinery's.
        assert_eq!(
            Role::Smelter.build_seconds(Ordos),
            Role::Refinery.build_seconds(Ordos)
        );
    }

    #[test]
    fn a_harvester_on_a_patch_too_small_to_roam_drives_on_to_the_next_and_loads_up() {
        let cell = |n: f32| (n + 0.5) * CELL_SIDE;
        let terrain = &Terrain::open_rock()
            .with_ground(Ground::Sand, (100, 100), (1, 1))
            .with_ground(Ground::Sand, (120, 100), (2, 2))
            .with_spice((100, 100), (1, 1))
            .with_spice((120, 100), (2, 2));
        let mut harvester = harvester_off_to(cell(100.0), cell(100.0), (0.0, 0.0), 1);
        harvester.harvest = Harvest::Collecting;
        harvester.field = (harvester.x, harvester.z);
        harvester.destination = harvester.field;
        let mut units = [harvester];
        for _ in 0..1200 {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.05);
            tend_harvesters(&mut units, terrain, &mut [0], 0.05);
        }
        let harvester = units[0];
        assert!(
            harvester.field.0 > cell(119.0),
            "on to the other field: {harvester:?}"
        );
        assert!(harvester.load > 0.0, "{harvester:?}");
        assert_eq!(harvester.harvest, Harvest::Collecting);
    }

    #[test]
    fn a_machine_lies_along_the_slope_under_it_and_a_soldier_stands_up_straight() {
        const RISE: f32 = 8.0;
        let terrain = &Terrain::open_rock().with_rise_east(RISE);
        let slope = (RISE / CELL_SIDE).atan();
        let mut tank = unit_at(MAP_MIDDLE_X, MAP_MIDDLE_Z, UnitKind::Vehicle);
        tank.role = Role::HkAssault;
        // Nose to the east, up the slope.
        tank.heading = 0.0;
        let [nose_up, right_down] = lean_on(terrain, &tank);
        assert!((nose_up - slope).abs() < 0.01, "{nose_up} {slope}");
        assert!(right_down.abs() < 0.01);
        // Nose to the south: its right side is to the west, down the slope.
        tank.heading = FRAC_PI_2;
        let [nose_up, right_down] = lean_on(terrain, &tank);
        assert!(nose_up.abs() < 0.01);
        assert!((right_down - slope).abs() < 0.01, "{right_down}");

        // It comes round to it as it goes, not all at once.
        tank.lean = [0.0; 2];
        settle_lean(&mut tank, terrain, 0.05);
        assert!(tank.lean[1] > 0.0 && tank.lean[1] < slope * 0.5);
        for _ in 0..40 {
            settle_lean(&mut tank, terrain, 0.05);
        }
        assert!((tank.lean[1] - slope).abs() < 0.01);

        let soldier = unit_at(MAP_MIDDLE_X, MAP_MIDDLE_Z, UnitKind::Infantry);
        assert_eq!(lean_on(terrain, &soldier), [0.0; 2]);
        let mut flying = tank;
        flying.altitude = 50.0;
        assert_eq!(lean_on(terrain, &flying), [0.0; 2]);
        assert_eq!(
            lean_on(&Terrain::open_rock(), &tank),
            [0.0; 2],
            "flat ground"
        );
    }

    #[test]
    fn a_harvester_stopped_by_the_sand_or_full_on_it_gets_back_to_work_by_itself() {
        let cell = |n: f32| (n + 0.5) * CELL_SIDE;
        let terrain = &Terrain::open_rock()
            .with_ground(Ground::Sand, (100, 100), (8, 8))
            .with_spice((100, 100), (8, 8));
        // Sent to just past the field's edge.
        let mut by_the_edge = harvester_off_to(cell(99.0), cell(104.0), (0.0, 0.0), 1);
        by_the_edge.harvest = Harvest::Idle;
        by_the_edge.destination = (by_the_edge.x, by_the_edge.z);
        let mut full = harvester_off_to(cell(104.0), cell(104.0), (0.0, 0.0), 2);
        full.harvest = Harvest::Idle;
        full.destination = (full.x, full.z);
        full.load = HARVESTER_LOAD;
        let mut units = [by_the_edge, full];
        for _ in 0..200 {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.05);
            tend_harvesters(&mut units, terrain, &mut [0], 0.05);
        }
        assert!(units[0].load > 0.0, "{:?}", units[0]);
        assert_eq!(units[1].harvest, Harvest::Returning, "off to empty it");
    }

    #[test]
    fn a_harvester_seeks_the_nearest_spice_it_can_drive_onto() {
        let cell = |n: f32| (n + 0.5) * CELL_SIDE;
        let terrain = &Terrain::open_rock()
            .with_ground(Ground::Cliff, (100, 100), (1, 1))
            .with_spice((100, 100), (1, 1))
            .with_ground(Ground::Sand, (110, 100), (1, 1))
            .with_spice((110, 100), (1, 1));
        assert_eq!(
            sand_near(terrain, (cell(99.0), cell(100.0)), &Claims::none()),
            Some((cell(110.0), cell(100.0)))
        );
    }

    #[test]
    fn harvesters_sent_to_one_spot_share_out_the_field_and_all_harvest() {
        let cell = |n: f32| (n + 0.5) * CELL_SIDE;
        let terrain = &Terrain::open_rock()
            .with_ground(Ground::Sand, (100, 100), (8, 8))
            .with_spice((100, 100), (8, 8));
        let spot = (cell(104.0), cell(104.0));
        let mut units: Vec<Unit> = (0..3)
            .map(|n| harvester_off_to(cell(90.0), cell(100.0 + 4.0 * n as f32), spot, n + 1))
            .collect();
        let mut money = [0];
        let dt = 0.05;
        let mut spots = Vec::new();
        for _ in 0..(20.0 / dt) as usize {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), dt);
            tend_harvesters(&mut units, terrain, &mut money, dt);
            if spots.is_empty() && units.iter().all(|u| u.harvest == Harvest::Collecting) {
                spots = units.iter().map(|u| (u.x, u.z)).collect();
            }
        }
        assert_eq!(
            spots.len(),
            3,
            "{:?}",
            units.iter().map(|u| u.harvest).collect::<Vec<_>>()
        );
        for (n, a) in spots.iter().enumerate() {
            for b in &spots[n + 1..] {
                let apart = (a.0 - b.0).hypot(a.1 - b.1);
                assert!(
                    apart >= units[0].radius() * 2.0 - 1.0,
                    "each its own spot: {apart}"
                );
            }
        }
        assert!(units.iter().all(|u| u.load > 0.0), "all harvest");
    }

    /// The player's carryall, circling at its height here.
    fn carryall_at(x: f32, z: f32, id: u32) -> Unit {
        let mut carryall = unit_at(x, z, UnitKind::Aircraft);
        carryall.role = Role::Carryall;
        carryall.weapon = WeaponKind::Unarmed;
        carryall.altitude = CRUISE_ALTITUDE;
        carryall.id = id;
        carryall
    }

    /// The player's empty harvester here, on its way to the sand there.
    fn harvester_off_to(x: f32, z: f32, to: (f32, f32), id: u32) -> Unit {
        let mut harvester = unit_at(x, z, UnitKind::Vehicle);
        harvester.role = Role::Harvester;
        harvester.weapon = WeaponKind::Unarmed;
        harvester.id = id;
        harvester.harvest = Harvest::Seeking;
        (harvester.field, harvester.destination) = (to, to);
        harvester
    }

    /// Runs carryalls and harvesters for a while. Returns the ids of the harvesters that were
    /// carried meanwhile.
    fn fly(units: &mut Vec<Unit>, seconds: f32) -> Vec<u32> {
        const DT: f32 = 0.05;
        let mut carried = Vec::new();
        let mut lifted = Vec::new();
        for _ in 0..(seconds / DT) as usize {
            advance(units, open_ground(), &Relations::of_teams(&[0]), DT);
            tend_harvesters(units, open_ground(), &mut [0], DT);
            tend_carryalls(units, open_ground());
            carry(
                units,
                &mut carried,
                open_ground(),
                &Relations::of_teams(&[0]),
                DT,
            );
            for held in units.iter().filter(|u| u.theft.is_some()) {
                if !lifted.contains(&held.id) {
                    lifted.push(held.id);
                }
            }
        }
        lifted
    }

    #[test]
    fn a_carryall_takes_a_harvester_with_a_long_way_to_go_and_puts_it_down_there() {
        let to = (MAP_MIDDLE_X, 4525.0);
        let mut units = vec![
            carryall_at(MAP_MIDDLE_X + 226.3, 2715.0, 0),
            harvester_off_to(MAP_MIDDLE_X, 2715.0, to, 1),
        ];
        assert!(units[0].is_moving(), "with nothing to do it circles");
        let driving = (to.1 - 2715.0) / units[1].speed();
        let lifted = fly(&mut units, driving * 0.8);
        assert_eq!(lifted, [1]);
        let harvester = units[1];
        assert_eq!(harvester.theft, None, "it is put down");
        assert_eq!(harvester.harvest, Harvest::Collecting, "and harvests");
        let (x, z) = harvester.field;
        assert!((x - to.0).hypot(z - to.1) < 22.63, "there: {harvester:?}");
        assert_eq!(units[0].lift, None);
        assert!(units[0].is_moving(), "and the carryall circles again");
    }

    #[test]
    fn a_harvester_bound_for_ground_no_machine_can_stand_on_is_put_down_beside_it() {
        let to = (MAP_MIDDLE_X, 4525.0);
        let terrain = walled(&[(to.0, to.1, 90.51, 90.51)]);
        assert!(!terrain.can_walk(to.0, to.1));
        let mut units = vec![
            carryall_at(MAP_MIDDLE_X + 226.3, 2715.0, 0),
            harvester_off_to(MAP_MIDDLE_X, 2715.0, to, 1),
        ];
        let mut carried = Vec::new();
        let mut lifted = false;
        for _ in 0..(60.0 / 0.05) as usize {
            advance(&mut units, &terrain, &Relations::of_teams(&[0]), 0.05);
            tend_carryalls(&mut units, &terrain);
            carry(
                &mut units,
                &mut carried,
                &terrain,
                &Relations::of_teams(&[0]),
                0.05,
            );
            lifted |= units[1].theft.is_some();
        }
        assert!(lifted, "it was taken up");
        let harvester = units[1];
        assert_eq!(
            harvester.theft, None,
            "and not left hanging: {:?}",
            units[0]
        );
        assert!(terrain.can_walk(harvester.x, harvester.z));
        assert!((harvester.x - to.0).hypot(harvester.z - to.1) < 271.5);
        assert!(!units[0].carrying);
    }

    #[test]
    fn a_carryall_leaves_alone_a_harvester_with_only_a_short_way_to_go() {
        let to = (MAP_MIDDLE_X, 2715.0 + LIFT_WORTH * 0.8);
        let mut units = vec![
            carryall_at(MAP_MIDDLE_X + 135.8, 2715.0, 0),
            harvester_off_to(MAP_MIDDLE_X, 2715.0, to, 1),
        ];
        assert!(fly(&mut units, 10.0).is_empty());
        assert_eq!(
            units[1].harvest,
            Harvest::Collecting,
            "it got there by itself"
        );
    }

    #[test]
    fn carryalls_share_the_harvesters_out_and_one_sees_to_them_one_after_another() {
        let far = |x: f32| (x, 6336.0);
        let mut units = vec![
            carryall_at(MAP_MIDDLE_X, 2625.0, 0),
            carryall_at(MAP_MIDDLE_X + 905.1, 2625.0, 1),
            harvester_off_to(MAP_MIDDLE_X, 2715.0, far(0.0), 2),
            harvester_off_to(MAP_MIDDLE_X + 905.1, 2715.0, far(905.1), 3),
        ];
        fly(&mut units, 1.0);
        let fetching = |unit: &Unit| match unit.lift {
            Some(Lift::Fetch { harvester, .. }) => Some(harvester),
            _ => None,
        };
        assert_eq!(fetching(&units[0]), Some(2), "each the nearest");
        assert_eq!(fetching(&units[1]), Some(3));

        let mut units = vec![
            carryall_at(MAP_MIDDLE_X, 2625.0, 0),
            harvester_off_to(MAP_MIDDLE_X, 2715.0, far(0.0), 2),
            harvester_off_to(MAP_MIDDLE_X + 543.1, 2715.0, far(543.1), 3),
        ];
        let mut lifted = fly(&mut units, 60.0);
        lifted.sort();
        assert_eq!(lifted, [2, 3]);
    }

    #[test]
    fn a_carryall_can_be_selected_but_never_sent_anywhere() {
        let mut units = vec![carryall_at(MAP_MIDDLE_X, 2715.0, 0)];
        units[0].selected = true;
        let before = units[0].destination;
        order_move(
            &mut units,
            (MAP_MIDDLE_X + 452.5, 3168.0),
            open_ground(),
            &Relations::of_teams(&[0]),
        );
        assert!(units[0].is_selectable(0));
        assert_eq!(units[0].destination, before);
        assert!(!Role::Carryall.goes_where_told());
    }

    #[test]
    fn a_harvester_given_is_brought_from_past_the_edge_and_its_carryall_stays_or_leaves() {
        let mut refinery = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Building);
        refinery.role = Role::Refinery;
        refinery.weapon = WeaponKind::Unarmed;
        let mut units = vec![refinery];
        deliver_harvester(&mut units, open_ground(), (0, true), (3, 4));
        fly(&mut units, 60.0);
        assert!(
            units
                .iter()
                .any(|u| u.id == 3 && u.alive && open_ground().on_map(u.x, u.z)),
            "it stays, its owner's now"
        );
        let mut units = vec![refinery];
        deliver_harvester(&mut units, open_ground(), (0, false), (1, 2));
        let (carryall, harvester) = (units[1], units[2]);
        assert_eq!(carryall.role, Role::Carryall);
        assert!(
            !open_ground().on_map(carryall.x, carryall.z),
            "from past the edge"
        );
        assert_eq!(harvester.theft.map(|t| t.carrier), Some(1), "under it");
        let lifted = fly(&mut units, 60.0);
        assert_eq!(lifted, [2]);
        assert!(units.iter().all(|u| u.role != Role::Carryall), "gone again");
        let harvester = units.iter().find(|u| u.id == 2).unwrap();
        assert_eq!(harvester.theft, None);
        assert!(
            open_ground().on_map(harvester.x, harvester.z) && harvester.load > 0.0,
            "it is down and harvesting: {harvester:?}"
        );
    }

    #[test]
    fn a_carryall_brings_any_unit_a_script_asks_for_to_where_it_says_and_leaves() {
        let to = (MAP_MIDDLE_X + 300.0, 2715.0);
        let mut units = Vec::new();
        let what = (Role::OrKobra, Faction::Ordos);
        let drop = deliver_by_carryall(
            &mut units,
            open_ground(),
            what,
            (1, TeamColor::Red),
            (to, false),
            (1, 2),
        );
        assert!((drop.0 - to.0).hypot(drop.1 - to.1) < 100.0, "{drop:?}");
        assert_eq!(units[1].weapon, WeaponKind::Cannon, "armed as its kind is");
        fly(&mut units, 60.0);
        assert!(units.iter().all(|u| u.role != Role::Carryall), "gone again");
        let kobra = units.iter().find(|u| u.id == 2).unwrap();
        assert_eq!((kobra.owner, kobra.theft), (1, None));
        assert!(
            (kobra.x - drop.0).hypot(kobra.z - drop.1) < 50.0,
            "put down there"
        );
    }

    #[test]
    fn a_harvester_given_is_put_down_clear_of_the_buildings_in_front_of_its_refinery() {
        let mut refinery = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Building);
        refinery.role = Role::Refinery;
        refinery.weapon = WeaponKind::Unarmed;
        let (out_x, out_z) = refinery.facing.way_out();
        let front = (
            refinery.x + out_x * REFINERY_WAITS,
            refinery.z + out_z * REFINERY_WAITS,
        );
        let mut yard = new_building(open_ground(), front, Role::Mcv, (0, TeamColor::Blue), 7);
        switch_deployed(&mut yard);
        let mut units = vec![refinery, yard];
        deliver_harvester(&mut units, open_ground(), (0, true), (3, 4));
        let drop = units[2].destination;
        for building in &units[..2] {
            let plot = building.plot().unwrap();
            assert!(
                plot.distance_from(drop) > Role::Harvester.radius(),
                "{:?} at {drop:?}",
                building.role
            );
        }
    }

    #[test]
    fn the_maps_scenery_and_every_houses_frigate_are_props_as_the_rules_have_them() {
        let (role, house) = Role::named("HKINApartments").unwrap();
        assert!(matches!(role, Role::Prop(Prop::Scenery(_))));
        assert_eq!(role.plot_size(house), (3, 3));
        assert_eq!(
            role.max_health(Faction::Atreides),
            Role::Prop(Prop::HungFigure).max_health(Faction::Atreides),
            "a Health of 1000 in the rules, as the hanged figure's"
        );
        let (role, house) = Role::named("ATFactoryFrigate").unwrap();
        assert_eq!(
            (role, house),
            (Role::Prop(Prop::FactoryFrigate), Faction::Atreides)
        );
        assert_eq!(role.plot_size(house), (18, 8));
        assert_eq!(role.plot_size(Faction::Harkonnen), (18, 6));
        assert!(
            SCENERY
                .iter()
                .all(|kind| kind.health > 0.0 && kind.plot.0 > 0)
        );
    }

    #[test]
    fn a_missions_prisoners_guards_and_story_fremen_are_known_by_the_rules_names() {
        let role = |name: &str| Role::named(name).map(|(role, _)| role);
        assert_eq!(role("INMaleCiv"), Some(Role::Civilian(Gender::Male)));
        assert_eq!(role("INFemaleCiv"), Some(Role::Civilian(Gender::Female)));
        assert_eq!(role("HKGeneral"), Some(Role::HkGeneral));
        assert_eq!(role("StoryFRFremen"), Some(Role::FrFremen));
        assert_eq!(role("StoryFRADVFremen"), Some(Role::FrAdvFremen));
        assert_eq!(role("GUNIABTank"), Some(Role::GuNiabTank));
        assert_eq!(Role::Civilian(Gender::Male).weapon(), WeaponKind::Unarmed);
        // Freed, a prisoner is a Fremen whole, with nothing to do.
        let mut prisoner = unit_at(MAP_MIDDLE_X, 2715.0, UnitKind::Infantry);
        prisoner.role = Role::Civilian(Gender::Male);
        prisoner.health = 10.0;
        turn_into(&mut prisoner, Role::FrFremen);
        assert_eq!(
            (prisoner.role, prisoner.weapon),
            (Role::FrFremen, WeaponKind::Sniper)
        );
        assert_eq!(
            prisoner.health,
            Role::FrFremen.max_health(Faction::Atreides)
        );
    }

    #[test]
    fn the_rules_crates_hold_their_gifts() {
        let gift = |name: &str| CrateKind::named(name).map(CrateKind::gift);
        assert_eq!(gift("MoneyCrate"), Some(Gift::Money(2000)));
        assert_eq!(gift("SardaukarCrate"), Some(Gift::Unit(Role::ImSardaukar)));
        assert_eq!(
            gift("ADVSardaukarCrate"),
            Some(Gift::Unit(Role::ImSardaukar))
        );
        assert_eq!(
            gift("ContaminatorCrate"),
            Some(Gift::Unit(Role::TlContaminator))
        );
        assert_eq!(
            gift("ProjectorCrate"),
            Some(Gift::Unit(Role::IxInfiltrator))
        );
        assert_eq!(gift("LeechCrate"), Some(Gift::Unit(Role::TlLeech)));
    }

    #[test]
    fn a_crate_pays_whoever_reaches_it_on_the_ground() {
        let mut crates = vec![Crate {
            x: MAP_MIDDLE_X,
            z: 2715.0,
            kind: CrateKind::Money,
            gift: Gift::Money(500),
            left: 10.0,
        }];
        let mut money = [0, 0];
        let mut flier = carryall_at(MAP_MIDDLE_X, 2715.0, 0);
        flier.owner = 1;
        let far = unit_at(MAP_MIDDLE_X + 226.3, 2715.0, UnitKind::Infantry);
        assert!(open_crates(&[flier, far], &mut crates, &mut money, 1.0).is_empty());
        let near = unit_at(MAP_MIDDLE_X + 13.58, 2715.0, UnitKind::Vehicle);
        let opened = open_crates(&[near], &mut crates, &mut money, 1.0);
        assert_eq!(opened.len(), 1);
        assert_eq!((opened[0].0, opened[0].1.gift), (0, Gift::Money(500)));
        assert_eq!((money, crates.len()), ([500, 0], 0));

        let mut crates = vec![Crate {
            x: MAP_MIDDLE_X,
            z: 2715.0,
            kind: CrateKind::Money,
            gift: Gift::Money(500),
            left: 10.0,
        }];
        assert!(open_crates(&[far], &mut crates, &mut money, 9.0).is_empty());
        assert_eq!(crates.len(), 1);
        assert!(open_crates(&[far], &mut crates, &mut money, 1.5).is_empty());
        assert!(crates.is_empty(), "left too long, it is gone");
    }

    #[test]
    fn a_wall_runs_straight_turns_once_to_reach_aside_and_goes_round_what_is_in_the_way() {
        let open = |_: (i32, i32)| true;
        assert_eq!(
            wall_route((2, 5), (6, 5), open),
            Some(vec![(2, 5), (3, 5), (4, 5), (5, 5), (6, 5)])
        );
        assert_eq!(wall_route((2, 5), (2, 5), open), Some(vec![(2, 5)]));
        let bent = wall_route((0, 0), (3, 2), open).unwrap();
        assert_eq!(bent.len(), 6, "as short as it can be");
        let turns = bent
            .windows(3)
            .filter(|w| (w[1].0 - w[0].0, w[1].1 - w[0].1) != (w[2].0 - w[1].0, w[2].1 - w[1].1))
            .count();
        assert_eq!(turns, 1, "turning once: {bent:?}");
        // A block in the way of the straight line: round it, as straight as it can.
        let blocked = |(u, v): (i32, i32)| !(u == 4 && (4..=6).contains(&v));
        let round = wall_route((2, 5), (6, 5), blocked).unwrap();
        assert!(round.iter().all(|&cell| blocked(cell)));
        assert_eq!(round.len(), 9, "{round:?}");
        assert!(
            round
                .windows(2)
                .all(|w| (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs() == 1)
        );
        // Walled in all round: no way.
        let shut = |(u, v): (i32, i32)| (u, v) == (0, 0) || (u - 10).abs() + (v - 10).abs() < 3;
        assert_eq!(wall_route((0, 0), (10, 10), shut), None);
        assert_eq!(wall_route((0, 0), (10, 10), |c| c != (10, 10)), None);
    }

    #[test]
    fn each_square_of_wall_takes_the_piece_for_how_it_joins_turned_onto_its_neighbours() {
        let [e, s, w, n] = [0, 1, 2, 3];
        let joins = |sides: &[usize]| std::array::from_fn(|i| sides.contains(&i));
        assert_eq!(WallPiece::of(joins(&[])), (WallPiece::Single, 0));
        assert_eq!(WallPiece::of(joins(&[e])), (WallPiece::End, 0));
        assert_eq!(WallPiece::of(joins(&[n])), (WallPiece::End, 3));
        assert_eq!(WallPiece::of(joins(&[e, w])), (WallPiece::Middle, 0));
        assert_eq!(WallPiece::of(joins(&[s, n])), (WallPiece::Middle, 1));
        assert_eq!(WallPiece::of(joins(&[e, s])), (WallPiece::Corner, 0));
        assert_eq!(WallPiece::of(joins(&[w, n])), (WallPiece::Corner, 2));
        assert_eq!(WallPiece::of(joins(&[n, e])), (WallPiece::Corner, 3));
        assert_eq!(WallPiece::of(joins(&[e, s, w])), (WallPiece::TJoin, 0));
        assert_eq!(WallPiece::of(joins(&[s, w, n])), (WallPiece::TJoin, 1));
        assert_eq!(WallPiece::of(joins(&[e, s, w, n])), (WallPiece::Cross, 0));

        // Walls in a plus, and one of another owner's beside it that does not join.
        let wall_at = |(u, v): (i32, i32), owner: usize| {
            let mut wall = Unit::for_test(
                (u as f32 + 0.5) * CELL_SIDE,
                (v as f32 + 0.5) * CELL_SIDE,
                UnitKind::Building,
            );
            wall.role = Role::Wall;
            wall.owner = owner;
            wall
        };
        let mut walls: Vec<Unit> = [(10, 10), (11, 10), (9, 10), (10, 11), (10, 9)]
            .iter()
            .map(|&at| wall_at(at, 0))
            .collect();
        walls.push(wall_at((12, 10), 1));
        join_walls(&mut walls);
        assert_eq!(WallPiece::of(walls[0].wall_joins).0, WallPiece::Cross);
        assert_eq!(WallPiece::of(walls[1].wall_joins), (WallPiece::End, 2));
        assert_eq!(WallPiece::of(walls[3].wall_joins), (WallPiece::End, 3));
        assert_eq!(WallPiece::of(walls[5].wall_joins).0, WallPiece::Single);
        walls[0].alive = false;
        join_walls(&mut walls);
        assert_eq!(WallPiece::of(walls[1].wall_joins).0, WallPiece::Single);
    }

    #[test]
    fn a_maps_props_are_known_by_the_rules_names_and_are_attacked_only_when_ordered() {
        assert_eq!(
            Role::named("INBarrel1"),
            Some((Role::Prop(Prop::Barrel), Faction::Harkonnen))
        );
        assert_eq!(
            Role::named("HKFactoryFrigate"),
            Some((Role::Prop(Prop::FactoryFrigate), Faction::Harkonnen))
        );
        assert!(Prop::Barrel.blows_up() && !Prop::BuggyWreck.blows_up());
        assert!(!Prop::FactoryFrigate.is_incidental(), "its house's");
        assert_eq!(
            Role::Prop(Prop::FactoryFrigate).plot_size(Faction::Harkonnen),
            (18, 6)
        );
        let teams = [0, 1];
        let mut rifle = Unit::for_test(0.0, 0.0, UnitKind::Infantry);
        rifle.role = Role::AtInfantry;
        rifle.weapon = WeaponKind::Pistol;
        let mut barrel = Unit::for_test(30.0, 0.0, UnitKind::Building);
        barrel.role = Role::Prop(Prop::Barrel);
        barrel.owner = NEUTRAL;
        assert!(
            rifle.can_attack_when_told(&barrel, &Relations::of_teams(&teams)),
            "when ordered to"
        );
        assert!(
            !rifle.can_attack(&barrel, &Relations::of_teams(&teams)),
            "but not of its own accord"
        );
        assert!(
            !are_enemies(&Relations::of_teams(&teams), rifle.owner, barrel.owner),
            "nobody's enemy"
        );
        assert!(!barrel.role.counts_for_losing());
    }

    #[test]
    fn the_rules_other_kinds_are_known_by_their_names_with_the_rules_values() {
        let role = |name: &str| Role::named(name).unwrap().0;
        let yak = role("INYak");
        assert_eq!(yak.name(), "Yak");
        assert_eq!(yak.kind(), UnitKind::Vehicle);
        assert!(yak.is_incidental() && !yak.counts_for_losing());
        assert_eq!(yak.max_health(Faction::Atreides), 500.0);
        assert_eq!(yak.speed(Faction::Harkonnen), 2.0 * UPDATES_PER_SECOND);
        assert_eq!(yak.armour(), Armour::Medium);
        assert_eq!(yak.weapon(), WeaponKind::Unarmed);
        assert_eq!(role("INYakHauder").name(), "Yak Hauler");

        let sonic = role("ATSonicTank");
        assert_eq!(Role::named("ATSonicTank").unwrap().1, Faction::Atreides);
        assert!(sonic.crushes() && !sonic.is_incidental() && sonic.counts_for_losing());
        assert!(!sonic.counts_for_losing_in_campaign());
        let turret = role("ATRocketTurret");
        assert!(turret.counts_for_losing() && turret.counts_for_losing_in_campaign());
        assert!(!role("GUNIAP").counts_for_losing() && !role("FakeHarvester").counts_for_losing());
        assert_eq!(sonic.max_health(Faction::Atreides), 2000.0);
        assert_eq!(role("ORAATrooper").kind(), UnitKind::Infantry);
        assert_eq!(role("GUNIAP").kind(), UnitKind::Aircraft);
        assert_eq!(role("TLTurret").kind(), UnitKind::Tower);
        assert_eq!(role("TLTurret").weapon(), WeaponKind::TowerGun);
        assert_eq!(role("ATMilitia").weapon(), WeaponKind::Bullet);

        let refinery = role("IXRefinery");
        assert_eq!(refinery.kind(), UnitKind::Building);
        assert_eq!(refinery.plot_size(Faction::Harkonnen), (11, 10));
        assert!(!refinery.is_incidental(), "the Ix's");
        assert_eq!(role("INTLWindtrap").roof_height(Faction::Harkonnen), 70.0);
        assert_eq!(
            role("INFRBiker").max_health(Faction::Atreides),
            1500.0,
            "none in the rules"
        );
        assert_eq!(
            Role::named("INMaleCiv").unwrap().0,
            Role::Civilian(Gender::Male)
        );
    }

    #[test]
    fn each_kind_throws_the_debris_its_houses_rules_give() {
        use Faction::*;
        assert_eq!(Role::AtTrike.explosion(Atreides), Some(Explosion::Small));
        assert_eq!(Role::OrDustScout.explosion(Ordos), Some(Explosion::Small));
        assert_eq!(Role::Factory.explosion(Harkonnen), Some(Explosion::Big));
        assert_eq!(Role::AtOrni.explosion(Atreides), Some(Explosion::Aerial));
        assert_eq!(Role::AtTrike.debris(Atreides), Some(Debris::Small));
        assert_eq!(Role::Windtrap.debris(Atreides), Some(Debris::Small));
        assert_eq!(Role::Windtrap.debris(Harkonnen), Some(Debris::Medium));
        assert_eq!(
            Role::Harvester.debris(Ordos),
            Some(Debris::Large),
            "one for all"
        );
        assert_eq!(Role::Mcv.debris(Harkonnen), Some(Debris::Large));
        assert_eq!(Role::HkFlame.debris(Harkonnen), None);
        assert_eq!(Role::AtInfantry.debris(Atreides), None);
        for (name, _) in DEBRIS {
            assert!(Role::named(name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_scripts_building_stands_round_its_point_in_the_gap_its_walls_leave() {
        // Alazor Steppe's camp: walls to square -3 and from 3, the lightning gate, five squares
        // across, at 0 between them, and the hall, five by four, likewise.
        let terrain = Terrain::blank(64, 64);
        let mut units = Vec::new();
        let side = (NEUTRAL, TeamColor::Yellow);
        for (name, facing, plot) in [
            ("HLINLighGate", 0, (28, 20, 5, 1)),
            ("HKINTrafford", 2, (28, 18, 5, 4)),
        ] {
            let thing = Role::named(name).unwrap();
            let facing = (false, Some(Facing::numbered(facing)), Anchor::Middle);
            put(
                &mut units,
                &terrain,
                grid_to_world(30.5, 20.5),
                thing,
                side,
                facing,
                0,
            )
            .unwrap();
            let at = units.last().unwrap().plot().unwrap();
            assert_eq!((at.u, at.v, at.cols, at.rows), plot, "{name}");
        }
    }

    #[test]
    fn a_maps_building_that_would_reach_past_the_maps_edge_stands_in_from_it() {
        // A refinery, 11 squares across from square 55 on a map 64 squares wide, stands on the
        // last 11 instead.
        let terrain = Terrain::blank(64, 112);
        let mut units = Vec::new();
        let side = (0, TeamColor::Blue);
        let refinery = (Role::Refinery, Faction::Atreides);
        let facing = (false, Some(Facing::numbered(2)), Anchor::Corner);
        let at = grid_to_world(55.4, 100.5);
        put(&mut units, &terrain, at, refinery, side, facing, 0).unwrap();
        let plot = units[0].plot().unwrap();
        assert_eq!((plot.u, plot.v, plot.cols, plot.rows), (53, 100, 11, 7));
    }

    #[test]
    fn units_see_and_fire_as_far_as_the_rules_viewrange_and_bullets_maxrange_say() {
        // Each with its weapon as made, and the tiles its rules give.
        let fire = [
            (Role::HkBuzzsaw, 7.0),
            (Role::ImSardaukar, 9.0),
            (Role::TlContaminator, 1.0),
            (Role::FrAdvFremen, 5.0),
            (Role::GuMaker, 9.0),
            (Role::AtTrike, 7.0),
            (Role::AtMongoose, 10.0),
            (Role::HkInkVine, 20.0),
            (Role::AtSniper, 12.0),
            (Role::HkLightInf, 5.0),
            (Role::HkTrooper, 8.0),
            (Role::OrApc, 10.0),
            (Role::AtOrni, 12.0),
            (Role::AtAdp, 15.0),
        ];
        for (role, tiles) in fire {
            let mut unit = Unit::for_test(0.0, 0.0, role.kind());
            (unit.role, unit.weapon) = (role, role.weapon());
            assert_eq!(unit.range() / CELL_SIDE, tiles, "{role:?}");
        }
        let mut yard = Unit::for_test(0.0, 0.0, UnitKind::Vehicle);
        yard.role = Role::Mcv;
        assert_eq!(yard.sight() / CELL_SIDE, 12.0, "an MCV");
        yard.deployed = true;
        assert_eq!(yard.sight() / CELL_SIDE, 10.0, "a construction yard");
    }

    #[test]
    fn the_guilds_flying_niap_circles_as_an_air_drone_and_fires_its_rockets() {
        let (niap, _) = Role::named("GUNIAP").unwrap();
        assert!(niap.never_stops(), "the rules' Circles");
        assert!(Role::AtAdp.never_stops());
        assert!(!Role::AtOrni.never_stops());
        let mut unit = Unit::for_test(0.0, 0.0, UnitKind::Aircraft);
        (unit.role, unit.weapon) = (niap, niap.weapon());
        assert_eq!(unit.weapon, WeaponKind::Missile);
        assert_eq!(unit.range() / CELL_SIDE, 7.0, "GuildRocket_B's MaxRange");
    }

    #[test]
    fn every_unit_collides_as_wide_as_its_rules_size_in_tiles() {
        let sized = [
            ("ATInfantry", 1.0),
            ("HKAssault", 2.0),
            ("ATOrni", 2.0),
            ("Harvester", 3.0),
            ("ORKobra", 3.0),
            ("HKADVCarryall", 3.0),
            ("IXProjector", 3.0),
            ("StuntATADVCarryall", 3.0),
            ("FakeHarvester", 3.0),
            ("ORDeviator", 2.0),
        ];
        for (name, size) in sized {
            let (role, _) = Role::named(name).unwrap();
            assert_eq!(role.radius() * 2.0 / CELL_SIDE, size, "{name}");
        }
    }

    #[test]
    fn the_deviator_carries_its_gas() {
        let (deviator, _) = Role::named("ORDeviator").unwrap();
        assert_eq!(deviator.weapon(), WeaponKind::Deviate);
    }

    #[test]
    fn facing_numbers_go_round_from_out_along_z_to_x_as_the_tutorial_and_first_mission_have_them() {
        // The tutorial's yard and windtraps face 0 and its refinery 2; the first mission's yard
        // faces 1, out of its walls' open side along +x.
        let ways = (0..4).map(|number| {
            let (x, z) = Facing::numbered(number).way_out();
            (x.round() as i32, z.round() as i32)
        });
        assert_eq!(ways.collect::<Vec<_>>(), [(0, 1), (1, 0), (0, -1), (-1, 0)]);
    }

    #[test]
    fn a_scripted_building_stands_from_its_point_as_the_original_and_faces_its_way() {
        // The Atreides' first construction yard: at its base's point, facing the way out along
        // +x, its fourth row from the back on the point, as the original's stands.
        let terrain = Terrain::open();
        let at = grid_to_world(40.5, 40.5);
        let mut units = Vec::new();
        let side = (0, TeamColor::Blue);
        let yard = (Role::Mcv, Faction::Atreides);
        put(
            &mut units,
            &terrain,
            at,
            yard,
            side,
            (true, Some(Facing::numbered(1)), Anchor::Yard),
            0,
        )
        .unwrap();
        let plot = units[0].plot().unwrap();
        assert_eq!(units[0].facing, Facing::RightBottom);
        assert_eq!(
            (plot.u, plot.v, plot.cols, plot.rows),
            (37, 38, 7, 5),
            "three rows behind its point, four ahead"
        );
        let (x, z) = Facing::RightBottom.way_out();
        assert!(
            (x - 1.0).abs() < 1e-6 && z.abs() < 1e-6,
            "its pad towards the walls' far side"
        );
        // The factory frigate of its map's compound, at square 87 by 7 facing out along -z, runs
        // along the compound to square 104 and ahead from there.
        let at = grid_to_world(87.5, 7.5);
        let frigate = (Role::Prop(Prop::FactoryFrigate), Faction::Harkonnen);
        let facing = (false, Some(Facing::numbered(2)), Anchor::Corner);
        put(&mut units, &terrain, at, frigate, side, facing, 1).unwrap();
        let plot = units[1].plot().unwrap();
        assert_eq!((plot.u, plot.v, plot.cols, plot.rows), (87, 7, 18, 6));
        // Facing any other way, a map's object still starts at its square: the Heighliner's
        // frigate at 5 by 66 facing 0 fills its bay from there, not from 12 squares off the map.
        for (number, cols, rows) in [(0, 18, 6), (1, 6, 18), (3, 6, 18)] {
            let at = grid_to_world(5.5, 66.5);
            let facing = (false, Some(Facing::numbered(number)), Anchor::Corner);
            put(&mut units, &terrain, at, frigate, side, facing, 2).unwrap();
            let plot = units.last().unwrap().plot().unwrap();
            assert_eq!(
                (plot.u, plot.v, plot.cols, plot.rows),
                (5, 66, cols, rows),
                "facing {number}"
            );
        }
    }

    #[test]
    fn the_frigate_flies_in_from_the_nearest_edge_lands_on_the_deck_lets_out_its_cargo_and_leaves()
    {
        let terrain = open_ground();
        let mut starport = unit_at(MAP_MIDDLE_X, 400.0, UnitKind::Building);
        starport.role = Role::Starport;
        let cargo = vec![Role::AtTrike, Role::AtMongoose];
        let mut frigate = Frigate::bound_for(&starport, cargo, terrain);
        assert!(frigate.at[2] < 0.0, "off the map's near edge, the nearest");
        assert_eq!(frigate.at[1], FRIGATE_ALTITUDE);
        let mut seconds = 0.0;
        let dt = 0.04;
        while frigate.flight != Flight::Down {
            assert!(frigate.fly(dt));
            seconds += dt;
            assert!(seconds < 60.0, "{:?}", frigate.flight);
        }
        assert!(
            (seconds - frigate_reckoning(&starport, terrain)).abs() < 0.5,
            "down when it reckoned: {seconds}"
        );
        let deck_heading = starport.facing.turn() + FRAC_PI_2;
        assert_eq!(frigate.heading, deck_heading, "facing the starport's way");
        assert!((frigate.at[0] - starport.x).abs() < CELL_SIDE);
        let ground = terrain.height_at(frigate.at[0], frigate.at[2]);
        assert_eq!(frigate.at[1], ground + STARPORT_DECK_HEIGHT + FRIGATE_LEGS);

        // One out each second, then it takes off and goes back off the map.
        let mut out = Vec::new();
        for _ in 0..(3.0 / dt) as usize {
            assert!(frigate.fly(dt));
            out.extend(frigate.release());
        }
        assert_eq!(out, [Role::AtTrike, Role::AtMongoose]);
        assert_ne!(frigate.flight, Flight::Down, "off again with nothing left");
        let mut gone = false;
        for _ in 0..(60.0 / dt) as usize {
            if !frigate.fly(dt) {
                gone = true;
                break;
            }
        }
        assert!(gone, "flown off the map");
    }

    /// How long a frigate setting out for this starport reckons it takes to be down.
    fn frigate_reckoning(starport: &Unit, terrain: &Terrain) -> f32 {
        Frigate::bound_for(starport, Vec::new(), terrain).seconds_to_land()
    }

    #[test]
    fn a_frigate_whose_starport_is_gone_turns_back_with_its_cargo() {
        let terrain = open_ground();
        let mut starport = unit_at(MAP_MIDDLE_X, 400.0, UnitKind::Building);
        starport.role = Role::Starport;
        let mut frigate = Frigate::bound_for(&starport, vec![Role::AtTrike], terrain);
        frigate.fly(0.5);
        assert_eq!(frigate.turn_back(), [Role::AtTrike]);
        assert!(frigate.cargo.is_empty());
        assert_ne!(frigate.flight, Flight::Coming);
    }

    #[test]
    fn the_rules_names_of_the_atreides_first_mission_are_our_roles() {
        use Faction::{Atreides, Harkonnen};
        let cases = [
            ("ATConYard", Role::Mcv, Atreides),
            ("ATSmWindtrap", Role::Windtrap, Atreides),
            ("ATOutpost", Role::Outpost, Atreides),
            ("ATBarracks", Role::Barracks, Atreides),
            ("ATWall", Role::Wall, Atreides),
            ("ATPillbox", Role::AtPillbox, Atreides),
            ("ATRocketTurret", Role::AtRocketTurret, Atreides),
            ("ATMongoose", Role::AtMongoose, Atreides),
            ("ATSniper", Role::AtSniper, Atreides),
            ("ATKindjal", Role::AtKindjal, Atreides),
            ("ATTrike", Role::AtTrike, Atreides),
            ("MCV", Role::Mcv, Atreides),
            ("HKPalace", Role::Palace(Harkonnen), Harkonnen),
            ("HKOutpost", Role::Outpost, Harkonnen),
            ("HKHanger", Role::Hanger, Harkonnen),
            ("HKSmWindtrap", Role::Windtrap, Harkonnen),
            ("HKFlameTurret", Role::HkFlameTurret, Harkonnen),
            ("HKLightInf", Role::HkLightInf, Harkonnen),
            ("HKTrooper", Role::HkTrooper, Harkonnen),
            ("HKBuzzsaw", Role::HkBuzzsaw, Harkonnen),
            ("HKEngineer", Role::Engineer, Harkonnen),
        ];
        for (name, role, house) in cases {
            assert_eq!(Role::named(name), Some((role, house)), "{name}");
        }
    }
    /// A tank of this owner standing on the open sand at a square.
    fn tank_on(u: f32, v: f32, owner: usize, id: u32) -> Unit {
        let mut tank = Unit::for_test(
            (u + 0.5) * CELL_SIDE,
            (v + 0.5) * CELL_SIDE,
            UnitKind::Vehicle,
        );
        turn_into(&mut tank, Role::HkAssault);
        tank.owner = owner;
        tank.id = id;
        tank
    }

    /// A surface worm up and about at a square, with this many updates of life left.
    fn worm_at(u: f32, v: f32, life: u32) -> Worms {
        let mut worms = Worms::new(7);
        worms.surface.push(SurfaceWorm {
            body: None,
            x: (u + 0.5) * CELL_SIDE,
            z: (v + 0.5) * CELL_SIDE,
            heading: 0.0,
            health: SURFACE_WORM_HEALTH,
            doing: WormDoing::Roaming,
            since: 0.0,
            life,
            goal: None,
            reload: 0,
        });
        worms
    }

    #[test]
    fn tasty_kinds_draw_worms_as_the_rules_say_and_the_rest_not_at_all() {
        let tank = tank_on(0.0, 0.0, 1, 1);
        assert_eq!(tank.worm_attraction(), Some(7));
        let mut harvester = tank;
        turn_into(&mut harvester, Role::Harvester);
        assert_eq!(
            harvester.worm_attraction(),
            Some(2),
            "the rules' bare Harvester"
        );
        let mut mcv = tank;
        turn_into(&mut mcv, Role::Mcv);
        assert_eq!(mcv.worm_attraction(), Some(1));
        let mut moving = tank;
        moving.destination = (moving.x + 500.0, moving.z);
        assert_eq!(moving.worm_pull(), Some(14), "twice as much while it moves");
        let mut tower = tank;
        turn_into(&mut tower, Role::AtPillbox);
        assert_eq!(tower.worm_attraction(), None);
    }

    #[test]
    fn a_surface_worm_goes_after_a_tank_on_the_sand_and_eats_it() {
        let terrain = &Terrain::open();
        let mut worms = worm_at(100.0, 100.0, 5000);
        let mut units = [tank_on(120.0, 100.0, 0, 1)];
        let mut eaten = false;
        for _ in 0..2000 {
            let news = worms.advance(&mut units, terrain, 0.04);
            eaten |= news.contains(&WormNews::Ate(0, (units[0].x, units[0].z)));
            if !units[0].alive {
                break;
            }
        }
        assert!(!units[0].alive, "{:?}", worms.surface);
        assert!(eaten, "the player hears of it");
        assert!(worms.surface[0].x > 110.0 * CELL_SIDE, "it came for it");
    }

    #[test]
    fn a_surface_worm_leaves_alone_what_is_on_rock_flies_or_is_of_an_owner_it_shuns() {
        let terrain = &Terrain::open().with_ground(Ground::Rock, (110, 90), (4, 4));
        let mut on_rock = tank_on(111.0, 91.0, 0, 1);
        on_rock.destination = (on_rock.x, on_rock.z);
        let mut flying = tank_on(100.0, 103.0, 0, 2);
        turn_into(&mut flying, Role::AtOrni);
        let shunned = tank_on(103.0, 100.0, 2, 3);
        let mut worms = worm_at(100.0, 100.0, 5000);
        worms.attract(2, false);
        let mut units = [on_rock, flying, shunned];
        for _ in 0..500 {
            worms.advance(&mut units, terrain, 0.04);
        }
        assert!(units.iter().all(|u| u.alive), "{units:?}");
        assert!(units.iter().all(|u| u.health == u.max_health()));
    }

    #[test]
    fn a_surface_worm_goes_down_at_the_end_of_its_life_or_hurt_enough() {
        let terrain = &Terrain::open();
        let mut worms = worm_at(100.0, 100.0, 10);
        worms.advance(&mut [], terrain, 0.5);
        assert_eq!(worms.surface[0].doing, WormDoing::Sinking);
        assert!(worms.signs.iter().any(|s| s.sign == 0), "with its sign");
        worms.advance(&mut [], terrain, SINKING_SECONDS + 0.1);
        assert!(worms.surface.is_empty());
        let mut worms = worm_at(100.0, 100.0, 5000);
        worms.surface[0].health = SURFACE_WORM_HEALTH * 0.2;
        worms.advance(&mut [], terrain, 0.04);
        assert_eq!(worms.surface[0].doing, WormDoing::Sinking);
    }

    #[test]
    fn worms_only_come_once_the_rules_wait_is_over_and_surface_on_sand() {
        let terrain = &Terrain::open();
        let mut worms = Worms::new(3);
        worms.random = 1;
        for _ in 0..(WORMS_FROM_UPDATE - 1) {
            worms.advance(&mut [], terrain, 1.0 / UPDATES_PER_SECOND);
        }
        assert!(worms.surface.is_empty() && worms.rising.is_none());
        let mut news = Vec::new();
        worms.surface_one(terrain, &mut news);
        assert_eq!(worms.surface.len(), 1);
        assert!(matches!(news[..], [WormNews::Sign(_)]), "wormsign");
        let (least, most) = SURFACE_WORM_LIFE;
        assert!((least..most).contains(&worms.surface[0].life));
        worms.surface_one(terrain, &mut news);
        assert_eq!(worms.surface.len(), MOST_SURFACE_WORMS, "one at a time");
        let rock = &Terrain::open_rock();
        let mut worms = Worms::new(3);
        worms.surface_one(rock, &mut Vec::new());
        assert!(worms.surface.is_empty(), "none out of rock");
    }

    #[test]
    fn a_worm_from_below_swallows_the_square_it_takes_and_only_the_big_one_shows() {
        let terrain = &Terrain::open();
        let at = (100.5 * CELL_SIDE, 100.5 * CELL_SIDE);
        let mut units = [tank_on(105.0, 105.0, 0, 1), tank_on(107.0, 100.0, 0, 2)];
        let mut worms = Worms::new(1);
        let mut news = Vec::new();
        worms.strike(&mut units, terrain, at, &mut news);
        assert!(units[0].caught.is_some(), "within half its twelve squares");
        assert!(units[0].alive, "held, not yet swallowed");
        assert!(units[1].caught.is_none() && units[1].alive, "past them");
        assert!(worms.rising.is_some());
        assert!(worms.signs.iter().any(|s| s.sign == 3));
        assert!(news.contains(&WormNews::Sign(at)));
        let stood = units[0].y;
        let update = 1.0 / UPDATES_PER_SECOND;
        for _ in 1..SWALLOWS_AT_UPDATE {
            worms.advance(&mut units, terrain, update);
        }
        assert!(units[0].alive, "till its mouth closes");
        assert!(units[0].y < stood - 25.0, "sinking: {}", units[0].y);
        // What wanders into its square meanwhile goes with it.
        units[1].x = 104.0 * CELL_SIDE;
        let news = worms.advance(&mut units, terrain, update);
        assert!(units.iter().all(|u| !u.alive && u.wound == Wound::Eaten));
        assert!(news.contains(&WormNews::Ate(0, (units[0].x, units[0].z))));
        let cramped = &Terrain::open().with_ground(Ground::Rock, (104, 90), (10, 20));
        let mut units = [tank_on(102.0, 100.0, 0, 1)];
        let mut worms = Worms::new(1);
        worms.strike(&mut units, cramped, at, &mut Vec::new());
        assert!(units[0].caught.is_some(), "the small one catches");
        assert!(worms.rising.is_none() && worms.signs.is_empty(), "unseen");
        for _ in 0..SWALLOWS_AT_UPDATE {
            worms.advance(&mut units, cramped, update);
        }
        assert!(!units[0].alive, "and swallows as long after");
    }

    #[test]
    fn what_a_worm_from_below_caught_neither_moves_nor_fires_nor_is_fired_on() {
        let terrain = &Terrain::open();
        let mut units = [tank_on(100.0, 100.0, 0, 1), tank_on(104.0, 100.0, 1, 2)];
        let mut worms = Worms::new(1);
        let at = (units[0].x, units[0].z);
        worms.strike(&mut units[..1], terrain, at, &mut Vec::new());
        units[0].selected = true;
        order_move(
            &mut units,
            (at.0 + 800.0, at.1),
            terrain,
            &Relations::of_teams(&[0, 1]),
        );
        for _ in 0..20 {
            advance(&mut units, terrain, &Relations::of_teams(&[0, 1]), 0.04);
        }
        assert_eq!((units[0].x, units[0].z), at, "it stays put");
        assert!(
            !units[1].can_attack(&units[0], &Relations::of_teams(&[0, 1])),
            "nobody fires on it"
        );
        assert!(
            !units[0].can_attack(&units[1], &Relations::of_teams(&[0, 1]))
                || units[0].caught.is_some()
        );
    }

    #[test]
    fn a_surface_worm_swallows_whole_what_it_goes_over() {
        let terrain = &Terrain::open();
        let mut worms = worm_at(100.0, 100.0, 5000);
        worms.surface[0].goal = Some((110.5 * CELL_SIDE, 100.5 * CELL_SIDE));
        worms.surface[0].reload = WORM_BITE_RELOAD;
        let mut tank = tank_on(102.0, 100.0, 0, 1);
        tank.owner = 1;
        let mut units = [tank];
        let news = worms.advance(&mut units, terrain, 1.0 / UPDATES_PER_SECOND);
        assert!(!units[0].alive, "within its half and the tank's, unbitten");
        assert_eq!(units[0].wound, Wound::Eaten, "whole");
        assert!(news.contains(&WormNews::Ate(1, (units[0].x, units[0].z))));
    }

    #[test]
    fn a_worm_from_below_comes_only_for_what_draws_it_hard_enough() {
        let terrain = &Terrain::open();
        let mut still = [tank_on(100.0, 100.0, 0, 1)];
        let mut worms = Worms::new(1);
        worms.call_up(&mut still, terrain, &mut Vec::new());
        assert!(still[0].alive, "seven is not enough");
        let mut moving = still;
        moving[0].destination = (moving[0].x + 500.0, moving[0].z);
        worms.call_up(&mut moving, terrain, &mut Vec::new());
        assert!(moving[0].caught.is_some(), "fourteen moving is");
    }

    /// A NIAB tank of the player's, selected, on open ground.
    fn niab_at(x: f32, z: f32) -> Unit {
        let mut tank = Unit::for_test(x, z, UnitKind::Vehicle);
        turn_into(&mut tank, Role::GuNiabTank);
        tank.selected = true;
        tank
    }

    #[test]
    fn a_niab_tank_with_its_portal_open_goes_through_it_to_where_it_is_sent_then_sleeps() {
        let terrain = &Terrain::open();
        let mut units = [niab_at(1000.0, 1000.0)];
        assert_eq!(units[0].weapon, WeaponKind::Bullet);
        assert!(!toggle_deploy(&mut units.to_vec(), terrain));
        start_deploying(&mut units[0]);
        assert!(units[0].deployed);
        assert_eq!(units[0].weapon, WeaponKind::Unarmed, "its gun is off");
        let far = (4000.0, 3000.0);
        order_move(&mut units, far, terrain, &Relations::of_teams(&[0]));
        assert!(matches!(units[0].teleport, Teleport::Leaving { .. }));
        advance(
            &mut units,
            terrain,
            &Relations::of_teams(&[0]),
            PORTAL_IN_SECONDS / 2.0,
        );
        assert_eq!((units[0].x, units[0].z), (1000.0, 1000.0), "still going in");
        advance(
            &mut units,
            terrain,
            &Relations::of_teams(&[0]),
            PORTAL_IN_SECONDS / 2.0 + 0.01,
        );
        assert_eq!((units[0].x, units[0].z), far, "there at once");
        assert!(matches!(units[0].teleport, Teleport::Arriving(_)));
        assert!(units[0].deployed, "coming out of its portal");
        advance(
            &mut units,
            terrain,
            &Relations::of_teams(&[0]),
            PORTAL_OUT_SECONDS,
        );
        assert!(matches!(units[0].teleport, Teleport::Asleep(_)));
        assert!(!units[0].deployed, "out, its portal is shut");
        assert_eq!(units[0].weapon, WeaponKind::Bullet, "and its gun back on");
        // Asleep, it opens no portal.
        let mut all = units.to_vec();
        toggle_deploy(&mut all, terrain);
        assert!(!all[0].deployed);
        for _ in 0..3 {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.1);
        }
        assert_eq!((units[0].x, units[0].z), far);
        assert!(
            matches!(units[0].teleport, Teleport::Asleep(_)),
            "93 updates in all"
        );
        for _ in 0..37 {
            advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.1);
        }
        assert_eq!(units[0].teleport, Teleport::Ready);
        start_deploying(&mut units[0]);
        order_move(
            &mut units,
            (1000.0, 1000.0),
            terrain,
            &Relations::of_teams(&[0]),
        );
        assert!(
            matches!(units[0].teleport, Teleport::Leaving { .. }),
            "ready again"
        );
    }

    #[test]
    fn a_niab_tank_with_its_portal_shut_drives_and_one_sent_nowhere_it_can_stand_stays() {
        let terrain = &Terrain::open().with_ground(Ground::Cliff, (100, 100), (4, 4));
        let mut units = [niab_at(1000.0, 1000.0)];
        order_move(
            &mut units,
            (2000.0, 1000.0),
            terrain,
            &Relations::of_teams(&[0]),
        );
        assert_eq!(units[0].teleport, Teleport::Ready);
        assert!(units[0].is_moving());
        let mut units = [niab_at(1000.0, 1000.0)];
        start_deploying(&mut units[0]);
        let cliff = (101.5 * CELL_SIDE, 101.5 * CELL_SIDE);
        order_move(&mut units, cliff, terrain, &Relations::of_teams(&[0]));
        advance(
            &mut units,
            terrain,
            &Relations::of_teams(&[0]),
            PORTAL_IN_SECONDS + 0.01,
        );
        assert_eq!((units[0].x, units[0].z), (1000.0, 1000.0));
    }

    /// A projector of the player's at the middle of open ground, deployed there facing +z,
    /// and an enemy tank of blue beside it.
    fn projector_and_tank() -> Vec<Unit> {
        let terrain = open_ground();
        let mut projector = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Vehicle);
        (projector.role, projector.weapon, projector.id) =
            (Role::IxProjector, WeaponKind::Bullet, 1);
        projector.heading = 0.3;
        projector.selected = true;
        let mut tank = unit_at(MAP_MIDDLE_X + 400.0, 2263.0, UnitKind::Vehicle);
        (tank.role, tank.id, tank.owner, tank.color) = (Role::HkAssault, 2, 1, TeamColor::Blue);
        tank.house = Faction::Harkonnen;
        let mut units = vec![projector, tank];
        toggle_deploy(&mut units, terrain);
        assert!(!units[0].deployed, "it turns first");
        for _ in 0..100 {
            advance(&mut units, terrain, &Relations::of_teams(&[0, 1]), 0.04);
        }
        units
    }

    #[test]
    fn a_projector_turns_to_face_along_z_then_deploys_and_holds_its_gun() {
        let units = projector_and_tank();
        assert!(units[0].deployed);
        assert_eq!(units[0].heading, MCV_DEPLOY_HEADING);
        assert_eq!(units[0].weapon, WeaponKind::Unarmed);
        assert_eq!(Role::IxProjector.made_in(), Some(Role::IxResCentre));
        assert!(Role::IxProjector.needs_upgraded_maker());
        assert_eq!(
            Role::IxProjector.radius() * 2.0 / CELL_SIDE,
            3.0,
            "its Size 3"
        );
    }

    #[test]
    fn a_deployed_projector_sent_at_a_unit_projects_a_replica_of_it_right_before_it() {
        let terrain = open_ground();
        let mut units = projector_and_tank();
        order_attack(&mut units, 1, &Relations::of_teams(&[0, 1]));
        assert_eq!(units[0].projecting, Some(2));
        assert_eq!(units[0].target, None, "it goes nowhere");
        let mut next_id = 3;
        project_replicas(
            &mut units,
            terrain,
            &Relations::of_teams(&[0, 1]),
            &mut next_id,
        );
        assert_eq!((units.len(), next_id, units[0].projecting), (3, 4, None));
        let replica = units[2];
        assert_eq!(
            (replica.role, replica.house),
            (Role::HkAssault, Faction::Harkonnen)
        );
        assert_eq!(replica.owner, 0, "the projector's");
        assert_eq!(replica.color, units[0].color);
        assert_eq!(replica.looks(), TeamColor::Blue, "drawn as what it copies");
        assert_eq!(
            (replica.x, replica.z),
            (units[0].x, units[0].z + 3.0 * CELL_SIDE)
        );
        assert_eq!(replica.heading, units[0].heading);
        assert!(replica.replica.is_some_and(|r| r.fresh));
        // Once is all it is sent for; and a replica, or what flies, it cannot copy.
        project_replicas(
            &mut units,
            terrain,
            &Relations::of_teams(&[0, 1]),
            &mut next_id,
        );
        assert_eq!(units.len(), 3);
        let mut flier = units[1];
        flier.kind = UnitKind::Aircraft;
        assert!(!units[0].can_project(&flier));
        assert!(!units[0].can_project(&units[2]));
        // Undeployed, it fires on the tank instead.
        let mut packed = units[0];
        switch_deployed(&mut packed);
        assert!(!packed.can_project(&units[1]));
    }

    #[test]
    fn a_replica_with_no_room_ahead_is_not_projected() {
        let terrain = open_ground();
        let mut units = projector_and_tank();
        let mut blocker = units[1];
        (blocker.id, blocker.x, blocker.z) = (9, units[0].x, units[0].z + 3.0 * CELL_SIDE);
        units.push(blocker);
        order_attack(&mut units, 1, &Relations::of_teams(&[0, 1]));
        project_replicas(&mut units, terrain, &Relations::of_teams(&[0, 1]), &mut 10);
        assert_eq!(units.len(), 3);
    }

    #[test]
    fn a_replica_swells_into_sight_lasts_its_lifespan_and_fades_without_its_projector() {
        let terrain = open_ground();
        let mut units = projector_and_tank();
        order_attack(&mut units, 1, &Relations::of_teams(&[0, 1]));
        project_replicas(&mut units, terrain, &Relations::of_teams(&[0, 1]), &mut 3);
        assert!(units[2].projection_scale() < 0.02, "it starts as a speck");
        advance(
            &mut units,
            terrain,
            &Relations::of_teams(&[0, 1]),
            REPLICA_APPEARS_SECONDS * 2.0 / 3.0,
        );
        assert!(
            units[2].projection_scale() > 1.4,
            "past its size two-thirds of the way"
        );
        advance(
            &mut units,
            terrain,
            &Relations::of_teams(&[0, 1]),
            REPLICA_APPEARS_SECONDS / 3.0 + 0.01,
        );
        assert_eq!(units[2].projection_scale(), 1.0);
        assert!(units[2].health_share(0) > 0.99);
        advance(
            &mut units,
            terrain,
            &Relations::of_teams(&[0, 1]),
            REPLICA_LIFESPAN_SECONDS / 2.0,
        );
        assert!(
            (units[2].health_share(0) - 0.5).abs() < 0.01,
            "its life shown as its health"
        );
        assert_eq!(units[2].health_share(1), 1.0, "whole, to the enemy");
        // Its projector gone, it fades, and is gone once it has.
        units[0].alive = false;
        advance(&mut units, terrain, &Relations::of_teams(&[0, 1]), 0.04);
        assert!(matches!(
            units[2].replica.unwrap().phase,
            Projection::Fading(_)
        ));
        assert!(units[2].alive);
        advance(
            &mut units,
            terrain,
            &Relations::of_teams(&[0, 1]),
            REPLICA_FADES_SECONDS,
        );
        assert!(!units[2].alive);
    }

    #[test]
    fn a_replica_holds_still_and_its_fire_till_it_is_there_then_drives_out_past_its_projector() {
        let terrain = open_ground();
        let teams = Relations::of_teams(&[0, 1]);
        let mut units = projector_and_tank();
        order_attack(&mut units, 1, &teams);
        project_replicas(&mut units, terrain, &teams, &mut 3);
        let came_up_at = (units[2].x, units[2].z);
        advance(&mut units, terrain, &teams, REPLICA_APPEARS_SECONDS - 0.01);
        assert_eq!((units[2].x, units[2].z), came_up_at);
        assert!(!units[2].can_launch());
        for _ in 0..200 {
            advance(&mut units, terrain, &teams, 0.04);
        }
        assert!(units[2].can_launch());
        assert!(!units[2].is_moving());
        // A tank two tiles across goes on to 5 tiles and a half ahead.
        let ahead = (units[2].z - units[0].z) / CELL_SIDE;
        assert!((ahead - 5.5).abs() < 0.3, "{ahead}");
        assert!((units[2].x - units[0].x).abs() < CELL_SIDE);
        // Which leaves room for the next.
        order_attack(&mut units, 1, &teams);
        project_replicas(&mut units, terrain, &teams, &mut 4);
        assert_eq!(units.len(), 4);
    }

    #[test]
    fn a_projector_has_room_past_friends_who_make_way_but_not_past_enemies_or_buildings() {
        let terrain = open_ground();
        let teams = Relations::of_teams(&[0, 1]);
        let units = projector_and_tank();
        let has_room = |thing: Unit| {
            let mut units = units.clone();
            units.push(thing);
            has_room_to_project(&units, terrain, &teams, &units[0], &units[1])
        };
        let (x, z) = (units[0].x, units[0].z + 6.0 * CELL_SIDE);
        let mut friend = unit_at(x, z, UnitKind::Vehicle);
        friend.id = 9;
        assert!(has_room(friend));
        let mut enemy = friend;
        enemy.owner = 1;
        assert!(!has_room(enemy));
        let mut dug_in = friend;
        dug_in.deployed = true;
        assert!(!has_room(dug_in));
        let side = (0, TeamColor::Red);
        assert!(!has_room(new_building(
            terrain,
            (x, z),
            Role::Windtrap,
            side,
            9
        )));
    }

    #[test]
    fn a_replica_fades_once_another_sides_unit_is_within_its_size_in_tiles() {
        let terrain = open_ground();
        let teams = Relations::of_teams(&[0, 1]);
        let fades_with = |owner: usize, tiles: f32| {
            let mut units = projector_and_tank();
            order_attack(&mut units, 1, &teams);
            project_replicas(&mut units, terrain, &teams, &mut 3);
            advance(&mut units, terrain, &teams, REPLICA_APPEARS_SECONDS + 0.01);
            let at = (units[2].x - tiles * CELL_SIDE, units[2].z);
            let mut soldier = unit_at(at.0, at.1, UnitKind::Infantry);
            (soldier.id, soldier.owner) = (9, owner);
            units.push(soldier);
            advance(&mut units, terrain, &teams, 0.01);
            matches!(units[2].replica.unwrap().phase, Projection::Fading(_))
        };
        assert!(fades_with(1, 1.9), "a tank's Size is 2");
        assert!(!fades_with(1, 2.5));
        assert!(!fades_with(0, 1.9), "its own side's");
    }

    #[test]
    fn a_projector_projects_its_own_sides_units_but_not_when_told_to_fire_on_them() {
        let teams = Relations::of_teams(&[0, 1]);
        let mut units = projector_and_tank();
        units[1].owner = 0;
        order_force_attack(&mut units, 1, &teams);
        assert_eq!(units[0].projecting, None, "with Control");
        // A fighter selected with it does nothing of its own.
        let mut fighter = units[1];
        (fighter.id, fighter.selected) = (9, true);
        units.push(fighter);
        units[1].owner = 1;
        order_attack(&mut units, 1, &teams);
        assert_eq!(units[0].projecting, Some(2));
        assert_eq!(units[2].target, None);
    }

    #[test]
    fn a_replica_neither_deploys_nor_tends_nor_is_turned_by_the_deviator() {
        let terrain = open_ground();
        let mut units = projector_and_tank();
        units[1].role = Role::Mcv;
        order_attack(&mut units, 1, &Relations::of_teams(&[0, 1]));
        project_replicas(&mut units, terrain, &Relations::of_teams(&[0, 1]), &mut 3);
        units[2].selected = true;
        units[0].selected = false;
        toggle_deploy(&mut units, terrain);
        assert_eq!(units[2].deployment, Deployment::Idle);
        assert!(!units[2].can_be_deviated());
        assert!(units[1].can_be_deviated());
        let mut maker = units[1];
        maker.role = Role::GuMaker;
        assert!(!maker.can_be_deviated(), "CanBeDeviated FALSE");
    }

    #[test]
    fn a_shield_takes_every_hit_until_it_breaks_and_comes_back_up_only_whole() {
        let terrain = open_ground();
        let mut deviator = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Vehicle);
        deviator.role = Role::OrDeviator;
        assert_eq!(deviator.shield_share(), Some((1.0, true)));
        assert!(deviator.shield_takes(500.0));
        assert!(!deviator.shield.flipped);
        // 300 left: a hit of 400 breaks it, and it takes all of that too.
        assert!(deviator.shield_takes(400.0));
        assert_eq!(deviator.shield_share(), Some((0.0, false)));
        assert!(deviator.shield.flipped);
        assert!(!deviator.shield_takes(10.0), "down, it lets hits through");
        deviator.shield.flipped = false;
        let mut units = vec![deviator];
        // ShieldHealth 800 at CanSelfRepairShield's 1 an update: 32 seconds.
        advance(&mut units, terrain, &Relations::of_teams(&[0]), 31.0);
        assert!(units[0].shield.down, "still coming back");
        advance(&mut units, terrain, &Relations::of_teams(&[0]), 1.01);
        assert_eq!(units[0].shield_share(), Some((1.0, true)));
        assert!(units[0].shield.flipped, "to be heard going up");
        assert_eq!(Role::OrLaserTank.shield_health(), Some(300.0));
        assert_eq!(Role::OrApc.shield_health(), Some(500.0));
        assert_eq!(Role::HkAssault.shield_health(), None);
    }

    #[test]
    fn the_machines_their_rules_give_can_self_repair_mend_one_an_update_from_the_first() {
        let machine = |role, house| {
            let mut unit = unit_at(0.0, 0.0, UnitKind::Vehicle);
            (unit.role, unit.house) = (role, house);
            unit.self_repair() / UPDATES_PER_SECOND
        };
        for role in [
            Role::OrLaserTank,
            Role::OrDustScout,
            Role::OrApc,
            Role::OrKobra,
            Role::OrEits,
            Role::OrDeviator,
            Role::IxProjector,
            Role::IxInfiltrator,
            Role::GuNiabTank,
        ] {
            assert_eq!(machine(role, Faction::Ordos), 1.0, "{role:?}");
        }
        assert_eq!(machine(Role::AdvCarryall, Faction::Ordos), 1.0);
        assert_eq!(machine(Role::AdvCarryall, Faction::Atreides), 0.0);
        assert_eq!(
            machine(Role::OrAdp, Faction::Ordos),
            0.0,
            "commented out in its rules"
        );
        assert_eq!(machine(Role::HkAssault, Faction::Harkonnen), 0.0);
    }

    #[test]
    fn a_vehicle_drained_by_its_leech_dies_and_brings_out_a_new_leech_of_the_leechs_side() {
        let terrain = open_ground();
        let mut tank = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Vehicle);
        (tank.role, tank.owner, tank.health, tank.heading) = (Role::HkAssault, 1, 100.0, 0.7);
        tank.leech = Some(Leech {
            owner: 0,
            color: TeamColor::Red,
            life: LEECH_LIFE,
            drained: false,
        });
        let mut units = vec![tank];
        // 100 health at 50 a second.
        advance(&mut units, terrain, &Relations::of_teams(&[0, 1]), 1.9);
        assert!(units[0].alive);
        advance(&mut units, terrain, &Relations::of_teams(&[0, 1]), 0.2);
        assert!(!units[0].alive);
        let mut next_id = 5;
        hatch_leeches(&mut units, terrain, &mut next_id);
        let hatched = units[1];
        assert_eq!(
            (hatched.role, hatched.owner, hatched.color),
            (Role::TlLeech, 0, TeamColor::Red)
        );
        assert_eq!(
            (hatched.x, hatched.z, hatched.heading),
            (units[0].x, units[0].z, 0.7)
        );
        assert_eq!(next_id, 6);
        hatch_leeches(&mut units, terrain, &mut next_id);
        assert_eq!(units.len(), 2, "once");
        assert_eq!(Role::TlLeech.made_in(), Some(Role::TlFleshVat));
        assert!(Role::TlLeech.needs_upgraded_maker());
    }

    /// A Fedaykin of the player's, selected, on the open sand.
    fn fedaykin_on_sand() -> Vec<Unit> {
        let mut fedaykin = unit_at(MAP_MIDDLE_X, 2263.0, UnitKind::Infantry);
        (
            fedaykin.role,
            fedaykin.weapon,
            fedaykin.id,
            fedaykin.selected,
        ) = (Role::FrAdvFremen, WeaponKind::Sonic, 7, true);
        vec![fedaykin]
    }

    #[test]
    fn a_fedaykin_puts_his_thumper_down_only_on_sand_and_his_gun_away_with_it() {
        let mut units = fedaykin_on_sand();
        assert!(Role::FrAdvFremen.can_deploy());
        assert!(
            toggle_deploy(&mut units, &Terrain::open_rock()),
            "not on rock"
        );
        assert!(!units[0].deployed);
        assert!(!toggle_deploy(&mut units, open_ground()));
        assert!(units[0].deployed);
        assert_eq!(units[0].weapon, WeaponKind::Unarmed);
        let WormRide::Thumping { left, signed } = units[0].worm_ride else {
            panic!("thumping");
        };
        assert!(!signed);
        assert!(
            (THUMP_LEAST..=THUMP_LEAST + THUMP_MORE).contains(&left),
            "{left}"
        );
        // Packed up, it calls no more.
        toggle_deploy(&mut units, open_ground());
        assert_eq!(
            (units[0].worm_ride, units[0].weapon),
            (WormRide::Off, WeaponKind::Sonic)
        );
    }

    #[test]
    fn a_thumpers_worm_comes_for_its_fedaykin_who_rides_it_through_the_sand_then_walks_again() {
        let terrain = open_ground();
        let mut units = fedaykin_on_sand();
        toggle_deploy(&mut units, terrain);
        units[0].worm_ride = WormRide::Thumping {
            left: 0.5,
            signed: true,
        };
        advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.6);
        let rider = units[0];
        assert_eq!(
            (rider.role, rider.kind, rider.id),
            (Role::WormRider, UnitKind::Vehicle, 7)
        );
        assert!(rider.selected, "still his");
        assert_eq!(rider.health, 10000.0);
        assert_eq!(rider.going(), Going::Burrowing);
        assert!(
            !Terrain::open_rock().can_go(rider.going(), rider.x, rider.z),
            "sand only"
        );
        assert!(!rider.can_be_deviated() && !rider.can_be_leeched());
        // Its ride over, he is a Fedaykin again where it sank.
        advance(
            &mut units,
            terrain,
            &Relations::of_teams(&[0]),
            RIDE_SECONDS,
        );
        assert_eq!(
            (units[0].role, units[0].kind),
            (Role::FrAdvFremen, UnitKind::Infantry)
        );
        assert_eq!(units[0].worm_ride, WormRide::Off);
        assert_eq!(units[0].health, units[0].max_health());
    }

    #[test]
    fn an_idle_worm_rider_wanders_off_over_the_sand() {
        let terrain = open_ground();
        let mut units = fedaykin_on_sand();
        units[0].selected = false;
        become_role(&mut units[0], Role::WormRider);
        units[0].worm_ride = WormRide::Riding(0.0);
        let start = (units[0].x, units[0].z);
        advance(&mut units, terrain, &Relations::of_teams(&[0]), 0.04);
        assert_ne!(units[0].destination, start, "off somewhere");
    }

    #[test]
    fn a_computer_side_builds_by_the_rules_figures_for_the_difficulty_the_player_picked() {
        use crate::game::Difficulty;
        let role = Role::AtTrike;
        let (cost, seconds) = (
            role.cost(Faction::Atreides),
            role.build_seconds(Faction::Atreides),
        );
        for (difficulty, time, price) in [
            (Difficulty::Easy, 1.25, 1.25),
            (Difficulty::Normal, 1.0, 1.0),
            (Difficulty::Hard, 0.75, 0.5),
        ] {
            let terms = BuildTerms::for_computer(difficulty);
            assert_eq!(
                terms.cost_of(role, Faction::Atreides),
                (cost as f32 * price).round() as i32
            );
            let mut money = 100_000;
            // Done just as its share of the build time goes by, and paid its share of the cost.
            let left = work_and_pay(
                (role, Faction::Atreides),
                seconds,
                seconds * time * 0.999,
                &mut money,
                terms,
            );
            assert!(left > 0.0 && left < 0.01 * seconds, "{difficulty:?} {left}");
            let left = work_and_pay(
                (role, Faction::Atreides),
                left,
                seconds * time * 0.002,
                &mut money,
                terms,
            );
            assert_eq!(left, 0.0);
            assert_eq!(
                100_000 - money,
                terms.cost_of(role, Faction::Atreides),
                "{difficulty:?}"
            );
        }
    }

    #[test]
    fn a_surface_worm_has_a_body_that_takes_what_hits_it_and_it_goes_below_beaten() {
        let terrain = open_ground();
        let mut worms = worm_at(100.0, 100.0, 5000);
        let mut units = Vec::new();
        let mut next_id = 1;
        worms.embody(&mut units, terrain, &mut next_id);
        let body = units[0];
        assert_eq!(
            (body.role, body.owner, body.health),
            (Role::SurfaceWorm, NEUTRAL, 5000.0)
        );
        assert_eq!((body.x, body.z), (worms.surface[0].x, worms.surface[0].z));
        assert_eq!(
            body.radius() * 2.0 / CELL_SIDE,
            SURFACE_WORM_SIZE,
            "its Size"
        );
        assert!(body.role.is_incidental() && !body.role.counts_for_losing());
        // Fired at, the worm is hurt; once its health is below the rules' 25%, it goes below.
        units[0].health = 1000.0;
        worms.feel_bodies(&units);
        assert_eq!(worms.surface[0].health, 1000.0);
        let mut tank = tank_on(0.0, 0.0, 0, 9);
        tank.x += 3000.0;
        let mut all = vec![tank];
        worms.advance(&mut all, terrain, 0.04);
        assert_eq!(worms.surface[0].doing, WormDoing::Sinking);
    }

    #[test]
    fn everyone_fires_on_a_surface_worm_by_themselves_and_when_told() {
        let terrain = open_ground();
        let mut worms = worm_at(100.0, 100.0, 5000);
        let mut units = Vec::new();
        worms.embody(&mut units, terrain, &mut 1);
        let mut tank = unit_at(units[0].x + 150.0, units[0].z, UnitKind::Vehicle);
        (tank.role, tank.weapon, tank.owner) = (Role::HkAssault, WeaponKind::Cannon, 1);
        assert!(
            tank.can_attack(&units[0], &Relations::of_teams(&[0, 1])),
            "by itself"
        );
        assert!(tank.can_attack_when_told(&units[0], &Relations::of_teams(&[0, 1])));
        assert!(!units[0].can_be_deviated() && !units[0].can_be_leeched());
    }
}
