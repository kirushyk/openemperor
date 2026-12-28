//! The ways of killing: bullets, missiles, lasers, mortars and the superweapon.
//!
//! Everything here is plain simulation with no drawing. Units fire by themselves at the
//! nearest enemy in range, most only while standing still. Whatever can only fire straight
//! ahead first turns to face its target.

use crate::battlefield::{CELL_SIDE, Terrain, next_random, xorshift};
use crate::game::{Faction, TeamColor};
use crate::rules::{NOTHING, Section, figure, general, rules};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use crate::units::{
    Armour, Debris, LEECH_LIFE, Leech, Point, Relations, Role, Target, UPDATES_PER_SECOND, Unit,
    UnitKind, Wound, are_enemies, are_friends, distance, substeps, turn_between,
};

/// A unit with nothing in range looks again this often, in seconds.
const RETARGET_SECONDS: f32 = 0.25;
/// How long one of the original's updates is, in seconds.
const UPDATE: f32 = 1.0 / UPDATES_PER_SECOND;

/// How many bombs an Eye in the Sky lets go, one every tenth of the way round (0x5683d0).
const EYE_BOMBS: usize = 10;
/// How much faster what is lobbed falls each update, in world units an update: the rules'
/// `BulletGravity`.
static BULLET_GRAVITY: LazyLock<f32> = LazyLock::new(|| general("BulletGravity"));
/// How near an enemy aircraft has to come to an anti-aircraft mine to set it off, its
/// `HEATADP_B`'s `MinRange`, and how many of those it bursts into, its `Lifespan`.
static OR_ADP_TRIGGER: LazyLock<f32> =
    LazyLock::new(|| figure("HEATADP_B", "MinRange") * CELL_SIDE);
static OR_ADP_ROCKETS: LazyLock<usize> = LazyLock::new(|| figure("ORADP", "Lifespan") as usize);
/// How long an Ixian infiltrator told to deploy takes to go up, its `Lifespan` (0x56c1dc).
static FUSE_SECONDS: LazyLock<f32> = LazyLock::new(|| figure("IXInfiltrator", "Lifespan") * UPDATE);
/// The share of its shots' damage a projector's replica does: GAME.EXE's own
/// `ReplicaBulletDamage` of 100 percent, unless the rules give another.
static REPLICA_DAMAGE: LazyLock<f32> = LazyLock::new(|| {
    let general = rules().section("General").unwrap_or(&NOTHING);
    general.number("ReplicaBulletDamage").unwrap_or(100.0) / 100.0
});

/// How little of a reload, in seconds, may be left for it to count as done: far less than an
/// update, but more than counting a reload down an update at a time leaves of it, so that a
/// `ReloadCount` of 100 updates takes 100 and not 101.
const RELOAD_SLACK: f32 = 1e-3;

/// How far off its aim, in radians, what has turned all the way to it may still be: GAME.EXE
/// fires once nothing is left to turn (0x5510b0), but for rounding.
const AIM_SLACK: f32 = 1e-3;
/// Looking about with nothing to fire at (0x5511d0): how many updates a gun first stays as it
/// is, and the least and most it then turns one way.
const LOOKS_AFTER: f32 = 200.0;
const LOOKS_FOR: (f32, f32) = (20.0, 200.0);

/// How much a repair vehicle mends on every update its arms hold (0x5707f0), in the original's
/// health, and how long its model takes to put them out and to take them in again, 17 frames
/// each, in seconds.
const REPAIR_HEALTH: f32 = 5.0;
const REPAIR_ARMS_SECONDS: f32 = 17.0 * UPDATE;

/// Where a palace's superweapon leaves it from, as the palace's model has it.
pub type LaunchPoints = fn(&Unit) -> Option<Point>;

static LAUNCH_POINTS: std::sync::OnceLock<LaunchPoints> = std::sync::OnceLock::new();

/// Has the palaces' superweapons leave from where their models have them, once those models
/// are there to say.
pub fn launch_from(points: LaunchPoints) {
    let _ = LAUNCH_POINTS.set(points);
}

/// The run of its model a unit fires a gun with: the frames it lets a bullet go at, each with
/// the number of the weapon end it leaves from, and how many frames it plays for; and whether
/// it plays beside the rest of the model's animation, so that it fires on the move too
/// (0x564200).
#[derive(Clone, Debug, PartialEq)]
pub struct FiringRun {
    pub shots: Vec<(usize, usize)>,
    pub frames: usize,
    pub on_the_move: bool,
}

/// The run a unit fires its first gun with, or its second.
pub type FiringRuns = fn(&Unit, bool) -> Option<FiringRun>;

static FIRING_RUNS: std::sync::OnceLock<FiringRuns> = std::sync::OnceLock::new();

/// Has units let their bullets go as the models they are drawn with play their firing, once
/// those models are there to say. A unit without one fires a single bullet at once.
pub fn fire_with(runs: FiringRuns) {
    let _ = FIRING_RUNS.set(runs);
}

/// The run a unit fires its first gun with, or its second: with no model to say, a single
/// bullet at once, standing.
fn firing_run(unit: &Unit, second: bool) -> FiringRun {
    let run = FIRING_RUNS.get().and_then(|runs| runs(unit, second));
    run.filter(|run| !run.shots.is_empty())
        .unwrap_or(FiringRun {
            shots: vec![(0, 0)],
            frames: 0,
            #[cfg(not(test))]
            on_the_move: false,
            #[cfg(test)]
            on_the_move: fires_on_the_move(unit.role, second),
        })
}

/// What the disc's models say of who fires which gun on the move, for the tests, which go
/// without them: one of those of the models checks this.
#[cfg(test)]
pub fn fires_on_the_move(role: Role, second: bool) -> bool {
    match role {
        Role::HkBuzzsaw | Role::HkFlame => true,
        Role::HkDevastator => second,
        Role::AtMongoose
        | Role::AtSonicTank
        | Role::OrLaserTank
        | Role::OrApc
        | Role::OrDeviator
        | Role::HkGunship
        | Role::HkAdp
        | Role::AtOrni
        | Role::AtAdp => !second,
        _ => false,
    }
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

    /// What the original's rules call it.
    pub fn rules_name(self) -> &'static str {
        match self {
            Superweapon::AtHawkWeapon => "ATHawkWeapon",
            Superweapon::HkDeathHand => "HKDeathHand",
            Superweapon::OrBeamWeapon => "ORBeamWeapon",
        }
    }

    /// Its kind's section of the rules.
    fn rules(self) -> &'static Section {
        rules().section(self.rules_name()).unwrap_or(&NOTHING)
    }

    /// How long it takes to come ready, from its palace being finished or from its last
    /// launch: its kind's `BuildTime`.
    pub fn charge_seconds(self) -> f32 {
        self.rules().number("BuildTime").unwrap_or(0.0) / UPDATES_PER_SECOND
    }

    /// How long it takes from its palace to a place this far off: the Death Hand flies at its
    /// own `Speed`; `Hawk_B` and `Beserk_B` are `Continuous`, as a sonic tank's and a flame
    /// thrower's are, and reach where they were sent at once.
    pub fn flight_seconds(self, away: f32) -> f32 {
        self.rules()
            .number("Speed")
            .map_or(0.0, |speed| away / (speed * UPDATES_PER_SECOND))
    }

    /// How far round where it lands it does what it does: the radiation it leaves, for the
    /// Death Hand; the `BlastRadius` of `Hawk_B` and `Beserk_B` for the others.
    pub fn reach(self) -> f32 {
        let bullet = match self {
            Superweapon::HkDeathHand => DEATH_HAND_SPLAT.and_then(|splat| splat.bullet),
            Superweapon::AtHawkWeapon | Superweapon::OrBeamWeapon => self.bullet(),
        };
        bullet.map_or(0.0, |bullet| bullet.blast)
    }

    /// What it fires from its palace: the bullet its `Resource` ends in, after the sight its
    /// palace gives.
    fn bullet(self) -> Option<&'static Bullet> {
        Bullet::named(self.rules().parts("Resource").last()?)
    }
}

/// One of the rules' `[ExplosionTypes]`, each a model of the disc's as `ArtIni.txt` names it: a
/// gun's muzzle flash, a bullet's hit, what something destroyed goes up in, or the fire on a
/// machine badly damaged.
#[derive(Debug, PartialEq)]
pub struct Explosion {
    pub name: &'static str,
    /// The most it scorches the square it goes off on: its `DamageToTile`.
    scorch: f32,
    /// The splat it leaves on the ground once it has played, its own `ExplosionType`.
    leaves: Option<&'static str>,
    /// Whether its model turns with the camera: its `FaceCamera`.
    pub faces_camera: bool,
}

/// The rules' explosions, by their names in lower case.
static EXPLOSIONS: LazyLock<HashMap<String, Explosion>> = LazyLock::new(|| {
    let read = |name: &'static str| {
        let section = rules().section(name).unwrap_or(&NOTHING);
        let explosion = Explosion {
            name,
            scorch: section.number("DamageToTile").unwrap_or(0.0),
            leaves: section.text("ExplosionType"),
            faces_camera: section.is("FaceCamera"),
        };
        (name.to_lowercase(), explosion)
    };
    rules().list("ExplosionTypes").map(read).collect()
});

impl Explosion {
    /// The one of this name in the rules, or the one the bullet of this name goes off in.
    pub fn named(name: &str) -> Option<&'static Self> {
        EXPLOSIONS
            .get(&name.to_lowercase())
            .or_else(|| Bullet::named(name)?.explosion)
    }

    /// Every one of the rules'.
    pub fn all() -> impl Iterator<Item = &'static Self> {
        EXPLOSIONS.values()
    }
}

/// What the rules say of a splat something leaves where it lands.
#[derive(Debug, PartialEq)]
pub struct SplatRules {
    pub name: &'static str,
    /// Its `Size`, in squares.
    pub size: f32,
    /// Its `Lifespan`, and the `HomingDelay` it fades in and out over, in updates.
    updates: f32,
    fades: f32,
    /// What bursts where it lies on every update: its `Resource`, and once it is set alight
    /// its `ExplosionType`, which burns up its `Damage` of its lifespan an update more.
    bullet: Option<&'static Bullet>,
    flame: Option<&'static Bullet>,
    burns: f32,
}

/// The rules' splats, by their names in lower case.
static SPLATS: LazyLock<HashMap<String, SplatRules>> = LazyLock::new(|| {
    let read = |name: &'static str| {
        let section = rules().section(name).unwrap_or(&NOTHING);
        let number = |key| section.number(key).unwrap_or(0.0);
        let bullet = |key| section.text(key).and_then(Bullet::named);
        let splat = SplatRules {
            name,
            size: number("Size"),
            updates: number("Lifespan"),
            fades: number("HomingDelay"),
            bullet: bullet("Resource"),
            flame: bullet("ExplosionType"),
            burns: number("Damage"),
        };
        (name.to_lowercase(), splat)
    };
    rules().list("SplatTypes").map(read).collect()
});

impl SplatRules {
    fn named(name: &str) -> Option<&'static Self> {
        SPLATS.get(&name.to_lowercase())
    }
}

/// The radiation the Death Hand leaves where it lands, hurting friend and foe alike
/// (`DamageFriendly`), less the farther out of its `BlastRadius`.
pub static DEATH_HAND_SPLAT: LazyLock<Option<&'static SplatRules>> =
    LazyLock::new(|| SplatRules::named("DeathHandSplat"));

/// How near an older splat of its kind a new one takes its place, or catches fire from it, in
/// world units.
const SPLAT_REPLACES: f32 = 16.0;

/// How long each of the superweapons' sights plays on its palace as it leaves, as long as its
/// model's run: `ATPalaceBeam` and `ORPalaceLightning`.
const PALACE_SHOW_SECONDS: f32 = 30.0 / UPDATES_PER_SECOND;

/// What a weapon is for, which decides when it is fired; what it fires is its bullet's to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponKind {
    /// A soldier's or a light machine's gun.
    Bullet,
    /// A single homing missile.
    Missile,
    /// Immediate like a bullet, but visible as a straight line.
    Laser,
    /// Lobbed at where the target was.
    Mortar,
    /// A missile tank's salvo, and a Devastator's launcher.
    Rockets,
    /// A gunship's.
    HeavyRockets,
    /// A Minotaurus's four cannons.
    Bombard,
    /// A Kobra's long cannon, deployed.
    Siege,
    /// Slower than a bullet and from farther away, and hits harder.
    Sniper,
    /// Weak and slow.
    Pistol,
    /// A tank's gun, and a Kindjal's once dug in.
    Cannon,
    /// Rapid, weak and able to reach the air.
    AutoGun,
    /// A missile that only goes for aircraft.
    AirMissile,
    /// Fire, and the chemical trooper's gas, burning all it passes.
    Flame,
    Gas,
    /// A rocket turret's, or an Ordos APC's.
    TowerRockets,
    /// A pillbox's machine gun, only for the ground.
    PostGun,
    /// A tower's twin machine guns.
    TowerGun,
    /// The gas turret's lobbed cistern.
    Cistern,
    /// The pop-up turret's laser.
    RapidLaser,
    /// A Devastator's plasma.
    Plasma,
    /// An Eye in the Sky's heavy bomb, falling freely.
    Bomb,
    /// Fixes friendly vehicles nearby instead of harming anyone.
    Repair,
    /// The Ordos deviator's gas: what it hits fights for its side a while.
    Deviate,
    /// The Tleilaxu leech's `Leech_B`: a leech that feeds on the vehicle it lands on.
    Leech,
    /// A sonic wave, the sonic tank's and the Fedaykin's.
    Sonic,
    /// The Ix and Guild megacannons' plasma.
    MegaPlasma,
    /// Carries nothing.
    Unarmed,
}

impl WeaponKind {
    /// The gun the rules give what carries it most, for a unit we arm with what its own rules
    /// do not. None for what is no gun: a repair vehicle's crane, and an Eye in the Sky's bombs.
    fn usual_gun(self) -> Option<&'static Turret> {
        USUAL_GUNS.get(self as usize)?.as_ref()
    }

    /// How far it fires, in world units, for what carries it most. Some units reach farther or
    /// less far with it: see `Unit::range`.
    pub fn range(self) -> f32 {
        match self {
            // It mends what it is beside.
            WeaponKind::Repair => 0.0,
            _ => self.usual_gun().map_or(0.0, |gun| gun.bullet.reach),
        }
    }

    /// Whether what carries it most reaches this high with it: see `can_aim`.
    #[cfg(test)]
    pub fn can_target(self, altitude: f32) -> bool {
        self.usual_gun()
            .is_some_and(|gun| gun.bullet.reaches_height(altitude))
    }

    /// Whether it can harm anyone.
    pub fn is_armed(self) -> bool {
        !matches!(self, WeaponKind::Unarmed | WeaponKind::Repair)
    }

    /// What it does to unarmoured infantry, in the original's health.
    #[cfg(test)]
    fn damage(self) -> f32 {
        self.usual_gun()
            .map_or(0.0, |gun| gun.bullet.damage_to(Armour::None))
    }
}

/// Who fired something, kept with shots in flight: it may rank up or die before they land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shooter {
    id: u32,
    owner: usize,
    /// Its owner's color, which what it deviates takes for a while.
    color: TeamColor,
    /// What its bullet's damage is multiplied by.
    power: f32,
    bullet: &'static Bullet,
}

impl Shooter {
    fn of(unit: &Unit, bullet: &'static Bullet) -> Self {
        let share = if unit.is_replica() {
            *REPLICA_DAMAGE
        } else {
            1.0
        };
        Shooter {
            id: unit.id,
            owner: unit.owner,
            color: unit.color,
            power: unit.attack_power() * share,
            bullet,
        }
    }
}

/// One of the rules' `[WarheadTypes]`: each hurts each armour by its own share.
#[derive(Debug, PartialEq)]
pub struct Warhead {
    name: &'static str,
    /// The share of a hit's damage it does to what is made of each of `Armour`, in its order.
    shares: [f32; Armour::ALL.len()],
}

/// What a bullet with no warhead of its own does: all of its damage to anyone.
static WHOLE: Warhead = Warhead {
    name: "",
    shares: [1.0; Armour::ALL.len()],
};

/// The rules' warheads, by their names in lower case.
static WARHEADS: LazyLock<HashMap<String, Warhead>> = LazyLock::new(|| {
    let read = |name: &'static str| {
        let section = rules().section(name)?;
        let share = |armour: Armour| {
            let percent = section.number(&format!("{armour:?}"));
            percent.unwrap_or(100.0) / 100.0
        };
        let shares = Armour::ALL.map(share);
        Some((name.to_lowercase(), Warhead { name, shares }))
    };
    rules().list("WarheadTypes").filter_map(read).collect()
});

impl Warhead {
    fn named(name: &str) -> Option<&'static Self> {
        WARHEADS.get(&name.to_lowercase())
    }

    /// The share of a hit's damage it does to what is made of this.
    pub fn share_against(&self, armour: Armour) -> f32 {
        self.shares[armour as usize]
    }
}

/// Kept in a saved game by its name in the rules.
impl crate::save::Saved for &'static Warhead {
    fn put(&self, out: &mut crate::save::Writer) {
        self.name.to_string().put(out);
    }
    fn take(from: &mut crate::save::Reader) -> Option<Self> {
        let name = String::take(from)?;
        if name.is_empty() {
            Some(&WHOLE)
        } else {
            Warhead::named(&name)
        }
    }
}

/// The trail of smoke a bullet or a piece of debris leaves, as the rules' `MissileTrail…` keys
/// have it: which column of the picture of trails it shows, how wide it is to each side, how
/// it wiggles and how many points long it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smoke {
    pub kind: f32,
    pub size: f32,
    /// How far each of its two turns goes on an update, in radians, how wide it swings, and
    /// how much of that is left after each update.
    turn: f32,
    swing: f32,
    fades: f32,
    pub length: usize,
}

impl Smoke {
    /// What a section of the rules says of it, if it leaves one; what that leaves out is
    /// GAME.EXE's own.
    fn read(section: &Section) -> Option<Self> {
        let figure = |key: &str, unsaid| section.number(key).unwrap_or(unsaid);
        Some(Smoke {
            kind: section.number("MissileTrail")?,
            size: figure("MissileTrailSize", 2.0),
            turn: figure("MissileTrailWiggleFreq", 30.0).to_radians(),
            swing: figure("MissileTrailWiggleScale", 5.0),
            fades: figure("MissileTrailDelta", 1.0),
            length: figure("MissileTrailLength", 20.0) as usize,
        })
    }

    /// What a piece of debris leaves.
    fn of(debris: Debris) -> Option<Self> {
        static TRAILS: LazyLock<[Option<Smoke>; 3]> = LazyLock::new(|| {
            [Debris::Large, Debris::Medium, Debris::Small]
                .map(|debris| Smoke::read(rules().section(&format!("Debris{debris:?}"))?))
        });
        TRAILS[debris as usize]
    }
}

/// One trail of smoke in the air: its points, the oldest first, one more each update.
#[derive(Clone, Debug, PartialEq)]
pub struct Trail {
    pub smoke: Smoke,
    pub points: VecDeque<Point>,
    /// The two turns of its wiggle, in radians, and how wide it swings by now.
    turns: [f32; 2],
    swing: f32,
    /// Seconds since a trail let go last lost a point.
    since: f32,
}

impl Trail {
    fn new(smoke: Smoke, random: &mut u32) -> Self {
        Trail {
            smoke,
            points: VecDeque::new(),
            turns: [(); 2].map(|_| next_random(random) * TAU),
            swing: smoke.swing,
            since: 0.0,
        }
    }

    /// Leaves its next point where what trails it is, going this way (0x4eb5b0): right at it
    /// for the first, and for the rest swung aside by the sine of one turn, and that much up by
    /// the sine of the other.
    fn grow(&mut self, (x, y, z): Point, (dx, dy, dz): Point) {
        let (aside, up) = if self.points.is_empty() {
            (0.0, 0.0)
        } else {
            let aside = self.swing * self.turns[0].sin();
            self.swing *= self.smoke.fades;
            (aside, aside * self.turns[1].sin())
        };
        self.turns = self.turns.map(|turn| turn + self.smoke.turn);
        let flat = dx.hypot(dz).max(f32::EPSILON);
        let (right_x, right_z) = (-dz / flat, dx / flat);
        self.points.push_back((
            x + right_x * aside - dx / flat * dy * up,
            y + flat * up,
            z + right_z * aside - dz / flat * dy * up,
        ));
        if self.points.len() > self.smoke.length.max(2) {
            self.points.pop_front();
        }
    }
}

/// One of the rules' `[BulletTypes]`: how it flies, what it does where it bursts, and what is
/// seen of it.
#[derive(Debug, PartialEq)]
pub struct Bullet {
    pub name: &'static str,
    /// Its `Damage`, in the original's health.
    damage: f32,
    warhead: &'static Warhead,
    /// Its `MaxRange`, in world units.
    pub reach: f32,
    /// How fast it flies, in world units an update: its `Speed`. None for one that strikes
    /// where it is aimed at once, whose `Speed` is below nothing or not given.
    speed: Option<f32>,
    /// How many radians it turns an update onto what it chases, its `TurnRate`, if it is
    /// `Homing`; and how many updates it flies straight before it does, its `HomingDelay`.
    turn: Option<f32>,
    homing_delay: u32,
    /// Whether it is lobbed, its `Trajectory`.
    pub lobbed: bool,
    /// Whether it is `Continuous`, bursting on every update as it flies its whole range; for
    /// how many updates more it then lingers where it was aimed, its `LingerDuration`, and
    /// the share of its damage it does there, its `LingerDamage`.
    continuous: bool,
    lingers: i32,
    linger_share: f32,
    /// How far its burst reaches: its `BlastRadius`, 16 where the rules give none.
    blast: f32,
    /// Whether its burst is weaker the farther out: unless its `ReduceDamageWithDistance` is
    /// false.
    falls_off: bool,
    /// Whether it reaches as far whatever the height, its `DamageColumn`.
    column: bool,
    /// The share of its damage it does its shooter's own side, its `FriendlyDamageAmount`:
    /// all of it where the rules give none. With none at all, or `DamageFriendly` false, it
    /// spares its allies too.
    friendly: f32,
    /// Whether it is a laser, its `IsLaser`: one that hits a shield that is up destroys both
    /// what it hit and what fired it.
    laser: bool,
    /// Whether it sets splats alight: unless its `Ignites` is false.
    ignites: bool,
    /// What it does instead of harm, to those it can do it to.
    does: Option<Does>,
    /// How a soldier it kills dies: its `Shot`, `Burnt` or `Gassed`, or else blown up.
    wound: Wound,
    /// What is seen where it bursts: its `ExplosionType`.
    explosion: Option<&'static Explosion>,
    smoke: Option<Smoke>,
    /// Whether it reaches what flies, and what is on the ground: `AntiAircraft`, and unless
    /// the rules say not, `AntiGround`.
    anti_air: bool,
    anti_ground: bool,
}

/// What a bullet does to whom it strikes instead of harm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    /// `Leech`: it feeds on the vehicle it lands on.
    Leech,
    /// `Deviate`: what it hits fights for its side a while.
    Deviate,
    /// `Beserk`: what it hits turns on its own side.
    Madden,
    /// `Retreat`: what it hits flees the battle.
    Frighten,
}

/// The rules' bullets, by their names in lower case.
static BULLETS: LazyLock<HashMap<String, Bullet>> = LazyLock::new(|| {
    rules()
        .list("BulletTypes")
        .filter_map(|name| Some((name.to_lowercase(), Bullet::read(name)?)))
        .collect()
});

impl Bullet {
    fn read(name: &'static str) -> Option<Self> {
        let section = rules().section(name)?;
        let number = |key| section.number(key).unwrap_or(0.0);
        let does = [
            // A contaminator's touch, its `Infantry`, is for soldiers.
            (section.is("Leech") && !section.is("Infantry"), Does::Leech),
            (section.is("Deviate"), Does::Deviate),
            (section.is("Beserk"), Does::Madden),
            (section.is("Retreat"), Does::Frighten),
        ];
        let wounds = [
            ("Shot", Wound::Shot),
            ("Burnt", Wound::Burnt),
            ("Gassed", Wound::Gassed),
        ];
        let explosion = section.text("ExplosionType");
        Some(Bullet {
            name,
            damage: number("Damage"),
            warhead: section
                .text("Warhead")
                .and_then(Warhead::named)
                .unwrap_or(&WHOLE),
            reach: number("MaxRange") * CELL_SIDE,
            speed: section.number("Speed").filter(|&speed| speed > 0.0),
            turn: section.is("Homing").then(|| number("TurnRate")),
            homing_delay: number("HomingDelay") as u32,
            lobbed: section.is("Trajectory"),
            continuous: section.is("Continuous"),
            lingers: number("LingerDuration") as i32,
            linger_share: number("LingerDamage") / 100.0,
            blast: section.number("BlastRadius").unwrap_or(16.0),
            falls_off: section.flag("ReduceDamageWithDistance") != Some(false),
            column: section.is("DamageColumn"),
            friendly: if section.flag("DamageFriendly") == Some(false) {
                0.0
            } else {
                section.number("FriendlyDamageAmount").unwrap_or(100.0) / 100.0
            },
            laser: section.is("IsLaser"),
            ignites: section.flag("Ignites") != Some(false),
            does: does.into_iter().find_map(|(is, does)| is.then_some(does)),
            wound: wounds
                .into_iter()
                .find(|(key, _)| section.is(key))
                .map_or(Wound::BlownUp, |(_, wound)| wound),
            explosion: explosion.and_then(|name| EXPLOSIONS.get(&name.to_lowercase())),
            smoke: Smoke::read(section),
            anti_air: section.is("AntiAircraft"),
            anti_ground: section.flag("AntiGround") != Some(false),
        })
    }

    /// The rules' bullet of this name.
    fn named(name: &str) -> Option<&'static Self> {
        BULLETS.get(&name.to_lowercase())
    }

    /// Every one of the rules'.
    pub fn all() -> impl Iterator<Item = &'static Self> {
        BULLETS.values()
    }

    /// Whether it reaches this high: aircraft that have landed are on the ground.
    pub fn reaches_height(&self, altitude: f32) -> bool {
        if altitude > 0.0 {
            self.anti_air
        } else {
            self.anti_ground
        }
    }

    /// What it does to one made of this, in the original's health.
    pub fn damage_to(&self, armour: Armour) -> f32 {
        self.damage * self.warhead.share_against(armour)
    }

    /// Where fired at a unit from here it is aimed (0x489dd0): halfway up to its roof over
    /// where it stands, or over the middle of the nearest square of a building; at the foot of
    /// it if it is lobbed; and right at what is up in the air.
    fn aim_at(&self, unit: &Unit, from: Point) -> Point {
        let (x, y, z) = unit.stand((from.0, from.2));
        if self.lobbed || unit.height_as_target() > 0.0 {
            (x, y, z)
        } else {
            (x, y + unit.roof() / 2.0, z)
        }
    }

    /// Whether its burst here takes in a unit (0x4886e0): one with any of its size within its
    /// blast, or a building with a square within as many whole squares of the burst's.
    fn takes_in(&self, unit: &Unit, (x, _, z): Point) -> bool {
        match unit.plot() {
            Some(plot) => plot.squares_from((x, z)) <= (self.blast / CELL_SIDE) as i32,
            None => (unit.x - x).hypot(unit.z - z) - unit.girth() < self.blast,
        }
    }

    /// The damage its burst here does a unit, before its armour's share (0x488d50): none too far
    /// over or under where it would be aimed at it, or too far off, and if it falls off, less
    /// the farther from its body.
    fn damage_at(&self, unit: &Unit, at: Point) -> Option<f32> {
        let aim = self.aim_at(unit, at);
        if (at.1 - aim.1).abs() > unit.roof() / 2.0 + self.blast {
            return None;
        }
        let away = if self.column || at.1 <= aim.1 {
            (at.0 - aim.0).hypot(at.2 - aim.2)
        } else {
            distance(at, aim)
        };
        let past = (away - unit.girth()).max(0.0);
        if past >= self.blast {
            None
        } else if self.falls_off {
            Some((self.damage * (1.0 - past / self.blast)).floor())
        } else {
            Some(self.damage)
        }
    }
}

/// Has what the rules name be kept in a saved game by that name.
macro_rules! saved_by_name {
    ($($type:ident),*) => {$(
        impl crate::save::Saved for &'static $type {
            fn put(&self, out: &mut crate::save::Writer) {
                self.name.to_string().put(out);
            }
            fn take(from: &mut crate::save::Reader) -> Option<Self> {
                $type::named(&String::take(from)?)
            }
        }
    )*};
}

saved_by_name!(Bullet, Explosion, SplatRules);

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
        let g = *BULLET_GRAVITY;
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

/// One of the guns the rules' `TurretAttach` gives a kind, with the bullet it fires.
#[derive(Debug)]
pub struct Turret {
    pub bullet: &'static Bullet,
    /// Its `ReloadCount`, in seconds.
    pub reload: f32,
    /// The least and most it raises, in radians up from level, and how fast, in radians a
    /// second: its joints' `TurretMaxXRotation` and `TurretMinXRotation` together, which count
    /// upward as negative, and the last's `TurretXRotationAngle`.
    raise: (f32, f32),
    lifts: f32,
    /// How fast it swings round on its own, its `TurretYRotationAngle`, in radians a second.
    pub swing: f32,
    /// How far it swings from its unit's nose, in radians to its left, below 0, and to its
    /// right: the rules count to the left, by their `TurretMaxYRotation` and
    /// `TurretMinYRotation`. And how far off its target it still fires, its
    /// `TurretYAcceptableAim`.
    sweep: (f32, f32),
    slack: f32,
    /// How many shots it carries, its `TurretBulletCount`, if it runs out.
    pub load: Option<u8>,
    /// Its muzzle flash, its `TurretMuzzleFlash`.
    flash: Option<&'static Explosion>,
    /// Whether it only fires deployed, its `TurretDisableIfUnitUndeployed`.
    only_deployed: bool,
}

impl Turret {
    /// The gun of this name with all that sits on it, by its `TurretNextJoint`s.
    fn read(name: &str) -> Option<Self> {
        let joints: Vec<&'static Section> = std::iter::successors(rules().section(name), |joint| {
            rules().section(joint.text("TurretNextJoint")?)
        })
        .collect();
        let base = joints.first()?;
        let gun = joints.last()?;
        let angle = |key| {
            let angles = joints.iter().filter_map(|joint| joint.number(key));
            angles.sum::<f32>().to_radians()
        };
        let of_base = |key| base.number(key).unwrap_or(0.0).to_radians();
        Some(Turret {
            bullet: Bullet::named(gun.text("Bullet")?)?,
            reload: gun.number("ReloadCount").unwrap_or(0.0) / UPDATES_PER_SECOND,
            raise: (-angle("TurretMaxXRotation"), -angle("TurretMinXRotation")),
            lifts: angle("TurretXRotationAngle") * UPDATES_PER_SECOND,
            swing: of_base("TurretYRotationAngle") * UPDATES_PER_SECOND,
            sweep: (
                -of_base("TurretMaxYRotation"),
                -of_base("TurretMinYRotation"),
            ),
            slack: of_base("TurretYAcceptableAim"),
            load: gun.number("TurretBulletCount").map(|shots| shots as u8),
            flash: gun.text("TurretMuzzleFlash").and_then(Explosion::named),
            only_deployed: base.is("TurretDisableIfUnitUndeployed"),
        })
    }

    /// Whether it swings all the way round.
    fn turns_round(&self) -> bool {
        self.sweep.1 - self.sweep.0 >= TAU
    }

    /// Whether it swings onto what lies this far round from its unit's nose.
    fn bears(&self, turn: f32) -> bool {
        self.turns_round()
            || (self.sweep.0 - self.slack..=self.sweep.1 + self.slack).contains(&turn)
    }

    /// How it lobs its bullet, if that is lobbed.
    pub fn lob(&self) -> Option<Lob> {
        self.bullet.lobbed.then_some(Lob {
            reach: self.bullet.reach,
            raise: self.raise,
        })
    }
}

/// What the rules arm a kind with.
#[derive(Debug)]
pub struct Arms {
    /// Its guns, in the order of its `TurretAttach`.
    guns: Vec<Turret>,
    /// What it lets go other than with a gun, if anything: the bullet its `Resource` names.
    bomb: Option<&'static Bullet>,
    /// What bursts where it dies: the bullet its `ExplosionType` names, if it is one.
    last: Option<&'static Bullet>,
}

impl Arms {
    pub fn read(section: &Section) -> Self {
        Arms {
            guns: section
                .parts("TurretAttach")
                .filter_map(Turret::read)
                .collect(),
            bomb: section.parts("Resource").find_map(Bullet::named),
            last: section.text("ExplosionType").and_then(Bullet::named),
        }
    }

    pub fn gun(&self) -> Option<&Turret> {
        self.guns.first()
    }

    /// Its second gun, if it fires that besides its first: a Devastator's launcher, and the
    /// left one of a flame tank's or a Buzzsaw's.
    pub fn second_gun(&self) -> Option<&Turret> {
        self.guns.get(1).filter(|gun| !gun.only_deployed)
    }

    /// The gun a kind fires this weapon with: its first for the one it starts with, its second
    /// for the one it has once deployed.
    fn gun_for(&self, role: Role, weapon: WeaponKind) -> Option<&Turret> {
        let deployed = self.guns.get(1).filter(|gun| gun.only_deployed);
        if weapon == role.weapon() {
            self.gun()
        } else if matches!(
            (role, weapon),
            (Role::AtKindjal, WeaponKind::Cannon)
                | (Role::OrMortar, WeaponKind::Mortar)
                | (Role::OrKobra, WeaponKind::Siege)
                | (Role::ImAdvSardaukar, WeaponKind::Pistol)
        ) {
            deployed
        } else {
            None
        }
    }
}

/// The rules' gun for each weapon of what carries it most, in the order of `WeaponKind`.
static USUAL_GUNS: LazyLock<[Option<Turret>; WeaponKind::Unarmed as usize]> = LazyLock::new(|| {
    let mut guns = [const { None }; WeaponKind::Unarmed as usize];
    for (weapon, name) in [
        (WeaponKind::Bullet, "ATInfGun"),
        (WeaponKind::Missile, "ATMongooseMissile"),
        (WeaponKind::Laser, "ORLaserTankBase"),
        (WeaponKind::Mortar, "HKInkVineGun"),
        (WeaponKind::Rockets, "HKMissileTankBarrage"),
        (WeaponKind::HeavyRockets, "HKGunshipGun"),
        (WeaponKind::Bombard, "ATMinotaurusBase"),
        (WeaponKind::Siege, "ORKobraDeployedGun"),
        (WeaponKind::Sniper, "ATSniperGun"),
        (WeaponKind::Pistol, "ATKindjalGun"),
        (WeaponKind::Cannon, "HKAssaultTankBase"),
        (WeaponKind::AutoGun, "HKADPGun"),
        (WeaponKind::AirMissile, "ATADPGun"),
        (WeaponKind::Flame, "HKFlamerGun"),
        (WeaponKind::Gas, "ORChemicalGun"),
        (WeaponKind::TowerRockets, "ATRocketTurretBase"),
        (WeaponKind::PostGun, "ATPillboxGun"),
        (WeaponKind::TowerGun, "HKGunTurretBase"),
        (WeaponKind::Cistern, "ORGasTurretBase"),
        (WeaponKind::RapidLaser, "ORPopUpGun"),
        (WeaponKind::Plasma, "HKDevastatorGun"),
        (WeaponKind::Deviate, "ORDeviatorGun"),
        (WeaponKind::Leech, "TLLeechGun"),
        (WeaponKind::Sonic, "ATSonicTankGun"),
        (WeaponKind::MegaPlasma, "IXMegaTurretBase"),
    ] {
        guns[weapon as usize] = Turret::read(name);
    }
    guns
});

/// The gun a unit fires this weapon with: its kind's own, or for one we arm otherwise, that
/// weapon's usual one.
pub fn gun_of(unit: &Unit, weapon: WeaponKind) -> Option<&'static Turret> {
    let own = unit.role.arms(unit.house).gun_for(unit.role, weapon);
    own.or_else(|| weapon.usual_gun())
}

/// The gun a unit fires now, or its second one, if it has one that it fires besides.
fn gun_in_hand(unit: &Unit, second: bool) -> Option<&'static Turret> {
    if second {
        unit.role.arms(unit.house).second_gun()
    } else {
        gun_of(unit, unit.weapon)
    }
}

/// The gun a unit fires now, if that swings round on its own, its body staying put: a
/// Mongoose's launcher, a laser tank's, a deployed Kobra's cannon. Those with one on each side
/// have `sweep`.
fn swinging_gun(unit: &Unit) -> Option<&'static Turret> {
    gun_in_hand(unit, false).filter(|gun| {
        !unit.kind.is_building()
            && gun.swing > 0.0
            && gun.sweep.1 > gun.sweep.0
            && sweep(unit) == (0.0, 0.0)
    })
}

/// Whether a unit reaches this high with any of the guns it fires now; an anti-aircraft mine
/// does with what it bursts into, but only up in the air (0x565410).
pub fn can_aim(unit: &Unit, altitude: f32) -> bool {
    if unit.role == Role::OrAdp {
        return altitude > 0.0;
    }
    [false, true]
        .into_iter()
        .filter_map(|second| gun_in_hand(unit, second))
        .any(|gun| gun.bullet.reaches_height(altitude))
}

/// How many seconds ago a unit began to fire its second gun, if it has fired it.
pub fn second_gun_fired(unit: &Unit) -> Option<f32> {
    let gun = gun_in_hand(unit, true)?;
    // Counted from its reload, which none has begun with before it first fires.
    (unit.rocket_reload != 0.0).then_some(gun.reload - unit.rocket_reload)
}

/// A gun being fired: its unit's model plays its run of firing, and at each of its frames that
/// lets a bullet go one leaves at what the gun was aimed at.
#[derive(Clone, Debug, PartialEq)]
pub struct Volley {
    unit: u32,
    second: bool,
    /// What it is fired at: a unit, by id, or a place.
    target: Option<u32>,
    place: Point,
    /// The bullets yet to go, the next first: how many seconds into the run, and the weapon
    /// end it leaves from.
    shots: VecDeque<(f32, usize)>,
    /// Seconds since it began, and how long it plays.
    since: f32,
    lasts: f32,
    /// Whether it goes on with its unit moving.
    on_the_move: bool,
}

/// A bullet in flight, moved an update at a time as GAME.EXE moves it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    shooter: Shooter,
    /// The unit it was fired at, by id, if it was at one, and where that was then.
    target: Option<u32>,
    aim: Point,
    /// Where it was fired from, where it is, and where it was an update before.
    start: Point,
    at: Point,
    before: Point,
    /// The way it goes, as a unit vector.
    pub direction: Point,
    /// Updates it has yet to fly: below 0 as it lingers.
    left: i32,
    /// For one that is lobbed, how many updates it takes to come down and how high its arc
    /// rises over the straight line there.
    airborne: f32,
    arc: f32,
    /// Updates it has flown, and seconds since the last.
    updates: u32,
    since: f32,
    trail: Option<Trail>,
    /// Its number, none other's in the battle.
    number: u32,
}

/// What became of a shot on an update.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fate {
    /// It flies on.
    Flies,
    /// It bursts, doing this share of its damage, and goes on.
    Strikes(f32),
    /// It bursts, and is gone with its explosion.
    Bursts,
    /// It is gone with its explosion, harming nobody.
    Misses,
    /// It is gone.
    Ends,
}

impl Shot {
    pub fn bullet(&self) -> &'static Bullet {
        self.shooter.bullet
    }

    /// Where it is, on its way from its last update to the next.
    pub fn position(&self) -> Point {
        let t = (self.since * UPDATES_PER_SECOND).min(1.0);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let (a, b) = (self.before, self.at);
        (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
    }

    /// How many seconds it has been flying.
    pub fn flown(&self) -> f32 {
        self.updates as f32 * UPDATE + self.since
    }

    pub fn trail(&self) -> Option<&Trail> {
        self.trail.as_ref()
    }

    fn moved(&self, by: f32) -> Point {
        let ((x, y, z), (dx, dy, dz)) = (self.at, self.direction);
        (x + dx * by, y + dy * by, z + dz * by)
    }

    /// One update of its flight.
    fn update(&mut self, units: &[Unit], terrain: &Terrain) -> Fate {
        let bullet = self.shooter.bullet;
        let speed = bullet.speed.unwrap_or(0.0);
        self.updates += 1;
        self.left -= 1;
        self.before = self.at;
        let fate = if bullet.lobbed {
            self.fall()
        } else if let (Some(turn), Some(target)) = (bullet.turn, self.target) {
            self.chase(units, target, speed, turn)
        } else if bullet.continuous {
            // It strikes on every update of its way (0x489240), over the ground and not under
            // it, and then where it was aimed: once whole, and for as long as it lingers less.
            if self.left < -bullet.lingers {
                return Fate::Ends;
            }
            self.at = if self.left > 0 {
                self.moved(speed)
            } else {
                self.aim
            };
            self.at.1 = self.at.1.max(terrain.height_at(self.at.0, self.at.2));
            Fate::Strikes(if self.left < 0 {
                bullet.linger_share
            } else {
                1.0
            })
        } else if self.left > 0 {
            self.at = self.moved(speed);
            Fate::Flies
        } else {
            self.at = self.aim;
            Fate::Bursts
        };
        if fate == Fate::Flies && self.is_stopped(units, terrain) {
            Fate::Bursts
        } else {
            fate
        }
    }

    /// Goes after what it was fired at (0x4896e0): it turns onto it once past its homing delay,
    /// and bursts on it once it would reach it on this update. With that gone, or its time up,
    /// it goes off where it is, harming nobody.
    fn chase(&mut self, units: &[Unit], target: u32, speed: f32, turn: f32) -> Fate {
        let Some(unit) = units.iter().find(|unit| unit.alive && unit.id == target) else {
            return Fate::Misses;
        };
        self.aim = self.shooter.bullet.aim_at(unit, self.at);
        if distance(self.at, self.aim) < speed {
            self.at = self.aim;
            return Fate::Bursts;
        }
        if self.left <= 0 {
            return Fate::Misses;
        }
        if self.updates > self.shooter.bullet.homing_delay {
            let way = direction_to(self.at, self.aim);
            self.direction = turn_towards(self.direction, way, turn);
        }
        self.at = self.moved(speed);
        Fate::Flies
    }

    /// Follows its arc down to where it was lobbed (0x4893a0).
    fn fall(&mut self) -> Fate {
        let t = (self.updates as f32 / self.airborne).min(1.0);
        let along = |a: f32, b: f32| a + (b - a) * t;
        let (from, to) = (self.start, self.aim);
        self.at = (
            along(from.0, to.0),
            along(from.1, to.1) + 4.0 * self.arc * t * (1.0 - t),
            along(from.2, to.2),
        );
        self.direction = direction_to(self.before, self.at);
        if t < 1.0 { Fate::Flies } else { Fate::Bursts }
    }

    /// Whether it has flown into the ground, or into a building it was neither fired from nor
    /// at (0x489b60), which it is put halfway up; each well under the top of it. What is lobbed
    /// comes down on the ground among buildings.
    fn is_stopped(&mut self, units: &[Unit], terrain: &Terrain) -> bool {
        const UNDER: f32 = 16.0;
        let (x, y, z) = self.at;
        let ground = terrain.height_at(x, z);
        let lobbed = self.shooter.bullet.lobbed;
        let struck = units.iter().filter(|_| !lobbed).find(|unit| {
            unit.alive
                && unit.kind.is_building()
                && unit.id != self.shooter.id
                && Some(unit.id) != self.target
                && y <= ground + unit.roof() - UNDER
                && unit
                    .plot()
                    .is_some_and(|plot| plot.squares_from((x, z)) == 0)
        });
        if let Some(building) = struck {
            self.at.1 = ground + building.roof() / 2.0;
        } else if y <= ground - UNDER {
            self.at.1 = ground;
        } else {
            return false;
        }
        true
    }
}

/// One of the rules' explosions playing, as the disc's model of it: a muzzle flash, a hit, or
/// something going up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub explosion: &'static Explosion,
    pub at: Point,
    /// The way what set it off went, as a unit vector.
    pub direction: Point,
    /// Seconds since it went off.
    pub age: f32,
    /// Who set it off, whose the splat it leaves is.
    shooter: Option<Shooter>,
    /// The unit it stays over, by its id.
    over: Option<u32>,
    /// Its number, none other's in the battle.
    number: u32,
}

/// How long an explosion is kept with no model to say, in seconds: as long as most of the
/// disc's play.
const BLAST_SECONDS: f32 = 2.0;
/// How an explosion's light comes up and goes down, in updates, and how strong it gets
/// (0x4acbc0).
const LIGHT_RISES: f32 = 4.0;
const LIGHT_FALLS: f32 = 28.0;
const LIGHT_REACH: f32 = 410.0;

impl Blast {
    /// How far its light reaches now, in world units: none once it has gone out.
    pub fn light(&self) -> Option<f32> {
        let updates = self.age * UPDATES_PER_SECOND;
        let share = if updates < LIGHT_RISES {
            updates / LIGHT_RISES
        } else {
            1.0 - (updates - LIGHT_RISES) / LIGHT_FALLS
        };
        (share > 0.0).then_some(share * LIGHT_REACH)
    }
}

/// Something lying on the ground that harms whoever is on it: an inkvine catapult's poison, or
/// the Death Hand's radiation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splat {
    pub kind: &'static SplatRules,
    pub at: Point,
    shooter: Shooter,
    /// Whether it burns.
    pub lit: bool,
    /// Updates since it was laid, those of its lifespan it has left, and seconds since the last.
    age: f32,
    left: f32,
    since: f32,
    /// Its number, none other's in the battle.
    number: u32,
}

impl Splat {
    /// How much of it shows, from 0 up to 1 as it comes and down again as it goes.
    pub fn shown(&self) -> f32 {
        let age = self.age + self.since * UPDATES_PER_SECOND;
        (age.min(self.left) / self.kind.fades).clamp(0.0, 1.0)
    }

    fn is_near(&self, at: Point, reach: f32) -> bool {
        (self.at.0 - at.0).hypot(self.at.2 - at.2) <= reach
    }
}

/// How many updates a storm takes to come up and to go down again: its model's `Surface` and
/// `Sink`. It harms nobody meanwhile.
const STORM_SURFACES: u32 = 150;
const STORM_SINKS: u32 = 150;
/// How far a storm goes each update, how far its way turns, and how near the map's edge it
/// comes, as GAME.EXE has them (0x52c01a).
const STORM_SPEED: f32 = 3.0;
const STORM_TURN: f32 = 0.1;
const STORM_EDGE: f32 = 300.0;
/// A storm harms every so many updates what is on the squares this many round its own, and
/// what flies this near it (0x52c24f).
const STORM_HARMS_EVERY: u32 = 4;
const STORM_SQUARES: i32 = 5;
const STORM_REACH: f32 = 160.0;
/// How many of the rules' `StormDamage` is one more chance to be carried off; what is left
/// over is the health lost.
const STORM_CHANCE: u32 = 64;
/// Whom a storm carries off flies round it for so many updates, from the first of these
/// distances out to the second, by so much each update, turning by these degrees and up to one
/// more, and rising by this and up to as much again: GAME.EXE's own figures, which the rules
/// leave as they are (0x525e40, 0x55c5bc).
const SWEPT_UPDATES: u32 = 1100;
const SWEPT_REACH: (f32, f32) = (60.0, 180.0);
const SWEPT_OUT: f32 = 2.0;
const SWEPT_TURN: f32 = 4.1;
const SWEPT_RISE: f32 = 2.0;

/// A sandstorm wandering over the land, harming what it goes over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tornado {
    pub at: Point,
    /// The way it goes, along x and z.
    way: (f32, f32),
    /// Updates since it came up, and until it is gone.
    age: u32,
    left: u32,
}

impl Tornado {
    /// How many seconds it has been about.
    pub fn age(&self) -> f32 {
        self.age as f32 * UPDATE
    }

    /// How many seconds it has left.
    pub fn left(&self) -> f32 {
        self.left as f32 * UPDATE
    }

    /// Comes up somewhere past the map's middle, for a while by chance (0x544354).
    fn rise(terrain: &Terrain, random: &mut u32) -> Self {
        let (right, bottom) = terrain.extent();
        let mut along = |extent: f32| {
            let squares = (extent / CELL_SIDE) as u32;
            let further = below(random, (squares as f32 * 0.4) as u32);
            (squares / 2 + further) as f32 * CELL_SIDE
        };
        let (x, z) = (along(right), along(bottom));
        let life = general("StormMinLife") as u32 + below(random, general("StormMaxLife") as u32);
        Tornado {
            at: (x, terrain.height_at(x, z), z),
            way: (1.0, 1.0),
            age: 0,
            left: life + STORM_SINKS,
        }
    }

    /// Whether it goes about and harms, neither coming up nor going down.
    fn whirls(&self) -> bool {
        self.age > STORM_SURFACES && self.left > STORM_SINKS
    }

    /// Goes on for an update, its way turning by chance, but back from the map's edge.
    fn wander(&mut self, terrain: &Terrain, random: &mut u32) {
        let (right, bottom) = terrain.extent();
        let turn = next_random(random) * TAU;
        let along = |at: f32, way: f32, turn: f32, extent: f32| {
            let at = at + way * STORM_SPEED;
            if at < STORM_EDGE {
                (STORM_EDGE, 1.0)
            } else if at > extent - STORM_EDGE {
                (extent - STORM_EDGE, -1.0)
            } else {
                (at, way + turn * STORM_TURN)
            }
        };
        let (x, east) = along(self.at.0, self.way.0, turn.cos(), right);
        let (z, south) = along(self.at.2, self.way.1, turn.sin(), bottom);
        let length = east.hypot(south).max(f32::EPSILON);
        self.way = (east / length, south / length);
        self.at = (x, terrain.height_at(x, z), z);
    }

    /// Whether it harms this unit now.
    fn reaches(&self, unit: &Unit) -> bool {
        let square = |along: f32| (along / CELL_SIDE).floor() as i32;
        let near = |(u, v): (i32, i32)| {
            (u - square(self.at.0)).abs() <= STORM_SQUARES
                && (v - square(self.at.2)).abs() <= STORM_SQUARES
        };
        if unit.kind.flies() {
            (unit.x - self.at.0).hypot(unit.z - self.at.2) < STORM_REACH
        } else if unit.kind.is_building() {
            unit.blocking_squares().any(near)
        } else {
            near((square(unit.x), square(unit.z)))
        }
    }

    /// Harms what is near it: some it carries off instead, by a chance out of the rules'
    /// `StormKillChance`, and returns them.
    fn harm(&self, units: &mut [Unit], random: &mut u32) -> Vec<Swept> {
        let mut swept = Vec::new();
        for unit in units.iter_mut().filter(|u| u.alive && self.reaches(u)) {
            let damage = unit.role.storm_damage(unit.house);
            let chance = if unit.kind.flies() {
                0
            } else {
                damage / STORM_CHANCE
            };
            if chance > 0 && xorshift(random) & (general("StormKillChance") as u32) < chance {
                swept.push(Swept {
                    unit: *unit,
                    left: SWEPT_UPDATES,
                });
                unit.health = 0.0;
                unit.wound = Wound::Eaten;
            } else {
                unit.health -= (damage % STORM_CHANCE) as f32;
            }
            if unit.health <= 0.0 {
                unit.alive = false;
                unit.selected = false;
            }
        }
        swept
    }
}

/// A number by chance less than this one, or 0.
fn below(random: &mut u32, most: u32) -> u32 {
    (xorshift(random) & 0xFFFF) % most.max(1)
}

/// How many updates until the next storm comes up.
fn storm_wait(random: &mut u32) -> u32 {
    general("StormMinWait") as u32 + below(random, general("StormMaxWait") as u32)
}

/// Somebody a storm has carried off, lost already, whirling round it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swept {
    pub unit: Unit,
    /// Updates until it is gone.
    left: u32,
}

impl Swept {
    /// Whirls on for an update round a storm here.
    fn whirl(&mut self, (x, _, z): Point, random: &mut u32) {
        self.left -= 1;
        let (nearest, farthest) = SWEPT_REACH;
        let since = 1.0 - self.left as f32 / SWEPT_UPDATES as f32;
        let out = (self.unit.x - x, self.unit.z - z);
        let distance = out.0.hypot(out.1);
        let wanted = nearest + (farthest - nearest) * since;
        let distance = distance + (wanted - distance).clamp(-SWEPT_OUT, SWEPT_OUT);
        let turn = (SWEPT_TURN + next_random(random)).to_radians();
        let (sin, cos) = (out.1.atan2(out.0) + turn).sin_cos();
        (self.unit.x, self.unit.z) = (x + cos * distance, z + sin * distance);
        self.unit.y += SWEPT_RISE * (1.0 + next_random(random));
        self.unit.heading += turn;
    }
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
#[derive(Clone, Debug, PartialEq)]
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
    trail: Option<Trail>,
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

    pub fn trail(&self) -> Option<&Trail> {
        self.trail.as_ref()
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
        if let Some(trail) = &mut self.trail {
            trail.grow(self.at, direction_to(self.before, self.at));
        }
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
/// what is going up, or the rules' effect on a unit badly hurt or on one in a superweapon's
/// power, by its id; or a shot's, an explosion's or a splat's, by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Giver {
    Unit(u32),
    Body(u32),
    Site(u32),
    Burning(u32),
    Stricken(u32),
    Shot(u32),
    Blast(u32),
    Splat(u32),
}

/// A unit's model as it is at a time of the battle, a dead soldier's as far into his death as
/// he has got, one of the rules' effects on a unit at a time of the battle, or that of a shot,
/// an explosion or a splat as far as it has got.
#[derive(Clone, Copy, Debug)]
pub enum Posing<'a> {
    Unit(&'a Unit, f32),
    Body(&'a Body),
    Effect(&'a Unit, &'static Explosion, f32),
    Shot(&'a Shot),
    Blast(&'a Blast),
    Splat(&'a Splat),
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
    /// Whether a building going up plays its own construction model.
    pub plays_construction: fn(&Unit) -> bool,
    /// How long the model of an explosion plays, in seconds.
    pub explosion_seconds: fn(&Explosion) -> f32,
}

static MODEL_PARTICLES: std::sync::OnceLock<ModelParticles> = std::sync::OnceLock::new();

/// Has the models give off their particle systems' particles, once they are there to say.
pub fn give_off_particles_with(particles: ModelParticles) {
    let _ = MODEL_PARTICLES.set(particles);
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
    /// The Atreides palace's `ATPalaceBeam` as the hawk leaves.
    HawkBeam,
    /// The Ordos palace's `ORPalaceLightning` as the lightning leaves.
    PalaceLightning,
}

impl Show {
    /// How long it plays, in seconds.
    fn seconds(self) -> f32 {
        match self {
            Show::DeathHandAway => 0.0,
            Show::HawkBeam | Show::PalaceLightning => PALACE_SHOW_SECONDS,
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
    /// The guns being fired, and the bullets in flight.
    volleys: Vec<Volley>,
    pub shots: Vec<Shot>,
    /// How many shots, explosions and splats there have been, which numbers them.
    numbered: u32,
    /// Explosions playing, those begun since they were last taken, to be heard, and what lies
    /// on the ground.
    pub blasts: Vec<Blast>,
    blasts_heard: Vec<Blast>,
    pub splats: Vec<Splat>,
    /// How scorched each square is, by how far along it is and how far down, up to 255: those
    /// not at all are left out.
    pub craters: HashMap<(i32, i32), u8>,
    /// The trails of what has gone, dying away.
    pub trails: Vec<Trail>,
    /// The sandstorm there is, and whom it has carried off.
    pub tornado: Option<Tornado>,
    pub swept: Vec<Swept>,
    /// How many updates until the next one comes up, if any does in this battle.
    tornado_wait: Option<u32>,
    /// Where storms get their chances from, apart from the explosions' scatter.
    tornado_random: u32,
    /// How long since the last update of theirs.
    tornado_since: f32,
    pub bodies: Vec<Body>,
    pub debris: Vec<DebrisPiece>,
    /// Where the next explosion's scatter comes from.
    random: u32,
    /// The palaces' superweapons on their way, and the sights they show.
    pub launches: Vec<Launch>,
    pub spectacles: Vec<Spectacle>,
    /// The sights begun since they were last taken, to be heard.
    shows_heard: Vec<Spectacle>,
    /// Buildings, towers and machines destroyed, falling apart.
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

/// The rules' explosion a unit goes up in: its own, else a plain `Explosion`.
pub fn explosion_of(unit: &Unit) -> Option<&'static Explosion> {
    let own = unit.role.explosion(unit.house);
    own.or_else(|| Explosion::named("Explosion"))
}

impl Combat {
    /// What its chances come from, never 0, from which none would.
    fn random(&mut self) -> &mut u32 {
        self.random |= 1;
        &mut self.random
    }

    /// The number of the next thing of its own there is.
    fn number(&mut self) -> u32 {
        self.numbered += 1;
        self.numbered
    }

    /// One of the rules' explosions goes off at a point, set off by what came this way, and
    /// scorches the square under it by up to its `DamageToTile` (0x4ac850).
    fn explode(
        &mut self,
        explosion: &'static Explosion,
        at: Point,
        direction: Point,
        shooter: Option<Shooter>,
    ) {
        if explosion.scorch > 0.0 {
            let square = [at.0, at.2].map(|along| (along / CELL_SIDE).floor() as i32);
            let more = next_random(self.random()) * explosion.scorch;
            let crater = self.craters.entry(square.into()).or_default();
            *crater = crater.saturating_add(more as u8);
        }
        let blast = Blast {
            explosion,
            at,
            direction,
            age: 0.0,
            shooter,
            over: None,
            number: self.number(),
        };
        self.blasts.push(blast);
        self.blasts_heard.push(blast);
    }

    /// The rules' explosion of this name goes off at a point.
    pub fn show_explosion(&mut self, name: &str, at: Point) {
        if let Some(explosion) = Explosion::named(name) {
            self.explode(explosion, at, (1.0, 0.0, 0.0), None);
        }
    }

    /// Shows that a unit reached a level: an explosion that stays over it as long as it plays.
    pub fn show_promotion(&mut self, unit: &Unit) {
        if let Some(explosion) = Explosion::named("VetLevelFX") {
            self.explode(explosion, above(unit), (1.0, 0.0, 0.0), None);
            if let Some(blast) = self.blasts.last_mut() {
                blast.over = Some(unit.id);
            }
        }
    }

    /// A Death Hand's radiation, laid at a point by this unit.
    #[cfg(test)]
    pub fn show_splat(&mut self, unit: &Unit, at: Point) {
        let bullet = Superweapon::HkDeathHand.bullet().expect("in the rules");
        let splat = DEATH_HAND_SPLAT.expect("in the rules");
        self.lay_splat(splat, at, Shooter::of(unit, bullet));
    }

    /// What died goes up in its rules' explosion, unless that is its last bullet's, which has
    /// burst already.
    fn go_up(&mut self, unit: &Unit) {
        if unit.role.arms(unit.house).last.is_none() {
            self.blow_up(unit);
        }
    }

    /// Something goes up where it is in its rules' explosion.
    pub fn blow_up(&mut self, unit: &Unit) {
        if let Some(explosion) = explosion_of(unit) {
            let at = (unit.x, unit.y + unit.altitude, unit.z);
            self.explode(explosion, at, (1.0, 0.0, 0.0), None);
        }
    }

    /// The explosions begun since this was last asked, to be heard.
    pub fn take_blasts_heard(&mut self) -> Vec<Blast> {
        std::mem::take(&mut self.blasts_heard)
    }

    /// Lets this unit be heard as it is.
    pub fn hear(&mut self, unit: &Unit, made: Made) {
        self.noises.push(Noise { unit: *unit, made });
    }

    /// A building, a tower or a machine is destroyed, in the air or on the ground: it goes up
    /// in its rules' explosion, and its model falls apart where it was.
    pub fn fall_apart(&mut self, unit: &Unit) {
        self.go_up(unit);
        self.hear(
            unit,
            Made::Died {
                wound: unit.wound,
                second: false,
            },
        );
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
        for _ in 0..DEBRIS_THROWN {
            let trail = Smoke::of(debris).map(|smoke| Trail::new(smoke, &mut random));
            let mut whole = |below: u32| (next_random(&mut random) * below as f32) as u32;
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
                trail,
            });
        }
        self.random = random;
    }

    /// Leaves a dead soldier's body, to die as it was last hurt. It lies where it fell until it
    /// is gone.
    pub fn drop_body(&mut self, unit: &Unit) {
        let mut random = self.random | 1;
        let second = next_random(&mut random) < 0.5;
        self.random = random;
        if self.bodies.len() >= BODIES_AT_MOST {
            self.bodies.remove(0);
        }
        self.bodies.push(Body {
            unit: *unit,
            wound: unit.wound,
            second,
            age: 0.0,
        });
        let wound = unit.wound;
        self.hear(unit, Made::Died { wound, second });
        if unit.role.explosion(unit.house).is_some() {
            self.go_up(unit);
        }
    }

    /// Fires a palace's superweapon at a point on the ground: the palace opens for it, and it
    /// goes from where its model has it leave, or else from the top of the palace.
    pub fn launch_superweapon(&mut self, weapon: Superweapon, palace: &Unit, to: Point) {
        let Some(bullet) = weapon.bullet() else {
            return;
        };
        let shooter = Shooter::of(palace, bullet);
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

    /// What a palace's superweapon does where it lands: its bullet bursts there, in its
    /// explosion. The Death Hand's leaves its radiation too; the hawk has the side's enemies
    /// under it, up to what flies there, flee, and the lightning has them turn on their own.
    fn land(&mut self, launch: &Launch, units: &mut [Unit], teams: &Relations) {
        self.burst(units, launch.to, launch.shooter, 1.0, teams);
        self.show_burst(launch.to, (1.0, 0.0, 0.0), launch.shooter);
        if launch.weapon == Superweapon::HkDeathHand
            && let Some(splat) = *DEATH_HAND_SPLAT
        {
            self.lay_splat(splat, launch.to, launch.shooter);
        }
    }

    /// Advances everything by `dt` seconds. Units killed are left marked as not alive.
    pub fn advance(&mut self, units: &mut [Unit], teams: &Relations, terrain: &Terrain, dt: f32) {
        let (steps, step_seconds) = substeps(dt);
        for _ in 0..steps {
            self.step(units, teams, terrain, step_seconds);
        }
        self.bodies.retain_mut(|body| {
            body.age += dt;
            body.age < BODY_SECONDS
        });
        self.ruins.retain_mut(|ruin| {
            ruin.age += dt;
            ruin.age < RUIN_SECONDS
        });
        let trails = &mut self.trails;
        self.debris.retain_mut(|piece| {
            piece.since += dt;
            while piece.since >= UPDATE {
                piece.since -= UPDATE;
                if !piece.update(terrain) {
                    trails.extend(piece.trail.take());
                    return false;
                }
            }
            true
        });
        self.fade_blasts(dt);
        for blast in &mut self.blasts {
            if let Some(unit) = blast.over.and_then(|id| units.iter().find(|u| u.id == id)) {
                blast.at = above(unit);
            }
        }
    }

    /// Plays the explosions on, and lets go of those over, each leaving its splat.
    fn fade_blasts(&mut self, dt: f32) {
        let lasts = MODEL_PARTICLES.get().map(|models| models.explosion_seconds);
        let (playing, over): (Vec<Blast>, Vec<Blast>) = self
            .blasts
            .iter()
            .map(|blast| Blast {
                age: blast.age + dt,
                ..*blast
            })
            .partition(|blast| {
                blast.age < lasts.map_or(BLAST_SECONDS, |lasts| lasts(blast.explosion))
            });
        self.blasts = playing;
        for blast in over {
            let splat = blast.explosion.leaves.and_then(SplatRules::named);
            if let (Some(splat), Some(shooter)) = (splat, blast.shooter) {
                self.lay_splat(splat, blast.at, shooter);
            }
        }
    }

    /// Lays a splat on the ground, in place of one of its kind lying about there already, and
    /// alight if one there is.
    fn lay_splat(&mut self, kind: &'static SplatRules, at: Point, shooter: Shooter) {
        let near = |splat: &Splat| splat.kind == kind && splat.is_near(at, SPLAT_REPLACES);
        let lit = self.splats.iter().any(|splat| near(splat) && splat.lit);
        self.splats.retain(|splat| !near(splat));
        let number = self.number();
        self.splats.push(Splat {
            kind,
            at,
            shooter,
            lit,
            age: 0.0,
            left: kind.updates,
            since: 0.0,
            number,
        });
    }

    /// What lies on the ground harms whoever is on it, on every update until its time is up.
    fn spread_splats(&mut self, units: &mut [Unit], teams: &Relations, dt: f32) {
        for index in 0..self.splats.len() {
            self.splats[index].since += dt;
            while self.splats[index].since >= UPDATE {
                let splat = &mut self.splats[index];
                splat.since -= UPDATE;
                splat.age += 1.0;
                splat.left -= if splat.lit {
                    1.0 + splat.kind.burns
                } else {
                    1.0
                };
                let gives = if splat.lit {
                    splat.kind.flame
                } else {
                    splat.kind.bullet
                };
                if let Some(bullet) = gives {
                    let shooter = Shooter {
                        bullet,
                        ..splat.shooter
                    };
                    let at = splat.at;
                    self.burst(units, at, shooter, 1.0, teams);
                }
            }
        }
        self.splats.retain(|splat| splat.left > 0.0);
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
        let shots: BTreeMap<u32, &Shot> = numbered(&self.shots, |shot| shot.number);
        let blasts: BTreeMap<u32, &Blast> = numbered(&self.blasts, |blast| blast.number);
        let splats: BTreeMap<u32, &Splat> = numbered(&self.splats, |splat| splat.number);
        let effect = |id: u32, of: fn(&Unit) -> Option<&'static Explosion>| {
            let unit = *units.get(&id)?;
            Some(Posing::Effect(unit, of(unit)?, now))
        };
        let posing = |giver: Giver| match giver {
            Giver::Unit(id) => units.get(&id).map(|&unit| Posing::Unit(unit, now)),
            Giver::Body(id) => bodies.get(&id).map(|&body| Posing::Body(body)),
            Giver::Burning(id) => effect(id, Unit::damage_effect),
            Giver::Stricken(id) => effect(id, Unit::stricken_effect),
            Giver::Shot(number) => shots.get(&number).map(|&shot| Posing::Shot(shot)),
            Giver::Blast(number) => blasts.get(&number).map(|&blast| Posing::Blast(blast)),
            Giver::Splat(number) => splats.get(&number).map(|&splat| Posing::Splat(splat)),
            Giver::Site(id) => sites
                .get(&id)
                .filter(|unit| (models.plays_construction)(unit))
                .map(|&unit| Posing::Unit(unit, now)),
        };
        let givers = units
            .keys()
            .flat_map(|&id| [Giver::Unit(id), Giver::Burning(id), Giver::Stricken(id)])
            .chain(bodies.keys().map(|&id| Giver::Body(id)))
            .chain(sites.keys().map(|&id| Giver::Site(id)))
            .chain(shots.keys().map(|&number| Giver::Shot(number)))
            .chain(blasts.keys().map(|&number| Giver::Blast(number)))
            .chain(splats.keys().map(|&number| Giver::Splat(number)));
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

    /// Has sandstorms come in this battle, by chances from this seed.
    pub fn expect_storms(&mut self, seed: u32) {
        self.tornado_random = seed | 1;
        self.tornado_wait = Some(storm_wait(&mut self.tornado_random));
    }

    /// Has the sandstorm that is due come up, wander, harm what it goes over and go down
    /// again, one at a time, as GAME.EXE does (0x5442b0, 0x52bed0).
    pub fn storm(&mut self, units: &mut [Unit], terrain: &Terrain, dt: f32) {
        self.tornado_since += dt;
        while self.tornado_since >= UPDATE {
            self.tornado_since -= UPDATE;
            self.storm_on(units, terrain);
        }
    }

    /// One update of the sandstorm.
    fn storm_on(&mut self, units: &mut [Unit], terrain: &Terrain) {
        let Some(wait) = &mut self.tornado_wait else {
            return;
        };
        let random = &mut self.tornado_random;
        // While one goes about the next is not waited for yet.
        if self.tornado.is_none_or(|t| t.left <= STORM_SINKS) {
            *wait = wait.saturating_sub(1);
        }
        match &mut self.tornado {
            Some(tornado) => {
                tornado.age += 1;
                tornado.left -= 1;
                if tornado.left == STORM_SINKS {
                    *wait = storm_wait(random);
                }
                if tornado.whirls() {
                    tornado.wander(terrain, random);
                    if tornado.age % STORM_HARMS_EVERY == 0 {
                        self.swept.extend(tornado.harm(units, random));
                    }
                }
                for swept in &mut self.swept {
                    swept.whirl(tornado.at, random);
                }
                self.swept.retain(|swept| swept.left > 0);
                if tornado.left == 0 {
                    self.tornado = None;
                    self.swept.clear();
                }
            }
            None if *wait == 0 => self.tornado = Some(Tornado::rise(terrain, random)),
            None => {}
        }
    }

    fn step(&mut self, units: &mut [Unit], teams: &Relations, terrain: &Terrain, dt: f32) {
        self.fire(units, teams, terrain, dt);
        self.fire_second_guns(units, teams, terrain, dt);
        self.play_volleys(units, teams, dt);
        self.set_off_bombs(units, teams);
        self.burst_or_adps(units, teams);
        self.fly_shots(units, teams, terrain, dt);
        self.fly_launches(units, teams, dt);
        self.spread_splats(units, teams, dt);
        fade_up(&mut self.spectacles, dt);
        self.trails.retain_mut(|trail| {
            trail.since += dt;
            while trail.since >= UPDATE {
                trail.since -= UPDATE;
                trail.points.pop_front();
            }
            trail.points.len() > 1
        });
        heal_veterans(units, dt);
    }

    fn fire(&mut self, units: &mut [Unit], teams: &Relations, terrain: &Terrain, dt: f32) {
        for i in 0..units.len() {
            if !units[i].alive {
                continue;
            }
            units[i].cooldown -= dt;
            units[i].fired += dt;
            if units[i].weapon == WeaponKind::Repair {
                mend(units, i, dt);
                continue;
            }
            if !units[i].has_rockets() || !may_fire(&units[i]) || units[i].breaks_off() {
                continue;
            }
            let ready = units[i].cooldown <= RELOAD_SLACK
                && !self.is_firing(&units[i], false)
                && (!units[i].is_moving() || firing_run(&units[i], false).on_the_move);
            let must_aim = must_turn_to_fire(&units[i])
                && (!units[i].is_moving() || ready || swinging_gun(&units[i]).is_some());
            if !must_aim && !ready {
                continue;
            }
            let aim = choose_aim(units, i, teams, terrain);
            let aimed = !must_aim || turn_to_aim(units, i, aim, dt, self.random());
            if !ready {
                continue;
            }
            let Some(aim) = aim else {
                units[i].cooldown = RETARGET_SECONDS;
                continue;
            };
            if !aimed {
                continue;
            }
            if let Some(gun) = gun_in_hand(&units[i], false)
                && (sweep(&units[i]) == (0.0, 0.0) || gun.bears(turn_to(&units[i], aim.at(units))))
            {
                units[i].cooldown = gun.reload;
                self.open_fire(units, i, false, aim);
                if units[i].role == Role::HkGunship {
                    let right = next_random(self.random()) < 0.5;
                    units[i].loop_off(if right { 1.0 } else { -1.0 });
                }
            }
        }
    }

    /// A second gun fires besides the first, at what it finds itself, and reloads apart from it:
    /// a Devastator's launcher, which turns all the way round, on the move too, and the left one
    /// of the pairs that swing out from ahead to their own sides.
    fn fire_second_guns(
        &mut self,
        units: &mut [Unit],
        teams: &Relations,
        terrain: &Terrain,
        dt: f32,
    ) {
        for i in 0..units.len() {
            if !units[i].alive {
                continue;
            }
            let Some(gun) = gun_in_hand(&units[i], true) else {
                continue;
            };
            units[i].rocket_reload -= dt;
            if units[i].rocket_reload > RELOAD_SLACK
                || self.is_firing(&units[i], true)
                || units[i].deployed
                || !may_fire(&units[i])
                || (units[i].is_moving() && !firing_run(&units[i], true).on_the_move)
            {
                continue;
            }
            let place = choose_place(&units[i], terrain).filter(|_| gun.bullet.reaches_height(0.0));
            let aim = match place {
                Some(place) => Aim::Place(place),
                None => match choose_target(units, i, teams, Some(gun)) {
                    Some(target) => Aim::Unit(target),
                    None => continue,
                },
            };
            if gun.bears(turn_to(&units[i], aim.at(units))) {
                units[i].rocket_reload = gun.reload;
                self.open_fire(units, i, true, aim);
            }
        }
    }

    /// Whether a unit's model still plays its last firing of a gun.
    fn is_firing(&self, unit: &Unit, second: bool) -> bool {
        self.volleys
            .iter()
            .any(|volley| volley.unit == unit.id && volley.second == second)
    }

    /// A unit's gun starts to fire at its aim: its model plays its run of firing, which lets
    /// its bullets go.
    fn open_fire(&mut self, units: &mut [Unit], i: usize, second: bool, aim: Aim) {
        if !second {
            units[i].fired = 0.0;
        }
        self.hear(&units[i], Made::Fired { second });
        let run = firing_run(&units[i], second);
        self.volleys.push(Volley {
            unit: units[i].id,
            second,
            target: match aim {
                Aim::Unit(t) => Some(units[t].id),
                Aim::Place(_) => None,
            },
            place: aim.at(units),
            shots: run
                .shots
                .iter()
                .map(|&(frame, end)| (frame as f32 * UPDATE, end))
                .collect(),
            since: 0.0,
            lasts: run.frames as f32 * UPDATE,
            on_the_move: run.on_the_move,
        });
    }

    /// Plays the firing of each gun on, letting its bullets go as it comes to them for as long
    /// as what it was aimed at is there. Setting off ends it for one that fires only standing;
    /// and firing gives an invisible unit away, for a while after it too.
    fn play_volleys(&mut self, units: &mut [Unit], teams: &Relations, dt: f32) {
        for mut volley in std::mem::take(&mut self.volleys) {
            let Some(i) = units
                .iter()
                .position(|unit| unit.id == volley.unit && unit.alive && may_fire(unit))
            else {
                continue;
            };
            if !volley.on_the_move && units[i].is_moving() {
                units[i].fired = f32::INFINITY;
                continue;
            }
            units[i].show_itself();
            while let Some(&(at, end)) = volley.shots.front()
                && at <= volley.since + RELOAD_SLACK
            {
                volley.shots.pop_front();
                self.let_go(units, i, &volley, end, teams);
            }
            volley.since += dt;
            if volley.since + RELOAD_SLACK < volley.lasts || !volley.shots.is_empty() {
                self.volleys.push(volley);
            }
        }
    }

    /// Lets one bullet of a volley go, out of one of the unit's weapon ends, with its gun's
    /// muzzle flash.
    fn let_go(
        &mut self,
        units: &mut [Unit],
        i: usize,
        volley: &Volley,
        end: usize,
        teams: &Relations,
    ) {
        let Some(gun) = gun_in_hand(&units[i], volley.second).filter(|_| units[i].has_rockets())
        else {
            return;
        };
        let from = units[i].muzzle(end);
        let aim = match volley.target {
            None => volley.place,
            Some(id) => match units.iter().find(|unit| unit.alive && unit.id == id) {
                Some(target) => gun.bullet.aim_at(target, from),
                None => return,
            },
        };
        // What is lobbed out of its reach is not fired at all.
        let flat = (aim.0 - from.0).hypot(aim.2 - from.2);
        let flight = gun.lob().map(|lob| lob.flight(flat, aim.1 - from.1));
        if flight == Some(None) {
            return;
        }
        if units[i].role.rocket_load().is_some() {
            units[i].rockets_fired += 1;
        }
        let shooter = Shooter::of(&units[i], gun.bullet);
        let direction = direction_to(from, aim);
        if let Some(flash) = gun.flash {
            self.explode(flash, from, direction, None);
        }
        if let Some((airborne, arc)) = flight.flatten() {
            self.lob(shooter, volley.target, from, aim, (airborne, arc));
        } else if gun.bullet.speed.is_some() {
            let range = units[i].range();
            self.launch(shooter, volley.target, (from, direction), aim, range);
        } else {
            // It strikes at once, a laser with a trail straight there.
            if let Some(smoke) = gun.bullet.smoke {
                let mut trail = Trail::new(smoke, self.random());
                trail.grow(from, direction);
                trail.grow(aim, direction);
                self.trails.push(trail);
            }
            self.burst(units, aim, shooter, 1.0, teams);
            self.show_burst(aim, direction, shooter);
        }
    }

    /// Sends a bullet that flies on its way: to its aim, or for one that is `Continuous`, as far
    /// as it ranges; and to chase its target for twice as long as straight there would take it,
    /// if it is `Homing` (0x594c20).
    fn launch(
        &mut self,
        shooter: Shooter,
        target: Option<u32>,
        (from, direction): (Point, Point),
        aim: Point,
        range: f32,
    ) {
        let bullet = shooter.bullet;
        let goes = if bullet.continuous {
            range
        } else if bullet.turn.is_some() && target.is_some() {
            2.0 * distance(from, aim)
        } else {
            distance(from, aim)
        };
        let left = (goes / bullet.speed.unwrap_or(1.0)) as i32 + 1;
        let trail = bullet.smoke.map(|smoke| Trail::new(smoke, self.random()));
        let number = self.number();
        self.shots.push(Shot {
            shooter,
            target,
            aim,
            start: from,
            at: from,
            before: from,
            direction,
            left,
            airborne: 0.0,
            arc: 0.0,
            updates: 0,
            since: 0.0,
            trail,
            number,
        });
    }

    /// Sends a bullet on an arc this high, to come down after so many seconds.
    fn lob(
        &mut self,
        shooter: Shooter,
        target: Option<u32>,
        from: Point,
        aim: Point,
        (seconds, arc): (f32, f32),
    ) {
        self.launch(shooter, target, (from, direction_to(from, aim)), aim, 0.0);
        if let Some(shot) = self.shots.last_mut() {
            (shot.airborne, shot.arc) = (seconds * UPDATES_PER_SECOND, arc);
        }
    }

    /// Everything deployed that is a bomb sets off its `Resource`, and itself: a Devastator the
    /// Death Hand's bomb, a saboteur its own, and an Ixian infiltrator, once its fuse has burnt
    /// down, a saboteur's (0x56c224), finding the stealthy about it.
    fn set_off_bombs(&mut self, units: &mut [Unit], teams: &Relations) {
        for i in 0..units.len() {
            let ready = match units[i].role {
                Role::HkDevastator | Role::OrSaboteur => true,
                Role::IxInfiltrator => units[i].fired + RELOAD_SLACK >= *FUSE_SECONDS,
                _ => false,
            };
            if !(units[i].alive && units[i].deployed && ready) {
                continue;
            }
            hurt(&mut units[i], f32::INFINITY);
            if let Some(bomb) = units[i].role.arms(units[i].house).bomb {
                self.set_off(units, i, bomb, teams);
            }
            if units[i].role == Role::IxInfiltrator {
                find_the_stealthy(units, i);
            }
        }
    }

    /// Whatever dies whose rules' `ExplosionType` is a bullet has that burst where it was,
    /// friend and foe alike: a barrel, setting off those next to it in turn, a saboteur and an
    /// infiltrator. To be called before the dead are cleared away, once for each.
    pub fn set_off_the_dying(&mut self, units: &mut [Unit], teams: &Relations) {
        let last = |unit: &Unit| {
            let bomb = unit.role.arms(unit.house).last;
            bomb.filter(|_| !unit.alive && !unit.is_replica() && unit.wound != Wound::Eaten)
        };
        let mut blown = vec![false; units.len()];
        while let Some((i, bomb)) = (0..units.len())
            .filter(|&i| !blown[i])
            .find_map(|i| Some((i, last(&units[i])?)))
        {
            blown[i] = true;
            self.set_off(units, i, bomb, teams);
        }
    }

    /// A bomb a unit carries bursts where it is, in its explosion.
    fn set_off(&mut self, units: &mut [Unit], i: usize, bomb: &'static Bullet, teams: &Relations) {
        let at = (units[i].x, units[i].y + units[i].altitude, units[i].z);
        let shooter = Shooter::of(&units[i], bomb);
        self.burst(units, at, shooter, 1.0, teams);
        self.show_burst(at, (1.0, 0.0, 0.0), shooter);
    }

    /// An anti-aircraft mine bursts once the enemy aircraft nearest it, along the ground, is near
    /// (0x565920): any while it waits, and only the one it is after if it was told to attack; on
    /// its way elsewhere it does not. Its rockets set off level, evenly all the way round, and
    /// then all turn to chase that one.
    fn burst_or_adps(&mut self, units: &mut [Unit], teams: &Relations) {
        /// How far out from it its rockets set off.
        const OUT: f32 = 32.0;
        for i in 0..units.len() {
            let mine = units[i];
            if !(mine.alive && mine.role == Role::OrAdp) {
                continue;
            }
            let away = |u: &Unit| (u.x - mine.x).hypot(u.z - mine.z);
            let nearest = units
                .iter()
                .filter(|u| {
                    u.alive
                        && u.kind.flies()
                        && !u.is_grounded()
                        && are_enemies(teams, mine.owner, u.owner)
                        && !u.hidden_from(mine.owner, teams)
                        && away(u) <= *OR_ADP_TRIGGER
                })
                .min_by(|a, b| away(a).total_cmp(&away(b)));
            let intruder = nearest.filter(|u| match mine.target {
                Some(Target::Unit(id) | Target::Forced(id)) => u.id == id,
                _ => !mine.is_moving(),
            });
            let (Some(intruder), Some(bullet)) = (intruder, mine.role.arms(mine.house).bomb) else {
                continue;
            };
            let aim = bullet.aim_at(intruder, (mine.x, mine.y + mine.altitude, mine.z));
            for n in 0..*OR_ADP_ROCKETS {
                let (sin, cos) = (n as f32 / *OR_ADP_ROCKETS as f32 * TAU).sin_cos();
                let from = (
                    mine.x + sin * OUT,
                    mine.y + mine.altitude,
                    mine.z + cos * OUT,
                );
                let shooter = Shooter::of(&mine, bullet);
                self.launch(
                    shooter,
                    Some(intruder.id),
                    (from, (sin, 0.0, cos)),
                    aim,
                    0.0,
                );
            }
            // Gone in the burst, in pieces.
            hurt(&mut units[i], mine.health + mine.max_health());
        }
    }

    /// An Eye in the Sky lets its heavy bombs go (0x5683d0): each leaves it level, one every
    /// tenth of the way round, at a speed by chance up to its own, and falls onto the ground.
    pub fn drop_bombs(&mut self, eye: &Unit, terrain: &Terrain) {
        let Some(bomb) = eye.role.arms(eye.house).bomb else {
            return;
        };
        let from = (eye.x, eye.y + eye.altitude, eye.z);
        let fastest = bomb.speed.unwrap_or(1.0);
        for n in 0..EYE_BOMBS {
            let (sin, cos) = (n as f32 / EYE_BOMBS as f32 * TAU).sin_cos();
            let speed = 1.0 + next_random(self.random()) * (fastest - 1.0);
            // Its height goes down with the square of the time, to the ground where it lands.
            let falls = |drop: f32| (2.0 * drop.max(0.0) / *BULLET_GRAVITY).sqrt();
            let lands = |updates: f32| {
                let out = speed * updates;
                let (x, z) = (from.0 + sin * out, from.2 + cos * out);
                (x, terrain.height_at(x, z), z)
            };
            let mut updates = falls(eye.altitude);
            for _ in 0..3 {
                updates = falls(from.1 - lands(updates).1);
            }
            let landing = lands(updates);
            let flight = (updates * UPDATE, (from.1 - landing.1) / 4.0);
            self.lob(Shooter::of(eye, bomb), None, from, landing, flight);
        }
    }

    /// Flies what is in the air on by as many updates as have gone by.
    fn fly_shots(&mut self, units: &mut [Unit], teams: &Relations, terrain: &Terrain, dt: f32) {
        for mut shot in std::mem::take(&mut self.shots) {
            shot.since += dt;
            let mut flies = true;
            while flies && shot.since >= UPDATE {
                shot.since -= UPDATE;
                flies = self.fly(&mut shot, units, teams, terrain);
            }
            if flies {
                self.shots.push(shot);
            } else {
                self.trails.extend(shot.trail);
            }
        }
    }

    /// Flies a shot on by an update, and has it do what it does there. Whether it goes on.
    fn fly(
        &mut self,
        shot: &mut Shot,
        units: &mut [Unit],
        teams: &Relations,
        terrain: &Terrain,
    ) -> bool {
        let fate = shot.update(units, terrain);
        if let Some(trail) = &mut shot.trail {
            trail.grow(shot.at, shot.direction);
        }
        match fate {
            Fate::Flies => {}
            Fate::Strikes(share) => self.burst(units, shot.at, shot.shooter, share, teams),
            Fate::Bursts => {
                self.burst(units, shot.at, shot.shooter, 1.0, teams);
                self.show_burst(shot.at, shot.direction, shot.shooter);
            }
            Fate::Misses => self.show_burst(shot.at, shot.direction, shot.shooter),
            Fate::Ends => {}
        }
        matches!(fate, Fate::Flies | Fate::Strikes(_))
    }

    /// Shows a bullet's explosion where it burst, having come this way, if it has one.
    fn show_burst(&mut self, at: Point, direction: Point, shooter: Shooter) {
        if let Some(explosion) = shooter.bullet.explosion {
            self.explode(explosion, at, direction, Some(shooter));
        }
    }

    /// A bullet bursts, doing this share of its damage: it sets alight the splats it reaches,
    /// and strikes everyone it takes in but the one who fired it (0x4886e0).
    fn burst(
        &mut self,
        units: &mut [Unit],
        at: Point,
        shooter: Shooter,
        share: f32,
        teams: &Relations,
    ) {
        let bullet = shooter.bullet;
        if bullet.ignites {
            for splat in &mut self.splats {
                splat.lit |= splat.kind.flame.is_some() && splat.is_near(at, bullet.blast);
            }
        }
        for index in 0..units.len() {
            let unit = &units[index];
            if unit.alive && unit.id != shooter.id && bullet.takes_in(unit, at) {
                self.strike(units, index, at, shooter, share, teams);
            }
        }
    }

    /// What a bullet bursting here does to one it takes in (0x488b10): nothing to its side's own
    /// and allies if it spares them; a leech's feeds on it, a deviator's gas, the hawk and the
    /// lightning do what they do, and anything else does it harm, its own side the bullet's
    /// friendly share.
    fn strike(
        &mut self,
        units: &mut [Unit],
        victim: usize,
        at: Point,
        shooter: Shooter,
        share: f32,
        teams: &Relations,
    ) {
        let bullet = shooter.bullet;
        let (id, owner) = (units[victim].id, units[victim].owner);
        if bullet.friendly <= 0.0 && are_friends(teams, shooter.owner, owner) {
            return;
        }
        match bullet.does {
            Some(Does::Leech) if units[victim].leech.is_some() => return,
            Some(Does::Leech)
                if units[victim].can_be_leeched()
                    && are_enemies(teams, shooter.owner, owner)
                    && units.iter().any(|unit| unit.alive && unit.id == shooter.id) =>
            {
                units[victim].leech = Some(Leech {
                    owner: shooter.owner,
                    color: shooter.color,
                    life: *LEECH_LIFE,
                    drained: false,
                });
                return;
            }
            Some(Does::Deviate) if units[victim].can_be_deviated() && owner != shooter.owner => {
                units[victim].deviate((shooter.owner, shooter.color));
                return;
            }
            Some(Does::Madden) => return units[victim].strike_with_chaos(),
            Some(Does::Frighten) => return units[victim].strike_with_hawk(),
            _ => {}
        }
        let Some(damage) = bullet.damage_at(&units[victim], at) else {
            return;
        };
        // A laser that hits a shield that is up destroys both the shielded and the one that
        // fired, as GAME.EXE's damage (0x563bf8) sets both their health to nothing,
        // `LaserHit` at each.
        if bullet.laser && units[victim].shield_is_up() {
            let both = [id, shooter.id];
            for unit in units.iter_mut().filter(|u| u.alive && both.contains(&u.id)) {
                unit.wound = bullet.wound;
                hurt(unit, f32::INFINITY);
                if let Some(explosion) = Explosion::named("LaserHit") {
                    self.explode(explosion, unit.center(), (1.0, 0.0, 0.0), None);
                }
            }
            return;
        }
        let own = if owner == shooter.owner {
            bullet.friendly
        } else {
            1.0
        };
        let armour = bullet.warhead.share_against(units[victim].armour());
        let damage = damage * armour * shooter.power * own * share;
        if damage > 0.0 {
            units[victim].wound = bullet.wound;
            harm(units, victim, damage, shooter, teams);
            units[victim].suppress(|| next_random(self.random()));
        }
    }
}

/// A repair vehicle standing beside the hurt one it goes after turns to it, puts its arms out
/// and mends it on every update they hold there, and takes them in once done (0x5707f0).
fn mend(units: &mut [Unit], i: usize, dt: f32) {
    let unit = units[i];
    let patient = match unit.target {
        Some(Target::Unit(id) | Target::Rescue(id)) if may_fire(&unit) && !unit.is_moving() => {
            units.iter().position(|other| {
                other.id == id
                    && unit.can_fix(other)
                    && other.health < other.max_health()
                    && unit.is_beside(other)
            })
        }
        _ => None,
    };
    if unit.is_moving() {
        units[i].popped = 0.0;
    }
    let faces = patient.is_some_and(|patient| {
        let turn = turn_to(&unit, units[patient].center());
        let most = unit.role.turn_rate() * dt;
        units[i].heading += turn.clamp(-most, most);
        turn.abs() <= most
    });
    units[i].mending = faces;
    let moved = dt / REPAIR_ARMS_SECONDS;
    units[i].popped = (units[i].popped + if faces { moved } else { -moved }).clamp(0.0, 1.0);
    if let Some(patient) = patient.filter(|_| units[i].mending && units[i].popped >= 1.0) {
        let fixed = &mut units[patient];
        let mended = REPAIR_HEALTH * UPDATES_PER_SECOND * dt;
        fixed.health = (fixed.health + mended).min(fixed.max_health());
    }
}

/// Whether nothing keeps a unit from firing.
fn may_fire(unit: &Unit) -> bool {
    !unit.unpowered
        && !unit.is_under_construction()
        && unit.theft.is_none()
        && unit.caught.is_none()
        && unit.can_launch()
        && !unit.is_half_there()
}

/// An Ixian infiltrator going up has every other side's units within its `BlastRadius`, in tiles,
/// be seen for its `Damage`, in updates (0x4c3740).
fn find_the_stealthy(units: &mut [Unit], infiltrator: usize) {
    let from = units[infiltrator];
    let reach = figure("IXInfiltrator", "BlastRadius") * CELL_SIDE;
    let seconds = figure("IXInfiltrator", "Damage") * UPDATE;
    for unit in units.iter_mut() {
        if unit.owner != from.owner
            && !unit.kind.is_building()
            && (unit.x - from.x).hypot(unit.z - from.z) < reach
        {
            unit.show_itself_for(seconds);
        }
    }
}

/// Ages the superweapons' sights and lets go of those played out.
fn fade_up(spectacles: &mut Vec<Spectacle>, dt: f32) {
    for spectacle in spectacles.iter_mut() {
        spectacle.age += dt;
    }
    spectacles.retain(|spectacle| spectacle.age < spectacle.show.seconds());
}

/// Where what shows a unit's new level stays: a little over its roof (0x4aca4a).
fn above(unit: &Unit) -> Point {
    const OVER_ROOF: f32 = 10.0;
    let y = unit.y + unit.altitude + unit.roof() + OVER_ROOF;
    (unit.x, y, unit.z)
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
    units[victim].slow_down();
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

/// Everything armed turns to face what it fires at before it fires: soldiers, vehicles, towers
/// and what flies alike. Only what cannot turn does not: a building that is not a tower, and
/// something dug in with a gun that does not swing.
fn must_turn_to_fire(unit: &Unit) -> bool {
    // Infantry dug in turn round with their gun, whose turret the original's rules give no
    // way to swing sideways: a Kindjal's `ATKindjalBigGun`, a mortar's `ORMortarInfBigGun`.
    unit.weapon.is_armed()
        && (!unit.deployed || unit.kind == UnitKind::Infantry || swinging_gun(unit).is_some())
        && unit.kind != UnitKind::Building
}

/// What a unit fires at this moment.
#[derive(Clone, Copy)]
enum Aim {
    Unit(usize),
    Place(Point),
}

impl Aim {
    /// Where that is.
    fn at(self, units: &[Unit]) -> Point {
        match self {
            Aim::Unit(t) => units[t].center(),
            Aim::Place(place) => place,
        }
    }
}

/// The place it was told to attack if that is in range, otherwise as `choose_target`.
fn choose_aim(units: &[Unit], shooter: usize, teams: &Relations, terrain: &Terrain) -> Option<Aim> {
    choose_place(&units[shooter], terrain)
        .map(Aim::Place)
        .or_else(|| {
            let gun = gun_in_hand(&units[shooter], false);
            choose_target(units, shooter, teams, gun).map(Aim::Unit)
        })
}

/// The place it was told to attack, if that is in range.
fn choose_place(unit: &Unit, terrain: &Terrain) -> Option<Point> {
    let Some(Target::Place(x, z)) = unit.target else {
        return None;
    };
    let place = (x, terrain.height_at(x, z), z);
    let reached = unit.can_fire_at_ground() && unit.reaches_place((x, z));
    reached.then_some(place)
}

/// How far round to its right a point is from the way a unit's body faces, in radians.
fn turn_to(unit: &Unit, (x, _, z): Point) -> f32 {
    turn_between(unit.heading, (z - unit.z).atan2(x - unit.x))
}

/// How far from its nose the guns of a unit whose body turns to aim swing by themselves, to its
/// left and to its right: those with one on each side, as a flame tank, between them right round
/// from side to side, and anyone else's not at all.
fn sweep(unit: &Unit) -> (f32, f32) {
    let sides = [false, true].map(|second| gun_in_hand(unit, second));
    match sides {
        [Some(first), Some(second)] if !second.turns_round() => (
            first.sweep.0.min(second.sweep.0),
            first.sweep.1.max(second.sweep.1),
        ),
        _ => (0.0, 0.0),
    }
}

/// Turns whatever must face its aim towards what it would fire at (0x551980): its gun as far
/// round and as fast as that swings, and standing, its body by what that leaves, at its own
/// `TurnRate`. Returns whether nothing is left to turn.
fn turn_to_aim(
    units: &mut [Unit],
    index: usize,
    aim: Option<Aim>,
    dt: f32,
    random: &mut u32,
) -> bool {
    let Some(goal) = aim.map(|aim| aim.at(units)) else {
        look_about(&mut units[index], dt, random);
        return false;
    };
    let unit = &mut units[index];
    let gun = gun_of(unit, unit.weapon);
    let slack = gun.map_or(0.0, |gun| gun.slack) + AIM_SLACK;
    let turned = if unit.kind == UnitKind::Tower {
        let most = gun.map_or(0.0, |gun| gun.swing) * dt;
        let turn = turn_to(unit, goal);
        unit.heading += turn.clamp(-most, most);
        turn.abs() <= most + slack
    } else {
        let swinging = swinging_gun(unit);
        let sweep = match swinging {
            Some(gun) if gun.turns_round() => (-PI, PI),
            Some(gun) => gun.sweep,
            None => sweep(unit),
        };
        let within = |turn: f32| turn.clamp(sweep.0, sweep.1);
        let turn = turn_to(unit, goal);
        let mut beyond = turn - within(turn);
        if !unit.is_moving() && beyond.abs() > slack {
            let most = unit.role.turn_rate() * dt;
            let turned = beyond.clamp(-most, most);
            unit.heading += turned;
            beyond -= turned;
        }
        let swung = swinging.is_none_or(|gun| {
            let to = within(turn_to(unit, goal));
            swing_gun(unit, gun, to, dt)
        });
        swung && beyond.abs() <= slack
    };
    unit.looks = (
        if unit.kind == UnitKind::Tower {
            unit.heading
        } else {
            unit.gun_turn
        },
        LOOKS_AFTER * UPDATE,
    );
    let from = unit.muzzle(0);
    let (flat, rise) = ((goal.0 - from.0).hypot(goal.2 - from.2), goal.1 - from.1);
    // What it lobs it raises as high as that has to leave.
    let lobbed = gun_of(unit, unit.weapon)
        .and_then(Turret::lob)
        .and_then(|lob| lob.flight(flat, rise));
    let arc = lobbed.map_or(0.0, |(_, arc)| arc);
    let pitched = pitch_tubes(unit, (rise + 4.0 * arc).atan2(flat), dt);
    let open = pop_turret(unit, true, dt);
    pitched && open && turned
}

/// Swings a unit's gun towards this far round from its nose, as fast as it goes. Returns
/// whether it is there.
fn swing_gun(unit: &mut Unit, gun: &Turret, to: f32, dt: f32) -> bool {
    let turn = if gun.turns_round() {
        turn_between(unit.gun_turn, to)
    } else {
        to - unit.gun_turn
    };
    let most = gun.swing * dt;
    unit.gun_turn = turn_between(0.0, unit.gun_turn + turn.clamp(-most, most));
    turn.abs() <= most + AIM_SLACK
}

/// With nothing to fire at, a tower or a gun that swings looks about, level (0x5511d0): now one
/// way and now another, by chance, each for a while. On the move it comes round to face ahead.
fn look_about(unit: &mut Unit, dt: f32, random: &mut u32) {
    pop_turret(unit, false, dt);
    pitch_tubes(unit, 0.0, dt);
    let tower = unit.kind == UnitKind::Tower;
    let gun = if tower {
        gun_of(unit, unit.weapon)
    } else {
        swinging_gun(unit)
    };
    let Some(gun) = gun else {
        return;
    };
    if unit.is_moving() {
        unit.looks = (0.0, LOOKS_AFTER * UPDATE);
    } else {
        unit.looks.1 -= dt;
    }
    if unit.looks.1 <= 0.0 {
        let (least, most) = gun.sweep;
        let (shortest, longest) = LOOKS_FOR;
        let to = least + next_random(random) * (most - least);
        let updates = shortest + next_random(random) * (longest - shortest);
        unit.looks = (turn_between(0.0, to), updates * UPDATE);
    }
    let to = unit.looks.0;
    if tower {
        let most = gun.swing * dt;
        unit.heading += turn_between(unit.heading, to).clamp(-most, most);
    } else {
        swing_gun(unit, gun, to, dt);
    }
}

/// Brings a pop-up turret up out of the ground or sinks it back. Returns whether it is up.
fn pop_turret(unit: &mut Unit, up: bool, dt: f32) -> bool {
    let Some((rises, sinks)) = unit.role.pop_seconds() else {
        return true;
    };
    let moved = if up { dt / rises } else { -dt / sinks };
    unit.popped = (unit.popped + moved).clamp(0.0, 1.0);
    unit.popped >= 1.0
}

/// Raises or lowers what it fires towards a pitch, as far and as fast as its gun's joints go.
/// Returns whether that is there.
fn pitch_tubes(unit: &mut Unit, wanted: f32, dt: f32) -> bool {
    let Some(gun) = gun_of(unit, unit.weapon).filter(|gun| gun.lifts > 0.0) else {
        return true;
    };
    let wanted = wanted.clamp(gun.raise.0, gun.raise.1);
    let most = gun.lifts * dt;
    unit.tube_pitch += (wanted - unit.tube_pitch).clamp(-most, most);
    (wanted - unit.tube_pitch).abs() <= AIM_SLACK
}

/// The enemy it was told to attack if that one is in range, otherwise whoever is nearest, of
/// those this gun of its reaches, or any of its guns with none given.
fn choose_target(
    units: &[Unit],
    shooter: usize,
    teams: &Relations,
    gun: Option<&Turret>,
) -> Option<usize> {
    let unit = &units[shooter];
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
            fit && reaches(gun, &units[t]) && unit.reaches(&units[t])
        })
        .or_else(|| nearest_enemy(units, shooter, teams, gun))
}

/// The nearest living enemy within a unit's weapon range.
fn nearest_enemy(
    units: &[Unit],
    shooter: usize,
    teams: &Relations,
    gun: Option<&Turret>,
) -> Option<usize> {
    let from = units[shooter].center();
    let mut best = None;
    let mut best_distance = f32::INFINITY;
    for (i, unit) in units.iter().enumerate() {
        if units[shooter].fires_on_sight(unit, teams)
            && reaches(gun, unit)
            && units[shooter].reaches(unit)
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

/// Whether a gun reaches as high as what it would be fired at: with none given, any does that
/// its unit can attack.
fn reaches(gun: Option<&Turret>, target: &Unit) -> bool {
    gun.is_none_or(|gun| gun.bullet.reaches_height(target.height_as_target()))
}

/// These, by their numbers.
fn numbered<T>(items: &[T], number: impl Fn(&T) -> u32) -> BTreeMap<u32, &T> {
    items.iter().map(|item| (number(item), item)).collect()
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
    struct Shooter { id, owner, color, power, bullet }
    struct Smoke { kind, size, turn, swing, fades, length }
    struct Trail { smoke, points, turns, swing, since }
    struct Volley { unit, second, target, place, shots, since, lasts, on_the_move }
    struct Shot { shooter, target, aim, start, at, before, direction, left, airborne, arc, updates, since, trail, number }
    struct Blast { explosion, at, direction, age, shooter, over, number }
    struct Splat { kind, at, shooter, lit, age, left, since, number }
    struct Tornado { at, way, age, left }
    struct Swept { unit, left }
    struct DebrisPiece { debris, at, before, ways, ways_before, velocity, spin, left, since, trail }
    struct Body { unit, wound, second, age }
    enum Giver { Unit(id), Body(id), Site(id), Burning(id), Stricken(id), Shot(number), Blast(number), Splat(number) }
    struct Emitter { giver, system, part, wait }
    struct Mote { system, position, velocity, way, slowed, fallen, life, moves, held }
    struct Launch { weapon, shooter, from, to, age }
    enum Show { DeathHandAway, HawkBeam, PalaceLightning }
    struct Spectacle { show, at, palace, age }
    struct Ruin { unit, age }
    struct Noise { unit, made }
    enum Made { Fired { second }, Died { wound, second }, Shield { up }, Projected }
    struct Combat { volleys, shots, numbered, blasts, blasts_heard, splats, craters, trails, tornado, swept, tornado_wait, tornado_random, tornado_since, bodies, debris, random, launches, spectacles, shows_heard, ruins, noises, emitters, posed, motes, motes_since }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::TeamColor;
    use std::f32::consts::FRAC_PI_4;

    const TEAMS: [usize; 2] = [0, 1];

    fn flat() -> &'static Terrain {
        static OPEN: std::sync::OnceLock<Terrain> = std::sync::OnceLock::new();
        OPEN.get_or_init(Terrain::open)
    }

    impl WeaponKind {
        fn bullet(self) -> &'static Bullet {
            self.usual_gun().expect("a gun").bullet
        }

        fn cooldown(self) -> f32 {
            self.usual_gun().expect("a gun").reload
        }
    }

    fn bullet_of(unit: &Unit) -> &'static Bullet {
        gun_in_hand(unit, false).map_or(WeaponKind::Bullet.bullet(), |gun| gun.bullet)
    }

    fn reload_of(unit: &Unit) -> f32 {
        gun_in_hand(unit, false).expect("a gun").reload * UPDATES_PER_SECOND
    }

    fn fired_by(unit: &Unit) -> Shooter {
        Shooter::of(unit, bullet_of(unit))
    }

    /// The bullet of this weapon strikes a unit where it would be aimed at it.
    fn hit(
        units: &mut [Unit],
        victim: usize,
        weapon: WeaponKind,
        shooter: Shooter,
        teams: &Relations,
    ) {
        let bullet = weapon.bullet();
        let at = bullet.aim_at(&units[victim], (0.0, 0.0, 0.0));
        let shooter = Shooter { bullet, ..shooter };
        Combat::default().strike(units, victim, at, shooter, 1.0, teams);
    }

    /// The first of these fires its first gun at the second.
    fn shoot(combat: &mut Combat, units: &mut [Unit], teams: &Relations) {
        combat.open_fire(units, 0, false, Aim::Unit(1));
        combat.play_volleys(units, teams, 0.0);
    }

    /// The names of the explosions playing.
    fn seen(combat: &Combat) -> Vec<&'static str> {
        combat
            .blasts
            .iter()
            .map(|blast| blast.explosion.name)
            .collect()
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
    /// firing, at its second; its part a little over the unit, facing east.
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
                (Posing::Unit(unit, _), Some(0)) if unit.fired.is_finite() => {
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
                _ => None,
            },
            system: |number| [&THROWN, &HELD].get(number as usize).copied(),
            plays_construction: |_| false,
            explosion_seconds: |_| 1.0,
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
        units[0].fired = 0.0;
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
        let attacker = fired_by(&units[0]);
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
        let attacker = fired_by(&units[0]);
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
        let attacker = fired_by(&units[0]);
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
        let attacker = fired_by(&units[0]);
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
        let attacker = fired_by(&launcher);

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
        let by_friend = fired_by(&friend[0]);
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
        friend.destination.0 = 226.3;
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
        let attacker = fired_by(&units[2]);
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
        let attacker = fired_by(&units[1]);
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
        let attacker = fired_by(&armed[1]);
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
        let attacker = fired_by(&by_tank[1]);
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
        let attacker = fired_by(&near[1]);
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
        let attacker = fired_by(&far[1]);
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
        let attacker = fired_by(&units[1]);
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
        let attacker = fired_by(&units[1]);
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
        let attacker = fired_by(&units[1]);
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
            combat.shots.is_empty(),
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
    fn heavy_rockets_hit_harder_and_hardly_anything_beside_what_they_hit() {
        // The original's gunship rocket against its missile tank's.
        assert!(WeaponKind::HeavyRockets.bullet().damage > WeaponKind::Rockets.bullet().damage);
        let mut machine = Unit::for_test(0.0, 2715.0, UnitKind::Aircraft);
        machine.role = Role::HkGunship;
        machine.weapon = WeaponKind::HeavyRockets;
        machine.id = 1;
        machine.heading = 0.0;
        let mut target = target_at(90.5, 2715.0);
        target.health = 1000.0;
        let mut beside = target_at(90.5, 2755.0);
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
                .max(45250.0 * f32::from(u8::from(!combat.shots.is_empty())));
        }
        assert!(units[1].health < 1000.0, "the target");
        // The original's Gunship_B has no BlastRadius, which makes it 16.
        assert_eq!(units[2].health, 1000.0, "not beside it");
        assert_eq!(units[3].health, friend_health, "not a friend");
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
        // A Sardaukar's rifle reaches 9 tiles, and 10 from 64 up, GAME.EXE's first level, to
        // the near side of a target one tile wide.
        let far = 10.0 * CELL_SIDE;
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
        run(&mut combat, &mut units, 0.1);
        assert!(units[0].alive, "its fuse burns first");
        run(&mut combat, &mut units, 0.15);
        combat.set_off_the_dying(&mut units, &Relations::of_teams(&TEAMS));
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
    fn an_ixian_infiltrator_going_up_has_the_stealthy_of_other_sides_near_it_be_seen() {
        let mut infiltrator = as_role(Role::IxInfiltrator, 0.0, 2715.0);
        crate::units::switch_deployed(&mut infiltrator);
        let hidden = |id, owner, x| {
            let mut fremen = as_role(Role::FrFremen, x, 2715.0);
            (fremen.id, fremen.owner) = (id, owner);
            assert!(fremen.is_cloaked());
            fremen
        };
        let near = 9.0 * CELL_SIDE;
        let mut units = [
            infiltrator,
            hidden(2, 1, near),
            hidden(3, 0, -near),
            hidden(4, 1, 11.0 * CELL_SIDE),
        ];
        run(&mut Combat::default(), &mut units, 0.25);
        assert!(!units[0].alive);
        assert_eq!(
            [1, 2, 3].map(|i| units[i].is_cloaked()),
            [false, true, true]
        );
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
        let far = target_at(96.0 + 90.51, 2715.0);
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
    fn a_flame_tank_burns_what_is_to_its_side_without_turning() {
        // Its target is ahead and to the right, where the gun on that side swings.
        let way = FRAC_PI_4;
        let target = target_at(90.51 * way.cos(), 2715.0 + 90.51 * way.sin());
        let mut units = [as_role(Role::HkFlame, 0.0, 2715.0), target];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.8);
        assert_eq!(units[0].heading, 0.0);
        assert!(units[1].health < units[1].max_health());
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
        assert!(units[1].fired < 0.2, "it fired");
        assert!(
            units[0].can_attack(&units[1], &Relations::of_teams(&TEAMS)),
            "and gave itself away"
        );
        units[1].cooldown = 1e9;
        // The rules' `StealthDelayAfterFiring` of 10 updates.
        run(&mut combat, &mut units, 0.1);
        let mut pass = |updates| {
            for _ in 0..updates {
                let teams = Relations::of_teams(&TEAMS);
                crate::units::advance(&mut units, flat(), &teams, UPDATE);
            }
            units[1].is_cloaked()
        };
        assert!(!pass(8), "seen a while yet");
        assert!(pass(4));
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
    fn a_soldier_dies_as_it_was_last_hurt_and_then_goes() {
        let mut combat = Combat::default();
        let mut burnt = target_at(181.0, 2715.0);
        burnt.wound = Wound::Burnt;
        combat.drop_body(&burnt);
        assert_eq!(combat.bodies[0].wound, Wound::Burnt);
        let mut shot = burnt;
        shot.wound = Wound::Shot;
        combat.drop_body(&shot);
        assert_eq!(combat.bodies[1].wound, Wound::Shot);
        let mut units: [Unit; 0] = [];
        run(&mut combat, &mut units, BODY_SECONDS - 1.0);
        assert_eq!(combat.bodies.len(), 2, "it lies there");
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
            let by = fired_by(&units[0]);
            hit(&mut units, 1, weapon, by, &Relations::of_teams(&TEAMS));
            assert_eq!(units[1].wound, wound, "{weapon:?}");
        }
    }

    #[test]
    fn what_is_going_up_does_not_fire() {
        let mut tower = as_role(Role::HkGunTurret, 0.0, 2715.0);
        tower.constructing = Role::HkGunTurret.construction_seconds(tower.house) / 2.0;
        tower.cooldown = 0.0;
        let mut units = [tower, target_at(135.8, 2715.0)];
        let before = units[1].health;
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.1);
        assert_eq!(units[1].health, before);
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
        let far = WeaponKind::Siege.range() - 45.25;
        let mut units = [kobra, target_at(far, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.2);
        assert!(
            combat.shots.is_empty(),
            "not while its cannon is still going up"
        );
        units[0].popped = 1.0;
        // Raising it onto its aim first.
        run(&mut combat, &mut units, 0.5);
        assert_eq!(combat.shots.len(), 1, "one at a time");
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
        assert!(combat.shots.is_empty(), "not before its cannon is round");
        assert!(units[0].gun_turn != 0.0, "swinging");
        run(&mut combat, &mut units, 3.0);
        assert_eq!(units[0].heading, heading, "its body stays put");
        assert!(
            crate::units::turn_between(heading + units[0].gun_turn, heading + 2.5).abs() < 0.05,
            "its cannon is round onto its aim: {}",
            units[0].gun_turn
        );
        assert!(!combat.shots.is_empty() || units[1].health < units[1].max_health());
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
        combat.set_off_the_dying(&mut units, &Relations::of_teams(&TEAMS));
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
        combat.set_off_the_dying(&mut left, &Relations::of_teams(&TEAMS));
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
    fn only_what_the_rules_mark_anti_aircraft_reaches_the_air() {
        use WeaponKind::*;
        // Sound_B, Deviate_B, Leech_B and PopUp_B are not `AntiAircraft`.
        for weapon in [Sonic, Deviate, Leech, RapidLaser] {
            assert!(!weapon.can_target(135.8), "{weapon:?}");
            assert!(weapon.can_target(0.0), "{weapon:?}");
        }
        // HEAT_B, Rocket_B, Gunship_B, HKADP_B, HKGunTurret_B and TrailMissile_B are.
        for weapon in [
            Missile,
            Rockets,
            HeavyRockets,
            AutoGun,
            TowerRockets,
            TowerGun,
        ] {
            assert!(weapon.can_target(135.8), "{weapon:?}");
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
    fn an_anti_aircraft_mine_bursts_into_five_rockets_chasing_the_enemy_aircraft_that_comes_near() {
        let mut units = mine_and(UnitKind::Aircraft, Role::AtOrni, 300.0);
        units[1].altitude = units[0].altitude;
        let health = units[1].health;
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(!units[0].alive, "it is spent");
        assert_eq!(combat.shots.len(), 5);
        assert!(combat.shots.iter().all(|m| m.target == Some(2)));
        for (n, shot) in combat.shots.iter().enumerate() {
            let (sin, cos) = (n as f32 / 5.0 * TAU).sin_cos();
            assert_eq!(shot.direction, (sin, 0.0, cos), "level, all the way round");
            assert_eq!(shot.start.0, sin * 32.0);
        }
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
            assert!(combat.shots.is_empty());
        }
    }

    #[test]
    fn an_anti_aircraft_mine_told_to_attack_goes_off_at_that_one_alone_and_none_on_its_way() {
        let teams = Relations::of_teams(&TEAMS);
        let [mine, near] = mine_and(UnitKind::Aircraft, Role::AtOrni, 100.0);
        let mut far = near;
        (far.id, far.x) = (3, -200.0);
        assert!(mine.can_attack_when_told(&near, &teams));
        let bursts_at = |mine: Unit, others: [Unit; 2]| {
            let mut units = [mine, others[0], others[1]];
            let mut combat = Combat::default();
            combat.burst_or_adps(&mut units, &teams);
            combat.shots.first().and_then(|shot| shot.target)
        };
        assert_eq!(bursts_at(mine, [far, near]), Some(near.id), "the nearest");
        let after = |id| {
            let mut mine = mine;
            mine.target = Some(Target::Unit(id));
            mine
        };
        assert_eq!(bursts_at(after(near.id), [far, near]), Some(near.id));
        assert_eq!(bursts_at(after(far.id), [far, near]), None);
        let mut on_its_way = mine;
        on_its_way.destination = (mine.x + 1000.0, mine.z);
        assert_eq!(bursts_at(on_its_way, [far, near]), None);
        let mut landed = near;
        landed.altitude = 0.0;
        assert!(!mine.can_attack_when_told(&landed, &teams));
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
        assert_eq!(combat.shots.len(), EYE_BOMBS);
        for shell in &combat.shots {
            let (x, _, z) = shell.aim;
            let out = x.hypot(z - 2715.0);
            // Level, at 1 to 8 world units an update for as long as it falls.
            let speed = out / shell.airborne;
            assert!((0.99..8.01).contains(&speed), "{speed}");
        }
        // Falling from rest, a bomb is still high up halfway through its fall.
        let mut first = combat.shots[0].clone();
        first.updates = (first.airborne / 2.0) as u32;
        first.fall();
        assert!(first.at.1 > 131.2, "{:?}", first.at);
        run(&mut combat, &mut units, 2.0);
        assert!(combat.shots.is_empty());
        let lost = [0, 1].map(|i| full[i] - units[i].health.max(0.0));
        assert!(lost[0] > 2.0 * lost[1], "{lost:?}");
    }

    /// Has the first raise what it fires to what it aims at, and fire.
    fn run_until_it_fires(combat: &mut Combat, units: &mut [Unit]) {
        for _ in 0..40 {
            combat.advance(units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            if units[0].fired.is_finite() {
                return;
            }
        }
        panic!("it never fired");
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

    #[test]
    fn a_storm_comes_after_its_wait_wanders_within_the_map_and_goes_again() {
        let terrain = Terrain::open_with_cliff(0.0, 2715.0, 271.5);
        let mut calm = Combat::default();
        let mut combat = Combat::default();
        combat.expect_storms(7);
        let first = combat.tornado_wait.unwrap();
        assert!((7500..9000).contains(&first), "{first}");
        for _ in 0..first {
            assert_eq!(combat.tornado, None);
            combat.storm_on(&mut [], &terrain);
            calm.storm_on(&mut [], &terrain);
        }
        let risen = combat.tornado.expect("it comes up");
        assert_eq!(calm.tornado, None, "none unless they are expected");
        let mut lived = 0;
        while let Some(tornado) = combat.tornado {
            let (right, bottom) = terrain.extent();
            assert!(
                lived < 150 || tornado.at.0 >= STORM_EDGE && tornado.at.0 <= right - STORM_EDGE
            );
            assert!(
                lived < 150 || tornado.at.2 >= STORM_EDGE && tornado.at.2 <= bottom - STORM_EDGE
            );
            if lived == 150 {
                assert_eq!(tornado.at, risen.at, "it stays while it comes up");
            }
            combat.storm_on(&mut [], &terrain);
            lived += 1;
        }
        assert!((2000..4500).contains(&(lived - STORM_SINKS)), "{lived}");
        assert!(
            combat.tornado_wait.unwrap() > 7300,
            "then the next is waited for"
        );
    }

    #[test]
    fn a_storm_wears_down_all_it_reaches_and_carries_infantry_off() {
        let at = (640.0, 0.0, 640.0);
        let tornado = Tornado {
            at,
            way: (1.0, 0.0),
            age: 200,
            left: 1000,
        };
        let one = |role: Role, x: f32| {
            let mut unit = Unit::for_test(x, 640.0, role.kind());
            unit.role = role;
            unit.health = 1000.0;
            unit
        };
        let mut units = [
            one(Role::HkAssault, 640.0),
            one(Role::HkAssault, 640.0 + 6.0 * CELL_SIDE),
            one(Role::AdvCarryall, 640.0 + 159.0),
        ];
        assert_eq!(tornado.harm(&mut units, &mut 1), []);
        assert_eq!(units.map(|u| u.health), [990.0, 1000.0, 990.0]);

        // Three chances in 128 each time for a scout, two for light infantry.
        let (mut random, mut taken) = (1, 0);
        for _ in 0..12_800 {
            let mut scout = [one(Role::Scout, 640.0)];
            let swept = tornado.harm(&mut scout, &mut random);
            if let [swept] = swept[..] {
                assert!(!scout[0].alive && scout[0].wound == Wound::Eaten);
                assert_eq!(swept.unit.health, 1000.0);
                taken += 1;
            } else {
                assert_eq!(scout[0].health, 990.0);
            }
        }
        assert!((230..370).contains(&taken), "{taken} of 300");
    }

    #[test]
    fn whom_a_storm_carries_off_whirls_out_and_up_round_it() {
        let mut swept = Swept {
            unit: Unit::for_test(650.0, 640.0, UnitKind::Infantry),
            left: SWEPT_UPDATES,
        };
        let (at, mut random) = ((640.0, 0.0, 640.0), 1);
        let out = |swept: &Swept| (swept.unit.x - 640.0).hypot(swept.unit.z - 640.0);
        for _ in 0..100 {
            swept.whirl(at, &mut random);
        }
        assert!((60.0..75.0).contains(&out(&swept)), "{}", out(&swept));
        assert!((200.0..400.0).contains(&swept.unit.y), "{}", swept.unit.y);
        for _ in 100..SWEPT_UPDATES {
            swept.whirl(at, &mut random);
        }
        assert!((out(&swept) - 180.0).abs() < 1.0);
        assert_eq!(swept.left, 0);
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
        flame.role = Role::OrAdp;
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
            trail: Smoke::of(Debris::Large).map(|smoke| Trail::new(smoke, &mut 1)),
        };
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(piece.update(&terrain));
        let (x, y, _) = piece.velocity;
        assert!(near(x, 9.3) && near(y, -1.86), "{x} {y}");
        assert!(near(piece.at.0, 649.3) && near(piece.at.1, 98.14));
        assert_eq!(piece.left, 19);
        assert_eq!(piece.trail().unwrap().points, [piece.at], "smoking");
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
    fn bullets_strike_at_once_with_a_flash_at_the_gun_and_their_hit() {
        let mut units = [shooter(WeaponKind::Bullet), target_at(113.2, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(units[1].health < FULL, "hit on the first step");
        assert!(combat.shots.is_empty());
        let gun = WeaponKind::Bullet.usual_gun().unwrap();
        let shown = [gun.flash, gun.bullet.explosion].map(|shown| shown.unwrap().name);
        assert_eq!(seen(&combat), shown);
        assert_eq!(combat.blasts[0].at, units[0].muzzle(0));
        assert!(combat.blasts[0].direction.0 > 0.9, "towards the target");
        assert_eq!(combat.take_blasts_heard().len(), 2);
        assert!(combat.take_blasts_heard().is_empty(), "heard once");
        units[0].alive = false;
        run(&mut combat, &mut units, BLAST_SECONDS);
        assert!(combat.blasts.is_empty(), "and they pass");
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
                combat.shots.is_empty() && combat.shots.is_empty(),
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
        let reload = WeaponKind::Bullet.cooldown();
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
        assert_eq!(
            Warhead::named("ANTIAIR_W")
                .unwrap()
                .share_against(Armour::Aircraft),
            1.0
        );
        assert_eq!(
            Warhead::named("50.cal_W")
                .unwrap()
                .share_against(Armour::Heavy),
            0.02
        );
        // Three of the rifle's shots kill a soldier, as in the original: 600 health.
        let soldier = Unit::for_test(0.0, 0.0, UnitKind::Infantry);
        assert_eq!(soldier.max_health(), 600.0);
        assert_eq!(soldier.armour(), Armour::None);
        assert!(against(WeaponKind::Bullet, Armour::None) * 3.0 >= soldier.max_health());
    }

    #[test]
    fn a_laser_strikes_at_once_with_a_straight_trail_that_is_soon_gone() {
        let mut units = [shooter(WeaponKind::Laser), target_at(226.3, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.01);
        assert!(units[1].health < FULL, "immediate");
        let aim = WeaponKind::Laser
            .bullet()
            .aim_at(&units[1], units[0].muzzle(0));
        assert_eq!(combat.trails.len(), 1);
        let trail = &combat.trails[0];
        assert_eq!(trail.points[0], units[0].muzzle(0));
        assert!(distance(trail.points[1], aim) <= 1.5 * trail.swing.max(trail.smoke.swing));
        run(&mut combat, &mut units, 0.3);
        assert!(combat.trails.is_empty());
    }

    #[test]
    fn a_missile_takes_time_to_fly_then_hits_a_standing_target() {
        let mut units = [shooter(WeaponKind::Missile), target_at(294.2, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.shots.len(), 1);
        assert_eq!(units[1].health, FULL, "not yet");
        // The original's HEAT_B flies 28 a update: 700 a second.
        assert_eq!(WeaponKind::Missile.bullet().speed, Some(28.0));
        run(&mut combat, &mut units, 0.2);
        assert_eq!(units[1].health, FULL, "still flying");
        units[0].cooldown = 1000.0;
        run(&mut combat, &mut units, 3.0);
        assert_eq!(units[1].health, FULL - WeaponKind::Missile.damage());
        assert!(combat.shots.is_empty());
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
        assert!(combat.shots.is_empty(), "and burned out");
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
        assert_eq!(combat.shots.len(), 1, "it is in range");
        let mut highest = 0.0_f32;
        while let Some(missile) = combat.shots.first() {
            highest = highest.max(missile.position().1);
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(highest > 181.0, "it climbed: {highest}");
        assert!(units[1].health < FULL, "and hit it in the air");

        // Launched at something suddenly below it, it comes back down.
        let mut units = [shooter(WeaponKind::Missile), target_at(11.31, 2715.0)];
        units[0].altitude = 678.8;
        units[0].cooldown = 1000.0;
        let mut combat = Combat::default();
        let shooter = fired_by(&units[0]);
        let from = units[0].muzzle(0);
        combat.launch(
            shooter,
            Some(units[1].id),
            (from, (0.0, 1.0, 0.0)),
            from,
            0.0,
        );
        combat.shots[0].left = 1000;
        let mut lowest = f32::MAX;
        while let Some(missile) = combat.shots.first() {
            lowest = lowest.min(missile.position().1);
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
        let aimed_at = combat.shots[0].target.unwrap();
        let index = units.iter().position(|u| u.id == aimed_at).unwrap();
        units[index].alive = false;
        run(&mut combat, &mut units, 0.05);
        assert!(combat.shots.is_empty(), "it flies no further");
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
        run_until_it_fires(&mut combat, &mut units);
        units[0].cooldown = 1000.0;
        assert_eq!(combat.shots.len(), 1);
        assert_eq!(units[1].health, FULL, "not yet");

        let start_y = combat.shots[0].position().1;
        let landing_y = combat.shots[0].aim.1;
        run(&mut combat, &mut units, 1.0);
        let middle = combat.shots[0].position();
        assert!(
            middle.1 > start_y && middle.1 > landing_y,
            "it flies in an arc: {middle:?}"
        );

        run(&mut combat, &mut units, 2.0);
        assert!(combat.shots.is_empty());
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
        assert!(combat.shots.is_empty(), "it landed all the same");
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
        run_until_it_fires(&mut combat, &mut units);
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
        assert_eq!(combat.splats.len(), 1);
        assert_eq!(
            (combat.splats[0].at.0, combat.splats[0].at.2),
            (2000.0, 2715.0)
        );
        assert_eq!(seen(&combat), ["DHBigExplosion"]);
        let heard: Vec<Show> = combat.take_shows_heard().iter().map(|s| s.show).collect();
        assert_eq!(heard, [Show::DeathHandAway]);
    }

    #[test]
    fn the_death_hands_bomb_and_its_radiation_hurt_its_own_side_alike() {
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
        assert!(!units[2].alive, "its own too");
        assert!(units[3].health > FULL * 0.9, "past its 96");
        // DeathHandSplat_B: 15 each update by DeathHandSplat_W's 100, less farther out of 320: here 8.
        let before = units[3].health;
        run(&mut combat, &mut units, 0.4);
        let lost = before - units[3].health;
        assert!(
            (lost - 8.0 * 25.0 * 0.4).abs() < 10.0,
            "the radiation reaches out: {lost}"
        );
        assert_eq!(units[4].health, FULL, "but not that far");
    }

    #[test]
    fn the_death_hands_radiation_lasts_its_splats_lifespan_and_fades_at_the_end() {
        let mut combat = Combat::default();
        let palace = palace_of(Faction::Harkonnen, 0);
        let bullet = Superweapon::HkDeathHand.bullet().unwrap();
        let shooter = Shooter::of(&palace, bullet);
        combat.lay_splat(DEATH_HAND_SPLAT.unwrap(), (0.0, 0.0, 2715.0), shooter);
        assert_eq!(combat.splats[0].shown(), 0.0, "it fades in");
        let mut units: [Unit; 0] = [];
        // Lifespan 1000 updates, fading over its last 100.
        run(&mut combat, &mut units, 35.0);
        assert_eq!(combat.splats[0].shown(), 1.0);
        run(&mut combat, &mut units, 3.0);
        let shown = combat.splats[0].shown();
        assert!(shown > 0.0 && shown < 1.0, "{shown}");
        run(&mut combat, &mut units, 2.1);
        assert!(combat.splats.is_empty());
    }

    #[test]
    fn the_hawk_and_the_lightning_mark_the_enemy_under_them_and_spare_their_side() {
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
            assert_eq!(
                units[1].health,
                units[1].max_health(),
                "{weapon:?} harms nobody"
            );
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
            let strike = if weapon == Superweapon::AtHawkWeapon {
                "ATHawk"
            } else {
                "ORLightning"
            };
            assert!(seen(&combat).contains(&strike));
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
            assert!(combat.shots.is_empty(), "{weapon:?} held fire");
            assert_eq!(
                units[1].health,
                UnitKind::Aircraft.max_health(),
                "{weapon:?}"
            );
        }

        {
            let weapon = WeaponKind::Missile;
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
        run_until_it_fires(&mut combat, &mut units);
        assert_eq!(combat.shots.len(), 1);
        assert_eq!(combat.shots[0].target, Some(units[2].id));
    }

    #[test]
    fn a_shell_bursting_on_the_ground_does_not_reach_aircraft_overhead() {
        let mut units = [
            shooter(WeaponKind::Mortar),
            target_at(633.6, 2715.0),
            plane_at(633.6, 2715.0),
        ];
        let mut combat = Combat::default();
        run_until_it_fires(&mut combat, &mut units);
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
            assert!(combat.shots[0].direction.1 < 0.0, "aimed down");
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
        assert!(combat.shots.is_empty(), "still turning");
        assert_ne!(units[0].heading, 0.0);
        let before = units[1].health;
        run(&mut combat, &mut units, 2.5);
        assert!(
            !combat.shots.is_empty() || units[1].health < before,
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
    fn a_tower_with_nobody_in_range_first_waits_and_then_looks_about() {
        let mut units = [tower(), target_at(1810.0, 2715.0)];
        units[0].looks = (units[0].heading, LOOKS_AFTER * UPDATE);
        let heading = units[0].heading;
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 7.9);
        assert_eq!(units[0].heading, heading, "for 200 updates");
        run(&mut combat, &mut units, 10.0);
        assert!(combat.shots.is_empty());
        assert!(units[0].heading != heading);
    }

    #[test]
    fn a_laser_tanks_gun_turns_by_itself_and_a_trikes_whole_body_at_its_turn_rate() {
        let turned = |role: Role| {
            let mut unit = as_role(role, 0.0, 2715.0);
            unit.heading = PI / 2.0;
            let mut units = [unit, target_at(100.0, 2715.0)];
            units[1].health = 1e9;
            run(&mut Combat::default(), &mut units, 0.05);
            (PI / 2.0 - units[0].heading, -units[0].gun_turn)
        };
        let (body, gun) = turned(Role::OrLaserTank);
        assert_eq!(body, 0.0);
        let at = 16.0_f32.to_radians() * UPDATES_PER_SECOND * 0.05;
        assert!((gun - at).abs() < 1e-3, "{gun}");
        let (body, gun) = turned(Role::AtTrike);
        assert_eq!(gun, 0.0);
        let at = Role::AtTrike.turn_rate() * 0.05;
        assert!((body - at).abs() < 1e-3, "{body}");
    }

    #[test]
    fn a_repair_vehicle_puts_its_arms_out_and_mends_five_on_every_update() {
        let mut fixer = as_role(Role::AtRepairUnit, 0.0, 2715.0);
        fixer.heading = 0.0;
        let mut hurt = as_role(Role::AtMongoose, 60.0, 2715.0);
        hurt.id = 2;
        hurt.health = 100.0;
        fixer.target = Some(Target::Rescue(2));
        let mut units = [fixer, hurt];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 0.6);
        assert_eq!(units[1].health, 100.0, "its arms going out");
        run(&mut combat, &mut units, 0.1);
        let before = units[1].health;
        run(&mut combat, &mut units, 1.0);
        assert!((units[1].health - before - 125.0).abs() < 0.1);
        units[0].target = None;
        run(&mut combat, &mut units, 1.0);
        assert_eq!(units[0].popped, 0.0, "and in again");
    }

    #[test]
    fn the_machine_gun_turrets_fire_once_every_reload_count_of_their_rules() {
        // The gun turret's one turret fires once each time it is ready, its two joints
        // carrying the same bullet and reload (GAME.EXE 0x55210c, 0x5510b0).
        for (role, reload_count) in [(Role::HkGunTurret, 100), (Role::AtPillbox, 25)] {
            let mut target = target_at(135.8, 2715.0);
            target.health = 1e9;
            let mut units = [as_role(role, 0.0, 2715.0), target];
            let mut combat = Combat::default();
            let mut shots = Vec::new();
            for update in 0..4 * reload_count {
                let before = units[0].cooldown;
                combat.advance(
                    &mut units,
                    &Relations::of_teams(&TEAMS),
                    flat(),
                    1.0 / UPDATES_PER_SECOND,
                );
                if units[0].cooldown > before {
                    shots.push(update);
                }
            }
            assert!(shots.len() >= 3, "{role:?}: {shots:?}");
            assert!(
                shots
                    .windows(2)
                    .all(|pair| pair[1] - pair[0] == reload_count),
                "{role:?}: {shots:?}"
            );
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
        (enemy_tower.id, enemy_tower.owner) = (2, 1);
        enemy_tower.cooldown = 100_000.0;
        let mut units = [shooter(WeaponKind::Laser), enemy_tower];
        units[0].x = -226.3;
        units[0].destination.0 = -226.3;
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
    fn a_sniper_fires_slower_than_a_bullet_but_farther_and_harder() {
        let (sniper, bullet) = (WeaponKind::Sniper, WeaponKind::Bullet);
        assert!(sniper.cooldown() > bullet.cooldown());
        assert!(sniper.range() > bullet.range());
        assert!(sniper.damage() > bullet.damage());
    }

    #[test]
    fn a_pistol_is_weak_and_slow_and_a_cannon_much_stronger_even_against_armor() {
        let (pistol, cannon, bullet) = (WeaponKind::Pistol, WeaponKind::Cannon, WeaponKind::Bullet);
        assert!(pistol.damage() < bullet.damage());
        assert!(pistol.cooldown() > bullet.cooldown());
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
        repairer.target = Some(Target::Rescue(friend.id));
        [repairer, friend]
    }

    #[test]
    fn a_repair_vehicle_fixes_nearby_friendly_vehicles_up_to_full_health() {
        let mut units = repair_scene(0, 60.0, UnitKind::Vehicle);
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 2.0);
        assert!(units[1].health > 50.0);
        assert!(combat.trails.is_empty() && combat.blasts.is_empty());
        run(&mut combat, &mut units, 60.0);
        assert_eq!(units[1].health, units[1].max_health());
    }

    #[test]
    fn a_repair_vehicle_turns_to_face_what_it_mends() {
        // The friend behind it, as its heading of 0 faces along x.
        let mut units = repair_scene(0, -60.0, UnitKind::Vehicle);
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 10.0);
        assert!(units[1].health > 50.0);
        let facing = units[0].heading.rem_euclid(std::f32::consts::TAU);
        assert!((facing - std::f32::consts::PI).abs() < 0.2, "{facing}");
    }

    #[test]
    fn a_repair_vehicle_helps_its_own_side_only_and_not_infantry_or_those_far_off() {
        let run_scene = |units: &mut [Unit; 2], teams: &Relations| {
            let mut combat = Combat::default();
            for _ in 0..40 {
                combat.advance(units, teams, flat(), 0.05);
            }
        };
        let mut own = repair_scene(0, 60.0, UnitKind::Vehicle);
        run_scene(&mut own, &Relations::of_teams(&TEAMS));
        assert!(own[1].health > 50.0, "its own side's");

        let mut ally = repair_scene(1, 60.0, UnitKind::Vehicle);
        run_scene(&mut ally, &Relations::of_teams(&[0, 0]));
        assert_eq!(ally[1].health, 50.0, "an ally's");

        let mut enemy = repair_scene(1, 60.0, UnitKind::Vehicle);
        run_scene(&mut enemy, &Relations::of_teams(&TEAMS));
        assert_eq!(enemy[1].health, 50.0, "an enemy");

        let mut infantry = repair_scene(0, 60.0, UnitKind::Infantry);
        run_scene(&mut infantry, &Relations::of_teams(&TEAMS));
        assert_eq!(infantry[1].health, 50.0, "not a vehicle");

        let mut far = repair_scene(0, 407.3, UnitKind::Vehicle);
        run_scene(&mut far, &Relations::of_teams(&TEAMS));
        assert_eq!(far[1].health, 50.0, "out of reach");
    }

    #[test]
    fn the_air_defense_gun_is_rapid_and_hits_the_air_and_the_ground_at_once() {
        for enemy in [plane_at(90.5, 2715.0), target_at(90.5, 2715.0)] {
            let mut units = [shooter(WeaponKind::AutoGun), enemy];
            let start = units[1].health;
            let mut combat = Combat::default();
            run_until_it_fires(&mut combat, &mut units);
            assert!(units[1].health < start, "{enemy:?}");
            assert!(combat.shots.is_empty());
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
        assert!(combat.shots.is_empty(), "held fire at the ground");
        assert_eq!(units[1].health, FULL);

        let mut units = [drone, plane_at(181.0, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.shots.len(), 1);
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
            assert_ne!(units[0].heading, 0.0);
            run(&mut combat, &mut units, 2.0);
            assert!(units[1].health < 100_000.0, "{weapon:?}");
            assert!(units[0].heading.cos() < -0.9, "{weapon:?} faces west");
        }
    }

    #[test]
    fn a_spray_burns_everyone_along_its_way_its_own_side_by_half() {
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
        // Flame_B's FriendlyDamageAmount.
        let struck = (FULL - units[5].health) / 125.0;
        assert!(
            struck >= 1.0 && struck.fract() == 0.0,
            "a friend, by half of 250"
        );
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
            assert!(combat.noises.is_empty(), "{weapon:?} held fire");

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
    fn fire_and_gas_keep_to_the_ground() {
        for weapon in [WeaponKind::Flame, WeaponKind::Gas] {
            for altitude in [22.63, 135.8] {
                let mut plane = plane_at(22.63, 2715.0);
                plane.altitude = altitude;
                let mut units = [sprayer(weapon), plane];
                let mut combat = Combat::default();
                run(&mut combat, &mut units, 0.5);
                assert_eq!(units[1].health, UnitKind::Aircraft.max_health());
                assert!(combat.shots.is_empty(), "{weapon:?} is not even fired");
            }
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
        while units[1].health == FULL {
            run(&mut combat, &mut units, 0.05);
        }
        assert!(
            units[0].heading.sin() > 0.9,
            "it faces south: {}",
            units[0].heading
        );
        assert!(!combat.shots.is_empty(), "its fire on its way");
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
            run_until_it_fires(&mut combat, &mut units);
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
        assert_eq!(combat.noises.len(), 1, "a shot into nowhere");
        run(&mut combat, &mut units, 3.0);
        assert!(combat.noises.len() > 1, "still firing");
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
        assert_eq!(combat.shots.len(), 1);
        units[0].cooldown = 1000.0;
        run(&mut combat, &mut units, 3.0);
        assert!(combat.shots.is_empty());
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
            run_until_it_fires(&mut combat, &mut units);
            assert_eq!(combat.shots.len(), 1, "{target:?}");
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
        let units = repair_scene(0, 60.0, UnitKind::Vehicle);
        let mut other = units[1];
        other.id = 3;
        other.x = 0.0;
        other.z -= 60.0;
        let mut units = [units[0], units[1], other];
        units[0].target = Some(Target::Unit(3));
        let mut combat = Combat::default();
        // Turned onto it first.
        for _ in 0..40 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert_eq!(units[1].health, 50.0, "the nearer one waits");
        assert!(units[2].health > 50.0);
    }

    fn moving(mut unit: Unit) -> Unit {
        unit.destination = (unit.x - 1358.0, unit.z);
        unit
    }

    #[test]
    fn only_a_gun_whose_model_plays_it_apart_is_fired_on_the_move() {
        for (role, moving_too) in [
            (Role::OrLaserTank, true),
            (Role::AtSonicTank, true),
            (Role::OrApc, true),
            (Role::HkFlame, true),
            (Role::AtTrike, false),
            (Role::HkAssault, false),
            (Role::AtInfantry, false),
            (Role::HkTrooper, false),
        ] {
            let units = [as_role(role, 0.0, 2715.0), target_at(67.9, 2715.0)];
            let mut units = units;
            units[1].health = 1e9;
            units[0] = moving(units[0]);
            units[0].destination = (2000.0, 2715.0);
            let mut combat = Combat::default();
            run(&mut combat, &mut units, 2.0);
            assert_eq!(units[0].fired.is_finite(), moving_too, "{role:?}");
            units[0].destination = (units[0].x, units[0].z);
            run(&mut combat, &mut units, 3.0);
            assert!(units[0].fired.is_finite(), "{role:?} once stopped");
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
        let mut units = repair_scene(0, 60.0, UnitKind::Aircraft);
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 2.0);
        assert_eq!(units[1].health, 50.0, "in the air");

        units[1].altitude = 0.0;
        run(&mut combat, &mut units, 2.0);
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
        assert!(combat.shots.is_empty(), "sitting");
        units[0].altitude = up / 2.0;
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(combat.shots.is_empty(), "on the way up");
        units[0].altitude = up;
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.shots.len(), 1);
    }

    fn at_rocket_turret_facing_east() -> Unit {
        let mut tower = Unit::for_test(0.0, 2715.0, UnitKind::Tower);
        tower.id = 1;
        tower.weapon = WeaponKind::TowerRockets;
        tower.heading = 0.0;
        tower
    }

    #[test]
    fn a_rocket_turret_raises_its_tubes_higher_for_aircraft_before_firing_along_them() {
        let mut units = [at_rocket_turret_facing_east(), plane_at(181.0, 2715.0)];
        units[1].cooldown = 1000.0;
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.02);
        assert!(combat.shots.is_empty(), "the tubes still have to come up");
        let mut last = units[0].tube_pitch;
        assert!(last > 0.0);
        while combat.shots.is_empty() {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.02);
            assert!(units[0].tube_pitch >= last, "only up");
            last = units[0].tube_pitch;
            assert!(last < 2.0, "it should have fired");
        }
        let (dx, dy, _) = combat.shots[0].direction;
        assert!(dy > 0.4 && dx > 0.0, "up along its tube: {dy} {dx}");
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
    fn a_cistern_bursts_into_gas_that_kills_infantry_and_barely_scratches_vehicles() {
        let tower = as_role(Role::OrGasTurret, 0.0, 2715.0);
        let soldier = target_at(226.3, 2715.0);
        let mut tank = target_at(248.9, 2715.0);
        tank.id = 3;
        (tank.kind, tank.role) = (UnitKind::Vehicle, Role::HkAssault);
        tank.health = tank.max_health();
        let mut units = [tower, soldier, tank];
        let mut combat = Combat::default();
        let burst = WeaponKind::Cistern.bullet().explosion.unwrap().name;
        let mut burst_seen = false;
        for _ in 0..240 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            burst_seen |= seen(&combat).contains(&burst);
        }
        assert!(burst_seen);
        assert!(!units[1].alive, "the soldier is dead");
        assert_eq!(units[1].wound, Wound::Gassed);
        assert!(units[2].alive);
    }

    #[test]
    fn the_lesser_machinegun_post_stays_off_aircraft_and_the_rocket_turret_reaches_farthest() {
        assert!(!WeaponKind::PostGun.can_target(45.25));
        assert!(WeaponKind::TowerGun.can_target(45.25));
        assert!(WeaponKind::PostGun.range() < WeaponKind::TowerGun.range());
        assert!(WeaponKind::TowerGun.range() < as_role(Role::AtRocketTurret, 0.0, 2715.0).range());
        assert!(!WeaponKind::Flame.can_target(135.8));
    }

    #[test]
    fn a_pop_up_turret_can_always_be_seen_and_reaches_less_far_than_a_laser_tank() {
        let mut tower = as_role(Role::OrPopUpTurret, 0.0, 2715.0);
        tower.heading = 0.0;
        assert!(!tower.is_cloaked());
        assert!(WeaponKind::RapidLaser.range() < WeaponKind::Laser.range());
        let mut units = [tower, target_at(181.0, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 2.0);
        assert!(units[1].health < FULL);
    }

    #[test]
    fn a_huge_walker_fires_its_rockets_on_the_move_but_stands_to_fire_its_plasma() {
        let mut devastator = as_role(Role::HkDevastator, 0.0, 2715.0);
        devastator.destination = (-2000.0, 2715.0);
        assert!(devastator.is_moving());
        let mut units = [devastator, target_at(226.3, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        let fired: Vec<&str> = combat.shots.iter().map(|shot| shot.bullet().name).collect();
        assert_eq!(fired, ["DevRocket_B"]);
    }

    #[test]
    fn firing_and_dying_are_heard_as_they_happen() {
        let mut units = [
            as_role(Role::AtInfantry, 0.0, 2715.0),
            target_at(226.3, 2715.0),
        ];
        let mut combat = Combat::default();
        shoot(&mut combat, &mut units, &Relations::of_teams(&TEAMS));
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
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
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
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.shots.len(), 1, "no plasma");
        assert_eq!(combat.shots[0].bullet().name, "DevRocket_B");
        assert_eq!(combat.shots[0].target, Some(units[1].id));
    }

    #[test]
    fn a_huge_walkers_rockets_chase_a_target_that_moves_aside() {
        let mut devastator = as_role(Role::HkDevastator, 0.0, 2715.0);
        // Only its rockets fly, and only once.
        (devastator.cooldown, devastator.rocket_reload) = (1000.0, 1000.0);
        let mut target = target_at(250.0, 2715.0);
        target.cooldown = 1000.0;
        let mut units = [devastator, target];
        let mut combat = Combat::default();
        combat.open_fire(&mut units, 0, true, Aim::Unit(1));
        combat.play_volleys(&mut units, &Relations::of_teams(&TEAMS), 0.0);
        let bullet = combat.shots[0].bullet();
        assert_eq!(bullet.damage, 600.0, "DevRocket_B, not DevPlasma_B");
        assert!((bullet.turn.unwrap() - 0.3).abs() < 0.001);
        assert_eq!(bullet.homing_delay, 0, "it has none");
        units[1].z += 150.0;
        let before = units[1].health;
        run(&mut combat, &mut units, 2.0);
        assert!(units[1].health < before, "it turned after it");
    }

    #[test]
    fn a_huge_walker_keeps_its_plasma_on_the_ground_with_an_aircraft_nearer() {
        let mut devastator = as_role(Role::HkDevastator, 0.0, 2715.0);
        devastator.heading = 0.0;
        let mut plane = target_at(-135.8, 2715.0);
        plane.kind = UnitKind::Aircraft;
        plane.altitude = 135.8;
        plane.id = 2;
        let mut tank = target_at(226.3, 2715.0);
        tank.id = 3;
        let mut units = [devastator, plane, tank];
        let teams = Relations::of_teams(&TEAMS);
        let arms = Role::HkDevastator.arms(Faction::Harkonnen);
        let (plasma, rockets) = (arms.gun(), arms.second_gun());
        assert_eq!(choose_target(&units, 0, &teams, plasma), Some(2));
        assert_eq!(choose_target(&units, 0, &teams, rockets), Some(1));
        units[0].target = Some(Target::Unit(2));
        assert_eq!(
            choose_target(&units, 0, &teams, plasma),
            Some(2),
            "told to attack the aircraft, its plasma still keeps to the ground"
        );
        let mut combat = Combat::default();
        combat.advance(&mut units, &teams, flat(), 0.05);
        let at = |name: &str| {
            let of_it = combat
                .shots
                .iter()
                .filter(|shot| shot.bullet().name == name);
            of_it.map(|shot| shot.target).collect::<Vec<_>>()
        };
        assert_eq!(at("DevPlasma_B"), [Some(3)], "on the tank at once");
        assert_eq!(at("DevRocket_B"), [Some(2)], "after the plane");
    }

    #[test]
    fn a_deployed_huge_walker_goes_up_with_the_death_hands_bomb() {
        let mut devastator = as_role(Role::HkDevastator, 0.0, 2715.0);
        let mut enemy = target_at(60.0, 2715.0);
        enemy.id = 5;
        let far = target_at(0.0, 2715.0 + 96.0 + 90.51);
        crate::units::switch_deployed(&mut devastator);
        assert_eq!(devastator.weapon, WeaponKind::Unarmed);
        let mut units = [devastator, enemy, far];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(!units[0].alive, "it goes");
        assert!(!units[1].alive, "and takes the enemy beside it");
        assert!(units[2].alive && units[2].health == units[2].max_health());
        assert!(combat.splats.is_empty(), "its bomb leaves no radiation");
        assert!(seen(&combat).contains(&"DHBigExplosion"));
    }

    #[test]
    fn an_o_turret_lies_sunk_comes_up_before_it_fires_and_sinks_again() {
        for role in [Role::OrGasTurret, Role::OrPopUpTurret] {
            let turret = as_role(role, 0.0, 2715.0);
            let mut units = [turret, target_at(271.5, 2715.0)];
            let mut combat = Combat::default();
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            assert!(units[0].popped > 0.0 && units[0].popped < 1.0, "{role:?}");
            assert!(
                combat.shots.is_empty() && combat.noises.is_empty(),
                "{role:?} not up yet"
            );
            let before = units[1].health;
            run(&mut combat, &mut units, 1.0);
            assert_eq!(units[0].popped, 1.0);
            assert!(
                !combat.shots.is_empty() || units[1].health < before,
                "{role:?}"
            );
            units[1].alive = false;
            run(&mut combat, &mut units, 1.0);
            assert_eq!(units[0].popped, 0.0, "{role:?}");
        }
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
    fn its_cannons_are_raised_to_the_shot_and_hit_less_hard_than_an_inkvine_catapults() {
        // The original's Minotaurus shell, 600, and the Inkvine's, 750.
        assert!(WeaponKind::Bombard.bullet().damage < WeaponKind::Mortar.bullet().damage);
        assert!(!WeaponKind::Bombard.can_target(181.0));
        let mut units = [at_minotaurus_facing_east(), target_at(452.5, 2715.0)];
        units[1].cooldown = 1000.0;
        let mut combat = Combat::default();
        // It raises its platform and cannons to the shot first.
        for _ in 0..40 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            if !combat.shots.is_empty() {
                break;
            }
        }
        assert!(units[0].tube_pitch > 0.1, "raised: {}", units[0].tube_pitch);
        units[0].cooldown = 1000.0;
        for _ in 0..5 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        for _ in 0..40 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        }
        assert!(units[1].health < FULL);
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
        assert_eq!(combat.splats[0].shown(), 0.0, "it fades in");
        units[0].alive = false;
        let mut seconds = 0.0;
        while seconds < 5.0 || combat.splats.first().is_some_and(|s| s.shown() == 1.0) {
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
        assert!(combat.shots.is_empty(), "the target is behind it");

        let mut strider = at_minotaurus_facing_east();
        strider.role = Role::AtMongoose;
        strider.weapon = WeaponKind::Missile;
        strider.destination = (0.0, 3168.0);
        let mut units = [strider, target_at(181.0, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert_eq!(combat.shots.len(), 1);
    }

    #[test]
    fn the_automatic_gun_fires_on_the_move() {
        let mut gunner = as_role(Role::HkAdp, 0.0, 2715.0);
        gunner.destination = (gunner.x, 3168.0);
        let mut units = [gunner, target_at(90.0, 2715.0)];
        let mut combat = Combat::default();
        run(&mut combat, &mut units, 1.5);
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
            if moving && (!combat.shots.is_empty() || units[1].health < 100_000.0) {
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
    fn a_missile_tank_turns_to_face_its_target_and_does_not_fire_on_the_move() {
        let mut units = [hk_missile_facing_east(), target_at(-226.2, 2715.0)];
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(combat.shots.is_empty(), "the target is behind it");
        let mut fired = false;
        for _ in 0..80 {
            combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
            fired |= !combat.shots.is_empty();
        }
        assert!(fired, "it turned round");

        let mut units = [hk_missile_facing_east(), target_at(226.2, 2715.0)];
        units[0].destination = (0.0, 3168.0);
        let mut combat = Combat::default();
        combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
        assert!(combat.shots.is_empty());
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
            assert!(combat.shots.is_empty(), "still turning towards {x},{z}");
            assert_ne!(units[0].heading, 0.0);
            for _ in 0..40 {
                combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), 0.05);
                if !combat.shots.is_empty() {
                    break;
                }
            }
            assert_eq!(combat.shots.len(), 1, "now it fires at {x},{z}");
            let (sin, cos) = units[0].heading.sin_cos();
            let (dx, dz) = (x, z - 2715.0);
            let length = dx.hypot(dz);
            assert!(
                cos * dx / length + sin * dz / length > 0.86,
                "its gun reaching 30 degrees to either side, it faces {x},{z}"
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
    fn an_inkvine_catapult_facing_its_target_fires_once_it_has_raised_to_it() {
        let mut units = [hk_ink_vine_facing_east(), target_at(452.5, 2715.0)];
        let mut combat = Combat::default();
        run_until_it_fires(&mut combat, &mut units);
        assert_eq!(combat.shots.len(), 1);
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
        assert!(combat.shots.is_empty());
        run(&mut combat, &mut units, 2.0);
        assert_eq!(combat.shots.len(), 1);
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
        assert!(combat.noises.is_empty());
    }

    #[test]
    fn missiles_fly_and_turn_as_their_bullets_and_some_only_chase_after_a_while() {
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
            let (from, way) = ((0.0, 20.0, 2715.0), (1.0, 0.0, 0.0));
            let by = Shooter {
                bullet: match shooter.role {
                    Role::OrAdp => shooter.role.arms(shooter.house).bomb.unwrap(),
                    _ => bullet_of(&shooter),
                },
                ..fired_by(&shooter)
            };
            combat.launch(by, Some(target.id), (from, way), target.center(), 0.0);
            run(&mut combat, &mut units, seconds);
            combat.shots.first().map(|m| (m.direction, m.at))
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
        assert_eq!(gas.blast, 96.0);
        assert!(!gas.falls_off, "Gas_B does not reduce with distance");
        let ink = WeaponKind::Mortar.bullet();
        assert_eq!(ink.blast, 64.0);
        assert!(ink.falls_off);
        assert_eq!(ink.friendly, 0.5);
        let mut kobra = as_role(Role::OrKobra, 0.0, 2715.0);
        assert_eq!(reload_of(&kobra).round(), 30.0);
        crate::units::switch_deployed(&mut kobra);
        assert_eq!(reload_of(&kobra).round(), 30.0);
        assert_eq!(bullet_of(&kobra).blast, 96.0);
        assert_eq!(WeaponKind::Bombard.cooldown(), 120.0 / UPDATES_PER_SECOND);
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
            choose_target(&units, 0, &Relations::of_teams(&TEAMS), None),
            None,
            "left alone"
        );
        units[0].target = Some(Target::Unit(7));
        assert_eq!(
            choose_target(&units, 0, &Relations::of_teams(&TEAMS), None),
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
            let shooter = fired_by(&units[0]);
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
            let shooter = fired_by(&units[0]);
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
            let shooter = fired_by(&units[2]);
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
        let shooter = fired_by(&units[1]);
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
            let shooter = fired_by(&units[1]);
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
        // 100 percent, as nothing in the rules says another.
        assert_eq!(fired_by(&units[0]).power, *REPLICA_DAMAGE);
        assert_eq!(*REPLICA_DAMAGE, 1.0);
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
        assert_eq!(reload_of(&trooper), 40.0, "ORAATrooperGun's ReloadCount");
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
    fn a_sonic_wave_hurts_everyone_it_passes_on_every_update_and_its_own_side_by_half() {
        let mut units = sonic_line();
        let before = units.map(|u| u.health);
        let mut combat = Combat::default();
        shoot(&mut combat, &mut units, &Relations::of_teams(&TEAMS));
        assert_eq!(combat.shots.len(), 1);
        // One wave is all this looks at.
        units[0].weapon = WeaponKind::Unarmed;
        run(&mut combat, &mut units, 1.0);
        assert!(combat.shots.is_empty(), "gone once it has gone its range");
        let lost = |i: usize| before[i] - units[i].health;
        // Sound_B's 900, Sound_W's 80% against Medium.
        let full = 900.0 * 0.8;
        // A tank's 25.6 and the wave's 16 to each side of its middle, at 20 an update, is four
        // or five strikes.
        let strikes = |i: usize, each: f32| {
            let strikes = lost(i) / each;
            assert!((strikes - strikes.round()).abs() < 0.01, "{i}: {strikes}");
            strikes.round() as u32
        };
        assert!(
            (5..=6).contains(&strikes(1, full)),
            "and one more at its aim"
        );
        assert!((4..=5).contains(&strikes(2, full)), "the one behind it too");
        assert!(
            (3..=4).contains(&strikes(3, full * 0.5)),
            "its own side by half, less long as it stands aside"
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
            shoot(&mut combat, &mut units, &Relations::of_teams(&TEAMS));
            assert_eq!(combat.shots[0].flown(), 0.0, "{role:?}");
            units[0].weapon = WeaponKind::Unarmed;
            let number = combat.shots[0].number;
            let mut longest = 0.0_f32;
            while let Some(wave) = combat.shots.iter().find(|shot| shot.number == number) {
                longest = longest.max(wave.flown());
                run(&mut combat, &mut units, 0.05);
            }
            // 20 an update, as far as it reaches.
            let reach = tiles * CELL_SIDE / 20.0 / UPDATES_PER_SECOND;
            assert!((longest - reach).abs() <= 0.08, "{role:?} flew {longest}");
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
        shoot(&mut combat, &mut units, &Relations::of_teams(&TEAMS));
        units[0].weapon = WeaponKind::Unarmed;
        run(&mut combat, &mut units, 1.0);
        assert_eq!(units[2].health, before[2], "beyond Sound_B's MaxRange 10");
        let lost = before[4] - units[4].health;
        assert!(
            lost > 0.0 && (lost % (900.0 * 0.02)).abs() < 0.5,
            "Earplugs take 2% of each strike: {lost}"
        );
    }

    #[test]
    fn a_sonic_wave_spares_its_own_side_by_half_but_not_its_allies() {
        let lost_by_friend = |owner: usize| {
            let mut units = sonic_line();
            units[3].owner = owner;
            let before = units[3].health;
            let mut combat = Combat::default();
            shoot(&mut combat, &mut units, &Relations::of_teams(&[0, 1, 0]));
            units[0].weapon = WeaponKind::Unarmed;
            for _ in 0..20 {
                let teams = Relations::of_teams(&[0, 1, 0]);
                combat.advance(&mut units, &teams, flat(), 0.05);
            }
            before - units[3].health
        };
        let own = lost_by_friend(0);
        assert!(own > 0.0);
        assert!((lost_by_friend(2) - own * 2.0).abs() < 1.0);
    }

    #[test]
    fn a_sonic_wave_strikes_as_often_however_the_time_is_cut() {
        let lost = |dt: f32| {
            let mut units = sonic_line();
            let before = units.map(|u| u.health);
            let mut combat = Combat::default();
            shoot(&mut combat, &mut units, &Relations::of_teams(&TEAMS));
            units[0].weapon = WeaponKind::Unarmed;
            for _ in 0..(1.0 / dt).round() as usize {
                combat.advance(&mut units, &Relations::of_teams(&TEAMS), flat(), dt);
            }
            [1, 2, 3].map(|i| (before[i] - units[i].health).round())
        };
        let once_an_update = lost(1.0 / UPDATES_PER_SECOND);
        for dt in [0.01, 1.0 / 60.0, 0.05, 0.1] {
            assert_eq!(lost(dt), once_an_update, "{dt}");
        }
    }

    #[test]
    fn the_fedaykin_fires_the_weaker_shorter_sonic_wave() {
        let mut fedaykin = Unit::for_test(0.0, 0.0, UnitKind::Infantry);
        (fedaykin.role, fedaykin.weapon) = (Role::FrAdvFremen, WeaponKind::Sonic);
        let bullet = bullet_of(&fedaykin);
        assert_eq!(bullet.damage, 238.0, "SoundInf_B");
        assert_eq!(reload_of(&fedaykin), 40.0);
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
        shoot(&mut combat, &mut units, &Relations::of_teams(&TEAMS));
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
        shoot(&mut combat, &mut units, &Relations::of_teams(&TEAMS));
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
        shoot(&mut combat, &mut units, &Relations::of_teams(&TEAMS));
        assert!(!units[1].alive && !units[0].alive);
        let shown = seen(&combat);
        assert_eq!(shown.iter().filter(|name| **name == "LaserHit").count(), 2);
    }

    #[test]
    fn a_laser_tank_on_an_elite_sardaukar_with_no_shield_only_hurts_him() {
        let mut units =
            laser_tank_facing(Role::ImAdvSardaukar, UnitKind::Infantry, WeaponKind::Laser);
        let health = units[1].health;
        let mut combat = Combat::default();
        shoot(&mut combat, &mut units, &Relations::of_teams(&TEAMS));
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
        assert_eq!((knife.damage, reload_of(&units[0])), (1000.0, 34.0));
        assert_eq!(units[0].range() / CELL_SIDE, 1.0, "Stab_B's MaxRange");
        units[1].x = 8.0 * CELL_SIDE;
        units[0].target = None;
        crate::units::advance(&mut units, flat(), &Relations::of_teams(&TEAMS), 0.04);
        assert_eq!(
            units[0].weapon,
            WeaponKind::Laser,
            "beyond his MaxRange of 5"
        );
        assert!(can_aim(&units[0], 100.0), "InfLaser_B is AntiAircraft");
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
        shoot(&mut combat, &mut units, &Relations::of_teams(&TEAMS));
        assert_eq!(combat.shots.len(), 1, "lobbed, its Trajectory");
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
                let (at, shooter) = (units[1].center(), fired_by(&units[0]));
                Combat::default().strike(
                    &mut units,
                    1,
                    at,
                    shooter,
                    1.0,
                    &Relations::of_teams(&TEAMS),
                );
            }
            assert!(units[1].leech.is_none(), "{role:?}");
            assert!(units[1].health < health, "{role:?} takes Leech_B's Damage");
        }
    }

    #[test]
    fn its_own_sides_fire_frees_a_vehicle_of_its_leech() {
        let mut units = leech_and_tank();
        {
            let (at, shooter) = (units[1].center(), fired_by(&units[0]));
            Combat::default().strike(
                &mut units,
                1,
                at,
                shooter,
                1.0,
                &Relations::of_teams(&TEAMS),
            );
        }
        let mut friend = units[1];
        (friend.id, friend.weapon) = (3, WeaponKind::Cannon);
        let mut units = [units[0], units[1], friend];
        // Two Assault cannon shots, 2 x 300 at Light's... enough to pass its Health of 200.
        for _ in 0..3 {
            let shooter = fired_by(&units[2]);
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

    #[test]
    fn a_firing_gun_lets_each_of_its_bullets_go_as_its_run_comes_to_it() {
        let mut units = [shooter(WeaponKind::Bullet), target_at(113.2, 2715.0)];
        units[1].health = 100_000.0;
        let teams = Relations::of_teams(&TEAMS);
        let mut combat = Combat::default();
        combat.open_fire(&mut units, 0, false, Aim::Unit(1));
        combat.volleys[0].shots = [(0.0, 0), (2.0 * UPDATE, 1), (4.0 * UPDATE, 0)].into();
        combat.volleys[0].lasts = 6.0 * UPDATE;
        let mut struck = Vec::new();
        for _ in 0..6 {
            let before = units[1].health;
            combat.play_volleys(&mut units, &teams, UPDATE);
            struck.push(units[1].health < before);
        }
        assert_eq!(struck, [true, false, true, false, true, false]);
        assert!(!combat.is_firing(&units[0], false), "its run is over");
        // With what it fires at gone, so is what is left of its run.
        combat.open_fire(&mut units, 0, false, Aim::Unit(1));
        units[1].alive = false;
        let blasts = combat.blasts.len();
        combat.play_volleys(&mut units, &teams, UPDATE);
        assert_eq!(combat.blasts.len(), blasts);
    }

    #[test]
    fn gas_strikes_on_every_update_of_its_way_and_lingers_where_it_was_aimed() {
        let bullet = Bullet::all().find(|bullet| bullet.lingers > 0).unwrap();
        assert!(bullet.continuous);
        let mut units = [shooter(WeaponKind::Gas), target_at(64.0, 2715.0)];
        units[1].health = 100_000.0;
        let (from, aim) = ((0.0, 12.0, 2715.0), (64.0, 12.0, 2715.0));
        let mut combat = Combat::default();
        let shooter = Shooter::of(&units[0], bullet);
        combat.launch(shooter, None, (from, (1.0, 0.0, 0.0)), aim, 64.0);
        let mut lost = Vec::new();
        while !combat.shots.is_empty() {
            let before = units[1].health;
            combat.fly_shots(&mut units, &Relations::of_teams(&TEAMS), flat(), UPDATE);
            lost.push(before - units[1].health);
        }
        let whole = bullet.damage_to(units[1].armour());
        let count = |of: f32| lost.iter().filter(|&&lost| (lost - of).abs() < 0.1).count();
        assert!(count(whole) >= 1, "{lost:?}");
        assert_eq!(count(whole * bullet.linger_share), bullet.lingers as usize);
    }

    #[test]
    fn explosions_scorch_the_square_they_go_off_on_deeper_and_deeper() {
        let mut combat = Combat::default();
        let at = (40.0, 0.0, 70.0);
        combat.show_explosion("ShellHit", at);
        let first = combat.craters[&(1, 2)];
        for _ in 0..200 {
            combat.show_explosion("DHBigExplosion", at);
        }
        assert!(combat.craters[&(1, 2)] > first);
        assert_eq!(combat.craters[&(1, 2)], u8::MAX, "and no deeper");
        assert_eq!(combat.craters.len(), 1);
    }

    #[test]
    fn a_trail_grows_to_its_rules_length_and_dies_away_once_its_missile_is_gone() {
        let bullet = Bullet::named("HEATADP_B").unwrap();
        let mut mine = as_role(Role::OrAdp, 0.0, 2715.0);
        mine.weapon = WeaponKind::Unarmed;
        let mut units = [mine];
        let (from, way) = ((0.0, 100.0, 2715.0), (1.0, 0.0, 0.0));
        let aim = (28.0 * 20.0, 100.0, 2715.0);
        let mut combat = Combat::default();
        combat.launch(Shooter::of(&mine, bullet), None, (from, way), aim, 0.0);
        let teams = Relations::of_teams(&TEAMS);
        let mut longest = 0;
        while let Some(shot) = combat.shots.first() {
            longest = longest.max(shot.trail().unwrap().points.len());
            combat.fly_shots(&mut units, &teams, flat(), UPDATE);
        }
        assert_eq!(longest, 8, "its MissileTrailLength");
        assert_eq!(combat.trails.len(), 1);
        run(&mut combat, &mut units, 8.0 * UPDATE + 0.05);
        assert!(combat.trails.is_empty());
    }

    #[test]
    fn a_splat_takes_the_place_of_one_there_and_burns_up_sooner_once_set_alight() {
        let ink = SplatRules::named("InkVineSplat").unwrap();
        let catapult = hk_ink_vine_facing_east();
        let shooter = Shooter::of(&catapult, WeaponKind::Mortar.bullet());
        let teams = Relations::of_teams(&TEAMS);
        let mut combat = Combat::default();
        let at = (1000.0, 0.0, 2715.0);
        combat.lay_splat(ink, at, shooter);
        combat.lay_splat(ink, (1010.0, 0.0, 2715.0), shooter);
        assert_eq!(combat.splats.len(), 1, "in its place");
        combat.lay_splat(ink, (1100.0, 0.0, 2715.0), shooter);
        assert_eq!(combat.splats.len(), 2);
        let flame = Shooter::of(&catapult, WeaponKind::Flame.bullet());
        combat.burst(&mut [], at, flame, 1.0, &teams);
        assert_eq!([0, 1].map(|n| combat.splats[n].lit), [true, false]);
        // It loses its Damage of 5 updates more on each.
        run(&mut combat, &mut [], ink.updates / 6.0 * UPDATE + 0.1);
        assert_eq!(combat.splats.len(), 1);
        assert!(!combat.splats[0].lit);
    }

    #[test]
    fn an_explosions_light_comes_up_in_four_updates_and_goes_out_in_twenty_eight() {
        let mut combat = Combat::default();
        combat.show_explosion("Explosion", (0.0, 0.0, 0.0));
        let mut blast = combat.blasts[0];
        let mut reach = |updates: f32| {
            blast.age = updates * UPDATE;
            blast.light().unwrap_or(0.0).round()
        };
        assert_eq!(
            [0.0, 2.0, 4.0, 18.0, 33.0].map(&mut reach),
            [0.0, 205.0, 410.0, 205.0, 0.0]
        );
    }

    #[test]
    fn a_hit_slows_a_machine_down_for_a_while() {
        let mut units = [target_at(0.0, 2715.0)];
        (units[0].role, units[0].kind) = (Role::AtTrike, UnitKind::Vehicle);
        units[0].health = units[0].max_health();
        let whole = units[0].speed();
        let shooter = fired_by(&units[0]);
        let teams = Relations::of_teams(&TEAMS);
        hit(
            &mut units,
            0,
            WeaponKind::Cannon,
            Shooter {
                id: 9,
                owner: 0,
                ..shooter
            },
            &teams,
        );
        assert!(units[0].speed() < whole);
        for _ in 0..101 {
            crate::units::advance(&mut units, flat(), &teams, UPDATE);
        }
        assert_eq!(units[0].speed(), whole);
    }

    #[test]
    fn what_is_lobbed_comes_down_among_buildings_and_what_flies_level_stops_at_them() {
        let building = Unit::for_test(200.0, 2715.0, UnitKind::Building);
        let units = [building];
        let mut combat = Combat::default();
        let catapult = hk_ink_vine_facing_east();
        for (weapon, height) in [
            (WeaponKind::Mortar, 0.0),
            (WeaponKind::Cannon, building.roof() / 2.0),
        ] {
            let from = (190.0, 20.0, 2715.0);
            let shooter = Shooter::of(&catapult, weapon.bullet());
            combat.launch(
                shooter,
                None,
                (from, (0.0, -1.0, 0.0)),
                (190.0, 0.0, 2715.0),
                0.0,
            );
            let mut shot = combat.shots.pop().unwrap();
            shot.at.1 = -17.0;
            assert!(shot.is_stopped(&units, flat()));
            assert_eq!(shot.at.1, height, "{weapon:?}");
            shot.at.1 = 20.0;
            assert_eq!(
                shot.is_stopped(&units, flat()),
                weapon == WeaponKind::Cannon
            );
        }
    }
}
