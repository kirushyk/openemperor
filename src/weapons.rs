//! The ways of killing: bullets, missiles, lasers, mortars and the superweapon.
//!
//! Everything here is plain simulation with no drawing. Units fire by themselves at the
//! nearest enemy in range, most only while standing still. Whatever can only fire straight
//! ahead first turns to face its target.

use crate::battlefield::{self, CELL_SIDE, Terrain, next_random};
use crate::game::{Faction, TeamColor};
use std::collections::{BTreeMap, HashMap};
use std::f32::consts::{PI, TAU};

use crate::units::{
    Armour, BURNS_PAST, CANNON_HEIGHT, CANNON_SIDES, CONSTRUCTION_DOWN, CONSTRUCTION_UP, Debris,
    LEECH_LIFE, Leech, Point, REPLICA_BULLET_DAMAGE, ROCKET_SIDES, Relations, Role, SMOKES_PAST,
    TUBE_HEIGHT, Target, UPDATES_PER_SECOND, Unit, UnitKind, Wound, are_enemies, are_friends,
    distance, substeps, turn_between,
};

/// A unit with nothing in range looks again this often, in seconds.
const RETARGET_SECONDS: f32 = 0.25;

const MISSILE_SPEED: f32 = 407.3;
const MISSILE_FUEL_SECONDS: f32 = 4.0;
/// How near a missile must come, beyond touching its target, to go off.
const MISSILE_FUSE: f32 = 9.051;
const MISSILE_BLAST_RADIUS: f32 = 36.2;

/// A shell flies this fast along the ground, and arcs higher the farther it goes.
const SHELL_SPEED: f32 = 316.8;
const SHELL_ARC: f32 = 0.35;
const SHELL_BLAST_RADIUS: f32 = 72.41;
/// An Eye in the Sky's bombs: how many it lets go, how far out from under it the farthest
/// lands, and how fast they fall.
const EYE_BOMBS: usize = 6;
const BOMB_SPREAD: f32 = 99.56;
const BOMB_GRAVITY: f32 = BULLET_GRAVITY * UPDATES_PER_SECOND * UPDATES_PER_SECOND;
/// How much faster what is lobbed falls each update, in world units an update: the rules'
/// `BulletGravity`.
const BULLET_GRAVITY: f32 = 1.0;
/// How near an enemy aircraft has to come to an anti-aircraft mine to set it off, and how many rockets
/// it bursts into.
const OR_ADP_TRIGGER: f32 = 203.6;
const OR_ADP_ROCKETS: usize = 6;

/// A Heavy Strider's shells fly faster and lower than an inkvine catapult's.
const BOMBARD_SPEED: f32 = 497.8;
const BOMBARD_ARC: f32 = 0.2;
/// How long a Heavy Strider calms down once all four cannons have fired, in seconds.
const BOMBARD_CALM_SECONDS: f32 = 7.0;
/// How long a cannon takes to come forward again after it recoils.
const RECOIL_SECONDS: f32 = 0.5;
/// How much of a tracer shell's path stays visible, in seconds of its flight.
const TRACER_SECONDS: f32 = 0.2;

/// How long a missile tank takes to reload once its whole salvo has gone, in seconds.
const ROCKET_RELOAD_SECONDS: f32 = 8.0;
/// How long a rocket turret reloads after its second two rockets: the rest of its
/// `ReloadCount` of 45 updates from its first, which its second come 10 updates after, as its
/// model's `Fire 0` plays its two launches.
const TOWER_RELOAD_SECONDS: f32 = (45.0 - TOWER_TWIN_GAP_UPDATES) / UPDATES_PER_SECOND;
const TOWER_TWIN_GAP_UPDATES: f32 = 10.0;
/// How long a Devastator's rockets come after one another.
const WALKER_ROCKET_GAP_SECONDS: f32 = 0.3;
/// How long its rocket launcher reloads: its `HKDevastatorMissile`'s `ReloadCount`.
const WALKER_LAUNCHER_RELOAD_SECONDS: f32 = 80.0 / UPDATES_PER_SECOND;

/// Radians per second whatever must face its target turns towards it.
const AIM_TURN: f32 = 2.0;
/// Radians per second a tower turns while looking out.
const TOWER_IDLE_TURN: f32 = 0.5;
/// How close to its target it must point, in radians, before it fires.
const AIM_ALIGNMENT: f32 = 0.1;
/// Radians per second a rocket turret raises or lowers its tubes.
const TUBE_PITCH_SPEED: f32 = 1.2;
/// How far above its target a rocket turret points, so that its missiles clear the ground.
const TUBE_LOFT: f32 = 0.15;
/// How long a pop-up turret takes to come out of the ground, and to go back.
const TURRET_POP_SECONDS: f32 = 0.6;
/// How much more than that they are raised for a target at the far end of their range.
const TUBE_LOFT_AT_RANGE: f32 = 0.5;
/// The lowest and highest its tubes go.
const TUBE_LOWEST: f32 = -0.3;
const TUBE_HIGHEST: f32 = 1.2;

/// Fire and gas stay low: anything higher than this above the ground is out of their reach.
const SPRAY_CEILING: f32 = 90.51;
/// What a missile fired at a place carries instead of a unit's id.
const NO_UNIT: u32 = u32::MAX;
/// How far beyond their own size a shot at a place can catch someone standing there.
const PLACE_SHOT_SPREAD: f32 = 13.58;
/// How long one puff of fire or gas shows, a little longer than the time between puffs.
const SPRAY_SECONDS: f32 = 0.3;

/// Health a repair vehicle gives back with each pulse, in the original's health.
const REPAIR_HEALTH: f32 = 72.0;

const BEAM_SECONDS: f32 = 0.2;
const FLARE_SECONDS: f32 = 0.1;
const BLAST_SECONDS: f32 = 0.5;

/// How many particles an explosion throws out, for its size.
const PARTICLES_PER_RADIUS: f32 = 0.3094;
const PARTICLES_AT_LEAST: usize = 8;
const PARTICLES_AT_MOST: usize = 80;
/// More than this at once and new explosions throw out no more.
const PARTICLES_ALIVE_AT_MOST: usize = 800;
/// How many wisps of vapor and dust can hang in the air at once.
const WISPS_ALIVE_AT_MOST: usize = 600;
/// How many tongues of fire a flame turret's blast is made of at once.
const FLAMELETS_ALIVE_AT_MOST: usize = 400;
const FLAMELETS_PER_GUSH: usize = 14;
/// How high a flame turret's fire comes down to at the end of its reach.
const FLAMELET_FALLS_TO: f32 = 18.1;
/// Radians per second a cistern tumbles through the air.
const CISTERN_TUMBLE: f32 = 9.0;
const GAS_CLOUD_RADIUS: f32 = 113.1;
const GAS_CLOUD_SECONDS: f32 = 3.0;
/// Enough to kill any infantry within about a second.
const GAS_DAMAGE_PER_SECOND: f32 = 1200.0;
/// How many wisps of vapor a bursting cistern throws out at once, and then each second.
const GAS_VAPOR_AT_BURST: f32 = 40.0;
const GAS_VAPOR_PER_SECOND: f32 = 40.0;
const PARTICLE_SECONDS: f32 = 0.9;
const PARTICLE_GRAVITY: f32 = 316.8;
/// Where a palace's superweapon leaves it from, as the palace's model has it.
pub type LaunchPoints = fn(&Unit) -> Option<Point>;

static LAUNCH_POINTS: std::sync::OnceLock<LaunchPoints> = std::sync::OnceLock::new();

/// Has the palaces' superweapons leave from where their models have them, once those models
/// are there to say.
pub fn launch_from(points: LaunchPoints) {
    let _ = LAUNCH_POINTS.set(points);
}

/// What each house's palace can fire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Superweapon {
    AtHawkWeapon,
    HkDeathHand,
    OrBeamWeapon,
}

impl Superweapon {
    pub fn of(house: Faction) -> Self {
        match house {
            Faction::Atreides => Superweapon::AtHawkWeapon,
            Faction::Harkonnen => Superweapon::HkDeathHand,
            Faction::Ordos => Superweapon::OrBeamWeapon,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Superweapon::AtHawkWeapon => "Hawk Strike",
            Superweapon::HkDeathHand => "Death Hand",
            Superweapon::OrBeamWeapon => "Chaos Lightning",
        }
    }

    /// How long it takes to come ready, from its palace being finished or from its last
    /// launch: its kind's `BuildTime` in updates, 5184 for the Death Hand, 4536 for the Hawk
    /// Strike and 6220 for the Chaos Lightning.
    pub fn charge_seconds(self) -> f32 {
        let updates = match self {
            Superweapon::AtHawkWeapon => 4536.0,
            Superweapon::HkDeathHand => 5184.0,
            Superweapon::OrBeamWeapon => 6220.0,
        };
        updates / UPDATES_PER_SECOND
    }

    /// How long it takes from its palace to a place this far off: the Death Hand flies at its
    /// own `Speed` of 40 an update; `Hawk_B` and `Beserk_B` are `Continuous`, as a sonic
    /// tank's and a flame thrower's are, and reach where they were sent at once.
    pub fn flight_seconds(self, away: f32) -> f32 {
        match self {
            Superweapon::HkDeathHand => away / (DEATH_HAND_SPEED * UPDATES_PER_SECOND),
            Superweapon::AtHawkWeapon | Superweapon::OrBeamWeapon => 0.0,
        }
    }

    /// How far round where it lands it does what it does: the radiation it leaves, for the
    /// Death Hand; the `BlastRadius` of `Hawk_B` and `Beserk_B` for the others.
    pub fn reach(self) -> f32 {
        match self {
            Superweapon::HkDeathHand => DEATH_HAND_SPLAT_RADIUS,
            Superweapon::AtHawkWeapon | Superweapon::OrBeamWeapon => STRIKE_BLAST_RADIUS,
        }
    }

    /// What it fires from its palace, and how far that bursts.
    fn bullet(self) -> (Bullet, f32) {
        match self {
            Superweapon::HkDeathHand => (DEATH_HAND_BOMB, DEATH_HAND_BLAST_RADIUS),
            Superweapon::AtHawkWeapon => (HAWK_BULLET, STRIKE_BLAST_RADIUS),
            Superweapon::OrBeamWeapon => (BESERK_BULLET, STRIKE_BLAST_RADIUS),
        }
    }
}

/// How long an invisible unit stays seen after it fires.
pub const REVEAL_SECONDS: f32 = 4.0;
/// How far a saboteur's explosion reaches: its bomb's `BlastRadius`, 32 to a tile.
pub const OR_SABOTEUR_BLAST_RADIUS: f32 = 96.0;
/// What a saboteur's and an infiltrator's bombs do: the original's SaboteurBomb and
/// InfiltratorDeath, the same all the way out.
const OR_SABOTEUR_BOMB: Bullet = Bullet::new(3000, Warhead::Howitzer, 0);
const IX_INFILTRATOR_BOMB: Bullet = Bullet::new(1500, Warhead::Howitzer, 0);
/// What a barrel does when it goes up: the original's `BarrelBomb`, whose warhead hurts
/// everything alike, as far out as its `BlastRadius` of 128 of the original's units.
const BARREL_BOMB: Bullet = Bullet::new(5000, Warhead::Whole, 0);
const BARREL_BLAST_RADIUS: f32 = 128.0;
/// How far ahead of a buzzsaw's middle its blade spins, how far it reaches from there, and
/// how much it harms the infantry it cuts each second.
pub const SAW_AHEAD: f32 = 0.42;
const SAW_REACH: f32 = 19.01;
const SAW_DAMAGE_PER_SECOND: f32 = 1560.0;
/// Which way a flame tank's two flamethrowers point from its nose: ten and two o'clock.
pub const FLAME_TANK_NOZZLES: [f32; 2] =
    [-std::f32::consts::FRAC_PI_3, std::f32::consts::FRAC_PI_3];
const STREAK_SECONDS: f32 = 0.14;
/// How hard a shot-down aircraft falls.
const WRECK_GRAVITY: f32 = 407.3;
/// Hit this far past dead, an aircraft blows apart in the air and does not fall.
pub const OVERKILL_BLOWS_APART: f32 = 0.3;
/// What is damaged leaves this many of them free for explosions.
const WEAR_PARTICLES_AT_MOST: usize = 600;
/// Eruptions leave this many of them free for explosions.
const ERUPTION_PARTICLES_AT_MOST: usize = 500;
const ERUPTION_PARTICLES_PER_SECOND: f32 = 170.0;
const ERUPTION_SECONDS: f32 = 3.5;
const LAVA_PARTICLE_SECONDS: f32 = 2.4;

/// The Death Hand's `DeathHandBomb`, which a deployed Devastator sets off too: as strong at the
/// edge of its `BlastRadius` as in its middle, sparing the side that fired it.
const DEATH_HAND_BOMB: Bullet = Bullet::new(5000, Warhead::Death, 0).even();
const DEATH_HAND_BLAST_RADIUS: f32 = 96.0;
/// What the Death Hand leaves where it lands, its `DeathHandSplat`: its `Size` in squares, and
/// its `Lifespan` and the `HomingDelay` it fades out over at the end of it, in updates.
pub const DEATH_HAND_SPLAT_SIZE: f32 = 10.0;
/// The Death Hand's `Speed` in the rules, in the original's coordinates an update.
const DEATH_HAND_SPEED: f32 = 40.0;
const DEATH_HAND_SPLAT_SECONDS: f32 = 1000.0 / UPDATES_PER_SECOND;
const DEATH_HAND_SPLAT_FADE_SECONDS: f32 = 100.0 / UPDATES_PER_SECOND;
/// The radiation the splat gives off each update while it lasts, its `DeathHandSplat_B`:
/// hurting friend and foe alike (`DamageFriendly`), less the farther out of its `BlastRadius`.
const DEATH_HAND_SPLAT_BULLET: Bullet = Bullet::new(15, Warhead::DeathHandSplat, 0);
const DEATH_HAND_SPLAT_RADIUS: f32 = 320.0;
/// What the Hawk Strike and the Chaos Lightning bring down where they land, `Hawk_B` and
/// `Beserk_B`: sparing the side that fired them, and reaching up to what flies there
/// (`DamageColumn`).
const HAWK_BULLET: Bullet = Bullet::new(1000, Warhead::Heat, 0);
const BESERK_BULLET: Bullet = Bullet::new(1000, Warhead::Heat, 0);
const STRIKE_BLAST_RADIUS: f32 = 128.0;
/// How long each of the superweapons' sights plays, as long as its model's run: the Death
/// Hand's `DHBigExplosion`, the Atreides palace's `ATPalaceBeam` and the hawk's
/// `ATHawkStrike`, the Ordos palace's `ORPalaceLightning` and the strike's `OrdosLightning`.
const DEATH_HAND_BLAST_SECONDS: f32 = 50.0 / UPDATES_PER_SECOND;
const PALACE_SHOW_SECONDS: f32 = 30.0 / UPDATES_PER_SECOND;
const HAWK_STRIKE_SECONDS: f32 = 300.0 / UPDATES_PER_SECOND;
const CHAOS_STRIKE_SECONDS: f32 = 100.0 / UPDATES_PER_SECOND;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponKind {
    /// Invisible and immediate.
    Bullet,
    /// Flies and steers in 3D, and can miss.
    Missile,
    /// Immediate like a bullet, but visible as a straight line.
    Laser,
    /// Lobbed in a ballistic arc at where the target was, exploding where it lands.
    Mortar,
    /// Flies like a missile, one after another in a salvo, each weaker than a missile.
    Rockets,
    /// A gunship's: few and slow, and they hurt what is around their target too.
    HeavyRockets,
    /// Like a mortar, but a smaller white shell that hits harder, from four cannons in turn.
    Bombard,
    /// A Kobra's long cannon, deployed: a bombard's shell, one at a time but more often
    /// all told, and from farther away.
    Siege,
    /// Like a bullet, but slower and from farther away, and hits harder.
    Sniper,
    /// Like a bullet, but weak and slower.
    Pistol,
    /// Like a bullet, but much stronger, even against armor.
    Cannon,
    /// Like a bullet, but rapid, weak and able to reach the air.
    AutoGun,
    /// A missile that only goes for aircraft.
    AirMissile,
    /// Burns everything low enough in a short cone in front of it, once turned that way.
    Flame,
    /// Like flame, in green: reaches farther and wider, but hurts less.
    Gas,
    /// A rocket turret's, or an Ordos APC's: two missiles in quick turn from its two tubes, then
    /// a long reload.
    TowerRockets,
    /// A post's machine gun: rapid and weak, short-reaching, and only for the ground.
    PostGun,
    /// A tower's twin machine guns: rapid and weak, reaching as far as a rocket turret.
    TowerGun,
    /// A small cistern lobbed at infantry, bursting into a cloud of gas on what it touches.
    Cistern,
    /// A laser firing often and weakly, not very far.
    RapidLaser,
    /// A Devastator's: bolts of plasma flying fast and straight, hurting all around them.
    Plasma,
    /// An Eye in the Sky's heavy bomb, falling freely: it hits buildings and towers hardest.
    Bomb,
    /// Fixes friendly vehicles nearby instead of harming anyone.
    Repair,
    /// The Ordos deviator's gas, flying straight: what it hits fights for its side a while.
    Deviate,
    /// The Tleilaxu leech's `Leech_B`, lobbed: a leech that feeds on the vehicle it lands on.
    Leech,
    /// A sonic wave, the sonic tank's and the Fedaykin's: `Continuous`, it flies straight to
    /// its range and hurts everyone it passes through.
    Sonic,
    /// The Ix and Guild megacannons' plasma, `IXPlasma_B` and `GUPlasma_B`: lobbed, bursting
    /// wide and burning what it bursts on.
    MegaPlasma,
    /// Carries nothing.
    Unarmed,
}

impl WeaponKind {
    /// How far it fires, in world units: the original's reach in tiles for what carries it
    /// most. Some units reach farther or less far with it: see `Unit::range`.
    pub fn range(self) -> f32 {
        let tiles = match self {
            WeaponKind::Bullet | WeaponKind::Pistol => 5.0,
            WeaponKind::Missile
            | WeaponKind::TowerGun
            | WeaponKind::Laser
            | WeaponKind::Rockets => 10.0,
            WeaponKind::TowerRockets | WeaponKind::Sniper => 12.0,
            WeaponKind::PostGun | WeaponKind::Plasma | WeaponKind::RapidLaser => 9.0,
            WeaponKind::Cistern => 14.0,
            WeaponKind::Mortar => 20.0,
            WeaponKind::HeavyRockets | WeaponKind::AutoGun => 8.0,
            WeaponKind::Bombard | WeaponKind::Siege => 16.0,
            WeaponKind::Cannon => 7.0,
            WeaponKind::AirMissile => 15.0,
            WeaponKind::Flame => 4.0,
            WeaponKind::Gas => 3.0,
            WeaponKind::Deviate => 8.0,
            WeaponKind::Sonic => 10.0,
            WeaponKind::Leech => 7.0,
            // Its shell reaches 255 tiles, all the map; a megacannon goes for what is within its
            // own `ViewRange`, our towers not sharing their side's sight.
            WeaponKind::MegaPlasma => 10.0,
            // The original's repair vehicle reaches only what comes to it.
            WeaponKind::Repair => return 135.8,
            WeaponKind::Bomb | WeaponKind::Unarmed => 0.0,
        };
        tiles * CELL_SIDE
    }

    /// Mortar shells, plasma and invisible bullets only reach the ground, where aircraft that have
    /// landed are too; the automatic gun is the one bullet weapon that can aim up. Anti-air
    /// missiles only go for what is up in the air. Everything else can aim up.
    pub fn can_target(self, altitude: f32) -> bool {
        match self {
            WeaponKind::Unarmed | WeaponKind::Repair => false,
            WeaponKind::Mortar
            | WeaponKind::Bombard
            | WeaponKind::Siege
            | WeaponKind::Bullet
            | WeaponKind::Sniper
            | WeaponKind::Pistol
            | WeaponKind::PostGun
            | WeaponKind::Cistern
            | WeaponKind::Plasma
            | WeaponKind::MegaPlasma
            | WeaponKind::Laser
            | WeaponKind::Cannon => altitude <= 0.0,
            WeaponKind::Flame | WeaponKind::Gas => altitude <= SPRAY_CEILING,
            WeaponKind::AirMissile => altitude > 0.0,
            _ => true,
        }
    }

    /// How large, in screen units, the flare where it is fired, if it has one. Only guns
    /// that strike at once have one: nothing else shows where their shots come from.
    pub fn flare(self) -> Option<f32> {
        match self {
            WeaponKind::Pistol => Some(5.0),
            WeaponKind::Bullet => Some(7.0),
            WeaponKind::Sniper => Some(9.0),
            WeaponKind::Cannon => Some(16.0),
            WeaponKind::AutoGun | WeaponKind::PostGun | WeaponKind::TowerGun => Some(6.0),
            _ => None,
        }
    }

    /// Only lasers, missiles and the automatic gun can be fired on the move. Everything else
    /// must stand still.
    fn fires_on_move(self) -> bool {
        matches!(
            self,
            WeaponKind::Laser | WeaponKind::Missile | WeaponKind::AirMissile | WeaponKind::AutoGun
        )
    }

    /// Whether it is ever aimed at this kind of unit: a cistern is only meant for infantry.
    pub fn goes_for(self, kind: UnitKind) -> bool {
        self != WeaponKind::Cistern || kind == UnitKind::Infantry
    }

    /// Whether it can harm anyone.
    pub fn is_armed(self) -> bool {
        !matches!(self, WeaponKind::Unarmed | WeaponKind::Repair)
    }

    /// How many shots it fires in turn, and how long it then waits, if it fires salvos.
    fn salvo(self) -> Option<(usize, f32)> {
        match self {
            WeaponKind::Rockets => Some((ROCKET_SIDES.len(), ROCKET_RELOAD_SECONDS)),
            WeaponKind::HeavyRockets => Some((2, ROCKET_RELOAD_SECONDS)),
            WeaponKind::TowerRockets => Some((2, TOWER_RELOAD_SECONDS)),
            WeaponKind::Bombard => Some((CANNON_SIDES.len(), BOMBARD_CALM_SECONDS)),
            _ => None,
        }
    }

    /// How wide its cone is to each side, in radians, if it sprays one.
    fn spray_angle(self) -> Option<f32> {
        match self {
            WeaponKind::Flame => Some(0.3),
            WeaponKind::Gas => Some(0.45),
            _ => None,
        }
    }

    fn cooldown(self) -> f32 {
        match self {
            WeaponKind::Bullet => 0.6,
            WeaponKind::Missile => 3.0,
            WeaponKind::Laser => 1.2,
            WeaponKind::Mortar => 4.0,
            WeaponKind::Rockets => 0.3,
            WeaponKind::HeavyRockets => 0.6,
            WeaponKind::Bombard => 0.5,
            WeaponKind::Siege => 1.6,
            WeaponKind::Sniper => 3.5,
            WeaponKind::Pistol => 1.5,
            WeaponKind::Cannon => 3.0,
            WeaponKind::AutoGun | WeaponKind::TowerGun => 0.2,
            WeaponKind::PostGun => 0.25,
            WeaponKind::Cistern => 3.5,
            WeaponKind::RapidLaser => 0.3,
            WeaponKind::Plasma => 1.1,
            WeaponKind::TowerRockets => TOWER_TWIN_GAP_UPDATES / UPDATES_PER_SECOND,
            WeaponKind::AirMissile => 3.0,
            WeaponKind::Flame | WeaponKind::Gas => 0.15,
            WeaponKind::Repair => 0.4,
            WeaponKind::Deviate => 6.0,
            WeaponKind::Sonic => 45.0 / UPDATES_PER_SECOND,
            WeaponKind::Leech => 30.0 / UPDATES_PER_SECOND,
            WeaponKind::MegaPlasma => 100.0 / UPDATES_PER_SECOND,
            WeaponKind::Bomb | WeaponKind::Unarmed => RETARGET_SECONDS,
        }
    }

    /// How it wounds whom it hits.
    fn wound(self) -> Wound {
        match self {
            WeaponKind::Flame => Wound::Burnt,
            WeaponKind::Gas | WeaponKind::Cistern => Wound::Gassed,
            WeaponKind::Missile
            | WeaponKind::Mortar
            | WeaponKind::Rockets
            | WeaponKind::HeavyRockets
            | WeaponKind::Bombard
            | WeaponKind::Siege
            | WeaponKind::AirMissile
            | WeaponKind::TowerRockets
            | WeaponKind::Plasma
            | WeaponKind::Sonic
            | WeaponKind::MegaPlasma
            | WeaponKind::Bomb => Wound::BlownUp,
            _ => Wound::Shot,
        }
    }

    /// The original's bullet for it, as fired by what carries it most.
    fn bullet(self) -> Bullet {
        use Warhead::*;
        match self {
            WeaponKind::Bullet => Bullet::new(219, Lmg, 30),
            WeaponKind::Missile => Bullet::new(425, Heat, 30).flies(28.0, 0.3),
            WeaponKind::Laser => Bullet::new(400, Laser, 40).laser(),
            WeaponKind::Mortar => Bullet::new(750, Howitzer, 100).bursts(64.0).friendly(50),
            WeaponKind::Rockets => Bullet::new(425, Heat, 180).flies(28.0, 0.3),
            WeaponKind::HeavyRockets => Bullet::new(500, HeatAir, 60).flies(12.0, 0.3),
            WeaponKind::Bombard => Bullet::new(600, Howitzer, 120).bursts(96.0).friendly(50),
            WeaponKind::Siege => Bullet::new(600, Howitzer, 30).bursts(96.0).friendly(50),
            WeaponKind::Sniper => Bullet::new(600, Cal50, 76),
            WeaponKind::Pistol => Bullet::new(100, Lmg, 50),
            WeaponKind::Cannon => Bullet::new(500, Gun80mm, 30),
            WeaponKind::AutoGun => Bullet::new(150, AntiAir, 10),
            WeaponKind::TowerGun => Bullet::new(400, AntiAir, 100),
            WeaponKind::PostGun => Bullet::new(600, Hmg, 25),
            WeaponKind::Cistern => Bullet::new(500, Flame, 75).bursts(96.0).even().friendly(50),
            WeaponKind::RapidLaser => Bullet::new(550, PopUp, 60),
            WeaponKind::Plasma => Bullet::new(813, DevPlasma, 60)
                .flies(20.0, 0.0)
                .friendly(50),
            WeaponKind::TowerRockets => Bullet::new(250, Heat, 45).flies(28.0, 0.3),
            WeaponKind::AirMissile => Bullet::new(800, HeatAir, 30).flies(20.0, 0.3),
            WeaponKind::Flame => Bullet::new(250, Flame, 30),
            WeaponKind::Gas => Bullet::new(250, Flame, 40),
            WeaponKind::Bomb => Bullet::new(400, Howitzer, 30).bursts(64.0),
            WeaponKind::Deviate => Bullet::new(250, Deviate, 150).flies(16.0, 0.0),
            // The sonic tank's `Sound_B`.
            WeaponKind::Sonic => Bullet::new(900, Sound, 45).flies(20.0, 0.0).friendly(50),
            // `Leech_B`'s `Damage` is what it does to what it cannot feed on.
            WeaponKind::Leech => Bullet::new(100, Whole, 30),
            // Its `ReduceDamageWithDistance = False`: as strong at the burst's edge.
            WeaponKind::MegaPlasma => Bullet::new(3000, Flame, 100)
                .bursts(160.0)
                .even()
                .friendly(50),
            WeaponKind::Repair | WeaponKind::Unarmed => Bullet::new(0, Whole, 30),
        }
    }

    /// What it does to unarmoured infantry, in the original's health.
    #[cfg(test)]
    fn damage(self) -> f32 {
        self.bullet().damage_to(Armour::None)
    }
}

/// Who fired something, kept with shots in flight: it may rank up or die before they land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shooter {
    id: u32,
    owner: usize,
    /// Its owner's color, which what it deviates takes for a while.
    color: TeamColor,
    power: f32,
    /// What it fired.
    bullet: Bullet,
    /// What it fired it with.
    gun: Gun,
}

impl Shooter {
    fn of(unit: &Unit) -> Self {
        let mut bullet = bullet_of(unit);
        // A replica's shots do the rules' `ReplicaBulletDamage`, whatever it fires.
        if unit.is_replica() {
            bullet.damage = REPLICA_BULLET_DAMAGE;
        }
        Shooter {
            id: unit.id,
            owner: unit.owner,
            color: unit.color,
            power: unit.attack_power(),
            bullet,
            gun: Gun {
                role: unit.role,
                house: unit.house,
                weapon: unit.weapon,
            },
        }
    }

    /// What its shot does to one made of this, in the original's health.
    fn damage_to(&self, armour: Armour) -> f32 {
        self.bullet.damage_to(armour) * self.power
    }
}

/// The original's warheads, from its `[WarheadTypes]`: each hurts each armour by its own share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warhead {
    Lmg,
    Hmg,
    Cal50,
    Gun80mm,
    Flame,
    Howitzer,
    Heat,
    AntiAir,
    HeatAir,
    HeatInf,
    Laser,
    PopUp,
    DevPlasma,
    DevRocket,
    Deviate,
    /// The sonic wave's `Sound_W`.
    Sound,
    /// The elite Sardaukar's knife, `Stab_W`.
    Stab,
    /// The Death Hand's bomb, `Death_W`.
    Death,
    /// The radiation the Death Hand leaves, `DeathHandSplat_W`.
    DeathHandSplat,
    /// What a bullet with no warhead of its own does: all of its damage to anyone.
    Whole,
}

impl Warhead {
    /// The share of a hit's damage it does to what is made of this, as the original's table
    /// has it in percent for None, Earplugs, BPV, Light, Medium, Heavy, Concrete, Walls,
    /// Building, CY, Harvester, Invulnerable and Aircraft.
    pub fn share_against(self, armour: Armour) -> f32 {
        let percent: [u8; 13] = match self {
            Warhead::Lmg => [100, 100, 70, 70, 50, 40, 100, 20, 5, 5, 5, 0, 45],
            Warhead::Hmg => [100, 100, 85, 45, 35, 20, 100, 30, 30, 25, 35, 0, 35],
            Warhead::Cal50 => [100, 100, 80, 8, 5, 2, 60, 1, 3, 1, 2, 0, 8],
            Warhead::Gun80mm => [10, 10, 5, 100, 90, 85, 100, 50, 50, 25, 30, 0, 60],
            Warhead::Flame => [100, 100, 80, 20, 15, 3, 100, 20, 15, 10, 5, 0, 60],
            Warhead::Howitzer => [100, 100, 80, 70, 50, 30, 60, 50, 70, 25, 30, 0, 40],
            Warhead::Heat => [20, 20, 10, 65, 90, 100, 100, 75, 60, 30, 50, 0, 85],
            Warhead::AntiAir => [30, 20, 15, 65, 70, 80, 100, 75, 15, 15, 20, 0, 100],
            Warhead::HeatAir => [20, 20, 10, 60, 70, 75, 100, 75, 70, 30, 50, 0, 100],
            Warhead::HeatInf => [10, 10, 5, 65, 90, 100, 100, 75, 60, 30, 50, 0, 85],
            Warhead::Laser => [10, 10, 10, 65, 90, 100, 100, 75, 40, 25, 50, 0, 65],
            Warhead::PopUp => [8, 8, 5, 65, 90, 100, 100, 75, 40, 25, 50, 0, 65],
            Warhead::DevPlasma => [40, 40, 25, 60, 100, 100, 100, 100, 75, 40, 100, 0, 60],
            Warhead::DevRocket => [10, 10, 8, 50, 80, 100, 100, 70, 40, 20, 50, 0, 80],
            Warhead::Deviate => [20, 20, 10, 20, 20, 20, 100, 20, 20, 10, 20, 0, 20],
            Warhead::Sound => [100, 2, 80, 80, 80, 80, 100, 50, 10, 20, 20, 0, 100],
            Warhead::Stab => [100, 100, 90, 5, 5, 5, 5, 5, 5, 5, 5, 0, 40],
            Warhead::Death => [90, 90, 75, 60, 60, 60, 100, 50, 75, 65, 60, 0, 60],
            Warhead::DeathHandSplat => [100, 100, 80, 50, 50, 50, 10, 10, 10, 10, 50, 0, 50],
            Warhead::Whole => [100; 13],
        };
        f32::from(percent[armour as usize]) / 100.0
    }
}

/// What a weapon fires, as the original's bullet for it: its `Damage`, its warhead, the
/// `ReloadCount` of the turret firing it in seconds, and how it flies and bursts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bullet {
    damage: f32,
    warhead: Warhead,
    reload: f32,
    /// How fast it flies, in world units a second: its `Speed`, if it has its own.
    speed: Option<f32>,
    /// How fast it turns onto what it chases, in radians a second: its `TurnRate` if it is
    /// `Homing`, and none if it flies straight.
    turn: f32,
    /// How long it flies straight before it starts to chase: its `HomingDelay`, in seconds.
    homing_delay: f32,
    /// How far its burst reaches, if it bursts: its `BlastRadius`.
    blast: Option<f32>,
    /// Whether its burst is weaker the farther out: unless its `ReduceDamageWithDistance` is
    /// false.
    falls_off: bool,
    /// The share of its damage done to the shooter's own side and its friends caught in its
    /// burst: its `FriendlyDamageAmount`, nothing without one.
    friendly: f32,
    /// Whether it is a laser, its `IsLaser`: one that hits a shield that is up destroys both
    /// what it hit and what fired it.
    laser: bool,
}

impl Bullet {
    const fn new(damage: u32, warhead: Warhead, reload_updates: u32) -> Self {
        Bullet {
            damage: damage as f32,
            warhead,
            reload: reload_updates as f32 / UPDATES_PER_SECOND,
            speed: None,
            turn: 0.0,
            homing_delay: 0.0,
            blast: None,
            falls_off: true,
            friendly: 0.0,
            laser: false,
        }
    }

    /// A laser, as its rules' `IsLaser`: it sets off a shield it hits.
    const fn laser(self) -> Self {
        Bullet {
            laser: true,
            ..self
        }
    }

    /// Flying at this `Speed` and turning at this `TurnRate`, both per update as the original
    /// gives them; a turn of nothing for one that is not `Homing`.
    const fn flies(self, speed: f32, turn: f32) -> Self {
        Bullet {
            speed: Some(speed * UPDATES_PER_SECOND),
            turn: turn * UPDATES_PER_SECOND,
            ..self
        }
    }

    /// Flying straight for this many updates before it chases.
    const fn homing_after(self, updates: u32) -> Self {
        Bullet {
            homing_delay: updates as f32 / UPDATES_PER_SECOND,
            ..self
        }
    }

    /// Bursting this far round where it goes off.
    const fn bursts(self, radius: f32) -> Self {
        Bullet {
            blast: Some(radius),
            ..self
        }
    }

    /// Its burst as strong at its edge as in its middle.
    const fn even(self) -> Self {
        Bullet {
            falls_off: false,
            ..self
        }
    }

    /// Hurting friends caught in its burst by this many percent of its damage.
    const fn friendly(self, percent: u32) -> Self {
        Bullet {
            friendly: percent as f32 / 100.0,
            ..self
        }
    }

    /// What its burst does to one this far from where it goes off, out of how far it reaches
    /// that one, as a share of a direct hit: half at the edge if it falls off.
    fn burst_share(self, away: f32, reach: f32) -> f32 {
        if self.falls_off {
            1.0 - away / reach * 0.5
        } else {
            1.0
        }
    }

    /// What it does to one made of this, in the original's health.
    pub fn damage_to(self, armour: Armour) -> f32 {
        self.damage * self.warhead.share_against(armour)
    }
}

/// The rules' name of the Guild's flying gunship, which fires its own `GuildRocket_B`.
const NIAP: &str = "GUNIAP";

/// What a unit fires with the weapon it has now: its own turret's bullet in the original, or
/// for one we arm otherwise, that weapon's usual one.
/// How GAME.EXE lobs a bullet whose rules give it a `Trajectory`: it leaves as fast as would
/// carry it its `MaxRange` over flat ground at 45°, at whichever angle lands it on its target
/// that its gun raises to, and falls by the rules' `BulletGravity` as it flies.
#[derive(Clone, Copy, Debug)]
pub struct Lob {
    /// Its bullet's `MaxRange`, in world units.
    reach: f32,
    /// The least and most its gun raises, in radians up from level: its turret's joints'
    /// `TurretMaxXRotation` and `TurretMinXRotation` together, which count upward as negative.
    raise: (f32, f32),
}

impl Lob {
    /// How many seconds it flies to land this far off along the ground and this much higher,
    /// and how high its arc rises over the straight line there. None if no angle its gun
    /// raises to lands it there, when GAME.EXE does not fire. Of two angles that do, it takes
    /// the one nearer the middle of its gun's.
    fn flight(self, flat: f32, rise: f32) -> Option<(f32, f32)> {
        let g = BULLET_GRAVITY;
        let speed_squared = self.reach * g;
        let flat = flat.max(1.0);
        let level = flat * speed_squared;
        let low = g * flat * flat;
        let root = (level * level - low * (low + 2.0 * rise * speed_squared)).sqrt();
        let (least, most) = self.raise;
        let middle = (least + most) / 2.0;
        let angle = [(level + root) / low, (level - root) / low]
            .map(f32::atan)
            .into_iter()
            .filter(|angle| (least..most).contains(angle) && *angle != least)
            .min_by(|a, b| (a - middle).abs().total_cmp(&(b - middle).abs()))?;
        let updates = flat / (speed_squared.sqrt() * angle.cos());
        Some((updates / UPDATES_PER_SECOND, g * updates * updates / 8.0))
    }
}

/// How what this unit fires is lobbed, if it is a `Trajectory` bullet.
pub fn lob_of(unit: &Unit) -> Option<Lob> {
    let (tiles, least, most): (f32, f32, f32) = match (unit.role, unit.weapon) {
        // Its `ORMortarInfBigGun` fires `Mortar_B`.
        (Role::OrMortar, WeaponKind::Mortar) => (15.0, 30.0, 90.0),
        // Its `HKInkVineGun` fires `InkVine_B`.
        (Role::HkInkVine, WeaponKind::Mortar) => (20.0, 20.0, 90.0),
        // Its `ORKobraDeployedGun` fires `KobraHowitzer_B`.
        (Role::OrKobra, WeaponKind::Siege) => (16.0, -30.0, 90.0),
        // Its `ORGasTurretBase` raises nothing; its `ORGasTurretGun` fires `Gas_B`.
        (Role::OrGasTurret, WeaponKind::Cistern) => (14.0, -50.0, 50.0),
        // Its `TLLeechGun` fires `Leech_B`.
        (Role::TlLeech, WeaponKind::Leech) => (7.0, -90.0, 90.0),
        // The megacannons' `IXMegaTurretGun` and `GUMegaTurretGun`, their plasma's `MaxRange`.
        (Role::Extra(extra), WeaponKind::MegaPlasma) if extra.rules_name() == "GUMegaCannon" => {
            (255.0, 50.0, 90.0)
        }
        (_, WeaponKind::MegaPlasma) => (255.0, 10.0, 90.0),
        _ => return None,
    };
    Some(Lob {
        reach: tiles * CELL_SIDE,
        raise: (least.to_radians(), most.to_radians()),
    })
}

pub fn bullet_of(unit: &Unit) -> Bullet {
    use Warhead::*;
    let own = match (unit.role, unit.weapon) {
        (Role::AtSniper, WeaponKind::Sniper) => Some(Bullet::new(600, Cal50, 76)),
        (Role::FrFremen, WeaponKind::Sniper) => Some(Bullet::new(600, Cal50, 40)),
        (Role::AtKindjal | Role::Engineer, WeaponKind::Pistol) => Some(Bullet::new(100, Lmg, 50)),
        (Role::OrMortar, WeaponKind::Pistol) => Some(Bullet::new(100, Lmg, 45)),
        (Role::AtKindjal, _) => Some(Bullet::new(500, Gun80mm, 50)),
        (Role::OrMortar, WeaponKind::Mortar) => Some(
            Bullet::new(375, Howitzer, 45)
                .bursts(64.0)
                .even()
                .friendly(50),
        ),
        (Role::GuMaker, _) => Some(Bullet::new(600, Howitzer, 30).bursts(96.0).even()),
        // Its `GUNIABTankGun` fires `NiabBullet_B`, which strikes at once.
        (Role::GuNiabTank, WeaponKind::Bullet) => Some(Bullet::new(1250, Heat, 100)),
        // The Fedaykin's `FRADVFremenGun` fires `SoundInf_B`, weaker and shorter.
        (Role::FrAdvFremen, WeaponKind::Sonic) => {
            Some(Bullet::new(238, Sound, 40).flies(20.0, 0.0).friendly(50))
        }
        // The elite Sardaukar's `IMADVSardaukarGun` fires `InfLaser_B`, and its
        // `IMADVSardaukarKnife` stabs with `Stab_B`.
        (Role::ImAdvSardaukar, WeaponKind::Laser) => Some(Bullet::new(300, Laser, 50).laser()),
        (Role::ImAdvSardaukar, WeaponKind::Pistol) => Some(Bullet::new(1000, Stab, 34)),
        // A worm rider bites with its `WormRiderGun`'s `Worm_b`.
        (Role::WormRider, WeaponKind::Bullet) => Some(Bullet::new(1000, Heat, 100)),
        // Its `IXProjectorTurretGun` fires `LMG_B`.
        (Role::IxProjector, WeaponKind::Bullet) => Some(Bullet::new(219, Lmg, 30)),
        (Role::OrKobra, WeaponKind::Cannon) => {
            Some(Bullet::new(300, Howitzer, 30).bursts(64.0).friendly(50))
        }
        (Role::AtTrike | Role::OrDustScout, _) => Some(Bullet::new(350, Lmg, 50)),
        (Role::HkBuzzsaw, WeaponKind::Bullet) => Some(Bullet::new(350, Lmg, 40)),
        (Role::HkFlame, WeaponKind::Flame) => Some(Bullet::new(125, Flame, 60)),
        (Role::HkFlameTurret, _) => Some(Bullet::new(500, Flame, 30)),
        (Role::HkDevastator, WeaponKind::Rockets) => {
            Some(Bullet::new(600, DevRocket, 80).flies(28.0, 0.3))
        }
        (Role::AtOrni, _) => Some(Bullet::new(200, HeatAir, 30).flies(28.0, 0.3)),
        (Role::Extra(extra), WeaponKind::Missile) if extra.rules_name() == NIAP => {
            Some(Bullet::new(300, HeatAir, 30).flies(28.0, 0.3))
        }
        (Role::HkTrooper, _) => Some(Bullet::new(375, HeatInf, 100).flies(20.0, 0.3)),
        // Its `ORAATrooperGun` fires the same `HEATInf_B`, but every 40 updates.
        (Role::OrAaTrooper, _) => Some(Bullet::new(375, HeatInf, 40).flies(20.0, 0.3)),
        (Role::OrApc, _) => Some(Bullet::new(200, Heat, 50).flies(28.0, 0.3)),
        (Role::AtMongoose, _) => Some(Bullet::new(425, Heat, 30).flies(28.0, 0.3)),
        (Role::ImSardaukar, _) => Some(Bullet::new(600, Hmg, 20)),
        (Role::TlContaminator, _) => Some(Bullet::new(10, Whole, 30)),
        // Its bombs, the original's EITSBomb_B.
        (Role::OrEits, _) => Some(Bullet::new(400, Howitzer, 30).bursts(64.0)),
        // Its six rockets, the original's HEATADP_B.
        (Role::OrAdp, _) => Some(
            Bullet::new(480, HeatAir, 30)
                .flies(28.0, 0.9)
                .homing_after(5),
        ),
        _ => None,
    };
    own.unwrap_or_else(|| unit.weapon.bullet())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Missile {
    pub position: Point,
    /// A unit vector.
    pub direction: Point,
    weapon: WeaponKind,
    target_id: u32,
    /// Where it is headed if it was fired at a place and not a unit.
    place: Option<Point>,
    shooter: Shooter,
    fuel: f32,
    /// How many seconds it has been flying.
    flown: f32,
    /// Its number among the missiles fired, none other's in the battle.
    number: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    start: Point,
    landing: Point,
    elapsed: f32,
    duration: f32,
    arc: f32,
    weapon: WeaponKind,
    /// Fired by order at a place or a friend, it spares nobody.
    hurts_all: bool,
    shooter: Shooter,
}

impl Missile {
    pub fn is_plasma(&self) -> bool {
        self.weapon == WeaponKind::Plasma
    }

    /// Whether it is a sonic wave.
    pub fn is_sonic(&self) -> bool {
        self.weapon == WeaponKind::Sonic
    }

    /// What fired it, for how it looks.
    pub fn gun(&self) -> Gun {
        self.shooter.gun
    }

    /// How many seconds it has been flying.
    pub fn flown(&self) -> f32 {
        self.flown
    }
}

impl Shell {
    /// Where it is along its ballistic arc.
    pub fn position(&self) -> Point {
        self.position_at(self.elapsed)
    }

    /// What fired it, for how it looks.
    pub fn gun(&self) -> Gun {
        self.shooter.gun
    }

    /// How many seconds it has been flying.
    pub fn flown(&self) -> f32 {
        self.elapsed
    }

    /// The points of its arc it has just passed, nearest first, if it shows them.
    pub fn tracer(&self) -> Option<[Point; 4]> {
        matches!(self.weapon, WeaponKind::Bombard | WeaponKind::Siege).then(|| {
            std::array::from_fn(|i| {
                let behind = TRACER_SECONDS * (i as f32 + 1.0) / 4.0;
                self.position_at((self.elapsed - behind).max(0.0))
            })
        })
    }

    fn position_at(&self, elapsed: f32) -> Point {
        let t = elapsed / self.duration;
        let along = |a: f32, b: f32| a + (b - a) * t;
        (
            along(self.start.0, self.landing.0),
            along(self.start.1, self.landing.1) + 4.0 * self.arc * t * (1.0 - t),
            along(self.start.2, self.landing.2),
        )
    }

    /// The spot under it, for its shadow.
    #[cfg(test)]
    pub fn landing(&self) -> Point {
        self.landing
    }

    /// Whether it is an Eye in the Sky's bomb.
    pub fn is_bomb(&self) -> bool {
        self.weapon == WeaponKind::Bomb
    }

    /// Where it was a moment ago, to show which way it is going.
    pub fn a_moment_ago(&self) -> Point {
        self.position_at((self.elapsed - 0.05).max(0.0))
    }

    /// How far round a cistern has tumbled on its way, if this is one.
    pub fn cistern_turn(&self) -> Option<f32> {
        (self.weapon == WeaponKind::Cistern).then_some(self.elapsed * CISTERN_TUMBLE)
    }

    /// Whether a cistern in flight has just touched someone it is meant to hurt.
    fn bursts_on(&self, unit: &Unit, teams: &Relations) -> bool {
        unit.alive
            && unit.is_grounded()
            && unit.id != self.shooter.id
            && (self.hurts_all || are_enemies(teams, self.shooter.owner, unit.owner))
            && distance(self.position(), unit.center()) <= unit.radius()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub from: Point,
    pub to: Point,
    pub life: f32,
    /// A repair vehicle at work, not a laser.
    pub repair: bool,
}

/// A puff of fire or gas, spreading from where it was sprayed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spray {
    pub from: Point,
    pub heading: f32,
    pub reach: f32,
    pub half_angle: f32,
    pub gas: bool,
    /// From 1 when it is sprayed down to 0.
    pub life: f32,
}

/// A shot from a gun on its way to where it hit, seen for just a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunStreak {
    pub from: Point,
    pub to: Point,
    /// From 1 when it is fired down to 0.
    pub life: f32,
}

/// An aircraft shot down, falling with the way it had on it until it hits the ground. It is out
/// of the battle already: nothing can hit it, and it does nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wreck {
    /// As it looks right now.
    pub unit: Unit,
    /// Along x, up and along z, in world units per second.
    velocity: Point,
    /// Radians per second it tumbles.
    spin: f32,
    /// How many puffs of smoke it has yet to leave, short of a whole one.
    owed: f32,
}

/// The burst of light where a gun is fired.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flare {
    pub at: Point,
    /// The way the shot went, as a unit vector, which is the way its flames lick.
    pub direction: Point,
    pub size: f32,
    /// From 1 when it is fired down to 0.
    pub life: f32,
}

/// Which gun a shot came from, for how it looks: what fired it, of which house, with which of
/// its weapons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gun {
    pub role: Role,
    pub house: Faction,
    pub weapon: WeaponKind,
}

/// A gun's muzzle flash, or its shot's hit, played out where it happened. It is only a sight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    pub at: Point,
    /// The way the shot went, as a unit vector.
    pub direction: Point,
    /// How many seconds since it happened.
    pub age: f32,
    /// Whether it is where the shot hit, not where it was fired from.
    pub hit: bool,
    pub gun: Gun,
}

/// How long a muzzle flash or a hit is kept, as long as the longest of the original's plays.
const EFFECT_SECONDS: f32 = 1.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub at: Point,
    pub radius: f32,
    /// From 1 when it goes off down to 0.
    pub life: f32,
}

/// Lava going up from a vent. It is only a sight: it hurts nobody.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eruption {
    pub at: Point,
    /// From 1 when it starts down to 0.
    pub life: f32,
    /// How many particles it has yet to throw, short of a whole one.
    owed: f32,
}

impl Eruption {
    /// How hard it is going, from 0 as it starts and ends up to 1 halfway through.
    pub fn strength(&self) -> f32 {
        (self.life * (1.0 - self.life) * 4.0).max(0.0)
    }
}

#[cfg(test)]
impl Eruption {
    /// One halfway through, burning its brightest.
    pub fn at_for_test(at: Point) -> Self {
        Eruption {
            at,
            life: 0.5,
            owed: 0.0,
        }
    }
}

/// A spark or a puff of smoke thrown out by an explosion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub position: Point,
    velocity: Point,
    /// How wide it is, in world units.
    pub size: f32,
    /// Smoke drifts up and darkens; a spark glows and falls.
    pub smoke: bool,
    /// A flame glows like a spark, but rises.
    flame: bool,
    /// From 1 when it is thrown out down to 0.
    pub life: f32,
    /// How much life it loses each second.
    fade: f32,
}

/// A little whirlwind wandering over the land. It is only a sight: it hurts nobody.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tornado {
    pub at: Point,
    heading: f32,
    /// From 1 when it spins up down to 0.
    pub life: f32,
    /// How much life it loses each second.
    fade: f32,
    /// Keeps tornados from all turning alike.
    pub phase: f32,
}

impl Tornado {
    /// How many seconds it has been about.
    pub fn age(&self) -> f32 {
        (1.0 - self.life) / self.fade
    }

    /// How many seconds it has left.
    pub fn left(&self) -> f32 {
        self.life / self.fade
    }
}

/// One tongue of a flame turret's blast, adding its light to what is behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flamelet {
    pub position: Point,
    velocity: Point,
    /// How wide it is, in world units.
    pub size: f32,
    /// How near the middle of the cone it set off: 1 right down the middle, 0 at the edge.
    pub heat: f32,
    /// From 1 when it is made down to 0.
    pub life: f32,
    /// How much life it loses each second.
    fade: f32,
}

/// One of a Devastator's rockets, waiting for its turn to leave the rack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WalkerRocket {
    walker_id: u32,
    tube: usize,
    /// Seconds until it goes.
    wait: f32,
    target_id: u32,
    place: Option<Point>,
}

/// What is left where a cistern burst: it chokes infantry until it thins out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GasCloud {
    center: Point,
    /// Seconds left.
    life: f32,
    /// Thrown by order at a place or a friend, it spares nobody.
    hurts_all: bool,
    shooter: Shooter,
}

/// A soft wisp hanging in the air: vapor off a wing, or dust off the sand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wisp {
    pub position: Point,
    velocity: Point,
    /// How wide it is, in world units.
    pub size: f32,
    pub color: [f32; 3],
    /// From 1 when it is made down to 0.
    pub life: f32,
    /// How much life it loses each second.
    fade: f32,
    /// How much its color changes each second.
    shift: [f32; 3],
}

/// How long the pieces of a destroyed vehicle stay in the air and on the ground.
pub const SHATTER_SECONDS: f32 = 2.4;
const SHATTERS_AT_MOST: usize = 16;

/// A destroyed vehicle coming apart, its model's triangles flying from where it stood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shatter {
    /// What it was, for its model.
    pub unit: Unit,
    pub age: f32,
}

/// How many pieces of its rules' `Debris` the original throws from a unit or a building
/// whose health runs out.
const DEBRIS_THROWN: usize = 10;
/// The original's debris, in world units and degrees an update: how fast a piece is thrown,
/// how far from straight up and how fast it spins at most, how much it is pulled down and
/// slowed each update, how much of its speed down it keeps bouncing off the ground and how
/// slow a bounce lets it lie, and how much of its spin it keeps each update.
const DEBRIS_SPEED: (f32, f32) = (12.0, 50.0);
const DEBRIS_TILT: u32 = 50;
const DEBRIS_SPIN: (u32, u32) = (2, 8);
const DEBRIS_GRAVITY: f32 = 2.0;
const DEBRIS_DRAG: f32 = 0.07;
const DEBRIS_BOUNCE: f32 = 0.1;
const DEBRIS_RESTS_BELOW: f32 = 0.5;
const DEBRIS_SPIN_KEPT: [f32; 2] = [0.9996, 0.9997];
/// How long a piece flies at most, in updates: from the first for as many more.
const DEBRIS_UPDATES: (u32, u32) = (10, 20);
/// How near the ground a piece has come down on it, and how far above it it is put then.
const DEBRIS_GROUNDED: f32 = 0.1;
const DEBRIS_LIFTED: f32 = 0.2;

/// A piece of debris thrown from something destroyed, tumbling as it flies, an update at a
/// time as the original moves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DebrisPiece {
    pub debris: Debris,
    /// Where it is, and where it was an update before.
    at: Point,
    before: Point,
    /// Its own ways [along, up, across] in the world, and as they were an update before.
    ways: [[f32; 3]; 3],
    ways_before: [[f32; 3]; 3],
    /// World units an update.
    velocity: Point,
    /// Degrees an update it turns about the world's x and about the world's up.
    spin: [f32; 2],
    /// Updates it has yet to fly.
    left: u32,
    /// Seconds since its last update.
    since: f32,
}

impl DebrisPiece {
    /// Where it is now and its ways [along, up, across], on its way from its last update to
    /// the next.
    pub fn place(&self) -> (Point, [[f32; 3]; 3]) {
        let t = (self.since * UPDATES_PER_SECOND).min(1.0);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let (a, b) = (self.before, self.at);
        let ways =
            [0, 1, 2].map(|w| [0, 1, 2].map(|i| mix(self.ways_before[w][i], self.ways[w][i])));
        ((mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2)), ways)
    }

    /// One update of its flight. It is gone once its time is up, it is off the map, or it
    /// has come down to bounce too slowly.
    fn update(&mut self, terrain: &Terrain) -> bool {
        if self.left == 0 {
            return false;
        }
        self.left -= 1;
        let v = &mut self.velocity;
        v.1 -= DEBRIS_GRAVITY;
        *v = (
            v.0 * (1.0 - DEBRIS_DRAG),
            v.1 * (1.0 - DEBRIS_DRAG),
            v.2 * (1.0 - DEBRIS_DRAG),
        );
        let (x, mut y, z) = (self.at.0 + v.0, self.at.1 + v.1, self.at.2 + v.2);
        if !terrain.on_map(x, z) {
            return false;
        }
        let ground = terrain.height_at(x, z);
        if y < ground + DEBRIS_GROUNDED {
            y = ground + DEBRIS_LIFTED;
            if v.1 <= 0.0 {
                v.1 *= -DEBRIS_BOUNCE;
                if v.1 < DEBRIS_RESTS_BELOW {
                    return false;
                }
            }
        }
        self.before = self.at;
        self.ways_before = self.ways;
        self.at = (x, y, z);
        let [about_x, about_up] = self.spin.map(f32::to_radians);
        self.ways = self
            .ways
            .map(|way| turn_about_up(turn_about_x(way, about_x), about_up));
        self.spin = [0, 1].map(|i| self.spin[i] * DEBRIS_SPIN_KEPT[i]);
        true
    }
}

/// A way turned by an angle about the world's x.
fn turn_about_x([x, y, z]: [f32; 3], angle: f32) -> [f32; 3] {
    let (sin, cos) = angle.sin_cos();
    [x, y * cos - z * sin, y * sin + z * cos]
}

/// A way turned by an angle about the world's up.
fn turn_about_up([x, y, z]: [f32; 3], angle: f32) -> [f32; 3] {
    let (sin, cos) = angle.sin_cos();
    [x * cos + z * sin, y, z * cos - x * sin]
}

/// The joints of a fallen soldier, as `Ragdoll::joints` holds them.
pub const RAGDOLL_HEAD: usize = 0;
pub const RAGDOLL_CHEST: usize = 1;
pub const RAGDOLL_PELVIS: usize = 2;
pub const RAGDOLL_ELBOWS: [usize; 2] = [3, 5];
pub const RAGDOLL_HANDS: [usize; 2] = [4, 6];
pub const RAGDOLL_KNEES: [usize; 2] = [7, 9];
pub const RAGDOLL_FEET: [usize; 2] = [8, 10];
const RAGDOLL_JOINTS: usize = 11;
/// What keeps the joints their distance apart: the bones, and head to pelvis to stiffen the back.
const RAGDOLL_BONES: [(usize, usize); 11] = [
    (0, 1),
    (1, 2),
    (0, 2),
    (1, 3),
    (3, 4),
    (1, 5),
    (5, 6),
    (2, 7),
    (7, 8),
    (2, 9),
    (9, 10),
];
// /// Where each joint is on a soldier as it drops, as [along, up, across] from its feet.
// const RAGDOLL_POSE: [[f32; 3]; RAGDOLL_JOINTS] = [
//     [0.02, 0.6, 0.0],
//     [0.0, 0.5, 0.0],
//     [0.0, 0.3, 0.0],
//     [0.06, 0.38, -0.12],
//     [0.18, 0.38, -0.08],
//     [0.06, 0.38, 0.12],
//     [0.18, 0.38, 0.08],
//     [0.05, 0.16, -0.06],
//     [0.0, 0.03, -0.06],
//     [0.05, 0.16, 0.06],
//     [0.0, 0.03, 0.06],
// ];
/// How long a fallen soldier lies there, the last of it sinking out of sight.
pub const RAGDOLL_SECONDS: f32 = 6.0;
pub const RAGDOLL_SINK_SECONDS: f32 = 1.0;
// const RAGDOLLS_AT_MOST: usize = 60;
const RAGDOLL_GRAVITY: f32 = 678.8;
// /// The share of soldiers thrown by an explosion that go head over heels.
// const RAGDOLL_SALTO_CHANCE: f32 = 0.5;

/// A fallen soldier: joints flung about, held together only by its bones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ragdoll {
    /// Who it was, for how it looks.
    pub unit: Unit,
    pub joints: [Point; RAGDOLL_JOINTS],
    velocities: [Point; RAGDOLL_JOINTS],
    rest: [f32; RAGDOLL_BONES.len()],
    pub age: f32,
}

/// How long a dead soldier's body lies before it is gone, the last of it sinking into the sand.
pub const BODY_SECONDS: f32 = 10.0;
pub const BODY_SINK_SECONDS: f32 = 1.0;
const BODIES_AT_MOST: usize = 60;

/// A dead soldier, dying as it was wounded and then lying where it fell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Who it was, for how it looks.
    pub unit: Unit,
    pub wound: Wound,
    /// Whether it dies the second way of two it has for its wound, if it has two.
    pub second: bool,
    /// Seconds since it fell.
    pub age: f32,
}

/// The most particles of the models' particle systems about at once: GAME.EXE's 2000
/// (0x4b1687); past that, a new one takes the place of one by chance.
const MOTES_AT_MOST: usize = 2000;

/// Whose model gives off particles: a unit's, a dead soldier's, or the construction model of
/// what is going up, by its id; or a sonic wave's, by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Giver {
    Unit(u32),
    Body(u32),
    Site(u32),
    Shot(u32),
}

/// A unit's model as it is at a time of the battle, a dead soldier's as far into his death as
/// he has got, or a shot's as far as it has flown.
#[derive(Clone, Copy, Debug)]
pub enum Posing<'a> {
    Unit(&'a Unit, f32),
    Body(&'a Body),
    Shot(&'a Missile),
}

/// One of the models' particle systems, by its number, started or stopped on a part of a
/// model, by its number in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    pub system: u32,
    pub part: u32,
    pub starts: bool,
}

/// The particle systems a model's animation starts and stops, in turn, and the frame it has
/// come to: none for a model with no systems.
pub type Cues = (Vec<Cue>, Option<u32>);

/// What the models say of their particle systems, once they are read.
pub struct ModelParticles {
    /// What a model's animation sets off going on from the frame it was last at, if it was
    /// looked at before, to the one it is at now.
    pub cues: fn(Posing, Option<u32>) -> Cues,
    /// Where a part of a model is on the battlefield, and the way it gives off particles:
    /// none once the model no longer has that system on it.
    pub nozzle: fn(Posing, u32, u32) -> Option<(Point, Point)>,
    /// A system by its number.
    pub system: fn(u32) -> Option<&'static crate::xbf::ParticleSystem>,
    /// Whether a unit's model has particle systems, which show in place of our own wisps.
    pub has_systems: fn(&Unit) -> bool,
    /// Whether a building going up plays its own construction model, with no welding of ours.
    pub plays_construction: fn(&Unit) -> bool,
}

static MODEL_PARTICLES: std::sync::OnceLock<ModelParticles> = std::sync::OnceLock::new();

/// Has the models give off their particle systems' particles, once they are there to say.
pub fn give_off_particles_with(particles: ModelParticles) {
    let _ = MODEL_PARTICLES.set(particles);
}

/// Whether a unit's model gives off its own particles, so that ours are not given off too.
fn has_systems(unit: &Unit) -> bool {
    MODEL_PARTICLES
        .get()
        .is_some_and(|particles| (particles.has_systems)(unit))
}

/// Whether a building going up plays its own construction model, so that it is not welded.
fn plays_construction(unit: &Unit) -> bool {
    MODEL_PARTICLES
        .get()
        .is_some_and(|particles| (particles.plays_construction)(unit))
}

/// One of a model's particle systems going on one of its parts, as GAME.EXE keeps it
/// (0x4b1cc0): how many updates it waits before it gives off particles again, below 0 for
/// never.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emitter {
    giver: Giver,
    system: u32,
    part: u32,
    wait: i32,
}

impl Emitter {
    fn key(&self) -> (Giver, u32, u32) {
        (self.giver, self.system, self.part)
    }
}

/// A particle given off by one of a model's particle systems, moved as GAME.EXE moves them
/// (0x4b2ca0): along the way it was given off, slowing along it, and falling ever faster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mote {
    pub system: u32,
    pub position: Point,
    velocity: Point,
    /// The way it was given off, which it slows along.
    way: Point,
    slowed: f32,
    fallen: f32,
    /// How many updates it has left.
    life: u32,
    /// How many updates it has been moved for.
    pub moves: u32,
    /// The system it stays on the part of, for one that does.
    held: Option<(Giver, u32, u32)>,
}

#[cfg(test)]
impl Mote {
    /// One of a system's particles that has been moved for so many updates, where it was given
    /// off.
    pub fn for_test(system: u32, moves: u32) -> Self {
        Mote {
            system,
            position: (0.0, 0.0, 0.0),
            velocity: (0.0, 0.0, 0.0),
            way: (1.0, 0.0, 0.0),
            slowed: 0.0,
            fallen: 0.0,
            life: 1,
            moves,
            held: None,
        }
    }
}

/// A palace's superweapon on its way: the palace opening for it, then it going from there to
/// where it was sent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Launch {
    pub weapon: Superweapon,
    /// The palace it leaves, and whose it is.
    shooter: Shooter,
    /// Where it leaves the palace from, and the place on the ground it goes for.
    pub from: Point,
    pub to: Point,
    /// Seconds since its palace began to open for it.
    pub age: f32,
}

impl Launch {
    /// How long it takes from its palace to where it was sent, once out.
    fn flight_seconds(&self) -> f32 {
        let (dx, dz) = (self.to.0 - self.from.0, self.to.2 - self.from.2);
        self.weapon.flight_seconds(dx.hypot(dz))
    }

    /// Where the Death Hand's missile is now and which way it goes, as a unit vector, while
    /// it is on its way: straight up out of its palace's tube, over in an arc as high in the
    /// middle as half the way is long, and straight down onto where it was sent.
    pub fn missile(&self) -> Option<(Point, Point)> {
        if self.weapon != Superweapon::HkDeathHand {
            return None;
        }
        let seconds = self.flight_seconds();
        if self.age >= seconds {
            return None;
        }
        let t = self.age / seconds.max(f32::EPSILON);
        let (from, to) = (self.from, self.to);
        let (dx, dy, dz) = (to.0 - from.0, to.1 - from.1, to.2 - from.2);
        // Each end's handle stands this high over it, which takes the middle half the way up.
        let lift = dx.hypot(dz) * 2.0 / 3.0;
        let along = t * t * (3.0 - 2.0 * t);
        let at = (
            from.0 + dx * along,
            from.1 + dy * along + 3.0 * t * (1.0 - t) * lift,
            from.2 + dz * along,
        );
        // Straight up or down at its ends, still facing the way it goes over the ground.
        let over = (6.0 * t * (1.0 - t)).max(1e-4);
        let way = (
            dx * over,
            dy * over + 3.0 * (1.0 - 2.0 * t) * lift,
            dz * over,
        );
        Some((at, direction_to((0.0, 0.0, 0.0), way)))
    }
}

/// What the superweapons show as they go: each played once where it happens, only a sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// The Death Hand leaving its palace. Its missile is drawn as it flies.
    DeathHandAway,
    /// The Death Hand's `DHBigExplosion`, which a deployed Devastator's bomb goes up in too.
    DeathHandBlast,
    /// The Atreides palace's `ATPalaceBeam` as the hawk leaves.
    HawkBeam,
    /// The hawk coming down where it was sent, `ATHawk`.
    HawkStrike,
    /// The Ordos palace's `ORPalaceLightning` as the lightning leaves.
    PalaceLightning,
    /// The lightning coming down where it was sent, `ORLightning`.
    ChaosStrike,
}

impl Show {
    /// How long it plays, in seconds.
    fn seconds(self) -> f32 {
        match self {
            Show::DeathHandAway => 0.0,
            Show::DeathHandBlast => DEATH_HAND_BLAST_SECONDS,
            Show::HawkBeam | Show::PalaceLightning => PALACE_SHOW_SECONDS,
            Show::HawkStrike => HAWK_STRIKE_SECONDS,
            Show::ChaosStrike => CHAOS_STRIKE_SECONDS,
        }
    }
}

/// One of the superweapons' sights playing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spectacle {
    pub show: Show,
    pub at: Point,
    /// The palace it plays on, which it is drawn turned with, if it plays on one.
    pub palace: Option<u32>,
    /// Seconds since it began.
    pub age: f32,
}

/// The radiation the Death Hand leaves where it lands, its `DeathHandSplat`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stain {
    pub at: Point,
    /// Seconds since it was left.
    pub age: f32,
}

impl Stain {
    /// How much of it shows, from 1 down to 0 as it fades at the end of its life.
    pub fn shown(&self) -> f32 {
        ((DEATH_HAND_SPLAT_SECONDS - self.age) / DEATH_HAND_SPLAT_FADE_SECONDS).clamp(0.0, 1.0)
    }
}

/// A building or a tower destroyed, its model falling apart where it stood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ruin {
    /// The building or tower as it was when it was destroyed.
    pub unit: Unit,
    /// Seconds since.
    pub age: f32,
}

/// The longest a destroyed building's model goes on falling apart: its `Explode` run ends
/// sooner.
const RUIN_SECONDS: f32 = 10.0;

/// Ink an inkvine catapult's shell left on the ground. It is only a sight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splat {
    pub at: Point,
    /// Seconds since it landed.
    pub age: f32,
}

/// The rules' `[InkVineSplat]`, which an inkvine catapult's shell leaves where it lands (its
/// `InkVineExplosion`'s `ExplosionType`): its `Size` in squares, and its `Lifespan` and the
/// `HomingDelay` it fades out over at the end of it, in updates.
pub const SPLAT_SIZE: f32 = 3.0;
const SPLAT_SECONDS: f32 = 1000.0 / UPDATES_PER_SECOND;
const SPLAT_FADE_SECONDS: f32 = 100.0 / UPDATES_PER_SECOND;

impl Splat {
    /// How much of it shows, from 1 down to 0 as it fades at the end of its life.
    pub fn shown(&self) -> f32 {
        ((SPLAT_SECONDS - self.age) / SPLAT_FADE_SECONDS).clamp(0.0, 1.0)
    }
}

/// What a unit lets be heard, as it was then: its firing, or its death.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    pub unit: Unit,
    pub made: Made,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    /// With its second weapon, or second gun, if it has one.
    Fired { second: bool },
    /// As it was wounded, the second way of two if it has two.
    Died { wound: Wound, second: bool },
    /// With its shield going down, or coming up again.
    Shield { up: bool },
    /// As a projector's replica, coming into sight.
    Projected,
}

/// Everything in flight or lingering on the battlefield.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Combat {
    pub missiles: Vec<Missile>,
    /// How many missiles have been fired, which numbers them.
    missiles_fired: u32,
    pub shells: Vec<Shell>,
    pub beams: Vec<Beam>,
    pub flares: Vec<Flare>,
    pub sprays: Vec<Spray>,
    pub blasts: Vec<Blast>,
    pub particles: Vec<Particle>,
    pub wisps: Vec<Wisp>,
    pub flamelets: Vec<Flamelet>,
    gas_clouds: Vec<GasCloud>,
    walker_rockets: Vec<WalkerRocket>,
    pub tornados: Vec<Tornado>,
    /// How long until another tornado may spin up.
    tornado_wait: f32,
    /// Where tornados get their wandering from, apart from the explosions' scatter.
    tornado_random: u32,
    pub eruptions: Vec<Eruption>,
    pub streaks: Vec<GunStreak>,
    /// Muzzle flashes and hits.
    pub effects: Vec<Effect>,
    pub wrecks: Vec<Wreck>,
    pub ragdolls: Vec<Ragdoll>,
    pub bodies: Vec<Body>,
    pub shatters: Vec<Shatter>,
    pub debris: Vec<DebrisPiece>,
    /// Where the next explosion's scatter comes from.
    random: u32,
    /// The palaces' superweapons on their way, the sights they show, and the radiation the
    /// Death Hand leaves.
    pub launches: Vec<Launch>,
    pub spectacles: Vec<Spectacle>,
    pub stains: Vec<Stain>,
    /// The sights begun since they were last taken, to be heard.
    shows_heard: Vec<Spectacle>,
    /// The ink an inkvine catapult's shells leave where they land.
    pub splats: Vec<Splat>,
    /// Buildings and towers destroyed, falling apart.
    pub ruins: Vec<Ruin>,
    /// What has been heard since they were last taken.
    pub noises: Vec<Noise>,
    /// The models' particle systems going, the frames of the models giving them off when last
    /// looked at, the particles they have given off, and how long since the last update they
    /// were moved at.
    emitters: Vec<Emitter>,
    posed: HashMap<Giver, u32>,
    pub motes: Vec<Mote>,
    motes_since: f32,
}

/// What dust thrown up from the land looks like: paler than the land, which would hide it.
pub fn dust_color() -> [f32; 3] {
    paler(battlefield::SAND)
}

/// Dust of this color, paler than it, as it shows up against what it came from.
fn paler(color: [f32; 3]) -> [f32; 3] {
    color.map(|c| c + (1.0 - c) * 0.35)
}

impl Combat {
    /// Where a gun's shot hit, coming this way.
    fn hit_effect(&mut self, at: Point, direction: Point, gun: Gun) {
        self.effects.push(Effect {
            at,
            direction,
            age: 0.0,
            hit: true,
            gun,
        });
    }

    /// A flash on the ground, and sparks and smoke thrown out from a point, more and farther
    /// the bigger it is.
    pub fn explode(&mut self, at: Point, radius: f32) {
        self.blasts.push(Blast {
            at,
            radius,
            life: 1.0,
        });
        let count = ((PARTICLES_PER_RADIUS * radius) as usize + PARTICLES_AT_LEAST)
            .min(PARTICLES_AT_MOST)
            .min(PARTICLES_ALIVE_AT_MOST.saturating_sub(self.particles.len()));
        let mut random = self.random | 1;
        let mut next = || next_random(&mut random);
        for i in 0..count {
            let smoke = i % 3 == 0;
            let angle = next() * TAU;
            let speed = (0.5 + next()) * radius.min(135.8) * if smoke { 0.6 } else { 3.0 };
            let up = if smoke {
                22.63 + next() * 45.25
            } else {
                45.25 + next() * 135.8
            };
            self.particles.push(Particle {
                position: at,
                velocity: (angle.cos() * speed, up, angle.sin() * speed),
                size: (0.5 + next()) * if smoke { 9.956 } else { 3.62 },
                smoke,
                flame: false,
                life: 1.0,
                fade: 1.0 / (PARTICLE_SECONDS * (0.5 + next())),
            });
        }
        self.random = random;
    }

    /// Keeps what erupts throwing lava and smoke.
    fn work_eruptions(&mut self, dt: f32) {
        if self.eruptions.is_empty() {
            return;
        }
        let mut random = self.random | 1;
        let room = ERUPTION_PARTICLES_AT_MOST.saturating_sub(self.particles.len());
        let mut thrown = Vec::new();
        for eruption in &mut self.eruptions {
            eruption.life -= dt / ERUPTION_SECONDS;
            // It gets going, then dies down.
            let strength = eruption.strength();
            eruption.owed += ERUPTION_PARTICLES_PER_SECOND * strength * dt;
            while eruption.owed >= 1.0 {
                eruption.owed -= 1.0;
                if thrown.len() >= room {
                    continue;
                }
                let mut next = || next_random(&mut random);
                let smoke = next() < 0.25;
                let angle = next() * TAU;
                let out = next() * if smoke { 27.15 } else { 99.56 } * (0.4 + strength);
                let up = if smoke {
                    54.31 + next() * 54.31
                } else {
                    (226.3 + next() * 316.8) * (0.5 + 0.5 * strength)
                };
                let spot = (
                    eruption.at.0 + (next() - 0.5) * 45.25,
                    eruption.at.1,
                    eruption.at.2 + (next() - 0.5) * 45.25,
                );
                thrown.push(Particle {
                    position: spot,
                    velocity: (angle.cos() * out, up, angle.sin() * out),
                    size: (0.5 + next()) * if smoke { 31.68 } else { 9.956 },
                    smoke,
                    flame: false,
                    life: 1.0,
                    fade: 1.0 / (LAVA_PARTICLE_SECONDS * (0.5 + next())),
                });
            }
        }
        self.particles.append(&mut thrown);
        self.eruptions.retain(|eruption| eruption.life > 0.0);
        self.random = random;
    }

    /// What is left of a unit going up, more of it the harder it was hit past dead: one blast
    /// that grows with that, and smaller ones around it.
    /// A building or a tower is destroyed: it falls apart where it stood, as its explosion
    /// goes up, the harder it was hit past dead the bigger.
    pub fn fall(&mut self, unit: &Unit) {
        self.ruins.push(Ruin {
            unit: *unit,
            age: 0.0,
        });
        self.explode_destroyed(unit.center(), unit.radius() * 2.0, unit.overkill());
    }

    pub fn explode_destroyed(&mut self, at: Point, radius: f32, overkill: f32) {
        const MOST_OVERKILL: f32 = 2.0;
        let overkill = overkill.min(MOST_OVERKILL);
        self.explode(at, radius * (1.0 + overkill * 1.5));
        let extra = (overkill * 4.0) as usize;
        let mut random = self.random | 1;
        let mut blasts = Vec::with_capacity(extra);
        for _ in 0..extra {
            let mut next = || next_random(&mut random) * 2.0 - 1.0;
            let reach = radius * (1.0 + overkill);
            let spot = (
                at.0 + next() * reach,
                at.1 + (next() + 1.0) * radius * 0.6,
                at.2 + next() * reach,
            );
            blasts.push(spot);
        }
        self.random = random;
        for spot in blasts {
            self.explode(spot, radius * 0.7);
        }
    }

    /// Lets an aircraft fall from where it was shot down, with the way it had on it.
    /// Lets this unit be heard as it is.
    pub fn hear(&mut self, unit: &Unit, made: Made) {
        self.noises.push(Noise { unit: *unit, made });
    }

    pub fn shoot_down(&mut self, unit: &Unit) {
        let mut random = self.random | 1;
        let along = if unit.is_under_way() {
            unit.speed()
        } else {
            0.0
        };
        let (sin, cos) = unit.heading.sin_cos();
        let mut wreck = *unit;
        // It stays alive only for what it looks like: all burnt and on fire.
        wreck.alive = true;
        wreck.health = 1.0;
        wreck.selected = false;
        self.wrecks.push(Wreck {
            unit: wreck,
            velocity: (cos * along, 0.0, sin * along),
            spin: (next_random(&mut random) - 0.5) * 7.0,
            owed: 0.0,
        });
        self.random = random;
    }

    /// Wrecks fall and tumble, trailing smoke, and blow up where they hit the ground.
    fn fall_wrecks(&mut self, terrain: &Terrain, dt: f32) {
        const SMOKE_PER_SECOND: f32 = 26.0;
        if self.wrecks.is_empty() {
            return;
        }
        let mut random = self.random | 1;
        let mut trail = Vec::new();
        let mut hits = Vec::new();
        self.wrecks.retain_mut(|wreck| {
            wreck.velocity.1 -= WRECK_GRAVITY * dt;
            let unit = &mut wreck.unit;
            unit.x += wreck.velocity.0 * dt;
            unit.z += wreck.velocity.2 * dt;
            unit.altitude += wreck.velocity.1 * dt;
            unit.bank += wreck.spin * dt;
            unit.heading += wreck.spin * 0.4 * dt;
            let ground = terrain.height_at(unit.x, unit.z).max(0.0);
            if unit.y + unit.altitude <= ground {
                hits.push((*unit, ground));
                return false;
            }
            wreck.owed += SMOKE_PER_SECOND * dt;
            while wreck.owed >= 1.0 {
                wreck.owed -= 1.0;
                let mut next = || next_random(&mut random);
                trail.push(Particle {
                    position: (unit.x, unit.y + unit.altitude, unit.z),
                    velocity: (
                        next() * 18.1 - 9.051,
                        22.63 + next() * 22.63,
                        next() * 18.1 - 9.051,
                    ),
                    size: (0.6 + next()) * 13.58,
                    smoke: true,
                    flame: false,
                    life: 1.0,
                    fade: 1.0 / (1.3 * (0.6 + next() * 0.8)),
                });
            }
            true
        });
        self.random = random;
        let room = PARTICLES_ALIVE_AT_MOST.saturating_sub(self.particles.len());
        trail.truncate(room);
        self.particles.append(&mut trail);
        for (unit, ground) in hits {
            self.explode((unit.x, ground, unit.z), unit.radius() * 3.0);
            self.hear(
                &unit,
                Made::Died {
                    wound: unit.wound,
                    second: false,
                },
            );
        }
    }

    /// Sparks flying out the way a gun fired, and out of what it hit.
    fn throw_gun_sparks(&mut self, from: Point, to: Point, count: usize, hit: bool) {
        let way = direction_to(from, to);
        let mut random = self.random | 1;
        for i in 0..count + if hit { 4 } else { 0 } {
            let at_muzzle = i < count;
            let mut next = || next_random(&mut random);
            let spread = if at_muzzle { 72.41 } else { 158.4 };
            let speed = if at_muzzle {
                271.5 + next() * 316.8
            } else {
                -(67.88 + next() * 135.8)
            };
            let mut sideways = || (next_random(&mut random) - 0.5) * spread;
            let (sx, sy, sz) = (sideways(), sideways(), sideways());
            let mut next = || next_random(&mut random);
            if self.particles.len() >= PARTICLES_ALIVE_AT_MOST {
                break;
            }
            self.particles.push(Particle {
                position: if at_muzzle { from } else { to },
                velocity: (way.0 * speed + sx, way.1 * speed + sy, way.2 * speed + sz),
                size: (0.6 + next()) * 2.489,
                smoke: false,
                flame: false,
                life: 1.0,
                fade: 1.0 / (0.22 * (0.6 + next())),
            });
        }
        self.random = random;
    }

    /// Moves sparks and smoke along, stopping them at the ground, and drops the spent ones.
    fn fly_particles(&mut self, terrain: &Terrain, dt: f32) {
        for particle in &mut self.particles {
            if !particle.smoke && !particle.flame {
                particle.velocity.1 -= PARTICLE_GRAVITY * dt;
            }
            let (x, y, z) = particle.position;
            let (dx, dy, dz) = particle.velocity;
            let (x, z) = (x + dx * dt, z + dz * dt);
            let ground = terrain.height_at(x, z);
            particle.position = (x, (y + dy * dt).max(ground), z);
            particle.life -= particle.fade * dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    /// A vehicle goes up in a big blast with a fireball, a cloud of smoke and a spray of
    /// sparks, and comes apart.
    pub fn blow_up_vehicle(&mut self, unit: &Unit) {
        const SMOKE: usize = 40;
        const FIRE: usize = 70;
        const SPARKS: usize = 90;
        let center = unit.center();
        let size = unit.radius().max(18.1);
        self.explode_destroyed(center, size * 3.5, unit.overkill());
        self.hear(
            unit,
            Made::Died {
                wound: unit.wound,
                second: false,
            },
        );
        let excess =
            (self.particles.len() + SMOKE + FIRE + SPARKS).saturating_sub(PARTICLES_ALIVE_AT_MOST);
        self.particles.drain(..excess.min(self.particles.len()));
        let mut random = self.random | 1;
        let mut next = || next_random(&mut random);
        // The smoke goes first, so that the fire shows through it.
        for i in 0..SMOKE + FIRE + SPARKS {
            let (smoke, flame) = (i < SMOKE, (SMOKE..SMOKE + FIRE).contains(&i));
            let angle = next() * TAU;
            let (out, rise, width, lasts) = if smoke {
                (22.63 + next() * 67.88, 36.2 + next() * 72.41, 27.15, 1.8)
            } else if flame {
                (45.25 + next() * 181.0, 67.88 + next() * 158.4, 19.01, 0.55)
            } else {
                (271.5 + next() * 497.8, 135.8 + next() * 407.3, 3.394, 0.7)
            };
            let reach = next() * size;
            self.particles.push(Particle {
                position: (
                    center.0 + angle.cos() * reach,
                    center.1,
                    center.2 + angle.sin() * reach,
                ),
                velocity: (angle.cos() * out, rise, angle.sin() * out),
                size: (0.6 + next()) * width,
                smoke,
                flame,
                life: 1.0,
                fade: 1.0 / (lasts * (0.6 + next() * 0.8)),
            });
        }
        self.random = random;
        if self.shatters.len() >= SHATTERS_AT_MOST {
            self.shatters.remove(0);
        }
        self.shatters.push(Shatter {
            unit: *unit,
            age: 0.0,
        });
        self.ruins.push(Ruin {
            unit: *unit,
            age: 0.0,
        });
    }

    /// Something whose health has run out throws the pieces of its rules' `Debris`, each up
    /// and out its own way, as the original throws them.
    pub fn throw_debris(&mut self, unit: &Unit) {
        let Some(debris) = unit.role.debris(unit.house) else {
            return;
        };
        let mut random = self.random | 1;
        let mut whole = |below: u32| (next_random(&mut random) * below as f32) as u32;
        for _ in 0..DEBRIS_THROWN {
            let (slowest, fastest) = DEBRIS_SPEED;
            let speed = slowest + whole(1 << 16) as f32 / 65536.0 * (fastest - slowest);
            let left = DEBRIS_UPDATES.0 + whole(DEBRIS_UPDATES.1);
            let tilt = (whole(2 * DEBRIS_TILT + 1) as f32 - DEBRIS_TILT as f32).to_radians();
            let heading = (whole(359) as f32).to_radians();
            let up = turn_about_up(turn_about_x([0.0, 1.0, 0.0], tilt), heading);
            let along = turn_about_up([1.0, 0.0, 0.0], heading);
            let across = [
                along[1] * up[2] - along[2] * up[1],
                along[2] * up[0] - along[0] * up[2],
                along[0] * up[1] - along[1] * up[0],
            ];
            let spin = [(); 2].map(|_| {
                let degrees = (DEBRIS_SPIN.0 + whole(DEBRIS_SPIN.1)) as f32;
                if whole(2) == 1 { -degrees } else { degrees }
            });
            let at = (unit.x, unit.y + unit.altitude, unit.z);
            let ways = [along, up, across];
            self.debris.push(DebrisPiece {
                debris,
                at,
                before: at,
                ways,
                ways_before: ways,
                velocity: (up[0] * speed, up[1] * speed, up[2] * speed),
                spin,
                left,
                since: 0.0,
            });
        }
        self.random = random;
    }

    /// Leaves a dead soldier's body, to die as it was wounded: burnt or gassed if that is what
    /// last hurt it, else blown up by an explosion that has only just gone off around it, and
    /// otherwise as it was last hurt. It lies where it
    /// fell until it is gone.
    pub fn drop_body(&mut self, unit: &Unit) {
        const FRESH_BLAST: f32 = 0.7;
        const MARGIN: f32 = 27.15;
        let center = unit.center();
        let blast = self
            .blasts
            .iter()
            .filter(|b| b.life >= FRESH_BLAST && distance(b.at, center) <= b.radius + MARGIN)
            .min_by(|a, b| distance(a.at, center).total_cmp(&distance(b.at, center)))
            .map(|b| (b.at, b.radius));
        let mut random = self.random | 1;
        let second = next_random(&mut random) < 0.5;
        self.random = random;
        if self.bodies.len() >= BODIES_AT_MOST {
            self.bodies.remove(0);
        }
        // Burnt or gassed, it dies so, blast or none: its bullet says so.
        let wound = if blast.is_some() && !matches!(unit.wound, Wound::Burnt | Wound::Gassed) {
            Wound::BlownUp
        } else {
            unit.wound
        };
        self.bodies.push(Body {
            unit: *unit,
            wound,
            second,
            age: 0.0,
        });
        self.hear(unit, Made::Died { wound, second });
        // Our own ragdoll, flung about by its bones, before the original's deaths took its
        // place:
        // let (sin, cos) = unit.heading.sin_cos();
        // let [along, up, across] = unit.stretch();
        // let joints = RAGDOLL_POSE.map(|[a, u, c]| {
        //     let (a, u, c) = (a * along, u * up, c * across);
        //     (
        //         unit.x + cos * a - sin * c,
        //         unit.y + u,
        //         unit.z + sin * a + cos * c,
        //     )
        // });
        // let mut random = self.random | 1;
        // let salto = next_random(&mut random) < RAGDOLL_SALTO_CHANCE;
        // let flip_way = if next_random(&mut random) < 0.5 {
        //     1.0
        // } else {
        //     -1.0
        // };
        // let mut wobble = |by: f32| (next_random(&mut random) - 0.5) * by;
        // let velocities: [Point; RAGDOLL_JOINTS] = match blast {
        //     Some((at, radius)) => {
        //         let (dx, dz) = (unit.x - at.0, unit.z - at.2);
        //         let away = dx.hypot(dz);
        //         let (way_x, way_z) = if away > 2.263 {
        //             (dx / away, dz / away)
        //         } else {
        //             (-cos, -sin)
        //         };
        //         let near = (1.0 - distance(at, center) / (radius + MARGIN)).max(0.3);
        //         let throw = 54.31 + 104.1 * near;
        //         let rise = 158.4 + 135.8 * near;
        //         // Turning once around its middle in the time it is in the air.
        //         let spin = if salto {
        //             flip_way * TAU * RAGDOLL_GRAVITY / (2.0 * rise)
        //         } else {
        //             0.0
        //         };
        //         let (axis_x, axis_z) = (-way_z * spin, way_x * spin);
        //         let (hub_x, hub_y, hub_z) = (unit.x, unit.y + 15.84, unit.z);
        //         std::array::from_fn(|i| {
        //             let (x, y, z) = joints[i];
        //             let (out_x, out_y, out_z) = (x - hub_x, y - hub_y, z - hub_z);
        //             // Without a salto, the top half going a little faster still tips it over.
        //             let tumble = if salto {
        //                 1.0
        //             } else {
        //                 0.85 + (y - unit.y) * 0.006629
        //             };
        //             (
        //                 way_x * throw * tumble - axis_z * out_y + wobble(22.63),
        //                 rise * tumble + axis_z * out_x - axis_x * out_z + wobble(22.63),
        //                 way_z * throw * tumble + axis_x * out_y + wobble(22.63),
        //             )
        //         })
        //     }
        //     None => std::array::from_fn(|i| {
        //         let backwards = (joints[i].1 - unit.y - 13.58) * 4.0;
        //         (
        //             -cos * backwards + wobble(22.63),
        //             wobble(13.58),
        //             -sin * backwards + wobble(22.63),
        //         )
        //     }),
        // };
        // self.random = random;
        // let rest = RAGDOLL_BONES.map(|(a, b)| distance(joints[a], joints[b]));
        // if self.ragdolls.len() >= RAGDOLLS_AT_MOST {
        //     self.ragdolls.remove(0);
        // }
        // self.ragdolls.push(Ragdoll {
        //     unit: *unit,
        //     joints,
        //     velocities,
        //     rest,
        //     age: 0.0,
        // });
    }

    /// Lets fallen soldiers fall, their bones holding them together, until the ground stops
    /// them and they have lain there long enough.
    fn flop_ragdolls(&mut self, terrain: &Terrain, dt: f32) {
        const STIFFNESS_PASSES: usize = 5;
        const GROUND_GRIP: f32 = 0.8;
        const JOINT_RADIUS: f32 = 1.584;
        if dt <= 0.0 {
            return;
        }
        self.ragdolls.retain_mut(|doll| {
            doll.age += dt;
            if doll.age >= RAGDOLL_SECONDS {
                return false;
            }
            let before = doll.joints;
            for (joint, velocity) in doll.joints.iter_mut().zip(&mut doll.velocities) {
                velocity.1 -= RAGDOLL_GRAVITY * dt;
                joint.0 += velocity.0 * dt;
                joint.1 += velocity.1 * dt;
                joint.2 += velocity.2 * dt;
            }
            for _ in 0..STIFFNESS_PASSES {
                for (&(a, b), &rest) in RAGDOLL_BONES.iter().zip(&doll.rest) {
                    let (from, to) = (doll.joints[a], doll.joints[b]);
                    let apart = distance(from, to).max(0.004525);
                    let pull = (apart - rest) / apart / 2.0;
                    let way = (to.0 - from.0, to.1 - from.1, to.2 - from.2);
                    let shift = (way.0 * pull, way.1 * pull, way.2 * pull);
                    doll.joints[a] = (from.0 + shift.0, from.1 + shift.1, from.2 + shift.2);
                    doll.joints[b] = (to.0 - shift.0, to.1 - shift.1, to.2 - shift.2);
                }
                for joint in &mut doll.joints {
                    joint.1 = joint
                        .1
                        .max(terrain.height_at(joint.0, joint.2) + JOINT_RADIUS);
                }
            }
            for i in 0..RAGDOLL_JOINTS {
                let (now, was) = (doll.joints[i], before[i]);
                let mut velocity = (
                    (now.0 - was.0) / dt,
                    (now.1 - was.1) / dt,
                    (now.2 - was.2) / dt,
                );
                if now.1 <= terrain.height_at(now.0, now.2) + JOINT_RADIUS + 0.04525 {
                    velocity.0 *= GROUND_GRIP;
                    velocity.2 *= GROUND_GRIP;
                }
                doll.velocities[i] = velocity;
            }
            true
        });
    }

    /// Fires a palace's superweapon at a point on the ground: the palace opens for it, and it
    /// goes from where its model has it leave, or else from the top of the palace.
    pub fn launch_superweapon(&mut self, weapon: Superweapon, palace: &Unit, to: Point) {
        let mut shooter = Shooter::of(palace);
        shooter.bullet = weapon.bullet().0;
        let from = LAUNCH_POINTS
            .get()
            .and_then(|points| points(palace))
            .unwrap_or((
                palace.x,
                palace.y + palace.role.building_top(palace.house),
                palace.z,
            ));
        // It leaves at once, as the rules give it no wait: its palace's sight plays as it goes.
        let show = match weapon {
            Superweapon::HkDeathHand => Show::DeathHandAway,
            Superweapon::AtHawkWeapon => Show::HawkBeam,
            Superweapon::OrBeamWeapon => Show::PalaceLightning,
        };
        self.show(show, from, Some(shooter.id));
        self.launches.push(Launch {
            weapon,
            shooter,
            from,
            to,
            age: 0.0,
        });
    }

    /// The superweapons' sights begun since this was last asked, to be heard.
    pub fn take_shows_heard(&mut self) -> Vec<Spectacle> {
        std::mem::take(&mut self.shows_heard)
    }

    /// Begins one of the superweapons' sights, to be seen and heard.
    fn show(&mut self, show: Show, at: Point, palace: Option<u32>) {
        let spectacle = Spectacle {
            show,
            at,
            palace,
            age: 0.0,
        };
        if show.seconds() > 0.0 {
            self.spectacles.push(spectacle);
        }
        self.shows_heard.push(spectacle);
    }

    /// Takes the palaces' superweapons on: each leaves its palace once that has opened for
    /// it, with its palace's sight, and does what it does where it was sent once it is there.
    fn fly_launches(&mut self, units: &mut [Unit], teams: &Relations, dt: f32) {
        for mut launch in std::mem::take(&mut self.launches) {
            launch.age += dt;
            if launch.age < launch.flight_seconds() {
                self.launches.push(launch);
                continue;
            }
            self.land(&launch, units, teams);
        }
    }

    /// What a palace's superweapon does where it lands. The Death Hand's bomb goes up and
    /// leaves its radiation. The hawk and the lightning hurt the side's enemies under them,
    /// up to what flies there, and mark each of their units the rules give a mark of theirs:
    /// those the hawk marks flee, those the lightning marks turn on their own side.
    fn land(&mut self, launch: &Launch, units: &mut [Unit], teams: &Relations) {
        let at = launch.to;
        let (bullet, radius) = launch.weapon.bullet();
        if launch.weapon == Superweapon::HkDeathHand {
            self.go_up(units, at, launch.shooter, teams);
            self.stains.push(Stain { at, age: 0.0 });
            return;
        }
        let (show, mark): (Show, fn(&mut Unit)) = match launch.weapon {
            Superweapon::AtHawkWeapon => (Show::HawkStrike, Unit::strike_with_hawk),
            _ => (Show::ChaosStrike, Unit::strike_with_chaos),
        };
        self.show(show, at, None);
        let shooter = Shooter {
            bullet,
            ..launch.shooter
        };
        for index in 0..units.len() {
            let unit = units[index];
            let away = (unit.x - at.0).hypot(unit.z - at.2);
            let reach = radius + unit.radius();
            if !unit.alive || away >= reach || !are_enemies(teams, shooter.owner, unit.owner) {
                continue;
            }
            let damage = shooter.damage_to(unit.armour()) * bullet.burst_share(away, reach);
            harm(units, index, damage, shooter, teams);
            if units[index].alive {
                mark(&mut units[index]);
            }
        }
    }

    /// The Death Hand's bomb going up, which a deployed Devastator sets off too: its burst,
    /// sparing its own side, in the Death Hand's explosion.
    fn go_up(&mut self, units: &mut [Unit], at: Point, shooter: Shooter, teams: &Relations) {
        let shooter = Shooter {
            bullet: DEATH_HAND_BOMB,
            ..shooter
        };
        let caught = Caught {
            struck: None,
            hurts_all: false,
            wound: Wound::BlownUp,
        };
        burst(units, at, DEATH_HAND_BLAST_RADIUS, caught, shooter, teams);
        self.show(Show::DeathHandBlast, at, None);
    }

    /// Advances everything by `dt` seconds. Units killed are left marked as not alive.
    pub fn advance(&mut self, units: &mut [Unit], teams: &Relations, terrain: &Terrain, dt: f32) {
        let (steps, step_seconds) = substeps(dt);
        for _ in 0..steps {
            self.step(units, teams, terrain, step_seconds);
        }
        self.set_off_barrels(units, teams);
        self.work_eruptions(dt);
        self.show_wear(units, dt);
        self.fall_wrecks(terrain, dt);
        self.flop_ragdolls(terrain, dt);
        self.bodies.retain_mut(|body| {
            body.age += dt;
            body.age < BODY_SECONDS
        });
        self.splats.retain_mut(|splat| {
            splat.age += dt;
            splat.age < SPLAT_SECONDS
        });
        self.ruins.retain_mut(|ruin| {
            ruin.age += dt;
            ruin.age < RUIN_SECONDS
        });
        self.shatters.retain_mut(|shatter| {
            shatter.age += dt;
            shatter.age < SHATTER_SECONDS
        });
        self.debris.retain_mut(|piece| {
            piece.since += dt;
            while piece.since >= 1.0 / UPDATES_PER_SECOND {
                piece.since -= 1.0 / UPDATES_PER_SECOND;
                if !piece.update(terrain) {
                    return false;
                }
            }
            true
        });
        self.effects.retain_mut(|effect| {
            effect.age += dt;
            effect.age < EFFECT_SECONDS
        });
        self.weld(units, dt);
        self.raise_wisps(units, terrain, dt);
        self.bite_with_drills(units, dt);
    }

    /// Runs the models' particle systems as GAME.EXE does: starts and stops them as the units'
    /// and the dead soldiers' animations come to their cues, `now` being the battle's time,
    /// and once an update has each give off its particles and moves them all (0x4b2190).
    pub fn run_model_particles(&mut self, units: &[Unit], now: f32, dt: f32) {
        if let Some(models) = MODEL_PARTICLES.get() {
            self.run_particles_of(models, units, now, dt);
        }
    }

    /// Runs the particle systems of these models: see `run_model_particles`.
    fn run_particles_of(&mut self, models: &ModelParticles, units: &[Unit], now: f32, dt: f32) {
        // What is going up gives off its construction model's, such as its welding's sparks,
        // and nothing of its own until it is up.
        let (sites, units): (BTreeMap<u32, &Unit>, BTreeMap<u32, &Unit>) = units
            .iter()
            .filter(|unit| unit.alive)
            .map(|unit| (unit.id, unit))
            .partition(|(_, unit)| unit.is_under_construction());
        let bodies: BTreeMap<u32, &Body> = self
            .bodies
            .iter()
            .map(|body| (body.unit.id, body))
            .collect();
        // Of what is fired only a sonic wave gives off its model's: the rest have trails of ours.
        let shots: BTreeMap<u32, &Missile> = self
            .missiles
            .iter()
            .filter(|missile| missile.is_sonic())
            .map(|missile| (missile.number, missile))
            .collect();
        let posing = |giver: Giver| match giver {
            Giver::Unit(id) => units.get(&id).map(|&unit| Posing::Unit(unit, now)),
            Giver::Body(id) => bodies.get(&id).map(|&body| Posing::Body(body)),
            Giver::Shot(number) => shots.get(&number).map(|&shot| Posing::Shot(shot)),
            Giver::Site(id) => sites
                .get(&id)
                .filter(|unit| (models.plays_construction)(unit))
                .map(|&unit| Posing::Unit(unit, now)),
        };
        let givers = units
            .keys()
            .map(|&id| Giver::Unit(id))
            .chain(bodies.keys().map(|&id| Giver::Body(id)))
            .chain(sites.keys().map(|&id| Giver::Site(id)))
            .chain(shots.keys().map(|&number| Giver::Shot(number)));
        for giver in givers {
            let Some(posed) = posing(giver) else {
                continue;
            };
            let (cues, frame) = (models.cues)(posed, self.posed.get(&giver).copied());
            match frame {
                Some(frame) => self.posed.insert(giver, frame),
                None => self.posed.remove(&giver),
            };
            for cue in cues {
                let key = (giver, cue.system, cue.part);
                if !cue.starts {
                    // Stopping takes away the particles it holds on the part then
                    // (0x4b1de0), before a start after it holds a new one there.
                    self.emitters.retain(|emitter| emitter.key() != key);
                    self.motes.retain(|mote| mote.held != Some(key));
                } else if !self.emitters.iter().any(|emitter| emitter.key() == key) {
                    self.emitters.push(Emitter {
                        giver,
                        system: cue.system,
                        part: cue.part,
                        wait: 0,
                    });
                }
            }
        }
        self.emitters
            .retain(|emitter| posing(emitter.giver).is_some());
        self.posed.retain(|&giver, _| posing(giver).is_some());
        // What stayed on a part goes with its system (0x4b3990).
        let emitters = &self.emitters;
        self.motes.retain(|mote| {
            mote.held
                .is_none_or(|held| emitters.iter().any(|emitter| emitter.key() == held))
        });
        self.motes_since += dt;
        while self.motes_since >= 1.0 / UPDATES_PER_SECOND {
            self.motes_since -= 1.0 / UPDATES_PER_SECOND;
            // Where each system's part is now, and which systems are gone from their models.
            let nozzles: HashMap<(Giver, u32, u32), (Point, Point)> = self
                .emitters
                .iter()
                .filter_map(|emitter| {
                    let at = (models.nozzle)(posing(emitter.giver)?, emitter.system, emitter.part)?;
                    Some((emitter.key(), at))
                })
                .collect();
            self.emitters
                .retain(|emitter| nozzles.contains_key(&emitter.key()));
            let random = &mut self.random;
            give_off_motes(
                models,
                &nozzles,
                &mut self.emitters,
                &mut self.motes,
                random,
            );
            move_motes(models, &nozzles, &mut self.motes);
        }
    }

    /// Sparks and dust thrown up from where an MCV is boring its drill into the ground.
    fn bite_with_drills(&mut self, units: &[Unit], dt: f32) {
        const SPARKS_PER_SECOND: f32 = 90.0;
        const DUST_PER_SECOND: f32 = 120.0;
        let biting = |u: &&Unit| u.drill_is_biting() && !plays_construction(u);
        if !units.iter().any(|u| biting(&u)) {
            return;
        }
        let dust = dust_color();
        let mut random = self.random | 1;
        for unit in units.iter().filter(biting) {
            let bite = unit.drill_bite();
            let mut next = || next_random(&mut random);
            for _ in 0..(SPARKS_PER_SECOND * dt + next()) as usize {
                if self.particles.len() >= PARTICLES_ALIVE_AT_MOST {
                    break;
                }
                let (sin, cos) = (next() * TAU).sin_cos();
                let speed = 67.88 + next() * 158.4;
                self.particles.push(Particle {
                    position: bite,
                    velocity: (cos * speed, 67.88 + next() * 158.4, sin * speed),
                    size: (0.5 + next()) * 2.715,
                    smoke: false,
                    flame: false,
                    life: 1.0,
                    fade: 1.0 / (0.25 + next() * 0.35),
                });
            }
            for _ in 0..(DUST_PER_SECOND * dt + next()) as usize {
                if self.wisps.len() >= WISPS_ALIVE_AT_MOST {
                    break;
                }
                let (sin, cos) = (next() * TAU).sin_cos();
                let speed = 36.2 + next() * 72.41;
                self.wisps.push(Wisp {
                    position: bite,
                    velocity: (cos * speed, 36.2 + next() * 81.46, sin * speed),
                    size: 11.31 + next() * 11.31,
                    color: dust,
                    life: 1.0,
                    fade: 0.9 + next() * 0.6,
                    shift: [0.0; 3],
                });
            }
        }
        self.random = random;
    }

    /// Spins up the odd tornado out of the sand, walks those there are over the land, and
    /// throws up dust where each touches the ground. Where there is no sand, as on the
    /// Heighliner's deck, none spins up.
    pub fn stir_tornados(&mut self, terrain: &Terrain, dt: f32) {
        const AT_ONCE: usize = 3;
        const SPEED: f32 = 90.51;
        const DUST_PER_SECOND: f32 = 40.0;
        let mut random = self.tornado_random | 1;
        self.tornado_wait -= dt;
        if self.tornado_wait <= 0.0 && self.tornados.len() < AT_ONCE {
            self.tornado_wait = 4.0 + next_random(&mut random) * 8.0;
            let (x, z) = terrain.random_point(&mut random);
            if terrain.ground_at(x, z) == crate::battlefield::Ground::Sand {
                self.tornados.push(Tornado {
                    at: (x, terrain.height_at(x, z), z),
                    heading: next_random(&mut random) * TAU,
                    life: 1.0,
                    fade: 1.0 / (18.0 + next_random(&mut random) * 16.0),
                    phase: next_random(&mut random) * TAU,
                });
            }
        }
        let dust = dust_color();
        let mut wisps = Vec::new();
        for tornado in &mut self.tornados {
            let mut next = || next_random(&mut random);
            tornado.life -= tornado.fade * dt;
            tornado.heading += (next() - 0.5) * 2.5 * dt;
            let (sin, cos) = tornado.heading.sin_cos();
            let (x, z) = (
                tornado.at.0 + cos * SPEED * dt,
                tornado.at.2 + sin * SPEED * dt,
            );
            if terrain.can_walk(x, z) {
                tornado.at = (x, terrain.height_at(x, z), z);
            } else {
                tornado.heading += PI * (0.5 + next());
            }
            for _ in 0..(DUST_PER_SECOND * dt + next()) as usize {
                let (sin, cos) = (next() * TAU).sin_cos();
                let (reach, swirl) = (9.051 + next() * 27.15, 63.36 + next() * 54.31);
                wisps.push(Wisp {
                    position: (
                        tornado.at.0 + cos * reach,
                        tornado.at.1 + 3.62,
                        tornado.at.2 + sin * reach,
                    ),
                    velocity: (
                        -sin * swirl + cos * 22.63,
                        22.63 + next() * 40.73,
                        cos * swirl + sin * 22.63,
                    ),
                    size: 8.146 + next() * 8.146,
                    color: dust,
                    life: 1.0,
                    fade: 1.0 + next() * 0.7,
                    shift: [0.0; 3],
                });
            }
        }
        self.tornados.retain(|t| t.life > 0.0);
        self.tornado_random = random;
        wisps.truncate(WISPS_ALIVE_AT_MOST.saturating_sub(self.wisps.len()));
        self.wisps.append(&mut wisps);
    }

    /// Lets the wisps in the air drift and thin, and adds vapor behind the wing ends of the
    /// carryalls under way, smoke out of exhaust pipes and stacks, dust behind what rolls over
    /// the sand, and clouds of it in front of harvesters scooping it up.
    fn raise_wisps(&mut self, units: &[Unit], terrain: &Terrain, dt: f32) {
        const VAPOR_PER_SECOND: f32 = 30.0;
        const DUST_PER_SECOND: f32 = 14.0;
        const EXHAUST_PER_SECOND: f32 = 9.0;
        const HARVEST_DUST_PER_SECOND: f32 = 45.0;
        // The beacon's effect: 25 puffs a second rising 5 a frame, starting white and losing
        // 17 of red and blue and 7 of green, out of 255, and 17 of how much shows, each frame.
        const FLARE_PER_SECOND: f32 = 25.0;
        const FLARE_RISE: f32 = 5.0 * 25.0;
        const FLARE_FADE: f32 = 17.0 * 25.0 / 255.0;
        const FLARE_SHIFT: [f32; 3] = [-FLARE_FADE, -7.0 * 25.0 / 255.0, -FLARE_FADE];
        const VAPOR: [f32; 3] = [0.94, 0.96, 1.0];
        for wisp in &mut self.wisps {
            wisp.position.0 += wisp.velocity.0 * dt;
            wisp.position.1 += wisp.velocity.1 * dt;
            wisp.position.2 += wisp.velocity.2 * dt;
            wisp.life -= wisp.fade * dt;
            for (channel, shift) in wisp.color.iter_mut().zip(wisp.shift) {
                *channel = (*channel + shift * dt).clamp(0.0, 1.0);
            }
        }
        self.wisps.retain(|w| w.life > 0.0);
        // What a model's own particle systems give off in its place is not given off too.
        let leaves_vapor = |u: &Unit| {
            matches!(u.role, Role::AdvCarryall | Role::Carryall) && u.is_moving() && !has_systems(u)
        };
        let smokes = |u: &Unit| {
            u.role == Role::Factory
                && u.house == Faction::Harkonnen
                && u.alive
                && !u.is_under_construction()
                && !has_systems(u)
        };
        let stacks_smoke = |u: &Unit| {
            u.role == Role::Refinery && u.alive && !u.is_under_construction() && !has_systems(u)
        };
        let raises_dust = |u: &Unit| u.role.rolls() && u.is_moving() && !terrain.is_rock(u.x, u.z);
        let flares = |u: &Unit| u.alive && u.flare_top().is_some() && !has_systems(u);
        let eats = |u: &Unit| u.is_harvesting() && !terrain.is_rock(u.x, u.z);
        if !units.iter().any(|u| {
            leaves_vapor(u)
                || raises_dust(u)
                || smokes(u)
                || stacks_smoke(u)
                || flares(u)
                || eats(u)
        }) {
            return;
        }
        let dust = dust_color();
        let mut random = self.random | 1;
        let mut wisps = Vec::new();
        for unit in units {
            let mut next = || next_random(&mut random);
            if leaves_vapor(unit) {
                for tip in unit.wing_tips() {
                    for _ in 0..(VAPOR_PER_SECOND * dt + next()) as usize {
                        wisps.push(Wisp {
                            position: tip,
                            velocity: (0.0, -4.525, 0.0),
                            size: 3.168 + next() * 2.263,
                            color: VAPOR,
                            life: 1.0,
                            fade: 1.1 + next() * 0.5,
                            shift: [0.0; 3],
                        });
                    }
                }
            }
            if smokes(unit) {
                for _ in 0..(EXHAUST_PER_SECOND * dt + next()) as usize {
                    wisps.push(Wisp {
                        position: unit.exhaust_tip(),
                        velocity: (
                            (next() - 0.5) * 13.58 + 6.788,
                            36.2 + next() * 22.63,
                            (next() - 0.5) * 13.58,
                        ),
                        size: 9.051 + next() * 7.241,
                        color: [0.2 + next() * 0.14; 3],
                        life: 1.0,
                        fade: 0.3 + next() * 0.25,
                        shift: [0.0; 3],
                    });
                }
            }
            if stacks_smoke(unit) {
                for top in unit.stack_tops() {
                    for _ in 0..(EXHAUST_PER_SECOND * dt + next()) as usize {
                        wisps.push(Wisp {
                            position: top,
                            velocity: (
                                (next() - 0.5) * 13.58 + 6.788,
                                45.25 + next() * 27.15,
                                (next() - 0.5) * 13.58,
                            ),
                            size: 9.956 + next() * 8.146,
                            color: [0.22 + next() * 0.14; 3],
                            life: 1.0,
                            fade: 0.25 + next() * 0.2,
                            shift: [0.0; 3],
                        });
                    }
                }
            }
            // A beacon sends up flare puffs from the top of its post as its model's effect has
            // them: white, turning green as they fade out within 15 updates.
            if let Some(top) = unit.flare_top().filter(|_| flares(unit)) {
                for _ in 0..(FLARE_PER_SECOND * dt + next()) as usize {
                    wisps.push(Wisp {
                        position: top,
                        velocity: (
                            (next() - 0.5) * 9.051,
                            FLARE_RISE * (0.8 + next() * 0.4),
                            (next() - 0.5) * 9.051,
                        ),
                        size: 6.788 + next() * 6.788,
                        color: [1.0; 3],
                        life: 1.0,
                        fade: FLARE_FADE,
                        shift: FLARE_SHIFT,
                    });
                }
            }
            if eats(unit) {
                // Thrown up and out in front of the scoop, billowing over the harvester.
                let (sin, cos) = unit.heading.sin_cos();
                let reach = unit.radius() * 1.25;
                for _ in 0..(HARVEST_DUST_PER_SECOND * dt + next()) as usize {
                    let across = (next() - 0.5) * 1.4 * reach;
                    let (out, up) = (next() - 0.3, next());
                    wisps.push(Wisp {
                        position: (
                            unit.x + cos * reach - sin * across,
                            unit.y + 4.525,
                            unit.z + sin * reach + cos * across,
                        ),
                        velocity: (
                            cos * out * 40.73 - sin * across + (next() - 0.5) * 18.1,
                            22.63 + up * 54.31,
                            sin * out * 40.73 + cos * across + (next() - 0.5) * 18.1,
                        ),
                        size: 11.31 + next() * 13.58,
                        color: dust,
                        life: 1.0,
                        fade: 0.6 + next() * 0.5,
                        shift: [0.0; 3],
                    });
                }
            }
            if raises_dust(unit) {
                let (sin, cos) = unit.heading.sin_cos();
                let reach = unit.radius();
                for _ in 0..(DUST_PER_SECOND * dt + next()) as usize {
                    let across = (next() - 0.5) * 2.0 * reach;
                    wisps.push(Wisp {
                        position: (
                            unit.x - cos * reach - sin * across,
                            unit.y + 3.62,
                            unit.z - sin * reach + cos * across,
                        ),
                        velocity: (
                            -cos * 18.1 + (next() - 22.63) * 22.63,
                            13.58 + next() * 22.63,
                            -sin * 18.1 + (next() - 22.63) * 22.63,
                        ),
                        size: 7.241 + next() * 6.336,
                        color: dust,
                        life: 1.0,
                        fade: 1.0 + next() * 0.6,
                        shift: [0.0; 3],
                    });
                }
            }
        }
        self.random = random;
        let room = WISPS_ALIVE_AT_MOST.saturating_sub(self.wisps.len());
        wisps.truncate(room);
        self.wisps.append(&mut wisps);
    }

    /// Sparks and flashes from the few places being welded on what is going up.
    fn weld(&mut self, units: &[Unit], dt: f32) {
        const SPARKS_PER_SECOND: f32 = 110.0;
        let welding = |u: &&Unit| {
            u.is_under_construction()
                && (CONSTRUCTION_UP..=CONSTRUCTION_DOWN).contains(&u.construction_done())
                && !plays_construction(u)
        };
        if !units.iter().any(|u| welding(&u)) {
            return;
        }
        let mut random = self.random | 1;
        for unit in units.iter().filter(welding) {
            for point in unit.weld_points() {
                let mut next = || next_random(&mut random);
                let count = (SPARKS_PER_SECOND * dt + next()) as usize;
                for spark in 0..count {
                    if self.particles.len() >= PARTICLES_ALIVE_AT_MOST {
                        break;
                    }
                    let angle = next() * TAU;
                    let speed = 54.31 + next() * 172.0;
                    let flash = spark == 0;
                    let velocity = if flash {
                        (0.0, 0.0, 0.0)
                    } else {
                        (
                            angle.cos() * speed,
                            36.2 + next() * 144.8,
                            angle.sin() * speed,
                        )
                    };
                    self.particles.push(Particle {
                        position: point,
                        velocity,
                        size: if flash { 9.051 } else { (0.5 + next()) * 2.263 },
                        smoke: false,
                        flame: false,
                        life: 1.0,
                        fade: if flash {
                            1.0 / 0.06
                        } else {
                            1.0 / (0.2 + next() * 0.35)
                        },
                    });
                }
            }
        }
        self.random = random;
    }

    /// What has lost enough of its health smokes, more the worse it is, and past that burns.
    fn show_wear(&mut self, units: &[Unit], dt: f32) {
        const SMOKE_PER_SECOND: f32 = 0.1989;
        const FLAMES_PER_SECOND: f32 = 0.5745;
        if units.iter().all(|u| u.wear() <= SMOKES_PAST) {
            return;
        }
        let mut random = self.random | 1;
        for unit in units.iter().filter(|u| u.wear() > SMOKES_PAST) {
            let wear = unit.wear();
            // Bigger things show it in more places at once.
            let size = unit.radius().max(18.1);
            let smokes = SMOKE_PER_SECOND * wear * size * dt;
            let flames = if wear > BURNS_PAST {
                FLAMES_PER_SECOND * size * dt
            } else {
                0.0
            };
            for (chance, is_flame) in [(smokes, false), (flames, true)] {
                let mut left = chance;
                while left > 0.0 {
                    let mut next = || next_random(&mut random);
                    let throws = next() < left;
                    left -= 1.0;
                    if !throws || self.particles.len() >= WEAR_PARTICLES_AT_MOST {
                        continue;
                    }
                    let angle = next() * TAU;
                    let (sin, cos) = angle.sin_cos();
                    let out = next() * size * 0.5;
                    let (rise, width, lasts) = if is_flame {
                        (54.31 + next() * 45.25, 5.883, 0.55)
                    } else {
                        (31.68 + next() * 31.68, 19.01, 1.9)
                    };
                    self.particles.push(Particle {
                        position: (unit.x + cos * out, unit.pick_height(), unit.z + sin * out),
                        velocity: (cos * 6.788, rise, sin * 6.788),
                        size: (0.6 + next()) * width,
                        smoke: !is_flame,
                        flame: is_flame,
                        life: 1.0,
                        fade: 1.0 / (lasts * (0.6 + next() * 0.8)),
                    });
                }
            }
        }
        self.random = random;
    }

    fn step(&mut self, units: &mut [Unit], teams: &Relations, terrain: &Terrain, dt: f32) {
        self.fire(units, teams, terrain, dt);
        self.fire_walker_launchers(units, teams, dt);
        self.launch_walker_rockets(units, dt);
        self.set_off_or_saboteurs(units, teams);
        self.burst_or_adps(units, teams);
        self.set_off_walkers(units, teams, terrain);
        cut_with_saws(units, teams, dt);
        self.fly_missiles(units, teams, terrain, dt);
        self.fly_shells(units, teams, dt);
        self.fly_launches(units, teams, dt);
        self.give_off_radiation(units, dt);
        fade_up(&mut self.spectacles, dt);
        self.linger_gas(units, teams, dt);
        heal_veterans(units, dt);
        ease_recoil(units, dt);
        fade(&mut self.beams, dt / BEAM_SECONDS, |b| &mut b.life);
        fade(&mut self.flares, dt / FLARE_SECONDS, |f| &mut f.life);
        fade(&mut self.streaks, dt / STREAK_SECONDS, |s| &mut s.life);
        fade(&mut self.sprays, dt / SPRAY_SECONDS, |s| &mut s.life);
        fade(&mut self.blasts, dt / BLAST_SECONDS, |b| &mut b.life);
        self.fly_particles(terrain, dt);
        self.fly_flamelets(dt);
    }

    fn fire(&mut self, units: &mut [Unit], teams: &Relations, terrain: &Terrain, dt: f32) {
        for i in 0..units.len() {
            if !units[i].alive {
                continue;
            }
            units[i].cooldown -= dt;
            units[i].revealed = (units[i].revealed - dt).max(0.0);
            let salvo_over = |unit: &Unit| {
                unit.weapon
                    .salvo()
                    .is_some_and(|(shots, _)| unit.salvo_fired == shots)
            };
            if units[i].cooldown <= 0.0 && salvo_over(&units[i]) {
                units[i].salvo_fired = 0;
            }
            if !units[i].has_rockets()
                || units[i].unpowered
                || units[i].is_under_construction()
                || units[i].theft.is_some()
                || units[i].caught.is_some()
                || !units[i].can_launch()
                || (units[i].is_moving() && !units[i].weapon.fires_on_move())
            {
                continue;
            }
            let must_aim = must_turn_to_fire(&units[i]);
            if !must_aim && units[i].cooldown > 0.0 {
                continue;
            }
            let aim = choose_aim(units, i, teams, terrain);
            let aimed = !must_aim || turn_to_aim(units, i, aim, dt);
            if units[i].cooldown > 0.0 {
                continue;
            }
            let Some(aim) = aim else {
                units[i].cooldown = RETARGET_SECONDS;
                continue;
            };
            if aimed {
                self.shoot(units, i, aim, teams);
            }
        }
    }

    /// Fires a unit's weapon at its aim and starts its reload.
    fn shoot(&mut self, units: &mut [Unit], i: usize, aim: Aim, teams: &Relations) {
        let weapon = units[i].weapon;
        // A Devastator is heard as what leaves it: its plasma, its rockets, or both. A rocket
        // turret's model plays both its launches as its first two rockets go.
        let twin_follows = units[i].role == Role::AtRocketTurret && units[i].salvo_fired % 2 == 1;
        if units[i].role != Role::HkDevastator && !twin_follows {
            let second = units[i].second_tube;
            self.hear(&units[i], Made::Fired { second });
        }
        // A salvo or a spray keeps its own rhythm; anything else reloads as the original's
        // turret does.
        units[i].cooldown = if weapon.salvo().is_some() || weapon.spray_angle().is_some() {
            weapon.cooldown()
        } else {
            bullet_of(&units[i]).reload
        };
        // Firing gives an invisible unit away for a while; a rocket turret's run of firing
        // plays on from its first two rockets, and a spray's, as the original's continuous
        // fire, each time its gun has reloaded.
        let spraying_on = weapon.spray_angle().is_some()
            && REVEAL_SECONDS - units[i].revealed < bullet_of(&units[i]).reload;
        if !twin_follows && !spraying_on {
            units[i].revealed = REVEAL_SECONDS;
        }
        if units[i].role.rocket_load().is_some() {
            units[i].rockets_fired += 1;
        }
        let from = if weapon == WeaponKind::Plasma {
            units[i].gun_tip()
        } else {
            units[i].muzzle()
        };
        let shooter = Shooter::of(&units[i]);
        let (to, target) = match aim {
            Aim::Unit(t) => (units[t].center(), Some(t)),
            Aim::Place(place) => (place, None),
        };
        // Only firing as ordered at a place or a friend can hurt friends.
        let forced = target.is_none_or(|t| units[i].target == Some(Target::Forced(units[t].id)));
        let tip = units[i].gun_tip();
        self.effects.push(Effect {
            at: tip,
            direction: direction_to(tip, to),
            age: 0.0,
            hit: false,
            gun: shooter.gun,
        });
        if let Some(size) = weapon.flare() {
            let at = units[i].gun_tip();
            self.flares.push(Flare {
                at,
                direction: direction_to(at, to),
                size,
                life: 1.0,
            });
            self.streaks.push(GunStreak {
                from: at,
                to,
                life: 1.0,
            });
            self.throw_gun_sparks(at, to, (size / 2.0) as usize + 2, target.is_some());
        }
        match weapon {
            WeaponKind::Bullet
            | WeaponKind::Sniper
            | WeaponKind::Pistol
            | WeaponKind::Cannon
            | WeaponKind::AutoGun
            | WeaponKind::PostGun
            | WeaponKind::TowerGun => {
                strike(units, i, target, to, weapon, teams);
                self.hit_effect(to, direction_to(from, to), shooter.gun);
                // Twin guns take turns.
                units[i].second_tube ^= has_twin_guns(&units[i]);
            }
            WeaponKind::Flame | WeaponKind::Gas => self.spray(units, i, teams, forced),
            WeaponKind::Laser | WeaponKind::RapidLaser => {
                strike(units, i, target, to, weapon, teams);
                self.hit_effect(to, direction_to(from, to), shooter.gun);
                self.beams.push(Beam {
                    from,
                    to,
                    life: 1.0,
                    repair: false,
                });
            }
            WeaponKind::Repair => {
                if let Some(t) = target {
                    let fixed = &mut units[t];
                    fixed.health = (fixed.health + REPAIR_HEALTH).min(fixed.max_health());
                    self.beams.push(Beam {
                        from,
                        to,
                        life: 1.0,
                        repair: true,
                    });
                }
            }
            WeaponKind::Unarmed | WeaponKind::Bomb => {}
            WeaponKind::Missile
            | WeaponKind::AirMissile
            | WeaponKind::Rockets
            | WeaponKind::HeavyRockets
            | WeaponKind::TowerRockets
            | WeaponKind::Plasma
            | WeaponKind::Deviate
            | WeaponKind::Sonic => {
                // From the ground it is launched upward, so that it visibly rises and turns
                // towards its target. From the air it has a clear shot.
                let (dx, dz) = (to.0 - from.0, to.2 - from.2);
                let flat = dx.hypot(dz).max(0.004525);
                let straight = matches!(
                    weapon,
                    WeaponKind::Plasma | WeaponKind::Deviate | WeaponKind::Sonic
                );
                let direction = if units[i].altitude > 0.0 || straight {
                    direction_to(from, to)
                } else if units[i].role == Role::AtRocketTurret {
                    // A tower's missiles leave the way its tubes point.
                    let (rise, out) = units[i].tube_pitch.sin_cos();
                    let (sin, cos) = units[i].heading.sin_cos();
                    (cos * out, rise, sin * out)
                } else {
                    direction_to((0.0, 0.0, 0.0), (dx / flat, 0.8, dz / flat))
                };
                // A Devastator's plasma cannot reach aircraft: only its rockets go after them.
                if weapon.can_target(target.map_or(0.0, |t| units[t].height_as_target())) {
                    if matches!(weapon, WeaponKind::Plasma | WeaponKind::Sonic) {
                        self.hear(&units[i], Made::Fired { second: false });
                    }
                    // A wave goes as far as its range, whatever it meets.
                    let fuel = if weapon == WeaponKind::Sonic {
                        let speed = shooter.bullet.speed.unwrap_or(MISSILE_SPEED);
                        units[i].range() / speed
                    } else {
                        MISSILE_FUEL_SECONDS
                    };
                    // A rocket turret's leave two at once, from one side's two tubes.
                    let froms = units[i].twin_muzzles().map_or(vec![from], Vec::from);
                    for position in froms {
                        self.missiles.push(Missile {
                            position,
                            direction,
                            weapon,
                            target_id: target.map_or(NO_UNIT, |t| units[t].id),
                            place: target.is_none().then_some(to),
                            shooter,
                            fuel,
                            flown: 0.0,
                            number: self.missiles_fired,
                        });
                        self.missiles_fired += 1;
                    }
                }
                units[i].second_tube = !units[i].second_tube;
            }
            WeaponKind::Mortar
            | WeaponKind::Bombard
            | WeaponKind::Siege
            | WeaponKind::Cistern
            | WeaponKind::Leech
            | WeaponKind::MegaPlasma => {
                let flat = (to.0 - from.0).hypot(to.2 - from.2);
                // What is lobbed out of its reach is not fired at all.
                let flight = match lob_of(&units[i]) {
                    Some(lob) => lob.flight(flat, to.1 - from.1),
                    None => {
                        let (speed, arc) = match weapon {
                            WeaponKind::Bombard => (BOMBARD_SPEED, BOMBARD_ARC),
                            _ => (SHELL_SPEED, SHELL_ARC),
                        };
                        Some(((flat / speed).max(0.2), flat * arc))
                    }
                };
                if let Some((duration, arc)) = flight {
                    self.shells.push(Shell {
                        start: from,
                        landing: to,
                        elapsed: 0.0,
                        duration,
                        arc,
                        weapon,
                        hurts_all: forced,
                        shooter,
                    });
                }
            }
        }
        if let Some((shots, wait)) = weapon.salvo() {
            let fired = units[i].salvo_fired;
            if let Some(recoil) = units[i]
                .recoil
                .get_mut(fired)
                .filter(|_| weapon == WeaponKind::Bombard)
            {
                *recoil = 1.0;
            }
            units[i].salvo_fired = fired + 1;
            if fired + 1 == shots {
                units[i].cooldown = wait;
            }
        }
    }

    /// Everyone low enough in the cone in front of a unit gets hurt, if they are enemies of
    /// whoever sprayed it or it was forced to fire there.
    fn spray(&mut self, units: &mut [Unit], sprayer: usize, teams: &Relations, forced: bool) {
        let unit = units[sprayer];
        let Some(half_angle) = unit.weapon.spray_angle() else {
            return;
        };
        let reach = unit.range();
        for &nozzle in spray_ways(&unit) {
            let heading = unit.heading + nozzle;
            for index in 0..units.len() {
                let other = units[index];
                let harmed = forced || are_enemies(teams, unit.owner, other.owner);
                if index == sprayer
                    || !other.alive
                    || !harmed
                    || !unit.weapon.can_target(other.height_as_target())
                {
                    continue;
                }
                let (dx, dz) = (other.x - unit.x, other.z - unit.z);
                let away = dx.hypot(dz);
                // A big target counts from as far around as its side reaches.
                let off_center = turn_between(heading, dz.atan2(dx)).abs();
                let widened = half_angle + (other.radius() / away.max(0.004525)).min(1.0).asin();
                if away <= reach + other.radius() && off_center <= widened {
                    // A spray hits each time it goes round, so each hit is the share of the
                    // original's shot that falls in that time.
                    let mut shooter = Shooter::of(&unit);
                    shooter.power *= unit.weapon.cooldown() / shooter.bullet.reload;
                    hit(units, index, unit.weapon, shooter, teams);
                }
            }
            if unit.role == Role::HkFlameTurret {
                self.gush_flamelets(unit.nozzle(nozzle), heading, reach, half_angle);
                continue;
            }
            self.sprays.push(Spray {
                from: unit.nozzle(nozzle),
                heading,
                reach,
                half_angle,
                gas: unit.weapon == WeaponKind::Gas,
                life: 1.0,
            });
        }
    }

    /// A flame turret's blast: uneven tongues of fire, more of them down the middle of the cone.
    fn gush_flamelets(&mut self, from: Point, heading: f32, reach: f32, half_angle: f32) {
        let mut random = self.random | 1;
        let mut next = || next_random(&mut random);
        let room = FLAMELETS_ALIVE_AT_MOST.saturating_sub(self.flamelets.len());
        for _ in 0..FLAMELETS_PER_GUSH.min(room) {
            let off_center = next() + next() - 1.0;
            let (sin, cos) = (heading + off_center * half_angle).sin_cos();
            let fade = 1.6 + next() * 1.8;
            let speed = reach * fade * (0.7 + next() * 0.4);
            self.flamelets.push(Flamelet {
                position: from,
                velocity: (
                    cos * speed,
                    (FLAMELET_FALLS_TO - from.1) * fade * (0.5 + next()),
                    sin * speed,
                ),
                size: 7.241 + next() * next() * 22.63,
                heat: 1.0 - off_center.abs(),
                life: 1.0,
                fade,
            });
        }
        self.random = random;
    }

    fn fly_flamelets(&mut self, dt: f32) {
        for flamelet in &mut self.flamelets {
            flamelet.position.0 += flamelet.velocity.0 * dt;
            flamelet.position.1 += flamelet.velocity.1 * dt;
            flamelet.position.2 += flamelet.velocity.2 * dt;
            flamelet.life -= flamelet.fade * dt;
        }
        self.flamelets.retain(|f| f.life > 0.0);
    }

    /// A Devastator's rocket launcher, its second weapon, turns on its own and fires on the
    /// move, at aircraft as at the ground, its three rockets one by one, and reloads apart
    /// from its plasma guns, which only stand and fire at the ground.
    fn fire_walker_launchers(&mut self, units: &mut [Unit], teams: &Relations, dt: f32) {
        for i in 0..units.len() {
            let unit = &mut units[i];
            if !unit.alive || unit.role != Role::HkDevastator {
                continue;
            }
            unit.rocket_reload -= dt;
            if unit.rocket_reload > 0.0
                || unit.deployed
                || unit.unpowered
                || unit.theft.is_some()
                || unit.caught.is_some()
            {
                continue;
            }
            let Some(target) = choose_target(units, i, teams) else {
                continue;
            };
            units[i].rocket_reload = WALKER_LAUNCHER_RELOAD_SECONDS;
            units[i].revealed = REVEAL_SECONDS;
            self.hear(&units[i], Made::Fired { second: true });
            self.walker_rockets.extend((0..3).map(|tube| WalkerRocket {
                walker_id: units[i].id,
                tube,
                wait: tube as f32 * WALKER_ROCKET_GAP_SECONDS,
                target_id: units[target].id,
                place: None,
            }));
        }
    }

    /// A Devastator's rockets leave their tubes one by one, for as long as it is alive and
    /// what they are meant for is there.
    fn launch_walker_rockets(&mut self, units: &[Unit], dt: f32) {
        let mut waiting = Vec::with_capacity(self.walker_rockets.len());
        for mut rocket in std::mem::take(&mut self.walker_rockets) {
            rocket.wait -= dt;
            if rocket.wait > 0.0 {
                waiting.push(rocket);
                continue;
            }
            let devastator = units.iter().find(|u| u.alive && u.id == rocket.walker_id);
            let target = units.iter().find(|u| u.alive && u.id == rocket.target_id);
            let (Some(devastator), Some(goal)) = (
                devastator,
                rocket.place.or_else(|| target.map(Unit::center)),
            ) else {
                continue;
            };
            let position = devastator.walker_rocket_tubes()[rocket.tube];
            let (dx, dz) = (goal.0 - position.0, goal.2 - position.2);
            let flat = dx.hypot(dz).max(0.004525);
            self.missiles.push(Missile {
                position,
                direction: direction_to((0.0, 0.0, 0.0), (dx / flat, 0.8, dz / flat)),
                weapon: WeaponKind::Rockets,
                target_id: rocket.target_id,
                place: rocket.place,
                shooter: Shooter::of(devastator),
                fuel: MISSILE_FUEL_SECONDS,
                flown: 0.0,
                number: self.missiles_fired,
            });
            self.missiles_fired += 1;
        }
        self.walker_rockets = waiting;
    }

    /// Lets this much green vapor out over a cloud of gas, on average, drifting at this speed.
    fn vent_gas(&mut self, (x, y, z): Point, amount: f32, speed: f32) {
        let mut random = self.random | 1;
        let mut next = || next_random(&mut random);
        let room = WISPS_ALIVE_AT_MOST.saturating_sub(self.wisps.len());
        for _ in 0..((amount + next()) as usize).min(room) {
            let (sin, cos) = (next() * TAU).sin_cos();
            let away = next().sqrt() * GAS_CLOUD_RADIUS * 0.7;
            let drift = speed * (0.5 + next());
            self.wisps.push(Wisp {
                position: (x + cos * away, y + 4.525 + next() * 22.63, z + sin * away),
                velocity: (cos * drift, 6.788 + next() * 20.36, sin * drift),
                size: 13.58 + next() * 18.1,
                color: [
                    0.25 + next() * 0.3,
                    0.75 + next() * 0.2,
                    0.15 + next() * 0.2,
                ],
                life: 1.0,
                fade: 0.7 + next() * 0.8,
                shift: [0.0; 3],
            });
        }
        self.random = random;
    }

    /// Clouds of gas choke the infantry in them, and keep giving off vapor while they last.
    fn linger_gas(&mut self, units: &mut [Unit], teams: &Relations, dt: f32) {
        for c in 0..self.gas_clouds.len() {
            self.gas_clouds[c].life -= dt;
            let cloud = self.gas_clouds[c];
            let (x, _, z) = cloud.center;
            for index in 0..units.len() {
                let unit = units[index];
                if unit.alive
                    && unit.kind == UnitKind::Infantry
                    && (cloud.hurts_all || are_enemies(teams, cloud.shooter.owner, unit.owner))
                    && (unit.x - x).hypot(unit.z - z) <= GAS_CLOUD_RADIUS
                {
                    let damage = GAS_DAMAGE_PER_SECOND * cloud.shooter.power * dt;
                    units[index].wound = Wound::Gassed;
                    harm(units, index, damage, cloud.shooter, teams);
                }
            }
            self.vent_gas(cloud.center, GAS_VAPOR_PER_SECOND * dt, 13.58);
        }
        self.gas_clouds.retain(|c| c.life > 0.0);
    }

    /// A deployed Devastator destroys itself with the Death Hand's bomb, its `Resource`.
    fn set_off_walkers(&mut self, units: &mut [Unit], teams: &Relations, terrain: &Terrain) {
        for i in 0..units.len() {
            if units[i].alive && units[i].deployed && units[i].role == Role::HkDevastator {
                let (x, z) = (units[i].x, units[i].z);
                let shooter = Shooter::of(&units[i]);
                hurt(&mut units[i], f32::INFINITY);
                let at = (x, terrain.height_at(x, z).max(0.0), z);
                self.go_up(units, at, shooter, teams);
            }
        }
    }

    /// Every barrel destroyed blows up, harming whatever stands around it, friend or foe, and
    /// setting off the barrels next to it in turn. Units killed are not cleared away till
    /// after, so each one dead now died since it was last called.
    fn set_off_barrels(&mut self, units: &mut [Unit], teams: &Relations) {
        let is_barrel = |unit: &Unit| matches!(unit.role, Role::Prop(prop) if prop.blows_up());
        let mut blown = vec![false; units.len()];
        while let Some(i) =
            (0..units.len()).find(|&i| !blown[i] && !units[i].alive && is_barrel(&units[i]))
        {
            blown[i] = true;
            let center = units[i].center();
            let mut shooter = Shooter::of(&units[i]);
            shooter.bullet = BARREL_BOMB;
            for index in 0..units.len() {
                let away = distance(center, units[index].center()) - units[index].radius();
                if units[index].alive && away <= BARREL_BLAST_RADIUS {
                    let damage = shooter.damage_to(units[index].armour());
                    harm(units, index, damage, shooter, teams);
                }
            }
            self.explode(center, BARREL_BLAST_RADIUS);
        }
    }

    /// A deployed saboteur, or an Ixian infiltrator with the same bomb, blows up, harming
    /// everyone around it, friend or foe, and itself most of all.
    fn set_off_or_saboteurs(&mut self, units: &mut [Unit], teams: &Relations) {
        for i in 0..units.len() {
            let bomb = matches!(units[i].role, Role::OrSaboteur | Role::IxInfiltrator);
            if !(units[i].alive && units[i].deployed && bomb) {
                continue;
            }
            let center = units[i].center();
            let mut shooter = Shooter::of(&units[i]);
            shooter.bullet = if units[i].role == Role::IxInfiltrator {
                IX_INFILTRATOR_BOMB
            } else {
                OR_SABOTEUR_BOMB
            };
            hurt(&mut units[i], f32::INFINITY);
            for index in (0..units.len()).filter(|&index| index != i) {
                let away = distance(center, units[index].center()) - units[index].radius();
                if units[index].alive && away <= OR_SABOTEUR_BLAST_RADIUS {
                    let damage = shooter.damage_to(units[index].armour());
                    harm(units, index, damage, shooter, teams);
                }
            }
            self.explode(center, OR_SABOTEUR_BLAST_RADIUS);
        }
    }

    /// An anti-aircraft mine bursts once an enemy aircraft comes near, into rockets that set off every
    /// which way and then all turn to chase it.
    fn burst_or_adps(&mut self, units: &mut [Unit], teams: &Relations) {
        for i in 0..units.len() {
            let mine = units[i];
            if !(mine.alive && mine.role == Role::OrAdp) {
                continue;
            }
            let intruder = units.iter().find(|u| {
                u.alive
                    && u.kind.flies()
                    && !u.is_grounded()
                    && are_enemies(teams, mine.owner, u.owner)
                    && !u.hidden_from(mine.owner, teams)
                    && distance(u.center(), mine.center()) <= OR_ADP_TRIGGER
            });
            let Some(intruder) = intruder else {
                continue;
            };
            let mut random = self.random | 1;
            for _ in 0..OR_ADP_ROCKETS {
                let (sin, cos) = (next_random(&mut random) * TAU).sin_cos();
                let rise = next_random(&mut random) * 1.4 - 0.5;
                self.missiles.push(Missile {
                    position: mine.center(),
                    direction: direction_to((0.0, 0.0, 0.0), (cos, rise, sin)),
                    weapon: WeaponKind::Rockets,
                    target_id: intruder.id,
                    place: None,
                    shooter: Shooter::of(&mine),
                    fuel: MISSILE_FUEL_SECONDS,
                    flown: 0.0,
                    number: self.missiles_fired,
                });
                self.missiles_fired += 1;
            }
            self.random = random;
            // Gone in the burst, in pieces.
            hurt(&mut units[i], mine.health + mine.max_health());
        }
    }

    /// An Eye in the Sky lets its heavy bombs go: each falls freely onto the ground below, a
    /// little out to its own side.
    pub fn drop_bombs(&mut self, eye: &Unit, terrain: &Terrain) {
        let from = (eye.x, eye.y + eye.altitude, eye.z);
        let mut random = self.random | 1;
        for n in 0..EYE_BOMBS {
            let turn = (n as f32 + next_random(&mut random) * 0.7) / EYE_BOMBS as f32 * TAU;
            let out = BOMB_SPREAD * (0.5 + 0.5 * next_random(&mut random));
            let (x, z) = (from.0 + turn.cos() * out, from.2 + turn.sin() * out);
            let landing = (x, terrain.height_at(x, z), z);
            let drop = (from.1 - landing.1).max(4.525);
            // Falling from rest: its height goes down with the square of the time.
            self.shells.push(Shell {
                start: from,
                landing,
                elapsed: 0.0,
                duration: (2.0 * drop / BOMB_GRAVITY).sqrt(),
                arc: drop / 4.0,
                weapon: WeaponKind::Bomb,
                hurts_all: false,
                shooter: Shooter::of(eye),
            });
        }
        self.random = random;
    }

    fn fly_missiles(&mut self, units: &mut [Unit], teams: &Relations, terrain: &Terrain, dt: f32) {
        let mut flying = Vec::with_capacity(self.missiles.len());
        for mut missile in std::mem::take(&mut self.missiles) {
            let target = units
                .iter()
                .position(|u| u.alive && u.id == missile.target_id);
            let heading_for = missile.place.or_else(|| target.map(|t| units[t].center()));
            // Once it is past its homing delay it chases, as fast as its bullet turns: one
            // that does not home keeps going straight the way it was fired.
            let bullet = missile.shooter.bullet;
            if let Some(goal) = heading_for
                && (bullet.homing_delay <= 0.0 || missile.flown >= bullet.homing_delay)
            {
                missile.direction = turn_towards(
                    missile.direction,
                    direction_to(missile.position, goal),
                    bullet.turn * dt,
                );
            }
            let (x, y, z) = missile.position;
            let (dx, dy, dz) = missile.direction;
            let step = bullet.speed.unwrap_or(MISSILE_SPEED) * dt;
            missile.position = (x + dx * step, y + dy * step, z + dz * step);
            missile.fuel -= dt;
            missile.flown += dt;
            if missile.weapon == WeaponKind::Sonic {
                pass_through(units, &missile, (x, y, z), step, teams);
                if missile.fuel > 0.0 {
                    flying.push(missile);
                }
                continue;
            }

            let reached = target.filter(|&t| {
                distance(missile.position, units[t].center()) <= units[t].radius() + MISSILE_FUSE
            });
            let (x, y, z) = missile.position;
            let reached_place = missile.place.is_some_and(|place| {
                distance(missile.position, place) <= MISSILE_FUSE * 2.0
                    || y <= terrain.height_at(x, z)
            });
            if reached_place {
                // Whoever stands at the place it was sent to is hurt, whoever they are.
                for index in 0..units.len() {
                    let reach = MISSILE_BLAST_RADIUS + units[index].radius();
                    if units[index].alive
                        && distance(missile.position, units[index].center()) <= reach
                    {
                        hit(units, index, missile.weapon, missile.shooter, teams);
                    }
                }
                self.explode(missile.position, MISSILE_BLAST_RADIUS);
                self.hit_effect(missile.position, missile.direction, missile.gun());
            } else if let Some(t) = reached {
                hit(units, t, missile.weapon, missile.shooter, teams);
                let blast = bullet.blast.unwrap_or(MISSILE_BLAST_RADIUS);
                if bullet.blast.is_some() {
                    let caught = Caught {
                        struck: Some(t),
                        hurts_all: false,
                        wound: Wound::BlownUp,
                    };
                    burst(
                        units,
                        missile.position,
                        blast,
                        caught,
                        missile.shooter,
                        teams,
                    );
                }
                self.explode(missile.position, blast);
                self.hit_effect(missile.position, missile.direction, missile.gun());
            } else if y <= terrain.height_at(x, z) || missile.fuel <= 0.0 || heading_for.is_none() {
                // A miss: it hits the ground, burns out, or blows itself up where it is once
                // what it was chasing is gone, harming nobody.
                self.explode(missile.position, MISSILE_BLAST_RADIUS * 0.6);
                self.hit_effect(missile.position, missile.direction, missile.gun());
            } else {
                flying.push(missile);
            }
        }
        self.missiles = flying;
    }

    fn fly_shells(&mut self, units: &mut [Unit], teams: &Relations, dt: f32) {
        let mut flying = Vec::with_capacity(self.shells.len());
        for mut shell in std::mem::take(&mut self.shells) {
            shell.elapsed += dt;
            let is_up = shell.elapsed < shell.duration;
            let touched = shell.weapon == WeaponKind::Cistern
                && units.iter().any(|u| shell.bursts_on(u, teams));
            if is_up && !touched {
                flying.push(shell);
                continue;
            }
            let landing = if is_up {
                shell.position()
            } else {
                shell.landing
            };
            if shell.weapon == WeaponKind::Leech {
                land_leech(units, landing, shell.shooter, teams);
                let (bx, by, bz) = shell.position_at((shell.elapsed - 0.05).max(0.0));
                self.hit_effect(landing, direction_to((bx, by, bz), landing), shell.gun());
                continue;
            }
            let blast_radius = shell.shooter.bullet.blast.unwrap_or(SHELL_BLAST_RADIUS);
            // An inkvine catapult's shell burns, its `InkVine_B` being `Burnt`.
            let wound = if shell.shooter.gun.role == Role::HkInkVine {
                Wound::Burnt
            } else {
                shell.weapon.wound()
            };
            let caught = Caught {
                struck: None,
                hurts_all: shell.hurts_all,
                wound,
            };
            burst(units, landing, blast_radius, caught, shell.shooter, teams);
            if shell.weapon == WeaponKind::Cistern {
                self.vent_gas(landing, GAS_VAPOR_AT_BURST, 99.56);
                self.gas_clouds.push(GasCloud {
                    center: landing,
                    life: GAS_CLOUD_SECONDS,
                    hurts_all: shell.hurts_all,
                    shooter: shell.shooter,
                });
            } else {
                self.explode(landing, blast_radius);
            }
            if shell.shooter.gun.role == Role::HkInkVine {
                self.splats.push(Splat {
                    at: landing,
                    age: 0.0,
                });
            }
            let (bx, by, bz) = shell.position_at((shell.elapsed - 0.05).max(0.0));
            let came = direction_to((bx, by, bz), landing);
            self.hit_effect(landing, came, shell.gun());
        }
        self.shells = flying;
    }

    /// The Death Hand's radiation hurts whoever is in it, friend or foe, as its splat sets
    /// off its `DeathHandSplat_B` each update, until the splat is gone.
    fn give_off_radiation(&mut self, units: &mut [Unit], dt: f32) {
        let updates = dt * UPDATES_PER_SECOND;
        let bullet = DEATH_HAND_SPLAT_BULLET;
        for stain in &mut self.stains {
            stain.age += dt;
            for unit in units.iter_mut().filter(|u| u.alive) {
                let away = distance(stain.at, unit.center());
                let reach = DEATH_HAND_SPLAT_RADIUS + unit.radius();
                if away < reach {
                    unit.wound = Wound::Gassed;
                    let share = bullet.burst_share(away, reach);
                    hurt(unit, bullet.damage_to(unit.armour()) * share * updates);
                }
            }
        }
        self.stains
            .retain(|stain| stain.age < DEATH_HAND_SPLAT_SECONDS);
    }
}

/// Ages the superweapons' sights and lets go of those played out.
fn fade_up(spectacles: &mut Vec<Spectacle>, dt: f32) {
    for spectacle in spectacles.iter_mut() {
        spectacle.age += dt;
    }
    spectacles.retain(|spectacle| spectacle.age < spectacle.show.seconds());
}

/// Counts down each item's life and removes those it runs out for.
fn fade<T>(items: &mut Vec<T>, by: f32, life: impl Fn(&mut T) -> &mut f32) {
    items.retain_mut(|item| {
        let life = life(item);
        *life -= by;
        *life > 0.0
    });
}

/// A shot striking at once: its target, or whoever stands at the place it was fired at.
fn strike(
    units: &mut [Unit],
    firing: usize,
    target: Option<usize>,
    at: Point,
    weapon: WeaponKind,
    teams: &Relations,
) {
    let shooter = Shooter::of(&units[firing]);
    if let Some(t) = target {
        hit(units, t, weapon, shooter, teams);
        return;
    }
    for index in 0..units.len() {
        let unit = units[index];
        let touched = distance(at, unit.center()) <= unit.radius() + PLACE_SHOT_SPREAD;
        if index != firing && unit.alive && touched && weapon.can_target(unit.height_as_target()) {
            hit(units, index, weapon, shooter, teams);
        }
    }
}

/// Who a burst catches and how: not the one it hit straight on, if any; everyone alike if it
/// was fired by order; and with what wound.
struct Caught {
    struck: Option<usize>,
    hurts_all: bool,
    wound: Wound,
}

/// A bullet's burst where it goes off: everyone it reaches is hurt, by less the farther out if
/// it falls off. The shooter's enemies take all of that, and its own side and friends the
/// bullet's friendly share, or all of it too if it was fired at them by order.
fn burst(
    units: &mut [Unit],
    at: Point,
    radius: f32,
    caught: Caught,
    shooter: Shooter,
    teams: &Relations,
) {
    for index in (0..units.len()).filter(|&index| Some(index) != caught.struck) {
        let unit = units[index];
        let share = if caught.hurts_all || are_enemies(teams, shooter.owner, unit.owner) {
            1.0
        } else {
            shooter.bullet.friendly
        };
        let away = distance(at, unit.center());
        let reach = radius + unit.radius();
        if unit.alive && share > 0.0 && away < reach {
            let damage =
                shooter.damage_to(unit.armour()) * share * shooter.bullet.burst_share(away, reach);
            units[index].wound = caught.wound;
            harm(units, index, damage, shooter, teams);
        }
    }
}

fn hit(units: &mut [Unit], victim: usize, weapon: WeaponKind, shooter: Shooter, teams: &Relations) {
    // A laser that hits a shield that is up destroys both the shielded and the one that fired,
    // as GAME.EXE's damage (0x563bf8) sets both their health to nothing, `LaserHit` at each.
    if shooter.bullet.laser && units[victim].alive && units[victim].shield_is_up() {
        units[victim].wound = weapon.wound();
        hurt(&mut units[victim], f32::INFINITY);
        if let Some(fired) = units.iter_mut().find(|u| u.alive && u.id == shooter.id) {
            fired.wound = Wound::BlownUp;
            hurt(fired, f32::INFINITY);
        }
        return;
    }
    // The deviator's gas has a machine of another side it hits fight for its own a while, and
    // does it no harm, as GAME.EXE's `Deviate` bullet; what cannot be turned, it hurts.
    let struck = &mut units[victim];
    if weapon == WeaponKind::Deviate
        && struck.alive
        && struck.can_be_deviated()
        && are_enemies(teams, shooter.owner, struck.owner)
    {
        struck.deviate((shooter.owner, shooter.color));
        return;
    }
    let damage = shooter.damage_to(units[victim].armour());
    units[victim].wound = weapon.wound();
    harm(units, victim, damage, shooter, teams);
}

/// A leech come down: on the vehicle it lands on, if that is an enemy's it can feed on, it
/// takes hold, harming it no more for now, as GAME.EXE's `Leech` bullet does; what it cannot
/// feed on, it hurts by its `Damage`.
fn land_leech(units: &mut [Unit], at: Point, shooter: Shooter, teams: &Relations) {
    let struck = (0..units.len())
        .filter(|&i| units[i].alive && !units[i].kind.flies())
        .filter(|&i| distance(at, units[i].center()) <= units[i].radius() + MISSILE_FUSE)
        .min_by(|&a, &b| {
            distance(at, units[a].center()).total_cmp(&distance(at, units[b].center()))
        });
    let Some(index) = struck else {
        return;
    };
    if !are_enemies(teams, shooter.owner, units[index].owner) {
        return;
    }
    if units[index].can_be_leeched() {
        units[index].leech = Some(Leech {
            owner: shooter.owner,
            color: shooter.color,
            life: LEECH_LIFE,
            drained: false,
        });
    } else {
        hit(units, index, WeaponKind::Leech, shooter, teams);
    }
}

/// How far to each side of its line a sonic wave reaches beyond touching: the rules give it no
/// width, so ours is half a tile.
const SONIC_HALF_WIDTH: f32 = CELL_SIDE / 2.0;

/// A sonic wave's passing from where it was over this stretch: everyone it goes through there,
/// but the one who sent it, takes its shot once, as it is `Continuous`; its own side and
/// friends its `FriendlyDamageAmount` of it.
fn pass_through(units: &mut [Unit], wave: &Missile, from: Point, step: f32, teams: &Relations) {
    let (dx, dy, dz) = wave.direction;
    for index in 0..units.len() {
        let unit = units[index];
        if !unit.alive || unit.id == wave.shooter.id {
            continue;
        }
        let (cx, cy, cz) = unit.center();
        let (ox, oy, oz) = (cx - from.0, cy - from.1, cz - from.2);
        let along = ox * dx + oy * dy + oz * dz;
        let aside = distance((ox, oy, oz), (dx * along, dy * along, dz * along));
        if (0.0..step).contains(&along) && aside <= SONIC_HALF_WIDTH + unit.radius() {
            let mut shooter = wave.shooter;
            if !are_enemies(teams, shooter.owner, unit.owner) {
                shooter.power *= shooter.bullet.friendly;
            }
            hit(units, index, wave.weapon, shooter, teams);
        }
    }
}

/// Hurts a unit on someone's account. Whoever kills an enemy gains experience, if they
/// still live. Killing a friend earns nothing.
fn harm(units: &mut [Unit], victim: usize, damage: f32, shooter: Shooter, teams: &Relations) {
    if units[victim].is_replica() {
        units[victim].fade();
        return;
    }
    // Its own side's fire wears out the leech on it, which dies once it has taken its life.
    if let Some(leech) = &mut units[victim].leech
        && shooter.owner == units[victim].owner
    {
        leech.life -= damage;
        if leech.life <= 0.0 {
            units[victim].leech = None;
        }
    }
    let was_alive = units[victim].alive;
    hurt(&mut units[victim], damage);
    units[victim].attacked_by = Some(shooter.id);
    if was_alive && !units[victim].alive && are_enemies(teams, shooter.owner, units[victim].owner) {
        let value = units[victim].role.score();
        if let Some(killer) = units.iter_mut().find(|u| u.alive && u.id == shooter.id) {
            killer.gain_experience(value);
        }
    }
    answer_attacker(units, victim, shooter.id, teams);
}

/// Whoever is shot at by an enemy goes after it, if it has nothing else to do: to fire on it if
/// it can hurt it, or with nothing to fire, to drive over it if it is infantry. A friend it
/// went to mend by itself can wait for that. The player's units on their way somewhere stay on
/// their way, as they were told to; an opponent's are only wandering. What cannot move has only
/// its range to go by, and an attacker faster than it is left alone, to be fired on only while
/// it is in reach.
fn answer_attacker(units: &mut [Unit], victim: usize, attacker_id: u32, teams: &Relations) {
    let unit = units[victim];
    let is_rescuing = matches!(unit.target, Some(Target::Rescue(_)));
    let is_free = (unit.target.is_none() || is_rescuing)
        && unit.theft.is_none()
        && !unit.deployed
        && !unit.kind.is_building()
        && (!unit.is_moving() || !teams.is_played(unit.owner) || is_rescuing);
    if !is_free {
        return;
    }
    let Some(attacker) = units.iter().find(|u| u.id == attacker_id) else {
        return;
    };
    if !unit.can_catch(attacker) {
        return;
    }
    // A soldier close by is sooner driven over than shot at, by what crushes.
    let near = (attacker.x - unit.x).hypot(attacker.z - unit.z) <= crate::units::RUN_DOWN_REACH;
    let runs_over = crate::units::can_run_over(&unit, attacker, teams);
    if runs_over && near {
        units[victim].target = Some(Target::RunOver(attacker_id));
    } else if unit.can_attack(attacker, teams) {
        units[victim].target = Some(Target::Unit(attacker_id));
    } else if runs_over {
        units[victim].target = Some(Target::RunOver(attacker_id));
    }
}

/// Cannons that have recoiled come forward again.
fn ease_recoil(units: &mut [Unit], dt: f32) {
    for recoil in units.iter_mut().flat_map(|u| &mut u.recoil) {
        *recoil = (*recoil - dt / RECOIL_SECONDS).max(0.0);
    }
}

/// Units whose levels let them repair themselves win health back by themselves, up to the
/// most they have.
fn heal_veterans(units: &mut [Unit], dt: f32) {
    for unit in units.iter_mut().filter(|u| u.alive) {
        let (healing, most) = (unit.self_repair(), unit.max_health());
        if healing > 0.0 && unit.health < most {
            unit.health = (unit.health + healing * dt).min(most);
        }
    }
}

/// Takes health off a unit, less for the armour its levels give it.
/// Hurts a unit: its shield first, if it has one up. A replica is not hurt but fades away.
fn hurt(unit: &mut Unit, damage: f32) {
    if unit.is_replica() {
        unit.fade();
        return;
    }
    let harm = damage * unit.harm_taken();
    if unit.shield_takes(harm) {
        return;
    }
    unit.health -= harm;
    if unit.health <= 0.0 {
        unit.alive = false;
        unit.selected = false;
    }
}

/// Everything armed turns to face what it fires at before it fires: soldiers, vehicles,
/// towers and what flies alike. Only what cannot turn does not: a building that is not a tower,
/// something dug in, and the air drone, which fires as it circles past.
fn must_turn_to_fire(unit: &Unit) -> bool {
    // Infantry dug in turn round with their gun, whose turret the original's rules give no
    // way to swing sideways: a Kindjal's `ATKindjalBigGun`, a mortar's `ORMortarInfBigGun`.
    unit.weapon.is_armed()
        && unit.weapon != WeaponKind::Repair
        && (!unit.deployed || swings_gun(unit) || unit.kind == UnitKind::Infantry)
        && unit.role != Role::AtAdp
        && unit.kind != UnitKind::Building
}

/// Whether it swings its gun round on its own, its body staying put: a deployed Kobra, whose
/// raised cannon turns all the way round on its leg, as the original's `ORKobraDeployedGun`.
fn swings_gun(unit: &Unit) -> bool {
    unit.role == Role::OrKobra && unit.deployed
}

/// Which ways from its nose a sprayer's nozzles point.
fn spray_ways(unit: &Unit) -> &'static [f32] {
    if unit.role == Role::HkFlame {
        &FLAME_TANK_NOZZLES
    } else {
        &[0.0]
    }
}

/// Whether it fires two guns side by side in turn.
fn has_twin_guns(unit: &Unit) -> bool {
    matches!(unit.role, Role::HkGunTurret | Role::HkBuzzsaw | Role::AtApc)
}

/// A buzzsaw's blade cuts down the enemy infantry it reaches.
fn cut_with_saws(units: &mut [Unit], teams: &Relations, dt: f32) {
    for i in 0..units.len() {
        if !(units[i].alive && units[i].role == Role::HkBuzzsaw) {
            continue;
        }
        let (sin, cos) = units[i].heading.sin_cos();
        let ahead = SAW_AHEAD * units[i].stretch()[0];
        let blade = (units[i].x + cos * ahead, units[i].z + sin * ahead);
        let shooter = Shooter::of(&units[i]);
        for index in 0..units.len() {
            let other = units[index];
            let reached =
                (other.x - blade.0).hypot(other.z - blade.1) <= SAW_REACH + other.radius();
            if other.alive
                && other.kind == UnitKind::Infantry
                && are_enemies(teams, shooter.owner, other.owner)
                && reached
            {
                harm(units, index, SAW_DAMAGE_PER_SECOND * dt, shooter, teams);
            }
        }
    }
}

/// What a unit fires at this moment.
#[derive(Clone, Copy)]
enum Aim {
    Unit(usize),
    Place(Point),
}

/// The place it was told to attack if that is in range, otherwise as `choose_target`.
fn choose_aim(units: &[Unit], shooter: usize, teams: &Relations, terrain: &Terrain) -> Option<Aim> {
    let unit = &units[shooter];
    if let Some(Target::Place(x, z)) = unit.target {
        let place = (x, terrain.height_at(x, z), z);
        if unit.can_fire_at_ground() && distance(unit.center(), place) <= unit.range() {
            return Some(Aim::Place(place));
        }
    }
    choose_target(units, shooter, teams).map(Aim::Unit)
}

/// Turns whatever must face its aim towards what it would fire at. A tower with nothing to fire at
/// keeps looking slowly around. Returns whether it now points at its aim.
fn turn_to_aim(units: &mut [Unit], index: usize, aim: Option<Aim>, dt: f32) -> bool {
    let goal = match aim {
        Some(Aim::Unit(t)) => units[t].center(),
        Some(Aim::Place(place)) => place,
        None => {
            if units[index].kind.is_building() {
                units[index].heading += TOWER_IDLE_TURN * dt;
                pop_turret(&mut units[index], false, dt);
            }
            // A weapon that swings on its own comes round to face ahead again.
            if let Some(rate) = units[index].role.turret_swing() {
                let unit = &mut units[index];
                let most = rate * dt;
                unit.gun_turn -= turn_between(0.0, unit.gun_turn).clamp(-most, most);
            }
            pitch_tubes(&mut units[index], 0.0, dt);
            return false;
        }
    };
    let (dx, dz) = (goal.0 - units[index].x, goal.2 - units[index].z);
    let unit = &mut units[index];
    let (turn, turned) = if let Some(rate) = unit.role.turret_swing() {
        let turn = turn_between(unit.heading + unit.gun_turn, dz.atan2(dx));
        let most = rate * dt;
        let turned = turn.clamp(-most, most);
        unit.gun_turn += turned;
        (turn, turned)
    } else if swings_gun(unit) {
        let turn = turn_between(unit.heading + unit.gun_turn, dz.atan2(dx));
        let most = crate::units::OR_KOBRA_GUN_TURN * dt;
        let turned = turn.clamp(-most, most);
        unit.gun_turn += turned;
        (turn, turned)
    } else {
        // A flame tank turns whichever of its nozzles is nearer onto its aim.
        let turn = spray_ways(unit)
            .iter()
            .map(|&way| turn_between(unit.heading + way, dz.atan2(dx)))
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0);
        let most = AIM_TURN * dt;
        let turned = turn.clamp(-most, most);
        unit.heading += turned;
        (turn, turned)
    };
    let pitched = !pitches(unit) || {
        let height = match unit.role {
            Role::AtMinotaurus => CANNON_HEIGHT * unit.stretch()[1],
            Role::OrKobra => unit.muzzle().1 - unit.y,
            _ => TUBE_HEIGHT * unit.stretch()[1],
        };
        let rise = goal.1 - unit.y - height;
        let flat = dx.hypot(dz);
        let loft = TUBE_LOFT + TUBE_LOFT_AT_RANGE * (flat / unit.range()).min(1.0);
        let wanted = (rise.atan2(flat) + loft).clamp(TUBE_LOWEST, TUBE_HIGHEST);
        pitch_tubes(unit, wanted, dt)
    };
    let open = pop_turret(unit, true, dt);
    pitched && open && (turn - turned).abs() <= AIM_ALIGNMENT
}

/// Brings a pop-up turret up out of the ground or sinks it back. Returns whether it is up.
fn pop_turret(unit: &mut Unit, up: bool, dt: f32) -> bool {
    if !unit.role.pops_up() {
        return true;
    }
    let wanted = if up { 1.0 } else { 0.0 };
    let most = dt / TURRET_POP_SECONDS;
    unit.popped += (wanted - unit.popped).clamp(-most, most);
    unit.popped >= 1.0
}

/// Whether it raises what it fires before firing: a rocket turret its tubes, a gun turret or
/// a pillbox its guns, a Minotaurus its platform and cannons, and a deployed Kobra its tube.
fn pitches(unit: &Unit) -> bool {
    match unit.role {
        Role::AtRocketTurret | Role::AtMinotaurus | Role::HkGunTurret | Role::AtPillbox => true,
        Role::OrKobra => unit.deployed,
        _ => false,
    }
}

/// Raises or lowers what it fires towards a pitch. Returns whether that is there.
fn pitch_tubes(unit: &mut Unit, wanted: f32, dt: f32) -> bool {
    if !pitches(unit) {
        return true;
    }
    let most = TUBE_PITCH_SPEED * dt;
    unit.tube_pitch += (wanted - unit.tube_pitch).clamp(-most, most);
    (wanted - unit.tube_pitch).abs() <= AIM_ALIGNMENT
}

/// The enemy it was told to attack if that one is in range, otherwise whoever is nearest.
fn choose_target(units: &[Unit], shooter: usize, teams: &Relations) -> Option<usize> {
    let unit = &units[shooter];
    if unit.weapon == WeaponKind::Repair {
        return nearest_to_repair(units, shooter, teams);
    }
    let (id, forced) = match unit.target {
        Some(Target::Unit(id)) => (Some(id), false),
        Some(Target::Forced(id)) => (Some(id), true),
        _ => (None, false),
    };
    let ordered = id.and_then(|id| units.iter().position(|u| u.alive && u.id == id));
    ordered
        .filter(|&t| {
            let fit = if forced {
                unit.can_fire_on(&units[t])
            } else {
                unit.can_attack_when_told(&units[t], teams)
            };
            fit && distance(unit.center(), units[t].center()) <= unit.range()
        })
        .or_else(|| nearest_enemy(units, shooter, teams))
}

/// The vehicle it was sent to if that is hurt and within reach, otherwise the nearest other
/// hurt vehicle within reach, of the same side or an ally's.
fn nearest_to_repair(units: &[Unit], repairer: usize, teams: &Relations) -> Option<usize> {
    let from = units[repairer].center();
    let owner = units[repairer].owner;
    let reach = units[repairer].range();
    let needs_it = |i: usize| {
        let unit = &units[i];
        i != repairer
            && unit.alive
            && unit.can_be_repaired()
            && unit.health < unit.max_health()
            && are_friends(teams, owner, unit.owner)
            && distance(from, unit.center()) <= reach + unit.radius()
    };
    let sent_to = match units[repairer].target {
        Some(Target::Unit(id) | Target::Rescue(id)) => units
            .iter()
            .position(|u| u.id == id)
            .filter(|&i| needs_it(i)),
        _ => None,
    };
    sent_to.or_else(|| {
        (0..units.len()).filter(|&i| needs_it(i)).min_by(|&a, &b| {
            distance(from, units[a].center()).total_cmp(&distance(from, units[b].center()))
        })
    })
}

/// The nearest living enemy within a unit's weapon range.
fn nearest_enemy(units: &[Unit], shooter: usize, teams: &Relations) -> Option<usize> {
    let from = units[shooter].center();
    let mut best = None;
    let mut best_distance = f32::INFINITY;
    for (i, unit) in units.iter().enumerate() {
        if units[shooter].fires_on_sight(unit, teams)
            && distance(from, unit.center()) <= units[shooter].range()
            && unit.kind != UnitKind::Building
        {
            let away = distance(from, unit.center());
            if away <= best_distance {
                best = Some(i);
                best_distance = away;
            }
        }
    }
    best
}

/// Has each system that has waited long enough give off its particles at its part, the
/// way its part faces, and wait again (0x4b225c).
fn give_off_motes(
    models: &ModelParticles,
    nozzles: &HashMap<(Giver, u32, u32), (Point, Point)>,
    emitters: &mut [Emitter],
    motes: &mut Vec<Mote>,
    seed: &mut u32,
) {
    let mut random = *seed | 1;
    let mut next = || next_random(&mut random);
    for emitter in emitters {
        if emitter.wait != 0 {
            if emitter.wait > 0 {
                emitter.wait -= 1;
            }
            continue;
        }
        let (Some(system), Some(&(at, facing))) =
            ((models.system)(emitter.system), nozzles.get(&emitter.key()))
        else {
            continue;
        };
        emitter.wait = system.every;
        let held = (system.every < 0).then(|| emitter.key());
        for _ in 0..system.per_burst {
            let spread = system.life_spread + 1;
            let life = system.life + (next() * spread as f32) as u32 % spread;
            let (going, way) = given_off(system, facing, &mut next);
            let mote = Mote {
                system: emitter.system,
                position: at,
                velocity: (
                    going.0 * system.speed,
                    going.1 * system.speed,
                    going.2 * system.speed,
                ),
                way,
                slowed: 0.0,
                fallen: 0.0,
                life,
                moves: 0,
                held,
            };
            if motes.len() < MOTES_AT_MOST {
                motes.push(mote);
            } else {
                let taken = (next() * MOTES_AT_MOST as f32) as usize % MOTES_AT_MOST;
                motes[taken] = mote;
            }
        }
    }
    *seed = random;
}

/// Moves each particle on by an update, as GAME.EXE does (0x4b2ca0): one on a part stays
/// on it while its system goes on there; any other lives out its updates, flying on, ever
/// slower along the way it was given off and falling ever faster.
fn move_motes(
    models: &ModelParticles,
    nozzles: &HashMap<(Giver, u32, u32), (Point, Point)>,
    motes: &mut Vec<Mote>,
) {
    motes.retain_mut(|mote| {
        if let Some(key) = mote.held {
            let Some(&(at, _)) = nozzles.get(&key) else {
                return false;
            };
            mote.position = at;
        } else {
            let Some(system) = (models.system)(mote.system) else {
                return false;
            };
            mote.life = mote.life.saturating_sub(1);
            if mote.life == 0 {
                return false;
            }
            let (way, slowed) = (mote.way, mote.slowed);
            mote.position.0 += mote.velocity.0 - way.0 * slowed;
            mote.position.1 += mote.velocity.1 - mote.fallen - way.1 * slowed;
            mote.position.2 += mote.velocity.2 - way.2 * slowed;
            mote.fallen += system.gravity;
            mote.slowed += system.drag;
        }
        mote.moves += 1;
        true
    });
}

/// Which way a particle of a system given off facing this way flies, and the way it slows
/// along, as GAME.EXE has it (0x4b2671): with no spread any way at all, slowing along the way
/// it was given off; with a spread, turned off that way about its up and about across it, each
/// by up to twice the spread and a degree more, either way; with one below 0, any way round a
/// ring, which it slows along.
fn given_off(
    system: &crate::xbf::ParticleSystem,
    facing: Point,
    next: &mut impl FnMut() -> f32,
) -> (Point, Point) {
    let mut wobble = || next() - next();
    if system.spread == 0.0 {
        let going = (wobble(), wobble(), wobble());
        (direction_to((0.0, 0.0, 0.0), going), facing)
    } else if system.spread > 0.0 {
        let most = (2.0 * system.spread + 1.0).to_radians();
        let tilt = facing.1.clamp(-1.0, 1.0).acos() + wobble() * most;
        let around = facing.2.atan2(facing.0) + wobble() * most;
        let going = (
            tilt.sin() * around.cos(),
            tilt.cos(),
            tilt.sin() * around.sin(),
        );
        (going, facing)
    } else {
        let (sin, cos) = (next() * TAU).sin_cos();
        let ring = match system.spread.floor() as i32 {
            -1 => (0.0, cos, sin),
            -2 => (cos, sin, 0.0),
            _ => (cos, 0.0, sin),
        };
        (ring, ring)
    }
}

fn direction_to(from: Point, to: Point) -> Point {
    let length = distance(from, to).max(0.004525);
    (
        (to.0 - from.0) / length,
        (to.1 - from.1) / length,
        (to.2 - from.2) / length,
    )
}

/// Turns a unit vector towards another by at most `most` radians, in any direction in 3D.
fn turn_towards(from: Point, to: Point, most: f32) -> Point {
    let cos = (from.0 * to.0 + from.1 * to.1 + from.2 * to.2).clamp(-1.0, 1.0);
    let angle = cos.acos();
    if angle <= most {
        return to;
    }
    // The part of `to` at right angles to `from` says which way to rotate. Facing exactly
    // away there is none, and any sideways direction will do.
    let mut side = (
        to.0 - from.0 * cos,
        to.1 - from.1 * cos,
        to.2 - from.2 * cos,
    );
    if distance((0.0, 0.0, 0.0), side) < 0.0001 {
        side = if from.0.abs() < 0.9 {
            (1.0 - from.0 * from.0, -from.0 * from.1, -from.0 * from.2)
        } else {
            (-from.1 * from.0, 1.0 - from.1 * from.1, -from.1 * from.2)
        };
    }
    let side = direction_to((0.0, 0.0, 0.0), side);
    let (sin_most, cos_most) = most.sin_cos();
    (
        from.0 * cos_most + side.0 * sin_most,
        from.1 * cos_most + side.1 * sin_most,
        from.2 * cos_most + side.2 * sin_most,
    )
}

// What of this goes into a saved game: see `crate::save`.
crate::save::saved! {
    enum Superweapon { AtHawkWeapon, HkDeathHand, OrBeamWeapon }
    enum WeaponKind { Bullet, Missile, Laser, Mortar, Rockets, HeavyRockets, Bombard, Siege, Sniper, Pistol, Cannon, AutoGun, AirMissile, Flame, Gas, TowerRockets, PostGun, TowerGun, Cistern, RapidLaser, Plasma, Bomb, Repair, Deviate, Leech, Sonic, MegaPlasma, Unarmed }
    struct Shooter { id, owner, color, power, bullet, gun }
    enum Warhead { Lmg, Hmg, Cal50, Gun80mm, Flame, Howitzer, Heat, AntiAir, HeatAir, HeatInf, Laser, PopUp, DevPlasma, DevRocket, Deviate, Sound, Stab, Death, DeathHandSplat, Whole }
    struct Bullet { damage, warhead, reload, speed, turn, homing_delay, blast, falls_off, friendly, laser }
    struct Missile { position, direction, weapon, target_id, place, shooter, fuel, flown, number }
    struct Shell { start, landing, elapsed, duration, arc, weapon, hurts_all, shooter }
    struct Beam { from, to, life, repair }
    struct Spray { from, heading, reach, half_angle, gas, life }
    struct GunStreak { from, to, life }
    struct Wreck { unit, velocity, spin, owed }
    struct Flare { at, direction, size, life }
    struct Gun { role, house, weapon }
    struct Effect { at, direction, age, hit, gun }
    struct Blast { at, radius, life }
    struct Eruption { at, life, owed }
    struct Particle { position, velocity, size, smoke, flame, life, fade }
    struct Tornado { at, heading, life, fade, phase }
    struct Flamelet { position, velocity, size, heat, life, fade }
    struct WalkerRocket { walker_id, tube, wait, target_id, place }
    struct GasCloud { center, life, hurts_all, shooter }
    struct Wisp { position, velocity, size, color, life, fade, shift }
    struct Shatter { unit, age }
    struct DebrisPiece { debris, at, before, ways, ways_before, velocity, spin, left, since }
    struct Ragdoll { unit, joints, velocities, rest, age }
    struct Body { unit, wound, second, age }
    enum Giver { Unit(id), Body(id), Site(id), Shot(number) }
    struct Emitter { giver, system, part, wait }
    struct Mote { system, position, velocity, way, slowed, fallen, life, moves, held }
    struct Launch { weapon, shooter, from, to, age }
    enum Show { DeathHandAway, DeathHandBlast, HawkBeam, HawkStrike, PalaceLightning, ChaosStrike }
    struct Spectacle { show, at, palace, age }
    struct Stain { at, age }
    struct Ruin { unit, age }
    struct Splat { at, age }
    struct Noise { unit, made }
    enum Made { Fired { second }, Died { wound, second }, Shield { up }, Projected }
    struct Combat { missiles, missiles_fired, shells, beams, flares, sprays, blasts, particles, wisps, flamelets, gas_clouds, walker_rockets, tornados, tornado_wait, tornado_random, eruptions, streaks, effects, wrecks, ragdolls, bodies, shatters, debris, random, launches, spectacles, stains, shows_heard, splats, ruins, noises, emitters, posed, motes, motes_since }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::TeamColor;
    use std::f32::consts::FRAC_PI_4;

    const TEAMS: [usize; 2] = [0, 1];

    fn flat() -> &'static Terrain {
        static OPEN: std::sync::OnceLock<Terrain> = std::sync::OnceLock::new();
        OPEN.get_or_init(|| Terrain::open())
    }

    /// Particles thrown forward from a unit, two every other update, each for three; and
    /// one that stays on it.
    static THROWN: crate::xbf::ParticleSystem = crate::xbf::ParticleSystem {
        name: String::new(),
        per_burst: 2,
        every: 1,
        life: 3,
        life_spread: 0,
        speed: 2.0,
        gravity: 0.5,
        drag: 0.0,
        spread: 1.0,
        size: 4.0,
        growth: 0.0,
        growth_after: -1,
        color: [255; 3],
        color_step: [0; 3],
        color_after: -1,
        picture: String::new(),
        frames: 1,
        frame_updates: 0,
    };
    static HELD: crate::xbf::ParticleSystem = crate::xbf::ParticleSystem {
        name: String::new(),
        per_burst: 1,
        every: -1,
        life: 1,
        life_spread: 0,
        speed: 0.0,
        gravity: 0.0,
        drag: 0.0,
        spread: 0.0,
        size: 4.0,
        growth: 0.0,
        growth_after: -1,
        color: [255; 3],
        color_step: [0; 3],
        color_after: -1,
        picture: String::new(),
        frames: 1,
        frame_updates: 0,
    };

    /// A model that starts both systems at its first frame and stops them once its unit is
    /// revealed, at its second; its part a little over the unit, facing east.
    fn emitting_model() -> ModelParticles {
        ModelParticles {
            cues: |posing, last| match (posing, last) {
                (Posing::Unit(..), None) => {
                    let cue = |system| Cue {
                        system,
                        part: 0,
                        starts: true,
                    };
                    (vec![cue(0), cue(1)], Some(0))
                }
                (Posing::Unit(unit, _), Some(0)) if unit.revealed > 0.0 => {
                    let cue = |system| Cue {
                        system,
                        part: 0,
                        starts: false,
                    };
                    (vec![cue(0), cue(1)], Some(1))
                }
                (_, last) => (Vec::new(), last),
            },
            nozzle: |posing, _, _| match posing {
                Posing::Unit(unit, _) => Some(((unit.x, unit.y + 10.0, unit.z), (1.0, 0.0, 0.0))),
                Posing::Body(_) | Posing::Shot(_) => None,
            },
            system: |number| [&THROWN, &HELD].get(number as usize).copied(),
            has_systems: |_| true,
            plays_construction: |_| false,
        }
    }

    #[test]
    fn a_models_particle_systems_give_off_fly_fall_and_die_as_the_originals_do() {
        let model = emitting_model();
        let mut combat = Combat::default();
        let mut units = vec![Unit::for_test(100.0, 100.0, UnitKind::Vehicle)];
        units[0].id = 7;
        let update = 1.0 / UPDATES_PER_SECOND;
        combat.run_particles_of(&model, &units, 0.0, update);
        let thrown = |combat: &Combat| -> Vec<Mote> {
            combat
                .motes
                .iter()
                .filter(|m| m.held.is_none())
                .copied()
                .collect()
        };
        assert_eq!(thrown(&combat).len(), 2, "two given off at once");
        assert_eq!(combat.motes.len(), 3, "and one held on the part");
        for mote in thrown(&combat) {
            assert!(
                mote.position.0 > 101.9 && mote.position.0 < 102.1,
                "{mote:?}"
            );
            assert!((mote.position.1 - 10.0).abs() < 0.2, "not falling yet");
            assert_eq!(mote.moves, 1);
        }
        // Falling half as far again each update, and none given off in between.
        combat.run_particles_of(&model, &units, update, update);
        assert_eq!(thrown(&combat).len(), 2);
        for mote in thrown(&combat) {
            assert!(mote.position.1 < 9.7, "{mote:?}");
        }
        // Their three updates are up as the next two come; what stays on the part goes where
        // it goes, for as long as its system goes on.
        units[0].x = 150.0;
        combat.run_particles_of(&model, &units, 2.0 * update, update);
        let fresh = thrown(&combat);
        assert_eq!(fresh.len(), 2);
        assert!(fresh.iter().all(|mote| mote.moves == 1));
        let held = combat.motes.iter().find(|m| m.held.is_some()).unwrap();
        assert_eq!(held.position, (150.0, 10.0, 100.0));
        units[0].revealed = 1.0;
        combat.run_particles_of(&model, &units, 3.0 * update, update);
        assert!(combat.emitters.is_empty(), "stopped");
        assert!(combat.motes.iter().all(|m| m.held.is_none()));
        assert!(
            !combat.motes.is_empty(),
            "what was thrown lives out its life"
        );
        for n in 5..9 {
            combat.run_particles_of(&model, &units, n as f32 * update, update);
        }
        assert!(combat.motes.is_empty());
    }

    #[test]
    fn what_goes_up_gives_off_its_construction_models_particles_then_its_own_afresh() {
        let model = ModelParticles {
            plays_construction: |_| true,
            ..emitting_model()
        };
        let mut combat = Combat::default();
        let mut units = vec![Unit::for_test(100.0, 100.0, UnitKind::Building)];
        units[0].id = 7;
        units[0].start_construction();
        let update = 1.0 / UPDATES_PER_SECOND;
        let givers = |combat: &Combat| -> Vec<Giver> {
            combat
                .emitters
                .iter()
                .map(|emitter| emitter.giver)
                .collect()
        };
        combat.run_particles_of(&model, &units, 0.0, update);
        assert_eq!(givers(&combat), [Giver::Site(7); 2]);
        assert_eq!(combat.motes.len(), 3);
        units[0].constructing = 0.0;
        combat.run_particles_of(&model, &units, update, update);
        assert_eq!(
            givers(&combat),
            [Giver::Unit(7); 2],
            "its own, started anew"
        );
        // Without a construction model to play, nothing until it is up.
        units[0].start_construction();
        let mut combat = Combat::default();
        combat.run_particles_of(&emitting_model(), &units, 0.0, update);
        assert!(combat.motes.is_empty() && combat.emitters.is_empty());
    }

    #[test]
    fn a_held_particle_stopped_and_started_again_in_one_update_is_still_one() {
        // As a Buzzsaw's light is stopped and started again two frames on, both of which an
        // update can pass.
        let model = ModelParticles {
            cues: |_, last| {
                let cue = |starts| Cue {
                    system: 1,
                    part: 0,
                    starts,
                };
                match last {
                    None => (vec![cue(true)], Some(0)),
                    Some(_) => (vec![cue(false), cue(true)], Some(0)),
                }
            },
            ..emitting_model()
        };
        let mut combat = Combat::default();
        let mut units = vec![Unit::for_test(100.0, 100.0, UnitKind::Vehicle)];
        units[0].id = 7;
        let update = 1.0 / UPDATES_PER_SECOND;
        for n in 0..10 {
            combat.run_particles_of(&model, &units, n as f32 * update, update);
            assert_eq!(combat.motes.len(), 1, "update {n}");
        }
    }

    #[test]
    fn a_models_particle_systems_stop_with_the_unit_and_never_pass_the_originals_most() {
        let model = emitting_model();
        let mut combat = Combat::default();
        let mut units: Vec<Unit> = (0..1100)
            .map(|id| {
                let mut unit = Unit::for_test(100.0, 100.0, UnitKind::Vehicle);
                unit.id = id;
                unit
            })
            .collect();
        let update = 1.0 / UPDATES_PER_SECOND;
        combat.run_particles_of(&model, &units, 0.0, update);
        assert_eq!(combat.motes.len(), MOTES_AT_MOST);
        for unit in &mut units {
            unit.alive = false;
        }
        combat.run_particles_of(&model, &units, update, update);
        assert!(combat.emitters.is_empty() && combat.posed.is_empty());
    }

    #[test]
    fn a_spray_plays_its_run_of_firing_again_only_once_its_gun_has_reloaded() {
        let mut units = [sprayer(WeaponKind::Flame), target_at(67.9, 2715.0)];
        units[0].role = Role::HkFlamer;
        units[1].health = 1_000_000.0;
        let reload = bullet_of(&units[0]).reload;
        let mut combat = Combat::default();
        let (mut restarts, mut last) = (0, 0.0);
        for _ in 0..(3.0 * reload / 0.05).round() as usize {
            run(&mut combat, &mut units, 0.05);
            if units[0].revealed > last {
                restarts += 1;
            }
            last = units[0].revealed;
        }
        assert!(units[1].health < 1_000_000.0, "burning all along");
        assert!((2..=4).contains(&restarts), "{restarts} runs");
    }

    fn shooter(weapon: WeaponKind) -> Unit {
        let mut unit = Unit::for_test(0.0, 2715.0, UnitKind::Infantry);
        unit.id = 1;
        unit.weapon = weapon;
        unit.cooldown = 0.0;
        // Facing its targets, which stand along x, so that it need not turn to them first.
        unit.heading = 0.0;
        unit
    }

    /// A soldier's whole health, the original's 600.
    const FULL: f32 = 600.0;

    fn target_at(x: f32, z: f32) -> Unit {
        let mut unit = Unit::for_test(x, z, UnitKind::Infantry);
        unit.id = 2;
        unit.owner = 1;
        unit.color = TeamColor::Red;
        // Unable to shoot back during the test.
        unit.cooldown = 1000.0;
        unit
    }

    /// A tank of the opponent's being shot by a missile tank, the one out of the other's reach.
    fn tank_under_fire(owner: usize) -> (Unit, Unit) {
        let mut launcher = shooter(WeaponKind::Rockets);
        launcher.owner = 1 - owner;
        let mut tank = target_at(271.5, 2715.0);
        tank.owner = owner;
        tank.weapon = WeaponKind::Cannon;
        (launcher, tank)
    }

    #[test]
    fn a_tank_hit_from_beyond_its_reach_goes_after_whoever_did_it_and_reaches_it() {
        let (launcher, tank) = tank_under_fire(1);
        let mut units = [launcher, tank];
        let attacker = Shooter::of(&units[0]);
        assert!(units[0].range() > 271.5 && units[1].range() < 271.5);
        hit(
            &mut units,
            1,
            WeaponKind::Rockets,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(units[1].target, Some(Target::Unit(units[0].id)));
        assert_eq!(
            units[1].attacked_by,
            Some(units[0].id),
            "noted for the script"
        );
        units[0].weapon = WeaponKind::Unarmed;
        for _ in 0..600 {
            crate::units::advance(&mut units, flat(), &Relations::of_teams(&TEAMS), 0.05);
        }
        let away = distance(units[0].center(), units[1].center());
        assert!(
            away <= WeaponKind::Cannon.range(),
            "came within reach: {away}"
        );
    }

    #[test]
    fn the_players_unit_on_an_order_carries_on_when_shot_but_an_idle_one_answers() {
        let (launcher, tank) = tank_under_fire(0);
        let mut units = [launcher, tank];
        units[1].destination = (565.7, 4073.0);
        let attacker = Shooter::of(&units[0]);
        hit(
            &mut units,
            1,
            WeaponKind::Rockets,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(units[1].target, None, "it was told to go there");

        units[1].destination = (units[1].x, units[1].z);
        hit(
            &mut units,
            1,
            WeaponKind::Rockets,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(units[1].target, Some(Target::Unit(units[0].id)));
    }

    #[test]
    fn a_unit_shot_by_one_too_fast_to_catch_does_not_go_after_it() {
        let (launcher, tank) = tank_under_fire(1);
        let mut units = [launcher, tank];
        units[0].role = Role::AtTrike;
        assert!(units[0].speed() > units[1].speed());
        let attacker = Shooter::of(&units[0]);
        hit(
            &mut units,
            1,
            WeaponKind::Rockets,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(units[1].target, None);
    }

    #[test]
    fn an_opponent_on_its_way_somewhere_turns_on_whoever_shoots_it() {
        let (launcher, tank) = tank_under_fire(1);
        let mut units = [launcher, tank];
        units[1].destination = (565.7, 4073.0);
        let attacker = Shooter::of(&units[0]);
        hit(
            &mut units,
            1,
            WeaponKind::Rockets,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(units[1].target, Some(Target::Unit(units[0].id)));
    }

    #[test]
    fn being_shot_does_not_change_a_target_nor_stir_those_that_cannot_answer_or_move() {
        let (launcher, tank) = tank_under_fire(1);
        let attacker = Shooter::of(&launcher);

        let mut busy = [launcher, tank];
        busy[1].target = Some(Target::Unit(99));
        hit(
            &mut busy,
            1,
            WeaponKind::Rockets,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(
            busy[1].target,
            Some(Target::Unit(99)),
            "it keeps its target"
        );

        // Cannons do not reach what is up in the air.
        let mut high = [launcher, tank];
        high[0].altitude = 90.51;
        hit(
            &mut high,
            1,
            WeaponKind::Rockets,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(high[1].target, None);

        let mut unarmed = [launcher, tank];
        unarmed[1].weapon = WeaponKind::Unarmed;
        hit(
            &mut unarmed,
            1,
            WeaponKind::Rockets,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(unarmed[1].target, None);

        let mut tower = [launcher, tank];
        tower[1].kind = UnitKind::Tower;
        hit(
            &mut tower,
            1,
            WeaponKind::Rockets,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(tower[1].target, None);

        // A friend firing by order is not an enemy to go after.
        let mut friend = [launcher, tank];
        friend[0].owner = 1;
        let by_friend = Shooter::of(&friend[0]);
        hit(
            &mut friend,
            1,
            WeaponKind::Rockets,
            by_friend,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(friend[1].target, None);
    }

    /// An enemy vehicle hanging from the player's carryall, with `weapon` of the player's near.
    fn hanging_enemy(weapon: WeaponKind) -> [Unit; 3] {
        let mut carryall = Unit::for_test(0.0, 2715.0, UnitKind::Aircraft);
        carryall.role = Role::AdvCarryall;
        carryall.weapon = WeaponKind::Unarmed;
        carryall.id = 1;
        carryall.carrying = true;
        let mut stolen = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        stolen.id = 2;
        stolen.owner = 1;
        stolen.weapon = WeaponKind::Cannon;
        stolen.altitude = 45.25;
        stolen.theft = Some(crate::units::Theft {
            carrier: 1,
            struggle: 0.0,
        });
        let mut friend = shooter(weapon);
        friend.id = 3;
        friend.x = 226.3;
        [carryall, stolen, friend]
    }

    #[test]
    fn friendly_anti_aircraft_shoots_a_stolen_vehicle_in_the_air_and_not_its_carryall() {
        for weapon in [WeaponKind::AutoGun, WeaponKind::AirMissile] {
            let mut units = hanging_enemy(weapon);
            let (carryall_health, stolen_health) = (units[0].health, units[1].health);
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 6.0);
            assert!(units[1].health < stolen_health, "{weapon:?}");
            assert_eq!(units[0].health, carryall_health, "{weapon:?}");
        }
    }

    #[test]
    fn guns_that_cannot_reach_the_air_do_not_shoot_a_stolen_vehicle_in_it() {
        let mut units = hanging_enemy(WeaponKind::Cannon);
        let health = units[1].health;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 6.0);
        assert_eq!(units[1].health, health);
    }

    #[test]
    fn a_stolen_vehicle_fires_at_nobody_and_does_not_answer_being_shot() {
        let mut units = hanging_enemy(WeaponKind::Bullet);
        units[1].altitude = 0.0;
        units[2].x = 135.8;
        units[2].cooldown = 1000.0;
        let health = units[2].health;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 6.0);
        assert_eq!(units[2].health, health, "held, it does not fire");
        let attacker = Shooter::of(&units[2]);
        hit(
            &mut units,
            1,
            WeaponKind::Bullet,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(units[1].target, None);
    }

    /// A repair vehicle with an enemy soldier firing on it.
    fn fixer_under_fire() -> [Unit; 2] {
        let mut fixer = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        fixer.role = Role::AtRepairUnit;
        fixer.weapon = WeaponKind::Repair;
        fixer.id = 1;
        let mut soldier = target_at(226.3, 2715.0);
        soldier.id = 2;
        soldier.weapon = WeaponKind::Bullet;
        [fixer, soldier]
    }

    #[test]
    fn a_vehicle_with_nothing_to_fire_drives_over_infantry_attacking_it_and_is_free_again() {
        let mut units = fixer_under_fire();
        let attacker = Shooter::of(&units[1]);
        hit(
            &mut units,
            0,
            WeaponKind::Bullet,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(units[0].target, Some(Target::RunOver(2)));
        for _ in 0..200 {
            crate::units::advance(&mut units, flat(), &Relations::of_teams(&TEAMS), 0.05);
            if !units[1].alive {
                break;
            }
        }
        assert!(!units[1].alive, "squashed: {:?}", units[0]);
        crate::units::advance(&mut units, flat(), &Relations::of_teams(&TEAMS), 0.05);
        assert_eq!(units[0].target, None);
    }

    #[test]
    fn a_vehicle_with_a_gun_fires_back_and_only_infantry_gets_driven_over() {
        let mut armed = fixer_under_fire();
        armed[0].weapon = WeaponKind::Cannon;
        let attacker = Shooter::of(&armed[1]);
        hit(
            &mut armed,
            0,
            WeaponKind::Bullet,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(armed[0].target, Some(Target::Unit(2)));

        let mut by_tank = fixer_under_fire();
        by_tank[1].kind = UnitKind::Vehicle;
        let attacker = Shooter::of(&by_tank[1]);
        hit(
            &mut by_tank,
            0,
            WeaponKind::Cannon,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(by_tank[0].target, None, "it cannot run over a tank");
    }

    #[test]
    fn a_tank_shot_at_by_a_soldier_close_by_drives_over_him_and_fires_back_at_one_far_off() {
        // Armed with a cannon, and quick enough to catch him.
        let mut near = fixer_under_fire();
        near[0].weapon = WeaponKind::Cannon;
        near[1].x = 90.5;
        let attacker = Shooter::of(&near[1]);
        hit(
            &mut near,
            0,
            WeaponKind::Bullet,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(near[0].target, Some(Target::RunOver(2)));

        let mut far = fixer_under_fire();
        far[0].weapon = WeaponKind::Cannon;
        let attacker = Shooter::of(&far[1]);
        hit(
            &mut far,
            0,
            WeaponKind::Bullet,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(far[0].target, Some(Target::Unit(2)));
    }

    #[test]
    fn being_attacked_comes_before_a_rescue_but_not_before_the_players_order() {
        let mut units = fixer_under_fire();
        units[0].target = Some(Target::Rescue(9));
        units[0].destination = (407.3, 2715.0);
        let attacker = Shooter::of(&units[1]);
        hit(
            &mut units,
            0,
            WeaponKind::Bullet,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(units[0].target, Some(Target::RunOver(2)));

        let mut units = fixer_under_fire();
        units[0].destination = (-905.1, 2715.0);
        let attacker = Shooter::of(&units[1]);
        hit(
            &mut units,
            0,
            WeaponKind::Bullet,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(units[0].target, None, "told to go");

        let mut units = fixer_under_fire();
        units[0].target = Some(Target::Unit(9));
        let attacker = Shooter::of(&units[1]);
        hit(
            &mut units,
            0,
            WeaponKind::Bullet,
            attacker,
            &Relations::of_teams(&TEAMS),
        );
        assert_eq!(
            units[0].target,
            Some(Target::Unit(9)),
            "told to mend that one"
        );
    }

    #[test]
    fn a_machine_on_a_pad_can_be_hit_by_what_reaches_the_ground_and_not_by_what_only_aims_up() {
        let mut machine = target_at(90.5, 2715.0);
        machine.kind = UnitKind::Aircraft;
        machine.role = Role::AtOrni;
        machine.weapon = WeaponKind::Unarmed;
        machine.sit_on_pad(99);
        let mut units = [shooter(WeaponKind::Bullet), machine];
        let health = units[1].health;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 1.0);
        assert!(units[1].health < health, "bullets reach it");

        let mut units = [shooter(WeaponKind::AirMissile), machine];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 1.0);
        assert!(
            combat.missiles.is_empty(),
            "anti-air missiles do not go for it"
        );
    }

    #[test]
    fn a_machine_spends_its_rockets_and_stops_firing_when_they_are_gone() {
        let mut machine = Unit::for_test(0.0, 2715.0, UnitKind::Aircraft);
        machine.role = Role::HkGunship;
        machine.weapon = WeaponKind::HeavyRockets;
        machine.id = 1;
        machine.heading = 0.0;
        let mut units = [machine, target_at(113.2, 2715.0)];
        units[1].health = 100_000.0;
        let mut combat = Combat::default();
        let load = Role::HkGunship.rocket_load().unwrap();
        for _ in 0..1200 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert_eq!(units[0].rockets_fired, load, "all gone and no more");
        assert_eq!(units[0].rockets_left(), Some(0));
        assert!(!units[0].has_rockets());
    }

    #[test]
    fn heavy_rockets_hit_harder_and_only_what_they_hit_as_they_have_no_blast() {
        // The original's gunship rocket against its missile tank's.
        assert!(WeaponKind::HeavyRockets.bullet().damage > WeaponKind::Rockets.bullet().damage);
        let mut machine = Unit::for_test(0.0, 2715.0, UnitKind::Aircraft);
        machine.role = Role::HkGunship;
        machine.weapon = WeaponKind::HeavyRockets;
        machine.id = 1;
        machine.heading = 0.0;
        let mut target = target_at(90.5, 2715.0);
        target.health = 1000.0;
        let mut beside = target_at(90.5, 2742.0);
        beside.id = 3;
        beside.health = 1000.0;
        let mut friend = Unit::for_test(181.0, 2688.0, UnitKind::Infantry);
        friend.id = 4;
        friend.cooldown = 1000.0;
        let friend_health = friend.health;
        let mut units = [machine, target, beside, friend];
        let mut combat = Combat::default();
        for _ in 0..60 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            units[0].rockets_fired = units[0].rockets_fired.min(1);
            units[0].cooldown = units[0]
                .cooldown
                .max(45250.0 * f32::from(u8::from(!combat.missiles.is_empty())));
        }
        assert!(units[1].health < 1000.0, "the target");
        // The original's Gunship_B has no BlastRadius.
        assert_eq!(units[2].health, 1000.0, "not beside it");
        assert_eq!(units[3].health, friend_health, "not a friend");
    }

    #[test]
    fn what_is_damaged_smokes_past_a_point_and_burns_past_another_and_infantry_never() {
        let run_on = |kind: UnitKind, share: f32| {
            let mut unit = Unit::for_test(0.0, 2715.0, kind);
            unit.weapon = WeaponKind::Unarmed;
            unit.health = unit.max_health() * share;
            let mut combat = Combat::default();
            let mut units = [unit];
            let (mut smoke, mut flames) = (false, false);
            for _ in 0..200 {
                combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
                smoke |= combat.particles.iter().any(|p| p.smoke);
                flames |= combat.particles.iter().any(|p| p.flame);
            }
            (smoke, flames)
        };
        assert_eq!(run_on(UnitKind::Vehicle, 1.0), (false, false));
        assert_eq!(run_on(UnitKind::Vehicle, 0.5), (true, false));
        assert_eq!(run_on(UnitKind::Vehicle, 0.2), (true, true));
        assert_eq!(run_on(UnitKind::Building, 0.2), (true, true));
        assert_eq!(run_on(UnitKind::Infantry, 0.1), (false, false));
    }

    #[test]
    fn flames_rise_and_keep_room_for_explosions() {
        let mut units: Vec<Unit> = (0..60)
            .map(|i| {
                let mut unit = Unit::for_test(i as f32 * 45.25, 2715.0, UnitKind::Building);
                unit.weapon = WeaponKind::Unarmed;
                unit.health = 1.0;
                unit
            })
            .collect();
        let mut combat = Combat::default();
        for _ in 0..200 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            assert!(combat.particles.len() <= WEAR_PARTICLES_AT_MOST);
        }
        assert!(
            combat
                .particles
                .iter()
                .any(|p| p.flame && p.velocity.1 > 0.0)
        );
        let before = combat.particles.len();
        combat.explode((0.0, 0.0, 2715.0), 45.25);
        assert!(combat.particles.len() > before);
    }

    #[test]
    fn a_gun_shows_which_way_it_fired_with_a_streak_and_sparks_going_that_way() {
        let mut units = [shooter(WeaponKind::Bullet), target_at(113.2, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.01);
        assert_eq!(combat.streaks.len(), 1);
        assert_eq!(combat.streaks[0].from, units[0].gun_tip());
        assert_eq!(combat.streaks[0].to, units[1].center());
        let from_gun: Vec<&Particle> = combat
            .particles
            .iter()
            .filter(|p| p.position.0 < 45.25)
            .collect();
        assert!(from_gun.len() >= 3);
        let ahead = from_gun.iter().filter(|p| p.velocity.0 > 0.0).count();
        assert_eq!(ahead, from_gun.len(), "they go the way of the shot");
        assert!(
            combat.particles.iter().any(|p| p.position.0 > 67.88),
            "and from what it hit"
        );
        run(&mut combat, &mut units, 0.0);
        let mut quiet = [units[0], units[1]];
        quiet[0].cooldown = 1000.0;
        run(&mut combat, &mut quiet, 0.4);
        assert!(combat.streaks.is_empty(), "gone in a moment");
    }

    #[test]
    fn missiles_lasers_and_sprays_have_no_gun_streak() {
        for weapon in [WeaponKind::Missile, WeaponKind::Laser, WeaponKind::Flame] {
            let mut units = [shooter(weapon), target_at(135.8, 2715.0)];
            let mut combat = Combat::default();
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            assert!(combat.streaks.is_empty(), "{weapon:?}");
        }
    }

    #[test]
    fn the_harder_something_is_hit_past_dead_the_bigger_it_goes_up() {
        let blown = |overkill: f32| {
            let mut combat = Combat::default();
            combat.explode_destroyed((0.0, 45.25, 2715.0), 22.63, overkill);
            let widest = combat.blasts.iter().map(|b| b.radius).fold(0.0, f32::max);
            (combat.blasts.len(), combat.particles.len(), widest)
        };
        let (plain, some, huge) = (blown(0.0), blown(0.6), blown(5.0));
        assert_eq!(plain.0, 1, "no more than the one blast");
        assert!(some.0 > plain.0 && some.1 > plain.1 && some.2 > plain.2);
        assert!(huge.0 > some.0 && huge.2 > some.2);
        assert_eq!(huge, blown(50.0), "up to a point");
    }

    #[test]
    fn an_ordos_mortar_repairs_itself_from_its_first_level() {
        let mut unit = shooter(WeaponKind::Unarmed);
        unit.role = Role::OrMortar;
        unit.house = Faction::Ordos;
        unit.experience = 4;
        unit.health = 50.0;
        let mut units = [unit];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 10.0);
        assert!(units[0].health > 50.0);
    }

    #[test]
    fn a_drone_killed_in_the_air_keeps_flying_on_its_way_as_it_falls() {
        let mut drone = Unit::for_test(0.0, 2715.0, UnitKind::Aircraft);
        drone.role = Role::AtAdp;
        drone.heading = 0.0;
        drone.altitude = 135.8;
        drone.alive = false;
        let mut combat = Combat::default();
        combat.shoot_down(&drone);
        let mut units: [Unit; 0] = [];
        run(&mut combat, &mut units, 0.4);
        let wreck = combat.wrecks[0].unit;
        assert!(wreck.x > 113.1, "on along its way: {}", wreck.x);
        assert!(wreck.altitude < 135.8, "and coming down");
    }

    #[test]
    fn a_rocket_turret_fires_two_rockets_in_quick_turn_and_then_reloads() {
        let mut tower = as_role(Role::AtRocketTurret, 0.0, 2715.0);
        tower.heading = 0.0;
        let mut units = [tower, target_at(271.5, 2715.0)];
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert_eq!(
            units[0].cooldown,
            WeaponKind::TowerRockets.cooldown(),
            "soon"
        );
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert_eq!(combat.missiles.len(), 2);
        assert_eq!(units[0].cooldown, TOWER_RELOAD_SECONDS, "then it reloads");
        // Its ReloadCount of 45 updates from its first rockets to its next, its second 10 on.
        let gap = WeaponKind::TowerRockets.cooldown() * UPDATES_PER_SECOND;
        assert!((gap - 10.0).abs() < 1e-3);
        assert!((gap + TOWER_RELOAD_SECONDS * UPDATES_PER_SECOND - 45.0).abs() < 1e-3);
        let fired = combat
            .noises
            .iter()
            .filter(|n| matches!(n.made, Made::Fired { .. }))
            .count();
        assert_eq!(fired, 1, "its model plays both launches");
        assert!(
            distance(combat.missiles[0].position, combat.missiles[1].position) > 9.051,
            "one from each tube"
        );
    }

    #[test]
    fn a_shot_flashes_at_the_gun_and_its_rocket_shows_where_it_hits_and_both_pass() {
        let mut tower = as_role(Role::AtRocketTurret, 0.0, 2715.0);
        tower.heading = 0.0;
        let mut units = [tower, target_at(271.5, 2715.0)];
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        let flash = combat.effects[0];
        assert!(!flash.hit && distance(flash.at, units[0].gun_tip()) < 0.01);
        assert_eq!(flash.gun.role, Role::AtRocketTurret);
        assert_eq!(
            combat.missiles[0].gun(),
            flash.gun,
            "its rocket is the turret's"
        );
        // It fires nothing more meanwhile.
        units[0].cooldown = 1000.0;
        for _ in 0..10 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(combat.missiles.is_empty());
        let hit = combat.effects.iter().find(|e| e.hit).expect("a hit");
        assert!(
            distance(hit.at, units[1].center()) < 45.25,
            "where it struck"
        );
        for _ in 0..40 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(combat.effects.is_empty(), "over after a while");
    }

    #[test]
    fn a_shot_down_aircraft_falls_on_a_curve_tumbling_and_smoking_and_blows_up_on_the_ground() {
        let mut plane = Unit::for_test(0.0, 2715.0, UnitKind::Aircraft);
        plane.heading = 0.0;
        plane.destination = (1358.0, 2715.0);
        plane.altitude = 135.8;
        let mut combat = Combat::default();
        combat.shoot_down(&plane);
        let mut units: [Unit; 0] = [];
        let start_bank = combat.wrecks[0].unit.bank;
        let mut heights = vec![combat.wrecks[0].unit.altitude];
        let mut last_x = 0.0;
        while let Some(wreck) = combat.wrecks.first() {
            last_x = wreck.unit.x;
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            if let Some(wreck) = combat.wrecks.first() {
                heights.push(wreck.unit.altitude);
                assert_ne!(wreck.unit.bank, start_bank, "it tumbles");
            }
            assert!(heights.len() < 200, "it lands");
        }
        assert!(
            last_x > 45.25,
            "it carried on the way it was going: {last_x}"
        );
        let drops: Vec<f32> = heights.windows(2).map(|h| h[0] - h[1]).collect();
        assert!(
            drops.windows(2).all(|d| d[1] > d[0]),
            "it falls faster and faster"
        );
        assert_eq!(combat.blasts.len(), 1, "it blows up where it hits");
        assert!(combat.blasts[0].at.1 < 0.4525);
        assert!(combat.particles.iter().any(|p| p.smoke));
    }

    #[test]
    fn a_wreck_hurts_nobody_and_nothing_can_hit_it() {
        let mut plane = Unit::for_test(0.0, 2715.0, UnitKind::Aircraft);
        plane.altitude = 90.51;
        let mut combat = Combat::default();
        combat.shoot_down(&plane);
        let mut units = [target_at(0.0, 2715.0)];
        let health = units[0].health;
        run(&mut combat, &mut units, 3.0);
        assert!(combat.wrecks.is_empty());
        assert_eq!(units[0].health, health);
    }

    #[test]
    fn an_eruption_dies_down_and_explosions_still_find_room() {
        let mut combat = Combat::default();
        combat.eruptions.push(Eruption {
            at: (0.0, 0.0, 1810.0),
            life: 1.0,
            owed: 0.0,
        });
        for _ in 0..(ERUPTION_SECONDS * 50.0) as usize + 1 {
            combat.work_eruptions(0.02);
        }
        assert!(
            combat.eruptions.iter().all(|e| e.at != (0.0, 0.0, 1810.0)),
            "it ended"
        );
        combat.particles.clear();
        for _ in 0..400 {
            combat.eruptions.push(Eruption {
                at: (0.0, 0.0, 1810.0),
                life: 1.0,
                owed: 0.0,
            });
            combat.work_eruptions(0.05);
        }
        assert!(combat.particles.len() <= ERUPTION_PARTICLES_AT_MOST);
        let before = combat.particles.len();
        combat.explode((0.0, 0.0, 1810.0), 45.25);
        assert!(combat.particles.len() > before);
    }

    #[test]
    fn nothing_erupts_on_its_own() {
        let mut combat = Combat::default();
        for _ in 0..1000 {
            combat.advance(&mut [], &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(combat.eruptions.is_empty() && combat.particles.is_empty());
    }

    /// A unit of a role at a point, for the player, its weapon as the role's.
    fn as_role(role: Role, x: f32, z: f32) -> Unit {
        let mut unit = Unit::for_test(x, z, role.kind());
        unit.role = role;
        unit.weapon =
            crate::units::new_building(flat(), (x, z), role, (0, TeamColor::Blue), 1).weapon;
        unit.id = 1;
        unit.cooldown = 0.0;
        unit.heading = 0.0;
        unit
    }

    #[test]
    fn from_high_ground_a_unit_fires_a_tile_farther_for_each_height_level() {
        // A Sardaukar's rifle reaches 9 tiles, and 10 from 64 up, GAME.EXE's first level.
        let far = 9.5 * CELL_SIDE;
        for (y, hits) in [(0.0, false), (63.0, false), (64.0, true)] {
            let mut rifle = as_role(Role::ImSardaukar, 0.0, 2715.0);
            rifle.y = y;
            let target = target_at(far, 2715.0);
            let before = target.health;
            let mut units = [rifle, target];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 2.0);
            assert_eq!(units[1].health < before, hits, "from {y}");
        }
    }

    #[test]
    fn a_lobbed_shell_flies_as_the_rules_gravity_has_it_at_an_angle_its_gun_raises_to() {
        let mortar = Lob {
            reach: 15.0 * CELL_SIDE,
            raise: (30f32.to_radians(), 90f32.to_radians()),
        };
        // At its whole reach on the flat it goes at 45°: as fast across as up, so it flies
        // as many updates as its reach over that speed, √(480·1)·cos 45°.
        let reach = 15.0 * CELL_SIDE;
        let (seconds, arc) = mortar.flight(reach, 0.0).unwrap();
        let updates = reach / (reach.sqrt() * FRAC_PI_4.cos());
        assert!((seconds * UPDATES_PER_SECOND - updates).abs() < 0.01);
        assert!((arc - updates * updates / 8.0).abs() < 0.01);
        assert!(
            mortar.flight(reach + 1.0, 0.0).is_none(),
            "past it, not at all"
        );
        assert!(
            mortar.flight(reach + 32.0, -64.0).is_some(),
            "but farther down"
        );
        // Close by, its gun takes the steep way, raised at least 30°; a deployed Kobra's,
        // from 30° down, the flat way, nearer the middle of its own.
        let kobra = Lob {
            raise: ((-30f32).to_radians(), 90f32.to_radians()),
            ..mortar
        };
        let near = 5.0 * CELL_SIDE;
        assert!(mortar.flight(near, 0.0).unwrap().0 > 2.0 * kobra.flight(near, 0.0).unwrap().0);
    }

    #[test]
    fn an_ixian_infiltrator_goes_unseen_and_deployed_blows_up_with_a_saboteurs_bomb() {
        let infiltrator = as_role(Role::IxInfiltrator, 0.0, 2715.0);
        assert_eq!(infiltrator.weapon, WeaponKind::Unarmed);
        assert!(infiltrator.is_cloaked() && Role::IxInfiltrator.can_deploy());
        let mut units = [infiltrator, target_at(22.63, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.5);
        assert!(units.iter().all(|u| u.alive), "nothing before it deploys");
        crate::units::switch_deployed(&mut units[0]);
        assert_eq!(units[0].weapon, WeaponKind::Unarmed);
        run(&mut combat, &mut units, 0.05);
        assert!(
            !units[0].alive && !units[1].alive,
            "it goes, and takes them with it"
        );
        let fremen = as_role(Role::FrFremen, 0.0, 2715.0);
        assert!(fremen.is_cloaked(), "a Fremen warrior goes unseen too");
        assert_eq!(fremen.weapon, WeaponKind::Sniper);
        assert_eq!(as_role(Role::GuMaker, 0.0, 0.0).weapon, WeaponKind::Mortar);
    }

    #[test]
    fn a_deployed_saboteur_blows_up_everyone_around_it_and_itself() {
        let mut bomber = as_role(Role::OrSaboteur, 0.0, 2715.0);
        assert_eq!(bomber.weapon, WeaponKind::Unarmed);
        let mut friend = Unit::for_test(45.25, 2715.0, UnitKind::Infantry);
        friend.id = 3;
        let mut tank = target_at(90.51, 2715.0);
        tank.kind = UnitKind::Vehicle;
        tank.health = 300.0;
        let far = target_at(OR_SABOTEUR_BLAST_RADIUS + 90.51, 2715.0);
        let mut units = [bomber, target_at(22.63, 2715.0), friend, tank, far];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.5);
        assert!(units.iter().all(|u| u.alive), "nothing before it deploys");
        crate::units::switch_deployed(&mut units[0]);
        bomber = units[0];
        assert!(bomber.deployed);
        run(&mut combat, &mut units, 0.05);
        assert!(!units[0].alive, "it goes with it");
        assert!(!units[1].alive && !units[2].alive, "enemy and friend alike");
        assert!(units[3].health < 300.0 * 0.5, "even a vehicle badly");
        assert!(
            units[4].alive && units[4].health == units[4].max_health(),
            "not beyond"
        );
        assert!(!combat.blasts.is_empty());
    }

    #[test]
    fn a_buzzsaw_cuts_down_infantry_its_blade_reaches_but_not_vehicles() {
        let saw = as_role(Role::HkBuzzsaw, 0.0, 2715.0);
        let mut tank = target_at(SAW_AHEAD + 13.58, 2742.0);
        tank.kind = UnitKind::Vehicle;
        tank.id = 3;
        let mut units = [saw, target_at(SAW_AHEAD + 9.051, 2715.0), tank];
        units[0].cooldown = 1e9;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.5);
        assert!(!units[1].alive, "cut down");
        assert_eq!(units[2].health, units[2].max_health(), "only infantry");
    }

    #[test]
    fn a_flame_tank_sprays_from_two_nozzles_at_ten_and_two_oclock() {
        // Its target is ahead and to the right, where its two o'clock nozzle points.
        let way = FLAME_TANK_NOZZLES[1];
        let target = target_at(90.51 * way.cos(), 2715.0 + 90.51 * way.sin());
        let mut units = [as_role(Role::HkFlame, 0.0, 2715.0), target];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.3);
        assert!(
            units[0].heading.abs() < 0.2,
            "it hardly turns: {}",
            units[0].heading
        );
        assert!(units[1].health < units[1].max_health());
        let headings: Vec<f32> = combat.sprays.iter().map(|s| s.heading).collect();
        assert!(
            headings
                .iter()
                .any(|h| (h - units[0].heading - way).abs() < 0.01)
        );
        assert!(
            headings
                .iter()
                .any(|h| (h - units[0].heading + way).abs() < 0.01)
        );
    }

    #[test]
    fn a_buzzsaw_fires_its_twin_guns_in_turn() {
        for role in [Role::HkBuzzsaw] {
            let mut units = [as_role(role, 0.0, 2715.0), target_at(90.5, 2715.0)];
            let mut combat = Combat::default();
            let mut fired_from = Vec::new();
            for _ in 0..200 {
                let known = combat.flares.len();
                combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
                if combat.flares.len() > known {
                    fired_from.push(combat.flares.last().unwrap().at);
                }
            }
            assert!(fired_from.len() >= 2, "{role:?}");
            assert!(distance(fired_from[0], fired_from[1]) > 9.051, "{role:?}");
        }
    }

    #[test]
    fn a_three_medal_sniper_is_invisible_until_it_opens_fire_and_then_for_a_while() {
        let mut sniper = target_at(271.5, 2715.0);
        sniper.role = Role::AtSniper;
        sniper.weapon = WeaponKind::Sniper;
        sniper.cooldown = 0.0;
        sniper.heading = PI;
        let rifle = shooter(WeaponKind::Bullet);
        assert!(
            rifle.can_attack(&sniper, &Relations::of_teams(&TEAMS)),
            "seen without medals"
        );
        sniper.gain_experience(1000);
        assert_eq!(sniper.rank(), 3);
        assert!(sniper.is_cloaked());
        assert!(
            !rifle.can_attack(&sniper, &Relations::of_teams(&TEAMS)),
            "with three it is not"
        );
        let mut units = [rifle, sniper];
        units[0].health = 1e9;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.1);
        assert!(units[1].revealed > 0.0, "it fired");
        assert!(
            units[0].can_attack(&units[1], &Relations::of_teams(&TEAMS)),
            "and gave itself away"
        );
        units[1].cooldown = 1e9;
        run(&mut combat, &mut units, REVEAL_SECONDS + 0.1);
        assert!(units[1].is_cloaked(), "gone again");
    }

    #[test]
    fn an_enemy_scout_in_range_is_fired_on_unprompted_though_it_cannot_be_ordered_attacked() {
        let mut scout = target_at(90.5, 2715.0);
        scout.role = Role::Scout;
        // Enough to live through a shot: one of a rifle's kills a whole scout.
        scout.health = WeaponKind::Bullet.damage() * 2.0;
        let rifle = shooter(WeaponKind::Bullet);
        assert!(
            !rifle.can_attack(&scout, &Relations::of_teams(&TEAMS)),
            "it cannot be pointed out"
        );
        let mut units = [rifle, scout];
        let mut combat = Combat::default();
        let before = units[1].health;
        run(&mut combat, &mut units, 0.05);
        assert!(units[1].health < before, "but it is shot at");
        assert!(units[1].is_cloaked(), "and stays invisible");
    }

    #[test]
    fn an_invisible_sniper_is_not_fired_on_unprompted() {
        let mut sniper = target_at(181.0, 2715.0);
        sniper.role = Role::AtSniper;
        sniper.gain_experience(1000);
        sniper.health = sniper.max_health();
        let mut units = [shooter(WeaponKind::Bullet), sniper];
        let mut combat = Combat::default();
        let before = units[1].health;
        run(&mut combat, &mut units, 3.0);
        assert_eq!(units[1].health, before);
    }

    #[test]
    fn a_soldier_dies_as_it_was_last_hurt_blown_up_if_an_explosion_just_went_off_and_then_goes() {
        let mut combat = Combat::default();
        let mut burnt = target_at(181.0, 2715.0);
        burnt.wound = Wound::Burnt;
        combat.drop_body(&burnt);
        assert_eq!(combat.bodies[0].wound, Wound::Burnt);
        combat.explode((176.5, 13.58, 2715.0), 135.8);
        let mut shot = burnt;
        shot.wound = Wound::Shot;
        combat.drop_body(&shot);
        assert_eq!(combat.bodies[1].wound, Wound::BlownUp);
        combat.drop_body(&burnt);
        assert_eq!(
            combat.bodies[2].wound,
            Wound::Burnt,
            "what burnt it says so"
        );
        assert!(combat.ragdolls.is_empty(), "no ragdoll any more");
        let mut units: [Unit; 0] = [];
        run(&mut combat, &mut units, BODY_SECONDS - 1.0);
        assert_eq!(combat.bodies.len(), 3, "it lies there");
        run(&mut combat, &mut units, 1.5);
        assert!(combat.bodies.is_empty(), "and is gone in time");
    }

    #[test]
    fn a_soldier_is_burnt_by_flame_gassed_by_gas_and_shot_by_bullets() {
        for (weapon, wound) in [
            (WeaponKind::Flame, Wound::Burnt),
            (WeaponKind::Gas, Wound::Gassed),
            (WeaponKind::Bullet, Wound::Shot),
            (WeaponKind::Missile, Wound::BlownUp),
        ] {
            let mut units = [shooter(weapon), target_at(181.0, 2715.0)];
            let by = Shooter::of(&units[0]);
            hit(&mut units, 1, weapon, by, &Relations::of_teams(&TEAMS));
            assert_eq!(units[1].wound, wound, "{weapon:?}");
        }
    }

    // Our own ragdoll's tests, from before the original's deaths took its place:
    // #[test]
    // fn a_soldier_caught_by_an_explosion_is_thrown_away_from_it_and_comes_down() {
    //     let soldier = target_at(181.0, 2715.0);
    //     let mut combat = Combat::default();
    //     combat.explode((135.8, 13.58, 2715.0), 90.51);
    //     combat.drop_body(&soldier);
    //     let start = combat.ragdolls[0].joints[RAGDOLL_PELVIS];
    //     let mut highest = start.1;
    //     for _ in 0..200 {
    //         combat.flop_ragdolls(flat(), 1.0 / 60.0);
    //         highest = highest.max(combat.ragdolls[0].joints[RAGDOLL_PELVIS].1);
    //     }
    //     let doll = &combat.ragdolls[0];
    //     assert!(highest > start.1 + 22.63, "up it goes: {highest}");
    //     assert!(
    //         doll.joints[RAGDOLL_PELVIS].0 > start.0 + 45.25,
    //         "away from it"
    //     );
    //     assert!(doll.joints[RAGDOLL_PELVIS].1 < 22.63, "and down again");
    //     for (&(a, b), &rest) in RAGDOLL_BONES.iter().zip(&doll.rest) {
    //         let apart = distance(doll.joints[a], doll.joints[b]);
    //         assert!((apart - rest).abs() < rest * 0.15, "held together");
    //     }
    // }

    // #[test]
    // fn a_soldier_right_on_top_of_an_explosion_does_not_land_far_away() {
    //     let soldier = target_at(181.0, 2715.0);
    //     let mut combat = Combat::default();
    //     combat.explode((176.5, 13.58, 2715.0), 135.8);
    //     combat.drop_body(&soldier);
    //     for _ in 0..180 {
    //         combat.flop_ragdolls(flat(), 1.0 / 60.0);
    //     }
    //     let pelvis = combat.ragdolls[0].joints[RAGDOLL_PELVIS];
    //     assert!(
    //         (pelvis.0 - 181.0).hypot(pelvis.2 - 2715.0) < 158.4,
    //         "{pelvis:?}"
    //     );
    // }

    // #[test]
    // fn about_half_of_those_thrown_go_head_over_heels() {
    //     const TRIES: usize = 40;
    //     let mut combat = Combat::default();
    //     let mut went_over = 0;
    //     for _ in 0..TRIES {
    //         let soldier = target_at(181.0, 2715.0);
    //         combat.blasts.clear();
    //         combat.explode((135.8, 13.58, 2715.0), 90.51);
    //         combat.ragdolls.clear();
    //         combat.drop_body(&soldier);
    //         let mut over = false;
    //         for _ in 0..50 {
    //             combat.flop_ragdolls(flat(), 1.0 / 60.0);
    //             let doll = &combat.ragdolls[0];
    //             let (head, pelvis) = (doll.joints[RAGDOLL_HEAD], doll.joints[RAGDOLL_PELVIS]);
    //             over |= pelvis.1 > 18.1 && head.1 < pelvis.1;
    //         }
    //         went_over += usize::from(over);
    //     }
    //     assert!(
    //         (TRIES / 4..=TRIES * 3 / 4).contains(&went_over),
    //         "{went_over}"
    //     );
    // }

    // #[test]
    // fn a_soldier_shot_just_falls_where_it_stood_and_is_gone_in_time() {
    //     let soldier = target_at(181.0, 2715.0);
    //     let mut combat = Combat::default();
    //     combat.drop_body(&soldier);
    //     let start = combat.ragdolls[0].joints[RAGDOLL_PELVIS];
    //     for _ in 0..120 {
    //         combat.flop_ragdolls(flat(), 1.0 / 60.0);
    //     }
    //     let doll = &combat.ragdolls[0];
    //     let pelvis = doll.joints[RAGDOLL_PELVIS];
    //     assert!(
    //         (pelvis.0 - start.0).hypot(pelvis.2 - start.2) < 45.25,
    //         "stays"
    //     );
    //     assert!(doll.joints[RAGDOLL_HEAD].1 < 9.051, "down flat");
    //     for _ in 0..(RAGDOLL_SECONDS * 60.0) as usize {
    //         combat.flop_ragdolls(flat(), 1.0 / 60.0);
    //     }
    //     assert!(combat.ragdolls.is_empty());
    // }

    #[test]
    fn what_is_going_up_does_not_fire_and_is_welded() {
        let mut tower = as_role(Role::HkGunTurret, 0.0, 2715.0);
        tower.constructing = Role::HkGunTurret.construction_seconds(tower.house) / 2.0;
        tower.cooldown = 0.0;
        let mut units = [tower, target_at(135.8, 2715.0)];
        let before = units[1].health;
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.1);
        assert_eq!(units[1].health, before);
        assert!(combat.particles.iter().any(|p| !p.smoke && !p.flame));
    }

    #[test]
    fn a_blast_harms_an_enemy_scout() {
        let mut scout = target_at(181.0, 2715.0);
        scout.role = Role::Scout;
        let mut bomber = as_role(Role::OrSaboteur, 135.8, 2715.0);
        crate::units::switch_deployed(&mut bomber);
        let mut units = [bomber, scout];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.05);
        assert!(!units[1].alive, "caught in the blast");
    }

    #[test]
    fn a_kobra_fires_its_cannon_on_tracks_and_shells_from_farther_off_deployed() {
        let mut kobra = as_role(Role::OrKobra, 0.0, 2715.0);
        assert_eq!(kobra.weapon, WeaponKind::Cannon);
        crate::units::switch_deployed(&mut kobra);
        assert_eq!(kobra.weapon, WeaponKind::Siege);
        assert!(WeaponKind::Siege.range() > as_role(Role::OrKobra, 0.0, 2715.0).range());
        // More shots a minute than a heavy strider's four cannons with their calm after.
        let bombard = 60.0 / (BOMBARD_CALM_SECONDS + 0.5 * 3.0) * 4.0;
        assert!(60.0 / WeaponKind::Siege.cooldown() > bombard);
        let far = WeaponKind::Siege.range() - 45.25;
        let mut units = [kobra, target_at(far, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.2);
        assert!(
            combat.shells.is_empty(),
            "not while its cannon is still going up"
        );
        units[0].popped = 1.0;
        // Raising it onto its aim first.
        run(&mut combat, &mut units, 0.5);
        assert_eq!(combat.shells.len(), 1, "one at a time");
        run(&mut combat, &mut units, 6.0);
        assert!(units[1].health < units[1].max_health(), "from that far");
        crate::units::switch_deployed(&mut units[0]);
        assert_eq!(units[0].weapon, WeaponKind::Cannon, "packed up again");
    }

    #[test]
    fn a_deployed_kobra_swings_its_cannon_round_onto_its_aim_and_its_body_stays_put() {
        let mut kobra = as_role(Role::OrKobra, 0.0, 2715.0);
        crate::units::switch_deployed(&mut kobra);
        kobra.popped = 1.0;
        let heading = kobra.heading;
        // Behind it, to its left.
        let behind = WeaponKind::Siege.range() * 0.5;
        let (sin, cos) = (heading + 2.5).sin_cos();
        let enemy = target_at(behind * cos, 2715.0 + behind * sin);
        let mut units = [kobra, enemy];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.1);
        assert!(combat.shells.is_empty(), "not before its cannon is round");
        assert!(units[0].gun_turn != 0.0, "swinging");
        run(&mut combat, &mut units, 3.0);
        assert_eq!(units[0].heading, heading, "its body stays put");
        assert!(
            crate::units::turn_between(heading + units[0].gun_turn, heading + 2.5).abs() < 0.05,
            "its cannon is round onto its aim: {}",
            units[0].gun_turn
        );
        assert!(!combat.shells.is_empty() || units[1].health < units[1].max_health());
        let (x, _, z) = units[0].muzzle();
        let towards = (z - units[0].z).atan2(x - units[0].x);
        assert!(
            crate::units::turn_between(towards, heading + 2.5).abs() < 0.3,
            "it fires from the cannon's end, swung round"
        );
    }

    #[test]
    fn a_barrel_shot_to_pieces_blows_up_setting_off_the_next_and_hurting_what_is_near() {
        let barrel = |x: f32, id: u32| {
            let mut barrel = as_role(Role::Prop(crate::units::Prop::Barrel), x, 2715.0);
            barrel.health = barrel.max_health();
            barrel.owner = crate::units::NEUTRAL;
            barrel.id = id;
            barrel
        };
        let mut tank = target_at(150.0, 2715.0);
        tank.role = Role::HkAssault;
        tank.kind = UnitKind::Vehicle;
        tank.health = tank.max_health();
        let far = target_at(2000.0, 2715.0);
        let mut units = [barrel(0.0, 10), barrel(100.0, 11), tank, far];
        hurt(&mut units[0], f32::INFINITY);
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(!units[1].alive, "the barrel beside it went up too");
        assert!(
            units[2].health < units[2].max_health(),
            "the tank near them is hurt"
        );
        assert_eq!(
            units[3].health,
            units[3].max_health(),
            "what is far off is not"
        );
        assert!(!combat.blasts.is_empty());
        // As the game does, the dead are cleared away before the next.
        let mut left: Vec<Unit> = units.into_iter().filter(|u| u.alive).collect();
        let before = combat.blasts.len();
        combat.advance(&mut left, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(combat.blasts.len() <= before, "each goes up once");
    }

    #[test]
    fn dug_in_infantry_turn_round_to_face_what_they_fire_at() {
        for role in [Role::AtKindjal, Role::OrMortar] {
            let mut soldier = as_role(role, 0.0, 2715.0);
            crate::units::switch_deployed(&mut soldier);
            soldier.popped = 1.0;
            let heading = soldier.heading;
            let away = soldier.range() * 0.5;
            let (sin, cos) = (heading + 2.0).sin_cos();
            let mut units = [soldier, target_at(away * cos, 2715.0 + away * sin)];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 3.0);
            assert!(
                crate::units::turn_between(units[0].heading, heading + 2.0).abs() < 0.05,
                "{role:?} faces its aim: {} for {}",
                units[0].heading,
                heading + 2.0
            );
        }
    }

    #[test]
    fn a_laser_tank_never_fires_at_aircraft() {
        let mut units = [
            as_role(Role::OrLaserTank, 0.0, 2715.0),
            target_at(135.8, 2715.0),
        ];
        units[1].kind = UnitKind::Aircraft;
        units[1].role = Role::AtOrni;
        units[1].altitude = 135.8;
        assert!(!units[0].can_fire_on(&units[1]));
        let health = units[1].health;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 3.0);
        assert_eq!(units[1].health, health);
        units[1].altitude = 0.0;
        units[1].kind = UnitKind::Vehicle;
        units[1].role = Role::HkAssault;
        run(&mut combat, &mut units, 3.0);
        assert!(units[1].health < health, "but on the ground it does");
    }

    /// An anti-aircraft mine of the player's, and an enemy of the given kind and role a way off it.
    fn mine_and(kind: UnitKind, role: Role, away: f32) -> [Unit; 2] {
        let mine = as_role(Role::OrAdp, 0.0, 2715.0);
        let mut other = Unit::for_test(away, 2715.0, kind);
        other.role = role;
        other.weapon = WeaponKind::Unarmed;
        other.owner = 1;
        other.id = 2;
        [mine, other]
    }

    #[test]
    fn an_anti_aircraft_mine_bursts_into_six_rockets_chasing_the_enemy_aircraft_that_comes_near() {
        let mut units = mine_and(UnitKind::Aircraft, Role::AtOrni, 135.8);
        units[1].altitude = units[0].altitude;
        let health = units[1].health;
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(!units[0].alive, "it is spent");
        assert_eq!(combat.missiles.len(), 6);
        assert!(combat.missiles.iter().all(|m| m.target_id == 2));
        let ways: Vec<Point> = combat.missiles.iter().map(|m| m.direction).collect();
        assert!(ways.windows(2).any(|w| w[0] != w[1]), "every which way");
        run(&mut combat, &mut units, 4.0);
        assert!(units[1].health < health - FULL, "{}", units[1].health);
    }

    #[test]
    fn an_anti_aircraft_mine_waits_for_aircraft_that_are_enemies_and_near() {
        for (kind, role, away, owner) in [
            (UnitKind::Aircraft, Role::AtOrni, 452.5, 1),
            (UnitKind::Aircraft, Role::AtOrni, 135.8, 0),
            (UnitKind::Vehicle, Role::HkAssault, 45.25, 1),
        ] {
            let mut units = mine_and(kind, role, away);
            units[1].owner = owner;
            if kind == UnitKind::Aircraft {
                units[1].altitude = units[0].altitude;
            }
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 0.5);
            assert!(units[0].alive, "{role:?} {away} {owner}");
            assert!(combat.missiles.is_empty());
        }
    }

    #[test]
    fn an_eyes_bombs_fall_around_under_it_and_hit_buildings_hardest() {
        let mut eye = as_role(Role::OrEits, 0.0, 2715.0);
        eye.altitude = 181.0;
        let mut building = Unit::for_test(45.25, 2715.0, UnitKind::Building);
        building.owner = 1;
        let mut tank = Unit::for_test(-45.25, 2715.0, UnitKind::Vehicle);
        tank.owner = 1;
        tank.weapon = WeaponKind::Unarmed;
        let mut units = [building, tank];
        let full = units.map(|u| u.health);
        let mut combat = Combat::default();
        combat.drop_bombs(&eye, flat());
        assert_eq!(combat.shells.len(), 6);
        for shell in &combat.shells {
            let (x, _, z) = shell.landing();
            let out = x.hypot(z - 2715.0);
            assert!(out > 22.63 && out <= BOMB_SPREAD + 0.4525, "{out}");
        }
        // Falling from rest, a bomb is still high up halfway through its fall.
        let mut first = combat.shells[0];
        first.elapsed = first.duration / 2.0;
        assert!(first.position().1 > 131.2, "{:?}", first.position());
        run(&mut combat, &mut units, 2.0);
        assert!(combat.shells.is_empty());
        let lost = [0, 1].map(|i| full[i] - units[i].health.max(0.0));
        assert!(lost[0] > 2.0 * lost[1], "{lost:?}");
    }

    fn run(combat: &mut Combat, units: &mut [Unit], seconds: f32) {
        for _ in 0..(seconds / 0.05).round() as usize {
            combat.advance(units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
    }

    /// A deviator of the player's, red, and an enemy tank of blue, both on open ground.
    fn deviator_and_tank() -> [Unit; 2] {
        let mut deviator = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        (deviator.role, deviator.weapon, deviator.id) = (Role::OrDeviator, WeaponKind::Deviate, 1);
        deviator.color = TeamColor::Red;
        let mut tank = Unit::for_test(200.0, 2715.0, UnitKind::Vehicle);
        (tank.role, tank.weapon, tank.id, tank.owner) = (Role::HkAssault, WeaponKind::Cannon, 2, 1);
        tank.color = TeamColor::Blue;
        [deviator, tank]
    }

    #[test]
    fn a_deviators_gas_has_an_enemy_machine_fight_for_its_side_a_while_then_go_back() {
        let mut units = deviator_and_tank();
        let health = units[1].health;
        units[0].go_after(2);
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 3.0);
        assert_eq!(
            (units[1].owner, units[1].color),
            (0, TeamColor::Red),
            "turned"
        );
        assert_eq!(
            units[1].health, health,
            "unhurt, as GAME.EXE's Deviate bullet leaves it"
        );
        // The rules' second DeviateDuration, 500 updates, is the one GAME.EXE keeps.
        crate::units::advance(&mut units, flat(), &Relations::of_teams(&TEAMS), 19.0);
        assert_eq!(units[1].owner, 0, "for a while");
        crate::units::advance(&mut units, flat(), &Relations::of_teams(&TEAMS), 1.1);
        assert_eq!(
            (units[1].owner, units[1].color),
            (1, TeamColor::Blue),
            "and back"
        );
    }

    fn under_way(role: Role, kind: UnitKind) -> Unit {
        let mut unit = Unit::for_test(0.0, 2715.0, kind);
        unit.role = role;
        unit.weapon = WeaponKind::Unarmed;
        unit.destination = (1358.0, 2715.0);
        unit
    }

    #[test]
    fn tornados_come_along_on_their_own_stay_on_the_land_and_throw_up_dust_then_die_down() {
        let terrain = Terrain::open_with_cliff(0.0, 2715.0, 271.5);
        let mut combat = Combat::default();
        let mut seen = false;
        for _ in 0..2000 {
            combat.stir_tornados(&terrain, 0.05);
            for tornado in &combat.tornados {
                seen = true;
                assert!(terrain.can_walk(tornado.at.0, tornado.at.2), "{tornado:?}");
            }
        }
        assert!(seen);
        assert!(combat.tornados.len() <= 3);
        assert!(!combat.wisps.is_empty(), "dust where it touches down");

        let deck = Terrain::open_rock();
        let mut combat = Combat::default();
        for _ in 0..2000 {
            combat.stir_tornados(&deck, 0.05);
        }
        assert!(combat.tornados.is_empty(), "none without sand");
    }

    #[test]
    fn a_drill_throws_up_sparks_and_dust_only_while_it_bites() {
        let mut mcv = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        mcv.role = Role::Mcv;
        mcv.weapon = WeaponKind::Unarmed;
        mcv.health = mcv.max_health();
        let mut units = [mcv];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.2);
        assert_eq!(combat, Combat::default(), "not while it drives");
        units[0].deployment = crate::units::Deployment::Drilling;
        units[0].constructing = crate::units::CONSTRUCTION_SECONDS * 0.5;
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.1);
        assert!(!combat.particles.is_empty() && !combat.wisps.is_empty());
    }

    #[test]
    fn what_is_destroyed_throws_ten_pieces_of_its_rules_debris_up_and_out() {
        let mut combat = Combat::default();
        let mut trike = Unit::for_test(640.0, 640.0, UnitKind::Vehicle);
        trike.role = Role::AtTrike;
        combat.throw_debris(&trike);
        assert_eq!(combat.debris.len(), 10);
        for piece in &combat.debris {
            assert_eq!(piece.debris, Debris::Small);
            assert_eq!(piece.at, (640.0, trike.y, 640.0));
            let (x, y, z) = piece.velocity;
            let speed = (x * x + y * y + z * z).sqrt();
            assert!((11.99..=50.01).contains(&speed), "{speed}");
            assert!(
                y >= speed * 50f32.to_radians().cos() - 0.01,
                "at most 50° from up"
            );
            assert!((10..30).contains(&piece.left));
            for spin in piece.spin {
                assert!((2.0..=9.0).contains(&spin.abs()), "{spin}");
            }
        }
        let headings: Vec<_> = combat.debris.iter().map(|p| p.velocity.0).collect();
        assert!(
            headings.windows(2).any(|w| w[0] != w[1]),
            "each its own way"
        );

        combat.debris.clear();
        let mut flame = trike;
        flame.role = Role::HkFlame;
        combat.throw_debris(&flame);
        assert!(combat.debris.is_empty(), "none in its rules");
    }

    #[test]
    fn a_piece_of_debris_falls_and_slows_bounces_and_is_gone_once_it_lies_or_its_time_is_up() {
        let terrain = Terrain::blank(40, 40);
        let ways = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut piece = DebrisPiece {
            debris: Debris::Large,
            at: (640.0, 100.0, 640.0),
            before: (640.0, 100.0, 640.0),
            ways,
            ways_before: ways,
            velocity: (10.0, 0.0, 0.0),
            spin: [2.0, 3.0],
            left: 20,
            since: 0.0,
        };
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(piece.update(&terrain));
        let (x, y, _) = piece.velocity;
        assert!(near(x, 9.3) && near(y, -1.86), "{x} {y}");
        assert!(near(piece.at.0, 649.3) && near(piece.at.1, 98.14));
        assert_eq!(piece.left, 19);
        assert!(near(piece.spin[0], 1.9992) && near(piece.spin[1], 2.9991));
        let [along, up, _] = piece.ways;
        assert!(
            near(along[1], 0.0) && !near(along[0], 1.0),
            "turned about up"
        );
        assert!(near(up[2].abs(), 2f32.to_radians().sin()), "and about x");

        // Coming down hard it bounces up with a tenth of its speed.
        piece.at.1 = 1.0;
        piece.velocity = (0.0, -60.0, 0.0);
        assert!(piece.update(&terrain));
        assert!(near(piece.velocity.1, 5.766), "{}", piece.velocity.1);
        assert!(near(piece.at.1, DEBRIS_LIFTED));
        // Coming down slowly it lies there, and is gone.
        piece.at.1 = 0.5;
        piece.velocity = (0.0, -1.0, 0.0);
        assert!(!piece.update(&terrain));
        // As it is once its time is up, or it is off the map.
        piece.at = (640.0, 100.0, 640.0);
        piece.left = 0;
        assert!(!piece.update(&terrain));
        piece.left = 5;
        piece.at.0 = -20.0;
        assert!(!piece.update(&terrain));
    }

    #[test]
    fn thrown_debris_is_gone_within_its_longest_flight() {
        let mut combat = Combat::default();
        let mut harvester = Unit::for_test(640.0, 640.0, UnitKind::Vehicle);
        harvester.role = Role::Harvester;
        combat.throw_debris(&harvester);
        let mut units = Vec::new();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.5);
        let (x, y, z) = combat.debris[0].place().0;
        assert!(y > harvester.y && (x, z) != (640.0, 640.0), "on its way");
        let longest = (DEBRIS_UPDATES.0 + DEBRIS_UPDATES.1) as f32 / UPDATES_PER_SECOND;
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), longest);
        assert!(combat.debris.is_empty());
    }

    #[test]
    fn a_carryall_under_way_trails_vapor_from_both_wing_ends_and_stopped_it_does_not() {
        let mut units = [under_way(Role::AdvCarryall, UnitKind::Aircraft)];
        units[0].altitude = 181.0;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.5);
        let tips = units[0].wing_tips();
        assert_eq!(tips[0].1, tips[1].1, "level wings");
        for tip in tips {
            assert!(
                combat.wisps.iter().any(|w| w.position.2 == tip.2),
                "from {tip:?}"
            );
        }
        let mut units = [under_way(Role::AdvCarryall, UnitKind::Aircraft)];
        units[0].destination = (units[0].x, units[0].z);
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.5);
        assert_eq!(combat.wisps, []);
    }

    #[test]
    fn what_rolls_raises_dust_on_sand_and_what_walks_or_stands_does_not() {
        let raised = |unit: Unit, terrain: &Terrain| {
            let mut units = [unit];
            let mut combat = Combat::default();
            for _ in 0..10 {
                combat.advance(&mut units, &Relations::of_teams(&TEAMS), terrain, 0.05);
            }
            !combat.wisps.is_empty()
        };
        let sand = flat();
        let tank = under_way(Role::HkAssault, UnitKind::Vehicle);
        assert!(raised(tank, sand), "tracks on sand");
        assert!(raised(under_way(Role::AtTrike, UnitKind::Vehicle), sand));
        assert!(!raised(tank, &Terrain::open_rock()), "tracks on rock");
        assert!(!raised(
            under_way(Role::AtMongoose, UnitKind::Vehicle),
            sand
        ));
        let mut parked = tank;
        parked.destination = (parked.x, parked.z);
        assert!(!raised(parked, sand), "standing still");
    }

    #[test]
    fn bullets_strike_at_once_invisibly_within_range() {
        let mut units = [shooter(WeaponKind::Bullet), target_at(113.2, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(units[1].health < FULL, "hit on the first step");
        assert_eq!(
            combat.flares.len(),
            1,
            "only a flare to see, where it was fired"
        );
        assert_eq!(combat.flares[0].at, units[0].gun_tip());
        assert!(combat.flares[0].direction.0 > 0.9, "towards the target");
        assert!(combat.beams.is_empty() && combat.missiles.is_empty() && combat.blasts.is_empty());
        run(&mut combat, &mut units, 0.2);
        assert!(combat.flares.is_empty(), "and it fades");
    }

    #[test]
    fn nothing_fires_beyond_its_range_or_at_friends() {
        for weapon in [
            WeaponKind::Bullet,
            WeaponKind::Missile,
            WeaponKind::Laser,
            WeaponKind::Mortar,
        ] {
            let mut units = [shooter(weapon), target_at(weapon.range() + 45.25, 2715.0)];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 2.0);
            assert_eq!(units[1].health, FULL, "{weapon:?} out of range");
            assert!(
                combat.missiles.is_empty() && combat.shells.is_empty(),
                "{weapon:?} held fire"
            );

            let mut units = [shooter(weapon), target_at(135.8, 2715.0)];
            let mut combat = Combat::default();
            for _ in 0..40 {
                combat.advance(&mut units, &Relations::of_teams(&[0, 0]), flat(), 0.05);
            }
            assert_eq!(units[1].health, FULL, "{weapon:?} at an ally");
        }
    }

    #[test]
    fn weapons_wait_for_their_cooldown() {
        let mut units = [shooter(WeaponKind::Bullet), target_at(113.2, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.1);
        let after_one = units[1].health;
        assert_eq!(after_one, FULL - WeaponKind::Bullet.damage());
        // The original's infantry rifle reloads for 30 updates.
        let reload = WeaponKind::Bullet.bullet().reload;
        assert_eq!(reload, 1.2);
        run(&mut combat, &mut units, reload - 0.3);
        assert_eq!(units[1].health, after_one, "still reloading");
        run(&mut combat, &mut units, 0.4);
        assert!(units[1].health < after_one, "fires again");
    }

    #[test]
    fn repeated_hits_kill() {
        let mut units = [shooter(WeaponKind::Bullet), target_at(113.2, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 10.0);
        assert!(!units[1].alive);
    }

    #[test]
    fn each_warhead_hurts_each_armour_by_the_originals_share() {
        let against = |weapon: WeaponKind, armour| weapon.bullet().damage_to(armour);
        // An infantry rifle's 219, all of it on a soldier, 40% on heavy armour.
        assert_eq!(against(WeaponKind::Bullet, Armour::None), 219.0);
        assert_eq!(against(WeaponKind::Bullet, Armour::Heavy), 219.0 * 0.4);
        // An 80mm gun the other way round.
        assert!(
            against(WeaponKind::Cannon, Armour::Heavy)
                > against(WeaponKind::Cannon, Armour::None) * 8.0
        );
        assert_eq!(Warhead::AntiAir.share_against(Armour::Aircraft), 1.0);
        assert_eq!(Warhead::Cal50.share_against(Armour::Heavy), 0.02);
        // Three of the rifle's shots kill a soldier, as in the original: 600 health.
        let soldier = Unit::for_test(0.0, 0.0, UnitKind::Infantry);
        assert_eq!(soldier.max_health(), 600.0);
        assert_eq!(soldier.armour(), Armour::None);
        assert!(against(WeaponKind::Bullet, Armour::None) * 3.0 >= soldier.max_health());
    }

    #[test]
    fn a_laser_strikes_at_once_with_a_straight_visible_line_that_fades() {
        let mut units = [shooter(WeaponKind::Laser), target_at(226.3, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(units[1].health < FULL, "immediate");
        assert_eq!(combat.beams.len(), 1, "visible");
        assert_eq!(combat.beams[0].from, units[0].muzzle());
        assert_eq!(combat.beams[0].to, units[1].center());
        run(&mut combat, &mut units, 0.3);
        assert!(combat.beams.is_empty(), "fades");
    }

    #[test]
    fn a_missile_takes_time_to_fly_then_hits_a_standing_target() {
        let mut units = [shooter(WeaponKind::Missile), target_at(294.2, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.missiles.len(), 1);
        assert_eq!(units[1].health, FULL, "not yet");
        // The original's HEAT_B flies 28 a update: 700 a second.
        assert_eq!(WeaponKind::Missile.bullet().speed, Some(700.0));
        run(&mut combat, &mut units, 0.2);
        assert_eq!(units[1].health, FULL, "still flying");
        units[0].cooldown = 1000.0;
        run(&mut combat, &mut units, 3.0);
        assert_eq!(units[1].health, FULL - WeaponKind::Missile.damage());
        assert!(combat.missiles.is_empty());
    }

    #[test]
    fn a_missile_can_be_outrun_and_then_harms_nobody() {
        let mut units = [shooter(WeaponKind::Missile), target_at(497.8, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        units[0].cooldown = 1000.0;
        for _ in 0..200 {
            // Racing away faster than any missile flies.
            units[1].x += 905.1 * 0.05;
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert_eq!(units[1].health, FULL, "it missed");
        assert!(combat.missiles.is_empty(), "and burned out");
    }

    #[test]
    fn a_missile_turns_only_so_fast() {
        let (from, to) = ((1.0, 0.0, 0.0), (0.0, 0.0, 1.0));
        let angle_from_start =
            |turned: Point| (turned.0 * from.0 + turned.1 * from.1 + turned.2 * from.2).acos();
        let turned = turn_towards(from, to, 0.1);
        assert!(
            (angle_from_start(turned) - 0.1).abs() < 0.001,
            "the full allowed turn"
        );
        assert_eq!(turn_towards(from, from, 0.1), from);

        // The same turning rate holds however far off the target is, even almost behind it.
        let half_turn = std::f32::consts::FRAC_1_SQRT_2;
        for away in [
            (-1.0, 0.0, 0.0),
            (-0.9999, 0.0141, 0.0),
            (-half_turn, half_turn, 0.0),
        ] {
            let turned = turn_towards(from, away, 0.1);
            assert!(
                (angle_from_start(turned) - 0.1).abs() < 0.001,
                "{away:?} gave {turned:?}"
            );
            let length = distance((0.0, 0.0, 0.0), turned);
            assert!(
                (length - 1.0).abs() < 0.001,
                "stays a unit vector: {length}"
            );
        }
    }

    #[test]
    fn a_missile_climbs_to_chase_a_target_in_the_air_and_can_dive_again() {
        let mut units = [shooter(WeaponKind::Missile), target_at(67.9, 2715.0)];
        units[1].altitude = 226.3;
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        units[0].cooldown = 1000.0;
        assert_eq!(combat.missiles.len(), 1, "it is in range");
        let mut highest = 0.0_f32;
        while let Some(missile) = combat.missiles.first() {
            highest = highest.max(missile.position.1);
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(highest > 181.0, "it climbed: {highest}");
        assert!(units[1].health < FULL, "and hit it in the air");

        // Launched at something suddenly below it, it comes back down.
        let mut units = [shooter(WeaponKind::Missile), target_at(11.31, 2715.0)];
        units[0].altitude = 678.8;
        units[0].cooldown = 1000.0;
        let mut combat = Combat::default();
        combat.missiles.push(Missile {
            position: units[0].muzzle(),
            direction: (0.0, 1.0, 0.0),
            weapon: WeaponKind::Missile,
            target_id: units[1].id,
            place: None,
            shooter: Shooter::of(&units[0]),
            fuel: 181.0,
            flown: 0.0,
            number: 0,
        });
        let mut lowest = f32::MAX;
        while let Some(missile) = combat.missiles.first() {
            lowest = lowest.min(missile.position.1);
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(lowest < 226.3, "it dived: {lowest}");
    }

    #[test]
    fn a_missile_whose_target_dies_blows_itself_up_at_once_and_harms_nobody() {
        let mut units = [
            shooter(WeaponKind::Missile),
            target_at(203.7, 2715.0),
            target_at(203.7, 2806.0),
        ];
        units[2].id = 3;
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        units[0].cooldown = 1000.0;
        let aimed_at = combat.missiles[0].target_id;
        let index = units.iter().position(|u| u.id == aimed_at).unwrap();
        units[index].alive = false;
        run(&mut combat, &mut units, 0.05);
        assert!(combat.missiles.is_empty(), "it flies no further");
        let other = if index == 1 { 2 } else { 1 };
        assert_eq!(units[other].health, FULL);
    }

    #[test]
    fn a_shell_arcs_and_lands_later_with_an_explosion_hurting_those_near() {
        let mut units = [
            shooter(WeaponKind::Mortar),
            target_at(633.6, 2715.0),
            target_at(656.2, 2738.0),
            target_at(633.6, 2987.0),
        ];
        units[2].id = 3;
        units[3].id = 4;
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        units[0].cooldown = 1000.0;
        assert_eq!(combat.shells.len(), 1);
        assert_eq!(units[1].health, FULL, "not yet");

        let start_y = combat.shells[0].position().1;
        let landing_y = combat.shells[0].landing().1;
        run(&mut combat, &mut units, 1.0);
        let middle = combat.shells[0].position();
        assert!(
            middle.1 > start_y && middle.1 > landing_y,
            "it flies in an arc: {middle:?}"
        );

        run(&mut combat, &mut units, 2.0);
        assert!(combat.shells.is_empty());
        assert!(units[1].health < FULL, "direct hit");
        assert!(units[2].health < FULL, "the one beside it too");
        assert!(units[1].health < units[2].health, "less farther out");
        assert_eq!(units[3].health, FULL, "outside the radius");
    }

    #[test]
    fn a_shell_misses_a_target_that_moves_away() {
        let mut units = [shooter(WeaponKind::Mortar), target_at(633.6, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        units[0].cooldown = 1000.0;
        units[1].z = 3168.0;
        run(&mut combat, &mut units, 3.0);
        assert_eq!(units[1].health, FULL);
        assert!(combat.shells.is_empty(), "it landed all the same");
    }

    #[test]
    fn mortar_shells_hurt_their_own_side_by_half() {
        let mut friend = Unit::for_test(633.6, 2738.0, UnitKind::Infantry);
        friend.id = 9;
        friend.cooldown = 1000.0;
        let mut units = [
            shooter(WeaponKind::Mortar),
            target_at(633.6, 2715.0),
            friend,
        ];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        units[0].cooldown = 1000.0;
        run(&mut combat, &mut units, 3.0);
        assert!(units[1].health < FULL);
        // The original's InkVine_B has FriendlyDamageAmount 50.
        let lost = [FULL - units[1].health, FULL - units[2].health];
        assert!(lost[1] > 0.0 && lost[1] <= lost[0] * 0.5 + 0.01, "{lost:?}");
    }

    /// A side's palace of this house, finished, for its superweapon to leave from.
    fn palace_of(house: Faction, owner: usize) -> Unit {
        let mut palace = as_role(Role::Palace(house), 0.0, 2715.0);
        palace.id = 20 + owner as u32;
        palace.owner = owner;
        palace.constructing = 0.0;
        palace
    }

    #[test]
    fn the_death_hand_leaves_its_palace_at_once_and_arcs_over_to_where_it_was_sent() {
        let palace = palace_of(Faction::Harkonnen, 0);
        let mut units = [palace];
        let mut combat = Combat::default();
        let weapon = Superweapon::HkDeathHand;
        combat.launch_superweapon(weapon, &palace, (2000.0, 0.0, 2715.0));
        // Out at once at its Speed of 40 an update: 2000 away is two seconds.
        run(&mut combat, &mut units, 0.1);
        let (at, way) = combat.launches[0].missile().expect("on its way");
        assert!(
            way.1 > 0.95 && way.0 > 0.0,
            "straight up out of its tube: {way:?}"
        );
        assert!(at.0 < 20.0 && at.1 > palace.y, "{at:?}");
        assert!(at.0 > 0.0 && at.0 < 200.0);
        run(&mut combat, &mut units, 1.0);
        let (at, _) = combat.launches[0].missile().expect("still on its way");
        assert!((at.0 - 1150.0).abs() < 60.0, "over half the way: {at:?}");
        assert!(at.1 > 400.0, "high over the middle: {at:?}");
        run(&mut combat, &mut units, 1.0);
        assert!(combat.launches.is_empty(), "down");
        assert_eq!(combat.stains.len(), 1);
        assert_eq!(
            (combat.stains[0].at.0, combat.stains[0].at.2),
            (2000.0, 2715.0)
        );
        assert!(
            combat
                .spectacles
                .iter()
                .any(|s| s.show == Show::DeathHandBlast)
        );
        let heard: Vec<Show> = combat.take_shows_heard().iter().map(|s| s.show).collect();
        assert_eq!(heard, [Show::DeathHandAway, Show::DeathHandBlast]);
    }

    #[test]
    fn the_death_hands_bomb_spares_its_own_side_but_its_radiation_hurts_all_alike() {
        let palace = palace_of(Faction::Harkonnen, 0);
        let mut enemy = target_at(2000.0, 2715.0);
        enemy.id = 2;
        // Its own soldier where it lands, a foe just past its bomb's reach and one past the
        // radiation's.
        let mut own = Unit::for_test(2000.0, 2730.0, UnitKind::Infantry);
        (own.id, own.cooldown) = (3, 1000.0);
        let mut near = target_at(2000.0 + 150.0, 2715.0);
        near.id = 4;
        let mut far = target_at(2000.0 + 700.0, 2715.0);
        far.id = 5;
        let mut units = [palace, enemy, own, near, far];
        let mut combat = Combat::default();
        let weapon = Superweapon::HkDeathHand;
        combat.launch_superweapon(weapon, &palace, (2000.0, 0.0, 2715.0));
        let lands = 2.0;
        run(&mut combat, &mut units, lands + 0.05);
        // DeathHandBomb: 5000 by Death_W's 90 on what wears no armour, all the way out.
        assert!(!units[1].alive, "the enemy under it");
        assert!(units[2].health > FULL * 0.9, "its own is spared the bomb");
        assert!(units[3].health > FULL * 0.9, "past its 96");
        // DeathHandSplat_B: 15 each update by DeathHandSplat_W's 100, less farther out of 320.
        let before = units[2].health;
        run(&mut combat, &mut units, 0.4);
        let lost = before - units[2].health;
        assert!(
            (lost - 15.0 * 25.0 * 0.4).abs() < 20.0,
            "its own is not spared: {lost}"
        );
        assert!(units[3].health < FULL * 0.9, "the radiation reaches out");
        assert_eq!(units[4].health, FULL, "but not that far");
    }

    #[test]
    fn the_death_hands_radiation_lasts_its_splats_lifespan_and_fades_at_the_end() {
        let mut combat = Combat::default();
        combat.stains.push(Stain {
            at: (0.0, 0.0, 2715.0),
            age: 0.0,
        });
        let mut units: [Unit; 0] = [];
        // Lifespan 1000 updates, fading over its last 100.
        run(&mut combat, &mut units, 35.0);
        assert_eq!(combat.stains[0].shown(), 1.0);
        run(&mut combat, &mut units, 3.0);
        let shown = combat.stains[0].shown();
        assert!(shown > 0.0 && shown < 1.0, "{shown}");
        run(&mut combat, &mut units, 2.1);
        assert!(combat.stains.is_empty());
    }

    #[test]
    fn the_hawk_and_the_lightning_hurt_and_mark_the_enemy_under_them_and_spare_their_side() {
        for (house, weapon) in [
            (Faction::Atreides, Superweapon::AtHawkWeapon),
            (Faction::Ordos, Superweapon::OrBeamWeapon),
        ] {
            let palace = palace_of(house, 0);
            let mut tank = Unit::for_test(1000.0, 2715.0, UnitKind::Vehicle);
            (tank.id, tank.owner, tank.cooldown) = (2, 1, 1000.0);
            let mut tower = as_role(Role::HkGunTurret, 1060.0, 2715.0);
            (tower.id, tower.owner, tower.cooldown) = (3, 1, 1000.0);
            let mut refinery = as_role(Role::Refinery, 940.0, 2715.0);
            (refinery.id, refinery.owner) = (4, 1);
            let mut own = Unit::for_test(1000.0, 2740.0, UnitKind::Vehicle);
            (own.id, own.cooldown) = (5, 1000.0);
            let mut away = Unit::for_test(1400.0, 2715.0, UnitKind::Vehicle);
            (away.id, away.owner, away.cooldown) = (6, 1, 1000.0);
            let mut units = [palace, tank, tower, refinery, own, away];
            let mut combat = Combat::default();
            combat.launch_superweapon(weapon, &palace, (1000.0, 0.0, 2715.0));
            // Continuous, it is there at once.
            run(&mut combat, &mut units, 0.05);
            // 1000 by HEAT_W, less out to its BlastRadius of 128.
            assert!(units[1].health < units[1].max_health(), "{weapon:?}");
            assert_eq!(
                units[4].health,
                units[4].max_health(),
                "{weapon:?} spares its own"
            );
            assert_eq!(
                units[5].health,
                units[5].max_health(),
                "{weapon:?} reaches 128"
            );
            let show = if weapon == Superweapon::AtHawkWeapon {
                Show::HawkStrike
            } else {
                Show::ChaosStrike
            };
            assert!(combat.spectacles.iter().any(|s| s.show == show));
            if weapon == Superweapon::AtHawkWeapon {
                assert!(units[1].fleeing > 0.0, "the tank flees");
                assert_eq!(units[2].fleeing, 0.0, "a tower cannot");
            } else {
                assert!(units[1].berserk > 0.0, "the tank turns");
                assert!(units[2].berserk > 0.0, "and so does a tower");
            }
            assert!(!units[3].is_stricken(), "a building is not marked");
            assert!(!units[4].is_stricken(), "nor its own");
        }
    }

    fn plane_at(x: f32, z: f32) -> Unit {
        let mut unit = Unit::for_test(x, z, UnitKind::Aircraft);
        unit.id = 5;
        unit.owner = 1;
        unit.color = TeamColor::Red;
        unit.cooldown = 1000.0;
        unit
    }

    #[test]
    fn mortars_and_lasers_cannot_aim_at_aircraft_but_missiles_can() {
        for weapon in [WeaponKind::Mortar, WeaponKind::Laser] {
            let mut units = [shooter(weapon), plane_at(226.3, 2715.0)];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 2.0);
            assert!(combat.shells.is_empty(), "{weapon:?} held fire");
            assert_eq!(
                units[1].health,
                UnitKind::Aircraft.max_health(),
                "{weapon:?}"
            );
        }

        for weapon in [WeaponKind::Missile] {
            let mut units = [shooter(weapon), plane_at(226.3, 2715.0)];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 3.0);
            assert!(
                units[1].health < UnitKind::Aircraft.max_health(),
                "{weapon:?}"
            );
        }
    }

    #[test]
    fn a_mortar_prefers_what_it_can_reach_over_a_nearer_aircraft() {
        let mut units = [
            shooter(WeaponKind::Mortar),
            plane_at(135.8, 2715.0),
            target_at(633.6, 2715.0),
        ];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.shells.len(), 1);
        assert_eq!(combat.shells[0].landing(), units[2].center());
    }

    #[test]
    fn a_shell_bursting_on_the_ground_does_not_reach_aircraft_overhead() {
        let mut units = [
            shooter(WeaponKind::Mortar),
            target_at(633.6, 2715.0),
            plane_at(633.6, 2715.0),
        ];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        units[0].cooldown = 1000.0;
        run(&mut combat, &mut units, 3.0);
        assert!(units[1].health < FULL, "the infantry below is hit");
        assert_eq!(units[2].health, UnitKind::Aircraft.max_health());
    }

    #[test]
    fn an_aircraft_fires_missiles_down_at_units_beneath_it() {
        let mut plane = Unit::for_test(0.0, 2715.0, UnitKind::Aircraft);
        plane.id = 1;
        plane.weapon = WeaponKind::Missile;
        plane.heading = 0.0;
        for target_x in [22.63, 135.8, 226.3] {
            let mut units = [plane, target_at(target_x, 2715.0)];
            let mut combat = Combat::default();
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            assert!(combat.missiles[0].direction.1 < 0.0, "aimed down");
            units[0].cooldown = 1000.0;
            run(&mut combat, &mut units, 3.0);
            assert!(units[1].health < FULL, "from {target_x} away");
        }
    }

    #[test]
    fn a_unit_fires_at_the_enemy_it_was_told_to_attack_rather_than_the_nearest() {
        let mut far = target_at(135.8, 2715.0);
        far.id = 3;
        let mut units = [shooter(WeaponKind::Bullet), target_at(45.26, 2715.0), far];
        units[0].target = Some(Target::Unit(3));
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(units[1].health, FULL, "the nearer one is spared");
        assert!(units[2].health < FULL);
    }

    #[test]
    fn until_its_target_is_in_range_a_unit_fires_at_whoever_is_nearest() {
        let mut far = target_at(1358.0, 2715.0);
        far.id = 3;
        let mut units = [shooter(WeaponKind::Bullet), target_at(90.51, 2715.0), far];
        units[0].target = Some(Target::Unit(3));
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(units[1].health < FULL);
        assert_eq!(units[2].health, FULL);
    }

    fn tower() -> Unit {
        let mut unit = Unit::for_test(0.0, 2715.0, UnitKind::Tower);
        unit.id = 1;
        unit.weapon = WeaponKind::Missile;
        unit.heading = 0.0;
        unit
    }

    #[test]
    fn a_tower_turns_its_tubes_to_its_target_before_it_fires() {
        // The target is due west, behind the tubes pointing east.
        let mut units = [tower(), target_at(-294.2, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.5);
        assert!(combat.missiles.is_empty(), "still turning");
        assert_ne!(units[0].heading, 0.0);
        let before = units[1].health;
        run(&mut combat, &mut units, 1.5);
        assert!(
            !combat.missiles.is_empty() || units[1].health < before,
            "now it fires"
        );
        assert!(
            units[0].heading.cos() < -0.9,
            "facing west: {}",
            units[0].heading
        );
    }

    #[test]
    fn the_ix_and_guild_megacannons_lob_plasma_that_burns_all_round_where_it_lands() {
        for name in ["IXMegaCannon", "GUMegaCannon"] {
            let (role, _) = Role::named(name).unwrap();
            let cannon = as_role(role, 0.0, 2715.0);
            assert_eq!(cannon.weapon, WeaponKind::MegaPlasma, "{name}");
            let near = target_at(8.0 * CELL_SIDE, 2715.0);
            let mut beside = target_at(8.0 * CELL_SIDE, 2715.0 + 120.0);
            beside.id = 3;
            let far = {
                let mut far = target_at(0.0, 2715.0 - 12.0 * CELL_SIDE);
                far.id = 4;
                far
            };
            let mut units = [cannon, near, beside, far];
            let mut combat = Combat::default();
            // Its shell is sped for 255 tiles, so one this near goes nearly straight up and
            // comes down some seven seconds later.
            run(&mut combat, &mut units, 6.0);
            assert!(units[1].alive, "{name}: still in the air");
            run(&mut combat, &mut units, 6.0);
            assert!(!units[1].alive, "{name}: its target");
            assert!(!units[2].alive, "{name}: and who stood within its burst");
            assert!(units[3].alive, "{name}: past its sight, left alone");
        }
        let flying = 100.0;
        assert!(!WeaponKind::MegaPlasma.can_target(flying));
    }

    #[test]
    fn a_tower_keeps_turning_slowly_while_nobody_is_in_range() {
        let mut units = [tower(), target_at(1810.0, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 2.0);
        assert!(combat.missiles.is_empty());
        assert!(
            (units[0].heading - TOWER_IDLE_TURN * 2.0).abs() < 0.01,
            "{}",
            units[0].heading
        );
    }

    #[test]
    fn a_tower_fires_from_each_tube_in_turn_and_its_missiles_hit() {
        let mut units = [tower(), target_at(181.0, 2715.0)];
        let mut combat = Combat::default();
        let mut launched_from = Vec::new();
        let mut known = 0;
        for _ in 0..200 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            if combat.missiles.len() > known {
                launched_from.push(combat.missiles.last().unwrap().position);
            }
            known = combat.missiles.len();
        }
        assert!(launched_from.len() >= 2, "{launched_from:?}");
        assert!(
            distance(launched_from[0], launched_from[1]) > 4.525,
            "from the other tube"
        );
        assert!(units[1].health < FULL);
    }

    #[test]
    fn a_gun_turret_fires_its_two_guns_in_turn_at_the_ground_and_the_air() {
        let mut gun_turret = tower();
        gun_turret.role = Role::HkGunTurret;
        gun_turret.weapon = WeaponKind::AutoGun;
        for target in [target_at(135.8, 2715.0), plane_at(135.8, 2715.0)] {
            let mut units = [gun_turret, target];
            let mut combat = Combat::default();
            let mut fired_from = Vec::new();
            for _ in 0..60 {
                let known = combat.flares.len();
                combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
                if combat.flares.len() > known {
                    fired_from.push(combat.flares.last().unwrap().at);
                }
            }
            assert!(fired_from.len() >= 4, "fast: {fired_from:?}");
            assert!(
                distance(fired_from[0], fired_from[1]) > 13.58,
                "from the other gun"
            );
            assert!(distance(fired_from[0], fired_from[2]) < 2.263, "and back");
            assert!(units[1].health < units[1].max_health());
        }
    }

    #[test]
    fn a_tower_shoots_at_aircraft_too() {
        let mut units = [tower(), plane_at(226.3, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 4.0);
        assert!(units[1].health < UnitKind::Aircraft.max_health());
    }

    #[test]
    fn a_tower_is_destroyed_by_enough_fire_and_bullets_barely_scratch_it() {
        let rifle = WeaponKind::Bullet.bullet();
        assert!(rifle.damage_to(Armour::Heavy) < rifle.damage_to(Armour::None) / 2.0);
        let mut enemy_tower = tower();
        enemy_tower.owner = 1;
        enemy_tower.cooldown = 100_000.0;
        let mut units = [shooter(WeaponKind::Laser), enemy_tower];
        units[0].x = -226.3;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 10.0);
        assert!(
            units[1].alive && units[1].health < UnitKind::Tower.max_health(),
            "it takes a while"
        );
        run(&mut combat, &mut units, 40.0);
        assert!(!units[1].alive, "but it falls");
    }

    #[test]
    fn every_gun_that_strikes_at_once_shows_a_flare_and_the_cannons_is_largest() {
        for weapon in [
            WeaponKind::Bullet,
            WeaponKind::Sniper,
            WeaponKind::Pistol,
            WeaponKind::Cannon,
        ] {
            let mut units = [shooter(weapon), target_at(90.5, 2715.0)];
            let mut combat = Combat::default();
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            assert!(units[1].health < FULL, "{weapon:?}");
            assert_eq!(combat.flares.len(), 1, "{weapon:?}");
            assert!(combat.beams.is_empty(), "{weapon:?} leaves no line");
        }
        let size = |w: WeaponKind| w.flare().unwrap();
        assert!(size(WeaponKind::Cannon) > size(WeaponKind::Sniper));
        assert_eq!(WeaponKind::Missile.flare(), None);
    }

    #[test]
    fn a_guns_flare_is_outside_its_body_ahead_of_it_and_its_flames_go_the_way_of_the_shot() {
        for (role, kind, half_body) in [
            (Role::HkAssault, UnitKind::Vehicle, 20.36),
            (Role::AtInfantry, UnitKind::Infantry, 5.883),
            (Role::AtSniper, UnitKind::Infantry, 4.525),
            (Role::AtKindjal, UnitKind::Infantry, 7.693),
        ] {
            let mut gun = Unit::for_test(0.0, 2715.0, kind);
            gun.role = role;
            gun.weapon = WeaponKind::Bullet;
            gun.heading = 0.0;
            let (x, _, z) = gun.gun_tip();
            assert!(x > half_body, "{role:?}: {x}");
            assert_eq!(z, 2715.0, "{role:?}");
        }
        // It follows the way the gun is facing, and up with what carries it.
        let mut tank = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        tank.heading = std::f32::consts::FRAC_PI_2;
        let (x, y, z) = tank.gun_tip();
        assert!(x.abs() < 0.04525 && z > 2738.0);
        tank.altitude = 90.51;
        assert!((tank.gun_tip().1 - y - 90.51).abs() < 0.04525);
    }

    #[test]
    fn a_sniper_fires_slower_than_a_bullet_but_farther_and_harder() {
        let (sniper, bullet) = (WeaponKind::Sniper, WeaponKind::Bullet);
        assert!(sniper.bullet().reload > bullet.bullet().reload);
        assert!(sniper.range() > bullet.range());
        assert!(sniper.damage() > bullet.damage());
    }

    #[test]
    fn a_pistol_is_weak_and_slow_and_a_cannon_much_stronger_even_against_armor() {
        let (pistol, cannon, bullet) = (WeaponKind::Pistol, WeaponKind::Cannon, WeaponKind::Bullet);
        assert!(pistol.damage() < bullet.damage());
        assert!(pistol.bullet().reload > bullet.bullet().reload);
        let on_heavy = |weapon: WeaponKind| weapon.bullet().damage_to(Armour::Heavy);
        assert!(on_heavy(cannon) > on_heavy(bullet) * 4.0);
    }

    #[test]
    fn the_unarmed_hold_fire_and_harm_nobody() {
        for weapon in [WeaponKind::Unarmed, WeaponKind::Repair] {
            let mut units = [shooter(weapon), target_at(45.25, 2715.0)];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 3.0);
            assert_eq!(units[1].health, FULL, "{weapon:?}");
        }
    }

    fn repair_scene(friend_owner: usize, friend_x: f32, kind: UnitKind) -> [Unit; 2] {
        let mut repairer = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        repairer.id = 1;
        repairer.weapon = WeaponKind::Repair;
        let mut friend = Unit::for_test(friend_x, 2715.0, kind);
        friend.id = 2;
        friend.owner = friend_owner;
        friend.cooldown = 1000.0;
        friend.health = 50.0;
        [repairer, friend]
    }

    #[test]
    fn a_repair_vehicle_fixes_nearby_friendly_vehicles_up_to_full_health() {
        let mut units = repair_scene(0, 90.51, UnitKind::Vehicle);
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 1.0);
        assert!(units[1].health > 50.0);
        assert!(
            combat.beams.iter().all(|b| b.repair) && !combat.beams.is_empty()
                || units[1].health > 50.0
        );
        run(&mut combat, &mut units, 60.0);
        assert_eq!(units[1].health, units[1].max_health());
    }

    #[test]
    fn a_repair_vehicle_helps_allies_but_not_enemies_infantry_or_those_far_off() {
        let run_scene = |units: &mut [Unit; 2], teams: &Relations| {
            let mut combat = Combat::default();
            for _ in 0..40 {
                combat.advance(units, teams, flat(), 0.05);
            }
        };
        let mut ally = repair_scene(1, 90.51, UnitKind::Vehicle);
        run_scene(&mut ally, &Relations::of_teams(&[0, 0]));
        assert!(ally[1].health > 50.0, "an ally");

        let mut enemy = repair_scene(1, 90.51, UnitKind::Vehicle);
        run_scene(&mut enemy, &Relations::of_teams(&TEAMS));
        assert_eq!(enemy[1].health, 50.0, "an enemy");

        let mut infantry = repair_scene(0, 90.51, UnitKind::Infantry);
        run_scene(&mut infantry, &Relations::of_teams(&TEAMS));
        assert_eq!(infantry[1].health, 50.0, "not a vehicle");

        let mut far = repair_scene(0, 407.3, UnitKind::Vehicle);
        run_scene(&mut far, &Relations::of_teams(&TEAMS));
        assert_eq!(far[1].health, 50.0, "out of reach");
    }

    #[test]
    fn the_air_defense_gun_is_rapid_and_hits_the_air_and_the_ground_with_only_a_flare() {
        for enemy in [plane_at(90.5, 2715.0), target_at(90.5, 2715.0)] {
            let mut units = [shooter(WeaponKind::AutoGun), enemy];
            let start = units[1].health;
            let mut combat = Combat::default();
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            assert!(units[1].health < start, "{enemy:?}");
            assert_eq!(combat.flares.len(), 1);
            assert!(combat.beams.is_empty() && combat.missiles.is_empty());
        }
        assert!(WeaponKind::AutoGun.cooldown() < WeaponKind::Bullet.cooldown());
    }

    #[test]
    fn the_drone_fires_missiles_at_aircraft_and_ignores_the_ground() {
        let mut drone = Unit::for_test(0.0, 2715.0, UnitKind::Aircraft);
        drone.id = 1;
        drone.weapon = WeaponKind::AirMissile;
        drone.heading = 0.0;
        let mut units = [drone, target_at(135.8, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 2.0);
        assert!(combat.missiles.is_empty(), "held fire at the ground");
        assert_eq!(units[1].health, FULL);

        let mut units = [drone, plane_at(181.0, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.missiles.len(), 1);
        units[0].cooldown = 1000.0;
        run(&mut combat, &mut units, 3.0);
        assert!(
            units[1].health < UnitKind::Aircraft.max_health(),
            "and it hit"
        );
    }

    fn sprayer(weapon: WeaponKind) -> Unit {
        let mut unit = shooter(weapon);
        unit.heading = 0.0;
        unit
    }

    #[test]
    fn a_sprayer_turns_to_its_target_first_and_then_burns_it() {
        for weapon in [WeaponKind::Flame, WeaponKind::Gas] {
            // Due west, behind it.
            let mut units = [sprayer(weapon), target_at(-67.9, 2715.0)];
            units[1].health = 100_000.0;
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 0.5);
            assert_eq!(units[1].health, 100_000.0, "{weapon:?} still turning");
            assert!(combat.sprays.is_empty());
            assert_ne!(units[0].heading, 0.0);
            run(&mut combat, &mut units, 2.0);
            assert!(units[1].health < 100_000.0, "{weapon:?}");
            assert!(units[0].heading.cos() < -0.9, "{weapon:?} faces west");
            assert_eq!(combat.sprays[0].gas, weapon == WeaponKind::Gas);
        }
    }

    #[test]
    fn a_spray_burns_everyone_in_its_cone_and_nobody_outside_it() {
        let mut in_cone = target_at(67.9, 2729.0);
        in_cone.id = 3;
        let mut behind = target_at(-22.62, 2715.0);
        behind.id = 4;
        let mut far = target_at(226.2, 2715.0);
        far.id = 5;
        let mut friend = Unit::for_test(113.1, 2706.0, UnitKind::Infantry);
        friend.id = 6;
        friend.cooldown = 1000.0;
        let mut units = [
            sprayer(WeaponKind::Flame),
            target_at(67.9, 2715.0),
            in_cone,
            behind,
            far,
            friend,
        ];
        units[0].target = Some(Target::Unit(2));
        let mut combat = Combat::default();
        for _ in 0..4 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(units[1].health < FULL, "the target");
        assert!(units[2].health < FULL, "the one beside it");
        assert_eq!(units[3].health, FULL, "behind it");
        assert_eq!(units[4].health, FULL, "too far");
        assert_eq!(units[5].health, FULL, "a friend");
    }

    #[test]
    fn fire_and_gas_do_not_hurt_aircraft_or_get_aimed_at_them() {
        for weapon in [WeaponKind::Flame, WeaponKind::Gas] {
            let mut units = [sprayer(weapon), plane_at(45.25, 2715.0)];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 2.0);
            assert_eq!(
                units[1].health,
                UnitKind::Aircraft.max_health(),
                "{weapon:?}"
            );
            assert!(combat.sprays.is_empty(), "{weapon:?} held fire");

            // Sprayed at the ground below one, it passes under.
            let mut units = [
                sprayer(weapon),
                target_at(67.9, 2715.0),
                plane_at(135.8, 2715.0),
            ];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 1.0);
            assert!(units[1].health < FULL);
            assert_eq!(
                units[2].health,
                UnitKind::Aircraft.max_health(),
                "{weapon:?}"
            );
        }
    }

    #[test]
    fn what_keeps_fire_and_gas_off_is_height_and_not_being_an_aircraft() {
        for weapon in [WeaponKind::Flame, WeaponKind::Gas] {
            let mut low = plane_at(22.63, 2715.0);
            low.altitude = 22.63;
            let mut units = [sprayer(weapon), low];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 0.5);
            assert!(
                units[1].health < UnitKind::Aircraft.max_health(),
                "{weapon:?} reaches low flyers"
            );

            let mut high = target_at(45.26, 2715.0);
            high.altitude = SPRAY_CEILING + 22.63;
            let mut units = [sprayer(weapon), high];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 0.5);
            assert_eq!(
                units[1].health, FULL,
                "{weapon:?} misses whatever is above it"
            );
        }
    }

    #[test]
    fn a_flame_turret_turns_and_throws_fire_from_its_one_nozzle() {
        let mut flame = Unit::for_test(0.0, 2715.0, UnitKind::Tower);
        flame.role = crate::units::Role::HkFlameTurret;
        flame.id = 1;
        flame.weapon = WeaponKind::Flame;
        flame.heading = 0.0;
        let mut units = [flame, target_at(0.0, 2851.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 2.0);
        assert!(units[1].health < FULL);
        assert!(
            units[0].heading.sin() > 0.9,
            "it faces south: {}",
            units[0].heading
        );
        let (nozzle, center) = (units[0].muzzle(), units[0].heading);
        assert!(
            (nozzle.0 - center.cos() * 31.68).abs() < 0.4525,
            "straight ahead of it"
        );
        assert!(combat.sprays.is_empty(), "no wedge of flat color");
        assert!(!combat.flamelets.is_empty(), "but tongues of fire");
    }

    #[test]
    fn firing_at_a_place_hits_whoever_stands_there_friend_or_foe_and_nobody_else() {
        for weapon in [
            WeaponKind::Bullet,
            WeaponKind::Sniper,
            WeaponKind::Laser,
            WeaponKind::Cannon,
        ] {
            let mut friend = Unit::for_test(135.8, 2715.0, UnitKind::Infantry);
            friend.id = 3;
            friend.cooldown = 1000.0;
            let mut beside = Unit::for_test(135.8, 2851.0, UnitKind::Infantry);
            beside.id = 4;
            beside.cooldown = 1000.0;
            let mut units = [shooter(weapon), friend, beside];
            units[0].target = Some(Target::Place(135.8, 2715.0));
            let mut combat = Combat::default();
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            assert!(units[1].health < FULL, "{weapon:?} hit the friend there");
            assert_eq!(units[2].health, FULL, "{weapon:?} spared the one nearby");
        }
    }

    #[test]
    fn firing_at_empty_ground_shows_and_hurts_nobody_and_it_keeps_on() {
        let mut units = [shooter(WeaponKind::Laser)];
        units[0].target = Some(Target::Place(181.0, 2715.0));
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.beams.len(), 1, "a shot into nowhere");
        assert_eq!(combat.beams[0].to.0, 181.0);
        run(&mut combat, &mut units, 3.0);
        assert!(
            !combat.beams.is_empty() || units[0].cooldown > 0.0,
            "still firing"
        );
        assert_eq!(units[0].target, Some(Target::Place(181.0, 2715.0)));
    }

    #[test]
    fn a_unit_ordered_at_a_place_ignores_enemies_once_in_range_but_fires_on_them_on_its_way() {
        let mut units = [shooter(WeaponKind::Bullet), target_at(45.26, 2715.0)];
        units[0].target = Some(Target::Place(135.8, 2715.0));
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 1.0);
        assert_eq!(units[1].health, FULL, "it keeps to the place");

        units[0].target = Some(Target::Place(1358.0, 2715.0));
        run(&mut combat, &mut units, 1.0);
        assert!(
            units[1].health < FULL,
            "out of range of it, the nearest enemy will do"
        );
    }

    #[test]
    fn a_missile_fired_at_a_place_flies_there_and_goes_off() {
        let mut friend = Unit::for_test(271.5, 2715.0, UnitKind::Infantry);
        friend.id = 3;
        friend.cooldown = 1000.0;
        let mut units = [shooter(WeaponKind::Missile), friend];
        units[0].target = Some(Target::Place(271.5, 2715.0));
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.missiles.len(), 1);
        units[0].cooldown = 1000.0;
        run(&mut combat, &mut units, 3.0);
        assert!(combat.missiles.is_empty());
        assert!(units[1].health < FULL);
    }

    #[test]
    fn a_shell_fired_at_a_place_or_a_friend_hurts_friends_but_an_ordinary_one_does_not() {
        let mut friend = Unit::for_test(452.5, 2715.0, UnitKind::Infantry);
        friend.id = 3;
        friend.cooldown = 1000.0;
        for target in [Target::Place(452.5, 2715.0), Target::Forced(3)] {
            let mut units = [shooter(WeaponKind::Mortar), friend];
            units[0].target = Some(target);
            let mut combat = Combat::default();
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            assert_eq!(combat.shells.len(), 1, "{target:?}");
            units[0].cooldown = 1000.0;
            run(&mut combat, &mut units, 3.0);
            assert!(units[1].health < FULL, "{target:?}");
        }
    }

    #[test]
    fn a_unit_forced_to_fire_on_a_friend_kills_it_while_nobody_else_fires_on_friends() {
        let mut friend = Unit::for_test(135.8, 2715.0, UnitKind::Infantry);
        friend.id = 3;
        friend.cooldown = 1000.0;
        let mut units = [shooter(WeaponKind::Bullet), friend];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 2.0);
        assert_eq!(units[1].health, FULL, "not without the order");

        units[0].target = Some(Target::Forced(3));
        run(&mut combat, &mut units, 10.0);
        assert!(!units[1].alive);
    }

    #[test]
    fn fire_and_gas_turn_towards_a_place_and_only_then_burn_who_stands_there() {
        let mut friend = Unit::for_test(-90.51, 2715.0, UnitKind::Infantry);
        friend.id = 3;
        friend.cooldown = 1000.0;
        let mut units = [sprayer(WeaponKind::Flame), friend];
        units[0].target = Some(Target::Place(-90.51, 2715.0));
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.5);
        assert_eq!(units[1].health, FULL, "still turning");
        run(&mut combat, &mut units, 2.0);
        assert!(units[1].health < FULL);
    }

    #[test]
    fn a_repair_vehicle_prefers_the_vehicle_it_was_sent_to() {
        let units = repair_scene(0, 90.51, UnitKind::Vehicle);
        let mut other = units[1];
        other.id = 3;
        other.x = 113.1;
        let mut units = [units[0], units[1], other];
        units[0].target = Some(Target::Unit(3));
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(units[1].health, 50.0, "the nearer one waits");
        assert!(units[2].health > 50.0);
    }

    fn moving(mut unit: Unit) -> Unit {
        unit.destination = (unit.x - 1358.0, unit.z);
        unit
    }

    #[test]
    fn only_lasers_missiles_and_the_automatic_gun_can_be_fired_on_the_move() {
        for weapon in [WeaponKind::Laser, WeaponKind::Missile] {
            let mut units = [moving(shooter(weapon)), target_at(181.0, 2715.0)];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 1.0);
            assert!(
                !combat.beams.is_empty() || !combat.missiles.is_empty() || units[1].health < FULL,
                "{weapon:?}"
            );
        }
        for weapon in [
            WeaponKind::Bullet,
            WeaponKind::Sniper,
            WeaponKind::Pistol,
            WeaponKind::Cannon,
            WeaponKind::Mortar,
            WeaponKind::Flame,
            WeaponKind::Gas,
        ] {
            let mut units = [moving(shooter(weapon)), target_at(67.9, 2715.0)];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 2.0);
            assert_eq!(units[1].health, FULL, "{weapon:?} holds fire");
            assert_eq!(combat, Combat::default(), "{weapon:?} shows nothing");

            units[0].destination = (units[0].x, units[0].z);
            run(&mut combat, &mut units, 3.0);
            assert!(
                combat != Combat::default() || units[1].health < FULL,
                "{weapon:?} fires once stopped"
            );
        }
    }

    #[test]
    fn a_repair_vehicle_on_the_move_stops_working() {
        let mut units = repair_scene(0, 90.51, UnitKind::Vehicle);
        units[0] = moving(units[0]);
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 1.0);
        assert_eq!(units[1].health, 50.0);
    }

    #[test]
    fn a_kill_earns_experience_by_what_was_killed_and_a_hit_alone_earns_none() {
        for role in [Role::AtInfantry, Role::HkAssault, Role::AtRocketTurret] {
            let kind = role.kind();
            let mut enemy = target_at(90.5, 2715.0);
            (enemy.role, enemy.kind) = (role, kind);
            // Two shots' worth.
            enemy.health = WeaponKind::Bullet.bullet().damage_to(enemy.armour()) * 1.5;
            let mut units = [shooter(WeaponKind::Bullet), enemy];
            let mut combat = Combat::default();
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            assert!(units[1].alive, "{kind:?}");
            assert_eq!(units[0].experience, 0, "{kind:?} only hit");
            run(&mut combat, &mut units, 1.5);
            assert!(!units[1].alive, "{kind:?}");
            assert_eq!(units[0].experience, role.score(), "{kind:?}");
        }
    }

    #[test]
    fn experience_comes_from_every_way_of_killing() {
        let kill_with = |weapon: WeaponKind, x: f32| {
            let mut enemy = target_at(x, 2715.0);
            enemy.health = 1.0;
            let mut unit = shooter(weapon);
            unit.heading = 0.0;
            let mut units = [unit, enemy];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 4.0);
            assert!(!units[1].alive, "{weapon:?}");
            units[0].experience
        };
        for (weapon, x) in [
            (WeaponKind::Bullet, 135.8),
            (WeaponKind::Laser, 181.0),
            (WeaponKind::Missile, 271.5),
            (WeaponKind::Mortar, 452.5),
            (WeaponKind::Flame, 90.51),
            (WeaponKind::Gas, 90.51),
        ] {
            assert_eq!(kill_with(weapon, x), Role::AtInfantry.score(), "{weapon:?}");
        }
    }

    #[test]
    fn killing_a_friend_earns_nothing() {
        let mut friend = Unit::for_test(135.8, 2715.0, UnitKind::Infantry);
        friend.id = 3;
        friend.health = 1.0;
        friend.cooldown = 1000.0;
        let mut units = [shooter(WeaponKind::Bullet), friend];
        units[0].target = Some(Target::Forced(3));
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 1.0);
        assert!(!units[1].alive);
        assert_eq!(units[0].experience, 0);
    }

    #[test]
    fn a_shot_still_in_flight_credits_its_shooter_unless_the_shooter_died() {
        let mut enemy = target_at(226.2, 2715.0);
        enemy.health = 1.0;
        let mut units = [shooter(WeaponKind::Missile), enemy];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        units[0].cooldown = 1000.0;
        units[0].alive = false;
        run(&mut combat, &mut units, 3.0);
        assert!(!units[1].alive, "the shot still lands");
        assert_eq!(units[0].experience, 0);
    }

    #[test]
    fn experienced_units_hit_harder() {
        let damage_by = |experience: u32| {
            let mut unit = shooter(WeaponKind::Bullet);
            unit.experience = experience;
            let mut units = [unit, target_at(90.5, 2715.0)];
            let mut combat = Combat::default();
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            FULL - units[1].health
        };
        // The rules' Atreides infantry does half as much damage again from its first level.
        assert_eq!(damage_by(0), WeaponKind::Bullet.damage());
        assert_eq!(damage_by(4), damage_by(0));
        assert_eq!(damage_by(5), damage_by(0) * 1.5);
    }

    #[test]
    fn units_whose_level_repairs_them_heal_and_others_do_not() {
        // The rules' Atreides infantry repairs itself from its second level, at a score of 10,
        // by a health each update.
        let hurt_for_ten_seconds = |experience: u32| {
            let mut unit = shooter(WeaponKind::Unarmed);
            unit.experience = experience;
            unit.health = 300.0;
            let mut units = [unit];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 10.0);
            units[0].health
        };
        assert_eq!(hurt_for_ten_seconds(0), 300.0);
        assert_eq!(hurt_for_ten_seconds(5), 300.0, "one level is not enough");
        let healed = hurt_for_ten_seconds(10) - 300.0;
        assert!(
            (healed - 10.0 * UPDATES_PER_SECOND).abs() < 1.0,
            "a health an update: {healed}"
        );

        let mut unit = shooter(WeaponKind::Unarmed);
        unit.experience = 10;
        unit.health = unit.max_health() - 0.01;
        let mut units = [unit];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 2.0);
        assert_eq!(
            units[0].health,
            units[0].max_health(),
            "up to full and no further"
        );
    }

    #[test]
    fn a_grounded_aircraft_can_be_repaired_but_not_one_in_the_air() {
        let mut units = repair_scene(0, 90.51, UnitKind::Aircraft);
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 1.0);
        assert_eq!(units[1].health, 50.0, "in the air");

        units[1].altitude = 0.0;
        run(&mut combat, &mut units, 1.0);
        assert!(units[1].health > 50.0, "on the ground");
    }

    #[test]
    fn what_has_landed_is_on_the_ground_for_every_weapon_and_rockets_reach_both() {
        let landed = (UnitKind::Aircraft, 0.0);
        let flying = (UnitKind::Aircraft, 181.0);
        let can = |weapon: WeaponKind, (_, altitude): (UnitKind, f32)| weapon.can_target(altitude);
        assert!(can(WeaponKind::Mortar, landed) && !can(WeaponKind::Mortar, flying));
        assert!(can(WeaponKind::Flame, landed) && !can(WeaponKind::Flame, flying));
        assert!(!can(WeaponKind::AirMissile, landed) && can(WeaponKind::AirMissile, flying));
        assert!(can(WeaponKind::Rockets, flying));
        assert!(WeaponKind::Rockets.can_target(0.0));
        assert!(can(WeaponKind::Plasma, landed) && !can(WeaponKind::Plasma, flying));
    }

    #[test]
    fn invisible_bullets_and_lasers_cannot_reach_the_air_but_the_automatic_gun_and_missiles_can() {
        for weapon in [
            WeaponKind::Laser,
            WeaponKind::Bullet,
            WeaponKind::Sniper,
            WeaponKind::Pistol,
            WeaponKind::Cannon,
        ] {
            assert!(!weapon.can_target(181.0), "{weapon:?}");
            assert!(weapon.can_target(0.0), "{weapon:?} landed");
            assert!(weapon.can_target(0.0), "{weapon:?}");
        }
        for weapon in [WeaponKind::AutoGun, WeaponKind::Missile] {
            assert!(weapon.can_target(181.0), "{weapon:?}");
        }
    }

    #[test]
    fn an_ornithopter_launches_nothing_from_the_ground_only_from_up_in_the_air() {
        let mut ornithopter = Unit::for_test(0.0, 2715.0, UnitKind::Aircraft);
        ornithopter.role = Role::AtOrni;
        ornithopter.weapon = WeaponKind::Rockets;
        ornithopter.id = 1;
        ornithopter.heading = 0.0;
        let up = ornithopter.altitude;
        ornithopter.altitude = 0.0;
        let mut units = [ornithopter, target_at(226.3, 2715.0)];
        let mut combat = Combat::default();
        for _ in 0..40 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(combat.missiles.is_empty(), "sitting");
        units[0].altitude = up / 2.0;
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(combat.missiles.is_empty(), "on the way up");
        units[0].altitude = up;
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.missiles.len(), 1);
    }

    fn at_rocket_turret_facing_east() -> Unit {
        let mut tower = Unit::for_test(0.0, 2715.0, UnitKind::Tower);
        tower.id = 1;
        tower.weapon = WeaponKind::Missile;
        tower.heading = 0.0;
        tower
    }

    #[test]
    fn a_rocket_turret_raises_its_tubes_higher_for_aircraft_before_firing_along_them() {
        let mut units = [at_rocket_turret_facing_east(), plane_at(181.0, 2715.0)];
        units[1].cooldown = 1000.0;
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.02);
        assert!(
            combat.missiles.is_empty(),
            "the tubes still have to come up"
        );
        let mut last = units[0].tube_pitch;
        assert!(last > 0.0);
        while combat.missiles.is_empty() {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.02);
            assert!(units[0].tube_pitch >= last, "only up");
            last = units[0].tube_pitch;
            assert!(last < 2.0, "it should have fired");
        }
        let (dx, dy, _) = combat.missiles[0].direction;
        assert!(dy > 0.4 && dx > 0.0, "up along its tube: {dy} {dx}");
        assert!(
            units[0].muzzle().1 > TUBE_HEIGHT * units[0].stretch()[1],
            "the tube's end rose too"
        );
    }

    #[test]
    fn a_rocket_turret_lowers_its_tubes_for_something_on_the_ground_right_below_it() {
        let mut units = [at_rocket_turret_facing_east(), target_at(90.51, 2715.0)];
        units[1].cooldown = 1000.0;
        let mut combat = Combat::default();
        let mut lowest = 0.0_f32;
        for _ in 0..100 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            lowest = lowest.min(units[0].tube_pitch);
        }
        assert!(lowest < 0.0, "{lowest}");
        assert!(units[1].health < FULL, "and it hits");
    }

    #[test]
    fn a_rocket_turret_with_nothing_to_fire_at_levels_its_tubes_and_a_flame_turret_has_none() {
        let mut units = [at_rocket_turret_facing_east()];
        units[0].tube_pitch = 0.8;
        let mut combat = Combat::default();
        for _ in 0..40 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert_eq!(units[0].tube_pitch, 0.0);

        let mut flame = at_rocket_turret_facing_east();
        flame.role = Role::HkFlameTurret;
        flame.weapon = WeaponKind::Flame;
        let mut units = [flame, target_at(90.51, 2715.0)];
        for _ in 0..20 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert_eq!(units[0].tube_pitch, 0.0);
    }

    #[test]
    fn a_gas_turret_only_aims_at_infantry() {
        let tower = as_role(Role::OrGasTurret, 0.0, 2715.0);
        let mut tank = target_at(181.0, 2715.0);
        tank.kind = UnitKind::Vehicle;
        assert!(tower.can_attack(&target_at(181.0, 2715.0), &Relations::of_teams(&TEAMS)));
        assert!(!tower.can_attack(&tank, &Relations::of_teams(&TEAMS)));
        assert!(!tower.can_fire_on(&tank));
        let mut units = [tower, tank];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 6.0);
        assert!(combat.shells.is_empty() && combat.wisps.is_empty());
        assert_eq!(units[1].health, units[1].max_health());
    }

    #[test]
    fn a_cistern_bursts_into_green_vapor_that_kills_infantry_and_barely_scratches_vehicles() {
        let tower = as_role(Role::OrGasTurret, 0.0, 2715.0);
        let soldier = target_at(226.3, 2715.0);
        let mut tank = target_at(248.9, 2715.0);
        tank.id = 3;
        tank.kind = UnitKind::Vehicle;
        let mut units = [tower, soldier, tank];
        let mut combat = Combat::default();
        let mut vapor_seen = false;
        for _ in 0..120 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            vapor_seen |= combat.wisps.iter().any(|w| w.color[1] > w.color[0] * 1.3);
        }
        assert!(vapor_seen, "green vapor");
        assert!(!units[1].alive, "the soldier is dead");
        assert!(units[2].alive);
        assert!(
            units[2].max_health() - units[2].health <= WeaponKind::Cistern.damage() * 3.0,
            "{}",
            units[2].health
        );
    }

    #[test]
    fn a_cistern_bursts_on_what_it_touches_on_its_way() {
        let thrower = shooter(WeaponKind::Cistern);
        let mut units = [thrower, target_at(271.5, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.shells.len(), 1);
        let (x, y, z) = combat.shells[0].position();
        units[1].x = x;
        units[1].y = y - crate::units::HEIGHT / 2.0;
        units[1].z = z;
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.01);
        assert!(combat.shells.is_empty(), "it burst in the air");
        assert_eq!(combat.gas_clouds.len(), 1);
    }

    #[test]
    fn the_lesser_machinegun_post_stays_off_aircraft_and_the_rocket_turret_reaches_farthest() {
        assert!(!WeaponKind::PostGun.can_target(45.25));
        assert!(WeaponKind::TowerGun.can_target(45.25));
        assert!(WeaponKind::PostGun.range() < WeaponKind::TowerGun.range());
        assert!(WeaponKind::TowerGun.range() < as_role(Role::AtRocketTurret, 0.0, 2715.0).range());
        assert!(!WeaponKind::Flame.can_target(SPRAY_CEILING + 22.63));
    }

    #[test]
    fn a_pop_up_turret_can_always_be_seen_and_fires_often() {
        let mut tower = as_role(Role::OrPopUpTurret, 0.0, 2715.0);
        tower.heading = 0.0;
        assert!(!tower.is_cloaked());
        assert!(WeaponKind::RapidLaser.cooldown() < WeaponKind::Laser.cooldown() / 3.0);
        assert!(WeaponKind::RapidLaser.range() < WeaponKind::Laser.range());
        let mut units = [tower, target_at(181.0, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 2.0);
        assert!(units[1].health < FULL);
    }

    #[test]
    fn a_flame_turrets_fire_is_hottest_down_the_middle_and_all_of_it_dies_away() {
        let mut flame = as_role(Role::HkFlameTurret, 0.0, 2715.0);
        flame.heading = 0.0;
        let mut units = [flame, target_at(135.8, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.4);
        let heats: Vec<f32> = combat.flamelets.iter().map(|f| f.heat).collect();
        assert!(heats.iter().any(|&h| h > 0.7) && heats.iter().any(|&h| h < 0.3));
        let sizes = combat.flamelets.iter().map(|f| f.size);
        let (least, most) = sizes.fold((f32::MAX, 0.0_f32), |(a, b), s| (a.min(s), b.max(s)));
        assert!(most > least * 1.5, "uneven: {least} {most}");
        units[0].alive = false;
        run(&mut combat, &mut units, 1.0);
        assert!(combat.flamelets.is_empty());
    }

    #[test]
    fn a_huge_walker_fires_plasma_from_each_gun_in_turn_and_three_rockets_one_by_one() {
        let devastator = as_role(Role::HkDevastator, 0.0, 2715.0);
        assert_eq!(devastator.weapon, WeaponKind::Plasma);
        let mut units = [devastator, target_at(226.3, 2715.0)];
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert_eq!(combat.missiles.len(), 1, "one gun");
        let first = combat.missiles[0].position;
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert!(combat.missiles[1].is_plasma());
        assert!(
            distance(first, combat.missiles[1].position) > 36.2,
            "the other gun"
        );
        assert!(
            combat.walker_rockets.is_empty(),
            "its guns are not its launcher"
        );
        let rockets = |c: &Combat| {
            c.missiles
                .iter()
                .filter(|m| m.weapon == WeaponKind::Rockets)
                .count()
        };
        combat.fire_walker_launchers(&mut units, &Relations::of_teams(&TEAMS), 0.01);
        assert_eq!(combat.walker_rockets.len(), 3);
        assert_eq!(units[0].rocket_reload, WALKER_LAUNCHER_RELOAD_SECONDS);
        combat.launch_walker_rockets(&units, 0.01);
        assert_eq!(rockets(&combat), 1, "one");
        combat.launch_walker_rockets(&units, WALKER_ROCKET_GAP_SECONDS);
        assert_eq!(rockets(&combat), 2, "by one");
        combat.launch_walker_rockets(&units, WALKER_ROCKET_GAP_SECONDS);
        assert_eq!(rockets(&combat), 3);
        assert!(combat.walker_rockets.is_empty());
        combat.fire_walker_launchers(
            &mut units,
            &Relations::of_teams(&TEAMS),
            WALKER_LAUNCHER_RELOAD_SECONDS / 2.0,
        );
        assert!(combat.walker_rockets.is_empty(), "reloading");
        combat.fire_walker_launchers(
            &mut units,
            &Relations::of_teams(&TEAMS),
            WALKER_LAUNCHER_RELOAD_SECONDS / 2.0,
        );
        assert_eq!(combat.walker_rockets.len(), 3, "80 updates on");
    }

    #[test]
    fn a_huge_walker_fires_its_rockets_on_the_move_but_stands_to_fire_its_plasma() {
        let mut devastator = as_role(Role::HkDevastator, 0.0, 2715.0);
        devastator.destination = (-2000.0, 2715.0);
        assert!(devastator.is_moving());
        let mut units = [devastator, target_at(226.3, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(
            combat.missiles.iter().all(|m| !m.is_plasma()),
            "no plasma on the move"
        );
        assert_eq!(
            combat.walker_rockets.len() + combat.missiles.len(),
            3,
            "its rockets"
        );
    }

    #[test]
    fn firing_and_dying_are_heard_as_they_happen() {
        let mut units = [
            as_role(Role::AtInfantry, 0.0, 2715.0),
            target_at(226.3, 2715.0),
        ];
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert_eq!(combat.noises.len(), 1);
        assert_eq!(combat.noises[0].unit.role, Role::AtInfantry);
        assert_eq!(combat.noises[0].made, Made::Fired { second: false });
        let mut burnt = as_role(Role::AtInfantry, 0.0, 2715.0);
        burnt.wound = Wound::Burnt;
        combat.drop_body(&burnt);
        let body = combat.bodies[0];
        assert_eq!(
            combat.noises[1].made,
            Made::Died {
                wound: Wound::Burnt,
                second: body.second
            },
            "as its body dies"
        );
        // A Devastator's plasma, and its rockets, are heard each as they leave.
        let mut units = [
            as_role(Role::HkDevastator, 0.0, 2715.0),
            target_at(226.3, 2715.0),
        ];
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        combat.fire_walker_launchers(&mut units, &Relations::of_teams(&TEAMS), 0.01);
        let made: Vec<Made> = combat.noises.iter().map(|noise| noise.made).collect();
        assert_eq!(
            made,
            [Made::Fired { second: false }, Made::Fired { second: true }]
        );
    }

    #[test]
    fn a_huge_walker_sends_only_its_rockets_after_aircraft() {
        let devastator = as_role(Role::HkDevastator, 0.0, 2715.0);
        let mut plane = target_at(226.3, 2715.0);
        plane.kind = UnitKind::Aircraft;
        plane.altitude = 135.8;
        assert!(
            devastator.can_attack(&plane, &Relations::of_teams(&TEAMS)),
            "its rockets reach up"
        );
        assert!(!WeaponKind::Plasma.can_target(plane.height_as_target()));
        let mut units = [devastator, plane];
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert!(combat.missiles.is_empty(), "no plasma");
        combat.fire_walker_launchers(&mut units, &Relations::of_teams(&TEAMS), 0.01);
        for _ in 0..3 {
            combat.launch_walker_rockets(&units, WALKER_ROCKET_GAP_SECONDS);
        }
        assert_eq!(combat.missiles.len(), 3);
        assert!(
            combat
                .missiles
                .iter()
                .all(|m| m.weapon == WeaponKind::Rockets)
        );
        assert!(combat.missiles.iter().all(|m| m.target_id == units[1].id));
    }

    #[test]
    fn a_deployed_huge_walker_goes_up_with_the_death_hands_bomb() {
        let mut devastator = as_role(Role::HkDevastator, 0.0, 2715.0);
        let mut enemy = target_at(60.0, 2715.0);
        enemy.id = 5;
        let far = target_at(0.0, 2715.0 + DEATH_HAND_BLAST_RADIUS + 90.51);
        crate::units::switch_deployed(&mut devastator);
        assert_eq!(devastator.weapon, WeaponKind::Unarmed);
        let mut units = [devastator, enemy, far];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(!units[0].alive, "it goes");
        assert!(!units[1].alive, "and takes the enemy beside it");
        assert!(units[2].alive && units[2].health == units[2].max_health());
        assert!(combat.stains.is_empty(), "its bomb leaves no radiation");
        assert!(
            combat
                .spectacles
                .iter()
                .any(|s| s.show == Show::DeathHandBlast)
        );
    }

    #[test]
    fn an_o_turret_lies_sunk_comes_up_before_it_fires_and_sinks_again() {
        for role in [Role::OrGasTurret, Role::OrPopUpTurret] {
            let turret = as_role(role, 0.0, 2715.0);
            let low = turret.muzzle().1;
            let mut units = [turret, target_at(271.5, 2715.0)];
            let mut combat = Combat::default();
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            assert!(units[0].popped > 0.0 && units[0].popped < 1.0, "{role:?}");
            assert!(
                combat.shells.is_empty() && combat.beams.is_empty(),
                "{role:?} not up yet"
            );
            let before = units[1].health;
            run(&mut combat, &mut units, 1.0);
            assert_eq!(units[0].popped, 1.0);
            assert!(
                !combat.shells.is_empty() || !combat.beams.is_empty() || units[1].health < before,
                "{role:?}"
            );
            assert!(units[0].muzzle().1 > low);
            units[1].alive = false;
            run(&mut combat, &mut units, 1.0);
            assert_eq!(units[0].popped, 0.0, "{role:?}");
        }
    }

    #[test]
    fn only_an_h_factory_with_nothing_going_up_smokes_from_its_pipe() {
        let mut units = [as_role(Role::Factory, 0.0, 2715.0)];
        units[0].constructing = 0.0;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 2.0);
        assert!(combat.wisps.is_empty(), "this one is of House Atreides");
        units[0].house = Faction::Harkonnen;
        run(&mut combat, &mut units, 2.0);
        let tip = units[0].exhaust_tip();
        assert!(!combat.wisps.is_empty());
        assert!(combat.wisps.iter().all(|w| w.position.1 >= tip.1));
    }

    #[test]
    fn a_beacons_puffs_rise_from_the_top_of_its_post_white_turning_green() {
        let (role, _) = Role::named("BeaconFlare").unwrap();
        let mut units = [as_role(role, 0.0, 2715.0)];
        units[0].constructing = 0.0;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 2.0);
        let top = units[0].flare_top().unwrap();
        assert!(!combat.wisps.is_empty());
        assert!(combat.wisps.iter().all(|w| {
            let [red, green, blue] = w.color;
            w.position.1 >= top.1 && green >= red && red == blue
        }));
        assert!(
            combat.wisps.iter().any(|w| w.color[1] > w.color[0] + 0.2),
            "the older ones green"
        );
    }

    fn at_minotaurus_facing_east() -> Unit {
        let mut unit = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        unit.role = Role::AtMinotaurus;
        unit.id = 1;
        unit.weapon = WeaponKind::Bombard;
        unit.heading = 0.0;
        unit
    }

    #[test]
    fn a_heavy_strider_fires_all_four_cannons_one_by_one_with_recoil_then_calms_down() {
        let mut target = target_at(452.5, 2715.0);
        target.health = 100_000.0;
        let mut units = [at_minotaurus_facing_east(), target];
        let mut combat = Combat::default();
        let (mut shots, mut sides, mut elapsed) = (Vec::new(), Vec::new(), 0.0);
        let mut seen = 0;
        while shots.len() < 5 && elapsed < 30.0 {
            let before = units[0].salvo_fired;
            let side = units[0].muzzle().2 - 2715.0;
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.01);
            elapsed += 0.01;
            if units[0].salvo_fired != before && units[0].salvo_fired > 0 {
                seen += 1;
                shots.push(elapsed);
                sides.push(side);
                let cannon = units[0].salvo_fired - 1;
                assert!(units[0].recoil[cannon] > 0.9, "this one goes back");
                if cannon > 0 {
                    assert!(
                        units[0].recoil[cannon - 1] < 0.9,
                        "the last is coming forward"
                    );
                }
            }
        }
        assert_eq!(seen, 5, "{shots:?}");
        for pair in shots[..4].windows(2) {
            assert!(pair[1] - pair[0] < 1.0, "in turn: {shots:?}");
        }
        assert!(shots[4] - shots[3] > 6.0, "calm: {shots:?}");
        let mut distinct = sides[1..4].to_vec();
        distinct.dedup();
        assert_eq!(distinct.len(), 3, "{sides:?}");
        assert!(units[0].recoil.iter().all(|&r| r < 1.0));
    }

    #[test]
    fn its_shells_are_tracers_hitting_harder_than_an_inkvine_catapults_and_leave_a_path_behind_them()
     {
        // The original's Minotaurus shell, 600, and the Inkvine's, 750.
        assert!(WeaponKind::Bombard.bullet().damage < WeaponKind::Mortar.bullet().damage);
        assert!(!WeaponKind::Bombard.can_target(181.0));
        assert!(!WeaponKind::Bombard.fires_on_move());
        let mut units = [at_minotaurus_facing_east(), target_at(452.5, 2715.0)];
        units[1].cooldown = 1000.0;
        let mut combat = Combat::default();
        // It raises its platform and cannons to the shot first.
        for _ in 0..40 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            if !combat.shells.is_empty() {
                break;
            }
        }
        assert!(units[0].tube_pitch > 0.1, "raised: {}", units[0].tube_pitch);
        let raised = units[0].muzzle().1;
        let mut level = units[0];
        level.tube_pitch = 0.0;
        assert!(raised > level.muzzle().1, "its muzzles rise with it");
        units[0].cooldown = 1000.0;
        for _ in 0..5 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        let shell = combat.shells[0];
        let tracer = shell.tracer().expect("white shells show their path");
        assert!(tracer[0].0 < shell.position().0 && tracer[3].0 < tracer[0].0);
        for _ in 0..40 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(units[1].health < FULL);
        assert!(
            combat
                .blasts
                .iter()
                .all(|b| b.radius <= WeaponKind::Bombard.bullet().blast.unwrap())
        );
    }

    #[test]
    fn a_soldier_an_inkvine_catapults_shell_kills_dies_burning() {
        let mut target = target_at(452.5, 2715.0);
        target.health = 1.0;
        let mut units = [hk_ink_vine_facing_east(), target];
        let mut combat = Combat::default();
        while units[1].alive {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert_eq!(units[1].wound, Wound::Burnt, "its InkVine_B is Burnt");
        combat.drop_body(&units[1]);
        assert_eq!(
            combat.bodies[0].wound,
            Wound::Burnt,
            "though its shell bursts"
        );
    }

    #[test]
    fn an_inkvine_catapults_shell_shows_no_path() {
        let mut units = [hk_ink_vine_facing_east(), target_at(452.5, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.shells[0].tracer(), None);
    }

    #[test]
    fn an_inkvine_catapults_shell_leaves_ink_where_it_lands_for_the_rules_lifespan() {
        let mut units = [hk_ink_vine_facing_east(), target_at(452.5, 2715.0)];
        let mut combat = Combat::default();
        while combat.splats.is_empty() {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        let (x, _, z) = combat.splats[0].at;
        assert!(
            (x - 452.5).hypot(z - 2715.0) < 100.0,
            "where the target was"
        );
        assert_eq!(combat.splats[0].shown(), 1.0);
        units[0].alive = false;
        let mut seconds = 0.0;
        while combat.splats.first().is_some_and(|s| s.shown() == 1.0) {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.5);
            seconds += 0.5;
        }
        assert!(
            (35.5..=36.5).contains(&seconds),
            "it fades over its last 4: {seconds}"
        );
        for _ in 0..10 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.5);
        }
        assert!(combat.splats.is_empty(), "gone after 40");
        // A mortar's shell leaves none.
        let mut mortar = hk_ink_vine_facing_east();
        mortar.role = Role::OrMortar;
        let mut units = [mortar, target_at(452.5, 2715.0)];
        let mut combat = Combat::default();
        for _ in 0..200 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(combat.splats.is_empty());
    }

    #[test]
    fn a_heavy_strider_turns_to_face_its_target_and_a_strider_fires_missiles_on_the_move() {
        let mut units = [at_minotaurus_facing_east(), target_at(-226.2, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(combat.shells.is_empty(), "the target is behind it");

        let mut strider = at_minotaurus_facing_east();
        strider.role = Role::AtMongoose;
        strider.weapon = WeaponKind::Missile;
        strider.destination = (0.0, 3168.0);
        let mut units = [strider, target_at(181.0, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.missiles.len(), 1);
    }

    #[test]
    fn an_explosion_throws_out_sparks_and_smoke_that_stay_above_the_ground_and_die_out() {
        let mut combat = Combat::default();
        combat.explode((0.0, 45.25, 2715.0), 45.25);
        let small = combat.particles.len();
        assert!(small >= PARTICLES_AT_LEAST);
        assert_eq!(combat.blasts.len(), 1);
        assert!(combat.particles.iter().any(|p| p.smoke));
        assert!(combat.particles.iter().any(|p| !p.smoke));
        let directions: Vec<_> = combat.particles.iter().map(|p| p.velocity).collect();
        assert_ne!(directions[0], directions[1], "they scatter");

        let mut big = Combat::default();
        big.explode((0.0, 45.25, 2715.0), 135.8);
        assert!(big.particles.len() > small);

        for _ in 0..10 {
            combat.advance(&mut [], &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(
            combat
                .particles
                .iter()
                .any(|p| p.position != (0.0, 45.25, 2715.0))
        );
        assert!(combat.particles.iter().all(|p| p.position.1 >= 0.0));
        for _ in 0..60 {
            combat.advance(&mut [], &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(combat.particles.is_empty(), "they die out");
    }

    #[test]
    fn however_many_explosions_go_off_the_particles_stay_bounded() {
        let mut combat = Combat::default();
        for _ in 0..100 {
            combat.explode((0.0, 45.25, 2715.0), 316.8);
        }
        assert!(combat.particles.len() <= PARTICLES_ALIVE_AT_MOST);
    }

    #[test]
    fn the_automatic_gun_fires_on_the_move() {
        let mut gunner = shooter(WeaponKind::AutoGun);
        gunner.destination = (gunner.x, 3168.0);
        let mut units = [gunner, target_at(181.0, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(units[1].health < FULL);
    }

    #[test]
    fn a_mongoose_fires_its_rockets_on_the_move() {
        let mut mongoose = shooter(WeaponKind::Missile);
        mongoose.role = Role::AtMongoose;
        mongoose.kind = UnitKind::Vehicle;
        mongoose.heading = std::f32::consts::FRAC_PI_2;
        mongoose.destination = (mongoose.x, mongoose.z + 2000.0);
        let mut target = target_at(271.5, 2715.0);
        target.health = 100_000.0;
        let mut units = [mongoose, target];
        let mut combat = Combat::default();
        let mut fired_moving = false;
        for _ in 0..80 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            crate::units::advance(&mut units, flat(), &Relations::of_teams(&TEAMS), 0.05);
            let moving = units[0].is_moving();
            if moving && (!combat.missiles.is_empty() || units[1].health < 100_000.0) {
                fired_moving = true;
            }
        }
        assert!(fired_moving, "fired while walking");
    }

    fn enemy_barracks_at(x: f32, z: f32) -> Unit {
        let mut barracks = target_at(x, z);
        barracks.role = Role::Barracks;
        barracks.kind = UnitKind::Building;
        barracks
    }

    #[test]
    fn nobody_fires_on_a_building_that_makes_units_unless_ordered_but_towers_draw_fire() {
        let mut units = [
            shooter(WeaponKind::Bullet),
            enemy_barracks_at(135.8, 2715.0),
        ];
        let before = units[1].health;
        let mut combat = Combat::default();
        for _ in 0..40 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert_eq!(units[1].health, before, "no order");

        units[0].target = Some(Target::Unit(units[1].id));
        for _ in 0..40 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(units[1].health < before, "ordered");

        let mut tower = enemy_barracks_at(135.8, 2715.0);
        tower.role = Role::AtRocketTurret;
        tower.kind = UnitKind::Tower;
        let mut units = [shooter(WeaponKind::Bullet), tower];
        let before = units[1].health;
        for _ in 0..40 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(units[1].health < before, "a tower is aggressive");
    }

    fn hk_missile_facing_east() -> Unit {
        let mut unit = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        unit.role = Role::HkMissile;
        unit.id = 1;
        unit.weapon = WeaponKind::Rockets;
        unit.heading = 0.0;
        unit
    }

    #[test]
    fn a_missile_tank_fires_three_from_the_left_one_by_one_then_three_from_the_right_then_reloads()
    {
        let mut target = target_at(271.5, 2715.0);
        target.health = 1000.0;
        let mut units = [hk_missile_facing_east(), target];
        let mut combat = Combat::default();
        let (mut launches, mut sides, mut elapsed) = (Vec::new(), Vec::new(), 0.0);
        while launches.len() < 7 && elapsed < 30.0 {
            units[1].health = 1000.0;
            let flying = combat.missiles.len();
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.01);
            elapsed += 0.01;
            if combat.missiles.len() > flying {
                assert_eq!(combat.missiles.len(), flying + 1, "one by one");
                launches.push(elapsed);
                sides.push(combat.missiles[flying].position.2 - units[0].z);
            }
        }
        assert_eq!(launches.len(), 7, "{launches:?}");
        // Facing east, its left is to the north, where z is smaller.
        assert!(sides[..3].iter().all(|&side| side < 0.0), "{sides:?}");
        assert!(sides[3..6].iter().all(|&side| side > 0.0), "{sides:?}");
        assert!((sides[6] - sides[0]).abs() < 0.4525, "and starts over");
        for pair in launches[..6].windows(2) {
            let gap = pair[1] - pair[0];
            assert!(gap < 0.5, "quickly one after another: {gap}");
        }
        let reload = launches[6] - launches[5];
        assert!(reload > 7.0, "a long reload: {reload}");
    }

    #[test]
    fn a_missile_tank_turns_to_face_its_target_and_does_not_fire_on_the_move() {
        let mut units = [hk_missile_facing_east(), target_at(-226.2, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(combat.missiles.is_empty(), "the target is behind it");
        let mut fired = false;
        for _ in 0..80 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            fired |= !combat.missiles.is_empty();
        }
        assert!(fired, "it turned round");

        let mut units = [hk_missile_facing_east(), target_at(226.2, 2715.0)];
        units[0].destination = (0.0, 3168.0);
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(combat.missiles.is_empty());
    }

    #[test]
    fn a_rocket_hurts_less_than_a_missile() {
        // The original's missile tank and Mongoose fire the same HEAT_B; an ornithopter's
        // rockets are its weaker TrailMissile_B.
        assert_eq!(WeaponKind::Rockets.damage(), WeaponKind::Missile.damage());
        let mut orni = Unit::for_test(0.0, 0.0, UnitKind::Aircraft);
        (orni.role, orni.weapon) = (Role::AtOrni, WeaponKind::Rockets);
        assert!(
            bullet_of(&orni).damage_to(Armour::Heavy)
                < WeaponKind::Missile.bullet().damage_to(Armour::Heavy)
        );
        let mut units = [hk_missile_facing_east(), target_at(226.3, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        units[0].cooldown = 1000.0;
        for _ in 0..60 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert_eq!(units[1].health, FULL - WeaponKind::Rockets.damage());
    }

    fn hk_ink_vine_facing_east() -> Unit {
        let mut unit = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        unit.role = Role::HkInkVine;
        unit.id = 1;
        unit.weapon = WeaponKind::Mortar;
        unit.heading = 0.0;
        unit
    }

    #[test]
    fn an_inkvine_catapult_turns_to_face_a_target_to_its_side_or_behind_it_before_it_fires() {
        for (x, z) in [(-452.5, 2715.0), (0.0, 3168.0), (0.0, 2263.0)] {
            let mut units = [hk_ink_vine_facing_east(), target_at(x, z)];
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 0.3);
            assert!(combat.shells.is_empty(), "still turning towards {x},{z}");
            assert_ne!(units[0].heading, 0.0);
            for _ in 0..40 {
                combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
                if !combat.shells.is_empty() {
                    break;
                }
            }
            assert_eq!(combat.shells.len(), 1, "now it fires at {x},{z}");
            let (sin, cos) = units[0].heading.sin_cos();
            let (dx, dz) = (x, z - 2715.0);
            let length = dx.hypot(dz);
            assert!(
                cos * dx / length + sin * dz / length > 0.98,
                "it faces {x},{z}"
            );
        }
    }

    #[test]
    fn a_tank_turns_to_face_its_target_before_it_fires_its_cannon() {
        let mut tank = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        assert_eq!(tank.role, Role::HkAssault);
        tank.id = 1;
        tank.weapon = WeaponKind::Cannon;
        tank.heading = 0.0;
        let mut units = [tank, target_at(-113.2, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.3);
        assert_eq!(units[1].health, FULL, "still turning");
        assert_ne!(units[0].heading, 0.0);
        run(&mut combat, &mut units, 2.0);
        assert!(units[1].health < FULL, "now it fires");
        assert!(units[0].heading.cos() < -0.9, "facing west");
    }

    #[test]
    fn an_inkvine_catapult_facing_its_target_fires_at_once() {
        let mut units = [hk_ink_vine_facing_east(), target_at(452.5, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.shells.len(), 1);
    }

    #[test]
    fn an_inkvine_catapult_turns_towards_a_place_it_was_told_to_attack_and_stays_still_with_nothing_to_fire_at()
     {
        let mut units = [hk_ink_vine_facing_east()];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 1.0);
        assert_eq!(
            units[0].heading, 0.0,
            "it does not look around like a tower"
        );

        units[0].target = Some(Target::Place(-452.5, 2715.0));
        run(&mut combat, &mut units, 0.3);
        assert!(combat.shells.is_empty());
        run(&mut combat, &mut units, 2.0);
        assert_eq!(combat.shells.len(), 1);
    }

    #[test]
    fn long_frames_behave_like_many_short_ones() {
        let mut units = [shooter(WeaponKind::Mortar), target_at(633.6, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 3.0);
        assert!(units[1].health < FULL);
    }

    #[test]
    fn the_dead_neither_fire_nor_get_targeted() {
        let mut units = [shooter(WeaponKind::Bullet), target_at(135.8, 2715.0)];
        units[0].alive = false;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 1.0);
        assert_eq!(units[1].health, FULL);

        let mut units = [shooter(WeaponKind::Laser), target_at(135.8, 2715.0)];
        units[1].alive = false;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 1.0);
        assert!(combat.beams.is_empty());
    }

    #[test]
    fn missiles_fly_and_turn_as_their_bullets_and_some_only_chase_after_a_while() {
        let missile_at = |shooter: &Unit, target: &Unit| Missile {
            position: (0.0, 20.0, 2715.0),
            direction: (1.0, 0.0, 0.0),
            weapon: shooter.weapon,
            target_id: target.id,
            place: None,
            shooter: Shooter::of(shooter),
            fuel: MISSILE_FUEL_SECONDS,
            flown: 0.0,
            number: 0,
        };
        // Off to the side of where it points.
        let mut target = target_at(400.0, 2915.0);
        target.cooldown = 1000.0;
        let mut devastator = as_role(Role::HkDevastator, -2000.0, 2715.0);
        devastator.weapon = WeaponKind::Plasma;
        devastator.cooldown = 1000.0;
        let mut mine = as_role(Role::OrAdp, -2000.0, 2715.0);
        mine.cooldown = 1000.0;
        let mut mongoose = as_role(Role::AtMongoose, -2000.0, 2715.0);
        mongoose.cooldown = 1000.0;
        let way_after = |shooter: Unit, seconds: f32| {
            let mut units = [shooter, target];
            let mut combat = Combat::default();
            combat.missiles.push(missile_at(&shooter, &target));
            run(&mut combat, &mut units, seconds);
            combat.missiles.first().map(|m| (m.direction, m.position))
        };
        // Plasma is no homing bullet: it keeps going straight.
        let (way, at) = way_after(devastator, 0.2).unwrap();
        assert_eq!(way, (1.0, 0.0, 0.0));
        assert!((at.0 - 0.2 * 500.0).abs() < 1.0, "20 an update: {at:?}");
        // The mine's rockets fly straight for their first five updates, then chase hard.
        assert_eq!(way_after(mine, 0.15).unwrap().0, (1.0, 0.0, 0.0));
        assert!(way_after(mine, 0.3).unwrap().0.2 > 0.3);
        // Others chase from the start, at the original's 0.3 an update.
        let (way, _) = way_after(mongoose, 0.1).unwrap();
        assert!(
            way.2 > 0.0 && way.2 < (0.1 * 7.5_f32).sin() + 0.01,
            "{way:?}"
        );
    }

    #[test]
    fn a_burst_falls_off_or_not_as_its_bullet_says_and_a_kobra_reloads_as_its_own_gun() {
        let gas = WeaponKind::Cistern.bullet();
        assert_eq!(gas.blast, Some(96.0));
        assert_eq!(
            gas.burst_share(90.0, 100.0),
            1.0,
            "Gas_B does not reduce with distance"
        );
        let ink = WeaponKind::Mortar.bullet();
        assert_eq!(ink.blast, Some(64.0));
        assert_eq!(ink.burst_share(0.0, 100.0), 1.0);
        assert_eq!(ink.burst_share(100.0, 100.0), 0.5);
        assert_eq!(ink.friendly, 0.5);
        let mut kobra = as_role(Role::OrKobra, 0.0, 2715.0);
        assert_eq!(bullet_of(&kobra).reload, 30.0 / UPDATES_PER_SECOND);
        crate::units::switch_deployed(&mut kobra);
        assert_eq!(bullet_of(&kobra).reload, 30.0 / UPDATES_PER_SECOND);
        assert_eq!(bullet_of(&kobra).blast, Some(96.0));
        assert_eq!(
            WeaponKind::Bombard.bullet().reload,
            120.0 / UPDATES_PER_SECOND
        );
    }

    #[test]
    fn nobodys_prisoner_is_fired_on_only_when_told() {
        let mut guard = Unit::for_test(0.0, 0.0, UnitKind::Infantry);
        guard.role = Role::HkLightInf;
        guard.weapon = WeaponKind::Pistol;
        guard.owner = 1;
        let mut prisoner = Unit::for_test(40.0, 0.0, UnitKind::Infantry);
        prisoner.role = Role::Civilian(crate::units::Gender::Female);
        prisoner.owner = crate::units::NEUTRAL;
        prisoner.id = 7;
        let mut units = [guard, prisoner];
        assert_eq!(
            choose_target(&units, 0, &Relations::of_teams(&TEAMS)),
            None,
            "left alone"
        );
        units[0].target = Some(Target::Unit(7));
        assert_eq!(
            choose_target(&units, 0, &Relations::of_teams(&TEAMS)),
            Some(1),
            "unless told"
        );
    }

    #[test]
    fn a_deviators_gas_hurts_what_it_cannot_turn() {
        let [deviator, mut soldier] = deviator_and_tank();
        soldier.kind = UnitKind::Infantry;
        soldier.role = Role::HkLightInf;
        let health = soldier.health;
        let mut units = [deviator, soldier];
        {
            let shooter = Shooter::of(&units[0]);
            hit(
                &mut units,
                1,
                WeaponKind::Deviate,
                shooter,
                &Relations::of_teams(&TEAMS),
            );
        }
        assert_eq!(units[1].owner, 1, "CanBeDeviated FALSE");
        assert!(units[1].health < health);
    }

    #[test]
    fn a_unit_turned_back_by_its_own_sides_gas_is_home_for_good() {
        let [mut deviator, tank] = deviator_and_tank();
        let mut enemy_deviator = deviator;
        (
            enemy_deviator.owner,
            enemy_deviator.color,
            enemy_deviator.id,
        ) = (1, TeamColor::Blue, 3);
        deviator.owner = 0;
        let mut units = [deviator, tank, enemy_deviator];
        {
            let shooter = Shooter::of(&units[0]);
            hit(
                &mut units,
                1,
                WeaponKind::Deviate,
                shooter,
                &Relations::of_teams(&TEAMS),
            );
        }
        assert_eq!(units[1].owner, 0);
        {
            let shooter = Shooter::of(&units[2]);
            hit(
                &mut units,
                1,
                WeaponKind::Deviate,
                shooter,
                &Relations::of_teams(&TEAMS),
            );
        }
        assert_eq!((units[1].owner, units[1].color), (1, TeamColor::Blue));
        crate::units::advance(&mut units, flat(), &Relations::of_teams(&TEAMS), 30.0);
        assert_eq!(units[1].owner, 1, "nothing left to go back from");
    }

    #[test]
    fn a_shielded_deviator_is_hurt_only_once_its_shield_is_down() {
        let [mut deviator, tank] = deviator_and_tank();
        deviator.owner = 1;
        let health = deviator.health;
        let mut units = [deviator, tank];
        let shooter = Shooter::of(&units[1]);
        while !units[0].shield.down {
            hit(
                &mut units,
                0,
                WeaponKind::Cannon,
                shooter,
                &Relations::of_teams(&[0, 1]),
            );
            assert_eq!(units[0].health, health, "the shield takes it all");
        }
        hit(
            &mut units,
            0,
            WeaponKind::Cannon,
            shooter,
            &Relations::of_teams(&[0, 1]),
        );
        assert!(
            units[0].health < health,
            "once it is down, the next shot hurts"
        );
    }

    #[test]
    fn a_replica_fades_when_hit_and_its_shots_do_the_rules_replica_damage() {
        let [mut replica, tank] = deviator_and_tank();
        replica.role = Role::HkAssault;
        replica.weapon = WeaponKind::Cannon;
        replica.replica = Some(crate::units::Replica {
            projector: 7,
            looks: TeamColor::Blue,
            phase: crate::units::Projection::Steady,
            left: 100.0,
            fresh: false,
        });
        let mut units = [replica, tank];
        let health = units[0].health;
        {
            let shooter = Shooter::of(&units[1]);
            hit(
                &mut units,
                0,
                WeaponKind::Cannon,
                shooter,
                &Relations::of_teams(&TEAMS),
            );
        }
        assert_eq!(units[0].health, health);
        assert!(matches!(
            units[0].replica.unwrap().phase,
            crate::units::Projection::Fading(_)
        ));
        let shot = Shooter::of(&units[0]);
        assert_eq!(shot.bullet.damage, REPLICA_BULLET_DAMAGE);
        assert!(Shooter::of(&units[1]).bullet.damage > REPLICA_BULLET_DAMAGE);
    }

    #[test]
    fn the_aa_trooper_fires_the_troopers_homing_missile_twice_as_often_and_up_at_aircraft() {
        let mut trooper = Unit::for_test(0.0, 0.0, UnitKind::Infantry);
        (trooper.role, trooper.weapon) = (Role::OrAaTrooper, WeaponKind::Missile);
        assert_eq!(Role::OrAaTrooper.rules_name(Faction::Ordos), "ORAATrooper");
        assert!(Role::OrAaTrooper.made_by(Faction::Ordos));
        assert!(!Role::OrAaTrooper.made_by(Faction::Atreides));
        let bullet = bullet_of(&trooper);
        assert_eq!(bullet.damage, 375.0, "HEATInf_B");
        assert_eq!(
            bullet.reload * UPDATES_PER_SECOND,
            40.0,
            "ORAATrooperGun's ReloadCount"
        );
        assert!(trooper.weapon.can_target(100.0), "AntiAircraft");
        assert_eq!(trooper.range() / CELL_SIDE, 8.0);
    }

    /// A sonic tank of the player's facing +x, an enemy tank in its way and one behind that,
    /// a friend of its own beside its line, and a soldier off to the side.
    fn sonic_line() -> [Unit; 5] {
        let mut sonic = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        (sonic.role, sonic.weapon, sonic.id, sonic.heading) =
            (Role::AtSonicTank, WeaponKind::Sonic, 1, 0.0);
        let enemy = |id, x, z| {
            let mut tank = Unit::for_test(x, z, UnitKind::Vehicle);
            (tank.role, tank.id, tank.owner, tank.health) = (Role::HkAssault, id, 1, 100_000.0);
            // Nobody but the sonic tank fires.
            tank.weapon = WeaponKind::Unarmed;
            tank
        };
        let mut friend = enemy(4, 150.0, 2715.0 + 20.0);
        friend.owner = 0;
        let mut soldier = Unit::for_test(150.0, 2715.0 + 200.0, UnitKind::Infantry);
        (soldier.id, soldier.owner, soldier.weapon) = (5, 1, WeaponKind::Unarmed);
        [
            sonic,
            enemy(2, 100.0, 2715.0),
            enemy(3, 250.0, 2715.0),
            friend,
            soldier,
        ]
    }

    #[test]
    fn a_sonic_wave_hurts_everyone_it_passes_through_once_and_friends_by_half() {
        let mut units = sonic_line();
        let before = units.map(|u| u.health);
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert_eq!(combat.missiles.len(), 1);
        // One wave is all this looks at.
        units[0].weapon = WeaponKind::Unarmed;
        run(&mut combat, &mut units, 1.0);
        assert!(
            combat.missiles.is_empty(),
            "gone once it has gone its range"
        );
        let lost = |i: usize| before[i] - units[i].health;
        // Sound_B's 900, Sound_W's 80% against Medium.
        let full = 900.0 * 0.8;
        assert!((lost(1) - full).abs() < 1.0, "{}", lost(1));
        assert!(
            (lost(2) - full).abs() < 1.0,
            "the one behind it too: {}",
            lost(2)
        );
        assert!(
            (lost(3) - full * 0.5).abs() < 1.0,
            "a friend by half: {}",
            lost(3)
        );
        assert_eq!(lost(4), 0.0, "off its line");
        assert_eq!(lost(0), 0.0, "never its sender");
    }

    #[test]
    fn a_sonic_wave_counts_its_flight_from_the_gun_so_its_model_grows_from_its_first_frame() {
        for (role, tiles) in [(Role::AtSonicTank, 10.0), (Role::FrAdvFremen, 5.0)] {
            let mut units = sonic_line();
            units[0].role = role;
            let mut combat = Combat::default();
            combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
            assert_eq!(combat.missiles[0].flown(), 0.0, "{role:?}");
            units[0].weapon = WeaponKind::Unarmed;
            let mut longest = 0.0_f32;
            while let Some(wave) = combat.missiles.iter().find(|shot| shot.number == 0) {
                longest = longest.max(wave.flown());
                run(&mut combat, &mut units, 0.05);
            }
            // 20 an update, as far as it reaches.
            let reach = tiles * CELL_SIDE / 20.0 / UPDATES_PER_SECOND;
            assert!((longest - reach).abs() <= 0.06, "{role:?} flew {longest}");
        }
    }

    #[test]
    fn a_sonic_wave_stops_at_its_range_and_spares_fremen_in_their_earplugs() {
        let mut units = sonic_line();
        units[2].x = 10.0 * CELL_SIDE + 100.0;
        units[4].x = 60.0;
        units[4].z = 2715.0;
        units[4].role = Role::FrFremen;
        let before = units.map(|u| u.health);
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        units[0].weapon = WeaponKind::Unarmed;
        run(&mut combat, &mut units, 1.0);
        assert_eq!(units[2].health, before[2], "beyond Sound_B's MaxRange 10");
        let lost = before[4] - units[4].health;
        assert!(
            (lost - 900.0 * 0.02).abs() < 0.5,
            "Earplugs take 2%: {lost}"
        );
    }

    #[test]
    fn the_fedaykin_fires_the_weaker_shorter_sonic_wave() {
        let mut fedaykin = Unit::for_test(0.0, 0.0, UnitKind::Infantry);
        (fedaykin.role, fedaykin.weapon) = (Role::FrAdvFremen, WeaponKind::Sonic);
        let bullet = bullet_of(&fedaykin);
        assert_eq!(bullet.damage, 238.0, "SoundInf_B");
        assert_eq!(bullet.reload * UPDATES_PER_SECOND, 40.0);
        assert_eq!(fedaykin.range() / CELL_SIDE, 5.0);
        assert!(Role::FrAdvFremen.needs_upgraded_maker());
        assert_eq!(Role::FrAdvFremen.made_in(), Some(Role::FrCamp));
        let mut tank = fedaykin;
        (tank.role, tank.kind) = (Role::AtSonicTank, UnitKind::Vehicle);
        assert_eq!(bullet_of(&tank).damage, 900.0, "Sound_B");
        assert_eq!(tank.range() / CELL_SIDE, 10.0);
        assert!(Role::AtSonicTank.made_by(Faction::Atreides));
        assert_eq!(Role::AtSonicTank.needs(), Some(Role::Starport));
        assert!(Role::AtSonicTank.crushes());
    }

    /// A laser tank of the player's and an enemy of this kind 200 away, its shield whole.
    fn laser_tank_facing(role: Role, kind: UnitKind, weapon: WeaponKind) -> [Unit; 2] {
        let mut tank = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        (tank.role, tank.weapon, tank.id, tank.heading) =
            (Role::OrLaserTank, WeaponKind::Laser, 1, 0.0);
        let mut other = Unit::for_test(200.0, 2715.0, kind);
        (other.role, other.weapon, other.id, other.owner) = (role, weapon, 2, 1);
        other.health = other.max_health();
        other.heading = PI;
        [tank, other]
    }

    #[test]
    fn a_laser_tank_firing_on_another_with_its_shield_up_destroys_them_both() {
        let mut units = laser_tank_facing(Role::OrLaserTank, UnitKind::Vehicle, WeaponKind::Laser);
        assert!(units[1].shield_is_up());
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert!(!units[1].alive, "its shield set off");
        assert!(!units[0].alive, "and the one that fired with it");
    }

    #[test]
    fn a_laser_on_a_broken_shield_only_hurts() {
        let mut units = laser_tank_facing(Role::OrLaserTank, UnitKind::Vehicle, WeaponKind::Laser);
        units[1].shield_takes(f32::MAX);
        assert!(!units[1].shield_is_up());
        let health = units[1].health;
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert!(units[0].alive && units[1].alive);
        // Laser_B's 400 by Laser_W's 90% against the laser tank's Medium.
        assert!((health - units[1].health - 360.0).abs() < 1.0);
    }

    #[test]
    fn an_elite_sardaukars_laser_on_a_laser_tanks_shield_destroys_them_both() {
        let [tank, sardaukar] =
            laser_tank_facing(Role::ImAdvSardaukar, UnitKind::Infantry, WeaponKind::Laser);
        // The Sardaukar fires, at the tank.
        let mut units = [sardaukar, tank];
        assert_eq!(units[0].range() / CELL_SIDE, 10.0, "InfLaser_B");
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert!(!units[1].alive && !units[0].alive);
    }

    #[test]
    fn a_laser_tank_on_an_elite_sardaukar_with_no_shield_only_hurts_him() {
        let mut units =
            laser_tank_facing(Role::ImAdvSardaukar, UnitKind::Infantry, WeaponKind::Laser);
        let health = units[1].health;
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert!(units[0].alive && units[1].alive);
        // Laser_W's 10% against his BPV.
        assert!((health - units[1].health - 40.0).abs() < 1.0);
    }

    #[test]
    fn an_elite_sardaukar_takes_his_knife_to_soldiers_near_and_his_laser_to_the_rest() {
        let mut sardaukar = Unit::for_test(0.0, 2715.0, UnitKind::Infantry);
        (sardaukar.role, sardaukar.weapon, sardaukar.id) =
            (Role::ImAdvSardaukar, WeaponKind::Laser, 1);
        let mut soldier = Unit::for_test(4.0 * CELL_SIDE, 2715.0, UnitKind::Infantry);
        (soldier.id, soldier.owner) = (2, 1);
        let mut units = [sardaukar, soldier];
        crate::units::advance(&mut units, flat(), &Relations::of_teams(&TEAMS), 0.04);
        assert_eq!(units[0].weapon, WeaponKind::Pistol, "his knife");
        assert_eq!(units[0].target, Some(Target::Unit(2)), "going up to him");
        let knife = bullet_of(&units[0]);
        assert_eq!(
            (knife.damage, knife.reload * UPDATES_PER_SECOND),
            (1000.0, 34.0)
        );
        assert_eq!(units[0].range() / CELL_SIDE, 1.0, "Stab_B's MaxRange");
        units[1].x = 8.0 * CELL_SIDE;
        units[0].target = None;
        crate::units::advance(&mut units, flat(), &Relations::of_teams(&TEAMS), 0.04);
        assert_eq!(
            units[0].weapon,
            WeaponKind::Laser,
            "beyond his MaxRange of 5"
        );
        assert!(units[0].can_aim_at(100.0), "InfLaser_B is AntiAircraft");
    }

    /// A leech of the player's, red, and an enemy tank of blue 150 away.
    fn leech_and_tank() -> [Unit; 2] {
        let mut leech = Unit::for_test(0.0, 2715.0, UnitKind::Vehicle);
        (leech.role, leech.weapon, leech.id, leech.color) =
            (Role::TlLeech, WeaponKind::Leech, 1, TeamColor::Red);
        let mut tank = Unit::for_test(150.0, 2715.0, UnitKind::Vehicle);
        (tank.role, tank.weapon, tank.id, tank.owner) =
            (Role::HkAssault, WeaponKind::Unarmed, 2, 1);
        tank.health = tank.max_health();
        [leech, tank]
    }

    #[test]
    fn a_leech_lands_on_a_vehicle_and_feeds_on_it_unhurt_by_the_shot() {
        let mut units = leech_and_tank();
        let health = units[1].health;
        let mut combat = Combat::default();
        combat.shoot(&mut units, 0, Aim::Unit(1), &Relations::of_teams(&TEAMS));
        assert_eq!(combat.shells.len(), 1, "lobbed, its Trajectory");
        units[0].weapon = WeaponKind::Unarmed;
        run(&mut combat, &mut units, 2.0);
        let leech = units[1].leech.expect("it took hold");
        assert_eq!((leech.owner, leech.color), (0, TeamColor::Red));
        assert_eq!(units[1].health, health, "the shot itself does it no harm");
        // Then 2 an update, its Leech_B's ShieldHealth.
        crate::units::advance(&mut units, flat(), &Relations::of_teams(&TEAMS), 1.0);
        assert!((health - units[1].health - 50.0).abs() < 0.01);
    }

    #[test]
    fn a_leech_on_a_soldier_or_a_buzzsaw_only_hurts_it() {
        for (role, kind) in [
            (Role::HkLightInf, UnitKind::Infantry),
            (Role::HkBuzzsaw, UnitKind::Vehicle),
        ] {
            let [leech, mut other] = leech_and_tank();
            (other.role, other.kind) = (role, kind);
            other.health = other.max_health();
            let health = other.health;
            let mut units = [leech, other];
            {
                let (at, shooter) = (units[1].center(), Shooter::of(&units[0]));
                land_leech(&mut units, at, shooter, &Relations::of_teams(&TEAMS));
            }
            assert!(units[1].leech.is_none(), "{role:?}");
            assert!(units[1].health < health, "{role:?} takes Leech_B's Damage");
        }
    }

    #[test]
    fn its_own_sides_fire_frees_a_vehicle_of_its_leech() {
        let mut units = leech_and_tank();
        {
            let (at, shooter) = (units[1].center(), Shooter::of(&units[0]));
            land_leech(&mut units, at, shooter, &Relations::of_teams(&TEAMS));
        }
        let mut friend = units[1];
        (friend.id, friend.weapon) = (3, WeaponKind::Cannon);
        let mut units = [units[0], units[1], friend];
        // Two Assault cannon shots, 2 x 300 at Light's... enough to pass its Health of 200.
        for _ in 0..3 {
            let shooter = Shooter::of(&units[2]);
            hit(
                &mut units,
                1,
                WeaponKind::Cannon,
                shooter,
                &Relations::of_teams(&TEAMS),
            );
        }
        assert!(units[1].leech.is_none());
    }
}
