//! The original's mission scripts, its `.tok` files, run a line a statement once `crate::tok`
//! has read them. `docs/tok-format.md` describes them.

use crate::tok::{NAMES, Token};
use crate::units::Stance;

/// The functions and keywords a script is run with, by their numbers, each named as the
/// original's table names it (`docs/tok-format.md` lists them all, with where GAME.EXE carries
/// each out). What we take one to do, where its name does not say it, is with it.
const MODEL_TICK: u16 = 0;
/// A whole number from 0 to one less than the number given.
const RANDOM: u16 = 1;
/// Whether the game is the co-op campaign, which it never is here: the start scripts give the
/// second player of one a gift of units only then.
const MULTIPLAYER: u16 = 2;
const GET_UNUSED_BASE_POINT: u16 = 3;
const GET_SIDE_BASE_POINT: u16 = 4;
const GET_SCRIPT_POINT: u16 = 5;
/// The map's entrance nearest a side's base, and the one farthest from that.
const GET_ENTRANCE_POINT: u16 = 6;
const GET_EXIT_POINT: u16 = 7;
/// Where reinforcements come in: given to the player's mostly.
const GET_NEUTRAL_ENTRANCE_POINT: u16 = 8;
/// The map's entrance of a number, the first for one it has not; the one nearest a place,
/// and the one farthest from it.
const GET_ENTRANCE_POINT_BY_INDEX: u16 = 9;
const GET_ENTRANCE_NEAR_TO_POS: u16 = 10;
const GET_ENTRANCE_FAR_FROM_POS: u16 = 11;
/// Where a side's units arrive, its base.
const GET_SIDE_POSITION: u16 = 12;
const GET_OBJECT_POSITION: u16 = 13;
const GET_PLAYER_SIDE: u16 = 14;
/// The co-op campaign's other human player's side; outside one, the player's.
const GET_SECOND_PLAYER_SIDE: u16 = 15;
/// The first computer side: taken as a side that is neither the player's nor one the script
/// makes, what the scripts make friends and enemies of the others with, as if the world at
/// large.
const GET_ENEMY_SIDE: u16 = 16;
/// Whose a thing is: the player's, or the script's side it was put down for.
const GET_OBJECT_SIDE: u16 = 17;
const CREATE_SIDE: u16 = 18;
/// A side's money; its spice is the same figure.
const GET_SIDE_CASH: u16 = 19;
const GET_SIDE_SPICE: u16 = 20;
const NEW_OBJECT: u16 = 21;
/// Whether a thing still stands.
const OBJECT_VALID: u16 = 22;
const OBJECT_DESTROYED: u16 = 23;
/// Whether a side has a unit at a thing: the tutorial's beacons reached.
const OBJECT_NEAR_TO_SIDE: u16 = 24;
/// Whether a thing, or any of a side's things, stands within so many squares of a building of
/// another side that it sees.
const OBJECT_NEAR_TO_SIDE_BASE: u16 = 25;
const SIDE_NEAR_TO_SIDE_BASE: u16 = 33;
/// Whether two things stand near each other: nearer than half the size of each and five
/// squares more.
const OBJECT_NEAR_TO_OBJECT: u16 = 26;
/// Whether a side sees a thing: taken as whether it has hurt it, the outpost of a camp fired
/// on.
const OBJECT_VISIBLE_TO_SIDE: u16 = 27;
/// Whether a side sees any thing of a kind that is another side's.
const OBJECT_TYPE_VISIBLE_TO_SIDE: u16 = 28;
const OBJECT_GET_HEALTH: u16 = 29;
const OBJECT_MAX_HEALTH: u16 = 30;
/// Whether any of a side's things is seen by another side.
const SIDE_VISIBLE_TO_SIDE: u16 = 31;
/// Whether a side's things are near another's: taken as in sight of them.
const SIDE_NEAR_TO_SIDE: u16 = 32;
/// Whether any unit or building of a side stands within so far of a place.
const SIDE_NEAR_TO_POINT: u16 = 34;
const SIDE_UNIT_COUNT: u16 = 35;
const SIDE_BUILDING_COUNT: u16 = 36;
/// How many of a side's things of a kind there are.
const SIDE_OBJECT_COUNT: u16 = 37;
/// Whether a side's units have got where they were sent, or all left the map they were told
/// to leave.
const SIDE_AI_DONE: u16 = 38;
/// Whether something of a side's was delivered, or finished, of any kind or of one, since the
/// script last ran, putting it into the variable given last.
const EVENT_OBJECT_DELIVERED: u16 = 39;
const EVENT_OBJECT_CONSTRUCTED: u16 = 40;
const EVENT_OBJECT_TYPE_CONSTRUCTED: u16 = 41;
/// Whether a thing has hurt anything of a side's since the script last ran.
const EVENT_OBJECT_ATTACKS_SIDE: u16 = 43;
/// Whether a side attacked another this update: taken as whether it has lost any of what the
/// script gave it; the tutorial asks it of the player and its enemy's wave, to tell a wave
/// fought from one only the worm met.
const EVENT_SIDE_ATTACKS_SIDE: u16 = 42;
/// Whether a thing is destroyed, as `OBJECT_DESTROYED`.
const EVENT_OBJECT_DESTROYED: u16 = 44;
/// Plays a line of speech.
const MESSAGE: u16 = 45;
/// Has a carryall fly in a new thing of a kind for a side and put it down at a place; gives
/// the thing.
const CARRYALL_DELIVERY: u16 = 49;
/// Has a side's factory make a unit of a kind, as if ordered.
const BUILD_OBJECT: u16 = 52;
/// Infects a thing, which soon becomes a thing of a kind for a side: a Tleilaxu contaminator
/// or leech.
const OBJECT_INFECT: u16 = 55;
/// A starport's frigate lands at a place and lets out things of the kinds listed for a side.
const DELIVERY: u16 = 50;
/// Puts down a crate at a place holding a unit of a kind, or what `CrateHolds` has.
const NEW_CRATE_UNIT: u16 = 86;
const NEW_CRATE_BOMB: u16 = 87;
const NEW_CRATE_STEALTH: u16 = 88;
const NEW_CRATE_CASH: u16 = 89;
const NEW_CRATE_SHROUD: u16 = 90;
/// Shows the hint that units can be given to the other player among the battle's messages.
const GIFTING_MESSAGE: u16 = 46;
/// Shows the time a script counts down, in seconds, among the battle's messages, until it is
/// taken away: the script sets it again each update.
const TIMER_MESSAGE: u16 = 47;
const TIMER_MESSAGE_REMOVE: u16 = 48;
/// Hands a thing over to a side, as if captured.
const OBJECT_CHANGE_SIDE: u16 = 53;
/// Sets a thing's health, in the original's.
const OBJECT_SET_HEALTH: u16 = 54;
/// Blows a thing up: no health left, and an explosion where it stands.
const OBJECT_DETONATE: u16 = 56;
/// Turns a thing into another kind, for a side: prisoners freed become Fremen.
const OBJECT_CHANGE: u16 = 57;
/// Gives a thing the text it shows under the cursor, by its number among the game's object
/// tips.
const OBJECT_TOOL_TIP: u16 = 58;
/// Makes one side a friend of another, an enemy, or neither: as the battle has only friends
/// and enemies, a side neutral to another is not its enemy, as a friend.
const SIDE_FRIEND_TO: u16 = 59;
const SIDE_ENEMY_TO: u16 = 60;
const SIDE_NEUTRAL_TO: u16 = 61;
/// Gives a side money, on top of what it has.
const ADD_SIDE_CASH: u16 = 62;
/// Hands a side to the computer to run, as an opponent with a base is run. Every `SideAI`
/// order hands its side over first, as the original's do (0x4283f0).
const SIDE_AI_CONTROL: u16 = 63;
/// A side's units go after the player's, or another side's.
const SIDE_AI_AGGRESSIVE: u16 = 64;
const SIDE_AI_AGGRESSIVE_TOWARDS: u16 = 65;
/// Sets the personality of the computer that runs a side, as GAME.EXE's SetAiSideBehaviour
/// (0x428b70) does, or has the side's units fall back to its base.
const SIDE_AI_BEHAVIOUR_AGGRESSIVE: u16 = 66;
const SIDE_AI_BEHAVIOUR_RETREAT: u16 = 67;
const SIDE_AI_BEHAVIOUR_NORMAL: u16 = 68;
const SIDE_AI_BEHAVIOUR_DEFENSIVE: u16 = 77;
/// Whether a side's units, on their way where they were sent, keep going past the enemies
/// they meet or turn on them (0x428b00).
const SIDE_AI_ENCOUNTER_IGNORE: u16 = 69;
const SIDE_AI_ENCOUNTER_ATTACK: u16 = 70;
/// A side's units are sent to a place.
const SIDE_AI_MOVE: u16 = 71;
/// A side's units give up what they were told and stop.
const SIDE_AI_STOP: u16 = 72;
/// A side's units give up what they were told and go after a thing.
const SIDE_AI_ATTACK_OBJECT: u16 = 73;
/// A side's units give up what they were told and stand guard round a thing.
const SIDE_AI_GUARD_OBJECT: u16 = 74;
/// A side's units give up what they were told and go into a building, and are gone.
const SIDE_AI_ENTER_BUILDING: u16 = 76;
/// A side's units give up what they were told and run about where they are.
const SIDE_AI_HEADLESS_CHICKEN: u16 = 78;
/// A side's units give up what they were told and shuffle about where they stand.
const SIDE_AI_SHUFFLE: u16 = 79;
/// A side's units give up what they were told and leave the map, each by the entrance nearest
/// it.
const SIDE_AI_EXIT_MAP: u16 = 75;
/// Worms go after a side's units, as they do unless told otherwise.
const SIDE_ATTRACTS_WORMS: u16 = 80;
/// Worms leave a side's units alone.
const SIDE_REPELS_WORMS: u16 = 81;
/// A worm comes up out of the sand at a place and swallows what stands round it.
const FORCE_WORM_STRIKE: u16 = 82;
/// Whether the mission's objective is met, which GAME.EXE keeps with the mission and picks
/// its debriefing by (0x4f3191, 0x4921b9); the battle goes on, and is won or lost by who is
/// left or by `EndGameWin` and `EndGameLose`, which the scripts call after it to end it.
const MISSION_OUTCOME: u16 = 83;
/// The tutorial is over, and done.
const END_GAME_WIN: u16 = 84;
/// The battle is lost.
const END_GAME_LOSE: u16 = 85;
/// Hands all a side's units over to another side, as the Atreides' Heighliner's Mongooses
/// join the player once found.
const SIDE_CHANGE_SIDE: u16 = 91;
/// Sets the share, in hundredths, of what a side's reinforcements are worth.
const SET_REINFORCEMENTS: u16 = 92;
/// A new thing of a side's, put into an APC of its, as the last battle fills its APCs.
const NEW_OBJECT_IN_APC: u16 = 137;
/// Aircraft of a side's coming in at a place to strike at another side, and whether they
/// are done.
const AIR_STRIKE: u16 = 153;
const AIR_STRIKE_DONE: u16 = 154;
/// Whether a side has lost as any battle is lost, all it had to lose gone.
const NORMAL_CONDITION_LOSE: u16 = 161;
/// Destroys everything a side has, and everything every side has.
const SIDE_NUKE: u16 = 93;
const SIDE_NUKE_ALL: u16 = 94;
/// The player's radar works from now on, outpost or not; nothing turns it off again.
const RADAR_ENABLED: u16 = 95;
/// The radar flashes an alert at a place.
const RADAR_ALERT: u16 = 96;
/// Uncovers the fog so many squares round a place, as the tutorial does where it shows a
/// beacon and the enemy's base.
const REMOVE_SHROUD: u16 = 97;
/// Covers the map again so many squares round a place, as if never seen; and opens up the
/// whole map.
const REPLACE_SHROUD: u16 = 98;
const REMOVE_MAP_SHROUD: u16 = 99;
/// The camera's part in a scene: sent to look at a place, glided to one over so many updates,
/// circled about it at so many degrees an update one way or the other, stopped circling,
/// made to follow a thing and stop following it, kept, glided back to where it was kept.
const CAMERA_LOOK_AT_POINT: u16 = 100;
const CAMERA_PAN_TO_POINT: u16 = 101;
/// Slid to a place over so many updates at one pace, turned and zoomed as it is.
const CAMERA_SCROLL_TO_POINT: u16 = 102;
/// Zoomed at one rate over so many updates to so many hundredths of the way from farthest out
/// to nearest in.
const CAMERA_ZOOM_TO: u16 = 103;
const CAMERA_START_ROTATE: u16 = 105;
const CAMERA_STOP_ROTATE: u16 = 106;
const CAMERA_TRACK_OBJECT: u16 = 107;
const CAMERA_STOP_TRACK: u16 = 108;
/// Whether it is panning, scrolling or circling.
const CAMERA_IS_PANNING: u16 = 109;
const CAMERA_IS_SCROLLING: u16 = 110;
const CAMERA_IS_SPINNING: u16 = 111;
const CAMERA_STORE: u16 = 112;
const CAMERA_RESTORE: u16 = 113;
/// The picture-in-picture camera's, each the main camera's fourteen on, as GAME.EXE has each
/// call the same method of its camera as its main-camera twin (0xf3760 on).
const PIP_CAMERA_LOOK_AT_POINT: u16 = 114;
const PIP_CAMERA_RESTORE: u16 = 127;
const PIP_FROM_MAIN: u16 = PIP_CAMERA_LOOK_AT_POINT - CAMERA_LOOK_AT_POINT;
/// Closes the picture-in-picture.
const PIP_RELEASE: u16 = 128;
/// A scene begins, the player's controls taken away, and ends.
const DISABLE_UI: u16 = 131;
const ENABLE_UI: u16 = 132;
/// The game's world stands still while the script runs on, and moves again.
const FREEZE_GAME: u16 = 129;
const UN_FREEZE_GAME: u16 = 130;
/// Sells a building, its owner paid for it, as a player's sale; and takes a thing off the map.
const OBJECT_SELL: u16 = 135;
const OBJECT_REMOVE: u16 = 136;
/// Has a thing dig in, as the player's deploy order does, if it can and has not.
const OBJECT_DEPLOY: u16 = 133;
/// Whether a carryall holds a thing.
const OBJECT_IS_CARRIED: u16 = 138;
const NEW_OBJECT_OFFSET_ORIENTATION: u16 = 139;
/// The last of the original's sixteen sides, kept for what is nobody's.
const GET_NEUTRAL_SIDE: u16 = 140;
/// Where what is nobody's, come in at a place, leaves the map again.
const GET_NEUTRAL_EXIT_POINT: u16 = 141;
const NEG: u16 = 143;
/// Sets a side's money, but only at the very start of the battle.
const SET_SIDE_CASH: u16 = 152;
/// Paints a side, and all it has, in one of the skirmish's colours, by its number.
const SET_SIDE_COLOR: u16 = 150;
/// Raises a thing so many levels of veterancy, as far as it has them.
const SET_VETERANCY: u16 = 156;
/// How much the computer's sides make of things of a kind as a threat.
const SET_THREAT_LEVEL: u16 = 155;
/// Does nothing but write a line to the original's debugger.
const BREAK_POINT: u16 = 160;
/// The place of a square of the map, by its column and row: its corner nearest the map's
/// first, as the original's code gives it, though it works out the square's middle too.
const SET_TILE_POS: u16 = 158;
/// A step of the tutorial, as the number it is.
const SET_VALUE: u16 = 144;
/// Declarations of a variable as a number, a thing or a place: nothing to run.
const INT: u16 = 162;
const OBJ: u16 = 163;
const POS: u16 = 164;
const IF: u16 = 165;
const ELSE: u16 = 166;
const ENDIF: u16 = 167;
/// The comparisons, in the order of their numbers: `==`, `!=`, `>=`, `<=`, `>` and `<`. The
/// tutorial goes on to its next step at a count of exactly the one it is at (`<=`), a capture
/// is asked of whose a building is not (`!=`), and a time before one or after another (`<`,
/// `>`).
const EQUAL: u16 = 168;
const NOT_EQUAL: u16 = 169;
const AT_LEAST: u16 = 170;
const AT_MOST: u16 = 171;
const MORE: u16 = 172;
const LESS: u16 = 173;
const AND: u16 = 174;
const OR: u16 = 175;
const FALSE: u16 = 176;
const TRUE: u16 = 177;
const PLUS: u16 = 178;
const SET: u16 = 180;
/// What `GET_ENEMY_SIDE` is as a side.
pub const SOMEONE_SIDE: i32 = -1;
/// How near a place a side's things must stand to be near it, in squares; and how much nearer
/// than that two things must stand, past half the size of each.
const NEAR_TO_POINT: f32 = 5.0;
/// How near a building of a side's base a thing must stand to be near it, in squares.
const NEAR_TO_BASE: f32 = 7.0;
/// What `GET_SECOND_PLAYER_SIDE` is while two play a campaign together.
pub const SECOND_SIDE: i32 = 14;
/// What `GET_NEUTRAL_SIDE` is: the last of sixteen.
pub const NEUTRAL_SIDE: i32 = 15;

/// A value of a script: a number, truth being 1 and falsehood 0; a place on the map; or a thing
/// on it, if one was made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Number(i32),
    Place(f32, f32),
    Thing(Option<u32>),
}

impl Value {
    fn number(self) -> i32 {
        match self {
            Value::Number(n) => n,
            Value::Place(..) => 0,
            Value::Thing(thing) => i32::from(thing.is_some()),
        }
    }

    fn place(self) -> (f32, f32) {
        match self {
            Value::Place(x, z) => (x, z),
            _ => (0.0, 0.0),
        }
    }

    fn thing(self) -> Option<u32> {
        match self {
            Value::Thing(thing) => thing,
            _ => None,
        }
    }
}

/// What a script has the camera do, its times in the script's updates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shot {
    Keep,
    LookAt((f32, f32)),
    GlideTo((f32, f32), i32),
    /// To a place over so many updates at one pace.
    ScrollTo((f32, f32), i32),
    /// To so many hundredths of its zoom over so many updates.
    ZoomTo(i32, i32),
    /// Degrees an update, and which way: 1 one, 2 the other.
    Circle(i32, i32),
    StopCircling,
    GlideBack(i32),
    /// Stays on a thing wherever it goes, or on what carries it.
    Follow(u32),
    StopFollowing,
}

/// What a crate a script puts down holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrateHolds {
    /// A unit of this kind.
    Unit(u16),
    Bomb,
    Stealth,
    Cash,
    /// The whole map seen.
    Sight,
}

/// What a script asks of the battle it runs in. Its sides are numbers: the player's 0, and
/// each new one the next.
pub trait Battle {
    /// How many of the script's updates have gone by.
    fn now(&self) -> i32;
    fn new_side(&mut self) -> i32;
    /// A number drawn at random, the next of a repeatable run.
    fn random(&mut self) -> u32 {
        0
    }
    /// Where a side's base is, and where the enemy's main base is.
    fn base(&self, side: i32) -> (f32, f32);
    fn enemy_base(&self) -> (f32, f32);
    /// The map's point for the script of this number.
    fn script_point(&self, number: i32) -> (f32, f32);
    /// Where things come onto the map and leave it, in the order of its file.
    fn entrances(&self) -> Vec<(f32, f32)> {
        Vec::new()
    }
    /// Puts a thing of a kind of the rules' lists on the map for a side, facing one of four
    /// ways, and says which it is.
    fn place(&mut self, side: i32, kind: u16, at: (f32, f32), facing: i32) -> Option<u32>;
    /// Brings a unit of a kind in for a side, at a place.
    fn bring(&mut self, side: i32, kind: u16, at: (f32, f32)) -> Option<u32>;
    /// How many units a side has left.
    fn left(&self, side: i32) -> i32;
    /// Whether two things stand nearer each other than half the size of each and this more.
    fn near_each_other(&self, _a: Option<u32>, _b: Option<u32>, _more: f32) -> bool {
        false
    }
    /// Whether a thing stands nearer than this to a building of `side` that the thing's side
    /// sees; or, for `of` a side, any of its things.
    fn near_base(&self, _of: Near, _side: i32, _within: f32) -> bool {
        false
    }
    /// Whether any of a side's things stands nearer a place than this.
    fn side_near(&self, _side: i32, _at: (f32, f32), _within: f32) -> bool {
        false
    }
    fn destroyed(&self, thing: Option<u32>) -> bool;
    /// Plays a line of speech, by its number.
    fn say(&mut self, line: u16);
    /// Gives a side money, on top of what it has.
    fn pay(&mut self, side: i32, money: i32);
    /// How much money a side has.
    fn cash(&self, _side: i32) -> i32 {
        0
    }
    /// Sets how much money a side has.
    fn set_cash(&mut self, _side: i32, _money: i32) {}
    /// The player has won.
    fn win(&mut self);
    /// The player has lost.
    fn lose(&mut self) {}
    /// How many things of a kind a side has standing.
    fn count(&self, _side: i32, _kind: u16) -> i32 {
        0
    }
    /// Shows the hint that units can be given to the other player.
    fn gifting_message(&mut self) {}
    /// Has a carryall bring a new thing of a kind for a side to a place, if it is one a
    /// carryall can carry; gives the thing.
    fn carryall_delivery(&mut self, _side: i32, _kind: u16, _to: (f32, f32)) -> Option<u32> {
        None
    }
    /// Has a side's factory for it make a unit of this kind, as if ordered.
    fn build(&mut self, _side: i32, _kind: u16) {}
    /// Infects a thing: it is gone, and a thing of this kind for this side stands where it
    /// stood.
    fn infect(&mut self, _thing: Option<u32>, _kind: u16, _side: i32) {}
    /// Puts down a crate holding this.
    fn new_crate(&mut self, _at: (f32, f32), _holds: CrateHolds) {}
    /// Whether a thing has hurt anything of a side's since the script last ran.
    fn attacked(&self, _thing: Option<u32>, _side: i32) -> bool {
        false
    }
    /// Shows a count of seconds left among the battle's messages, or takes it away.
    fn timer(&mut self, _seconds: Option<i32>) {}
    /// The first thing of a side's delivered since the script last ran: brought by the
    /// starport or a carryall.
    fn delivered(&self, _side: i32) -> Option<u32> {
        None
    }
    /// The first thing of a side's, and of a kind if one is given, finished since the script
    /// last ran: a unit made, or a building put down.
    fn constructed(&self, _side: i32, _kind: Option<u16>) -> Option<u32> {
        None
    }
    /// Where a thing is, if it is still there.
    fn place_of(&self, _thing: Option<u32>) -> Option<(f32, f32)> {
        None
    }
    /// Whether any of `seen`'s units are in sight of any of `by`'s.
    fn sees(&self, _seen: i32, _by: i32) -> bool {
        false
    }
    /// Whether any thing of a kind that is not `by`'s is in sight of any of `by`'s.
    fn sees_kind(&self, _kind: u16, _by: i32) -> bool {
        false
    }
    fn set_health(&mut self, _thing: Option<u32>, _health: i32) {}
    /// Whether a carryall holds a thing.
    fn is_carried(&self, _thing: Option<u32>) -> bool {
        false
    }
    /// Blows a thing up where it stands.
    fn detonate(&mut self, _thing: Option<u32>) {}
    /// Raises a thing one level of veterancy; `false` if it has none above.
    fn raise_rank(&mut self, _thing: Option<u32>) -> bool {
        false
    }
    /// Turns a thing into one of another kind for a side, in its place, and says which it is.
    fn turn_into(&mut self, thing: Option<u32>, _kind: u16, _side: i32) -> Option<u32> {
        thing
    }
    /// Side `a` stands so towards `b` from now on, one way.
    fn relate(&mut self, _a: i32, _b: i32, _stance: Stance) {}
    /// Whose a thing is, as a side, if it stands.
    fn owner_side(&self, _thing: Option<u32>) -> Option<i32> {
        None
    }
    /// Whether a thing has been hurt by a side.
    fn hurt_by(&self, _thing: Option<u32>, _side: i32) -> bool {
        false
    }
    /// A thing's health and the most it has, if it stands.
    fn health(&self, _thing: Option<u32>) -> Option<(f32, f32)> {
        None
    }
    /// Whether a side has a unit at a thing.
    fn reached(&self, _thing: Option<u32>, _side: i32) -> bool {
        false
    }
    /// How many buildings a side has left.
    fn buildings_left(&self, _side: i32) -> i32 {
        0
    }
    /// Whether a side has units, all of them where they were sent.
    fn arrived(&self, _side: i32) -> bool {
        false
    }
    /// Whether a side has lost any of what the script gave it.
    fn has_lost(&self, _side: i32) -> bool {
        false
    }
    /// Sends a side's units to a place.
    fn send(&mut self, _side: i32, _to: (f32, f32)) {}
    /// Has a side's units go after the player's.
    fn hunt(&mut self, _side: i32) {}
    /// Has a side's units go after another side's.
    fn hunt_towards(&mut self, _side: i32, _quarry: i32) {}
    /// Has a side's units give up what they were told and stop.
    fn stop(&mut self, _side: i32) {}
    /// Has a side's units give up what they were told and go after a thing.
    fn attack(&mut self, _side: i32, _thing: Option<u32>) {}
    /// Has a side's units give up what they were told and stand guard round a thing.
    fn guard(&mut self, _side: i32, _thing: Option<u32>) {}
    /// A side's units give up what they were told and run about where they stand, as a
    /// headless chicken.
    fn run_about(&mut self, _side: i32) {}
    /// How much a computer's side makes of things of a kind as a threat from now on.
    fn set_threat(&mut self, _kind: u16, _threat: i32) {}
    /// Has a side's units give up what they were told and leave the map.
    fn exit_map(&mut self, _side: i32) {}
    /// Has the computer that runs a side behave so from now on.
    fn behave(&mut self, _side: i32, _behaviour: Behaviour) {}
    /// Has a side's units, on their way, turn on the enemies they meet, or keep going.
    fn encounter(&mut self, _side: i32, _attack: bool) {}
    /// Has a side's units give up what they were told and go into a building, where they
    /// are gone.
    fn enter_building(&mut self, _side: i32, _building: Option<u32>) {}
    /// Has a side's units give up what they were told and shuffle about where they stand.
    fn shuffle(&mut self, _side: i32) {}
    /// Has a starport's frigate land at a place and let out new things of these kinds for a
    /// side.
    fn frigate_delivery(&mut self, _side: i32, _at: (f32, f32), _kinds: Vec<u16>) {}
    /// Takes a thing off the map.
    fn remove(&mut self, _thing: Option<u32>) {}
    /// Sells a building for its owner; what cannot be sold stays.
    fn sell(&mut self, _thing: Option<u32>) {}
    /// Destroys everything of a side, or of every side.
    fn nuke(&mut self, _side: Option<i32>) {}
    /// Whether two play it together, the second having the side `SECOND_SIDE`.
    fn has_second_player(&self) -> bool {
        false
    }
    /// Sets the share, in hundredths, of what a side's reinforcements are worth from now on.
    fn set_reinforcements(&mut self, _side: i32, _share: i32) {}
    /// Brings a new thing of a side's into an APC.
    fn bring_aboard(&mut self, _side: i32, _kind: u16, _apc: Option<u32>) -> Option<u32> {
        None
    }
    /// Whether a side has lost everything it had to lose.
    fn beaten(&self, _side: i32) -> bool {
        false
    }
    /// Uncovers the fog so many squares round a place for the player.
    fn uncover(&mut self, _at: (f32, f32), _squares: i32) {}
    /// Covers it again so many squares round a place.
    fn cover(&mut self, _at: (f32, f32), _squares: i32) {}
    /// Uncovers the whole map for the player.
    fn uncover_all(&mut self) {}
    /// Hands all of side `from`'s units over to side `to`.
    fn hand_over(&mut self, _from: i32, _to: i32) {}
    /// Hands a thing over to a side.
    fn change_side(&mut self, _thing: Option<u32>, _to: i32) {}
    /// A scene begins, which the player watches, or ends.
    fn scene(&mut self, _playing: bool) {}
    /// The world stands still, or moves again.
    fn freeze(&mut self, _frozen: bool) {}
    fn camera(&mut self, _lens: Lens, _shot: Shot) {}
    /// Whether the camera is doing what a script had it do.
    fn camera_is(&self, _lens: Lens, _doing: Doing) -> bool {
        false
    }
    /// Closes the picture-in-picture.
    fn release_pip(&mut self) {}
    /// Gives a thing the text it shows under the cursor, by its number among the object tips.
    fn set_tip(&mut self, _thing: Option<u32>, _tip: u16) {}
    /// Hands a side to the computer to run.
    fn ai_control(&mut self, _side: i32) {}
    /// A worm comes up at a place and swallows what stands round it.
    fn worm_strike(&mut self, _at: (f32, f32)) {}
    /// Whether worms go after a side's units.
    fn attract_worms(&mut self, _side: i32, _attract: bool) {}
    /// The player's radar works from now on, whatever else it would need.
    fn radar_on(&mut self) {}
    /// The radar flashes an alert at a place.
    fn raise_radar_alert(&mut self, _at: (f32, f32)) {}
    /// Has a thing dig in, if it can and has not.
    fn deploy(&mut self, _thing: Option<u32>) {}
    /// Paints a side, and all it has, in the skirmish's colour of this number.
    fn set_color(&mut self, _side: i32, _color: i32) {}
}

/// Which camera a script's call is for: the main one, or the picture-in-picture's, which
/// opens its window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lens {
    Main,
    Pip,
}

/// What a script can ask the camera is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Doing {
    Panning,
    Scrolling,
    Spinning,
}

/// What the computer that runs a side is told to be like, as GAME.EXE's SetAiSideBehaviour
/// numbers it: its attacks and defence as a normal opponent's, an attacker's or a defender's
/// (0x431cc0), or, for a retreat, its army fallen back home (0x44fbd0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Behaviour {
    Normal,
    Aggressive,
    Defensive,
    Retreat,
}

/// What a script asks is near something: a thing, or any of a side's things.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Near {
    Thing(Option<u32>),
    Side(i32),
}

/// A piece of a line as the script reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Piece {
    Function(u16),
    Keyword(u16),
    Variable(u16),
    Kind(u16),
    Speech(u16),
    Number(i32),
    Open,
    Close,
    Comma,
}

#[derive(Clone, Debug, PartialEq)]
enum Expression {
    Number(i32),
    Variable(u16),
    Kind(u16),
    Speech(u16),
    Call(Piece, Vec<Expression>),
    Both(u16, Box<Expression>, Box<Expression>),
}

#[derive(Clone, Debug, PartialEq)]
enum Statement {
    Nothing,
    If(Expression),
    Else,
    End,
    Set(u16, Expression),
    Do(Expression),
}

/// A mission's script, ready to run: run once an update, all of it, the parts of its `if`s
/// that do not hold left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    statements: Vec<Statement>,
    variables: Vec<Value>,
}

impl Script {
    pub fn new(lines: &[Vec<Token>]) -> Self {
        Script {
            statements: lines.iter().map(|line| statement(&pieces(line))).collect(),
            variables: Vec::new(),
        }
    }

    /// Runs the script once, for the update the battle is at.
    pub fn run(&mut self, battle: &mut impl Battle) {
        let (mut depth, mut skipping) = (0usize, None);
        for at in 0..self.statements.len() {
            match &self.statements[at] {
                Statement::If(test) => {
                    depth += 1;
                    if skipping.is_none() && self.value(&test.clone(), battle).number() == 0 {
                        skipping = Some(depth);
                    }
                }
                Statement::Else => {
                    if skipping == Some(depth) {
                        skipping = None;
                    } else if skipping.is_none() {
                        skipping = Some(depth);
                    }
                }
                Statement::End => {
                    if skipping == Some(depth) {
                        skipping = None;
                    }
                    depth = depth.saturating_sub(1);
                }
                _ if skipping.is_some() => {}
                Statement::Set(variable, expression) => {
                    let (variable, expression) = (*variable, expression.clone());
                    let value = self.value(&expression, battle);
                    self.set(variable, value);
                }
                Statement::Do(expression) => {
                    self.value(&expression.clone(), battle);
                }
                Statement::Nothing => {}
            }
        }
    }

    /// Gives a variable a value.
    fn set(&mut self, variable: u16, value: Value) {
        let variable = usize::from(variable);
        if self.variables.len() <= variable {
            self.variables.resize(variable + 1, Value::Number(0));
        }
        self.variables[variable] = value;
    }

    fn value(&mut self, expression: &Expression, battle: &mut impl Battle) -> Value {
        match expression {
            Expression::Number(n) => Value::Number(*n),
            Expression::Variable(v) => self
                .variables
                .get(*v as usize)
                .copied()
                .unwrap_or(Value::Number(0)),
            Expression::Kind(kind) => Value::Number(i32::from(*kind)),
            Expression::Speech(line) => Value::Number(i32::from(*line)),
            Expression::Both(operator, left, right) => {
                let (left, right) = (self.value(left, battle), self.value(right, battle));
                let truth = |holds: bool| Value::Number(i32::from(holds));
                match *operator {
                    EQUAL => truth(left == right || left.number() == right.number()),
                    NOT_EQUAL => truth(left != right && left.number() != right.number()),
                    LESS => truth(left.number() < right.number()),
                    AT_LEAST => truth(left.number() >= right.number()),
                    MORE => truth(left.number() > right.number()),
                    AT_MOST => truth(left.number() <= right.number()),
                    AND => truth(left.number() != 0 && right.number() != 0),
                    OR => truth(left.number() != 0 || right.number() != 0),
                    // As 32-bit sums do in the original: past the most, round to the least.
                    _ => Value::Number(left.number().wrapping_add(right.number())),
                }
            }
            Expression::Call(callee, arguments) => {
                let values: Vec<Value> = arguments.iter().map(|a| self.value(a, battle)).collect();
                let at = |n: usize| values.get(n).copied().unwrap_or(Value::Number(0));
                let number = |n: usize| at(n).number();
                let kind = |n: usize| match arguments.get(n) {
                    Some(Expression::Kind(kind)) => Some(*kind),
                    _ => None,
                };
                let place = |(x, z): (f32, f32)| Value::Place(x, z);
                // A place the camera is sent to, if what it is of is still there.
                let spot = |n: usize| match at(n) {
                    Value::Place(x, z) => Some((x, z)),
                    _ => None,
                };
                let (lens, called) = match *callee {
                    Piece::Function(n)
                        if (PIP_CAMERA_LOOK_AT_POINT..=PIP_CAMERA_RESTORE).contains(&n) =>
                    {
                        (Lens::Pip, Piece::Function(n - PIP_FROM_MAIN))
                    }
                    called => (Lens::Main, called),
                };
                match called {
                    Piece::Keyword(NEG) => Value::Number(-number(0)),
                    Piece::Keyword(GET_NEUTRAL_SIDE) => Value::Number(NEUTRAL_SIDE),
                    Piece::Keyword(BREAK_POINT) => Value::Number(0),
                    Piece::Keyword(OBJECT_IS_CARRIED) => {
                        Value::Number(i32::from(battle.is_carried(at(0).thing())))
                    }
                    Piece::Keyword(SET_VETERANCY) => {
                        let thing = at(0).thing();
                        for _ in 0..number(1) {
                            if !battle.raise_rank(thing) {
                                break;
                            }
                        }
                        Value::Number(0)
                    }
                    Piece::Keyword(SET_TILE_POS) => {
                        let cell = crate::battlefield::CELL_SIDE;
                        Value::Place(number(0) as f32 * cell, number(1) as f32 * cell)
                    }
                    Piece::Keyword(NEW_OBJECT_OFFSET_ORIENTATION) => {
                        let Some(kind) = kind(1) else {
                            return Value::Thing(None);
                        };
                        let (x, z) = at(2).place();
                        let cell = crate::battlefield::CELL_SIDE;
                        let to = (x + number(3) as f32 * cell, z + number(4) as f32 * cell);
                        Value::Thing(battle.place(number(0), kind, to, number(5)))
                    }
                    Piece::Function(MODEL_TICK) => Value::Number(battle.now()),
                    // The remainder of a signed division, as the original's; nothing to divide
                    // by gives 0.
                    Piece::Function(RANDOM) => {
                        let drawn = (battle.random() & i32::MAX as u32) as i32;
                        Value::Number(drawn.checked_rem(number(0)).unwrap_or(0))
                    }
                    Piece::Function(MULTIPLAYER) => {
                        Value::Number(i32::from(battle.has_second_player()))
                    }
                    Piece::Function(GET_UNUSED_BASE_POINT) => place(battle.enemy_base()),
                    Piece::Function(GET_SIDE_BASE_POINT) => place(battle.base(number(0))),
                    Piece::Function(GET_ENTRANCE_POINT) => {
                        place(entrance(battle, battle.base(number(0)), Nearest))
                    }
                    Piece::Function(GET_EXIT_POINT) => {
                        let entrance_point = entrance(battle, battle.base(number(0)), Nearest);
                        place(entrance(battle, entrance_point, Farthest))
                    }
                    Piece::Function(GET_ENTRANCE_POINT_BY_INDEX) => {
                        let entrances = battle.entrances();
                        let index = usize::try_from(number(0)).ok();
                        let chosen = index.and_then(|i| entrances.get(i)).or(entrances.first());
                        chosen.map_or(Value::Place(0.0, 0.0), |&at| place(at))
                    }
                    Piece::Function(GET_ENTRANCE_NEAR_TO_POS) => {
                        place(entrance(battle, at(0).place(), Nearest))
                    }
                    Piece::Function(GET_ENTRANCE_FAR_FROM_POS) => {
                        place(entrance(battle, at(0).place(), Farthest))
                    }
                    Piece::Function(GET_SCRIPT_POINT) => place(battle.script_point(number(0))),
                    Piece::Function(GET_SECOND_PLAYER_SIDE) if battle.has_second_player() => {
                        Value::Number(SECOND_SIDE)
                    }
                    Piece::Function(GET_PLAYER_SIDE | GET_SECOND_PLAYER_SIDE) => Value::Number(0),
                    Piece::Function(CREATE_SIDE) => Value::Number(battle.new_side()),
                    Piece::Function(NEW_OBJECT) => match kind(1) {
                        Some(kind) => Value::Thing(battle.bring(number(0), kind, at(2).place())),
                        None => Value::Thing(None),
                    },
                    Piece::Function(GET_OBJECT_SIDE) => {
                        Value::Number(battle.owner_side(at(0).thing()).unwrap_or(SOMEONE_SIDE))
                    }
                    Piece::Function(OBJECT_VALID) => {
                        Value::Number(i32::from(!battle.destroyed(at(0).thing())))
                    }
                    Piece::Function(OBJECT_VISIBLE_TO_SIDE) => {
                        Value::Number(i32::from(battle.hurt_by(at(0).thing(), number(1))))
                    }
                    Piece::Function(OBJECT_DESTROYED | EVENT_OBJECT_DESTROYED) => {
                        Value::Number(i32::from(battle.destroyed(at(0).thing())))
                    }
                    Piece::Function(OBJECT_NEAR_TO_OBJECT) => {
                        let more = NEAR_TO_POINT * crate::battlefield::CELL_SIDE;
                        let (a, b) = (at(0).thing(), at(1).thing());
                        Value::Number(i32::from(battle.near_each_other(a, b, more)))
                    }
                    Piece::Function(OBJECT_NEAR_TO_SIDE_BASE | SIDE_NEAR_TO_SIDE_BASE) => {
                        let of = if *callee == Piece::Function(OBJECT_NEAR_TO_SIDE_BASE) {
                            Near::Thing(at(0).thing())
                        } else {
                            Near::Side(number(0))
                        };
                        let within = NEAR_TO_BASE * crate::battlefield::CELL_SIDE;
                        Value::Number(i32::from(battle.near_base(of, number(1), within)))
                    }
                    Piece::Function(SIDE_NEAR_TO_POINT) => {
                        let within = NEAR_TO_POINT * crate::battlefield::CELL_SIDE;
                        Value::Number(i32::from(battle.side_near(
                            number(0),
                            at(1).place(),
                            within,
                        )))
                    }
                    Piece::Function(SIDE_UNIT_COUNT) => Value::Number(battle.left(number(0))),
                    Piece::Function(MESSAGE) => {
                        if let Some(Expression::Speech(line)) = arguments.first() {
                            battle.say(*line);
                        }
                        Value::Number(0)
                    }
                    Piece::Keyword(NEW_OBJECT_IN_APC) => match kind(1) {
                        Some(kind) => {
                            Value::Thing(battle.bring_aboard(number(0), kind, at(2).thing()))
                        }
                        None => Value::Thing(None),
                    },
                    // AirStrike(side, place, target side, aircraft…): each comes in at the
                    // place, the two sides become each other's enemies, and the strike goes
                    // after its target (0x4ee150); done once none is left.
                    Piece::Keyword(AIR_STRIKE) => {
                        let (side, from, target) = (number(0), at(1).place(), number(2));
                        for kind in (3..arguments.len()).filter_map(kind) {
                            battle.bring(side, kind, from);
                        }
                        battle.relate(side, target, Stance::Enemy);
                        battle.relate(target, side, Stance::Enemy);
                        battle.hunt_towards(side, target);
                        Value::Number(0)
                    }
                    Piece::Keyword(AIR_STRIKE_DONE) => {
                        Value::Number(i32::from(battle.left(number(0)) == 0))
                    }
                    Piece::Keyword(NORMAL_CONDITION_LOSE) => {
                        Value::Number(i32::from(battle.beaten(number(0))))
                    }
                    Piece::Function(SET_REINFORCEMENTS) => {
                        battle.set_reinforcements(number(0), number(1));
                        Value::Number(0)
                    }
                    Piece::Function(ADD_SIDE_CASH) => {
                        battle.pay(number(0), number(1));
                        Value::Number(0)
                    }
                    Piece::Function(GET_SIDE_CASH | GET_SIDE_SPICE) => {
                        Value::Number(battle.cash(number(0)))
                    }
                    Piece::Keyword(SET_SIDE_CASH) => {
                        if battle.now() == 0 {
                            battle.set_cash(number(0), number(1));
                        }
                        Value::Number(0)
                    }
                    // Only the debriefing, which there is none of, would tell.
                    Piece::Function(MISSION_OUTCOME) => Value::Number(0),
                    Piece::Function(SIDE_OBJECT_COUNT) => match kind(1) {
                        Some(kind) => Value::Number(battle.count(number(0), kind)),
                        None => Value::Number(0),
                    },
                    Piece::Function(GET_NEUTRAL_ENTRANCE_POINT) => place(battle.base(0)),
                    Piece::Function(GET_SIDE_POSITION) => place(battle.base(number(0))),
                    Piece::Function(GET_OBJECT_POSITION) => battle
                        .place_of(at(0).thing())
                        .map_or(Value::Thing(None), place),
                    Piece::Function(GET_ENEMY_SIDE) => Value::Number(SOMEONE_SIDE),
                    Piece::Function(SIDE_VISIBLE_TO_SIDE | SIDE_NEAR_TO_SIDE) => {
                        Value::Number(i32::from(battle.sees(number(0), number(1))))
                    }
                    Piece::Function(OBJECT_SET_HEALTH) => {
                        battle.set_health(at(0).thing(), number(1));
                        Value::Number(0)
                    }
                    Piece::Function(OBJECT_CHANGE) => match kind(1) {
                        Some(kind) => {
                            Value::Thing(battle.turn_into(at(0).thing(), kind, number(2)))
                        }
                        None => Value::Thing(None),
                    },
                    Piece::Keyword(FREEZE_GAME | UN_FREEZE_GAME) => {
                        battle.freeze(*callee == Piece::Keyword(FREEZE_GAME));
                        Value::Number(0)
                    }
                    Piece::Keyword(DISABLE_UI | ENABLE_UI) => {
                        battle.scene(*callee == Piece::Keyword(DISABLE_UI));
                        Value::Number(0)
                    }
                    Piece::Function(CAMERA_LOOK_AT_POINT) => {
                        film(battle, lens, spot(0).map(Shot::LookAt))
                    }
                    Piece::Function(CAMERA_PAN_TO_POINT) => {
                        film(battle, lens, spot(0).map(|to| Shot::GlideTo(to, number(1))))
                    }
                    Piece::Function(CAMERA_SCROLL_TO_POINT) => film(
                        battle,
                        lens,
                        spot(0).map(|to| Shot::ScrollTo(to, number(1))),
                    ),
                    Piece::Function(CAMERA_ZOOM_TO) => {
                        film(battle, lens, Some(Shot::ZoomTo(number(0), number(1))))
                    }
                    Piece::Function(CAMERA_IS_PANNING) => {
                        Value::Number(i32::from(battle.camera_is(lens, Doing::Panning)))
                    }
                    Piece::Function(CAMERA_IS_SCROLLING) => {
                        Value::Number(i32::from(battle.camera_is(lens, Doing::Scrolling)))
                    }
                    Piece::Function(CAMERA_IS_SPINNING) => {
                        Value::Number(i32::from(battle.camera_is(lens, Doing::Spinning)))
                    }
                    Piece::Function(CAMERA_START_ROTATE) => {
                        film(battle, lens, Some(Shot::Circle(number(0), number(1))))
                    }
                    Piece::Function(CAMERA_STOP_ROTATE) => {
                        film(battle, lens, Some(Shot::StopCircling))
                    }
                    Piece::Function(CAMERA_STORE) => film(battle, lens, Some(Shot::Keep)),
                    Piece::Function(CAMERA_RESTORE) => {
                        film(battle, lens, Some(Shot::GlideBack(number(0))))
                    }
                    // Which of the rules' explosions it makes is not read yet.
                    Piece::Function(OBJECT_DETONATE) => {
                        battle.detonate(at(0).thing());
                        Value::Number(0)
                    }
                    Piece::Function(OBJECT_CHANGE_SIDE) => {
                        battle.change_side(at(0).thing(), number(1));
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_CHANGE_SIDE) => {
                        battle.hand_over(number(0), number(1));
                        Value::Number(0)
                    }
                    Piece::Function(REMOVE_SHROUD) => {
                        battle.uncover(at(0).place(), number(1));
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_NUKE) => {
                        battle.nuke(Some(number(0)));
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_NUKE_ALL) => {
                        battle.nuke(None);
                        Value::Number(0)
                    }
                    Piece::Function(REPLACE_SHROUD) => {
                        battle.cover(at(0).place(), number(1));
                        Value::Number(0)
                    }
                    Piece::Function(REMOVE_MAP_SHROUD) => {
                        battle.uncover_all();
                        Value::Number(0)
                    }
                    Piece::Function(CAMERA_TRACK_OBJECT) => {
                        film(battle, lens, at(0).thing().map(Shot::Follow))
                    }
                    Piece::Function(CAMERA_STOP_TRACK) => {
                        film(battle, lens, Some(Shot::StopFollowing))
                    }
                    Piece::Keyword(PIP_RELEASE) => {
                        battle.release_pip();
                        Value::Number(0)
                    }
                    Piece::Function(OBJECT_TOOL_TIP) => {
                        battle.set_tip(at(0).thing(), number(1).try_into().unwrap_or(u16::MAX));
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_AI_CONTROL) => {
                        battle.ai_control(number(0));
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_ATTRACTS_WORMS | SIDE_REPELS_WORMS) => {
                        battle.attract_worms(
                            number(0),
                            *callee == Piece::Function(SIDE_ATTRACTS_WORMS),
                        );
                        Value::Number(0)
                    }
                    Piece::Function(FORCE_WORM_STRIKE) => {
                        if let Some(at) = spot(0) {
                            battle.worm_strike(at);
                        }
                        Value::Number(0)
                    }
                    Piece::Function(RADAR_ENABLED) => {
                        battle.radar_on();
                        Value::Number(0)
                    }
                    Piece::Function(RADAR_ALERT) => {
                        if let Some(at) = spot(0) {
                            battle.raise_radar_alert(at);
                        }
                        Value::Number(0)
                    }
                    Piece::Keyword(OBJECT_DEPLOY) => {
                        battle.deploy(at(0).thing());
                        Value::Number(0)
                    }
                    Piece::Keyword(SET_SIDE_COLOR) => {
                        battle.set_color(number(0), number(1));
                        Value::Number(0)
                    }
                    Piece::Function(OBJECT_TYPE_VISIBLE_TO_SIDE) => Value::Number(i32::from(
                        kind(0).is_some_and(|kind| battle.sees_kind(kind, number(1))),
                    )),
                    Piece::Function(OBJECT_GET_HEALTH) => Value::Number(
                        battle
                            .health(at(0).thing())
                            .map_or(0, |(health, _)| health as i32),
                    ),
                    Piece::Function(OBJECT_MAX_HEALTH) => Value::Number(
                        battle
                            .health(at(0).thing())
                            .map_or(0, |(_, most)| most as i32),
                    ),
                    Piece::Function(OBJECT_NEAR_TO_SIDE) => {
                        Value::Number(i32::from(battle.reached(at(0).thing(), number(1))))
                    }
                    Piece::Function(SIDE_BUILDING_COUNT) => {
                        Value::Number(battle.buildings_left(number(0)))
                    }
                    Piece::Function(SIDE_AI_DONE) => {
                        Value::Number(i32::from(battle.arrived(number(0))))
                    }
                    // The side first, then for a kind of thing its kind, then the variable
                    // the thing is put into, as the scripts write them.
                    Piece::Function(
                        EVENT_OBJECT_DELIVERED
                        | EVENT_OBJECT_CONSTRUCTED
                        | EVENT_OBJECT_TYPE_CONSTRUCTED,
                    ) => {
                        let (found, into) = match *callee {
                            Piece::Function(EVENT_OBJECT_DELIVERED) => {
                                (battle.delivered(number(0)), 1)
                            }
                            Piece::Function(EVENT_OBJECT_CONSTRUCTED) => {
                                (battle.constructed(number(0), None), 1)
                            }
                            _ => match kind(1) {
                                Some(kind) => (battle.constructed(number(0), Some(kind)), 2),
                                None => (None, 2),
                            },
                        };
                        let Some(thing) = found else {
                            return Value::Number(0);
                        };
                        if let Some(Expression::Variable(v)) = arguments.get(into) {
                            self.set(*v, Value::Thing(Some(thing)));
                        }
                        Value::Number(1)
                    }
                    Piece::Function(EVENT_OBJECT_ATTACKS_SIDE) => {
                        Value::Number(i32::from(battle.attacked(at(0).thing(), number(1))))
                    }
                    Piece::Function(CARRYALL_DELIVERY) => match kind(1) {
                        Some(kind) => {
                            Value::Thing(battle.carryall_delivery(number(0), kind, at(2).place()))
                        }
                        None => Value::Thing(None),
                    },
                    Piece::Function(BUILD_OBJECT) => {
                        if let Some(kind) = kind(1) {
                            battle.build(number(0), kind);
                        }
                        Value::Number(0)
                    }
                    Piece::Function(OBJECT_INFECT) => {
                        if let Some(kind) = kind(1) {
                            battle.infect(at(0).thing(), kind, number(2));
                        }
                        Value::Number(0)
                    }
                    Piece::Function(NEW_CRATE_UNIT) => {
                        if let Some(kind) = kind(1) {
                            battle.new_crate(at(0).place(), CrateHolds::Unit(kind));
                        }
                        Value::Number(0)
                    }
                    Piece::Function(NEW_CRATE_BOMB) => {
                        battle.new_crate(at(0).place(), CrateHolds::Bomb);
                        Value::Number(0)
                    }
                    Piece::Function(NEW_CRATE_STEALTH) => {
                        battle.new_crate(at(0).place(), CrateHolds::Stealth);
                        Value::Number(0)
                    }
                    Piece::Function(NEW_CRATE_CASH) => {
                        battle.new_crate(at(0).place(), CrateHolds::Cash);
                        Value::Number(0)
                    }
                    Piece::Function(NEW_CRATE_SHROUD) => {
                        battle.new_crate(at(0).place(), CrateHolds::Sight);
                        Value::Number(0)
                    }
                    Piece::Function(GIFTING_MESSAGE) => {
                        battle.gifting_message();
                        Value::Number(0)
                    }
                    Piece::Function(TIMER_MESSAGE) => {
                        battle.timer(Some(number(0)));
                        Value::Number(0)
                    }
                    Piece::Function(TIMER_MESSAGE_REMOVE) => {
                        battle.timer(None);
                        Value::Number(0)
                    }
                    Piece::Function(EVENT_SIDE_ATTACKS_SIDE) => {
                        Value::Number(i32::from(battle.has_lost(number(1))))
                    }
                    Piece::Function(SIDE_AI_AGGRESSIVE) => {
                        battle.ai_control(number(0));
                        battle.hunt(number(0));
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_AI_AGGRESSIVE_TOWARDS) => {
                        battle.ai_control(number(0));
                        battle.hunt_towards(number(0), number(1));
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_AI_STOP) => {
                        battle.ai_control(number(0));
                        battle.stop(number(0));
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_AI_ATTACK_OBJECT) => {
                        battle.ai_control(number(0));
                        battle.attack(number(0), at(1).thing());
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_AI_GUARD_OBJECT) => {
                        battle.ai_control(number(0));
                        battle.guard(number(0), at(1).thing());
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_AI_HEADLESS_CHICKEN) => {
                        battle.ai_control(number(0));
                        battle.run_about(number(0));
                        Value::Number(0)
                    }
                    Piece::Function(
                        SIDE_AI_BEHAVIOUR_NORMAL
                        | SIDE_AI_BEHAVIOUR_AGGRESSIVE
                        | SIDE_AI_BEHAVIOUR_DEFENSIVE
                        | SIDE_AI_BEHAVIOUR_RETREAT,
                    ) => {
                        let behaviour = match called {
                            Piece::Function(SIDE_AI_BEHAVIOUR_AGGRESSIVE) => Behaviour::Aggressive,
                            Piece::Function(SIDE_AI_BEHAVIOUR_DEFENSIVE) => Behaviour::Defensive,
                            Piece::Function(SIDE_AI_BEHAVIOUR_RETREAT) => Behaviour::Retreat,
                            _ => Behaviour::Normal,
                        };
                        battle.ai_control(number(0));
                        battle.behave(number(0), behaviour);
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_AI_ENCOUNTER_IGNORE | SIDE_AI_ENCOUNTER_ATTACK) => {
                        battle.ai_control(number(0));
                        let attack = called == Piece::Function(SIDE_AI_ENCOUNTER_ATTACK);
                        battle.encounter(number(0), attack);
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_AI_ENTER_BUILDING) => {
                        battle.ai_control(number(0));
                        battle.enter_building(number(0), at(1).thing());
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_AI_SHUFFLE) => {
                        battle.ai_control(number(0));
                        battle.shuffle(number(0));
                        Value::Number(0)
                    }
                    // Every kind listed after the place, as many as there are (0x4ee0c0).
                    Piece::Function(DELIVERY) => {
                        let kinds = (2..arguments.len()).filter_map(kind).collect();
                        battle.frigate_delivery(number(0), at(1).place(), kinds);
                        Value::Number(0)
                    }
                    // The entrance farthest from where it came in, as `GET_EXIT_POINT` has
                    // for the player's.
                    Piece::Keyword(GET_NEUTRAL_EXIT_POINT) => {
                        place(entrance(battle, at(0).place(), Farthest))
                    }
                    Piece::Keyword(SET_THREAT_LEVEL) => {
                        if let Some(kind) = kind(0) {
                            battle.set_threat(kind, number(1));
                        }
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_AI_EXIT_MAP) => {
                        battle.ai_control(number(0));
                        battle.exit_map(number(0));
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_AI_MOVE) => {
                        battle.ai_control(number(0));
                        battle.send(number(0), at(1).place());
                        Value::Number(0)
                    }
                    Piece::Function(END_GAME_WIN) => {
                        battle.win();
                        Value::Number(0)
                    }
                    Piece::Function(END_GAME_LOSE) => {
                        battle.lose();
                        Value::Number(0)
                    }
                    Piece::Keyword(OBJECT_SELL) => {
                        battle.sell(at(0).thing());
                        Value::Number(0)
                    }
                    Piece::Keyword(OBJECT_REMOVE) => {
                        battle.remove(at(0).thing());
                        Value::Number(0)
                    }
                    Piece::Keyword(SET_VALUE) => Value::Number(number(0)),
                    Piece::Function(SIDE_FRIEND_TO) => {
                        battle.relate(number(0), number(1), Stance::Friend);
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_ENEMY_TO) => {
                        battle.relate(number(0), number(1), Stance::Enemy);
                        Value::Number(0)
                    }
                    Piece::Function(SIDE_NEUTRAL_TO) => {
                        battle.relate(number(0), number(1), Stance::Neutral);
                        Value::Number(0)
                    }
                    _ => {
                        if let Some(warning) = first_unknown(*callee) {
                            eprintln!("{warning}");
                        }
                        Value::Number(0)
                    }
                }
            }
        }
    }
}

/// A warning that a script calls a function or keyword we don't carry out, naming it by its
/// token and the original's name, the first time one is called in this run; `None` after that,
/// or for anything else.
fn first_unknown(callee: Piece) -> Option<String> {
    static WARNED: std::sync::Mutex<Vec<Piece>> = std::sync::Mutex::new(Vec::new());
    let (token, n) = match callee {
        Piece::Function(n) => ('F', n),
        Piece::Keyword(n) => ('K', n),
        _ => return None,
    };
    let mut warned = WARNED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if warned.contains(&callee) {
        return None;
    }
    warned.push(callee);
    let name = NAMES.get(usize::from(n)).unwrap_or(&"?");
    Some(format!(
        "warning: mission script: unimplemented builtin {token}{n} {name}: call ignored, \
         evaluates to 0 (reported once per run)"
    ))
}

/// Which of the map's entrances a script asks for, by how far it is from a place.
#[derive(Clone, Copy)]
enum Reach {
    Nearest,
    Farthest,
}
use Reach::{Farthest, Nearest};

/// The map's entrance nearest a place or farthest from it, the first of those as near or as
/// far, as the original goes through them; the place itself on a map with none.
fn entrance(battle: &impl Battle, (x, z): (f32, f32), reach: Reach) -> (f32, f32) {
    let distance = |&(ex, ez): &(f32, f32)| (ex - x).hypot(ez - z);
    let mut chosen: Option<((f32, f32), f32)> = None;
    for at in battle.entrances() {
        let far = distance(&at);
        let better = chosen.is_none_or(|(_, best)| match reach {
            Nearest => far < best,
            Farthest => far > best,
        });
        if better {
            chosen = Some((at, far));
        }
    }
    chosen.map_or((x, z), |(at, _)| at)
}

/// Has the camera do this, if there is anything to do.
fn film(battle: &mut impl Battle, lens: Lens, shot: Option<Shot>) -> Value {
    if let Some(shot) = shot {
        battle.camera(lens, shot);
    }
    Value::Number(0)
}

/// A line's tokens as the pieces the script reads: its text cut into numbers, brackets and
/// commas.
fn pieces(line: &[Token]) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for token in line {
        match token {
            Token::Function(n) => pieces.push(Piece::Function(*n)),
            Token::Keyword(n) => pieces.push(Piece::Keyword(*n)),
            Token::Variable(n) => pieces.push(Piece::Variable(*n)),
            Token::Kind(n) => pieces.push(Piece::Kind(*n)),
            Token::Speech(n) => pieces.push(Piece::Speech(*n)),
            Token::Tip(n) => pieces.push(Piece::Number(i32::from(*n))),
            Token::Text(text) => {
                let mut number: Option<i32> = None;
                for ch in text.chars() {
                    if let Some(digit) = ch.to_digit(10) {
                        // Too long a number stays at the most there is, as the C runtime
                        // reads it: ATP2M13IX waits on 50000000000.
                        let read = number.unwrap_or(0).saturating_mul(10);
                        number = Some(read.saturating_add(digit as i32));
                        continue;
                    }
                    if let Some(n) = number.take() {
                        pieces.push(Piece::Number(n));
                    }
                    match ch {
                        '(' => pieces.push(Piece::Open),
                        ')' => pieces.push(Piece::Close),
                        ',' => pieces.push(Piece::Comma),
                        _ => {}
                    }
                }
                if let Some(n) = number {
                    pieces.push(Piece::Number(n));
                }
            }
        }
    }
    pieces
}

/// What a line does.
fn statement(pieces: &[Piece]) -> Statement {
    match pieces {
        [] => Statement::Nothing,
        [Piece::Keyword(IF), rest @ ..] => Statement::If(
            Reader {
                pieces: rest,
                at: 0,
            }
            .expression(0),
        ),
        [Piece::Keyword(ELSE), ..] => Statement::Else,
        [Piece::Keyword(ENDIF), ..] => Statement::End,
        [Piece::Keyword(INT | OBJ | POS), ..] => Statement::Nothing,
        [Piece::Variable(v), Piece::Keyword(SET), rest @ ..] => Statement::Set(
            *v,
            Reader {
                pieces: rest,
                at: 0,
            }
            .expression(0),
        ),
        _ => Statement::Do(Reader { pieces, at: 0 }.expression(0)),
    }
}

/// Reads expressions out of a line's pieces, by how tightly each operator binds.
struct Reader<'a> {
    pieces: &'a [Piece],
    at: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<Piece> {
        let piece = self.pieces.get(self.at).copied();
        self.at += 1;
        piece
    }

    fn peek(&self) -> Option<Piece> {
        self.pieces.get(self.at).copied()
    }

    /// An expression whose operators bind at least as tightly as `least`.
    fn expression(&mut self, least: u8) -> Expression {
        let mut left = self.single();
        while let Some(Piece::Keyword(operator)) = self.peek() {
            let Some(binds) = binding(operator).filter(|&binds| binds >= least) else {
                break;
            };
            self.at += 1;
            let right = self.expression(binds + 1);
            left = Expression::Both(operator, Box::new(left), Box::new(right));
        }
        left
    }

    fn single(&mut self) -> Expression {
        match self.next() {
            Some(Piece::Number(n)) => Expression::Number(n),
            Some(Piece::Variable(v)) => Expression::Variable(v),
            Some(Piece::Kind(kind)) => Expression::Kind(kind),
            Some(Piece::Speech(line)) => Expression::Speech(line),
            Some(Piece::Keyword(FALSE)) => Expression::Number(0),
            Some(Piece::Keyword(TRUE)) => Expression::Number(1),
            Some(Piece::Open) => {
                let inside = self.expression(0);
                if self.peek() == Some(Piece::Close) {
                    self.at += 1;
                }
                inside
            }
            Some(callee @ (Piece::Function(_) | Piece::Keyword(_))) => {
                let mut arguments = Vec::new();
                if self.peek() == Some(Piece::Open) {
                    self.at += 1;
                    while !matches!(self.peek(), None | Some(Piece::Close)) {
                        arguments.push(self.expression(0));
                        // A comma, or whatever else stands in the way, is passed over.
                        if !matches!(self.peek(), None | Some(Piece::Close)) {
                            self.at += 1;
                        }
                    }
                    self.at += 1;
                }
                Expression::Call(callee, arguments)
            }
            _ => Expression::Number(0),
        }
    }
}

/// How tightly an operator binds, if it is one: `||` least, then `&&`, the comparisons, `+`.
fn binding(keyword: u16) -> Option<u8> {
    match keyword {
        OR => Some(1),
        AND => Some(2),
        EQUAL | NOT_EQUAL | LESS | AT_LEAST | MORE | AT_MOST => Some(3),
        PLUS => Some(4),
        _ => None,
    }
}

// What of this goes into a saved game: see `crate::save`.
crate::save::saved! {
    enum Value { Number(a), Place(a, b), Thing(a) }
    enum Piece { Function(a), Keyword(a), Variable(a), Kind(a), Speech(a), Number(a), Open, Close, Comma }
    enum Expression { Number(a), Variable(a), Kind(a), Speech(a), Call(a, b), Both(a, b, c) }
    enum Statement { Nothing, If(a), Else, End, Set(a, b), Do(a) }
    struct Script { statements, variables }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_we_do_not_carry_out_is_warned_of_once_by_its_number() {
        let warning = first_unknown(Piece::Function(999)).unwrap();
        assert!(warning.contains("F999"), "{warning}");
        assert_eq!(first_unknown(Piece::Function(999)), None, "once");
        assert!(first_unknown(Piece::Keyword(999)).unwrap().contains("K999"));
        assert_eq!(first_unknown(Piece::Number(3)), None);
        let named = first_unknown(Piece::Function(SIDE_AI_ATTACK_OBJECT)).unwrap();
        assert!(named.contains("F73 SideAIAttackObject"), "{named}");
    }

    #[test]
    fn a_thing_finished_or_delivered_is_handed_to_the_script_that_waits_for_its_side_or_kind() {
        use Token::{Function as F, Keyword as K, Kind, Variable as V};
        // if (F41(0, <kind 7>, v1)) F54(v1, 250) endif; if (F40(3, v2)) F54(v2, 100) endif;
        // if (F39(2, v3)) F54(v3, 50) endif
        let lines = vec![
            vec![
                K(IF),
                text("("),
                F(EVENT_OBJECT_TYPE_CONSTRUCTED),
                text("(0,"),
                Kind(7),
                text(","),
                V(1),
                text("))"),
            ],
            vec![F(OBJECT_SET_HEALTH), text("("), V(1), text(",250)")],
            vec![K(ENDIF)],
            vec![
                K(IF),
                text("("),
                F(EVENT_OBJECT_CONSTRUCTED),
                text("(3,"),
                V(2),
                text("))"),
            ],
            vec![F(OBJECT_SET_HEALTH), text("("), V(2), text(",100)")],
            vec![K(ENDIF)],
            vec![
                K(IF),
                text("("),
                F(EVENT_OBJECT_DELIVERED),
                text("(2,"),
                V(3),
                text("))"),
            ],
            vec![F(OBJECT_SET_HEALTH), text("("), V(3), text(",50)")],
            vec![K(ENDIF)],
        ];
        let mut battle = Written {
            constructed: vec![(0, 5, 40), (0, 7, 41), (2, 7, 42)],
            ..Written::default()
        };
        Script::new(&lines).run(&mut battle);
        assert_eq!(
            battle.health,
            [(Some(41), 250)],
            "the player's of that kind, no other"
        );
        battle.constructed.push((3, 9, 43));
        battle.delivered.push((2, 44));
        Script::new(&lines).run(&mut battle);
        assert_eq!(
            battle.health[1..],
            [(Some(41), 250), (Some(43), 100), (Some(44), 50)]
        );
    }

    #[test]
    fn a_script_shows_its_timer_takes_it_away_and_shows_the_gifting_hint() {
        use Token::Function as F;
        let mut battle = Written::default();
        Script::new(&[vec![F(TIMER_MESSAGE), text("(3725)")]]).run(&mut battle);
        assert_eq!(battle.timer, Some(3725));
        Script::new(&[vec![F(TIMER_MESSAGE_REMOVE), text("()")]]).run(&mut battle);
        assert_eq!(battle.timer, None);
        Script::new(&[vec![F(GIFTING_MESSAGE), text("()")]]).run(&mut battle);
        assert_eq!(battle.gifting_hints, 1, "and the hint about gifting");
    }

    #[test]
    fn a_script_hears_which_thing_attacked_which_side() {
        use Token::{Function as F, Keyword as K, Variable as V};
        // v1 = 0; v2 = 0; if (F43(v5, 0)) v1 = 1 endif; if (F43(v5, 2)) v2 = 1 endif
        let asks = |side: &str, flag: u16| {
            vec![
                vec![
                    K(IF),
                    text("("),
                    F(EVENT_OBJECT_ATTACKS_SIDE),
                    text("("),
                    V(5),
                    text(&format!(",{side}))")),
                ],
                vec![V(flag), K(SET), text("1")],
                vec![K(ENDIF)],
            ]
        };
        let lines = [asks("0", 1), asks("2", 2)].concat();
        let mut script = Script::new(&lines);
        script.variables = vec![Value::Number(0); 5];
        script.variables.push(Value::Thing(Some(77)));
        let mut battle = Written {
            attacks: vec![(77, 2), (78, 0)],
            ..Written::default()
        };
        script.run(&mut battle);
        assert_eq!(script.variables[1].number(), 0, "not the player");
        assert_eq!(script.variables[2].number(), 1, "side 2");
    }

    #[test]
    fn a_script_has_a_carryall_bring_a_thing_and_keeps_it_or_a_factory_make_one() {
        use Token::{Function as F, Keyword as K, Kind, Variable as V};
        let lines = vec![vec![
            V(4),
            K(SET),
            F(CARRYALL_DELIVERY),
            text("(2,"),
            Kind(9),
            text(","),
            F(GET_SCRIPT_POINT),
            text("(7))"),
        ]];
        let mut battle = Written::default();
        let mut script = Script::new(&lines);
        script.run(&mut battle);
        assert_eq!(battle.carried_in, [(2, 9, (7.0, 0.0))]);
        Script::new(&[vec![F(BUILD_OBJECT), text("(3,"), Kind(11), text(")")]]).run(&mut battle);
        assert_eq!(battle.built, [(3, 11)], "and has a side's factory make one");
        let infect = vec![
            F(OBJECT_INFECT),
            text("("),
            V(4),
            text(","),
            Kind(13),
            text(",2)"),
        ];
        script.statements = vec![statement(&pieces(&infect))];
        script.run(&mut battle);
        assert_eq!(battle.infected, [(Some(901), 13, 2)], "and infects it");
        assert_eq!(script.variables[4], Value::Thing(Some(901)));
    }

    #[test]
    fn a_script_puts_down_crates_of_money_or_of_a_unit() {
        use Token::{Function as F, Kind};
        let point = |n: &str| vec![F(GET_SCRIPT_POINT), text(&format!("({n})"))];
        let lines = vec![
            [
                vec![F(NEW_CRATE_CASH), text("(")],
                point("4"),
                vec![text(")")],
            ]
            .concat(),
            [
                vec![F(NEW_CRATE_UNIT), text("(")],
                point("6"),
                vec![text(","), Kind(12), text(")")],
            ]
            .concat(),
        ];
        let mut battle = Written::default();
        Script::new(&lines).run(&mut battle);
        assert_eq!(
            battle.crates,
            [
                ((4.0, 0.0), CrateHolds::Cash),
                ((6.0, 0.0), CrateHolds::Unit(12))
            ]
        );
    }

    #[test]
    fn a_side_can_shun_worms_and_draw_them_again() {
        use Token::Function as F;
        let lines = vec![
            vec![F(SIDE_REPELS_WORMS), text("(2)")],
            vec![F(SIDE_ATTRACTS_WORMS), text("(1)")],
        ];
        let mut battle = Written::default();
        Script::new(&lines).run(&mut battle);
        assert_eq!(battle.attracting, [(2, false), (1, true)]);
    }

    #[test]
    fn tips_ai_worms_radar_deploying_colours_and_the_picture_in_picture_reach_the_battle() {
        use Token::{Function as F, Keyword as K, Variable as V};
        let point = |n: &str| vec![F(GET_SCRIPT_POINT), text(&format!("({n})"))];
        let lines = vec![
            [vec![V(13), K(SET)], point("13")].concat(),
            vec![
                V(1),
                K(SET),
                K(NEW_OBJECT_OFFSET_ORIENTATION),
                text("(0,"),
                Token::Kind(1),
                text(","),
                V(13),
                text(",0,0,0)"),
            ],
            // ObjectToolTip(v1, #72), as the missions mark an assassin.
            vec![
                F(OBJECT_TOOL_TIP),
                text("("),
                V(1),
                text(","),
                Token::Tip(72),
                text(")"),
            ],
            vec![F(SIDE_AI_CONTROL), text("(2)")],
            vec![F(FORCE_WORM_STRIKE), text("("), V(13), text(")")],
            vec![F(FORCE_WORM_STRIKE), text("("), V(30), text(")")],
            vec![F(RADAR_ENABLED), text("()")],
            vec![F(RADAR_ALERT), text("("), V(13), text(")")],
            vec![K(OBJECT_DEPLOY), text("("), V(1), text(")")],
            vec![K(SET_SIDE_COLOR), text("(2,6)")],
            // The picture-in-picture follows a thing, and is closed, the main camera left be.
            vec![K(PIP_RELEASE), text("()")],
            vec![
                F(CAMERA_TRACK_OBJECT + PIP_FROM_MAIN),
                text("("),
                V(1),
                text(")"),
            ],
            vec![K(PIP_RELEASE), text("()")],
        ];
        let mut battle = Written::default();
        Script::new(&lines).run(&mut battle);
        let thing = Some(1);
        assert_eq!(battle.tips, [(thing, 72)]);
        assert_eq!(battle.ai, [2]);
        assert_eq!(
            battle.worms,
            [(13.0, 0.0)],
            "a worm only where there is a place"
        );
        assert!(battle.radar);
        assert_eq!(battle.alerts, [(13.0, 0.0)]);
        assert_eq!(battle.deployed, [thing]);
        assert_eq!(battle.colors, [(2, 6)]);
        assert!(battle.shots.is_empty());
        assert_eq!(battle.pip_shots, [Shot::Follow(1)]);
        assert_eq!(battle.pip_released, 2);
    }

    #[test]
    fn declarations_are_not_run_as_calls() {
        use Token::{Keyword as K, Variable as V};
        let lines: Vec<Vec<Token>> = [INT, OBJ, POS]
            .into_iter()
            .map(|declare| vec![K(declare), text("("), V(0), text(")")])
            .collect();
        let script = Script::new(&lines);
        assert!(script.statements.iter().all(|s| *s == Statement::Nothing));
    }

    /// A battle that writes down what a script does in it.
    #[derive(Default)]
    struct Written {
        now: i32,
        sides: i32,
        placed: Vec<(i32, u16, (f32, f32), i32)>,
        brought: Vec<(i32, u16)>,
        said: Vec<u16>,
        paid: Vec<(i32, i32)>,
        won: bool,
        related: Vec<(i32, i32, Stance)>,
        turned: Vec<(Option<u32>, u16, i32)>,
        health: Vec<(Option<u32>, i32)>,
        scenes: Vec<bool>,
        shots: Vec<Shot>,
        pip_shots: Vec<Shot>,
        pip_released: usize,
        lost: bool,
        sent: Vec<(i32, (f32, f32))>,
        hunting: Vec<i32>,
        removed: Vec<Option<u32>>,
        sold: Vec<Option<u32>>,
        attacking: Vec<(i32, Option<u32>)>,
        leaving: Vec<i32>,
        guarding: Vec<(i32, Option<u32>)>,
        running_about: Vec<i32>,
        threats: Vec<(u16, i32)>,
        hunting_towards: Vec<(i32, i32)>,
        uncovered: Vec<((f32, f32), i32)>,
        covered: Vec<((f32, f32), i32)>,
        all_uncovered: bool,
        nuked: Vec<Option<i32>>,
        reinforced: Vec<(i32, i32)>,
        ranks: u32,
        frozen: Vec<bool>,
        handed: Vec<(i32, i32)>,
        changed: Vec<(Option<u32>, i32)>,
        detonated: Vec<Option<u32>>,
        entrances: Vec<(f32, f32)>,
        drawn: u32,
        tips: Vec<(Option<u32>, u16)>,
        ai: Vec<i32>,
        worms: Vec<(f32, f32)>,
        behaviours: Vec<(i32, Behaviour)>,
        encounters: Vec<(i32, bool)>,
        entering: Vec<(i32, Option<u32>)>,
        shuffling: Vec<i32>,
        frigates: Vec<(i32, (f32, f32), Vec<u16>)>,
        attracting: Vec<(i32, bool)>,
        radar: bool,
        alerts: Vec<(f32, f32)>,
        deployed: Vec<Option<u32>>,
        colors: Vec<(i32, i32)>,
        /// What was finished: whose, of what kind, and which thing.
        constructed: Vec<(i32, u16, u32)>,
        /// What was delivered: whose, and which thing.
        delivered: Vec<(i32, u32)>,
        timer: Option<i32>,
        gifting_hints: u32,
        /// Who hurt something of which side's.
        attacks: Vec<(u32, i32)>,
        crates: Vec<((f32, f32), CrateHolds)>,
        carried_in: Vec<(i32, u16, (f32, f32))>,
        built: Vec<(i32, u16)>,
        infected: Vec<(Option<u32>, u16, i32)>,
    }

    impl Battle for Written {
        fn delivered(&self, side: i32) -> Option<u32> {
            let found = self.delivered.iter().find(|&&(of, _)| of == side);
            found.map(|&(_, thing)| thing)
        }
        fn timer(&mut self, seconds: Option<i32>) {
            self.timer = seconds;
        }
        fn gifting_message(&mut self) {
            self.gifting_hints += 1;
        }
        fn attacked(&self, thing: Option<u32>, side: i32) -> bool {
            thing.is_some_and(|thing| self.attacks.contains(&(thing, side)))
        }
        fn new_crate(&mut self, at: (f32, f32), unit: CrateHolds) {
            self.crates.push((at, unit));
        }
        fn build(&mut self, side: i32, kind: u16) {
            self.built.push((side, kind));
        }
        fn infect(&mut self, thing: Option<u32>, kind: u16, side: i32) {
            self.infected.push((thing, kind, side));
        }
        fn carryall_delivery(&mut self, side: i32, kind: u16, to: (f32, f32)) -> Option<u32> {
            self.carried_in.push((side, kind, to));
            Some(900 + self.carried_in.len() as u32)
        }
        fn constructed(&self, side: i32, kind: Option<u16>) -> Option<u32> {
            let found = self
                .constructed
                .iter()
                .find(|&&(of, is, _)| of == side && kind.is_none_or(|kind| kind == is));
            found.map(|&(_, _, thing)| thing)
        }
        fn now(&self) -> i32 {
            self.now
        }
        fn new_side(&mut self) -> i32 {
            self.sides += 1;
            self.sides
        }
        fn base(&self, side: i32) -> (f32, f32) {
            (100.0 * side as f32, 0.0)
        }
        fn enemy_base(&self) -> (f32, f32) {
            (1000.0, 1000.0)
        }
        fn script_point(&self, number: i32) -> (f32, f32) {
            (number as f32, 0.0)
        }
        fn entrances(&self) -> Vec<(f32, f32)> {
            self.entrances.clone()
        }
        fn random(&mut self) -> u32 {
            self.drawn = self.drawn.wrapping_add(7);
            self.drawn
        }
        fn place(&mut self, side: i32, kind: u16, at: (f32, f32), facing: i32) -> Option<u32> {
            self.placed.push((side, kind, at, facing));
            Some(self.placed.len() as u32)
        }
        fn bring(&mut self, side: i32, kind: u16, _: (f32, f32)) -> Option<u32> {
            self.brought.push((side, kind));
            None
        }
        fn left(&self, _: i32) -> i32 {
            3
        }
        fn near_each_other(&self, a: Option<u32>, b: Option<u32>, more: f32) -> bool {
            a.is_some() && b.is_some() && more == 160.0
        }
        fn near_base(&self, of: Near, side: i32, within: f32) -> bool {
            within == 224.0 && side == 1 && matches!(of, Near::Thing(Some(2)) | Near::Side(3))
        }
        fn side_near(&self, side: i32, (x, z): (f32, f32), within: f32) -> bool {
            side == 2 && x.hypot(z) < within
        }
        fn destroyed(&self, thing: Option<u32>) -> bool {
            thing == Some(1)
        }
        fn say(&mut self, line: u16) {
            self.said.push(line);
        }
        fn pay(&mut self, side: i32, money: i32) {
            self.paid.push((side, money));
        }
        fn cash(&self, side: i32) -> i32 {
            let paid = self.paid.iter().filter(|&&(to, _)| to == side);
            paid.map(|&(_, money)| money).sum()
        }
        fn set_cash(&mut self, side: i32, money: i32) {
            self.paid.retain(|&(to, _)| to != side);
            self.paid.push((side, money));
        }
        fn win(&mut self) {
            self.won = true;
        }
        fn relate(&mut self, a: i32, b: i32, stance: Stance) {
            self.related.push((a, b, stance));
        }
        fn turn_into(&mut self, thing: Option<u32>, kind: u16, side: i32) -> Option<u32> {
            self.turned.push((thing, kind, side));
            thing
        }
        fn set_health(&mut self, thing: Option<u32>, health: i32) {
            self.health.push((thing, health));
        }
        fn sees(&self, seen: i32, by: i32) -> bool {
            (seen, by) == (1, 0)
        }
        fn sees_kind(&self, kind: u16, by: i32) -> bool {
            (kind, by) == (4, 0)
        }
        fn scene(&mut self, playing: bool) {
            self.scenes.push(playing);
        }
        fn freeze(&mut self, frozen: bool) {
            self.frozen.push(frozen);
        }
        fn uncover(&mut self, at: (f32, f32), squares: i32) {
            self.uncovered.push((at, squares));
        }
        fn cover(&mut self, at: (f32, f32), squares: i32) {
            self.covered.push((at, squares));
        }
        fn uncover_all(&mut self) {
            self.all_uncovered = true;
        }
        fn nuke(&mut self, side: Option<i32>) {
            self.nuked.push(side);
        }
        fn set_reinforcements(&mut self, side: i32, share: i32) {
            self.reinforced.push((side, share));
        }
        fn raise_rank(&mut self, thing: Option<u32>) -> bool {
            let raised = thing.is_some() && self.ranks < 3;
            self.ranks += u32::from(raised);
            raised
        }
        fn hand_over(&mut self, from: i32, to: i32) {
            self.handed.push((from, to));
        }
        fn change_side(&mut self, thing: Option<u32>, to: i32) {
            self.changed.push((thing, to));
        }
        fn detonate(&mut self, thing: Option<u32>) {
            self.detonated.push(thing);
        }
        fn is_carried(&self, thing: Option<u32>) -> bool {
            thing == Some(2)
        }
        fn lose(&mut self) {
            self.lost = true;
        }
        fn count(&self, side: i32, kind: u16) -> i32 {
            side * 10 + i32::from(kind)
        }
        fn health(&self, thing: Option<u32>) -> Option<(f32, f32)> {
            (thing == Some(2)).then_some((300.0, 600.0))
        }
        fn reached(&self, thing: Option<u32>, side: i32) -> bool {
            thing == Some(2) && side == 0
        }
        fn buildings_left(&self, side: i32) -> i32 {
            side + 3
        }
        fn arrived(&self, side: i32) -> bool {
            side == 2
        }
        fn has_lost(&self, side: i32) -> bool {
            side == 3
        }
        fn send(&mut self, side: i32, to: (f32, f32)) {
            self.sent.push((side, to));
        }
        fn hunt(&mut self, side: i32) {
            self.hunting.push(side);
        }
        fn stop(&mut self, side: i32) {
            self.hunting.retain(|&hunting| hunting != side);
        }
        fn hunt_towards(&mut self, side: i32, quarry: i32) {
            self.hunting_towards.push((side, quarry));
        }
        fn attack(&mut self, side: i32, thing: Option<u32>) {
            self.attacking.push((side, thing));
        }
        fn exit_map(&mut self, side: i32) {
            self.leaving.push(side);
        }
        fn behave(&mut self, side: i32, behaviour: Behaviour) {
            self.behaviours.push((side, behaviour));
        }
        fn encounter(&mut self, side: i32, attack: bool) {
            self.encounters.push((side, attack));
        }
        fn enter_building(&mut self, side: i32, building: Option<u32>) {
            self.entering.push((side, building));
        }
        fn shuffle(&mut self, side: i32) {
            self.shuffling.push(side);
        }
        fn frigate_delivery(&mut self, side: i32, at: (f32, f32), kinds: Vec<u16>) {
            self.frigates.push((side, at, kinds));
        }
        fn guard(&mut self, side: i32, thing: Option<u32>) {
            self.guarding.push((side, thing));
        }
        fn run_about(&mut self, side: i32) {
            self.running_about.push(side);
        }
        fn set_threat(&mut self, kind: u16, threat: i32) {
            self.threats.push((kind, threat));
        }
        fn remove(&mut self, thing: Option<u32>) {
            self.removed.push(thing);
        }
        fn sell(&mut self, thing: Option<u32>) {
            self.sold.push(thing);
        }
        fn camera(&mut self, lens: Lens, shot: Shot) {
            match lens {
                Lens::Main => self.shots.push(shot),
                Lens::Pip => self.pip_shots.push(shot),
            }
        }
        fn release_pip(&mut self) {
            self.pip_released += 1;
        }
        fn set_tip(&mut self, thing: Option<u32>, tip: u16) {
            self.tips.push((thing, tip));
        }
        fn ai_control(&mut self, side: i32) {
            self.ai.push(side);
        }
        fn worm_strike(&mut self, at: (f32, f32)) {
            self.worms.push(at);
        }
        fn attract_worms(&mut self, side: i32, attract: bool) {
            self.attracting.push((side, attract));
        }
        fn radar_on(&mut self) {
            self.radar = true;
        }
        fn raise_radar_alert(&mut self, at: (f32, f32)) {
            self.alerts.push(at);
        }
        fn deploy(&mut self, thing: Option<u32>) {
            self.deployed.push(thing);
        }
        fn set_color(&mut self, side: i32, color: i32) {
            self.colors.push((side, color));
        }
        fn camera_is(&self, lens: Lens, doing: Doing) -> bool {
            match doing {
                Doing::Scrolling if lens == Lens::Main => {
                    matches!(self.shots.last(), Some(Shot::ScrollTo(..)))
                }
                _ => false,
            }
        }
    }

    fn text(text: &str) -> Token {
        Token::Text(text.to_string())
    }

    #[test]
    fn a_battle_ends_won_or_lost_as_told_and_counts_a_sides_things_of_a_kind() {
        use Token::{Function as F, Keyword as K, Kind, Variable as V};
        let mut won = Written::default();
        Script::new(&[vec![F(END_GAME_WIN), text("()")]]).run(&mut won);
        assert!(won.won && !won.lost);
        // An objective met or failed ends nothing: ATP1M1FR's is so as the battle starts.
        for outcome in [TRUE, FALSE] {
            let mut going_on = Written::default();
            let told = [F(MISSION_OUTCOME), text("("), K(outcome), text(")")];
            Script::new(&[told.to_vec()]).run(&mut going_on);
            assert!(!going_on.won && !going_on.lost);
        }
        let mut lost = Written::default();
        Script::new(&[vec![F(END_GAME_LOSE), text("()")]]).run(&mut lost);
        assert!(lost.lost && !lost.won);
        // v1 = F37(2, <kind 4>)
        let lines = vec![vec![
            V(1),
            K(SET),
            F(SIDE_OBJECT_COUNT),
            text("(2,"),
            Kind(4),
            text(")"),
        ]];
        let mut script = Script::new(&lines);
        script.run(&mut Written::default());
        assert_eq!(script.variables[1], Value::Number(24));
    }

    #[test]
    fn the_tutorials_calls_ask_the_battle_of_health_beacons_sides_and_its_end() {
        use Token::{Function as F, Keyword as K, Kind, Variable as V};
        let put = |variable: u16| {
            let open = text("(0,");
            let rest = [text(","), F(GET_SCRIPT_POINT), text("(1),0,0,0)")];
            [
                vec![
                    V(variable),
                    K(SET),
                    K(NEW_OBJECT_OFFSET_ORIENTATION),
                    open,
                    Kind(1),
                ],
                rest.to_vec(),
            ]
            .concat()
        };
        let set = |variable: u16, call: Vec<Token>| [vec![V(variable), K(SET)], call].concat();
        let lines = vec![
            put(0),
            put(1),
            set(2, vec![F(OBJECT_GET_HEALTH), text("("), V(1), text(")")]),
            set(3, vec![F(OBJECT_MAX_HEALTH), text("("), V(1), text(")")]),
            set(
                4,
                vec![
                    F(OBJECT_NEAR_TO_SIDE),
                    text("("),
                    V(1),
                    text(","),
                    F(GET_PLAYER_SIDE),
                    text("())"),
                ],
            ),
            set(5, vec![F(SIDE_BUILDING_COUNT), text("(2)")]),
            set(6, vec![F(SIDE_AI_DONE), text("(2)")]),
            set(
                7,
                vec![
                    F(EVENT_SIDE_ATTACKS_SIDE),
                    text("("),
                    F(GET_PLAYER_SIDE),
                    text("(),3)"),
                ],
            ),
            vec![
                F(SIDE_AI_MOVE),
                text("(2,"),
                F(GET_SCRIPT_POINT),
                text("(4))"),
            ],
            vec![F(SIDE_AI_AGGRESSIVE), text("(4)")],
            vec![F(SIDE_AI_AGGRESSIVE), text("(5)")],
            vec![F(SIDE_AI_STOP), text("(5)")],
            vec![F(SIDE_AI_ATTACK_OBJECT), text("(3,"), V(1), text(")")],
            vec![F(SIDE_AI_EXIT_MAP), text("(6)")],
            vec![F(SIDE_AI_GUARD_OBJECT), text("(7,"), V(0), text(")")],
            vec![F(SIDE_AI_AGGRESSIVE_TOWARDS), text("(8,2)")],
            vec![F(SIDE_AI_HEADLESS_CHICKEN), text("(9)")],
            vec![K(SET_THREAT_LEVEL), text("("), Kind(4), text(",100)")],
            vec![K(OBJECT_SELL), text("("), V(0), text(")")],
            vec![K(OBJECT_REMOVE), text("("), V(1), text(")")],
            set(8, vec![K(SET_VALUE), text("(11)")]),
            set(9, vec![K(OBJECT_IS_CARRIED), text("("), V(1), text(")")]),
            set(
                11,
                vec![
                    F(OBJECT_NEAR_TO_OBJECT),
                    text("("),
                    V(0),
                    text(","),
                    V(1),
                    text(")"),
                ],
            ),
            set(10, vec![K(OBJECT_IS_CARRIED), text("("), V(0), text(")")]),
            vec![F(END_GAME_WIN), text("()")],
        ];
        let mut battle = Written::default();
        let mut script = Script::new(&lines);
        script.run(&mut battle);
        let numbers: Vec<Value> = (2..=11).map(|v| script.variables[v]).collect();
        let n = Value::Number;
        assert_eq!(
            numbers,
            [
                n(300),
                n(600),
                n(1),
                n(5),
                n(1),
                n(1),
                n(11),
                n(1),
                n(0),
                n(1)
            ]
        );
        assert_eq!(battle.sent, [(2, battle.script_point(4))]);
        assert_eq!(battle.hunting, [4]);
        assert_eq!(battle.attacking, [(3, Some(2))]);
        assert_eq!(battle.leaving, [6]);
        assert_eq!(battle.guarding, [(7, Some(1))]);
        assert_eq!(battle.hunting_towards, [(8, 2)]);
        assert_eq!(battle.running_about, [9]);
        assert_eq!(battle.threats, [(4, 100)]);
        assert_eq!(battle.sold, [Some(1)]);
        assert_eq!(battle.removed, [Some(2)]);
        assert!(battle.won, "the tutorial done");
    }

    #[test]
    fn a_script_sets_a_sides_behaviour_and_encounters_sends_it_into_a_building_or_shuffling_and_has_a_frigate_deliver()
     {
        use Token::{Function as F, Variable as V};
        let lines = vec![
            vec![F(SIDE_AI_BEHAVIOUR_AGGRESSIVE), text("(1)")],
            vec![F(SIDE_AI_BEHAVIOUR_RETREAT), text("(1)")],
            vec![F(SIDE_AI_BEHAVIOUR_NORMAL), text("(2)")],
            vec![F(SIDE_AI_BEHAVIOUR_DEFENSIVE), text("(3)")],
            vec![F(SIDE_AI_ENCOUNTER_IGNORE), text("(4)")],
            vec![F(SIDE_AI_ENCOUNTER_ATTACK), text("(5)")],
            vec![F(SIDE_AI_ENTER_BUILDING), text("(6,"), V(0), text(")")],
            vec![F(SIDE_AI_SHUFFLE), text("(7)")],
            vec![
                F(DELIVERY),
                text("(8,"),
                F(GET_SCRIPT_POINT),
                text("(2),"),
                Token::Kind(4),
                text(","),
                Token::Kind(4),
                text(","),
                Token::Kind(9),
                text(")"),
            ],
        ];
        let mut battle = Written::default();
        let mut script = Script::new(&lines);
        script.variables.push(Value::Thing(Some(3)));
        script.run(&mut battle);
        use Behaviour::{Aggressive, Defensive, Normal, Retreat};
        assert_eq!(
            battle.behaviours,
            [(1, Aggressive), (1, Retreat), (2, Normal), (3, Defensive)]
        );
        assert_eq!(battle.encounters, [(4, false), (5, true)]);
        assert_eq!(battle.entering, [(6, Some(3))]);
        assert_eq!(battle.shuffling, [7]);
        assert_eq!(
            battle.frigates,
            [(8, battle.script_point(2), vec![4, 4, 9])]
        );
        assert_eq!(
            battle.ai,
            [1, 1, 2, 3, 4, 5, 6, 7],
            "each order hands its side over"
        );
    }

    #[test]
    fn a_script_asks_for_the_maps_entrances_by_side_number_and_how_far_from_a_place() {
        use Token::{Function as F, Keyword as K, Variable as V};
        let set = |variable: u16, call: Vec<Token>| [vec![V(variable), K(SET)], call].concat();
        let point = vec![F(GET_SCRIPT_POINT), text("(990)")];
        let lines = vec![
            set(1, vec![F(GET_ENTRANCE_POINT), text("(1)")]),
            set(2, vec![F(GET_EXIT_POINT), text("(1)")]),
            set(3, vec![F(GET_ENTRANCE_POINT_BY_INDEX), text("(2)")]),
            set(4, vec![F(GET_ENTRANCE_POINT_BY_INDEX), text("(5)")]),
            set(
                5,
                [vec![F(GET_ENTRANCE_NEAR_TO_POS), text("(")], point.clone()].concat(),
            ),
            set(
                6,
                [vec![F(GET_ENTRANCE_FAR_FROM_POS), text("(")], point.clone()].concat(),
            ),
            set(
                7,
                [vec![K(GET_NEUTRAL_EXIT_POINT), text("(")], point].concat(),
            ),
        ];
        let mut battle = Written {
            entrances: vec![(0.0, 500.0), (150.0, 0.0), (1000.0, 0.0)],
            ..Written::default()
        };
        let mut script = Script::new(&lines);
        script.run(&mut battle);
        let p = |x, z| Value::Place(x, z);
        assert_eq!(
            script.variables[1..=7],
            [
                p(150.0, 0.0),
                p(1000.0, 0.0),
                p(1000.0, 0.0),
                p(0.0, 500.0),
                p(1000.0, 0.0),
                p(0.0, 500.0),
                p(0.0, 500.0)
            ],
            "side 1's base is at (100, 0)"
        );
        // A map without entrances gives the place asked about.
        let mut script = Script::new(&lines);
        script.run(&mut Written::default());
        assert_eq!(script.variables[1], p(100.0, 0.0));
    }

    #[test]
    fn a_random_number_is_below_the_one_given_and_nothing_to_divide_by_gives_naught() {
        use Token::{Function as F, Keyword as K, Variable as V};
        // v1 = Random(5); v2 = Random(5); v3 = Random(0); v4 = Random(3000) + 100
        let lines = vec![
            vec![V(1), K(SET), F(RANDOM), text("(5)")],
            vec![V(2), K(SET), F(RANDOM), text("(5)")],
            vec![V(3), K(SET), F(RANDOM), text("(0)")],
            vec![
                V(4),
                K(SET),
                F(RANDOM),
                text("(3000)"),
                K(PLUS),
                text("100"),
            ],
        ];
        let mut script = Script::new(&lines);
        script.run(&mut Written::default());
        let n = Value::Number;
        assert_eq!(script.variables[1..=4], [n(2), n(4), n(0), n(128)]);
    }

    #[test]
    fn an_air_strike_brings_each_aircraft_after_its_target_and_is_done_once_none_is_left() {
        use Token::{Function as F, Keyword as K, Variable as V};
        // AirStrike(2,GetEntrancePoint(1),0,Gunship,Gunship), as ATP1D18GN calls one in.
        let lines = vec![
            vec![
                K(AIR_STRIKE),
                text("(2,"),
                F(GET_ENTRANCE_POINT),
                text("(1),0,"),
                Token::Kind(7),
                text(","),
                Token::Kind(7),
                text(")"),
            ],
            vec![V(1), K(SET), K(AIR_STRIKE_DONE), text("(2)")],
            vec![V(2), K(SET), K(NORMAL_CONDITION_LOSE), text("(0)")],
        ];
        let mut battle = Written::default();
        let mut script = Script::new(&lines);
        script.run(&mut battle);
        assert_eq!(battle.brought, [(2, 7), (2, 7)]);
        let enemies = [(2, 0, Stance::Enemy), (0, 2, Stance::Enemy)];
        assert_eq!(battle.related, enemies, "whatever they were before");
        assert_eq!(battle.hunting_towards, [(2, 0)]);
        let n = Value::Number;
        assert_eq!(script.variables[1..=2], [n(0), n(0)], "three are left");
    }

    #[test]
    fn set_reinforcements_sets_a_sides_share_of_its_reinforcements() {
        use Token::Function as F;
        // SetReinforcements(GetEnemySide(),60), as ATP1D12GN has it.
        let lines = vec![vec![
            F(SET_REINFORCEMENTS),
            text("("),
            F(GET_ENEMY_SIDE),
            text("(),60)"),
        ]];
        let mut battle = Written::default();
        Script::new(&lines).run(&mut battle);
        assert_eq!(battle.reinforced, [(SOMEONE_SIDE, 60)]);
    }

    #[test]
    fn a_sides_money_is_added_to_asked_of_as_cash_or_spice_and_set_only_at_the_start() {
        use Token::{Function as F, Keyword as K, Variable as V};
        let lines = vec![
            vec![F(ADD_SIDE_CASH), text("(1,500)")],
            vec![F(ADD_SIDE_CASH), text("(1,250)")],
            vec![V(1), K(SET), F(GET_SIDE_CASH), text("(1)")],
            vec![K(SET_SIDE_CASH), text("(1,100)")],
            vec![V(2), K(SET), F(GET_SIDE_SPICE), text("(1)")],
        ];
        let mut script = Script::new(&lines);
        let mut battle = Written::default();
        script.run(&mut battle);
        let n = Value::Number;
        assert_eq!(script.variables[1..=2], [n(750), n(100)]);
        battle.now = 1;
        script.run(&mut battle);
        assert_eq!(
            script.variables[1..=2],
            [n(850), n(850)],
            "set only at the start"
        );
    }

    #[test]
    fn a_squares_place_is_its_corner_in_the_worlds_units() {
        use Token::{Keyword as K, Variable as V};
        let lines = vec![vec![V(1), K(SET), K(SET_TILE_POS), text("(141,132)")]];
        let mut script = Script::new(&lines);
        script.run(&mut Written::default());
        assert_eq!(
            script.variables[1],
            Value::Place(141.0 * 32.0, 132.0 * 32.0)
        );
    }

    #[test]
    fn a_side_is_near_a_place_within_five_squares() {
        use Token::{Function as F, Keyword as K, Variable as V};
        let near = |side: &str, point: &str| {
            vec![
                V(1),
                K(SET),
                F(SIDE_NEAR_TO_POINT),
                text(&format!("({side},")),
                F(GET_SCRIPT_POINT),
                text(&format!("({point}))")),
            ]
        };
        let asked = |line: Vec<Token>| {
            let mut script = Script::new(&[line]);
            script.run(&mut Written::default());
            script.variables[1]
        };
        // The side's things stand at (0, 0) and the point is that many units along.
        assert_eq!(asked(near("2", "159")), Value::Number(1));
        assert_eq!(asked(near("2", "160")), Value::Number(0));
        assert_eq!(asked(near("1", "0")), Value::Number(0));
    }

    #[test]
    fn a_things_veterancy_is_raised_by_so_many_levels_as_far_as_it_goes() {
        use Token::{Keyword as K, Kind, Variable as V};
        let lines = vec![
            vec![
                V(1),
                K(SET),
                K(NEW_OBJECT_OFFSET_ORIENTATION),
                text("(0,"),
                Kind(1),
                text(","),
                V(2),
                text(",0,0,0)"),
            ],
            vec![K(SET_VETERANCY), text("("), V(1), text(",2)")],
            vec![K(SET_VETERANCY), text("("), V(1), text(",0)")],
            vec![K(SET_VETERANCY), text("("), V(1), text(",5)")],
        ];
        let mut battle = Written::default();
        Script::new(&lines).run(&mut battle);
        assert_eq!(battle.ranks, 3, "two, none, then the one left");
    }

    #[test]
    fn a_side_is_visible_to_another_whose_things_see_any_of_its_own() {
        use Token::{Function as F, Keyword as K, Variable as V};
        let asked = |a: &str, b: &str| {
            let line = vec![
                V(1),
                K(SET),
                F(SIDE_VISIBLE_TO_SIDE),
                text(&format!("({a},{b})")),
            ];
            let mut script = Script::new(&[line]);
            script.run(&mut Written::default());
            script.variables[1]
        };
        // The written battle has side 1 in sight of the player's, and a thing of kind 4.
        assert_eq!(asked("1", "0"), Value::Number(1));
        assert_eq!(asked("0", "1"), Value::Number(0));
        let kind_seen = |kind: u16| {
            let line = vec![
                V(1),
                K(SET),
                F(OBJECT_TYPE_VISIBLE_TO_SIDE),
                text("("),
                Token::Kind(kind),
                text(","),
                F(GET_PLAYER_SIDE),
                text("())"),
            ];
            let mut script = Script::new(&[line]);
            script.run(&mut Written::default());
            script.variables[1]
        };
        assert_eq!(kind_seen(4), Value::Number(1));
        assert_eq!(kind_seen(5), Value::Number(0));
    }

    #[test]
    fn a_thing_or_a_side_is_near_a_sides_base_within_seven_squares() {
        use Token::{Function as F, Keyword as K, Variable as V};
        let set = |variable: u16, call: Vec<Token>| [vec![V(variable), K(SET)], call].concat();
        let place = |variable: u16| {
            set(
                variable,
                vec![
                    K(NEW_OBJECT_OFFSET_ORIENTATION),
                    text("(0,"),
                    Token::Kind(1),
                    text(",0,0,0,0)"),
                ],
            )
        };
        let lines = vec![
            place(1),
            place(2),
            set(
                3,
                vec![F(OBJECT_NEAR_TO_SIDE_BASE), text("("), V(2), text(",1)")],
            ),
            set(
                4,
                vec![F(OBJECT_NEAR_TO_SIDE_BASE), text("("), V(1), text(",1)")],
            ),
            set(5, vec![F(SIDE_NEAR_TO_SIDE_BASE), text("(3,1)")]),
            set(6, vec![F(SIDE_NEAR_TO_SIDE_BASE), text("(3,2)")]),
        ];
        let mut script = Script::new(&lines);
        script.run(&mut Written::default());
        let n = Value::Number;
        assert_eq!(script.variables[3..=6], [n(1), n(0), n(1), n(0)]);
    }

    #[test]
    fn a_break_point_does_nothing_and_is_not_warned_of() {
        use Token::Keyword as K;
        let mut battle = Written::default();
        Script::new(&[vec![K(BREAK_POINT), text("()")]]).run(&mut battle);
        assert!(battle.said.is_empty() && battle.shots.is_empty() && !battle.won);
        assert!(
            first_unknown(Piece::Keyword(BREAK_POINT)).is_some(),
            "not warned of yet"
        );
    }

    #[test]
    fn a_game_is_never_the_co_op_campaign() {
        use Token::{Function as F, Keyword as K, Variable as V};
        let lines = vec![
            vec![V(1), K(SET), F(MULTIPLAYER), text("()")],
            vec![V(2), K(SET), F(GET_SECOND_PLAYER_SIDE), text("()")],
            vec![V(3), K(SET), K(GET_NEUTRAL_SIDE), text("()")],
        ];
        let mut script = Script::new(&lines);
        script.run(&mut Written::default());
        assert_eq!(script.variables[1], Value::Number(0));
        assert_eq!(script.variables[2], Value::Number(0), "the player's side");
        assert_eq!(
            script.variables[3],
            Value::Number(15),
            "the last of sixteen"
        );
    }

    #[test]
    fn the_comparisons_go_by_their_numbers_from_equal_to_less() {
        use Token::{Keyword as K, Variable as V};
        let compare = |left: &str, operator: u16, right: &str| {
            let lines = vec![vec![V(1), K(SET), text(left), K(operator), text(right)]];
            let mut script = Script::new(&lines);
            script.run(&mut Written::default());
            script.variables[1]
        };
        let truth = |holds: bool| Value::Number(i32::from(holds));
        for (left, right) in [("1", "1"), ("2", "1"), ("1", "2")] {
            let (a, b): (i32, i32) = (left.parse().unwrap(), right.parse().unwrap());
            assert_eq!(compare(left, AT_LEAST, right), truth(a >= b));
            assert_eq!(compare(left, MORE, right), truth(a > b));
            assert_eq!(compare(left, AT_MOST, right), truth(a <= b));
            assert_eq!(compare(left, LESS, right), truth(a < b));
            assert_eq!(compare(left, NOT_EQUAL, right), truth(a != b));
        }
        assert_eq!((NOT_EQUAL, AT_MOST, LESS), (169, 171, 173));
    }

    #[test]
    fn a_first_battles_opening_scene_has_the_camera_look_glide_circle_and_come_back() {
        use Token::{Function as F, Keyword as K, Variable as V};
        // As the houses' first battles have it: K131(); F100(v13); F112(); F101(v16,50);
        // F105(2,1); F113(60); K132(); and the camera sent to a thing gone does nothing.
        let point = |n: &str| vec![F(GET_SCRIPT_POINT), text(&format!("({n})"))];
        let lines = vec![
            [vec![V(13), K(SET)], point("13")].concat(),
            [vec![V(16), K(SET)], point("16")].concat(),
            vec![K(FREEZE_GAME), text("()")],
            vec![K(DISABLE_UI), text("()")],
            vec![F(CAMERA_LOOK_AT_POINT), text("("), V(13), text(")")],
            vec![F(CAMERA_STORE), text("()")],
            vec![F(CAMERA_PAN_TO_POINT), text("("), V(16), text(",50)")],
            vec![F(CAMERA_START_ROTATE), text("(2,1)")],
            vec![F(CAMERA_STOP_ROTATE), text("()")],
            vec![F(CAMERA_ZOOM_TO), text("(60,20)")],
            vec![F(CAMERA_SCROLL_TO_POINT), text("("), V(13), text(",30)")],
            vec![V(40), K(SET), F(CAMERA_IS_SCROLLING), text("()")],
            vec![V(41), K(SET), F(CAMERA_IS_PANNING), text("()")],
            vec![V(42), K(SET), F(CAMERA_IS_SPINNING), text("()")],
            vec![F(CAMERA_RESTORE), text("(60)")],
            vec![K(ENABLE_UI), text("()")],
            vec![K(UN_FREEZE_GAME), text("()")],
            vec![F(PIP_CAMERA_LOOK_AT_POINT), text("("), V(20), text(")")],
            vec![
                F(CAMERA_PAN_TO_POINT + PIP_FROM_MAIN),
                text("("),
                V(13),
                text(",80)"),
            ],
            // As the tutorial's opening: v1 = K139(...); F107(v1); ... F108(); and the camera
            // sent after a thing there is not does nothing.
            vec![
                V(1),
                K(SET),
                K(NEW_OBJECT_OFFSET_ORIENTATION),
                text("(0,"),
                Token::Kind(1),
                text(","),
                V(13),
                text(",0,0,0)"),
            ],
            vec![F(CAMERA_TRACK_OBJECT), text("("), V(1), text(")")],
            vec![F(CAMERA_STOP_TRACK), text("()")],
            vec![F(CAMERA_TRACK_OBJECT), text("("), V(30), text(")")],
            // F97(v13,20), as the tutorial shows its beacon; F98(v16,8); F99().
            vec![F(REMOVE_SHROUD), text("("), V(13), text(",20)")],
            vec![F(REPLACE_SHROUD), text("("), V(16), text(",8)")],
            vec![F(REMOVE_MAP_SHROUD), text("()")],
            vec![F(SIDE_NUKE), text("(3)")],
            vec![F(SIDE_NUKE_ALL), text("()")],
            // F91(v18, F14()), as the Atreides' Heighliner hands its Mongooses over.
            vec![F(SIDE_CHANGE_SIDE), text("(2,0)")],
            // F53(v1, 3): the harvester is side 3's.
            vec![F(OBJECT_CHANGE_SIDE), text("("), V(1), text(",3)")],
            // F56(v1, <kind 4>): the harvester blown up.
            vec![
                F(OBJECT_DETONATE),
                text("("),
                V(1),
                text(","),
                Token::Kind(4),
                text(")"),
            ],
        ];
        let mut battle = Written::default();
        let mut script = Script::new(&lines);
        script.run(&mut battle);
        let n = Value::Number;
        assert_eq!(script.variables[40..=42], [n(1), n(0), n(0)], "scrolling");
        assert_eq!(battle.scenes, [true, false]);
        assert_eq!(battle.frozen, [true, false]);
        assert_eq!(
            battle.shots,
            [
                Shot::LookAt((13.0, 0.0)),
                Shot::Keep,
                Shot::GlideTo((16.0, 0.0), 50),
                Shot::Circle(2, 1),
                Shot::StopCircling,
                Shot::ZoomTo(60, 20),
                Shot::ScrollTo((13.0, 0.0), 30),
                Shot::GlideBack(60),
                Shot::Follow(1),
                Shot::StopFollowing,
            ]
        );
        assert_eq!(
            battle.pip_shots,
            [Shot::GlideTo((13.0, 0.0), 80)],
            "the picture-in-picture's camera glides, the main one stays"
        );
        assert_eq!(battle.uncovered, [((13.0, 0.0), 20)]);
        assert_eq!(battle.covered, [((16.0, 0.0), 8)]);
        assert!(battle.all_uncovered);
        assert_eq!(battle.nuked, [Some(3), None]);
        assert_eq!(battle.handed, [(2, 0)]);
        assert_eq!(battle.changed, [(Some(1), 3)]);
        assert_eq!(battle.detonated, [Some(1)]);
    }

    #[test]
    fn a_prison_camps_sides_are_related_and_its_prisoners_freed_once_seen() {
        use Token::{Function as F, Keyword as K, Kind, Variable as V};
        let lines = vec![
            // v1 = F18(); v2 = F18(); F59(v1, F14()); F60(F16(), v2)
            vec![V(1), K(SET), F(CREATE_SIDE), text("()")],
            vec![V(2), K(SET), F(CREATE_SIDE), text("()")],
            vec![
                F(SIDE_FRIEND_TO),
                text("("),
                V(1),
                text(","),
                F(GET_PLAYER_SIDE),
                text("())"),
            ],
            vec![
                F(SIDE_ENEMY_TO),
                text("("),
                F(GET_ENEMY_SIDE),
                text("(),"),
                V(2),
                text(")"),
            ],
            // F60(v1, v2); F61(v1, v2)
            vec![
                F(SIDE_ENEMY_TO),
                text("("),
                V(1),
                text(","),
                V(2),
                text(")"),
            ],
            vec![
                F(SIDE_NEUTRAL_TO),
                text("("),
                V(1),
                text(","),
                V(2),
                text(")"),
            ],
            // v3 = K139(v1, <kind 4>, F3(), 0, 0, 0); F54(v3, 250)
            vec![
                V(3),
                K(SET),
                K(NEW_OBJECT_OFFSET_ORIENTATION),
                text("("),
                V(1),
                text(","),
                Kind(4),
                text(","),
                F(GET_UNUSED_BASE_POINT),
                text("(),0,0,0)"),
            ],
            vec![F(OBJECT_SET_HEALTH), text("("), V(3), text(",250)")],
            // if (F32(v1, F14()) == TRUE) F57(v3, <kind 7>, F14())
            vec![
                K(IF),
                text("("),
                F(SIDE_NEAR_TO_SIDE),
                text("("),
                V(1),
                text(","),
                F(GET_PLAYER_SIDE),
                text("())"),
                K(EQUAL),
                K(TRUE),
                text(")"),
            ],
            vec![
                F(OBJECT_CHANGE),
                text("("),
                V(3),
                text(","),
                Kind(7),
                text(","),
                F(GET_PLAYER_SIDE),
                text("())"),
            ],
            vec![K(ENDIF)],
        ];
        let mut battle = Written::default();
        Script::new(&lines).run(&mut battle);
        assert_eq!(
            battle.related,
            [
                (1, 0, Stance::Friend),
                (SOMEONE_SIDE, 2, Stance::Enemy),
                (1, 2, Stance::Enemy),
                (1, 2, Stance::Neutral)
            ],
            "friends, enemies, then enemies made neutral"
        );
        assert_eq!(battle.health, [(Some(1), 250)]);
        assert_eq!(battle.turned, [(Some(1), 7, 0)], "seen, it is the player's");
    }

    #[test]
    fn a_script_runs_its_ifs_when_they_hold_and_keeps_its_variables() {
        use Token::{Function as F, Keyword as K, Kind, Speech, Variable as V};
        let lines = vec![
            // if (F0() == 0)
            vec![
                K(IF),
                text("("),
                F(MODEL_TICK),
                text("()"),
                K(EQUAL),
                text("0)"),
            ],
            // v1 = F18()
            vec![V(1), K(SET), F(CREATE_SIDE), text("()")],
            // v2 = K139(v1, <kind 5>, F3(), K143(2), 3, 1)
            vec![
                V(2),
                K(SET),
                K(NEW_OBJECT_OFFSET_ORIENTATION),
                text("("),
                V(1),
                text(","),
                Kind(5),
                text(","),
                F(GET_UNUSED_BASE_POINT),
                text("(),"),
                K(NEG),
                text("(2),3,1)"),
            ],
            vec![
                F(ADD_SIDE_CASH),
                text("("),
                F(GET_PLAYER_SIDE),
                text("(),10000)"),
            ],
            vec![F(MESSAGE), text("("), Speech(642), text(")")],
            vec![K(ENDIF)],
            // if ((F0() == 49) && (F35(v1) < 5)) bring
            vec![
                K(IF),
                text("(("),
                F(MODEL_TICK),
                text("()"),
                K(EQUAL),
                text("49)"),
                K(AND),
                text("("),
                F(SIDE_UNIT_COUNT),
                text("("),
                V(1),
                text(")"),
                K(LESS),
                text("5))"),
            ],
            vec![
                F(NEW_OBJECT),
                text("("),
                V(1),
                text(","),
                Kind(9),
                text(","),
                F(GET_SCRIPT_POINT),
                text("(2))"),
            ],
            vec![K(ENDIF)],
            vec![
                K(IF),
                text("("),
                F(OBJECT_DESTROYED),
                text("("),
                V(2),
                text("))"),
            ],
            vec![F(END_GAME_WIN), text("()")],
            vec![K(ENDIF)],
        ];
        let mut script = Script::new(&lines);
        let mut battle = Written::default();
        script.run(&mut battle);
        let cell = crate::battlefield::CELL_SIDE;
        assert_eq!(
            battle.placed,
            [(1, 5, (1000.0 - 2.0 * cell, 1000.0 + 3.0 * cell), 1)]
        );
        assert_eq!(battle.paid, [(0, 10000)]);
        assert_eq!(battle.said, [642]);
        assert!(battle.won, "the thing it placed is gone");
        battle.now = 1;
        script.run(&mut battle);
        assert_eq!(battle.placed.len(), 1, "only at the start");
        assert!(battle.brought.is_empty());
        battle.now = 49;
        script.run(&mut battle);
        assert_eq!(battle.brought, [(1, 9)], "with the side it kept");
    }
}
