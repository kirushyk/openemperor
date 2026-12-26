//! The original game's own models, read off its disc when it is mounted, drawn in place of
//! ours for the machines, buildings and towers it has them for. They are measured in the
//! world's own coords; each looks to -z, with its up y and its right x. Each face takes the
//! colors its picture has under it, and the house color where the picture leaves room for it.

use super::Canvas;
use super::frontend;
use super::lettering::{self, Lettering};
use super::models::{Model, Paint, Place};
use crate::archive::{self, Archive};
use crate::battlefield::{self, CELL_SIDE, Terrain, View};
use crate::fog::Fog;
use crate::game::{CursorLook, Faction};
use crate::needed::{Needed, Source};
use crate::platform::{NO_PICTURE, Vertex, WorldVertex};
use crate::units::{
    CrateKind, DUMP_SECONDS, Debris, Deployment, EAT_SECONDS, Explosion, Flight, Frigate, Gender,
    HARVESTER_LOAD, Harvest, Mark, PORTAL_IN_SECONDS, PORTAL_OUT_SECONDS, Point, Prop, RisingWorm,
    Role, SurfaceWorm, Teleport, Unit, UnitKind, WallPiece, WormDoing, Wormsign, Wound,
};
use crate::vector::{cross, sub};
use crate::weapons::{
    BODY_SECONDS, BODY_SINK_SECONDS, Body, Burst, Cue, Cues, DEATH_HAND_SPLAT_SIZE, Effect, Gun,
    Made, ModelParticles, Mote, Noise, Posing, REVEAL_SECONDS, Ruin, SPLAT_SIZE, Show, Spectacle,
    Splat, Stain, Superweapon, Tornado, WeaponKind,
};
use crate::xbf::{self, Animation, Bending, Image, Object, Sequence, Slide};
pub(super) use crate::xbf::{point, times};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::path::Path;
use std::sync::OnceLock;

/// Where on the disc the index of the models' data file is, and the data file itself.
const CABINET: &str = "INSTALL/Game1.cab";
const INDEX: &str = "\\data\\3DDATA0001.RFH";
const DATA: &str = "INSTALL/DATA/3DDATA0001.RFD";
const TEXTURES: &str = "Textures\\";
/// The picture the original lays its spice on the ground with, and how it lays it, as its
/// `spice.ini` has it.
const SPICE: &str = "spicetga_32.tga";
/// How far from its middle each corner of a patch of spice is, give or take `SPICE_REACH_JITTER`.
const SPICE_REACH: f32 = 35.0;
const SPICE_REACH_JITTER: f32 = 15.0;
/// How far a patch may lie from the middle of its cell, either way along x and z.
const SPICE_SHIFT: f32 = 127.0 / 9.0;
/// How high over the ground under its middle a patch lies.
const SPICE_LIFT: f32 = 1.0;
/// How much spice each further patch on a cell takes, past the first.
const SPICE_PER_PATCH: u8 = 64;
/// Where on its picture each corner of a patch is.
const SPICE_CORNERS: [[f32; 2]; 3] = [[0.5, 0.0], [1.0, 1.0], [0.0, 1.0]];

/// The model of each role, for every house or for one, out of the data file.
const MODELS: &[(Role, Option<Faction>, &str)] = {
    use Faction::{Atreides, Harkonnen, Ordos};
    &[
        (Role::HkAssault, None, "Units\\HK_assault_H0.xbf"),
        (Role::AtRepairUnit, None, "Units\\AT_Repair_H0.xbf"),
        (Role::Mcv, None, "Units\\G_MCV_h0.xbf"),
        (Role::Harvester, None, "Units\\G_harvester_h0.XbF"),
        (Role::HkInkVine, None, "Units\\HK_Inkvine_H0.xbf"),
        (Role::HkMissile, None, "Units\\HK_missile_H0.xbf"),
        (Role::AtMongoose, None, "Units\\AT_mongoose_H0.xbf"),
        (Role::AtMinotaurus, None, "Units\\AT_minotaurus_H0.xbf"),
        (
            Role::AdvCarryall,
            Some(Atreides),
            "Units\\AT_Carryall_H0.xbf",
        ),
        (
            Role::AdvCarryall,
            Some(Harkonnen),
            "Units\\HK_Carryall_H0.xbf",
        ),
        (Role::AdvCarryall, Some(Ordos), "Units\\OR_Carryall_H0.xbf"),
        (Role::Carryall, None, "Units\\G_Carryall_H0.XbF"),
        (Role::HkAdp, None, "Units\\HK_airgun_H0.xbf"),
        (Role::AtAdp, None, "Units\\AT_drone_H0.xbf"),
        (Role::AtOrni, None, "Units\\AT_Ornithopter_H0.xbf"),
        (Role::HkGunship, None, "Units\\HK_Ornithopter_H0.xbf"),
        (Role::OrAdp, None, "Units\\OR_ADD_H0.xbf"),
        (Role::OrEits, None, "Units\\OR_EITS_H0.xbf"),
        (Role::AtTrike, None, "Units\\AT_Trike_H0.xbf"),
        (Role::HkBuzzsaw, None, "Units\\HK_buzzsaw_H0.xbf"),
        (Role::HkFlame, None, "Units\\HK_flame_H0.xbf"),
        (Role::HkDevastator, None, "Units\\HK_devastator_H0.xbf"),
        (Role::OrDustScout, None, "Units\\Or_DustScout_H0.xbf"),
        (Role::OrLaserTank, None, "Units\\OR_Lasertank_H0.XBF"),
        (Role::OrKobra, None, "Units\\OR_Kobra_H0.XBF"),
        (Role::OrApc, None, "Units\\Or_apc_H0.xbf"),
        (Role::AtApc, None, "Units\\AT_APC_H0.xbf"),
        (Role::Scout, Some(Atreides), "Units\\AT_Scout_H0.XBF"),
        (Role::Scout, Some(Harkonnen), "Units\\HK_Scout_H0.xbf"),
        (Role::Scout, Some(Ordos), "Units\\OR_Scout_H0.xbf"),
        (Role::Engineer, Some(Atreides), "Units\\AT_Engineer_H0.XBF"),
        (Role::Engineer, Some(Harkonnen), "Units\\HK_Engineer_H0.xbf"),
        (Role::Engineer, Some(Ordos), "Units\\OR_Engineer_H0.xbf"),
        (Role::AtInfantry, None, "Units\\AT_inf_H0.xbf"),
        (Role::AtSniper, None, "Units\\AT_Sniper_H0.XBF"),
        (Role::AtKindjal, None, "Units\\AT_Kindjal_H0.xbf"),
        (Role::HkLightInf, None, "Units\\HK_ltinf_H0.xbf"),
        (Role::HkTrooper, None, "Units\\HK_Trooper_H0.xbf"),
        (Role::HkFlamer, None, "Units\\HK_Flamer_H0.xbf"),
        (Role::OrChemical, None, "Units\\OR_Chemical_H0.xbf"),
        (Role::OrAaTrooper, None, "Units\\or_aatrooper_h0.xbf"),
        (Role::AtSonicTank, None, "Units\\at_sonictank_h0.xbf"),
        (Role::OrSaboteur, None, "Units\\OR_Saboteur_H0.xbf"),
        (Role::OrMortar, None, "Units\\OR_Mortar_H0.xbf"),
        (
            Role::AtRocketTurret,
            None,
            "Buildings\\AT_rocketturret_h0.XbF",
        ),
        (Role::AtPillbox, None, "Buildings\\AT_MGT_H0.xbf"),
        (Role::HkGunTurret, None, "Buildings\\HK_GunTurret_H0.XBF"),
        (
            Role::HkFlameTurret,
            None,
            "Buildings\\HK_flameturret_h0.XbF",
        ),
        (Role::OrGasTurret, None, "Buildings\\OR_gasturret_H0.XbF"),
        (
            Role::OrPopUpTurret,
            None,
            "Buildings\\OR_popupturret_H0.XBF",
        ),
        (
            Role::Outpost,
            Some(Atreides),
            "Buildings\\AT_OUTPOST_H0.XbF",
        ),
        (
            Role::Outpost,
            Some(Harkonnen),
            "Buildings\\hk_Outpost_H0.XBF",
        ),
        (Role::Outpost, Some(Ordos), "Buildings\\OR_Outpost_h0.XbF"),
        (
            Role::Barracks,
            Some(Atreides),
            "Buildings\\at_barracks_H0.xbf",
        ),
        (
            Role::Barracks,
            Some(Harkonnen),
            "Buildings\\HK_barracks_h0.XbF",
        ),
        (Role::Barracks, Some(Ordos), "Buildings\\OR_Barracks_H0.XBF"),
        (
            Role::Factory,
            Some(Atreides),
            "Buildings\\at_factory_H0.xbf",
        ),
        (
            Role::Factory,
            Some(Harkonnen),
            "Buildings\\HK_Factory_H0.xbf",
        ),
        (Role::Factory, Some(Ordos), "Buildings\\or_factory_H0.XBF"),
        (Role::Hanger, Some(Atreides), "Buildings\\at_hanger_H0.xbf"),
        (Role::Hanger, Some(Harkonnen), "Buildings\\hk_hanger_H0.xbf"),
        (Role::Hanger, Some(Ordos), "Buildings\\OR_Hanger_H0.xbf"),
        (
            Role::Helipad,
            Some(Atreides),
            "Buildings\\at_helipad_H0.XbF",
        ),
        (
            Role::Helipad,
            Some(Harkonnen),
            "Buildings\\hk_helipad_H0.XbF",
        ),
        (
            Role::Refinery,
            Some(Atreides),
            "Buildings\\at_refinery_h0.xbf",
        ),
        (
            Role::Refinery,
            Some(Harkonnen),
            "Buildings\\hk_refinery_H0.xbf",
        ),
        (Role::Refinery, Some(Ordos), "Buildings\\OR_refinery_H0.xbf"),
        (
            Role::Windtrap,
            Some(Atreides),
            "Buildings\\AT_Windtrap_H0.XbF",
        ),
        (
            Role::Windtrap,
            Some(Harkonnen),
            "Buildings\\HK_Windtrap_H0.XBF",
        ),
        (Role::Windtrap, Some(Ordos), "Buildings\\or_windtrap_H0.XbF"),
        (
            Role::LaWindtrap,
            Some(Atreides),
            "Buildings\\at_upgrdwindtrap_H0.xbf",
        ),
        (
            Role::LaWindtrap,
            Some(Harkonnen),
            "Buildings\\HK_upgrdwindtrap_H0.XBF",
        ),
        (
            Role::LaWindtrap,
            Some(Ordos),
            "Buildings\\or_upgrdwindtrap_H0.XbF",
        ),
        (
            Role::Smelter,
            Some(Atreides),
            "Buildings\\AT_Smelter_H0.XbF",
        ),
        (
            Role::Smelter,
            Some(Harkonnen),
            "Buildings\\HK_Smelter_H0.XBF",
        ),
        (Role::Smelter, Some(Ordos), "Buildings\\OR_Smelter_H0.XBF"),
        (
            Role::Prop(Prop::Barrel),
            None,
            "Buildings\\IN_barrel_h0.xbf",
        ),
        (Role::Prop(Prop::Drum), None, "Buildings\\IN_barrel1_h0.xbf"),
        (
            Role::Prop(Prop::FactoryFrigate),
            Some(Atreides),
            "Buildings\\AT_FactoryFrigate_H0.xbf",
        ),
        (
            Role::Prop(Prop::FactoryFrigate),
            Some(Ordos),
            "Buildings\\Or_FactoryFrigate_H0.xbf",
        ),
        (
            Role::Prop(Prop::FactoryFrigate),
            None,
            "Buildings\\HK_FactoryFrigate_H0.xbf",
        ),
        (
            Role::Prop(Prop::Spotlight),
            None,
            "Buildings\\GP_IN_Spotlight_H0.xbf",
        ),
        (
            Role::Prop(Prop::GreenSmoke),
            None,
            "Buildings\\GP_SFX_GreenSmoke_H0.xbf",
        ),
        (
            Role::Prop(Prop::CrawlerWreck),
            None,
            "Buildings\\IN_SandCrawlerWreck_h0.xbf",
        ),
        (
            Role::Prop(Prop::HarvesterWreck),
            None,
            "Buildings\\IN_HarvesterWreck_h0.xbf",
        ),
        (
            Role::Prop(Prop::BuggyWreck),
            None,
            "Buildings\\IN_BuggyWreck_h0.xbf",
        ),
        (
            Role::Prop(Prop::HungFigure),
            None,
            "Buildings\\AK_IN_hungfigure2_H0.xbf",
        ),
        (
            Role::Starport,
            Some(Atreides),
            "Buildings\\AT_StarPort_H0.XbF",
        ),
        (
            Role::Starport,
            Some(Harkonnen),
            "Buildings\\hk_starport_H0.XBF",
        ),
        (Role::Starport, Some(Ordos), "Buildings\\Or_StarPort_H0.XbF"),
        (Role::Palace(Atreides), None, "Buildings\\AT_Palace_H0.XbF"),
        (Role::Palace(Harkonnen), None, "Buildings\\hk_palace_h0.XBF"),
        (Role::Palace(Ordos), None, "Buildings\\OR_Palace_H0.XBF"),
        (Role::TlFleshVat, None, "Buildings\\TL_Fleshvat_H0.xbf"),
        (Role::IxResCentre, None, "Buildings\\IX_ResCentre_H0.xbf"),
        (Role::GuPalace, None, "Buildings\\GU_Palace_H0.xbf"),
        (Role::ImBarracks, None, "Buildings\\IM_Barracks_H0.xbf"),
        (Role::FrCamp, None, "Buildings\\FR_Camp_H0.xbf"),
        (Role::FrFremen, None, "Units\\FR_Fremen_H0.xbf"),
        (Role::FrAdvFremen, None, "Units\\FR_ADVFremen_H0.xbf"),
        (Role::HkGeneral, None, "Units\\HK_General_H0.XBF"),
        (
            Role::Civilian(Gender::Male),
            None,
            "Units\\IN_MaleCiv_H0.xbf",
        ),
        (
            Role::Civilian(Gender::Female),
            None,
            "Units\\IN_FemaleCiv_H0.xbf",
        ),
        (Role::ImSardaukar, None, "Units\\IM_Sardaukar_H0.xbf"),
        (Role::ImAdvSardaukar, None, "Units\\im_advsardaukar_h0.xbf"),
        (Role::TlLeech, None, "Units\\tl_leech_h0.xbf"),
        (Role::WormRider, None, "Units\\worm_h0.xbf"),
        (Role::TlContaminator, None, "Units\\TL_Contaminator_H0.xbf"),
        (Role::IxInfiltrator, None, "Units\\IX_Infiltrator_H0.xbf"),
        (Role::GuMaker, None, "Units\\GU_Maker_H0.xbf"),
        (Role::GuNiabTank, None, "Units\\gu_niabtank_h0.xbf"),
        (Role::OrDeviator, None, "Units\\or_deviator_h0.xbf"),
        (Role::IxProjector, None, "Units\\ix_radar_h0.xbf"),
    ]
};

/// The original's model of a tornado.
const TORNADO: &str = "Units\\IN_Tornado_H0.xbf";
/// The original's model of the starport's frigate, the rules' `[Frigate]`.
const FRIGATE: &str = "Units\\G_Frigate_H0.xbf";
/// The picture of the ink an inkvine catapult's shell leaves on the ground: the patch of its
/// `InkVineSplat`'s model, `InkVineHit.xbf`.
const INK: &str = "@inkvine.tga";
/// What the picture-in-picture is framed with, added over it (0x514a3d).
const RETICULE: &str = "reticule_64.tga";
/// The script that lays out the selection halo (0x602ff0, read at 0x4f8ac9).
const HALO_SCRIPT: &str = "health\\script.txt";
/// The least the halo floats over the top of its model: half a cell, ours, for GAME.EXE lays
/// it where the model's halo part is, which some models' tops reach through.
const HALO_CLEARANCE: f32 = CELL_SIDE / 2.0;
/// How much higher than they are wide a unit's chevrons hang over it, from their top
/// (0x4c724f).
const CHEVRONS_HANG: f32 = 1.5;
/// How many pieces each way the ink is laid in, to lie over the ground's rises and dips, and
/// how far above the ground.
const INK_PIECES: usize = 3;
const INK_LIFT: f32 = 0.5;

/// The palaces' superweapons as the disc has them: the Death Hand's missile, the rules'
/// `[HKDeathHand]`, and the `ExplosionType` of each, as the art list names it: the Death Hand's
/// `DHBigExplosion`, the Atreides palace's `ATPalaceBeam` and the hawk's `ATHawk`, the Ordos
/// palace's `ORPalaceLightning` and the lightning's `ORLightning`.
const DEATH_HAND: &str = "Units\\HK_Deathhand_H0.xbf";
const DEATH_HAND_BLAST: &str = "Explosion\\DHBigExplosion.xbf";
const HAWK_BEAM: &str = "Explosion\\ATpalacebeam.xbf";
const HAWK_STRIKE: &str = "Explosion\\athawkstrike.XBF";
const PALACE_LIGHTNING: &str = "Explosion\\ORpalacelightning.xbf";
const CHAOS_STRIKE: &str = "Explosion\\OrdosLightning.XBF";
/// The rules' explosions things go up in, as `ArtIni.txt` names their models.
const EXPLOSIONS: [(Explosion, &str); 5] = [
    (Explosion::Small, "Explosion\\SmallExplosion.xbf"),
    (Explosion::Normal, "Explosion\\explosion.XBF"),
    (Explosion::Mid, "Explosion\\MidExplosion.xbf"),
    (Explosion::Big, "Explosion\\BigExplosion.xbf"),
    (Explosion::Aerial, "Explosion\\AerialExplosion.xbf"),
];
/// The marks they put on what they strike: the rules' `HawkEffect`, the same `HawkHit.xbf` at
/// every size, and `ChaosEffect`, `SFX_Chaos_2` small to `SFX_Chaos_0` large.
const HAWK_MARK: &str = "Explosion\\Hawkhit.xbf";
const CHAOS_MARKS: [&str; 3] = [
    "Explosion\\SFX_Chaos_2.xbf",
    "Explosion\\SFX_Chaos_1.xbf",
    "Explosion\\SFX_Chaos_0.xbf",
];
/// The picture of the radiation the Death Hand leaves on the ground: the patch of its
/// `DeathHandSplat`'s model, `deathhandsplat.xbf`.
const STAIN: &str = "deathhandhit2.tga";
/// The picture of the wall round a selected tower's range, which GAME.EXE paints it with
/// (0x51d5c1).
const RANGE_WALL: &str = "systemrange_32.tga";
/// The part of the Harkonnen palace's model that is the warhead it raises, which the Death
/// Hand leaves from.
const WARHEAD: &str = "HK_warhead";
/// The run of a palace's model that opens it to let its superweapon out.
const MOVE_START: &str = "Move Start";
/// The run of a model standing still.
const STATIONARY: &str = "Stationary";
/// The run of a palace's model that closes it again once its superweapon has gone.
const MOVE_STOP: &str = "Move Stop";

/// The original's models of the sandworms: the rules' `[SurfaceWorm]`, and `[BigWorm]`, which
/// comes up from below.
const SURFACE_WORM: &str = "Units\\IN_SurfaceWorm_H0.xbf";
const BIG_WORM: &str = "Units\\IN_BigWorm_H0.xbf";
/// The original's wormsigns, the rules' `WormSign0` to `WormSign3`.
const WORMSIGNS: [&str; 4] = [
    "Explosion\\SFX_Wormsign_0.xbf",
    "Explosion\\SFX_Wormsign_1.xbf",
    "Explosion\\SFX_Wormsign_2.xbf",
    "Explosion\\SFX_Wormsign_3.xbf",
];

/// How a gun's shots look, as the rules give it for the unit, by the rules' name of it and, for
/// one with two guns, the weapon: its turret's `TurretMuzzleFlash`, its bullet's model in
/// flight as the art list names it, for a bullet that flies, and its bullet's `ExplosionType`
/// where it hits; each as the disc's model of it.
struct GunLook {
    unit: &'static str,
    weapon: Option<WeaponKind>,
    muzzle: Option<&'static str>,
    bullet: Option<&'static str>,
    hit: Option<&'static str>,
}

const MUZZLE1: Option<&str> = Some("Explosion\\muzzle1.xbf");
const MUZZLE2: Option<&str> = Some("Explosion\\muzzle2.xbf");
const MUZZLE3: Option<&str> = Some("Explosion\\muzzle3.xbf");
const SMALL_MUZZLE: Option<&str> = Some("Explosion\\smuzz2.xbf");
const MISSILE: Option<&str> = Some("Bullets\\missile.xbf");
const SHELL: Option<&str> = Some("Bullets\\shell.xbf");
const TRAIL_MISSILE: Option<&str> = Some("Bullets\\trailmissile.xbf");
const DEV_PLASMA: Option<&str> = Some("Bullets\\devplasma.xbf");
const SONIC: Option<&str> = Some("Bullets\\lsonic.xbf");
const MISSILE_HIT: Option<&str> = Some("Explosion\\missilehit.xbf");
const SHELL_HIT: Option<&str> = Some("Explosion\\shellhit.xbf");
const MG_HIT: Option<&str> = Some("Explosion\\mghit.xbf");
const BLOOD: Option<&str> = Some("Explosion\\bloodsplat.xbf");
const DEVIATE_HIT: Option<&str> = Some("Explosion\\deviatehit.xbf");

const fn look(
    unit: &'static str,
    weapon: Option<WeaponKind>,
    muzzle: Option<&'static str>,
    bullet: Option<&'static str>,
    hit: Option<&'static str>,
) -> GunLook {
    GunLook {
        unit,
        weapon,
        muzzle,
        bullet,
        hit,
    }
}

#[rustfmt::skip]
const GUN_LOOKS: [GunLook; 53] = [
    look("HKGunTurret", None, MUZZLE3, None, MG_HIT),
    look("ATPillBox", None, None, None, MG_HIT),
    look("ATRocketTurret", None, MUZZLE3, MISSILE, MISSILE_HIT),
    look("ORPopUpTurret", None, Some("Explosion\\gplasglow.xbf"), Some("Bullets\\gplasbolt.xbf"), SHELL_HIT),
    look("ORGasTurret", None, MUZZLE3, Some("Bullets\\gasgrenade.xbf"), DEVIATE_HIT),
    look("TLTurret", None, MUZZLE3, None, MG_HIT),
    look("IXMegaCannon", None, Some("Explosion\\ixplasmaflash.xbf"), Some("Bullets\\ixplasma.xbf"), None),
    look("GUMegaCannon", None, Some("Explosion\\guplasmaflash.xbf"), Some("Bullets\\guplasma.xbf"), None),
    look("ATKindjal", Some(WeaponKind::Pistol), None, None, MG_HIT),
    look("ATKindjal", None, MUZZLE2, None, SHELL_HIT),
    look("ATInfantry", None, SMALL_MUZZLE, None, MG_HIT),
    look("ATSniper", None, SMALL_MUZZLE, None, Some("Explosion\\sniperhit.xbf")),
    look("HKLightInf", None, None, None, MG_HIT),
    look("HKTrooper", None, MUZZLE2, MISSILE, MISSILE_HIT),
    look("HKEngineer", None, None, None, MG_HIT),
    look("ORMortar", Some(WeaponKind::Pistol), None, None, MG_HIT),
    look("ORMortar", None, None, Some("Bullets\\mortarshell.xbf"), None),
    look("ORAATrooper", None, MUZZLE2, MISSILE, MISSILE_HIT),
    look("ATGeneral", None, None, None, MG_HIT),
    look("DukeAchillus", None, None, None, MG_HIT),
    look("IMGeneral", None, None, None, SHELL_HIT),
    look("ATMilitia", None, SMALL_MUZZLE, None, MG_HIT),
    look("HKDevastator", Some(WeaponKind::Rockets), MUZZLE2, MISSILE, MISSILE_HIT),
    look("HKDevastator", None, Some("Explosion\\devmuzzle.xbf"), DEV_PLASMA, SHELL_HIT),
    look("HKMissile", None, MUZZLE3, MISSILE, MISSILE_HIT),
    look("HKAssault", None, MUZZLE2, None, SHELL_HIT),
    look("HKBuzzsaw", None, MUZZLE1, None, MG_HIT),
    look("HKGunship", None, None, TRAIL_MISSILE, MISSILE_HIT),
    look("HKADP", None, MUZZLE3, None, MG_HIT),
    look("HKInkVine", None, None, Some("Bullets\\inkvinebullet.xbf"), Some("Explosion\\inkvinesplat.xbf")),
    look("ATTrike", None, MUZZLE1, None, MG_HIT),
    look("ATAPC", None, MUZZLE1, None, MG_HIT),
    look("ATMongoose", None, MUZZLE3, MISSILE, MISSILE_HIT),
    look("ATOrni", None, None, TRAIL_MISSILE, MISSILE_HIT),
    look("ATADP", None, None, Some("Bullets\\ormissile.xbf"), MISSILE_HIT),
    look("ATSonicTank", None, Some("Explosion\\sonicflash.xbf"), SONIC, None),
    look("ATMinotaurus", None, MUZZLE3, SHELL, None),
    look("ORLaserTank", None, Some("Explosion\\ltmuzzle.xbf"), None, SHELL_HIT),
    look("ORDustScout", None, MUZZLE1, None, MG_HIT),
    look("ORAPC", None, MUZZLE3, MISSILE, None),
    look("ORKobra", None, MUZZLE2, SHELL, None),
    look("ORADP", None, None, Some("Bullets\\ormissile.xbf"), MISSILE_HIT),
    look("OREITS", None, None, Some("Bullets\\eitsbomb.xbf"), SHELL_HIT),
    look("ORDeviator", None, MUZZLE3, Some("Bullets\\gasrocket.xbf"), DEVIATE_HIT),
    look("TLLeech", None, None, Some("Bullets\\leechbullet.xbf"), BLOOD),
    look("TLContaminator", None, None, None, BLOOD),
    look("IXProjector", None, MUZZLE1, None, MG_HIT),
    look("IMSardaukar", None, None, None, MG_HIT),
    look("IMTank", None, MUZZLE2, None, SHELL_HIT),
    look("IMADVSardaukar", None, None, None, SHELL_HIT),
    look("FRFremen", None, SMALL_MUZZLE, None, None),
    look("FRADVFremen", None, None, SONIC, None),
    look("GUNIAP", None, None, DEV_PLASMA, MISSILE_HIT),
];

/// The look of the gun a shot came from, if the rules give it one.
fn gun_look(gun: Gun) -> Option<&'static GunLook> {
    let name = match gun.role {
        Role::Extra(extra) => extra.rules_name().to_string(),
        role => role.rules_name(gun.house),
    };
    GUN_LOOKS.iter().find(|look| {
        look.unit.eq_ignore_ascii_case(&name) && look.weapon.is_none_or(|w| w == gun.weapon)
    })
}

/// Whether a model is a shot's, a flash's or a hit's, all of whose glowing faces show.
fn is_effect(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("bullets\\") || name.starts_with("explosion\\")
}

/// The picture on the build button of each role, for every house or for one, and the grey one
/// it shows while it cannot be made, as the original's `ArtIni.txt` names them. Ordos have no
/// helipad on the disc.
const ICONS: &[(Role, Option<Faction>, &str, &str)] = {
    use Faction::{Atreides, Harkonnen, Ordos};
    &[
        (Role::Scout, Some(Atreides), "AT_Scout", "grey_AT_Scout"),
        (Role::Scout, Some(Harkonnen), "HK_Scout", "grey_HK_Scout"),
        (Role::Scout, Some(Ordos), "OR_Scout", "grey_OR_Scout"),
        (
            Role::Engineer,
            Some(Atreides),
            "AT_Engineer",
            "Grey_AT_Engineer",
        ),
        (
            Role::Engineer,
            Some(Harkonnen),
            "HK_Engineer",
            "Grey_HK_Engineer",
        ),
        (
            Role::Engineer,
            Some(Ordos),
            "OR_Engineer",
            "Grey_OR_Engineer",
        ),
        (Role::AtInfantry, None, "AT_Inf", "grey_AT_Inf"),
        (Role::AtSniper, None, "AT_Sniper", "grey_AT_Sniper"),
        (Role::AtKindjal, None, "AT_DeployInf", "grey_AT_DeployInf"),
        (Role::HkLightInf, None, "HK_LightInf", "grey_HK_LightInf"),
        (Role::HkTrooper, None, "HK_Trooper", "grey_HK_Trooper"),
        (Role::HkFlamer, None, "HK_Flamer", "grey_HK_Flamer"),
        (Role::OrChemical, None, "OR_Chemical", "Grey_OR_Chemical"),
        (Role::OrAaTrooper, None, "OR_AATrooper", "Grey_OR_AATrooper"),
        (Role::AtSonicTank, None, "AT_SonicTank", "grey_AT_SonicTank"),
        (Role::OrSaboteur, None, "OR_Saboteur", "Grey_OR_Saboteur"),
        (Role::OrMortar, None, "OR_mortar", "grey_OR_mortar"),
        (Role::AtTrike, None, "At_Trike", "grey_AT_Trike"),
        (Role::AtRepairUnit, None, "AT_Repair", "grey_AT_Repair"),
        (Role::AtMongoose, None, "At_Mongoose", "grey_AT_Mongoose"),
        (
            Role::AtMinotaurus,
            None,
            "At_Minotaurus",
            "grey_AT_Minotaurus",
        ),
        (Role::AtApc, None, "AT_APC", "grey_AT_APC"),
        (Role::AtOrni, None, "AT_Ornithopter", "grey_AT_Ornithopter"),
        (Role::AtAdp, None, "AT_Drone", "grey_AT_Drone"),
        (Role::HkAssault, None, "HK_AsTank", "grey_HK_AsTank"),
        (Role::HkInkVine, None, "HK_InkVine", "grey_HK_InkVine"),
        (
            Role::HkMissile,
            None,
            "HK_MissileTank",
            "grey_HK_MissileTank",
        ),
        (Role::HkBuzzsaw, None, "HK_BuzzSaw", "grey_HK_BuzzSaw"),
        (Role::HkFlame, None, "HK_FlameTank", "grey_HK_FlameTank"),
        (
            Role::HkDevastator,
            None,
            "HK_Devestator",
            "grey_HK_Devestator",
        ),
        (Role::HkGunship, None, "HK_Gunship", "grey_HK_Gunship"),
        (Role::HkAdp, None, "HK_Airgun", "grey_HK_Airgun"),
        (Role::OrDustScout, None, "OR_DustScout", "grey_OR_DustScout"),
        (Role::OrLaserTank, None, "OR_LaserTank", "grey_OR_LaserTank"),
        (Role::OrApc, None, "OR_APC", "grey_OR_APC"),
        (Role::OrKobra, None, "OR_Kobra", "grey_OR_Kobra"),
        (Role::OrEits, None, "OR_EITS", "grey_OR_EITS"),
        (Role::OrAdp, None, "OR_ADD", "grey_OR_ADD"),
        (
            Role::AdvCarryall,
            Some(Atreides),
            "AT_ADVCarryall",
            "grey_AT_ADVCarryall",
        ),
        (
            Role::AdvCarryall,
            Some(Harkonnen),
            "HK_ADVCarryall",
            "grey_HK_ADVCarryall",
        ),
        (
            Role::AdvCarryall,
            Some(Ordos),
            "OR_ADVCarryall",
            "grey_OR_ADVCarryall",
        ),
        (Role::Carryall, None, "G_Carryall", "grey_G_Carryall"),
        (Role::Mcv, None, "G_MCV", "grey_G_MCV"),
        (Role::Harvester, None, "G_Harvester", "grey_G_Harvester"),
        (
            Role::Barracks,
            Some(Atreides),
            "AT_Barracks",
            "grey_AT_Barracks",
        ),
        (
            Role::Barracks,
            Some(Harkonnen),
            "HK_Barraks",
            "grey_HK_Barraks",
        ),
        (
            Role::Barracks,
            Some(Ordos),
            "OR_Barracks",
            "grey_OR_Barracks",
        ),
        (
            Role::Factory,
            Some(Atreides),
            "AT_Factory",
            "grey_AT_Factory",
        ),
        (
            Role::Factory,
            Some(Harkonnen),
            "HK_Factory",
            "grey_HK_Factory",
        ),
        (Role::Factory, Some(Ordos), "OR_Factory", "grey_OR_Factory"),
        (Role::Hanger, Some(Atreides), "AT_Hanger", "grey_AT_Hanger"),
        (
            Role::Hanger,
            Some(Harkonnen),
            "HK_Hang_ico",
            "grey_HK_Hang_ico",
        ),
        (Role::Hanger, Some(Ordos), "OR_Hanger", "grey_OR_Hanger"),
        (
            Role::Helipad,
            Some(Atreides),
            "AT_Helipad",
            "grey_AT_Helipad",
        ),
        (
            Role::Helipad,
            Some(Harkonnen),
            "HK_Helipad",
            "grey_HK_Helipad",
        ),
        (
            Role::Outpost,
            Some(Atreides),
            "AT_Outpost",
            "grey_AT_Outpost",
        ),
        (
            Role::Outpost,
            Some(Harkonnen),
            "HK_Outpost",
            "grey_HK_Outpost",
        ),
        (Role::Outpost, Some(Ordos), "OR_Outpost", "grey_OR_Outpost"),
        (
            Role::Refinery,
            Some(Atreides),
            "AT_Refinery",
            "grey_AT_Refinery",
        ),
        (
            Role::Refinery,
            Some(Harkonnen),
            "HK_Refinery",
            "grey_HK_Refinery",
        ),
        (
            Role::Refinery,
            Some(Ordos),
            "OR_Refinery",
            "grey_OR_Refinery",
        ),
        (Role::Palace(Atreides), None, "AT_Palace", "grey_AT_Palace"),
        (Role::Palace(Harkonnen), None, "HK_Palace", "grey_HK_Palace"),
        (Role::Palace(Ordos), None, "OR_Palace", "grey_OR_Palace"),
        (Role::AtPillbox, None, "AT_Pillbox", "grey_AT_Pillbox"),
        (
            Role::AtRocketTurret,
            None,
            "AT_RocketTurret",
            "grey_AT_RocketTurret",
        ),
        (
            Role::HkFlameTurret,
            None,
            "HK_FlameTurret",
            "grey_HK_FlameTurret",
        ),
        (Role::HkGunTurret, None, "HK_GunTurret", "grey_HK_GunTurret"),
        (Role::OrGasTurret, None, "OR_gasturret", "grey_OR_gasturret"),
        (
            Role::OrPopUpTurret,
            None,
            "OR_popupturret",
            "grey_OR_popupturret",
        ),
        (
            Role::Windtrap,
            Some(Atreides),
            "AT_Windtrap",
            "grey_AT_Windtrap",
        ),
        (
            Role::Windtrap,
            Some(Harkonnen),
            "HK_Windtrap",
            "grey_HK_Windtrap",
        ),
        (
            Role::Windtrap,
            Some(Ordos),
            "OR_Windtrap",
            "grey_OR_Windtrap",
        ),
        // The disc keeps only these of the large windtrap's and the smelter's: none of the
        // Atreides' large windtrap, and only the grey of the Ordos' two.
        (
            Role::LaWindtrap,
            Some(Harkonnen),
            "HK_UpgWTrap",
            // The disc has no grey one.
            "HK_UpgWTrap",
        ),
        (
            Role::Smelter,
            Some(Atreides),
            "AT_Smelter",
            "Grey_AT_Smelter",
        ),
        (
            Role::Smelter,
            Some(Harkonnen),
            "HK_Smelter",
            "grey_HK_Smelter",
        ),
        (
            Role::Starport,
            Some(Atreides),
            "AT_StarPort",
            "grey_AT_StarPort",
        ),
        (
            Role::Starport,
            Some(Harkonnen),
            "HK_StarPort",
            "grey_HK_StarPort",
        ),
        (
            Role::Starport,
            Some(Ordos),
            "OR_StarPort",
            "grey_OR_StarPort",
        ),
        // Every house's, as the original's ArtIni.txt has it.
        (Role::Wall, None, "HK_Wall", "grey_HK_Wall"),
        (Role::TlFleshVat, None, "TL_FleshVat", "grey_TL_FleshVat"),
        (Role::IxResCentre, None, "IX_ResCentre", "grey_IX_ResCentre"),
        (Role::GuPalace, None, "GU_Palace", "Grey_Gu_Palace"),
        (Role::ImBarracks, None, "IM_Barracks", "Grey_IM_Barracks"),
        (Role::FrCamp, None, "FR_Camp", "Grey_FR_Camp"),
        (
            Role::TlContaminator,
            None,
            "TL_Contaminator",
            "grey_TL_Contaminator",
        ),
        (
            Role::IxInfiltrator,
            None,
            "IX_Infiltrator",
            "grey_IX_Infiltrator",
        ),
        (Role::GuMaker, None, "GU_Maker", "grey_GU_Maker"),
        (Role::GuNiabTank, None, "GU_NIABTank", "grey_GU_NIABTank"),
        (Role::OrDeviator, None, "OR_Deviator", "grey_OR_Deviator"),
        // Its `ArtIni` gives it the radar's icons, as its model.
        (Role::IxProjector, None, "IX_Radar", "grey_IX_Radar"),
        (Role::ImSardaukar, None, "IM_Sardaukar", "grey_IM_Sardaukar"),
        (
            Role::ImAdvSardaukar,
            None,
            "IM_ADVSardaukar",
            "grey_IM_ADVSardaukar",
        ),
        (Role::FrFremen, None, "FR_Fremen", "Grey_FR_Fremen"),
        (Role::TlLeech, None, "TL_Leech", "grey_TL_Leech"),
        (Role::FrAdvFremen, None, "FR_ADVFremen", "grey_FR_ADVFremen"),
    ]
};

/// The buttons of the palaces' superweapons, lit and grey, as the original's `ArtIni.txt`
/// names them.
const SUPERWEAPON_ICONS: [(Superweapon, &str, &str); 3] = [
    (
        Superweapon::HkDeathHand,
        "HK_DeathHand",
        "grey_HK_DeathHand",
    ),
    (Superweapon::AtHawkWeapon, "AT_Hawk", "grey_AT_Hawk"),
    (Superweapon::OrBeamWeapon, "OR_Chaos", "grey_OR_Chaos"),
];

/// The build buttons of what only the Upgrades menu shows, for each house: the pad a refinery
/// gains, the original's RefineryDock, and the construction yard, lit and grey.
const UPGRADE_ICONS: [(Faction, [(&str, &str); 2]); 3] = [
    (
        Faction::Atreides,
        [
            ("AT_RefineryPAD", "grey_AT_RefineryPAD"),
            ("Ico2_acy", "grey_Ico2_acy"),
        ],
    ),
    (
        Faction::Harkonnen,
        [
            ("HK_RefineryPAD", "grey_HK_RefineryPAD"),
            ("Ico2_hcy", "grey_Ico2_hcy"),
        ],
    ),
    (
        Faction::Ordos,
        [
            ("OR_RefineryPAD", "grey_OR_RefineryPAD"),
            ("ORico2_acy", "grey_ORico2_acy"),
        ],
    ),
];

/// What the name of the turret a soldier fires from once dug in has in it.
const DUG_IN_TURRET: &str = "::1";
/// How far a gun a soldier sets up moves about at most, in its model's units: it only recoils.
const SET_UP_GUN_STILL: f32 = 8.0;
/// What the name of a searchlight's beam has in it.
const SEARCHLIGHT: &str = "spotlight";

/// The part of a Kobra's model that swings its raised cannon round.
const SWIVEL: &str = "gunpivot";

/// Each house's pieces of wall, in the order of `WallPiece`: named as the disc's models of
/// them are, its `Xaf` and then "", "_End", "_Middle", "_Corner", "_TJoin" or "_Cross" before
/// the detail and damage letters.
const WALLS: [(Faction, [&str; 6]); 3] = [
    (
        Faction::Atreides,
        [
            "Buildings\\AT_Wall_H0.xbf",
            "Buildings\\AT_Wall_End_H0.xbf",
            "Buildings\\AT_Wall_Middle_H0.xbf",
            "Buildings\\AT_Wall_Corner_H0.xbf",
            "Buildings\\AT_Wall_TJoin_H0.xbf",
            "Buildings\\AT_Wall_Cross_H0.xbf",
        ],
    ),
    (
        Faction::Harkonnen,
        [
            "Buildings\\HK_Wall_H0.xbf",
            "Buildings\\HK_Wall_End_H0.xbf",
            "Buildings\\HK_Wall_Middle_H0.xbf",
            "Buildings\\HK_Wall_Corner_H0.xbf",
            "Buildings\\HK_Wall_TJoin_H0.xbf",
            "Buildings\\HK_Wall_Cross_H0.xbf",
        ],
    ),
    (
        Faction::Ordos,
        [
            "Buildings\\OR_Wall_H0.xbf",
            "Buildings\\OR_Wall_End_H0.xbf",
            "Buildings\\OR_Wall_Middle_H0.xbf",
            "Buildings\\OR_Wall_Corner_H0.xbf",
            "Buildings\\OR_Wall_TJoin_H0.xbf",
            "Buildings\\OR_Wall_Cross_H0.xbf",
        ],
    ),
];

/// The original's model of each kind of scenery, by the rules' name for it.
#[rustfmt::skip]
/// The disc's models of the rules' extra kinds, by their rules' names.
const EXTRAS: &[(&str, &str)] = &[
    ("INYak", "Units\\in_yak_h0.xbf"),
    ("INYakHauder", "Units\\in_yakhauder_h0.xbf"),
    ("INYakRider", "Units\\in_yakrider_h0.xbf"),
    ("ATGeneral", "Units\\at_general_h0.xbf"),
    ("ATMilitia", "Units\\at_militia_h0.xbf"),
    ("ATINBrancastle", "Buildings\\at_in_brancastle_h0.xbf"),
    ("BeaconFlare", "Buildings\\beaconflare_h0.xbf"),
    ("FakeHarvester", "Units\\g_harvester_h0.xbf"),
    ("GURefinery", "Buildings\\gu_refinery_h0.xbf"),
    ("GUScavenger", "Units\\G_Scavenger_H0.xbf"),
    ("IMTank", "Units\\IN_IM_Tank_H0.xbf"),
    ("IMAPC", "Units\\IN_IM_APC_H0.xbf"),
    ("ORGeneral", "Units\\OR_General_H0.XBF"),
    ("GUAdvisor", "Units\\GU_Man_H0.XBF"),
    ("CubScout", "Units\\HK_Scout_H0.xbf"),
    ("IMDropShip", "Units\\IM_DropShip_H0.XBF"),
    ("TLINFlyer", "Units\\TL_IN_Flyer_H0.xbf"),
    ("StuntFrigate", "Units\\G_Frigate_H0.xbf"),
    ("Frigate", "Units\\G_Frigate_H0.xbf"),
    ("HKINStepHouse", "Buildings\\HK_IN_Stephouse_H0.xbf"),
    ("HKINRockHouse", "Buildings\\HK_IN_RockHouse_h0.xbf"),
    ("HKINPyramid", "Buildings\\HK_IN_Pyramid_H0.xbf"),
    ("HKINHexhouse", "Buildings\\HK_IN_Hexhouse_H0.xbf"),
    ("HKINHammock", "Buildings\\HK_IN_Hammock_H0.xbf"),
    ("ORINOuthouse", "Buildings\\OR_IN_OutHouse_H0.xbf"),
    ("ORINSnakehouse", "Buildings\\OR_IN_Snake_H0.xbf"),
    ("ATINEagleHouse", "Buildings\\AT_IN_EagleHouse_H0.xbf"),
    ("Ship", "Buildings\\CN_IN_Ship_H0.xbf"),
    ("AKINSilo", "Buildings\\AK_IN_Silo_H0.xbf"),
    ("GUWormhead", "Buildings\\gu_wormhead_h0.xbf"),
    ("GUbubble", "Buildings\\gu_bubble_h0.xbf"),
    ("Guglasstank", "Buildings\\gu_glasstank_h0.xbf"),
    ("GUMegaCannon", "Buildings\\in_gu_megacannon_h0.xbf"),
    ("GUNIAP", "Units\\gu_in_niap_h0.xbf"),
    ("GUpyramid", "Buildings\\gu_pyramid_h0.xbf"),
    ("IMGeneral", "Units\\im_general_h0.xbf"),
    ("IMMonument", "Buildings\\im_monument_h0.xbf"),
    ("INBuggy", "Units\\in_buggy_h0.xbf"),
    ("INFRBiker", "Units\\in_fr_biker_h0.xbf"),
    ("INGUJackelHouse", "Buildings\\in_gu_jackelhouse_h0.xbf"),
    ("INIMShed", "Buildings\\in_im_shed_h0.xbf"),
    ("INIMShed2", "Buildings\\in_im_shed2_h0.xbf"),
    ("INIXDome", "Buildings\\in_ix_dome_h0.xbf"),
    ("INIXTower", "Buildings\\in_ix_tower_h0.xbf"),
    ("INIXTower2", "Buildings\\in_ix_tower2_h0.xbf"),
    ("INIXTransport", "Units\\in_ix_transport_h0.xbf"),
    ("INMedicalVehicle", "Units\\in_medical_h0.xbf"),
    ("INSandCrawler", "Units\\in_sandcrawler_h0.xbf"),
    ("INTLTransport", "Units\\in_tl_transport_h0.xbf"),
    ("INTLWalker", "Units\\in_tl_walker_h0.xbf"),
    ("INTLWindtrap", "Buildings\\in_tl_windtrap_h0.xbf"),
    ("IXMegaCannon", "Buildings\\in_ix_megacannon_h0.xbf"),
    ("IXWall", "Buildings\\ix_wall_h0.xbf"),
    ("IXRefinery", "Buildings\\ix_refinery_h0.xbf"),
    ("IXScientist", "Units\\ix_scientist_h0.xbf"),
    ("IXSlave", "Units\\ix_slave_h0.xbf"),
    ("IXWindtrap", "Buildings\\ix_windtrap_h0.xbf"),
    ("SMQuad", "Units\\sm_quad_h0.xbf"),
    ("StuntATADVCarryall", "Units\\at_carryall_h0.xbf"),
    ("TLINGreenhouse", "Buildings\\tl_in_greenhouse_h0.xbf"),
    ("TLScientist", "Units\\tl_scientist_h0.xbf"),
    ("TLTurret", "Buildings\\tl_turret_h0.xbf"),
    ("Whale", "Buildings\\cn_in_whale_h0.xbf"),
    // The art gives the Duke the Atreides general's model.
    ("DukeAchillus", "Units\\at_general_h0.xbf"),
];

const SCENERY: &[(&str, &str)] = &[
    ("AKINDrKynes", "Buildings\\AK_IN_DrKynes_H0.xbf"),
    ("AKINNoddingDonkey", "Buildings\\AK_IN_NoddingDonkey_H0.xbf"),
    ("AKINhungfigure", "Buildings\\AK_IN_hungfigure_H0.xbf"),
    ("AKINhungfigure3", "Buildings\\AK_IN_hungfigure3_H0.xbf"),
    ("AKINhungfigure4", "Buildings\\AK_IN_hungfigure4_H0.xbf"),
    ("ATINHouse2", "Buildings\\AT_IN_house2_H0.xbf"),
    ("ATINHouse3", "Buildings\\AT_IN_house3_H0.xbf"),
    ("ATINHouse4", "Buildings\\AT_IN_house4_H0.xbf"),
    ("ATINStPauls", "Buildings\\AT_IN_Stpauls_H0.xbf"),
    ("ATINSultan", "Buildings\\AT_IN_Sultan_H0.xbf"),
    ("BirdBuilding", "Buildings\\AK_IN_Vultures_H0.xbf"),
    ("CNINATTree", "Buildings\\CN_IN_ATTree_H0.Xbf"),
    ("CNINATTree2", "Buildings\\CN_IN_ATTree2_H0.xbf"),
    ("CNINATTree3", "Buildings\\CN_IN_ATTree3_H0.xbf"),
    ("CNINATTree4", "Buildings\\CN_IN_ATTree4_H0.xbf"),
    (
        "GPSFXGreensmokeNL",
        "Buildings\\GP_SFX_GreenSmoke_NL_H0.xbf",
    ),
    ("GPSFXLavasmoke", "Buildings\\GP_SFX_LavaSmoke_H0.xbf"),
    ("GPSFXLavasmokeNL", "Buildings\\GP_SFX_LavaSmoke_NL_H0.xbf"),
    ("HKINApartments", "Buildings\\HK_IN_Apartments_H0.xbf"),
    ("HKINGiediRef", "Buildings\\HK_IN_house_H0.xbf"),
    ("HKINHouse", "Buildings\\HK_IN_house_H0.xbf"),
    ("HKINHouse2", "Buildings\\HK_IN_house2_H0.xbf"),
    ("HKINHouse3", "Buildings\\HK_IN_house3_H0.xbf"),
    ("HKINHouse5", "Buildings\\HK_IN_house5_H0.xbf"),
    ("HKINHut", "Buildings\\HK_IN_Hut_H0.XBF"),
    ("HKINMossPalace", "Buildings\\HK_IN_Mosspalace_H0.xbf"),
    ("HKINSultan", "Buildings\\HK_IN_Sultan_H0.xbf"),
    ("HKINTYower", "Buildings\\HK_IN_TYower_H0.xbf"),
    ("HKINTennament", "Buildings\\HK_IN_Tennament_H0.xbf"),
    ("HKINTennament2", "Buildings\\HK_IN_Tennament_H0.xbf"),
    ("HKINTownhall", "Buildings\\HK_IN_Townhall_H0.xbf"),
    ("HKINTrafford", "Buildings\\HK_IN_Trafford_H0.xbf"),
    ("HKINTwafford", "Buildings\\HK_IN_Twafford_H0.xbf"),
    ("HLINElectricVent", "Buildings\\HL_IN_ElectricVent_H0.xbf"),
    ("HLINLighGate", "Buildings\\HL_IN_LightningGate_H0.xbf"),
    ("HLINMHut2", "Buildings\\HL_IN_Mhut2_H0.xbf"),
    ("HLINMhut", "Buildings\\HL_IN_MHut_H0.xbf"),
    ("HLINOxygen", "Buildings\\HL_IN_Oxygen_H0.xbf"),
    ("INCrash", "Buildings\\IN_aircrash_h0.xbf"),
    ("INFRCampFire", "Buildings\\IN_FR_Campfire_H0.xbf"),
    ("INFRTent", "Buildings\\IN_FR_Tent_H0.xbf"),
    ("INFRTent2", "Buildings\\IN_FR_Tent2_H0.xbf"),
    ("INHouse", "Buildings\\IN_House_H0.XBF"),
    ("INMartHouse", "Buildings\\IN_MartHouse_H0.XBF"),
    ("INMartHouse2", "Buildings\\IN_MartHouse2_H0.XBF"),
    ("INMedicalWreck", "Buildings\\IN_MedicalWreck_h0.xbf"),
    ("INPalace", "Buildings\\IN_palace_H0.xbf"),
    ("INStore", "Buildings\\IN_Store_H0.XBF"),
    ("INStore2", "Buildings\\IN_Store2_H0.XBF"),
    ("INWorkshop", "Buildings\\IN_Workshop_H0.XBF"),
    ("IXTransport", "Buildings\\IN_IX_Transportwreck_H0.xbf"),
    ("ORINBubbleHouse", "Buildings\\or_in_bubble_h0.XBF"),
    ("ORINIndi", "Buildings\\OR_IN_Indi_H0.xbf"),
    ("ORINTower", "Buildings\\OR_IN_Tower_H0.xbf"),
    ("ORINTower2", "Buildings\\OR_IN_Tower2_H0.xbf"),
    ("ORINTownhall", "Buildings\\OR_IN_TownHall_H0.xbf"),
    ("ORINhall", "Buildings\\Or_IN_Hall_H0.xbf"),
    ("SMStarport", "Buildings\\SM_StarPort_H0.xbf"),
    ("Seaguls", "Buildings\\CN_IN_Seaguls_H0.xbf"),
    ("TLTransport", "Buildings\\IN_TL_Transportwreck_H0.xbf"),
];

/// The original's model of each kind of crate.
const CRATES: [(CrateKind, &str); 5] = [
    (CrateKind::Money, "crates\\G_Crates_H0.xbf"),
    (CrateKind::Sardaukar, "crates\\Crate_IM_Sarcophahus_H0.xbf"),
    (CrateKind::Contaminator, "crates\\Crate_TL_Egg_H0.xbf"),
    (CrateKind::Infiltrator, "crates\\Crate_IX_Pod_H0.xbf"),
    (CrateKind::Leech, "crates\\Crate_TL_Transport_H0.xbf"),
];

/// The original's model of each of the rules' `[DebrisTypes]`: its art list's `Xaf`, read
/// as the `.xbf` of that name in its debris folder, as the original reads it.
const DEBRIS: [(Debris, &str); 3] = [
    (Debris::Large, "debris\\debris.xbf"),
    (Debris::Medium, "debris\\debris1.xbf"),
    (Debris::Small, "debris\\debris2.xbf"),
];

/// The construction yard each house's MCV deploys into.
const CONSTRUCTION_YARDS: [(Faction, &str); 3] = [
    (Faction::Atreides, "Buildings\\AT_conyard_H0.XbF"),
    (Faction::Harkonnen, "Buildings\\HK_conyard_H0.XbF"),
    (Faction::Ordos, "Buildings\\OR_conyard_H0.XBF"),
];

/// The folder of the buildings' and towers' models, which have damaged ones too.
const BUILDINGS: &str = "buildings\\";
/// What the name of a whole model ends with, and what those of its damaged ones do instead,
/// as it is damaged and then badly.
const WHOLE: &str = "_h0.";
const DAMAGED: [&str; 2] = ["_h1.", "_h2."];
/// The original's sidebar model, in its interface data in the cabinet, and the parts of it that
/// are the symbols on the build menu's tabs: a rifle, a tank and a building.
const UI_INDEX: &str = "\\data\\UI0001.RFH";
const UI_DATA: &str = "\\data\\UI0001.RFD";
const SIDEBAR: &str = "SIDEBAR\\SIDEBAR1.XBF";
/// The original's cursors in the interface's data, each for the look it gives the cursor:
/// models of their own, most lying on the ground under it.
const CURSORS: [(CursorLook, &str); 17] = [
    (CursorLook::Arrow, "CU_Pointer_H0"),
    (CursorLook::Attack, "CU_attack_H0"),
    (CursorLook::Heal, "CU_Repair_H0"),
    (CursorLook::Carry, "CU_PickUp_H0"),
    (CursorLook::Move, "CU_Move_H0"),
    (CursorLook::Deploy, "CU_Deploy_H0"),
    (CursorLook::Undeploy, "CU_Deploy_H0"),
    (CursorLook::Land, "CU_Enter_H0"),
    (CursorLook::Harvest, "CU_attack_H0"),
    (CursorLook::March, "CU_Move_Formation_H0"),
    (CursorLook::Board, "CU_Enter_H0"),
    (CursorLook::Capture, "CU_Enter_H0"),
    (CursorLook::Sell, "CU_Sell_H0"),
    (CursorLook::Repair, "CU_Repair_H0"),
    (CursorLook::Wait, "CU_Wait_H0"),
    (CursorLook::CantMove, "CU_Cant_Move_H0"),
    (CursorLook::CantAttack, "CU_Cant_attack_H0"),
];
const CURSOR_FOLDER: &str = "CURSORS\\";
/// The parts of the sidebar's model that are its frame: its back, then its glowing rims.
const SIDEBAR_FRAME: [&str; 2] = ["sidebar", "sidebar01"];

/// The original's lettering: the picture of its letters among the models' pictures, and the
/// list of which they are in the interface's data.
const FONT_PICTURE: &str = "Standard.tga";
const FONT_LIST: &str = "FONT\\STANDARD.MAP";
/// The symbols on the original's sidebar: those of its tabs and of its command buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    Infantry,
    Vehicles,
    Buildings,
    Upgrades,
    Starport,
    Repair,
    Sell,
    Waypoint,
    Retreat,
    Guard,
    PrevPage,
    NextPage,
}

/// The glow the sidebar's model has over each tab's symbol, lit while the tab has something
/// ready.
const TAB_GLOWS: [(Symbol, &str); 5] = [
    (Symbol::Infantry, "glowinfantry"),
    (Symbol::Vehicles, "glowtank"),
    (Symbol::Buildings, "glowbuilding"),
    (Symbol::Upgrades, "glowupgrade"),
    (Symbol::Starport, "glowstarport"),
];

/// The parts of the sidebar's model each symbol is made of.
const SYMBOLS: [(Symbol, &[&str]); 12] = [
    (Symbol::Infantry, &["infantrybody"]),
    (Symbol::Vehicles, &["vehiclebody"]),
    (Symbol::Buildings, &["buildingbody"]),
    (Symbol::Upgrades, &["upgradebuildings", "upgradearrow"]),
    (Symbol::Starport, &["Star01", "rocket"]),
    (Symbol::Repair, &["spanner"]),
    (Symbol::Sell, &["dollar"]),
    (Symbol::Waypoint, &["concreteicon"]),
    (Symbol::Retreat, &["flagpole", "flag"]),
    (Symbol::Guard, &["sheild"]),
    (Symbol::PrevPage, &["LArrow"]),
    (Symbol::NextPage, &["RArrow"]),
];

/// What the name of its model as it is destroyed ends with.
const DESTROYED: &str = "_h3.";
/// What the name of a building's construction model has instead of its whole one's: its `Xaf`
/// with `_HC`, as GAME.EXE loads it (0x602f40). Its Construct run is the building going up,
/// and a construction yard's the yard putting itself together out of an MCV, its Deconstruct
/// the yard folding back into one.
const CONSTRUCTING: &str = "_hc.";
/// The run of a model's animation as it is destroyed.
const EXPLODE: &str = "Explode";
/// The run of a construction model as what it is of goes up.
const CONSTRUCT: &str = "Construct";
/// How much of its health a building has left when it shows each of its damaged models. The
/// disc does not say; these are the shares Westwood's games turn a health bar yellow and red at.
const DAMAGED_BELOW: [f32; 2] = [0.5, 0.25];

/// The houses' and mini-houses' logos among the pictures.
pub const LOGOS: [&str; 8] = [
    "atlogo", "hklogo", "orlogo", "frlogo", "imlogo", "ixlogo", "tllogo", "gulogo",
];

/// How the original's paint shines.
const SHINE: f32 = 0.2;
/// The color of a face with no picture, or whose picture is not on the disc.
const UNPAINTED: [f32; 3] = [0.5, 0.5, 0.5];
/// How many frames of their animations the original's models go through in a second.
const FRAMES_PER_SECOND: f32 = 25.0;
/// The runs of a machine's model it plays firing its first gun, and going.
const FIRE: &str = "Fire 0";
const MOVE: &str = "Move";
/// How many frames apart one machine's loops are from the next one's, so that they do not all
/// move together.
const FRAMES_APART: usize = 13;
/// How many points of its picture a face's color is taken from on each side.
const SAMPLE_STEPS: usize = 3;
/// Less of a face than this showing through its picture and it is left out, unless its
/// picture is one with holes.
const LEAST_COVER: f32 = 0.5;

pub(super) const IDENTITY: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// How wide each picture is made for the backend, whatever its size on the disc.
pub const PICTURE_SIDE: usize = 128;

static ORIGINAL: OnceLock<Original> = OnceLock::new();

/// The models read off the disc, and the pictures they are painted with, one after another.
struct Original {
    shapes: HashMap<&'static str, Shape>,
    /// A building's or a tower's models as it is damaged, then badly, as the disc has them,
    /// by the name of its whole one.
    damaged: HashMap<&'static str, [Option<Shape>; 2]>,
    /// What a building or a tower sounds like as it is destroyed, by the name of its whole
    /// model: what its ruin's model plays as it goes up.
    ruins: HashMap<&'static str, Vec<(f32, String)>>,
    /// The model a building or a tower falls apart with, its destroyed one, by the name of its
    /// whole one.
    fallen: HashMap<&'static str, Shape>,
    /// A building's or a tower's construction model, by the name of its whole one.
    constructing: HashMap<&'static str, Shape>,
    /// Which of the pictures each house's logo is, by its name.
    logos: HashMap<&'static str, usize>,
    /// Which of the pictures are the frames of the shimmer an invisible unit shows its own
    /// side, one after another.
    stealth: Vec<usize>,
    /// Which of the pictures is the ink an inkvine catapult's shell leaves, if the disc has it.
    ink: Option<usize>,
    /// Which is the radiation the Death Hand leaves, if the disc has it.
    stain: Option<usize>,
    /// Which is the picture-in-picture's frame, if the disc has it.
    reticule: Option<usize>,
    /// The selection halo's pictures and pace, if the disc has its script.
    halo: Option<Halo>,
    /// The colors down the left edge of the range wall's picture, from its top, if the disc has
    /// it: all of it GAME.EXE shows.
    range_wall: Option<Vec<[f32; 4]>>,
    pictures: Vec<u8>,
    /// How many pictures the models, spice and build buttons have, after which a map's own come.
    layers: usize,
    /// Which of the pictures each of `ICONS` is, lit and grey, if the disc has it.
    icons: Vec<Option<(usize, usize)>>,
    /// Which of the pictures each of `UPGRADE_ICONS` is, a house's pad and then its yard.
    upgrade_icons: Vec<[Option<(usize, usize)>; 2]>,
    /// Which of the pictures each of `SUPERWEAPON_ICONS` is, lit and grey, if the disc has it.
    superweapon_icons: Vec<Option<(usize, usize)>>,
    /// Each of `MENU_SCENES`, if the disc has it.
    menus: Vec<Option<frontend::Scene>>,
    /// The units the new units screen shows, by their models' files in lower case, and what
    /// it stands them on.
    new_units: HashMap<String, frontend::Scene>,
    new_unit_stand: Option<frontend::Stand>,
    /// The letters text is drawn with, if the disc has them.
    lettering: Option<Lettering>,
    /// The cursor of each of `CURSORS`, if the disc has it.
    cursors: Vec<Option<frontend::Scene>>,
    /// The sidebar's frame, if the disc has it.
    sidebar_frame: Option<frontend::Scene>,
    /// Each of `SYMBOLS` as the sidebar's model draws it, glowing, if the disc has it.
    symbol_scenes: Vec<Option<frontend::Scene>>,
    /// Each of `TAB_GLOWS`, if the disc has it.
    tab_glows: Vec<Option<frontend::Scene>>,
    archive: Archive,
    spice: Option<Spice>,
    /// The particle systems of all the models, each once, by the numbers their emissions have.
    particles: Vec<Particles>,
}

/// How spice is laid on the ground: its picture, which it is of those given to the backend, and
/// the original's two tables, made once with random numbers: how far from its cell's middle
/// each patch lies, and the corners of the triangles patches are, each turned its own way.
struct Spice {
    layer: usize,
    shifts: [(f32, f32); 64],
    patches: [[(f32, f32); 3]; 32],
}

impl Spice {
    fn new(layer: usize) -> Self {
        let mut random = 1;
        let mut next = || battlefield::next_random(&mut random);
        let shifts = std::array::from_fn(|_| {
            let mut shift = || (next() * 2.0 - 1.0) * SPICE_SHIFT;
            (shift(), shift())
        });
        let patches = std::array::from_fn(|_| {
            let reach = SPICE_REACH + (next() * 2.0 - 1.0) * SPICE_REACH_JITTER;
            let turn = next() * TAU;
            std::array::from_fn(|corner| {
                let angle = turn + corner as f32 * TAU / 3.0;
                (angle.sin() * reach, angle.cos() * reach)
            })
        });
        Spice {
            layer,
            shifts,
            patches,
        }
    }

    /// Lays the patches of the cell at column `u` and row `v`, each corner shaded by the fog
    /// where it lies, as the ground under it is.
    fn lay(
        &self,
        decals: &mut Vec<WorldVertex>,
        terrain: &Terrain,
        (u, v): (usize, usize),
        fog: Option<&Fog>,
    ) {
        let amount = terrain.spice_in(u, v);
        if amount == 0 {
            return;
        }
        let (x, z) = battlefield::grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
        let mut at = (u * 17).wrapping_sub(v * 31) & 63;
        let step = (u & v) + 1;
        for _ in 0..=amount / SPICE_PER_PATCH {
            let (dx, dz) = self.shifts[at];
            let (mx, mz) = (x + dx, z + dz);
            at = (at + step) & 63;
            let y = terrain.height_at(mx, mz) + SPICE_LIFT;
            for (&(cx, cz), [pu, pv]) in self.patches[at & 31].iter().zip(SPICE_CORNERS) {
                let (x, z) = (mx + cx, mz + cz);
                decals.push(WorldVertex {
                    x,
                    y,
                    z,
                    normal: [0.0, 1.0, 0.0],
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    seen: battlefield::edge_light(terrain.extent(), x, z),
                    level: 1.0,
                    stain: [0.0; 3],
                    picture: [pu, pv, self.layer as f32],
                    team: [0.0; 3],
                    fog: battlefield::fog_at(fog, x, z),
                });
            }
        }
    }
}

/// A map's ground as the original shapes it: its pieces, and the pictures it is painted with,
/// to be given to the backend after the models'.
struct Land {
    pieces: Vec<Piece>,
    /// How high its sea lies, if it has one: the lowest of it.
    sea: Option<f32>,
    pictures: Vec<u8>,
    /// The picture laid over all of it, `WASH_PER_CELL` pixels to a cell's side, if it has one.
    wash: Option<Image>,
}

/// How many pixels of a map's wash go along the side of a cell.
const WASH_PER_CELL: f32 = 8.0;

/// A square piece of a map's ground, as the original cuts it: what it covers, as (least x,
/// least z, most x, most z), and its faces, placed in the world already.
struct Piece {
    covers: (f32, f32, f32, f32),
    faces: Vec<LandFace>,
}

struct LandFace {
    points: [[f32; 3]; 3],
    normals: [[f32; 3]; 3],
    color: [f32; 3],
    picture: [[f32; 3]; 3],
    /// Whether it is the sea's surface.
    sea: bool,
}

/// The pictures the original paints its seas with: Caladan's, and the one between the ice
/// sheets of Draconis.
const SEAS: [&str; 2] = ["sea.tga", "icesea.tga"];

/// How deep the sea is drawn under its surface: the disc's maps have no bed under it.
const SEA_DEPTH: f32 = 45.25;

/// A face ready to draw, given in its part's own room: painted with the picture `picture` if
/// it has one, each corner at `uv` on it; otherwise, and for a backend that does not paint
/// with pictures, its color is `color` plus the house color times `team`. Its back shows too
/// if its picture can be seen through.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Face {
    points: [[f32; 3]; 3],
    normals: [[f32; 3]; 3],
    color: [f32; 3],
    team: f32,
    picture: Option<usize>,
    uv: [[f32; 2]; 3],
    two_sided: bool,
    /// Its corners' vertices in its part, for a part that bends.
    corners: [usize; 3],
    /// 1 if the way its corners go round says its front, -1 if it says its back.
    winding: f32,
}

/// A model ready to draw: its parts, each after the one it sits in, the point its head turns
/// about, and the runs of its animation.
#[derive(Clone, Debug, Default, PartialEq)]
struct Shape {
    parts: Vec<Part>,
    /// Where its head turns about, as [along, up, across], where its first frame has it.
    pivot: Option<[f32; 3]>,
    /// How far its head reaches down under the ground, which a turret that pops up comes up by.
    sunk: f32,
    sequences: Vec<Sequence>,
    /// The parts whose pictures slide over them, by name.
    slides: Vec<Slide>,
    /// The sounds its animation plays, each at its frame, by its section in the sound tables.
    sounds: Vec<(usize, String)>,
    /// Whether all its glowing faces show, as a shot's, a flash's or a hit's do, not only its
    /// lights'.
    glows: bool,
    /// The parts its animation sets something off on, by name, as it was read.
    cued: Vec<String>,
    /// The part that is the warhead a Harkonnen palace raises, for one that has it.
    warhead: Option<usize>,
    /// Its particle systems, as it was read, and the frames its animation starts and stops
    /// them on its parts at: by their numbers among its own systems as it is read, and among
    /// all the models' once they all are.
    particles: Vec<Particles>,
    emissions: Vec<Emission>,
    /// What its selection halo is laid out by (0x514c70): where its halo part lies, the least
    /// and the most of its x and its z, else how far its first frame reaches; and how high
    /// it floats, clear of the model's top.
    reach: [f32; 4],
    halo_height: f32,
}

/// One of a model's particle systems, with the pictures its particles show one after another,
/// each the backend's layer, and whether they are added to what is behind them, as GAME.EXE
/// adds each whose name is not marked `@` to be seen through (0x4b34c0).
#[derive(Clone, Debug, Default, PartialEq)]
struct Particles {
    system: xbf::ParticleSystem,
    layers: Vec<usize>,
    blend: Blend,
}

/// How a particle's picture is laid over what is behind it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Blend {
    /// Added whole, as GAME.EXE adds a picture not marked `@`.
    #[default]
    Added,
    /// Added as much as the alpha GAME.EXE makes it shows, as a building's flares are.
    Glowing,
    /// Laid over by its alpha, as GAME.EXE lays a picture marked `@`.
    SeenThrough,
}

/// One of a model's particle systems started or stopped on one of its parts, by their
/// numbers, as its animation comes to a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Emission {
    frame: usize,
    system: u32,
    part: u32,
    starts: bool,
}

/// A part of a model: its faces, the part it sits in, where it is in that one, and whether it
/// is in the head.
#[derive(Clone, Debug, Default, PartialEq)]
struct Part {
    faces: Vec<Face>,
    parent: Option<usize>,
    transform: [[f32; 4]; 4],
    animation: Option<Animation>,
    bending: Option<Bending>,
    head: bool,
    /// How much of its picture slides over it each frame, along u and along v.
    slide: [f32; 2],
    /// Whether it is what lifts the barrel, which tilts up as far as the unit aims its tubes.
    lift: bool,
    /// Whether it is what swings a gun round on its own, as far as the unit has swung it.
    swivel: bool,
    /// Which of the model's weapon ends it is, for a part that marks one.
    muzzle: Option<usize>,
    /// The faces drawn over what lies behind them, each corner at `uv` on its picture.
    veils: Vec<Veil>,
    /// The pictures its model's animation puts on it from a frame on, by the frame and the
    /// backend's layer of the picture, in order.
    repaints: Vec<(usize, usize)>,
    /// For a mark that shows only while its model plays what it is for, the runs of frames
    /// it shows in: those its own effects are set off in, as a NIAB tank's portal and bolt.
    shown_in: Option<Vec<(usize, usize)>>,
    /// Whether it is a searchlight's beam, whose far end lights the ground.
    beam: bool,
    /// Where in it a light shines, for a box that only marks where, as the starports' landing
    /// lights and the Atreides factory's lights.
    glint: Option<[f32; 3]>,
    /// For a light that marks where it shines and stays still, its name without its number,
    /// and the number: those of one name glow one after another, by their numbers.
    numbered_light: Option<(String, u32)>,
    /// Which of its turn of lights it is, and how many glow in turn, for one that takes turns.
    turn: Option<(usize, usize)>,
    /// Whether it is the leech a vehicle's model shows feeding on it, its `?~~2{LEECH}`, which
    /// shows only while one does.
    leech: bool,
    /// Whether it is the shield an Ordos machine's model has, its `?{SHIELD}`, which GAME.EXE
    /// shows while the shield is up (0x4f9792), glowing in its `!%ENGshield.tga`.
    shield: bool,
    /// Whether it is the gun a soldier sets up, standing apart from the one he carries: it
    /// holds the turret of the gun he fires once dug in (`::1`) and stays put but for its recoil,
    /// and shows only once he is, as a mortar's `Mortorgun01`.
    set_up: bool,
    /// For one of the pads a refinery's model slides out as it is upgraded, which: 1 for
    /// `SmallPad01`, played by the sequence `Refinery Pad 1`, out with the first upgrade.
    pad: Option<u8>,
}

/// A face drawn over what lies behind it: a light's glow, adding its picture, or a
/// see-through one, laid over it as much as its picture shows.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Veil {
    points: [[f32; 3]; 3],
    normals: [[f32; 3]; 3],
    /// Its corners' vertices in its part, for a part that bends.
    corners: [usize; 3],
    layer: usize,
    uv: [[f32; 2]; 3],
    shows: Shows,
}

/// How a veil shows its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    /// Added to what is behind it, as a light's glow.
    Glowing,
    /// All of its picture's color added to what is behind it, whatever its alpha says, as the
    /// original draws an effect's picture not marked to be seen through (0x4b3320, 0x40eee2):
    /// the Hawk Strike's beams and hawk.
    Added,
    /// Over what is behind it, in its own colors: a light's panel, as a windtrap's front.
    Unlit,
    /// Over what is behind it, lit as the model's solid parts are: a worm's dust.
    Lit,
}

impl Shows {
    /// Whether it adds to what is behind it, and so shows from both sides.
    fn adds(self) -> bool {
        matches!(self, Shows::Glowing | Shows::Added)
    }
}

impl Part {
    /// Where its corners are at this frame of its bending, and which way each faces there:
    /// as the original lights a mesh, the mean of the ways all the faces at it face
    /// (0x424b55), so that it shows as smooth as it does still.
    fn bent(&self, bending: &Bending, frame: usize) -> (Vec<[[f32; 3]; 3]>, Vec<[f32; 3]>) {
        let corners = self.faces.iter().map(|f| (f.corners, f.points, f.normals));
        let corners = corners.chain(self.veils.iter().map(|v| (v.corners, v.points, v.normals)));
        let mut sums: Vec<[f32; 3]> = Vec::new();
        let mut points = Vec::new();
        for (corners, mut at, said) in corners {
            for (point, &corner) in at.iter_mut().zip(&corners) {
                *point = bending.at(frame, corner).unwrap_or(*point);
            }
            let way = winding_normal(&at);
            let said: [f32; 3] = std::array::from_fn(|i| said.iter().map(|n| n[i]).sum());
            let facing: f32 = way.iter().zip(said).map(|(a, b)| a * b).sum();
            let length = way.iter().map(|c| c * c).sum::<f32>().sqrt();
            if length > 0.0 {
                let way = way.map(|c| c * facing.signum() / length);
                for &corner in &corners {
                    if sums.len() <= corner {
                        sums.resize(corner + 1, [0.0; 3]);
                    }
                    sums[corner] = std::array::from_fn(|i| sums[corner][i] + way[i]);
                }
            }
            points.push(at);
        }
        let normals = sums
            .into_iter()
            .map(|sum| {
                let length = sum.iter().map(|c| c * c).sum::<f32>().sqrt();
                if length > 0.0 {
                    sum.map(|c| c / length)
                } else {
                    [0.0, 1.0, 0.0]
                }
            })
            .collect();
        (points, normals)
    }

    /// Whether it shows at this frame of its model's animation.
    fn shows_at(&self, frame: usize) -> bool {
        self.shown_in.as_ref().is_none_or(|runs| {
            runs.iter()
                .any(|&(first, last)| (first..=last).contains(&frame))
        })
    }

    /// The layer of the picture its model's animation has put on it by this frame, if any.
    fn repainted(&self, frame: usize) -> Option<usize> {
        self.repaints
            .iter()
            .rev()
            .find(|&&(from, _)| from <= frame)
            .map(|&(_, layer)| layer)
    }

    /// Where it is in its parent at a frame of the animation.
    fn at(&self, frame: usize) -> [[f32; 4]; 4] {
        self.animation
            .as_ref()
            .and_then(|animation| animation.at(frame))
            .copied()
            .unwrap_or(self.transform)
    }
}

/// A picture as a model's faces use it: its pixels, whether its pure blue is the house color,
/// which it is of those given to the backend, and whether it has holes to see through; or a
/// light's glow, which is no surface; or one not on the disc.
enum Picture {
    Painted {
        image: Image,
        team: bool,
        layer: usize,
        holes: bool,
        /// Shown at its own brightness, unshaded: see `is_self_lit`.
        self_lit: bool,
    },
    /// What lights add to what lies behind them, the backend's `layer`th picture.
    Glow {
        image: Image,
        layer: usize,
        /// Whether it is also marked to be seen through, `@`: on what is no light, it is.
        see_through: bool,
    },
    /// What is seen through as much as its alpha says, the backend's `layer`th picture.
    SeeThrough {
        image: Image,
        layer: usize,
    },
    Missing,
}

impl Picture {
    /// Which of those given to the backend it is, if it is given.
    fn layer(&self) -> Option<usize> {
        match self {
            Picture::Painted { layer, .. }
            | Picture::Glow { layer, .. }
            | Picture::SeeThrough { layer, .. } => Some(*layer),
            Picture::Missing => None,
        }
    }
}

/// Reads the models and pictures off the disc mounted at `disc`, which takes seconds: nothing
/// is drawn until they are read. Whether they could be.
pub fn load(disc: &Path) -> bool {
    read_shapes(disc).is_some_and(|original| ORIGINAL.set(original).is_ok())
}

/// Reads the ground of the map of this number, once the models are read, as its pictures come
/// after theirs. Whether it could be.
pub fn load_land(map: usize) -> bool {
    let (Some(original), Some(land)) = (ORIGINAL.get(), lands().get(map)) else {
        return false;
    };
    land.get_or_init(|| read_land(original, map)).is_some()
}

/// The pictures the original's models are painted with, once they are read, and then those of
/// the ground of the map of this number: squares `PICTURE_SIDE` wide, one after another, as
/// the backend takes them.
pub fn pictures(map: usize) -> Option<Vec<u8>> {
    let original = ORIGINAL.get()?;
    let land = land(map).map_or(&[][..], |land| &land.pictures);
    Some([&original.pictures[..], land].concat())
}

/// The wash laid over the ground of the map of this number, once its ground is read: its
/// pixels, rows of RGBA from the top, and how many there are across and down.
pub fn wash(map: usize) -> Option<(&'static [u8], usize, usize)> {
    let wash = land(map)?.wash.as_ref()?;
    Some((wash.pixels.as_flattened(), wash.width, wash.height))
}

/// How high the sea of the map of this number lies, once its ground is read, if it has one.
pub(super) fn sea_level(map: usize) -> Option<f32> {
    land(map)?.sea
}

/// How far along x and z the wash of the map of this number reaches over its ground; none
/// without one.
pub(super) fn wash_reach(map: usize) -> [f32; 2] {
    let reach = |pixels: usize| pixels as f32 / WASH_PER_CELL * CELL_SIDE;
    land(map)
        .and_then(|land| land.wash.as_ref())
        .map_or([0.0; 2], |wash| [reach(wash.width), reach(wash.height)])
}

/// The ground of each map of the disc's list, once it is read.
fn lands() -> &'static [OnceLock<Option<Land>>] {
    static LANDS: OnceLock<Vec<OnceLock<Option<Land>>>> = OnceLock::new();
    LANDS.get_or_init(|| {
        (0..crate::maps::list().len())
            .map(|_| OnceLock::new())
            .collect()
    })
}

/// The ground of the map of this number in the disc's list, once it is read.
fn land(map: usize) -> Option<&'static Land> {
    lands().get(map)?.get()?.as_ref()
}

fn read_land(original: &Original, map: usize) -> Option<Land> {
    let model = xbf::parse(&crate::maps::file(map, "test.xbf")?)?;
    let mut layers = original.layers;
    let mut images = Vec::new();
    let used: Vec<Picture> = model
        .textures
        .iter()
        .map(|texture| {
            let picture = read_picture(&original.archive, texture, layers);
            if let Picture::Painted { image, team, .. } = &picture {
                images.extend(square(image, *team));
                layers += 1;
            }
            picture
        })
        .collect();
    let seas: Vec<bool> = model
        .textures
        .iter()
        .map(|texture| SEAS.iter().any(|sea| texture.eq_ignore_ascii_case(sea)))
        .collect();
    let mut pieces = Vec::new();
    for object in &model.objects {
        gather_land(object, &IDENTITY, &used, &seas, &mut pieces);
    }
    // The walls it hangs down from its edges, all one point of their picture, show past the
    // map as its edge stretched far down: they are left out.
    let extent = battlefield::terrain(map).extent();
    for piece in &mut pieces {
        piece.faces.retain(|face| !hangs_from_edge(face, extent));
    }
    smooth(&mut pieces);
    let sea = pieces
        .iter()
        .flat_map(|piece| &piece.faces)
        .filter(|face| face.sea)
        .flat_map(|face| face.points.map(|[_, y, _]| y))
        .min_by(f32::total_cmp);
    let cells = battlefield::terrain(map).cells();
    let wash = crate::maps::file(map, "test.CPT").and_then(|data| xbf::wash(&data, cells));
    Some(Land {
        pieces,
        sea,
        pictures: images,
        wash,
    })
}

/// Gives the ground's corners that meet at a point the one normal of them all, their own
/// normals averaged. The disc's pieces each have their own, which where they meet, as the
/// top of an upland meets its slope, would light the ground with a line.
fn smooth(pieces: &mut [Piece]) {
    /// How near corners are to be one: a piece's and its neighbour's are a little apart where
    /// the file has them, under 0.0025, while corners of their own are further.
    const WELD: f32 = 0.01;
    fn ground(pieces: &mut [Piece]) -> impl Iterator<Item = &mut LandFace> {
        pieces
            .iter_mut()
            .flat_map(|piece| &mut piece.faces)
            .filter(|face| !face.sea)
    }
    // Each point and the sum of the normals there, by the unit cube it is in.
    type Normals = Vec<([f32; 3], [f32; 3])>;
    let mut points: HashMap<[i32; 3], Normals> = HashMap::new();
    let cube = |point: [f32; 3]| point.map(|v| v.floor() as i32);
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() <= WELD);
    let found = |points: &HashMap<_, Normals>, point: [f32; 3]| {
        let [x, y, z] = cube(point);
        let around = (-1..=1).flat_map(|dx| {
            (-1..=1).flat_map(move |dy| (-1..=1).map(move |dz| [x + dx, y + dy, z + dz]))
        });
        around
            .filter_map(|at| points.get(&at))
            .flat_map(|those| those.iter().enumerate())
            .find(|(_, (at, _))| near(*at, point))
            .map(|(n, (at, _))| (cube(*at), n))
    };
    for face in ground(pieces) {
        for (&point, normal) in face.points.iter().zip(face.normals) {
            let (at, n) = found(&points, point).unwrap_or_else(|| {
                let those = points.entry(cube(point)).or_default();
                those.push((point, [0.0; 3]));
                (cube(point), those.len() - 1)
            });
            let sum = &mut points.get_mut(&at).unwrap()[n].1;
            *sum = std::array::from_fn(|i| sum[i] + normal[i]);
        }
    }
    for face in ground(pieces) {
        for (&point, normal) in face.points.iter().zip(&mut face.normals) {
            if let Some((at, n)) = found(&points, point) {
                *normal = super::unit_vector(points[&at][n].1);
            }
        }
    }
}

/// Whether a face of a map's ground is in a wall down from one of its edges, of a map that
/// reaches this far along x and along z: all its corners on that edge.
fn hangs_from_edge(face: &LandFace, (right, bottom): (f32, f32)) -> bool {
    const NEAR: f32 = 0.5;
    let all = |on: &dyn Fn([f32; 3]) -> bool| face.points.iter().all(|&point| on(point));
    [(0, 0.0), (0, right), (2, 0.0), (2, bottom)]
        .iter()
        .any(|&(axis, at)| all(&|point| (point[axis] - at).abs() < NEAR))
}

/// Adds the faces of a piece of a map's ground and what is in it, placed by `above`. The
/// original's rows run the other way along z from ours.
fn gather_land(
    object: &Object,
    above: &[[f32; 4]; 4],
    pictures: &[Picture],
    seas: &[bool],
    pieces: &mut Vec<Piece>,
) {
    let world = times(&object.transform, above);
    let flip = |[x, y, z]: [f32; 3]| [x, y, -z];
    let mut covers = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let mut faces = Vec::new();
    for face in &object.faces {
        let picture = face.texture.and_then(|n| pictures.get(n));
        let color = paint(face, picture).map_or(UNPAINTED, |(color, _)| color);
        let corner = |n: usize| object.vertices[face.corners[n]];
        let points: [[f32; 3]; 3] =
            std::array::from_fn(|n| flip(point(&world, corner(n).position)));
        for [x, _, z] in points {
            covers = (
                covers.0.min(x),
                covers.1.min(z),
                covers.2.max(x),
                covers.3.max(z),
            );
        }
        faces.push(LandFace {
            points,
            normals: std::array::from_fn(|n| flip(normal(&world, corner(n).normal))),
            color,
            picture: match picture {
                Some(Picture::Painted { layer, .. }) => face.uv.map(|[u, v]| [u, v, *layer as f32]),
                _ => [NO_PICTURE; 3],
            },
            sea: face.texture.is_some_and(|n| seas.get(n) == Some(&true)),
        });
    }
    if !faces.is_empty() {
        pieces.push(Piece { covers, faces });
    }
    for child in &object.children {
        gather_land(child, &world, pictures, seas, pieces);
    }
}

/// Adds a face of a map's ground to the ground, or if it is the sea's surface to the water,
/// under which the color of its picture lies deep.
fn lay(
    face: &LandFace,
    (fog, extent): (Option<&Fog>, (f32, f32)),
    ground: &mut Vec<WorldVertex>,
    water: &mut Vec<WorldVertex>,
) {
    let list = if face.sea { water } else { ground };
    for n in 0..3 {
        let [x, y, z] = face.points[n];
        let [r, g, b] = face.color;
        list.push(WorldVertex {
            x,
            y,
            z,
            normal: face.normals[n],
            r,
            g,
            b,
            seen: battlefield::edge_light(extent, x, z),
            level: if face.sea { -SEA_DEPTH } else { y },
            stain: [0.0; 3],
            picture: if face.sea {
                NO_PICTURE
            } else {
                face.picture[n]
            },
            team: [0.0; 3],
            fog: battlefield::fog_at(fog, x, z),
        });
    }
}

/// Draws the ground of the map of this number as the original shapes it, as much of it as
/// the view could show, if it can.
pub(super) fn draw_land(
    ground: &mut Vec<WorldVertex>,
    water: &mut Vec<WorldVertex>,
    map: usize,
    fog: Option<&Fog>,
    view: &View,
    width: f32,
    height: f32,
) -> bool {
    /// How far past what the sand plane shows a piece still may, standing high.
    const ROOM: f32 = 512.0;
    let Some(land) = land(map) else {
        return false;
    };
    let extent = battlefield::terrain(map).extent();
    let seen = view.ground_seen(width, height);
    let shows = |&(x0, z0, x1, z1): &(f32, f32, f32, f32)| {
        seen.is_none_or(|(sx0, sz0, sx1, sz1)| {
            x1 >= sx0 - ROOM && x0 <= sx1 + ROOM && z1 >= sz0 - ROOM && z0 <= sz1 + ROOM
        })
    };
    for piece in land.pieces.iter().filter(|piece| shows(&piece.covers)) {
        for face in &piece.faces {
            lay(face, (fog, extent), ground, water);
        }
    }
    true
}

/// Lays the spice on as much of the ground as the view could show, as the original does: on
/// each cell with spice a patch, and one more for each `SPICE_PER_PATCH` it has past that, each
/// a flat triangle of the spice picture over the ground under its middle, the patches of a
/// cell taken from the original's tables by where the cell is.
pub(super) fn draw_spice(
    decals: &mut Vec<WorldVertex>,
    terrain: &Terrain,
    fog: Option<&Fog>,
    view: &View,
    width: f32,
    height: f32,
) {
    /// How far past what the sand plane shows a patch still may.
    const ROOM: f32 = 2.0 * SPICE_REACH;
    let Some(spice) = ORIGINAL.get().and_then(|original| original.spice.as_ref()) else {
        return;
    };
    let (columns, rows) = terrain.cells();
    let (right, bottom) = terrain.extent();
    let (x0, z0, x1, z1) = view
        .ground_seen(width, height)
        .unwrap_or((0.0, 0.0, right, bottom));
    let cell = |at: f32, most: usize| ((at / CELL_SIDE).max(0.0) as usize).min(most);
    let (u0, v0) = (cell(x0 - ROOM, columns), cell(z0 - ROOM, rows));
    let (u1, v1) = (cell(x1 + ROOM, columns - 1), cell(z1 + ROOM, rows - 1));
    for v in v0..=v1 {
        for u in u0..=u1 {
            spice.lay(decals, terrain, (u, v), fog);
        }
    }
}

/// The models the game draws with, by their names in the data file.
fn model_names() -> impl Iterator<Item = &'static str> {
    let names = MODELS.iter().map(|&(_, _, name)| name);
    let names = names.chain(CONSTRUCTION_YARDS.iter().map(|&(_, name)| name));
    let names = names.chain(WALLS.iter().flat_map(|(_, pieces)| pieces.iter().copied()));
    let names = names.chain([TORNADO, FRIGATE, SURFACE_WORM, BIG_WORM]);
    let names = names.chain([
        DEATH_HAND,
        DEATH_HAND_BLAST,
        HAWK_BEAM,
        HAWK_STRIKE,
        PALACE_LIGHTNING,
        CHAOS_STRIKE,
        HAWK_MARK,
    ]);
    let names = names.chain(CHAOS_MARKS);
    let names = names.chain(EXPLOSIONS.iter().map(|&(_, name)| name));
    let names = names.chain(WORMSIGNS);
    let names = names.chain(SCENERY.iter().map(|&(_, name)| name));
    let names = names.chain(EXTRAS.iter().map(|&(_, name)| name));
    let names = names.chain(CRATES.iter().map(|&(_, name)| name));
    let names = names.chain(DEBRIS.iter().map(|&(_, name)| name));
    names.chain(
        GUN_LOOKS
            .iter()
            .flat_map(|look| [look.muzzle, look.bullet, look.hit])
            .flatten(),
    )
}

/// What drawing the game needs off the disc, by its names: every model it shows, every picture
/// and every scene of the menus.
pub fn needed() -> Vec<Needed> {
    const MODELS: Source = Source::OnDisc {
        index: INDEX,
        data: DATA,
    };
    const INTERFACE: Source = Source::InCabinet {
        index: UI_INDEX,
        data: UI_DATA,
    };
    let pictures = LOGOS
        .into_iter()
        .chain(ICONS.iter().flat_map(|&(_, _, lit, grey)| [lit, grey]))
        .chain(
            UPGRADE_ICONS
                .iter()
                .flat_map(|(_, pictures)| pictures.iter().flat_map(|&(lit, grey)| [lit, grey])),
        )
        .chain(
            SUPERWEAPON_ICONS
                .iter()
                .flat_map(|&(_, lit, grey)| [lit, grey]),
        )
        .map(|name| format!("{name}.tga"))
        .chain((0..STEALTH_FRAMES).map(|frame| format!("hackedstealth{frame}.tga")))
        .chain([SPICE, INK, RETICULE, STAIN, FONT_PICTURE].map(str::to_string))
        .map(|name| format!("{TEXTURES}{name}"));
    let scenes = MENU_SCENES
        .iter()
        .map(|&(_, name, _, _)| name.to_string())
        .chain([NEW_UNITS_SCENE, FONT_LIST, SIDEBAR].map(str::to_string))
        .chain(
            CURSORS
                .iter()
                .map(|(_, name)| format!("{CURSOR_FOLDER}{name}.xbf")),
        );
    model_names()
        .map(str::to_string)
        .chain(pictures)
        .chain([HALO_SCRIPT.to_string()])
        .map(|name| (MODELS, name))
        .chain(scenes.map(|name| (INTERFACE, name)))
        .collect()
}

/// The models of the units the new units screen shows, which the campaign's data lists.
pub fn needed_new_units() -> Vec<Needed> {
    const INTERFACE: Source = Source::InCabinet {
        index: UI_INDEX,
        data: UI_DATA,
    };
    crate::campaign::new_unit_models()
        .into_iter()
        .map(|file| (INTERFACE, format!("{FRONTEND}{file}")))
        .collect()
}

fn read_shapes(disc: &Path) -> Option<Original> {
    let index = archive::from_cabinet(&disc.join(CABINET), INDEX)?;
    let archive = Archive::open(&index, &disc.join(DATA))?;
    let mut pictures = HashMap::new();
    let mut shapes: HashMap<_, _> = model_names()
        .filter_map(|name| Some((name, read_shape(&archive, name, &mut pictures)?)))
        .collect();
    let variant = |name: &str, of: &str| {
        let lower = name.to_lowercase();
        let at = lower.rfind(WHOLE)?;
        Some(format!(
            "{}{of}{}",
            &lower[..at],
            &lower[at + WHOLE.len()..]
        ))
    };
    let buildings: Vec<&'static str> = shapes
        .keys()
        .copied()
        .filter(|name| name.to_lowercase().starts_with(BUILDINGS))
        .collect();
    let mut damaged: HashMap<_, _> = buildings
        .iter()
        .map(|&name| {
            let shape = |of: &str| read_shape(&archive, &variant(name, of)?, &mut pictures);
            (name, DAMAGED.map(shape))
        })
        .collect();
    let mut fallen: HashMap<_, _> = buildings
        .iter()
        .filter_map(|&name| {
            Some((
                name,
                read_shape(&archive, &variant(name, DESTROYED)?, &mut pictures)?,
            ))
        })
        .collect();
    let mut constructing: HashMap<_, _> = buildings
        .iter()
        .filter_map(|&name| {
            Some((
                name,
                read_shape(&archive, &variant(name, CONSTRUCTING)?, &mut pictures)?,
            ))
        })
        .collect();
    // A joined piece of wall with no construction model goes up as the plain one does
    // (0x4fa928), and every piece plays the plain one's runs.
    for (_, [plain, joined @ ..]) in WALLS {
        let Some(single) = constructing.get(plain).cloned() else {
            continue;
        };
        for piece in joined {
            let shape = constructing.entry(piece).or_insert_with(|| single.clone());
            shape.sequences.clone_from(&single.sequences);
            shape.sounds.clone_from(&single.sounds);
        }
    }
    let particles = number_particles(
        shapes
            .values_mut()
            .chain(
                damaged
                    .values_mut()
                    .flat_map(|both| both.iter_mut().flatten()),
            )
            .chain(fallen.values_mut())
            .chain(constructing.values_mut()),
    );
    let ruins = buildings
        .iter()
        .filter_map(|&name| {
            let model = xbf::parse(&archive.read(&variant(name, DESTROYED)?)?)?;
            let explode = model.sequences.iter().find(|s| s.name == EXPLODE)?;
            Some((name, sounds_in(&model.sounds, &explode.ranges)))
        })
        .collect();
    let mut given: Vec<(usize, Vec<u8>)> = pictures
        .values()
        .filter_map(|picture| match picture {
            Picture::Painted {
                image, team, layer, ..
            } => Some((*layer, square(image, *team))),
            Picture::Glow { image, layer, .. } | Picture::SeeThrough { image, layer } => {
                Some((*layer, see_through(image)))
            }
            Picture::Missing => None,
        })
        .collect();
    given.sort_by_key(|&(layer, _)| layer);
    let mut layers = given.len();
    let mut pictures: Vec<u8> = given.into_iter().flat_map(|(_, bytes)| bytes).collect();
    let spice = archive
        .read(&format!("{TEXTURES}{SPICE}"))
        .and_then(|data| xbf::tga(&data))
        .map(|image| {
            pictures.extend(see_through(&image));
            layers += 1;
            Spice::new(layers - 1)
        });
    let logos: HashMap<_, _> = LOGOS
        .iter()
        .filter_map(|&name| {
            let image = xbf::tga(&archive.read(&format!("{TEXTURES}{name}.tga"))?)?;
            pictures.extend(see_through(&image));
            layers += 1;
            Some((name, layers - 1))
        })
        .collect();
    let stealth: Vec<_> = (0..STEALTH_FRAMES)
        .map_while(|frame| {
            let name = format!("{TEXTURES}hackedstealth{frame}.tga");
            let image = xbf::tga(&archive.read(&name)?)?;
            pictures.extend(see_through(&image));
            layers += 1;
            Some(layers - 1)
        })
        .collect();
    let ink = archive.read(&format!("{TEXTURES}{INK}"));
    let ink = ink.and_then(|data| xbf::tga(&data)).map(|image| {
        pictures.extend(see_through(&image));
        layers += 1;
        layers - 1
    });
    let reticule = archive.read(&format!("{TEXTURES}{RETICULE}"));
    let reticule = reticule.and_then(|data| xbf::tga(&data)).map(|image| {
        pictures.extend(see_through(&image));
        layers += 1;
        layers - 1
    });
    let stain = archive.read(&format!("{TEXTURES}{STAIN}"));
    let stain = stain.and_then(|data| xbf::tga(&data)).map(|image| {
        pictures.extend(see_through(&image));
        layers += 1;
        layers - 1
    });
    let halo = read_halo(&archive, &mut pictures, &mut layers);
    let range_wall = archive
        .read(&format!("{TEXTURES}{RANGE_WALL}"))
        .and_then(|data| xbf::tga(&data))
        .map(|image| {
            (0..image.height)
                .map(|row| image.pixels[row * image.width].map(|c| f32::from(c) / 255.0))
                .collect()
        });
    let mut give = |name: &str| {
        let image = xbf::tga(&archive.read(&format!("{TEXTURES}{name}.tga"))?)?;
        pictures.extend(square(&image, false));
        layers += 1;
        Some(layers - 1)
    };
    let icons: Vec<_> = ICONS
        .iter()
        .map(|&(_, _, lit, grey)| Some((give(lit)?, give(grey)?)))
        .collect();
    let upgrade_icons: Vec<[_; 2]> = UPGRADE_ICONS
        .iter()
        .map(|(_, pictures)| pictures.map(|(lit, grey)| Some((give(lit)?, give(grey)?))))
        .collect();
    let superweapon_icons: Vec<_> = SUPERWEAPON_ICONS
        .iter()
        .map(|&(_, lit, grey)| Some((give(lit)?, give(grey)?)))
        .collect();
    let interface = Interface::open(disc)?;
    let mut given = frontend::Given::default();
    let menus: Vec<_> = MENU_SCENES
        .iter()
        .map(|&(_, name, left_out, _)| {
            let model = interface.read(name)?;
            frontend::read_without(
                &model,
                left_out,
                &archive,
                &mut pictures,
                &mut layers,
                &mut given,
            )
        })
        .collect();
    let new_units = crate::campaign::new_unit_models()
        .into_iter()
        .filter_map(|file| {
            let model = interface.read(&format!("{FRONTEND}{file}"))?;
            let scene =
                frontend::read_model(&model, &archive, &mut pictures, &mut layers, &mut given)?;
            Some((file.to_lowercase(), scene))
        })
        .collect();
    let new_unit_stand = interface
        .read(NEW_UNITS_SCENE)
        .and_then(|model| frontend::stand(&model, NEW_UNIT_STAND));
    let lettering = archive
        .read(&format!("{TEXTURES}{FONT_PICTURE}"))
        .and_then(|bytes| xbf::tga(&bytes))
        .zip(interface.read(FONT_LIST))
        .and_then(|(image, listed)| lettering::read(&image, &listed, &mut pictures, &mut layers));
    let cursors: Vec<_> = CURSORS
        .iter()
        .map(|(_, name)| {
            let model = interface.read(&format!("{CURSOR_FOLDER}{name}.xbf"))?;
            frontend::read(&model, &archive, &mut pictures, &mut layers, &mut given)
        })
        .collect();
    let sidebar = interface.read(SIDEBAR);
    let sidebar_frame = sidebar.as_ref().and_then(|model| {
        frontend::read_parts(
            model,
            &SIDEBAR_FRAME,
            &archive,
            &mut pictures,
            &mut layers,
            &mut given,
        )
    });
    let symbol_scenes: Vec<_> = SYMBOLS
        .iter()
        .map(|(_, parts)| {
            let model = sidebar.as_ref()?;
            frontend::read_parts(
                model,
                parts,
                &archive,
                &mut pictures,
                &mut layers,
                &mut given,
            )
        })
        .collect();
    let tab_glows = TAB_GLOWS
        .iter()
        .map(|&(_, part)| {
            let model = sidebar.as_ref()?;
            frontend::read_parts(
                model,
                &[part],
                &archive,
                &mut pictures,
                &mut layers,
                &mut given,
            )
        })
        .collect();
    // Each was found on the disc before, so one not read is damaged.
    let whole = model_names().all(|name| shapes.contains_key(name))
        && logos.len() == LOGOS.len()
        && stealth.len() == STEALTH_FRAMES
        && [ink, stain, reticule].iter().all(Option::is_some)
        && spice.is_some()
        && halo.is_some()
        && lettering.is_some()
        && icons.iter().all(Option::is_some)
        && upgrade_icons.iter().flatten().all(Option::is_some)
        && superweapon_icons.iter().all(Option::is_some)
        && menus.iter().all(Option::is_some)
        && cursors.iter().all(Option::is_some)
        && sidebar_frame.is_some()
        && symbol_scenes.iter().all(Option::is_some);
    whole.then_some(Original {
        tab_glows,
        shapes,
        damaged,
        ruins,
        fallen,
        constructing,
        logos,
        stealth,
        ink,
        stain,
        reticule,
        halo,
        range_wall,
        pictures,
        layers,
        icons,
        upgrade_icons,
        superweapon_icons,
        menus,
        new_units,
        new_unit_stand,
        lettering,
        cursors,
        sidebar_frame,
        symbol_scenes,
        archive,
        spice,
        particles,
    })
}

/// Draws the original's cursor of this look at `at`, `scale` pixels to its unit, as it is
/// this many seconds on, once the disc's are read. Returns whether it was drawn.
pub(super) fn draw_cursor(
    vertices: &mut Vec<Vertex>,
    look: CursorLook,
    at: (f32, f32),
    scale: f32,
    time: f32,
) -> bool {
    let Some(original) = ORIGINAL.get() else {
        return false;
    };
    let found = CURSORS.iter().position(|&(of, _)| of == look);
    let Some(Some(cursor)) = found.and_then(|n| original.cursors.get(n)) else {
        return false;
    };
    // The hourglass is seen tipped towards the viewer, so that it is seen to turn over.
    let tilt = if look == CursorLook::Wait {
        WAIT_TILT
    } else {
        0.0
    };
    cursor.draw_tilted(vertices, at, scale, time, tilt);
    true
}

/// How far the hourglass is seen tipped towards the viewer, in radians: our choice.
const WAIT_TILT: f32 = std::f32::consts::FRAC_PI_4;

/// Draws the original's sidebar frame stretched over a box (x, y, w, h), once the disc's is
/// read.
pub(super) fn draw_sidebar_frame(vertices: &mut Vec<Vertex>, rect: (f32, f32, f32, f32)) {
    if let Some(frame) = ORIGINAL.get().and_then(|o| o.sidebar_frame.as_ref()) {
        frame.draw_fitted(vertices, rect);
    }
}

/// The original's lettering, once the disc's is read.
pub(super) fn lettering() -> Option<&'static Lettering> {
    ORIGINAL.get()?.lettering.as_ref()
}

/// The disc's interface archive, unpacked out of the cabinet, as many files are read from it.
struct Interface {
    index: Vec<u8>,
    data: Vec<u8>,
}

impl Interface {
    fn open(disc: &Path) -> Option<Self> {
        let cabinet = std::fs::read(disc.join(CABINET)).ok()?;
        Some(Interface {
            index: archive::in_cabinet(&cabinet, UI_INDEX)?,
            data: archive::in_cabinet(&cabinet, UI_DATA)?,
        })
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        archive::read_in(&self.index, &self.data, name)
    }
}

/// A menu screen's scene on the disc, which the original draws its controls on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuScene {
    Main,
    Options,
    Credits,
    Houses,
    Skirmish,
    /// Loading and saving over a game: Load, Save and Delete.
    LoadSave,
    /// Loading from the menu, with no game to save: Load and Delete.
    Load,
    /// A house's briefing, with its own glows and nebulas.
    Briefing(Faction),
    NewUnits,
    Score,
    Campaign,
    /// The popup a battle loads under.
    Progress,
}

/// The new units screen's scene, where the interface's own models of units are, the part of
/// the scene a unit stands on, and the frame of its turn at which it faces the eye: a unit
/// swings round to it as it comes.
const NEW_UNITS_SCENE: &str = "FRONTEND\\NEWUNIT.XBF";
const FRONTEND: &str = "FRONTEND\\";
const NEW_UNIT_STAND: &str = "turning thing";
const NEW_UNIT_FACING: usize = 7;

/// Draws a unit of the new units screen, by its model's file, as it stands this many seconds
/// after it came, once the disc's are read. Returns whether it was drawn.
pub(super) fn draw_new_unit(
    vertices: &mut Vec<Vertex>,
    model: &str,
    screen: (f32, f32),
    seconds: f32,
) -> bool {
    let Some(original) = ORIGINAL.get() else {
        return false;
    };
    let scene = original.new_units.get(&model.to_lowercase());
    let (Some(scene), Some(stand)) = (scene, &original.new_unit_stand) else {
        return false;
    };
    scene.draw_placed(vertices, screen, &stand.place(seconds, NEW_UNIT_FACING));
    true
}

/// A scene's frames played once and held at the last, of those of its parts that have them.
type Run = Option<(usize, usize)>;

/// Each menu scene: where it is in the interface archive, the parts it is drawn without, and
/// the run of its frames it plays, if it plays only one.
const MENU_SCENES: [(MenuScene, &str, &[&str], Run); 14] = {
    use Faction::{Atreides, Harkonnen, Ordos};
    const BRIEFING: &str = "FRONTEND\\BRIEFING.XBF";
    const LOAD_SAVE: &str = "FRONTEND\\LOADSAVE.XBF";
    [
        (MenuScene::Main, frontend::SCENE, &[], None),
        (MenuScene::Options, "FRONTEND\\OPTIONS.XBF", &[], None),
        (MenuScene::Credits, "FRONTEND\\CREDITS.XBF", &[], None),
        (MenuScene::Houses, "FRONTEND\\HouseSelect.XBF", &[], None),
        (MenuScene::Skirmish, "FRONTEND\\SKIRMISH.XBF", &[], None),
        // Its first run brings the lines of Load, Save and Delete to its window, its second
        // only those of Load and Delete.
        (MenuScene::LoadSave, LOAD_SAVE, &[], Some((0, 20))),
        (MenuScene::Load, LOAD_SAVE, &[], Some((21, 41))),
        (MenuScene::Briefing(Atreides), BRIEFING, &["HK", "OR"], None),
        (
            MenuScene::Briefing(Harkonnen),
            BRIEFING,
            &["AT", "OR"],
            None,
        ),
        (MenuScene::Briefing(Ordos), BRIEFING, &["AT", "HK"], None),
        (MenuScene::NewUnits, NEW_UNITS_SCENE, &[], None),
        // Its logos are the battle's sides', which the original puts on them.
        (MenuScene::Score, "FRONTEND\\SCORE.XBF", &["logo"], None),
        (MenuScene::Campaign, "FRONTEND\\CAMPAIGN.XBF", &[], None),
        (MenuScene::Progress, "FRONTEND\\PROGRESS.XBF", &[], None),
    ]
};

/// Draws the original's scene of a menu screen behind it, as it is this many seconds on, once
/// the disc's is read. Returns whether it was drawn.
pub(super) fn draw_menu(
    vertices: &mut Vec<Vertex>,
    menu: MenuScene,
    screen: (f32, f32),
    time: f32,
) -> bool {
    let Some(n) = MENU_SCENES.iter().position(|&(of, ..)| of == menu) else {
        return false;
    };
    let scene = ORIGINAL
        .get()
        .and_then(|original| original.menus.get(n)?.as_ref());
    scene.is_some_and(|scene| {
        match MENU_SCENES[n].3 {
            Some(run) => scene.draw_run(vertices, screen, time, run),
            None => scene.draw(vertices, screen, time),
        }
        true
    })
}

/// Draws the original's scene of a menu screen at this frame of its parts', as the original
/// sets its popups' frames, once the disc's is read. Returns whether it was drawn.
pub(super) fn draw_menu_frame(
    vertices: &mut Vec<Vertex>,
    menu: MenuScene,
    screen: (f32, f32),
    frame: usize,
) -> bool {
    let n = MENU_SCENES.iter().position(|&(of, ..)| of == menu);
    let scene = ORIGINAL
        .get()
        .zip(n)
        .and_then(|(original, n)| original.menus.get(n)?.as_ref());
    scene.is_some_and(|scene| {
        scene.draw_frame(vertices, screen, frame);
        true
    })
}

/// Draws one of the sidebar's symbols as the original does, glowing in its own pictures, as
/// big as fits a square `size` wide with its middle at `at`, as bright as `tint`, and this many
/// seconds into its own animation if it is given one: the tabs' symbols turn round on the
/// original's sidebar. Returns whether it was drawn.
pub(super) fn draw_turning_symbol(
    vertices: &mut Vec<Vertex>,
    symbol: Symbol,
    at: (f32, f32),
    size: f32,
    tint: f32,
    time: Option<f32>,
) -> bool {
    let at_symbol = SYMBOLS.iter().position(|&(of, _)| of == symbol);
    let scene = ORIGINAL
        .get()
        .zip(at_symbol)
        .and_then(|(original, at)| original.symbol_scenes.get(at)?.as_ref());
    scene.is_some_and(|scene| {
        scene.draw_icon_at(vertices, at, size, tint, time);
        true
    })
}

/// Draws the glow the sidebar's model has for a tab's symbol, as big as fits a square `size`
/// wide with its middle at `at`. Returns whether the disc has it.
pub(super) fn draw_tab_glow(
    vertices: &mut Vec<Vertex>,
    symbol: Symbol,
    at: (f32, f32),
    size: f32,
) -> bool {
    let at_glow = TAB_GLOWS.iter().position(|&(of, _)| of == symbol);
    let scene = ORIGINAL
        .get()
        .zip(at_glow)
        .and_then(|(original, at)| original.tab_glows.get(at)?.as_ref());
    scene.is_some_and(|scene| {
        scene.draw_icon(vertices, at, size, 1.0);
        true
    })
}

/// Whether a picture's pixel is a hole: see-through, or the magenta that stands for it.
fn is_hole([r, g, b, a]: [u8; 4]) -> bool {
    a < 128 || (r > 229 && g < 26 && b > 229)
}

/// A picture as the backend takes it: made `PICTURE_SIDE` wide as `resized` makes it, its
/// see-through magenta a hole of alpha 0, and its house parts black with how much house color
/// shows there in an alpha from 255 down to 128. Its house parts are its pure blues, with no
/// red or green at all, as GAME.EXE recolours a side's textures (0x4fb626).
fn square(image: &Image, team: bool) -> Vec<u8> {
    resized(image, true, |[r, g, b, a]| {
        if is_hole([r, g, b, a]) {
            [0; 4]
        } else if team && r == 0 && g == 0 && b > 0 {
            [0, 0, 0, 255 - (u16::from(b) * 127 / 255) as u8]
        } else {
            [r, g, b, 255]
        }
    })
}

/// A picture made `PICTURE_SIDE` wide as `square` makes it, keeping how much of each pixel shows
/// in its alpha. Where nothing shows it takes the color of what does, so that the picture
/// does not darken at its edges as the backend shrinks it.
fn see_through(image: &Image) -> Vec<u8> {
    let shown: f32 = image.pixels.iter().map(|pixel| f32::from(pixel[3])).sum();
    let mean = std::array::from_fn::<u8, 3, _>(|n| {
        let sum: f32 = image
            .pixels
            .iter()
            .map(|pixel| f32::from(pixel[n]) * f32::from(pixel[3]))
            .sum();
        (sum / shown.max(1.0)) as u8
    });
    resized(image, false, |[r, g, b, a]| {
        let [r, g, b] = if a == 0 { mean } else { [r, g, b] };
        [r, g, b, a]
    })
}

/// A picture made `PICTURE_SIDE` wide, each of its pixels first made what `texel` makes of it:
/// a smaller one blended between its four nearest pixels, wrapping round its edges as the
/// backend tiles it, so that its pixels do not show as squares; a bigger one the mean of the
/// pixels each covers. Colors are blended by how much of each shows, so that holes do not
/// darken what is beside them. A picture with `holes` keeps them where its nearest pixel has
/// one, edged as sharply as before, and blends its alpha, which then says how much house color
/// shows, only over what is not a hole.
fn resized(image: &Image, holes: bool, texel: impl Fn([u8; 4]) -> [u8; 4]) -> Vec<u8> {
    let (width, height) = (image.width.max(1), image.height.max(1));
    let texels: Vec<[f32; 4]> = image
        .pixels
        .iter()
        .map(|&pixel| texel(pixel).map(f32::from))
        .collect();
    let at = |x: usize, y: usize| texels.get((y % height) * width + x % width).copied();
    let mut bytes = Vec::with_capacity(PICTURE_SIDE * PICTURE_SIDE * 4);
    for y in 0..PICTURE_SIDE {
        for x in 0..PICTURE_SIDE {
            let mut weighed: Vec<([f32; 4], f32)> = Vec::new();
            let mut take = |fx: f32, fy: f32| {
                let (x0, y0) = (fx.floor(), fy.floor());
                let (tx, ty) = (fx - x0, fy - y0);
                let (x0, y0) = (
                    x0.rem_euclid(width as f32) as usize,
                    y0.rem_euclid(height as f32) as usize,
                );
                for (dx, dy, weight) in [
                    (0, 0, (1.0 - tx) * (1.0 - ty)),
                    (1, 0, tx * (1.0 - ty)),
                    (0, 1, (1.0 - tx) * ty),
                    (1, 1, tx * ty),
                ] {
                    if let Some(pixel) = at(x0 + dx, y0 + dy) {
                        weighed.push((pixel, weight));
                    }
                }
            };
            if width <= PICTURE_SIDE && height <= PICTURE_SIDE {
                take(
                    (x as f32 + 0.5) * width as f32 / PICTURE_SIDE as f32 - 0.5,
                    (y as f32 + 0.5) * height as f32 / PICTURE_SIDE as f32 - 0.5,
                );
            } else {
                let (across, down) = (width.div_ceil(PICTURE_SIDE), height.div_ceil(PICTURE_SIDE));
                for j in 0..down {
                    for i in 0..across {
                        let px = x * width / PICTURE_SIDE + i;
                        let py = y * height / PICTURE_SIDE + j;
                        if let Some(pixel) = at(px, py) {
                            weighed.push((pixel, 1.0));
                        }
                    }
                }
            }
            let total: f32 = weighed.iter().map(|(_, weight)| weight).sum();
            let shown: f32 = weighed
                .iter()
                .map(|(pixel, weight)| pixel[3] * weight)
                .sum();
            let color = |n: usize| {
                let sum: f32 = weighed.iter().map(|(p, w)| p[n] * p[3] * w).sum();
                if shown > 0.0 {
                    sum / shown
                } else {
                    weighed.iter().map(|(p, w)| p[n] * w).sum::<f32>() / total.max(f32::EPSILON)
                }
            };
            let solid: f32 = weighed
                .iter()
                .filter(|(p, _)| p[3] > 0.0)
                .map(|(_, w)| w)
                .sum();
            let nearest = at(x * width / PICTURE_SIDE, y * height / PICTURE_SIDE);
            let alpha = match nearest {
                Some(pixel) if holes && pixel[3] == 0.0 => 0.0,
                _ if holes => shown / solid.max(f32::EPSILON),
                _ => shown / total.max(f32::EPSILON),
            };
            bytes.extend(
                [color(0), color(1), color(2), alpha].map(|c| c.round().clamp(0.0, 255.0) as u8),
            );
        }
    }
    bytes
}

fn read_shape(
    archive: &Archive,
    name: &str,
    pictures: &mut HashMap<String, Picture>,
) -> Option<Shape> {
    let mut model = xbf::parse(&archive.read(name)?)?;
    for texture in &model.textures {
        if !pictures.contains_key(texture) {
            let layer = pictures
                .values()
                .filter(|picture| picture.layer().is_some())
                .count();
            pictures.insert(texture.clone(), read_picture(archive, texture, layer));
        }
    }
    let used: Vec<&Picture> = model
        .textures
        .iter()
        .map(|texture| &pictures[texture])
        .collect();
    let mut shape = Shape {
        sequences: std::mem::take(&mut model.sequences),
        slides: std::mem::take(&mut model.slides),
        sounds: std::mem::take(&mut model.sounds),
        glows: is_effect(name),
        cued: model.cues.iter().map(|(_, part)| part.clone()).collect(),
        ..Shape::default()
    };
    for object in &model.objects {
        gather(object, None, &IDENTITY, false, &used, &mut shape);
    }
    // Only the palace raises its warhead, in its `Move Start`: the Death Hand's own model has
    // the part too, and is all of it in flight.
    if shape
        .sequences
        .iter()
        .any(|sequence| sequence.name == MOVE_START)
    {
        shape.warhead = part_named(&model.objects, WARHEAD);
    }
    repaint(
        archive,
        &model,
        &shape.sequences.clone(),
        pictures,
        &mut shape.parts,
    );
    take_turns(&mut shape.parts);
    let (footprint, top) = reach(&shape);
    let (square, height) = halo_square(&model.objects, &shape).unwrap_or((footprint, top));
    shape.reach = square;
    shape.halo_height = height.max(top + HALO_CLEARANCE);
    let building = name.to_lowercase().starts_with(BUILDINGS);
    read_particles(archive, &model, pictures, &mut shape, building);
    // With no part to lift its barrel, it is what holds the end of its first weapon that does.
    if !shape.parts.iter().any(|part| part.lift)
        && let Some(holder) = shape
            .parts
            .iter()
            .find(|part| part.muzzle == Some(0))
            .and_then(|part| part.parent)
    {
        shape.parts[holder].lift = true;
    }
    Some(shape)
}

/// How far a shape's first frame reaches along its x and its z, the least and the most of
/// each, and how high its top is.
fn reach(shape: &Shape) -> ([f32; 4], f32) {
    let worlds = pose(shape, 0.0, 0.0, 0);
    let points = shape.parts.iter().zip(&worlds).flat_map(|(part, world)| {
        part.faces
            .iter()
            .flat_map(|face| face.points.map(|at| xbf::point(world, at)))
    });
    let far = ([f32::MAX, f32::MAX, f32::MIN, f32::MIN], f32::MIN);
    points.fold(far, |([x0, z0, x1, z1], top), [x, y, z]| {
        ([x0.min(x), z0.min(z), x1.max(x), z1.max(z)], top.max(y))
    })
}

/// Where a shape's halo part lies in its first frame, the least and the most of its x and its
/// z, and how high: the part GAME.EXE lays the selection halo out by, the first whose name has
/// `^` in it (`#^^0`, found at 0x4faa82), a square over the model as wide as its scale makes it.
fn halo_square(objects: &[Object], shape: &Shape) -> Option<([f32; 4], f32)> {
    fn flat<'a>(objects: &'a [Object], into: &mut Vec<&'a Object>) {
        for object in objects {
            into.push(object);
            flat(&object.children, into);
        }
    }
    let mut order = Vec::new();
    flat(objects, &mut order);
    let (at, object) = order
        .iter()
        .enumerate()
        .find(|(_, object)| object.name.contains('^'))?;
    let world = pose(shape, 0.0, 0.0, 0).get(at).copied()?;
    let far = ([f32::MAX, f32::MAX, f32::MIN, f32::MIN], f32::MIN);
    let (square, height) =
        object
            .vertices
            .iter()
            .fold(far, |([x0, z0, x1, z1], height), vertex| {
                let [x, y, z] = xbf::point(&world, vertex.position);
                ([x0.min(x), z0.min(z), x1.max(x), z1.max(z)], height.max(y))
            });
    (square[0] <= square[2]).then_some((square, height))
}

/// The selection halo as the disc's script lays it out (read at 0x4c8220): pictures lying on
/// the ground under what is selected, each layer's whole one under what of its full one its
/// share wipes round, and the chevrons of a unit's rank over it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Halo {
    /// How far the ring under the health turns each update, in radians: `HaloSpeed`.
    turn: f32,
    /// The ring that turns under the health: `Halo`.
    ring: Option<usize>,
    /// The health's ring by how much is left, from the least: `Health`, numbered on.
    health: Vec<usize>,
    /// What a harvester or an APC carries, a refinery's spice and a shield, each empty and
    /// full: `Carry`, `Spice` and `Shield`.
    carry: [Option<usize>; 2],
    spice: [Option<usize>; 2],
    shield: [Option<usize>; 2],
    /// A unit's chevrons by its rank, from the first: `Veteran`, numbered on.
    veteran: Vec<usize>,
    /// How wide the chevrons are over a machine: `GuardShieldSize`.
    size: f32,
    /// The pictures laid over what is under them by their alpha: those marked `!` but not `@`,
    /// as GAME.EXE's picture loader marks them (0x41c931). The rest, marked both, it adds.
    over: Vec<usize>,
}

/// Reads the selection halo's script and gives the backend its pictures.
fn read_halo(archive: &Archive, pictures: &mut Vec<u8>, layers: &mut usize) -> Option<Halo> {
    let script = String::from_utf8_lossy(&archive.read(HALO_SCRIPT)?).into_owned();
    let mut over = Vec::new();
    let mut give = |name: &str| {
        let file = archive.read(&format!("{TEXTURES}{name}.tga"))?;
        let mut image = xbf::tga(&file)?;
        if name.contains('@') {
            // Added whole, its alpha counts for nothing: kept whole, its black stays black
            // rather than taking the color of what shows, and so adds nothing.
            image.pixels.iter_mut().for_each(|pixel| pixel[3] = u8::MAX);
        } else if !xbf::tga_has_alpha(&file) {
            give_alpha(name, &mut image);
        }
        pictures.extend(see_through(&image));
        *layers += 1;
        if !name.contains('@') {
            over.push(*layers - 1);
        }
        Some(*layers - 1)
    };
    let mut halo = Halo::default();
    for line in script.lines() {
        let words: Vec<&str> = line.split("//").next()?.split_whitespace().collect();
        let (key, rest) = match words.as_slice() {
            [key, rest @ ..] => (key.to_lowercase(), rest),
            [] => continue,
        };
        match (key.as_str(), rest) {
            ("halospeed", [speed]) => halo.turn = speed.parse().unwrap_or(0.0),
            ("guardshieldsize", [size]) => halo.size = size.parse().unwrap_or(0.0),
            ("halo", [name]) => halo.ring = give(name),
            ("health", [name]) => {
                halo.health = (0..).map_while(|n| give(&format!("{name}{n}"))).collect();
            }
            ("veteran", [name]) => {
                halo.veteran = (0..).map_while(|n| give(&format!("{name}{n}"))).collect();
            }
            ("carry" | "spice" | "shield", [state, name]) => {
                let slot = match key.as_str() {
                    "carry" => &mut halo.carry,
                    "spice" => &mut halo.spice,
                    _ => &mut halo.shield,
                };
                match state.to_lowercase().as_str() {
                    "empty" => slot[0] = give(name),
                    "full" => slot[1] = give(name),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    halo.over = over;
    Some(halo)
}

/// Gives a shape its model's particle systems, their pictures read as the others are, each
/// numbered after its own (`%s%d.tga`, 0x4b34c0), and the frames its animation starts and
/// stops them on its parts at, those of parts it has.
fn read_particles(
    archive: &Archive,
    model: &xbf::Model,
    pictures: &mut HashMap<String, Picture>,
    shape: &mut Shape,
    building: bool,
) {
    for system in &model.particle_systems {
        let names: Vec<String> = match system.frames {
            frames if frames > 0 => (0..frames)
                .map(|frame| format!("{}{frame}.tga", system.picture))
                .collect(),
            _ => vec![format!("{}.tga", system.picture)],
        };
        // A building's light of its own, marked `%`, whose picture keeps no alpha is added
        // by the alpha GAME.EXE makes it, rather than laid over by it: as faint, and never
        // darkening what is behind.
        let marks = &system.picture[..system.picture.len()
            - system
                .picture
                .trim_start_matches(|c: char| !c.is_alphanumeric())
                .len()];
        let own_light = building
            && marks.contains('%')
            && names.first().is_some_and(|name| {
                archive
                    .read(&format!("{TEXTURES}{name}"))
                    .is_some_and(|file| !xbf::tga_has_alpha(&file))
            });
        let blend = match () {
            _ if !system.picture.contains('@') => Blend::Added,
            _ if own_light => Blend::Glowing,
            _ => Blend::SeenThrough,
        };
        let layers = names
            .into_iter()
            .filter_map(|name| {
                // Not added whole, it shows by the alpha GAME.EXE makes it, kept apart from
                // the same picture added whole, as a model's glowing parts show it.
                let key = if blend == Blend::Added {
                    name.clone()
                } else {
                    format!("{name}{MADE_ALPHA}")
                };
                if !pictures.contains_key(&key) {
                    let layer = pictures
                        .values()
                        .filter(|picture| picture.layer().is_some())
                        .count();
                    let mut picture = read_picture(archive, &name, layer);
                    if blend != Blend::Added {
                        make_alpha(archive, &name, &mut picture);
                    }
                    pictures.insert(key.clone(), picture);
                }
                pictures[&key].layer()
            })
            .collect();
        shape.particles.push(Particles {
            system: system.clone(),
            layers,
            blend,
        });
    }
    shape.emissions = model
        .emissions
        .iter()
        .filter_map(|emission| {
            let system = model
                .particle_systems
                .iter()
                .position(|system| system.name == emission.system)?;
            Some(Emission {
                frame: emission.frame,
                system: system as u32,
                part: part_named(&model.objects, &emission.part)? as u32,
                starts: emission.starts,
            })
        })
        .collect();
}

/// Numbers the particle systems of all the shapes among them all, each once by its name, and
/// has each shape's emissions say a system by that number.
fn number_particles<'a>(shapes: impl Iterator<Item = &'a mut Shape>) -> Vec<Particles> {
    let mut all: Vec<Particles> = Vec::new();
    for shape in shapes {
        let numbers: Vec<u32> = std::mem::take(&mut shape.particles)
            .into_iter()
            .map(|particles| {
                let named = |known: &Particles| known.system.name == particles.system.name;
                match all.iter().position(named) {
                    Some(at) => at as u32,
                    None => {
                        all.push(particles);
                        all.len() as u32 - 1
                    }
                }
            })
            .collect();
        for emission in &mut shape.emissions {
            emission.system = numbers[emission.system as usize];
        }
    }
    all
}

/// Which part a model's object of this name became, the parts being gathered from the objects
/// each before what is inside it.
fn part_named(objects: &[Object], name: &str) -> Option<usize> {
    fn names<'a>(objects: &'a [Object], into: &mut Vec<&'a str>) {
        for object in objects {
            into.push(&object.name);
            names(&object.children, into);
        }
    }
    let mut order = Vec::new();
    names(objects, &mut order);
    order.iter().position(|of| of.eq_ignore_ascii_case(name))
}

/// Gives each part the pictures its model's animation puts on it, read as the others are, and
/// a mark the runs it shows in. The parts were gathered from the model's objects each before
/// what is inside it.
fn repaint(
    archive: &Archive,
    model: &xbf::Model,
    sequences: &[xbf::Sequence],
    pictures: &mut HashMap<String, Picture>,
    parts: &mut [Part],
) {
    fn names<'a>(objects: &'a [Object], into: &mut Vec<&'a str>) {
        for object in objects {
            into.push(&object.name);
            names(&object.children, into);
        }
    }
    let mut order = Vec::new();
    names(&model.objects, &mut order);
    for repaint in &model.repaints {
        if !pictures.contains_key(&repaint.picture) {
            let layer = pictures.values().filter(|p| p.layer().is_some()).count();
            let picture = read_picture(archive, &repaint.picture, layer);
            pictures.insert(repaint.picture.clone(), picture);
        }
        let Some(layer) = pictures[&repaint.picture].layer() else {
            continue;
        };
        for (part, _) in parts
            .iter_mut()
            .zip(&order)
            .filter(|(_, name)| **name == repaint.part)
        {
            part.repaints.push((repaint.frame, layer));
        }
    }
    for part in parts.iter_mut() {
        part.repaints.sort_by_key(|&(frame, _)| frame);
    }
    // A mark, `?`, with effects of its own shows only in the runs they are set off in.
    let ranges: Vec<(usize, usize)> = sequences
        .iter()
        .flat_map(|sequence| sequence.ranges.iter().copied())
        .collect();
    for (part, name) in parts.iter_mut().zip(&order) {
        if !name.starts_with(LIGHT_FACE_MARK) {
            continue;
        }
        let shown: Vec<(usize, usize)> = model
            .cues
            .iter()
            .filter(|(_, of)| of == name)
            .flat_map(|&(frame, _)| {
                ranges
                    .iter()
                    .copied()
                    .filter(move |&(first, last)| (first..=last).contains(&frame))
            })
            .collect();
        if !shown.is_empty() {
            let mut shown = shown;
            shown.sort();
            shown.dedup();
            part.shown_in = Some(shown);
        }
    }
}

/// The picture of this name, its marks in front of it saying how it is used, to be the
/// backend's `layer`th if it is painted.
fn read_picture(archive: &Archive, name: &str, layer: usize) -> Picture {
    let marks = &name[..name.len()
        - name
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .len()];
    let strength = strength(marks);
    match archive
        .read(&format!("{TEXTURES}{name}"))
        .and_then(|data| xbf::tga(&data))
        .map(|mut image| {
            for pixel in &mut image.pixels {
                pixel[3] = (f32::from(pixel[3]) * strength).round() as u8;
            }
            image
        }) {
        Some(image) if marks.contains('!') => Picture::Glow {
            image,
            layer,
            see_through: marks.contains('@'),
        },
        Some(image) if marks.contains('@') => Picture::SeeThrough { image, layer },
        Some(image) => Picture::Painted {
            holes: image.pixels.iter().any(|&pixel| is_hole(pixel)),
            image,
            team: marks.contains('='),
            layer,
            self_lit: is_self_lit(name),
        },
        None => Picture::Missing,
    }
}

/// What follows the name of a particle's picture seen through among the pictures read, kept
/// apart from the picture of that name: `:` is in no picture's name.
const MADE_ALPHA: &str = ":made alpha";

/// Gives a picture marked `!` whose file has no alpha of its own the one GAME.EXE makes it as
/// it hands it over (`0x408d0d`): from the two digits right after its `!`, if they are, that
/// figure up to 15, 17 times over (`0x41c973`); otherwise its brightest of red, green and
/// blue, a quarter of it.
fn make_alpha(archive: &Archive, name: &str, picture: &mut Picture) {
    let (Picture::Glow { image, .. } | Picture::SeeThrough { image, .. }) = picture else {
        return;
    };
    if !name.contains('!') {
        return;
    }
    let file = archive.read(&format!("{TEXTURES}{name}"));
    if file.as_deref().is_none_or(xbf::tga_has_alpha) {
        return;
    }
    give_alpha(name, image);
}

/// Gives a picture marked `!` whose file keeps no alpha the one GAME.EXE makes it, as
/// `make_alpha` says.
fn give_alpha(name: &str, image: &mut Image) {
    let Some(after) = name.find('!').map(|at| &name.as_bytes()[at + 1..]) else {
        return;
    };
    let figure = match after {
        [tens, ones, ..] if tens.is_ascii_digit() && ones.is_ascii_digit() => {
            Some((u32::from(tens - b'0') * 10 + u32::from(ones - b'0')).min(15) as u8)
        }
        _ => None,
    };
    for pixel in &mut image.pixels {
        pixel[3] = figure.map_or(pixel[0].max(pixel[1]).max(pixel[2]) >> 2, |figure| {
            figure * 17
        });
    }
}

/// The pictures the large windtraps and smelters, cut from the original, show that are lit
/// though their models never got the marks for it: the windtrap panels the small windtraps
/// show lit as their `?Spotlight` parts, and the smelters' lava.
const SELF_LIT: [&str; 5] = [
    "AT_WT_Front2_64.tga",
    "or_wt_front2_128.tga",
    "AT_SM_Lava128.tga",
    "HK_SM_Lava_64.tga",
    "Or_SM_Lava128.tga",
];

/// Whether a picture is light of its own, shown at its own brightness wherever it is: marked
/// `%` in front of its name, as the Harkonnen windtrap's panel is, or one of `SELF_LIT`.
fn is_self_lit(name: &str) -> bool {
    let marks = name.len()
        - name
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .len();
    name[..marks].contains('%') || SELF_LIT.iter().any(|lit| lit.eq_ignore_ascii_case(name))
}

/// How strongly a picture shows, by the figure among the marks in front of its name, in
/// tenths: `!5flash04` and `!05halfblack` show at half, `@50black` too; whole without one.
fn strength(marks: &str) -> f32 {
    let digits: String = marks.chars().filter(char::is_ascii_digit).collect();
    let Ok(mut tenths) = digits.parse::<u32>() else {
        return 1.0;
    };
    while tenths >= 10 && tenths % 10 == 0 {
        tenths /= 10;
    }
    (tenths as f32 / 10.0).clamp(0.0, 1.0)
}

/// Whether an object is one of a model's lights, whose glowing faces show where the original
/// lights it up: a searchlight's beam and the spot it throws, a lamp, a flare.
fn is_light(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["spot", "light", "flare"]
        .iter()
        .any(|word| name.contains(word))
}

/// Whether an object is only there to mark something for the game: a place, a light, a shadow,
/// a selection box or a muzzle, not a part to see. What is inside it can still be.
fn is_marker(name: &str) -> bool {
    name.starts_with(['?', '#', '>', '%', '{'])
        || name.starts_with("SLCT")
        || name.to_ascii_lowercase().starts_with("shadow")
}

/// Adds an object and what is in it to the shape as parts, in its `parent`, placed there by
/// its parents' transforms at the first frame, `above`; into its head once the part that turns
/// has been come to.
fn gather(
    object: &Object,
    parent: Option<usize>,
    above: &[[f32; 4]; 4],
    in_head: bool,
    pictures: &[&Picture],
    shape: &mut Shape,
) {
    let world = times(&object.transform, above);
    let turns_here = !in_head && shape.pivot.is_none() && object.name.contains("::0");
    if turns_here {
        shape.pivot = Some(to_place([world[3][0], world[3][1], world[3][2]]));
    }
    let head = in_head || turns_here;
    // An effect's part that shows only when it is set off, painted with a picture not marked
    // to be seen through, is added whole, as the Hawk Strike's beams and hawk are.
    let added = shape.glows
        && (object.name.starts_with(LIGHT_FACE_MARK) || shape.cued.contains(&object.name));
    let mut faces = Vec::new();
    // A part that bends is a body's, as a worm's jaw is, however it is named.
    if (!is_marker(&object.name) || object.bending.is_some()) && !added {
        for face in &object.faces {
            let picture = face.texture.and_then(|n| pictures.get(n).copied());
            // Drawn among its veils, unshaded.
            if matches!(picture, Some(Picture::Painted { self_lit: true, .. })) {
                continue;
            }
            let Some((color, team)) = paint(face, picture) else {
                continue;
            };
            let corner = |n: usize| object.vertices[face.corners[n]];
            let points: [[f32; 3]; 3] = std::array::from_fn(|n| corner(n).position);
            let normals: [[f32; 3]; 3] = std::array::from_fn(|n| corner(n).normal);
            let said = (0..3).map(|i| normals.iter().map(|n| n[i]).sum::<f32>());
            let front = winding_normal(&points)
                .into_iter()
                .zip(said)
                .map(|(a, b)| a * b)
                .sum::<f32>();
            let face = Face {
                points,
                normals,
                color,
                team,
                picture: match picture {
                    Some(Picture::Painted { layer, .. }) => Some(*layer),
                    _ => None,
                },
                uv: face.uv,
                two_sided: matches!(picture, Some(Picture::Painted { holes: true, .. })),
                corners: face.corners,
                winding: if front < 0.0 { -1.0 } else { 1.0 },
            };
            if head {
                for &position in &face.points {
                    shape.sunk = shape.sunk.max(-point(&world, position)[1]);
                }
            }
            faces.push(face);
        }
    }
    // A light's glows, and a glow whose picture slides over it, as a windtrap's wind does;
    // and what is seen through, unless it only shows when something has happened to the
    // unit, as the mark of a leech in it does.
    let flows = shape.slides.iter().any(|slide| slide.part == object.name);
    // A mark that bends glows as its frames have it, as a NIAB tank's portal opening; a body
    // that bends, as a worm's, is lit as the rest of the model.
    let bends = object.bending.is_some() && is_marker(&object.name);
    let shield = object.name.contains(SHIELD_MARK);
    let lit = is_light(&object.name) || flows || shape.glows || bends || shield;
    // A shot's, a flash's or a hit's box that only marks where an effect plays shows nothing.
    let leech = object.name.contains(LEECH_MARK);
    let shown = leech
        || shield
        || !object.name.contains(CONDITION_MARK)
            && !(shape.glows && object.name.contains(GLINT_MARK));
    let veils = object
        .faces
        .iter()
        .filter_map(|face| {
            let (layer, shows) = match face.texture.and_then(|n| pictures.get(n).copied()) {
                Some(Picture::Glow { layer, .. }) if lit && shown => (*layer, Shows::Glowing),
                Some(Picture::Painted { layer, .. }) if added && shown => (*layer, Shows::Added),
                // Light of its own, shown unshaded and covering what is behind it.
                Some(Picture::Painted {
                    layer,
                    self_lit: true,
                    ..
                }) if shown && !is_marker(&object.name) => (*layer, Shows::Unlit),
                // A light kept out of sight as a mark, painted with a picture not marked to
                // glow, shows it unlit and covering what is behind, as a windtrap's front and
                // back panels do; a box that only marks where a light is, `#`, shows nothing.
                Some(Picture::Painted { layer, .. })
                    if lit && shown && object.name.starts_with(LIGHT_FACE_MARK) =>
                {
                    (*layer, Shows::Unlit)
                }
                // An effect's, such as a shot's smoke, as it was before models were lit.
                Some(Picture::SeeThrough { layer, .. }) if shown && shape.glows => {
                    (*layer, Shows::Unlit)
                }
                Some(Picture::SeeThrough { layer, .. }) if shown => (*layer, Shows::Lit),
                // A picture also marked to be seen through, on what is no light and no mark, is
                // seen through as the rest: glass, and a big worm's teeth and slobber.
                Some(Picture::Glow {
                    layer,
                    see_through: true,
                    ..
                }) if shown && !is_marker(&object.name) => (*layer, Shows::Lit),
                _ => return None,
            };
            Some(Veil {
                points: face.corners.map(|corner| object.vertices[corner].position),
                normals: face.corners.map(|corner| object.vertices[corner].normal),
                corners: face.corners,
                layer,
                uv: face.uv,
                shows,
            })
        })
        .collect();
    shape.parts.push(Part {
        faces,
        veils,
        parent,
        transform: object.transform,
        animation: object.animation.clone(),
        bending: object.bending.clone(),
        head,
        slide: shape
            .slides
            .iter()
            .find(|slide| slide.part == object.name)
            .map_or([0.0; 2], |slide| slide.step),
        lift: !shape.parts.iter().any(|part| part.lift) && object.name.contains("::1"),
        swivel: object.name == SWIVEL,
        beam: object.name.to_ascii_lowercase().contains(SEARCHLIGHT),
        glint: glint_of(object),
        numbered_light: glint_of(object)
            .filter(|_| {
                object
                    .animation
                    .as_ref()
                    .is_none_or(|animation| animation.poses.len() <= 1)
            })
            .and_then(|_| {
                let name = object.name.to_ascii_lowercase();
                let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
                let number = name[stem.len()..].parse().ok()?;
                Some((stem.to_string(), number))
            }),
        turn: None,
        leech,
        shield,
        set_up: object
            .children
            .iter()
            .any(|child| child.name.contains(DUG_IN_TURRET))
            && object.animation.as_ref().is_some_and(|animation| {
                let [x, y, z, _] = animation.poses.first().map_or([0.0; 4], |pose| pose[3]);
                animation.poses.iter().all(|pose| {
                    let [px, py, pz, _] = pose[3];
                    (px - x).hypot(py - y).hypot(pz - z) <= SET_UP_GUN_STILL
                })
            }),
        muzzle: object
            .name
            .strip_prefix(MUZZLE_MARK)
            .map(|rest| rest.trim_start_matches(|c: char| !c.is_ascii_digit()))
            .and_then(|rest| {
                let digits =
                    rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
                rest[..digits].parse().ok()
            }),
        pad: object
            .name
            .split_once(SLIDING_PAD)
            .and_then(|(_, number)| number.parse().ok()),
        repaints: Vec::new(),
        shown_in: None,
    });
    let this = shape.parts.len() - 1;
    for child in &object.children {
        gather(child, Some(this), &world, head, pictures, shape);
    }
}

/// What a light's mark that shows its faces is named with, as a windtrap's panels; a light's
/// mark named with `GLINT_MARK` is only a box where it shines.
const LIGHT_FACE_MARK: char = '?';
const GLINT_MARK: char = '#';

/// The middle of a box that marks where a light shines, as `#light01`, in the object's own
/// space: none for anything else, or a mark with nothing to show where.
fn glint_of(object: &Object) -> Option<[f32; 3]> {
    if !object.name.starts_with(GLINT_MARK) || !is_light(&object.name) {
        return None;
    }
    let count = object.vertices.len() as f32;
    (count > 0.0).then(|| {
        std::array::from_fn(|i| object.vertices.iter().map(|v| v.position[i]).sum::<f32>() / count)
    })
}

/// Has the still lights of one name glow one after another by their numbers, as those round
/// the top of the Atreides construction yard, where there are two or more.
fn take_turns(parts: &mut [Part]) {
    let lights: Vec<(usize, &(String, u32))> = parts
        .iter()
        .enumerate()
        .filter_map(|(at, part)| Some((at, part.numbered_light.as_ref()?)))
        .collect();
    let turns: Vec<(usize, (usize, usize))> = lights
        .iter()
        .filter_map(|&(at, (stem, number))| {
            let same = lights.iter().filter(|(_, (other, _))| other == stem);
            let count = same.clone().count();
            let before = same.filter(|(_, (_, other))| other < number).count();
            (count > 1).then_some((at, (before, count)))
        })
        .collect();
    for (at, turn) in turns {
        parts[at].turn = Some(turn);
    }
}

/// Whether a light that takes its turn with others glows at this time of the battle.
fn has_turn((place, count): (usize, usize), time: f32) -> bool {
    (time / LIGHT_TURN_SECONDS) as usize % count == place
}

/// How long each light of a turn of them glows.
const LIGHT_TURN_SECONDS: f32 = 0.2;

/// The way a triangle's front faces by the way its corners go round, as long as it is big.
fn winding_normal([a, b, c]: &[[f32; 3]; 3]) -> [f32; 3] {
    cross(sub(*b, *a), sub(*c, *a))
}

fn normal(world: &[[f32; 4]; 4], [x, y, z]: [f32; 3]) -> [f32; 3] {
    let way: [f32; 3] =
        std::array::from_fn(|c| x * world[0][c] + y * world[1][c] + z * world[2][c]);
    let length = way.iter().map(|c| c * c).sum::<f32>().sqrt();
    if length > 0.0 {
        way.map(|c| c / length)
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// A point of the original's model as [along, up, across].
fn to_place([x, y, z]: [f32; 3]) -> [f32; 3] {
    [-z, y, x]
}

/// A face's color and its share of house color, from points spread over its picture under
/// it; `None` if the picture is a glow, or mostly shows what is behind it.
fn paint(face: &xbf::Face, picture: Option<&Picture>) -> Option<([f32; 3], f32)> {
    let (image, house, holes) = match picture {
        Some(Picture::Painted {
            image, team, holes, ..
        }) => (image, *team, *holes),
        Some(Picture::Glow { .. } | Picture::SeeThrough { .. }) => return None,
        Some(Picture::Missing) | None => return Some((UNPAINTED, 0.0)),
    };
    let (mut color, mut team, mut cover, mut samples) = ([0.0; 3], 0.0, 0.0, 0.0);
    for i in 0..=SAMPLE_STEPS {
        for j in 0..=SAMPLE_STEPS - i {
            let weights = [i, j, SAMPLE_STEPS - i - j].map(|n| n as f32 / SAMPLE_STEPS as f32);
            let uv = std::array::from_fn(|c| (0..3).map(|n| weights[n] * face.uv[n][c]).sum());
            let [r, g, b, a] = image.at(uv).map(|c| f32::from(c) / 255.0);
            // Magenta is where a picture is see-through.
            let a = if r > 0.9 && g < 0.1 && b > 0.9 {
                0.0
            } else {
                a
            };
            samples += 1.0;
            cover += a;
            if house && r < 0.04 && g < 0.04 && b > 0.06 {
                team += a * b;
            } else {
                color = [0, 1, 2].map(|n| color[n] + a * [r, g, b][n]);
            }
        }
    }
    // One painted with holes shows what is not a hole, as a destroyed building's burnt
    // girders do, however little that is.
    if cover < LEAST_COVER * samples && !(holes && cover > 0.0) {
        return None;
    }
    Some((color.map(|c| c / cover), team / cover))
}

/// The model the original has for the unit, if it has been read: a building's or a tower's
/// construction model while it plays it, otherwise as damaged as it is.
fn shape_of(unit: &Unit) -> Option<&'static Shape> {
    let name = model_name(unit)?;
    let original = ORIGINAL.get()?;
    if let Some(shape) = constructing(original, unit, name) {
        return Some(shape);
    }
    let share = unit.health / unit.max_health();
    let damaged = original
        .damaged
        .get(name)
        .and_then(|shapes| as_damaged(share, shapes));
    damaged.or_else(|| original.shapes.get(name))
}

/// The name of the original's whole model of a unit.
fn model_name(unit: &Unit) -> Option<&'static str> {
    if unit.role == Role::Wall {
        let (piece, _) = WallPiece::of(unit.wall_joins);
        WALLS
            .iter()
            .find(|&&(house, _)| house == unit.house)
            .map(|(_, pieces)| pieces[piece as usize])
    } else if unit.role == Role::Mcv && (unit.deployed || assembling(unit).is_some()) {
        CONSTRUCTION_YARDS
            .iter()
            .find(|&&(house, _)| house == unit.house)
            .map(|&(_, name)| name)
    } else if let Role::Extra(extra) = unit.role {
        EXTRAS
            .iter()
            .find(|&&(rules_name, _)| rules_name == extra.rules_name())
            .map(|&(_, name)| name)
    } else if let Role::Prop(Prop::Scenery(scenery)) = unit.role {
        SCENERY
            .iter()
            .find(|&&(rules_name, _)| rules_name == scenery.rules_name())
            .map(|&(_, name)| name)
    } else {
        MODELS
            .iter()
            .find(|&&(role, house, _)| role == unit.role && house.is_none_or(|h| h == unit.house))
            .map(|&(_, _, name)| name)
    }
}

/// The run of its construction model a building going up is playing, or an MCV's yard
/// deploying or packing up, and how far through it it is.
fn assembling(unit: &Unit) -> Option<(&'static str, f32)> {
    let done = unit.yard_assembled();
    match unit.deployment {
        Deployment::Drilling if unit.role == Role::Mcv => Some((CONSTRUCT, done)),
        Deployment::Packing if unit.role == Role::Mcv => Some(("Deconstruct", 1.0 - done)),
        _ if unit.is_under_construction() && unit.role != Role::Mcv => {
            Some((CONSTRUCT, unit.construction_done()))
        }
        _ => None,
    }
}

/// The construction model a unit is playing a run of, if it has that run.
fn constructing<'a>(original: &'a Original, unit: &Unit, name: &str) -> Option<&'a Shape> {
    let (run, _) = assembling(unit)?;
    original
        .constructing
        .get(name)
        .filter(|shape| shape.sequences.iter().any(|sequence| sequence.name == run))
}

/// The sounds a run of a model's animation plays, played from its start: each by its section
/// in the sound tables, and how many seconds into the run it is.
fn sounds_in(sounds: &[(usize, String)], ranges: &[(usize, usize)]) -> Vec<(f32, String)> {
    let mut into = 0;
    let mut heard = Vec::new();
    for &(first, last) in ranges {
        heard.extend(
            sounds
                .iter()
                .filter(|&&(frame, _)| (first..=last).contains(&frame))
                .map(|(frame, name)| {
                    (
                        (into + frame - first) as f32 / FRAMES_PER_SECOND,
                        name.clone(),
                    )
                }),
        );
        into += length((first, last));
    }
    heard
}

/// What the original's model of a unit plays as it is heard: the run it fires with, as
/// `frame` picks it, or the run it dies with, a soldier's as it was wounded, and a building's
/// or a tower's as its ruin goes up. Each sound, by its section in the sound tables, comes
/// with how many seconds after it is heard it plays.
pub fn noise_sounds(noise: &Noise) -> Vec<(f32, String)> {
    let unit = &noise.unit;
    // The rules' `SoundShieldOn` and `SoundShieldOff`, and GAME.EXE's own `ReplicaSpawn`.
    let named = match noise.made {
        Made::Shield { up: true } => Some("ShieldOn"),
        Made::Shield { up: false } => Some("ShieldOff"),
        Made::Projected => Some("ReplicaSpawn"),
        _ => None,
    };
    if let Some(name) = named {
        return vec![(0.0, name.to_string())];
    }
    let Some((original, name)) = ORIGINAL.get().zip(model_name(unit)) else {
        return Vec::new();
    };
    if let Made::Died { .. } = noise.made
        && matches!(unit.kind, UnitKind::Building | UnitKind::Tower)
    {
        return original.ruins.get(name).cloned().unwrap_or_default();
    }
    let Some(shape) = original.shapes.get(name) else {
        return Vec::new();
    };
    let find = |names: &[&str]| {
        names.iter().find_map(|&name| {
            shape
                .sequences
                .iter()
                .find(|sequence| sequence.name == name)
                .map(|sequence| sequence.ranges.as_slice())
        })
    };
    let run = match noise.made {
        Made::Fired { .. } if unit.deployed => find(&["Deployed Fire", "Fire 1"]),
        Made::Fired { second: true } => find(&["Fire 1", "Fire 0"]),
        Made::Fired { second: false } => find(&["Fire 0"]),
        Made::Died { wound, second } if unit.kind == UnitKind::Infantry => death_run(
            shape,
            &Body {
                unit: *unit,
                wound,
                second,
                age: 0.0,
            },
        ),
        Made::Died { .. } => find(&[EXPLODE]),
        Made::Shield { .. } | Made::Projected => None,
    };
    run.map_or_else(Vec::new, |ranges| sounds_in(&shape.sounds, ranges))
}

/// What a unit's model is heard playing between two times of the battle, as its animation
/// comes to the frames its sounds are cued on: a Buzzsaw's saw as it starts, goes and stops,
/// footsteps, engines, a windtrap's hum. Each comes with how many seconds on it plays. What it
/// fires and how it dies are heard as they happen, by `noise_sounds`, so not here.
pub fn unit_sounds(unit: &Unit, before: f32, now: f32) -> Vec<(f32, String)> {
    let Some(shape) = shape_of(unit).filter(|_| unit.alive) else {
        return Vec::new();
    };
    // A construction model's run goes by how far the building is up, which it was less so.
    let mut then = *unit;
    if assembling(unit).is_some() {
        then.constructing += now - before;
    }
    let (from, to) = (frame(shape, &then, before), frame(shape, unit, now));
    if from == to {
        return Vec::new();
    }
    // A few frames on in the same run, all those passed; otherwise only the one come to.
    let passed = |cue: usize| {
        if to > from && to - from <= FRAMES_PASSED_AT_MOST {
            from < cue && cue <= to
        } else {
            cue == to
        }
    };
    let heard_elsewhere = |cue: usize| {
        shape.sequences.iter().any(|sequence| {
            let name = sequence.name.as_str();
            let elsewhere = name.contains("Fire")
                || name == EXPLODE
                || ["Shot", "Burnt", "Blow Up", "Gassed", "Run Over", "Death"]
                    .iter()
                    .any(|death| name.contains(death));
            elsewhere
                && sequence
                    .ranges
                    .iter()
                    .any(|&(first, last)| (first..=last).contains(&cue))
        })
    };
    shape
        .sounds
        .iter()
        .filter(|&&(cue, _)| passed(cue) && !heard_elsewhere(cue))
        .map(|(_, name)| (0.0, name.clone()))
        .collect()
}

/// The most frames a unit's animation is taken to have gone on by between two looks.
const FRAMES_PASSED_AT_MOST: usize = 4;

/// What the models say of their particle systems, for the battle to run them by.
pub fn model_particles() -> ModelParticles {
    ModelParticles {
        cues: particle_cues,
        nozzle: particle_nozzle,
        system: |number| Some(&particles(number)?.system),
        plays_construction: plays_assembly,
    }
}

/// One of the models' particle systems by its number, once they are read.
fn particles(number: u32) -> Option<&'static Particles> {
    ORIGINAL.get()?.particles.get(number as usize)
}

/// A unit's, a dead soldier's or a shot's model, and the frame it is at now.
fn frame_of(posing: Posing) -> Option<(&'static Shape, usize)> {
    match posing {
        Posing::Unit(unit, time) => {
            let shape = shape_of(unit)?;
            Some((shape, frame(shape, unit, time)))
        }
        Posing::Body(body) => {
            let shape = shape_of(&body.unit)?;
            Some((shape, body_frame(shape, body)))
        }
        Posing::Shot(shot) => {
            let shape = shot_shape(shot.gun())?;
            Some((shape, shot_frame(shape, shot.flown())))
        }
    }
}

/// The particle systems a model's animation starts and stops going on from the frame it was
/// last at to the one it is at now, in turn: at the frames it has passed, on in the same run;
/// or else at those of the run it was in that it did not get to, up to that run's last, and
/// at those of the run it has come to, from that run's first, as GAME.EXE plays each run to
/// its last frame. A model not looked at before comes to its run from its first frame.
fn particle_cues(posing: Posing, before: Option<u32>) -> Cues {
    let Some((shape, now)) = frame_of(posing).filter(|(shape, _)| !shape.emissions.is_empty())
    else {
        return (Vec::new(), None);
    };
    let before = before.map(|frame| frame as usize);
    if before == Some(now) {
        return (Vec::new(), Some(now as u32));
    }
    let run_of = |frame: usize| {
        shape
            .sequences
            .iter()
            .flat_map(|sequence| sequence.ranges.iter().copied())
            .filter(|&(first, last)| (first..=last).contains(&frame))
            .min_by_key(|&(first, last)| last - first)
            .unwrap_or((frame, frame))
    };
    let passed = match before {
        Some(before) if now > before && run_of(before) == run_of(now) => {
            vec![(before + 1, now)]
        }
        Some(before) => vec![(before + 1, run_of(before).1), (run_of(now).0, now)],
        None => vec![(run_of(now).0, now)],
    };
    let cues = passed
        .into_iter()
        .flat_map(|(first, last)| {
            shape
                .emissions
                .iter()
                .filter(move |emission| (first..=last).contains(&emission.frame))
        })
        .map(|emission| Cue {
            system: emission.system,
            part: emission.part,
            starts: emission.starts,
        })
        .collect();
    (cues, Some(now as u32))
}

/// Where a part of a unit's, a dead soldier's or a shot's model is on the battlefield now, and the way
/// its particle systems give off their particles from it, as GAME.EXE has it (0x410510): out of
/// its middle, along its -z. None if its model has no such system on that part.
fn particle_nozzle(posing: Posing, system: u32, part: u32) -> Option<(Point, Point)> {
    let (shape, frame) = frame_of(posing)?;
    let (pitch, swing, (body, head)) = match posing {
        Posing::Unit(unit, _) => (unit.tube_pitch, unit.gun_turn, places(shape, unit)),
        Posing::Body(body) => {
            let unit = sunk(body);
            (unit.tube_pitch, unit.gun_turn, places(shape, &unit))
        }
        Posing::Shot(shot) => {
            let body = facing_along(shot.position, shot.direction);
            (0.0, 0.0, (body, body))
        }
    };
    shape
        .emissions
        .iter()
        .any(|emission| emission.system == system && emission.part == part)
        .then_some(())?;
    let index = part as usize;
    let part = shape.parts.get(index)?;
    let world = pose(shape, pitch, swing, frame).into_iter().nth(index)?;
    let (place, from) = if part.head {
        (head, shape.pivot.unwrap_or_default())
    } else {
        (body, [0.0; 3])
    };
    let middle = to_place(point(&world, [0.0; 3]));
    let ahead = to_place(point(&world, [0.0, 0.0, -1.0]));
    let [x, y, z] = place.point(std::array::from_fn(|i| middle[i] - from[i]));
    let [dx, dy, dz] = place.way(std::array::from_fn(|i| ahead[i] - middle[i]));
    let length = (dx * dx + dy * dy + dz * dz).sqrt().max(f32::EPSILON);
    Some(((x, y, z), (dx / length, dy / length, dz / length)))
}

/// How a particle of one of the models' particle systems looks after the updates it has been
/// moved for, as GAME.EXE changes it each update (0x4b2fde): which of its system's pictures it
/// shows, its color, which it shows its pictures in, half how wide it is, and whether it is
/// added to what is behind it. None for one with no picture to show.
pub(super) fn mote_look(mote: &Mote) -> Option<MoteLook> {
    let particles = particles(mote.system)?;
    let system = &particles.system;
    let moved = mote.moves.checked_sub(1)? as i32;
    let picture = moved / (system.frame_updates + 1).max(1) % system.frames.max(1);
    let layer = *particles.layers.get(picture as usize)?;
    let changes = |after: i32| {
        if after < 0 {
            0
        } else {
            (moved - after + 1).max(0)
        }
    };
    let color = std::array::from_fn(|i| {
        let color = system.color[i] + system.color_step[i] * changes(system.color_after);
        color.clamp(0, 255) as f32 / 255.0
    });
    Some(MoteLook {
        layer,
        color,
        half: system.size * 0.5 * system.growth.powi(changes(system.growth_after)),
        level: match particles.blend {
            Blend::Added => ADDED,
            Blend::Glowing => GLOW,
            Blend::SeenThrough => SEEN_THROUGH,
        },
    })
}

/// How a particle of one of the models' particle systems looks: see `mote_look`.
pub(super) struct MoteLook {
    pub layer: usize,
    pub color: [f32; 3],
    pub half: f32,
    /// The level it is drawn at among the decals: `ADDED`, `GLOW` or `SEEN_THROUGH`.
    pub level: f32,
}

/// Of a building's damaged models, the one for this share of its health left: the worst it
/// is down to that there is, or none while it is still whole enough.
fn as_damaged<T>(share: f32, shapes: &[Option<T>; 2]) -> Option<&T> {
    DAMAGED_BELOW
        .iter()
        .zip(shapes)
        .rev()
        .find_map(|(&below, shape)| shape.as_ref().filter(|_| share < below))
}

/// Which of the pictures given to the backend is the picture-in-picture's frame, once the
/// disc's pictures have been read.
pub fn reticule() -> Option<usize> {
    ORIGINAL.get()?.reticule
}

/// Which of the pictures given to the backend is the logo of this name, one of `LOGOS`, once
/// the disc's pictures have been read.
pub fn logo(name: &str) -> Option<usize> {
    ORIGINAL.get()?.logos.get(name).copied()
}

/// How many frames the shimmer of an invisible unit has.
const STEALTH_FRAMES: usize = 8;

/// Which of the pictures given to the backend the shimmer of an invisible unit is at this time
/// of the battle, going round its frames one each update, once the disc's pictures are read.
pub fn stealth(time: f32) -> Option<usize> {
    let frames = &ORIGINAL.get()?.stealth;
    frames
        .get(looped(
            &[(0, frames.len())],
            (time * FRAMES_PER_SECOND) as usize,
        ))
        .copied()
}

/// Which of the pictures given to the backend is the build button of this role for this
/// house, grey while it cannot be made, once the disc's are read.
pub fn icon(role: Role, house: Faction, grey: bool) -> Option<usize> {
    let (lit, dim) = ORIGINAL.get()?.icons[icon_at(role, house)?]?;
    Some(if grey { dim } else { lit })
}

/// Which of the pictures is a palace's superweapon's button, grey while it charges.
pub fn superweapon_icon(weapon: Superweapon, grey: bool) -> Option<usize> {
    let at = SUPERWEAPON_ICONS
        .iter()
        .position(|&(of, ..)| of == weapon)?;
    let (lit, dim) = ORIGINAL.get()?.superweapon_icons[at]?;
    Some(if grey { dim } else { lit })
}

/// Which of the pictures is the Upgrades menu's button for a building of this role of this
/// house: a refinery's is the pad it gains, a deployed MCV's the construction yard, and any
/// other building's its own build button.
pub fn upgrade_icon(role: Role, house: Faction, grey: bool) -> Option<usize> {
    let which = match role {
        Role::Refinery => 0,
        Role::Mcv => 1,
        _ => return icon(role, house, grey),
    };
    let at = UPGRADE_ICONS.iter().position(|&(of, _)| of == house)?;
    let (lit, dim) = ORIGINAL.get()?.upgrade_icons[at][which]?;
    Some(if grey { dim } else { lit })
}

/// Which of `ICONS` is the build button of this role for this house.
fn icon_at(role: Role, house: Faction) -> Option<usize> {
    ICONS
        .iter()
        .position(|&(of, only, ..)| of == role && only.is_none_or(|h| h == house))
}

/// Whether the disc is known to have a build button for this role of this house.
#[cfg(test)]
pub fn names_icon(role: Role, house: Faction) -> bool {
    icon_at(role, house).is_some()
}

/// Whether a building going up, or an MCV's yard putting itself together or folding up, is
/// playing that on the original's construction model.
pub(super) fn plays_assembly(unit: &Unit) -> bool {
    let (Some(original), Some(name)) = (ORIGINAL.get(), model_name(unit)) else {
        return false;
    };
    constructing(original, unit, name).is_some()
}

/// Which frame of its model a palace with a superweapon to fire is at: opening over its
/// `Move Start` so as to be open just as its superweapon is ready, open, as its `Move` has it,
/// until it fires, then closing over its `Move Stop`. A palace whose `Move Stop` is only its
/// open frame, as the Harkonnen one, whose warhead has gone, stands again at once. None for
/// anything else.
fn palace_frame(shape: &Shape, unit: &Unit, played: usize) -> Option<usize> {
    if !matches!(unit.role, Role::Palace(_)) || unit.is_under_construction() {
        return None;
    }
    let find = |name: &str| {
        shape
            .sequences
            .iter()
            .find(|sequence| sequence.name == name)
            .map(|sequence| sequence.ranges.as_slice())
    };
    let (start, hold, stop) = (find(MOVE_START)?, find(MOVE)?, find(MOVE_STOP)?);
    let frames = |ranges: &[(usize, usize)]| ranges.iter().copied().map(length).sum::<usize>();
    let since = unit.let_out * FRAMES_PER_SECOND;
    if stop != hold && since < frames(stop) as f32 {
        return once(stop, since as usize);
    }
    let left = unit.charge_left * FRAMES_PER_SECOND;
    let opens = frames(start) as f32;
    if left <= 0.0 {
        Some(looped(hold, played))
    } else if left < opens {
        once(start, (opens - left) as usize)
    } else {
        Some(looped(
            find(STATIONARY)?,
            played + unit.id as usize * FRAMES_APART,
        ))
    }
}

/// Which frame of its model's animation a unit is at, by what it is doing and the time of the
/// battle: its gun going up, a shot it has just fired, or one of its loops. A building goes
/// round its loop standing; a tower stays at the first.
fn frame(shape: &Shape, unit: &Unit, time: f32) -> usize {
    let find = |name: &str| {
        shape
            .sequences
            .iter()
            .find(|sequence| sequence.name == name)
            .map(|sequence| sequence.ranges.as_slice())
    };
    if let Some((name, share)) = assembling(unit)
        && let Some(ranges) = find(name)
    {
        let total: usize = ranges.iter().copied().map(length).sum();
        let at = ((total as f32 * share) as usize).min(total.saturating_sub(1));
        return once(ranges, at).unwrap_or(0);
    }
    // A tower plays its model's run of firing as it fires, a rocket turret's tubes kicking
    // back; those that rise out of the ground do so by themselves.
    if unit.kind == UnitKind::Tower {
        let rises = matches!(unit.role, Role::OrGasTurret | Role::OrPopUpTurret);
        return find(FIRE)
            .filter(|_| !rises && unit.revealed > 0.0)
            .and_then(|ranges| {
                once(
                    ranges,
                    ((REVEAL_SECONDS - unit.revealed) * FRAMES_PER_SECOND) as usize,
                )
            })
            .unwrap_or(0);
    }
    let played = (time * FRAMES_PER_SECOND) as usize;
    if let Some(frame) = palace_frame(shape, unit, played) {
        return frame;
    }
    if unit.kind == UnitKind::Building {
        // Letting out what it has made, it opens, holds open and shuts, as its model's runs
        // of moving have it: a barracks' or a factory's door, a flesh vat's birth.
        if let (Some(start), Some(hold), Some(stop)) =
            (find("Move Start"), find(MOVE), find("Move Stop"))
        {
            let length = |ranges: &[(usize, usize)]| ranges.iter().copied().map(length).sum();
            let (opens, holds, shuts): (usize, usize, usize) =
                (length(start), length(hold), length(stop));
            let since = (unit.let_out * FRAMES_PER_SECOND) as usize;
            let run = match since {
                at if at < opens => once(start, at),
                at if at < opens + holds => once(hold, at - opens),
                at if at < opens + holds + shuts => once(stop, at - opens - holds),
                _ => None,
            };
            if let Some(frame) = run.filter(|_| unit.let_out.is_finite()) {
                return frame;
            }
        }
        return find("Stationary").map_or(0, |ranges| {
            looped(ranges, played + unit.id as usize * FRAMES_APART)
        });
    }
    // A NIAB tank going into its portal, or coming out of it, as far as it has got.
    let portal = match unit.teleport {
        Teleport::Leaving { since, .. } => Some(("Enter Portal", since / PORTAL_IN_SECONDS)),
        Teleport::Arriving(since) => Some(("Exit Portal", since / PORTAL_OUT_SECONDS)),
        _ => None,
    };
    if let Some((name, share)) = portal
        && let Some(&[(first, last), ..]) = find(name)
    {
        return first + ((last - first) as f32 * share.min(1.0)) as usize;
    }
    // Setting up what it deploys, or packing it up, as far as it has got.
    if unit.is_setting_up_or_packing() {
        let (name, share) = if unit.deployed {
            ("Deploy Gun", unit.popped)
        } else {
            ("Undeploy Gun", 1.0 - unit.popped)
        };
        if let Some(&[(first, last), ..]) = find(name) {
            return first + ((last - first) as f32 * share) as usize;
        }
    }
    if unit.role == Role::OrKobra
        && unit.popped > 0.0
        && let Some(&[(first, last), ..]) = find("Deploy Gun")
    {
        return first + ((last - first) as f32 * unit.popped.min(1.0)) as usize;
    }
    // A soldier on infantry rock crouches there, and fires crouching.
    let crouches = unit.kind == UnitKind::Infantry && unit.on_inf_rock;
    let fire = if unit.deployed {
        ["Deployed Fire", "Fire 1"]
    } else if crouches {
        ["CrouchFire", FIRE]
    } else {
        [FIRE, FIRE]
    };
    if unit.revealed > 0.0
        && let Some(frame) = fire.iter().find_map(|&name| find(name)).and_then(|ranges| {
            once(
                ranges,
                ((REVEAL_SECONDS - unit.revealed) * FRAMES_PER_SECOND) as usize,
            )
        })
    {
        return frame;
    }
    // A harvester eating a spot lowers its scoop, eats and raises it again over the time it
    // eats there.
    if unit.role == Role::Harvester
        && unit.is_harvesting()
        && let (Some(&[start, ..]), Some(&[hold, ..]), Some(&[end, ..])) = (
            find("Harv Eat Start"),
            find("Harv Eat Hold"),
            find("Harv Eat End"),
        )
    {
        return start_hold_end((start, hold, end), unit.eating, EAT_SECONDS);
    }
    // Emptying its load onto a pad, it opens up, holds and closes again over the time it takes.
    if unit.role == Role::Harvester
        && matches!(unit.harvest, Harvest::Dumping(_))
        && let (Some(&[start, ..]), Some(&[hold, ..]), Some(&[end, ..])) = (
            find("Harv Unload Start"),
            find("Harv Unload Hold"),
            find("Harv Unload End"),
        )
    {
        let dumped = (1.0 - unit.load / HARVESTER_LOAD) * DUMP_SECONDS;
        return start_hold_end((start, hold, end), dumped, DUMP_SECONDS);
    }
    // Coming down onto the ground or going up off it, as far as it has got.
    if let Some((coming_down, up)) = unit.landing() {
        let (name, share) = if coming_down {
            ("Land", 1.0 - up)
        } else {
            ("Takeoff", up)
        };
        if let Some(&[(first, last), ..]) = find(name) {
            return first + ((last - first) as f32 * share) as usize;
        }
    }
    // A machine turning on the spot before it sets off.
    if let Some(turn) = unit.turning_on_the_spot()
        && let Some(ranges) = find(if turn > 0.0 {
            "Turn Right"
        } else {
            "Turn Left"
        })
    {
        return looped(ranges, played + unit.id as usize * FRAMES_APART);
    }
    // A soldier standing about now and then shifts, one of his idles in turn.
    if unit.kind == UnitKind::Infantry
        && !unit.is_moving()
        && !crouches
        && !unit.deployed
        && !unit.cheering
        && let Some(frame) = idling(&find, played + unit.id as usize * FRAMES_APART)
    {
        return frame;
    }
    let moving = unit.is_moving();
    let names: &[&str] = match unit.harvest {
        _ if unit.kind == UnitKind::Aircraft && unit.altitude > 0.0 && moving => &["Fly", "Move"],
        _ if unit.kind == UnitKind::Aircraft && unit.altitude > 0.0 => &["Hover", "Stationary"],
        Harvest::Dumping(_) if unit.role == Role::Harvester => &["Harv Unload Hold"],
        _ if unit.deployed => &["Deployed Idle 0", "Deploy Gun Hold"],
        _ if moving => &[MOVE],
        _ if crouches => &["Crouch", "Stationary"],
        _ if unit.cheering => &["Win", "Stationary"],
        _ => &["Stationary"],
    };
    names
        .iter()
        .find_map(|&name| find(name))
        .map_or(0, |ranges| {
            looped(ranges, played + unit.id as usize * FRAMES_APART)
        })
}

/// The frame of a run that starts, holds and ends over `total` seconds, this many seconds in:
/// its start played once, then its hold over and over, and its end played out by the last.
fn start_hold_end(
    (start, hold, end): ((usize, usize), (usize, usize), (usize, usize)),
    seconds: f32,
    total: f32,
) -> usize {
    let done = (seconds * FRAMES_PER_SECOND) as usize;
    let end_from = ((total * FRAMES_PER_SECOND) as usize)
        .saturating_sub(length(end))
        .max(length(start));
    if done < length(start) {
        start.0 + done
    } else if done >= end_from {
        end.0 + (done - end_from).min(length(end) - 1)
    } else {
        looped(&[hold], done - length(start))
    }
}

/// How many seconds a soldier stands still between his idles.
const IDLE_EVERY_SECONDS: f32 = 8.0;

/// The frame of the idle a soldier standing still is playing this many frames in, if he is
/// playing one: every `IDLE_EVERY_SECONDS`, the next of his idles once through.
fn idling<'a>(
    find: &impl Fn(&str) -> Option<&'a [(usize, usize)]>,
    played: usize,
) -> Option<usize> {
    let idles: Vec<_> = ["Idle 0", "Idle 1"]
        .iter()
        .filter_map(|&name| find(name))
        .collect();
    let every = (IDLE_EVERY_SECONDS * FRAMES_PER_SECOND) as usize;
    let turn = played / every;
    let ranges = idles.get(turn % idles.len().max(1))?;
    once(ranges, played % every)
}

/// How many frames a range plays: one at least, for one that holds a single frame.
fn length((first, last): (usize, usize)) -> usize {
    (last - first).max(1)
}

/// The frame `played` frames into ranges played one after another, or `None` once past them.
fn once(ranges: &[(usize, usize)], mut played: usize) -> Option<usize> {
    for &range in ranges {
        if played < length(range) {
            return Some(range.0 + played);
        }
        played -= length(range);
    }
    None
}

/// The frame `played` frames into ranges played one after another, over and over.
fn looped(ranges: &[(usize, usize)], played: usize) -> usize {
    let total: usize = ranges.iter().copied().map(length).sum();
    once(ranges, played % total.max(1)).unwrap_or(0)
}

/// What the name of a part holds that shows only when something has happened to the unit.
const CONDITION_MARK: char = '{';
/// What a vehicle model's part that is the leech feeding on it has in its name, as GAME.EXE
/// finds it: `?~~2{LEECH}`, painted with the see-through `Leeched_128.tga`.
const LEECH_MARK: &str = "{LEECH}";
/// What marks the part of a model that is its shield.
const SHIELD_MARK: &str = "{SHIELD}";

/// What the name of a part of a refinery's model holds before the number of its pad, for the
/// pads it slides out as it is upgraded; and what the sequence that slides one out is called,
/// before the same number.
const SLIDING_PAD: &str = "SmallPad";
const PAD_SLIDES_OUT: &str = "Refinery Pad ";

/// What a part of a model that marks one of its weapon ends starts with, before the number of
/// the end.
const MUZZLE_MARK: &str = ">>";

/// Where the unit stands as its model is drawn, its body and its head, which turns on its own
/// about its pivot.
fn places(shape: &Shape, unit: &Unit) -> (Place, Place) {
    let pivot = shape.pivot.unwrap_or_default();
    match unit.kind {
        UnitKind::Aircraft => {
            let body = Place::flying(unit);
            (body, body.moved(pivot))
        }
        // Turned so that its piece joins the walls beside it. As it is made, its +x lies
        // along the world's +x turned a quarter back.
        UnitKind::Building if unit.role == Role::Wall => {
            let (_, turns) = WallPiece::of(unit.wall_joins);
            let heading = (turns as f32 - 1.0) * FRAC_PI_2;
            let body = Place::turned([unit.x, unit.y, unit.z], heading);
            (body, body.moved(pivot))
        }
        // Lined up with the map's grid squares, the front of it out of the side it faces.
        UnitKind::Building => {
            let body = Place::turned([unit.x, unit.y, unit.z], unit.facing.turn() + FRAC_PI_2);
            (body, body.moved(pivot))
        }
        // The head turns on its own, and one that pops up comes up out of the ground.
        UnitKind::Tower => {
            let body = Place::turned([unit.x, unit.y, unit.z], unit.facing.turn() + FRAC_PI_2);
            let mut point = body.point(pivot);
            if unit.role.pops_up() {
                point[1] += unit.popped * shape.sunk;
            }
            (body, Place::turned(point, unit.heading))
        }
        // A machine whose weapon swings round on its own, as a Mongoose's launcher, has its
        // head turned so.
        UnitKind::Vehicle | UnitKind::Infantry => {
            let body = Place::level(unit);
            let head = body.moved(pivot);
            match unit.role.turret_swing() {
                Some(_) => (body, head.yawed(unit.gun_turn)),
                None => (body, head),
            }
        }
    }
}

/// Where each part of the model is within it at a frame, the barrel lifted by `pitch` and a
/// gun that swings on its own swung round by `swing`.
fn pose(shape: &Shape, pitch: f32, swing: f32, frame: usize) -> Vec<[[f32; 4]; 4]> {
    pose_by(shape, pitch, swing, |_| frame)
}

/// Where each part of the model is, each at its own frame of the animation.
fn pose_by(
    shape: &Shape,
    pitch: f32,
    swing: f32,
    frame: impl Fn(&Part) -> usize,
) -> Vec<[[f32; 4]; 4]> {
    let (sin, cos) = pitch.sin_cos();
    // Turned about its own across, so that its front, along -z, comes up.
    let lifted = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cos, sin, 0.0],
        [0.0, -sin, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    // Turned about the up the way the unit turns, which in the model's axes is the other way.
    let (sin, cos) = (-swing).sin_cos();
    let swung = [
        [cos, 0.0, -sin, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [sin, 0.0, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut worlds: Vec<[[f32; 4]; 4]> = Vec::with_capacity(shape.parts.len());
    for part in &shape.parts {
        let above = part.parent.map_or(&IDENTITY, |parent| &worlds[parent]);
        let at = part.at(frame(part));
        let at = if part.lift { times(&lifted, &at) } else { at };
        let mut world = times(&at, above);
        // Swung about the model's up, staying where it is, and what sits in it with it.
        if part.swivel {
            let stays = world[3];
            world = times(&world, &swung);
            world[3] = stays;
        }
        worlds.push(world);
    }
    worlds
}

/// How long into his model's run of firing, standing or crouching, a Fedaykin has his gun up,
/// just before it kicks back: the middle of its tenth frame.
const FEDAYKIN_RAISES_GUN: f32 = 9.5 / FRAMES_PER_SECOND;

/// Where the ends of the weapons of the unit's model are on the battlefield, by their numbers,
/// if it has a model with any.
pub fn muzzles(unit: &Unit) -> Vec<(f32, f32, f32)> {
    let mut unit = *unit;
    // A Fedaykin fires with his gun still at his hip: his wave leaves where he raises it to.
    if unit.role == Role::FrAdvFremen && unit.revealed > 0.0 {
        unit.revealed = unit.revealed.min(REVEAL_SECONDS - FEDAYKIN_RAISES_GUN);
    }
    shape_of(&unit).map_or_else(Vec::new, |shape| ends_of(shape, &unit))
}

/// Where the ends of the weapons of this model are on the battlefield, drawn for the unit.
fn ends_of(shape: &Shape, unit: &Unit) -> Vec<(f32, f32, f32)> {
    let (body, head) = places(shape, unit);
    let pivot = shape.pivot.unwrap_or_default();
    let worlds = pose(
        shape,
        unit.tube_pitch,
        unit.gun_turn,
        frame(shape, unit, 0.0),
    );
    let mut ends: Vec<(usize, (f32, f32, f32))> = shape
        .parts
        .iter()
        .zip(&worlds)
        .filter_map(|(part, world)| {
            let place = to_place([world[3][0], world[3][1], world[3][2]]);
            let [x, y, z] = if part.head {
                head.point(std::array::from_fn(|i| place[i] - pivot[i]))
            } else {
                body.point(place)
            };
            Some((part.muzzle?, (x, y, z)))
        })
        .collect();
    ends.sort_by_key(|&(n, _)| n);
    ends.into_iter().map(|(_, end)| end).collect()
}

/// Where the lights its model marks with boxes shine on the battlefield, as the starports'
/// landing lights and the Atreides factory's do, at this time of the battle.
pub fn glints(unit: &Unit, time: f32) -> Vec<(f32, f32, f32)> {
    let Some(shape) = shape_of(unit) else {
        return Vec::new();
    };
    let (body, head) = places(shape, unit);
    let pivot = shape.pivot.unwrap_or_default();
    let worlds = pose(
        shape,
        unit.tube_pitch,
        unit.gun_turn,
        frame(shape, unit, time),
    );
    // A light its model's particle systems are given off at shows as they do instead.
    let lit_by_particles = |at: usize| {
        shape
            .emissions
            .iter()
            .any(|emission| emission.part as usize == at)
    };
    shape
        .parts
        .iter()
        .zip(&worlds)
        .enumerate()
        .filter(|&(at, _)| !lit_by_particles(at))
        .map(|(_, posed)| posed)
        .filter(|(part, _)| part.turn.is_none_or(|turn| has_turn(turn, time)))
        .filter_map(|(part, world)| {
            let place = to_place(point(world, part.glint?));
            let [x, y, z] = if part.head {
                head.point(std::array::from_fn(|i| place[i] - pivot[i]))
            } else {
                body.point(place)
            };
            Some((x, y, z))
        })
        .collect()
}

/// Where the searchlights of the unit's model throw their light, at this time of the battle:
/// the middle of the far end of each beam, as it is posed now, and how far out from it that
/// end spreads. None without the disc's model, or for a building.
pub fn searchlight_spots(unit: &Unit, time: f32) -> Vec<([f32; 3], f32)> {
    // A building's lights, such as a windtrap's glowing panels, light only themselves; but a
    // searchlight's beam, as the Harkonnen compound's of the Atreides' first battle, lights
    // where it points.
    let lights_ground = unit.kind != UnitKind::Building || unit.role == Role::Prop(Prop::Spotlight);
    let Some(shape) = shape_of(unit).filter(|_| lights_ground) else {
        return Vec::new();
    };
    // Between the frame it is at and the next, for the light to sweep on smoothly.
    let played = time * FRAMES_PER_SECOND;
    let (at, between) = (played.floor(), played.fract());
    // From the middle of a frame's time, to be sure of which frame it is.
    let at_frame = |n: f32| frame(shape, unit, (n + 0.5) / FRAMES_PER_SECOND);
    let now = beam_ends(shape, unit, at_frame(at));
    let next = beam_ends(shape, unit, at_frame(at + 1.0));
    now.into_iter()
        .zip(next)
        .map(|((at, spread), (to, spread_to))| {
            (
                std::array::from_fn(|i| at[i] + (to[i] - at[i]) * between),
                spread + (spread_to - spread) * between,
            )
        })
        .collect()
}

/// The middle of the far end of each beam of the unit's model at a frame, and how far out
/// from it its corners are.
fn beam_ends(shape: &Shape, unit: &Unit, frame: usize) -> Vec<([f32; 3], f32)> {
    let (body, head) = places(shape, unit);
    let pivot = shape.pivot.unwrap_or_default();
    let worlds = pose(shape, unit.tube_pitch, unit.gun_turn, frame);
    shape
        .parts
        .iter()
        .zip(&worlds)
        .filter(|(part, _)| part.beam)
        .filter_map(|(part, world)| {
            let (place, from) = if part.head {
                (head, pivot)
            } else {
                (body, [0.0; 3])
            };
            // Its lens is where it shines from, nearest the part's middle; its far end the
            // corners well out from there.
            let gap = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>();
            let all = || part.veils.iter().flat_map(|veil| veil.points);
            let lens = all().min_by(|&a, &b| gap(a, [0.0; 3]).total_cmp(&gap(b, [0.0; 3])))?;
            let reach = all().map(|corner| gap(corner, lens)).fold(0.0, f32::max);
            let mut corners: Vec<[f32; 3]> = Vec::new();
            // Squared, half as far out is a quarter.
            for corner in all().filter(|&corner| gap(corner, lens) > reach / 4.0) {
                if !corners.contains(&corner) {
                    corners.push(corner);
                }
            }
            let corners: Vec<[f32; 3]> = corners
                .into_iter()
                .map(|corner| {
                    let at = to_place(point(world, corner));
                    place.point(std::array::from_fn(|i| at[i] - from[i]))
                })
                .collect();
            let count = corners.len() as f32;
            let middle: [f32; 3] =
                std::array::from_fn(|i| corners.iter().map(|c| c[i]).sum::<f32>() / count);
            let spread = corners
                .iter()
                .map(|c| (c[0] - middle[0]).hypot(c[2] - middle[2]))
                .fold(0.0, f32::max);
            Some((middle, spread))
        })
        .collect()
}

/// Draws the original's model of the unit in its house color, as it is at this time of the
/// battle, if there is one to draw.
pub(super) fn draw(canvas: &mut Canvas, unit: &Unit, team: [f32; 3], time: f32) -> bool {
    let Some(shape) = shape_of(unit) else {
        return false;
    };
    let (body, head) = places(shape, unit);
    let frame = frame(shape, unit, time);
    // Firing on the move, only its guns play their firing: the rest goes on moving, as a
    // buzzsaw's wheel rolls on.
    let fire_and_move = [FIRE, MOVE].map(|name| {
        shape
            .sequences
            .iter()
            .find(|sequence| sequence.name == name)
            .map(|sequence| sequence.ranges.as_slice())
    });
    let going = match fire_and_move {
        [Some(fire), Some(going)] if unit.revealed > 0.0 && unit.is_moving() => {
            let mut still = *unit;
            still.revealed = 0.0;
            Some((fire, going, self::frame(shape, &still, time)))
        }
        _ => None,
    };
    let frame_for = |part: &Part| match going {
        Some((fire, moves, going)) if !(moves_within(part, fire) && !moves_within(part, moves)) => {
            going
        }
        _ => frame,
    };
    // Pictures slide all the time, but a machine's tracks only as it goes.
    let slid = if unit.kind == UnitKind::Vehicle && !unit.is_moving() {
        0.0
    } else {
        time * FRAMES_PER_SECOND
    };
    let posed = Posed {
        body,
        head,
        frame,
        slid,
        worlds: pose_by(shape, unit.tube_pitch, unit.gun_turn, |part| {
            part.pad
                .map_or_else(|| frame_for(part), |pad| pad_frame(shape, unit, pad))
        }),
        set_up: shows_set_up(unit),
        leeched: unit.leech.is_some(),
        shielded: unit.shield_is_up(),
    };
    draw_posed(canvas, shape, &posed, team);
    true
}

/// Whether a part's animation moves it anywhere in these runs.
fn moves_within(part: &Part, ranges: &[(usize, usize)]) -> bool {
    ranges
        .iter()
        .any(|&(first, last)| (first + 1..=last).any(|frame| part.at(frame) != part.at(frame - 1)))
}

/// The frame a refinery's pad is at that its model slides out as it is upgraded: tucked in at
/// the start of its sequence until its upgrade is done, then as far along as it has slid out,
/// and at the end once out.
fn pad_frame(shape: &Shape, unit: &Unit, pad: u8) -> usize {
    let name = format!("{PAD_SLIDES_OUT}{pad}");
    let Some(&(first, last)) = shape
        .sequences
        .iter()
        .find(|sequence| sequence.name == name)
        .and_then(|sequence| sequence.ranges.first())
    else {
        return 0;
    };
    let out = match unit.upgrades.cmp(&pad) {
        Ordering::Less => 0.0,
        Ordering::Equal => unit.popped,
        Ordering::Greater => 1.0,
    };
    first + ((last - first) as f32 * out).round() as usize
}

/// Whether what a unit's model has set up shows: only a soldier sets his gun down, and only
/// once dug in. A building's or machine's still gun, as a rocket turret's head, is always there.
fn shows_set_up(unit: &Unit) -> bool {
    unit.deployed || unit.kind != UnitKind::Infantry
}

/// A model as it is drawn at one time: where its body and its head are, the frame of its
/// animation it is at, how many frames on its pictures have slid, and where its parts are.
struct Posed {
    body: Place,
    head: Place,
    frame: usize,
    slid: f32,
    worlds: Vec<[[f32; 4]; 4]>,
    /// Whether what it sets up is set up, and shows.
    set_up: bool,
    /// Whether a leech feeds on it, and its model's leech shows.
    leeched: bool,
    /// Whether its shield is up, and its model's shield shows.
    shielded: bool,
}

/// Draws a dead soldier with the original's model, as far into its death as it has got, and
/// once that is over lying as it ends; sinking into the sand as it goes. False if there is no
/// model to draw it with.
pub(super) fn draw_body(canvas: &mut Canvas, body: &Body, team: [f32; 3]) -> bool {
    let Some(shape) = shape_of(&body.unit) else {
        return false;
    };
    let unit = sunk(body);
    let (body_place, head) = places(shape, &unit);
    let frame = body_frame(shape, body);
    let posed = Posed {
        body: body_place,
        head,
        frame,
        slid: 0.0,
        worlds: pose(shape, unit.tube_pitch, unit.gun_turn, frame),
        set_up: shows_set_up(&unit),
        leeched: false,
        shielded: false,
    };
    draw_posed(canvas, shape, &posed, team);
    true
}

/// How fast a body sinks into the sand as it goes.
const BODY_SINKING: f32 = 18.1;

/// Who a dead soldier was, as deep in the sand as he has sunk.
fn sunk(body: &Body) -> Unit {
    let mut unit = body.unit;
    unit.y -= (body.age - (BODY_SECONDS - BODY_SINK_SECONDS)).max(0.0) * BODY_SINKING;
    unit
}

/// Which frame of its model a dead soldier is at: as far into the run of its death as it has
/// got, and its last frame once that is over.
fn body_frame(shape: &Shape, body: &Body) -> usize {
    let Some(ranges) = death_run(shape, body) else {
        return 0;
    };
    let played = (body.age * FRAMES_PER_SECOND) as usize;
    once(ranges, played)
        .or_else(|| ranges.last().map(|&(_, last)| last))
        .unwrap_or(0)
}

/// The run of its model a soldier dies with: the one for how it was wounded, or for dying dug
/// in if it was; the second of two if it is to die that way and has one; or else as if shot.
fn death_run<'a>(shape: &'a Shape, body: &Body) -> Option<&'a [(usize, usize)]> {
    let wound = match body.wound {
        Wound::Shot | Wound::BlownUp if body.unit.deployed => "Deployed Death",
        Wound::Shot => "Shot",
        Wound::BlownUp => "Blow Up",
        Wound::Burnt => "Burnt",
        Wound::Gassed => "Gassed",
        Wound::RunOver => "Run Over",
        // What a worm swallowed leaves no body.
        Wound::Eaten => return None,
    };
    let (first, second) = (format!("{wound} 1"), format!("{wound} 2"));
    let names = [
        body.second.then_some(second.as_str()),
        Some(first.as_str()),
        Some("Shot 1"),
    ];
    names.into_iter().flatten().find_map(|name| {
        shape
            .sequences
            .iter()
            .find(|sequence| sequence.name == name)
            .map(|sequence| sequence.ranges.as_slice())
    })
}

/// Draws the original's tornado, as it is at this time of the battle, if it has been read:
/// coming up out of the sand, whirling, and sinking back into it as it dies away.
pub(super) fn draw_tornado(canvas: &mut Canvas, tornado: &Tornado, time: f32) -> bool {
    let Some(shape) = ORIGINAL
        .get()
        .and_then(|original| original.shapes.get(TORNADO))
    else {
        return false;
    };
    let frame = tornado_frame(shape, tornado.age(), tornado.left(), time);
    let (x, y, z) = tornado.at;
    let body = Place::turned([x, y, z], tornado.phase);
    let posed = Posed {
        body,
        head: body,
        frame,
        slid: time * FRAMES_PER_SECOND,
        worlds: pose(shape, 0.0, 0.0, frame),
        set_up: true,
        leeched: false,
        shielded: false,
    };
    draw_posed(canvas, shape, &posed, [0.0; 3]);
    true
}

/// Draws a gun's shot in flight with the disc's model of its bullet, this many seconds since
/// it was fired, nose along the way it is going, if the disc has one for it.
pub(super) fn draw_shot(
    canvas: &mut Canvas,
    (at, (dx, dy, dz)): (Point, Point),
    gun: Gun,
    flown: f32,
) -> bool {
    let Some(shape) = shot_shape(gun) else {
        return false;
    };
    let frame = shot_frame(shape, flown);
    draw_effect_shape(canvas, shape, at, (dx, dy, dz), frame, flown);
    true
}

/// The disc's model of what a gun fires.
fn shot_shape(gun: Gun) -> Option<&'static Shape> {
    ORIGINAL.get()?.shapes.get(gun_look(gun)?.bullet?)
}

/// Which frame of its model's flight a shot is at, this many seconds in.
fn shot_frame(shape: &Shape, flown: f32) -> usize {
    played(shape, "Move", flown).unwrap_or(0)
}

/// Draws a gun's muzzle flash or its shot's hit with the disc's model of it, playing it once.
/// False if the disc has none for it; true while it is over.
pub(super) fn draw_effect(canvas: &mut Canvas, effect: &Effect) -> bool {
    let Some(look) = gun_look(effect.gun) else {
        return false;
    };
    let name = if effect.hit { look.hit } else { look.muzzle };
    let Some(shape) = name.and_then(|name| ORIGINAL.get()?.shapes.get(name)) else {
        return false;
    };
    let ranges = shape
        .sequences
        .first()
        .map_or(&[][..], |s| s.ranges.as_slice());
    if let Some(frame) = once(ranges, (effect.age * FRAMES_PER_SECOND) as usize) {
        draw_effect_shape(
            canvas,
            shape,
            effect.at,
            effect.direction,
            frame,
            effect.age,
        );
    }
    true
}

/// Draws one of the rules' explosions with the disc's model of it, playing it once. False if
/// the disc has none for it.
pub(super) fn draw_burst(canvas: &mut Canvas, burst: &Burst) -> bool {
    let Some(shape) = burst_shape(burst.explosion) else {
        return false;
    };
    let ranges = shape
        .sequences
        .first()
        .map_or(&[][..], |s| s.ranges.as_slice());
    if let Some(frame) = once(ranges, (burst.age * FRAMES_PER_SECOND) as usize) {
        draw_effect_shape(canvas, shape, burst.at, (1.0, 0.0, 0.0), frame, burst.age);
    }
    true
}

/// The disc's model of one of the rules' explosions.
fn burst_shape(explosion: Explosion) -> Option<&'static Shape> {
    let &(_, name) = EXPLOSIONS.iter().find(|&&(of, _)| of == explosion)?;
    ORIGINAL.get()?.shapes.get(name)
}

/// Which frame of its model's sequence of this name a shot is at, this many seconds in, going
/// round it.
fn played(shape: &Shape, name: &str, seconds: f32) -> Option<usize> {
    let sequence = shape.sequences.iter().find(|s| s.name == name)?;
    Some(looped(
        &sequence.ranges,
        (seconds * FRAMES_PER_SECOND) as usize,
    ))
}

/// Where a model at a point with its front along a way is.
fn facing_along((x, y, z): Point, (dx, dy, dz): Point) -> Place {
    let rise = dy.clamp(-1.0, 1.0).asin();
    Place::turned([x, y, z], dz.atan2(dx)).pitched([0.0; 3], rise)
}

/// Draws a shot's, a flash's or a hit's model at a point, its front along a way, at a frame.
fn draw_effect_shape(
    canvas: &mut Canvas,
    shape: &Shape,
    at: Point,
    way: Point,
    frame: usize,
    seconds: f32,
) {
    let body = facing_along(at, way);
    let posed = Posed {
        body,
        head: body,
        frame,
        slid: seconds * FRAMES_PER_SECOND,
        worlds: pose(shape, 0.0, 0.0, frame),
        set_up: true,
        leeched: false,
        shielded: false,
    };
    draw_posed(canvas, shape, &posed, [0.0; 3]);
}

/// Draws the original's frigate in its house color, as it is in its visit at this time of the
/// battle, if it has been read: its model's sequence for each stage, the ones between flying
/// and hovering, and landing and taking off, played out as far as the stage has got.
pub(super) fn draw_frigate(
    canvas: &mut Canvas,
    frigate: &Frigate,
    team: [f32; 3],
    time: f32,
) -> bool {
    let Some(shape) = ORIGINAL
        .get()
        .and_then(|original| original.shapes.get(FRIGATE))
    else {
        return false;
    };
    let frame = frigate_frame(shape, frigate, time);
    let body = Place::turned(frigate.at, frigate.heading);
    let posed = Posed {
        body,
        head: body,
        frame,
        slid: time * FRAMES_PER_SECOND,
        worlds: pose(shape, 0.0, 0.0, frame),
        set_up: true,
        leeched: false,
        shielded: false,
    };
    draw_posed(canvas, shape, &posed, team);
    true
}

/// Which frame of its model the frigate is at in its visit.
fn frigate_frame(shape: &Shape, frigate: &Frigate, time: f32) -> usize {
    let (name, looping) = match frigate.flight {
        Flight::Coming | Flight::Leaving => ("Fly", true),
        Flight::Slowing => ("FlyToHover", false),
        Flight::Descending | Flight::Climbing => ("Hover", true),
        Flight::Landing => ("Land", false),
        Flight::Down => ("Stationary", true),
        Flight::TakingOff => ("Takeoff", false),
        Flight::Speeding => ("HoverToFly", false),
    };
    let Some(ranges) = shape
        .sequences
        .iter()
        .find(|sequence| sequence.name == name)
        .map(|sequence| sequence.ranges.as_slice())
    else {
        return 0;
    };
    match (looping, ranges) {
        (true, _) => looped(ranges, (time * FRAMES_PER_SECOND) as usize),
        (false, &[(first, last), ..]) => first + ((last - first) as f32 * frigate.share()) as usize,
        _ => 0,
    }
}

/// Lays the ink an inkvine catapult's shell left over the ground, as its `Size` of the rules
/// has it, fading out at the end of its life. False without the disc's picture of it.
pub(super) fn draw_splat(
    decals: &mut Vec<WorldVertex>,
    terrain: &Terrain,
    fog: Option<&Fog>,
    splat: &Splat,
) -> bool {
    let Some(layer) = ORIGINAL.get().and_then(|original| original.ink) else {
        return false;
    };
    lay_patch(
        decals,
        terrain,
        fog,
        splat.at,
        SPLAT_SIZE,
        splat.shown(),
        layer,
    );
    true
}

/// Lays a picture over the ground, a square of this many squares a side round a point, in
/// pieces that lie over the ground's rises and dips, showing this much of it.
fn lay_patch(
    decals: &mut Vec<WorldVertex>,
    terrain: &Terrain,
    fog: Option<&Fog>,
    (x0, _, z0): Point,
    squares: f32,
    shown: f32,
    layer: usize,
) {
    let side = squares * CELL_SIDE;
    let step = 1.0 / INK_PIECES as f32;
    let corner = |i: usize, j: usize| {
        let (u, v) = (i as f32 * step, j as f32 * step);
        let (x, z) = (x0 + (u - 0.5) * side, z0 + (v - 0.5) * side);
        WorldVertex {
            x,
            y: terrain.height_at(x, z) + INK_LIFT,
            z,
            normal: [0.0, 1.0, 0.0],
            r: 1.0,
            g: 1.0,
            b: 1.0,
            seen: battlefield::edge_light(terrain.extent(), x, z),
            level: shown,
            stain: [0.0; 3],
            picture: [u, v, layer as f32],
            team: [0.0; 3],
            fog: battlefield::fog_at(fog, x, z),
        }
    };
    for i in 0..INK_PIECES {
        for j in 0..INK_PIECES {
            let [a, b, c, d] =
                [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| corner(i, j));
            decals.extend([a, b, c, a, c, d]);
        }
    }
}

/// Draws the original's surface worm as it is, if its model has been read: coming up, on its
/// way, biting and going down each play their run of the model.
pub(super) fn draw_surface_worm(canvas: &mut Canvas, worm: &SurfaceWorm, y: f32, time: f32) {
    let Some(shape) = ORIGINAL.get().and_then(|o| o.shapes.get(SURFACE_WORM)) else {
        return;
    };
    let run = |name: &str| {
        shape
            .sequences
            .iter()
            .find(|s| s.name == name)
            .map_or(&[][..], |s| s.ranges.as_slice())
    };
    let played = (worm.since * FRAMES_PER_SECOND) as usize;
    let frame = match worm.doing {
        WormDoing::Surfacing => once(run("Surface"), played),
        WormDoing::Roaming => Some(looped(run("Move"), (time * FRAMES_PER_SECOND) as usize)),
        WormDoing::Biting => once(run("Fire 0"), played),
        WormDoing::Sinking => once(run("Sink"), played),
    };
    let frame = frame.unwrap_or_else(|| run("Sink").last().map_or(0, |&(_, last)| last));
    let body = Place::turned([worm.x, y, worm.z], worm.heading);
    draw_posed(canvas, shape, &posed(shape, body, frame, time), [0.0; 3]);
}

/// The model a destroyed unit falls apart with, and its `Explode` run: a building's or a
/// tower's destroyed model, or a machine's own; none if it has no such run.
fn falling(unit: &Unit) -> Option<(&'static Shape, &'static [(usize, usize)])> {
    let name = model_name(unit)?;
    let original = ORIGINAL.get()?;
    let shape = original
        .fallen
        .get(name)
        .or_else(|| original.shapes.get(name))?;
    let run = shape
        .sequences
        .iter()
        .find(|sequence| sequence.name == EXPLODE)?;
    Some((shape, run.ranges.as_slice()))
}

/// Draws a destroyed building, tower or machine falling apart where it stood, as its model
/// plays its `Explode` run once through: a building's destroyed model, a machine's own. False
/// if there is no such run, or it is over.
pub(super) fn draw_ruin(canvas: &mut Canvas, ruin: &Ruin, team: [f32; 3]) -> bool {
    let Some((shape, ranges)) = falling(&ruin.unit) else {
        return false;
    };
    let Some(frame) = once(ranges, (ruin.age * FRAMES_PER_SECOND) as usize) else {
        return false;
    };
    let (body, head) = places(shape, &ruin.unit);
    let posed = Posed {
        body,
        head,
        frame,
        slid: ruin.age * FRAMES_PER_SECOND,
        worlds: pose_by(shape, 0.0, 0.0, |_| frame),
        set_up: true,
        leeched: false,
        shielded: false,
    };
    draw_posed(canvas, shape, &posed, team);
    true
}

/// Draws the original's big worm coming up from below, its model played once through.
pub(super) fn draw_rising_worm(canvas: &mut Canvas, worm: &RisingWorm, y: f32) {
    let Some(shape) = ORIGINAL.get().and_then(|o| o.shapes.get(BIG_WORM)) else {
        return;
    };
    let ranges = shape
        .sequences
        .first()
        .map_or(&[][..], |s| s.ranges.as_slice());
    if let Some(frame) = once(ranges, (worm.age * FRAMES_PER_SECOND) as usize) {
        let body = Place::turned([worm.at.0, y, worm.at.1], 0.0);
        draw_posed(
            canvas,
            shape,
            &posed(shape, body, frame, worm.age),
            [0.0; 3],
        );
    }
}

/// Draws one of the original's wormsigns in the sand, played once.
pub(super) fn draw_wormsign(canvas: &mut Canvas, sign: &Wormsign, y: f32) {
    let Some(shape) = WORMSIGNS
        .get(sign.sign)
        .and_then(|&name| ORIGINAL.get()?.shapes.get(name))
    else {
        return;
    };
    let ranges = shape
        .sequences
        .first()
        .map_or(&[][..], |s| s.ranges.as_slice());
    if let Some(frame) = once(ranges, (sign.age * FRAMES_PER_SECOND) as usize) {
        let body = Place::turned([sign.at.0, y, sign.at.1], 0.0);
        draw_posed(
            canvas,
            shape,
            &posed(shape, body, frame, sign.age),
            [0.0; 3],
        );
    }
}

/// The frames a model plays through once: its first run's, or for one with no runs, all its
/// animation has.
fn whole_run(shape: &Shape) -> Vec<(usize, usize)> {
    if let Some(sequence) = shape.sequences.first() {
        return sequence.ranges.clone();
    }
    let frames = shape
        .parts
        .iter()
        .filter_map(|part| part.animation.as_ref())
        .map(|animation| animation.frames.len())
        .max()
        .unwrap_or(0);
    vec![(0, frames.saturating_sub(1).max(1))]
}

/// The model of one of the superweapons' sights.
fn spectacle_shape(show: Show) -> Option<&'static Shape> {
    let name = match show {
        Show::DeathHandAway => DEATH_HAND,
        Show::DeathHandBlast => DEATH_HAND_BLAST,
        Show::HawkBeam => HAWK_BEAM,
        Show::HawkStrike => HAWK_STRIKE,
        Show::PalaceLightning => PALACE_LIGHTNING,
        Show::ChaosStrike => CHAOS_STRIKE,
    };
    ORIGINAL.get()?.shapes.get(name)
}

/// Draws one of the superweapons' sights, played once: where it happens, or on its palace,
/// placed and turned as the palace's model is, which it was made to fit.
pub(super) fn draw_spectacle(canvas: &mut Canvas, spectacle: &Spectacle, palace: Option<&Unit>) {
    let Some(shape) = spectacle_shape(spectacle.show) else {
        return;
    };
    let Some(frame) = once(
        &whole_run(shape),
        (spectacle.age * FRAMES_PER_SECOND) as usize,
    ) else {
        return;
    };
    let (x, y, z) = spectacle.at;
    let body = palace
        .and_then(|palace| Some(places(shape_of(palace)?, palace).0))
        .unwrap_or_else(|| Place::turned([x, y, z], 0.0));
    draw_posed(
        canvas,
        shape,
        &posed(shape, body, frame, spectacle.age),
        [0.0; 3],
    );
}

/// Draws the Death Hand's missile flying, its nose along the way it goes, this many seconds
/// out of its palace, playing its model's `Move`.
pub(super) fn draw_death_hand(canvas: &mut Canvas, at: Point, (dx, dy, dz): Point, flown: f32) {
    let Some(shape) = ORIGINAL
        .get()
        .and_then(|original| original.shapes.get(DEATH_HAND))
    else {
        return;
    };
    let frame = played(shape, MOVE, flown).unwrap_or(0);
    let rise = dy.clamp(-1.0, 1.0).asin();
    let body = Place::turned([at.0, at.1, at.2], dz.atan2(dx)).pitched([0.0; 3], rise - FRAC_PI_2);
    draw_posed(canvas, shape, &posed(shape, body, frame, flown), [0.0; 3]);
}

/// Draws the mark a palace's superweapon has put on a unit while it lasts: the hawk's over
/// what flees, the lightning's of its size over what has turned on its side.
pub(super) fn draw_mark(canvas: &mut Canvas, unit: &Unit, time: f32) {
    let name = if unit.fleeing > 0.0 {
        Some(HAWK_MARK)
    } else if unit.berserk > 0.0 {
        unit.mark().map(|mark| match mark {
            Mark::Small => CHAOS_MARKS[0],
            Mark::Medium => CHAOS_MARKS[1],
            Mark::Large => CHAOS_MARKS[2],
        })
    } else {
        None
    };
    let Some(shape) = name.and_then(|name| ORIGINAL.get()?.shapes.get(name)) else {
        return;
    };
    let played = (time * FRAMES_PER_SECOND) as usize + unit.id as usize * FRAMES_APART;
    let frame = looped(&whole_run(shape), played);
    let body = Place::turned([unit.x, unit.y + unit.altitude, unit.z], unit.heading);
    draw_posed(canvas, shape, &posed(shape, body, frame, time), [0.0; 3]);
}

/// Where a Harkonnen palace's model has the warhead it raises once it has raised it, at the
/// end of its `Move Start`, which the Death Hand leaves from.
pub fn launch_point(unit: &Unit) -> Option<Point> {
    let shape = shape_of(unit)?;
    let warhead = shape.warhead?;
    let raised = shape
        .sequences
        .iter()
        .find(|sequence| sequence.name == MOVE_START)?
        .ranges
        .last()?
        .1;
    let (body, _) = places(shape, unit);
    let world = pose(shape, 0.0, 0.0, raised).get(warhead).copied()?;
    let [x, y, z] = body.point(to_place([world[3][0], world[3][1], world[3][2]]));
    Some((x, y, z))
}

/// What one of the superweapons' sights plays, each sound by its section in the sound tables
/// and how many seconds after it begins: what its model plays, the Death Hand's missile's as it
/// flies; and the Chaos Lightning's own `ORBeamWeapon` as it leaves its palace.
pub fn spectacle_sounds(show: Show) -> Vec<(f32, String)> {
    let Some(shape) = spectacle_shape(show) else {
        return Vec::new();
    };
    let run = if show == Show::DeathHandAway {
        shape
            .sequences
            .iter()
            .find(|sequence| sequence.name == MOVE)
            .map_or_else(Vec::new, |sequence| sequence.ranges.clone())
    } else {
        whole_run(shape)
    };
    let mut sounds = sounds_in(&shape.sounds, &run);
    if show == Show::PalaceLightning {
        sounds.push((0.0, "ORBeamWeapon".to_string()));
    }
    sounds
}

/// Lays the radiation the Death Hand left over the ground, as its `DeathHandSplat`'s `Size`
/// of the rules has it, fading out at the end of its life.
pub(super) fn draw_stain(
    decals: &mut Vec<WorldVertex>,
    terrain: &Terrain,
    fog: Option<&Fog>,
    stain: &Stain,
) -> bool {
    let Some(layer) = ORIGINAL.get().and_then(|original| original.stain) else {
        return false;
    };
    lay_patch(
        decals,
        terrain,
        fog,
        stain.at,
        DEATH_HAND_SPLAT_SIZE,
        stain.shown(),
        layer,
    );
    true
}

/// What a selected thing's halo shows, each a share from 0 to 1: its health, and for what
/// has them, what it carries, its spice and its shield.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rings {
    pub health: f32,
    pub carry: Option<f32>,
    pub spice: Option<f32>,
    pub shield: Option<f32>,
}

/// Lays the original's halo on top of a selected thing, as GAME.EXE's 0x4c6de0 builds it and
/// 0x4c7220 keeps it: pictures lying flat over its model, as far across as its halo part and
/// turning with it, each added to what is behind it or laid over it as `Halo::over` says. They
/// are drawn on the screen, over the whole scene, so that nothing in it hides them. The ring
/// under the health turns a little each update about the model's middle; over it, the
/// health's ring by how much is left is wiped round to that much, and so each other layer's
/// full picture over its empty one. Returns whether the disc has it.
pub(super) fn draw_halo(
    vertices: &mut Vec<Vertex>,
    view: &View,
    unit: &Unit,
    rings: Rings,
    updates: f32,
) -> bool {
    let Some(halo) = ORIGINAL.get().and_then(|original| original.halo.as_ref()) else {
        return false;
    };
    let Some(shape) = shape_of(unit) else {
        return false;
    };
    let [x0, z0, x1, z1] = shape.reach;
    if x0 > x1 || z0 > z1 {
        return false;
    }
    let (body, _) = places(shape, unit);
    let (middle, half) = (
        [(x0 + x1) / 2.0, (z0 + z1) / 2.0],
        [(x1 - x0) / 2.0, (z1 - z0) / 2.0],
    );
    // A corner by where it is across the model's reach, from -1 to 1 each way, turned about
    // the model's middle.
    let corner = |[u, v]: [f32; 2], (sin, cos): (f32, f32), layer: usize| {
        let (x, z) = (u * half[0], v * half[1]);
        let at = [
            middle[0] + x * cos - z * sin,
            shape.halo_height,
            middle[1] + x * sin + z * cos,
        ];
        let [x, y, z] = body.point(at);
        let (at, place) = (view.project(x, y, z)?, ((u + 1.0) / 2.0, (v + 1.0) / 2.0));
        let vertex = Vertex::pictured(at, place, layer);
        Some(if halo.over.contains(&layer) {
            vertex
        } else {
            // Added: it covers nothing of what is behind it.
            Vertex { a: 0.0, ..vertex }
        })
    };
    let whole = |layer: usize, turned: f32| {
        let [a, b, c, d] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            .map(|at| corner(at, turned.sin_cos(), layer));
        Some([a?, b?, c?, a?, c?, d?])
    };
    let health = halo.health.len();
    let health = (health > 0).then(|| {
        let at = (health as f32 * rings.health)
            .min(health as f32 - 1.0)
            .max(0.0);
        halo.health[at as usize]
    });
    let layers = [
        (halo.ring, health, Some(rings.health), halo.turn * updates),
        (halo.carry[0], halo.carry[1], rings.carry, 0.0),
        (halo.spice[0], halo.spice[1], rings.spice, 0.0),
        (halo.shield[0], halo.shield[1], rings.shield, 0.0),
    ];
    for (empty, full, share, turned) in layers {
        let Some(share) = share else {
            continue;
        };
        if let Some(empty) = empty {
            vertices.extend(whole(empty, turned).into_iter().flatten());
        }
        if let Some(full) = full {
            let rim = wiped(share);
            for pair in rim.windows(2) {
                let corners = [[0.0, 0.0], pair[0], pair[1]].map(|at| corner(at, (0.0, 1.0), full));
                if let [Some(a), Some(b), Some(c)] = corners {
                    vertices.extend([a, b, c]);
                }
            }
        }
    }
    true
}

/// The rim of what of a square a wipe of this share shows, from -1 to 1 each way: round from
/// the middle of its +z edge towards +x, through each corner it passes, to as far as it
/// reaches, as a ray from the middle turning that far round meets the edge (0x5151d0).
fn wiped(share: f32) -> Vec<[f32; 2]> {
    let end = share.clamp(0.0, 1.0) * TAU;
    if end <= 0.0 {
        return Vec::new();
    }
    let on_rim = |angle: f32| {
        let (x, z) = angle.sin_cos();
        let reach = x.abs().max(z.abs());
        [x / reach, z / reach]
    };
    let corners = (0..4).map(|n| std::f32::consts::FRAC_PI_4 + n as f32 * FRAC_PI_2);
    let turns = std::iter::once(0.0).chain(corners.filter(|&at| at < end));
    turns.chain([end]).map(on_rim).collect()
}

/// The colors down the range wall's picture, from its top, if the disc has it.
pub fn range_wall() -> Option<&'static [[f32; 4]]> {
    ORIGINAL.get()?.range_wall.as_deref()
}

/// The chevrons over a unit of this rank, and how wide they are and how high their top hangs
/// over it, as GAME.EXE's 0x4c7aa0 hangs them: as wide as `GuardShieldSize` over a machine,
/// a third of it over a soldier or a building (0x4c7b08, 0x4c7b1e), and whether they are laid
/// over what is behind them by their alpha rather than added to it.
pub fn chevrons(unit: &Unit) -> Option<(usize, f32, f32, bool)> {
    let halo = ORIGINAL.get()?.halo.as_ref()?;
    let layer = *halo.veteran.get((unit.rank() as usize).checked_sub(1)?)?;
    let size = match unit.kind {
        UnitKind::Vehicle | UnitKind::Aircraft => halo.size,
        _ => halo.size / 3.0,
    };
    Some((
        layer,
        size,
        size * CHEVRONS_HANG,
        halo.over.contains(&layer),
    ))
}

/// A model standing in a place at a frame, nothing of it turning on its own.
fn posed(shape: &Shape, body: Place, frame: usize, seconds: f32) -> Posed {
    Posed {
        body,
        head: body,
        frame,
        slid: seconds * FRAMES_PER_SECOND,
        worlds: pose(shape, 0.0, 0.0, frame),
        set_up: true,
        leeched: false,
        shielded: false,
    }
}

/// What a wormsign of this number plays as it comes up, each sound by its section in the
/// sound tables and how many seconds after it plays: its own, and for the big worm's sign the
/// big worm's as it comes up.
pub fn wormsign_sounds(sign: usize) -> Vec<(f32, String)> {
    let Some(original) = ORIGINAL.get() else {
        return Vec::new();
    };
    let shapes = WORMSIGNS
        .get(sign)
        .into_iter()
        .chain((sign == 3).then_some(&BIG_WORM))
        .filter_map(|name| original.shapes.get(name));
    shapes
        .flat_map(|shape| {
            let ranges = shape
                .sequences
                .first()
                .map_or(&[][..], |s| s.ranges.as_slice());
            sounds_in(&shape.sounds, ranges)
        })
        .collect()
}

/// Draws the original's model of a crate of this kind lying here, if it has been read.
pub(super) fn draw_crate(canvas: &mut Canvas, kind: CrateKind, at: [f32; 3], time: f32) -> bool {
    let Some(shape) = CRATES
        .iter()
        .find(|&&(of, _)| of == kind)
        .and_then(|&(_, name)| ORIGINAL.get()?.shapes.get(name))
    else {
        return false;
    };
    let played = (time * FRAMES_PER_SECOND) as usize;
    let frame = shape
        .sequences
        .iter()
        .find(|sequence| sequence.name == "Stationary")
        .map_or(0, |sequence| looped(&sequence.ranges, played));
    let body = Place::turned(at, 0.0);
    let posed = Posed {
        body,
        head: body,
        frame,
        slid: time * FRAMES_PER_SECOND,
        worlds: pose(shape, 0.0, 0.0, frame),
        set_up: true,
        leeched: false,
        shielded: false,
    };
    draw_posed(canvas, shape, &posed, [0.0; 3]);
    true
}

/// Draws the original's model of a piece of debris of this kind, if it has been read, at a
/// point with its ways [along, up, across].
pub(super) fn draw_debris(
    canvas: &mut Canvas,
    debris: Debris,
    at: [f32; 3],
    ways: [[f32; 3]; 3],
) -> bool {
    let Some(shape) = DEBRIS
        .iter()
        .find(|&&(of, _)| of == debris)
        .and_then(|&(_, name)| ORIGINAL.get()?.shapes.get(name))
    else {
        return false;
    };
    let body = Place::oriented(at, ways);
    let posed = Posed {
        body,
        head: body,
        frame: 0,
        slid: 0.0,
        worlds: pose(shape, 0.0, 0.0, 0),
        set_up: true,
        leeched: false,
        shielded: false,
    };
    draw_posed(canvas, shape, &posed, [0.0; 3]);
    true
}

/// Which frame of its model a tornado is at, this many seconds since it rose and before it is
/// gone: rising for as long as its "Surface" plays, then sinking for as long as its "Sink"
/// does, and in between going round its "Move" at this time of the battle.
fn tornado_frame(shape: &Shape, age: f32, left: f32, time: f32) -> usize {
    let find = |name: &str| {
        shape
            .sequences
            .iter()
            .find(|sequence| sequence.name == name)
            .map(|sequence| sequence.ranges.as_slice())
    };
    let frames = |seconds: f32| (seconds * FRAMES_PER_SECOND) as usize;
    if let Some(ranges) = find("Sink") {
        let total: usize = ranges.iter().copied().map(length).sum();
        // Its last frame as it goes.
        if frames(left) < total
            && let Some(frame) = once(ranges, (total - frames(left)).min(total - 1))
        {
            return frame;
        }
    }
    if let Some(frame) = find("Surface").and_then(|ranges| once(ranges, frames(age))) {
        return frame;
    }
    find("Move").map_or(0, |ranges| looped(ranges, frames(time)))
}

/// Draws a posed model in its house color.
fn draw_posed(canvas: &mut Canvas, shape: &Shape, posed: &Posed, team: [f32; 3]) {
    let Posed {
        body,
        head,
        frame,
        slid,
        ref worlds,
        set_up,
        leeched,
        shielded,
    } = *posed;
    let pivot = shape.pivot.unwrap_or_default();
    let mut veils = Vec::new();
    let mut screens = Vec::new();
    let mut model = Model::new(canvas, body);
    // A part shows if what it is in does, a set-up gun only once set up; a palace's warhead
    // only once it is brought up for the next launch, not while the palace stands.
    let standing = shape
        .sequences
        .iter()
        .find(|sequence| sequence.name == STATIONARY)
        .is_some_and(|sequence| {
            sequence
                .ranges
                .iter()
                .any(|&(first, last)| (first..=last).contains(&frame))
        });
    let mut shown: Vec<bool> = Vec::with_capacity(shape.parts.len());
    for (at, part) in shape.parts.iter().enumerate() {
        let within = part.parent.is_none_or(|parent| shown[parent]);
        let away = standing && shape.warhead == Some(at);
        shown.push(
            within
                && (set_up || !part.set_up)
                && !away
                && (leeched || !part.leech)
                && (shielded || !part.shield),
        );
    }
    for ((part, world), _) in shape
        .parts
        .iter()
        .zip(worlds)
        .zip(&shown)
        .filter(|(_, shown)| **shown)
        .filter(|((part, _), _)| part.shows_at(frame))
    {
        let (mut model, from) = if part.head {
            (model.at(head), pivot)
        } else {
            (model.at(body), [0.0; 3])
        };
        // Only how far into its picture it has slid: a whole picture on looks the same.
        let slide = part.slide.map(|step| (step * slid).fract());
        let repainted = part.repainted(frame);
        let place = if part.head { head } else { body };
        // A part that bends has its corners where the frame has them.
        let bent = part
            .bending
            .as_ref()
            .map(|bending| part.bent(bending, frame));
        for (v, veil) in part.veils.iter().enumerate() {
            let (local, normals) = match &bent {
                Some((points, normals)) => (
                    points[part.faces.len() + v],
                    veil.corners.map(|corner| normals[corner]),
                ),
                None => (veil.points, veil.normals),
            };
            let points = local.map(|p| {
                let at = to_place(point(world, p));
                std::array::from_fn(|i| at[i] - from[i])
            });
            // What is seen through shows only its front, as a tornado's funnel does; a glow
            // shows from both sides.
            let normals = normals.map(|n| to_place(normal(world, n)));
            if !veil.shows.adds() && !model.sees_front(points, normals) {
                continue;
            }
            veils.extend((0..3).map(|n| {
                let [x, y, z] = place.point(points[n]);
                let [u, v] = veil.uv[n];
                WorldVertex {
                    picture: [
                        u + slide[0],
                        v + slide[1],
                        repainted.unwrap_or(veil.layer) as f32,
                    ],
                    level: match veil.shows {
                        Shows::Glowing => GLOW,
                        Shows::Added => ADDED,
                        Shows::Unlit => SEEN_THROUGH,
                        Shows::Lit => LIT_SEEN_THROUGH,
                    },
                    ..WorldVertex::shiny((x, y, z), place.normal(normals[n]), [1.0; 3], 0.0)
                }
            }));
            // A skin seen through, a part that bends as a sandworm's does, hides what is inside
            // it, as the original writes its depth; dust and sand clouds about a model hide
            // nothing.
            if part.bending.is_some() && veil.shows == Shows::Lit {
                screens.extend_from_slice(&veils[veils.len() - 3..]);
            }
        }
        for (f, face) in part.faces.iter().enumerate() {
            let color = std::array::from_fn(|i| face.color[i] + face.team * team[i]);
            let (local, normals) = match &bent {
                Some((points, normals)) => (points[f], face.corners.map(|corner| normals[corner])),
                None => (face.points, face.normals),
            };
            let points = local.map(|p| {
                let place = to_place(point(world, p));
                std::array::from_fn(|i| place[i] - from[i])
            });
            let normals = normals.map(|n| to_place(normal(world, n)));
            let layer = face.picture.map(|layer| repainted.unwrap_or(layer));
            let picture = layer.map_or([NO_PICTURE; 3], |layer| {
                face.uv
                    .map(|[u, v]| [u + slide[0], v + slide[1], layer as f32])
            });
            model.pictured(
                points,
                normals,
                Paint {
                    color,
                    shine: SHINE,
                },
                picture,
                team,
                face.two_sided,
            );
        }
    }
    canvas.screens.extend(screens);
    canvas.decals.extend(veils);
}

/// What a decal's level is for a light's glow, which adds all of its picture.
const GLOW: f32 = -1.0;
/// What it is for an effect's part added whole, its picture's alpha left aside.
const ADDED: f32 = -2.0;
/// What it is for what is seen through, which lays all of its picture over what is behind.
pub(super) const SEEN_THROUGH: f32 = 1.0;
/// What it is for a model's part that is seen through, such as a worm's dust or the joins of
/// its skin: all of its picture, lit by the light the models are lit by, as its solid parts.
const LIT_SEEN_THROUGH: f32 = 2.0;
/// What an object's level is when it is shown at its picture's own brightness, unshaded.
pub(super) const UNSHADED: f32 = -1.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grounds_corners_at_one_point_share_one_normal_and_the_seas_keep_theirs() {
        let face = |points, normal, sea| LandFace {
            points,
            normals: [normal; 3],
            color: [0.0; 3],
            picture: [NO_PICTURE; 3],
            sea,
        };
        let top = [[0.0, 10.0, 0.0], [32.0, 10.0, 0.0], [0.0, 10.0, 32.0]];
        // The slope's piece has the shared corner a hair apart, as the disc's do.
        let slope = [[32.0, 10.0, 0.002], [64.0, 0.0, 0.0], [32.0, 0.0, 32.0]];
        let leaning = super::super::unit_vector([1.0, 1.0, 0.0]);
        let piece = |faces| Piece {
            covers: (0.0, 0.0, 64.0, 32.0),
            faces,
        };
        let mut pieces = [
            piece(vec![face(top, [0.0, 1.0, 0.0], false)]),
            piece(vec![
                face(slope, leaning, false),
                face(top, [0.0, 0.0, 1.0], true),
            ]),
        ];
        smooth(&mut pieces);
        let between = super::super::unit_vector([leaning[0], 1.0 + leaning[1], 0.0]);
        assert_eq!(pieces[0].faces[0].normals[1], between);
        assert_eq!(pieces[1].faces[0].normals[0], between);
        assert_eq!(pieces[0].faces[0].normals[0], [0.0, 1.0, 0.0], "alone");
        assert_eq!(
            pieces[1].faces[1].normals,
            [[0.0, 0.0, 1.0]; 3],
            "the sea's"
        );
    }

    #[test]
    fn the_walls_down_from_a_maps_edges_are_left_out_and_its_ground_kept() {
        let face = |points| LandFace {
            points,
            normals: [[0.0, 1.0, 0.0]; 3],
            color: [0.0; 3],
            picture: [NO_PICTURE; 3],
            sea: false,
        };
        let extent = (4608.0, 3072.0);
        let walls = [
            [
                [4608.0, 47.7, 4448.4],
                [4608.0, -500.0, 4448.4],
                [4608.0, -500.0, 4427.2],
            ],
            [[0.0, 20.0, 64.0], [0.0, -500.0, 64.0], [0.0, -500.0, 32.0]],
            [
                [128.0, 30.0, 3072.0],
                [128.0, -500.0, 3072.0],
                [96.0, -500.0, 3072.0],
            ],
        ];
        for points in walls {
            assert!(hangs_from_edge(&face(points), extent), "{points:?}");
        }
        // Ground in a corner touches two edges, but lies along neither.
        let corner = [[0.0, 10.0, 0.0], [32.0, 10.0, 0.0], [0.0, 10.0, 32.0]];
        let inside = [[64.0, 10.0, 64.0], [96.0, 10.0, 64.0], [64.0, 10.0, 96.0]];
        for points in [corner, inside] {
            assert!(!hangs_from_edge(&face(points), extent), "{points:?}");
        }
    }

    #[test]
    fn a_building_shows_damaged_below_half_its_health_and_badly_below_a_quarter() {
        let both = [Some("damaged"), Some("badly")];
        assert_eq!(as_damaged(1.0, &both), None);
        assert_eq!(as_damaged(0.6, &both), None);
        assert_eq!(as_damaged(0.4, &both), Some(&"damaged"));
        assert_eq!(as_damaged(0.1, &both), Some(&"badly"));
        assert_eq!(
            as_damaged(0.1, &[Some("damaged"), None]),
            Some(&"damaged"),
            "the worst there is"
        );
    }

    #[test]
    fn the_nose_of_an_original_model_points_along_and_its_right_across() {
        assert_eq!(to_place([0.0, 0.0, -1.0]), [1.0, 0.0, 0.0]);
        assert_eq!(to_place([1.0, 2.0, 0.0]), [0.0, 2.0, 1.0]);
    }

    #[test]
    fn pure_blue_on_a_house_picture_takes_the_house_color() {
        let image = Image {
            width: 2,
            height: 1,
            pixels: vec![[0, 0, 200, 255], [100, 50, 0, 255]],
        };
        let face = |u: f32| xbf::Face {
            corners: [0, 1, 2],
            texture: Some(0),
            uv: [[u, 0.5]; 3],
        };
        let house = Picture::Painted {
            image,
            team: true,
            layer: 0,
            holes: true,
            self_lit: false,
        };
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        let (color, team) = paint(&face(0.25), Some(&house)).unwrap();
        assert!(color == [0.0; 3] && near(team, 200.0 / 255.0));
        let (color, team) = paint(&face(0.75), Some(&house)).unwrap();
        assert!(near(color[0], 100.0 / 255.0) && near(color[1], 50.0 / 255.0) && team == 0.0);
        let glow = Picture::Glow {
            image: Image {
                width: 0,
                height: 0,
                pixels: Vec::new(),
            },
            layer: 0,
            see_through: false,
        };
        assert_eq!(paint(&face(0.25), Some(&glow)), None);
        assert_eq!(
            paint(&face(0.25), Some(&Picture::Missing)),
            Some((UNPAINTED, 0.0))
        );
    }

    #[test]
    fn a_tornado_is_drawn_from_its_see_through_model_and_without_the_disc_is_not() {
        let triangle = |name: &str| Object {
            name: name.into(),
            transform: IDENTITY,
            animation: None,
            bending: None,
            vertices: [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 900.0, 0.0]]
                .map(|position| xbf::Vertex {
                    position,
                    normal: [0.0, 0.0, -1.0],
                })
                .to_vec(),
            faces: vec![xbf::Face {
                corners: [0, 1, 2],
                texture: Some(0),
                uv: [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            }],
            children: Vec::new(),
        };
        let funnel = Picture::SeeThrough {
            image: Image {
                width: 1,
                height: 1,
                pixels: vec![[200, 180, 140, 90]],
            },
            layer: 7,
        };
        let mut shape = Shape::default();
        for name in ["?tornado", "?{patch}"] {
            gather(
                &triangle(name),
                None,
                &IDENTITY,
                false,
                &[&funnel],
                &mut shape,
            );
        }
        let veils = shape.parts.iter().map(|part| part.veils.len());
        assert_eq!(
            veils.collect::<Vec<_>>(),
            [1, 0],
            "a marker's see-through faces show, but not those that wait on something"
        );
        assert!(shape.parts.iter().all(|part| part.faces.is_empty()));
        let body = Place::turned([0.0; 3], 0.0);
        let posed = Posed {
            body,
            head: body,
            frame: 0,
            slid: 0.0,
            worlds: pose(&shape, 0.0, 0.0, 0),
            set_up: true,
            leeched: false,
            shielded: false,
        };
        let mut canvas = Canvas::default();
        draw_posed(&mut canvas, &shape, &posed, [0.0; 3]);
        assert_eq!(canvas.decals.len(), 3);
        assert!(
            canvas
                .decals
                .iter()
                .all(|corner| corner.level == LIT_SEEN_THROUGH && corner.picture[2] == 7.0)
        );
        assert!(canvas.decals.iter().any(|corner| corner.y == 900.0));
        // Seen through, it shows only its front: from one side of it, not from the other.
        let seen_from = |x: f32| {
            let mut canvas = Canvas {
                watchers: Some(super::super::models::Watchers {
                    eye: [x, 0.0, 0.0],
                    sun: [0.0, 1.0, 0.0],
                    camera: true,
                    mirrored: false,
                }),
                ..Canvas::default()
            };
            draw_posed(&mut canvas, &shape, &posed, [0.0; 3]);
            canvas.decals.len()
        };
        let mut sides = [seen_from(-1000.0), seen_from(1000.0)];
        sides.sort();
        assert_eq!(sides, [0, 3]);
        // Until the disc's models are read there is none to draw.
        let terrain = Terrain::open_with_cliff(0.0, 2715.0, 271.5);
        let mut combat = crate::weapons::Combat::default();
        while combat.tornados.is_empty() {
            combat.stir_tornados(&terrain, 1.0);
        }
        // Other tests may have read the disc's models first.
        if ORIGINAL.get().is_none() {
            assert!(!draw_tornado(&mut canvas, &combat.tornados[0], 0.0));
        }
    }

    #[test]
    fn a_soldier_cheers_by_its_win_once_he_stands() {
        let shape = Shape {
            sequences: vec![
                Sequence {
                    name: "Stationary".into(),
                    ranges: vec![(0, 10)],
                },
                Sequence {
                    name: "Win".into(),
                    ranges: vec![(50, 80)],
                },
            ],
            ..Shape::default()
        };
        let mut unit = Unit::for_test(0.0, 0.0, UnitKind::Infantry);
        assert!(frame(&shape, &unit, 0.5) < 10);
        unit.cheering = true;
        assert!((50..80).contains(&frame(&shape, &unit, 0.5)));
    }

    #[test]
    fn a_soldier_dies_by_the_run_for_its_wound_to_its_end_and_lies_so() {
        let sequence = |name: &str, first, last| Sequence {
            name: name.into(),
            ranges: vec![(first, last)],
        };
        let shape = Shape {
            sequences: vec![
                sequence("Shot 1", 100, 130),
                sequence("Shot 2", 140, 160),
                sequence("Burnt 1", 200, 260),
                sequence("Deployed Death 1", 300, 320),
            ],
            ..Shape::default()
        };
        let body = |wound, second, deployed, age| {
            let mut unit = Unit::for_test(0.0, 0.0, UnitKind::Infantry);
            unit.deployed = deployed;
            Body {
                unit,
                wound,
                second,
                age,
            }
        };
        let run = |wound, second, deployed| death_run(&shape, &body(wound, second, deployed, 0.0));
        assert_eq!(run(Wound::Burnt, false, false), Some(&[(200, 260)][..]));
        assert_eq!(
            run(Wound::Burnt, true, false),
            Some(&[(200, 260)][..]),
            "only one"
        );
        assert_eq!(run(Wound::Shot, true, false), Some(&[(140, 160)][..]));
        assert_eq!(run(Wound::BlownUp, false, true), Some(&[(300, 320)][..]));
        assert_eq!(
            run(Wound::Gassed, false, false),
            Some(&[(100, 130)][..]),
            "as if shot without a run of its own"
        );
        let frame = |age| body_frame(&shape, &body(Wound::Burnt, false, false, age));
        assert_eq!(frame(0.0), 200);
        assert_eq!(frame(1.0), 225);
        assert_eq!(frame(3.0), 260, "played to its end");
        assert_eq!(frame(8.0), 260, "and lying so");
    }

    #[test]
    fn the_sea_on_a_maps_ground_is_drawn_as_water_deep_under_it_and_the_land_as_ground() {
        let triangle = |texture: usize, y: f32| Object {
            name: "piece".into(),
            transform: IDENTITY,
            animation: None,
            bending: None,
            vertices: [[0.0, y, 0.0], [32.0, y, 0.0], [0.0, y, 32.0]]
                .map(|position| xbf::Vertex {
                    position,
                    normal: [0.0, 1.0, 0.0],
                })
                .to_vec(),
            faces: vec![xbf::Face {
                corners: [0, 1, 2],
                texture: Some(texture),
                uv: [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            }],
            children: Vec::new(),
        };
        let seas = [false, true];
        let mut pieces = Vec::new();
        for (texture, y) in [(0, 20.0), (1, -131.0)] {
            gather_land(&triangle(texture, y), &IDENTITY, &[], &seas, &mut pieces);
        }
        let (mut ground, mut water) = (Vec::new(), Vec::new());
        for face in pieces.iter().flat_map(|piece| &piece.faces) {
            lay(face, (None, (4608.0, 3072.0)), &mut ground, &mut water);
        }
        assert_eq!((ground.len(), water.len()), (3, 3));
        assert!(
            ground
                .iter()
                .all(|corner| corner.y == 20.0 && corner.level == 20.0)
        );
        assert!(
            water
                .iter()
                .all(|corner| corner.y == -131.0 && corner.level == -SEA_DEPTH)
        );
        assert!(water.iter().all(|corner| corner.picture == NO_PICTURE));
    }

    #[test]
    fn a_tornado_surfaces_whirls_and_sinks_by_its_sequences() {
        let sequence = |name: &str, first, last| Sequence {
            name: name.into(),
            ranges: vec![(first, last)],
        };
        let shape = Shape {
            sequences: vec![
                sequence("Move", 150, 300),
                sequence("Sink", 300, 450),
                sequence("Surface", 0, 150),
            ],
            ..Shape::default()
        };
        assert_eq!(tornado_frame(&shape, 0.0, 30.0, 0.0), 0);
        assert_eq!(tornado_frame(&shape, 2.0, 28.0, 0.0), 50);
        assert_eq!(tornado_frame(&shape, 10.0, 20.0, 2.0), 200);
        assert_eq!(tornado_frame(&shape, 28.0, 2.0, 0.0), 400);
        assert_eq!(tornado_frame(&shape, 30.0, 0.0, 0.0), 449);
    }

    #[test]
    fn a_run_plays_the_sounds_in_its_ranges_as_far_into_it_as_they_are() {
        let sounds = [
            (5, "before".to_string()),
            (10, "first".to_string()),
            (14, "second".to_string()),
            (40, "third".to_string()),
        ];
        let heard = sounds_in(&sounds, &[(10, 20), (40, 45)]);
        let at = |frames: usize, name: &str| (frames as f32 / FRAMES_PER_SECOND, name.to_string());
        assert_eq!(heard, [at(0, "first"), at(4, "second"), at(10, "third")]);
    }

    #[test]
    fn a_sequence_plays_its_ranges_one_after_another() {
        let ranges = [(12, 15), (20, 22)];
        let frames: Vec<usize> = (0..7).map(|n| looped(&ranges, n)).collect();
        assert_eq!(frames, [12, 13, 14, 20, 21, 12, 13]);
        assert_eq!(once(&ranges, 4), Some(21));
        assert_eq!(once(&ranges, 5), None);
        assert_eq!(looped(&[(160, 160)], 7), 160);
    }

    #[test]
    fn a_building_going_up_plays_its_construction_model_as_far_as_it_has_got() {
        let shape = Shape {
            sequences: vec![Sequence {
                name: CONSTRUCT.into(),
                ranges: vec![(0, 70)],
            }],
            ..Shape::default()
        };
        let mut tower = Unit::for_test(0.0, 0.0, UnitKind::Tower);
        tower.role = Role::HkGunTurret;
        assert_eq!(assembling(&tower), None, "standing");
        tower.start_construction();
        assert_eq!(assembling(&tower), Some((CONSTRUCT, 0.0)));
        assert_eq!(frame(&shape, &tower, 3.0), 0, "Construct's first");
        tower.constructing /= 2.0;
        assert_eq!(frame(&shape, &tower, 3.0), 35, "not its run of firing");
    }

    #[test]
    fn a_building_going_up_is_its_construction_model_on_the_disc() {
        let Some(original) = read_original() else {
            return;
        };
        let mut barracks = Unit::for_test(0.0, 0.0, UnitKind::Building);
        barracks.role = Role::Barracks;
        barracks.house = Faction::Atreides;
        let name = model_name(&barracks).unwrap();
        barracks.start_construction();
        let shape = shape_of(&barracks).unwrap();
        assert!(std::ptr::eq(shape, &original.constructing[name]));
        assert!(plays_assembly(&barracks));
        let run = shape
            .sequences
            .iter()
            .find(|s| s.name == CONSTRUCT)
            .unwrap();
        let frames: usize = run.ranges.iter().copied().map(length).sum();
        let takes = Role::Barracks.construction_seconds(Faction::Atreides);
        assert_eq!(
            frames as f32 / FRAMES_PER_SECOND,
            takes,
            "as long as its run"
        );
        barracks.constructing = 0.0;
        assert!(!plays_assembly(&barracks));
        assert!(std::ptr::eq(
            shape_of(&barracks).unwrap(),
            &original.shapes[name]
        ));
        // Every building's and tower's takes as long to go up as its run plays.
        for &(role, only, name) in MODELS {
            let Some(run) = original
                .constructing
                .get(name)
                .and_then(|shape| shape.sequences.iter().find(|s| s.name == CONSTRUCT))
            else {
                continue;
            };
            let frames: usize = run.ranges.iter().copied().map(length).sum();
            let houses = [Faction::Atreides, Faction::Harkonnen, Faction::Ordos];
            for house in houses.into_iter().filter(|&h| only.is_none_or(|o| o == h)) {
                assert_eq!(
                    role.construction_seconds(house),
                    frames as f32 / FRAMES_PER_SECOND,
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn everything_put_up_plays_its_construction_model_on_the_disc_walls_joined_anyhow_too() {
        if read_original().is_none() {
            return;
        }
        for &(role, only, name) in MODELS {
            let built = matches!(role.kind(), UnitKind::Building | UnitKind::Tower);
            if !built || matches!(role, Role::Prop(_)) {
                continue;
            }
            let mut building = Unit::for_test(0.0, 0.0, role.kind());
            (building.role, building.house) = (role, only.unwrap_or(Faction::Atreides));
            building.start_construction();
            assert!(plays_assembly(&building), "{name}");
        }
        for (house, _) in WALLS {
            for joined in 0..16 {
                let mut wall = Unit::for_test(0.0, 0.0, UnitKind::Building);
                (wall.role, wall.house) = (Role::Wall, house);
                wall.wall_joins = std::array::from_fn(|side| joined >> side & 1 == 1);
                wall.start_construction();
                assert!(plays_assembly(&wall), "{house:?} {:?}", wall.wall_joins);
                let shape = shape_of(&wall).unwrap();
                assert_eq!(frame(shape, &wall, 3.0), 0, "Construct's first");
                wall.constructing /= 2.0;
                assert_eq!(frame(shape, &wall, 3.0), 2);
            }
        }
    }

    #[test]
    fn a_barracks_on_the_disc_is_welded_on_its_parts_while_it_goes_up_and_an_mcvs_yard_too() {
        if read_original().is_none() {
            return;
        }
        // How many sparks' systems something going up starts, and stops again, on its parts.
        let welding = |unit: Unit| {
            let frames = (unit.constructing * FRAMES_PER_SECOND) as usize;
            let postures: Vec<Unit> = (0..=frames)
                .map(|frame| {
                    let mut unit = unit;
                    unit.constructing -= frame as f32 / FRAMES_PER_SECOND;
                    unit.constructing = unit.constructing.max(0.001);
                    unit
                })
                .collect();
            let (mut starts, mut stops, mut before) = (0, 0, None);
            for unit in &postures {
                let posing = Posing::Unit(unit, 0.0);
                let (cues, now) = particle_cues(posing, before);
                before = now;
                for cue in cues {
                    if particles(cue.system).unwrap().system.picture != "!D1light" {
                        continue;
                    }
                    if !cue.starts {
                        stops += 1;
                        continue;
                    }
                    starts += 1;
                    let ((x, _, z), _) = particle_nozzle(posing, cue.system, cue.part).unwrap();
                    assert!((x - unit.x).hypot(z - unit.z) < 100.0, "on it: {x}, {z}");
                }
            }
            (starts, stops)
        };
        let mut barracks = Unit::for_test(500.0, 500.0, UnitKind::Building);
        (barracks.role, barracks.house) = (Role::Barracks, Faction::Harkonnen);
        barracks.start_construction();
        assert_eq!(welding(barracks), (19, 19));
        // The disc's Atreides barracks has no welding.
        barracks.house = Faction::Atreides;
        assert_eq!(welding(barracks), (0, 0));
        let mut mcv = Unit::for_test(500.0, 500.0, UnitKind::Vehicle);
        (mcv.role, mcv.house) = (Role::Mcv, Faction::Ordos);
        mcv.deployment = Deployment::Drilling;
        mcv.constructing = crate::units::YARD_ASSEMBLES;
        assert!(welding(mcv).0 > 0);
    }

    #[test]
    fn an_mcvs_yard_plays_construct_deploying_and_deconstruct_packing_as_far_as_it_has_got() {
        let sequence = |name: &str, first, last| Sequence {
            name: name.into(),
            ranges: vec![(first, last)],
        };
        let shape = Shape {
            sequences: vec![
                sequence(CONSTRUCT, 0, 191),
                sequence("Deconstruct", 192, 383),
                sequence("Sell", 384, 575),
            ],
            ..Shape::default()
        };
        let mut mcv = Unit::for_test(0.0, 0.0, UnitKind::Vehicle);
        mcv.role = Role::Mcv;
        assert_eq!(assembling(&mcv), None);
        mcv.deployment = Deployment::Drilling;
        mcv.constructing = crate::units::YARD_ASSEMBLES;
        assert_eq!(frame(&shape, &mcv, 3.0), 0, "Construct's first");
        mcv.constructing = crate::units::YARD_ASSEMBLES / 2.0;
        assert_eq!(assembling(&mcv), Some((CONSTRUCT, 0.5)));
        assert_eq!(frame(&shape, &mcv, 3.0), 95);
        mcv.constructing = 0.0;
        assert_eq!(frame(&shape, &mcv, 3.0), 190, "Construct's last");
        mcv.deployment = Deployment::Packing;
        mcv.constructing = crate::units::YARD_ASSEMBLES;
        assert_eq!(frame(&shape, &mcv, 3.0), 192, "Deconstruct's first");
        mcv.constructing = crate::units::YARD_ASSEMBLES / 4.0;
        assert_eq!(frame(&shape, &mcv, 3.0), 192 + 143);
    }

    #[test]
    fn units_turn_idle_crouch_land_and_unload_by_their_sequences() {
        let sequence = |name: &str, first, last| Sequence {
            name: name.into(),
            ranges: vec![(first, last)],
        };
        let shape = Shape {
            sequences: vec![
                sequence("Stationary", 100, 110),
                sequence("Move", 20, 40),
                sequence("Turn Left", 200, 210),
                sequence("Turn Right", 220, 230),
                sequence("Idle 0", 300, 320),
                sequence("Idle 1", 330, 350),
                sequence("Crouch", 400, 405),
                sequence("CrouchFire", 410, 420),
                sequence("Land", 500, 520),
                sequence("Takeoff", 530, 550),
                sequence("Harv Unload Start", 600, 610),
                sequence("Harv Unload Hold", 610, 620),
                sequence("Harv Unload End", 620, 630),
            ],
            ..Shape::default()
        };
        // A machine facing away from where it is going turns on the spot first, its way.
        let mut tank = Unit::for_test(0.0, 0.0, UnitKind::Vehicle);
        (tank.role, tank.id, tank.heading) = (Role::HkAssault, 0, 0.0);
        tank.destination = (0.0, 500.0);
        assert!((220..230).contains(&frame(&shape, &tank, 0.2)));
        tank.destination = (0.0, -500.0);
        assert!((200..210).contains(&frame(&shape, &tank, 0.2)));
        tank.destination = (500.0, 0.0);
        assert!(
            (20..40).contains(&frame(&shape, &tank, 0.2)),
            "and then drives"
        );
        // A soldier standing still plays an idle now and then, one after the other.
        let mut soldier = Unit::for_test(0.0, 0.0, UnitKind::Infantry);
        (soldier.role, soldier.id) = (Role::AtInfantry, 0);
        soldier.destination = (soldier.x, soldier.z);
        assert!((300..320).contains(&frame(&shape, &soldier, 0.2)));
        assert!(
            (100..110).contains(&frame(&shape, &soldier, 2.0)),
            "then stands"
        );
        assert!((330..350).contains(&frame(&shape, &soldier, IDLE_EVERY_SECONDS + 0.2)));
        // On infantry rock he crouches, and fires crouching.
        soldier.on_inf_rock = true;
        assert!((400..405).contains(&frame(&shape, &soldier, 0.2)));
        soldier.revealed = REVEAL_SECONDS - 0.2;
        assert_eq!(frame(&shape, &soldier, 0.2), 415);
        // What lands comes down through its landing, and goes up through its takeoff.
        let mut orni = Unit::for_test(0.0, 0.0, UnitKind::Aircraft);
        (orni.role, orni.id) = (Role::AtOrni, 0);
        let (_, up) = {
            orni.altitude = 90.5;
            orni.destination = (orni.x, orni.z);
            orni.landing().unwrap()
        };
        assert!((500..520).contains(&frame(&shape, &orni, 0.2)) && up > 0.4 && up < 0.6);
        // A harvester emptying itself opens up, holds, and closes by the end.
        let mut harvester = Unit::for_test(0.0, 0.0, UnitKind::Vehicle);
        (harvester.role, harvester.id) = (Role::Harvester, 0);
        harvester.destination = (harvester.x, harvester.z);
        harvester.harvest = Harvest::Dumping(crate::units::Dock {
            refinery: 9,
            pad: 0,
        });
        let unloading = |harvester: &mut Unit, load: f32| {
            harvester.load = load;
            frame(&shape, harvester, 0.2)
        };
        assert!((600..610).contains(&unloading(&mut harvester, HARVESTER_LOAD)));
        assert!((610..620).contains(&unloading(&mut harvester, HARVESTER_LOAD / 2.0)));
        assert!((620..=630).contains(&unloading(&mut harvester, 0.1)));
    }

    #[test]
    fn a_machine_moves_fires_and_harvests_by_its_sequences() {
        let sequence = |name: &str, first, last| Sequence {
            name: name.into(),
            ranges: vec![(first, last)],
        };
        let shape = Shape {
            sequences: vec![
                sequence("Stationary", 100, 110),
                sequence("Move", 20, 40),
                sequence("Fire 0", 60, 70),
                sequence("Harv Eat Start", 64, 84),
                sequence("Harv Eat Hold", 84, 97),
                sequence("Harv Eat End", 97, 114),
            ],
            ..Shape::default()
        };
        let mut unit = Unit::for_test(0.0, 0.0, UnitKind::Vehicle);
        (unit.role, unit.id) = (Role::Harvester, 0);
        unit.destination = (unit.x, unit.z);
        assert_eq!(frame(&shape, &unit, 0.2), 105);
        unit.destination = (unit.x + 500.0, unit.z);
        assert_eq!(frame(&shape, &unit, 0.2), 25);
        unit.revealed = REVEAL_SECONDS - 0.2;
        assert_eq!(frame(&shape, &unit, 0.2), 65);
        unit.revealed = 0.0;
        unit.harvest = Harvest::Collecting;
        assert_eq!(frame(&shape, &unit, 0.2), 25, "on its way to a spot");
        unit.destination = (unit.x, unit.z);
        // Stopped on a spot: its scoop down, eating, and up again.
        let eating = |unit: &mut Unit, seconds: f32| {
            unit.eating = seconds;
            frame(&shape, unit, 0.2)
        };
        assert_eq!(eating(&mut unit, 0.2), 69);
        assert_eq!(eating(&mut unit, 1.0), 89);
        assert_eq!(eating(&mut unit, EAT_SECONDS - 0.04), 113);
        unit.eating = 0.0;
        unit.kind = UnitKind::Building;
        assert_eq!(
            frame(&shape, &unit, 0.2),
            105,
            "a building goes round its loop"
        );
        unit.kind = UnitKind::Tower;
        assert_eq!(frame(&shape, &unit, 0.2), 0);
    }

    #[test]
    fn a_picture_is_squared_with_its_holes_and_house_parts_in_its_alpha() {
        let image = Image {
            width: 2,
            height: 1,
            pixels: vec![[255, 0, 255, 255], [0, 0, 255, 255]],
        };
        let texel = |bytes: &[u8], x: usize, y: usize| {
            let at = (y * PICTURE_SIDE + x) * 4;
            bytes[at..at + 4].to_vec()
        };
        let house = square(&image, true);
        assert_eq!(house.len(), PICTURE_SIDE * PICTURE_SIDE * 4);
        assert_eq!(texel(&house, 0, 0), [0, 0, 0, 0], "magenta is a hole");
        assert_eq!(
            texel(&house, PICTURE_SIDE - 1, 9),
            [0, 0, 0, 128],
            "all house color"
        );
        let reddish = Image {
            width: 1,
            height: 1,
            pixels: vec![[1, 0, 255, 255]],
        };
        assert_eq!(
            texel(&square(&reddish, true), 0, 0),
            [1, 0, 255, 255],
            "a blue with any red is the picture's own"
        );
        let plain = square(&image, false);
        assert_eq!(texel(&plain, PICTURE_SIDE - 1, 0), [0, 0, 255, 255]);
    }

    #[test]
    fn what_can_be_seen_through_shows_its_back_turned_to_the_camera() {
        use super::super::models::Watchers;
        // Facing down, away from the sun, with the camera above it.
        let points = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let down = [[0.0, -1.0, 0.0]; 3];
        let drawn = |two_sided: bool| {
            let mut canvas = Canvas {
                watchers: Some(Watchers {
                    eye: [0.0, 100.0, 0.0],
                    sun: battlefield::SUN,
                    camera: true,
                    mirrored: false,
                }),
                ..Canvas::default()
            };
            let place = Place::turned([0.0; 3], 0.0);
            let paint = Paint {
                color: [0.5; 3],
                shine: 0.0,
            };
            let mut model = Model::new(&mut canvas, place);
            model.pictured(points, down, paint, [NO_PICTURE; 3], [0.0; 3], two_sided);
            canvas.objects
        };
        assert!(drawn(false).is_empty(), "its back is left out");
        let back = drawn(true);
        assert_eq!(back.len(), 3);
        assert!(back.iter().all(|corner| corner.normal[1] > 0.99));
    }

    #[test]
    fn a_part_inside_a_marker_still_shows_but_the_marker_does_not() {
        assert!(is_marker("#AT_trike_parent"));
        assert!(is_marker("SLCTattrike"));
        assert!(is_marker("?Spotlight"));
        assert!(!is_marker("::0rot"));
        assert!(!is_marker("~~0Body"));
    }

    #[test]
    fn a_cell_full_of_spice_is_laid_with_four_patches_about_it_and_one_without_none() {
        let terrain = Terrain::open_rock().with_spice((100, 100), (1, 1));
        let spice = Spice::new(3);
        let mut decals = Vec::new();
        spice.lay(&mut decals, &terrain, (101, 100), None);
        assert!(decals.is_empty());
        spice.lay(&mut decals, &terrain, (100, 100), None);
        assert_eq!(decals.len(), 4 * 3);
        let (x, z) = battlefield::grid_to_world(100.5, 100.5);
        let reach = SPICE_SHIFT * 2.0_f32.sqrt() + SPICE_REACH + SPICE_REACH_JITTER;
        for corner in &decals {
            assert!((corner.x - x).hypot(corner.z - z) <= reach);
            assert_eq!(corner.y, SPICE_LIFT);
            assert_eq!(corner.picture[2], 3.0);
            assert_eq!(corner.fog, crate::platform::FOG_CLEAR, "no fog");
        }

        // Under fog, each corner is shaded by the fog where it lies, as the ground is, so a
        // patch fades over the fog's edge rather than showing or not as a whole.
        let mut fog = Fog::new();
        fog.update(std::iter::empty());
        let mut fogged = Vec::new();
        spice.lay(&mut fogged, &terrain, (100, 100), Some(&fog));
        for corner in &fogged {
            assert_eq!(corner.seen, 1.0);
            assert_eq!(corner.fog, fog.edges_at(corner.x, corner.z));
        }
    }

    #[test]
    fn a_deployed_kobras_cannon_on_the_disc_swings_round_the_way_it_aims() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        let shape = read_shape(&archive, "Units\\OR_Kobra_H0.XBF", &mut HashMap::new()).unwrap();
        assert!(shape.parts.iter().any(|part| part.swivel));
        let mut kobra = Unit::for_test(1000.0, 1000.0, UnitKind::Vehicle);
        kobra.role = Role::OrKobra;
        crate::units::switch_deployed(&mut kobra);
        kobra.popped = 1.0;
        let swivel = shape.parts.iter().position(|part| part.swivel).unwrap();
        for turn in [0.0, 1.5, -2.5] {
            kobra.gun_turn = turn;
            // Seen from what it swings round on.
            let worlds = pose(&shape, kobra.tube_pitch, turn, frame(&shape, &kobra, 0.0));
            let at = worlds[swivel][3];
            let [px, _, pz] = places(&shape, &kobra)
                .0
                .point(to_place([at[0], at[1], at[2]]));
            let (x, _, z) = ends_of(&shape, &kobra)[1];
            let way = (z - pz).atan2(x - px);
            let off = crate::units::turn_between(way, kobra.heading + turn);
            assert!(off.abs() < 0.2, "swung {turn}: off by {off}");
        }
    }

    #[test]
    fn a_wall_on_the_disc_reaches_out_towards_each_wall_it_joins() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        for (house, pieces) in WALLS {
            for name in pieces {
                assert!(
                    read_shape(&archive, name, &mut HashMap::new()).is_some(),
                    "{name}"
                );
            }
            let shape = read_shape(&archive, pieces[1], &mut HashMap::new()).unwrap();
            let mut wall = Unit::for_test(1000.0, 1000.0, UnitKind::Building);
            (wall.role, wall.house) = (Role::Wall, house);
            // As made, an end joins towards its +x, where it reaches the square's edge.
            for (side, way) in [
                (0, (16.0, 0.0)),
                (1, (0.0, 16.0)),
                (2, (-16.0, 0.0)),
                (3, (0.0, -16.0)),
            ] {
                wall.wall_joins = std::array::from_fn(|i| i == side);
                let [x, _, z] = places(&shape, &wall).0.point(to_place([16.0, 0.0, 0.0]));
                let off = ((x - wall.x - way.0).abs(), (z - wall.z - way.1).abs());
                assert!(
                    off.0 < 0.01 && off.1 < 0.01,
                    "{house:?} side {side}: {off:?}"
                );
            }
        }
    }

    #[test]
    fn a_windtrap_on_the_disc_blows_wind_that_flows_across_it() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        for name in [
            "Buildings\\AT_Windtrap_H0.XbF",
            "Buildings\\HK_Windtrap_H0.XBF",
            "Buildings\\or_windtrap_H0.XbF",
        ] {
            let shape = read_shape(&archive, name, &mut HashMap::new()).unwrap();
            let wind: Vec<&Part> = shape
                .parts
                .iter()
                .filter(|part| {
                    part.veils.iter().any(|veil| veil.shows == Shows::Glowing)
                        && part.slide[0] > 0.0
                })
                .collect();
            assert!(wind.len() >= 2, "{name}: its two streams of wind");
        }
    }

    #[test]
    fn a_wipe_shows_its_share_of_a_square_round_from_the_middle_of_its_far_edge() {
        assert!(wiped(0.0).is_empty());
        let close = |a: &[[f32; 2]], b: &[[f32; 2]]| {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(p, q)| (p[0] - q[0]).abs() < 1e-5 && (p[1] - q[1]).abs() < 1e-5)
        };
        let half = wiped(0.5);
        assert!(
            close(&half, &[[0.0, 1.0], [1.0, 1.0], [1.0, -1.0], [0.0, -1.0]]),
            "{half:?}"
        );
        let eighth = wiped(0.125);
        assert!(close(&eighth, &[[0.0, 1.0], [1.0, 1.0]]), "{eighth:?}");
        assert_eq!(wiped(1.0).len(), 6, "all four corners, round to the start");
    }

    #[test]
    fn a_halo_is_laid_on_its_models_halo_part_a_square() {
        let Some(original) = read_original() else {
            return;
        };
        // A Devastator's halo part is scaled 0.54 across its 106.7-wide square, whatever its
        // own length.
        let [x0, z0, x1, z1] = original.shapes["Units\\HK_devastator_H0.xbf"].reach;
        assert!(((x1 - x0) - (z1 - z0)).abs() < 0.01, "square");
        assert!(((x1 - x0) - 2.0 * 53.368 * 0.5419).abs() < 0.5);
    }

    #[test]
    fn every_models_halo_floats_clear_of_its_top() {
        let Some(original) = read_original() else {
            return;
        };
        for (name, shape) in &original.shapes {
            let (_, top) = reach(shape);
            assert!(
                shape.halo_height >= top + HALO_CLEARANCE,
                "{name}: {} over {top}",
                shape.halo_height
            );
        }
    }

    #[test]
    fn the_halo_on_the_disc_is_laid_out_by_its_script() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        let (mut pictures, mut layers) = (Vec::new(), 0);
        let halo = read_halo(&archive, &mut pictures, &mut layers).unwrap();
        assert_eq!((halo.turn, halo.size), (-0.005, 50.0));
        assert!(halo.ring.is_some());
        assert_eq!((halo.health.len(), halo.veteran.len()), (7, 3));
        let ring = halo.ring.unwrap();
        let ring_alpha =
            &pictures[ring * PICTURE_SIDE * PICTURE_SIDE * 4..][..PICTURE_SIDE * PICTURE_SIDE * 4];
        assert!(
            ring_alpha.chunks(4).any(|texel| texel[3] < 64),
            "!Halo, a 24-bit file, given a quarter of its brightness as alpha"
        );
        assert!(halo.over.contains(&ring), "!Halo laid over by its alpha");
        assert!(
            halo.health.iter().all(|layer| !halo.over.contains(layer)),
            "@!Health added"
        );
        assert!(
            halo.veteran.iter().all(|layer| halo.over.contains(layer)),
            "!Veteran laid over by its alpha"
        );
        let picture = |layer: usize| {
            &pictures[layer * PICTURE_SIDE * PICTURE_SIDE * 4..][..PICTURE_SIDE * PICTURE_SIDE * 4]
        };
        let full = picture(*halo.health.last().unwrap());
        let (corner, middle) = (
            &full[..4],
            &full[(PICTURE_SIDE / 2) * (PICTURE_SIDE + 1) * 4..][..4],
        );
        assert!(
            corner[..3].iter().chain(&middle[..3]).all(|&c| c < 8),
            "@!Health's black corner and middle add nothing: {corner:?} {middle:?}"
        );
        assert!(full.chunks(4).any(|texel| texel[1] > 128), "its green ring");
        for (name, [empty, full]) in [
            ("carry", halo.carry),
            ("spice", halo.spice),
            ("shield", halo.shield),
        ] {
            assert!(empty.is_some() && full.is_some(), "{name}");
        }
        assert_eq!(layers, 7 + 3 + 6 + 1);
        // A tank's halo reaches as far as its model does, round its middle.
        let tank = read_shape(&archive, "Units\\AT_Mongoose_H0.xbf", &mut HashMap::new()).unwrap();
        let [x0, z0, x1, z1] = tank.reach;
        assert!(
            x0 < 0.0 && x1 > 0.0 && z0 < 0.0 && z1 > 0.0,
            "{:?}",
            tank.reach
        );
    }

    #[test]
    fn the_hawk_strikes_beams_and_hawk_on_the_disc_are_added_whole_as_the_original_does() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        // Its beams, a part 1300 tall each, are painted with eaglebeam.tga, whose alpha is
        // nothing anywhere: only added whole do they show.
        for (name, least) in [(HAWK_STRIKE, 20), (HAWK_BEAM, 2), (HAWK_MARK, 1)] {
            let shape = read_shape(&archive, name, &mut HashMap::new()).unwrap();
            let added: Vec<&Part> = shape
                .parts
                .iter()
                .filter(|part| part.veils.iter().any(|veil| veil.shows == Shows::Added))
                .collect();
            assert!(added.len() >= least, "{name}: {}", added.len());
            assert!(
                added.iter().all(|part| part.faces.is_empty()),
                "{name}: nothing of them solid"
            );
        }
        // A missile, not set off by its animation, stays solid.
        let missile = read_shape(&archive, "Bullets\\missile.xbf", &mut HashMap::new()).unwrap();
        assert!(
            missile
                .parts
                .iter()
                .all(|part| part.veils.iter().all(|veil| veil.shows != Shows::Added))
        );
        assert!(missile.parts.iter().any(|part| !part.faces.is_empty()));
    }

    #[test]
    fn a_vehicle_on_the_disc_shows_the_leech_feeding_on_it_only_while_one_does() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let mut trike = Unit::for_test(1000.0, 1000.0, UnitKind::Vehicle);
        trike.role = Role::AtTrike;
        trike.house = Faction::Atreides;
        let drawn = |unit: &Unit| {
            let mut canvas = Canvas::default();
            assert!(draw(&mut canvas, unit, [0.0; 3], 0.0));
            canvas.decals.len()
        };
        let clean = drawn(&trike);
        trike.leech = Some(crate::units::Leech {
            owner: 1,
            color: crate::game::TeamColor::Red,
            life: crate::units::LEECH_LIFE,
            drained: false,
        });
        // Its `?~~2{LEECH}`: 14 faces of `Leeched_128.tga`, seen through.
        assert_eq!(drawn(&trike), clean + 14 * 3);
    }

    #[test]
    fn an_ordos_laser_tank_on_the_disc_shows_its_shield_while_it_is_up() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let mut tank = Unit::for_test(1000.0, 1000.0, UnitKind::Vehicle);
        tank.role = Role::OrLaserTank;
        tank.house = Faction::Ordos;
        let drawn = |unit: &Unit| {
            let mut canvas = Canvas::default();
            assert!(draw(&mut canvas, unit, [0.0; 3], 0.0));
            canvas.decals.len()
        };
        assert!(tank.shield_is_up());
        let shielded = drawn(&tank);
        tank.shield.down = true;
        // Its `?{SHIELD}`: 34 faces of `!%ENGshield.tga`, glowing.
        assert_eq!(drawn(&tank), shielded - 34 * 3);
    }

    #[test]
    fn the_death_hands_missile_on_the_disc_shows_all_the_way_to_where_it_lands() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        // Its model has an `HK_warhead` too, as the palace's has, but it raises none: its
        // `Move` runs 100 frames, the first 40 of them its `Stationary` too.
        for tenth in 0..80 {
            let flown = tenth as f32 / 10.0;
            let mut canvas = Canvas::default();
            draw_death_hand(
                &mut canvas,
                (1000.0, 300.0, 1000.0),
                (0.0, -1.0, 0.0),
                flown,
            );
            assert!(!canvas.objects.is_empty(), "{flown} seconds out");
        }
    }

    #[test]
    fn each_palaces_superweapon_has_its_button_on_the_disc_lit_and_grey() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        for (_, lit, grey) in SUPERWEAPON_ICONS {
            for name in [lit, grey] {
                assert!(
                    archive.read(&format!("{TEXTURES}{name}.tga")).is_some(),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn each_kind_of_scenery_has_its_model_on_the_disc() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        for &(rules_name, name) in SCENERY {
            assert!(original.shapes.contains_key(name), "{rules_name}: {name}");
        }
    }

    #[test]
    fn each_extra_kind_has_its_model_on_the_disc_and_is_drawn_with_it() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        for &(rules_name, name) in EXTRAS {
            assert!(original.shapes.contains_key(name), "{rules_name}: {name}");
            let (role, _) = Role::named(rules_name).unwrap();
            let mut unit = Unit::for_test(0.0, 0.0, role.kind());
            unit.role = role;
            assert_eq!(model_name(&unit), Some(name), "{rules_name}");
        }
    }

    #[test]
    fn each_kind_of_crate_has_its_model_on_the_disc() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        for (kind, _) in CRATES {
            let mut canvas = Canvas::default();
            assert!(draw_crate(&mut canvas, kind, [0.0; 3], 0.0), "{kind:?}");
            assert!(!canvas.objects.is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn each_kind_of_debris_has_its_model_on_the_disc() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let ways = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        for (kind, _) in DEBRIS {
            let mut canvas = Canvas::default();
            assert!(draw_debris(&mut canvas, kind, [0.0; 3], ways), "{kind:?}");
            assert!(!canvas.objects.is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn a_mortar_on_the_disc_shows_the_mortar_it_sets_up_only_once_dug_in() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let mut mortar = Unit::for_test(1000.0, 1000.0, UnitKind::Infantry);
        mortar.role = Role::OrMortar;
        let set_up = |unit: &Unit| {
            shape_of(unit)
                .unwrap()
                .parts
                .iter()
                .filter(|p| p.set_up)
                .count()
        };
        assert_eq!(set_up(&mortar), 1, "its Mortorgun01");
        let mut kindjal = mortar;
        kindjal.role = Role::AtKindjal;
        assert_eq!(set_up(&kindjal), 0, "a Kindjal carries the gun it sets up");
        let drawn = |unit: &Unit| {
            let mut canvas = Canvas::default();
            draw(&mut canvas, unit, [1.0; 3], 0.0);
            canvas.objects.len()
        };
        let walking = drawn(&mortar);
        mortar.deployed = true;
        assert!(drawn(&mortar) > walking, "set up, it stands beside him");
        let mut turret = Unit::for_test(1000.0, 1000.0, UnitKind::Tower);
        turret.role = Role::AtRocketTurret;
        let standing = drawn(&turret);
        turret.deployed = true;
        assert_eq!(
            drawn(&turret),
            standing,
            "a rocket turret's head is always on it"
        );
    }

    #[test]
    fn a_windtraps_front_and_back_panels_on_the_disc_show_unlit_and_hide_what_is_behind() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        for name in [
            "Buildings\\AT_Windtrap_H0.XbF",
            "Buildings\\HK_Windtrap_H0.XBF",
            "Buildings\\or_windtrap_H0.XbF",
        ] {
            let mut pictures = HashMap::new();
            let shape = read_shape(&archive, name, &mut pictures).unwrap();
            let panels: Vec<&Part> = shape
                .parts
                .iter()
                .filter(|part| part.beam && !part.veils.is_empty())
                .collect();
            assert!(panels.len() >= 2, "{name}: {} panels", panels.len());
            assert!(
                panels
                    .iter()
                    .all(|part| part.veils.iter().all(|veil| veil.shows == Shows::Unlit)),
                "{name}: they cover, not add, in their own colors and not lit by the sun"
            );
        }
    }

    #[test]
    fn a_buzzsaws_blades_on_the_disc_take_their_spinning_picture_while_it_moves() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        let mut pictures = HashMap::new();
        let shape = read_shape(&archive, "Units\\HK_buzzsaw_H0.xbf", &mut pictures).unwrap();
        let spinning = pictures["HK_buzzbladeSpin_128.tga"].layer();
        let still = pictures["HK_buzzblade_128.tga"].layer();
        let run = |name: &str| {
            let sequence = shape.sequences.iter().find(|s| s.name == name).unwrap();
            sequence.ranges[0].0 + 5
        };
        let wheels: Vec<&Part> = shape
            .parts
            .iter()
            .filter(|part| {
                part.repaints
                    .iter()
                    .any(|&(_, layer)| Some(layer) == spinning)
            })
            .collect();
        assert_eq!(wheels.len(), 1);
        assert_eq!(wheels[0].repainted(run("Move")), spinning);
        assert_eq!(wheels[0].repainted(run("Stationary")), still);
    }

    #[test]
    fn a_part_that_bends_is_lit_smooth_across_the_corners_its_faces_share() {
        // A fold: one face lying flat, one standing up, sharing the edge from 0 to 1.
        let at = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            [0.0, 1.0, 0.0],
        ];
        let face = |corners: [usize; 3], normal: [f32; 3]| Face {
            points: corners.map(|c| at[c]),
            normals: [normal; 3],
            color: [1.0; 3],
            team: 0.0,
            picture: None,
            uv: [[0.0; 2]; 3],
            two_sided: false,
            corners,
            winding: 1.0,
        };
        let part = Part {
            faces: vec![
                face([0, 1, 2], [0.0, 1.0, 0.0]),
                face([1, 0, 3], [0.0, 0.0, 1.0]),
            ],
            ..Part::default()
        };
        let bending = Bending {
            kept: vec![at.to_vec()],
            frames: vec![(0, 0, 0.0)],
        };
        let (points, normals) = part.bent(&bending, 0);
        assert_eq!(points[1], [at[1], at[0], at[3]]);
        let half = std::f32::consts::FRAC_1_SQRT_2;
        for shared in [0, 1] {
            let [x, y, z] = normals[shared];
            assert!(x.abs() < 1e-6 && (y - half).abs() < 1e-6 && (z - half).abs() < 1e-6);
        }
        assert_eq!(normals[2], [0.0, 1.0, 0.0]);
        assert_eq!(normals[3], [0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_fedaykins_wave_leaves_from_his_raised_gun() {
        if read_original().is_none() {
            return;
        }
        let mut fedaykin = Unit::for_test(1000.0, 1000.0, UnitKind::Infantry);
        (fedaykin.role, fedaykin.weapon) = (Role::FrAdvFremen, WeaponKind::Sonic);
        for (on_inf_rock, least) in [(false, 25.0), (true, 12.0)] {
            fedaykin.on_inf_rock = on_inf_rock;
            fedaykin.revealed = REVEAL_SECONDS;
            let fired_from = fedaykin.y + least;
            let at_once = muzzles(&fedaykin)[0];
            assert!(at_once.1 > fired_from, "{at_once:?}");
            // Where his gun is drawn once it is up.
            fedaykin.revealed = REVEAL_SECONDS - FEDAYKIN_RAISES_GUN;
            assert_eq!(at_once, ends_of(shape_of(&fedaykin).unwrap(), &fedaykin)[0]);
        }
    }

    #[test]
    fn a_rocket_turret_fires_two_rockets_from_one_side_then_two_from_the_other_and_kicks_back() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let mut tower = Unit::for_test(1000.0, 1000.0, UnitKind::Tower);
        tower.role = Role::AtRocketTurret;
        // The pairs its twin_muzzles takes: >>0 and >>2, then >>1 and >>3.
        let ends = muzzles(&tower);
        assert_eq!(ends.len(), 4);
        let apart = |a: Point, b: Point| (a.0 - b.0).hypot(a.2 - b.2);
        for side in [0, 1] {
            let (upper, lower) = (ends[side], ends[side + 2]);
            assert!((upper.1 - lower.1).abs() > 5.0, "an upper and a lower tube");
            assert!(apart(upper, lower) < 1.0, "of one side");
        }
        assert!(apart(ends[0], ends[1]) > 20.0, "the two sides");
        // Firing, its tubes kick back as its model's run of firing has them.
        let shape = shape_of(&tower).unwrap();
        assert_eq!(frame(shape, &tower, 0.0), 0);
        tower.revealed = REVEAL_SECONDS - 0.2;
        let fire = shape.sequences.iter().find(|s| s.name == FIRE).unwrap();
        assert_eq!(frame(shape, &tower, 0.0), fire.ranges[0].0 + 5);
    }

    #[test]
    fn a_barracks_opens_and_shuts_its_door_as_it_lets_out_what_it_made() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let mut barracks = Unit::for_test(1000.0, 1000.0, UnitKind::Building);
        barracks.role = Role::Barracks;
        let shape = shape_of(&barracks).unwrap();
        let run = |name: &str| {
            shape
                .sequences
                .iter()
                .find(|s| s.name == name)
                .unwrap()
                .ranges[0]
        };
        let within = |frame: usize, (first, last): (usize, usize)| (first..=last).contains(&frame);
        assert!(within(frame(shape, &barracks, 1.0), run("Stationary")));
        barracks.let_out = 0.0;
        assert!(within(frame(shape, &barracks, 1.0), run("Move Start")));
        barracks.let_out = 1.0;
        assert!(
            within(frame(shape, &barracks, 1.0), run("Move")),
            "held open"
        );
        barracks.let_out = 30.0;
        assert!(
            within(frame(shape, &barracks, 1.0), run("Stationary")),
            "and shut"
        );
    }

    #[test]
    fn a_palace_opens_just_before_its_superweapon_is_ready_and_closes_once_it_fires() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            let mut palace = Unit::for_test(1000.0, 1000.0, UnitKind::Building);
            palace.role = Role::Palace(house);
            palace.constructing = 0.0;
            let shape = shape_of(&palace).unwrap();
            let run = |name: &str| {
                shape
                    .sequences
                    .iter()
                    .find(|s| s.name == name)
                    .unwrap()
                    .ranges[0]
            };
            let within =
                |frame: usize, (first, last): (usize, usize)| (first..=last).contains(&frame);
            let (first, last) = run(MOVE_START);
            let opens = (last - first + 1) as f32 / FRAMES_PER_SECOND;
            palace.charge_left = opens + 10.0;
            assert!(
                within(frame(shape, &palace, 1.0), run(STATIONARY)),
                "{house:?}"
            );
            palace.charge_left = opens / 2.0;
            assert!(
                within(frame(shape, &palace, 1.0), run(MOVE_START)),
                "{house:?}"
            );
            palace.charge_left = 0.0;
            assert!(
                within(frame(shape, &palace, 7.0), run(MOVE)),
                "{house:?}: open, ready"
            );
            // Fired: it charges from empty again and closes, or stands at once.
            palace.charge_left = 200.0;
            palace.let_out = 0.1;
            let closing = if house == Faction::Harkonnen {
                STATIONARY
            } else {
                MOVE_STOP
            };
            assert!(
                within(frame(shape, &palace, 1.0), run(closing)),
                "{house:?}"
            );
            palace.let_out = 30.0;
            assert!(
                within(frame(shape, &palace, 1.0), run(STATIONARY)),
                "{house:?}"
            );
        }
    }

    #[test]
    fn a_buzzsaw_on_its_way_is_heard_sawing_but_not_firing() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let mut saw = Unit::for_test(1000.0, 1000.0, UnitKind::Vehicle);
        saw.role = Role::HkBuzzsaw;
        saw.destination = (5000.0, 1000.0);
        saw.heading = 0.0;
        assert!(saw.is_moving() && saw.turning_on_the_spot().is_none());
        let heard: Vec<String> = (0..120)
            .flat_map(|step| unit_sounds(&saw, step as f32 / 30.0, (step + 1) as f32 / 30.0))
            .map(|(_, name)| name)
            .collect();
        assert!(heard.iter().any(|name| name == "BuzzMoving"), "{heard:?}");
        assert!(!heard.iter().any(|name| name.contains("MG")), "{heard:?}");
        saw.destination = (saw.x, saw.z);
        let still: Vec<_> = (0..60)
            .flat_map(|step| unit_sounds(&saw, step as f32 / 30.0, (step + 1) as f32 / 30.0))
            .collect();
        assert!(!still.iter().any(|(_, name)| name == "BuzzMoving"));
        // Destroyed, it falls apart as its own model plays its Explode run.
        let mut canvas = Canvas::default();
        assert!(draw_ruin(
            &mut canvas,
            &Ruin {
                unit: saw,
                age: 0.1
            },
            [1.0; 3]
        ));
        assert!(!canvas.objects.is_empty());
    }

    #[test]
    fn a_destroyed_building_falls_apart_as_its_destroyed_model_plays_its_explode_run() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let mut refinery = Unit::for_test(1000.0, 1000.0, UnitKind::Building);
        refinery.role = Role::Refinery;
        let ruin = |age| Ruin {
            unit: refinery,
            age,
        };
        let mut canvas = Canvas::default();
        assert!(draw_ruin(&mut canvas, &ruin(0.5), [1.0; 3]));
        assert!(!canvas.objects.is_empty());
        assert!(
            !draw_ruin(&mut Canvas::default(), &ruin(60.0), [1.0; 3]),
            "and is gone"
        );
    }

    #[test]
    fn a_big_worms_teeth_and_slobber_on_the_disc_are_lit_as_its_body_not_glowing() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        let mut pictures = HashMap::new();
        let shape = read_shape(&archive, BIG_WORM, &mut pictures).unwrap();
        let veils: Vec<Shows> = shape
            .parts
            .iter()
            .flat_map(|part| part.veils.iter().map(|veil| veil.shows))
            .collect();
        assert!(!veils.is_empty(), "its teeth and slobber");
        assert!(veils.iter().all(|&shows| shows == Shows::Lit), "{veils:?}");
        // A NIAB tank's portal, a mark that bends, still glows.
        let niab = read_shape(&archive, "Units\\gu_niabtank_h0.xbf", &mut pictures).unwrap();
        let glowing = |shape: &Shape| {
            shape
                .parts
                .iter()
                .any(|part| part.veils.iter().any(|veil| veil.shows == Shows::Glowing))
        };
        assert!(glowing(&niab));
    }

    #[test]
    fn a_surface_worm_on_the_disc_shows_its_jaw_and_bends_its_see_through_skin() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        let mut pictures = HashMap::new();
        let shape = read_shape(&archive, SURFACE_WORM, &mut pictures).unwrap();
        assert!(
            shape
                .parts
                .iter()
                .any(|part| part.bending.is_some() && !part.faces.is_empty()),
            "its jaw, though named as a mark"
        );
        let skin_at = |frame: usize| {
            let body = Place::turned([0.0; 3], 0.0);
            let mut canvas = Canvas::default();
            draw_posed(
                &mut canvas,
                &shape,
                &posed(&shape, body, frame, 0.0),
                [0.0; 3],
            );
            canvas
                .decals
                .iter()
                .map(|v| (v.x, v.y, v.z))
                .collect::<Vec<_>>()
        };
        assert_ne!(skin_at(25), skin_at(45), "its skin moves as it bends");
        let mut canvas = Canvas::default();
        let body = Place::turned([0.0; 3], 0.0);
        draw_posed(&mut canvas, &shape, &posed(&shape, body, 25, 0.0), [0.0; 3]);
        assert!(
            !canvas.screens.is_empty(),
            "its skin hides its insides, as the original writes its depth"
        );
    }

    #[test]
    fn a_landing_pads_deck_on_the_disc_lies_where_machines_sit_on_it() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        for name in [
            "Buildings\\at_helipad_H0.XbF",
            "Buildings\\hk_helipad_H0.XbF",
        ] {
            let model = xbf::parse(&archive.read(name).unwrap()).unwrap();
            // The heights of its level faces, the deck's the most of them near the top.
            fn level(object: &Object, above: &[[f32; 4]; 4], heights: &mut Vec<f32>) {
                let world = times(&object.transform, above);
                for face in &object.faces {
                    let y = face
                        .corners
                        .map(|c| to_place(point(&world, object.vertices[c].position))[1]);
                    if (y[0] - y[1]).abs() < 0.5 && (y[0] - y[2]).abs() < 0.5 {
                        heights.push(y[0]);
                    }
                }
                for child in &object.children {
                    level(child, &world, heights);
                }
            }
            let mut heights = Vec::new();
            for object in &model.objects {
                level(object, &IDENTITY, &mut heights);
            }
            let deck = heights
                .iter()
                .filter(|&&y| (y - crate::units::pad_top()).abs() < 1.0);
            assert!(deck.count() >= 4, "{name}: {heights:?}");
        }
    }

    #[test]
    fn a_pictures_figure_among_its_marks_says_how_strongly_it_shows() {
        assert_eq!(strength("!5"), 0.5);
        assert_eq!(strength("!05"), 0.5);
        assert_eq!(strength("@50"), 0.5);
        assert_eq!(strength("!%01"), 0.1);
        assert_eq!(strength("=!08%"), 0.8);
        assert_eq!(strength("!%"), 1.0);
    }

    #[test]
    fn a_guns_look_is_its_units_in_the_rules_and_for_two_guns_its_weapons() {
        let gun = |role, weapon| Gun {
            role,
            house: Faction::Harkonnen,
            weapon,
        };
        let turret = gun_look(gun(Role::AtRocketTurret, WeaponKind::TowerRockets)).unwrap();
        assert_eq!((turret.muzzle, turret.bullet), (MUZZLE3, MISSILE));
        let rockets = gun_look(gun(Role::HkDevastator, WeaponKind::Rockets)).unwrap();
        let plasma = gun_look(gun(Role::HkDevastator, WeaponKind::Plasma)).unwrap();
        assert_eq!((rockets.bullet, plasma.bullet), (MISSILE, DEV_PLASMA));
        let tank = gun_look(gun(Role::HkAssault, WeaponKind::Cannon)).unwrap();
        assert_eq!(
            (tank.muzzle, tank.bullet, tank.hit),
            (MUZZLE2, None, SHELL_HIT)
        );
        assert!(gun_look(gun(Role::Harvester, WeaponKind::Unarmed)).is_none());
    }

    #[test]
    fn a_buzzsaw_firing_on_the_move_keeps_rolling_its_wheel() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let mut saw = Unit::for_test(1000.0, 1000.0, UnitKind::Vehicle);
        (saw.role, saw.house) = (Role::HkBuzzsaw, Faction::Harkonnen);
        saw.destination = (2000.0, 1000.0);
        saw.revealed = REVEAL_SECONDS;
        let drawn = |time: f32| {
            let mut canvas = Canvas::default();
            draw(&mut canvas, &saw, [1.0; 3], time);
            canvas.objects
        };
        let (now, later) = (drawn(0.0), drawn(0.2));
        let moved = now
            .iter()
            .zip(&later)
            .filter(|(a, b)| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs() > 0.5)
            .count();
        assert!(
            moved > now.len() / 3,
            "its wheel and all on it roll: {moved} of {}",
            now.len()
        );
    }

    #[test]
    fn each_guns_flash_shot_and_hit_on_the_disc_has_something_to_show() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let shows = |name: &str| {
            let shape = original.shapes.get(name).expect(name);
            let shows = |part: &Part| !part.faces.is_empty() || !part.veils.is_empty();
            shape.parts.iter().any(shows)
        };
        for name in GUN_LOOKS
            .iter()
            .flat_map(|look| [look.muzzle, look.bullet])
            .flatten()
        {
            assert!(shows(name), "{name}");
        }
        // Most hits are only boxes marking where their sparks fly, which show nothing.
        assert!(!shows(MG_HIT.unwrap()) && !shows(SHELL_HIT.unwrap()));
        assert!(shows("Explosion\\inkvinesplat.xbf"));
        // A rocket's flame glows behind it.
        let missile = &original.shapes[MISSILE.unwrap()];
        assert!(
            missile
                .parts
                .iter()
                .any(|part| part.veils.iter().any(|veil| veil.shows == Shows::Glowing))
        );
    }

    #[test]
    fn the_disc_has_every_houses_large_windtrap_and_smelter() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        for role in [Role::LaWindtrap, Role::Smelter] {
            for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
                let mut building = Unit::for_test(1000.0, 1000.0, UnitKind::Building);
                (building.role, building.house) = (role, house);
                let shape = shape_of(&building);
                assert!(shape.is_some(), "{house:?} {role:?}");
                // Its panels or its lava shine of themselves, unshaded.
                let unlit = shape
                    .unwrap()
                    .parts
                    .iter()
                    .flat_map(|part| &part.veils)
                    .filter(|veil| veil.shows == Shows::Unlit)
                    .count();
                assert!(unlit > 0, "{house:?} {role:?}");
            }
        }
    }

    #[test]
    fn a_buildings_solid_squares_on_the_disc_lie_under_its_model_not_its_mirror() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        use crate::units::Facing;
        // The Harkonnen palace's open squares lie all to one side, as no other's do so far.
        let (role, house) = (Role::Palace(Faction::Harkonnen), Faction::Harkonnen);
        for facing in [Facing::LeftBottom, Facing::RightTop, Facing::RightBottom] {
            let mut building = Unit::for_test(1000.0, 1000.0, UnitKind::Building);
            (building.role, building.house, building.facing) = (role, house, facing);
            let shape = shape_of(&building).unwrap();
            let plot = building.plot().unwrap();
            let (body, _) = places(shape, &building);
            // How high the model stands over each of its squares.
            let mut height = vec![0.0_f32; (plot.cols * plot.rows) as usize];
            for (part, world) in shape.parts.iter().zip(&pose(shape, 0.0, 0.0, 0)) {
                for face in &part.faces {
                    let corners = face.points.map(|p| body.point(to_place(point(world, p))));
                    for (a, b) in (0..=8).flat_map(|a| (0..=8 - a).map(move |b| (a, b))) {
                        let (a, b) = (a as f32 / 8.0, b as f32 / 8.0);
                        let [x, y, z]: [f32; 3] = std::array::from_fn(|i| {
                            corners[0][i] * (1.0 - a - b) + corners[1][i] * a + corners[2][i] * b
                        });
                        let (u, v) = crate::battlefield::world_to_grid(x, z);
                        let (u, v) = (u.floor() as i32 - plot.u, v.floor() as i32 - plot.v);
                        if (0..plot.cols).contains(&u) && (0..plot.rows).contains(&v) {
                            let cell = &mut height[(v * plot.cols + u) as usize];
                            *cell = cell.max(y - building.y);
                        }
                    }
                }
            }
            let solid: Vec<_> = building.blocking_squares().collect();
            // The squares mirrored across the building's front, as they would lie with
            // its rows read the other way about.
            let (middle_u, middle_v) = (2 * plot.u + plot.cols - 1, 2 * plot.v + plot.rows - 1);
            let mirrored: Vec<_> = solid
                .iter()
                .map(|&(u, v)| match facing {
                    Facing::LeftBottom | Facing::RightTop => (middle_u - u, v),
                    _ => (u, middle_v - v),
                })
                .collect();
            let misses = |squares: &[(i32, i32)]| {
                plot.cells()
                    .filter(|&(u, v)| {
                        let high = height[((v - plot.v) * plot.cols + u - plot.u) as usize] > 30.0;
                        high != squares.contains(&(u, v))
                    })
                    .count()
            };
            assert!(
                misses(&solid) < misses(&mirrored),
                "{role:?} {facing:?}: {} against {}",
                misses(&solid),
                misses(&mirrored)
            );
        }
    }

    #[test]
    fn a_refinerys_side_pads_slide_out_onto_where_its_harvesters_dock_only_once_upgraded() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        use crate::units::Facing;
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            for facing in [Facing::LeftBottom, Facing::RightTop, Facing::RightBottom] {
                let mut refinery = Unit::for_test(1000.0, 1000.0, UnitKind::Building);
                refinery.role = Role::Refinery;
                refinery.house = house;
                refinery.facing = facing;
                let shape = shape_of(&refinery).unwrap();
                // The middle of each sliding pad on the ground, by its number.
                let pads = |refinery: &Unit| {
                    let (body, _) = places(shape, refinery);
                    let worlds = pose_by(shape, 0.0, 0.0, |part| {
                        part.pad.map_or(0, |pad| pad_frame(shape, refinery, pad))
                    });
                    let mut middles = [(0.0, 0.0); 2];
                    for (part, world) in shape.parts.iter().zip(&worlds) {
                        let Some(pad) = part.pad else { continue };
                        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
                        for &p in part.faces.iter().flat_map(|f| &f.points) {
                            let [x, _, z] = body.point(to_place(point(world, p)));
                            low = [low[0].min(x), low[1].min(z)];
                            high = [high[0].max(x), high[1].max(z)];
                        }
                        middles[usize::from(pad) - 1] =
                            ((low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0);
                    }
                    middles
                };
                // Each pad's middle, slid out: a harvester stands on it, further out amid its
                // lights.
                let docks: [(f32, f32); 3] = std::array::from_fn(|pad| {
                    let (x, z) = refinery
                        .facing
                        .turned(crate::units::refinery_pad(house, pad).0);
                    (refinery.x + x, refinery.z + z)
                });
                let near = |(x, z): (f32, f32), (dx, dz): (f32, f32)| (x - dx).hypot(z - dz) < 3.0;
                let tucked = pads(&refinery);
                assert!(
                    !near(tucked[0], docks[2]) && !near(tucked[1], docks[0]),
                    "{house:?} {facing:?}: tucked in before any upgrade"
                );
                refinery.upgrades = 1;
                refinery.popped = 0.5;
                let sliding = pads(&refinery);
                assert!(!near(sliding[0], docks[2]) && sliding[0] != tucked[0]);
                refinery.popped = 1.0;
                let first = pads(&refinery);
                assert!(
                    near(first[0], docks[2]) && first[1] == tucked[1],
                    "{house:?} {facing:?}: the first out on its right, {first:?} {docks:?}"
                );
                refinery.upgrades = 2;
                let both = pads(&refinery);
                assert!(
                    near(both[0], docks[2]) && near(both[1], docks[0]),
                    "{house:?} {facing:?}: and the second on its left"
                );
            }
        }
    }

    #[test]
    fn a_searchlight_on_the_disc_lights_the_ground_where_its_beam_sweeps() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let mut light = Unit::for_test(1000.0, 1000.0, UnitKind::Building);
        light.role = Role::Prop(Prop::Spotlight);
        let (first, later) = (
            searchlight_spots(&light, 0.0),
            searchlight_spots(&light, 2.0),
        );
        assert_eq!((first.len(), later.len()), (1, 1));
        let ([x, y, z], spread) = first[0];
        assert!(
            (x - light.x).hypot(z - light.z) > 100.0,
            "out where it points"
        );
        assert!(y < 20.0, "on the ground");
        assert!(spread > 100.0, "as wide as its beam's end: {spread}");
        assert!(
            (later[0].0[0] - x).hypot(later[0].0[2] - z) > 30.0,
            "sweeping"
        );
        // It sweeps on evenly, never leaping, between frames as well as at them.
        let steps = (0..200).map(|i| searchlight_spots(&light, i as f32 * 0.01)[0].0);
        let steps: Vec<[f32; 3]> = steps.collect();
        for pair in steps.windows(2) {
            let step = (pair[1][0] - pair[0][0]).hypot(pair[1][2] - pair[0][2]);
            assert!(step < 2.0, "a step of {step}");
        }
        let mut windtrap = Unit::for_test(1000.0, 1000.0, UnitKind::Building);
        windtrap.role = Role::Windtrap;
        assert!(
            searchlight_spots(&windtrap, 0.0).is_empty(),
            "lights only itself"
        );
    }

    /// The disc's models, once read, if the disc is there.
    fn read_original() -> Option<&'static Original> {
        let original = read_shapes(Path::new("/Volumes/EMPEROR1"))?;
        let _ = ORIGINAL.set(original);
        ORIGINAL.get()
    }

    #[test]
    fn a_buildings_flares_are_added_by_their_alpha_while_sand_and_debris_are_seen_through() {
        let Some(original) = read_original() else {
            return;
        };
        let given_off = |model: &str| -> Vec<&Particles> {
            original.shapes[model]
                .emissions
                .iter()
                .map(|emission| &original.particles[emission.system as usize])
                .collect()
        };
        let factory = given_off("Buildings\\or_factory_H0.XBF");
        let flares: Vec<_> = factory
            .iter()
            .filter(|particles| particles.system.picture == "@!%Engine")
            .collect();
        assert!(!flares.is_empty());
        assert!(
            flares
                .iter()
                .all(|particles| particles.blend == Blend::Glowing)
        );
        // The sand a Mongoose's steps throw up is no building's, and is seen through by the
        // alpha GAME.EXE makes it.
        let mongoose = given_off("Units\\AT_mongoose_H0.xbf");
        let sand: Vec<_> = mongoose
            .iter()
            .filter(|particles| particles.system.picture == "!%09@sand")
            .collect();
        assert!(!sand.is_empty());
        assert!(
            sand.iter()
                .all(|particles| particles.blend == Blend::SeenThrough)
        );
        // A debris picture marked `%` with an alpha of its own is still seen through by it.
        assert!(
            original
                .particles
                .iter()
                .filter(|particles| particles.system.picture == "!@%DebrisBru")
                .all(|particles| particles.blend == Blend::SeenThrough)
        );
    }

    #[test]
    fn a_seen_through_particles_picture_with_no_alpha_shows_by_the_one_game_exe_makes_it() {
        let Some(original) = read_original() else {
            return;
        };
        // `!@sm5.tga` is a grey puff on black, with no alpha of its own.
        let smoke = original
            .particles
            .iter()
            .find(|particles| particles.system.picture == "!@sm")
            .unwrap();
        assert_eq!(smoke.blend, Blend::SeenThrough);
        let side = PICTURE_SIDE * PICTURE_SIDE * 4;
        let picture = &original.pictures[smoke.layers[5] * side..][..side];
        let pixel = |x: usize, y: usize| &picture[(y * PICTURE_SIDE + x) * 4..][..4];
        // None of its black corner shows, and of the rest a quarter of its brightest.
        assert_eq!(pixel(0, 0)[3], 0);
        let middle = pixel(PICTURE_SIDE / 2, PICTURE_SIDE / 2);
        let brightest = middle[..3].iter().max().unwrap();
        assert!(
            middle[3] > 0 && middle[3].abs_diff(brightest >> 2) <= 2,
            "{middle:?}"
        );
    }

    #[test]
    fn the_pictures_with_any_maps_ground_fit_the_most_layers_metal_takes() {
        /// The most pictures Metal takes in one array of them.
        const METAL_LAYERS_AT_MOST: usize = 2048;
        let Some(original) = read_original() else {
            return;
        };
        let side = PICTURE_SIDE * PICTURE_SIDE * 4;
        for map in 0..crate::maps::list().len() {
            let ground = land(map).map_or(0, |land| land.pictures.len() / side);
            let layers = original.layers + ground;
            assert!(layers <= METAL_LAYERS_AT_MOST, "map {map}: {layers}");
        }
    }

    /// The names of the systems a model starts and stops going on over these postures, one
    /// after another as the battle would look at them, each with the part it is on.
    fn cues_over<'a>(postures: impl IntoIterator<Item = Posing<'a>>) -> Vec<(bool, String, u32)> {
        let original = ORIGINAL.get().unwrap();
        let mut last = None;
        let mut heard = Vec::new();
        for posing in postures {
            let (cues, frame) = particle_cues(posing, last);
            last = frame;
            heard.extend(cues.into_iter().map(|cue| {
                let system = &original.particles[cue.system as usize].system;
                (cue.starts, system.name.clone(), cue.part)
            }));
        }
        heard
    }

    #[test]
    fn the_atreides_factorys_and_a_starports_lights_flash_as_their_particle_systems_have_them() {
        if read_original().is_none() {
            return;
        }
        let mut factory = Unit::for_test(1000.0, 1000.0, UnitKind::Building);
        (factory.role, factory.house) = (Role::Factory, Faction::Atreides);
        let mut starport = factory;
        starport.role = Role::Starport;
        for unit in [factory, starport] {
            let shape = shape_of(&unit).unwrap();
            // Its lights are given off by its particle systems, on its marks of them, and
            // show no glint of ours there.
            let lit: Vec<u32> = cues_over((0..800).map(|n| Posing::Unit(&unit, n as f32 * 0.04)))
                .into_iter()
                .filter(|(starts, _, _)| *starts)
                .map(|(_, _, part)| part)
                .collect();
            assert!(!lit.is_empty(), "{:?}", unit.role);
            for &part in &lit {
                assert!(shape.parts[part as usize].faces.is_empty(), "a mark");
                let system = shape
                    .emissions
                    .iter()
                    .find(|e| e.part == part)
                    .unwrap()
                    .system;
                let ((x, _, z), _) =
                    particle_nozzle(Posing::Unit(&unit, 0.0), system, part).expect("on its model");
                assert!((x - unit.x).hypot(z - unit.z) < 200.0, "on it");
            }
            let marks = shape.parts.iter().filter(|part| part.glint.is_some());
            assert!(
                marks
                    .into_iter()
                    .all(|part| part.faces.is_empty() && part.veils.is_empty())
            );
            for time in [0.0, 5.0, 20.0] {
                let glints = glints(&unit, time);
                assert!(glints.len() < shape.parts.iter().filter(|p| p.glint.is_some()).count());
            }
        }
        let mut windtrap = factory;
        windtrap.role = Role::Windtrap;
        let shape = shape_of(&windtrap).unwrap();
        assert!(
            shape
                .parts
                .iter()
                .any(|part| part.veils.iter().any(|veil| veil.shows != Shows::Glowing))
        );
    }

    #[test]
    fn a_starports_landing_lights_flash_with_the_red_flash_of_its_model_every_21_updates() {
        let Some(original) = read_original() else {
            return;
        };
        let mut starport = Unit::for_test(1000.0, 1000.0, UnitKind::Building);
        (starport.role, starport.house) = (Role::Starport, Faction::Atreides);
        let shape = shape_of(&starport).unwrap();
        let flashes: Vec<&Particles> = shape
            .emissions
            .iter()
            .filter(|e| e.starts)
            .map(|e| &original.particles[e.system as usize])
            .filter(|p| p.system.picture == "!%RFlash" && p.system.every == 20)
            .collect();
        let flash = flashes.first().expect("the starport's flash");
        assert_eq!(flash.layers.len(), 5, "five pictures, !%RFlash0 to 4");
        assert_eq!(flash.blend, Blend::Added, "not marked @");
        let landing = flashes.len();
        assert!(landing >= 4, "its landing and centre lights");
    }

    #[test]
    fn a_sonic_wave_grows_from_its_first_frame_and_gives_off_its_models_flashes_and_sand() {
        let Some(original) = read_original() else {
            return;
        };
        for (role, kind) in [
            (Role::AtSonicTank, UnitKind::Vehicle),
            (Role::FrAdvFremen, UnitKind::Infantry),
        ] {
            let mut shooter = Unit::for_test(1000.0, 1000.0, kind);
            (shooter.role, shooter.weapon, shooter.id) = (role, WeaponKind::Sonic, 1);
            let mut enemy = Unit::for_test(1100.0, 1000.0, UnitKind::Vehicle);
            (enemy.owner, enemy.id) = (1, 2);
            enemy.weapon = WeaponKind::Unarmed;
            let mut units = vec![shooter, enemy];
            let mut combat = crate::weapons::Combat::default();
            let teams = crate::units::Relations::of_teams(&[0, 1]);
            for _ in 0..100 {
                combat.advance(&mut units, &teams, &Terrain::open(), 0.01);
                if !combat.missiles.is_empty() {
                    break;
                }
            }
            let wave = combat.missiles.first().expect("a wave on its way");
            let shape = shot_shape(wave.gun()).expect("lsonic");
            assert_eq!(shot_frame(shape, wave.flown()), 0, "{role:?}");
            let (cues, _) = particle_cues(Posing::Shot(wave), None);
            let given_off: Vec<&str> = cues
                .iter()
                .filter(|cue| cue.starts)
                .map(|cue| &*original.particles[cue.system as usize].system.picture)
                .collect();
            assert!(given_off.contains(&"!%FFlash"), "{given_off:?}");
            assert!(given_off.contains(&"!%09@sand"), "{given_off:?}");
            for cue in &cues {
                let ((x, _, z), _) = particle_nozzle(Posing::Shot(wave), cue.system, cue.part)
                    .expect("on its model");
                let (wx, _, wz) = wave.position;
                assert!((x - wx).hypot(z - wz) < 40.0, "on the wave");
            }
        }
    }

    #[test]
    fn a_flamer_run_over_or_blown_up_gives_off_the_flash_its_death_starts() {
        let Some(original) = read_original() else {
            return;
        };
        let mut flamer = Unit::for_test(1000.0, 1000.0, UnitKind::Infantry);
        flamer.role = Role::HkFlamer;
        for wound in [Wound::RunOver, Wound::BlownUp, Wound::Shot] {
            let bodies: Vec<Body> = (1..40)
                .map(|n| Body {
                    unit: flamer,
                    wound,
                    second: false,
                    age: n as f32 * 0.04,
                })
                .collect();
            let cues = cues_over(bodies.iter().map(Posing::Body));
            // Its `#flash`, the sixteen pictures of `!cexp`, ninety across, for a moment.
            let flash = |starts: bool| {
                cues.iter()
                    .any(|(s, name, _)| *s == starts && name == "73D83BE0#322")
            };
            assert!(flash(true) && flash(false), "{wound:?}: {cues:?}");
            let shape = shape_of(&flamer).unwrap();
            let part = cues[0].2;
            let system = shape
                .emissions
                .iter()
                .find(|e| e.part == part)
                .unwrap()
                .system;
            let flash = &original.particles[system as usize];
            assert_eq!((flash.system.size, flash.layers.len()), (90.0, 16));
            let ((x, _, z), _) = particle_nozzle(Posing::Body(&bodies[4]), system, part).unwrap();
            assert!((x - 1000.0).hypot(z - 1000.0) < 30.0, "where it fell");
        }
    }

    #[test]
    fn flame_infantry_flame_tanks_and_chemical_troopers_fire_with_their_models_particles() {
        if read_original().is_none() {
            return;
        }
        for (role, kind, fire) in [
            (Role::HkFlamer, UnitKind::Infantry, "73D83BE0#320"),
            (Role::HkFlame, UnitKind::Vehicle, "724036C0#301"),
            (Role::OrChemical, UnitKind::Infantry, "8C9ABC20#456"),
        ] {
            let mut unit = Unit::for_test(1000.0, 1000.0, kind);
            unit.role = role;
            unit.heading = 0.0;
            // Firing again every second and a half, as long as it sprays.
            let units: Vec<Unit> = (0..120)
                .map(|n| {
                    let mut firing = unit;
                    firing.revealed = REVEAL_SECONDS - (n % 40) as f32 * 0.04;
                    firing
                })
                .collect();
            let postures = units.iter().enumerate();
            let cues = cues_over(postures.map(|(n, unit)| Posing::Unit(unit, n as f32 * 0.04)));
            let fired = |starts: bool| {
                cues.iter()
                    .filter(|(s, name, _)| *s == starts && name == fire)
                    .count()
            };
            assert!(fired(true) >= 3 && fired(false) >= 3, "{role:?}: {cues:?}");
            // Out of the end of its gun, ahead.
            let shape = shape_of(&unit).unwrap();
            let gun = shape
                .emissions
                .iter()
                .find(|e| e.starts && shape.parts[e.part as usize].muzzle == Some(0))
                .unwrap();
            let mut firing = unit;
            firing.revealed = REVEAL_SECONDS - 0.4;
            let (at, way) =
                particle_nozzle(Posing::Unit(&firing, 0.0), gun.system, gun.part).unwrap();
            assert!(way.0 > 0.9, "{role:?} ahead: {way:?}");
            assert!(at.0 > 1000.0, "{role:?} in front: {at:?}");
        }
    }

    #[test]
    fn a_flying_carryall_gives_off_its_engines_particles() {
        if read_original().is_none() {
            return;
        }
        let mut carryall = Unit::for_test(1000.0, 1000.0, UnitKind::Aircraft);
        carryall.role = Role::Carryall;
        carryall.altitude = 181.0;
        let cues = cues_over((0..20).map(|n| Posing::Unit(&carryall, n as f32 * 0.04)));
        let shape = shape_of(&carryall).unwrap();
        let engines: Vec<&str> = cues
            .iter()
            .filter(|(starts, name, _)| *starts && name == "6A948F70#118")
            .map(|&(_, _, part)| shape_part_name(shape, part))
            .collect();
        assert!(
            engines.contains(&"enginel") && engines.contains(&"enginer"),
            "{cues:?}"
        );
    }

    /// The name of a part of a shape as the disc has it, in small letters.
    fn shape_part_name(shape: &Shape, part: u32) -> &'static str {
        let model = xbf::parse(
            &ORIGINAL
                .get()
                .unwrap()
                .archive
                .read("Units\\G_Carryall_H0.XbF")
                .unwrap(),
        )
        .unwrap();
        fn names(objects: &[Object], into: &mut Vec<String>) {
            for object in objects {
                into.push(object.name.to_lowercase());
                names(&object.children, into);
            }
        }
        let mut all = Vec::new();
        names(&model.objects, &mut all);
        assert_eq!(all.len(), shape.parts.len());
        all[part as usize].clone().leak()
    }

    #[test]
    fn a_flamers_fire_turns_from_its_first_picture_and_darkens_after_five_updates() {
        let Some(original) = read_original() else {
            return;
        };
        let number = original
            .particles
            .iter()
            .position(|particles| particles.system.name == "73D83BE0#321")
            .unwrap() as u32;
        let mote = |moves| Mote::for_test(number, moves);
        assert!(mote_look(&mote(0)).is_none(), "not yet moved");
        let first = mote_look(&mote(1)).unwrap();
        let fire = &original.particles[number as usize];
        assert_eq!(first.layer, fire.layers[0]);
        assert_eq!(first.color, [1.0, 152.0 / 255.0, 136.0 / 255.0]);
        assert_eq!(first.half, 11.0);
        assert_eq!(first.level, ADDED);
        // Its twelve pictures, each three updates; and fifteen out of 255 off each color an
        // update from its sixth on.
        assert_eq!(mote_look(&mote(4)).unwrap().layer, fire.layers[1]);
        assert_eq!(mote_look(&mote(5)).unwrap().color, first.color);
        let darker = mote_look(&mote(7)).unwrap();
        assert_eq!(darker.color, [225.0 / 255.0, 122.0 / 255.0, 106.0 / 255.0]);
    }

    #[test]
    fn a_mongooses_searchlight_on_the_disc_lights_the_ground_ahead_of_it() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let mut mongoose = Unit::for_test(1000.0, 1000.0, UnitKind::Vehicle);
        mongoose.role = Role::AtMongoose;
        for heading in [0.0, FRAC_PI_2] {
            mongoose.heading = heading;
            let spots = searchlight_spots(&mongoose, 0.0);
            assert_eq!(spots.len(), 1);
            let ([x, _, z], _) = spots[0];
            let way = (z - mongoose.z).atan2(x - mongoose.x);
            assert!(
                crate::units::turn_between(way, heading).abs() < 0.6,
                "ahead: {way}"
            );
            assert!((x - mongoose.x).hypot(z - mongoose.z) > 30.0, "out from it");
        }
    }

    #[test]
    fn the_discs_pointer_hangs_right_of_and_below_its_tip_as_on_the_screen() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let mut vertices = Vec::new();
        assert!(draw_cursor(
            &mut vertices,
            CursorLook::Arrow,
            (0.0, 0.0),
            10.0,
            0.0
        ));
        let mean =
            |at: fn(&Vertex) -> f32| vertices.iter().map(at).sum::<f32>() / vertices.len() as f32;
        let (x, y) = (mean(|v| v.x), mean(|v| v.y));
        assert!(x > 0.0 && y > 0.0, "it lies at ({x}, {y}) from its tip");
    }

    #[test]
    fn the_tabs_symbols_turn_in_their_tabs_without_wandering_off() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        for symbol in [Symbol::Infantry, Symbol::Vehicles, Symbol::Buildings] {
            for time in [0.0, 0.5, 1.0, 1.9, 2.5, 3.9] {
                let mut vertices = Vec::new();
                let at = (500.0, 400.0);
                assert!(draw_turning_symbol(
                    &mut vertices,
                    symbol,
                    at,
                    60.0,
                    1.0,
                    Some(time)
                ));
                let mean = |of: fn(&Vertex) -> f32| {
                    vertices.iter().map(of).sum::<f32>() / vertices.len() as f32
                };
                let (x, y) = (mean(|v| v.x), mean(|v| v.y));
                assert!(
                    (x - at.0).abs() < 20.0 && (y - at.1).abs() < 20.0,
                    "{symbol:?} at {time}: ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn every_explosion_the_rules_name_is_a_model_on_the_disc_that_plays_out_in_time() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        for (explosion, name) in EXPLOSIONS {
            let shape = original.shapes.get(name).expect(name);
            let ranges = &shape.sequences.first().expect(name).ranges;
            let frames: usize = ranges.iter().copied().map(length).sum();
            assert!(frames > 1, "{explosion:?}");
            let seconds = frames as f32 / FRAMES_PER_SECOND;
            assert!(
                seconds <= crate::weapons::BURST_SECONDS,
                "{explosion:?}: {seconds}"
            );
        }
    }

    #[test]
    fn the_discs_hourglass_turns_over_smoothly_never_snapping_from_frame_to_frame() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let reach = |time: f32| {
            let mut vertices = Vec::new();
            assert!(draw_cursor(
                &mut vertices,
                CursorLook::Wait,
                (0.0, 0.0),
                1.0,
                time
            ));
            let ys = vertices.iter().map(|v| v.y);
            let low = ys.clone().fold(f32::MAX, f32::min);
            (low, ys.fold(f32::MIN, f32::max))
        };
        // Its 101 frames at 25 a second, one at a time.
        let steps: Vec<(f32, f32)> = (0..=101).map(|n| reach(n as f32 / 25.0)).collect();
        for pair in steps.windows(2) {
            let ((low, high), (next_low, next_high)) = (pair[0], pair[1]);
            assert!(
                (next_low - low).abs() < 2.0 && (next_high - high).abs() < 2.0,
                "a snap: {pair:?}"
            );
        }
    }

    #[test]
    fn the_discs_hourglass_turns_over_where_the_pointer_is() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        let drawn = |time: f32| {
            let mut vertices = Vec::new();
            assert!(draw_cursor(
                &mut vertices,
                CursorLook::Wait,
                (500.0, 400.0),
                3.0,
                time
            ));
            vertices
        };
        // It stands one way up for its first 40 frames, and the other from then on to 90.
        let (first, later) = (drawn(0.0), drawn(2.0));
        assert!(!first.is_empty());
        for v in &first {
            assert!(
                (v.x - 500.0).hypot(v.y - 400.0) < 3.0 * 20.0,
                "about the pointer"
            );
        }
        // Its egg's bigger end is above the pointer one way up, and below it the other.
        let reach = |vertices: &[Vertex]| {
            let above = vertices.iter().map(|v| 400.0 - v.y).fold(0.0, f32::max);
            let below = vertices.iter().map(|v| v.y - 400.0).fold(0.0, f32::max);
            above - below
        };
        let (one, other) = (reach(&first), reach(&later));
        assert!((one - other).abs() > 1.0, "it turns over: {one} {other}");
    }

    #[test]
    fn the_discs_lettering_has_every_letter_of_its_list() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(listed) = Interface::open(disc).and_then(|i| i.read(FONT_LIST)) else {
            return;
        };
        let index = archive::from_cabinet(&disc.join(CABINET), INDEX).unwrap();
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        let image = xbf::tga(&archive.read(&format!("{TEXTURES}{FONT_PICTURE}")).unwrap()).unwrap();
        let (mut pictures, mut layers) = (Vec::new(), 0);
        let lettering = lettering::read(&image, &listed, &mut pictures, &mut layers).unwrap();
        for ch in ['A', 'g', '!', '0', '\u{df}', '\u{a9}'] {
            assert!(lettering.letter(ch).is_some(), "{ch}");
        }
        assert!(lettering.capital > 10.0);
        let g = lettering.letter('g').unwrap();
        assert!(g.below > 0.0, "a g reaches below the line");
        assert_eq!(pictures.len(), layers * PICTURE_SIDE * PICTURE_SIDE * 4);
    }

    #[test]
    fn no_wormsign_on_the_disc_reaches_past_a_few_squares() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(original) = read_shapes(disc) else {
            return;
        };
        let _ = ORIGINAL.set(original);
        for sign in 0..WORMSIGNS.len() {
            // The longest, the big worm's, plays 101 frames.
            for frame in 0..101 {
                let mut canvas = Canvas::default();
                let age = frame as f32 / FRAMES_PER_SECOND;
                let at = (1000.0, 1000.0);
                draw_wormsign(&mut canvas, &Wormsign { sign, at, age }, 0.0);
                let far = canvas
                    .decals
                    .iter()
                    .chain(&canvas.objects)
                    .map(|v| (v.x - at.0).abs().max((v.z - at.1).abs()))
                    .fold(0.0, f32::max);
                assert!(
                    far < 12.0 * CELL_SIDE,
                    "sign {sign} at frame {frame}: {far}"
                );
            }
        }
    }

    #[test]
    fn every_menu_screens_scene_is_on_the_disc_and_a_briefing_shows_only_its_houses_glows() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let Some(index) = archive::from_cabinet(&disc.join(CABINET), INDEX) else {
            return;
        };
        let archive = Archive::open(&index, &disc.join(DATA)).unwrap();
        let (mut pictures, mut layers, mut given) = (Vec::new(), 0, frontend::Given::default());
        let scenes: Vec<_> = MENU_SCENES
            .iter()
            .map(|&(menu, name, left_out, _)| {
                let model = Interface::open(disc).unwrap().read(name).unwrap();
                let scene = frontend::read_without(
                    &model,
                    left_out,
                    &archive,
                    &mut pictures,
                    &mut layers,
                    &mut given,
                );
                assert!(scene.is_some(), "{menu:?}");
                scene
            })
            .collect();
        let briefing = |house| {
            let found = MENU_SCENES
                .iter()
                .position(|&(of, ..)| of == MenuScene::Briefing(house));
            &scenes[found.unwrap()]
        };
        assert_ne!(briefing(Faction::Atreides), briefing(Faction::Harkonnen));
        assert_ne!(briefing(Faction::Harkonnen), briefing(Faction::Ordos));
        // The progress popup, laid flat, opens out across from its middle to black out the
        // whole screen, its insides with it, and shuts again.
        let found = MENU_SCENES
            .iter()
            .position(|&(of, ..)| of == MenuScene::Progress);
        let progress = scenes[found.unwrap()].as_ref().unwrap();
        let across = |frame: usize| {
            let mut vertices = Vec::new();
            progress.draw_frame(&mut vertices, (1024.0, 768.0), frame);
            let (low, high) = vertices
                .iter()
                .fold((f32::MAX, f32::MIN), |(low, high), v| {
                    (low.min(v.x), high.max(v.x))
                });
            (low, high)
        };
        let shut = across(0);
        assert!(
            shut.1 - shut.0 < 1.0 && (shut.0 - 512.0).abs() < 1.0,
            "{shut:?}"
        );
        let half = across(3);
        assert!(half.0 > 0.0 && half.1 < 1024.0, "{half:?}");
        for frame in [7, 60] {
            let open = across(frame);
            assert!(open.0 < 0.0 && open.1 > 1024.0, "{frame}: {open:?}");
        }
        assert_eq!(across(117), shut);
    }
}
#[cfg(test)]
mod scratch_measure {
    use super::*;
    fn walk(
        o: &xbf::Object,
        above: [[f32; 4]; 4],
        out: &mut Vec<(String, [f32; 4])>,
        depth: usize,
    ) {
        let fix = |t: &[[f32; 4]; 4]| {
            let mut f = *t;
            for (r, l) in f.iter_mut().enumerate() {
                l[3] = if r == 3 { 1.0 } else { 0.0 };
            }
            f
        };
        let world = times(&fix(&o.transform), &above);
        let placed = match &o.animation {
            Some(a) if a.frames.len() > 1 => times(
                &fix(a
                    .at(std::env::var("F")
                        .ok()
                        .and_then(|f| f.parse().ok())
                        .unwrap_or(a.frames.len() - 1))
                    .unwrap()),
                &above,
            ),
            _ => world,
        };
        let scale = 768.0 / 2.0 / (300.0 / 525.0);
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for v in &o.vertices {
            let [x, y, z] = point(&placed, v.position);
            let (sx, sy) = (x / z * scale / 768.0, 0.5 - y / z * scale / 768.0);
            b = [b[0].min(sx), b[1].min(sy), b[2].max(sx), b[3].max(sy)];
        }
        if !o.vertices.is_empty() {
            out.push((format!("{}{}", " ".repeat(depth), o.name), b));
        }
        for c in &o.children {
            walk(c, placed, out, depth + 1);
        }
    }
    #[test]
    fn measure() {
        let disc = Path::new("/Volumes/EMPEROR1");
        let file = std::env::var("SCENE").unwrap_or("LOADSAVE".into());
        let model = xbf::parse(
            &Interface::open(disc)
                .unwrap()
                .read(&format!("FRONTEND\\{file}.XBF"))
                .unwrap(),
        )
        .unwrap();
        eprintln!(
            "sequences {:?}",
            model
                .sequences
                .iter()
                .map(|s| (&s.name, &s.ranges))
                .collect::<Vec<_>>()
        );
        fn anims(o: &xbf::Object) {
            if let Some(a) = &o.animation
                && a.frames.len() > 1
                && !o.name.contains("star")
            {
                let sc = |m: &[[f32; 4]; 4]| {
                    (m[0][0].powi(2) + m[0][1].powi(2) + m[0][2].powi(2)).sqrt()
                };
                let s: Vec<String> = (0..a.frames.len())
                    .step_by(1)
                    .map(|f| format!("{:.1}", sc(a.at(f).unwrap())))
                    .collect();
                eprintln!(
                    "ANIM {} frames={} scale/10f={}",
                    o.name,
                    a.frames.len(),
                    s.join(" ")
                );
            }
            for c in &o.children {
                anims(c);
            }
        }
        for o in &model.objects {
            anims(o);
        }
        let mut out = Vec::new();
        for o in &model.objects {
            walk(o, IDENTITY, &mut out, 0);
        }
        for (n, b) in out {
            if !n.contains("star") {
                eprintln!(
                    "{n:24} [{:.3}, {:.3}, {:.3}, {:.3}]",
                    b[0], b[1], b[2], b[3]
                );
            }
        }
    }
}
