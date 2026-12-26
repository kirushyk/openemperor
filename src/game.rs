//! Game flow and menu logic. No OS or GPU code, so it runs under `cargo test`.

use crate::battlefield::{self, Camera};
use crate::campaign::{self, Campaign, Mission, NewUnit, Next, Side};
use crate::fog::{Fog, Sight};
use crate::hud::{
    self, GUARD_BUTTON, REPAIR_BUTTON, RETREAT_BUTTON, SELL_BUTTON, STARPORT_BUTTON,
    UPGRADE_BUTTON, WAYPOINT_BUTTON,
};
use crate::maps;
use crate::menu::{
    ListLayout, MapFolder, SAVE_ROWS, Slider, buttons, campaign_place, checkboxes, color_slots,
    folder_entries, map_items, modal_buttons, opponent_widgets, question_buttons,
    save_message_buttons, setup_checkboxes, setup_sliders, setup_widgets, sliders, ui_scale,
};
use crate::mission::{self, Script};
use crate::net::{Found, Member, News, Search, Session, Turn, Wish, sum_of};
use crate::original_ai::{self, OriginalAi};
use crate::platform::{Event, Fingerprint, Key, Modifier};
use crate::save::{self, Saved};
use crate::strategy::Strategy;
use crate::tok::Token;
use crate::units::{self, Facing, Role, Unit, UnitKind};
use crate::weapons::OVERKILL_BLOWS_APART;
use crate::weapons::{Combat, Made, Noise, Show, Superweapon};

pub const INTRO_SECONDS: f32 = 3.0;
pub const LOADING_SECONDS: f32 = 2.0;
/// GAME.EXE's progress popup, which a battle loads under: the frames it opens over, those its
/// bar runs over as loading goes on, and those it closes over, 50 ms a frame.
const PROGRESS_OPENING: usize = 7;
const PROGRESS_RUN: (usize, usize) = (10, 110);
const PROGRESS_CLOSING: (usize, usize) = (110, 117);
const PROGRESS_FRAME_SECONDS: f32 = 0.05;
/// How far loading a battle has got as GAME.EXE reports it, in hundredths, and the line each
/// report adds to the popup's list: `FlavourText`'s, its dots, and `LoadLoadOk` at the end.
const LOADING_REPORTS: [(usize, Option<&str>); 14] = [
    (1, Some("Filtering atmospheric interference")),
    (2, Some(".")),
    (3, Some("Scanning battlefield")),
    (4, Some(".")),
    (84, Some("Contacting field operatives")),
    (88, Some(".")),
    (89, Some("Generating tactical view")),
    (90, Some(".")),
    (91, Some("Preparing command interface")),
    (92, Some(".")),
    (93, Some("Systems engaging")),
    (94, None),
    (95, Some(".")),
    (100, Some("Concluded")),
];

/// When the progress popup has opened and when it starts to close, if nothing holds it, in
/// seconds since its screen opened: its reports come between.
fn loading_run() -> (f32, f32) {
    let frames = |count: usize| count as f32 * PROGRESS_FRAME_SECONDS;
    let closing = frames(PROGRESS_CLOSING.1 - PROGRESS_CLOSING.0 + 1);
    (frames(PROGRESS_OPENING + 1), LOADING_SECONDS - closing)
}

/// When the progress popup stands waiting for what is still being read: all but its last
/// report made.
fn loading_held_at() -> f32 {
    /// How much of the reports' time has passed by then.
    const SHARE: f32 = 0.97;
    let (opened, closing) = loading_run();
    opened + (closing - opened) * SHARE
}

pub const MOVIE_SECONDS: f32 = 3.0;
/// How long the opening movie's screen waits for its movie to start before going on without
/// it.
const OPENING_WAIT_SECONDS: f32 = 0.2;
/// What the player and any opponents start with outside a skirmish, which sets its own.
const DEFAULT_BATTLE_MONEY: i32 = 10000;
/// What the starting units of the player's side in a territory's battle are worth, and of the
/// enemy's: the rules' `UnitValueAttacker` and `UnitValueDefender`, which GAME.EXE gives by
/// who is the player, not by who attacks.
const UNIT_VALUE_ATTACKER: i32 = 20;
const UNIT_VALUE_DEFENDER: i32 = 5;
/// The highest tech level a side's starting units are bought up to, as GAME.EXE caps it.
const MOST_TECH: u32 = 8;
/// A selection smaller than this each way, at 1080 pixels tall, counts as a click.
const CLICK_SLOP: f32 = 6.0;
/// How near a click must land to a unit to pick it, at 1080 pixels tall.
const PICK_RADIUS: f32 = 25.0;

/// What a cell of a build menu holds: something to make, or the palace's superweapon to fire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// Something the player's own house makes.
    Make(Role),
    /// Something another house makes, in a building of that house the player has taken.
    MakeOf(Role, Faction),
    Superweapon,
    /// An upgrade of the player's building of this role.
    Upgrade(Role),
    /// One more of this role on the order to the starport.
    Order(Role),
    /// Pays for the order, and sends the frigate for it.
    Purchase,
    /// Empties the order.
    CancelOrder,
}

/// What each house can order through its starport, as the original's `Starportable` among
/// what we have, in the order of its `[UnitTypes]`.
fn starportable(house: Faction) -> &'static [Role] {
    match house {
        Faction::Atreides => &[
            Role::AtTrike,
            Role::AtApc,
            Role::AtRepairUnit,
            Role::AtMongoose,
            Role::AtMinotaurus,
            Role::AtOrni,
            Role::AdvCarryall,
            Role::Harvester,
            Role::Mcv,
            Role::Carryall,
        ],
        Faction::Harkonnen => &[
            Role::HkBuzzsaw,
            Role::HkAssault,
            Role::HkFlame,
            Role::HkInkVine,
            Role::HkMissile,
            Role::HkDevastator,
            Role::HkGunship,
            Role::AdvCarryall,
            Role::Harvester,
            Role::Mcv,
            Role::Carryall,
        ],
        Faction::Ordos => &[
            Role::OrDustScout,
            Role::OrLaserTank,
            Role::OrApc,
            Role::OrKobra,
            Role::OrEits,
            Role::AdvCarryall,
            Role::Harvester,
            Role::Mcv,
            Role::Carryall,
        ],
    }
}

/// The original's starport, from its `[General]` rules at 25 updates a second: prices change
/// every `StarportCostUpdateDelay` by up to `StarportCostVariationPercent` either way; every
/// `StarportStockIncreaseDelay` each kind has a `StarportStockIncreaseProb` chance of one more
/// in stock; a delivery is of `StarportMaxDeliverySingle` at most; and the frigate comes
/// `FrigateCountdown` after the order is paid.
const STARPORT_PRICE_SECONDS: f32 = 60.0;
const STARPORT_PRICE_VARIATION: f32 = 0.4;
const STARPORT_STOCK_SECONDS: f32 = 40.0;
const STARPORT_STOCK_CHANCE: f32 = 0.9;
const STARPORT_MOST_IN_A_DELIVERY: usize = 6;
const FRIGATE_SECONDS: f32 = 100.0;
/// The most of one kind the starport's merchants ever have, and the most they start with.
const STARPORT_MOST_STOCK: u8 = 6;
const STARPORT_STARTING_STOCK: u8 = 3;

/// One kind the starport's merchants sell: what one costs now, and how many they have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    pub role: Role,
    pub price: i32,
    pub stock: u8,
}

/// The starport's market, the player's order from it, and the frigate bringing what was paid
/// for with the seconds until it lands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Market {
    pub offers: Vec<Offer>,
    pub order: Vec<Role>,
    pub frigate: Option<(Vec<Role>, f32)>,
    price_in: f32,
    stock_in: f32,
    random: u32,
}

impl Market {
    /// The market as a battle starts, for a house.
    fn open(house: Faction, random: u32) -> Self {
        let mut market = Market {
            offers: starportable(house)
                .iter()
                .map(|&role| Offer {
                    role,
                    price: role.cost(house),
                    stock: 0,
                })
                .collect(),
            price_in: STARPORT_PRICE_SECONDS,
            stock_in: STARPORT_STOCK_SECONDS,
            random: random | 1,
            ..Market::default()
        };
        for offer in &mut market.offers {
            let share = battlefield::next_random(&mut market.random);
            offer.stock = (share * f32::from(STARPORT_STARTING_STOCK + 1)) as u8;
        }
        market.reprice(house);
        market
    }

    /// Gives each kind a new price, up to the variation either side of what it costs this
    /// house to make.
    fn reprice(&mut self, house: Faction) {
        for offer in &mut self.offers {
            let swing = battlefield::next_random(&mut self.random) * 2.0 - 1.0;
            let price = offer.role.cost(house) as f32 * (1.0 + swing * STARPORT_PRICE_VARIATION);
            offer.price = (price / 10.0).round() as i32 * 10;
        }
    }

    /// Lets the market's time go by: its prices change and its stock grows.
    fn tick(&mut self, dt: f32, house: Faction) {
        self.price_in -= dt;
        if self.price_in <= 0.0 {
            self.price_in += STARPORT_PRICE_SECONDS;
            self.reprice(house);
        }
        self.stock_in -= dt;
        if self.stock_in <= 0.0 {
            self.stock_in += STARPORT_STOCK_SECONDS;
            for offer in &mut self.offers {
                let comes = battlefield::next_random(&mut self.random) < STARPORT_STOCK_CHANCE;
                if comes && offer.stock < STARPORT_MOST_STOCK {
                    offer.stock += 1;
                }
            }
        }
    }

    /// How many of a kind are on the order.
    pub fn ordered(&self, role: Role) -> usize {
        self.order.iter().filter(|&&r| r == role).count()
    }

    /// What the order costs at the prices now.
    pub fn total(&self) -> i32 {
        self.order
            .iter()
            .filter_map(|&role| self.offers.iter().find(|o| o.role == role))
            .map(|offer| offer.price)
            .sum()
    }

    /// Adds one of a kind to the order, if the merchants have another, the delivery has
    /// room, and no frigate is on its way.
    fn add(&mut self, role: Role) {
        let in_stock = self
            .offers
            .iter()
            .any(|o| o.role == role && usize::from(o.stock) > self.ordered(role));
        if in_stock && self.order.len() < STARPORT_MOST_IN_A_DELIVERY && self.frigate.is_none() {
            self.order.push(role);
        }
    }

    /// Takes one of a kind off the order.
    fn take_off(&mut self, role: Role) {
        if let Some(at) = self.order.iter().rposition(|&r| r == role) {
            self.order.remove(at);
        }
    }

    /// Pays for the order out of `money` and sends the frigate for it, if there is one and
    /// the money for all of it.
    fn purchase(&mut self, money: &mut i32) -> bool {
        let total = self.total();
        if self.order.is_empty() || total > *money || self.frigate.is_some() {
            return false;
        }
        *money -= total;
        for role in &self.order {
            if let Some(offer) = self.offers.iter_mut().find(|o| o.role == *role) {
                offer.stock = offer.stock.saturating_sub(1);
            }
        }
        self.frigate = Some((std::mem::take(&mut self.order), FRIGATE_SECONDS));
        true
    }
}

/// What the Upgrades menu lists before the allies' buildings, in the order of the original's
/// `[BuildingTypes]`: the construction yard, which a deployed MCV is, comes last there.
const UPGRADE_ORDER: [Role; 5] = [
    Role::Barracks,
    Role::Refinery,
    Role::Factory,
    Role::Hanger,
    Role::Mcv,
];

/// What each house's Infantry menu lists, in the order of the original's `[UnitTypes]` in
/// `Rules.txt`.
fn infantry_order(house: Faction) -> &'static [Role] {
    match house {
        Faction::Atreides => &[
            Role::Scout,
            Role::AtInfantry,
            Role::AtSniper,
            Role::Engineer,
            Role::AtKindjal,
        ],
        Faction::Harkonnen => &[
            Role::Scout,
            Role::HkLightInf,
            Role::HkTrooper,
            Role::Engineer,
            Role::HkFlamer,
        ],
        Faction::Ordos => &[
            Role::Scout,
            Role::OrChemical,
            Role::OrAaTrooper,
            Role::Engineer,
            Role::OrMortar,
            Role::OrSaboteur,
        ],
    }
}

/// What each house's Vehicles menu lists, in the order of the original's `[UnitTypes]`: what
/// its factory makes, then its hangar with its palace's superweapon among it, then every
/// house's harvester, MCV and carryall.
fn vehicle_order(house: Faction) -> &'static [Entry] {
    use Entry::{Make, Superweapon};
    match house {
        Faction::Atreides => &[
            Make(Role::AtTrike),
            Make(Role::AtMongoose),
            Make(Role::AtApc),
            Make(Role::AtRepairUnit),
            Make(Role::AtMinotaurus),
            Make(Role::AtSonicTank),
            Make(Role::AtOrni),
            Make(Role::AdvCarryall),
            Superweapon,
            Make(Role::AtAdp),
            Make(Role::Harvester),
            Make(Role::Mcv),
            Make(Role::Carryall),
        ],
        Faction::Harkonnen => &[
            Make(Role::HkBuzzsaw),
            Make(Role::HkAssault),
            Make(Role::HkFlame),
            Make(Role::HkInkVine),
            Make(Role::HkMissile),
            Make(Role::HkDevastator),
            Make(Role::HkGunship),
            Make(Role::AdvCarryall),
            Superweapon,
            Make(Role::HkAdp),
            Make(Role::Harvester),
            Make(Role::Mcv),
            Make(Role::Carryall),
        ],
        Faction::Ordos => &[
            Make(Role::OrDustScout),
            Make(Role::OrLaserTank),
            Make(Role::OrApc),
            Make(Role::OrKobra),
            Make(Role::OrDeviator),
            Make(Role::OrEits),
            Make(Role::AdvCarryall),
            Superweapon,
            Make(Role::OrAdp),
            Make(Role::Harvester),
            Make(Role::Mcv),
            Make(Role::Carryall),
        ],
    }
}

/// What each house's Buildings menu lists, in the order of the original's `[BuildingTypes]`.
/// Ordos have no landing pad. A refinery's further pads are among the upgrades.
/// The base a skirmish side starts with about its construction yard when the setup asks for
/// a prebuilt one: power, a refinery, which brings its harvester, and somewhere to make
/// soldiers and machines. The original has no such start; these are ours.
const PREBUILT_BASE: [Role; 5] = [
    Role::Windtrap,
    Role::Windtrap,
    Role::Refinery,
    Role::Barracks,
    Role::Factory,
];

fn building_order(house: Faction) -> impl Iterator<Item = Role> {
    let [lesser, greater] = Role::towers_of(house);
    [
        Role::Windtrap,
        Role::Barracks,
        Role::Wall,
        Role::Refinery,
        Role::Factory,
        Role::Outpost,
        lesser,
        greater,
        Role::Hanger,
        Role::Helipad,
        Role::Starport,
        Role::Palace(house),
    ]
    .into_iter()
    .filter(move |role| role.made_by(house))
}
/// How long a side waits for a harvester to replace one it lost: the rules'
/// `HarvReplacementDelay` of 1000 updates, running down only while it has fewer harvesters than
/// refineries, the faster the more it lacks, and from the start of the battle.
const HARVESTER_REPLACEMENT_SECONDS: f32 = 1000.0 / units::UPDATES_PER_SECOND;
/// With crates on, the most seconds between one crate dropping somewhere and the next, how long
/// one lies before it is gone, the most lying about at once, and the most and least money in
/// one, in steps of the least.
const CRATE_SECONDS: f32 = 40.0;
const CRATE_LASTS: f32 = 60.0;
/// How long a crate a script puts down lies before it is gone, the rules' `[Crate]` `Lifespan`
/// of 10000 updates, and what one of money holds: GAME.EXE's 1000 for a crate whose kind
/// gives no `CrateGiftObject`, as the script's plain `Crate` does not (0x49f445).
const SCRIPT_CRATE_LASTS: f32 = 10_000.0 / units::UPDATES_PER_SECOND;
const SCRIPT_CRATE_MONEY: i32 = 1000;
const CRATES_AT_MOST: usize = 6;
const CRATE_MONEY: (i32, i32) = (250, 1500);

/// What opponents make before anything else, while they have fewer than this many of each for
/// each of their refineries: harvesters to bring in money, carryalls to help them, and, where
/// they can make them, repair vehicles to post by those refineries and by their army at home.
const OPPONENT_ECONOMY: [(Role, usize); 3] = [
    (Role::Harvester, 2),
    (Role::Carryall, 1),
    (Role::AtRepairUnit, 2),
];
/// How many MCVs opponents keep, their yard among them, once their economy is seen to: one
/// to spare, to start again with if they lose the other.
const OPPONENT_MCVS: usize = 2;
/// What opponents build, one at random whenever they get to. They leave out what only helps
/// others, since they have no plan for it yet.
const OPPONENT_BUILDS: [Role; 29] = [
    Role::AtInfantry,
    Role::AtSniper,
    Role::AtKindjal,
    Role::HkLightInf,
    Role::HkTrooper,
    Role::HkFlamer,
    Role::OrChemical,
    Role::OrMortar,
    Role::OrSaboteur,
    Role::Engineer,
    Role::AtTrike,
    Role::AtMongoose,
    Role::AtMinotaurus,
    Role::HkAssault,
    Role::HkInkVine,
    Role::HkBuzzsaw,
    Role::HkFlame,
    Role::HkDevastator,
    Role::OrDustScout,
    Role::OrLaserTank,
    Role::OrKobra,
    Role::OrApc,
    Role::AtApc,
    Role::HkMissile,
    Role::HkAdp,
    Role::AtAdp,
    Role::AtOrni,
    Role::HkGunship,
    Role::OrAdp,
];
/// How much an opponent has standing at most before it stops making more, so that a long battle
/// does not bury the game in units.
const OPPONENT_UNITS_AT_MOST: usize = 80;
/// How long a script's radar alert flashes. The original plays its sidebar's alert mesh for it
/// (`AlertMesh #AlertParent`, `Event Alert 42` in SIDEBAR.TXT), whose length is not read yet.
const RADAR_ALERT_SECONDS: f32 = 3.0;

/// What the chat says when an MCV is told to deploy on the sand or lower ground.
const CANNOT_DEPLOY: &str = "MCV needs higher ground to deploy";

/// How long a chat line stays up, in seconds of battle.
const CHAT_SECONDS: f32 = 12.0;

/// How long the Victory or Defeat message stays up, in seconds.
pub const OUTCOME_SECONDS: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleKind {
    Tutorial,
    Skirmish,
    Campaign,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Victory,
    Defeat,
}

/// The cursor's looks.
/// A press of the button on the map while something is being placed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PlacingPress {
    from: (f32, f32),
    /// Whether it has been dragged far enough to turn what is being placed.
    turned: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorLook {
    Arrow,
    Attack,
    Heal,
    /// A selected carryall would pick up a vehicle here.
    Carry,
    /// The selected would go here, or a selected building would send what it makes here.
    Move,
    /// The selected unit under the cursor would dig in, or the selected carryalls would put
    /// down here what they hold.
    Deploy,
    /// The selected unit under the cursor would stop being dug in.
    Undeploy,
    /// A selected ornithopter or gunship would land on the landing pad under the cursor, or a
    /// selected harvester empty its load at the refinery there.
    Land,
    /// The selected harvesters would go and harvest the sand here.
    Harvest,
    /// The selected would march here together.
    March,
    /// The selected soldiers would get into the APC under the cursor.
    Board,
    /// A selected engineer would go into the building under the cursor and take it over.
    Capture,
    /// A click would sell what is here, or anything of the player's it is put on.
    Sell,
    /// A click would start or stop mending the player's building here.
    Repair,
    /// A scene of the mission's script is playing, and the player waits: an hourglass.
    Wait,
    /// What is selected can be told nothing now: a yard putting itself together or folding up.
    CantMove,
    /// A selected projector could copy the unit under the cursor, had it room before it.
    CantAttack,
}

/// What the next click on the map does instead of what it usually would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickMode {
    /// Sends the selected marching there together, after Z.
    March,
    /// Sells the player's building there for half what it cost, with the sell button down,
    /// until it is let go.
    Sell,
    /// Starts mending the player's building there, or stops, with the repair button down.
    Repair,
    /// Adds a waypoint there to the route the selected are sent along, with the waypoint
    /// button down.
    Route,
    /// Puts one of this kind and house there for this owner, a construction yard dug in, as
    /// the console's `add` asks, until it is called off.
    Put {
        role: Role,
        house: Faction,
        owner: usize,
        dug_in: bool,
    },
}

/// The console `~` opens over the top of the screen: the line being typed, what was typed
/// into it and answered before, and the commands typed, for Up to bring back.
#[derive(Debug, Default)]
pub struct Console {
    pub open: bool,
    pub line: String,
    pub lines: Vec<(ConsoleLine, String)>,
    commands: Vec<String>,
    /// Which of `commands` Up last brought back.
    recalled: Option<usize>,
}

/// What a line in the console is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleLine {
    /// A command typed, or what it answered.
    Said,
    /// What `help` says, or what Tab lists as fitting.
    Help,
}

/// How a battle with others runs: so many of its steps to each turn of orders, each step so many
/// seconds at the pace the original's own is given; and the most steps run in one frame.
const TURN_STEPS: u32 = 4;
const STEP_SECONDS: f32 = 1.0 / 60.0;
const MOST_STEPS: u32 = 4 * TURN_STEPS;

/// What the console's `help` answers.
const CONSOLE_HELP: [&str; 12] = [
    "add NAME [SIDE]: puts one of the rules' NAME where the map is clicked, for SIDE",
    "  (0 the player, 1 the first opponent...); right click or Escape stops",
    "info: what the selected units are, their health, rank and place",
    "money [CREDITS [SIDE]]: what a side has, or gives it this much",
    "reveal: lifts the fog of war from the whole battle",
    "win, lose: ends the battle so",
    "tech [LEVEL]: the campaign's tech level, or sets it",
    "veteran RANK: puts the selected units at this rank, 0 to 3",
    "movie NAME: plays one of the campaign's movies",
    "movies: lists the campaign's movies",
    "exit: quits the game",
    "Tab completes a command or a name, or lists those that fit",
];

/// The console's commands, for Tab to complete.
const CONSOLE_COMMANDS: [&str; 12] = [
    "add", "exit", "help", "info", "lose", "money", "movie", "movies", "reveal", "tech", "veteran",
    "win",
];

/// How many names Tab lists on each of the console's lines.
const CONSOLE_NAMES_A_LINE: usize = 6;

/// Units sent along a route of waypoints: who they are, and the waypoints still ahead of
/// the one they are on their way to.
#[derive(Clone, Debug, PartialEq)]
struct Route {
    ids: Vec<u32>,
    ahead: std::collections::VecDeque<(f32, f32)>,
}

/// What a person has their side do, naming units by their ids: all that a battle's course takes
/// from the people who play it, so that carried out at the same moments of two battles started
/// alike, the same orders keep them alike.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// A click on the land: those who can go there do, buildings take it for their gathering
    /// point. `marching` attacks on the way, `holding` has a carryall keep what it holds.
    Go {
        units: Vec<u32>,
        to: (f32, f32),
        marching: bool,
        holding: bool,
    },
    Attack(Vec<u32>, u32),
    /// With Control held: on anyone, and on the ground.
    ForceAttack(Vec<u32>, u32),
    AttackPlace(Vec<u32>, (f32, f32)),
    Board(Vec<u32>, u32),
    Unload(u32),
    /// Each deploys, or packs up; and the one clicked alone.
    ToggleDeploy(Vec<u32>),
    Deploy(u32),
    Land(Vec<u32>, u32),
    Dump(Vec<u32>, u32),
    Harvest(Vec<u32>, (f32, f32)),
    Stop(Vec<u32>),
    /// Home with them, which is there.
    Home(Vec<u32>, (f32, f32)),
    Guard(Vec<u32>),
    Waypoint(Vec<u32>, (f32, f32)),
    Primary(u32),
    Repair(u32),
    Sell(u32),
    Make(Role, Faction),
    Upgrade(Role),
    /// One of those being made, or the building on its way, is not wanted.
    CallOff(Role, Faction),
    CallOffUpgrade(Role),
    /// A building is begun, and put down once ready, looking a way.
    Construct(Role, Faction),
    Place(Role, units::Plot, Facing),
    /// A wall of the house's on these squares, one after another.
    Wall(Faction, Vec<(i32, i32)>),
    Purchase(Vec<Role>),
    Strike((f32, f32)),
    Retreat,
}

/// What is done between a campaign's battles that bears on it: for two who play it together
/// the same, in the same order. Each names what it is about, to be let go if the other was
/// quicker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Picks a territory of the map.
    Pick(usize),
    /// Goes to the briefing of a battle, back from it, and into the battle.
    Brief(Mission),
    Back,
    Accept(Mission),
    /// Lets this territory under attack go.
    GiveUp(usize),
    TakeSide(Side),
}

/// Who owns the second player's things in a campaign two play together, after the first and
/// their enemy.
const SECOND_PLAYER: usize = 2;
/// How far from the first player's start the second's is, across the map: our own, clear of
/// the first's starting units.
const SECOND_START_APART: f32 = 320.0;

/// What a person has under way that `Game` keeps for the one being seen to: their building and
/// wall, their starport's market and frigate, and their units' routes.
#[derive(Clone, Debug)]
struct Seat {
    site: Site,
    site_house: Faction,
    wall_plan: std::collections::VecDeque<(i32, i32)>,
    market: Market,
    frigate: Option<units::Frigate>,
    routes: Vec<Route>,
}

/// What the battlefield tells the player out loud, as the original's spoken messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speech {
    UnitReady,
    /// A soldier is begun; `Building` is said for a machine.
    Training,
    Building,
    ConstructionStarted,
    ReadyToPlace,
    ConstructionComplete,
    UnitLost,
    BuildingLost,
    BuildingSold,
    BaseUnderAttack,
    HarvesterUnderAttack,
    LowPower,
    InsufficientFunds,
    Upgrading,
    GuardOn,
    GuardOff,
    WaypointPlaced,
    WaypointAdded,
    Retreat,
    /// The player's superweapon is launched, and comes ready again.
    SuperweaponLaunched(Superweapon),
    SuperweaponReady(Superweapon),
    /// An enemy's superweapon is launched.
    SuperweaponIncoming(Superweapon),
    WormSign,
    WormAttack,
    /// The player's reinforcements are on their way, and are here.
    ReinforcementsApproaching,
    ReinforcementsArrived,
    Victory,
    Defeat,
}

impl Speech {
    /// How long after it is said it is not said again, in seconds: a warning of an attack
    /// longer than anything else, so that a fight does not keep it saying so.
    fn quiet_for(self) -> f32 {
        match self {
            Speech::BaseUnderAttack | Speech::LowPower => 20.0,
            // The harvester's rules' `AlertTimeOut`, 300 updates.
            Speech::HarvesterUnderAttack => 300.0 / units::UPDATES_PER_SECOND,
            _ => 3.0,
        }
    }
}

/// How long the retreat button waits for its second click, in seconds.
const RETREAT_CONFIRM_SECONDS: f32 = 5.0;

/// The new building the player has on the way: one at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Site {
    Idle,
    /// Being built, with the seconds left.
    Building(Role, f32),
    /// Done, and waiting for its button to be clicked.
    Ready(Role),
    /// Its button was clicked, and the next click on the map puts it there.
    Placing(Role),
}

/// One message in the battle's chat.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatLine {
    pub text: String,
    posted_at: f32,
}

/// What one of the little squares of a building being placed shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceSquare {
    /// The building can go here.
    Free,
    /// It can go here, and this is where what it makes comes out, or where a refinery's
    /// harvesters come in.
    Exit,
    /// Sand, a cliff, something standing there, or too far from any building.
    Blocked,
}

/// What a click with Control held would order.
#[derive(Clone, Copy)]
enum AttackOrder {
    Unit(usize),
    Place((f32, f32)),
}

/// One side of the battle statistics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Casualties {
    pub infantry: i32,
    pub vehicles: i32,
    pub aircraft: i32,
    pub buildings: i32,
}

impl Casualties {
    fn count(&mut self, unit: &Unit) {
        if !unit.role.counts_for_stats() {
            return;
        }
        match unit.kind {
            UnitKind::Infantry => self.infantry += 1,
            UnitKind::Vehicle => self.vehicles += 1,
            UnitKind::Aircraft => self.aircraft += 1,
            UnitKind::Tower | UnitKind::Building => self.buildings += 1,
        }
    }
}

/// The sidebar's three build menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildTab {
    Infantry,
    Vehicles,
    Buildings,
    Upgrades,
    Starport,
}

/// What the player's units answer, out loud, when they are told something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// They have just been selected.
    Selected,
    /// They have been sent somewhere.
    Moving,
    /// They have been told to attack.
    Attacking,
    /// They have begun to deploy, or to pack up again.
    Deploying,
    PackingUp,
}

/// The three playable factions: A is blue, H red, O cyan. Each is shown as its planet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faction {
    Atreides,
    Harkonnen,
    Ordos,
}

impl Faction {
    pub fn label(self) -> &'static str {
        match self {
            Faction::Atreides => "House Atreides",
            Faction::Harkonnen => "House Harkonnen",
            Faction::Ordos => "House Ordos",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Faction::Atreides => Faction::Harkonnen,
            Faction::Harkonnen => Faction::Ordos,
            Faction::Ordos => Faction::Atreides,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Intro,
    MainMenu,
    SinglePlayerMenu,
    Options,
    Credits,
    FactionSelect,
    Movie(Faction),
    /// The movie a house's campaign opens with, before its first battle.
    Opening(Faction),
    /// The campaign's movies between its battles, this one of `Game::interlude`.
    Interlude(usize),
    /// Also where a game with others is set up, while `Game::session` holds.
    SkirmishSetup,
    /// The games on the network, to join one or to have others join one hosted here.
    Lobby,
    Loading,
    InGame,
    /// Esc on the battlefield. This and the options and credits screens opened from it
    /// draw over the battle while `Game::in_battle` holds.
    EscapeMenu,
    /// What was killed and lost, after the Victory or Defeat message.
    BattleStats,
    /// The campaign's map of Arrakis between its battles, the original's strategic battle
    /// map: where the player picks what to attack, and is asked to defend.
    CampaignMap,
    /// The Mentat's briefing before a campaign battle.
    Briefing,
    /// The units a new tech level brings.
    NewUnits,
    /// The original's load and save screen, `loadsave.xbf`, as it opens for loading a game,
    /// with Load and Delete, and for saving one, with Save and Delete.
    LoadGame,
    SaveGame,
}

/// One line of the diplomacy window.
#[derive(Clone, Debug, PartialEq)]
pub struct StatsRow {
    pub name: String,
    pub faction: Option<Faction>,
    pub color: TeamColor,
    pub allies: [Ally; 2],
    pub money: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

/// An ally slot holds one of the five mini factions, or nobody. A side can befriend at most
/// two, and never the same one twice. Each is drawn as its own shape: T is a triangle, X a
/// square, G a diamond, F a hexagon and S a star.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ally {
    None,
    Tleilaxu,
    Ix,
    Guild,
    Fremen,
    Sardaukar,
}

impl Ally {
    const MINI_HOUSES: [Ally; 5] = [
        Ally::Tleilaxu,
        Ally::Ix,
        Ally::Guild,
        Ally::Fremen,
        Ally::Sardaukar,
    ];

    /// The main building of the mini-house, which a house allied with it can put up.
    pub fn main_building(self) -> Option<Role> {
        match self {
            Ally::None => None,
            Ally::Tleilaxu => Some(Role::TlFleshVat),
            Ally::Ix => Some(Role::IxResCentre),
            Ally::Guild => Some(Role::GuPalace),
            Ally::Fremen => Some(Role::FrCamp),
            Ally::Sardaukar => Some(Role::ImBarracks),
        }
    }

    /// What a house allied with the mini-house can have its main building make.
    pub fn unit(self) -> Option<Role> {
        match self {
            Ally::None => None,
            Ally::Tleilaxu => Some(Role::TlContaminator),
            Ally::Ix => Some(Role::IxInfiltrator),
            Ally::Guild => Some(Role::GuMaker),
            Ally::Fremen => Some(Role::FrFremen),
            Ally::Sardaukar => Some(Role::ImSardaukar),
        }
    }

    /// What it can make once its main building is upgraded too: the Guild's NIAB tank, and
    /// the house of Ix's projector.
    pub fn upgraded_unit(self) -> Option<Role> {
        match self {
            Ally::Guild => Some(Role::GuNiabTank),
            Ally::Ix => Some(Role::IxProjector),
            Ally::Fremen => Some(Role::FrAdvFremen),
            Ally::Sardaukar => Some(Role::ImAdvSardaukar),
            Ally::Tleilaxu => Some(Role::TlLeech),
            _ => None,
        }
    }

    /// What its main building makes: its soldiers, or its vehicles.
    fn made(self, infantry: bool) -> impl Iterator<Item = Role> {
        [self.unit(), self.upgraded_unit()]
            .into_iter()
            .flatten()
            .filter(move |role| (role.kind() == UnitKind::Infantry) == infantry)
    }

    pub fn next(self) -> Self {
        match self {
            Ally::None => Ally::Tleilaxu,
            Ally::Tleilaxu => Ally::Ix,
            Ally::Ix => Ally::Guild,
            Ally::Guild => Ally::Fremen,
            Ally::Fremen => Ally::Sardaukar,
            Ally::Sardaukar => Ally::None,
        }
    }
}

/// Whether a thing is of a kind as the rules number their kinds: a construction yard is an
/// MCV dug in.
fn is_of_kind(unit: &Unit, kind: u16) -> bool {
    let Some(name) = campaign::kind_name(kind) else {
        return false;
    };
    let Some((role, _)) = Role::named(name) else {
        return false;
    };
    let yard = name.ends_with(CONSTRUCTION_YARD);
    unit.role == role && (role != Role::Mcv || unit.deployed == yard)
}

/// Moves one ally slot to its next choice, skipping the mini faction the other slot holds.
fn cycle_ally(allies: &mut [Ally; 2], slot: usize) {
    let other = allies[1 - slot];
    let mut next = allies[slot].next();
    if next == other && next != Ally::None {
        next = next.next();
    }
    allies[slot] = next;
}

/// Eight colors for at most eight players, so every player can have their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeamColor {
    Blue,
    Red,
    Cyan,
    Orange,
    Green,
    Violet,
    Yellow,
    LightPink,
}

/// The colour of `TEAM_COLORS` GAME.EXE starts every side in (0x47df67), which a side a
/// script makes keeps until the script paints it.
const NEW_SIDE_COLOR: usize = 6;
pub const TEAM_COLORS: [TeamColor; 8] = [
    TeamColor::Blue,
    TeamColor::Red,
    TeamColor::Cyan,
    TeamColor::Orange,
    TeamColor::Green,
    TeamColor::Violet,
    TeamColor::Yellow,
    TeamColor::LightPink,
];

/// The colour a great house fights in outside a skirmish, as GAME.EXE gives each house's
/// player in a campaign (0x490620): Atreides the first, Harkonnen the second, Ordos the third.
fn house_color(house: Faction) -> TeamColor {
    match house {
        Faction::Atreides => TeamColor::Blue,
        Faction::Harkonnen => TeamColor::Red,
        Faction::Ordos => TeamColor::Cyan,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpponentKind {
    Defensive,
    Competent,
    Attacker,
}

impl OpponentKind {
    pub fn label(self) -> &'static str {
        match self {
            OpponentKind::Defensive => "Defensive",
            OpponentKind::Competent => "Competent",
            OpponentKind::Attacker => "Attacker",
        }
    }

    pub fn next(self) -> Self {
        match self {
            OpponentKind::Defensive => OpponentKind::Competent,
            OpponentKind::Competent => OpponentKind::Attacker,
            OpponentKind::Attacker => OpponentKind::Defensive,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opponent {
    pub kind: OpponentKind,
    pub faction: Faction,
    pub allies: [Ally; 2],
    /// Only meaningful while the slot is in use; assigned when the slot fills.
    pub color: TeamColor,
}

pub const OPPONENT_SLOTS: usize = 7;
pub const COMMANDER_NAME_MAX: usize = 16;

/// Choices on the skirmish setup screen. Kept while the game runs, not saved between runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkirmishConfig {
    pub commander: String,
    pub faction: Faction,
    pub color: TeamColor,
    /// Left and right ally.
    pub allies: [Ally; 2],
    /// The first `ai_players` slots are in use.
    pub opponents: [Opponent; OPPONENT_SLOTS],
    /// Index into `maps::list()`.
    pub map: usize,
    pub difficulty: Difficulty,
    pub ai_players: i32,
    pub money: i32,
    pub units: i32,
    pub superweapons: bool,
    pub prebuilt_base: bool,
    pub living_world: bool,
    pub crates: bool,
    pub fog_of_war: bool,
}

impl SkirmishConfig {
    /// Gives slots `from..to` the first colors nobody holds. Colors already held never
    /// change, and with eight colors for eight players one is always free.
    pub fn assign_opponent_colors(&mut self, from: usize, to: usize) {
        for i in from..to {
            let held: Vec<TeamColor> = self.opponents[..i].iter().map(|o| o.color).collect();
            if let Some(&free) = TEAM_COLORS
                .iter()
                .find(|&&c| c != self.color && !held.contains(&c))
            {
                self.opponents[i].color = free;
            }
        }
    }

    /// Colors the player may pick: their own plus any no opponent holds.
    pub fn available_colors(&self) -> Vec<TeamColor> {
        let opponents = &self.opponents[..self.ai_players as usize];
        TEAM_COLORS
            .iter()
            .copied()
            .filter(|&c| !opponents.iter().any(|o| o.color == c))
            .collect()
    }
}

impl Default for SkirmishConfig {
    fn default() -> Self {
        const FACTIONS: [Faction; 3] = [Faction::Harkonnen, Faction::Atreides, Faction::Ordos];
        let mut opponents = [Opponent {
            kind: OpponentKind::Competent,
            faction: Faction::Harkonnen,
            allies: [Ally::None; 2],
            color: TeamColor::Blue,
        }; OPPONENT_SLOTS];
        for (opponent, faction) in opponents.iter_mut().zip(FACTIONS.iter().cycle()) {
            opponent.faction = *faction;
        }
        let mut config = SkirmishConfig {
            commander: "Commander".to_string(),
            faction: Faction::Atreides,
            color: TeamColor::Blue,
            allies: [Ally::None; 2],
            opponents,
            map: 0,
            difficulty: Difficulty::Normal,
            ai_players: 3,
            money: 10000,
            units: 10,
            superweapons: true,
            prebuilt_base: false,
            living_world: true,
            crates: true,
            fog_of_war: false,
        };
        config.assign_opponent_colors(0, config.ai_players as usize);
        config
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Game,
    Graphics,
    Sound,
    MultiplayerInfo,
    Network,
    Keyboard,
    SneakPeek,
    Credits,
    Movies,
}

pub const TABS: [(Tab, &str); 9] = [
    (Tab::Game, "Game"),
    (Tab::Graphics, "Graphics"),
    (Tab::Sound, "Sound"),
    (Tab::MultiplayerInfo, "Multiplayer Info"),
    (Tab::Network, "Network"),
    (Tab::Keyboard, "Keyboard"),
    (Tab::SneakPeek, "Sneak Peek"),
    (Tab::Credits, "Credits"),
    (Tab::Movies, "Movies"),
];

impl Tab {
    /// Panel text for tabs that have no content yet.
    pub fn placeholder(self) -> Option<&'static str> {
        match self {
            Tab::MultiplayerInfo => Some("Multiplayer Info placeholder"),
            Tab::Network => Some("Network placeholder"),
            Tab::Keyboard => Some("Keyboard placeholder"),
            Tab::Movies => Some("Movies placeholder"),
            // Sneak Peek and Credits open their own screens, so their panels are never shown.
            Tab::Game | Tab::Graphics | Tab::Sound | Tab::SneakPeek | Tab::Credits => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderId {
    GameSpeed,
    ScrollRate,
    MouseSpeed,
    GraphicsQuality,
    MusicVolume,
    SoundVolume,
    VoiceVolume,
    AiPlayers,
    Money,
    Units,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    ToolTips,
    TargetLines,
    Superweapons,
    PrebuiltBase,
    LivingWorld,
    Crates,
    FogOfWar,
    OriginalOpponent,
}

/// Option values, not saved between runs. The game speed and the volumes are applied so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// From 1 to `UPDATES_PER_SECOND.len()`, as on the original's slider.
    pub game_speed: i32,
    pub scroll_rate: i32,
    pub mouse_speed: i32,
    pub tool_tips: bool,
    pub target_lines: bool,
    /// Whether the computer plays as GAME.EXE's own opponent does, not as ours.
    pub original_opponent: bool,
    /// Index into `QUALITY_STOPS`.
    pub graphics_quality: i32,
    pub music_volume: i32,
    pub sound_volume: i32,
    pub voice_volume: i32,
}

/// How many times a second the original game updates at each step of its Game Speed slider,
/// from the slowest. The battle runs this much faster than at `units::UPDATES_PER_SECOND`.
pub const UPDATES_PER_SECOND: [f32; 7] = [8.0, 10.0, 12.0, 15.0, 20.0, 25.0, 30.0];

impl Settings {
    /// How many seconds of battle go by for each second that passes.
    pub fn battle_pace(&self) -> f32 {
        Self::pace_of(self.game_speed)
    }

    /// The same at this step of the Game Speed slider.
    fn pace_of(game_speed: i32) -> f32 {
        let step = (game_speed - 1).clamp(0, UPDATES_PER_SECOND.len() as i32 - 1);
        UPDATES_PER_SECOND[step as usize] / units::UPDATES_PER_SECOND
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            game_speed: 6,
            scroll_rate: 5,
            mouse_speed: 5,
            tool_tips: true,
            target_lines: true,
            original_opponent: false,
            graphics_quality: 2,
            music_volume: 80,
            sound_volume: 80,
            voice_volume: 80,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Tab(Tab),
    Toggle(Toggle),
    Faction(Faction),
    ConfirmFaction,
    CancelFaction,
    StartBattle,
    SaveGame,
    ExitGame,
    ReturnToGame,
    LeaveBattleStats,
    /// The sidebar's small buttons, which do nothing yet.
    HudSmall(usize),
    /// The sidebar's wide buttons: `hud::DEPLOY_BUTTON`, and one that does nothing yet.
    HudWide(usize),
    BuildCell(usize),
    BuildTab(BuildTab),
    /// The build menu's `NextPage` arrow if true, its `PrevPage` if not.
    BuildPage(bool),
    NameField,
    MapDropdown,
    SelectMap(usize),
    /// Shows the maps of this folder in the open dropdown.
    MapFolder(MapFolder),
    SetDifficulty(Difficulty),
    CycleFaction,
    /// 0 is the left ally, 1 the right.
    CycleAlly(usize),
    ColorBar,
    PickColor(TeamColor),
    CycleOpponentKind(usize),
    CycleOpponentFaction(usize),
    /// Opponent slot, then which of its two allies.
    CycleOpponentAlly(usize, usize),
    SinglePlayer,
    Multiplayer,
    Options,
    Exit,
    Back,
    StartCampaign,
    Tutorial,
    SkirmishBattle,
    LoadGame,
    /// A territory on the campaign's map, by its place.
    Territory(usize),
    CampaignAttack,
    /// Leaves the campaign for the main menu.
    CampaignMenu,
    /// The answers to the question when a territory is attacked.
    Defend,
    GiveUp,
    TakeSide(Side),
    AcceptBriefing,
    ShowNewUnits,
    /// On to the next of the new units, or back to the one before.
    BrowseNewUnits(bool),
    /// A row of the lobby's list of games, by its place in it; and its other buttons.
    PickGame(usize),
    JoinGame,
    HostGame,
    HostCampaign,
    /// A row of the load and save screen's list, by its place among those shown.
    SavedGame(usize),
    /// Scrolls that list a row up, or down.
    ScrollSaves(bool),
    /// The load and save screen's Load, Save and Delete.
    ReadSave,
    WriteSave,
    DeleteSave,
    /// The answer to the load and save screen's question, and the OK to its notice.
    Answer(bool),
    Dismiss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Center,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Button {
    pub action: Action,
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Button {
    /// Round buttons fill their box as a circle.
    pub fn is_round(&self) -> bool {
        matches!(
            self.action,
            Action::Faction(_)
                | Action::CycleFaction
                | Action::CycleAlly(_)
                | Action::CycleOpponentFaction(_)
                | Action::CycleOpponentAlly(..)
        )
    }

    fn contains(&self, x: f32, y: f32) -> bool {
        if self.is_round() {
            let r = self.w / 2.0;
            let (dx, dy) = (x - (self.x + r), y - (self.y + r));
            dx * dx + dy * dy <= r * r
        } else {
            x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
        }
    }
}

/// How many of a mission script's updates go by in a second of battle: a guess, which puts
/// the Atreides' first reinforcements in at five seconds and the Mentat's call to prepare at
/// forty-three.
/// How soon a second click on the same building counts as a double click.
const DOUBLE_CLICK_SECONDS: f32 = 0.4;
const SCRIPT_UPDATES_PER_SECOND: f32 = 10.0;
/// The quarry of a side sent after whichever of its enemies it can, as no script side is.
const ANY_ENEMY: i32 = i32::MIN;
/// How near a script's place a unit's side is to have reached it: three squares, as a vehicle
/// sent to a beacon stops within, big as an MCV is.
const REACH_OF_A_PLACE: f32 = 3.0 * battlefield::CELL_SIDE;
/// The points of a map where the player's base and the enemy's main base stand.
const PLAYER_BASE_POINT: &str = battlefield::DEFAULT_BASE;
const ENEMY_BASE_POINT: &str = battlefield::PRIMARY_BASE;
/// What the rules' name of a construction yard ends with: an MCV dug in.
const CONSTRUCTION_YARD: &str = "ConYard";

/// Has a camera do what a mission's script asks of it, and stay on what it is to follow.
fn film(camera: &mut Camera, following: &mut Option<u32>, shot: mission::Shot) {
    let seconds = |updates: i32| updates as f32 / SCRIPT_UPDATES_PER_SECOND;
    match shot {
        mission::Shot::Keep => camera.keep(),
        mission::Shot::LookAt((x, z)) => camera.look_at(x, z),
        mission::Shot::GlideTo(to, updates) => camera.glide_to(to, seconds(updates)),
        mission::Shot::ScrollTo(to, updates) => camera.scroll_to(to, seconds(updates)),
        mission::Shot::ZoomTo(percent, updates) => {
            camera.zoom_to(percent as f32 / 100.0, seconds(updates));
        }
        mission::Shot::Circle(degrees, way) => {
            let way = if way == 2 { -1.0 } else { 1.0 };
            let per_second = degrees as f32 * SCRIPT_UPDATES_PER_SECOND;
            camera.circle(way * per_second.to_radians());
        }
        mission::Shot::StopCircling => camera.circle(0.0),
        mission::Shot::GlideBack(updates) => camera.glide_back(seconds(updates)),
        mission::Shot::Follow(thing) => *following = Some(thing),
        mission::Shot::StopFollowing => *following = None,
    }
}

/// Whether a script's side is one a person plays, whose things are told by their owner.
fn is_players(side: i32) -> bool {
    matches!(side, 0 | mission::SECOND_SIDE)
}

/// The side that stands for everyone who plays, for that of either.
fn all_players(side: i32) -> i32 {
    if is_players(side) { 0 } else { side }
}

/// Where the second of two players starts, beside the first.
fn beside((x, z): (f32, f32)) -> (f32, f32) {
    (x - SECOND_START_APART, z)
}

/// A battle as its mission's script sees it: its sides are 0 for the player, then each one it
/// makes, all of them the player's enemy.
impl mission::Battle for Game {
    fn now(&self) -> i32 {
        self.script_updates
    }

    /// A side of its own, as GAME.EXE gives each side a script makes a slot of its own
    /// (0x4f1152), neutral towards all the others as they are towards it, with no money yet
    /// and a computer to run it once the script hands it over.
    fn new_side(&mut self) -> i32 {
        let owner = self.teams.add();
        self.money.push(0);
        self.short_of_harvesters.push(HARVESTER_REPLACEMENT_SECONDS);
        self.reported_defeated.push(false);
        self.strategies.push(self.new_strategy(owner));
        if !self.original_ais.is_empty() {
            self.original_ais.push(self.new_original_ai(owner));
        }
        self.script_owners.push(owner);
        self.script_sides += 1;
        self.script_sides
    }

    fn has_second_player(&self) -> bool {
        self.is_for_two()
    }

    fn base(&self, side: i32) -> (f32, f32) {
        if side == mission::SECOND_SIDE {
            return beside(self.base(0));
        }
        if side == 0
            && let Some(start) = self.side_starts[0]
        {
            return start;
        }
        self.map_point(if side == 0 {
            PLAYER_BASE_POINT
        } else {
            ENEMY_BASE_POINT
        })
    }

    fn enemy_base(&self) -> (f32, f32) {
        self.map_point(ENEMY_BASE_POINT)
    }

    fn script_point(&self, number: i32) -> (f32, f32) {
        self.map_point(&format!("Script{number}"))
    }

    fn random(&mut self) -> u32 {
        battlefield::xorshift(&mut self.script_random)
    }

    fn entrances(&self) -> Vec<(f32, f32)> {
        battlefield::terrain(self.battle_map).entrances().to_vec()
    }

    fn place(&mut self, side: i32, kind: u16, at: (f32, f32), facing: i32) -> Option<u32> {
        self.put_scripted(side, kind, at, Some(Facing::numbered(facing)))
    }

    fn bring(&mut self, side: i32, kind: u16, at: (f32, f32)) -> Option<u32> {
        self.put_scripted(side, kind, at, None)
    }

    fn left(&self, side: i32) -> i32 {
        let left = self
            .units
            .iter()
            .filter(|u| u.alive && !u.kind.is_building() && self.is_of_side(u, side));
        left.count() as i32
    }

    /// Half a thing's size is the radius it collides with.
    fn near_each_other(&self, a: Option<u32>, b: Option<u32>, more: f32) -> bool {
        let (Some(a), Some(b)) = (self.living(a), self.living(b)) else {
            return false;
        };
        (a.x - b.x).hypot(a.z - b.z) < a.radius() + b.radius() + more
    }

    /// Near one of the squares a building stands on, which its side's things see.
    fn near_base(&self, of: mission::Near, side: i32, within: f32) -> bool {
        let near = |thing: &Unit| {
            let Some(looking) = self.script_side(thing) else {
                return false;
            };
            self.units.iter().any(|building| {
                building.alive
                    && building.kind.is_building()
                    && self.is_of_side(building, side)
                    && (building.x - thing.x).hypot(building.z - thing.z) - building.radius()
                        < within
                    && self.in_sight_of(looking, |u| u.id == building.id)
            })
        };
        self.units.iter().filter(|u| u.alive).any(|u| match of {
            mission::Near::Thing(thing) => Some(u.id) == thing && near(u),
            mission::Near::Side(of) => self.is_of_side(u, of) && near(u),
        })
    }

    fn side_near(&self, side: i32, (x, z): (f32, f32), within: f32) -> bool {
        self.units
            .iter()
            .any(|u| u.alive && self.is_of_side(u, side) && (u.x - x).hypot(u.z - z) < within)
    }

    fn buildings_left(&self, side: i32) -> i32 {
        let left = self
            .units
            .iter()
            .filter(|u| u.alive && u.kind.is_building() && self.is_of_side(u, side));
        left.count() as i32
    }

    fn health(&self, thing: Option<u32>) -> Option<(f32, f32)> {
        let unit = self.living(thing)?;
        Some((unit.health, unit.max_health()))
    }

    /// Within a few squares of it, as a vehicle sent next to a beacon stops.
    fn reached(&self, thing: Option<u32>, side: i32) -> bool {
        let Some((x, z)) = self.place_of(thing) else {
            return false;
        };
        self.units.iter().any(|u| {
            u.alive
                && Some(u.id) != thing
                && self.is_of_side(u, side)
                && (u.x - x).hypot(u.z - z) - u.radius() <= REACH_OF_A_PLACE
        })
    }

    fn arrived(&self, side: i32) -> bool {
        let mut units = self
            .units
            .iter()
            .filter(|u| u.alive && !u.kind.is_building() && self.is_of_side(u, side))
            .peekable();
        if units.peek().is_none() {
            // A side all gone off the map it was told to leave is done.
            return self.script_leaving.contains(&side);
        }
        units.all(|u| !u.is_moving())
    }

    fn has_lost(&self, side: i32) -> bool {
        self.script_side_of
            .iter()
            .any(|&(id, of)| of == side && !self.units.iter().any(|u| u.id == id && u.alive))
    }

    fn send(&mut self, side: i32, to: (f32, f32)) {
        self.under_orders(side);
        let terrain = battlefield::terrain(self.battle_map);
        let team: Vec<usize> = (0..self.units.len())
            .filter(|&i| {
                let unit = &self.units[i];
                unit.alive && !unit.kind.is_building() && self.is_of_side(unit, side)
            })
            .collect();
        for &index in &team {
            units::send_to_spot(&mut self.units, index, to, terrain);
        }
        let ids: Vec<u32> = team.iter().map(|&i| self.units[i].id).collect();
        self.script_teams
            .retain(|other| !other.iter().any(|id| ids.contains(id)));
        self.script_teams.push(ids);
        self.keep_teams_abreast();
    }

    /// GAME.EXE gives the side's computer its attack command with no side named (0x44ebd0):
    /// its units go after whichever of its enemies they can.
    fn hunt(&mut self, side: i32) {
        self.hunt_towards(side, ANY_ENEMY);
    }

    /// Keeps the side's units running about the point they stand round now, which stands for
    /// the holding point GAME.EXE's computer finds for the side (0x4571e0).
    fn run_about(&mut self, side: i32) {
        self.under_orders(side);
        self.script_hunting.retain(|&(hunting, _)| hunting != side);
        let theirs: Vec<(f32, f32)> = self
            .units
            .iter()
            .filter(|u| u.alive && !u.kind.is_building() && self.is_of_side(u, side))
            .map(|u| (u.x, u.z))
            .collect();
        if theirs.is_empty() {
            return;
        }
        let count = theirs.len() as f32;
        let (x, z) = theirs
            .iter()
            .fold((0.0, 0.0), |(x, z), at| (x + at.0, z + at.1));
        self.script_chickens.push((side, (x / count, z / count)));
        self.run_chickens();
    }

    fn set_threat(&mut self, kind: u16, threat: i32) {
        self.script_threats.retain(|&(of, _)| of != kind);
        self.script_threats.push((kind, threat.clamp(0, 100) as u8));
    }

    fn hunt_towards(&mut self, side: i32, quarry: i32) {
        self.under_orders(side);
        self.script_hunting.retain(|&(hunting, _)| hunting != side);
        self.script_hunting.push((side, quarry));
        self.go_hunting(side, quarry);
    }

    fn stop(&mut self, side: i32) {
        self.under_orders(side);
        self.script_hunting.retain(|&(hunting, _)| hunting != side);
        for index in 0..self.units.len() {
            if self.is_of_side(&self.units[index], side) {
                self.units[index].stop();
            }
        }
    }

    /// Each that can fire on it goes after it; the rest stop.
    fn attack(&mut self, side: i32, thing: Option<u32>) {
        self.under_orders(side);
        self.stop(side);
        let Some(target) = self.living(thing).copied() else {
            return;
        };
        for index in 0..self.units.len() {
            let unit = &self.units[index];
            if self.is_of_side(unit, side) && unit.alive && unit.can_attack(&target, &self.teams) {
                self.units[index].go_after(target.id);
            }
        }
    }

    /// Each that can fight goes to a spot near it and stands guard there.
    fn guard(&mut self, side: i32, thing: Option<u32>) {
        self.under_orders(side);
        self.stop(side);
        let Some(at) = self.place_of(thing) else {
            return;
        };
        let terrain = battlefield::terrain(self.battle_map);
        for index in 0..self.units.len() {
            let unit = &self.units[index];
            if !unit.alive || unit.kind.is_building() || !unit.weapon.is_armed() {
                continue;
            }
            if self.is_of_side(unit, side) {
                units::send_to_spot(&mut self.units, index, at, terrain);
                let unit = &mut self.units[index];
                unit.guard = Some(unit.destination);
            }
        }
    }

    /// Each unit heads for the entrance nearest it, and goes once there.
    fn exit_map(&mut self, side: i32) {
        self.under_orders(side);
        self.stop(side);
        if !self.script_leaving.contains(&side) {
            self.script_leaving.push(side);
        }
        let terrain = battlefield::terrain(self.battle_map);
        for index in 0..self.units.len() {
            let unit = &self.units[index];
            if !unit.alive || unit.kind.is_building() || !self.is_of_side(unit, side) {
                continue;
            }
            if let Some(exit) = units::nearest_exit(terrain.entrances(), (unit.x, unit.z)) {
                units::send_to_spot(&mut self.units, index, exit, terrain);
            }
        }
    }

    /// The computer with a base that `GetEnemySide` names takes on the personality asked
    /// for, or calls its army back home; a side the script made has no personality to set,
    /// as GAME.EXE warns (0x428bd5), nor a base to fall back to.
    fn behave(&mut self, side: i32, behaviour: mission::Behaviour) {
        if side != mission::SOMEONE_SIDE {
            return;
        }
        let Some((owner, _)) = self.side_owner(side) else {
            return;
        };
        let Some(plan) = owner
            .checked_sub(1)
            .and_then(|i| self.strategies.get_mut(i))
        else {
            return;
        };
        match behaviour {
            mission::Behaviour::Normal => plan.take_on(OpponentKind::Competent),
            mission::Behaviour::Aggressive => plan.take_on(OpponentKind::Attacker),
            mission::Behaviour::Defensive => plan.take_on(OpponentKind::Defensive),
            mission::Behaviour::Retreat => plan.fall_back(),
        }
    }

    /// Those that turn on what they meet stand guard round where they are headed: they go
    /// after the enemies that come near it, and come back to it; those that keep going stand
    /// guard nowhere.
    fn encounter(&mut self, side: i32, attack: bool) {
        for index in 0..self.units.len() {
            let unit = &self.units[index];
            if !unit.alive
                || unit.kind.is_building()
                || !unit.weapon.is_armed()
                || !self.is_of_side(unit, side)
            {
                continue;
            }
            let unit = &mut self.units[index];
            unit.guard = attack.then_some(unit.destination);
        }
    }

    /// Each heads for the nearest free spot by the building; `go_into_buildings` takes them in.
    fn enter_building(&mut self, side: i32, building: Option<u32>) {
        self.under_orders(side);
        self.stop(side);
        let Some(target) = self
            .living(building)
            .filter(|u| u.kind.is_building())
            .copied()
        else {
            return;
        };
        let terrain = battlefield::terrain(self.battle_map);
        for index in 0..self.units.len() {
            let unit = &self.units[index];
            if !unit.alive || unit.kind.is_building() || !self.is_of_side(unit, side) {
                continue;
            }
            units::send_to_spot(&mut self.units, index, (target.x, target.z), terrain);
        }
        self.script_entering.push((side, target.id));
    }

    /// They keep near the point they stand round now, which stands for the team's point of
    /// GAME.EXE's shuffle tactic (0x450950); `run_shufflers` moves them.
    fn shuffle(&mut self, side: i32) {
        self.under_orders(side);
        self.script_hunting.retain(|&(hunting, _)| hunting != side);
        self.stop(side);
        let theirs: Vec<(f32, f32)> = self
            .units
            .iter()
            .filter(|u| u.alive && !u.kind.is_building() && self.is_of_side(u, side))
            .map(|u| (u.x, u.z))
            .collect();
        if theirs.is_empty() {
            return;
        }
        let count = theirs.len() as f32;
        let (x, z) = theirs
            .iter()
            .fold((0.0, 0.0), |(x, z), at| (x + at.0, z + at.1));
        self.script_shufflers.push((side, (x / count, z / count)));
    }

    /// Of the kinds listed, those the rules have; nothing comes for a side that is nobody's.
    fn frigate_delivery(&mut self, side: i32, at: (f32, f32), kinds: Vec<u16>) {
        let Some((owner, color)) = self.side_owner(side) else {
            return;
        };
        let (cargo, kinds): (Vec<Role>, Vec<u16>) = kinds
            .into_iter()
            .filter_map(|kind| {
                let (role, _) = Role::named(campaign::kind_name(kind)?)?;
                Some((role, kind))
            })
            .unzip();
        if cargo.is_empty() {
            return;
        }
        let terrain = battlefield::terrain(self.battle_map);
        let frigate = units::Frigate::landing_at(at, (owner, color), cargo, terrain);
        self.script_frigates.push((frigate, side, kinds));
    }

    fn remove(&mut self, thing: Option<u32>) {
        self.units.retain(|u| Some(u.id) != thing);
    }

    /// For half what it cost, as a player's sale, but without its words.
    fn sell(&mut self, thing: Option<u32>) {
        let Some(at) = self
            .units
            .iter()
            .position(|u| Some(u.id) == thing && u.alive && u.kind.is_building())
        else {
            return;
        };
        let sold = self.units.remove(at);
        if let Some(money) = self.money.get_mut(sold.owner) {
            *money += sold.role.cost(sold.house) / 2;
        }
    }

    fn destroyed(&self, thing: Option<u32>) -> bool {
        thing.is_some_and(|id| !self.units.iter().any(|u| u.id == id && u.alive))
    }

    /// Plays a line of speech, and writes what it says in the chat, as the original does.
    fn say(&mut self, line: u16) {
        self.mission_lines.push(line);
        if let Some(text) = crate::sounds::mission_text(line) {
            self.post_wrapped(text);
        }
    }

    fn bring_aboard(&mut self, side: i32, kind: u16, apc: Option<u32>) -> Option<u32> {
        let at = self.place_of(apc)?;
        let soldier = mission::Battle::bring(self, side, kind, at)?;
        units::put_aboard(&mut self.units, soldier, apc?);
        Some(soldier)
    }

    fn beaten(&self, side: i32) -> bool {
        self.side_owner(side).is_some_and(|(owner, _)| {
            let stands = |owner| {
                self.units.iter().any(|u| {
                    u.alive
                        && u.owner == owner
                        && u.role.counts_for_losing_in_campaign()
                        && !u.is_replica()
                })
            };
            if side == 0 && self.is_for_two() {
                return !self.teams.people().iter().any(|&owner| stands(owner));
            }
            !stands(owner)
        })
    }

    fn set_reinforcements(&mut self, side: i32, share: i32) {
        for owner in self.owners_of_side(side) {
            if let Some(reinforcements) = self.reinforcements.get_mut(owner) {
                reinforcements.share = share;
            }
        }
    }

    fn pay(&mut self, side: i32, money: i32) {
        for owner in self.owners_of_side(side) {
            if let Some(held) = self.money.get_mut(owner) {
                *held += money;
            }
        }
    }

    fn cash(&self, side: i32) -> i32 {
        let owners = self.owners_of_side(side);
        let held = owners.iter().filter_map(|&owner| self.money.get(owner));
        held.copied().max().unwrap_or(0)
    }

    fn set_cash(&mut self, side: i32, money: i32) {
        for owner in self.owners_of_side(side) {
            if let Some(held) = self.money.get_mut(owner) {
                *held = money;
            }
        }
    }

    fn win(&mut self) {
        self.decide(Outcome::Victory);
    }

    fn lose(&mut self) {
        self.decide(Outcome::Defeat);
    }

    /// A side's are what the script put down for it, and the someone's also what the map has
    /// of nobody the script made and not nobody's; a construction yard is an MCV dug in, and an
    /// MCV one that is not.
    fn count(&self, side: i32, kind: u16) -> i32 {
        let counted = self
            .units
            .iter()
            .filter(|u| u.alive && is_of_kind(u, kind) && self.is_counted_for(u, side));
        counted.count() as i32
    }

    fn attacked(&self, thing: Option<u32>, side: i32) -> bool {
        thing.is_some_and(|thing| self.script_attacks.contains(&(thing, side)))
    }

    fn infect(&mut self, thing: Option<u32>, kind: u16, side: i32) {
        let Some(thing) = thing else {
            return;
        };
        let Some((role, house)) = campaign::kind_name(kind).and_then(Role::named) else {
            return;
        };
        let Some((owner, color)) = self.side_owner(side) else {
            return;
        };
        self.turn_out(thing, (role, house), side, (owner, color));
    }

    fn build(&mut self, side: i32, kind: u16) {
        let Some((role, house)) = campaign::kind_name(kind).and_then(Role::named) else {
            return;
        };
        let Some((owner, _)) = self.side_owner(side) else {
            return;
        };
        if units::start_making(
            &mut self.units,
            role,
            owner,
            self.teams.is_played(owner).then_some(house),
        ) {
            self.script_building.push((side, role));
        }
    }

    fn carryall_delivery(&mut self, side: i32, kind: u16, to: (f32, f32)) -> Option<u32> {
        let (role, house) = Role::named(campaign::kind_name(kind)?)?;
        if !matches!(role.kind(), UnitKind::Vehicle | UnitKind::Infantry) {
            return None;
        }
        let (owner, color) = self.side_owner(side)?;
        let color = if owner == units::NEUTRAL {
            color
        } else {
            self.colour_of((role, house), color)
        };
        let terrain = battlefield::terrain(self.battle_map);
        let ids = (self.next_unit_id, self.next_unit_id + 1);
        self.next_unit_id += 2;
        units::deliver_by_carryall(
            &mut self.units,
            terrain,
            (role, house),
            (owner, color),
            (to, false),
            ids,
        );
        self.script_side_of.push((ids.1, side));
        self.script_delivered.push(ids.1);
        Some(ids.1)
    }

    fn new_crate(&mut self, (x, z): (f32, f32), unit: Option<u16>) {
        let gift = match unit {
            Some(kind) => {
                let Some((role, _)) = campaign::kind_name(kind).and_then(Role::named) else {
                    return;
                };
                units::Gift::Unit(role)
            }
            None => units::Gift::Money(SCRIPT_CRATE_MONEY),
        };
        self.crates.push(units::Crate {
            x,
            z,
            kind: units::CrateKind::Money,
            gift,
            left: SCRIPT_CRATE_LASTS,
        });
    }

    fn gifting_message(&mut self) {
        if let Some(hint) = campaign::gift_hint() {
            self.post_chat(hint.to_string());
        }
    }

    fn timer(&mut self, seconds: Option<i32>) {
        self.script_timer = seconds;
    }

    fn delivered(&self, side: i32) -> Option<u32> {
        self.script_delivered.iter().copied().find(|&id| {
            self.units
                .iter()
                .any(|u| u.id == id && u.alive && self.is_counted_for(u, side))
        })
    }

    fn constructed(&self, side: i32, kind: Option<u16>) -> Option<u32> {
        self.script_constructed.iter().copied().find(|&id| {
            self.units.iter().any(|u| {
                u.id == id
                    && u.alive
                    && kind.is_none_or(|kind| is_of_kind(u, kind))
                    && self.is_counted_for(u, side)
            })
        })
    }

    fn scene(&mut self, playing: bool) {
        self.scene_playing = playing;
    }

    fn freeze(&mut self, frozen: bool) {
        self.script_frozen = frozen;
    }

    /// What the side had is the other's from now on, in its color.
    fn hand_over(&mut self, from: i32, to: i32) {
        let handed: Vec<u32> = self
            .units
            .iter()
            .filter(|u| u.alive && self.is_of_side(u, from))
            .map(|u| u.id)
            .collect();
        self.give_to_side(&handed, to);
    }

    fn change_side(&mut self, thing: Option<u32>, to: i32) {
        if let Some(id) = thing.filter(|&id| self.units.iter().any(|u| u.id == id && u.alive)) {
            self.give_to_side(&[id], to);
        }
    }

    fn uncover(&mut self, at: (f32, f32), squares: i32) {
        if let Some(fog) = &mut self.fog {
            fog.uncover(at, squares as f32 * battlefield::CELL_SIDE);
        }
    }

    /// Everything of the side, or of all, has no health left.
    fn nuke(&mut self, side: Option<i32>) {
        let doomed: Vec<u32> = self
            .units
            .iter()
            .filter(|u| u.alive && side.is_none_or(|side| self.is_of_side(u, side)))
            .map(|u| u.id)
            .collect();
        for id in doomed {
            self.set_health(Some(id), 0);
        }
    }

    fn cover(&mut self, at: (f32, f32), squares: i32) {
        if let Some(fog) = &mut self.fog {
            fog.cover(at, squares as f32 * battlefield::CELL_SIDE);
        }
    }

    fn uncover_all(&mut self) {
        if let Some(fog) = &mut self.fog {
            fog.uncover_all();
        }
    }

    fn camera(&mut self, lens: mission::Lens, shot: mission::Shot) {
        match lens {
            mission::Lens::Main => {
                film(&mut self.camera, &mut self.following, shot);
                film(&mut self.script_camera, &mut None, shot);
            }
            mission::Lens::Pip => {
                let pip = self.open_pip();
                film(&mut pip.camera, &mut pip.following, shot);
            }
        }
    }

    fn camera_is(&self, lens: mission::Lens, doing: mission::Doing) -> bool {
        let camera = match lens {
            mission::Lens::Main => &self.camera,
            mission::Lens::Pip => match &self.pip {
                Some(pip) => &pip.camera,
                None => return false,
            },
        };
        // What one of two players does with theirs is not the script's to go by.
        let camera = match lens {
            mission::Lens::Main if self.is_for_two() => &self.script_camera,
            _ => camera,
        };
        match doing {
            mission::Doing::Panning => camera.is_panning(),
            mission::Doing::Scrolling => camera.is_scrolling(),
            mission::Doing::Spinning => camera.is_spinning(),
        }
    }

    /// Lets the picture-in-picture go: it stays a little, then closes (0x514c30).
    fn release_pip(&mut self) {
        if let Some(pip) = &mut self.pip
            && pip.closing.is_none()
        {
            pip.closing = Some(PIP_CLOSING_SECONDS);
        }
    }

    fn set_tip(&mut self, thing: Option<u32>, tip: u16) {
        let Some(id) = thing.filter(|&id| self.units.iter().any(|u| u.id == id && u.alive)) else {
            return;
        };
        self.script_tips.retain(|&(of, _)| of != id);
        self.script_tips.push((id, tip));
    }

    fn ai_control(&mut self, side: i32) {
        self.hand_to_ai(side);
    }

    fn worm_strike(&mut self, at: (f32, f32)) {
        let terrain = battlefield::terrain(self.battle_map);
        let mut news = Vec::new();
        self.worms.strike(&mut self.units, terrain, at, &mut news);
        self.hear_worms(news);
    }

    fn attract_worms(&mut self, side: i32, attract: bool) {
        if let Some((owner, _)) = self.side_owner(side) {
            self.worms.attract(owner, attract);
        }
    }

    fn radar_on(&mut self) {
        self.radar_given = true;
    }

    fn raise_radar_alert(&mut self, at: (f32, f32)) {
        self.radar_alert = Some((at, self.battle_time()));
    }

    /// As the player's order to deploy, which the original gives (order 0x22) only to what
    /// can deploy and has not.
    fn deploy(&mut self, thing: Option<u32>) {
        let terrain = battlefield::terrain(self.battle_map);
        if let Some(unit) = self
            .living_mut(thing)
            .filter(|u| u.role.can_deploy() && !u.deployed)
            && units::can_deploy_here(unit, terrain)
        {
            units::start_deploying(unit);
        }
    }

    /// As the original keeps a colour for each side and repaints all it has (0x481480): by
    /// the number of one of the skirmish's colours.
    fn set_color(&mut self, side: i32, color: i32) {
        let Some(&color) = usize::try_from(color).ok().and_then(|n| TEAM_COLORS.get(n)) else {
            return;
        };
        self.script_colors.retain(|&(of, _)| of != side);
        self.script_colors.push((side, color));
        let painted: Vec<u32> = self
            .units
            .iter()
            .filter(|u| self.script_side(u) == Some(side))
            .map(|u| u.id)
            .collect();
        for unit in self.units.iter_mut().filter(|u| painted.contains(&u.id)) {
            unit.color = color;
        }
    }

    fn place_of(&self, thing: Option<u32>) -> Option<(f32, f32)> {
        let unit = self.living(thing)?;
        Some((unit.x, unit.z))
    }

    fn sees(&self, seen: i32, by: i32) -> bool {
        self.in_sight_of(by, |u| self.script_side(u) == Some(all_players(seen)))
    }

    /// A construction yard is an MCV dug in, and an MCV one that is not, as in `count`.
    fn sees_kind(&self, kind: u16, by: i32) -> bool {
        let Some(name) = campaign::kind_name(kind) else {
            return false;
        };
        let Some((role, _)) = Role::named(name) else {
            return false;
        };
        let yard = name.ends_with(CONSTRUCTION_YARD);
        self.in_sight_of(by, |u| {
            u.role == role
                && (role != Role::Mcv || u.deployed == yard)
                && self.script_side(u) != Some(by)
        })
    }

    fn is_carried(&self, thing: Option<u32>) -> bool {
        self.carried.iter().any(|c| Some(c.vehicle.id) == thing)
    }

    fn detonate(&mut self, thing: Option<u32>) {
        let Some(unit) = self.living(thing) else {
            return;
        };
        let (at, radius) = (unit.center(), unit.radius() * 2.0);
        let explosion = crate::weapons::explosion_of(unit);
        self.set_health(thing, 0);
        self.combat.blow_up(at, radius, explosion);
    }

    fn raise_rank(&mut self, thing: Option<u32>) -> bool {
        let unit = self.living_mut(thing);
        unit.is_some_and(Unit::raise_rank)
    }

    /// None left is gone: a beacon put out once reached.
    fn set_health(&mut self, thing: Option<u32>, health: i32) {
        if let Some(unit) = self.units.iter_mut().find(|u| Some(u.id) == thing) {
            unit.health = (health as f32).min(unit.max_health());
            if health <= 0 {
                unit.alive = false;
                unit.selected = false;
            }
        }
    }

    fn turn_into(&mut self, thing: Option<u32>, kind: u16, side: i32) -> Option<u32> {
        let (role, _) = Role::named(campaign::kind_name(kind)?)?;
        let id = thing?;
        let (owner, color) = self.side_owner(side)?;
        let unit = self.units.iter_mut().find(|u| u.id == id && u.alive)?;
        units::turn_into(unit, role);
        (unit.owner, unit.color) = (owner, color);
        self.script_side_of.retain(|&(of, _)| of != id);
        self.script_side_of.push((id, side));
        Some(id)
    }

    fn owner_side(&self, thing: Option<u32>) -> Option<i32> {
        let unit = self.living(thing)?;
        // What has changed hands is its new owner's: a captured outpost the player's.
        if self.teams.is_played(unit.owner) {
            return Some(0);
        }
        self.script_side(unit)
    }

    fn hurt_by(&self, thing: Option<u32>, side: i32) -> bool {
        // Who hurt it is not kept: what the player's enemies hold is hurt by the player.
        let Some(unit) = self.units.iter().find(|u| Some(u.id) == thing) else {
            return false;
        };
        let hurt = !unit.alive || unit.health < unit.max_health();
        hurt && (side == 0) != self.teams.is_played(unit.owner)
    }

    fn relate(&mut self, a: i32, b: i32, stance: units::Stance) {
        for a in self.owners_of_side(a) {
            for b in self.owners_of_side(b) {
                // The two who play stay allies.
                if !(self.teams.is_played(a) && self.teams.is_played(b)) {
                    self.teams.set(a, b, stance);
                }
            }
        }
    }
}

impl Game {
    /// Each of a side's units with nothing to do goes after the nearest of its quarry's units,
    /// or buildings if none are left: the someone's being what the map has that is not the
    /// script's, the player's or nobody's.
    fn go_hunting(&mut self, side: i32, quarry: i32) {
        for index in 0..self.units.len() {
            let unit = self.units[index];
            let idle = unit.target.is_none() && !unit.is_moving();
            if !unit.alive || unit.kind.is_building() || !idle || !self.is_of_side(&unit, side) {
                continue;
            }
            let distance = |u: &Unit| (u.x - unit.x).hypot(u.z - unit.z);
            let prey = self
                .units
                .iter()
                .filter(|u| {
                    u.alive
                        && self.is_quarry(u, quarry)
                        && self.is_worth_attacking(u)
                        && unit.can_attack(u, &self.teams)
                })
                .min_by(|a, b| {
                    (a.kind.is_building(), distance(a))
                        .partial_cmp(&(b.kind.is_building(), distance(b)))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            if let Some(id) = prey.map(|u| u.id) {
                self.units[index].go_after(id);
            }
        }
    }

    /// Whether a computer's side goes after a thing: a building always, anything else only if
    /// it makes something of it as a threat, as GAME.EXE's tactics pass over what it does not
    /// (0x46bff0).
    fn is_worth_attacking(&self, unit: &Unit) -> bool {
        let set = self
            .script_threats
            .iter()
            .find(|&&(kind, _)| is_of_kind(unit, kind));
        let threat = set.map_or(unit.role.ai_threat(unit.house), |&(_, threat)| threat);
        unit.kind.is_building() || threat > 0
    }

    /// The units of each side the script made headless chickens run about the point it keeps
    /// to, as GAME.EXE's tactic for them has (0x4571e0): one with nothing to do runs to a spot
    /// up to 16 squares off it either way, and one busy does so one time in four.
    fn run_chickens(&mut self) {
        let terrain = battlefield::terrain(self.battle_map);
        let (width, depth) = terrain.extent();
        for (side, (x, z)) in self.script_chickens.clone() {
            for index in 0..self.units.len() {
                let unit = &self.units[index];
                if !unit.alive || unit.kind.is_building() || !self.is_of_side(unit, side) {
                    continue;
                }
                let idle = unit.target.is_none() && !unit.is_moving();
                let random = &mut self.opponent_random;
                if !idle && !battlefield::xorshift(random).is_multiple_of(4) {
                    continue;
                }
                let mut off = || (battlefield::xorshift(random) % 33) as f32 - 16.0;
                let (off_x, off_z) = (off(), off());
                let to = (
                    (x + off_x * battlefield::CELL_SIDE).clamp(0.0, width),
                    (z + off_z * battlefield::CELL_SIDE).clamp(0.0, depth),
                );
                units::send_to_spot(&mut self.units, index, to, terrain);
            }
        }
    }

    /// The units of each side the script told to shuffle step about where they stand, as
    /// GAME.EXE's shuffle tactic has (0x450950): one with nothing to do moves to a spot up to
    /// two squares off it either way, if that keeps it within 16 squares of the side's point.
    fn run_shufflers(&mut self) {
        /// How far a step goes at most, and how far from its point a side may shuffle, in
        /// squares.
        const STEP: u32 = 2;
        const KEEP_WITHIN: f32 = 16.0 * battlefield::CELL_SIDE;
        let terrain = battlefield::terrain(self.battle_map);
        for (side, (x, z)) in self.script_shufflers.clone() {
            for index in 0..self.units.len() {
                let unit = &self.units[index];
                if !unit.alive
                    || unit.kind.is_building()
                    || unit.target.is_some()
                    || unit.is_moving()
                    || !self.is_of_side(unit, side)
                {
                    continue;
                }
                let (from_x, from_z) = (unit.x, unit.z);
                let random = &mut self.opponent_random;
                let mut off = || {
                    let squares = (battlefield::xorshift(random) % (2 * STEP + 1)) as f32;
                    (squares - STEP as f32) * battlefield::CELL_SIDE
                };
                let to = (from_x + off(), from_z + off());
                if (to.0 - x).hypot(to.1 - z) <= KEEP_WITHIN {
                    units::send_to_spot(&mut self.units, index, to, terrain);
                }
            }
        }
    }

    /// Takes into the building it was sent into each unit of a script's side that has come
    /// up to it: it is gone, as GAME.EXE's team that has entered a building (0x44ed18). Once
    /// the building is gone, they are told no more.
    fn go_into_buildings(&mut self) {
        let entering = std::mem::take(&mut self.script_entering);
        for (side, building) in entering {
            let Some(target) = self
                .units
                .iter()
                .find(|u| u.id == building && u.alive)
                .copied()
            else {
                continue;
            };
            let inside: Vec<u32> = self
                .units
                .iter()
                .filter(|u| {
                    u.alive
                        && !u.kind.is_building()
                        && self.is_of_side(u, side)
                        && (u.x - target.x).hypot(u.z - target.z) - target.radius() - u.radius()
                            <= REACH_OF_A_PLACE
                })
                .map(|u| u.id)
                .collect();
            self.units.retain(|u| !inside.contains(&u.id));
            self.script_entering.push((side, building));
        }
    }

    /// The frigates scripts sent fly on their way, and each lets out what it brings once down,
    /// as new things of its side's beside it, which the script hears were delivered.
    fn fly_script_frigates(&mut self, dt: f32) {
        let frigates = std::mem::take(&mut self.script_frigates);
        for (mut frigate, side, mut kinds) in frigates {
            let still_about = frigate.fly(dt);
            while frigate.release().is_some() {
                if kinds.is_empty() {
                    break;
                }
                let kind = kinds.remove(0);
                if let Some(id) = self.put_scripted(side, kind, frigate.deck(), None) {
                    self.script_delivered.push(id);
                }
            }
            if still_about {
                self.script_frigates.push((frigate, side, kinds));
            }
        }
    }

    /// Whether a thing is of the side a script's side hunts.
    fn is_quarry(&self, unit: &Unit, quarry: i32) -> bool {
        if quarry == ANY_ENEMY {
            true
        } else if quarry == mission::SOMEONE_SIDE {
            self.script_side(unit).is_none() && unit.owner != units::NEUTRAL
        } else {
            self.is_of_side(unit, quarry)
        }
    }

    /// These things are the side's from now on, in its color.
    fn give_to_side(&mut self, handed: &[u32], to: i32) {
        let Some((owner, color)) = self.side_owner(to) else {
            return;
        };
        for unit in self.units.iter_mut().filter(|u| handed.contains(&u.id)) {
            (unit.owner, unit.color) = (owner, color);
            unit.selected = false;
        }
        self.script_side_of.retain(|(id, _)| !handed.contains(id));
        if !is_players(to) {
            self.script_side_of
                .extend(handed.iter().map(|&id| (id, to)));
        }
    }

    /// Whether anything that is `seen` stands in sight of any of side `by`'s.
    fn in_sight_of(&self, by: i32, seen: impl Fn(&Unit) -> bool) -> bool {
        let alive = self.units.iter().filter(|u| u.alive);
        let seen: Vec<&Unit> = alive.clone().filter(|u| seen(u)).collect();
        let mut lookers = alive.filter(|u| self.script_side(u) == Some(all_players(by)));
        lookers.any(|looking| {
            seen.iter()
                .any(|u| (u.x - looking.x).hypot(u.z - looking.z) <= looking.sight())
        })
    }

    /// The units of the sides a script told to leave the map go once they reach an entrance.
    fn leave_the_map(&mut self) {
        if self.script_leaving.is_empty() {
            return;
        }
        let entrances = battlefield::terrain(self.battle_map).entrances();
        let gone: Vec<u32> = self
            .units
            .iter()
            .filter(|u| {
                self.script_leaving
                    .iter()
                    .any(|&side| self.is_of_side(u, side))
                    && units::at_an_exit(u, entrances)
            })
            .map(|u| u.id)
            .collect();
        self.units.retain(|u| !gone.contains(&u.id));
        self.script_side_of.retain(|(id, _)| !gone.contains(id));
    }

    /// Takes away an infected unit, quietly, and puts a new one of this role and house for
    /// this script side where it stood and facing its way, as GAME.EXE's infected state does
    /// once it has drained it (0x55ec80).
    fn turn_out(
        &mut self,
        id: u32,
        what: (Role, Faction),
        side: i32,
        (owner, color): (usize, TeamColor),
    ) -> Option<u32> {
        let host = *self
            .units
            .iter()
            .find(|u| u.id == id && u.alive && !u.kind.is_building())?;
        self.units.retain(|u| u.id != id);
        self.script_side_of.retain(|&(of, _)| of != id);
        let terrain = battlefield::terrain(self.battle_map);
        let new = self.next_unit_id;
        let anchor = (false, None, units::Anchor::Nearest);
        units::put(
            &mut self.units,
            terrain,
            (host.x, host.z),
            what,
            (owner, color),
            anchor,
            new,
        )?;
        self.next_unit_id += 1;
        if let Some(unit) = self.units.iter_mut().find(|u| u.id == new) {
            unit.heading = host.heading;
        }
        if side != 0 {
            self.script_side_of.push((new, side));
        }
        Some(new)
    }

    /// Notes for the script who has hurt something of which of its sides': the player's, and
    /// each it has given the thing to.
    fn note_attacks(&mut self) {
        for unit in &mut self.units {
            let Some(attacker) = unit.attacked_by.take() else {
                continue;
            };
            if self.teams.is_played(unit.owner) {
                self.script_attacks.push((attacker, 0));
            }
            let sides = self.script_side_of.iter().filter(|&&(id, _)| id == unit.id);
            self.script_attacks
                .extend(sides.map(|&(_, side)| (attacker, side)));
        }
    }

    /// Whether a thing counts as a script's side's when it asks after its things: the
    /// player's own for the player's, and for anyone's what is no script side's nor nobody's.
    fn is_counted_for(&self, unit: &Unit, side: i32) -> bool {
        match side {
            0 | mission::SECOND_SIDE => self.is_of_side(unit, side),
            _ => {
                self.script_side_of.contains(&(unit.id, side))
                    || side == mission::SOMEONE_SIDE
                        && self.script_side(unit).is_none()
                        && unit.owner != units::NEUTRAL
            }
        }
    }

    /// Whether a thing is on a script's side: the player's own for the player's.
    fn is_of_side(&self, unit: &Unit, side: i32) -> bool {
        if side == 0 {
            self.teams.is_played(unit.owner)
        } else if side == mission::SECOND_SIDE && self.is_for_two() {
            unit.owner == SECOND_PLAYER
        } else {
            self.script_side_of.contains(&(unit.id, side))
        }
    }

    /// A script's side has been given an order, which its units keep to: the computer that
    /// runs their owner does not gather them or send them anywhere of its own accord, as the
    /// original's AI player for a side carries out its script's orders (0x4283f0).
    fn under_orders(&mut self, side: i32) {
        if !self.script_ordered.contains(&side) {
            self.script_ordered.push(side);
        }
        // A new order is the one its units keep to, and how they meet enemies goes with the
        // order they had.
        self.script_chickens.retain(|&(running, _)| running != side);
        self.script_shufflers
            .retain(|&(shuffling, _)| shuffling != side);
        self.script_entering
            .retain(|&(entering, _)| entering != side);
        for index in 0..self.units.len() {
            if self.is_of_side(&self.units[index], side) {
                self.units[index].guard = None;
            }
        }
    }

    /// The units of the script's sides that the computer does not run: those of a side it has
    /// given orders to, and those of a side it has not handed to the computer at all, which
    /// stand waiting for its orders, as the original's sides do until a script gives them an
    /// AI (0x4283f0). The side `GetEnemySide` names has its computer from the start
    /// (0x47e9e0, 0x4284d0): what the script gives it joins its army while that computer runs.
    fn on_script_orders(&self) -> Vec<u32> {
        let held = |u: &&Unit| {
            self.script_side_of
                .iter()
                .find(|&&(id, _)| id == u.id)
                .is_some_and(|&(_, side)| {
                    let handed = self.script_ai.contains(&side)
                        || (side == mission::SOMEONE_SIDE && self.ai_runs(u.owner));
                    self.script_ordered.contains(&side) || !handed
                })
        };
        self.units.iter().filter(held).map(|u| u.id).collect()
    }

    /// Hands a script's side to the computer to run.
    fn hand_to_ai(&mut self, side: i32) {
        if !self.script_ai.contains(&side) {
            self.script_ai.push(side);
        }
    }

    /// Whether the computer runs an owner's base and units: never those of one a person plays;
    /// else always without a script, and with one only once the script has handed it a side of
    /// that owner's.
    fn ai_runs(&self, owner: usize) -> bool {
        !self.teams.is_played(owner)
            && (self.script.is_none()
                || self
                    .script_ai
                    .iter()
                    .any(|&side| self.side_owner(side).is_some_and(|(of, _)| of == owner)))
    }

    /// Whose a script's side's things are, and in what colour: the player's for the
    /// player's side, the opposing house's for the one `GetEnemySide` names (0x4f0e82),
    /// nobody's for `GetNeutralSide`'s, and its own owner's for each side the script made.
    /// A side is in the colour the script painted it, else its owner's.
    fn side_owner(&self, side: i32) -> Option<(usize, TeamColor)> {
        let owner = match side {
            0 => *self.teams.people().first()?,
            mission::SECOND_SIDE if self.is_for_two() => SECOND_PLAYER,
            mission::SOMEONE_SIDE => 1,
            mission::NEUTRAL_SIDE => units::NEUTRAL,
            _ => *self.script_owners.get(usize::try_from(side - 1).ok()?)?,
        };
        let color = match (self.painted(side), self.stats_rows().get(owner)) {
            (Some(color), _) => color,
            (None, Some(row)) => row.color,
            (None, None) => TEAM_COLORS[NEW_SIDE_COLOR],
        };
        Some((owner, color))
    }

    /// The colour the script has painted a side, if it has.
    fn painted(&self, side: i32) -> Option<TeamColor> {
        self.script_colors
            .iter()
            .find(|&&(of, _)| of == side)
            .map(|&(_, color)| color)
    }

    /// Everyone whose things are a script's side's: the player's side is both players' where
    /// two play together.
    fn owners_of_side(&self, side: i32) -> Vec<usize> {
        match side {
            0 => self.teams.people().to_vec(),
            _ => self
                .side_owner(side)
                .map(|(owner, _)| owner)
                .into_iter()
                .collect(),
        }
    }

    /// The script's side a thing is on, if the script put it down.
    fn script_side(&self, unit: &Unit) -> Option<i32> {
        self.script_side_of
            .iter()
            .find(|&&(id, _)| id == unit.id)
            .map(|&(_, side)| all_players(side))
            .or(self.teams.is_played(unit.owner).then_some(0))
    }
}

/// Whether a point is inside a triangle, whichever way round its corners go.
fn is_in_triangle([a, b, c]: [(f32, f32); 3], (x, y): (f32, f32)) -> bool {
    let side =
        |(ax, ay): (f32, f32), (bx, by): (f32, f32)| (bx - ax) * (y - ay) - (by - ay) * (x - ax);
    let sides = [side(a, b), side(b, c), side(c, a)];
    sides.iter().all(|&s| s >= 0.0) || sides.iter().all(|&s| s <= 0.0)
}

/// The picture-in-picture a mission's script shows something in: a camera of its own, drawn
/// small and green at the top of the screen while the player keeps the main one (GAME.EXE's
/// view +0x6f0, 0x5148e0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pip {
    pub camera: battlefield::Camera,
    /// The id of the unit it stays on, if any.
    following: Option<u32>,
    /// Seconds left before it closes, once the script has let it go.
    closing: Option<f32>,
}

/// How near in the picture-in-picture's camera starts, as a share of the way a script zooms
/// (0x5324f0(0.6)).
const PIP_ZOOM: f32 = 0.6;
/// How long it stays once the script lets it go: 125 of the original's updates (0x514c30).
const PIP_CLOSING_SECONDS: f32 = 125.0 / units::UPDATES_PER_SECOND;
/// What is heard as it opens and as it closes, the sections of the sound tables.
const PIP_OPENS: &str = "GreenTVScreenOn";
/// What the power gauge plays as the player's base runs short of power and as it has enough
/// again (0x5f7744, 0x5f773c).
const POWER_DOWN: &str = "PowerDown";
const POWER_UP: &str = "PowerUp";
const PIP_CLOSES: &str = "GreenTVScreenOff";

pub struct Game {
    pub screen: Screen,
    pub width: f32,
    pub height: f32,
    pub mouse: (f32, f32),
    pub pressed: Option<Action>,
    pub quit: bool,
    pub tab: Tab,
    pub settings: Settings,
    pub dragging: Option<SliderId>,
    /// Faction awaiting a yes or no in the message box; it blocks the screen behind it.
    pub confirming: Option<Faction>,
    /// Campaign faction of the current game; `None` in a single battle.
    pub faction: Option<Faction>,
    pub skirmish: SkirmishConfig,
    /// The buildings the original's rules leave commented out that the command line asks to
    /// be buildable: the large windtrap, the smelter or both.
    pub cut_buildings: Vec<Role>,
    pub console: Console,
    pub name_focused: bool,
    pub dropdown_open: bool,
    /// The folder of maps the open dropdown shows, and how many columns on it is scrolled.
    pub map_folder: MapFolder,
    pub map_scroll: usize,
    pub color_open: bool,
    /// Index into `maps::list()` of the current battle.
    pub battle_map: usize,
    pub camera: Camera,
    /// False while another app is in front; the cursor then says nothing about the game.
    pub focused: bool,
    /// A battle is under way, even while a menu is drawn over it.
    pub in_battle: bool,
    /// Network games cannot stop for one player. Every game is pausable until those exist.
    pub pausable: bool,
    /// Paused with the Pause key rather than by a menu being open.
    pub key_paused: bool,
    pub stats_open: bool,
    pub battle_kind: BattleKind,
    /// How each owner stands towards the others, and which of them people play.
    pub teams: units::Relations,
    /// The owner the person at this machine plays; while what another person ordered or has
    /// under way is seen to, theirs: see `sit`.
    pub player: usize,
    here: usize,
    /// What the people who fight this battle together are called, by owner; none if one
    /// fights it alone.
    commanders: Vec<String>,
    /// The game this copy is in with others, from its setting up to its end here; and one it
    /// hosted and is done with, which goes on for the guests.
    pub session: Option<Session>,
    relay: Option<Session>,
    /// The player's own choices for a skirmish, while a game they joined has its host's.
    own_setup: Option<SkirmishConfig>,
    /// The games on the network, looked for while the lobby shows; the one picked there; and
    /// what it tells, such as why the last game is no more.
    pub search: Option<Search>,
    picked_game: Option<Fingerprint>,
    pub lobby_notice: Option<String>,
    /// Seconds not played yet of a battle with others, and the steps left of its turn.
    turn_seconds: f32,
    turn_steps: u32,
    /// What has been done between the campaign's battles that this copy has not come to yet;
    /// what stood as the last battle was decided; and the camera as its script alone moves
    /// it, which is the same for both who play.
    steps: std::collections::VecDeque<Step>,
    standing: Option<Vec<campaign::Kept>>,
    script_camera: Camera,
    /// Whether what the screens to come show is read off the disc and ready: the menus' models
    /// and pictures while the intro shows, and the ground of `battle_map` too while a battle
    /// loads. Neither goes on without it.
    pub files_read: bool,
    /// What the people other than `player` have under way, by their owners.
    seats: Vec<(usize, Seat)>,
    /// Set once the battle is decided, and kept for the statistics.
    pub outcome: Option<Outcome>,
    outcome_elapsed: f32,
    pub killed: Casualties,
    pub lost: Casualties,
    /// The campaign under way, and the battle of it being fought or briefed.
    pub campaign: Option<Campaign>,
    pub mission: Option<Mission>,
    pub briefing: Option<Mission>,
    /// The territory picked on the campaign's map.
    pub picked: Option<usize>,
    /// The tech level whose new units were last shown.
    pub units_shown: u32,
    /// Which of them the new units screen shows, and how long its screen had been open when
    /// it came.
    new_unit: usize,
    new_unit_since: f32,
    /// The mission's script the battle runs, if it has one; how many of its updates have gone
    /// by and how far into the next; how many sides it has made; the script's side of each
    /// thing it made, by id; and the lines of speech it has asked for, not yet played.
    script: Option<Script>,
    script_updates: i32,
    /// Whether a scene of the mission's script is playing, the camera its own.
    scene_playing: bool,
    /// Whether the mission's script has frozen the game: its world stands still.
    script_frozen: bool,
    script_clock: f32,
    script_sides: i32,
    /// What the script's `Random` draws from.
    script_random: u32,
    script_side_of: Vec<(u32, i32)>,
    /// The owner of each side the script has made, by its number less one: one of its own.
    script_owners: Vec<usize>,
    /// The script's sides told to go after another side's units, and which, for as long as
    /// they have any.
    script_hunting: Vec<(i32, i32)>,
    /// The script's sides told to run about as headless chickens, and the point they keep to.
    script_chickens: Vec<(i32, (f32, f32))>,
    /// The script's sides told to shuffle about, and the point they keep near.
    script_shufflers: Vec<(i32, (f32, f32))>,
    /// The script's sides told to go into a building, and which, by its id.
    script_entering: Vec<(i32, u32)>,
    /// The frigates a script has sent, each with the side and the kinds, of the rules' lists,
    /// it lets out, in the order of its cargo.
    script_frigates: Vec<(units::Frigate, i32, Vec<u16>)>,
    /// How much the computer's sides make of things of a kind as a threat, where the script
    /// has said: by its kind of the rules'.
    script_threats: Vec<(u16, u8)>,
    /// What was finished since the script last ran, units made and buildings put down, for
    /// its `EventObjectConstructed`.
    script_constructed: Vec<u32>,
    /// What was delivered since the script last ran, by the starport or a carryall, for its
    /// `EventObjectDelivered`.
    script_delivered: Vec<u32>,
    /// The seconds a script's timer shows, while it shows one.
    script_timer: Option<i32>,
    /// What a script has had a side's factories make, and for which of its sides, until made:
    /// what is made joins that side.
    script_building: Vec<(i32, Role)>,
    /// What hurt something of which script side's since the script last ran, for its
    /// `EventObjectAttacksSide`.
    script_attacks: Vec<(u32, i32)>,
    /// The script's sides told to leave the map.
    script_leaving: Vec<i32>,
    /// The script's sides handed to the computer to run, by `SideAIControl` or any `SideAI`
    /// order, as the original hands a side over before its first (0x4283f0).
    script_ai: Vec<i32>,
    /// The script's sides it has given orders to, see `under_orders`.
    script_ordered: Vec<i32>,
    /// The teams a script has sent somewhere, by their units' ids, kept abreast on the way.
    script_teams: Vec<Vec<u32>>,
    /// The text things show under the cursor in place of their names, by the number of an
    /// object tip, as the script gave them.
    script_tips: Vec<(u32, u16)>,
    /// The colours the script painted its sides in.
    script_colors: Vec<(i32, TeamColor)>,
    /// Whether the script turned the player's radar on, outpost or not.
    radar_given: bool,
    /// Where the radar last flashed an alert, and when, in seconds of the battle.
    radar_alert: Option<((f32, f32), f32)>,
    /// The starport's frigate, while it is about.
    pub frigate: Option<units::Frigate>,
    /// The sandworms, and the signs they leave in the sand.
    pub worms: units::Worms,
    mission_lines: Vec<u16>,
    /// Pressed on the battlefield minimap and not yet released.
    minimap_dragging: bool,
    pub units: Vec<Unit>,
    /// Vehicles carryalls hold, which are out of `units` meanwhile.
    pub carried: Vec<units::Carried>,
    /// The id of the unit the camera stays on, if any.
    following: Option<u32>,
    /// The picture-in-picture, while a script shows something in it.
    pub pip: Option<Pip>,
    /// The interface's sounds since they were last asked for, by their sections.
    ui_sounds: Vec<&'static str>,
    /// What the player's units have just answered, and who answered, until it is heard.
    reply: Option<(Said, Vec<(Role, Faction)>)>,
    pub site: Site,
    /// Whose house the building on its way is of: the player's, or the house of a
    /// construction yard of another's the player has taken.
    site_house: Faction,
    /// The building last picked with a click, and when, to tell a second click on it.
    last_pick: Option<(u32, f32)>,
    /// Seconds until opponents next build something.
    opponent_random: u32,
    /// Which way what is being placed will look.
    placing_facing: units::Facing,
    /// The press of the button on the map while placing something, until it is let go.
    placing_press: Option<PlacingPress>,
    /// The square a wall being placed starts from, once it has been clicked.
    wall_start: Option<(i32, i32)>,
    /// The squares of wall still to go up, in the order they do.
    wall_plan: std::collections::VecDeque<(i32, i32)>,
    /// Where the next battle's sides are placed from.
    start_random: u32,
    /// The place the player's base started.
    home: (f32, f32),
    /// Where the player's side and the enemy's start a battle for a territory, as GAME.EXE
    /// places them; none in other battles, whose sides start on the map's places for bases.
    side_starts: [Option<(f32, f32)>; 3],
    /// Each side's reinforcements in a battle for a territory, by owner; none in other battles.
    reinforcements: Vec<Reinforcements>,
    /// Each opponent's plan for its base and its army, in owner order from 1.
    strategies: Vec<Strategy>,
    /// GAME.EXE's own computer for each computer side, by owner from 1, if the battle began
    /// with it chosen; else empty, and ours plays them by `strategies`.
    original_ais: Vec<OriginalAi>,
    pub combat: Combat,
    /// The superweapon is chosen and waiting for a click on the map.
    pub aiming_strike: bool,
    /// What the next click on the map does instead, if anything.
    pub click_mode: Option<ClickMode>,
    /// The routes of waypoints the player's units are on.
    routes: Vec<Route>,
    /// The starport's market, and the player's order from it.
    market: Market,
    /// What is to be said out loud, waiting to be taken; and when each was last said.
    speeches: Vec<Speech>,
    last_said: Vec<(Speech, f32)>,
    /// How hurt each of the player's units was at the last look, by id, to hear of attacks;
    /// and whether the player was short of power then, none before the battle's first look.
    health_seen: std::collections::HashMap<u32, f32>,
    was_short_of_power: Option<bool>,
    /// The player's buildings that were going up at the last look.
    constructing_seen: Vec<u32>,
    /// Seconds the retreat button still waits for its second click.
    retreat_armed: f32,
    /// For each side by owner, the seconds until its palace's superweapon is ready, while it
    /// has a palace that can fire one.
    pub recharges: Vec<Option<f32>>,
    /// The battle time each side's next delivery of cash is due at, in a skirmish on a map
    /// with no spice, once one is set.
    cash_due: Vec<Option<f32>>,
    /// Where a selection drag started, as a point on the map (x, z), so that it stays put
    /// on the ground while the camera moves.
    selection_anchor: Option<(f32, f32)>,
    /// Where on screen the left button went down, and whether the edge has scrolled the
    /// camera since: only that, or moving the cursor away, makes a press a box.
    press_point: (f32, f32),
    scrolled_since_press: bool,
    /// Seconds since the game started, unbroken by going from screen to screen.
    menu_seconds: f32,
    /// Whether a movie is playing on the intro's or a faction's movie screen, which then lasts
    /// until it ends. Going to another screen clears it.
    movie_playing: bool,
    /// The movies the campaign plays before its map comes back, by their files.
    interlude: Vec<&'static str>,
    /// Where a movie the console asked for goes back to, once it is over.
    interlude_back: Option<Screen>,
    /// Whether a Control key is down, which turns clicks into attack orders.
    control_held: bool,
    /// The ids of the units assigned to each of the number keys 1 to 9.
    control_groups: [Vec<u32>; 9],
    /// New units get ids never used in this battle, so a missile cannot chase the wrong one.
    next_unit_id: u32,
    pub build_tab: BuildTab,
    /// The player's money first, then each opponent's.
    money: Vec<i32>,
    /// The refineries whose owners have had the harvester each new one brings, by id.
    refineries_served: Vec<u32>,
    /// How long each side, the player first, has had fewer harvesters than refineries.
    short_of_harvesters: Vec<f32>,
    /// Money lying about the battlefield, with crates on.
    pub crates: Vec<units::Crate>,
    /// Seconds until the next crate drops.
    crate_wait: f32,
    /// Where crates' places and money come from.
    crate_random: u32,
    /// Newest last, at most `hud::CHAT_LINES`.
    pub chat: Vec<ChatLine>,
    /// Which owners were already reported defeated.
    reported_defeated: Vec<bool>,
    /// What the player knows of the map, when this battle has fog of war.
    pub fog: Option<Fog>,
    /// Seconds of battle played, which stand still while paused.
    battle_time: f32,
    /// How many battles have begun, each a new one even on the same map.
    battles_begun: u32,
    /// Seconds since the current screen opened.
    screen_elapsed: f32,
    /// The build tab shown, and when on the screen's clock it was first shown: its symbol
    /// turns from then on, as GAME.EXE holds the others' at their first frame (0x4d0fc0).
    tab_shown: (BuildTab, f32),
    /// Which page of its menu each build tab is on, by `BuildTab`'s order: each keeps its own,
    /// as GAME.EXE's does (0x4cf592), and pages on with its arrows past `hud::GRID_CELLS`.
    build_pages: [usize; 5],
    /// Where saved games are kept, if anywhere: `platform::saves_folder`.
    pub saves_folder: Option<std::path::PathBuf>,
    /// The load and save screen: the saved games it lists, how far down the list is scrolled,
    /// which one is picked, the name typed for one, what it asks before going on and the notice
    /// it shows, and where Back leads from it.
    pub saves: Vec<save::Listed>,
    pub saves_scroll: usize,
    pub saves_picked: Option<usize>,
    pub save_name: String,
    pub save_question: Option<SaveQuestion>,
    pub save_notice: Option<&'static str>,
    saves_back: Screen,
}

impl Game {
    /// Gives this run its own placing of the sides at the start of its battles.
    pub fn with_start_seed(mut self, seed: u32) -> Self {
        self.start_random = seed | 1;
        self
    }

    pub fn new(width: f32, height: f32) -> Self {
        Game {
            screen: Screen::Intro,
            width,
            height,
            mouse: (width / 2.0, height / 2.0),
            pressed: None,
            quit: false,
            tab: Tab::Game,
            settings: Settings::default(),
            dragging: None,
            confirming: None,
            faction: None,
            skirmish: SkirmishConfig::default(),
            cut_buildings: Vec::new(),
            console: Console::default(),
            name_focused: false,
            dropdown_open: false,
            map_folder: MapFolder::Skirmish,
            map_scroll: 0,
            color_open: false,
            battle_map: 0,
            camera: Camera::centered(),
            focused: true,
            in_battle: false,
            pausable: true,
            key_paused: false,
            stats_open: false,
            battle_kind: BattleKind::Tutorial,
            teams: units::Relations::of_teams(&[0]),
            player: 0,
            here: 0,
            commanders: Vec::new(),
            session: None,
            relay: None,
            own_setup: None,
            search: None,
            picked_game: None,
            lobby_notice: None,
            turn_seconds: 0.0,
            turn_steps: 0,
            steps: Default::default(),
            standing: None,
            script_camera: Camera::centered_on((0.0, 0.0)),
            files_read: true,
            seats: Vec::new(),
            outcome: None,
            outcome_elapsed: 0.0,
            killed: Casualties::default(),
            lost: Casualties::default(),
            campaign: None,
            mission: None,
            briefing: None,
            picked: None,
            units_shown: 0,
            new_unit: 0,
            new_unit_since: 0.0,
            script: None,
            script_updates: 0,
            scene_playing: false,
            script_clock: 0.0,
            script_sides: 0,
            script_random: 1,
            script_frozen: false,
            script_side_of: Vec::new(),
            script_owners: Vec::new(),
            script_hunting: Vec::new(),
            script_chickens: Vec::new(),
            script_shufflers: Vec::new(),
            script_entering: Vec::new(),
            script_frigates: Vec::new(),
            script_threats: Vec::new(),
            script_constructed: Vec::new(),
            script_delivered: Vec::new(),
            script_timer: None,
            script_building: Vec::new(),
            script_attacks: Vec::new(),
            script_leaving: Vec::new(),
            script_ai: Vec::new(),
            script_ordered: Vec::new(),
            script_teams: Vec::new(),
            script_tips: Vec::new(),
            script_colors: Vec::new(),
            radar_given: false,
            radar_alert: None,
            frigate: None,
            worms: units::Worms::default(),
            mission_lines: Vec::new(),
            minimap_dragging: false,
            units: Vec::new(),
            carried: Vec::new(),
            following: None,
            pip: None,
            ui_sounds: Vec::new(),
            reply: None,
            site: Site::Idle,
            site_house: Faction::Atreides,
            last_pick: None,
            opponent_random: 1,
            start_random: 1,
            placing_facing: units::Facing::default(),
            wall_start: None,
            wall_plan: std::collections::VecDeque::new(),
            placing_press: None,
            home: (0.0, 0.0),
            side_starts: [None; 3],
            reinforcements: Vec::new(),
            strategies: Vec::new(),
            original_ais: Vec::new(),
            combat: Combat::default(),
            aiming_strike: false,
            click_mode: None,
            routes: Vec::new(),
            market: Market::default(),
            speeches: Vec::new(),
            last_said: Vec::new(),
            health_seen: std::collections::HashMap::new(),
            was_short_of_power: None,
            constructing_seen: Vec::new(),
            retreat_armed: 0.0,
            recharges: Vec::new(),
            cash_due: Vec::new(),
            selection_anchor: None,
            press_point: (0.0, 0.0),
            scrolled_since_press: false,
            menu_seconds: 0.0,
            movie_playing: false,
            interlude: Vec::new(),
            interlude_back: None,
            control_held: false,
            control_groups: Default::default(),
            next_unit_id: 0,
            build_tab: BuildTab::Infantry,
            money: vec![DEFAULT_BATTLE_MONEY],
            refineries_served: Vec::new(),
            short_of_harvesters: Vec::new(),
            crates: Vec::new(),
            crate_wait: 0.0,
            crate_random: 1,
            chat: Vec::new(),
            reported_defeated: Vec::new(),
            fog: None,
            battle_time: 0.0,
            battles_begun: 0,
            screen_elapsed: 0.0,
            tab_shown: (BuildTab::Infantry, 0.0),
            build_pages: [0; 5],
            saves_folder: None,
            saves: Vec::new(),
            saves_scroll: 0,
            saves_picked: None,
            save_name: String::new(),
            save_question: None,
            save_notice: None,
            saves_back: Screen::MainMenu,
        }
    }

    pub fn battle_time(&self) -> f32 {
        self.battle_time
    }

    /// The battle being fought, by how many have begun, if one is: what is said in one is
    /// not heard on in the menus or in the next.
    pub fn battle(&self) -> Option<u32> {
        self.in_battle.then_some(self.battles_begun)
    }

    /// A battle stands still with the Pause key on, or with a menu over it if it can.
    pub fn is_paused(&self) -> bool {
        self.in_battle && self.pausable && (self.key_paused || self.screen != Screen::InGame)
    }

    /// What is known of a place on the map. Without fog of war, everything is in view.
    pub fn sight_at(&self, x: f32, z: f32) -> Sight {
        self.fog.as_ref().map_or(Sight::Visible, |fog| fog.at(x, z))
    }

    /// Whether the player can see this unit: their own and allies' always, others only in view.
    pub fn shows(&self, unit: &Unit) -> bool {
        !unit.hidden_from(self.player, &self.teams)
            && (units::are_friends(&self.teams, self.player, unit.owner)
                || self.sight_at(unit.x, unit.z) == Sight::Visible)
    }

    /// Whether a unit is against the player.
    pub fn is_enemy_of_player(&self, unit: &Unit) -> bool {
        units::are_enemies(&self.teams, self.player, unit.owner)
    }

    /// Whether the player has a finished outpost, whose radar sees the whole map and puts
    /// enemies on the minimap, or a radar the mission's script gave.
    pub fn has_outpost(&self) -> bool {
        // Its radar goes out while its owner is short of power; the script's never does, as
        // the original's side flag for it is looked at before the power (0x53ef10).
        self.radar_given
            || !units::is_short_of_power(&self.units, self.player)
                && self.units.iter().any(|u| {
                    u.alive
                        && u.owner == self.player
                        && u.role == Role::Outpost
                        && !u.is_under_construction()
                })
    }

    /// Where the radar flashes the alert a script raised, and how far through its flash it is,
    /// from 0 to 1, while it lasts.
    pub fn radar_alert(&self) -> Option<((f32, f32), f32)> {
        let (at, since) = self.radar_alert?;
        let through = (self.battle_time() - since) / RADAR_ALERT_SECONDS;
        (0.0..1.0).contains(&through).then_some((at, through))
    }

    /// Seconds until this side's superweapon is ready, while it has a palace to fire one.
    pub fn recharge(&self, owner: usize) -> Option<f32> {
        self.recharges.get(owner).copied().flatten()
    }

    /// Sees the map anew from where the player's and allies' units stand now.
    fn update_fog(&mut self) {
        let outpost = self.has_outpost();
        if let Some(fog) = &mut self.fog {
            if outpost {
                fog.see_everything();
                return;
            }
            let teams = &self.teams;
            let terrain = battlefield::terrain(self.battle_map);
            // Sight is shared between sides each the other's friend, as GAME.EXE has a unit
            // uncover the map for those (0x4c2745).
            let seers = || {
                self.units.iter().filter(|u| {
                    u.alive
                        && units::are_friends(teams, self.player, u.owner)
                        && units::are_friends(teams, u.owner, self.player)
                })
            };
            fog.update(seers());
            fog.see_rock(seers(), terrain);
        }
    }

    /// The superweapon can be turned off in a skirmish's setup; elsewhere it is always there.
    pub fn superweapon_allowed(&self) -> bool {
        self.battle_kind != BattleKind::Skirmish || self.skirmish.superweapons
    }

    pub fn view(&self) -> battlefield::View {
        battlefield::View::new(self.camera, self.width, self.height)
    }

    /// The selection while dragging one: a rectangle on the ground lined up with the screen,
    /// as (left, top, right, bottom) in `Camera::across_and_down`, between where the drag
    /// started on the map and the ground under the cursor.
    /// There is none while a press is placing a building: a drag then only turns it.
    pub fn selection_ground(&self) -> Option<(f32, f32, f32, f32)> {
        if self.placing_press.is_some() {
            return None;
        }
        let (x, z) = self.selection_anchor?;
        let (cursor_x, cursor_z) = self.view().ground_at(self.mouse.0, self.mouse.1)?;
        let (x, z) = self.camera.across_and_down(x, z);
        let (cursor_x, cursor_z) = self.camera.across_and_down(cursor_x, cursor_z);
        Some((
            x.min(cursor_x),
            z.min(cursor_z),
            x.max(cursor_x),
            z.max(cursor_z),
        ))
    }

    /// The selection's four edges as they appear on screen, with perspective, each cut down
    /// to the part that is visible.
    pub fn selection_edges(&self) -> Vec<((f32, f32), (f32, f32))> {
        let Some((west, north, east, south)) = self.selection_ground() else {
            return Vec::new();
        };
        let view = self.view();
        let screen = (0.0, 0.0, self.width, self.height);
        let corners = [(west, north), (east, north), (east, south), (west, south)]
            .map(|(across, down)| self.camera.world_at_across_and_down(across, down));
        (0..corners.len())
            .filter_map(|i| {
                let (a, b) =
                    view.project_ground_line(corners[i], corners[(i + 1) % corners.len()])?;
                battlefield::clip_to_rect(a, b, screen)
            })
            .collect()
    }

    /// Whether the drag in progress would select this unit: by where its feet appear on
    /// screen, the box lying on the sand plane as drawn, so that one up on a plateau or the
    /// Heighliner's deck is caught where it shows. An aircraft counts both by the spot below
    /// it and by the spot it appears over, since a box drawn around what the player sees
    /// should catch it.
    pub fn in_selection_drag(&self, unit: &Unit) -> bool {
        let Some(rectangle) = self
            .selection_ground()
            .filter(|_| unit.is_selected_in_groups(self.player))
        else {
            return false;
        };
        let terrain = battlefield::terrain(self.battle_map);
        let feet = (unit.x, terrain.height_at(unit.x, unit.z), unit.z);
        self.appears_in_selection(rectangle, feet)
            || (unit.kind.flies()
                && (units::in_rectangle(rectangle, self.camera.across_and_down(unit.x, unit.z))
                    || self.appears_in_selection(rectangle, unit.center())))
    }

    /// Whether a point appears on screen over the sand plane inside the selection.
    fn appears_in_selection(
        &self,
        rectangle: (f32, f32, f32, f32),
        (x, y, z): (f32, f32, f32),
    ) -> bool {
        let view = self.view();
        let appears_over = view
            .project(x, y, z)
            .and_then(|(px, py)| view.ground_at(px, py));
        appears_over
            .is_some_and(|(x, z)| units::in_rectangle(rectangle, self.camera.across_and_down(x, z)))
    }

    /// Whether the cursor is over the battlefield itself, with nothing in the way.
    fn cursor_on_battlefield(&self) -> bool {
        let (x, y) = self.mouse;
        self.screen == Screen::InGame
            && !self.key_paused
            && !self.stats_open
            && !hud::covers(x, y, self.width, self.height)
    }

    fn begin_selection(&mut self) {
        if self.cursor_on_battlefield() {
            self.selection_anchor = self.view().ground_at(self.mouse.0, self.mouse.1);
            self.press_point = self.mouse;
            self.scrolled_since_press = false;
        }
    }

    /// Whether the left button, if down on the battlefield, has stayed near where it went
    /// down on screen, which makes this a click and not a box. The camera easing its zoom
    /// or following someone does not turn a click into a box; scrolling at the edge does.
    fn is_click_so_far(&self) -> bool {
        let Some((x, z)) = self.selection_anchor else {
            return true;
        };
        let start = if self.scrolled_since_press {
            self.view().project_clamped(x, 0.0, z)
        } else {
            self.press_point
        };
        let slop = CLICK_SLOP * ui_scale(self.height);
        (start.0 - self.mouse.0).abs() < slop && (start.1 - self.mouse.1).abs() < slop
    }

    fn selected_units(&self) -> Vec<&Unit> {
        self.units.iter().filter(|u| u.selected).collect()
    }

    /// Whether all that is selected is a yard putting itself together or folding up, which
    /// takes no orders meanwhile.
    fn selection_is_held(&self) -> bool {
        let selected = self.selected_units();
        !selected.is_empty() && selected.iter().all(|u| u.yard_is_changing())
    }

    fn can_order_attack_here(&self) -> bool {
        self.cursor_on_battlefield()
            && !self.aiming_strike
            && !matches!(self.site, Site::Placing(_))
            && !self.minimap_dragging
            && self.is_click_so_far()
    }

    /// The unit under the cursor, whoever's it is, that a deployed projector among the selected
    /// would project a replica of, and whether one of them has room for it. GAME.EXE offers it
    /// before all else, and only with no key held (0x4b9f56, 0x4ba9d0).
    fn projectable_under_cursor(&self) -> Option<(usize, bool)> {
        if self.control_held || !self.can_order_attack_here() {
            return None;
        }
        let (at, _) = self.unit_near_cursor(|_| true)?;
        let copied = &self.units[at];
        let terrain = battlefield::terrain(self.battle_map);
        let mut rooms = self
            .selected_units()
            .into_iter()
            .filter(|s| s.can_project(copied))
            .map(|s| units::has_room_to_project(&self.units, terrain, &self.teams, s, copied))
            .peekable();
        rooms.peek()?;
        Some((at, rooms.any(|room| room)))
    }

    /// Who a click would send the selected units after: an enemy they can fight, or a friendly
    /// vehicle a repair vehicle among them can fix. It must be under the cursor and no farther
    /// from it than any other of the player's own.
    fn attackable_under_cursor(&self) -> Option<usize> {
        if !self.can_order_attack_here() {
            return None;
        }
        let selected = self.selected_units();
        let able = |u: &Unit| {
            selected
                .iter()
                .any(|s| s.can_attack_when_told(u, &self.teams) || s.can_tend(u, &self.teams))
        };
        // What is nobody's is fired at only with Control held, as GAME.EXE's side 15, neutral
        // to all, is (0x4ba100). A sandworm is everyone's enemy.
        let is_offered = |u: &Unit| u.owner != units::NEUTRAL || u.role == Role::SurfaceWorm;
        let (chosen, distance) = self.unit_near_cursor(|u| is_offered(u) && able(u))?;
        let own = self.unit_near_cursor(|u| u.is_selectable(self.player));
        own.is_none_or(|(own_unit, own_distance)| own_unit == chosen || distance < own_distance)
            .then_some(chosen)
    }

    /// What a build menu shows, as the original's does: of what the player's house and their
    /// allies make there, in its order, what can be made now or is being made, one to a cell;
    /// and after it, what each other house whose buildings the player has taken makes there.
    /// A mini-house's main building taken makes its units as an ally's does.
    pub fn menu(&self, tab: BuildTab) -> Vec<Entry> {
        let house = self.faction_of(self.player);
        let allies = self.player_allies();
        // What the allies make goes in with its kind: the Ix infiltrator and projector and the
        // NIAB tank are vehicles.
        let allied = |infantry: bool| {
            let made = allies.iter().filter_map(|ally| ally.unit());
            let made = made.chain(allies.iter().filter_map(|ally| ally.upgraded_unit()));
            made.filter(move |role| (role.kind() == UnitKind::Infantry) == infantry)
                .chain(
                    self.mini_houses_taken(Some(house))
                        .flat_map(move |mini| mini.made(infantry)),
                )
        };
        let own: Vec<Entry> = match tab {
            BuildTab::Infantry => infantry_order(house)
                .iter()
                .copied()
                .chain(allied(true))
                .map(Entry::Make)
                .collect(),
            BuildTab::Vehicles => vehicle_order(house)
                .iter()
                .copied()
                .chain(allied(false).map(Entry::Make))
                .collect(),
            BuildTab::Buildings => building_order(house)
                .filter(|role| !matches!(role, Role::Palace(_)) || self.superweapon_allowed())
                .chain(self.cut_buildings.iter().copied())
                .chain(allies.iter().filter_map(|ally| ally.main_building()))
                .map(Entry::Make)
                .collect(),
            BuildTab::Upgrades => UPGRADE_ORDER
                .into_iter()
                .chain(allies.iter().filter_map(|ally| ally.main_building()))
                .chain(
                    self.mini_houses_taken(None)
                        .filter_map(|mini| mini.main_building()),
                )
                .map(Entry::Upgrade)
                .collect(),
            BuildTab::Starport => self
                .market
                .offers
                .iter()
                .map(|offer| Entry::Order(offer.role))
                .chain([Entry::Purchase, Entry::CancelOrder])
                .collect(),
        };
        let others = self.houses_taken().into_iter().flat_map(|other| {
            let of_mini_houses = |infantry: bool| {
                Ally::MINI_HOUSES
                    .into_iter()
                    .flat_map(move |mini| mini.made(infantry))
            };
            let made: Vec<Role> = match tab {
                BuildTab::Infantry => infantry_order(other)
                    .iter()
                    .copied()
                    .chain(of_mini_houses(true))
                    .collect(),
                BuildTab::Vehicles => vehicle_order(other)
                    .iter()
                    .filter_map(|&entry| match entry {
                        Entry::Make(role) => Some(role),
                        _ => None,
                    })
                    .chain(of_mini_houses(false))
                    .collect(),
                BuildTab::Buildings => building_order(other)
                    .filter(|role| !matches!(role, Role::Palace(_)) || self.superweapon_allowed())
                    .collect(),
                _ => Vec::new(),
            };
            made.into_iter().map(move |role| Entry::MakeOf(role, other))
        });
        own.into_iter()
            .chain(others)
            .filter(|&entry| match entry {
                Entry::Superweapon => self.superweapon().is_some(),
                Entry::Upgrade(role) => {
                    self.can_upgrade(role) || self.upgrade_progress(role).is_some()
                }
                Entry::Order(_) | Entry::Purchase | Entry::CancelOrder => self.has_starport(),
                Entry::Make(role) => self.is_on_offer(role, house),
                Entry::MakeOf(role, other) => self.is_on_offer(role, other),
            })
            .collect()
    }

    /// Whether a house's role shows in a menu: it can be made now, or is being made, waits,
    /// or is ready to be put down.
    fn is_on_offer(&self, role: Role, house: Faction) -> bool {
        self.can_produce_of(role, house)
            || self.making_progress_of(role, house).is_some()
            || self.queue_badge_of(role, house).is_some()
            || self.is_ready_to_place_of(role, house)
    }

    /// The other houses than the player's whose buildings that make something the player has
    /// taken, in the order of the houses.
    fn houses_taken(&self) -> Vec<Faction> {
        let own = self.faction_of(self.player);
        [Faction::Atreides, Faction::Harkonnen, Faction::Ordos]
            .into_iter()
            .filter(|&house| {
                house != own
                    && self.units.iter().any(|u| {
                        u.alive
                            && u.owner == self.player
                            && u.house == house
                            && (u.role.makes_units() || (u.role == Role::Mcv && u.deployed))
                    })
            })
            .collect()
    }

    /// The mini-houses, not the player's allies, whose main building the player has taken: one
    /// of this house's if one is given.
    fn mini_houses_taken(&self, house: Option<Faction>) -> impl Iterator<Item = Ally> {
        let allies = self.player_allies();
        Ally::MINI_HOUSES.into_iter().filter(move |mini| {
            !allies.contains(mini)
                && self.units.iter().any(|u| {
                    u.alive
                        && u.owner == self.player
                        && Some(u.role) == mini.main_building()
                        && house.is_none_or(|house| u.house == house)
                })
        })
    }

    /// What a cell of a build menu holds, on the page of it shown.
    pub fn build_entry(&self, tab: BuildTab, cell: usize) -> Option<Entry> {
        let first = self.build_page(tab) * hud::GRID_CELLS;
        self.menu(tab).get(first + cell).copied()
    }

    /// The page of a build menu shown: the one it was turned to, or if that has emptied the
    /// last it has, as GAME.EXE steps back (0x4cd9c1).
    pub fn build_page(&self, tab: BuildTab) -> usize {
        let pages = self.menu(tab).len().div_ceil(hud::GRID_CELLS).max(1);
        self.build_pages[tab as usize].min(pages - 1)
    }

    /// Whether a build menu has a page after the one shown, and one before it: GAME.EXE
    /// shows its `NextPage` and `PrevPage` arrows while it has (0x4cda0d).
    pub fn build_pages_beside(&self, tab: BuildTab) -> (bool, bool) {
        let page = self.build_page(tab);
        let later = self.menu(tab).len() > (page + 1) * hud::GRID_CELLS;
        (later, page > 0)
    }

    /// Turns the shown build menu to its next page, or its previous one, if it has it.
    fn turn_build_page(&mut self, next: bool) {
        let tab = self.build_tab;
        let (later, earlier) = self.build_pages_beside(tab);
        let page = self.build_page(tab);
        if next && later {
            self.build_pages[tab as usize] = page + 1;
        } else if !next && earlier {
            self.build_pages[tab as usize] = page - 1;
        }
    }

    /// What a cell of a build menu makes.
    pub fn build_role(&self, tab: BuildTab, cell: usize) -> Option<Role> {
        self.build_make(tab, cell).map(|(role, _)| role)
    }

    /// What a cell of a build menu makes, and of which house.
    pub fn build_make(&self, tab: BuildTab, cell: usize) -> Option<(Role, Faction)> {
        match self.build_entry(tab, cell)? {
            Entry::Make(role) => Some((role, self.faction_of(self.player))),
            Entry::MakeOf(role, house) => Some((role, house)),
            _ => None,
        }
    }

    /// Whether the player has a starport up and standing.
    pub fn has_starport(&self) -> bool {
        self.has_standing(Role::Starport)
    }

    /// The starport's market and the player's order from it.
    pub fn market(&self) -> &Market {
        &self.market
    }

    /// Lets the market's time go by, and sends the frigate when its time comes, to be down on
    /// the player's starport as the countdown runs out; what it brings is paid back if there
    /// is no starport for it.
    fn run_market(&mut self, dt: f32) {
        self.market.tick(dt, self.faction_of(self.player));
        let terrain = battlefield::terrain(self.battle_map);
        if let Some((cargo, left)) = &mut self.market.frigate {
            *left -= dt;
            let starport = self.units.iter().find(|u| {
                u.alive
                    && u.owner == self.player
                    && u.role == Role::Starport
                    && !u.is_under_construction()
            });
            if self.frigate.is_none()
                && !cargo.is_empty()
                && let Some(starport) = starport
            {
                let frigate = units::Frigate::bound_for(starport, cargo.clone(), terrain);
                if frigate.seconds_to_land() >= *left {
                    cargo.clear();
                    self.frigate = Some(frigate);
                }
            }
            if *left <= 0.0 {
                let unsent = std::mem::take(cargo);
                self.money[self.player] += unsent
                    .iter()
                    .map(|role| role.cost(self.faction_of(self.player)))
                    .sum::<i32>();
                self.market.frigate = None;
            }
        }
        self.fly_frigate(dt);
    }

    /// The frigate flies on its way, lets out what it brings by the starport once down, and
    /// turns back with it, paid back, if the starport is gone.
    fn fly_frigate(&mut self, dt: f32) {
        let Some(mut frigate) = self.frigate.take() else {
            return;
        };
        let terrain = battlefield::terrain(self.battle_map);
        let starport = self
            .units
            .iter()
            .position(|u| u.alive && u.id == frigate.starport && u.owner == frigate.owner);
        let Some(starport) = starport else {
            let unsent = frigate.turn_back();
            self.money[self.player] += unsent
                .iter()
                .map(|role| role.cost(self.faction_of(self.player)))
                .sum::<i32>();
            if frigate.fly(dt) {
                self.frigate = Some(frigate);
            }
            return;
        };
        let was_down = frigate.flight == units::Flight::Down;
        let still_about = frigate.fly(dt);
        if !was_down && frigate.flight == units::Flight::Down {
            self.post_chat("Starport delivery arrived".to_string());
        }
        while let Some(role) = frigate.release() {
            let id = self.next_unit_id;
            if units::deliver_at(&mut self.units, terrain, role, starport, id) {
                self.next_unit_id += 1;
                self.script_delivered.push(id);
            } else {
                self.money[self.player] += role.cost(self.faction_of(self.player));
            }
        }
        if still_about {
            self.frigate = Some(frigate);
        }
    }

    /// Whether the player has a building of this role that could be upgraded now.
    pub fn can_upgrade(&self, role: Role) -> bool {
        role.upgrade_tech_level(self.upgrade_house(role)) <= self.tech()
            && self
                .units
                .iter()
                .any(|u| u.owner == self.player && u.role == role && u.can_be_upgraded())
    }

    /// The house of the player's building of this role that the Upgrades menu upgrades: the one
    /// being upgraded, else the one `units::start_upgrade` would take, else the player's own.
    pub fn upgrade_house(&self, role: Role) -> Faction {
        let own = |u: &&Unit| u.alive && u.owner == self.player && u.role == role;
        let units = || self.units.iter().filter(own);
        units()
            .find(|u| u.upgrading.is_some())
            .or_else(|| units().find(|u| u.can_be_upgraded()))
            .map_or(self.faction_of(self.player), |u| u.house)
    }

    /// How far along the upgrade of the player's building of this role is, from 0 to 1, if
    /// one is being upgraded.
    pub fn upgrade_progress(&self, role: Role) -> Option<f32> {
        self.units
            .iter()
            .filter(|u| u.alive && u.owner == self.player && u.role == role)
            .find_map(|u| u.upgrading)
            .map(|left| {
                1.0 - left
                    / role
                        .upgrade_seconds(self.faction_of(self.player))
                        .max(0.001)
            })
    }

    /// The power the player's buildings make and use.
    pub fn player_power(&self) -> (i32, i32) {
        units::power(&self.units, self.player)
    }

    /// The share of the power the player's buildings make that is to spare, from 0 with none
    /// or too little to 1 with none of it used.
    pub fn power_to_spare(&self) -> f32 {
        let (made, used) = self.player_power();
        if made <= 0 {
            0.0
        } else {
            (1.0 - used as f32 / made as f32).clamp(0.0, 1.0)
        }
    }

    /// Moves along every building's upgrade. A refinery's new pad brings its harvester, under
    /// a carryall of its owner's that stays, as a new refinery's does.
    fn work_on_upgrades(&mut self, dt: f32) {
        let terrain = battlefield::terrain(self.battle_map);
        for building in units::work_on_upgrades(&mut self.units, &mut self.money, dt) {
            let upgraded = self.units[building];
            if upgraded.owner == self.player {
                self.post_chat(format!("{} upgraded", upgraded.name()));
            }
            if upgraded.role == Role::Refinery {
                let ids = (self.next_unit_id, self.next_unit_id + 1);
                self.next_unit_id += 2;
                units::deliver_harvester(&mut self.units, terrain, (building, true), ids);
            }
        }
    }

    /// The Vehicles menu's cell holding the superweapon, while the player has one.
    pub fn superweapon_cell(&self) -> Option<usize> {
        self.menu(BuildTab::Vehicles)
            .iter()
            .position(|&entry| entry == Entry::Superweapon)
    }

    /// What the player's palace can fire, if they have one and superweapons are allowed. A
    /// captured palace brings the superweapon of the house that built it.
    pub fn superweapon(&self) -> Option<Superweapon> {
        self.palace_of(self.player)
            .map(|i| self.units[i].role)
            .and_then(|role| match role {
                Role::Palace(house) => Some(Superweapon::of(house)),
                _ => None,
            })
    }

    /// The side's palace that fires its superweapon, if it has one finished and superweapons
    /// are allowed.
    fn palace_of(&self, owner: usize) -> Option<usize> {
        if !self.superweapon_allowed() {
            return None;
        }
        self.units.iter().position(|u| {
            u.alive
                && u.owner == owner
                && !u.is_under_construction()
                && matches!(u.role, Role::Palace(_))
        })
    }

    /// Fires a side's superweapon from its palace at a point on the map, and has it charge
    /// again. The player hears theirs begin, and of an enemy's.
    fn fire_superweapon(&mut self, owner: usize, (x, z): (f32, f32)) {
        let Some(palace) = self.palace_of(owner) else {
            return;
        };
        let Role::Palace(house) = self.units[palace].role else {
            return;
        };
        let weapon = Superweapon::of(house);
        let ground = battlefield::terrain(self.battle_map)
            .height_at(x, z)
            .max(0.0);
        self.units[palace].let_out = 0.0;
        let palace_index = palace;
        let palace = self.units[palace];
        self.combat
            .launch_superweapon(weapon, &palace, (x, ground, z));
        let charge = self.charge_seconds(owner, weapon);
        if let Some(left) = self.recharges.get_mut(owner) {
            *left = Some(charge);
        }
        self.units[palace_index].charge_left = charge;
        if owner == self.player {
            self.announce(Speech::SuperweaponLaunched(weapon));
        } else if units::are_enemies(&self.teams, self.player, owner) {
            self.announce(Speech::SuperweaponIncoming(weapon));
        }
    }

    /// How long a side's superweapon takes to come ready: its `BuildTime` on the side's
    /// build-time share, as GAME.EXE charges it (0x53d2a3, 0x53c930).
    fn charge_seconds(&self, owner: usize, weapon: Superweapon) -> f32 {
        weapon.charge_seconds() * self.build_terms(owner).time
    }

    /// Charges each side's superweapon while it has a palace to fire it and power, from empty
    /// once its palace is finished. The player hears theirs come ready; an opponent's fires once ready,
    /// at where its enemies have the most it would strike.
    fn charge_superweapons(&mut self, dt: f32, opponents_play: bool) {
        let sides = self.money.len();
        self.recharges.resize(sides, None);
        for owner in 0..sides {
            let Some(palace) = self.palace_of(owner) else {
                self.recharges[owner] = None;
                continue;
            };
            let Role::Palace(house) = self.units[palace].role else {
                continue;
            };
            let weapon = Superweapon::of(house);
            let left = self.recharges[owner].unwrap_or(self.charge_seconds(owner, weapon));
            // It charges only while its side is powered (0x53d22e).
            let now = if units::is_powered(&self.units, owner) {
                (left - dt).max(0.0)
            } else {
                left
            };
            self.recharges[owner] = Some(now);
            self.units[palace].charge_left = now;
            if owner == self.player {
                if left > 0.0 && now <= 0.0 {
                    self.post_chat(format!("{} ready", weapon.name()));
                    self.announce(Speech::SuperweaponReady(weapon));
                }
            } else if now <= 0.0
                && opponents_play
                && self.ai_runs(owner)
                && let Some(at) = self.superweapon_target(owner, weapon)
            {
                self.fire_superweapon(owner, at);
            }
        }
        if self.superweapon().is_none() {
            self.aiming_strike = false;
        }
    }

    /// Where a side fires its superweapon, as GAME.EXE's special-weapon pattern picks it
    /// (0x440020): of the megatiles of eight by eight squares, the one whose enemies it knows
    /// of add up to the most `AIThreat` (0x45f670) and that holds something to aim at, a
    /// building for the Death Hand and a unit for the others; there at the one of those
    /// with the most threat. It knows only of what its own see (0x45f7e0) until
    /// `TicksUntilAISeesIntoShroud`. What the rules give no threat counts for nothing. None
    /// with nothing known to aim at.
    fn superweapon_target(&self, owner: usize, weapon: Superweapon) -> Option<(f32, f32)> {
        const MEGATILE: f32 = 8.0 * battlefield::CELL_SIDE;
        // ai.ini's TicksUntilAISeesIntoShroud, 3000 updates.
        const SEES_INTO_SHROUD: f32 = 3000.0 / units::UPDATES_PER_SECOND;
        let sees_all = self.battle_time >= SEES_INTO_SHROUD;
        let lookers: Vec<&Unit> = self
            .units
            .iter()
            .filter(|u| u.alive && u.owner == owner)
            .collect();
        let threat = |u: &Unit| i32::from(u.role.ai_threat(u.house));
        let known: Vec<&Unit> = self
            .units
            .iter()
            .filter(|u| {
                u.alive
                    && u.owner != units::NEUTRAL
                    && units::are_enemies(&self.teams, owner, u.owner)
                    && threat(u) > 0
                    && (sees_all
                        || lookers
                            .iter()
                            .any(|l| (u.x - l.x).hypot(u.z - l.z) <= l.sight()))
            })
            .collect();
        let megatile = |u: &Unit| ((u.x / MEGATILE).floor(), (u.z / MEGATILE).floor());
        let aimed_at = |u: &Unit| u.kind.is_building() == (weapon == Superweapon::HkDeathHand);
        let worth = |tile: (f32, f32)| -> i32 {
            known
                .iter()
                .filter(|u| megatile(u) == tile)
                .map(|u| threat(u))
                .sum()
        };
        let mut best: Option<(i32, &Unit)> = None;
        for &u in known.iter().filter(|u| aimed_at(u)) {
            let here = (worth(megatile(u)), threat(u));
            let better = best.is_none_or(|(tile_worth, at)| {
                here.0 > tile_worth
                    || (here.0 == tile_worth && megatile(at) == megatile(u) && here.1 > threat(at))
            });
            if better {
                best = Some((here.0, u));
            }
        }
        best.map(|(_, u)| (u.x, u.z))
    }

    /// Each opponent keeps its buildings busy with what it can pay for: once a building is
    /// free, it starts harvesters and carryalls while it is short of them, or else something at
    /// random. It keeps back what its base still needs and what it owes for what is being made
    /// already. What comes out joins its army at the rally point, where `Strategy` takes over.
    fn run_opponents(&mut self) {
        let terrain = battlefield::terrain(self.battle_map);
        let run: Vec<usize> = (1..self.teams.len())
            .filter(|&owner| self.ai_runs(owner))
            .collect();
        for owner in run {
            let has = |units: &[Unit], role: Role| {
                units
                    .iter()
                    .filter(|u| u.alive && u.owner == owner)
                    .map(|u| usize::from(u.role == role) + u.orders_for(role))
                    .sum::<usize>()
            };
            let mut standing = self
                .units
                .iter()
                .filter(|u| u.alive && u.owner == owner)
                .count();
            let saving = self
                .strategies
                .get(owner - 1)
                .map_or(0, |plan| plan.saving_for(&self.units));
            let money = self.money.get(owner).copied().unwrap_or(0);
            let terms = self.build_terms(owner);
            let house = self.faction_of(owner);
            let mut spare = money - saving - units::still_owed(&self.units, owner, terms);
            while standing < OPPONENT_UNITS_AT_MOST {
                let affordable = |role: Role| {
                    role.tech_level(house) <= self.tech()
                        && terms.cost_of(role, house) <= spare
                        && units::has_free_maker(&self.units, role, owner, None)
                };
                let refineries = has(&self.units, Role::Refinery);
                let short = OPPONENT_ECONOMY
                    .into_iter()
                    .find(|&(role, each)| {
                        affordable(role) && has(&self.units, role) < each * refineries
                    })
                    .map(|(role, _)| role)
                    .or_else(|| {
                        let spare = has(&self.units, Role::Mcv) < OPPONENT_MCVS;
                        (spare && affordable(Role::Mcv)).then_some(Role::Mcv)
                    });
                let role = match short {
                    Some(role) => role,
                    None => {
                        let can_build: Vec<Role> = OPPONENT_BUILDS
                            .into_iter()
                            .filter(|&r| affordable(r))
                            .collect();
                        if can_build.is_empty() {
                            break;
                        }
                        let (x, _) = terrain.random_point(&mut self.opponent_random);
                        can_build[(x.abs() * 22.1) as usize % can_build.len()]
                    }
                };
                units::start_making(&mut self.units, role, owner, None);
                spare -= terms.cost_of(role, house);
                standing += 1;
            }
        }
    }

    /// In a skirmish on a map with no spice, has cash delivered to each side now and then, as
    /// GAME.EXE does (0x53e3c0), by `cash_delivery`. The text it shows for it, `GenResources`,
    /// is not on the disc.
    fn deliver_cash(&mut self) {
        let terrain = battlefield::terrain(self.battle_map);
        if self.battle_kind != BattleKind::Skirmish || terrain.has_any_spice() {
            return;
        }
        self.cash_due.resize(self.money.len(), None);
        for owner in 0..self.money.len() {
            let due = self.cash_due[owner];
            let (due, cash) = cash_delivery(due, self.battle_time, &mut self.opponent_random);
            self.cash_due[owner] = due;
            self.money[owner] += cash;
        }
    }

    /// Brings each side's reinforcements as they come, and tells the player of theirs as
    /// GAME.EXE does, by the territory they come from: spoken and written as they approach
    /// and as they arrive (0x522e4a, 0x522ee7).
    fn reinforce(&mut self, dt: f32) {
        let ticks = |time: f32| (time * units::UPDATES_PER_SECOND) as i32;
        let (before, now) = (ticks(self.battle_time - dt), ticks(self.battle_time));
        for owner in 0..self.reinforcements.len() {
            let done = self.reinforcements[owner].advance(before, now, &mut self.opponent_random);
            for reinforcing in done {
                let (speech, text, from) = match reinforcing {
                    Reinforcing::Approaching(from) => (
                        Speech::ReinforcementsApproaching,
                        campaign::ReinforcementText::Approaching,
                        from,
                    ),
                    Reinforcing::Arrived(from, worth) => {
                        self.bring_reinforcements(owner, worth);
                        (
                            Speech::ReinforcementsArrived,
                            campaign::ReinforcementText::Arrived,
                            from,
                        )
                    }
                };
                if owner == self.player {
                    self.announce(speech);
                    let name = campaign::territory_name(from);
                    if let Some(text) = campaign::reinforcement_text(text, &name) {
                        self.post_wrapped(&text);
                    }
                }
            }
        }
    }

    /// Brings a side reinforcements worth so much, bought as its starting forces are, and
    /// sends them home (0x522fd0): the player's come in where the player started, at the
    /// entrance from the territory the attack came from, and drive to the player's base; the
    /// enemy's at the entrance nearest where it started, and drive there.
    fn bring_reinforcements(&mut self, owner: usize, worth: i32) {
        let terrain = battlefield::terrain(self.battle_map);
        let start =
            self.side_starts[owner].unwrap_or_else(|| mission::Battle::base(self, owner as i32));
        let distance = |&(x, z): &(f32, f32)| (x - start.0).hypot(z - start.1);
        let nearest = terrain
            .entrances()
            .iter()
            .copied()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)));
        let (at, home) = if self.teams.is_played(owner) {
            let home = if owner == self.player {
                self.home
            } else {
                start
            };
            (start, if self.is_for_two() { start } else { home })
        } else {
            (nearest.unwrap_or(start), start)
        };
        let color = self
            .stats_rows()
            .get(owner)
            .map_or(TeamColor::Yellow, |row| row.color);
        let Reinforcements { house, tech, .. } = self.reinforcements[owner];
        for thing in units::starting_units(house, tech, worth, &mut self.opponent_random) {
            let anchor = (false, None, units::Anchor::Nearest);
            let id = self.next_unit_id;
            if units::put(
                &mut self.units,
                terrain,
                at,
                thing,
                (owner, color),
                anchor,
                id,
            )
            .is_some()
            {
                self.next_unit_id += 1;
                if let Some(index) = self.units.iter().position(|u| u.id == id) {
                    units::send_to_spot(&mut self.units, index, home, terrain);
                }
            }
        }
    }

    /// The time to the player's next reinforcements, as GAME.EXE writes it at the foot of the
    /// screen in a battle for a territory (0x4b7d00): minutes and seconds.
    pub fn reinforcement_timer_text(&self) -> Option<String> {
        let due = self.reinforcements.get(self.player)?.next()?;
        let now = (self.battle_time * units::UPDATES_PER_SECOND) as i32;
        let seconds = (due - now).max(0) / units::UPDATES_PER_SECOND as i32;
        let left = format!("{}:{:02}", seconds / 60, seconds % 60);
        campaign::reinforcement_text(campaign::ReinforcementText::Timer, &left)
    }

    /// How long a side takes to make things and what it pays: the player at the rules' own
    /// figures, a computer's side by its plan's terms.
    pub fn build_terms(&self, owner: usize) -> units::BuildTerms {
        owner
            .checked_sub(1)
            .filter(|_| !self.teams.is_played(owner))
            .and_then(|i| self.strategies.get(i))
            .map_or(units::BuildTerms::NORMAL, |plan| plan.terms)
    }

    /// Moves along what every building is making, and lets out what is done.
    fn work_on_making(&mut self, dt: f32) {
        let terrain = battlefield::terrain(self.battle_map);
        let terms: Vec<units::BuildTerms> =
            (0..self.money.len()).map(|o| self.build_terms(o)).collect();
        for maker in units::work_on_making(&mut self.units, &mut self.money, dt, &terms) {
            let id = self.next_unit_id;
            let Some(new) = units::finish_making(&mut self.units, terrain, maker, id) else {
                continue;
            };
            self.next_unit_id += 1;
            self.script_constructed.push(id);
            let made = self.units[new];
            let ordered = self.script_building.iter().position(|&(side, role)| {
                role == made.role && self.side_owner(side).is_some_and(|(o, _)| o == made.owner)
            });
            if let Some(ordered) = ordered {
                let (side, _) = self.script_building.remove(ordered);
                if side != 0 {
                    self.script_side_of.push((id, side));
                }
            }
            if self.units[new].owner == self.player {
                self.post_chat(format!("{} ready", self.units[new].name()));
                self.announce(Speech::UnitReady);
            } else if !self.teams.is_played(self.units[new].owner) {
                let owner = self.units[new].owner;
                let rally = match self.original_ais.get(owner - 1) {
                    Some(ai) => ai.home(),
                    None => self
                        .strategies
                        .get(owner - 1)
                        .and_then(|plan| plan.rally(&self.units, &self.teams)),
                };
                let point =
                    rally.unwrap_or_else(|| terrain.random_point(&mut self.opponent_random));
                units::send_to_spot(&mut self.units, new, point, terrain);
            }
        }
    }

    /// Sends each refinery just finished the harvester it brings its owner, the first time it
    /// is finished only: one taken over brings none. Its carryall stays, the owner's. And each
    /// side that has waited out its replacement while short of harvesters is given one more,
    /// its carryall flying off again.
    fn deliver_harvesters(&mut self, dt: f32) {
        let terrain = battlefield::terrain(self.battle_map);
        for i in 0..self.units.len() {
            let refinery = self.units[i];
            if !refinery.role.is_refinery()
                || !refinery.alive
                || refinery.is_under_construction()
                || self.refineries_served.contains(&refinery.id)
            {
                continue;
            }
            self.refineries_served.push(refinery.id);
            let ids = (self.next_unit_id, self.next_unit_id + 1);
            self.next_unit_id += 2;
            units::deliver_harvester(&mut self.units, terrain, (i, true), ids);
            self.script_delivered.push(ids.1);
            if refinery.owner == self.player {
                self.post_chat("Harvester on its way".to_string());
            }
        }
        for owner in 0..self.short_of_harvesters.len() {
            let wait = &mut self.short_of_harvesters[owner];
            let Some((refinery, missing)) = units::short_of_harvesters(&self.units, owner) else {
                continue;
            };
            // It runs down by as many as are missing, as GAME.EXE's does each update (0x53b406).
            *wait -= dt * missing as f32;
            if *wait > 0.0 {
                continue;
            }
            *wait = HARVESTER_REPLACEMENT_SECONDS;
            let ids = (self.next_unit_id, self.next_unit_id + 1);
            self.next_unit_id += 2;
            units::deliver_harvester(&mut self.units, terrain, (refinery, false), ids);
            self.script_delivered.push(ids.1);
            if owner == self.player {
                self.post_chat("Harvester on its way".to_string());
            }
        }
    }

    /// With crates on in a skirmish, drops one now and then somewhere on the ground nobody
    /// stands on; and in any battle pays whoever reaches one what is in it.
    fn drop_crates(&mut self, dt: f32) {
        if self.battle_kind == BattleKind::Skirmish && self.skirmish.crates {
            self.drop_crate(dt);
        }
        let opened = units::open_crates(&self.units, &mut self.crates, &mut self.money, dt);
        for (owner, found) in opened {
            let what = match found.gift {
                units::Gift::Money(money) => format!("${money}"),
                units::Gift::Unit(role) => {
                    self.let_out(owner, role, (found.x, found.z));
                    role.name().to_string()
                }
            };
            if owner == self.player {
                self.post_chat(format!("Crate: {what}"));
            }
        }
    }

    /// Lets a unit out of a crate for its opener, at the free spot nearest it.
    fn let_out(&mut self, owner: usize, role: Role, at: (f32, f32)) {
        let Some(color) = self.stats_rows().get(owner).map(|row| row.color) else {
            return;
        };
        let house = self.faction_of(owner);
        let terrain = battlefield::terrain(self.battle_map);
        let id = self.next_unit_id;
        let side = (owner, color);
        if units::put(
            &mut self.units,
            terrain,
            at,
            (role, house),
            side,
            (false, None, units::Anchor::Corner),
            id,
        )
        .is_some()
        {
            self.next_unit_id += 1;
        }
    }

    /// Drops a crate now and then somewhere on the ground nobody stands on.
    fn drop_crate(&mut self, dt: f32) {
        const CLEAR: f32 = 200.0;
        let terrain = battlefield::terrain(self.battle_map);
        self.crate_wait -= dt;
        if self.crate_wait <= 0.0 {
            let random = &mut self.crate_random;
            self.crate_wait = CRATE_SECONDS * (0.3 + 0.7 * battlefield::next_random(random));
            let (x, z) = terrain.random_point(random);
            let (least, most) = CRATE_MONEY;
            let steps = (battlefield::next_random(random) * (most / least) as f32) as i32;
            let clear = self
                .units
                .iter()
                .all(|u| (u.x - x).hypot(u.z - z) > CLEAR + u.radius());
            if self.crates.len() < CRATES_AT_MOST && terrain.can_walk(x, z) && clear {
                self.crates.push(units::Crate {
                    x,
                    z,
                    kind: units::CrateKind::Money,
                    gift: units::Gift::Money(least * (1 + steps)),
                    left: CRATE_LASTS,
                });
            }
        }
    }

    /// How much of this role the player's building has made so far, from 0 to 1, if it is
    /// making one.
    #[cfg(test)]
    pub fn making_progress(&self, role: Role) -> Option<f32> {
        self.making_progress_of(role, self.faction_of(self.player))
    }

    /// How much of this role of this house the player's building has made so far.
    pub fn making_progress_of(&self, role: Role, house: Faction) -> Option<f32> {
        if let Site::Building(on_site, left) = self.site
            && on_site == role
            && self.site_house == house
        {
            return Some(1.0 - left / role.build_seconds(house));
        }
        self.units
            .iter()
            .filter(|u| u.alive && u.owner == self.player && u.house == house)
            .find_map(|u| match u.making {
                Some((making, left)) if making == role => {
                    Some(1.0 - left / role.build_seconds(house).max(0.001))
                }
                _ => None,
            })
    }

    /// The number to show on this role's button: how many are ordered, once there is more than
    /// the one its dimming already shows.
    #[cfg(test)]
    pub fn queue_badge(&self, role: Role) -> Option<usize> {
        self.queue_badge_of(role, self.faction_of(self.player))
    }

    /// The number to show on the button of this role of this house.
    pub fn queue_badge_of(&self, role: Role, house: Faction) -> Option<usize> {
        // Walls show how many squares are still to go up, the one on its way among them.
        if role == Role::Wall && self.wall_plan.len() > 1 && self.site_house == house {
            return Some(self.wall_plan.len());
        }
        let orders: usize = self
            .units
            .iter()
            .filter(|u| u.alive && u.owner == self.player && u.house == house)
            .map(|u| u.orders_for(role))
            .sum();
        let shown_by_dimming = usize::from(self.making_progress_of(role, house).is_some());
        (orders > shown_by_dimming).then_some(orders)
    }

    /// Lets everything being made come out at once.
    #[cfg(test)]
    fn finish_all_making(&mut self) {
        for unit in &mut self.units {
            if let Some((_, left)) = &mut unit.making {
                *left = 0.0;
            }
        }
        self.work_on_making(0.0);
    }

    /// Keeps the camera on the unit it follows, and lets go once that is no longer there, or
    /// has become a building, which there is no following.
    fn follow_with_camera(&mut self) {
        let Some(id) = self.following else {
            return;
        };
        match self.followed(id) {
            Some((x, z)) => self.camera.look_at(x, z),
            None => self.following = None,
        }
    }

    /// Where a unit a camera follows is, unless it is gone or has become a building. A
    /// vehicle a carryall holds goes along with it.
    fn followed(&self, id: u32) -> Option<(f32, f32)> {
        let carried = self.carried.iter().map(|load| &load.vehicle);
        self.units
            .iter()
            .filter(|u| u.alive)
            .chain(carried)
            .find(|u| u.id == id && !u.kind.is_building())
            .map(|u| (u.x, u.z))
    }

    /// The picture-in-picture, opened as the main camera looks, a little farther out, if it
    /// was closed; kept open if it was closing (0x5785c0).
    fn open_pip(&mut self) -> &mut Pip {
        if self.pip.is_none() {
            self.ui_sounds.push(PIP_OPENS);
        }
        let main = self.camera;
        let pip = self.pip.get_or_insert_with(|| {
            let mut camera = main.still();
            camera.zoom_to(PIP_ZOOM, 0.0);
            camera.play(0.0);
            Pip {
                camera,
                following: None,
                closing: None,
            }
        });
        pip.closing = None;
        pip
    }

    /// One frame of the picture-in-picture: its camera doing what the script had it do, and
    /// closing once its time is up.
    fn play_pip(&mut self, dt: f32) {
        let Some(mut pip) = self.pip else {
            return;
        };
        pip.camera.play(dt);
        if let Some(id) = pip.following {
            match self.followed(id) {
                Some((x, z)) => pip.camera.look_at(x, z),
                None => pip.following = None,
            }
        }
        pip.closing = pip.closing.map(|left| left - dt);
        if pip.closing.is_some_and(|left| left <= 0.0) {
            self.pip = None;
            self.ui_sounds.push(PIP_CLOSES);
        } else {
            self.pip = Some(pip);
        }
    }

    /// The interface's sounds since this was last asked, by their sections in the sound
    /// tables.
    pub fn take_ui_sounds(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.ui_sounds)
    }

    /// Selects those of the player's wanted units that show on screen. If they are already
    /// selected, or none are on screen, selects them all across the map.
    fn select_among(&mut self, wanted: impl Fn(&Unit) -> bool) {
        let player = self.player;
        let wanted = |u: &Unit| u.is_selectable(player) && wanted(u);
        let view = self.view();
        let (width, height) = (self.width, self.height);
        let on_screen = |u: &Unit| {
            view.project(u.x, u.pick_height(), u.z)
                .is_some_and(|(x, y)| {
                    (0.0..width).contains(&x)
                        && (0.0..height).contains(&y)
                        && !hud::covers(x, y, width, height)
                })
        };
        let whole_map = self
            .units
            .iter()
            .filter(|u| wanted(u) && on_screen(u))
            .all(|u| u.selected);
        for unit in &mut self.units {
            unit.selected = wanted(unit) && (whole_map || on_screen(unit));
        }
    }

    /// The number key a unit is under, the lowest one if it is under several.
    pub fn group_number(&self, id: u32) -> Option<usize> {
        self.control_groups
            .iter()
            .position(|group| group.contains(&id))
            .map(|group| group + 1)
    }

    /// With Control assigns the selected to a number key. Otherwise selects those still left
    /// on it, wherever they are, on top of the present selection with Shift. A key with none
    /// left changes nothing.
    fn use_control_group(&mut self, number: usize, modifier: Option<Modifier>) {
        if modifier == Some(Modifier::Control) {
            let selected: Vec<u32> = self.selected_units().iter().map(|u| u.id).collect();
            if !selected.is_empty() {
                self.control_groups[number - 1] = selected;
            }
            return;
        }
        let group = &self.control_groups[number - 1];
        let player = self.player;
        let in_group = |u: &Unit| u.alive && u.is_selectable(player) && group.contains(&u.id);
        if !self.units.iter().any(in_group) {
            return;
        }
        let adding = modifier == Some(Modifier::Shift);
        for unit in &mut self.units {
            unit.selected = in_group(unit) || (adding && unit.selected);
        }
    }

    /// Whether the player has what makes this: the building it is made in, or for a building a
    /// deployed MCV, and what else it needs standing.
    pub fn can_produce(&self, role: Role) -> bool {
        self.can_produce_of(role, self.faction_of(self.player))
    }

    /// Whether the player has a building of this house that can make this role now, with
    /// what it needs standing.
    pub fn can_produce_of(&self, role: Role, house: Faction) -> bool {
        role.tech_level(house) <= self.tech()
            && self
                .units
                .iter()
                .any(|u| u.owner == self.player && u.house == house && u.can_make(role))
            && role.needs().is_none_or(|needed| self.has_standing(needed))
    }

    /// The tech level the player's side is at, which what it can make and upgrade waits for:
    /// in a campaign's battle one above the campaign's, as each side's starting forces and
    /// reinforcements are; elsewhere the highest.
    pub fn tech(&self) -> u32 {
        match &self.campaign {
            Some(campaign) if self.battle_kind == BattleKind::Campaign => {
                (campaign.tech + 1).min(MOST_TECH)
            }
            _ => MOST_TECH,
        }
    }

    /// Whether the player has a building of this role up and standing.
    fn has_standing(&self, role: Role) -> bool {
        self.units.iter().any(|u| {
            u.owner == self.player && u.alive && u.role == role && !u.is_under_construction()
        })
    }

    /// The mini-houses the player is allied with: in a skirmish, as it was set up; otherwise
    /// none.
    pub fn player_allies(&self) -> [Ally; 2] {
        if self.battle_kind == BattleKind::Skirmish {
            self.skirmish.allies
        } else {
            [Ally::None; 2]
        }
    }

    /// Whether a build tab can be used: the player has something that makes any of what is on
    /// it, or for the Vehicles tab a palace, as the superweapon is there. Otherwise it shows
    /// greyed out.
    /// Whether a build tab has something ready and waiting to be taken, which lights it up:
    /// a building to put down, or the palace's superweapon, charged, among the vehicles.
    pub fn tab_has_ready(&self, tab: BuildTab) -> bool {
        match tab {
            BuildTab::Buildings => matches!(self.site, Site::Ready(_)),
            BuildTab::Vehicles => {
                self.superweapon().is_some()
                    && self.recharge(self.player).is_some_and(|left| left <= 0.0)
            }
            _ => false,
        }
    }

    pub fn tab_enabled(&self, tab: BuildTab) -> bool {
        !self.menu(tab).is_empty()
    }

    /// Turns the build bar to a tab with something on it once the one it shows has nothing:
    /// the first of them, so the only one there is at once.
    fn follow_build_tabs(&mut self) {
        const TABS: [BuildTab; 3] = [BuildTab::Infantry, BuildTab::Vehicles, BuildTab::Buildings];
        if self.tab_enabled(self.build_tab) {
            return;
        }
        if let Some(tab) = TABS.into_iter().find(|&tab| self.tab_enabled(tab)) {
            self.build_tab = tab;
        }
    }

    /// Whether each unit is deployed, and how far along an MCV is with it.
    fn deploy_states(&self) -> Vec<(bool, units::Deployment)> {
        let states = self.units.iter().map(|u| (u.deployed, u.deployment));
        states.collect()
    }

    /// Has those of the player's units that have just begun to deploy, or to pack up, since
    /// these states say so: the first one's way, by all that went its way.
    fn answer_deploying(&mut self, before: &[(bool, units::Deployment)]) {
        let changed: Vec<(&Unit, bool)> = self
            .units
            .iter()
            .zip(before)
            .filter(|(u, was)| u.owner == self.player && (u.deployed, u.deployment) != **was)
            .map(|(u, &(was_deployed, _))| (u, was_deployed))
            .collect();
        let Some(&(_, packing)) = changed.first() else {
            return;
        };
        let speakers = changed
            .iter()
            .filter(|&&(_, was)| was == packing)
            .map(|(u, _)| (u.role, u.house))
            .collect();
        let said = if packing {
            Said::PackingUp
        } else {
            Said::Deploying
        };
        if self.is_here() {
            self.reply = Some((said, speakers));
        }
    }

    /// Moves along the building on its way, while the player has a deployed MCV to build it and
    /// money to pay for it as it goes.
    fn work_on_site(&mut self, dt: f32) {
        if let Site::Building(role, left) = self.site
            && self.can_produce(role)
        {
            let dt = dt * units::work_pace(&self.units, self.player);
            let terms = self.build_terms(self.player);
            let left = units::work_and_pay(
                (role, self.site_house),
                left,
                dt,
                &mut self.money[self.player],
                terms,
            );
            self.site = if left > 0.0 {
                Site::Building(role, left)
            } else if role == Role::Wall {
                self.put_up_wall();
                if self.wall_plan.is_empty() {
                    Site::Idle
                } else {
                    Site::Building(role, role.build_seconds(self.site_house))
                }
            } else {
                self.post_chat(format!("{} ready to place", role.name()));
                self.announce(Speech::ReadyToPlace);
                Site::Ready(role)
            };
        }
    }

    /// Puts up the next square of the wall on its way, done and paid for, where it was planned:
    /// if something has come to stand there since, that square is left out and paid back.
    fn put_up_wall(&mut self) {
        let Some((u, v)) = self.wall_plan.pop_front() else {
            return;
        };
        let terrain = battlefield::terrain(self.battle_map);
        if !units::cell_is_free(&self.units, terrain, (u, v)) {
            self.money[self.player] += Role::Wall.cost(self.site_house);
            return;
        }
        let side = (self.player, self.player_color());
        let at = battlefield::grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
        let mut wall = units::new_building(terrain, at, Role::Wall, side, self.next_unit_id);
        wall.join_house(self.site_house);
        wall.start_construction();
        self.units.push(wall);
        self.next_unit_id += 1;
        units::join_walls(&mut self.units);
    }

    /// The color the player's side is drawn in.
    fn player_color(&self) -> TeamColor {
        self.stats_rows()
            .get(self.player)
            .map_or(TeamColor::Blue, |row| row.color)
    }

    /// Whether a square of wall could go up there for the player: free rock they have seen.
    fn can_wall(&self, (u, v): (i32, i32)) -> bool {
        let terrain = battlefield::terrain(self.battle_map);
        let (x, z) = battlefield::grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
        units::cell_is_free(&self.units, terrain, (u, v))
            && self.sight_at(x, z) != Sight::Unexplored
    }

    /// The square under the cursor, on the map's grid.
    fn square_under_cursor(&self) -> Option<(i32, i32)> {
        let (x, z) = self.land_under_cursor()?;
        let (u, v) = battlefield::world_to_grid(x, z);
        Some((u.floor() as i32, v.floor() as i32))
    }

    /// Whether a wall could start on this square: one it could go up on, near enough to one
    /// of the player's buildings.
    fn can_start_wall(&self, (u, v): (i32, i32)) -> bool {
        let plot = units::Plot {
            u,
            v,
            cols: 1,
            rows: 1,
        };
        self.can_produce(Role::Wall)
            && self.can_wall((u, v))
            && units::is_near_building_of(&self.units, plot, self.player)
    }

    /// The squares the wall being placed would take, from where it starts to the cursor, once
    /// its start is picked.
    fn wall_route(&self) -> Option<Vec<(i32, i32)>> {
        let from = self.wall_start?;
        units::wall_route(from, self.square_under_cursor()?, |cell| {
            self.can_wall(cell)
        })
    }

    /// A click on the map while placing a wall: the first picks where it starts, the second
    /// where it ends, and the squares between go up one after another. Neither does anything
    /// where the wall cannot go.
    fn click_wall(&mut self) {
        let Some(cell) = self.square_under_cursor() else {
            return;
        };
        if self.wall_start.is_none() {
            if self.can_start_wall(cell) {
                self.wall_start = Some(cell);
            }
            return;
        }
        if let Some(route) = self.wall_route() {
            self.wall_start = None;
            self.order(Order::Wall(self.site_house, route));
        }
    }

    /// Stops placing a wall: back to picking its start once that is picked, or not placing it
    /// at all.
    fn call_off_wall(&mut self) {
        if self.wall_start.take().is_none() {
            self.site = Site::Idle;
        }
    }

    /// A click on a building's button: starts it, or takes it up to place once it is ready.
    /// A wall is placed first, and then built a square at a time.
    fn click_building(&mut self, role: Role, house: Faction) {
        if self.site != Site::Idle && self.site_house != house {
            return;
        }
        match self.site {
            Site::Idle if role == Role::Wall => {
                self.site_house = house;
                self.aiming_strike = false;
                self.site = Site::Placing(role);
                self.wall_start = None;
            }
            Site::Idle => self.order(Order::Construct(role, house)),
            Site::Ready(ready) if ready == role => {
                self.aiming_strike = false;
                self.site = Site::Placing(role);
                self.placing_facing = units::Facing::default();
                self.placing_press = None;
            }
            _ => {}
        }
    }

    /// Whether this building has to wait for another one on its way: only one goes up at a
    /// time, and there is no queue.
    pub fn is_held_up_by_site(&self, role: Role) -> bool {
        role.made_in().is_none() && self.site != Site::Idle && !self.site_of(role)
    }

    /// The building on its way, if it is of this role.
    fn site_of(&self, role: Role) -> bool {
        match self.site {
            Site::Idle => false,
            Site::Building(on_site, _) | Site::Ready(on_site) | Site::Placing(on_site) => {
                on_site == role
            }
        }
    }

    /// Whether this building is done and waiting to be placed.
    #[cfg(test)]
    pub fn is_ready_to_place(&self, role: Role) -> bool {
        self.is_ready_to_place_of(role, self.faction_of(self.player))
    }

    /// Whether this building of this house is done and waiting to be placed.
    pub fn is_ready_to_place_of(&self, role: Role, house: Faction) -> bool {
        self.site_house == house
            && (self.site == Site::Ready(role) || self.site == Site::Placing(role))
    }

    /// The building waiting to be placed and the grid squares it would take with the cursor
    /// where it is.
    /// With the button held down, a drag far enough towards one of the screen's corners turns
    /// what is being placed to look that way.
    fn turn_what_is_being_placed(&mut self) {
        const DRAG_TO_TURN: f32 = 24.0;
        let far_enough = DRAG_TO_TURN * ui_scale(self.height);
        let mouse = self.mouse;
        let Some(press) = &mut self.placing_press else {
            return;
        };
        let (dx, dy) = (mouse.0 - press.from.0, mouse.1 - press.from.1);
        if dx.hypot(dy) >= far_enough {
            press.turned = true;
            self.placing_facing = units::Facing::of_drag(dx, dy);
        }
    }

    /// Once a drag has turned the building being placed, its squares and the way it now looks,
    /// for an arrow pointing that way until the button comes up.
    pub fn placing_arrow(&self) -> Option<(units::Plot, (f32, f32))> {
        self.placing_press.filter(|press| press.turned)?;
        let (_, plot) = self.placing_plot()?;
        Some((plot, self.placing_facing.way_out()))
    }

    /// The place on the land itself under the cursor, up on what stands high too.
    pub fn land_under_cursor(&self) -> Option<(f32, f32)> {
        let terrain = battlefield::terrain(self.battle_map);
        self.view().land_at(terrain, self.mouse.0, self.mouse.1)
    }

    fn placing_plot(&self) -> Option<(Role, units::Plot)> {
        let Site::Placing(role) = self.site else {
            return None;
        };
        if role == Role::Wall {
            return None;
        }
        // Held down and dragged, the squares stay where they were pressed and only turn.
        let (x, y) = self.placing_press.map_or(self.mouse, |press| press.from);
        let terrain = battlefield::terrain(self.battle_map);
        let at = self.view().land_at(terrain, x, y)?;
        Some((
            role,
            role.plot_facing(self.faction_of(self.player), at, self.placing_facing),
        ))
    }

    /// The grid squares of the building being placed and what each shows: blocked unless it
    /// is free land the player has seen, near enough to one of their buildings.
    pub fn placing_squares(&self) -> Vec<((i32, i32), PlaceSquare)> {
        if self.site == Site::Placing(Role::Wall) {
            return self.wall_squares();
        }
        let Some((role, plot)) = self.placing_plot() else {
            return Vec::new();
        };
        let terrain = battlefield::terrain(self.battle_map);
        let reachable =
            self.can_produce(role) && units::is_near_building_of(&self.units, plot, self.player);
        role.plan_squares(self.faction_of(self.player), plot, self.placing_facing)
            .map(|(u, v)| {
                let (x, z) = battlefield::grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
                let can = reachable
                    && units::cell_is_free(&self.units, terrain, (u, v))
                    && self.sight_at(x, z) != Sight::Unexplored;
                let square = if !can {
                    PlaceSquare::Blocked
                } else if role.is_exit(
                    self.faction_of(self.player),
                    plot,
                    self.placing_facing,
                    (u, v),
                ) {
                    PlaceSquare::Exit
                } else {
                    PlaceSquare::Free
                };
                ((u, v), square)
            })
            .collect()
    }

    /// What a wall being placed shows: the one square under the cursor until its start is
    /// picked, then the squares it would run along to the cursor, or where it starts and the
    /// cursor's square blocked if it cannot get there.
    fn wall_squares(&self) -> Vec<((i32, i32), PlaceSquare)> {
        let Some(cursor) = self.square_under_cursor() else {
            return Vec::new();
        };
        let Some(start) = self.wall_start else {
            let square = if self.can_start_wall(cursor) {
                PlaceSquare::Free
            } else {
                PlaceSquare::Blocked
            };
            return vec![(cursor, square)];
        };
        match self.wall_route() {
            Some(route) => route
                .into_iter()
                .map(|cell| (cell, PlaceSquare::Free))
                .collect(),
            None if cursor == start => vec![(start, PlaceSquare::Free)],
            None => vec![(start, PlaceSquare::Free), (cursor, PlaceSquare::Blocked)],
        }
    }

    /// The building about to be placed, on its squares, and whether it can go there.
    pub fn placing_preview(&self) -> Option<(Unit, bool)> {
        let (role, plot) = self.placing_plot()?;
        let can = self
            .placing_squares()
            .iter()
            .all(|&(_, square)| square != PlaceSquare::Blocked);
        Some((self.building_on(role, plot, self.placing_facing), can))
    }

    /// The player's building ready to be placed, on these squares.
    fn building_on(&self, role: Role, plot: units::Plot, facing: Facing) -> Unit {
        let terrain = battlefield::terrain(self.battle_map);
        let side = (self.player, self.player_color());
        let mut building =
            units::new_building(terrain, plot.center(), role, side, self.next_unit_id);
        building.join_house(self.site_house);
        building.facing = facing;
        building
    }

    /// Whether a building of the player's can go up on these squares, whatever they have seen.
    fn fits(&self, role: Role, plot: units::Plot, facing: Facing) -> bool {
        let terrain = battlefield::terrain(self.battle_map);
        let house = self.faction_of(self.player);
        self.can_produce(role)
            && role.plot_facing(house, plot.center(), facing) == plot
            && units::is_near_building_of(&self.units, plot, self.player)
            && role
                .plan_squares(house, plot, facing)
                .all(|cell| units::cell_is_free(&self.units, terrain, cell))
    }

    /// A second click on one of the player's buildings that make units, soon after the first,
    /// makes it the primary of its kind: the one that makes them.
    fn pick_twice_for_primary(&mut self, picked: usize) {
        let unit = self.units[picked];
        let now = self.screen_elapsed;
        let twice = self
            .last_pick
            .is_some_and(|(id, at)| id == unit.id && now - at <= DOUBLE_CLICK_SECONDS);
        self.last_pick = Some((unit.id, now));
        let makes = unit.role.makes_units() && unit.kind.is_building();
        if twice && makes && unit.owner == self.player && !unit.primary {
            self.order(Order::Primary(unit.id));
        }
    }

    /// The tip text for what the cursor is over: a button making something, or a unit.
    pub fn tip(&self) -> Option<&'static str> {
        if !self.toggle_value(Toggle::ToolTips) {
            return None;
        }
        if let Some(Action::BuildCell(cell)) = self.hovered() {
            if self.build_entry(self.build_tab, cell) == Some(Entry::Superweapon) {
                return self.superweapon().map(Superweapon::name);
            }
            if let Some(Entry::Upgrade(role)) = self.build_entry(self.build_tab, cell) {
                return Some(match role {
                    Role::Refinery => "Refinery Pad",
                    Role::Mcv => "Upgrade Construction Yard",
                    _ => "Upgrade",
                });
            }
            return self.build_role(self.build_tab, cell).map(|role| {
                if self.can_produce(role) {
                    return role.name();
                }
                // What makes it stands, and has what it needs, but is not upgraded.
                let unmade = |u: &Unit| {
                    let mut upgraded = *u;
                    upgraded.upgrades = 1;
                    u.owner == self.player && !u.can_make(role) && upgraded.can_make(role)
                };
                if role.needs_upgraded_maker() && self.units.iter().any(unmade) {
                    return "Needs an upgrade";
                }
                match role.made_in().or_else(|| {
                    role.needs().filter(|_| {
                        self.units
                            .iter()
                            .any(|u| u.owner == self.player && u.can_make(role))
                    })
                }) {
                    Some(Role::Windtrap) => "Needs a Windtrap",
                    Some(Role::Barracks) => "Needs a Barracks",
                    Some(Role::Factory) => "Needs a Factory",
                    Some(_) => "Needs a Hangar",
                    None => "Needs a deployed MCV",
                }
            });
        }
        if !self.cursor_on_battlefield() || self.selection_anchor.is_some() {
            return None;
        }
        self.unit_near_cursor(|_| true).map(|(i, _)| {
            let unit = &self.units[i];
            self.script_tips
                .iter()
                .find(|&&(id, _)| id == unit.id)
                .and_then(|&(_, tip)| campaign::object_tip(tip))
                .unwrap_or(unit.name())
        })
    }

    /// What the tip says under a unit's name: that it is a replica, to its own side only
    /// (0x4bd701).
    pub fn tip_note(&self) -> Option<&'static str> {
        if !self.cursor_on_battlefield() || self.selection_anchor.is_some() {
            return None;
        }
        self.unit_near_cursor(|_| true)
            .filter(|&(i, _)| self.units[i].is_replica() && self.units[i].owner == self.player)
            .map(|_| "Replica")
    }

    /// With Control held, what a click would make the selected units fire on: anyone they
    /// are able to under the cursor, or else the ground there.
    fn forced_order_under_cursor(&self) -> Option<AttackOrder> {
        if !self.control_held || !self.can_order_attack_here() {
            return None;
        }
        let selected = self.selected_units();
        let able = |u: &Unit| {
            selected.iter().any(|s| {
                s.can_fire_on(u)
                    || s.can_attack_when_told(u, &self.teams)
                    || s.can_tend(u, &self.teams)
            })
        };
        if let Some((unit, _)) = self.unit_near_cursor(able) {
            return Some(AttackOrder::Unit(unit));
        }
        if !selected.iter().any(|s| s.can_fire_at_ground()) {
            return None;
        }
        self.land_under_cursor().map(AttackOrder::Place)
    }

    /// What the cursor should look like: what a click here would make the selected units do.
    pub fn cursor_look(&self) -> CursorLook {
        if self.scene_playing {
            return CursorLook::Wait;
        }
        let selected = self.selected_units();
        let look_at = |u: &Unit| {
            let armed = |s: &&Unit| {
                s.can_attack_when_told(u, &self.teams)
                    || s.can_bomb(u, &self.teams)
                    || (self.control_held && s.can_fire_on(u))
            };
            if selected.iter().any(|s| s.can_go_into(u, &self.teams)) {
                CursorLook::Capture
            } else if selected.iter().any(armed) {
                CursorLook::Attack
            } else if selected.iter().any(|s| s.can_fix(u, &self.teams)) {
                CursorLook::Heal
            } else {
                CursorLook::Carry
            }
        };
        match self.click_mode {
            Some(ClickMode::Sell) => return CursorLook::Sell,
            Some(ClickMode::Repair) => return CursorLook::Repair,
            Some(ClickMode::Put { .. }) => return CursorLook::Carry,
            Some(ClickMode::Route) if self.would_go_here() => return CursorLook::March,
            Some(ClickMode::March) if self.would_go_here() => return CursorLook::March,
            _ => {}
        }
        if self.selection_is_held()
            && self.can_order_attack_here()
            && self.unit_under_cursor().is_none()
        {
            return CursorLook::CantMove;
        }
        match self.projectable_under_cursor() {
            Some((_, true)) => return CursorLook::Attack,
            Some((_, false)) => return CursorLook::CantAttack,
            None => {}
        }
        match self.forced_order_under_cursor() {
            Some(AttackOrder::Place(_)) => CursorLook::Attack,
            Some(AttackOrder::Unit(unit)) => look_at(&self.units[unit]),
            None => match self.attackable_under_cursor() {
                Some(unit) => look_at(&self.units[unit]),
                None if self.boardable_under_cursor().is_some() => CursorLook::Board,
                None if self.unloadable_under_cursor().is_some() => CursorLook::Deploy,
                None if self.deployable_under_cursor().is_some() => {
                    match self
                        .deployable_under_cursor()
                        .map(|u| self.units[u].deployed)
                    {
                        Some(true) => CursorLook::Undeploy,
                        _ => CursorLook::Deploy,
                    }
                }
                None if self.pad_under_cursor().is_some() => CursorLook::Land,
                None if self.refinery_under_cursor().is_some() => CursorLook::Land,
                None if self.harvest_here().is_some() => CursorLook::Harvest,
                None if self.would_put_down_here() => CursorLook::Deploy,
                None if self.would_go_here() => CursorLook::Move,
                None => CursorLook::Arrow,
            },
        }
    }

    /// The player's building under the cursor, finished or not, that a click would sell.
    fn sellable_under_cursor(&self) -> Option<usize> {
        self.unit_under_cursor()
            .filter(|&i| self.units[i].owner == self.player && self.units[i].kind.is_building())
    }

    /// Puts a button's click mode on, or off if it is on.
    fn toggle_mode(&mut self, mode: ClickMode) {
        self.click_mode = (self.click_mode != Some(mode)).then_some(mode);
    }

    /// Whether a sidebar button shows lit: its click mode is on, the retreat is waiting for
    /// its second click, or everyone selected who can is in guard mode.
    pub fn hud_small_lit(&self, button: usize) -> bool {
        match button {
            SELL_BUTTON => self.click_mode == Some(ClickMode::Sell),
            REPAIR_BUTTON => self.click_mode == Some(ClickMode::Repair),
            WAYPOINT_BUTTON => self.click_mode == Some(ClickMode::Route),
            RETREAT_BUTTON => self.retreat_armed > 0.0,
            GUARD_BUTTON => {
                let mut guards = self
                    .units
                    .iter()
                    .filter(|u| u.selected && !u.kind.is_building() && u.weapon.is_armed())
                    .peekable();
                guards.peek().is_some() && guards.all(|u| u.guard.is_some())
            }
            _ => false,
        }
    }

    /// The retreat button: the first click asks, and a second one soon after gives the
    /// battle up.
    fn retreat(&mut self) {
        if self.retreat_armed > 0.0 {
            self.retreat_armed = 0.0;
            self.order(Order::Retreat);
        } else {
            self.retreat_armed = RETREAT_CONFIRM_SECONDS;
            self.post_chat("Retreat all units from the map? Click again to retreat".to_string());
        }
    }

    /// A click on the map with the repair button down: the player's building there starts
    /// being mended if it is hurt, or stops.
    fn click_repair(&mut self) {
        if let Some(building) = self.sellable_under_cursor() {
            self.order(Order::Repair(self.units[building].id));
        }
    }

    /// A click on the map with the waypoint button down: the selected who can move go there
    /// if they are on no route yet, and otherwise once they have been to the waypoints before
    /// it.
    fn click_waypoint(&mut self) {
        let Some(point) = self.land_under_cursor() else {
            return;
        };
        let ids: Vec<u32> = self
            .selected_units()
            .iter()
            .filter(|u| !u.kind.is_building())
            .map(|u| u.id)
            .collect();
        if !ids.is_empty() {
            if !self.routes.iter().any(|route| route.ids == ids) {
                self.answer(Said::Moving);
            }
            self.order(Order::Waypoint(ids, point));
        }
    }

    /// Adds a waypoint to these units' route, or sends them to it as the first of a new one.
    fn add_waypoint(&mut self, ids: Vec<u32>, point: (f32, f32)) {
        match self.routes.iter_mut().find(|route| route.ids == ids) {
            Some(route) => {
                route.ahead.push_back(point);
                if self.is_here() {
                    self.speeches.push(Speech::WaypointAdded);
                }
            }
            None => {
                // Whoever of them was on another route leaves it.
                self.leave_routes(&ids);
                let terrain = battlefield::terrain(self.battle_map);
                self.with_chosen(&ids, |game| {
                    units::order_move(&mut game.units, point, terrain, &game.teams);
                });
                self.routes.push(Route {
                    ids,
                    ahead: std::collections::VecDeque::new(),
                });
                self.announce(Speech::WaypointPlaced);
            }
        }
    }

    /// Takes these units off whatever routes they are on.
    fn leave_routes(&mut self, ids: &[u32]) {
        for route in &mut self.routes {
            route.ids.retain(|id| !ids.contains(id));
        }
        self.routes.retain(|route| !route.ids.is_empty());
    }

    /// Sends the units of each route on to its next waypoint once they have all come to the
    /// one before, and forgets routes that are done or whose units are gone.
    fn follow_routes(&mut self) {
        let terrain = battlefield::terrain(self.battle_map);
        for at in 0..self.routes.len() {
            let ids = self.routes[at].ids.clone();
            let on_route = |u: &Unit| u.alive && ids.contains(&u.id);
            if self.units.iter().any(|u| on_route(u) && u.is_moving()) {
                continue;
            }
            let Some(next) = self.routes[at].ahead.pop_front() else {
                self.routes[at].ids.clear();
                continue;
            };
            // Sent as a click with only them selected would send them.
            self.with_chosen(&ids, |game| {
                units::order_move(&mut game.units, next, terrain, &game.teams);
            });
        }
        self.routes.retain(|route| {
            !route.ids.is_empty()
                && self
                    .units
                    .iter()
                    .any(|u| u.alive && route.ids.contains(&u.id))
        });
    }

    /// The waypoints ahead of the selected units' routes, for drawing.
    pub fn waypoints(&self) -> Vec<(f32, f32)> {
        self.routes
            .iter()
            .filter(|route| {
                self.units
                    .iter()
                    .any(|u| u.selected && route.ids.contains(&u.id))
            })
            .flat_map(|route| route.ahead.iter().copied())
            .collect()
    }

    /// Sells the player's building for half what it cost: it is gone, and the money theirs.
    fn sell(&mut self, building: usize) {
        let sold = self.units.remove(building);
        let money = sold.role.cost(sold.house) / 2;
        self.money[self.player] += money;
        self.post_chat(format!("{} sold: ${money}", sold.role.name()));
        self.announce(Speech::BuildingSold);
    }

    /// The selected unit under the cursor that a click would deploy or bring back from that.
    fn deployable_under_cursor(&self) -> Option<usize> {
        if !self.can_order_attack_here() {
            return None;
        }
        self.unit_under_cursor().filter(|&unit| {
            let unit = &self.units[unit];
            unit.selected && self.can_switch_deployed(unit)
        })
    }

    /// Whether a unit could deploy where it is, or pack up: an MCV on the lower ground cannot,
    /// so it offers no deploy cursor.
    fn can_switch_deployed(&self, unit: &Unit) -> bool {
        unit.role.can_deploy()
            && !unit.yard_is_changing()
            && units::can_deploy_here(unit, battlefield::terrain(self.battle_map))
    }

    /// The APC under the cursor that a click would send the selected soldiers into.
    fn boardable_under_cursor(&self) -> Option<usize> {
        if !self.can_order_attack_here() {
            return None;
        }
        let selected = self.selected_units();
        self.unit_under_cursor().filter(|&apc| {
            let apc = &self.units[apc];
            selected.iter().any(|s| units::can_board(s, apc))
        })
    }

    /// The selected APC under the cursor that a click would let everyone on board out of.
    fn unloadable_under_cursor(&self) -> Option<usize> {
        if !self.can_order_attack_here() {
            return None;
        }
        self.unit_under_cursor().filter(|&apc| {
            let apc = &self.units[apc];
            apc.selected && apc.passengers.iter().any(Option::is_some)
        })
    }

    /// The player's landing pad under the cursor, if a click would land a selected machine on it.
    fn pad_under_cursor(&self) -> Option<usize> {
        if !self.can_order_attack_here() || !self.selected_units().iter().any(|u| u.role.lands()) {
            return None;
        }
        self.unit_under_cursor()
            .filter(|&unit| self.units[unit].role == Role::Helipad)
    }

    /// The player's refinery under the cursor, if a click would send a selected harvester to
    /// empty its load there.
    fn refinery_under_cursor(&self) -> Option<usize> {
        let loaded = |u: &&Unit| u.role == Role::Harvester && u.load > 0.0;
        if !self.can_order_attack_here() || !self.selected_units().iter().any(loaded) {
            return None;
        }
        self.unit_under_cursor().filter(|&unit| {
            let refinery = &self.units[unit];
            refinery.role.is_refinery() && !refinery.is_under_construction()
        })
    }

    /// The sand under the cursor, if what is selected is harvesters that a click would send to
    /// harvest it.
    fn harvest_here(&self) -> Option<(f32, f32)> {
        let selected = self.selected_units();
        let movers = || selected.iter().filter(|u| !u.kind.is_building());
        if !self.can_order_attack_here()
            || movers().next().is_none()
            || movers().any(|u| u.role != Role::Harvester)
            || self.unit_under_cursor().is_some()
        {
            return None;
        }
        let terrain = battlefield::terrain(self.battle_map);
        self.land_under_cursor()
            .filter(|&at| units::has_substance(terrain, at))
    }

    /// Whether a click here would send somewhere any of what is selected: whatever can move, a
    /// NIAB tank with its portal open and ready, a yard, which packs up and drives there, or a
    /// building that makes units, whose gathering point it would be.
    fn would_go_here(&self) -> bool {
        let goes = |u: &&Unit| {
            (u.deployed && u.role == Role::GuNiabTank && u.teleport == units::Teleport::Ready)
                || (u.deployed && u.role == Role::Mcv && !u.yard_is_changing())
                || !u.deployed
                    && match u.kind {
                        UnitKind::Tower => false,
                        UnitKind::Building => u.role.takes_gathering_point(),
                        _ => u.role.goes_where_told(),
                    }
        };
        self.can_order_attack_here()
            && self.selected_units().iter().any(goes)
            && self.unit_under_cursor().is_none()
            && self.view().ground_at(self.mouse.0, self.mouse.1).is_some()
    }

    /// Whether a click would send the selected carryalls here to put down what they hold:
    /// GAME.EXE shows its deploy cursor for it only if all that is selected could (0x4ba2d8).
    fn would_put_down_here(&self) -> bool {
        let selected = self.selected_units();
        self.can_order_attack_here()
            && !selected.is_empty()
            && selected
                .iter()
                .all(|u| u.carrying && u.role.goes_where_told())
            && self.unit_under_cursor().is_none()
            && self.view().ground_at(self.mouse.0, self.mouse.1).is_some()
    }

    #[cfg(test)]
    fn cursor_means_attack(&self) -> bool {
        self.cursor_look() == CursorLook::Attack
    }

    /// Ends the drag. A real box selects the player's units in it, replacing the old
    /// selection. Anything that stayed near its start on screen is a click: on one of the
    /// player's units it selects that unit, on an enemy they can fight it sends them after
    /// that enemy, and elsewhere it sends them there. With Control held it orders an attack
    /// on whatever is there, friend or bare ground. With `adding`, what it picks joins the
    /// selection instead, and a click that picks nothing does nothing, so that a near miss
    /// does not send everyone off.
    fn finish_selection(&mut self, adding: bool) {
        if self.selection_anchor.is_none() {
            return;
        }
        // A drag has only turned what is being placed; the click to put it down is still to come.
        if self.placing_press.take().is_some_and(|press| press.turned) {
            self.selection_anchor = None;
            return;
        }
        if self.site == Site::Placing(Role::Wall) {
            self.click_wall();
            self.selection_anchor = None;
            return;
        }
        if let Some((role, plot)) = self.placing_plot()
            && let Some((_, true)) = self.placing_preview()
        {
            // Ready, and not being placed any more, until the order is carried out.
            self.site = Site::Ready(role);
            self.order(Order::Place(role, plot, self.placing_facing));
            self.selection_anchor = None;
            return;
        }
        if matches!(self.site, Site::Placing(_)) {
            // Not there. It stays up until a good click, or a right click.
            self.selection_anchor = None;
            return;
        }
        if self.click_mode == Some(ClickMode::Sell) {
            // It stays down for the next sale until it is let go.
            if let Some(building) = self.sellable_under_cursor() {
                self.order(Order::Sell(self.units[building].id));
            }
            self.selection_anchor = None;
            return;
        }
        if self.click_mode == Some(ClickMode::Repair) {
            self.click_repair();
            self.selection_anchor = None;
            return;
        }
        if self.click_mode == Some(ClickMode::Route) {
            self.click_waypoint();
            self.selection_anchor = None;
            return;
        }
        if let Some(ClickMode::Put {
            role,
            house,
            owner,
            dug_in,
        }) = self.click_mode
        {
            self.put_here((role, house), owner, dug_in);
            self.selection_anchor = None;
            return;
        }
        if self.aiming_strike {
            let target = self.land_under_cursor();
            if let (Some(_), Some(at)) = (self.superweapon(), target) {
                self.order(Order::Strike(at));
                self.aiming_strike = false;
            }
            self.selection_anchor = None;
            return;
        }
        if !self.is_click_so_far() {
            let chosen: Vec<bool> = self
                .units
                .iter()
                .map(|u| self.in_selection_drag(u))
                .collect();
            for (unit, chosen) in self.units.iter_mut().zip(chosen) {
                unit.selected = chosen || (adding && unit.selected);
            }
        } else if self.selection_is_held() && self.unit_under_cursor().is_none() {
            // A yard putting itself together or folding up is told nothing meanwhile.
        } else if let Some((copied, has_room)) = self.projectable_under_cursor().filter(|_| !adding)
        {
            if has_room {
                self.order(Order::Attack(self.chosen(), self.units[copied].id));
                self.answer(Said::Attacking);
            }
        } else if let Some(order) = self.forced_order_under_cursor() {
            self.order(match order {
                AttackOrder::Unit(unit) => Order::ForceAttack(self.chosen(), self.units[unit].id),
                AttackOrder::Place(place) => Order::AttackPlace(self.chosen(), place),
            });
            self.answer(Said::Attacking);
        } else if let Some(chosen) = self.attackable_under_cursor() {
            self.order(Order::Attack(self.chosen(), self.units[chosen].id));
            self.answer(Said::Attacking);
        } else if let Some(apc) = self.boardable_under_cursor().filter(|_| !adding) {
            self.order(Order::Board(self.chosen(), self.units[apc].id));
        } else if let Some(apc) = self.unloadable_under_cursor().filter(|_| !adding) {
            self.order(Order::Unload(self.units[apc].id));
        } else if let Some(unit) = self.deployable_under_cursor().filter(|_| !adding) {
            // So two clicks on one that is not selected yet select it, then switch it.
            self.order(Order::Deploy(self.units[unit].id));
        } else if let Some(pad) = self.pad_under_cursor().filter(|_| !adding) {
            self.order(Order::Land(self.chosen(), self.units[pad].id));
        } else if let Some(refinery) = self.refinery_under_cursor().filter(|_| !adding) {
            self.order(Order::Dump(self.chosen(), self.units[refinery].id));
        } else if let Some(sand) = self.harvest_here().filter(|_| !adding) {
            self.order(Order::Harvest(self.chosen(), sand));
            self.answer(Said::Moving);
        } else if let Some(picked) = self.unit_under_cursor() {
            // A building, tower or not, is always picked on its own.
            let adding = adding && !self.units[picked].kind.is_building();
            for (i, unit) in self.units.iter_mut().enumerate() {
                let stays = adding && unit.selected && !unit.kind.is_building();
                unit.selected = i == picked || stays;
            }
            self.pick_twice_for_primary(picked);
        } else if adding {
            // Nothing picked, nothing to add.
        } else if let Some(target) = self.land_under_cursor() {
            self.order(Order::Go {
                units: self.chosen(),
                to: target,
                marching: self.click_mode == Some(ClickMode::March),
                holding: self.control_held,
            });
            self.answer(Said::Moving);
        }
        if self.click_mode == Some(ClickMode::March) {
            self.click_mode = None;
        }
        self.selection_anchor = None;
    }

    /// The nearest of the player's units to the cursor, within reach of a click.
    fn unit_under_cursor(&self) -> Option<usize> {
        self.unit_near_cursor(|u| u.is_selectable(self.player))
            .map(|(i, _)| i)
    }

    /// The wanted unit the cursor picks, and how far its middle is. What has its middle within reach comes first, then a machine or a
    /// soldier the cursor is on, then a building; of those the one with its middle nearest.
    fn unit_near_cursor(&self, wanted: impl Fn(&Unit) -> bool) -> Option<(usize, f32)> {
        let view = self.view();
        let reach = PICK_RADIUS * ui_scale(self.height);
        let wanted = |unit: &Unit| self.shows(unit) && wanted(unit);
        self.units
            .iter()
            .enumerate()
            .filter(|(_, unit)| wanted(unit))
            .filter_map(|(i, unit)| {
                let (x, y) = view.project(unit.x, unit.pick_height(), unit.z)?;
                let distance = (x - self.mouse.0).hypot(y - self.mouse.1);
                let on = if unit.kind.is_building() {
                    self.cursor_is_on_building(&view, unit)
                } else {
                    self.cursor_is_on_box(&view, unit)
                };
                let rank = match (distance <= reach, on) {
                    (true, _) => 0,
                    (false, true) if !unit.kind.is_building() => 1,
                    (false, true) => 2,
                    (false, false) => return None,
                };
                Some((rank, i, distance))
            })
            .min_by(|a, b| a.0.cmp(&b.0).then(a.2.total_cmp(&b.2)))
            .map(|(_, i, distance)| (i, distance))
    }

    /// Whether the cursor is anywhere on a machine or a soldier as it shows: in the box the
    /// original selects it by.
    fn cursor_is_on_box(&self, view: &battlefield::View, unit: &Unit) -> bool {
        let corners: Option<Vec<(f32, f32)>> = unit
            .selection_box()
            .iter()
            .map(|&(x, y, z)| view.project(x, y, z))
            .collect();
        corners.is_some_and(|corners| {
            is_on_box(
                std::array::from_fn(|i| corners[i]),
                std::array::from_fn(|i| corners[i + 4]),
                self.mouse,
            )
        })
    }

    /// Whether the cursor is anywhere on a building as it shows: on its base, its roof or the
    /// walls between them.
    fn cursor_is_on_building(&self, view: &battlefield::View, unit: &Unit) -> bool {
        const WALLS_SHARE_OF_TOP: f32 = 0.7;
        let plot = unit
            .role
            .plot_facing(unit.house, (unit.x, unit.z), unit.facing);
        let (low_u, low_v) = (plot.u as f32, plot.v as f32);
        let (high_u, high_v) = (low_u + plot.cols as f32, low_v + plot.rows as f32);
        let ground = [
            (low_u, low_v),
            (high_u, low_v),
            (high_u, high_v),
            (low_u, high_v),
        ]
        .map(|(u, v)| battlefield::grid_to_world(u, v));
        let top = unit.y + unit.role.building_top(unit.house) * WALLS_SHARE_OF_TOP;
        let corners_at = |y: f32| -> Option<Vec<(f32, f32)>> {
            ground.iter().map(|&(x, z)| view.project(x, y, z)).collect()
        };
        let (Some(base), Some(roof)) = (corners_at(unit.y), corners_at(top)) else {
            return false;
        };
        is_on_box(
            std::array::from_fn(|i| base[i]),
            std::array::from_fn(|i| roof[i]),
            self.mouse,
        )
    }

    pub fn player_money(&self) -> i32 {
        self.money[self.player]
    }

    /// Posts a message, scrolling out the oldest if the chat is full.
    /// Writes a message in the chat, over as many lines as it takes.
    fn post_wrapped(&mut self, text: &str) {
        let (width, px) = (
            hud::chat_width(self.width, self.height),
            hud::chat_text_px(self.height),
        );
        for row in crate::font::wrapped(text, width, px) {
            self.post_chat(row);
        }
    }

    fn post_chat(&mut self, text: String) {
        if !self.is_here() {
            return;
        }
        self.chat.push(ChatLine {
            text,
            posted_at: self.battle_time,
        });
        if self.chat.len() > hud::CHAT_LINES {
            self.chat.remove(0);
        }
    }

    /// The great house an owner's machines are built by. Outside a skirmish the enemy is of
    /// the house after the player's.
    pub fn faction_of(&self, owner: usize) -> Faction {
        let player = match self.battle_kind {
            BattleKind::Skirmish => self.skirmish.faction,
            _ => self.faction.unwrap_or(Faction::Atreides),
        };
        let campaign_enemy = || {
            let mission = self.mission?;
            Some(self.campaign.as_ref()?.enemy(mission))
        };
        match (self.battle_kind, owner) {
            (_, 0) => player,
            (BattleKind::Campaign, SECOND_PLAYER) if self.is_for_two() => player,
            (BattleKind::Skirmish, _) => self.skirmish.opponents[owner - 1].faction,
            (BattleKind::Campaign, _) => campaign_enemy().unwrap_or(player.next()),
            _ => player.next(),
        }
    }

    /// What colour a side's unit of this kind and house is: in a campaign a great house's in
    /// its house's colour, whichever side it is on; otherwise, or a sub-house's, its side's.
    /// The computer's plan for running an opponent.
    fn new_strategy(&self, owner: usize) -> Strategy {
        let kind = match self.battle_kind {
            BattleKind::Skirmish => self.skirmish.opponents[owner - 1].kind,
            // The tutorial's enemy takes its time.
            BattleKind::Tutorial => OpponentKind::Defensive,
            BattleKind::Campaign => OpponentKind::Competent,
        };
        let mut strategy = Strategy::new(owner, kind);
        strategy.tech = self.tech();
        // The computer builds by the difficulty the player picked for a skirmish.
        if self.battle_kind == BattleKind::Skirmish || self.is_for_two() {
            strategy.terms = units::BuildTerms::for_computer(self.skirmish.difficulty);
        }
        strategy
    }

    /// GAME.EXE's own computer for running an opponent: by the AI settings of its house, the
    /// map's territory and the battle's tech level, building as ours would.
    fn new_original_ai(&self, owner: usize) -> OriginalAi {
        let settings = original_ai::Settings::new(
            original_ai::data(),
            self.faction_of(owner),
            maps::tag(self.battle_map).as_deref(),
            self.tech(),
        );
        OriginalAi::new(owner, settings, self.new_strategy(owner).terms)
    }

    fn colour_of(&self, (role, house): (Role, Faction), side: TeamColor) -> TeamColor {
        let of_a_great_house = !matches!(role, Role::Extra(extra) if extra.house().is_none());
        if self.battle_kind == BattleKind::Campaign && of_a_great_house {
            house_color(house)
        } else {
            side
        }
    }

    /// The player, then each opponent in this battle.
    pub fn stats_rows(&self) -> Vec<StatsRow> {
        let setup = &self.skirmish;
        if self.battle_kind != BattleKind::Skirmish {
            // Each side in its house's colour, unless the script has painted the enemy's.
            let color = house_color(self.faction.unwrap_or(Faction::Atreides));
            let enemy_color = self
                .painted(mission::SOMEONE_SIDE)
                .unwrap_or_else(|| house_color(self.faction_of(1)));
            let mut rows = vec![
                StatsRow {
                    name: setup.commander.clone(),
                    faction: self.faction,
                    color,
                    allies: [Ally::None; 2],
                    money: self.money[0],
                },
                StatsRow {
                    name: "Enemy".to_string(),
                    faction: None,
                    color: enemy_color,
                    allies: [Ally::None; 2],
                    money: self.money[1],
                },
            ];
            if self.is_for_two() {
                rows.push(StatsRow {
                    name: self.commanders[1].clone(),
                    faction: self.faction,
                    color,
                    allies: [Ally::None; 2],
                    money: self.money[SECOND_PLAYER],
                });
            }
            return rows;
        }
        let mut rows = vec![StatsRow {
            name: setup.commander.clone(),
            faction: Some(setup.faction),
            color: setup.color,
            allies: setup.allies,
            money: self.money[0],
        }];
        for (i, opponent) in setup.opponents[..setup.ai_players as usize]
            .iter()
            .enumerate()
        {
            let person = self.commanders.get(i + 1).cloned();
            let computer = || format!("AI {} ({})", i + 1, opponent.kind.label());
            rows.push(StatsRow {
                name: person.unwrap_or_else(computer),
                faction: Some(opponent.faction),
                color: opponent.color,
                allies: opponent.allies,
                money: self.money[i + 1],
            });
        }
        rows
    }

    /// The diplomacy window's rows, and whether each is defeated: everyone of `stats_rows`,
    /// then the player's enemies and allies among the sides the script made, while they have
    /// anything standing. Those alike in colour, which look like one on the map, share a row.
    pub fn diplomacy_rows(&self) -> Vec<(StatsRow, bool)> {
        let mut rows: Vec<(StatsRow, bool)> = self
            .stats_rows()
            .into_iter()
            .enumerate()
            .map(|(owner, row)| (row, self.is_defeated(owner)))
            .collect();
        for (side, &owner) in (1..).zip(&self.script_owners) {
            let standing = self.units.iter().any(|u| {
                u.owner == owner && u.alive && u.role.counts_for_losing() && !u.is_replica()
            });
            let name = if units::are_enemies(&self.teams, self.player, owner)
                || units::are_enemies(&self.teams, owner, self.player)
            {
                "Enemy"
            } else if units::are_friends(&self.teams, self.player, owner) {
                "Ally"
            } else {
                continue;
            };
            let Some((_, color)) = self.side_owner(side).filter(|_| standing) else {
                continue;
            };
            let money = self.money[owner];
            let alike = rows
                .iter_mut()
                .find(|(row, _)| row.faction.is_none() && row.name == name && row.color == color);
            if let Some((row, defeated)) = alike {
                row.money += money;
                *defeated = false;
            } else {
                let row = StatsRow {
                    name: name.to_string(),
                    faction: None,
                    color,
                    allies: [Ally::None; 2],
                    money,
                };
                rows.push((row, false));
            }
        }
        rows
    }

    /// Counts the dead, clears them away, and decides the battle if that ends it: it is won
    /// when no enemy of the player is left, and lost when the player has nothing left, unless
    /// that is its script's to say.
    fn settle_casualties(&mut self) {
        // A replica that has faded away is simply gone, as is a worm's body: the worm goes
        // below by itself.
        self.units
            .retain(|u| u.alive || !(u.is_replica() || u.role == Role::SurfaceWorm));
        let mut lost_names = Vec::new();
        let mut lost_speeches = Vec::new();
        // What leaves a crate behind leaves it where it stood, to lie there until found.
        let left_behind: Vec<units::Crate> = self
            .units
            .iter()
            .filter(|u| !u.alive)
            .filter_map(|u| {
                let kind = u.role.crate_when_gone()?;
                Some(units::Crate {
                    x: u.x,
                    z: u.z,
                    kind,
                    gift: kind.gift(),
                    left: f32::INFINITY,
                })
            })
            .collect();
        self.crates.extend(left_behind);
        for unit in self.units.iter().filter(|u| !u.alive) {
            // Up in the air and not hit hard, it comes down in one piece. Otherwise it goes up
            // here, the harder it was hit past dead the more so.
            let overkill = unit.overkill();
            if unit.wound != units::Wound::Eaten {
                self.combat.throw_debris(unit);
            }
            if unit.wound == units::Wound::Eaten {
                // What a worm swallowed is gone whole, as the original takes it off the map.
            } else if unit.kind == UnitKind::Infantry {
                self.combat.drop_body(unit);
            } else if unit.kind == UnitKind::Vehicle {
                self.combat.blow_up_vehicle(unit);
            } else if unit.kind.flies() && !unit.is_grounded() && overkill < OVERKILL_BLOWS_APART {
                self.combat.shoot_down(unit);
            } else {
                if unit.kind.is_building() {
                    self.combat.fall(unit);
                } else {
                    self.combat.explode_destroyed(unit, unit.radius() * 2.0);
                }
                let made = Made::Died {
                    wound: unit.wound,
                    second: false,
                };
                self.combat.hear(unit, made);
            }
            // Whoever it has on board dies with it.
            let aboard = unit.passengers.iter().flatten().count() as i32;
            if unit.owner == self.player {
                self.lost.count(unit);
                self.lost.infantry += aboard;
                if unit.role.counts_for_stats() {
                    lost_names.push(unit.name());
                    lost_speeches.push(if unit.kind.is_building() {
                        Speech::BuildingLost
                    } else {
                        Speech::UnitLost
                    });
                }
            } else if units::are_enemies(&self.teams, self.player, unit.owner) {
                self.killed.count(unit);
                self.killed.infantry += aboard;
            }
        }
        // Out of a building destroyed come its soldiers, unless it went up with its side.
        let survivors: Vec<(Unit, Option<i32>)> = self
            .units
            .iter()
            .filter(|u| {
                !u.alive
                    && u.kind.is_building()
                    && u.wound != units::Wound::Eaten
                    && !self
                        .reported_defeated
                        .get(u.owner)
                        .copied()
                        .unwrap_or(false)
            })
            .map(|u| (*u, self.script_side(u)))
            .collect();
        self.units.retain(|u| u.alive);
        units::join_walls(&mut self.units);
        let terrain = battlefield::terrain(self.battle_map);
        for (building, side) in survivors {
            let Some(role) = building.role.survivor(building.house) else {
                continue;
            };
            for _ in 0..building.role.infantry_when_gone(building.house) {
                let id = self.next_unit_id;
                let placed = units::put(
                    &mut self.units,
                    terrain,
                    (building.x, building.z),
                    (role, building.house),
                    (building.owner, building.color),
                    (false, None, units::Anchor::Nearest),
                    id,
                );
                if let Some(placed) = placed {
                    self.next_unit_id += 1;
                    if let Some(side) = side.filter(|&side| side != 0) {
                        self.script_side_of.push((placed, side));
                    }
                }
            }
        }
        for name in lost_names {
            self.post_chat(format!("{name} lost"));
        }
        for speech in lost_speeches {
            self.announce(speech);
        }
        if self.script_decides() {
            return;
        }
        self.report_defeats();
        if self.outcome.is_some() {
            return;
        }
        // Whom a script brings in besides those who fight the battle need not be beaten.
        let fought_by = self.stats_rows().len();
        let standing = || {
            self.units
                .iter()
                .filter(|u| u.owner < fought_by && self.keeps_its_side(u))
        };
        // Two allies win and lose together.
        let player_left = standing()
            .any(|u| u.owner == self.player || self.is_for_two() && self.teams.is_played(u.owner));
        let enemies_left =
            standing().any(|u| units::are_enemies(&self.teams, self.player, u.owner));
        if !player_left {
            self.decide(Outcome::Defeat);
        } else if !enemies_left {
            self.decide(Outcome::Victory);
        }
    }

    /// Whether only the battle's script says who has won: in every scripted one but those for
    /// a territory, as in GAME.EXE (0x57ab5b).
    fn script_decides(&self) -> bool {
        self.script.is_some() && !self.is_for_territory()
    }

    /// Whether the battle is one of the campaign's for a territory.
    fn is_for_territory(&self) -> bool {
        self.battle_kind == BattleKind::Campaign
            && matches!(self.mission, Some(Mission::Attack(_) | Mission::Defend(..)))
    }

    /// Whether a unit's side is not beaten while it has it. A replica keeps no side standing.
    fn keeps_its_side(&self, unit: &Unit) -> bool {
        let counts = if self.script.is_some() && self.is_for_territory() {
            unit.role.counts_for_losing_in_campaign()
        } else {
            unit.role.counts_for_losing()
        };
        counts && !unit.is_replica()
    }

    /// The battle is decided, unless it already was.
    fn decide(&mut self, outcome: Outcome) {
        if self.outcome.is_some() {
            return;
        }
        self.outcome = Some(outcome);
        // The side that has won cheers: the player's on a victory, their enemies' on a defeat.
        // Among several who play, the battle may go on for the others, and nobody does.
        if self.teams.people().len() == 1 || self.is_for_two() {
            let (teams, player) = (&self.teams, self.player);
            units::cheer(&mut self.units, |owner| {
                let enemy = units::are_enemies(teams, player, owner);
                owner < teams.len() && enemy == (outcome == Outcome::Defeat)
            });
        }
        self.announce(match outcome {
            Outcome::Victory => Speech::Victory,
            Outcome::Defeat => Speech::Defeat,
        });
        self.key_paused = false;
        self.aiming_strike = false;
        self.outcome_elapsed = 0.0;
    }

    /// Whether this side has lost everything, the player being owner 0.
    pub fn is_defeated(&self, owner: usize) -> bool {
        self.reported_defeated.get(owner) == Some(&true)
    }

    /// Posts a message for each side that has just lost everything.
    fn report_defeats(&mut self) {
        let rows = self.stats_rows();
        for (owner, row) in rows.iter().enumerate() {
            let beaten = !self
                .units
                .iter()
                .any(|u| u.owner == owner && self.keeps_its_side(u));
            if beaten && !self.reported_defeated[owner] {
                self.reported_defeated[owner] = true;
                self.post_chat(format!("{} defeated", row.name));
                // All it has left, units and buildings, dies with it (0x53b4c0).
                for unit in self.units.iter_mut().filter(|u| {
                    u.owner == owner
                        && u.alive
                        && !matches!(u.role, Role::Prop(_) | Role::Extra(_))
                        && !u.role.is_incidental()
                }) {
                    unit.alive = false;
                }
            }
        }
    }

    fn show_battle_stats(&mut self) {
        if self.battle_kind == BattleKind::Skirmish {
            self.leave_session();
        }
        self.in_battle = false;
        self.stats_open = false;
        self.set_screen(Screen::BattleStats);
    }

    /// Past the statistics, each kind of battle returns to where it belongs. A campaign goes
    /// back to its map with what the battle won or lost, or straight into its first battle
    /// again if that was lost.
    fn leave_battle_stats(&mut self) {
        match self.battle_kind {
            BattleKind::Skirmish if !self.commanders.is_empty() => {
                self.leave_session();
                self.open_lobby(None);
            }
            BattleKind::Skirmish => self.set_screen(Screen::SkirmishSetup),
            BattleKind::Tutorial => self.set_screen(Screen::SinglePlayerMenu),
            BattleKind::Campaign => {
                let won = self.outcome == Some(Outcome::Victory);
                let phase = self.campaign.as_ref().map(|campaign| campaign.phase);
                let standing = self.standing.take();
                let standing = standing.unwrap_or_else(|| self.standing_buildings());
                self.briefing = None;
                if let (Some(campaign), Some(mission)) = (&mut self.campaign, self.mission.take()) {
                    campaign.keep(mission, standing);
                    campaign.finish(mission, won);
                }
                self.picked = None;
                // A chapter opening is saved, as the original saves it.
                // Two who play it together keep no saved games of it.
                if self.session.is_none()
                    && self.campaign.as_ref().map(|campaign| campaign.phase) != phase
                {
                    self.autosave();
                }
                self.interlude = match (&self.campaign, phase) {
                    (Some(campaign), Some(phase)) => campaign.interlude(phase),
                    _ => Vec::new(),
                };
                if self.interlude.is_empty() {
                    self.back_to_campaign();
                } else {
                    self.set_screen(Screen::Interlude(0));
                }
            }
        }
    }

    /// On from a campaign's battle and the movies after it: into its first battle again if
    /// that was lost, to the main menu once the campaign is won, else to its map.
    fn back_to_campaign(&mut self) {
        match self.campaign.as_ref().map(Campaign::next) {
            Some(Next::Fight(Mission::Start)) => self.fight(Mission::Start),
            Some(Next::Won) => self.leave_campaign(),
            _ => self.set_screen(Screen::CampaignMap),
        }
    }

    /// Ends the campaign under way, for the main menu.
    fn leave_campaign(&mut self) {
        self.leave_session();
        self.campaign = None;
        self.set_screen(Screen::MainMenu);
    }

    /// On to the campaign's next movie between its battles, or past the last to its map.
    fn next_interlude(&mut self) {
        match self.screen {
            Screen::Interlude(at) if at + 1 < self.interlude.len() => {
                self.set_screen(Screen::Interlude(at + 1));
            }
            _ => {
                self.interlude.clear();
                match self.interlude_back.take() {
                    Some(screen) => self.set_screen(screen),
                    None => self.back_to_campaign(),
                }
            }
        }
    }

    /// The file, without `.BIK`, of the campaign's movie the screen shows now, if it shows one.
    pub fn interlude_movie(&self) -> Option<&'static str> {
        match self.screen {
            Screen::Interlude(at) => self.interlude.get(at).copied(),
            _ => None,
        }
    }

    /// The buildings and towers left standing, of every house, as a territory keeps them
    /// once its battle is over.
    fn standing_buildings(&self) -> Vec<campaign::Kept> {
        let standing = self.units.iter().filter(|u| {
            u.alive
                && u.owner != units::NEUTRAL
                && matches!(u.kind, UnitKind::Building | UnitKind::Tower)
                && !matches!(u.role, Role::Prop(_))
        });
        standing
            .map(|u| campaign::Kept {
                role: u.role,
                house: u.house,
                at: (u.x, u.z),
                facing: u.facing,
                health: u.health,
            })
            .collect()
    }

    /// Puts back for the enemy's side what its house kept standing on the territory, where it
    /// stood, unless something stands there now.
    fn put_back_kept(&mut self, kept: &[campaign::Kept]) {
        let terrain = battlefield::terrain(self.battle_map);
        let color = self
            .stats_rows()
            .get(1)
            .map_or(TeamColor::Yellow, |row| row.color);
        for kept in kept {
            let plot = kept.role.plot_facing(kept.house, kept.at, kept.facing);
            let mut taken = self.units.iter().filter(|u| u.alive).filter_map(Unit::plot);
            if taken.any(|theirs| plot.cells().any(|cell| theirs.contains(cell))) {
                continue;
            }
            let thing = (kept.role, kept.house);
            let color = self.colour_of(thing, color);
            // A construction yard is an MCV dug in.
            let dug_in = kept.role == Role::Mcv;
            let anchor = (dug_in, Some(kept.facing), units::Anchor::Nearest);
            let id = self.next_unit_id;
            if units::put(
                &mut self.units,
                terrain,
                kept.at,
                thing,
                (1, color),
                anchor,
                id,
            )
            .is_some()
            {
                self.next_unit_id += 1;
                if let Some(unit) = self.units.iter_mut().find(|u| u.id == id) {
                    unit.health = kept.health;
                }
            }
        }
        units::join_walls(&mut self.units);
    }

    /// The question the campaign's map asks now, if any: whether to defend a territory, or
    /// which side to take.
    pub fn question(&self) -> Option<Next> {
        (self.screen == Screen::CampaignMap).then_some(())?;
        let next = self.campaign.as_ref()?.next();
        matches!(next, Next::Defend(..) | Next::Side).then_some(next)
    }

    /// What the question says.
    pub fn question_text(&self) -> Option<String> {
        let data = campaign::data();
        match self.question()? {
            Next::Defend(at, by) => {
                let name = data?.territories.get(at)?.name.as_str();
                Some(format!("{} attacks {name}. Defend it?", by.label()))
            }
            // The original's own words for it.
            _ => Some("Choose Side".to_string()),
        }
    }

    /// The territory of the campaign's map under this point of the screen, by its shape.
    fn territory_at(&self, point: (f32, f32)) -> Option<usize> {
        let place = campaign_place(self.width, self.height);
        campaign::data()?.territories.iter().position(|territory| {
            territory
                .fill
                .iter()
                .any(|&triangle| is_in_triangle(triangle.map(&place), point))
        })
    }

    /// The battle that follows the campaign map's Attack: the territory picked, if it can be
    /// attacked, or the mission the campaign has come to.
    pub fn next_battle(&self) -> Option<Mission> {
        let campaign = self.campaign.as_ref()?;
        match campaign.next() {
            Next::Pick => campaign.attack(self.picked?),
            Next::Fight(mission) => Some(mission),
            _ => None,
        }
    }

    /// Opens the briefing of a battle, after the units of a tech level not yet shown.
    fn brief(&mut self, mission: Mission) {
        self.briefing = Some(mission);
        self.set_screen(Screen::Briefing);
        if self
            .campaign
            .as_ref()
            .is_some_and(|c| c.tech > self.units_shown)
        {
            self.show_new_units();
        }
    }

    fn show_new_units(&mut self) {
        if let Some(campaign) = &self.campaign {
            self.units_shown = campaign.tech;
            self.new_unit = 0;
            self.new_unit_since = 0.0;
            self.set_screen(Screen::NewUnits);
        }
    }

    /// The new units of the tech level last shown.
    fn new_units(&self) -> Vec<&'static NewUnit> {
        self.campaign
            .as_ref()
            .map_or_else(Vec::new, |campaign| campaign.new_units(self.units_shown))
    }

    /// The new unit the screen shows, and for how many seconds it has.
    pub fn new_unit_shown(&self) -> Option<(&'static NewUnit, f32)> {
        let unit = *self.new_units().get(self.new_unit)?;
        Some((unit, self.screen_elapsed - self.new_unit_since))
    }

    /// On to the next of the new units, or back to the one before, round from the last to
    /// the first.
    fn browse_new_units(&mut self, next: bool) {
        let count = self.new_units().len();
        if count > 0 {
            self.new_unit = (self.new_unit + if next { 1 } else { count - 1 }) % count;
            self.new_unit_since = self.screen_elapsed;
        }
    }

    /// Fights a battle of the campaign, on the original's map for it if the disc has it.
    fn fight(&mut self, mission: Mission) {
        let Some(campaign) = &self.campaign else {
            return;
        };
        let (house, phase) = (campaign.house, campaign.phase);
        let map = maps::by_id(&campaign.map_id(mission)).unwrap_or(0);
        // In a battle for a territory, the house the player fights.
        let enemy = match mission {
            Mission::Attack(at) => campaign.owners.get(at).copied(),
            Mission::Defend(_, by) => Some(by),
            _ => None,
        };
        let tech = campaign.tech;
        let from = campaign.attacked_from(mission);
        let kept = enemy.map_or_else(Vec::new, |enemy| campaign.kept(mission, enemy));
        let reinforced_from =
            enemy.map(|enemy| [house, enemy].map(|h| campaign.reinforced_from(mission, h)));
        self.mission = Some(mission);
        self.briefing = None;
        self.start_battle(map, Some(house), BattleKind::Campaign);
        // The first mission's script gives the player what they start with, 10 000 credits.
        if mission == Mission::Start {
            for &owner in self.teams.people() {
                self.money[owner] = 0;
            }
            if let Some(lines) = campaign::start_script(house) {
                self.start_script(lines);
            }
        }
        // A battle for a territory runs its own script, where the disc has one for the phase,
        // and one past the territories its own.
        let script = match mission {
            Mission::Attack(at) => campaign::mission_script(house, phase, false, at),
            Mission::Defend(at, _) => campaign::mission_script(house, phase, true, at),
            Mission::Start => None,
            _ => campaign::battle_script(house, mission),
        };
        if let Some(lines) = script {
            self.clear_for_script();
            self.side_starts[0] = player_start(battlefield::terrain(self.battle_map), mission);
            if let Some(enemy) = enemy {
                let terrain = battlefield::terrain(self.battle_map);
                let near = kept.first().map(|kept| kept.at);
                let start = terrain.player_start(from);
                self.side_starts = [start, terrain.computer_start(near), start.map(beside)];
                let sides = [(0, house), (1, enemy), (SECOND_PLAYER, house)];
                self.add_starting_forces(tech, &sides, &kept);
                let tech = (tech + 1).min(MOST_TECH);
                let from = reinforced_from.unwrap_or_default();
                let from = [&from[0], &from[1], &from[0]];
                self.reinforcements = [house, enemy, house]
                    .iter()
                    .zip(from)
                    .take(self.money.len())
                    .map(|(&h, from)| Reinforcements::new(h, tech, from, &mut self.opponent_random))
                    .collect();
            } else {
                let forces: Vec<_> = given_forces(mission).iter().map(|&o| (o, house)).collect();
                self.add_starting_forces(tech, &forces, &kept);
            }
            self.run_first_script(lines);
            // Put back after the script's first run, so as not to stand where it builds.
            self.put_back_kept(&kept);
        }
    }

    /// What GAME.EXE gives each of these owners, of these houses, in a battle of the campaign,
    /// whether the player attacks or defends, before its script first runs (its CreateGame and
    /// AddStartingUnitsToWorld): the player an MCV, and the enemy a construction yard, built,
    /// unless it has one of those `kept` for it (0x42e9b0); and each units of its house up to
    /// its tech level, one above the campaign's, worth the rules' `UnitValueAttacker` for the
    /// player and `UnitValueDefender` for the enemy, put down a little apart.
    fn add_starting_forces(
        &mut self,
        tech: u32,
        sides: &[(usize, Faction)],
        kept: &[campaign::Kept],
    ) {
        let has_yard = kept.iter().any(|kept| kept.role == Role::Mcv);
        let terrain = battlefield::terrain(self.battle_map);
        let fought_by = self.money.len();
        for &(owner, house) in sides.iter().filter(|&&(owner, _)| owner < fought_by) {
            let player = self.teams.is_played(owner);
            let color = self
                .stats_rows()
                .get(owner)
                .map_or(TeamColor::Yellow, |row| row.color);
            let (x, z) = self.side_starts[owner]
                .unwrap_or_else(|| crate::mission::Battle::base(self, owner as i32));
            let worth = if player {
                UNIT_VALUE_ATTACKER
            } else {
                UNIT_VALUE_DEFENDER
            };
            let tech = (tech + 1).min(MOST_TECH);
            let put = |units: &mut Vec<Unit>, thing, at, dug_in, id| {
                units::put(
                    units,
                    terrain,
                    at,
                    thing,
                    (owner, color),
                    (dug_in, None, units::Anchor::Nearest),
                    id,
                )
            };
            let mcv_at = if player { (x, z - 128.0) } else { (x, z) };
            if (player || !has_yard)
                && put(
                    &mut self.units,
                    (Role::Mcv, house),
                    mcv_at,
                    !player,
                    self.next_unit_id,
                )
                .is_some()
            {
                self.next_unit_id += 1;
            }
            for thing in units::starting_units(house, tech, worth, &mut self.script_random) {
                // GAME.EXE spreads them up to 63 to either side along x.
                let apart = (battlefield::xorshift(&mut self.script_random) % 127) as f32 - 63.0;
                if put(
                    &mut self.units,
                    thing,
                    (x + 128.0 + apart, z),
                    false,
                    self.next_unit_id,
                )
                .is_some()
                {
                    self.next_unit_id += 1;
                }
            }
        }
    }

    /// Starts the battle as its mission's script has it, in place of a base a side: the
    /// script puts down what each side has.
    fn start_script(&mut self, lines: &[Vec<Token>]) {
        self.clear_for_script();
        self.run_first_script(lines);
    }

    /// Clears the battle for a script to set it up: only what its map has standing stays.
    fn clear_for_script(&mut self) {
        self.pip = None;
        self.units.clear();
        self.next_unit_id = 0;
        self.script_updates = 0;
        self.script_clock = 0.0;
        self.script_sides = 0;
        self.script_random = self.start_random;
        self.script_frozen = false;
        self.script_side_of.clear();
        self.script_owners.clear();
        self.script_hunting.clear();
        self.script_chickens.clear();
        self.script_shufflers.clear();
        self.script_entering.clear();
        self.script_frigates.clear();
        self.script_threats.clear();
        self.script_constructed.clear();
        self.script_delivered.clear();
        self.script_timer = None;
        self.script_building.clear();
        self.script_attacks.clear();
        self.script_leaving.clear();
        self.script_ai.clear();
        self.script_ordered.clear();
        self.script_teams.clear();
        self.script_tips.clear();
        self.script_colors.clear();
        self.radar_given = false;
        self.radar_alert = None;
        // What the map has standing is there before the script first looks: its palace, say,
        // which a script wins on once it is gone.
        self.place_map_objects();
    }

    /// Runs a battle's script for the first time, and keeps it to run on.
    fn run_first_script(&mut self, lines: &[Vec<Token>]) {
        let mut script = Script::new(lines);
        script.run(self);
        self.script = Some(script);
        self.give_second_player_mcv();
        units::join_walls(&mut self.units);
        if let Some(&Unit { x, z, .. }) = self.units.iter().find(|u| u.owner == self.player) {
            self.home = (x, z);
            self.camera.look_at(x, z);
        }
        self.update_fog();
    }

    /// The second of two players has an MCV at a start of their own unless something of theirs
    /// is there already, as the original gives them one (0x47e9e0).
    fn give_second_player_mcv(&mut self) {
        if !self.is_for_two() || self.units.iter().any(|u| u.owner == SECOND_PLAYER) {
            return;
        }
        let Some((owner, color)) = self.side_owner(mission::SECOND_SIDE) else {
            return;
        };
        let thing = (Role::Mcv, self.faction_of(owner));
        // Where a map is too narrow beside the first player, by them.
        for side in [mission::SECOND_SIDE, 0] {
            let at = mission::Battle::base(self, side);
            let placed = units::put(
                &mut self.units,
                battlefield::terrain(self.battle_map),
                at,
                thing,
                (owner, color),
                (false, None, units::Anchor::Nearest),
                self.next_unit_id,
            );
            if placed.is_some() {
                self.next_unit_id += 1;
                return;
            }
        }
    }

    /// Puts down what the battle's map has standing on it from the start, of what we know: its
    /// walls, buildings and units, each whose the map says, the player's, the enemy's or
    /// nobody's; its barrels, wrecks and such, which are nobody's; and its crates.
    fn place_map_objects(&mut self) {
        let terrain = battlefield::terrain(self.battle_map);
        for object in terrain.objects() {
            let (column, row) = object.cell;
            let at = battlefield::grid_to_world(column as f32 + 0.5, row as f32 + 0.5);
            if let Some(kind) = units::CrateKind::named(&object.name) {
                self.crates.push(units::Crate {
                    x: at.0,
                    z: at.1,
                    kind,
                    gift: kind.gift(),
                    left: f32::INFINITY,
                });
                continue;
            }
            let Some((role, house)) = Role::named(&object.name) else {
                continue;
            };
            let owner = match object.owner {
                _ if role.is_incidental() => units::NEUTRAL,
                battlefield::MapOwner::Player => 0,
                battlefield::MapOwner::Computer => 1,
                battlefield::MapOwner::Nobody => units::NEUTRAL,
            };
            let color = match self.stats_rows().get(owner) {
                Some(row) => self.colour_of((role, house), row.color),
                None if owner == units::NEUTRAL => TeamColor::Yellow,
                None => continue,
            };
            let dug_in = object.name.ends_with(CONSTRUCTION_YARD);
            let facing = Some(Facing::numbered(object.facing));
            let id = self.next_unit_id;
            let placed = units::put(
                &mut self.units,
                terrain,
                at,
                (role, house),
                (owner, color),
                (dug_in, facing, units::Anchor::Corner),
                id,
            );
            if placed.is_some() {
                self.next_unit_id += 1;
            }
        }
    }

    /// Runs the battle's script for each of its updates `dt` seconds bring, until the battle
    /// is decided.
    fn run_script(&mut self, dt: f32) {
        let Some(mut script) = self.script.take() else {
            return;
        };
        self.script_clock += dt * SCRIPT_UPDATES_PER_SECOND;
        while self.script_clock >= 1.0 && self.outcome.is_none() {
            self.script_clock -= 1.0;
            self.script_updates += 1;
            script.run(self);
            self.script_constructed.clear();
            self.script_delivered.clear();
            self.script_attacks.clear();
            for (side, quarry) in self.script_hunting.clone() {
                self.go_hunting(side, quarry);
            }
            if self.script_updates % SCRIPT_UPDATES_PER_SECOND as i32 == 0 {
                self.run_chickens();
                self.run_shufflers();
            }
            self.go_into_buildings();
        }
        self.script = Some(script);
    }

    /// The time a script's timer shows, as the original writes it: hours, minutes and
    /// seconds, the hours padded to two places.
    pub fn timer_text(&self) -> Option<String> {
        let seconds = self.script_timer?;
        Some(format!(
            "{:2}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        ))
    }

    /// The lines of speech the battle's script has asked for since last asked.
    pub fn take_mission_lines(&mut self) -> Vec<u16> {
        std::mem::take(&mut self.mission_lines)
    }

    /// The point of the battle's map of this name, or where it would be on a map without it:
    /// a base at a start, anything else in the middle.
    fn map_point(&self, name: &str) -> (f32, f32) {
        let terrain = battlefield::terrain(self.battle_map);
        let start = |n: usize| terrain.starts().get(n).copied();
        let (right, bottom) = terrain.extent();
        terrain
            .point(name)
            .or(match name {
                PLAYER_BASE_POINT => start(0),
                ENEMY_BASE_POINT => start(1),
                _ => None,
            })
            .unwrap_or((right / 2.0, bottom / 2.0))
    }

    /// Puts what the script asks for on the map for one of its sides: the player's own, any
    /// other the enemy's. Exactly where, or else at the free spot nearest.
    /// Puts what a script names on the map: placed exactly, facing a way, or brought in.
    fn put_scripted(
        &mut self,
        side: i32,
        kind: u16,
        at: (f32, f32),
        facing: Option<Facing>,
    ) -> Option<u32> {
        let name = campaign::kind_name(kind)?;
        let thing = Role::named(name)?;
        let (owner, color) = self.side_owner(side)?;
        let color = if owner == units::NEUTRAL || self.painted(side).is_some() {
            color
        } else {
            self.colour_of(thing, color)
        };
        // A construction yard is one dug in, put down or brought; only one put down stands
        // about its back row.
        let dug_in = name.ends_with(CONSTRUCTION_YARD);
        let anchor = match facing {
            Some(_) if dug_in => units::Anchor::Yard,
            Some(_) => units::Anchor::Middle,
            None => units::Anchor::Nearest,
        };
        let terrain = battlefield::terrain(self.battle_map);
        let id = self.next_unit_id;
        let placed = units::put(
            &mut self.units,
            terrain,
            at,
            thing,
            (owner, color),
            (dug_in, facing, anchor),
            id,
        )?;
        self.next_unit_id += 1;
        self.script_side_of.push((placed, side));
        // A refinery the script puts down brings no harvester: the script puts its own down.
        if thing.0.is_refinery() {
            self.refineries_served.push(placed);
        }
        Some(placed)
    }

    fn leave_battle(&mut self) {
        self.in_battle = false;
        self.key_paused = false;
        self.stats_open = false;
        self.leave_session();
        self.set_screen(Screen::MainMenu);
    }

    fn click_battle_minimap(&mut self) {
        if self.screen != Screen::InGame || self.key_paused || self.stats_open {
            return;
        }
        let rect = hud::minimap_rect(self.width, self.height);
        if let Some((x, z)) =
            battlefield::minimap_to_world(rect, self.map_extent(), self.mouse.0, self.mouse.1)
        {
            self.minimap_dragging = true;
            self.camera.look_at(x, z);
            self.following = None;
        }
    }

    /// Follows the cursor until release, holding to the minimap's edge if it wanders off.
    fn drag_battle_minimap(&mut self) {
        if !self.minimap_dragging || self.key_paused {
            return;
        }
        self.following = None;
        let rect = hud::minimap_rect(self.width, self.height);
        let (x, y, size) = rect;
        let px = self.mouse.0.clamp(x, x + size - 0.01);
        let py = self.mouse.1.clamp(y, y + size - 0.01);
        if let Some((world_x, world_z)) =
            battlefield::minimap_to_world(rect, self.map_extent(), px, py)
        {
            self.camera.look_at(world_x, world_z);
        }
    }

    /// Where the H key sends the selected: the place the player's base started.
    fn home(&self) -> (f32, f32) {
        self.home
    }

    /// How far the battle's map reaches along x and along z.
    pub fn map_extent(&self) -> (f32, f32) {
        battlefield::terrain(self.battle_map).extent()
    }

    /// What each side of a skirmish starts with besides its MCV: a base built about it, dug in,
    /// if the setup asks for a prebuilt one; and the setup's number of its house's starting
    /// units, as the original puts them down by its start (0x480e80).
    fn set_up_skirmish_starts(&mut self) {
        let terrain = battlefield::terrain(self.battle_map);
        let mcvs: Vec<Unit> = self.units.clone();
        for mcv in mcvs {
            let side = (mcv.owner, mcv.color);
            let start = (mcv.x, mcv.z);
            if self.skirmish.prebuilt_base
                && let Some(yard) = self.units.iter_mut().find(|u| u.id == mcv.id)
                && units::can_deploy_here(yard, terrain)
            {
                units::switch_deployed(yard);
                for role in PREBUILT_BASE {
                    let id = self.next_unit_id;
                    let placed = units::put(
                        &mut self.units,
                        terrain,
                        start,
                        (role, mcv.house),
                        side,
                        (false, Some(Facing::default()), units::Anchor::Nearest),
                        id,
                    );
                    if placed.is_some() {
                        self.next_unit_id += 1;
                    }
                }
            }
            let count = self.skirmish.units.max(0) as usize;
            for (role, house) in units::skirmish_units(mcv.house, count) {
                let at = units::skirmish_unit_spot(start, &mut self.start_random);
                let id = self.next_unit_id;
                let placed = units::put(
                    &mut self.units,
                    terrain,
                    at,
                    (role, house),
                    side,
                    (false, None, units::Anchor::Nearest),
                    id,
                );
                if placed.is_some() {
                    self.next_unit_id += 1;
                }
            }
        }
    }

    fn start_battle(&mut self, map: usize, faction: Option<Faction>, kind: BattleKind) {
        let skirmish = kind == BattleKind::Skirmish;
        self.battle_map = map;
        self.faction = faction;
        self.battle_kind = kind;
        self.side_starts = [None; 3];
        self.reinforcements.clear();
        self.outcome = None;
        self.outcome_elapsed = 0.0;
        self.killed = Casualties::default();
        self.lost = Casualties::default();
        self.camera = Camera::centered_on(battlefield::terrain(map).extent());
        self.scene_playing = false;
        self.script_camera = self.camera;
        self.camera.open();
        self.in_battle = true;
        self.pausable = self.session.is_none();
        if self.session.is_none()
            && let Some(own) = self.own_setup.take()
        {
            // Gone on alone from a game joined, it is this player's own again.
            self.skirmish = own;
        }
        self.commanders = match &self.session {
            Some(session) => session
                .room
                .members
                .iter()
                .map(|m| m.name.clone())
                .collect(),
            None => Vec::new(),
        };
        self.here = self
            .session
            .as_ref()
            .map_or(0, |session| self.owner_of_member(session.me));
        if let Some(session) = &mut self.session {
            session.load_battle();
        }
        self.standing = None;
        self.player = self.here;
        (self.turn_seconds, self.turn_steps) = (0.0, 0);
        self.key_paused = false;
        self.stats_open = false;
        self.battle_time = 0.0;
        self.battles_begun += 1;
        self.build_tab = BuildTab::Infantry;
        self.build_pages = [0; 5];
        self.money = if skirmish {
            vec![self.skirmish.money; 1 + self.skirmish.ai_players as usize]
        } else {
            vec![DEFAULT_BATTLE_MONEY; 1 + self.commanders.len().max(1)]
        };
        self.refineries_served.clear();
        self.short_of_harvesters = vec![HARVESTER_REPLACEMENT_SECONDS; self.money.len()];
        self.crates.clear();
        self.crate_wait = CRATE_SECONDS / 2.0;
        self.crate_random = map as u32 * 2 + 7;
        self.chat.clear();
        let colors: Vec<TeamColor> = self.stats_rows().iter().map(|row| row.color).collect();
        self.teams = units::Relations::of_teams(&(0..colors.len()).collect::<Vec<_>>());
        let people = 0..self.commanders.len().max(1);
        self.teams
            .set_people(people.map(|member| self.owner_of_member(member)).collect());
        if self.is_for_two() {
            self.teams.set(0, SECOND_PLAYER, units::Stance::Friend);
            self.teams.set(SECOND_PLAYER, 0, units::Stance::Friend);
        }
        self.reported_defeated = vec![false; colors.len()];
        self.units = units::spawn(battlefield::terrain(map), &colors, &mut self.start_random);
        if let Some(&Unit { x, z, .. }) = self.units.iter().find(|u| u.owner == self.player) {
            self.home = (x, z);
            self.camera.look_at(x, z);
        }
        let houses: Vec<Faction> = (0..colors.len()).map(|o| self.faction_of(o)).collect();
        for unit in &mut self.units {
            unit.join_house(houses[unit.owner]);
        }
        self.next_unit_id = self.units.len() as u32;
        if skirmish {
            self.set_up_skirmish_starts();
        }
        // Fog of war can be turned on in a skirmish's setup; elsewhere there is the shroud.
        self.fog = match kind {
            BattleKind::Skirmish => self.skirmish.fog_of_war.then(Fog::new),
            _ => Some(Fog::lasting()),
        };
        self.update_fog();
        self.carried.clear();
        self.control_groups = Default::default();
        self.following = None;
        self.site = Site::Idle;
        self.wall_start = None;
        self.wall_plan.clear();
        self.opponent_random = map as u32 * 2 + 1;
        self.strategies = (1..colors.len())
            .map(|owner| self.new_strategy(owner))
            .collect();
        self.original_ais = match self.settings.original_opponent {
            true => (1..colors.len())
                .map(|owner| self.new_original_ai(owner))
                .collect(),
            false => Vec::new(),
        };
        self.combat = Combat::default();
        self.worms = units::Worms::new(map as u32 * 2 + 5);
        self.aiming_strike = false;
        self.click_mode = None;
        self.routes.clear();
        self.market = Market::open(self.faction_of(self.player), self.start_random);
        self.frigate = None;
        self.seats = self
            .teams
            .people()
            .iter()
            .filter(|&&owner| owner != self.player)
            .map(|&owner| {
                let house = self.faction_of(owner);
                let seat = Seat {
                    site: Site::Idle,
                    site_house: house,
                    wall_plan: Default::default(),
                    market: Market::open(house, self.start_random),
                    frigate: None,
                    routes: Vec::new(),
                };
                (owner, seat)
            })
            .collect();
        self.speeches.clear();
        self.last_said.clear();
        self.health_seen.clear();
        self.was_short_of_power = None;
        self.constructing_seen.clear();
        self.retreat_armed = 0.0;
        self.recharges.clear();
        self.cash_due.clear();
        self.script = None;
        self.mission_lines.clear();
        self.set_screen(Screen::Loading);
    }

    pub fn menu_seconds(&self) -> f32 {
        self.menu_seconds
    }

    /// Keeps the intro's or a faction's movie screen up for as long as the movie now starting
    /// on it plays.
    pub fn start_movie(&mut self) {
        self.movie_playing = matches!(
            self.screen,
            Screen::Intro | Screen::Movie(_) | Screen::Opening(_) | Screen::Interlude(_)
        );
    }

    /// Starts the tutorial: the original's, on its own map as its script has it, where the
    /// disc has both; on the first map otherwise.
    fn start_tutorial(&mut self) {
        let map = maps::by_id(campaign::TUTORIAL_MAP);
        match map.zip(campaign::tutorial_script()) {
            Some((map, lines)) => {
                self.start_battle(map, None, BattleKind::Tutorial);
                self.start_script(lines);
            }
            None => self.start_battle(0, None, BattleKind::Tutorial),
        }
    }

    /// Starts a house's campaign with its first battle.
    fn start_campaign(&mut self, house: Faction) {
        self.campaign = Some(Campaign::new(house, self.start_random));
        self.units_shown = 0;
        self.picked = None;
        self.fight(Mission::Start);
    }

    /// Fights this battle of the campaign under way, as picking it on the map and accepting
    /// its briefing would.
    pub fn fight_in_campaign(&mut self, mission: Mission) {
        self.picked = None;
        self.fight(mission);
    }

    /// Goes straight into a territory's battle by its script's name on the disc, `ATP1M7FR`,
    /// in a campaign set up as it would be by then. Whether the disc has such a battle.
    pub fn play_mission(&mut self, name: &str) -> bool {
        let Some((house, phase, mission)) = campaign::named_mission(name) else {
            return false;
        };
        self.campaign = Some(Campaign::at(house, phase, mission, self.start_random));
        self.units_shown = 0;
        self.picked = None;
        self.fight(mission);
        true
    }

    /// Ends the intro, its movie over or skipped: the menu opens at once, or as soon as what
    /// it shows is read.
    fn leave_intro(&mut self) {
        self.movie_playing = false;
        if self.files_read {
            self.set_screen(Screen::MainMenu);
        } else {
            self.screen_elapsed = INTRO_SECONDS;
        }
    }

    /// The movie has ended: on to what follows its screen, unless it was skipped already.
    pub fn end_movie(&mut self) {
        if std::mem::take(&mut self.movie_playing) {
            match self.screen {
                Screen::Intro => self.leave_intro(),
                Screen::Movie(faction) => self.finish_movie(faction),
                Screen::Opening(house) => self.start_campaign(house),
                Screen::Interlude(_) => self.next_interlude(),
                _ => {}
            }
        }
    }

    /// Whether one of the menus shows now, out of battle: not the intro, a movie or loading.
    pub fn is_in_menus(&self) -> bool {
        !self.in_battle
            && !matches!(
                self.screen,
                Screen::Intro
                    | Screen::Movie(_)
                    | Screen::Opening(_)
                    | Screen::Interlude(_)
                    | Screen::Loading
                    | Screen::InGame
            )
    }

    /// Whether a movie is what shows now.
    pub fn is_playing_movie(&self) -> bool {
        self.movie_playing
    }

    /// Seconds since the current screen opened, for simple animation.
    pub fn screen_elapsed(&self) -> f32 {
        self.screen_elapsed
    }

    /// How far a build tab's symbol has turned: the shown tab's since it was shown, the
    /// others' none.
    pub fn tab_turned(&self, tab: BuildTab) -> f32 {
        let (shown, since) = self.tab_shown;
        if tab == shown && tab == self.build_tab {
            (self.screen_elapsed - since).max(0.0)
        } else {
            0.0
        }
    }

    pub fn slider_value(&self, id: SliderId) -> i32 {
        match id {
            SliderId::GameSpeed => self.settings.game_speed,
            SliderId::ScrollRate => self.settings.scroll_rate,
            SliderId::MouseSpeed => self.settings.mouse_speed,
            SliderId::GraphicsQuality => self.settings.graphics_quality,
            SliderId::MusicVolume => self.settings.music_volume,
            SliderId::SoundVolume => self.settings.sound_volume,
            SliderId::VoiceVolume => self.settings.voice_volume,
            SliderId::AiPlayers => self.skirmish.ai_players,
            SliderId::Money => self.skirmish.money,
            SliderId::Units => self.skirmish.units,
        }
    }

    /// As many opponents as the chosen map has places for besides the player's.
    fn most_ai_players(&self) -> i32 {
        maps::list()
            .get(self.skirmish.map)
            .map_or(OPPONENT_SLOTS, |map| map.players.saturating_sub(1))
            .clamp(1, OPPONENT_SLOTS) as i32
    }

    fn set_slider(&mut self, id: SliderId, value: i32) {
        let old_ai_players = self.skirmish.ai_players as usize;
        let value = if id == SliderId::AiPlayers {
            let guests = self
                .session
                .as_ref()
                .map_or(0, |s| s.room.members.len() - 1);
            value.clamp(1.max(guests as i32), self.most_ai_players())
        } else {
            value
        };
        let field = match id {
            SliderId::GameSpeed => &mut self.settings.game_speed,
            SliderId::ScrollRate => &mut self.settings.scroll_rate,
            SliderId::MouseSpeed => &mut self.settings.mouse_speed,
            SliderId::GraphicsQuality => &mut self.settings.graphics_quality,
            SliderId::MusicVolume => &mut self.settings.music_volume,
            SliderId::SoundVolume => &mut self.settings.sound_volume,
            SliderId::VoiceVolume => &mut self.settings.voice_volume,
            SliderId::AiPlayers => &mut self.skirmish.ai_players,
            SliderId::Money => &mut self.skirmish.money,
            SliderId::Units => &mut self.skirmish.units,
        };
        *field = value;
        if id == SliderId::AiPlayers {
            self.skirmish
                .assign_opponent_colors(old_ai_players, value as usize);
        }
    }

    pub fn toggle_value(&self, toggle: Toggle) -> bool {
        match toggle {
            Toggle::ToolTips => self.settings.tool_tips,
            Toggle::TargetLines => self.settings.target_lines,
            Toggle::Superweapons => self.skirmish.superweapons,
            Toggle::PrebuiltBase => self.skirmish.prebuilt_base,
            Toggle::LivingWorld => self.skirmish.living_world,
            Toggle::Crates => self.skirmish.crates,
            Toggle::FogOfWar => self.skirmish.fog_of_war,
            Toggle::OriginalOpponent => self.settings.original_opponent,
        }
    }

    fn flip(&mut self, toggle: Toggle) {
        let field = match toggle {
            Toggle::ToolTips => &mut self.settings.tool_tips,
            Toggle::TargetLines => &mut self.settings.target_lines,
            Toggle::Superweapons => &mut self.skirmish.superweapons,
            Toggle::PrebuiltBase => &mut self.skirmish.prebuilt_base,
            Toggle::LivingWorld => &mut self.skirmish.living_world,
            Toggle::Crates => &mut self.skirmish.crates,
            Toggle::FogOfWar => &mut self.skirmish.fog_of_war,
            Toggle::OriginalOpponent => &mut self.settings.original_opponent,
        };
        *field = !*field;
    }

    fn edit_name(&mut self, key: Key) {
        match key {
            Key::Char(c) if self.skirmish.commander.len() < COMMANDER_NAME_MAX => {
                self.skirmish.commander.push(c);
            }
            Key::Backspace => {
                self.skirmish.commander.pop();
            }
            Key::Enter | Key::Escape => self.name_focused = false,
            Key::Char(_) | Key::Tab | Key::Pause | Key::Up | Key::Down | Key::Other => {}
        }
    }

    /// A key pressed with the console open, or the one that opens it.
    fn console_key(&mut self, key: Key) {
        match key {
            Key::Char('~' | '`') => self.console.open = !self.console.open,
            Key::Escape => self.console.open = false,
            Key::Backspace => {
                self.console.line.pop();
            }
            Key::Enter => {
                let line = std::mem::take(&mut self.console.line);
                self.console.recalled = None;
                let command = line.trim();
                if !command.is_empty()
                    && self.console.commands.last().map(String::as_str) != Some(command)
                {
                    self.console.commands.push(command.to_string());
                }
                self.run_command(&line);
            }
            Key::Char(c) => self.console.line.push(c),
            Key::Tab => self.complete(),
            Key::Up => {
                let commands = &self.console.commands;
                let at = match self.console.recalled {
                    Some(at) => at.saturating_sub(1),
                    None if commands.is_empty() => return,
                    None => commands.len() - 1,
                };
                self.console.recalled = Some(at);
                self.console.line = commands[at].clone();
            }
            Key::Down => {
                let Some(at) = self.console.recalled else {
                    return;
                };
                self.console.recalled = (at + 1 < self.console.commands.len()).then_some(at + 1);
                self.console.line = self
                    .console
                    .recalled
                    .map_or_else(String::new, |at| self.console.commands[at].clone());
            }
            Key::Pause | Key::Other => {}
        }
    }

    /// Completes the console's last word, a command or what `add` puts, as far as all that
    /// fit it agree; when that adds nothing, lists them.
    fn complete(&mut self) {
        let line = &self.console.line;
        let (before, word) = line.split_at(line.rfind(' ').map_or(0, |at| at + 1));
        let choices = match before.split_whitespace().collect::<Vec<_>>()[..] {
            [] => CONSOLE_COMMANDS.map(String::from).to_vec(),
            ["add"] => units::rules_names(),
            ["movie"] => campaign::movie_files()
                .into_iter()
                .map(String::from)
                .collect(),
            _ => Vec::new(),
        };
        let word = word.to_ascii_lowercase();
        let fitting: Vec<&String> = choices
            .iter()
            .filter(|choice| choice.to_ascii_lowercase().starts_with(&word))
            .collect();
        let Some(first) = fitting.first() else {
            return;
        };
        let agreed = (0..=first.len())
            .rev()
            .find(|&len| {
                fitting.iter().all(|choice| {
                    choice
                        .get(..len)
                        .is_some_and(|start| start.eq_ignore_ascii_case(&first[..len]))
                })
            })
            .unwrap_or(0);
        if fitting.len() == 1 {
            self.console.line = format!("{before}{first} ");
        } else if agreed > word.len() {
            self.console.line = format!("{before}{}", &first[..agreed]);
        } else {
            let fitting: Vec<&str> = fitting.iter().map(|name| name.as_str()).collect();
            self.list_in_columns(&fitting);
        }
    }

    /// Writes names into the console in columns, the console's letters all being as wide.
    fn list_in_columns(&mut self, names: &[&str]) {
        let width = names.iter().map(|name| name.len()).max().unwrap_or(0);
        let listed = names.chunks(CONSOLE_NAMES_A_LINE).map(|names| {
            let row: Vec<String> = names.iter().map(|name| format!("{name:width$}")).collect();
            row.join("  ").trim_end().to_string()
        });
        self.console
            .lines
            .extend(listed.map(|names| (ConsoleLine::Help, names)));
    }

    /// Does what a line typed into the console says, and writes it and the answer there.
    fn run_command(&mut self, line: &str) {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() {
            return;
        }
        self.console
            .lines
            .push((ConsoleLine::Said, format!("> {line}")));
        let answer = match words[..] {
            ["exit"] => {
                self.quit = true;
                return;
            }
            [command, ..] if self.session.is_some() && command != "help" => {
                vec!["Not in a game with others".to_string()]
            }
            ["help"] => {
                let help = CONSOLE_HELP.map(|line| (ConsoleLine::Help, line.to_string()));
                self.console.lines.extend(help);
                return;
            }
            ["add", name] => vec![self.ask_to_put(name, self.player)],
            ["add", name, side] => match side.parse() {
                Ok(side) => vec![self.ask_to_put(name, side)],
                Err(_) => vec![format!("{side} is not a side's number")],
            },
            ["info"] => self.selected_info(),
            ["money"] => vec![self.give_money(None, self.player)],
            ["money", credits] => match credits.parse() {
                Ok(credits) => vec![self.give_money(Some(credits), self.player)],
                Err(_) => vec![format!("{credits} is not a number of credits")],
            },
            ["money", credits, side] => match (credits.parse(), side.parse()) {
                (Ok(credits), Ok(side)) => vec![self.give_money(Some(credits), side)],
                _ => vec![format!("{credits} {side}: credits and a side's number")],
            },
            ["reveal"] => vec![self.reveal()],
            ["win"] => vec![self.end_battle(Outcome::Victory)],
            ["lose"] => vec![self.end_battle(Outcome::Defeat)],
            ["tech"] => vec![self.set_tech(None)],
            ["tech", level] => match level.parse() {
                Ok(level) => vec![self.set_tech(Some(level))],
                Err(_) => vec![format!("{level} is not a tech level")],
            },
            ["veteran", rank] => match rank.parse() {
                Ok(rank) => vec![self.promote_selected(rank)],
                Err(_) => vec![format!("{rank} is not a rank")],
            },
            ["movie", name] => vec![self.play_movie(name)],
            ["movies"] => {
                let files = campaign::movie_files();
                if files.is_empty() {
                    vec!["No campaign's movies: the disc's campaign is not read".to_string()]
                } else {
                    self.list_in_columns(&files);
                    return;
                }
            }
            _ => vec![format!("Unknown command: {}; help lists them", words[0])],
        };
        let answer = answer.into_iter().map(|line| (ConsoleLine::Said, line));
        self.console.lines.extend(answer);
    }

    /// What the selected units are: their rules' section, side, health, rank and place.
    fn selected_info(&self) -> Vec<String> {
        let selected = self.selected_units();
        if self.screen != Screen::InGame || selected.is_empty() {
            return vec!["Nothing is selected".to_string()];
        }
        selected
            .into_iter()
            .map(|u| {
                format!(
                    "{} #{} side {}: health {:.0}/{:.0}, rank {} ({} points), {:?}, at ({:.0}, {:.0})",
                    u.role.rules_section(u.house),
                    u.id,
                    u.owner,
                    u.health,
                    u.max_health(),
                    u.rank(),
                    u.experience,
                    u.weapon,
                    u.x,
                    u.z
                )
            })
            .collect()
    }

    /// Gives a side this many credits, or with none says what it has.
    fn give_money(&mut self, credits: Option<i32>, owner: usize) -> String {
        if self.screen != Screen::InGame {
            return "Only in a battle".to_string();
        }
        let Some(held) = self.money.get_mut(owner) else {
            return format!("There is no side {owner}");
        };
        if let Some(credits) = credits {
            *held = held.saturating_add(credits);
        }
        format!("Side {owner} has {held} credits")
    }

    /// Lifts the fog of war from the battle.
    fn reveal(&mut self) -> String {
        if self.screen != Screen::InGame {
            return "Only in a battle".to_string();
        }
        match self.fog.take() {
            Some(_) => "The fog of war is lifted".to_string(),
            None => "This battle has no fog of war".to_string(),
        }
    }

    /// Ends the battle now as won or lost.
    fn end_battle(&mut self, outcome: Outcome) -> String {
        if self.screen != Screen::InGame || self.outcome.is_some() {
            return "Only in a battle not yet over".to_string();
        }
        self.decide(outcome);
        format!("{outcome:?}")
    }

    /// Sets the campaign's tech level, or with none says what it is.
    fn set_tech(&mut self, level: Option<u32>) -> String {
        let Some(campaign) = &mut self.campaign else {
            return "Only in a campaign".to_string();
        };
        if let Some(level) = level {
            campaign.tech = level.min(MOST_TECH);
        }
        let tech = campaign.tech;
        format!(
            "The campaign's tech level is {tech}; its battles offer {}",
            self.tech()
        )
    }

    /// Puts the selected units at this rank, as far as each kind has ranks.
    fn promote_selected(&mut self, rank: u32) -> String {
        if self.screen != Screen::InGame {
            return "Only in a battle".to_string();
        }
        let set = self
            .units
            .iter_mut()
            .filter(|u| u.selected)
            .map(|u| u.set_rank(rank))
            .filter(|&set| set)
            .count();
        format!("{set} put at rank {rank}")
    }

    /// The credits: as GAME.EXE's credits screen has its `CreditsManager` play the movie
    /// called `Credits` (0x55ade0), that movie, back to where they were asked for after it;
    /// without it, the credits screen's own scene.
    fn show_credits(&mut self) {
        const CREDITS: &str = "Credits";
        if campaign::movie_files().contains(&CREDITS) {
            self.play_movie(CREDITS);
        } else {
            self.set_screen(Screen::Credits);
        }
    }

    /// The sneak peek: the movie `Movies.txt` calls `SneakPeek`, a trailer of Red Alert 2:
    /// Yuri's Revenge, back to where it was asked for after it.
    fn show_sneak_peek(&mut self) {
        self.play_movie("Snekpeak");
    }

    /// Plays one of the campaign's movies, then goes back to where it was asked for.
    fn play_movie(&mut self, name: &str) -> String {
        let Some(file) = campaign::movie_files()
            .into_iter()
            .find(|file| file.eq_ignore_ascii_case(name))
        else {
            return format!("No movie is called {name}; movies lists them");
        };
        self.interlude = vec![file];
        self.interlude_back = Some(self.screen);
        self.console.open = false;
        self.set_screen(Screen::Interlude(0));
        format!("Playing {file}")
    }

    /// Readies the next click on the map to put one of the rules' `name` there for this side,
    /// and says what it did.
    fn ask_to_put(&mut self, name: &str, owner: usize) -> String {
        if self.screen != Screen::InGame {
            return "Only in a battle".to_string();
        }
        // Typed in any case, as the rules write it.
        let name = units::rules_names()
            .into_iter()
            .find(|known| known.eq_ignore_ascii_case(name))
            .unwrap_or_else(|| name.to_string());
        let Some((role, house)) = Role::named(&name) else {
            return format!("Nothing is called {name}");
        };
        let sides = self.stats_rows().len();
        if owner >= sides {
            return format!("There is no side {owner}: 0 to {}", sides - 1);
        }
        let dug_in = role == Role::Mcv
            && name
                .to_ascii_lowercase()
                .ends_with(&CONSTRUCTION_YARD.to_ascii_lowercase());
        self.click_mode = Some(ClickMode::Put {
            role,
            house,
            owner,
            dug_in,
        });
        format!(
            "Click on the map to put a {}; right click or Escape stops",
            role.rules_section(house)
        )
    }

    /// Puts one of this kind for this owner on the land under the cursor, or at the free
    /// place nearest it.
    fn put_here(&mut self, (role, house): (Role, Faction), owner: usize, dug_in: bool) {
        let side = self.stats_rows().get(owner).map(|row| row.color);
        let (Some(at), Some(side)) = (self.land_under_cursor(), side) else {
            return;
        };
        let color = self.colour_of((role, house), side);
        let terrain = battlefield::terrain(self.battle_map);
        let placed = units::put(
            &mut self.units,
            terrain,
            at,
            (role, house),
            (owner, color),
            (dug_in, None, units::Anchor::Nearest),
            self.next_unit_id,
        );
        if placed.is_some() {
            self.next_unit_id += 1;
        }
    }

    /// How far loading has got, in hundredths, by the last of GAME.EXE's reports made by now:
    /// the popup opens, its reports come over the time left but its closing, and it closes.
    pub fn loading_reported(&self) -> usize {
        let (opened, closing) = loading_run();
        let share = (self.screen_elapsed - opened) / (closing - opened);
        let reached = (share.clamp(0.0, 1.0) * 100.0).round() as usize;
        LOADING_REPORTS
            .iter()
            .map(|&(at, _)| at)
            .take_while(|&at| at <= reached)
            .last()
            .unwrap_or(0)
    }

    /// The lines GAME.EXE's reports have added to the progress popup's list by now.
    pub fn loading_lines(&self) -> impl Iterator<Item = &'static str> {
        let reported = self.loading_reported();
        LOADING_REPORTS
            .iter()
            .take_while(move |&&(at, _)| at <= reported)
            .filter_map(|&(_, line)| line)
    }

    /// The briefing the progress popup shows in its middle while a campaign's battle loads,
    /// as GAME.EXE puts its `Briefing` there.
    pub fn loading_briefing(&self) -> Option<&'static str> {
        let campaign = self.campaign.as_ref()?;
        let mission = self.mission?;
        (self.battle_kind == BattleKind::Campaign)
            .then(|| campaign::briefing(campaign.house, campaign.phase, mission))?
    }

    /// Whether the progress popup stands open, neither opening nor closing.
    pub fn loading_popup_open(&self) -> bool {
        (PROGRESS_OPENING..=PROGRESS_CLOSING.0).contains(&self.loading_frame())
    }

    /// The frame the progress popup stands at: opening, as far as its bar has run by the last
    /// report, or closing once all is loaded.
    pub fn loading_frame(&self) -> usize {
        let frames = (self.screen_elapsed / PROGRESS_FRAME_SECONDS) as usize;
        let closing = (PROGRESS_CLOSING.1 - PROGRESS_CLOSING.0 + 1) as f32 * PROGRESS_FRAME_SECONDS;
        let closed_at = ((LOADING_SECONDS - closing) / PROGRESS_FRAME_SECONDS).round() as usize;
        let (first, last) = PROGRESS_RUN;
        if frames <= PROGRESS_OPENING {
            frames
        } else if frames < closed_at {
            first + (last - first) * self.loading_reported() / 100
        } else {
            (PROGRESS_CLOSING.0 + frames - closed_at).min(PROGRESS_CLOSING.1)
        }
    }

    /// The buttons that accept input right now.
    pub fn buttons(&self) -> Vec<Button> {
        if self.save_question.is_some() || self.save_notice.is_some() {
            save_message_buttons(self.save_question.is_some(), self.width, self.height)
        } else if self.confirming.is_some() {
            modal_buttons(self.width, self.height)
        } else if let Some(question) = self.question() {
            question_buttons(question, self.width, self.height)
        } else if self.dropdown_open {
            map_items(self.map_folder, self.map_scroll, self.width, self.height)
        } else if self.color_open {
            color_slots(&self.skirmish.available_colors(), self.width, self.height)
        } else {
            let mut all = buttons(self.screen, self.width, self.height);
            // A battle with others can be neither saved nor left for a saved one.
            if self.session.is_some() {
                all.retain(|b| !matches!(b.action, Action::SaveGame | Action::LoadGame));
            }
            all
        }
    }

    /// Whether what a widget of the skirmish's setup does is this player's to do: of a game set
    /// up with others, a guest sees to their own side alone, and the host to all but the guests'.
    fn may_set_up(&self, action: Action) -> bool {
        let Some(session) = &self.session else {
            return true;
        };
        if !self.setup_shows(action) {
            return false;
        }
        let member = match action {
            Action::CycleOpponentKind(slot)
            | Action::CycleOpponentFaction(slot)
            | Action::CycleOpponentAlly(slot, _) => Some(slot + 1),
            _ => None,
        };
        if session.is_host() {
            member.is_none_or(|member| member >= session.room.members.len())
        } else {
            matches!(action, Action::StartBattle | Action::Back) || member == Some(session.me)
        }
    }

    /// Whether the setup has this widget: for a campaign it has only what one has.
    pub fn setup_shows(&self, action: Action) -> bool {
        !self.sets_up_campaign()
            || matches!(
                action,
                Action::NameField
                    | Action::CycleFaction
                    | Action::SetDifficulty(_)
                    | Action::StartBattle
                    | Action::Back
            )
    }

    /// Whether what is set up is a campaign for two.
    pub fn sets_up_campaign(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.room.is_campaign)
    }

    /// Who plays an opponent's side in a game set up with others, if a person does.
    pub fn member_in_slot(&self, slot: usize) -> Option<&Member> {
        self.session.as_ref()?.room.members.get(slot + 1)
    }

    fn finish_movie(&mut self, faction: Faction) {
        self.set_screen(Screen::FactionSelect);
        self.confirming = Some(faction);
    }

    /// Sliders on screen.
    pub fn sliders(&self) -> Vec<Slider> {
        match self.screen {
            Screen::Options => sliders(self.tab, self.width, self.height),
            Screen::SkirmishSetup if !self.sets_up_campaign() => {
                setup_sliders(self.width, self.height)
            }
            _ => Vec::new(),
        }
    }

    /// Checkbox rows on screen.
    pub fn checkboxes(&self) -> Vec<Button> {
        match self.screen {
            Screen::Options => checkboxes(self.tab, self.width, self.height),
            Screen::SkirmishSetup if !self.sets_up_campaign() => {
                setup_checkboxes(self.width, self.height)
            }
            _ => Vec::new(),
        }
    }

    pub fn hovered(&self) -> Option<Action> {
        if self.dragging.is_some() || self.selection_anchor.is_some() {
            return None;
        }
        let (x, y) = self.mouse;
        let mut buttons = self.buttons().into_iter();
        if self.dropdown_open || self.color_open {
            // An open list takes all input; what lies around it stays inactive.
            return buttons.find(|b| b.contains(x, y)).map(|b| b.action);
        }
        let mut widgets = Vec::new();
        if self.screen == Screen::InGame && !self.key_paused {
            widgets = if self.outcome.is_some() {
                // The battle is over: nothing more can be built.
                hud::command_buttons(self.width, self.height)
            } else {
                hud::all_buttons(self.width, self.height)
            };
        }
        if self.screen == Screen::SkirmishSetup {
            widgets = setup_widgets(self.width, self.height);
            widgets.extend(opponent_widgets(
                self.skirmish.ai_players as usize,
                self.width,
                self.height,
            ));
        }
        let found = buttons
            .chain(self.checkboxes())
            .chain(widgets)
            .find(|b| b.contains(x, y))
            .map(|b| b.action)
            .filter(|&action| self.screen != Screen::SkirmishSetup || self.may_set_up(action));
        if found.is_none() && self.screen == Screen::CampaignMap && self.question().is_none() {
            return self.territory_at((x, y)).map(Action::Territory);
        }
        found
    }

    pub fn hovered_slider(&self) -> Option<SliderId> {
        let is_guest = self.session.as_ref().is_some_and(|s| !s.is_host());
        if self.dropdown_open || self.color_open || self.screen == Screen::SkirmishSetup && is_guest
        {
            return None;
        }
        let (x, y) = self.mouse;
        self.sliders()
            .iter()
            .find(|s| s.contains(x, y))
            .map(|s| s.id)
    }

    fn drag_to(&mut self, x: f32) {
        let Some(id) = self.dragging else { return };
        if let Some(slider) = self.sliders().iter().find(|s| s.id == id) {
            self.set_slider(id, slider.value_at(x));
        }
    }

    /// Where Back and Escape lead, if anywhere.
    fn parent(&self) -> Option<Screen> {
        match self.screen {
            Screen::SinglePlayerMenu | Screen::Lobby => Some(Screen::MainMenu),
            Screen::Options if self.in_battle => Some(Screen::EscapeMenu),
            Screen::Options => Some(Screen::MainMenu),
            Screen::Credits => Some(Screen::Options),
            Screen::InGame => Some(Screen::EscapeMenu),
            Screen::EscapeMenu => Some(Screen::InGame),
            Screen::FactionSelect | Screen::SkirmishSetup => Some(Screen::SinglePlayerMenu),
            Screen::Briefing => Some(Screen::CampaignMap),
            Screen::NewUnits => Some(Screen::Briefing),
            Screen::LoadGame | Screen::SaveGame => Some(self.saves_back),
            Screen::Intro
            | Screen::MainMenu
            | Screen::Loading
            | Screen::Movie(_)
            | Screen::Opening(_)
            | Screen::Interlude(_)
            | Screen::BattleStats
            | Screen::CampaignMap => None,
        }
    }

    fn go_back(&mut self) {
        if self.screen == Screen::BattleStats {
            self.leave_battle_stats();
            return;
        }
        // With the message box up, Escape answers it instead of leaving the screen.
        if self.confirming.take().is_some() {
            return;
        }
        if self.aiming_strike || self.click_mode.take().is_some() {
            self.aiming_strike = false;
            self.selection_anchor = None;
            return;
        }
        if self.site == Site::Placing(Role::Wall) {
            self.call_off_wall();
            self.selection_anchor = None;
            return;
        }
        if let Site::Placing(role) = self.site {
            self.site = Site::Ready(role);
            self.selection_anchor = None;
            return;
        }
        if self.stats_open {
            self.stats_open = false;
            return;
        }
        if self.screen == Screen::InGame && self.outcome.is_some() {
            // Past the message goes on to the statistics, not to the battlefield menu.
            self.show_battle_stats();
            return;
        }
        if self.dropdown_open || self.color_open {
            self.close_lists();
            return;
        }
        if self.screen == Screen::SkirmishSetup && self.session.is_some() {
            self.leave_session();
            self.open_lobby(None);
            return;
        }
        if self.screen == Screen::Briefing {
            self.take_step(Step::Back);
            return;
        }
        if self.screen == Screen::Lobby {
            self.leave_session();
            self.search = None;
        }
        if let Some(parent) = self.parent() {
            self.set_screen(parent);
        }
    }

    /// Looks for games on the network, telling this meanwhile.
    fn open_lobby(&mut self, notice: Option<String>) {
        self.search = Search::open();
        self.picked_game = None;
        self.lobby_notice = notice;
        self.set_screen(Screen::Lobby);
    }

    /// The games found, as many as the lobby's list shows.
    pub fn games_found(&self) -> &[Found] {
        let found = self.search.as_ref().map_or(&[][..], |search| &search.found);
        &found[..found.len().min(SAVE_ROWS)]
    }

    pub fn is_picked_game(&self, found: &Found) -> bool {
        self.picked_game == Some(found.notice.fingerprint)
    }

    /// A sum of what a battle is played with besides its setup: everyone's must be alike.
    fn data_sum(&self) -> u64 {
        let maps: Vec<(String, usize)> = maps::list()
            .iter()
            .map(|map| (map.name.clone(), map.players))
            .collect();
        let system = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
        sum_of(&save::bytes_of(&(maps, system, self.cut_buildings.clone())))
    }

    /// Opens a game for others to join: a skirmish, or the campaign for one to play along.
    fn host_game(&mut self, is_campaign: bool) {
        let (speed, data) = (self.settings.game_speed, self.data_sum());
        // The room of one left before closes, if it was still open.
        self.leave_session();
        self.session = Session::host(self.skirmish.clone(), is_campaign, speed, data);
        if self.session.is_some() {
            self.search = None;
            self.set_screen(Screen::SkirmishSetup);
        } else {
            self.lobby_notice = Some("Cannot host a game here".to_string());
        }
    }

    /// Asks to join the game picked. Once its host lets this player in, its room shows.
    fn join_game(&mut self) {
        let Some(found) = self.games_found().iter().find(|g| self.is_picked_game(g)) else {
            return;
        };
        let (found, data) = (found.clone(), self.data_sum());
        self.leave_session();
        self.session = Session::join(&found, self.skirmish.clone(), data);
        self.lobby_notice = Some(match self.session {
            Some(_) => format!("Joining {}...", found.notice.name),
            None => "Cannot connect to the host".to_string(),
        });
    }

    /// Is in a game with others no more. One it hosts goes on for the guests, if it has begun.
    fn leave_session(&mut self) {
        self.steps.clear();
        if let Some(mut session) = self.session.take()
            && session.is_host()
            && session.is_playing()
            && !session.room.is_campaign
        {
            session.retire();
            self.relay = Some(session);
        }
        if !self.in_battle
            && let Some(own) = self.own_setup.take()
        {
            self.skirmish = own;
        }
    }

    /// The host starts the game once all have accepted it; a guest accepts it, or not after all.
    fn start_or_accept(&mut self) {
        let seed = self.start_random;
        let Some(session) = &mut self.session else {
            return;
        };
        if session.is_host() {
            if session.start(seed) {
                self.start_shared_game();
            }
        } else if let Some(member) = session.room.members.get(session.me) {
            session.accept(!member.accepted);
        }
    }

    /// Sees to the network: the games looked for, the one this copy is in with others, and one
    /// it only passes the guests' orders on in.
    fn service_network(&mut self) {
        if let Some(search) = &mut self.search {
            search.service();
        }
        if let Some(relay) = &mut self.relay {
            relay.service();
            if !relay.has_company() {
                self.relay = None;
            }
        }
        let Some(session) = &mut self.session else {
            return;
        };
        if session.is_host() && !session.has_started() && session.room.setup != self.skirmish {
            session.change(self.skirmish.clone());
        }
        for news in session.service() {
            self.hear_news(news);
        }
        self.follow_steps();
    }

    fn hear_news(&mut self, news: News) {
        match news {
            News::Room => {
                let Some(session) = &self.session else {
                    return;
                };
                let setup = session.room.setup.clone();
                let own = std::mem::replace(&mut self.skirmish, setup);
                if !session.is_host() {
                    self.own_setup.get_or_insert(own);
                }
                if self.screen == Screen::Lobby {
                    self.search = None;
                    self.set_screen(Screen::SkirmishSetup);
                }
            }
            News::Started(seed) => {
                self.start_random = seed;
                self.start_shared_game();
            }
            News::Step(step) => self.steps.push_back(step),
            News::OutOfStep => self.end_session("The games are out of step".to_string()),
            News::Over(why) if self.sets_up_campaign() && self.has_started_together() => {
                self.go_on_alone();
                self.post_chat(why);
            }
            News::Over(why) => {
                let others_left = self
                    .teams
                    .people()
                    .iter()
                    .any(|&owner| owner != 0 && owner != self.here && !self.is_defeated(owner));
                if !self.in_battle || self.screen == Screen::Loading || others_left {
                    self.end_session(why);
                    return;
                }
                // With nobody else left to keep in step with, the battle goes on alone.
                self.session = None;
                self.pausable = true;
                self.lose_side(0);
                self.post_chat(why);
            }
        }
    }

    fn has_started_together(&self) -> bool {
        self.session.as_ref().is_some_and(Session::has_started)
    }

    /// Goes into the game all have accepted: its battle, or the campaign from its start.
    fn start_shared_game(&mut self) {
        if self.sets_up_campaign() {
            self.campaign = None;
            self.set_screen(Screen::Opening(self.skirmish.faction));
        } else {
            self.start_battle(self.skirmish.map, None, BattleKind::Skirmish);
        }
    }

    /// The other who played the campaign is gone: what they had is this player's, and the
    /// campaign goes on alone.
    fn go_on_alone(&mut self) {
        self.session = None;
        self.steps.clear();
        if !self.in_battle || self.outcome.is_some() {
            return;
        }
        self.pausable = true;
        self.seats.clear();
        let gone: Vec<usize> = self.teams.people().to_vec();
        self.teams.set_people(vec![self.here]);
        for owner in gone.into_iter().filter(|&owner| owner != self.here) {
            self.money[self.here] += std::mem::take(&mut self.money[owner]);
            for unit in self.units.iter_mut().filter(|u| u.owner == owner) {
                unit.owner = self.here;
            }
            if let Some(reinforcements) = self.reinforcements.get_mut(owner) {
                reinforcements.streams.clear();
            }
        }
    }

    /// Whether two play this campaign's battle together, or did as it began.
    fn is_for_two(&self) -> bool {
        self.battle_kind == BattleKind::Campaign && self.commanders.len() > 1
    }

    /// Who owns the things of a member of the game under way.
    fn owner_of_member(&self, member: usize) -> usize {
        match member {
            1 if self.is_for_two() => SECOND_PLAYER,
            _ => member,
        }
    }

    /// Does something between the campaign's battles, together with who plays it along.
    fn take_step(&mut self, step: Step) {
        match &mut self.session {
            Some(session) => {
                self.steps.extend(session.step(step));
                self.follow_steps();
            }
            None => self.do_step(step),
        }
    }

    /// Does what either of the two has done, once this copy is where it is done: past the
    /// last battle's count and movies.
    fn follow_steps(&mut self) {
        while matches!(
            self.screen,
            Screen::CampaignMap | Screen::Briefing | Screen::NewUnits
        ) && let Some(step) = self.steps.pop_front()
        {
            self.do_step(step);
        }
    }

    fn do_step(&mut self, step: Step) {
        let Some(campaign) = &mut self.campaign else {
            return;
        };
        let next = campaign.next();
        match step {
            Step::Pick(at) if next == Next::Pick => self.picked = Some(at),
            Step::Brief(mission) if self.briefing.is_none() => {
                let defended = match next {
                    Next::Defend(at, by) => Some(Mission::Defend(at, by)),
                    _ => None,
                };
                if defended.or_else(|| self.next_battle()) == Some(mission) {
                    self.brief(mission);
                }
            }
            Step::Back if self.briefing.is_some() => {
                self.briefing = None;
                self.set_screen(Screen::CampaignMap);
            }
            Step::Accept(mission) if self.briefing == Some(mission) => self.fight(mission),
            Step::GiveUp(at) if matches!(next, Next::Defend(of, _) if of == at) => {
                campaign.give_up();
            }
            Step::TakeSide(side) => campaign.take_side(side),
            _ => {}
        }
    }

    /// The game with others is over before its time: back to the lobby, which says why.
    fn end_session(&mut self, why: String) {
        self.in_battle = false;
        self.stats_open = false;
        self.campaign = None;
        self.leave_session();
        self.open_lobby(Some(why));
    }

    /// Takes everything of a side off the battlefield, whose player plays no more.
    fn lose_side(&mut self, owner: usize) {
        // Beaten already, nobody comes out of what it had.
        if !std::mem::replace(&mut self.reported_defeated[owner], true) {
            let name = self.stats_rows()[owner].name.clone();
            self.post_chat(format!("{name} defeated"));
        }
        for unit in self.units.iter_mut().filter(|u| u.owner == owner) {
            unit.alive = false;
        }
    }

    /// Whether a battle with others is under way, which stops for no screen or message here.
    fn is_shared(&self) -> bool {
        self.session.as_ref().is_some_and(Session::is_playing)
    }

    /// Whether the others' orders have not come for so long that the player should know.
    pub fn is_waiting_for_others(&self) -> bool {
        self.session.as_ref().is_some_and(Session::is_stalled)
    }

    /// Plays a battle with others on by this long: in steps as long for all, so many to a
    /// turn, and before each turn what everyone has ordered for it.
    fn run_turns(&mut self, seconds: f32) {
        self.turn_seconds = (self.turn_seconds + seconds).min(TURN_STEPS as f32 * STEP_SECONDS);
        for _ in 0..MOST_STEPS {
            let Some(session) = &self.session else {
                return;
            };
            // Fallen behind the others, it goes on without waiting for the time to come.
            let is_behind = session.turns_ready() > crate::net::DELAY as usize;
            if self.turn_seconds < STEP_SECONDS && !is_behind {
                return;
            }
            let pace = Settings::pace_of(session.room.speed);
            if self.turn_steps == 0 {
                let Some(turn) = self.next_turn() else {
                    return;
                };
                for (member, orders) in turn.orders {
                    let owner = self.owner_of_member(member);
                    for order in orders {
                        self.obey(owner, order);
                    }
                }
                for member in turn.gone {
                    self.lose_side(member);
                }
                self.turn_steps = TURN_STEPS;
            }
            self.turn_steps -= 1;
            self.turn_seconds = (self.turn_seconds - STEP_SECONDS).max(0.0);
            self.run_battle(STEP_SECONDS * pace);
            self.script_camera.play(STEP_SECONDS);
            self.play_pip(STEP_SECONDS);
            // A campaign goes on from how its battle stood as it was decided, for both.
            if self.is_for_two() && self.outcome.is_some() {
                self.standing = Some(self.standing_buildings());
                if let Some(session) = &mut self.session {
                    session.finish_battle();
                }
                return;
            }
        }
    }

    fn next_turn(&mut self) -> Option<Turn> {
        let mut session = self.session.take()?;
        let turn = session.next_turn(|| self.battle_sum());
        self.session = Some(session);
        turn
    }

    /// A sum of how the battle stands, the same wherever it is played alike.
    fn battle_sum(&self) -> u64 {
        let mut units = self.units.clone();
        for unit in &mut units {
            // Each sees their own selected.
            unit.selected = false;
        }
        let chances = (self.opponent_random, self.crate_random, self.next_unit_id);
        let battle = (units, self.money.clone(), chances, self.worms.clone());
        sum_of(&save::bytes_of(&battle))
    }

    /// Moves the battle's world on by `dt`: its units, shots, bases and what the opponents do.
    /// Paces each team a script has sent somewhere, as it goes, so that all of it gets there
    /// at once, those held up on the way the others waiting for: the original moves such a
    /// side as one team (0x44efc0). A team all there, or gone, is let be.
    fn keep_teams_abreast(&mut self) {
        let units = &mut self.units;
        self.script_teams.retain(|ids| {
            let team: Vec<usize> = (0..units.len())
                .filter(|&i| units[i].alive && ids.contains(&units[i].id))
                .collect();
            // There, it is paced no more.
            units::arrive_together(units, &team);
            team.iter().any(|&i| units[i].is_moving())
        });
    }

    /// Whether who is being seen to is the person at this machine, whom alone things are told.
    fn is_here(&self) -> bool {
        self.player == self.here
    }

    /// Sees to another person from now on: `player` is their owner, and what `Seat` holds is
    /// theirs. Whether a person plays that owner.
    fn sit(&mut self, owner: usize) -> bool {
        if owner == self.player {
            return true;
        }
        let Some(at) = self.seats.iter().position(|&(of, _)| of == owner) else {
            return false;
        };
        let (of, seat) = &mut self.seats[at];
        *of = std::mem::replace(&mut self.player, owner);
        std::mem::swap(&mut self.site, &mut seat.site);
        std::mem::swap(&mut self.site_house, &mut seat.site_house);
        std::mem::swap(&mut self.wall_plan, &mut seat.wall_plan);
        std::mem::swap(&mut self.market, &mut seat.market);
        std::mem::swap(&mut self.frigate, &mut seat.frigate);
        std::mem::swap(&mut self.routes, &mut seat.routes);
        true
    }

    /// Does something for each person who plays, in the same order whoever is at this machine.
    fn for_each_person(&mut self, mut work: impl FnMut(&mut Self)) {
        for owner in self.teams.people().to_vec() {
            if self.sit(owner) {
                work(self);
            }
        }
        self.sit(self.here);
    }

    /// The starports' frigates about, everyone's.
    pub fn frigates(&self) -> impl Iterator<Item = &units::Frigate> {
        let others = self.seats.iter().map(|(_, seat)| &seat.frigate);
        let scripts = self.script_frigates.iter().map(|(frigate, ..)| frigate);
        std::iter::once(&self.frigate)
            .chain(others)
            .flatten()
            .chain(scripts)
    }

    /// Gives an order of the person's at this machine.
    fn order(&mut self, order: Order) {
        match &mut self.session {
            Some(session) => session.order(order),
            None => self.obey(self.player, order),
        }
    }

    /// The ids of what is selected, for an order to them.
    fn chosen(&self) -> Vec<u32> {
        self.selected_units().iter().map(|u| u.id).collect()
    }

    /// Does something with these units of the player's selected and nothing else, as the
    /// units' orders are given to what is. What was selected is again, but what let go of it.
    fn with_chosen(&mut self, ids: &[u32], order: impl FnOnce(&mut Self)) {
        let was: Vec<u32> = self
            .units
            .iter()
            .filter(|u| u.selected)
            .map(|u| u.id)
            .collect();
        for unit in &mut self.units {
            unit.selected = unit.owner == self.player && ids.contains(&unit.id);
        }
        order(self);
        let is_here = self.is_here();
        for unit in &mut self.units {
            let (was, chosen) = (was.contains(&unit.id), ids.contains(&unit.id));
            unit.selected = match (was, chosen) {
                _ if !is_here => was,
                (true, true) => unit.selected,
                (true, false) => true,
                (false, true) => false,
                // Come of the order, as a soldier let out may be.
                (false, false) => unit.selected,
            };
        }
    }

    /// The living thing of this id, if there is one.
    fn living(&self, thing: Option<u32>) -> Option<&Unit> {
        self.units.iter().find(|u| Some(u.id) == thing && u.alive)
    }

    fn living_mut(&mut self, thing: Option<u32>) -> Option<&mut Unit> {
        self.units
            .iter_mut()
            .find(|u| Some(u.id) == thing && u.alive)
    }

    /// Where a living thing of this id is among the units.
    fn index_of(&self, id: u32) -> Option<usize> {
        self.units.iter().position(|u| u.id == id && u.alive)
    }

    /// Where a building of the player's of this id is among the units.
    fn own_building(&self, id: u32) -> Option<usize> {
        self.index_of(id)
            .filter(|&i| self.units[i].owner == self.player && self.units[i].kind.is_building())
    }

    /// Carries out an order of the person who plays this owner.
    fn obey(&mut self, owner: usize, order: Order) {
        if !self.sit(owner) {
            return;
        }
        self.carry_out(order);
        self.sit(self.here);
    }

    fn carry_out(&mut self, order: Order) {
        let terrain = battlefield::terrain(self.battle_map);
        match order {
            Order::Go {
                units,
                to,
                marching,
                holding,
            } => self.with_chosen(&units, |game| {
                // Sent somewhere else, they leave the route and the post they were on.
                game.leave_routes(&units);
                for unit in game.units.iter_mut().filter(|u| u.selected) {
                    unit.guard = None;
                }
                if marching {
                    units::order_march(&mut game.units, to, terrain, &game.teams);
                } else {
                    units::order_move(&mut game.units, to, terrain, &game.teams);
                }
                // With Control held, a carryall takes what it holds there and keeps hold of it.
                if holding {
                    units::keep_hold(&mut game.units);
                }
                units::set_gathering(&mut game.units, to);
                units::pack_up_and_go(&mut game.units, to);
            }),
            Order::Attack(units, at) => self.with_chosen(&units, |game| {
                if let Some(at) = game.index_of(at) {
                    units::order_attack(&mut game.units, at, &game.teams);
                }
            }),
            Order::ForceAttack(units, at) => self.with_chosen(&units, |game| {
                if let Some(at) = game.index_of(at) {
                    units::order_force_attack(&mut game.units, at, &game.teams);
                }
            }),
            Order::AttackPlace(units, at) => self.with_chosen(&units, |game| {
                units::order_attack_place(&mut game.units, at);
            }),
            Order::Board(units, apc) => self.with_chosen(&units, |game| {
                if let Some(apc) = game.index_of(apc) {
                    units::order_board(&mut game.units, apc);
                }
            }),
            Order::Unload(apc) => self.with_chosen(&[apc], |game| {
                if let Some(apc) = game.index_of(apc).filter(|&apc| game.units[apc].selected) {
                    units::unload(&mut game.units, terrain, apc);
                }
            }),
            Order::ToggleDeploy(units) => self.with_chosen(&units, |game| {
                let before = game.deploy_states();
                if units::toggle_deploy(&mut game.units, terrain) {
                    game.post_chat(CANNOT_DEPLOY.to_string());
                }
                game.answer_deploying(&before);
            }),
            Order::Deploy(id) => {
                let before = self.deploy_states();
                if let Some(index) = self.index_of(id).filter(|&index| {
                    let unit = &self.units[index];
                    unit.owner == self.player && self.can_switch_deployed(unit)
                }) {
                    units::start_deploying(&mut self.units[index]);
                }
                self.answer_deploying(&before);
            }
            Order::Land(units, pad) => self.with_chosen(&units, |game| {
                if let Some(pad) = game.index_of(pad) {
                    units::order_land(&mut game.units, pad);
                }
            }),
            Order::Dump(units, refinery) => self.with_chosen(&units, |game| {
                if let Some(refinery) = game.index_of(refinery) {
                    units::order_dump(&mut game.units, refinery);
                }
            }),
            Order::Harvest(units, at) => self.with_chosen(&units, |game| {
                units::order_harvest(&mut game.units, at, terrain, &game.teams);
            }),
            Order::Stop(units) => self.with_chosen(&units, |game| {
                units::order_stop(&mut game.units);
            }),
            Order::Home(units, home) => self.with_chosen(&units, |game| {
                units::order_home(&mut game.units, home, terrain, &game.teams);
            }),
            Order::Guard(units) => self.with_chosen(&units, |game| {
                units::toggle_guard(&mut game.units);
                let on = game.hud_small_lit(GUARD_BUTTON);
                game.announce(if on {
                    Speech::GuardOn
                } else {
                    Speech::GuardOff
                });
            }),
            Order::Waypoint(units, at) => self.add_waypoint(units, at),
            Order::Primary(id) => {
                if let Some(building) = self.own_building(id) {
                    units::make_primary(&mut self.units, building);
                    self.post_chat(format!("{} is now primary", self.units[building].name()));
                }
            }
            Order::Repair(id) => {
                if let Some(building) = self.own_building(id) {
                    let unit = &mut self.units[building];
                    unit.repairing = !unit.repairing && unit.health < unit.max_health();
                }
            }
            Order::Sell(id) => {
                if let Some(building) = self.own_building(id) {
                    self.sell(building);
                }
            }
            Order::Make(role, house) => {
                if units::start_making(&mut self.units, role, self.player, Some(house)) {
                    self.announce(if role.kind() == UnitKind::Infantry {
                        Speech::Training
                    } else {
                        Speech::Building
                    });
                }
            }
            Order::Upgrade(role) => {
                // Paid for while it goes on, as what is made is.
                if units::start_upgrade(&mut self.units, self.player, role) {
                    self.announce(Speech::Upgrading);
                }
            }
            Order::CallOff(role, house) => self.call_off(role, house),
            Order::CallOffUpgrade(role) => {
                let money = &mut self.money[self.player];
                units::cancel_upgrade(&mut self.units, self.player, role, money);
            }
            Order::Construct(role, house) => {
                // About to draw a wall is not having one under way.
                if matches!(self.site, Site::Idle | Site::Placing(Role::Wall))
                    && role != Role::Wall
                    && self.can_produce_of(role, house)
                {
                    self.site_house = house;
                    self.site = Site::Building(role, role.build_seconds(house));
                    self.announce(Speech::ConstructionStarted);
                }
            }
            Order::Place(role, plot, facing) => {
                if self.is_ready_to_place_of(role, self.site_house) && self.fits(role, plot, facing)
                {
                    let mut building = self.building_on(role, plot, facing);
                    building.start_construction();
                    self.script_constructed.push(building.id);
                    self.units.push(building);
                    self.next_unit_id += 1;
                    self.site = Site::Idle;
                }
            }
            Order::Wall(house, route) => {
                if matches!(self.site, Site::Idle | Site::Placing(Role::Wall)) && !route.is_empty()
                {
                    self.site_house = house;
                    self.wall_plan = route.into();
                    self.site = Site::Building(Role::Wall, Role::Wall.build_seconds(house));
                }
            }
            Order::Purchase(roles) => {
                let wanted = std::mem::take(&mut self.market.order);
                for role in roles {
                    self.market.add(role);
                }
                if self.market.purchase(&mut self.money[self.player]) {
                    self.post_chat("Starport order placed".to_string());
                } else {
                    self.market.order = wanted;
                }
            }
            Order::Strike(at) => {
                // Its palace opens to let it out, as the model's runs of moving have it. All
                // who are struck hear of it, so it is told as to the one at this machine.
                let owner = self.player;
                self.sit(self.here);
                if self.recharge(owner) == Some(0.0) {
                    self.fire_superweapon(owner, at);
                }
            }
            Order::Retreat => {
                let is_for_two = self.is_for_two();
                if self.teams.people().len() > 1 && !is_for_two {
                    self.lose_side(self.player);
                }
                if !self.is_here() && !is_for_two {
                    return;
                }
                self.outcome = Some(Outcome::Defeat);
                self.announce(Speech::Retreat);
                self.key_paused = false;
                self.aiming_strike = false;
                self.outcome_elapsed = 0.0;
            }
        }
    }

    /// Calls off one of those of a role of a house being made or waiting, or the building of
    /// it on its way. What was paid for it so far comes back.
    fn call_off(&mut self, role: Role, house: Faction) {
        if self.site_of(role) && self.site_house == house {
            self.money[self.player] += match self.site {
                Site::Building(_, left) => {
                    units::paid_for(role, house, left, self.build_terms(self.player))
                }
                // Nothing is paid for a wall until it is placed.
                _ if role == Role::Wall => 0,
                _ => role.cost(house),
            };
            self.site = Site::Idle;
            if role == Role::Wall {
                self.wall_plan.clear();
            }
        } else {
            let maker = (self.player, Some(house));
            let money = &mut self.money[self.player];
            units::cancel_making(&mut self.units, role, maker, money);
        }
    }

    fn advance_world(&mut self, dt: f32) {
        let terrain = battlefield::terrain(self.battle_map);
        self.keep_teams_abreast();
        units::advance(&mut self.units, terrain, &self.teams, dt);
        self.leave_the_map();
        let fled = units::fled_off_the_map(&self.units, terrain);
        self.units.retain(|u| !fled.contains(&u.id));
        self.script_side_of.retain(|(id, _)| !fled.contains(id));
        units::tend_harvesters(&mut self.units, terrain, &mut self.money, dt);
        units::tend_carryalls(&mut self.units, terrain);
        units::board_apcs(&mut self.units);
        let entered = units::enter_buildings(&mut self.units, &self.teams);
        self.script_side_of.retain(|(id, _)| !entered.contains(id));
        self.combat
            .advance(&mut self.units, &self.teams, terrain, dt);
        self.combat
            .run_model_particles(&self.units, self.battle_time, dt);
        self.note_attacks();
        for eye in units::release_eyes(&mut self.units, terrain, &mut self.next_unit_id) {
            self.combat.drop_bombs(&eye, terrain);
        }
        units::project_replicas(
            &mut self.units,
            terrain,
            &self.teams,
            &mut self.next_unit_id,
        );
        units::hatch_leeches(&mut self.units, terrain, &mut self.next_unit_id);
        // A thumper's worm shows its sign before it comes.
        for unit in &mut self.units {
            if let units::WormRide::Thumping { left, signed } = &mut unit.worm_ride
                && !*signed
                && *left <= units::WORMSIGN_AHEAD
            {
                *signed = true;
                self.worms.sign(0, (unit.x, unit.z));
            }
        }
        // Shields going down and coming up are heard, and replicas coming.
        for unit in &mut self.units {
            if unit.shield.flipped {
                unit.shield.flipped = false;
                let up = !unit.shield.down;
                self.combat.hear(unit, Made::Shield { up });
            }
            if let Some(replica) = &mut unit.replica
                && replica.fresh
            {
                replica.fresh = false;
                self.combat.hear(unit, Made::Projected);
            }
        }
        self.combat.stir_tornados(terrain, dt);
        self.deliver_cash();
        self.reinforce(dt);
        self.worms.feel_bodies(&self.units);
        let news = self.worms.advance(&mut self.units, terrain, dt);
        self.worms
            .embody(&mut self.units, terrain, &mut self.next_unit_id);
        self.hear_worms(news);
        units::carry(&mut self.units, &mut self.carried, terrain, &self.teams, dt);
        let is_shared = self.is_shared();
        if self.screen == Screen::InGame || is_shared {
            self.settle_casualties();
            // The original's tutorial has its enemy do only what its script says.
            let opponents_play = self.battle_kind != BattleKind::Tutorial || self.script.is_none();
            self.charge_superweapons(dt, opponents_play);
            if self.outcome.is_none() || is_shared {
                if opponents_play && !self.original_ais.is_empty() {
                    self.run_original_ais(terrain, dt);
                } else if opponents_play {
                    self.run_opponents();
                    let run: Vec<bool> = (0..=self.strategies.len())
                        .map(|owner| self.ai_runs(owner))
                        .collect();
                    let held = self.on_script_orders();
                    for (owner, plan) in (1..).zip(&mut self.strategies) {
                        if !run[owner] {
                            continue;
                        }
                        let money = &mut self.money[owner];
                        if let Some(building) =
                            plan.grow(&mut self.units, terrain, money, dt, self.next_unit_id)
                        {
                            self.script_constructed.push(building.id);
                            self.units.push(building);
                            self.next_unit_id += 1;
                        }
                        plan.think(&mut self.units, terrain, &self.teams, &held, dt);
                    }
                }
                units::settle_power(&mut self.units);
                self.listen_to_the_base();
                units::work_on_repairs(&mut self.units, &mut self.money, dt);
                self.for_each_person(|game| {
                    game.run_market(dt);
                    game.follow_routes();
                });
                self.fly_script_frigates(dt);
                self.retreat_armed = (self.retreat_armed - dt).max(0.0);
                self.work_on_making(dt);
                self.work_on_upgrades(dt);
                self.for_each_person(|game| {
                    game.work_on_site(dt);
                    game.follow_build_tabs();
                });
                self.deliver_harvesters(dt);
                self.drop_crates(dt);
            }
        }
    }

    /// Has GAME.EXE's own computer play each side it runs.
    fn run_original_ais(&mut self, terrain: &battlefield::Terrain, dt: f32) {
        let held = self.on_script_orders();
        for i in 0..self.original_ais.len() {
            let owner = i + 1;
            if !self.ai_runs(owner) {
                continue;
            }
            let built = self.original_ais[i].play(
                &mut self.units,
                terrain,
                &self.teams,
                &mut self.money[owner],
                &held,
                dt,
                self.next_unit_id,
            );
            if let Some(building) = built {
                self.script_constructed.push(building.id);
                self.units.push(building);
                self.next_unit_id += 1;
            }
        }
    }

    /// Runs the battle on by this much of its time.
    fn run_battle(&mut self, dt: f32) {
        self.battle_time += dt;
        self.run_script(dt);
        let battle_time = self.battle_time;
        self.chat
            .retain(|line| battle_time - line.posted_at < CHAT_SECONDS);
        // A script that freezes the game has the world stand still while it runs on.
        if !self.script_frozen {
            self.advance_world(dt);
        }
        self.update_fog();
    }

    pub fn update(&mut self, dt: f32) {
        self.menu_seconds += dt;
        if self.tab_shown.0 != self.build_tab {
            self.tab_shown = (self.build_tab, self.screen_elapsed);
        }
        self.screen_elapsed += dt;
        self.service_network();
        if self.is_shared() {
            self.run_turns(dt);
        } else if self.in_battle
            && !self.is_paused()
            && (self.session.is_none() || self.outcome.is_some())
        {
            self.run_battle(dt * self.settings.battle_pace());
        }
        match self.screen {
            Screen::Intro
                if !self.movie_playing
                    && self.files_read
                    && self.screen_elapsed >= INTRO_SECONDS =>
            {
                self.set_screen(Screen::MainMenu);
            }
            // The popup stands short of its last report until all is read.
            Screen::Loading if !self.files_read => {
                self.screen_elapsed = self.screen_elapsed.min(loading_held_at());
            }
            Screen::Loading if self.screen_elapsed >= LOADING_SECONDS => {
                // Everyone in it has to have loaded a battle with others.
                let goes_on = match &mut self.session {
                    Some(session) => {
                        session.loaded();
                        // It may have been decided in its first turn.
                        session.is_playing() || self.outcome.is_some()
                    }
                    None => true,
                };
                if goes_on {
                    self.set_screen(Screen::InGame);
                }
            }
            Screen::Movie(faction)
                if !self.movie_playing && self.screen_elapsed >= MOVIE_SECONDS =>
            {
                self.finish_movie(faction);
            }
            // Without the house's disc there is no movie to wait for.
            Screen::Opening(house)
                if !self.movie_playing && self.screen_elapsed >= OPENING_WAIT_SECONDS =>
            {
                self.start_campaign(house);
            }
            Screen::Interlude(_)
                if !self.movie_playing && self.screen_elapsed >= OPENING_WAIT_SECONDS =>
            {
                self.next_interlude();
            }
            Screen::InGame
                if self.outcome.is_some() && self.outcome_elapsed + dt >= OUTCOME_SECONDS =>
            {
                self.show_battle_stats();
            }
            Screen::InGame => {
                if self.outcome.is_some() {
                    self.outcome_elapsed += dt;
                }
                self.camera.ease_zoom(dt);
                self.camera.play(dt);
                self.follow_with_camera();
                if !self.is_shared() {
                    self.play_pip(dt);
                }
                // A scene a mission's script plays is watched, not scrolled away from.
                if self.following.is_none()
                    && !self.scene_playing
                    && self.focused
                    && !self.key_paused
                    && !self.minimap_dragging
                {
                    let direction =
                        battlefield::edge_direction(self.mouse, self.width, self.height);
                    let before = (self.camera.x, self.camera.z);
                    self.camera.scroll(direction, self.settings.scroll_rate, dt);
                    self.scrolled_since_press |= before != (self.camera.x, self.camera.z);
                }
            }
            _ => {}
        }
    }

    /// Takes in what the player did. Units the player has just selected answer.
    pub fn handle(&mut self, event: Event) {
        let before: Vec<u32> = self.selected_units().iter().map(|u| u.id).collect();
        let earlier = self.reply.take();
        self.handle_event(event);
        if self.reply.is_none()
            && self
                .units
                .iter()
                .any(|u| u.selected && !before.contains(&u.id))
        {
            self.answer(Said::Selected);
        }
        if self.reply.is_none() {
            self.reply = earlier;
        }
    }

    /// What the player's units have answered since this was last asked, and who answered.
    /// What has been heard on the battlefield since this was last asked, of what the player
    /// sees on the screen: units firing and dying.
    pub fn take_noises(&mut self) -> Vec<Noise> {
        let noises = std::mem::take(&mut self.combat.noises);
        let view = self.view();
        noises
            .into_iter()
            .filter(|noise| {
                let (x, y, z) = noise.unit.center();
                self.sight_at(x, z) == Sight::Visible
                    && view.project(x, y, z).is_some_and(|(px, py)| {
                        (0.0..=self.width).contains(&px) && (0.0..=self.height).contains(&py)
                    })
            })
            .collect()
    }

    /// The units the player hears: those on the screen that they can see.
    pub fn heard_units(&self) -> Vec<&Unit> {
        let view = self.view();
        self.units
            .iter()
            .filter(|unit| {
                let (x, y, z) = unit.center();
                unit.alive
                    && self.sight_at(x, z) == Sight::Visible
                    && view.project(x, y, z).is_some_and(|(px, py)| {
                        (0.0..=self.width).contains(&px) && (0.0..=self.height).contains(&py)
                    })
            })
            .collect()
    }

    /// The palaces' superweapons' sights begun since this was last asked, those the player can
    /// see, to be heard.
    pub fn take_shows_heard(&mut self) -> Vec<Show> {
        let begun = self.combat.take_shows_heard();
        begun
            .into_iter()
            .filter(|show| self.sight_at(show.at.0, show.at.2) == Sight::Visible)
            .map(|show| show.show)
            .collect()
    }

    pub fn take_reply(&mut self) -> Option<(Said, Vec<(Role, Faction)>)> {
        self.reply.take()
    }

    /// What is to be said out loud now, for the player's house.
    pub fn take_speeches(&mut self) -> Vec<Speech> {
        std::mem::take(&mut self.speeches)
    }

    /// Has this said out loud, unless it was said only a moment ago.
    /// Whether it was said, not having been just now.
    fn announce(&mut self, speech: Speech) -> bool {
        if !self.is_here() {
            return false;
        }
        let now = self.battle_time;
        let recent = self
            .last_said
            .iter()
            .any(|&(said, at)| said == speech && now - at < speech.quiet_for());
        if !recent {
            self.last_said.retain(|&(said, _)| said != speech);
            self.last_said.push((speech, now));
            self.speeches.push(speech);
        }
        !recent
    }

    /// Tells the player what the worms did: "Wormsign" with a flash on the radar where one
    /// comes up, and "Worm attack" with one where a worm eats one of the player's units.
    fn hear_worms(&mut self, news: Vec<units::WormNews>) {
        for news in news {
            match news {
                units::WormNews::Sign(at) => {
                    self.announce(Speech::WormSign);
                    mission::Battle::raise_radar_alert(self, at);
                }
                units::WormNews::Ate(owner, at) if owner == self.player => {
                    self.announce(Speech::WormAttack);
                    mission::Battle::raise_radar_alert(self, at);
                }
                units::WormNews::Ate(..) => {}
            }
        }
    }

    /// Hears what has happened to the player's side since the last look: an attack on its
    /// base or a harvester, a building finished, power running short.
    fn listen_to_the_base(&mut self) {
        let mut attacked = (false, false);
        let mut finished = false;
        for unit in self
            .units
            .iter()
            .filter(|u| u.owner == self.player && u.alive)
        {
            let Some(&before) = self.health_seen.get(&unit.id) else {
                continue;
            };
            if unit.health < before - 0.01 {
                if unit.role == Role::Harvester {
                    attacked.1 = true;
                } else if unit.kind.is_building() && !unit.repairing {
                    attacked.0 = true;
                }
            }
        }
        let built: Vec<u32> = self
            .units
            .iter()
            .filter(|u| u.owner == self.player && u.kind.is_building() && u.is_under_construction())
            .map(|u| u.id)
            .collect();
        for unit in self
            .units
            .iter()
            .filter(|u| u.owner == self.player && u.kind.is_building())
        {
            let was_going_up = self.health_seen.contains_key(&unit.id)
                && self.constructing_seen.contains(&unit.id);
            if was_going_up && !unit.is_under_construction() && unit.role != Role::Wall {
                finished = true;
            }
        }
        self.constructing_seen = built;
        self.health_seen = self
            .units
            .iter()
            .filter(|u| u.owner == self.player && u.alive)
            .map(|u| (u.id, u.health))
            .collect();
        if attacked.0 {
            self.announce(Speech::BaseUnderAttack);
        }
        // Written in the chat too, as the strings' `HarvAttack` (the rules' `AlertString`).
        if attacked.1 && self.announce(Speech::HarvesterUnderAttack) {
            self.post_chat("Harvester under attack!".to_string());
        }
        if finished {
            self.announce(Speech::ConstructionComplete);
        }
        // The power gauge takes the side's level as the battle starts, and plays PowerDown as
        // it drops below powered, PowerUp as it comes back (0x4cfcb6).
        let short = !units::is_powered(&self.units, self.player);
        match self.was_short_of_power {
            Some(false) if short => {
                self.ui_sounds.push(POWER_DOWN);
                self.announce(Speech::LowPower);
            }
            Some(true) if !short => self.ui_sounds.push(POWER_UP),
            _ => {}
        }
        self.was_short_of_power = Some(short);
    }

    /// Has the selected units answer this.
    fn answer(&mut self, said: Said) {
        let speakers: Vec<(Role, Faction)> = self
            .selected_units()
            .iter()
            .filter(|u| !u.kind.is_building())
            .map(|u| (u.role, u.house))
            .collect();
        if !speakers.is_empty() {
            self.reply = Some((said, speakers));
        }
    }

    fn handle_event(&mut self, event: Event) {
        // The console takes every key while it is open; the number row's too.
        match event {
            Event::KeyDown(key) if self.console.open || matches!(key, Key::Char('~' | '`')) => {
                self.console_key(key);
                return;
            }
            Event::NumberKey(..) if self.console.open => return,
            _ => {}
        }
        // While a script's scene plays the battle takes no orders, as its `DisableUI` has it:
        // the cursor only moves, and Escape still brings up the menu.
        let watching = self.screen == Screen::InGame && self.scene_playing;
        if watching
            && !matches!(
                event,
                Event::Quit
                    | Event::Focus(_)
                    | Event::Resize(..)
                    | Event::MouseMove(..)
                    | Event::KeyDown(Key::Escape)
            )
        {
            return;
        }
        match event {
            Event::Quit => self.quit = true,
            Event::Focus(focused) => {
                self.focused = focused;
                if !focused {
                    // The release may happen in another app, where the game cannot see it.
                    self.selection_anchor = None;
                    self.control_held = false;
                }
            }
            Event::Control(held) => self.control_held = held,
            Event::NumberKey(number, modifier) => {
                if self.screen == Screen::InGame && !self.key_paused {
                    self.use_control_group(number, modifier);
                }
            }
            Event::RightDown => {
                if self.aiming_strike || self.click_mode.is_some() {
                    // Only calls off the superweapon, marching or selling; the selection stands.
                    self.aiming_strike = false;
                    self.click_mode = None;
                    self.selection_anchor = None;
                } else if self.screen == Screen::InGame
                    && !self.key_paused
                    && let Some(Action::BuildCell(cell)) = self.hovered()
                {
                    // On a build button it calls off one of those, and the selection stands.
                    match self.build_entry(self.build_tab, cell) {
                        Some(Entry::Upgrade(role)) => self.order(Order::CallOffUpgrade(role)),
                        Some(Entry::Order(role)) => self.market.take_off(role),
                        _ => {}
                    }
                    if let Some((role, house)) = self.build_make(self.build_tab, cell) {
                        if self.site == Site::Placing(Role::Wall) && role == Role::Wall {
                            self.call_off_wall();
                        } else {
                            self.order(Order::CallOff(role, house));
                        }
                    }
                } else if self.site == Site::Placing(Role::Wall) {
                    self.call_off_wall();
                    self.selection_anchor = None;
                } else if let Site::Placing(role) = self.site {
                    // Elsewhere it only stops placing; the building stays ready.
                    self.site = Site::Ready(role);
                    self.selection_anchor = None;
                } else if self.screen == Screen::InGame && !self.key_paused {
                    self.selection_anchor = None;
                    for unit in &mut self.units {
                        unit.selected = false;
                    }
                }
            }
            Event::Wheel(notches) => {
                if matches!(self.screen, Screen::LoadGame | Screen::SaveGame) {
                    self.scroll_saves(notches > 0.0, notches.abs().ceil() as usize);
                } else if self.dropdown_open {
                    self.scroll_maps(notches);
                } else if self.screen == Screen::InGame && !self.key_paused {
                    self.camera.zoom_by(notches);
                }
            }
            Event::Magnify(by) if self.screen == Screen::InGame && !self.key_paused => {
                self.camera.magnify(1.0 + by);
            }
            Event::Rotate(degrees) if self.screen == Screen::InGame && !self.key_paused => {
                self.camera.turn(degrees.to_radians());
            }
            Event::Magnify(_) | Event::Rotate(_) => {}
            Event::Resize(w, h) => {
                self.width = w as f32;
                self.height = h as f32;
                self.mouse = (
                    self.mouse.0.min(self.width - 1.0),
                    self.mouse.1.min(self.height - 1.0),
                );
            }
            Event::MouseMove(x, y) => {
                self.mouse = (x, y);
                self.drag_to(x);
                self.drag_battle_minimap();
                self.turn_what_is_being_placed();
            }
            Event::MouseDown => {
                self.name_focused = false;
                self.pressed = self.hovered();
                if self.pressed.is_none() {
                    self.dragging = self.hovered_slider();
                    self.drag_to(self.mouse.0);
                    self.click_battle_minimap();
                    if !self.minimap_dragging {
                        self.begin_selection();
                        if matches!(self.site, Site::Placing(role) if role != Role::Wall)
                            && self.selection_anchor.is_some()
                        {
                            self.placing_press = Some(PlacingPress {
                                from: self.mouse,
                                turned: false,
                            });
                        }
                    }
                }
            }
            // A button fires only if the press and the release both landed on it.
            Event::MouseUp | Event::ShiftMouseUp => {
                self.dragging = None;
                self.minimap_dragging = false;
                self.finish_selection(event == Event::ShiftMouseUp);
                let pressed = self.pressed.take();
                if self.screen == Screen::Intro {
                    self.leave_intro();
                } else if let Screen::Movie(faction) = self.screen {
                    self.finish_movie(faction);
                } else if let Screen::Opening(house) = self.screen {
                    self.start_campaign(house);
                } else if let Screen::Interlude(_) = self.screen {
                    self.next_interlude();
                } else if let Some(action) = pressed.filter(|a| Some(*a) == self.hovered()) {
                    self.activate(action);
                } else {
                    // A click on anything else closes an open list.
                    self.close_lists();
                }
            }
            Event::KeyDown(key) if self.name_focused => self.edit_name(key),
            Event::KeyDown(key) if matches!(self.screen, Screen::LoadGame | Screen::SaveGame) => {
                self.save_screen_key(key);
            }
            // The lobby's only field is the player's name.
            Event::KeyDown(key) if self.screen == Screen::Lobby && key != Key::Escape => {
                self.edit_name(key);
            }
            Event::KeyDown(key) => match (self.screen, key) {
                (Screen::Intro, _) => self.leave_intro(),
                (Screen::Movie(faction), _) => self.finish_movie(faction),
                (Screen::Opening(house), _) => self.start_campaign(house),
                (Screen::Interlude(_), _) => self.next_interlude(),
                (Screen::InGame, Key::Pause) if self.pausable && self.outcome.is_none() => {
                    self.key_paused = !self.key_paused;
                    self.selection_anchor = None;
                }
                (Screen::InGame, Key::Tab) => self.stats_open = !self.stats_open,
                (Screen::InGame, Key::Char('d' | 'D')) if !self.key_paused => {
                    self.order(Order::ToggleDeploy(self.chosen()));
                }
                // The camera turns left or right about what it looks at, and back as it was.
                (Screen::InGame, Key::Char(',' | '<')) if !self.key_paused => {
                    self.camera.turn_step(-1.0);
                }
                (Screen::InGame, Key::Char('.' | '>')) if !self.key_paused => {
                    self.camera.turn_step(1.0);
                }
                (Screen::InGame, Key::Char('/' | '?')) if !self.key_paused => self.camera.reset(),
                (Screen::InGame, Key::Char('s' | 'S')) if !self.key_paused => {
                    self.order(Order::Stop(self.chosen()));
                }
                (Screen::InGame, Key::Char('z' | 'Z')) if !self.key_paused => {
                    let any = self
                        .units
                        .iter()
                        .any(|u| u.selected && u.owner == self.player);
                    self.click_mode = any.then_some(ClickMode::March);
                }
                (Screen::InGame, Key::Char('a' | 'A')) if !self.key_paused => {
                    self.select_among(|u| !u.kind.is_building());
                }
                (Screen::InGame, Key::Char('p' | 'P')) if !self.key_paused => {
                    self.select_among(|u| !u.kind.is_building() && u.weapon.is_armed());
                }
                (Screen::InGame, Key::Char('t' | 'T')) if !self.key_paused => {
                    let kept: Vec<(u32, Role)> = self
                        .selected_units()
                        .iter()
                        .filter(|u| u.is_selected_in_groups(self.player))
                        .map(|u| (u.id, u.role))
                        .collect();
                    if !kept.is_empty() {
                        let player = self.player;
                        self.select_among(|u| {
                            u.is_selected_in_groups(player)
                                && kept.iter().any(|&(_, role)| role == u.role)
                        });
                        // Those it went by stay, off screen too, so the next press finds all
                        // their types.
                        for unit in &mut self.units {
                            unit.selected |= kept.iter().any(|&(id, _)| id == unit.id);
                        }
                    }
                }
                (Screen::InGame, Key::Char('f' | 'F')) if !self.key_paused => {
                    self.following = match self.following {
                        Some(_) => None,
                        None => self.units.iter().find(|u| u.selected).map(|u| u.id),
                    };
                    self.follow_with_camera();
                }
                (Screen::InGame, Key::Char('h' | 'H')) if !self.key_paused => {
                    self.order(Order::Home(self.chosen(), self.home()));
                    self.answer(Said::Moving);
                }
                (_, Key::Escape) => self.go_back(),
                _ => {}
            },
        }
    }

    fn activate(&mut self, action: Action) {
        match action {
            Action::SinglePlayer => self.set_screen(Screen::SinglePlayerMenu),
            Action::Options => self.set_screen(Screen::Options),
            Action::Back => self.go_back(),
            Action::Exit => self.quit = true,
            Action::Tab(Tab::SneakPeek) => self.show_sneak_peek(),
            Action::Tab(Tab::Credits) => self.show_credits(),
            Action::Tab(tab) => self.tab = tab,
            Action::Toggle(toggle) => self.flip(toggle),
            Action::Tutorial => self.start_tutorial(),
            Action::LeaveBattleStats => self.leave_battle_stats(),
            Action::ExitGame => self.leave_battle(),
            Action::ReturnToGame => self.set_screen(Screen::InGame),
            Action::StartCampaign => self.set_screen(Screen::FactionSelect),
            Action::Faction(faction) => self.set_screen(Screen::Movie(faction)),
            Action::CancelFaction => self.confirming = None,
            Action::ConfirmFaction => {
                if let Some(house) = self.confirming.take() {
                    self.set_screen(Screen::Opening(house));
                }
            }
            Action::Territory(at) => {
                self.take_step(Step::Pick(at));
            }
            Action::CampaignAttack => {
                if let Some(mission) = self.next_battle() {
                    self.take_step(Step::Brief(mission));
                }
            }
            Action::CampaignMenu => self.leave_campaign(),
            Action::Defend => {
                if let Some(Next::Defend(at, by)) = self.question() {
                    self.take_step(Step::Brief(Mission::Defend(at, by)));
                }
            }
            Action::GiveUp => {
                if let Some(Next::Defend(at, _)) = self.question() {
                    self.take_step(Step::GiveUp(at));
                }
            }
            Action::TakeSide(side) => self.take_step(Step::TakeSide(side)),
            Action::AcceptBriefing => {
                if let Some(mission) = self.briefing {
                    self.take_step(Step::Accept(mission));
                }
            }
            Action::ShowNewUnits => self.show_new_units(),
            Action::BrowseNewUnits(next) => self.browse_new_units(next),
            Action::SkirmishBattle => self.set_screen(Screen::SkirmishSetup),
            Action::StartBattle if self.session.is_some() => self.start_or_accept(),
            Action::Multiplayer => self.open_lobby(None),
            Action::HostGame => self.host_game(false),
            Action::HostCampaign => self.host_game(true),
            Action::JoinGame => self.join_game(),
            Action::PickGame(row) => {
                if let Some(found) = self.games_found().get(row) {
                    self.picked_game = Some(found.notice.fingerprint);
                }
            }
            Action::StartBattle => self.start_battle(self.skirmish.map, None, BattleKind::Skirmish),
            Action::NameField => self.name_focused = true,
            Action::MapDropdown => {
                self.dropdown_open = true;
                self.map_folder = maps::list()
                    .get(self.skirmish.map)
                    .map_or_else(MapFolder::default, MapFolder::of);
                self.map_scroll = 0;
            }
            Action::MapFolder(folder) => {
                self.map_folder = folder;
                self.map_scroll = 0;
            }
            Action::SelectMap(map) => {
                let people = self.session.as_ref().map_or(1, |s| s.room.members.len());
                if maps::list().get(map).is_none_or(|map| map.players < people) {
                    // There is no room on it for all who have come.
                    return;
                }
                self.skirmish.map = map;
                let most = self.most_ai_players();
                if self.skirmish.ai_players > most {
                    self.set_slider(SliderId::AiPlayers, most);
                }
                self.dropdown_open = false;
            }
            Action::SetDifficulty(difficulty) => self.skirmish.difficulty = difficulty,
            Action::CycleFaction => self.skirmish.faction = self.skirmish.faction.next(),
            Action::CycleAlly(slot) => cycle_ally(&mut self.skirmish.allies, slot),
            Action::ColorBar => self.color_open = true,
            Action::PickColor(color) => {
                self.skirmish.color = color;
                self.color_open = false;
            }
            // A guest's own: it has a color, and no kind.
            Action::CycleOpponentKind(slot) if self.member_in_slot(slot).is_some() => {
                let free = self.skirmish.available_colors();
                let side = &mut self.skirmish.opponents[slot];
                let at = TEAM_COLORS.iter().position(|&c| c == side.color);
                let after = TEAM_COLORS.iter().cycle().skip(at.map_or(0, |at| at + 1));
                if let Some(&color) = after
                    .take(TEAM_COLORS.len())
                    .find(|&c| free.contains(c) && *c != self.skirmish.color)
                {
                    side.color = color;
                }
                self.wish(slot);
            }
            Action::CycleOpponentKind(slot) => {
                let opponent = &mut self.skirmish.opponents[slot];
                opponent.kind = opponent.kind.next();
            }
            Action::CycleOpponentFaction(slot) => {
                let opponent = &mut self.skirmish.opponents[slot];
                opponent.faction = opponent.faction.next();
                self.wish(slot);
            }
            Action::CycleOpponentAlly(slot, ally) => {
                cycle_ally(&mut self.skirmish.opponents[slot].allies, ally);
                self.wish(slot);
            }
            Action::BuildTab(tab) if self.tab_enabled(tab) => self.build_tab = tab,
            Action::BuildTab(_) => {}
            Action::BuildCell(cell) => self.activate_build_cell(cell),
            Action::BuildPage(next) => self.turn_build_page(next),
            Action::HudWide(UPGRADE_BUTTON) if self.tab_enabled(BuildTab::Upgrades) => {
                self.build_tab = BuildTab::Upgrades;
            }
            Action::HudWide(STARPORT_BUTTON) if self.tab_enabled(BuildTab::Starport) => {
                self.build_tab = BuildTab::Starport;
            }
            Action::HudSmall(SELL_BUTTON) if self.in_battle => self.toggle_mode(ClickMode::Sell),
            Action::HudSmall(REPAIR_BUTTON) if self.in_battle => {
                self.toggle_mode(ClickMode::Repair);
            }
            Action::HudSmall(WAYPOINT_BUTTON) if self.in_battle => {
                self.toggle_mode(ClickMode::Route);
            }
            Action::HudSmall(GUARD_BUTTON) if self.in_battle => {
                self.order(Order::Guard(self.chosen()));
            }
            Action::HudSmall(RETREAT_BUTTON) if self.in_battle && self.outcome.is_none() => {
                self.retreat();
            }
            Action::LoadGame => self.open_saves(Screen::LoadGame),
            Action::SaveGame => self.open_saves(Screen::SaveGame),
            Action::SavedGame(row) => self.pick_save(row),
            Action::ScrollSaves(up) => self.scroll_saves(up, 1),
            Action::ReadSave => self.read_save(),
            Action::WriteSave => self.write_save(false),
            Action::DeleteSave => self.delete_save(false),
            Action::Answer(yes) => self.answer_save_question(yes),
            Action::Dismiss => self.save_notice = None,
            // Not designed yet: these buttons respond to hover but do nothing.
            Action::HudSmall(_) | Action::HudWide(_) => {}
        }
    }

    /// Tells the host of a game what this guest has made of their side, in this slot. A host's
    /// own changes are told all as they are found.
    fn wish(&mut self, slot: usize) {
        let side = self.skirmish.opponents[slot];
        if let Some(session) = &mut self.session {
            session.wish(Wish {
                faction: side.faction,
                allies: side.allies,
                color: side.color,
            });
        }
    }

    /// Makes what the cell makes, or gets the superweapon ready to aim.
    fn activate_build_cell(&mut self, cell: usize) {
        if let Some((role, house)) = self.build_make(self.build_tab, cell) {
            if role.kind().is_building() {
                if self.can_produce_of(role, house) {
                    self.click_building(role, house);
                }
                return;
            }
            // It is paid for while it is made. A busy building queues it.
            if self.player_money() <= 0 {
                self.announce(Speech::InsufficientFunds);
            }
            self.order(Order::Make(role, house));
        } else if let Some(Entry::Upgrade(role)) = self.build_entry(self.build_tab, cell) {
            self.order(Order::Upgrade(role));
        } else if let Some(Entry::Order(role)) = self.build_entry(self.build_tab, cell) {
            self.market.add(role);
        } else if self.build_entry(self.build_tab, cell) == Some(Entry::Purchase) {
            self.order(Order::Purchase(self.market.order.clone()));
        } else if self.build_entry(self.build_tab, cell) == Some(Entry::CancelOrder) {
            self.market.order.clear();
        } else if self.build_entry(self.build_tab, cell) == Some(Entry::Superweapon)
            && self.recharge(self.player) == Some(0.0)
        {
            self.aiming_strike = true;
        }
    }

    /// Scrolls the open dropdown's maps a column back for each notch the wheel turns up, on
    /// for each down, as far as there are columns.
    fn scroll_maps(&mut self, notches: f32) {
        let tabs = maps::list().iter().any(|map| map.campaign && !map.hidden);
        let labels = folder_entries(self.map_folder).map(|(_, label)| label);
        let most = ListLayout::new(labels, tabs, self.width, self.height).most_scroll();
        let columns = notches.abs().ceil() as usize;
        self.map_scroll = if notches > 0.0 {
            self.map_scroll.saturating_sub(columns)
        } else {
            (self.map_scroll + columns).min(most)
        };
    }

    fn close_lists(&mut self) {
        self.dropdown_open = false;
        self.color_open = false;
    }

    fn set_screen(&mut self, screen: Screen) {
        self.screen = screen;
        self.pressed = None;
        self.dragging = None;
        self.minimap_dragging = false;
        self.selection_anchor = None;
        self.confirming = None;
        self.save_question = None;
        self.save_notice = None;
        self.name_focused = false;
        self.close_lists();
        self.screen_elapsed = 0.0;
        self.movie_playing = false;
    }
}

/// Whether a point is inside a convex shape, whichever way round its corners go.
/// Whether a point on screen is on a box as it shows, from the corners of its bottom and of
/// its top, each going round it the same way: on one of its sides, its bottom or its top.
fn is_on_box(base: [(f32, f32); 4], roof: [(f32, f32); 4], point: (f32, f32)) -> bool {
    (0..4)
        .map(|i| {
            let j = (i + 1) % 4;
            [base[i], base[j], roof[j], roof[i]]
        })
        .chain([base, roof])
        .any(|face| is_in_convex(face, point))
}

fn is_in_convex(corners: [(f32, f32); 4], (x, y): (f32, f32)) -> bool {
    let sides = (0..4).map(|i| {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)
    });
    sides.clone().all(|side| side >= 0.0) || sides.clone().all(|side| side <= 0.0)
}

/// What the load and save screen asks before going on, in the original's words
/// (`Overwritesave` and `Deletesave` in the disc's `E_Output_Text_Pickup.txt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveQuestion {
    Overwrite,
    Delete,
}

impl SaveQuestion {
    pub fn text(self) -> &'static str {
        match self {
            SaveQuestion::Overwrite => "Are you sure you want to overwrite this save game ?",
            SaveQuestion::Delete => "Are you sure you want to delete this save game ?",
        }
    }
}

/// What the load and save screen may have to say.
pub const ORIGINALS_SAVE: &str =
    "This game was saved by the original Emperor, whose saves hold what only it can read.";
pub const UNREADABLE_SAVE: &str = "This saved game cannot be read.";
pub const UNWRITTEN_SAVE: &str = "The game could not be saved.";
pub const NOWHERE_TO_SAVE: &str = "There is nowhere to keep saved games.";

/// The tags of ours a saved game is written under: a battle, with the campaign it is part of,
/// or the campaign alone, as it stands on its map between battles.
const BATTLE_TAG: &str = "Battle";
const CAMPAIGN_TAG: &str = "Campaign";

/// Where the player's side starts a battle of the campaign with a script, as GAME.EXE puts
/// the human's side: at the map's first entrance past the territories, there being no
/// territory to come from (a territory's own battle starts it by where the attack comes from);
/// the first battle where its script puts it.
fn player_start(terrain: &battlefield::Terrain, mission: Mission) -> Option<(f32, f32)> {
    match mission {
        Mission::Start => None,
        _ => terrain.player_start(None),
    }
}

/// Who is given starting forces in a battle past the territories, besides what its script
/// puts down, as GAME.EXE has it by the campaign's phase (0x495fc0): never the computer.
fn given_forces(mission: Mission) -> &'static [usize] {
    match mission {
        Mission::Homeworld(_) | Mission::Final | Mission::CivilWar(Side::Copec) => {
            &[0, SECOND_PLAYER]
        }
        Mission::CivilWar(Side::Gunseng) => &[0],
        _ => &[],
    }
}

/// The name an autosave of the campaign as it enters this phase goes by, as the original names
/// it (0x48f430): the house's name in capitals and the chapter's, for those phases it saves at.
fn autosave_name(house: Faction, phase: u32) -> Option<String> {
    let chapter = match phase {
        1 => "Chapter 1",
        2 => "Chapter 2",
        3 => "Chapter 3",
        10 => "Heighliner",
        11 => "Defense",
        12 | 20 => "Assault",
        13 => "Endgame",
        14 | 15 => "Civil War",
        _ => return None,
    };
    // The house as the original's `AtreidesCaps`, `HarkonnenCaps` and `OrdosCaps` have it.
    let house = match house {
        Faction::Atreides => "ATREIDES",
        Faction::Harkonnen => "HARKONNEN",
        Faction::Ordos => "ORDOS",
    };
    Some(format!("{house} {chapter}"))
}

/// How often cash comes with no spice on the map, between the rules'
/// `CashDeliveryWhenNoSpiceFrequencyMin` and `Max` updates after the last, and how much, between
/// `CashDeliveryWhenNoSpiceAmountMin` and `Max`.
const CASH_EVERY: (f32, f32) = (
    4000.0 / units::UPDATES_PER_SECOND,
    8000.0 / units::UPDATES_PER_SECOND,
);
const CASH_AMOUNT: (i32, i32) = (10_000, 20_000);

/// A side's delivery of cash at this time of the battle: when the next is due, set by chance
/// once none is, and the cash that comes now, once it is due.
fn cash_delivery(due: Option<f32>, now: f32, random: &mut u32) -> (Option<f32>, i32) {
    match due {
        None => {
            let chance = battlefield::next_random(random);
            let wait = CASH_EVERY.0 + chance * (CASH_EVERY.1 - CASH_EVERY.0);
            (Some(now + wait), 0)
        }
        Some(due) if now >= due => {
            let chance = battlefield::next_random(random);
            let spread = (CASH_AMOUNT.1 - CASH_AMOUNT.0) as f32;
            (None, CASH_AMOUNT.0 + (chance * spread) as i32)
        }
        due => (due, 0),
    }
}

/// The rules' reinforcements: what the first a side gets is worth and what each after is, the
/// ticks between those from a territory, with up to so many more by chance, and how many ticks
/// ahead their coming is told.
const UNIT_VALUE_INITIAL_REINFORCEMENTS: i32 = 20;
const UNIT_VALUE_SUBSEQUENT_REINFORCEMENTS: i32 = 10;
const TICKS_BETWEEN_REINFORCEMENTS: u32 = 6600;
const TICKS_BETWEEN_REINFORCEMENTS_VARIATION: u32 = 600;
const TICKS_BEFORE_REINFORCEMENTS_FOR_MESSAGE: i32 = 100;
/// When the first from a territory come, past the message's ticks: so many ticks, with up to
/// so many more by chance (0x522cee); and up to how many more by chance each later one comes
/// (0x522f5e).
const FIRST_REINFORCEMENTS: i32 = 5250;
const FIRST_REINFORCEMENTS_VARIATION: u32 = 1500;
const LATER_REINFORCEMENTS_VARIATION: u32 = 100;

/// A side's reinforcements in a battle for a territory, as GAME.EXE's CReinforcements keeps
/// them (0x522bf0, 0x522d40): they come from each territory next to it that the side's house
/// holds, each on its own time, the first worth the rules' `UnitValueInitialReinforcements`
/// and every later one `UnitValueSubsequentReinforcements`, as a share in hundredths that a
/// script's `SetReinforcements` sets.
#[derive(Clone, Debug, PartialEq)]
pub struct Reinforcements {
    /// The house they are of, and the tech level they are bought up to.
    house: Faction,
    tech: u32,
    worth: i32,
    share: i32,
    /// Each territory they come from, the tick the next from it come and the ticks between.
    streams: Vec<(usize, i32, i32)>,
}

/// What a side's reinforcements do as the battle goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reinforcing {
    /// Those from a territory are about to come.
    Approaching(usize),
    /// Those from a territory have come, worth so much.
    Arrived(usize, i32),
}

impl Reinforcements {
    fn new(house: Faction, tech: u32, from: &[usize], random: &mut u32) -> Self {
        let mut chance = |up_to: u32| (battlefield::xorshift(random) % up_to) as i32;
        let streams = from
            .iter()
            .map(|&territory| {
                let every = TICKS_BETWEEN_REINFORCEMENTS as i32
                    + chance(TICKS_BETWEEN_REINFORCEMENTS_VARIATION);
                let first = FIRST_REINFORCEMENTS
                    + chance(FIRST_REINFORCEMENTS_VARIATION)
                    + TICKS_BEFORE_REINFORCEMENTS_FOR_MESSAGE;
                (territory, first, every)
            })
            .collect();
        Reinforcements {
            house,
            tech,
            worth: UNIT_VALUE_INITIAL_REINFORCEMENTS,
            share: 100,
            streams,
        }
    }

    /// What they do from the tick after `before` to `now`: those due the message's ticks
    /// ahead approach, and those due come, the next from that territory set the ticks between
    /// and a little more on, and worth less.
    fn advance(&mut self, before: i32, now: i32, random: &mut u32) -> Vec<Reinforcing> {
        let mut done = Vec::new();
        for (territory, due, every) in &mut self.streams {
            let told = *due - TICKS_BEFORE_REINFORCEMENTS_FOR_MESSAGE;
            if before < told && told <= now {
                done.push(Reinforcing::Approaching(*territory));
            }
            if *due <= now {
                done.push(Reinforcing::Arrived(
                    *territory,
                    self.share * self.worth / 100,
                ));
                let later = battlefield::xorshift(random) % LATER_REINFORCEMENTS_VARIATION;
                *due += *every + later as i32;
                self.worth = UNIT_VALUE_SUBSEQUENT_REINFORCEMENTS;
            }
        }
        done
    }

    /// The tick the next come, from whichever territory.
    fn next(&self) -> Option<i32> {
        self.streams.iter().map(|&(_, due, _)| due).min()
    }
}

/// The fields of the game, each either one a battle is made of, which a saved battle holds in
/// this order, or not: so that a field added to the game must be put in one or the other.
macro_rules! battle_state {
    (saved: [$($saved:ident),* $(,)?], not: [$($not:ident),* $(,)?]) => {
        impl Game {
            fn put_battle(&self, out: &mut save::Writer) {
                let Game { $($saved,)* $($not: _,)* } = self;
                $(save::Saved::put($saved, out);)*
            }

            /// Reads a saved battle into a game of its own, then takes it over from there, so
            /// that one that does not read leaves this game as it was.
            fn take_battle(&mut self, from: &mut save::Reader) -> Option<()> {
                let mut read = Game::new(self.width, self.height);
                $(read.$saved = save::Saved::take(from)?;)*
                $(std::mem::swap(&mut self.$saved, &mut read.$saved);)*
                Some(())
            }
        }
    };
}

battle_state! {
    saved: [
        faction, skirmish, battle_map, camera, in_battle, pausable, battle_kind, teams, outcome,
        outcome_elapsed, killed, lost, campaign, mission, briefing, picked, units_shown, script,
        script_updates, scene_playing, script_frozen, script_clock, script_sides, script_random,
        script_side_of, script_owners, script_hunting, script_chickens, script_shufflers, script_entering, script_frigates, script_threats, script_constructed, script_delivered, script_timer, script_building, script_attacks, script_leaving, script_ai,
        script_ordered, script_teams, script_tips, script_colors, radar_given, radar_alert,
        player, here, commanders, frigate, worms, mission_lines, units, carried, following, site, site_house,
        opponent_random, placing_facing, wall_plan, start_random, home, strategies, original_ais, combat,
        routes, market, health_seen, was_short_of_power, constructing_seen, retreat_armed,
        recharges, control_groups, next_unit_id, build_tab, money, refineries_served,
        short_of_harvesters, crates, crate_wait, crate_random, chat, reported_defeated, fog,
        battle_time, cash_due, side_starts, reinforcements,
    ],
    not: [
        seats, session, relay, own_setup, search, picked_game, lobby_notice, turn_seconds,
        turn_steps, steps, standing, script_camera, tab_shown, build_pages, files_read, screen, width, height, mouse, pressed, quit, tab, settings, dragging, confirming,
        cut_buildings, console, name_focused, dropdown_open, map_folder, map_scroll, color_open, focused,
        key_paused, stats_open, minimap_dragging, pip, ui_sounds, reply, last_pick, placing_press, wall_start,
        aiming_strike, click_mode, speeches, last_said, selection_anchor, press_point,
        scrolled_since_press, menu_seconds, movie_playing, interlude, interlude_back, new_unit,
        new_unit_since, control_held, battles_begun,
        screen_elapsed, saves_folder, saves, saves_scroll, saves_picked, save_name,
        save_question, save_notice, saves_back,
    ]
}

impl Game {
    /// Opens the load or the save screen, Back leading to where it was opened from.
    fn open_saves(&mut self, screen: Screen) {
        let back = self.screen;
        self.set_screen(screen);
        self.saves_back = back;
        self.save_name.clear();
        self.saves_scroll = 0;
        self.saves_picked = None;
        self.list_saves();
    }

    fn list_saves(&mut self) {
        self.saves = self
            .saves_folder
            .as_deref()
            .map(save::list)
            .unwrap_or_default();
        self.saves_picked = self.saves_picked.filter(|&at| at < self.saves.len());
        self.saves_scroll = self
            .saves_scroll
            .min(self.saves.len().saturating_sub(SAVE_ROWS));
    }

    /// The saved game a row of the list shows, if it shows one.
    pub fn saved_game_in_row(&self, row: usize) -> Option<(usize, &save::Listed)> {
        let at = self.saves_scroll + row;
        self.saves.get(at).map(|listed| (at, listed))
    }

    fn pick_save(&mut self, row: usize) {
        if let Some((at, listed)) = self.saved_game_in_row(row) {
            self.save_name = listed.name.clone();
            self.saves_picked = Some(at);
        }
    }

    fn scroll_saves(&mut self, up: bool, rows: usize) {
        let most = self.saves.len().saturating_sub(SAVE_ROWS);
        self.saves_scroll = if up {
            self.saves_scroll.saturating_sub(rows)
        } else {
            (self.saves_scroll + rows).min(most)
        };
    }

    /// What can be saved now: a battle, or else the campaign, which is on its map between
    /// battles.
    fn can_save(&self) -> bool {
        self.in_battle || self.campaign.is_some()
    }

    /// The game as it stands, as a saved game: a battle with the campaign it is part of, or
    /// the campaign alone on its map.
    fn saved_file(&self) -> save::File {
        let mut out = save::Writer::default();
        let tag = if self.in_battle {
            maps::folder_of(self.battle_map)
                .unwrap_or_default()
                .to_string()
                .put(&mut out);
            self.put_battle(&mut out);
            BATTLE_TAG
        } else {
            self.campaign.put(&mut out);
            self.picked.put(&mut out);
            self.units_shown.put(&mut out);
            CAMPAIGN_TAG
        };
        save::File {
            header: save::Header {
                build: 0,
                game: 0,
                battle: self.in_battle,
                seed: self.start_random,
                names: 0,
            },
            tags: vec![
                (save::OURS.to_string(), save::bytes_of(&save::OURS_VERSION)),
                (tag.to_string(), out.into_bytes()),
            ],
        }
    }

    /// Save pressed: saves under the name typed, after asking whether to put it in place of
    /// one of that name already there.
    fn write_save(&mut self, overwrite: bool) {
        let name = save::cleaned_name(&self.save_name);
        if name.is_empty() || !self.can_save() {
            return;
        }
        let Some(folder) = self.saves_folder.clone() else {
            self.save_notice = Some(NOWHERE_TO_SAVE);
            return;
        };
        if !overwrite && save::exists(&folder, &name) {
            self.save_question = Some(SaveQuestion::Overwrite);
            return;
        }
        // A name that differs only in case is the same file on some disks: that one goes.
        if let Some(listed) = self
            .saves
            .iter()
            .find(|listed| listed.name.eq_ignore_ascii_case(&name) && listed.name != name)
        {
            let _ = save::delete(&folder, &listed.name);
        }
        match save::write(&folder, &name, &self.saved_file()) {
            Ok(()) => {
                let back = self.saves_back;
                self.set_screen(back);
                if self.in_battle {
                    // The original's own words for it, `GameSaved`.
                    self.post_chat("Game saved".to_string());
                }
            }
            Err(_) => self.save_notice = Some(UNWRITTEN_SAVE),
        }
    }

    /// Load pressed: loads the saved game picked, unless it is the original's.
    fn read_save(&mut self) {
        let (Some(folder), Some(at)) = (self.saves_folder.clone(), self.saves_picked) else {
            return;
        };
        let Some(listed) = self.saves.get(at) else {
            return;
        };
        let file = save::read(&folder, &listed.name);
        match file {
            Some(file) if !file.is_ours() => self.save_notice = Some(ORIGINALS_SAVE),
            Some(file) if self.load(&file).is_some() => {}
            _ => self.save_notice = Some(UNREADABLE_SAVE),
        }
    }

    /// Takes up a saved game of ours: its battle, or its campaign on the campaign's map.
    fn load(&mut self, file: &save::File) -> Option<()> {
        if let Some(bytes) = file.tag(BATTLE_TAG) {
            let mut from = save::Reader::new(bytes);
            let folder = String::take(&mut from)?;
            self.take_battle(&mut from)?;
            if !folder.is_empty() {
                self.battle_map = maps::by_folder(&folder).unwrap_or(self.battle_map);
            }
            self.in_battle = true;
            self.key_paused = false;
            self.stats_open = false;
            self.battles_begun += 1;
            self.set_screen(Screen::Loading);
            return Some(());
        }
        let mut from = save::Reader::new(file.tag(CAMPAIGN_TAG)?);
        let campaign: Option<Campaign> = Saved::take(&mut from)?;
        let picked: Option<usize> = Saved::take(&mut from)?;
        let units_shown = u32::take(&mut from)?;
        from.is_done().then_some(())?;
        self.campaign = Some(campaign?);
        self.picked = picked;
        self.units_shown = units_shown;
        self.mission = None;
        self.briefing = None;
        self.in_battle = false;
        self.key_paused = false;
        self.stats_open = false;
        self.battle_kind = BattleKind::Campaign;
        self.set_screen(Screen::CampaignMap);
        Some(())
    }

    /// Delete pressed, once it is answered: the saved game of the name typed or picked goes.
    fn delete_save(&mut self, sure: bool) {
        let Some(folder) = self.saves_folder.clone() else {
            return;
        };
        let name = save::cleaned_name(&self.save_name);
        let Some(listed) = self
            .saves
            .iter()
            .find(|listed| listed.name.eq_ignore_ascii_case(&name))
        else {
            return;
        };
        if !sure {
            self.save_question = Some(SaveQuestion::Delete);
            return;
        }
        let _ = save::delete(&folder, &listed.name.clone());
        self.save_name.clear();
        self.saves_picked = None;
        self.list_saves();
    }

    fn answer_save_question(&mut self, yes: bool) {
        let question = self.save_question.take();
        match question {
            Some(SaveQuestion::Overwrite) if yes => self.write_save(true),
            Some(SaveQuestion::Delete) if yes => self.delete_save(true),
            _ => {}
        }
    }

    /// A key on the load and save screen: a name typed for a game to save, Enter for Load or
    /// Save, and Escape to answer No to its question, to close its notice, or to go back.
    fn save_screen_key(&mut self, key: Key) {
        if self.save_question.is_some() || self.save_notice.is_some() {
            match key {
                Key::Enter => match self.save_question {
                    Some(_) => self.answer_save_question(true),
                    None => self.save_notice = None,
                },
                Key::Escape => {
                    self.save_question = None;
                    self.save_notice = None;
                }
                _ => {}
            }
            return;
        }
        match key {
            Key::Char(c)
                if self.screen == Screen::SaveGame
                    && save::may_be_in_name(c)
                    && self.save_name.chars().count() < save::NAME_MAX =>
            {
                self.save_name.push(c);
                self.saves_picked = None;
            }
            Key::Backspace if self.screen == Screen::SaveGame => {
                self.save_name.pop();
                self.saves_picked = None;
            }
            Key::Enter if self.screen == Screen::SaveGame => self.write_save(false),
            Key::Enter => self.read_save(),
            Key::Escape => self.go_back(),
            _ => {}
        }
    }

    /// Saves the campaign as it enters a phase the original saves at, under that chapter's
    /// name, in place of any earlier autosave of it.
    fn autosave(&mut self) {
        let (Some(folder), Some(campaign)) = (self.saves_folder.clone(), &self.campaign) else {
            return;
        };
        if let Some(name) = autosave_name(campaign.house, campaign.phase) {
            let _ = save::write(&folder, &name, &self.saved_file());
        }
    }
}

// What of this goes into a saved game: see `crate::save`.
crate::save::saved! {
    enum Step { Pick(at), Brief(mission), Back, Accept(mission), GiveUp(at), TakeSide(side) }
    enum Order {
        Go { units, to, marching, holding },
        Attack(units, at),
        ForceAttack(units, at),
        AttackPlace(units, at),
        Board(units, apc),
        Unload(apc),
        ToggleDeploy(units),
        Deploy(unit),
        Land(units, pad),
        Dump(units, refinery),
        Harvest(units, at),
        Stop(units),
        Home(units, home),
        Guard(units),
        Waypoint(units, at),
        Primary(building),
        Repair(building),
        Sell(building),
        Make(role, house),
        Upgrade(role),
        CallOff(role, house),
        CallOffUpgrade(role),
        Construct(role, house),
        Place(role, plot, facing),
        Wall(house, route),
        Purchase(roles),
        Strike(at),
        Retreat,
    }
    enum Faction { Atreides, Harkonnen, Ordos }
    enum TeamColor { Blue, Red, Cyan, Orange, Green, Violet, Yellow, LightPink }
    enum Ally { None, Tleilaxu, Ix, Guild, Fremen, Sardaukar }
    enum Difficulty { Easy, Normal, Hard }
    enum OpponentKind { Defensive, Competent, Attacker }
    struct Opponent { kind, faction, allies, color }
    struct SkirmishConfig { commander, faction, color, allies, opponents, map, difficulty, ai_players, money, units, superweapons, prebuilt_base, living_world, crates, fog_of_war }
    enum BattleKind { Tutorial, Skirmish, Campaign }
    struct Reinforcements { house, tech, worth, share, streams }
    enum Outcome { Victory, Defeat }
    struct Casualties { infantry, vehicles, aircraft, buildings }
    enum Site { Idle, Building(a, b), Ready(a), Placing(a) }
    struct Market { offers, order, frigate, price_in, stock_in, random }
    struct Offer { role, price, stock }
    struct Route { ids, ahead }
    struct ChatLine { text, posted_at }
    enum BuildTab { Infantry, Vehicles, Buildings, Upgrades, Starport }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::*;
    use crate::platform::Vertex;

    const W: f32 = 2880.0;
    const H: f32 = 1800.0;

    fn in_menu() -> Game {
        let mut game = Game::new(W, H);
        game.update(INTRO_SECONDS);
        game
    }

    fn click(game: &mut Game, action: Action) {
        let b = *game.buttons().iter().find(|b| b.action == action).unwrap();
        game.handle(Event::MouseMove(b.x + b.w / 2.0, b.y + b.h / 2.0));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseUp);
    }

    fn actions(game: &Game) -> Vec<Action> {
        game.buttons().iter().map(|b| b.action).collect()
    }

    #[test]
    fn intro_ends_by_timer_or_input() {
        let mut game = Game::new(W, H);
        game.update(INTRO_SECONDS - 0.1);
        assert_eq!(game.screen, Screen::Intro);
        game.update(0.2);
        assert_eq!(game.screen, Screen::MainMenu);

        let mut game = Game::new(W, H);
        game.handle(Event::KeyDown(Key::Other));
        assert_eq!(game.screen, Screen::MainMenu);

        let mut game = Game::new(W, H);
        game.handle(Event::MouseDown);
        game.handle(Event::MouseUp);
        assert_eq!(game.screen, Screen::MainMenu);
    }

    #[test]
    fn the_menu_opens_only_once_what_it_shows_is_read() {
        let mut game = Game::new(W, H);
        game.files_read = false;
        game.update(INTRO_SECONDS * 3.0);
        assert_eq!(game.screen, Screen::Intro, "however long it takes");
        game.files_read = true;
        game.update(0.01);
        assert_eq!(game.screen, Screen::MainMenu);

        // A movie skipped meanwhile ends, and is followed by the menu once that is read.
        let mut game = Game::new(W, H);
        game.files_read = false;
        game.start_movie();
        game.handle(Event::KeyDown(Key::Other));
        assert!(!game.is_playing_movie());
        game.update(0.01);
        assert_eq!(game.screen, Screen::Intro);
        game.files_read = true;
        game.update(0.01);
        assert_eq!(game.screen, Screen::MainMenu);
    }

    #[test]
    fn a_battle_opens_only_once_its_ground_is_read_and_its_popup_waits_unclosed() {
        let mut game = in_menu();
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        game.files_read = false;
        for _ in 0..200 {
            game.update(0.1);
            assert_eq!(game.screen, Screen::Loading);
            assert!(game.loading_frame() < PROGRESS_CLOSING.0, "not closing");
            assert!(game.loading_reported() < 100);
        }
        assert!(game.loading_popup_open());
        game.files_read = true;
        let mut closed = false;
        while game.screen == Screen::Loading {
            game.update(0.02);
            closed |= game.loading_frame() == PROGRESS_CLOSING.1;
        }
        assert!(closed, "it closes as it would have");
        assert_eq!(game.screen, Screen::InGame);
    }

    #[test]
    fn skipping_the_intro_does_not_click_what_is_under_the_cursor() {
        let mut game = Game::new(W, H);
        let single = buttons(Screen::MainMenu, W, H)[0];
        game.handle(Event::MouseMove(single.x + 1.0, single.y + 1.0));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseUp);
        assert_eq!(game.screen, Screen::MainMenu);
    }

    #[test]
    fn main_menu_has_the_requested_layout() {
        let game = in_menu();
        assert_eq!(
            actions(&game),
            [
                Action::SinglePlayer,
                Action::Multiplayer,
                Action::Exit,
                Action::Options
            ]
        );
        let b = game.buttons();
        assert!(
            (b[0].x + b[0].w / 2.0 - W / 2.0).abs() < 0.5,
            "centered horizontally"
        );
        // Under the planet, where the original's scene has them.
        let middle = |b: &Button| (b.y + b.h / 2.0) / H;
        assert!((middle(&b[0]) - 0.684).abs() < 0.001, "{}", middle(&b[0]));
        assert!((middle(&b[1]) - 0.792).abs() < 0.001, "{}", middle(&b[1]));
        assert!(b[0].y + b[0].h < b[1].y, "one under the other");
        assert!(b[2].x < W / 2.0 && b[2].y > H / 2.0, "exit is bottom left");
        assert!(
            b[3].x > W / 2.0 && b[3].y > H / 2.0,
            "options is bottom right"
        );
    }

    #[test]
    fn single_player_swaps_the_menu_and_back_restores_it() {
        let mut game = in_menu();
        let exit = game.buttons()[2];
        click(&mut game, Action::SinglePlayer);
        assert_eq!(game.screen, Screen::SinglePlayerMenu);
        assert_eq!(
            actions(&game),
            [
                Action::StartCampaign,
                Action::Tutorial,
                Action::SkirmishBattle,
                Action::LoadGame,
                Action::Back
            ]
        );
        let back = game.buttons()[4];
        assert_eq!(
            (back.x, back.y),
            (exit.x, exit.y),
            "back takes exit's place"
        );

        click(&mut game, Action::Back);
        assert_eq!(game.screen, Screen::MainMenu);
    }

    #[test]
    fn escape_goes_back_only_from_the_submenu() {
        let mut game = in_menu();
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::MainMenu);
        assert!(!game.quit);
        click(&mut game, Action::SinglePlayer);
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::MainMenu);
    }

    #[test]
    fn exit_quits() {
        let mut game = in_menu();
        click(&mut game, Action::Exit);
        assert!(game.quit);
    }

    #[test]
    fn release_outside_the_button_cancels_the_click() {
        let mut game = in_menu();
        let b = game.buttons()[0];
        game.handle(Event::MouseMove(b.x + 1.0, b.y + 1.0));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(0.0, 0.0));
        game.handle(Event::MouseUp);
        assert_eq!(game.screen, Screen::MainMenu);
    }

    fn in_options() -> Game {
        let mut game = in_menu();
        click(&mut game, Action::Options);
        game
    }

    fn slider(game: &Game, id: SliderId) -> Slider {
        *game.sliders().iter().find(|s| s.id == id).unwrap()
    }

    fn drag(game: &mut Game, id: SliderId, to_x: f32) {
        let s = slider(game, id);
        game.handle(Event::MouseMove(s.x_of(game.slider_value(id)), s.cy));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(to_x, s.cy));
        game.handle(Event::MouseUp);
    }

    #[test]
    fn options_opens_with_back_and_all_tabs_in_order() {
        let game = in_options();
        assert_eq!(game.screen, Screen::Options);
        assert_eq!(game.tab, Tab::Game);
        let labels: Vec<_> = game.buttons().iter().map(|b| b.label).collect();
        assert_eq!(
            labels,
            [
                "Back",
                "Game",
                "Graphics",
                "Sound",
                "Multiplayer Info",
                "Network",
                "Keyboard",
                "Sneak Peek",
                "Credits",
                "Movies"
            ]
        );
        let back = game.buttons()[0];
        assert!(back.x < W / 2.0 && back.y > H / 2.0, "back is bottom left");
    }

    #[test]
    fn panel_sits_right_of_center_with_tabs_on_its_left() {
        let game = in_options();
        let (px, _, pw, _) = options_panel(W, H);
        assert!(
            px + pw / 2.0 > W / 2.0,
            "panel center is right of screen center"
        );
        for tab in &game.buttons()[1..] {
            assert!(tab.x + tab.w <= px, "{} is left of the panel", tab.label);
        }
    }

    #[test]
    fn each_tab_shows_the_requested_controls() {
        let names = |tab| -> Vec<_> { sliders(tab, W, H).iter().map(|s| s.label).collect() };
        assert_eq!(
            names(Tab::Game),
            ["Game Speed", "Scroll Rate", "Mouse Speed"]
        );
        assert_eq!(names(Tab::Graphics), ["Graphics Quality"]);
        assert_eq!(
            names(Tab::Sound),
            ["Music Volume", "Sound Volume", "Voice Volume"]
        );
        let boxes: Vec<_> = checkboxes(Tab::Game, W, H)
            .iter()
            .map(|b| b.label)
            .collect();
        assert_eq!(boxes, ["Tool Tips", "Target Lines", "Original Computer"]);
        assert!(checkboxes(Tab::Sound, W, H).is_empty());
        for tab in [
            Tab::MultiplayerInfo,
            Tab::Network,
            Tab::Keyboard,
            Tab::Movies,
        ] {
            assert!(tab.placeholder().is_some());
            assert!(sliders(tab, W, H).is_empty());
        }
    }

    #[test]
    fn slider_ranges_match_the_request() {
        let range = |tab, i: usize| {
            let s = sliders(tab, W, H)[i];
            (s.min, s.max)
        };
        assert_eq!(range(Tab::Game, 0), (1, UPDATES_PER_SECOND.len() as i32));
        for i in 1..3 {
            assert_eq!(range(Tab::Game, i), (1, 10));
        }
        for i in 0..3 {
            assert_eq!(range(Tab::Sound, i), (0, 100));
        }
        assert_eq!(range(Tab::Graphics, 0), (0, 2));
        assert_eq!(QUALITY_STOPS, ["Low", "Medium", "High"]);
    }

    #[test]
    fn dragging_changes_the_value_and_clamps_past_the_ends() {
        let mut game = in_options();
        let s = slider(&game, SliderId::GameSpeed);
        drag(&mut game, SliderId::GameSpeed, s.x_of(4));
        assert_eq!(game.settings.game_speed, 4);
        drag(&mut game, SliderId::GameSpeed, -1000.0);
        assert_eq!(game.settings.game_speed, 1);
        drag(&mut game, SliderId::GameSpeed, W + 1000.0);
        assert_eq!(game.settings.game_speed, 7);
        assert_eq!(game.dragging, None);

        // After release, moving the mouse no longer changes anything.
        game.handle(Event::MouseMove(s.x_of(3), s.cy));
        assert_eq!(game.settings.game_speed, 7);
    }

    #[test]
    fn a_drag_continues_when_the_cursor_leaves_the_row() {
        let mut game = in_options();
        let s = slider(&game, SliderId::ScrollRate);
        game.handle(Event::MouseMove(s.x_of(5), s.cy));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(s.x_of(9), 0.0));
        assert_eq!(game.settings.scroll_rate, 9);
        game.handle(Event::MouseUp);
        assert_eq!(game.screen, Screen::Options);
    }

    #[test]
    fn graphics_quality_snaps_to_three_stops() {
        let mut game = in_options();
        click(&mut game, Action::Tab(Tab::Graphics));
        let s = slider(&game, SliderId::GraphicsQuality);
        drag(
            &mut game,
            SliderId::GraphicsQuality,
            s.track_x + s.track_w * 0.45,
        );
        assert_eq!(game.settings.graphics_quality, 1);
        drag(&mut game, SliderId::GraphicsQuality, s.track_x);
        assert_eq!(game.settings.graphics_quality, 0);
    }

    #[test]
    fn sound_volumes_are_independent() {
        let mut game = in_options();
        click(&mut game, Action::Tab(Tab::Sound));
        let s = slider(&game, SliderId::VoiceVolume);
        drag(&mut game, SliderId::VoiceVolume, s.x_of(25));
        assert_eq!(game.settings.voice_volume, 25);
        assert_eq!(game.settings.music_volume, Settings::default().music_volume);
        assert_eq!(game.settings.sound_volume, Settings::default().sound_volume);
    }

    #[test]
    fn checkboxes_flip_on_click() {
        let mut game = in_options();
        let row = |game: &Game, t| {
            *game
                .checkboxes()
                .iter()
                .find(|b| b.action == Action::Toggle(t))
                .unwrap()
        };
        let b = row(&game, Toggle::TargetLines);
        for expected in [false, true] {
            game.handle(Event::MouseMove(b.x + 1.0, b.y + 1.0));
            game.handle(Event::MouseDown);
            game.handle(Event::MouseUp);
            assert_eq!(game.settings.target_lines, expected);
        }
        assert!(game.settings.tool_tips, "the other checkbox is untouched");
    }

    #[test]
    fn credits_tab_plays_the_credits_movie_then_returns_to_options() {
        let mut game = in_options();
        click(&mut game, Action::Tab(Tab::Sound));
        click(&mut game, Action::Tab(Tab::Credits));
        assert_eq!(game.interlude_movie(), Some("Credits"));
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::Options);
        assert_eq!(game.tab, Tab::Sound, "the previous tab is still selected");

        // The credits screen's own way back, when there is no movie.
        game.set_screen(Screen::Credits);
        click(&mut game, Action::Back);
        assert_eq!(game.screen, Screen::Options);
    }

    #[test]
    fn sneak_peek_tab_plays_its_movie_then_returns_to_options() {
        let mut game = in_options();
        click(&mut game, Action::Tab(Tab::Sound));
        for skipped in [false, true] {
            click(&mut game, Action::Tab(Tab::SneakPeek));
            assert_eq!(game.interlude_movie(), Some("Snekpeak"));
            game.start_movie();
            if skipped {
                game.handle(Event::KeyDown(Key::Escape));
            } else {
                game.end_movie();
            }
            assert_eq!(game.screen, Screen::Options);
            assert_eq!(game.tab, Tab::Sound, "the previous tab is still selected");
        }
    }

    #[test]
    fn back_and_escape_leave_options_for_the_main_menu() {
        let mut game = in_options();
        click(&mut game, Action::Back);
        assert_eq!(game.screen, Screen::MainMenu);
        click(&mut game, Action::Options);
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::MainMenu);
    }

    #[test]
    fn tutorial_loads_then_enters_the_game_and_back_returns_to_the_menu() {
        let mut game = in_menu();
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        assert_eq!(game.screen, Screen::Loading, "loading starts immediately");
        assert_eq!(game.loading_frame(), 0, "the popup opens");
        assert_eq!(game.loading_lines().count(), 0);
        assert!(game.buttons().is_empty());

        game.update(LOADING_SECONDS / 2.0);
        assert_eq!(game.screen, Screen::Loading);
        // Halfway, the world loaded as far as GAME.EXE's fourth report.
        assert_eq!(game.loading_reported(), 4);
        assert_eq!(game.loading_frame(), 14);
        let lines: Vec<_> = game.loading_lines().collect();
        assert_eq!(
            lines,
            [
                "Filtering atmospheric interference",
                ".",
                "Scanning battlefield",
                "."
            ]
        );

        assert_eq!(
            game.loading_briefing(),
            None,
            "nothing to brief in the tutorial"
        );

        game.update(LOADING_SECONDS * 0.39);
        assert_eq!(game.loading_reported(), 100);
        assert_eq!(game.loading_lines().last(), Some("Concluded"));
        assert_eq!(game.loading_lines().count(), 13);
        assert!((110..=117).contains(&game.loading_frame()), "closing");

        game.update(LOADING_SECONDS);
        assert_eq!(game.screen, Screen::InGame);
        assert!(
            game.buttons().is_empty(),
            "the battlefield has no Back button"
        );
    }

    fn leave_battle(game: &mut Game) {
        game.handle(Event::KeyDown(Key::Escape));
        click(game, Action::ExitGame);
        assert_eq!(game.screen, Screen::MainMenu);
    }

    #[test]
    fn escape_opens_the_requested_menu_and_returns_to_the_game() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::EscapeMenu);
        let labels: Vec<_> = game.buttons().iter().map(|b| b.label).collect();
        assert_eq!(
            labels,
            [
                "Load Game",
                "Save Game",
                "Options",
                "Exit Game",
                "Return to Game"
            ]
        );
        let middle = game.buttons()[2];
        assert!(
            (middle.x + middle.w / 2.0 - W / 2.0).abs() < 0.5,
            "centered"
        );
        assert!(
            middle.y < H / 2.0 && middle.y + middle.h > H / 2.0,
            "centered"
        );

        click(&mut game, Action::ReturnToGame);
        assert_eq!(game.screen, Screen::InGame);

        game.handle(Event::KeyDown(Key::Escape));
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::InGame, "esc also returns");
    }

    #[test]
    fn the_escape_menu_pauses_a_pausable_game_only() {
        let mut game = in_battle();
        game.update(1.0);
        let played = game.battle_time();
        game.handle(Event::KeyDown(Key::Escape));
        assert!(game.is_paused());
        game.update(1.0);
        assert_eq!(game.battle_time(), played, "time stands still");
        game.handle(Event::KeyDown(Key::Escape));
        assert!(!game.is_paused());
        game.update(1.0);
        assert_eq!(game.battle_time(), played + 1.0);

        let mut game = in_battle();
        game.pausable = false;
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::EscapeMenu, "the menu still opens");
        assert!(!game.is_paused());
        game.update(1.0);
        assert_eq!(game.battle_time(), 1.0, "a network game keeps running");
    }

    #[test]
    fn the_pause_key_toggles_and_escape_does_not_unpause() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Pause));
        assert!(game.key_paused && game.is_paused());
        game.update(1.0);
        assert_eq!(game.battle_time(), 0.0);

        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::EscapeMenu);
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::InGame);
        assert!(
            game.key_paused && game.is_paused(),
            "still paused after the menu"
        );

        game.handle(Event::KeyDown(Key::Pause));
        assert!(
            !game.key_paused && !game.is_paused(),
            "the same key unpauses"
        );
    }

    #[test]
    fn the_pause_key_does_nothing_in_menus_or_network_games() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Escape));
        game.handle(Event::KeyDown(Key::Pause));
        assert!(!game.key_paused, "ignored in the menu");

        let mut game = in_battle();
        game.pausable = false;
        game.handle(Event::KeyDown(Key::Pause));
        assert!(!game.key_paused && !game.is_paused());

        let mut game = in_setup();
        game.handle(Event::KeyDown(Key::Pause));
        assert!(!game.key_paused);
    }

    #[test]
    fn nothing_moves_the_camera_while_key_paused() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Pause));
        let start = game.camera;
        game.handle(Event::MouseMove(W - 1.0, H / 2.0));
        game.handle(Event::Wheel(5.0));
        game.update(0.5);
        let (x, y, size) = hud::minimap_rect(W, H);
        click_at(&mut game, x + size - 1.0, y + size / 2.0);
        game.update(0.5);
        assert_eq!(game.camera, start);
    }

    #[test]
    fn options_over_the_battle_return_to_the_escape_menu() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Escape));
        click(&mut game, Action::Options);
        assert_eq!(game.screen, Screen::Options);
        assert!(game.in_battle && game.is_paused());
        assert!(
            !game.sliders().is_empty(),
            "the same options as the separate screen"
        );

        click(&mut game, Action::Tab(Tab::Credits));
        assert_eq!(game.interlude_movie(), Some("Credits"));
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::Options);

        let s = slider(&game, SliderId::ScrollRate);
        drag(&mut game, SliderId::ScrollRate, s.x_of(9));
        assert_eq!(game.settings.scroll_rate, 9);

        click(&mut game, Action::Back);
        assert_eq!(game.screen, Screen::EscapeMenu);
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::InGame);
    }

    #[test]
    fn exit_game_leaves_for_the_main_menu_and_options_go_back_there_again() {
        let mut game = in_battle();
        leave_battle(&mut game);
        assert!(!game.in_battle && !game.is_paused());
        click(&mut game, Action::Options);
        click(&mut game, Action::Back);
        assert_eq!(game.screen, Screen::MainMenu);
    }

    #[test]
    fn a_new_battle_is_not_paused_and_starts_its_clock_again() {
        let mut game = in_battle();
        game.update(3.0);
        game.handle(Event::KeyDown(Key::Pause));
        leave_battle(&mut game);
        assert!(!game.key_paused);
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        game.update(LOADING_SECONDS);
        assert!(!game.is_paused());
        assert_eq!(game.battle_time(), 0.0);
    }

    #[test]
    fn tab_toggles_the_diplomacy_window_on_the_battlefield_only() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Tab));
        assert!(game.stats_open);
        assert!(!game.is_paused(), "the game keeps running behind it");
        game.handle(Event::KeyDown(Key::Tab));
        assert!(!game.stats_open);

        game.handle(Event::KeyDown(Key::Tab));
        game.handle(Event::KeyDown(Key::Escape));
        assert!(!game.stats_open, "esc closes it first");
        assert_eq!(game.screen, Screen::InGame);

        game.handle(Event::KeyDown(Key::Escape));
        game.handle(Event::KeyDown(Key::Tab));
        assert!(!game.stats_open, "not from the menu");

        let mut game = in_setup();
        game.handle(Event::KeyDown(Key::Tab));
        assert!(!game.stats_open);
    }

    #[test]
    fn diplomacy_lists_the_player_and_each_opponent_of_a_skirmish() {
        let mut game = in_setup();
        let ai = slider(&game, SliderId::AiPlayers);
        drag(&mut game, SliderId::AiPlayers, ai.x_of(2));
        click_widget(&mut game, Action::CycleAlly(0));
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        let rows = game.stats_rows();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].name, "Commander");
        assert_eq!(rows[0].allies, [Ally::Tleilaxu, Ally::None]);
        assert_eq!(rows[0].color, game.skirmish.color);
        assert_eq!(rows[1].name, "AI 1 (Competent)");
        assert_eq!(rows[2].color, game.skirmish.opponents[1].color);
    }

    #[test]
    fn diplomacy_outside_a_skirmish_lists_the_player_and_one_enemy() {
        let mut game = in_faction_select();
        pick(&mut game, Faction::Ordos);
        click(&mut game, Action::ConfirmFaction);
        game.update(OPENING_WAIT_SECONDS + 0.05);
        game.update(LOADING_SECONDS);
        let rows = game.stats_rows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].faction, Some(Faction::Ordos));
        assert_eq!(rows[0].color, TeamColor::Cyan);
        assert_ne!(rows[1].color, rows[0].color);
    }

    #[test]
    fn diplomacy_lists_the_sides_a_script_makes_in_the_colours_it_paints_them() {
        use mission::Battle;
        use units::Stance::{Enemy, Friend};
        let mut game = in_faction_select();
        pick(&mut game, Faction::Atreides);
        click(&mut game, Action::ConfirmFaction);
        game.update(OPENING_WAIT_SECONDS + 0.05);
        let sides: [i32; 5] = std::array::from_fn(|_| game.new_side());
        let [green, violet, ally, neutral, absent] = sides;
        for (side, color) in [(mission::SOMEONE_SIDE, 4), (green, 4), (violet, 5)] {
            game.set_color(side, color);
        }
        for side in [green, violet, absent] {
            game.relate(side, 0, Enemy);
        }
        game.relate(0, ally, Friend);
        let like = game.units[0];
        // Nothing left of the battle's own script's sides.
        game.units.clear();
        for side in [green, violet, ally, neutral] {
            let (owner, color) = game.side_owner(side).unwrap();
            let id = game.next_unit_id;
            game.next_unit_id += 1;
            let mut unit = like;
            (unit.id, unit.owner, unit.color) = (id, owner, color);
            (unit.role, unit.alive) = (Role::AtInfantry, true);
            game.units.push(unit);
        }
        game.money[1] = 5000;
        game.pay(green, 2000);
        game.reported_defeated[1] = true;
        let listed = |game: &Game| -> Vec<(String, TeamColor, i32, bool)> {
            let rows = game.diplomacy_rows().into_iter().skip(1);
            rows.map(|(row, defeated)| (row.name, row.color, row.money, defeated))
                .collect()
        };
        let row = |name: &str, color, money, defeated| (name.to_string(), color, money, defeated);
        let others = [
            row("Enemy", TeamColor::Violet, 0, false),
            row("Ally", TeamColor::Yellow, 0, false),
        ];
        let greens = row("Enemy", TeamColor::Green, 7000, false);
        assert_eq!(listed(&game), [&[greens], &others[..]].concat());

        let (owner, _) = game.side_owner(green).unwrap();
        game.units.retain(|u| u.owner != owner);
        let beaten = row("Enemy", TeamColor::Green, 5000, true);
        assert_eq!(listed(&game), [&[beaten], &others[..]].concat());
    }

    #[test]
    fn in_the_campaign_each_house_fights_in_its_own_colour() {
        let mut game = in_faction_select();
        pick(&mut game, Faction::Atreides);
        click(&mut game, Action::ConfirmFaction);
        game.update(OPENING_WAIT_SECONDS + 0.05);
        assert_eq!(game.battle_kind, BattleKind::Campaign);
        let rows = game.stats_rows();
        assert_eq!(rows[0].color, TeamColor::Blue);
        assert_eq!(rows[1].color, house_color(game.faction_of(1)));
        let side = TeamColor::Yellow;
        let of = |role, house| game.colour_of((role, house), side);
        assert_eq!(of(Role::HkAssault, Faction::Harkonnen), TeamColor::Red);
        assert_eq!(of(Role::OrKobra, Faction::Ordos), TeamColor::Cyan);
        let (niap, house) = Role::named("GUNIAP").unwrap();
        assert!(matches!(niap, Role::Extra(extra) if extra.house().is_none()));
        assert_eq!(of(niap, house), side, "a sub-house's in its side's");
    }

    #[test]
    fn a_red_player_faces_an_enemy_of_another_color() {
        let mut game = in_faction_select();
        pick(&mut game, Faction::Harkonnen);
        click(&mut game, Action::ConfirmFaction);
        game.update(OPENING_WAIT_SECONDS + 0.05);
        let rows = game.stats_rows();
        assert_eq!(rows[0].color, TeamColor::Red);
        assert_ne!(rows[1].color, TeamColor::Red);
    }

    /// Kills every unit of the given owners and lets the game notice.
    /// Wipes these owners out, the soldiers their buildings let out as they go too.
    fn kill_owners(game: &mut Game, owners: &[usize]) {
        for _ in 0..2 {
            for unit in game.units.iter_mut().filter(|u| owners.contains(&u.owner)) {
                unit.alive = false;
            }
            game.update(0.01);
        }
    }

    fn all_enemies(game: &Game) -> Vec<usize> {
        (1..game.teams.len())
            .filter(|&o| units::are_enemies(&game.teams, 0, o))
            .collect()
    }

    fn win(game: &mut Game) {
        let enemies = all_enemies(game);
        kill_owners(game, &enemies);
        if game.script_decides() {
            assert_eq!(game.outcome, None, "its script's to say");
            mission::Battle::win(game);
        }
        assert_eq!(game.outcome, Some(Outcome::Victory));
    }

    fn tutorial_battle() -> Game {
        let mut game = in_menu();
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        game.update(LOADING_SECONDS);
        assert_eq!(game.screen, Screen::InGame);
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game
    }

    fn campaign_battle() -> Game {
        let mut game = in_faction_select();
        pick(&mut game, Faction::Atreides);
        click(&mut game, Action::ConfirmFaction);
        game.update(OPENING_WAIT_SECONDS + 0.05);
        game.update(LOADING_SECONDS);
        assert_eq!(game.screen, Screen::InGame);
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game
    }

    #[test]
    fn every_kind_of_battle_starts_undecided_with_enemies_to_beat() {
        for mut game in [in_battle(), tutorial_battle(), campaign_battle()] {
            game.update(1.0);
            assert_eq!(game.outcome, None);
            assert!(!all_enemies(&game).is_empty());
        }
    }

    #[test]
    fn killing_every_enemy_wins_and_losing_everything_loses() {
        let mut game = in_battle();
        let enemies = all_enemies(&game);
        kill_owners(&mut game, &enemies[1..]);
        assert_eq!(game.outcome, None, "one is still left");
        win(&mut game);

        let mut game = in_battle();
        kill_owners(&mut game, &[0]);
        assert_eq!(game.outcome, Some(Outcome::Defeat));
    }

    #[test]
    fn a_sardaukar_steps_out_of_his_crate_for_whoever_opens_it() {
        let mut game = in_battle();
        let finder = game
            .units
            .iter()
            .find(|u| u.owner == 0 && u.kind == UnitKind::Vehicle)
            .copied()
            .unwrap();
        let kind = units::CrateKind::named("SardaukarCrate").unwrap();
        game.crates.push(units::Crate {
            x: finder.x,
            z: finder.z,
            kind,
            gift: kind.gift(),
            left: f32::INFINITY,
        });
        let sardaukar = |game: &Game| {
            game.units
                .iter()
                .filter(|u| u.owner == 0 && u.role == Role::ImSardaukar)
                .count()
        };
        let before = sardaukar(&game);
        game.update(0.1);
        assert!(game.crates.is_empty());
        assert_eq!(sardaukar(&game), before + 1);
    }

    #[test]
    fn each_side_a_script_makes_is_an_owner_of_its_own_standing_one_way_towards_each_other() {
        use mission::Battle;
        use units::Stance::{Enemy, Friend, Neutral};
        let mut game = in_battle();
        let first = game.teams.len();
        let (a, b) = (game.new_side(), game.new_side());
        let owner = |game: &Game, side: i32| game.side_owner(side).map(|(owner, _)| owner);
        assert_eq!(owner(&game, 0), Some(0));
        assert_eq!(
            owner(&game, mission::SOMEONE_SIDE),
            Some(1),
            "the opposing house"
        );
        assert_eq!(owner(&game, mission::NEUTRAL_SIDE), Some(units::NEUTRAL));
        let (of_a, of_b) = (first, first + 1);
        assert_eq!((owner(&game, a), owner(&game, b)), (Some(of_a), Some(of_b)));
        assert_eq!(owner(&game, b + 1), None, "not made");
        assert_eq!(game.side_owner(a).unwrap().1, TeamColor::Yellow);
        let stance = |game: &Game, x: usize, y: usize| game.teams.stance(x, y);
        assert_eq!(stance(&game, of_a, 0), Neutral, "nothing to anyone yet");
        assert_eq!(stance(&game, 0, of_a), Neutral);
        assert_eq!(stance(&game, 0, 1), Enemy, "the house the player fights");
        game.relate(0, a, Enemy);
        game.relate(b, 0, Friend);
        assert_eq!(stance(&game, 0, of_a), Enemy);
        assert_eq!(stance(&game, of_a, 0), Neutral, "one way");
        assert_eq!(stance(&game, of_b, 0), Friend);
        assert_eq!(stance(&game, 0, of_b), Neutral);
        game.pay(a, 2000);
        assert_eq!(
            (game.cash(a), game.cash(b)),
            (2000, 0),
            "each side its own money"
        );
    }

    #[test]
    fn a_scripts_pip_calls_open_a_view_of_their_own_that_closes_a_while_after_its_release() {
        use mission::{Battle, Lens, Shot};
        let mut game = in_battle();
        let main = game.camera;
        game.camera(Lens::Pip, Shot::LookAt((1000.0, 1200.0)));
        let pip = game.pip.expect("opened");
        assert_eq!((pip.camera.x, pip.camera.z), (1000.0, 1200.0));
        assert_eq!(game.camera, main, "the player's camera left alone");
        assert_eq!(game.take_ui_sounds(), [PIP_OPENS]);
        game.camera(Lens::Pip, Shot::LookAt((900.0, 900.0)));
        assert!(game.take_ui_sounds().is_empty(), "opened once");
        game.release_pip();
        game.update(PIP_CLOSING_SECONDS * 0.9);
        assert!(game.pip.is_some(), "stays a little");
        game.update(PIP_CLOSING_SECONDS * 0.2);
        assert!(game.pip.is_none());
        assert_eq!(game.take_ui_sounds(), [PIP_CLOSES]);
        assert!(!game.camera_is(Lens::Pip, mission::Doing::Panning));
    }

    /// Makes two sides of a script each the other's enemy.
    fn at_war(game: &mut Game, a: i32, b: i32) {
        use mission::Battle;
        game.relate(a, b, units::Stance::Enemy);
        game.relate(b, a, units::Stance::Enemy);
    }

    /// The first of an owner's units that are not buildings, put on a script's side, made
    /// first if the script has not.
    fn on_side(game: &mut Game, owner: usize, side: i32) -> usize {
        use mission::Battle;
        let index = game
            .units
            .iter()
            .position(|u| u.alive && u.owner == owner && !u.kind.is_building())
            .unwrap();
        while game.script_sides < side {
            game.new_side();
        }
        let (owner, color) = game.side_owner(side).unwrap();
        let unit = &mut game.units[index];
        (unit.owner, unit.color) = (owner, color);
        game.script_side_of.push((unit.id, side));
        index
    }

    #[test]
    fn a_scripts_side_is_sent_arrives_and_hunts_the_player_for_as_long_as_it_is_told() {
        use mission::Battle;
        let mut game = in_battle();
        let enemy = on_side(&mut game, 1, 2);
        at_war(&mut game, 2, 0);
        let (x, z) = (game.units[enemy].x, game.units[enemy].z);
        let to = (x + 10.0 * battlefield::CELL_SIDE, z);
        game.send(2, to);
        let going = game.units[enemy].destination;
        assert!((going.0 - to.0).hypot(going.1 - to.1) < 3.0 * battlefield::CELL_SIDE);
        assert!(!game.arrived(2), "on its way");
        (game.units[enemy].x, game.units[enemy].z) = going;
        assert!(game.arrived(2));
        assert!(!game.arrived(3), "a side with no units has not");

        game.hunt(2);
        let prey = |game: &Game| match game.units[enemy].target {
            Some(units::Target::Unit(id)) => {
                game.units.iter().find(|u| u.id == id).map(|u| u.owner)
            }
            _ => None,
        };
        assert_eq!(prey(&game), Some(0));
        game.units[enemy].target = None;
        game.script = Some(Script::new(&[]));
        game.run_script(1.0 / SCRIPT_UPDATES_PER_SECOND);
        assert_eq!(prey(&game), Some(0), "still hunting once its prey is gone");
    }

    #[test]
    fn a_side_the_player_fights_is_fired_on_by_the_players_while_it_fires_on_none() {
        use mission::Battle;
        let mut game = in_battle();
        let theirs = on_side(&mut game, 1, 2);
        game.relate(0, 2, units::Stance::Enemy);
        let ours = game
            .units
            .iter()
            .position(|u| u.owner == 0 && !u.kind.is_building() && u.weapon.is_armed())
            .unwrap();
        let (a, b) = (game.units[ours], game.units[theirs]);
        assert!(a.can_attack(&b, &game.teams));
        assert!(
            !b.can_attack(&a, &game.teams),
            "it counts the player nothing yet"
        );
        game.relate(2, 0, units::Stance::Enemy);
        assert!(b.can_attack(&a, &game.teams));
    }

    #[test]
    fn a_side_made_a_headless_chicken_runs_about_where_it_stands_till_told_otherwise() {
        use mission::Battle;
        let mut game = in_battle();
        game.script = Some(Script::new(&[]));
        let side = game.new_side();
        let (width, depth) = battlefield::terrain(game.battle_map).extent();
        let at = (width / 2.0, depth / 2.0);
        let brought: Vec<u32> = (0..3).filter_map(|_| game.bring(side, 2, at)).collect();
        assert_eq!(brought.len(), 3);
        game.ai_control(side);
        game.run_about(side);
        let (_, held) = game.script_chickens[0];
        for id in &brought {
            let unit = game.units.iter().find(|u| u.id == *id).unwrap();
            let (x, z) = unit.destination;
            let off = (x - held.0).abs().max((z - held.1).abs());
            assert!(
                off <= 18.0 * battlefield::CELL_SIDE,
                "{off} off the point it keeps to"
            );
        }
        let running = |game: &Game| {
            let units = game.units.iter().filter(|u| brought.contains(&u.id));
            units.filter(|u| u.is_moving()).count()
        };
        assert!(running(&game) >= 2, "off to spots of their own");
        assert_eq!(
            game.on_script_orders().len(),
            3,
            "the computer does not gather them"
        );
        game.hunt(side);
        assert!(
            game.script_chickens.is_empty(),
            "a new order is kept to instead"
        );
    }

    #[test]
    fn a_shuffling_side_steps_up_to_two_squares_about_till_told_otherwise() {
        use mission::Battle;
        let mut game = in_battle();
        game.script = Some(Script::new(&[]));
        let side = game.new_side();
        let (width, depth) = battlefield::terrain(game.battle_map).extent();
        let at = (width / 2.0, depth / 2.0);
        let brought: Vec<u32> = (0..3).filter_map(|_| game.bring(side, 6, at)).collect();
        assert_eq!(brought.len(), 3);
        for unit in game.units.iter_mut().filter(|u| brought.contains(&u.id)) {
            unit.destination = (unit.x, unit.z);
        }
        let stood: Vec<(f32, f32)> = brought
            .iter()
            .map(|id| game.place_of(Some(*id)).unwrap())
            .collect();
        game.ai_control(side);
        game.shuffle(side);
        game.run_script(1.0);
        assert_eq!(game.script_shufflers.len(), 1);
        for (id, (x, z)) in brought.iter().zip(stood) {
            let unit = game.units.iter().find(|u| u.id == *id).unwrap();
            let off = (unit.destination.0 - x)
                .abs()
                .max((unit.destination.1 - z).abs());
            assert!(
                off <= 3.0 * battlefield::CELL_SIDE,
                "{off} off where it stood"
            );
        }
        game.hunt(side);
        assert!(game.script_shufflers.is_empty(), "a new order is kept to");
    }

    #[test]
    fn a_side_sent_into_a_building_goes_up_to_it_and_is_gone() {
        use mission::Battle;
        let mut game = in_battle();
        game.script = Some(Script::new(&[]));
        let side = game.new_side();
        let (x, z) = game.home;
        let building = game.place(side, 3, (x + 400.0, z + 400.0), 0);
        let soldier = game.bring(side, 6, (x + 700.0, z + 400.0));
        assert!(building.is_some() && soldier.is_some());
        game.enter_building(side, building);
        assert_eq!(game.left(side), 1, "on its way");
        for _ in 0..600 {
            game.update(0.04);
            if game.left(side) == 0 {
                break;
            }
        }
        assert_eq!(game.left(side), 0, "gone inside");
        assert_eq!(game.buildings_left(side), 1, "the building stands");
    }

    #[test]
    fn a_side_that_turns_on_what_it_meets_guards_where_it_goes_and_one_that_keeps_going_does_not() {
        use mission::Battle;
        let mut game = in_battle();
        game.script = Some(Script::new(&[]));
        let side = game.new_side();
        let (x, z) = game.home;
        let apc = game.bring(side, 5, (x + 700.0, z + 400.0)).unwrap();
        game.send(side, (x + 900.0, z + 900.0));
        let guard = |game: &Game| game.units.iter().find(|u| u.id == apc).unwrap().guard;
        let heading = game.units.iter().find(|u| u.id == apc).unwrap().destination;
        game.encounter(side, true);
        assert_eq!(guard(&game), Some(heading));
        game.encounter(side, false);
        assert_eq!(guard(&game), None);
        game.encounter(side, true);
        game.stop(side);
        assert_eq!(guard(&game), None, "it goes with the order it had");
    }

    #[test]
    fn the_enemy_side_takes_on_the_personality_asked_for_and_calls_its_army_home() {
        use mission::Battle;
        let mut game = in_battle();
        game.script = Some(Script::new(&[]));
        let plan = |game: &Game| game.strategies[0].clone();
        game.behave(mission::SOMEONE_SIDE, mission::Behaviour::Aggressive);
        assert_eq!(
            plan(&game).wave_size,
            Strategy::new(1, OpponentKind::Attacker).wave_size
        );
        game.behave(mission::SOMEONE_SIDE, mission::Behaviour::Defensive);
        assert_eq!(
            plan(&game).wave_size,
            Strategy::new(1, OpponentKind::Defensive).wave_size
        );
        game.strategies[0].attackers.push(7);
        game.behave(mission::SOMEONE_SIDE, mission::Behaviour::Retreat);
        assert!(plan(&game).attackers.is_empty(), "all called home");
        let side = game.new_side();
        game.behave(side, mission::Behaviour::Aggressive);
        assert_eq!(
            plan(&game).wave_size,
            Strategy::new(1, OpponentKind::Defensive).wave_size,
            "a side the script made has no personality"
        );
    }

    #[test]
    fn a_scripts_frigate_comes_down_where_told_and_lets_out_what_it_brings_for_the_side() {
        use mission::Battle;
        let mut game = in_battle();
        game.script = Some(Script::new(&[]));
        let side = game.new_side();
        let (x, z) = game.home;
        let at = (x + 600.0, z + 600.0);
        game.frigate_delivery(side, at, vec![6, 6, 5, 9999]);
        assert_eq!(game.frigates().count(), 1);
        let mut delivered = 0;
        for _ in 0..3000 {
            game.update(0.04);
            delivered += game.script_delivered.len();
            if game.frigates().count() == 0 {
                break;
            }
        }
        assert_eq!(game.frigates().count(), 0, "gone again");
        assert_eq!(game.left(side), 3, "what the rules have of it");
        let near = game.units.iter().filter(|u| {
            u.alive && game.is_of_side(u, side) && (u.x - at.0).hypot(u.z - at.1) < 300.0
        });
        assert_eq!(near.count(), 3, "let out where it came down");
        assert!(delivered > 0, "the script hears of it");
    }

    #[test]
    fn a_hunting_side_passes_over_what_the_computer_makes_no_threat_of_till_the_script_does() {
        use mission::Battle;
        let mut game = in_battle();
        let hunter = on_side(&mut game, 1, 2);
        at_war(&mut game, 2, 0);
        let hunter = game.units[hunter].id;
        let (x, z) = (game.units[0].x, game.units[0].z);
        game.units.retain(|u| u.owner != 0);
        let mcv = game.bring(0, 2, (x, z)).unwrap();
        let target = |game: &Game| game.units.iter().find(|u| u.id == hunter).unwrap().target;
        game.set_threat(2, 0);
        game.hunt(2);
        assert_eq!(target(&game), None, "no threat, not hunted");
        game.set_threat(2, 5);
        game.go_hunting(2, 0);
        assert_eq!(target(&game), Some(units::Target::Unit(mcv)));
    }

    #[test]
    fn a_script_asks_of_a_things_health_and_whether_a_side_has_reached_it() {
        use mission::Battle;
        let mut game = in_battle();
        let enemy = on_side(&mut game, 1, 2);
        let thing = Some(game.units[enemy].id);
        game.units[enemy].health = 100.0;
        let most = game.units[enemy].max_health();
        assert_eq!(game.health(thing), Some((100.0, most)));
        let ours = game
            .units
            .iter()
            .position(|u| u.owner == 0 && !u.kind.is_building());
        let ours = ours.unwrap();
        let (x, z) = (game.units[enemy].x, game.units[enemy].z);
        (game.units[ours].x, game.units[ours].z) = (x + 20.0 * battlefield::CELL_SIDE, z);
        assert!(!game.reached(thing, 0));
        let beside = game.units[ours].radius() + 2.0 * battlefield::CELL_SIDE;
        (game.units[ours].x, game.units[ours].z) = (x + beside, z);
        assert!(game.reached(thing, 0));
        assert!(!game.has_lost(2));
        game.set_health(thing, 0);
        assert!(
            game.destroyed(thing),
            "none left is gone, as a beacon put out"
        );
        assert!(game.has_lost(2));
        game.remove(thing);
        assert!(
            game.units.iter().all(|u| Some(u.id) != thing),
            "off the map"
        );
    }

    #[test]
    fn a_refinery_a_script_puts_down_brings_no_harvester_and_a_yard_it_brings_stands_dug_in() {
        use mission::Battle;
        let mut game = in_battle();
        let side = game.new_side();
        at_war(&mut game, side, 0);
        let (x, z) = game.home;
        let refinery = game.place(side, 3, (x + 400.0, z + 400.0), 0);
        let yard = game.bring(side, 4, (x - 400.0, z + 400.0));
        assert!(refinery.is_some() && yard.is_some());
        assert!(game.refineries_served.contains(&refinery.unwrap()));
        let yard = game.units.iter().find(|u| Some(u.id) == yard).unwrap();
        assert!(yard.deployed && yard.kind.is_building());
        assert_eq!(game.buildings_left(side), 2);
    }

    #[test]
    fn a_frozen_game_stands_still_while_its_script_runs_on() {
        use mission::Battle;
        let mut game = in_battle();
        game.set_screen(Screen::InGame);
        let side = game.new_side();
        let (x, z) = game.home;
        let thing = game.bring(side, 2, (x + 500.0, z + 500.0));
        game.send(side, (x + 1500.0, z + 500.0));
        game.script = Some(Script::new(&[]));
        let at = |game: &Game| game.place_of(thing).unwrap();
        let start = at(&game);
        game.freeze(true);
        let updates = game.script_updates;
        for _ in 0..30 {
            game.update(0.1);
        }
        assert_eq!(at(&game), start, "it stands still");
        assert!(game.script_updates > updates, "the script runs on");
        game.freeze(false);
        for _ in 0..30 {
            game.update(0.1);
        }
        assert_ne!(at(&game), start, "and moves again");
    }

    #[test]
    fn a_building_a_script_sells_pays_its_owner_half_and_a_unit_cannot_be_sold() {
        use mission::Battle;
        let mut game = in_battle();
        let building = game
            .units
            .iter()
            .find(|u| u.owner == 0 && u.kind.is_building())
            .copied()
            .unwrap();
        let unit = game
            .units
            .iter()
            .find(|u| u.owner == 0 && !u.kind.is_building())
            .map(|u| u.id);
        let money = game.money[0];
        Battle::sell(&mut game, Some(building.id));
        assert!(!game.units.iter().any(|u| u.id == building.id));
        assert_eq!(
            game.money[0],
            money + building.role.cost(building.house) / 2
        );
        Battle::sell(&mut game, unit);
        assert!(!game.destroyed(unit), "a unit stays");
    }

    #[test]
    fn two_things_are_near_within_half_their_sizes_and_five_squares() {
        use mission::Battle;
        let mut game = in_battle();
        let side = game.new_side();
        let (x, z) = game.home;
        let a = game.bring(side, 2, (x + 900.0, z + 900.0));
        let b = game.bring(side, 2, (x + 900.0, z + 900.0));
        let more = 5.0 * battlefield::CELL_SIDE;
        assert!(game.near_each_other(a, b, more));
        let reach = {
            let radius = |id| {
                game.units
                    .iter()
                    .find(|u| Some(u.id) == id)
                    .unwrap()
                    .radius()
            };
            radius(a) + radius(b) + more
        };
        let at_a = game.place_of(a).unwrap();
        let unit = game.units.iter_mut().find(|u| Some(u.id) == b).unwrap();
        (unit.x, unit.z) = (at_a.0 + reach + 1.0, at_a.1);
        assert!(!game.near_each_other(a, b, more));
        assert!(!game.near_each_other(a, None, more));
    }

    #[test]
    fn a_side_sees_a_kind_of_anothers_in_sight_of_its_own() {
        use mission::Battle;
        let mut game = in_battle();
        let side = game.new_side();
        let (x, z) = game.home;
        assert!(!game.sees_kind(2, 0), "none of the kind yet");
        let far = game.bring(side, 2, (x + 3000.0, z + 3000.0));
        assert!(!game.sees_kind(2, 0), "out of sight");
        let unit = game.units.iter_mut().find(|u| Some(u.id) == far).unwrap();
        (unit.x, unit.z) = (x, z);
        assert!(game.sees_kind(2, 0));
        assert!(!game.sees_kind(2, side), "its own are not counted");
    }

    #[test]
    fn a_thing_near_a_building_of_a_side_it_sees_is_near_its_base() {
        use mission::{Battle, Near};
        let mut game = in_battle();
        let side = game.new_side();
        let (x, z) = game.home;
        let within = 7.0 * battlefield::CELL_SIDE;
        let thing = game.bring(side, 2, (x + 4000.0, z + 4000.0));
        assert!(!game.near_base(Near::Thing(thing), 0, within), "far off");
        let building = game
            .units
            .iter()
            .find(|u| u.owner == 0 && u.kind.is_building())
            .copied()
            .unwrap();
        let unit = game.units.iter_mut().find(|u| Some(u.id) == thing).unwrap();
        (unit.x, unit.z) = (building.x + building.radius() + 100.0, building.z);
        assert!(game.near_base(Near::Thing(thing), 0, within));
        assert!(game.near_base(Near::Side(side), 0, within));
        assert!(
            !game.near_base(Near::Side(side), side, within),
            "it has no base"
        );
    }

    #[test]
    fn a_worm_called_up_swallows_what_is_on_the_ground_round_it_and_nothing_farther() {
        use mission::Battle;
        let mut game = in_battle();
        let side = game.new_side();
        let (x, z) = game.home;
        let at = (x + 900.0, z + 900.0);
        let near = game.bring(side, 2, (at.0 + 100.0, at.1));
        let far = game.bring(side, 2, (at.0 + 400.0, at.1));
        game.worm_strike(at);
        let caught = |game: &Game, thing| {
            game.units
                .iter()
                .any(|u| Some(u.id) == thing && u.caught.is_some())
        };
        assert!(
            caught(&game, near),
            "within half the big worm's twelve squares"
        );
        assert!(!caught(&game, far));
        let terrain = battlefield::terrain(game.battle_map);
        game.worms.advance(&mut game.units, terrain, 4.1);
        game.settle_casualties();
        let alive = |game: &Game, thing| game.units.iter().any(|u| Some(u.id) == thing && u.alive);
        assert!(
            !alive(&game, near),
            "swallowed once the worm's mouth closes"
        );
        assert!(alive(&game, far));
    }

    #[test]
    fn a_side_the_script_sends_somewhere_goes_there_and_not_where_its_owner_rallies() {
        use mission::Battle;
        let mut game = in_battle();
        game.script = Some(Script::new(&[]));
        let side = game.new_side();
        at_war(&mut game, side, 0);
        let (x, z) = game.home;
        let sent = game.place(side, 2, (x + 1500.0, z + 1500.0), 0);
        let to = (x + 2500.0, z + 1500.0);
        game.ai_control(side);
        game.send(side, to);
        assert!(game.ai_runs(game.side_owner(side).unwrap().0));
        assert_eq!(game.on_script_orders(), [sent.unwrap()]);
    }

    #[test]
    fn what_a_script_puts_down_waits_for_its_orders_till_its_side_is_given_to_the_computer() {
        use mission::Battle;
        let mut game = in_battle();
        game.script = Some(Script::new(&[]));
        let (waiting, run) = (game.new_side(), game.new_side());
        for side in [waiting, run] {
            at_war(&mut game, side, 0);
        }
        let (x, z) = game.home;
        let idle = game.place(waiting, 2, (x + 1500.0, z + 1500.0), 0).unwrap();
        let ruled = game.place(run, 2, (x + 1500.0, z + 1800.0), 0).unwrap();
        game.ai_control(run);
        let owner = |side| game.side_owner(side).unwrap().0;
        assert!(
            game.ai_runs(owner(run)),
            "the computer runs the side given it"
        );
        assert!(!game.ai_runs(owner(waiting)), "but not the other");
        assert_eq!(game.on_script_orders(), [idle]);
        assert!(!game.on_script_orders().contains(&ruled));
    }

    #[test]
    fn what_a_script_gives_the_enemy_joins_its_army_while_its_computer_runs() {
        use mission::Battle;
        let mut game = in_battle();
        let enemy = mission::SOMEONE_SIDE;
        let (x, z) = game.home;
        let given = game.place(enemy, 2, (x + 1500.0, z + 1500.0), 0).unwrap();
        let owner = game.side_owner(enemy).unwrap().0;
        game.script = Some(Script::new(&[]));
        assert!(!game.ai_runs(owner));
        assert_eq!(
            game.on_script_orders(),
            [given],
            "waits while nobody runs it"
        );
        game.script = None;
        assert!(game.ai_runs(owner));
        assert!(game.on_script_orders().is_empty(), "joins the army");
    }

    #[test]
    fn a_team_a_script_sends_keeps_abreast_and_is_let_go_once_there() {
        use mission::Battle;
        let mut game = in_battle();
        game.script = Some(Script::new(&[]));
        let side = game.new_side();
        at_war(&mut game, side, 0);
        let (x, z) = game.home;
        let near = game.place(side, 2, (x + 1500.0, z + 1500.0), 0).unwrap();
        let far = game.place(side, 2, (x + 1500.0, z + 1900.0), 0).unwrap();
        game.send(side, (x + 2500.0, z + 1500.0));
        let unit = |game: &Game, id| *game.units.iter().find(|u| u.id == id).unwrap();
        let left = |u: Unit| (u.destination.0 - u.x).hypot(u.destination.1 - u.z) / u.speed();
        assert!((left(unit(&game, near)) - left(unit(&game, far))).abs() < 0.01);
        // Held up on the way, the other waits for it.
        let held = game.units.iter().position(|u| u.id == far).unwrap();
        game.units[held].x -= 300.0;
        game.keep_teams_abreast();
        assert!((left(unit(&game, near)) - left(unit(&game, far))).abs() < 0.01);
        for _ in 0..2000 {
            game.update(0.05);
        }
        assert!(game.script_teams.is_empty(), "there, it is let be");
        assert!(!unit(&game, near).is_moving());
    }

    #[test]
    fn the_player_hears_of_wormsign_and_of_a_worm_eating_theirs_but_not_others() {
        let mut game = in_battle();
        game.hear_worms(vec![units::WormNews::Ate(1, (5.0, 6.0))]);
        assert!(game.speeches.is_empty() && game.radar_alert().is_none());
        game.hear_worms(vec![
            units::WormNews::Sign((1.0, 2.0)),
            units::WormNews::Ate(0, (3.0, 4.0)),
        ]);
        assert_eq!(game.speeches, [Speech::WormSign, Speech::WormAttack]);
        assert_eq!(game.radar_alert().map(|(at, _)| at), Some((3.0, 4.0)));
    }

    #[test]
    fn a_script_deploys_paints_and_tips_what_it_has() {
        use mission::Battle;
        let mut game = in_battle();
        let side = game.new_side();
        let (x, z) = game.home;
        let mcv = game.place(side, 2, (x + 900.0, z + 900.0), 0);
        let unit = |game: &Game| *game.units.iter().find(|u| Some(u.id) == mcv).unwrap();
        game.deploy(mcv);
        assert_eq!(
            unit(&game).deployment,
            units::Deployment::Idle,
            "not on sand"
        );
        let soldier = game.place(side, 2, (x + 1500.0, z + 900.0), 0);
        let of = |game: &Game| {
            game.units
                .iter()
                .position(|u| Some(u.id) == soldier)
                .unwrap()
        };
        let at = of(&game);
        game.units[at].role = Role::AtKindjal;
        game.deploy(soldier);
        assert!(game.units[of(&game)].deployed, "Kindjal infantry dig in");
        game.set_color(side, 6);
        assert_eq!(
            unit(&game).color,
            TeamColor::Yellow,
            "the skirmish's seventh colour"
        );
        let later = game.bring(side, 2, (x + 1200.0, z + 900.0));
        let later = game.units.iter().find(|u| Some(u.id) == later).unwrap();
        assert_eq!(later.color, TeamColor::Yellow, "and what it gets later");
        game.set_color(side, 8);
        assert_eq!(unit(&game).color, TeamColor::Yellow, "no ninth colour");
        game.set_tip(mcv, 0);
        assert_eq!(game.script_tips, [(mcv.unwrap(), 0)]);
        assert_eq!(campaign::object_tip(0), Some("Assassin"));
    }

    #[test]
    fn a_scripted_side_is_run_by_the_computer_only_once_handed_over() {
        use mission::Battle;
        let mut game = in_battle();
        assert!(game.ai_runs(1), "without a script the opponents play");
        game.script = Some(Script::new(&[]));
        let side = game.new_side();
        at_war(&mut game, side, 0);
        let owner = game.side_owner(side).unwrap().0;
        assert!(!game.ai_runs(1) && !game.ai_runs(owner));
        game.ai_control(side);
        assert!(game.ai_runs(owner));
        assert!(!game.ai_runs(1), "nor the opposing house's side with it");
    }

    #[test]
    fn a_radar_the_script_gives_works_without_an_outpost() {
        use mission::Battle;
        let mut game = in_battle();
        game.units
            .retain(|u| u.owner != 0 || u.role != Role::Outpost);
        assert!(!game.has_outpost());
        game.radar_on();
        assert!(game.has_outpost());
        game.raise_radar_alert((100.0, 200.0));
        assert_eq!(game.radar_alert().map(|(at, _)| at), Some((100.0, 200.0)));
    }

    #[test]
    fn a_side_told_to_stop_gives_up_where_it_was_sent_and_its_hunt() {
        use mission::Battle;
        let mut game = in_battle();
        game.set_screen(Screen::InGame);
        let side = game.new_side();
        let (x, z) = game.home;
        let thing = game.bring(side, 2, (x + 500.0, z + 500.0));
        game.hunt(side);
        game.send(side, (x + 2500.0, z + 500.0));
        game.update(0.1);
        let unit = |game: &Game| *game.units.iter().find(|u| Some(u.id) == thing).unwrap();
        assert!(unit(&game).is_moving());
        game.stop(side);
        assert!(!unit(&game).is_moving());
        assert!(
            game.script_hunting
                .iter()
                .all(|&(hunting, _)| hunting != side)
        );
    }

    #[test]
    fn a_side_told_to_attack_a_thing_goes_after_it() {
        use mission::Battle;
        let mut game = in_battle();
        let side = game.new_side();
        at_war(&mut game, side, 0);
        let (x, z) = game.home;
        let thing = game.bring(side, 2, (x + 500.0, z + 500.0));
        let unit = game.units.iter_mut().find(|u| Some(u.id) == thing).unwrap();
        units::turn_into(unit, Role::HkAssault);
        let target = game
            .units
            .iter()
            .find(|u| u.owner == 0 && u.kind.is_building())
            .map(|u| u.id)
            .unwrap();
        game.attack(side, Some(target));
        let unit = game.units.iter().find(|u| Some(u.id) == thing).unwrap();
        assert_eq!(unit.target, Some(units::Target::Unit(target)));
    }

    #[test]
    fn a_side_told_to_leave_a_map_without_entrances_stays_and_is_not_done() {
        use mission::Battle;
        let mut game = in_battle();
        game.set_screen(Screen::InGame);
        let side = game.new_side();
        assert!(battlefield::terrain(game.battle_map).entrances().is_empty());
        let thing = game.bring(side, 2, game.home);
        game.exit_map(side);
        game.update(0.1);
        assert!(!game.destroyed(thing), "it stays");
        assert!(game.script_leaving.contains(&side));
        assert!(!game.has_lost(side));
    }

    #[test]
    fn a_side_told_to_guard_a_thing_stands_guard_near_it() {
        use mission::Battle;
        let mut game = in_battle();
        let side = game.new_side();
        let (x, z) = game.home;
        let guard = game.bring(side, 2, (x + 2000.0, z + 2000.0));
        let unit = game.units.iter_mut().find(|u| Some(u.id) == guard).unwrap();
        units::turn_into(unit, Role::HkAssault);
        let thing = game.bring(side, 2, (x + 500.0, z + 500.0));
        game.guard(side, thing);
        let unit = game.units.iter().find(|u| Some(u.id) == guard).unwrap();
        let (gx, gz) = unit.guard.expect("in guard mode");
        assert_eq!((gx, gz), unit.destination);
        assert!(
            (gx - (x + 500.0)).hypot(gz - (z + 500.0)) < 300.0,
            "near the thing"
        );
        let unarmed = game.units.iter().find(|u| Some(u.id) == thing).unwrap();
        assert_eq!(unarmed.guard, None, "what cannot fight does not guard");
    }

    #[test]
    fn a_side_told_to_be_aggressive_towards_another_hunts_that_ones_units() {
        use mission::Battle;
        let mut game = in_battle();
        let (hunter, quarry) = (game.new_side(), game.new_side());
        at_war(&mut game, hunter, 0);
        at_war(&mut game, quarry, hunter);
        let (x, z) = game.home;
        let (fx, fz) = (x + 3000.0, z + 3000.0);
        let hunting = game.bring(hunter, 2, (fx, fz));
        let unit = game
            .units
            .iter_mut()
            .find(|u| Some(u.id) == hunting)
            .unwrap();
        units::turn_into(unit, Role::HkAssault);
        let hunted = game.bring(quarry, 2, (fx + 300.0, fz));
        let player_near = game.bring(0, 2, (fx - 200.0, fz));
        game.hunt_towards(hunter, quarry);
        let unit = game.units.iter().find(|u| Some(u.id) == hunting).unwrap();
        assert_eq!(
            unit.target,
            Some(units::Target::Unit(hunted.unwrap())),
            "the quarry's, not the nearer player's {player_near:?}"
        );
    }

    #[test]
    fn a_side_of_the_players_friends_told_to_be_aggressive_goes_after_its_own_enemies() {
        use mission::Battle;
        let mut game = in_battle();
        let (fremen, foe) = (game.new_side(), game.new_side());
        game.relate(fremen, 0, units::Stance::Friend);
        game.relate(0, fremen, units::Stance::Friend);
        at_war(&mut game, fremen, foe);
        let (x, z) = game.home;
        let (fx, fz) = (x + 3000.0, z + 3000.0);
        let hunting = game.bring(fremen, 2, (fx, fz));
        let unit = game
            .units
            .iter_mut()
            .find(|u| Some(u.id) == hunting)
            .unwrap();
        units::turn_into(unit, Role::HkAssault);
        let hunted = game.bring(foe, 2, (fx + 600.0, fz));
        game.bring(0, 2, (fx - 200.0, fz));
        game.hunt(fremen);
        let unit = game.units.iter().find(|u| Some(u.id) == hunting).unwrap();
        assert_eq!(
            unit.target,
            Some(units::Target::Unit(hunted.unwrap())),
            "its enemy's, not its friend the player's"
        );
    }

    #[test]
    fn a_thing_detonated_is_gone_in_an_explosion() {
        use mission::Battle;
        let mut game = in_battle();
        let side = game.new_side();
        let (x, z) = game.home;
        let thing = game.bring(side, 2, (x + 500.0, z + 500.0));
        let blasts = game.combat.blasts.len();
        game.detonate(thing);
        assert!(game.destroyed(thing));
        assert!(game.combat.blasts.len() > blasts);
    }

    #[test]
    fn a_side_nuked_has_nothing_left_and_nuking_all_leaves_nothing_of_anyone() {
        use mission::Battle;
        let mut game = in_battle();
        let side = game.new_side();
        let (x, z) = game.home;
        for _ in 0..2 {
            game.bring(side, 2, (x + 500.0, z + 500.0));
        }
        assert_eq!(game.left(side), 2);
        let players = game.left(0);
        assert!(players > 0);
        game.nuke(Some(side));
        assert_eq!(game.left(side), 0);
        assert_eq!(game.left(0), players, "the player's are untouched");
        game.nuke(None);
        assert!(game.units.iter().all(|u| !u.alive));
    }

    #[test]
    fn a_side_the_script_hands_over_to_the_player_is_the_players() {
        use mission::Battle;
        let mut game = in_battle();
        let side = game.new_side();
        let (x, z) = game.home;
        // As the Atreides' Heighliner's Mongooses: nobody's until found.
        let brought: Vec<_> = (0..2)
            .filter_map(|_| game.bring(side, 2, (x + 500.0, z + 500.0)))
            .collect();
        let owners = |game: &Game| {
            brought
                .iter()
                .map(|&id| game.units.iter().find(|u| u.id == id).unwrap().owner)
                .collect::<Vec<_>>()
        };
        let theirs = game.side_owner(side).unwrap().0;
        assert_eq!(owners(&game), [theirs; 2]);
        // One of them alone, then all.
        game.change_side(Some(brought[0]), 0);
        assert_eq!(owners(&game), [0, theirs]);
        assert_eq!(game.left(side), 1);
        game.hand_over(side, 0);
        assert_eq!(owners(&game), [0, 0]);
        assert_eq!(game.left(side), 0);
        assert_eq!(
            game.left(0),
            game.units
                .iter()
                .filter(|u| u.alive && u.owner == 0 && !u.kind.is_building())
                .count() as i32
        );
    }

    #[test]
    fn buildings_a_script_brings_to_one_point_each_stand_on_their_own_squares_near_it() {
        use mission::Battle;
        let mut game = in_battle();
        let side = game.new_side();
        at_war(&mut game, side, 0);
        let (x, z) = game.home;
        let at = (x + 600.0, z + 600.0);
        let brought: Vec<_> = [3, 4, 3, 4]
            .into_iter()
            .filter_map(|kind| game.bring(side, kind, at))
            .collect();
        assert_eq!(brought.len(), 4);
        let plots: Vec<_> = brought
            .iter()
            .map(|&id| {
                game.units
                    .iter()
                    .find(|u| u.id == id)
                    .unwrap()
                    .plot()
                    .unwrap()
            })
            .collect();
        for (n, a) in plots.iter().enumerate() {
            for b in &plots[n + 1..] {
                assert!(
                    !a.cells().any(|cell| b.cells().any(|other| other == cell)),
                    "{a:?} {b:?}"
                );
            }
            let (cx, cz) = a.center();
            assert!((cx - at.0).hypot(cz - at.1) < 20.0 * battlefield::CELL_SIDE);
        }
    }

    #[test]
    fn the_winners_soldiers_stop_and_cheer() {
        let mut game = in_battle();
        win(&mut game);
        let soldiers = |owner: usize| {
            game.units
                .iter()
                .filter(move |u| u.alive && u.owner == owner && u.kind == UnitKind::Infantry)
        };
        assert!(soldiers(0).next().is_some());
        assert!(soldiers(0).all(|u| u.cheering && !u.is_moving()));

        let mut game = in_battle();
        kill_owners(&mut game, &[0]);
        let enemy = all_enemies(&game)[0];
        let theirs: Vec<_> = game
            .units
            .iter()
            .filter(|u| u.alive && u.owner == enemy && u.kind == UnitKind::Infantry)
            .collect();
        assert!(!theirs.is_empty());
        assert!(
            theirs.iter().all(|u| u.cheering),
            "on a defeat the enemy does"
        );
    }

    #[test]
    fn allies_need_not_be_beaten() {
        let mut game = in_battle();
        // Opponent 2 is on the player's side.
        game.teams.set(0, 2, units::Stance::Friend);
        game.teams.set(2, 0, units::Stance::Friend);
        let enemies = all_enemies(&game);
        assert!(!enemies.contains(&2));
        kill_owners(&mut game, &enemies);
        assert_eq!(game.outcome, Some(Outcome::Victory));
        assert!(
            game.units.iter().any(|u| u.owner == 2),
            "the ally is still there"
        );
    }

    /// Puts a building of this role up for the opponent, where one of its towers stands.
    fn opponents_building(game: &mut Game, role: Role) -> usize {
        let mut building = *game
            .units
            .iter()
            .find(|u| u.owner == 1 && u.kind.is_building())
            .unwrap();
        (building.role, building.kind, building.id) = (role, UnitKind::Building, game.next_unit_id);
        building.health = building.max_health();
        game.next_unit_id += 1;
        game.units.push(building);
        game.units.len() - 1
    }

    #[test]
    fn a_destroyed_building_falls_apart_and_lets_its_soldiers_out() {
        let mut game = in_battle();
        let refinery = opponents_building(&mut game, Role::Refinery);
        let (house, at) = (game.units[refinery].house, game.units[refinery].center());
        game.units[refinery].alive = false;
        let before = game.units.len();
        game.update(0.01);
        assert_eq!(game.combat.ruins.len(), 1, "it falls apart");
        assert_eq!(game.combat.ruins[0].unit.role, Role::Refinery);
        let out: Vec<&Unit> = game.units[before - 1..]
            .iter()
            .filter(|u| u.owner == 1 && Some(u.role) == Role::Refinery.survivor(house))
            .collect();
        assert_eq!(out.len(), 3, "its NumInfantryWhenGone");
        assert!(out.iter().all(|u| (u.x - at.0).hypot(u.z - at.2) < 300.0));
    }

    #[test]
    fn a_minor_houses_building_lets_out_its_own_soldiers() {
        for (building, soldier, count) in [
            ("TLTurret", Some("TLContaminator"), 1),
            ("TLFleshVat", Some("TLContaminator"), 2),
            ("IMBarracks", Some("IMSardaukar"), 2),
            ("FRCamp", Some("FRFremen"), 2),
            ("IXRefinery", Some("IXSlave"), 3),
            ("IXWindtrap", Some("IXSlave"), 1),
            ("GUMegaCannon", None, 0),
        ] {
            let role = |name| Role::named(name).unwrap().0;
            let mut game = in_battle();
            let at = opponents_building(&mut game, role(building));
            game.units[at].alive = false;
            let before: Vec<u32> = game.units.iter().map(|u| u.id).collect();
            game.update(0.01);
            let out: Vec<Role> = game
                .units
                .iter()
                .filter(|u| !before.contains(&u.id))
                .map(|u| u.role)
                .collect();
            assert_eq!(
                out,
                vec![soldier.map(role); count]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>(),
                "{building}"
            );
        }
    }

    #[test]
    fn what_a_beaten_side_has_left_standing_goes_up_with_it() {
        let mut game = in_battle();
        let windtrap = opponents_building(&mut game, Role::Windtrap);
        let id = game.units[windtrap].id;
        // All it has that counts, and the soldiers its towers let out as they go.
        for _ in 0..2 {
            for unit in game
                .units
                .iter_mut()
                .filter(|u| u.owner == 1 && u.role.counts_for_losing())
            {
                unit.alive = false;
            }
            game.update(0.01);
        }
        assert!(
            game.units.iter().any(|u| u.id == id),
            "standing till its side is beaten"
        );
        game.update(0.01);
        assert!(
            !game.units.iter().any(|u| u.id == id),
            "its windtrap goes too"
        );
        assert!(game.combat.ruins.iter().any(|r| r.unit.id == id));
        assert!(
            !game.units.iter().any(|u| u.owner == 1 && u.alive),
            "and no one comes out of what goes up with its side"
        );
    }

    #[test]
    fn statistics_count_kills_and_losses_by_kind_but_not_allies() {
        let mut game = in_battle();
        game.teams.set(0, 2, units::Stance::Friend);
        game.teams.set(2, 0, units::Stance::Friend);
        // Its soldiers, and those its buildings let out as they go.
        let enemy_infantry = game
            .units
            .iter()
            .filter(|u| u.owner == 1)
            .map(|u| match u.kind {
                UnitKind::Infantry => 1,
                _ if u.kind.is_building() => u.role.infantry_when_gone(u.house) as i32,
                _ => 0,
            })
            .sum::<i32>();
        let lost_infantry = game
            .units
            .iter()
            .filter(|u| u.owner == 0 && u.kind == UnitKind::Infantry)
            .count() as i32;
        kill_owners(&mut game, &[1, 2]);
        assert_eq!(game.killed.infantry, enemy_infantry, "allies do not count");
        assert_eq!(game.killed.vehicles, 0);

        let vehicles = game
            .units
            .iter()
            .filter(|u| u.owner == 0 && u.kind == UnitKind::Vehicle)
            .count() as i32;
        for unit in game
            .units
            .iter_mut()
            .filter(|u| u.owner == 0 && u.kind == UnitKind::Infantry)
        {
            unit.alive = false;
        }
        game.update(0.01);
        assert_eq!(
            game.lost,
            Casualties {
                infantry: lost_infantry,
                ..Casualties::default()
            }
        );
        assert!(vehicles > 0);
    }

    #[test]
    fn driving_over_every_enemy_really_wins_a_skirmish() {
        let mut game = in_setup();
        let ai = slider(&game, SliderId::AiPlayers);
        drag(&mut game, SliderId::AiPlayers, ai.x_of(1));
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        with_bases(&mut game);
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        // Towers and aircraft cannot be run over, so this enemy has none.
        game.units
            .retain(|u| u.owner != 1 || !(u.kind.is_building() || u.kind.flies()));
        let count = game
            .units
            .iter()
            .filter(|u| u.owner == 1 && u.kind == UnitKind::Infantry)
            .count() as i32;
        for _ in 0..4000 {
            let Some(target) = game.units.iter().find(|u| u.owner == 1) else {
                break;
            };
            let target = (target.x, target.z);
            let Some(vehicle) = game.units.iter().position(|u| u.heavy) else {
                break;
            };
            game.units[vehicle].destination = target;
            game.update(0.05);
            if game.outcome.is_some() {
                break;
            }
        }
        assert_eq!(game.outcome, Some(Outcome::Victory));
        assert_eq!(game.killed.infantry, count);
    }

    #[test]
    fn the_message_lasts_ten_seconds_then_shows_the_statistics() {
        let mut game = in_battle();
        win(&mut game);
        game.update(OUTCOME_SECONDS - 0.5);
        assert_eq!(game.screen, Screen::InGame, "still up");
        game.update(1.0);
        assert_eq!(game.screen, Screen::BattleStats);
        assert!(!game.in_battle);
    }

    #[test]
    fn escape_skips_the_message_and_never_opens_the_battlefield_menu() {
        let mut game = in_battle();
        win(&mut game);
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::BattleStats);

        let mut game = in_battle();
        kill_owners(&mut game, &[0]);
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::BattleStats, "after a defeat too");
    }

    #[test]
    fn during_the_message_you_can_navigate_but_not_use_the_build_menu() {
        let mut game = in_battle();
        win(&mut game);

        let tab = hud::build_tabs(W, H)[1];
        click_at(&mut game, tab.x + 1.0, tab.y + 1.0);
        assert_eq!(game.build_tab, BuildTab::Infantry, "tabs no longer work");
        let cell = hud::grid_cells(W, H)[0];
        game.handle(Event::MouseMove(cell.x + 1.0, cell.y + 1.0));
        assert_eq!(game.hovered(), None, "nor does the grid");

        let start = game.camera;
        game.handle(Event::MouseMove(W - 1.0, H / 2.0));
        game.update(0.2);
        assert_ne!(game.camera, start, "the camera still scrolls");
        game.handle(Event::Wheel(5.0));
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game.update(0.5);
        assert!(game.camera.zoom > 0.0, "and zooms");
    }

    #[test]
    fn the_pause_key_does_nothing_once_the_battle_is_over() {
        let mut game = in_battle();
        win(&mut game);
        game.handle(Event::KeyDown(Key::Pause));
        assert!(!game.key_paused);
    }

    #[test]
    fn statistics_lead_to_the_setup_screen_after_a_skirmish() {
        for leave in [Event::KeyDown(Key::Escape), Event::MouseUp] {
            let mut game = in_battle();
            win(&mut game);
            game.handle(Event::KeyDown(Key::Escape));
            assert_eq!(game.buttons()[0].action, Action::LeaveBattleStats);
            if leave == Event::MouseUp {
                click(&mut game, Action::LeaveBattleStats);
            } else {
                game.handle(leave);
            }
            assert_eq!(game.screen, Screen::SkirmishSetup);
        }
    }

    #[test]
    fn statistics_lead_to_the_tutorial_button_after_a_tutorial() {
        let mut game = tutorial_battle();
        win(&mut game);
        game.handle(Event::KeyDown(Key::Escape));
        click(&mut game, Action::LeaveBattleStats);
        assert_eq!(game.screen, Screen::SinglePlayerMenu);
        assert!(actions(&game).contains(&Action::Tutorial));
    }

    /// Wins the battle and goes past its statistics.
    fn win_and_leave(game: &mut Game) {
        win(game);
        game.handle(Event::KeyDown(Key::Escape));
        leave_stats(game);
    }

    /// Goes past the statistics and any movies that follow them.
    fn leave_stats(game: &mut Game) {
        click(game, Action::LeaveBattleStats);
        while let Screen::Interlude(_) = game.screen {
            game.handle(Event::KeyDown(Key::Escape));
        }
    }

    #[test]
    fn each_battle_is_told_apart_from_the_last_and_from_the_menus() {
        let mut game = in_battle();
        let first = game.battle();
        assert!(first.is_some());
        game.activate(Action::ExitGame);
        assert_eq!(game.battle(), None, "in the menus");
        let mut game = Game::new(1280.0, 800.0);
        assert!(game.play_mission("ORP3D30TL"));
        game.update(LOADING_SECONDS);
        let one = game.battle();
        assert!(game.play_mission("ORP3D30TL"));
        game.update(LOADING_SECONDS);
        assert!(game.battle().is_some());
        assert_ne!(game.battle(), one, "the same battle again is another");
    }

    #[test]
    fn a_territorys_battle_gives_the_player_an_mcv_and_units_whether_attacking_or_defending() {
        let mut game = Game::new(1280.0, 800.0);
        assert!(game.play_mission("ORP3D30TL"));
        let mcvs = |game: &Game, owner| {
            game.units
                .iter()
                .filter(|u| u.owner == owner && u.role == Role::Mcv)
                .count()
        };
        assert_eq!(mcvs(&game, 0), 1, "defending");
        let yards: Vec<&Unit> = game
            .units
            .iter()
            .filter(|u| u.owner == 1 && u.role == Role::Mcv)
            .collect();
        assert_eq!(yards.len(), 1);
        assert!(yards[0].deployed, "the enemy a construction yard");
        assert!(
            game.units
                .iter()
                .any(|u| u.owner == 0 && u.kind != UnitKind::Building && u.role != Role::Mcv)
        );
    }

    #[test]
    fn the_last_battles_give_the_player_an_mcv_and_units_the_computer_none() {
        let mut fought = 0;
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            for (mission, given) in [
                (Mission::Start, false),
                (Mission::Heighliner, false),
                (Mission::HomeDefence, false),
                (Mission::Homeworld(Faction::Atreides), true),
                (Mission::Homeworld(Faction::Harkonnen), true),
                (Mission::Homeworld(Faction::Ordos), true),
                (Mission::CivilWar(Side::Copec), true),
                (Mission::CivilWar(Side::Gunseng), true),
                (Mission::Final, true),
            ] {
                assert_eq!(!given_forces(mission).is_empty(), given, "{mission:?}");
                assert!(!given_forces(mission).contains(&1), "{mission:?}");
                if !given || campaign::battle_script(house, mission).is_none() {
                    continue;
                }
                let mut game = Game::new(1280.0, 800.0);
                game.campaign = Some(Campaign::new(house, 1));
                game.fight(mission);
                let mcvs = game
                    .units
                    .iter()
                    .filter(|u| u.owner == 0 && u.role == Role::Mcv && !u.deployed);
                assert_eq!(mcvs.count(), 1, "{house:?} {mission:?}");
                fought += 1;
            }
        }
        assert!(fought > 0, "a script of these to fight by");
    }

    #[test]
    fn past_the_territories_the_player_comes_in_at_the_maps_first_entrance() {
        let map = battlefield::Terrain::blank(64, 64)
            .with_entrance(6, (100.0, 0.0))
            .with_point(battlefield::DEFAULT_BASE, (1800.0, 200.0));
        let homeworld = Mission::Homeworld(Faction::Ordos);
        assert_eq!(player_start(&map, homeworld), Some((100.0, 0.0)));
        assert_eq!(player_start(&map, Mission::Heighliner), Some((100.0, 0.0)));
        assert_eq!(
            player_start(&map, Mission::Start),
            None,
            "where its script puts it"
        );
        let mut game = Game::new(1280.0, 800.0);
        assert!(game.play_mission("Ordos homeworld assault"));
        let terrain = battlefield::terrain(game.battle_map);
        assert_eq!(game.side_starts[0], player_start(terrain, homeworld));
    }

    #[test]
    fn a_territorys_sides_start_where_the_battle_places_them_and_the_script_sees_it() {
        let mut game = Game::new(1280.0, 800.0);
        assert!(game.play_mission("ORP3D30TL"));
        let (player, enemy) = ((900.0, 3000.0), (3000.0, 900.0));
        game.side_starts = [Some(player), Some(enemy), None];
        game.units.clear();
        let sides = [(0, Faction::Ordos), (1, Faction::Harkonnen)];
        game.add_starting_forces(1, &sides, &[]);
        let near = |(x, z): (f32, f32), u: &Unit| (u.x - x).hypot(u.z - z) < 600.0;
        let mcv = game.units.iter().find(|u| u.role == Role::Mcv).unwrap();
        assert!(near(player, mcv), "the MCV at the player's start");
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 1)
                .all(|u| near(enemy, u))
        );
        assert!(game.units.iter().any(|u| u.owner == 1));
        assert_eq!(mission::Battle::base(&game, 0), player);
    }

    #[test]
    fn reinforcements_come_from_each_territory_on_the_rules_time_worth_the_rules_values() {
        let mut random = 9;
        let mut reinforcements = Reinforcements::new(Faction::Atreides, 3, &[4, 7], &mut random);
        for &(_, due, every) in &reinforcements.streams {
            assert!((5350..6850).contains(&due), "first at {due}");
            assert!((6600..7200).contains(&every), "every {every}");
        }
        // Tick by tick, for long enough that each territory's come three times.
        let mut done = Vec::new();
        for tick in 1..=22_000 {
            let now = reinforcements.advance(tick - 1, tick, &mut random);
            done.extend(now.into_iter().map(|reinforcing| (tick, reinforcing)));
        }
        for territory in [4, 7] {
            let told: Vec<i32> = done
                .iter()
                .filter(|&&(_, r)| r == Reinforcing::Approaching(territory))
                .map(|&(tick, _)| tick)
                .collect();
            let came: Vec<i32> = done
                .iter()
                .filter(|&&(_, r)| matches!(r, Reinforcing::Arrived(t, _) if t == territory))
                .map(|&(tick, _)| tick)
                .collect();
            assert_eq!(came.len(), 3, "{territory}");
            let ahead: Vec<i32> = told.iter().zip(&came).map(|(t, c)| c - t).collect();
            assert_eq!(ahead, [100; 3], "told a hundred ticks ahead");
            for pair in came.windows(2) {
                assert!((6600..7300).contains(&(pair[1] - pair[0])), "{pair:?}");
            }
        }
        let worths: Vec<i32> = done
            .iter()
            .filter_map(|&(_, r)| match r {
                Reinforcing::Arrived(_, worth) => Some(worth),
                Reinforcing::Approaching(_) => None,
            })
            .collect();
        assert_eq!(worths, [20, 10, 10, 10, 10, 10], "the first worth more");
        // A script's share scales them; a long step still brings them, told first.
        reinforcements.share = 60;
        let due = reinforcements.next().unwrap();
        let now = reinforcements.advance(due - 200, due, &mut random);
        assert!(
            matches!(now[..], [Reinforcing::Approaching(t), Reinforcing::Arrived(u, 6)] if t == u)
        );
    }

    #[test]
    fn a_territorys_battle_brings_each_side_reinforcements_tells_the_player_and_times_them() {
        let mut game = Game::new(1280.0, 800.0);
        assert!(game.play_mission("ORP3D30TL"));
        assert_eq!(game.reinforcements.len(), 2, "each side has its own");
        game.side_starts = [Some((900.0, 3000.0)), Some((3000.0, 900.0)), None];
        game.reinforcements = [Faction::Ordos, Faction::Harkonnen]
            .map(|house| Reinforcements::new(house, 3, &[13], &mut 5))
            .to_vec();
        mission::Battle::set_reinforcements(&mut game, mission::SOMEONE_SIDE, 50);
        assert_eq!(game.reinforcements[1].share, 50);
        assert_eq!(game.reinforcements[0].share, 100);
        let due = game.reinforcements[0].next().unwrap();
        game.battle_time = 0.0;
        let left = due / units::UPDATES_PER_SECOND as i32;
        assert_eq!(
            game.reinforcement_timer_text(),
            Some(format!(
                "Next reinforcements arrive in {}:{:02}",
                left / 60,
                left % 60
            ))
        );
        let count = |game: &Game, owner| {
            let theirs = game.units.iter().filter(|u| u.alive && u.owner == owner);
            theirs.filter(|u| !u.kind.is_building()).count()
        };
        let before = [count(&game, 0), count(&game, 1)];
        game.speeches.clear();
        game.chat.clear();
        let dt = due as f32 / units::UPDATES_PER_SECOND;
        game.battle_time = dt;
        game.reinforce(dt);
        assert!(count(&game, 0) > before[0], "the player's came");
        assert!(count(&game, 1) > before[1], "the enemy's came");
        assert_eq!(
            game.speeches,
            [
                Speech::ReinforcementsApproaching,
                Speech::ReinforcementsArrived
            ]
        );
        let from = campaign::territory_name(13);
        let arrived = format!("Mentat: Reinforcements have arrived from {from}");
        assert!(game.chat.iter().any(|line| line.text == arrived));
        assert!(
            game.reinforcement_timer_text().is_some(),
            "the next is timed"
        );
    }

    #[test]
    fn a_campaign_battle_loads_under_its_briefing() {
        let mut game = Game::new(1280.0, 800.0);
        assert!(game.play_mission("ORP3D30TL"));
        assert_eq!(game.screen, Screen::Loading);
        assert_eq!(
            game.loading_briefing(),
            Some("Hold the territory against the Tleilaxu.")
        );
    }

    #[test]
    fn an_air_strikes_ornithopters_come_off_the_map_edge_after_the_side_they_strike() {
        // The test campaign's kind 7: an Atreides ornithopter. AirStrike(side, the map's
        // edge, 0, ATOrni, ATOrni) as the script does it: brought, the sides made enemies,
        // and sent hunting; the side new, so neutral to all until then.
        let orni = 7;
        let mut game = Game::new(1280.0, 800.0);
        assert!(game.play_mission("ORP3D30TL"));
        game.update(LOADING_SECONDS);
        let side = mission::Battle::new_side(&mut game);
        let edge = (8.0, game.map_extent().1 / 2.0);
        for _ in 0..2 {
            assert!(mission::Battle::bring(&mut game, side, orni, edge).is_some());
        }
        mission::Battle::relate(&mut game, side, 0, units::Stance::Enemy);
        mission::Battle::relate(&mut game, 0, side, units::Stance::Enemy);
        mission::Battle::hunt_towards(&mut game, side, 0);
        game.update(5.0);
        let strike: Vec<&Unit> = game
            .units
            .iter()
            .filter(|u| u.role == Role::AtOrni)
            .collect();
        assert_eq!(strike.len(), 2);
        for orni in strike {
            assert!(orni.target.is_some(), "after the player");
            assert!(
                orni.altitude > 0.0 && orni.x > edge.0,
                "off the edge, in the air"
            );
        }
    }

    #[test]
    fn a_script_fills_an_apc_with_new_soldiers_and_a_side_with_nothing_left_has_lost() {
        // The test campaign's kinds 5 and 6: an Atreides APC and a Kindjal.
        let (apc_kind, kindjal) = (5, 6);
        let mut game = Game::new(1280.0, 800.0);
        assert!(game.play_mission("ORP3D30TL"));
        game.units.clear();
        let apc = mission::Battle::bring(&mut game, 0, apc_kind, (2000.0, 2000.0));
        assert!(apc.is_some());
        assert!(mission::Battle::beaten(&game, 0), "neither yard nor MCV");
        game.units[0].role = Role::Mcv;
        assert!(!mission::Battle::beaten(&game, 0));
        game.units[0].role = Role::AtApc;
        let soldier = mission::Battle::bring_aboard(&mut game, 0, kindjal, apc);
        assert!(soldier.is_some());
        units::board_apcs(&mut game.units);
        let carrier = game.units.iter().find(|u| Some(u.id) == apc).unwrap();
        let aboard: Vec<Role> = carrier
            .passengers
            .iter()
            .flatten()
            .map(|p| p.role)
            .collect();
        assert_eq!(aboard, [Role::AtKindjal]);
        assert_eq!(game.units.len(), 1, "not on the battlefield");
        game.units.clear();
        assert!(mission::Battle::beaten(&game, 0));
    }

    #[test]
    fn a_territorys_buildings_left_standing_come_back_for_the_enemy_in_its_next_battle() {
        let mut game = Game::new(1280.0, 800.0);
        assert!(game.play_mission("ORP3D30TL"));
        let mission = game.mission.unwrap();
        let enemy = game.campaign.as_ref().unwrap().enemy(mission);
        let player = game.faction.unwrap();
        // The battle ends with a windtrap of each house standing, the enemy's hurt.
        let spot = |n: f32| (2000.0 + n * 800.0, 2000.0);
        let put = |game: &mut Game, house, owner, at| {
            let id = game.next_unit_id;
            game.next_unit_id += 1;
            let terrain = battlefield::terrain(game.battle_map);
            let side = (owner, TeamColor::Yellow);
            let how = (false, Some(Facing::default()), units::Anchor::Nearest);
            units::put(
                &mut game.units,
                terrain,
                at,
                (Role::Windtrap, house),
                side,
                how,
                id,
            );
            id
        };
        game.units.retain(|u| !u.kind.is_building());
        let theirs = put(&mut game, enemy, 1, spot(0.0));
        put(&mut game, player, 0, spot(1.0));
        let at = {
            let windtrap = game.units.iter_mut().find(|u| u.id == theirs).unwrap();
            windtrap.health /= 2.0;
            (windtrap.x, windtrap.z, windtrap.health)
        };
        let standing = game.standing_buildings();
        assert_eq!(standing.len(), 2, "every house's is kept");
        let campaign = game.campaign.as_mut().unwrap();
        campaign.keep(mission, standing);
        assert_eq!(campaign.kept(mission, enemy).len(), 1);
        // Fought over again, the enemy has its windtrap back, as hurt; the player has not.
        game.fight(mission);
        let windtraps: Vec<&Unit> = game
            .units
            .iter()
            .filter(|u| u.role == Role::Windtrap && u.alive)
            .collect();
        assert!(
            windtraps
                .iter()
                .any(|u| u.owner == 1 && (u.x, u.z, u.health) == at && u.house == enemy)
        );
        assert!(windtraps.iter().all(|u| u.owner != 0), "not the player's");
    }

    #[test]
    fn a_territorys_battle_can_be_gone_straight_into_by_its_scripts_name() {
        let mut game = Game::new(1280.0, 800.0);
        assert!(!game.play_mission("ORP3D30TLFail"));
        assert!(!game.play_mission("Nothing"));
        assert_eq!(game.campaign, None);
        assert!(game.play_mission("ORP3D30TL"));
        let defence = Mission::Defend(29, Faction::Atreides);
        assert_eq!(game.mission, Some(defence));
        assert_eq!(game.screen, Screen::Loading);
        let campaign = game.campaign.as_ref().unwrap();
        assert_eq!((campaign.house, campaign.phase), (Faction::Ordos, 3));
        assert_eq!(campaign.next(), Next::Defend(29, Faction::Atreides));
    }

    #[test]
    fn a_campaign_opens_its_map_after_its_first_victory_and_replays_it_after_a_defeat() {
        let mut game = campaign_battle();
        assert_eq!(game.mission, Some(Mission::Start));
        kill_owners(&mut game, &[0]);
        assert_eq!(game.outcome, None, "its script may send more");
        mission::Battle::lose(&mut game);
        game.handle(Event::KeyDown(Key::Escape));
        leave_stats(&mut game);
        assert_eq!(game.screen, Screen::Loading, "the first battle again");
        assert_eq!(game.mission, Some(Mission::Start));
        game.update(LOADING_SECONDS);
        win_and_leave(&mut game);
        assert_eq!(game.screen, Screen::CampaignMap);
        assert_eq!(game.campaign.as_ref().unwrap().next(), Next::Pick);
    }

    #[test]
    fn a_won_campaign_ends_in_the_main_menu() {
        let mut game = campaign_battle();
        let mut campaign = crate::campaign::tests::on_the_map(Faction::Atreides);
        campaign.phase = 13;
        assert_eq!(campaign.next(), Next::Fight(Mission::Final));
        game.campaign = Some(campaign);
        game.mission = Some(Mission::Final);
        win_and_leave(&mut game);
        assert_eq!(game.screen, Screen::MainMenu);
        assert!(game.campaign.is_none());
    }

    #[test]
    fn a_houses_first_battle_starts_as_its_script_has_it_and_goes_on_by_it() {
        let mut game = campaign_battle();
        let yard = game.units.iter().find(|u| u.owner == 0).unwrap();
        assert_eq!(
            (yard.role, yard.deployed),
            (Role::Mcv, true),
            "a construction yard"
        );
        let palace = game.units.iter().find(|u| u.owner != 0).unwrap();
        assert_eq!(palace.role, Role::Palace(Faction::Harkonnen));
        assert!(units::are_enemies(&game.teams, 0, palace.owner));
        assert_eq!(game.units.len(), 2, "nothing but what the script puts down");
        assert_eq!(game.player_money(), 10_000);
        assert_eq!(game.take_mission_lines(), [642], "the Mentat's welcome");
        assert!(game.take_mission_lines().is_empty(), "once");
        // Its third update brings an MCV in for the player.
        game.update(0.35);
        assert!(
            game.units
                .iter()
                .any(|u| u.owner == 0 && u.role == Role::Mcv && !u.deployed)
        );
        // The palace destroyed, the script declares the battle won.
        let palace = game
            .units
            .iter()
            .position(|u| matches!(u.role, Role::Palace(_)))
            .unwrap();
        game.units[palace].alive = false;
        game.units.remove(palace);
        game.update(0.15);
        assert_eq!(game.outcome, Some(Outcome::Victory));
    }

    #[test]
    fn the_new_units_screen_goes_through_its_units_round_and_back_from_its_scenes_buttons() {
        let mut game = Game::new(W, H);
        let mut campaign = Campaign::new(Faction::Atreides, 1);
        campaign.tech = 1;
        game.campaign = Some(campaign);
        game.set_screen(Screen::Briefing);
        click(&mut game, Action::ShowNewUnits);
        assert_eq!(game.screen, Screen::NewUnits);
        game.update(1.0);
        let (first, seconds) = game.new_unit_shown().unwrap();
        assert_eq!(first.model, "AT_scout.XBF");
        assert!(seconds >= 1.0);
        let buttons = game.buttons();
        let next = buttons
            .iter()
            .find(|b| b.action == Action::BrowseNewUnits(true))
            .unwrap();
        let previous = buttons
            .iter()
            .find(|b| b.action == Action::BrowseNewUnits(false))
            .unwrap();
        assert!(previous.x < next.x && previous.y == next.y, "side by side");
        click(&mut game, Action::BrowseNewUnits(true));
        let (again, since) = game.new_unit_shown().unwrap();
        assert_eq!(again, first, "the only one, round again");
        assert_eq!(since, 0.0, "it comes anew");
        click(&mut game, Action::BrowseNewUnits(false));
        assert_eq!(game.new_unit_shown().unwrap().0, first);
        click(&mut game, Action::Back);
        assert_eq!(game.screen, Screen::Briefing);
    }

    #[test]
    fn a_territory_picked_on_the_map_is_briefed_after_the_new_units_and_then_fought() {
        let mut game = campaign_battle();
        game.update(LOADING_SECONDS);
        win_and_leave(&mut game);
        click(&mut game, Action::CampaignAttack);
        assert_eq!(game.screen, Screen::CampaignMap, "nothing picked yet");
        let target = game.campaign.as_ref().unwrap().targets()[0];
        click(&mut game, Action::Territory(target));
        assert_eq!(game.picked, Some(target));
        click(&mut game, Action::CampaignAttack);
        assert_eq!(
            game.screen,
            Screen::NewUnits,
            "the first tech level's units first"
        );
        assert_eq!(game.units_shown, 1);
        click(&mut game, Action::Back);
        assert_eq!(game.screen, Screen::Briefing);
        assert_eq!(game.briefing, Some(Mission::Attack(target)));
        click(&mut game, Action::ShowNewUnits);
        assert_eq!(game.screen, Screen::NewUnits, "again, if asked for");
        click(&mut game, Action::Back);
        click(&mut game, Action::AcceptBriefing);
        assert_eq!(game.screen, Screen::Loading);
        assert_eq!(game.mission, Some(Mission::Attack(target)));
        let owner = game.campaign.as_ref().unwrap().owners[target];
        assert_eq!(game.faction_of(1), owner, "against who holds it");
        game.update(LOADING_SECONDS);
        win_and_leave(&mut game);
        let campaign = game.campaign.as_ref().unwrap();
        assert_eq!(campaign.owners[target], Faction::Atreides, "taken");
        assert_eq!(game.screen, Screen::CampaignMap);
    }

    #[test]
    fn an_attacked_territory_is_defended_in_battle_or_given_up() {
        let mut game = campaign_battle();
        game.update(LOADING_SECONDS);
        win_and_leave(&mut game);
        // Attacks until another house attacks back.
        for _ in 0..30 {
            if game.question().is_some() {
                break;
            }
            let target = game.campaign.as_ref().unwrap().targets()[0];
            click(&mut game, Action::Territory(target));
            click(&mut game, Action::CampaignAttack);
            while game.screen != Screen::Briefing {
                click(&mut game, Action::Back);
            }
            click(&mut game, Action::AcceptBriefing);
            game.update(LOADING_SECONDS);
            kill_owners(&mut game, &[0]);
            game.handle(Event::KeyDown(Key::Escape));
            leave_stats(&mut game);
            if game.campaign.as_ref().unwrap().next() == Next::Fight(Mission::Heighliner) {
                game.campaign
                    .as_mut()
                    .unwrap()
                    .finish(Mission::Heighliner, true);
            }
        }
        let Some(Next::Defend(at, by)) = game.question() else {
            panic!("never attacked");
        };
        assert!(game.question_text().unwrap().contains("Defend it?"));
        assert!(actions(&game).contains(&Action::GiveUp));
        click(&mut game, Action::Defend);
        assert_eq!(game.briefing, Some(Mission::Defend(at, by)));
        click(&mut game, Action::Back);
        assert_eq!(game.question(), Some(Next::Defend(at, by)), "asked again");
        click(&mut game, Action::GiveUp);
        assert_eq!(game.campaign.as_ref().unwrap().owners[at], by);
    }

    #[test]
    fn the_harkonnen_are_asked_which_side_to_take() {
        let mut game = in_faction_select();
        pick(&mut game, Faction::Harkonnen);
        click(&mut game, Action::ConfirmFaction);
        game.update(OPENING_WAIT_SECONDS + 0.05);
        let mut campaign = crate::campaign::tests::on_the_map(Faction::Harkonnen);
        campaign.finish(Mission::Attack(campaign.targets()[0]), true);
        while let Next::Defend(..) = campaign.next() {
            campaign.give_up();
        }
        campaign.finish(Mission::Attack(campaign.targets()[0]), true);
        campaign.finish(Mission::Heighliner, true);
        for _ in 0..2 {
            while let Next::Defend(..) = campaign.next() {
                campaign.give_up();
            }
            campaign.finish(Mission::Attack(campaign.targets()[0]), true);
        }
        game.campaign = Some(campaign);
        game.set_screen(Screen::CampaignMap);
        assert_eq!(game.question(), Some(Next::Side));
        assert_eq!(game.question_text().as_deref(), Some("Choose Side"));
        click(&mut game, Action::TakeSide(Side::Copec));
        assert_eq!(game.question(), None);
        click(&mut game, Action::CampaignAttack);
        while game.screen != Screen::Briefing {
            click(&mut game, Action::Back);
        }
        assert_eq!(game.briefing, Some(Mission::CivilWar(Side::Copec)));
    }

    #[test]
    fn a_new_phase_plays_its_movies_before_the_map_and_each_key_goes_on() {
        let mut game = campaign_battle();
        game.update(LOADING_SECONDS);
        win(&mut game);
        game.handle(Event::KeyDown(Key::Escape));
        click(&mut game, Action::LeaveBattleStats);
        assert_eq!(game.screen, Screen::Interlude(0));
        let first = game.interlude_movie();
        assert!(first.is_some());
        game.handle(Event::KeyDown(Key::Escape));
        assert_ne!(game.interlude_movie(), first, "the next one in its chain");
        while let Screen::Interlude(_) = game.screen {
            game.handle(Event::KeyDown(Key::Escape));
        }
        assert_eq!(game.screen, Screen::CampaignMap);
    }

    #[test]
    fn a_territory_is_picked_by_its_shape_on_the_map_too() {
        let mut game = campaign_battle();
        game.update(LOADING_SECONDS);
        win_and_leave(&mut game);
        let b = *game
            .buttons()
            .iter()
            .find(|b| b.action == Action::Territory(3))
            .unwrap();
        game.handle(Event::MouseMove(b.x + b.w / 2.0, b.y + b.h / 2.0));
        assert_eq!(game.hovered(), Some(Action::Territory(3)));
        click(&mut game, Action::CampaignMenu);
        assert_eq!(game.screen, Screen::MainMenu);
        assert!(game.campaign.is_none());
    }

    /// Gives the player a palace of their house.
    fn give_palace(game: &mut Game) {
        let mut palace = *game.units.iter().find(|u| u.owner == 0).unwrap();
        palace.role = Role::Palace(game.faction_of(0));
        palace.kind = UnitKind::Building;
        palace.selected = false;
        palace.id = game.next_unit_id;
        game.next_unit_id += 1;
        game.units.push(palace);
        // And the power it needs, for its superweapon to charge.
        let mut windtrap = palace;
        windtrap.role = Role::LaWindtrap;
        windtrap.id = game.next_unit_id;
        game.next_unit_id += 1;
        game.units.push(windtrap);
    }

    #[test]
    fn each_house_builds_its_own_palace_which_brings_its_own_superweapon() {
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            let mut game = in_battle_as(house);
            assert!(offers(&game, BuildTab::Buildings, Role::Palace(house)));
            assert!(Role::Palace(house).made_by(house));
            assert_eq!(game.superweapon(), None, "none without a palace");
            give_palace(&mut game);
            assert_eq!(game.superweapon(), Some(Superweapon::of(house)));
        }
    }

    #[test]
    fn a_house_cannot_build_another_houses_palace() {
        assert!(!Role::Palace(Faction::Atreides).made_by(Faction::Harkonnen));
        assert!(!Role::Palace(Faction::Harkonnen).made_by(Faction::Ordos));
        assert!(!Role::Palace(Faction::Ordos).made_by(Faction::Atreides));
    }

    #[test]
    fn the_superweapon_cannot_be_aimed_without_a_palace() {
        let mut game = in_battle();
        assert_eq!(game.superweapon_cell(), None);
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        for cell in 0..hud::GRID_ROWS * hud::GRID_COLUMNS {
            click_hud(&mut game, Action::BuildCell(cell));
        }
        assert!(!game.aiming_strike);
    }

    #[test]
    fn losing_the_palace_calls_off_the_aiming() {
        let mut game = in_battle();
        pick_superweapon(&mut game);
        assert!(game.aiming_strike);
        game.units.retain(|u| !matches!(u.role, Role::Palace(_)));
        game.update(0.01);
        assert!(!game.aiming_strike);
    }

    #[test]
    fn the_superweapon_charges_for_its_build_time_once_there_is_a_palace() {
        let mut game = in_battle();
        game.update(1.0);
        assert_eq!(game.recharge(0), None, "no palace, no countdown");
        give_palace(&mut game);
        let weapon = game.superweapon().unwrap();
        game.update(1.0);
        let left = game.recharge(0).unwrap();
        assert!(
            (left - (weapon.charge_seconds() - 1.0)).abs() < 1e-3,
            "{left}"
        );
        game.units.retain(|u| !matches!(u.role, Role::Palace(_)));
        game.update(1.0);
        assert_eq!(game.recharge(0), None, "nor once it is gone");
        give_palace(&mut game);
        game.update(1.0);
        let again = game.recharge(0).unwrap();
        assert!(
            (again - left).abs() < 1e-3,
            "a new palace starts from empty: {again}"
        );
    }

    #[test]
    fn the_superweapon_charges_only_while_its_side_is_powered_and_the_gauge_says_so() {
        let mut game = in_battle();
        give_palace(&mut game);
        game.update(1.0);
        game.take_ui_sounds();
        let left = game.recharge(0).unwrap();
        let windtraps = |u: &Unit| u.owner == 0 && u.role.power_made() > 0;
        let kept: Vec<Unit> = game
            .units
            .iter()
            .filter(|u| windtraps(u))
            .copied()
            .collect();
        game.units.retain(|u| !windtraps(u));
        assert_eq!(units::power_figure(&game.units, 0), 0.0);
        game.update(1.0);
        assert_eq!(game.recharge(0), Some(left), "held while unpowered");
        assert!(game.take_ui_sounds().contains(&POWER_DOWN));
        game.units.extend(kept);
        game.update(1.0);
        assert!(game.recharge(0).unwrap() < left, "charging again");
        assert!(game.take_ui_sounds().contains(&POWER_UP));
    }

    #[test]
    fn each_superweapon_charges_for_its_kinds_build_time_in_updates() {
        assert_eq!(Superweapon::HkDeathHand.charge_seconds(), 5184.0 / 25.0);
        assert_eq!(Superweapon::AtHawkWeapon.charge_seconds(), 4536.0 / 25.0);
        assert_eq!(Superweapon::OrBeamWeapon.charge_seconds(), 6220.0 / 25.0);
    }

    #[test]
    fn a_palace_opens_the_vehicles_tab_without_a_factory_or_hangar() {
        let mut game = in_battle();
        game.units
            .retain(|u| u.owner != 0 || !matches!(u.role, Role::Factory | Role::Hanger));
        assert!(!game.tab_enabled(BuildTab::Vehicles));
        give_palace(&mut game);
        assert!(game.tab_enabled(BuildTab::Vehicles));
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        assert_eq!(game.build_tab, BuildTab::Vehicles);
        assert_eq!(game.superweapon_cell(), Some(0), "all there is");
        ready_superweapon(&mut game);
        click_hud(&mut game, Action::BuildCell(0));
        assert!(game.aiming_strike);
    }

    #[test]
    fn no_palace_is_on_offer_with_superweapons_turned_off() {
        let mut game = in_battle();
        game.skirmish.superweapons = false;
        let house = game.faction_of(0);
        assert!(!offers(&game, BuildTab::Buildings, Role::Palace(house)));
    }

    #[test]
    fn a_building_placed_takes_its_construction_run_to_go_up_and_only_then_works() {
        let mut game = in_battle();
        game.site = Site::Placing(Role::Barracks);
        let (x, y) = buildable_spot_on_screen(&mut game);
        click_at(&mut game, x, y);
        assert_eq!(game.site, Site::Idle);
        let barracks = game
            .units
            .iter()
            .rposition(|u| u.owner == 0 && u.role == Role::Barracks)
            .unwrap();
        assert!(game.units[barracks].is_under_construction());
        assert!(!game.units[barracks].can_make(Role::Scout));
        let takes = Role::Barracks.construction_seconds(game.units[barracks].house);
        assert_eq!(takes, 70.0 / 25.0, "its Construct run's 70 frames");
        game.update(takes * 0.5);
        assert!(game.units[barracks].is_under_construction());
        game.update(takes * 0.6);
        assert!(!game.units[barracks].is_under_construction());
        assert!(game.units[barracks].can_make(Role::Scout));
    }

    #[test]
    fn a_building_on_its_way_is_paid_for_as_it_goes_up_and_comes_back_if_called_off() {
        let mut game = in_battle();
        game.skirmish.crates = false;
        click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
        let before = game.player_money();
        let refinery = cell_of(&game, BuildTab::Buildings, Role::Refinery);
        click_hud(&mut game, Action::BuildCell(refinery));
        assert!(matches!(game.site, Site::Building(Role::Refinery, _)));
        game.update(Role::Refinery.build_seconds(Faction::Atreides) / 2.0);
        let paid = before - game.player_money();
        assert!(
            (paid - Role::Refinery.cost(Faction::Atreides) / 2).abs() <= 2,
            "{paid}"
        );
        let cell = hud::all_buttons(W, H)
            .into_iter()
            .find(|b| b.action == Action::BuildCell(refinery))
            .unwrap();
        game.handle(Event::MouseMove(
            cell.x + cell.w / 2.0,
            cell.y + cell.h / 2.0,
        ));
        game.handle(Event::RightDown);
        assert_eq!(game.site, Site::Idle);
        assert_eq!(game.player_money(), before, "it all comes back");
    }

    #[test]
    fn without_the_money_for_it_nothing_gets_made_until_there_is() {
        let mut game = in_battle();
        game.skirmish.crates = false;
        game.money[0] = 0;
        units::start_making(&mut game.units, Role::AtTrike, 0, None);
        game.update(Role::AtTrike.build_seconds(Faction::Atreides));
        assert_eq!(game.making_progress(Role::AtTrike), Some(0.0));
        game.money[0] = Role::AtTrike.cost(Faction::Atreides);
        game.update(Role::AtTrike.build_seconds(Faction::Atreides) / 2.0);
        let progress = game.making_progress(Role::AtTrike).unwrap();
        assert!((progress - 0.5).abs() < 0.01, "{progress}");
    }

    #[test]
    fn what_a_mission_says_is_written_in_the_chat_too_each_row_fitting_beside_the_sidebar() {
        use mission::Battle;
        let disc = std::path::Path::new("/Volumes/EMPEROR1");
        if !disc.is_dir() {
            return;
        }
        crate::sounds::load(disc);
        let mut game = in_battle();
        game.say(646);
        assert!(
            game.chat[0]
                .text
                .starts_with("Welcome to the wastes of Arrakis"),
            "{:?}",
            game.chat[0].text
        );
        game.chat.clear();
        game.say(643);
        assert!(game.chat.len() > 1, "a long line over rows");
        assert!(
            game.chat[0]
                .text
                .starts_with("Mentat : All of the political")
        );
        let (width, px) = (
            hud::chat_width(game.width, game.height),
            hud::chat_text_px(game.height),
        );
        assert!(
            game.chat
                .iter()
                .all(|row| crate::font::text_width(&row.text) * px <= width)
        );
    }

    #[test]
    fn a_harvester_hit_is_announced_and_written_once_in_its_alerts_time_out() {
        let mut game = in_battle();
        let terrain = battlefield::terrain(game.battle_map);
        let color = game.units.iter().find(|u| u.owner == 0).unwrap().color;
        let id = game.next_unit_id;
        game.next_unit_id += 1;
        units::put(
            &mut game.units,
            terrain,
            game.home,
            (Role::Harvester, Faction::Atreides),
            (0, color),
            (false, None, units::Anchor::Nearest),
            id,
        )
        .unwrap();
        let harvester = game.units.len() - 1;
        game.update(0.1);
        game.take_speeches();
        game.chat.clear();
        let hit = |game: &mut Game| {
            game.units[harvester].health -= 1.0;
            game.update(0.1);
            game.take_speeches().contains(&Speech::HarvesterUnderAttack)
        };
        assert!(hit(&mut game));
        assert!(
            game.chat
                .iter()
                .any(|row| row.text == "Harvester under attack!")
        );
        assert!(!hit(&mut game), "not again at once");
        // The rules' AlertTimeOut of 300 updates.
        for _ in 0..120 {
            game.update(0.1);
        }
        assert!(hit(&mut game), "again 12 seconds on");
    }

    #[test]
    fn a_yard_folding_up_takes_no_orders_under_the_cant_move_cursor() {
        let mut game = in_battle();
        let yard = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Mcv && u.deployed)
            .unwrap();
        for (i, unit) in game.units.iter_mut().enumerate() {
            unit.selected = i == yard;
        }
        units::start_deploying(&mut game.units[yard]);
        let (x, y) = clear_spot_in(&mut game);
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::CantMove);
        click_at(&mut game, x, y);
        let id = game.units[yard].id;
        let at = (game.units[yard].x, game.units[yard].z);
        for _ in 0..200 {
            game.update(0.05);
        }
        let mcv = game.units.iter().find(|u| u.id == id).unwrap();
        assert!(!mcv.deployed, "folded up");
        assert_eq!((mcv.x, mcv.z), at, "and went nowhere it was told meanwhile");
        assert_ne!(game.cursor_look(), CursorLook::CantMove, "orders again");
    }

    #[test]
    fn a_yard_sent_somewhere_packs_up_and_drives_there() {
        let mut game = in_battle();
        let yard = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Mcv && u.deployed)
            .unwrap();
        for (i, unit) in game.units.iter_mut().enumerate() {
            unit.selected = i == yard;
        }
        let id = game.units[yard].id;
        let (x, y) = clear_spot_in(&mut game);
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::Move);
        let to = game.land_under_cursor().unwrap();
        click_at(&mut game, x, y);
        assert!(game.units[yard].yard_is_changing(), "folding up first");
        let far = |game: &Game| {
            let mcv = game.units.iter().find(|u| u.id == id).unwrap();
            (mcv.x - to.0).hypot(mcv.z - to.1)
        };
        let start = far(&game);
        for _ in 0..(units::YARD_ASSEMBLES / 0.05) as usize + 2 {
            game.update(0.05);
        }
        let mcv = game.units.iter().find(|u| u.id == id).unwrap();
        assert!(!mcv.deployed && mcv.is_moving(), "then off as an MCV");
        for _ in 0..600 {
            game.update(0.05);
        }
        assert!(far(&game) < start / 4.0, "{} of {start}", far(&game));
    }

    #[test]
    fn the_cursor_is_an_hourglass_while_a_scripts_scene_plays() {
        use mission::Battle;
        let mut game = in_battle();
        assert_eq!(game.cursor_look(), CursorLook::Arrow);
        game.scene(true);
        assert_eq!(game.cursor_look(), CursorLook::Wait);
        game.scene(false);
        assert_eq!(game.cursor_look(), CursorLook::Arrow);
    }

    #[test]
    fn while_a_scripts_scene_plays_the_player_can_neither_order_nor_switch_tabs() {
        use mission::Battle;
        let mut game = in_battle();
        let tab = game.build_tab;
        game.scene(true);
        game.units
            .iter_mut()
            .for_each(|u| u.selected = u.owner == 0);
        let selected = game.selected_units().len();
        game.handle(Event::RightDown);
        game.handle(Event::NumberKey(1, Some(Modifier::Control)));
        game.handle(Event::KeyDown(Key::Tab));
        assert_eq!(
            game.selected_units().len(),
            selected,
            "the selection stands"
        );
        assert_eq!(game.build_tab, tab, "no other tab");
        game.scene(false);
        game.handle(Event::RightDown);
        assert!(
            game.selected_units().is_empty(),
            "taken again once it is over"
        );
    }

    #[test]
    fn a_script_has_the_camera_follow_a_harvester_its_carryall_brings_until_it_says_stop() {
        use mission::{Battle, Shot};
        let mut game = in_battle();
        game.skirmish.crates = false;
        game.site = Site::Placing(Role::Refinery);
        let (x, y) = buildable_spot_on_screen(&mut game);
        click_at(&mut game, x, y);
        game.update(units::CONSTRUCTION_SECONDS + 0.1);
        let brought = game
            .units
            .iter()
            .find(|u| u.owner == 0 && u.role == Role::Harvester && u.theft.is_some())
            .map(|u| u.id)
            .expect("a harvester on its way");
        game.camera(mission::Lens::Main, Shot::Follow(brought));
        let at = |game: &Game| {
            let carried = game.carried.iter().map(|load| &load.vehicle);
            let harvester = game.units.iter().chain(carried).find(|u| u.id == brought);
            harvester.map(|u| (u.x, u.z)).unwrap()
        };
        // Brought in from past the map's edge, it is followed once over the map.
        let mut followed = 0;
        for _ in 0..100 {
            game.update(0.1);
            let (x, z) = at(&game);
            if !battlefield::terrain(game.battle_map).on_map(x, z) {
                continue;
            }
            followed += 1;
            assert!(
                (game.camera.x - x).hypot(game.camera.z - z) < 1.0,
                "the camera on the harvester, carried or not"
            );
        }
        assert!(followed > 50);
        game.camera(mission::Lens::Main, Shot::StopFollowing);
        let kept = (game.camera.x, game.camera.z);
        game.update(1.0);
        assert_eq!((game.camera.x, game.camera.z), kept, "left where it was");
    }

    #[test]
    fn each_new_refinery_brings_one_harvester_under_a_carryall_which_then_stays() {
        let mut game = in_battle();
        game.skirmish.crates = false;
        let mine = |game: &Game, role: Role| {
            game.units
                .iter()
                .filter(|u| u.owner == 0 && u.role == role)
                .count()
        };
        let harvesters = mine(&game, Role::Harvester);
        game.site = Site::Placing(Role::Refinery);
        let (x, y) = buildable_spot_on_screen(&mut game);
        click_at(&mut game, x, y);
        game.update(units::CONSTRUCTION_SECONDS + 0.1);
        assert_eq!(mine(&game, Role::Harvester), harvesters + 1);
        assert_eq!(mine(&game, Role::Carryall), 1, "it comes under a carryall");
        assert!(
            game.chat
                .iter()
                .any(|line| line.text == "Harvester on its way")
        );
        let brought = game
            .units
            .iter()
            .find(|u| u.owner == 0 && u.role == Role::Harvester && u.theft.is_some())
            .map(|u| u.id);
        // Put down, it may well be full and lifted home again by the end.
        let mut down = false;
        for _ in 0..90 * 10 {
            game.update(0.1);
            down |= game
                .units
                .iter()
                .any(|u| Some(u.id) == brought && u.theft.is_none() && u.load > 0.0);
        }
        assert_eq!(mine(&game, Role::Harvester), harvesters + 1, "only the one");
        assert_eq!(
            mine(&game, Role::Carryall),
            1,
            "and the carryall is the player's"
        );
        assert!(down, "it is put down and harvests");
    }

    #[test]
    fn a_side_short_of_harvesters_for_its_replacement_delay_is_given_one_under_a_carryall_that_leaves()
     {
        let mut game = in_battle();
        game.skirmish.crates = false;
        let mine = |game: &Game, role: Role| {
            game.units
                .iter()
                .filter(|u| u.alive && u.owner == 0 && u.role == role)
                .count()
        };
        game.site = Site::Placing(Role::Refinery);
        let (x, y) = buildable_spot_on_screen(&mut game);
        click_at(&mut game, x, y);
        game.update(units::CONSTRUCTION_SECONDS + 0.1);
        let refineries = mine(&game, Role::Refinery);
        assert_eq!(refineries, 1);
        game.units
            .retain(|u| u.owner != 0 || !matches!(u.role, Role::Harvester | Role::Carryall));
        game.update(HARVESTER_REPLACEMENT_SECONDS - 1.0);
        assert_eq!(mine(&game, Role::Harvester), 0, "not yet");
        game.update(1.5);
        assert_eq!(mine(&game, Role::Harvester), 1);
        assert_eq!(mine(&game, Role::Carryall), 1);
        for _ in 0..90 * 10 {
            game.update(0.1);
        }
        assert_eq!(mine(&game, Role::Carryall), 0, "it flies off again");
        assert!(
            mine(&game, Role::Harvester) <= refineries,
            "no more than it needs"
        );
    }

    #[test]
    fn the_dollar_button_sells_the_players_buildings_for_half_until_it_is_let_go() {
        let mut game = in_battle();
        game.fog = None;
        assert_eq!(
            hud::command_buttons(game.width, game.height)[SELL_BUTTON].label,
            "$"
        );
        let pad = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Helipad)
            .unwrap();
        let at = game.units[pad];
        game.camera.look_at(at.x, at.z);
        let (x, y) = game.view().project(at.x, at.pick_height(), at.z).unwrap();
        click_hud(&mut game, Action::HudSmall(SELL_BUTTON));
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::Sell);
        let before = game.player_money();
        click_at(&mut game, x, y);
        assert!(game.units.iter().all(|u| u.id != at.id), "sold");
        assert_eq!(
            game.player_money(),
            before + Role::Helipad.cost(Faction::Atreides) / 2
        );
        assert_eq!(game.click_mode, Some(ClickMode::Sell), "still selling");
        game.handle(Event::RightDown);
        assert_eq!(game.click_mode, None);
    }

    #[test]
    fn s_stops_the_selected_where_they_are() {
        let mut game = in_battle();
        let (first, second) = two_soldiers(&game);
        select_ids(&mut game, &[first, second]);
        let terrain = battlefield::terrain(game.battle_map);
        let far = game
            .units
            .iter()
            .find(|u| u.id == first)
            .map(|u| beside((u.x, u.z), 905.1))
            .unwrap();
        units::order_move(&mut game.units, far, terrain, &game.teams);
        game.update(0.5);
        game.handle(Event::KeyDown(Key::Char('s')));
        assert!(
            game.units
                .iter()
                .filter(|u| u.selected)
                .all(|u| u.destination == (u.x, u.z) && u.target.is_none())
        );
    }

    #[test]
    fn z_then_a_click_marches_the_selected_keeping_their_shape_at_the_slowest_pace() {
        let mut game = in_battle();
        game.fog = None;
        let mut ground = game
            .units
            .iter()
            .filter(|u| u.owner == 0 && u.kind == UnitKind::Infantry)
            .map(|u| u.id);
        let (first, second) = (ground.next().unwrap(), ground.next().unwrap());
        select_ids(&mut game, &[first, second]);
        let spot = |game: &Game, id: u32| {
            let u = game.units.iter().find(|u| u.id == id).unwrap();
            (u.x, u.z)
        };
        let (x, y) = buildable_spot_on_screen(&mut game);
        let (a, b) = (spot(&game, first), spot(&game, second));
        game.handle(Event::KeyDown(Key::Char('z')));
        assert_eq!(game.click_mode, Some(ClickMode::March));
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::March);
        click_at(&mut game, x, y);
        assert_eq!(game.click_mode, None, "for one click only");
        let to = |id: u32| game.units.iter().find(|u| u.id == id).unwrap().destination;
        let (to_a, to_b) = (to(first), to(second));
        let apart = |p: (f32, f32), q: (f32, f32)| (p.0 - q.0, p.1 - q.1);
        let (was, now) = (apart(a, b), apart(to_a, to_b));
        assert!(
            (was.0 - now.0).hypot(was.1 - now.1) < 0.4525,
            "the same shape: {was:?} {now:?}"
        );
        let paces: Vec<f32> = [first, second]
            .map(|id| game.units.iter().find(|u| u.id == id).unwrap().speed())
            .into();
        assert_eq!(paces[0], paces[1], "at one pace");
    }

    #[test]
    fn with_crates_on_they_drop_now_and_then_and_pay_whoever_reaches_one() {
        let mut game = in_battle();
        assert!(game.skirmish.crates);
        for _ in 0..(CRATE_SECONDS * 4.0) as usize {
            game.update(1.0);
        }
        assert!(!game.crates.is_empty());
        let found = game.crates[0];
        let terrain = battlefield::terrain(game.battle_map);
        assert!(terrain.can_walk(found.x, found.z));
        let units::Gift::Money(money) = found.gift else {
            panic!("a dropped crate holds money");
        };
        assert!((CRATE_MONEY.0..=CRATE_MONEY.1).contains(&money));
        let vehicle = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Vehicle)
            .unwrap();
        let before = game.player_money();
        (game.units[vehicle].x, game.units[vehicle].z) = (found.x, found.z);
        game.units[vehicle].destination = (found.x, found.z);
        game.update(0.01);
        assert!(game.crates.iter().all(|c| (c.x, c.z) != (found.x, found.z)));
        assert!(game.player_money() >= before + money);
        let line = format!("Crate: ${money}");
        assert!(game.chat.iter().any(|l| l.text == line));

        let lying = game.crates.clone();
        for _ in 0..CRATE_LASTS as usize {
            game.update(1.0);
        }
        assert!(
            lying
                .iter()
                .all(|old| game.crates.iter().all(|c| (c.x, c.z) != (old.x, old.z))),
            "those nobody reached are gone"
        );

        let mut game = in_battle();
        game.skirmish.crates = false;
        for _ in 0..(CRATE_SECONDS * 4.0) as usize {
            game.update(1.0);
        }
        assert!(game.crates.is_empty(), "none with crates off");
    }

    #[test]
    fn opponents_pay_their_way_never_running_into_debt_and_put_up_a_refinery() {
        let mut game = in_setup();
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        game.skirmish.crates = false;
        // The most it had at once: what it put up may be shot down again by the end.
        let (mut refineries, mut harvesters) = (0, 0);
        for _ in 0..180 * 10 {
            game.update(0.1);
            assert!(
                game.money.iter().all(|&money| money >= 0),
                "{:?}",
                game.money
            );
            let theirs = |role: Role| {
                game.units
                    .iter()
                    .filter(|u| u.owner == 1 && u.role == role)
                    .count()
            };
            refineries = refineries.max(theirs(Role::Refinery));
            harvesters = harvesters.max(theirs(Role::Harvester));
        }
        assert!(refineries >= 1);
        assert!(harvesters >= 2, "the one it brought and one made");
        assert!(game.money[1] < DEFAULT_BATTLE_MONEY, "it spends");
    }

    #[test]
    fn a_destroyed_vehicle_goes_up_in_its_rules_explosion() {
        let mut game = in_battle();
        let vehicle = game
            .units
            .iter()
            .position(|u| u.kind == UnitKind::Vehicle && u.role != Role::Mcv)
            .unwrap();
        let (x, z) = (game.camera.x, game.camera.z);
        game.units[vehicle].x = x;
        game.units[vehicle].z = z;
        game.units[vehicle].alive = false;
        let explosion = crate::weapons::explosion_of(&game.units[vehicle]);
        game.update(0.01);
        assert!(
            game.combat
                .bursts
                .iter()
                .any(|b| b.explosion == explosion && (b.at.0, b.at.2) == (x, z))
        );
    }

    #[test]
    fn placing_shows_little_squares_on_the_grid_and_not_the_building() {
        let mut game = in_battle();
        game.site = Site::Placing(Role::Factory);
        let (x, y) = buildable_spot_on_screen(&mut game);
        game.handle(Event::MouseMove(x, y));
        let squares = game.placing_squares();
        // All its plot but the squares its `Occupy` leaves open ground.
        let (cols, rows) = Role::Factory.plot_size(game.faction_of(0));
        let open = match game.faction_of(0) {
            Faction::Atreides => 1,
            Faction::Harkonnen => 4,
            _ => 0,
        };
        assert_eq!(squares.len(), (cols * rows) as usize - open);
        assert!(squares.iter().all(|&(_, s)| s != PlaceSquare::Blocked));
        let exits: Vec<_> = squares
            .iter()
            .filter(|&&(_, s)| s == PlaceSquare::Exit)
            .map(|&(cell, _)| cell)
            .collect();
        assert_eq!(exits.len(), 2, "the factory's way out shows");
        let last_row = squares.iter().map(|&((_, v), _)| v).max().unwrap();
        assert!(exits.iter().all(|&(_, v)| v == last_row));
        let objects = crate::render::build_frame(&game).objects.len();
        game.site = Site::Idle;
        assert!(game.placing_squares().is_empty());
        assert_eq!(
            crate::render::build_frame(&game).objects.len(),
            objects,
            "no model of it"
        );
    }

    #[test]
    fn nothing_can_be_placed_far_from_every_building() {
        let mut game = in_battle();
        game.units.retain(|u| !u.kind.is_building() || u.owner != 0);
        game.site = Site::Placing(Role::AtRocketTurret);
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        assert!(!game.placing_squares().is_empty());
        assert!(
            game.placing_squares()
                .iter()
                .all(|&(_, s)| s == PlaceSquare::Blocked)
        );
        assert!(!game.placing_preview().unwrap().1);
    }

    #[test]
    fn dead_infantry_leave_a_body_and_no_explosion_of_their_own() {
        let mut game = in_battle();
        let soldier = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Infantry)
            .unwrap();
        game.units[soldier].alive = false;
        let flashes = game.combat.blasts.len();
        game.update(0.01);
        assert_eq!(game.combat.bodies.len(), 1);
        assert_eq!(game.combat.blasts.len(), flashes);
    }

    #[test]
    fn every_soldier_draws_in_every_stance_and_its_body_when_it_falls() {
        let mut game = in_battle();
        let soldier = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Infantry)
            .unwrap();
        for role in [
            Role::AtInfantry,
            Role::Scout,
            Role::AtSniper,
            Role::Engineer,
            Role::AtKindjal,
            Role::HkLightInf,
            Role::HkTrooper,
            Role::HkFlamer,
            Role::OrChemical,
            Role::OrSaboteur,
            Role::OrMortar,
        ] {
            for deployed in [false, true] {
                game.units[soldier].role = role;
                game.units[soldier].deployed = deployed;
                assert!(!crate::render::build(&game).is_empty(), "{role:?}");
            }
        }
        game.units[soldier].deployed = false;
        let mut body = game.units[soldier];
        (body.x, body.z) = (game.camera.x, game.camera.z);
        game.combat.drop_body(&body);
        // Without the disc there is no model to show it dying with, but it still lies there.
        assert_eq!(game.combat.bodies.len(), 1);
        assert!(!crate::render::build(&game).is_empty());
    }

    fn pick_superweapon(game: &mut Game) {
        if game.superweapon().is_none() {
            give_palace(game);
        }
        ready_superweapon(game);
        click_hud(game, Action::BuildTab(BuildTab::Vehicles));
        if let Some(cell) = game.superweapon_cell() {
            click_hud(game, Action::BuildCell(cell));
        }
    }

    /// Has the player's superweapon charged, as if it had waited out its build time.
    fn ready_superweapon(game: &mut Game) {
        game.recharges.resize(game.money.len(), None);
        game.recharges[0] = Some(0.0);
    }

    /// The cell of a build menu that shows what makes this now.
    fn cell_of(game: &Game, tab: BuildTab, role: Role) -> usize {
        game.menu(tab)
            .iter()
            .position(|&entry| entry == Entry::Make(role))
            .unwrap_or_else(|| panic!("{role:?} is on offer"))
    }

    /// Clicks the cell of a build menu that shows what makes this now.
    fn click_role(game: &mut Game, tab: BuildTab, role: Role) {
        let cell = cell_of(game, tab, role);
        click_hud(game, Action::BuildCell(cell));
    }

    /// Whether a build menu shows what makes this now.
    fn offers(game: &Game, tab: BuildTab, role: Role) -> bool {
        game.menu(tab).contains(&Entry::Make(role))
    }

    #[test]
    fn a_campaigns_battle_offers_only_what_its_tech_level_has_brought() {
        let mut game = in_battle();
        assert_eq!(game.tech(), MOST_TECH, "a skirmish has everything");
        assert!(offers(&game, BuildTab::Infantry, Role::AtSniper));
        // Its yard not yet upgraded.
        for unit in &mut game.units {
            if unit.owner == 0 && unit.role == Role::Mcv {
                unit.upgrades = 0;
            }
        }
        assert!(game.can_upgrade(Role::Mcv));
        game.campaign = Some(Campaign::new(Faction::Atreides, 1));
        game.battle_kind = BattleKind::Campaign;
        assert_eq!(game.tech(), 1, "one above the campaign's");
        for role in [Role::Windtrap, Role::Barracks, Role::Refinery, Role::Wall] {
            assert!(offers(&game, BuildTab::Buildings, role), "{role:?}");
        }
        for role in [
            Role::Factory,
            Role::Starport,
            Role::Palace(Faction::Atreides),
        ] {
            assert!(!offers(&game, BuildTab::Buildings, role), "{role:?}");
        }
        assert!(offers(&game, BuildTab::Infantry, Role::AtInfantry));
        assert!(!offers(&game, BuildTab::Infantry, Role::AtSniper));
        assert!(!offers(&game, BuildTab::Vehicles, Role::Harvester));
        assert!(
            !game.can_upgrade(Role::Mcv),
            "the yard's upgrade waits for 4"
        );

        game.campaign.as_mut().unwrap().tech = 2;
        assert!(offers(&game, BuildTab::Infantry, Role::AtSniper));
        assert!(offers(&game, BuildTab::Vehicles, Role::Harvester));
        assert!(!offers(&game, BuildTab::Vehicles, Role::AtMinotaurus));
        assert!(!game.can_upgrade(Role::Mcv));
        game.campaign.as_mut().unwrap().tech = 3;
        assert!(game.can_upgrade(Role::Mcv));
        game.campaign.as_mut().unwrap().tech = 7;
        assert!(offers(
            &game,
            BuildTab::Buildings,
            Role::Palace(Faction::Atreides)
        ));
    }

    #[test]
    fn the_superweapon_lives_in_the_vehicles_menu_only() {
        let mut game = in_battle();
        give_palace(&mut game);
        let cell = game.superweapon_cell().unwrap();
        for tab in [BuildTab::Infantry, BuildTab::Buildings] {
            assert!(!game.menu(tab).contains(&Entry::Superweapon), "{tab:?}");
        }
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        ready_superweapon(&mut game);
        click_hud(&mut game, Action::BuildCell(cell + 1));
        assert!(!game.aiming_strike, "nor in another cell");
        click_hud(&mut game, Action::BuildCell(cell));
        assert!(game.aiming_strike);
    }

    #[test]
    fn once_chosen_the_next_click_launches_it_there_and_selects_nobody() {
        let mut game = in_battle();
        select_first_group(&mut game);
        pick_superweapon(&mut game);
        let point = (W / 2.0 - 500.0, H / 2.0 + 300.0);
        let expected = game.view().ground_at(point.0, point.1).unwrap();
        click_at(&mut game, point.0, point.1);
        assert!(!game.aiming_strike);
        assert_eq!(game.combat.launches.len(), 1);
        let to = game.combat.launches[0].to;
        assert_eq!((to.0, to.2), expected);
        assert_eq!(selected_count(&game), FIRST_GROUP, "the selection stands");
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 0)
                .all(|u| !u.is_moving()),
            "and gets no order"
        );
    }

    #[test]
    fn aiming_can_be_called_off_with_the_right_button_or_escape() {
        let mut game = in_battle();
        select_first_group(&mut game);
        pick_superweapon(&mut game);
        game.handle(Event::RightDown);
        assert!(!game.aiming_strike);
        assert_eq!(selected_count(&game), FIRST_GROUP, "without deselecting");
        assert!(game.combat.launches.is_empty());

        pick_superweapon(&mut game);
        game.handle(Event::KeyDown(Key::Escape));
        assert!(!game.aiming_strike);
        assert_eq!(game.screen, Screen::InGame, "without opening the menu");
    }

    #[test]
    fn the_superweapon_recharges_after_each_launch_and_starts_afresh_each_battle() {
        let mut game = in_battle();
        pick_superweapon(&mut game);
        let weapon = game.superweapon().unwrap();
        // Far from the player's own palace, which would go with it.
        let (x, z) = beside((game.camera.x, game.camera.z), -1500.0);
        game.camera.look_at(x, z);
        game.update_fog();
        click_at(&mut game, W / 2.0, H / 2.0);
        assert_eq!(game.recharge(0), Some(weapon.charge_seconds()));
        let cell = game.superweapon_cell().unwrap();
        click_hud(&mut game, Action::BuildCell(cell));
        assert!(!game.aiming_strike, "still recharging");
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game.recharges[0] = Some(2.0);
        for _ in 0..3 {
            game.update(1.0);
        }
        if game.outcome.is_none() {
            click_hud(&mut game, Action::BuildCell(cell));
            assert!(game.aiming_strike, "ready again");
        }

        let mut game = in_battle();
        pick_superweapon(&mut game);
        click_at(&mut game, 400.0, H - 300.0);
        leave_battle(&mut game);
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        assert_eq!(game.recharge(0), None);
        assert!(game.combat.launches.is_empty());
    }

    #[test]
    fn the_computers_death_hand_waits_for_a_building_to_aim_at() {
        let mut game = in_battle();
        game.battle_time = 200.0;
        let enemy = game.units.iter().position(|u| u.owner == 1).unwrap();
        let mut palace = game.units[enemy];
        palace.role = Role::Palace(Faction::Harkonnen);
        palace.kind = UnitKind::Building;
        palace.id = game.next_unit_id;
        game.next_unit_id += 1;
        game.units.push(palace);
        let buildings = |game: &Game| {
            game.units
                .iter()
                .filter(|u| u.owner == 0 && u.kind.is_building())
                .map(|u| (u.x, u.z))
                .collect::<Vec<_>>()
        };
        // Its enemies keep their units but none of their buildings.
        game.units.retain(|u| u.owner == 1 || !u.kind.is_building());
        assert!(
            game.units.iter().any(|u| u.owner == 0),
            "the player has units"
        );
        game.recharges.resize(game.money.len(), None);
        game.recharges[1] = Some(0.0);
        game.update(0.05);
        assert!(
            game.combat.launches.is_empty(),
            "no building of its enemies' to aim at"
        );

        let mut built = *game.units.iter().find(|u| u.owner == 0).unwrap();
        built.role = Role::Windtrap;
        built.kind = UnitKind::Building;
        built.id = game.next_unit_id;
        game.next_unit_id += 1;
        game.units.push(built);
        game.update(0.05);
        assert!(
            game.combat.launches.is_empty(),
            "a windtrap, which the rules give no threat, is no target"
        );

        let turret = game.units.len() - 1;
        game.units[turret].role = Role::HkGunTurret;
        game.units[turret].kind = UnitKind::Tower;
        game.update(0.05);
        assert_eq!(game.combat.launches.len(), 1, "it fires once there is one");
        let to = game.combat.launches[0].to;
        assert!(
            buildings(&game)
                .iter()
                .any(|&(x, z)| (x - to.0).hypot(z - to.2) < 1.0),
            "at the building"
        );
    }

    /// A battle with only the computer's palace and a soldier of the player's there.
    fn hawk_strike_against(at: (f32, f32)) -> Game {
        let mut game = in_battle();
        let mut palace = *game.units.iter().find(|u| u.owner == 1).unwrap();
        palace.role = Role::Palace(Faction::Atreides);
        palace.kind = UnitKind::Building;
        let mut soldier = palace;
        soldier.owner = 0;
        soldier.role = Role::HkTrooper;
        soldier.house = Faction::Harkonnen;
        soldier.kind = UnitKind::Infantry;
        (soldier.x, soldier.z) = at;
        soldier.id += 1;
        game.units = vec![palace, soldier];
        game
    }

    #[test]
    fn the_computer_knows_only_what_it_sees_until_it_sees_into_the_shroud() {
        let near_or_far = |away: f32, time: f32| {
            let palace = hawk_strike_against((0.0, 0.0)).units[0];
            let mut game = hawk_strike_against((palace.x + away, palace.z));
            game.battle_time = time;
            game.superweapon_target(1, Superweapon::AtHawkWeapon)
        };
        let far = 60.0 * battlefield::CELL_SIDE;
        assert_eq!(near_or_far(far, 119.0), None, "unseen at first");
        assert!(
            near_or_far(2.0 * battlefield::CELL_SIDE, 119.0).is_some(),
            "seen"
        );
        assert!(
            near_or_far(far, 120.0).is_some(),
            "known after 3000 updates"
        );
    }

    #[test]
    fn the_computers_superweapon_strikes_the_megatile_of_most_threat() {
        let mut game = hawk_strike_against((100.0, 100.0));
        game.battle_time = 200.0;
        let lone = game.units[1];
        let mut add = |role: Role, x: f32| {
            let mut unit = lone;
            unit.role = role;
            unit.x = x;
            unit.id = game.next_unit_id;
            game.next_unit_id += 1;
            game.units.push(unit);
        };
        let block = 8.0 * battlefield::CELL_SIDE;
        // A trooper (40) and a scout (none) in one megatile, two troopers in the next.
        add(Role::Scout, 110.0);
        add(Role::HkTrooper, block + 10.0);
        add(Role::HkAssault, block + 20.0);
        let at = game
            .superweapon_target(1, Superweapon::AtHawkWeapon)
            .unwrap();
        assert_eq!(
            at,
            (block + 20.0, 100.0),
            "the assault tank, of most threat there"
        );
    }

    #[test]
    fn the_player_hears_their_superweapon_launch_and_an_enemys_coming() {
        let mut game = in_battle();
        pick_superweapon(&mut game);
        let weapon = game.superweapon().unwrap();
        let (x, z) = beside((game.camera.x, game.camera.z), -1500.0);
        game.camera.look_at(x, z);
        game.update_fog();
        game.take_speeches();
        click_at(&mut game, W / 2.0, H / 2.0);
        assert_eq!(game.take_speeches(), [Speech::SuperweaponLaunched(weapon)]);

        // The opponent's palace, charged: it fires at once at the player's things, all
        // known to it this far into the battle.
        let mut game = in_battle();
        game.battle_time = 200.0;
        let enemy = game.units.iter().position(|u| u.owner == 1).unwrap();
        let mut palace = game.units[enemy];
        palace.role = Role::Palace(Faction::Ordos);
        palace.kind = UnitKind::Building;
        palace.id = game.next_unit_id;
        game.next_unit_id += 1;
        game.units.push(palace);
        game.recharges.resize(game.money.len(), None);
        game.recharges[1] = Some(0.0);
        game.take_speeches();
        game.update(0.05);
        assert_eq!(game.combat.launches.len(), 1, "it fires once charged");
        let to = game.combat.launches[0].to;
        assert!(
            game.units
                .iter()
                .any(|u| u.owner == 0 && (u.x - to.0).hypot(u.z - to.2) < 1.0),
            "at something of the player's"
        );
        assert!(
            game.take_speeches()
                .contains(&Speech::SuperweaponIncoming(Superweapon::OrBeamWeapon))
        );
        let left = game.recharge(1).unwrap();
        assert!(
            left > Superweapon::OrBeamWeapon.charge_seconds() - 1.0,
            "and charges again"
        );
    }

    #[test]
    fn what_flees_the_hawk_and_reaches_the_edge_of_the_map_is_gone() {
        let mut game = in_battle();
        let i = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Vehicle)
            .unwrap();
        let id = game.units[i].id;
        game.units[i].strike_with_hawk();
        assert!(
            !game.units[i].is_selectable(0),
            "nobody can tell it anything"
        );
        (game.units[i].x, game.units[i].z) = (10.0, game.units[i].z);
        game.update(0.05);
        assert!(
            game.units.iter().all(|u| u.id != id),
            "over the edge and gone"
        );
    }

    #[test]
    fn the_setup_checkbox_turns_the_superweapon_off_in_a_skirmish() {
        let mut game = in_setup();
        click_widget(&mut game, Action::Toggle(Toggle::Superweapons));
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        pick_superweapon(&mut game);
        assert!(!game.aiming_strike);
    }

    #[test]
    fn enemy_fire_can_now_defeat_the_player() {
        let mut game = in_battle();
        // Set down among them, big buildings would only push them about and keep them from firing.
        game.units
            .retain(|u| !(u.owner == 0 && u.kind == UnitKind::Building));
        // Everyone of the player's stands in the open beside armed enemies, unarmed.
        let enemy = game.units.iter().find(|u| u.owner == 1).copied().unwrap();
        for unit in game.units.iter_mut().filter(|u| u.owner == 0) {
            unit.x = enemy.x + 45.25;
            unit.z = enemy.z + 45.25;
            unit.destination = (unit.x, unit.z);
            unit.cooldown = 100_000.0;
            unit.health = 1.0;
        }
        for _ in 0..200 {
            game.update(0.1);
            if game.outcome.is_some() {
                break;
            }
        }
        assert_eq!(game.outcome, Some(Outcome::Defeat));
        assert!(game.lost.infantry > 0);
    }

    #[test]
    fn a_battle_can_be_won_by_gunfire_with_kills_counted() {
        let mut game = in_setup();
        let ai = slider(&game, SliderId::AiPlayers);
        drag(&mut game, SliderId::AiPlayers, ai.x_of(1));
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        with_bases(&mut game);
        // Nobody fires on these without an order, the drone circles out of reach, and only
        // rockets bring the carryall down, which a rocket trooper may not live to fire.
        game.units.retain(|u| {
            u.owner != 1
                || !(u.kind == UnitKind::Building
                    || matches!(u.role, Role::AtAdp | Role::AdvCarryall))
        });
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        let enemies = game
            .units
            .iter()
            .filter(|u| u.owner == 1 && u.kind == UnitKind::Infantry)
            .count() as i32;
        let target = game
            .units
            .iter()
            .find(|u| u.owner == 1)
            .map(|u| (u.x, u.z))
            .unwrap();
        // Everyone of the player's marches into range together and fires by themselves.
        select_first_group(&mut game);
        units::order_march(
            &mut game.units,
            target,
            battlefield::terrain(game.battle_map),
            &game.teams,
        );
        for _ in 0..3000 {
            game.update(0.05);
            if game.outcome.is_some() {
                break;
            }
        }
        assert_eq!(game.outcome, Some(Outcome::Victory));
        assert_eq!(
            game.killed.infantry,
            enemies + 2,
            "the soldier out of each tower too"
        );
        assert_eq!(game.killed.buildings, 2, "its towers fell too");
    }

    #[test]
    fn nothing_fires_while_the_game_is_paused() {
        let mut game = in_battle();
        let enemy = game.units.iter().find(|u| u.owner == 1).copied().unwrap();
        game.units[0].x = enemy.x + 45.25;
        game.units[0].z = enemy.z + 45.25;
        game.units[0].destination = (game.units[0].x, game.units[0].z);
        let health = game.units[0].health;
        game.handle(Event::KeyDown(Key::Escape));
        game.update(2.0);
        assert_eq!(game.units[0].health, health);
    }

    #[test]
    fn combat_effects_and_poison_all_draw_without_trouble() {
        let mut game = in_battle();
        let (x, z) = (game.camera.x, game.camera.z);
        give_palace(&mut game);
        let palace = *game.units.last().unwrap();
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            let weapon = Superweapon::of(house);
            game.combat.launch_superweapon(weapon, &palace, (x, 0.0, z));
        }
        game.combat.stains.push(crate::weapons::Stain {
            at: (x, 0.0, z),
            age: 0.0,
        });
        for i in 0..game.units.len().min(4) {
            game.units[i].strike_with_hawk();
        }
        for i in 4..game.units.len().min(8) {
            game.units[i].strike_with_chaos();
        }
        for _ in 0..40 {
            game.combat.advance(
                &mut game.units,
                &game.teams,
                battlefield::terrain(game.battle_map),
                0.2,
            );
            assert!(!crate::render::build(&game).is_empty());
        }
        game.combat.blasts.push(crate::weapons::Blast {
            at: (x, 0.0, z),
            radius: 90.51,
            life: 0.5,
        });
        game.combat.beams.push(crate::weapons::Beam {
            from: (x, 45.25, z),
            to: (x + 135.8, 45.25, z),
            life: 0.5,
            repair: false,
        });
        game.combat.beams.push(crate::weapons::Beam {
            from: (x, 45.25, z),
            to: (x + 135.8, 45.25, z),
            life: 0.5,
            repair: true,
        });
        game.combat.flares.push(crate::weapons::Flare {
            at: (x, 45.25, z),
            direction: (1.0, 0.0, 0.0),
            size: 7.0,
            life: 0.5,
        });
        game.units[0].health = 10.0;
        assert!(!crate::render::build(&game).is_empty());
        pick_superweapon(&mut game);
        assert!(game.aiming_strike);
        assert!(!crate::render::build(&game).is_empty());
    }

    #[test]
    fn every_screen_and_battle_state_draws_without_trouble() {
        let check =
            |game: &Game| assert!(!crate::render::build(game).is_empty(), "{:?}", game.screen);
        let mut game = in_menu();
        check(&game);
        click(&mut game, Action::SinglePlayer);
        check(&game);
        let mut battle = in_battle();
        check(&battle);
        battle.handle(Event::KeyDown(Key::Tab));
        check(&battle);
        battle.handle(Event::KeyDown(Key::Tab));
        battle.handle(Event::KeyDown(Key::Pause));
        check(&battle);
        battle.handle(Event::KeyDown(Key::Pause));
        battle.handle(Event::KeyDown(Key::Escape));
        check(&battle);
        battle.handle(Event::KeyDown(Key::Escape));
        win(&mut battle);
        check(&battle);
        battle.handle(Event::KeyDown(Key::Escape));
        assert_eq!(battle.screen, Screen::BattleStats);
        check(&battle);
    }

    #[test]
    fn the_diplomacy_window_fits_every_player() {
        use crate::font::text_width;
        for (w, h) in [
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2880.0, 1800.0),
            (1024.0, 768.0),
            (5120.0, 1440.0),
        ] {
            let (x, y, ww, wh) = stats_rect(w, h);
            assert!(
                x >= 0.0 && y >= 0.0 && x + ww <= w && y + wh <= h,
                "at {w}x{h}"
            );
            let s = ui_scale(h);
            assert!(text_width("AI 7 (Defensive)") * small_text_px(h) < 380.0 * s);
            const {
                assert!(
                    STATS_ROW_TOP + 8.0 * STATS_ROW_STEP <= 760.0,
                    "eight rows fit"
                );
            };
        }
    }

    fn click_hud(game: &mut Game, action: Action) {
        let b = hud::all_buttons(W, H)
            .into_iter()
            .find(|b| b.action == action)
            .unwrap();
        click_at(game, b.x + b.w / 2.0, b.y + b.h / 2.0);
        if matches!(action, Action::BuildCell(_)) {
            game.finish_all_making();
        }
    }

    #[test]
    fn what_comes_off_the_line_is_told_to_the_script_until_it_has_run() {
        use mission::Battle;
        let mut game = in_battle();
        let before = game.next_unit_id;
        click_hud(&mut game, Action::BuildCell(0));
        assert!(game.next_unit_id > before, "a soldier was made");
        assert_eq!(game.constructed(0, None), Some(before));
        assert_eq!(game.constructed(2, None), None, "not another side's");
        game.script = Some(Script::new(&[]));
        game.run_script(1.0);
        assert_eq!(game.constructed(0, None), None, "seen once, then gone");
    }

    #[test]
    fn a_harvester_brought_to_a_new_refinery_is_told_to_the_script_as_delivered() {
        use mission::Battle;
        let mut game = in_battle();
        let terrain = battlefield::terrain(game.battle_map);
        let at = (game.units[0].x, game.units[0].z);
        let color = game.units[0].color;
        let refinery = units::new_building(terrain, at, Role::Refinery, (0, color), 9_999);
        game.units.push(refinery);
        let first = game.next_unit_id;
        game.deliver_harvesters(0.0);
        assert_eq!(
            game.delivered(0),
            Some(first + 1),
            "the harvester, not its carryall"
        );
        assert_eq!(game.delivered(2), None);
        game.script = Some(Script::new(&[]));
        game.run_script(1.0);
        assert_eq!(game.delivered(0), None, "gone once the script has run");
    }

    #[test]
    fn an_infected_soldier_is_gone_and_a_contaminator_of_the_scripts_side_stands_there() {
        let mut game = in_battle();
        let host = *game
            .units
            .iter()
            .find(|u| u.owner == 0 && !u.kind.is_building())
            .unwrap();
        while game.script_sides < 2 {
            mission::Battle::new_side(&mut game);
        }
        let side = game.side_owner(2).unwrap();
        let what = (Role::TlContaminator, Faction::Harkonnen);
        let new = game.turn_out(host.id, what, 2, side).unwrap();
        assert!(
            game.units.iter().all(|u| u.id != host.id),
            "gone, without a wreck"
        );
        let made = game.units.iter().find(|u| u.id == new).unwrap();
        assert_eq!((made.role, made.owner), (Role::TlContaminator, side.0));
        assert!(
            (made.x - host.x).hypot(made.z - host.z) < 50.0,
            "where it stood"
        );
        assert!(game.script_side_of.contains(&(new, 2)));
    }

    #[test]
    fn a_unit_a_script_had_made_joins_the_side_it_was_made_for() {
        let mut game = in_battle();
        on_side(&mut game, 1, 3);
        let (owner, _) = game.side_owner(3).unwrap();
        // Its owner's factories with it.
        for unit in game.units.iter_mut().filter(|u| u.owner == 1) {
            unit.owner = owner;
        }
        let role = units::every_role()
            .find(|&role| units::start_making(&mut game.units, role, owner, None))
            .expect("a factory of the side's makes something");
        game.script_building.push((3, role));
        game.finish_all_making();
        let made = game.units.iter().rev().find(|u| u.role == role).unwrap().id;
        assert!(game.script_side_of.contains(&(made, 3)));
        assert!(game.script_building.is_empty());
    }

    #[test]
    fn a_scripts_cash_crate_pays_a_thousand_to_whoever_reaches_it() {
        use mission::Battle;
        let mut game = in_battle();
        game.skirmish.crates = false;
        let finder = game
            .units
            .iter()
            .find(|u| u.owner == 0 && matches!(u.kind, UnitKind::Infantry | UnitKind::Vehicle))
            .unwrap();
        let at = (finder.x, finder.z);
        let before = game.player_money();
        game.new_crate(at, None);
        assert_eq!(
            game.crates.last().unwrap().left,
            400.0,
            "the rules' Lifespan"
        );
        game.drop_crates(0.05);
        assert_eq!(game.player_money(), before + 1000);
    }

    #[test]
    fn what_hurt_the_players_things_is_told_to_the_script_until_it_has_run() {
        use mission::Battle;
        let mut game = in_battle();
        let mine = game.units.iter().position(|u| u.owner == 0).unwrap();
        game.units[mine].attacked_by = Some(4242);
        game.note_attacks();
        assert!(game.attacked(Some(4242), 0));
        assert!(!game.attacked(Some(4242), 2), "not another side");
        assert_eq!(game.units[mine].attacked_by, None, "noted once");
        game.script = Some(Script::new(&[]));
        game.run_script(1.0);
        assert!(
            !game.attacked(Some(4242), 0),
            "gone once the script has run"
        );
    }

    #[test]
    fn a_scripts_timer_reads_in_hours_minutes_and_seconds_until_taken_away() {
        use mission::Battle;
        let mut game = in_battle();
        assert_eq!(game.timer_text(), None);
        game.timer(Some(3725));
        assert_eq!(game.timer_text().as_deref(), Some(" 1:02:05"));
        game.timer(Some(59));
        assert_eq!(game.timer_text().as_deref(), Some(" 0:00:59"));
        game.timer(None);
        assert_eq!(game.timer_text(), None);
    }

    #[test]
    fn build_tabs_switch_and_a_new_battle_starts_on_infantry() {
        let mut game = in_battle();
        assert_eq!(game.build_tab, BuildTab::Infantry);
        for tab in [
            BuildTab::Vehicles,
            BuildTab::Buildings,
            BuildTab::Infantry,
            BuildTab::Buildings,
        ] {
            click_hud(&mut game, Action::BuildTab(tab));
            assert_eq!(game.build_tab, tab);
        }
        leave_battle(&mut game);
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        assert_eq!(game.build_tab, BuildTab::Infantry);
    }

    #[test]
    fn the_build_bar_turns_to_the_only_tab_with_something_on_it() {
        let mut game = in_battle();
        let player = game.player;
        game.units
            .retain(|u| u.owner != player || u.role == Role::Mcv);
        assert!(game.tab_enabled(BuildTab::Buildings));
        assert!(!game.tab_enabled(BuildTab::Infantry));
        game.update(0.04);
        assert_eq!(game.build_tab, BuildTab::Buildings);
    }

    #[test]
    fn only_the_shown_tabs_symbol_turns_from_when_it_was_shown() {
        let mut game = in_battle();
        game.update(1.0);
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        game.update(0.5);
        let turned = game.tab_turned(BuildTab::Vehicles);
        assert!(turned > 0.0 && turned <= 0.5, "{turned}");
        assert_eq!(game.tab_turned(BuildTab::Infantry), 0.0);
    }

    #[test]
    fn every_sidebar_button_lights_up_takes_a_click_and_stays_in_the_battle() {
        let mut game = in_battle();
        for b in hud::command_buttons(W, H)
            .into_iter()
            .chain(hud::grid_cells(W, H))
        {
            game.handle(Event::MouseMove(b.x + 1.0, b.y + 1.0));
            assert_eq!(game.hovered(), Some(b.action));
            game.handle(Event::MouseDown);
            game.handle(Event::MouseUp);
            assert_eq!(game.screen, Screen::InGame);
        }
        assert_eq!(
            game.build_tab,
            BuildTab::Starport,
            "the last wide one clicked"
        );
        assert_eq!(game.outcome, None, "one click on Retreat only asks");
    }

    #[test]
    fn the_sidebar_is_inactive_behind_the_menu_and_while_key_paused() {
        let tab = hud::build_tabs(W, H)[1];
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Pause));
        click_at(&mut game, tab.x + 1.0, tab.y + 1.0);
        assert_eq!(game.build_tab, BuildTab::Infantry);

        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Escape));
        click_at(&mut game, tab.x + 1.0, tab.y + 1.0);
        assert_eq!(game.build_tab, BuildTab::Infantry);
    }

    #[test]
    fn the_sidebar_and_minimap_keep_their_clicks_apart() {
        let mut game = in_battle();
        let start = game.camera;
        click_hud(&mut game, Action::HudSmall(2));
        click_hud(&mut game, Action::BuildCell(14));
        assert_eq!(game.camera, start);
    }

    #[test]
    fn skirmish_players_all_start_with_the_chosen_money() {
        let mut game = in_setup();
        let money = slider(&game, SliderId::Money);
        drag(&mut game, SliderId::Money, money.x_of(7500));
        let ai = slider(&game, SliderId::AiPlayers);
        drag(&mut game, SliderId::AiPlayers, ai.x_of(4));
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        assert_eq!(game.player_money(), 7500);
        let rows = game.stats_rows();
        assert_eq!(rows.len(), 5);
        for row in rows {
            assert_eq!(row.money, 7500, "{}", row.name);
        }
    }

    #[test]
    fn tutorial_money_does_not_come_from_the_skirmish_setup() {
        let mut game = in_setup();
        let money = slider(&game, SliderId::Money);
        drag(&mut game, SliderId::Money, money.x_of(500));
        click(&mut game, Action::Back);
        click(&mut game, Action::Tutorial);
        assert_eq!(game.player_money(), DEFAULT_BATTLE_MONEY);
        assert_eq!(game.stats_rows()[0].money, DEFAULT_BATTLE_MONEY);
    }

    fn chat_texts(game: &Game) -> Vec<&str> {
        game.chat.iter().map(|line| line.text.as_str()).collect()
    }

    #[test]
    fn nothing_is_posted_until_something_happens() {
        let mut game = in_battle();
        for _ in 0..20 {
            game.update(1.0);
        }
        assert!(chat_texts(&game).is_empty(), "{:?}", chat_texts(&game));
    }

    #[test]
    fn a_new_unit_reports_it_is_ready() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildCell(2));
        assert_eq!(chat_texts(&game), ["Sniper ready"]);
    }

    #[test]
    fn losing_a_unit_or_building_reports_it_but_killing_one_does_not() {
        let mut game = in_battle();
        let tower = tower_of(&game, 0);
        game.units[tower].alive = false;
        game.update(0.01);
        assert_eq!(chat_texts(&game), ["Rocket Turret lost"]);

        let mut game = in_battle();
        let enemy = game.units.iter().position(|u| u.owner == 1).unwrap();
        game.units[enemy].alive = false;
        game.update(0.01);
        assert!(chat_texts(&game).is_empty());
    }

    /// Leaves an owner one unit of each of these kinds, all else of it gone, and lets the game
    /// notice.
    fn leave_only(game: &mut Game, owner: usize, roles: &[Role]) {
        let like = *game.units.iter().find(|u| u.owner == owner).unwrap();
        game.units.retain(|u| u.owner != owner);
        for &role in roles {
            let mut unit = like;
            (unit.id, unit.role, unit.kind) = (game.next_unit_id, role, role.kind());
            game.next_unit_id += 1;
            game.units.push(unit);
        }
        game.update(0.01);
    }

    #[test]
    fn what_the_rules_leave_out_keeps_no_side_in_a_skirmish_and_dies_with_it() {
        let mut game = in_battle();
        leave_only(&mut game, 1, &[Role::Harvester, Role::Engineer]);
        assert!(!game.is_defeated(1), "an engineer does keep it");
        leave_only(&mut game, 1, &[Role::HkAdp]);
        assert!(!game.is_defeated(1), "the one drone the rules do not mark");
        let left_out = [
            Role::Harvester,
            Role::Carryall,
            Role::AdvCarryall,
            Role::Scout,
            Role::HkGunship,
            Role::AtOrni,
            Role::OrEits,
            Role::Windtrap,
        ];
        leave_only(&mut game, 1, &left_out);
        assert!(game.is_defeated(1));
        game.update(0.01);
        assert!(!game.units.iter().any(|u| u.owner == 1), "all of it dies");
    }

    #[test]
    fn a_side_in_a_territorys_battle_stands_by_its_buildings_and_mcv_alone() {
        let mut game = Game::new(1280.0, 800.0);
        assert!(game.play_mission("ORP3D30TL"));
        game.update(LOADING_SECONDS);
        assert_eq!(game.outcome, None);
        leave_only(&mut game, 1, &[Role::Mcv]);
        assert_eq!(game.outcome, None);
        leave_only(&mut game, 1, &[Role::HkAssault, Role::HkTrooper]);
        assert_eq!(game.outcome, Some(Outcome::Victory));
        game.update(0.01);
        assert!(!game.units.iter().any(|u| u.owner == 1), "all of it dies");
    }

    #[test]
    fn a_side_with_nothing_left_is_reported_defeated_once() {
        let mut game = in_battle();
        kill_owners(&mut game, &[1]);
        let name = game.stats_rows()[1].name.clone();
        assert_eq!(chat_texts(&game), [format!("{name} defeated")]);
        game.update(0.01);
        assert_eq!(chat_texts(&game).len(), 1, "only once");
    }

    #[test]
    fn diplomacy_knows_who_is_defeated_and_that_stays_so() {
        let mut game = in_battle();
        assert!(!game.is_defeated(1), "nobody has lost anything yet");
        kill_owners(&mut game, &[1]);
        assert!(game.is_defeated(1));
        assert!(!game.is_defeated(0));
        game.update(0.01);
        assert!(game.is_defeated(1));
    }

    #[test]
    fn the_player_is_reported_defeated_too() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildCell(0));
        game.units.retain(|u| u.owner != 0 || u.role == Role::Scout);
        game.chat.clear();
        kill_owners(&mut game, &[0]);
        let name = game.stats_rows()[0].name.clone();
        assert_eq!(
            chat_texts(&game),
            ["Scout lost".to_string(), format!("{name} defeated")]
        );
    }

    #[test]
    fn the_superweapon_reports_ready_when_it_has_recharged_and_not_before() {
        let mut game = in_battle();
        give_palace(&mut game);
        let weapon = game.superweapon().unwrap();
        game.update(1.0);
        assert!(chat_texts(&game).is_empty(), "it starts empty");

        game.recharges[0] = Some(2.0);
        game.update(1.0);
        assert!(chat_texts(&game).is_empty(), "still recharging");
        game.update(1.5);
        assert_eq!(chat_texts(&game), [format!("{} ready", weapon.name())]);
        game.update(1.0);
        assert_eq!(chat_texts(&game).len(), 1, "only once");
    }

    #[test]
    fn a_turned_off_superweapon_never_reports_ready() {
        let mut game = in_battle();
        game.skirmish.superweapons = false;
        give_palace(&mut game);
        game.recharges = vec![Some(1.0)];
        game.update(2.0);
        assert!(chat_texts(&game).is_empty());
    }

    #[test]
    fn chat_keeps_only_the_last_few_lines_and_they_age_away() {
        let mut game = in_battle();
        for _ in 0..hud::CHAT_LINES + 2 {
            click_hud(&mut game, Action::BuildCell(0));
        }
        assert_eq!(game.chat.len(), hud::CHAT_LINES);
        game.update(CHAT_SECONDS - 1.0);
        assert_eq!(game.chat.len(), hud::CHAT_LINES, "still there");
        game.update(2.0);
        assert!(game.chat.is_empty(), "gone");
    }

    #[test]
    fn chat_stands_still_while_paused_and_clears_for_a_new_battle() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildCell(0));
        let before = game.chat.clone();
        game.handle(Event::KeyDown(Key::Pause));
        game.update(CHAT_SECONDS * 2.0);
        assert_eq!(game.chat, before);
        game.handle(Event::KeyDown(Key::Pause));
        leave_battle(&mut game);
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        assert!(game.chat.is_empty());
    }

    /// How many units the player's first group has, not counting its towers, which a box
    /// leaves out.
    const FIRST_GROUP: usize = 16;

    fn selected_count(game: &Game) -> usize {
        game.units.iter().filter(|u| u.selected).count()
    }

    fn drag_select(game: &mut Game, from: (f32, f32), to: (f32, f32)) {
        game.handle(Event::MouseMove(from.0, from.1));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(to.0, to.1));
        game.handle(Event::MouseUp);
    }

    /// A box around the player's first group, which starts at the middle of the screen. A
    /// box picks what is in the rectangle on the ground between its corners, so it is dragged
    /// between the corners of the group's own rectangle there, with room to spare.
    fn around_first_group() -> ((f32, f32), (f32, f32)) {
        let [north_west, _, south_east, _] = first_group_corners();
        (north_west, south_east)
    }

    /// Where the corners of the player's first group's rectangle on the ground, with room to
    /// spare, are seen: going round it from its least across and down.
    fn first_group_corners() -> [(f32, f32); 4] {
        const ROOM: f32 = 30.0;
        let game = in_battle();
        let view = game.view();
        let terrain = battlefield::terrain(game.battle_map);
        let near = |u: &&Unit| (u.x - game.camera.x).hypot(u.z - game.camera.z) < 600.0;
        let on_ground: Vec<(f32, f32)> = game
            .units
            .iter()
            .filter(|u| u.owner == 0 && u.is_selected_in_groups(0) && !u.kind.is_building())
            .filter(near)
            .map(|u| game.camera.across_and_down(u.x, u.z))
            .collect();
        let least =
            |pick: fn(&(f32, f32)) -> f32| on_ground.iter().map(pick).fold(f32::MAX, f32::min);
        let most =
            |pick: fn(&(f32, f32)) -> f32| on_ground.iter().map(pick).fold(f32::MIN, f32::max);
        let corner = |across: f32, down: f32| {
            let (x, z) = game.camera.world_at_across_and_down(across, down);
            view.project(x, terrain.height_at(x, z), z).unwrap()
        };
        let (west, north) = (least(|p| p.0) - ROOM, least(|p| p.1) - ROOM);
        let (east, south) = (most(|p| p.0) + ROOM, most(|p| p.1) + ROOM);
        [
            corner(west, north),
            corner(east, north),
            corner(east, south),
            corner(west, south),
        ]
    }

    #[test]
    fn a_box_selects_the_players_units_inside_it() {
        let mut game = in_battle();
        let (from, to) = around_first_group();
        drag_select(&mut game, from, to);
        assert_eq!(
            selected_count(&game),
            FIRST_GROUP,
            "the first group, not the far one"
        );
        assert!(
            game.selection_ground().is_none(),
            "the box ends with the release"
        );
    }

    fn first_plane(game: &Game) -> usize {
        game.units
            .iter()
            .position(|u| u.kind == UnitKind::Aircraft)
            .unwrap()
    }

    #[test]
    fn a_box_around_an_aircraft_as_seen_selects_it_as_does_one_around_its_shadow() {
        let game = in_battle();
        let plane = game.units[first_plane(&game)];
        let view = game.view();
        let (x, y, z) = plane.center();
        let seen = view.project(x, y, z).unwrap();
        let shadow = view.project(plane.x, plane.y, plane.z).unwrap();
        assert!(seen.1 < shadow.1 - 40.0, "it appears well above its shadow");
        for around in [seen, shadow] {
            let mut game = in_battle();
            drag_select(
                &mut game,
                (around.0 - 30.0, around.1 - 30.0),
                (around.0 + 30.0, around.1 + 30.0),
            );
            assert!(game.units[first_plane(&game)].selected, "around {around:?}");
        }
    }

    #[test]
    fn clicking_where_an_aircraft_appears_selects_it_and_it_can_then_be_sent() {
        let mut game = in_battle();
        let index = first_plane(&game);
        let (x, y, z) = game.units[index].center();
        let (px, py) = game.view().project(x, y, z).unwrap();
        click_at(&mut game, px, py);
        assert!(game.units[index].selected);
        assert_eq!(selected_count(&game), 1);

        let (x, y) = clear_spot_on_screen();
        click_at(&mut game, x, y);
        assert!(game.units[index].is_moving(), "sent there");
    }

    /// The lights of a frame but those of searchlights, which shine on whatever burns.
    fn burning_lights(frame: &crate::platform::Frame) -> Vec<crate::platform::PointLight> {
        frame
            .lights
            .iter()
            .filter(|light| light.color != crate::render::SEARCHLIGHT_COLOR)
            .copied()
            .collect()
    }

    #[test]
    fn a_blast_gives_the_backend_a_light_and_what_is_in_the_air_casts_a_shadow() {
        let mut game = in_battle();
        assert!(burning_lights(&crate::render::build_frame(&game)).is_empty());
        let (x, y, z) = game.units[0].center();
        game.combat.explode((x, y, z), 45.25);
        let frame = crate::render::build_frame(&game);
        assert_eq!(burning_lights(&frame).len(), 1);
        assert_eq!(burning_lights(&frame)[0].place[0], x);
        for _ in 0..crate::platform::MAX_LIGHTS * 2 {
            game.combat.explode((x, y, z), 45.25);
        }
        let many = burning_lights(&crate::render::build_frame(&game)).len();
        assert_eq!(many, crate::platform::MAX_LIGHTS);
    }

    #[test]
    fn every_house_has_the_discs_picture_for_all_it_builds_but_the_ordos_landing_pad() {
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            let game = in_battle_as(house);
            for tab in [BuildTab::Infantry, BuildTab::Vehicles, BuildTab::Buildings] {
                for role in (0..hud::grid_cells(W, H).len()).filter_map(|i| game.build_role(tab, i))
                {
                    let missing = house == Faction::Ordos && role == Role::Helipad;
                    assert_eq!(
                        crate::render::names_icon(role, house),
                        !missing,
                        "{house:?} {role:?}"
                    );
                }
            }
            for ally in [
                Ally::Tleilaxu,
                Ally::Ix,
                Ally::Guild,
                Ally::Fremen,
                Ally::Sardaukar,
            ] {
                let roles = [ally.main_building(), ally.unit(), ally.upgraded_unit()];
                for role in roles.into_iter().flatten() {
                    assert!(crate::render::names_icon(role, house), "{house:?} {role:?}");
                }
            }
        }
    }

    #[test]
    fn the_large_windtrap_and_the_smelter_are_built_only_when_asked_for() {
        let mut game = in_battle();
        let both = [Role::LaWindtrap, Role::Smelter];
        for role in both {
            assert!(!offers(&game, BuildTab::Buildings, role), "{role:?}");
        }
        game.cut_buildings = both.to_vec();
        for role in both {
            assert!(offers(&game, BuildTab::Buildings, role), "{role:?}");
            game.site = Site::Placing(role);
            let (x, y) = buildable_spot_on_screen(&mut game);
            click_at(&mut game, x, y);
            let built = game.units.last().unwrap();
            assert_eq!((built.role, built.owner), (role, 0));
        }
        assert_eq!(Role::LaWindtrap.power_made(), 500);
        assert_eq!(Role::Smelter.power_used(), 30);
    }

    #[test]
    fn a_landing_pad_is_built_from_the_buildings_menu_and_every_side_starts_with_one() {
        let mut game = in_battle();
        assert!(offers(&game, BuildTab::Buildings, Role::Helipad));
        for owner in 0..game.teams.len() {
            assert!(
                game.units
                    .iter()
                    .any(|u| u.owner == owner && u.role == Role::Helipad),
                "owner {owner}"
            );
        }
        let pad = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Helipad)
            .unwrap();
        game.units[pad].selected = true;
        units::set_gathering(&mut game.units, (0.0, 1810.0));
        assert_eq!(game.units[pad].gathering, None, "it makes nothing to send");
    }

    #[test]
    fn what_is_badly_damaged_burns_with_a_light_and_flames() {
        let mut game = in_battle();
        game.fog = None;
        let before = crate::render::build_frame(&game);
        assert!(burning_lights(&before).is_empty());
        let tank = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Vehicle)
            .unwrap();
        game.units[tank].health = game.units[tank].max_health() * 0.5;
        assert!(
            burning_lights(&crate::render::build_frame(&game)).is_empty(),
            "not burning yet"
        );
        game.units[tank].health = game.units[tank].max_health() * 0.2;
        let burning = crate::render::build_frame(&game);
        assert_eq!(burning_lights(&burning).len(), 1);
        assert!(burning.effects.len() > before.effects.len(), "flames");
    }

    #[test]
    fn a_machine_short_of_rockets_shows_what_it_has_left_and_a_full_one_does_not() {
        let mut game = in_battle();
        game.units
            .retain(|u| u.owner != 0 || u.kind != UnitKind::Aircraft);
        let id = game.next_unit_id;
        let terrain = battlefield::terrain(game.battle_map);
        let side = (0, game.stats_rows()[0].color);
        let mut machine =
            units::new_building(terrain, battlefield::MAP_MIDDLE, Role::AtOrni, side, id);
        machine.selected = true;
        game.units.push(machine);
        let full = crate::render::build(&game).len();
        game.units.last_mut().unwrap().rockets_fired = 3;
        assert!(crate::render::build(&game).len() > full);
    }

    /// Adds an enemy tank where the player's second group stands, and returns where it is.
    fn enemy_tank_in(game: &mut Game) -> usize {
        let id = game.next_unit_id;
        game.next_unit_id += 1;
        let terrain = battlefield::terrain(game.battle_map);
        let at = terrain
            .nearest_walkable(
                battlefield::Going::Driving,
                (battlefield::MAP_MIDDLE.0 + 181.0, battlefield::MAP_MIDDLE.1),
            )
            .unwrap();
        let tank = units::new_building(terrain, at, Role::HkAssault, (1, TeamColor::Red), id);
        game.units.push(tank);
        game.units.len() - 1
    }

    #[test]
    fn a_click_on_an_enemy_vehicle_with_a_carryall_selected_sends_it_to_steal_it() {
        let mut game = in_battle();
        game.fog = None;
        let carryall = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::AdvCarryall)
            .unwrap();
        let enemy = enemy_tank_in(&mut game);
        game.camera.x = game.units[enemy].x;
        game.camera.z = game.units[enemy].z;
        let unit = game.units[enemy];
        let (x, y) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.units[carryall].selected = true;
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::Carry);
        click_at(&mut game, x, y);
        assert_eq!(
            game.units[carryall].target,
            Some(crate::units::Target::Unit(unit.id))
        );
    }

    #[test]
    fn a_stolen_vehicle_draws_with_cables_while_held_and_while_hanging() {
        let mut game = in_battle();
        let carryall = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::AdvCarryall)
            .unwrap();
        let carrier = game.units[carryall].id;
        let enemy = enemy_tank_in(&mut game);
        // Cables are the only thing of their color.
        let cables = |game: &Game| {
            let frame = crate::render::build_frame(game);
            let is_cable = |v: &&crate::platform::WorldVertex| (v.r, v.g, v.b) == (0.1, 0.1, 0.1);
            frame.objects.iter().filter(is_cable).count()
        };
        assert_eq!(cables(&game), 0);
        game.units[enemy].theft = Some(crate::units::Theft {
            carrier,
            struggle: 3.0,
        });
        let held = cables(&game);
        assert!(held > 0, "two cables");
        game.units[enemy].theft = Some(crate::units::Theft {
            carrier,
            struggle: 0.0,
        });
        game.units[enemy].altitude = 45.25;
        assert!(cables(&game) > 0, "still hanging on them");
    }

    #[test]
    fn gunfire_lights_what_is_around_it() {
        let mut game = in_battle();
        game.fog = None;
        let (x, y, z) = game.units[0].center();
        let before = crate::render::build_frame(&game);
        game.combat.flares.push(crate::weapons::Flare {
            at: (x, y, z),
            direction: (1.0, 0.0, 0.0),
            size: 16.0,
            life: 1.0,
        });
        let after = crate::render::build_frame(&game);
        assert_eq!(after.lights.len(), before.lights.len() + 1);
    }

    #[test]
    fn a_skirmish_starts_with_the_camera_on_the_players_base_away_from_the_middle() {
        let mut game = in_setup();
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        assert!(!crate::render::build(&game).is_empty());
        let player = *game.units.iter().find(|u| u.owner == 0).unwrap();
        assert_eq!(game.home(), (player.x, player.z));
        assert_eq!((game.camera.x, game.camera.z), (player.x, player.z));
        let (middle_x, middle_z) = battlefield::MAP_MIDDLE;
        assert!(
            (player.x - middle_x).hypot(player.z - middle_z) > 1810.0,
            "not in the middle: {player:?}"
        );
    }

    /// A battle with the cursor over open ground, and nothing selected.
    fn cursor_on_open_ground() -> Game {
        let mut game = in_battle();
        game.units.iter_mut().for_each(|u| u.selected = false);
        let (x, y) = clear_spot_on_screen();
        game.handle(Event::MouseMove(x, y));
        game
    }

    #[test]
    fn the_cursor_shows_where_the_selected_would_go_only_when_a_click_would_send_them() {
        let mut game = cursor_on_open_ground();
        assert_eq!(game.cursor_look(), CursorLook::Arrow, "nothing selected");

        let soldier = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Infantry)
            .unwrap();
        game.units[soldier].selected = true;
        assert_eq!(game.cursor_look(), CursorLook::Move);
        assert!(!game.cursor_means_attack());

        // A click on open ground then does what the cursor said.
        let (x, y) = game.mouse;
        click_at(&mut game, x, y);
        assert!(game.units[soldier].is_moving());

        // Over the HUD it is an arrow again.
        let button = hud::all_buttons(W, H)[0];
        game.handle(Event::MouseMove(button.x + 1.0, button.y + 1.0));
        assert_eq!(game.cursor_look(), CursorLook::Arrow);
    }

    #[test]
    fn what_cannot_go_anywhere_shows_no_move_cursor_but_a_building_setting_its_point_does() {
        let selecting = |wanted: fn(&Unit) -> bool| {
            let mut game = cursor_on_open_ground();
            let chosen = game.units.iter().position(|u| u.owner == 0 && wanted(u));
            game.units[chosen.unwrap()].selected = true;
            game.cursor_look()
        };
        assert_eq!(selecting(|u| u.kind == UnitKind::Tower), CursorLook::Arrow);
        assert_eq!(selecting(|u| u.role == Role::Helipad), CursorLook::Arrow);
        assert_eq!(selecting(|u| u.role == Role::Factory), CursorLook::Move);
        assert_eq!(selecting(|u| u.kind == UnitKind::Vehicle), CursorLook::Move);
    }

    #[test]
    fn an_aircraft_barely_killed_falls_and_one_killed_hard_blows_apart_in_the_air() {
        let plane = |game: &Game| {
            game.units
                .iter()
                .position(|u| u.owner == 0 && u.kind == UnitKind::Aircraft && u.altitude > 0.0)
                .unwrap()
        };
        let mut game = in_battle();
        let barely = plane(&game);
        game.units[barely].health = -1.0;
        game.units[barely].alive = false;
        game.update(0.01);
        assert_eq!(game.combat.wrecks.len(), 1, "it falls");
        assert!(game.combat.blasts.is_empty(), "with no blast yet");
        assert_eq!(game.lost.aircraft, 1, "and is lost already");

        let mut game = in_battle();
        let hard = plane(&game);
        game.units[hard].health = -game.units[hard].max_health();
        game.units[hard].alive = false;
        game.update(0.01);
        assert!(game.combat.wrecks.is_empty());
        assert_eq!(game.combat.bursts.len(), 1, "it blows apart");
        assert_eq!(game.combat.bursts[0].explosion, units::Explosion::Aerial);
    }

    /// A Kindjal infantry of the player's on open ground, as yet unselected, and the cursor over it.
    fn at_kindjal_under_cursor() -> (Game, usize) {
        let mut game = in_battle();
        game.units.iter_mut().for_each(|u| u.selected = false);
        game.units
            .retain(|u| u.owner != 0 || u.kind != UnitKind::Infantry);
        let (x, y) = clear_spot_on_screen();
        let spot = game.view().ground_at(x, y).unwrap();
        let terrain = battlefield::terrain(game.battle_map);
        let side = (0, game.stats_rows()[0].color);
        let id = game.next_unit_id;
        game.next_unit_id += 1;
        let soldier = units::new_building(terrain, spot, Role::AtKindjal, side, id);
        game.units.push(soldier);
        let index = game.units.len() - 1;
        let (px, py) = game
            .view()
            .project(soldier.x, soldier.pick_height(), soldier.z)
            .unwrap();
        game.handle(Event::MouseMove(px, py));
        (game, index)
    }

    #[test]
    fn a_kindjal_says_it_deploys_and_packs_up_by_key_and_by_its_cursor() {
        let (mut game, kindjal) = at_kindjal_under_cursor();
        game.units[kindjal].selected = true;
        game.take_reply();
        let speakers = vec![(Role::AtKindjal, Faction::Atreides)];
        game.handle(Event::KeyDown(Key::Char('d')));
        assert!(game.units[kindjal].deployed);
        assert_eq!(game.take_reply(), Some((Said::Deploying, speakers.clone())));
        game.handle(Event::KeyDown(Key::Char('d')));
        assert_eq!(game.take_reply(), Some((Said::PackingUp, speakers.clone())));
        assert_eq!(game.cursor_look(), CursorLook::Deploy);
        game.handle(Event::MouseDown);
        game.handle(Event::MouseUp);
        assert!(game.units[kindjal].deployed);
        assert_eq!(game.take_reply(), Some((Said::Deploying, speakers)));
    }

    #[test]
    fn soldiers_board_an_apc_with_their_own_cursor_get_out_on_deploy_and_die_with_it() {
        let (mut game, apc) = at_kindjal_under_cursor();
        game.units[apc].role = Role::AtApc;
        game.units[apc].kind = UnitKind::Vehicle;
        let (x, y) = game.mouse;
        let terrain = battlefield::terrain(game.battle_map);
        let side = (0, game.stats_rows()[0].color);
        let near = beside((game.units[apc].x, game.units[apc].z), 90.51);
        let id = game.next_unit_id;
        game.next_unit_id += 1;
        let mut soldier = units::new_building(terrain, near, Role::AtInfantry, side, id);
        soldier.selected = true;
        game.units.push(soldier);
        assert_eq!(game.cursor_look(), CursorLook::Board);
        click_at(&mut game, x, y);
        for _ in 0..100 {
            game.update(0.05);
        }
        assert!(
            game.units.iter().all(|u| u.id != id),
            "on board, out of sight"
        );
        let apc = game
            .units
            .iter()
            .position(|u| u.role == Role::AtApc)
            .unwrap();
        game.units[apc].selected = true;
        assert_eq!(game.cursor_look(), CursorLook::Deploy);
        click_at(&mut game, x, y);
        assert!(game.units.iter().any(|u| u.id == id), "out again");

        game.units.retain(|u| u.id != id);
        game.units[apc].passengers[0] = Some(units::Passenger::for_test(Role::AtInfantry));
        let lost = game.lost.infantry;
        game.units[apc].alive = false;
        game.update(0.01);
        assert_eq!(game.lost.infantry, lost + 1, "the passenger died with it");
    }

    #[test]
    fn hovering_a_selected_deployable_unit_shows_what_a_click_would_do_and_a_click_does_it() {
        let (mut game, soldier) = at_kindjal_under_cursor();
        assert_eq!(game.cursor_look(), CursorLook::Arrow, "not selected yet");
        game.units[soldier].selected = true;
        assert_eq!(game.cursor_look(), CursorLook::Deploy);
        let (x, y) = game.mouse;
        click_at(&mut game, x, y);
        assert!(game.units[soldier].deployed);
        assert_eq!(
            game.units[soldier].weapon,
            crate::weapons::WeaponKind::Cannon
        );
        assert!(game.units[soldier].selected, "it stays selected");
        assert_eq!(game.cursor_look(), CursorLook::Undeploy);
        click_at(&mut game, x, y);
        assert!(!game.units[soldier].deployed);
        assert_eq!(game.cursor_look(), CursorLook::Deploy);
    }

    #[test]
    fn two_clicks_on_a_deployable_unit_not_yet_selected_deploy_it_and_two_more_bring_it_back() {
        let (mut game, soldier) = at_kindjal_under_cursor();
        let (x, y) = game.mouse;
        click_at(&mut game, x, y);
        assert!(game.units[soldier].selected);
        assert!(!game.units[soldier].deployed, "the first only selects it");
        click_at(&mut game, x, y);
        assert!(game.units[soldier].deployed);

        game.units[soldier].selected = false;
        click_at(&mut game, x, y);
        assert!(game.units[soldier].deployed, "the first only selects it");
        click_at(&mut game, x, y);
        assert!(!game.units[soldier].deployed);
    }

    #[test]
    fn hovering_what_cannot_deploy_shows_no_deploy_cursor_and_a_click_on_it_still_picks_it() {
        let mut game = in_battle();
        game.units.iter_mut().for_each(|u| u.selected = false);
        let tank = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Vehicle)
            .unwrap();
        game.units[tank].selected = true;
        let unit = game.units[tank];
        let (x, y) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::Arrow);
        click_at(&mut game, x, y);
        assert!(game.units[tank].selected);
        assert!(!game.units[tank].deployed);
    }

    #[test]
    fn a_selected_building_shows_a_red_flag_on_its_gathering_point_as_well_as_the_line() {
        let red = |game: &Game| {
            crate::render::build_frame(game)
                .objects
                .iter()
                .filter(|v| v.r > 0.9 && v.g < 0.2 && v.b < 0.2)
                .map(|v| (v.x, v.z))
                .collect::<Vec<_>>()
        };
        let mut game = in_battle();
        game.units.iter_mut().for_each(|u| u.selected = false);
        let barracks = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Barracks)
            .unwrap();
        game.units.retain(|u| u.owner == 0 || !u.role.makes_units());
        let others = red(&game).len();
        game.units[barracks].gathering = Some((135.8, 3168.0));
        assert_eq!(red(&game).len(), others, "only while it is selected");

        game.units[barracks].selected = true;
        let flag = red(&game);
        assert_eq!(flag.len(), others + 3, "one triangle");
        assert!(
            flag.iter().any(|&(x, z)| (x, z) == (135.8, 3168.0)),
            "at the point"
        );
        assert!(line_vertices(&game, crate::render::ORDER_LINE) > 0);

        game.units[barracks].gathering = None;
        assert_eq!(red(&game).len(), others);
    }

    #[test]
    fn nothing_of_the_world_is_drawn_outside_a_battle() {
        let game = Game::new(W, H);
        let frame = crate::render::build_frame(&game);
        assert!(frame.ground.is_empty() && frame.objects.is_empty() && frame.lights.is_empty());
    }

    #[test]
    fn statistics_count_aircraft_on_their_own() {
        let mut game = in_battle();
        let planes = game
            .units
            .iter()
            .filter(|u| u.owner == 0 && u.kind == UnitKind::Aircraft)
            .count() as i32;
        for unit in game
            .units
            .iter_mut()
            .filter(|u| u.owner == 0 && u.kind == UnitKind::Aircraft)
        {
            unit.alive = false;
        }
        game.update(0.01);
        assert_eq!(game.lost.aircraft, planes);
        assert_eq!(game.lost.infantry + game.lost.vehicles, 0);
    }

    fn shift_drag_select(game: &mut Game, from: (f32, f32), to: (f32, f32)) {
        game.handle(Event::MouseMove(from.0, from.1));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(to.0, to.1));
        game.handle(Event::ShiftMouseUp);
    }

    fn infantry_on_screen(game: &Game, skip: usize) -> (usize, (f32, f32)) {
        let (index, unit) = game
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.owner == 0 && u.kind == UnitKind::Infantry)
            .nth(skip)
            .unwrap();
        (
            index,
            game.view()
                .project(unit.x, unit.y + units::HEIGHT / 2.0, unit.z)
                .unwrap(),
        )
    }

    /// Puts an enemy on screen beside the first group and says where to point at it.
    /// The point this far to the right of another one on the screen, or to its left if it is
    /// less than nothing.
    fn beside((x, z): (f32, f32), right: f32) -> (f32, f32) {
        let (dx, dz) = battlefield::world_at_across_and_down(right, 0.0);
        (x + dx, z + dz)
    }

    fn enemy_beside_first_group(game: &mut Game) -> (usize, (f32, f32)) {
        let index = game.units.iter().position(|u| u.owner == 1).unwrap();
        let (x, z) = room_for_an_enemy(game);
        let unit = &mut game.units[index];
        (unit.x, unit.z, unit.destination) = (x, z, (x, z));
        let unit = game.units[index];
        let at = game
            .view()
            .project(unit.x, unit.y + units::HEIGHT / 2.0, unit.z)
            .unwrap();
        assert!(
            !hud::covers(at.0, at.1, W, H) && at.0 > 0.0 && at.0 < W && at.1 > 0.0 && at.1 < H,
            "{at:?}"
        );
        (index, at)
    }

    fn line_vertices(game: &Game, color: [f32; 4]) -> usize {
        let is_color = |v: &&crate::platform::Vertex| **v == Vertex::new((v.x, v.y), color);
        crate::render::build(game).iter().filter(is_color).count()
    }

    #[test]
    fn a_saboteur_and_an_infiltrator_take_the_attack_cursor_and_blow_up_by_what_they_are_sent_at() {
        for bomber in [Role::OrSaboteur, Role::IxInfiltrator] {
            let mut game = in_battle();
            game.fog = None;
            let (enemy, (x, y)) = enemy_beside_first_group(&mut game);
            // Only the bomber does harm.
            for unit in &mut game.units {
                unit.selected = false;
                if unit.owner == 0 {
                    unit.weapon = crate::weapons::WeaponKind::Unarmed;
                }
            }
            let mut saboteur = *game
                .units
                .iter()
                .find(|u| u.owner == 0 && u.kind == UnitKind::Infantry)
                .unwrap();
            (saboteur.role, saboteur.kind) = (bomber, bomber.kind());
            saboteur.weapon = crate::weapons::WeaponKind::Unarmed;
            saboteur.id = game.next_unit_id;
            game.next_unit_id += 1;
            saboteur.selected = true;
            saboteur.deployed = false;
            // On the far side of the enemy from the player's crowd.
            let (gx, gz) = (game.camera.x, game.camera.z);
            let (ex, ez) = (game.units[enemy].x, game.units[enemy].z);
            let away = (ex - gx).hypot(ez - gz).max(1.0);
            (saboteur.x, saboteur.z) =
                (ex + (ex - gx) / away * 200.0, ez + (ez - gz) / away * 200.0);
            saboteur.destination = (saboteur.x, saboteur.z);
            game.units.push(saboteur);
            let id = saboteur.id;
            let enemy_id = game.units[enemy].id;
            game.handle(Event::MouseMove(x, y));
            assert_eq!(game.cursor_look(), CursorLook::Attack, "{bomber:?}");
            click_at(&mut game, x, y);
            let gone = |game: &Game| !game.units.iter().any(|u| u.id == id && u.alive);
            // Its target stays where it is.
            let (ex, ez) = (game.units[enemy].x, game.units[enemy].z);
            for _ in 0..400 {
                if let Some(target) = game.units.iter_mut().find(|u| u.id == enemy_id) {
                    (target.x, target.z, target.destination) = (ex, ez, (ex, ez));
                    target.target = None;
                }
                game.update(0.05);
                if gone(&game) {
                    break;
                }
            }
            assert!(gone(&game), "{bomber:?} blew itself up");
            let target = game.units.iter().find(|u| u.id == enemy_id);
            assert!(
                target.is_none_or(|t| !t.alive || t.health < t.max_health()),
                "{bomber:?}: what it was sent at is hurt or gone"
            );
        }
    }

    #[test]
    fn the_cursor_means_attack_only_over_an_enemy_someone_selected_can_fight() {
        let mut game = in_battle();
        let (enemy, (x, y)) = enemy_beside_first_group(&mut game);
        game.handle(Event::MouseMove(x, y));
        assert!(!game.cursor_means_attack(), "nobody selected");

        select_first_group(&mut game);
        game.handle(Event::MouseMove(x, y));
        assert!(game.cursor_means_attack());

        let (cx, cy) = clear_spot_on_screen();
        game.handle(Event::MouseMove(cx, cy));
        assert!(!game.cursor_means_attack(), "not over bare ground");

        let own = game.units[0];
        let (own_x, own_y) = game
            .view()
            .project(own.x, own.y + own.altitude + 11.31, own.z)
            .unwrap();
        game.handle(Event::MouseMove(own_x, own_y));
        assert!(!game.cursor_means_attack(), "nor over one's own");

        game.handle(Event::MouseMove(x, y));
        game.handle(Event::KeyDown(Key::Tab));
        assert!(
            !game.cursor_means_attack(),
            "nor with the diplomacy window open"
        );
        game.handle(Event::KeyDown(Key::Tab));

        // Everyone selected carries a mortar, and this enemy flies.
        for unit in &mut game.units {
            if unit.selected {
                unit.weapon = crate::weapons::WeaponKind::Mortar;
            }
        }
        assert!(game.cursor_means_attack());
        game.units[enemy].kind = UnitKind::Aircraft;
        game.units[enemy].altitude = 135.8;
        let flier = game.units[enemy];
        let (x, y) = game
            .view()
            .project(flier.x, flier.y + 3.25, flier.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        assert!(!game.cursor_means_attack(), "mortars cannot aim up");
    }

    #[test]
    fn the_cursor_turns_back_during_a_box_that_starts_on_an_enemy() {
        let mut game = in_battle();
        let (_, (x, y)) = enemy_beside_first_group(&mut game);
        select_first_group(&mut game);
        game.handle(Event::MouseMove(x, y));
        game.handle(Event::MouseDown);
        assert!(game.cursor_means_attack(), "still a click");
        game.handle(Event::MouseMove(x + 300.0, y + 300.0));
        assert!(!game.cursor_means_attack(), "now a box");
    }

    #[test]
    fn a_click_on_an_enemy_sends_the_selected_after_it_and_they_kill_it() {
        let mut game = in_battle();
        let (enemy, (x, y)) = enemy_beside_first_group(&mut game);
        let id = game.units[enemy].id;
        select_first_group(&mut game);
        click_at(&mut game, x, y);
        assert_eq!(selected_count(&game), FIRST_GROUP, "the selection stands");
        assert!(!game.units[enemy].selected);
        let sent = game
            .units
            .iter()
            .filter(|u| u.selected && u.target == Some(crate::units::Target::Unit(id)))
            .count();
        let armed = |u: &&Unit| u.selected && u.weapon != crate::weapons::WeaponKind::Unarmed;
        assert_eq!(sent, game.units.iter().filter(armed).count());
        assert!(sent > 0);

        for _ in 0..600 {
            game.update(0.05);
            if !game.units.iter().any(|u| u.id == id) {
                break;
            }
        }
        assert!(!game.units.iter().any(|u| u.id == id), "it died");
        game.update(0.05);
        assert!(
            game.units
                .iter()
                .all(|u| u.target != Some(crate::units::Target::Unit(id))),
            "and everyone forgot it"
        );
    }

    #[test]
    fn a_click_with_shift_also_attacks() {
        let mut game = in_battle();
        let (enemy, (x, y)) = enemy_beside_first_group(&mut game);
        select_first_group(&mut game);
        game.handle(Event::MouseMove(x, y));
        game.handle(Event::MouseDown);
        game.handle(Event::ShiftMouseUp);
        let id = game.units[enemy].id;
        assert!(
            game.units
                .iter()
                .filter(|u| u.selected && u.weapon != crate::weapons::WeaponKind::Unarmed)
                .all(|u| u.target == Some(crate::units::Target::Unit(id)))
        );
    }

    #[test]
    fn selected_units_show_a_red_line_to_their_target_and_green_to_their_destination() {
        let (red, green) = (crate::render::ATTACK_LINE, crate::render::ORDER_LINE);
        let mut game = in_battle();
        let (_, (x, y)) = enemy_beside_first_group(&mut game);
        select_first_group(&mut game);
        assert_eq!(
            (line_vertices(&game, red), line_vertices(&game, green)),
            (0, 0),
            "no orders yet"
        );

        click_at(&mut game, x, y);
        assert!(line_vertices(&game, red) > 0);
        assert_eq!(line_vertices(&game, green), 0, "red instead of green");

        game.handle(Event::RightDown);
        assert_eq!(line_vertices(&game, red), 0, "deselected shows nothing");
        select_first_group(&mut game);
        assert!(
            line_vertices(&game, red) > 0,
            "selected again, the target shows again"
        );

        let (cx, cy) = clear_spot_on_screen();
        click_at(&mut game, cx, cy);
        assert_eq!(line_vertices(&game, red), 0);
        assert!(
            line_vertices(&game, green) > 0,
            "a move order turns it green"
        );

        game.handle(Event::RightDown);
        assert_eq!(line_vertices(&game, green), 0);
        select_first_group(&mut game);
        assert!(
            line_vertices(&game, green) > 0,
            "selected again, the destination shows again"
        );
    }

    #[test]
    fn a_unit_in_range_of_its_target_still_shows_the_red_line() {
        let mut game = in_battle();
        // Nobody comes to finish them off in the minute this takes.
        game.units.retain(|u| u.owner == 0 || !u.role.makes_units());
        let (enemy, (x, y)) = enemy_beside_first_group(&mut game);
        select_first_group(&mut game);
        click_at(&mut game, x, y);
        game.units[enemy].health = 100_000.0;
        for _ in 0..1200 {
            game.update(0.05);
        }
        let moving: Vec<_> = game
            .units
            .iter()
            .filter(|u| u.selected && u.is_moving())
            .collect();
        assert!(moving.is_empty(), "{moving:#?}");
        assert!(line_vertices(&game, crate::render::ATTACK_LINE) > 0);
    }

    fn tower_of_role(game: &Game, owner: usize, role: Role) -> usize {
        game.units
            .iter()
            .position(|u| u.owner == owner && u.role == role)
            .unwrap()
    }

    fn tower_of(game: &Game, owner: usize) -> usize {
        game.units
            .iter()
            .position(|u| u.owner == owner && u.role == Role::AtRocketTurret)
            .unwrap()
    }

    #[test]
    fn the_players_tower_is_picked_only_by_a_click_and_on_its_own() {
        let mut game = in_battle();
        let tower = tower_of(&game, 0);
        let (from, to) = around_first_group();
        drag_select(&mut game, from, to);
        assert!(!game.units[tower].selected, "a box leaves it out");
        assert_eq!(selected_count(&game), FIRST_GROUP);

        let unit = game.units[tower];
        let (x, y) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        game.handle(Event::MouseDown);
        game.handle(Event::ShiftMouseUp);
        assert_eq!(selected_count(&game), 1, "even with Shift, on its own");
        assert!(game.units[tower].selected);

        let other = tower_of_role(&game, 0, Role::HkFlameTurret);
        let unit = game.units[other];
        let (x, y) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        game.handle(Event::MouseDown);
        game.handle(Event::ShiftMouseUp);
        assert_eq!(selected_count(&game), 1, "one building at a time");
        assert!(game.units[other].selected);

        game.handle(Event::RightDown);
        game.handle(Event::KeyDown(Key::Char('a')));
        assert!(!game.units[tower].selected, "but not by the select-all key");
    }

    #[test]
    fn a_selected_tower_can_be_forced_to_fire_on_a_place_or_a_friend() {
        let mut game = in_battle();
        let tower = tower_of(&game, 0);
        game.units[tower].selected = true;
        let (x, y) = clear_spot_on_screen();
        let place = game.view().ground_at(x, y).unwrap();
        game.handle(Event::Control(true));
        assert_eq!(game.cursor_look(), CursorLook::Attack);
        click_at(&mut game, x, y);
        assert_eq!(
            game.units[tower].target,
            Some(crate::units::Target::Place(place.0, place.1))
        );

        let friend = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::HkAssault)
            .unwrap();
        let unit = game.units[friend];
        let (x, y) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        click_at(&mut game, x, y);
        assert_eq!(
            game.units[tower].target,
            Some(crate::units::Target::Forced(unit.id))
        );
        assert_eq!(
            game.units[tower].destination,
            (game.units[tower].x, game.units[tower].z)
        );
    }

    #[test]
    fn a_building_that_makes_units_is_picked_only_by_a_click_and_sets_its_gathering_point() {
        let mut game = in_battle();
        let barracks = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Barracks)
            .unwrap();
        let unit = game.units[barracks];
        let at = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        // A box right around it finds nothing, and neither does the select-all key.
        drag_select(
            &mut game,
            (at.0 - 60.0, at.1 - 60.0),
            (at.0 + 60.0, at.1 + 60.0),
        );
        assert!(!game.units[barracks].selected);
        game.handle(Event::KeyDown(Key::Char('a')));
        assert!(!game.units[barracks].selected);
        assert!(selected_count(&game) > 0);

        // A click takes it alone, even with Shift.
        game.handle(Event::MouseMove(at.0, at.1));
        game.handle(Event::MouseDown);
        game.handle(Event::ShiftMouseUp);
        assert!(game.units[barracks].selected);
        assert_eq!(selected_count(&game), 1);

        assert_eq!(
            line_vertices(&game, crate::render::ORDER_LINE),
            0,
            "no point yet"
        );
        let (x, y) = clear_spot_on_screen();
        let point = game.view().ground_at(x, y).unwrap();
        click_at(&mut game, x, y);
        assert_eq!(game.units[barracks].gathering, Some(point));
        assert!(game.units[barracks].selected, "the selection stands");
        assert!(
            line_vertices(&game, crate::render::ORDER_LINE) > 0,
            "a dashed line"
        );

        let before = game.units.len();
        click_hud(&mut game, Action::BuildTab(BuildTab::Infantry));
        click_hud(&mut game, Action::BuildCell(0));
        assert_eq!(game.units.len(), before + 1);
        assert_eq!(game.units[before].destination, point);

        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game.handle(Event::RightDown);
        assert_eq!(
            line_vertices(&game, crate::render::ORDER_LINE),
            0,
            "only when selected"
        );
    }

    #[test]
    fn an_enemy_tower_can_be_clicked_and_destroyed_and_counts_as_a_building() {
        let mut game = in_battle();
        let tower = tower_of(&game, 1);
        let (x, z) = beside((game.camera.x, game.camera.z), -271.5);
        (
            game.units[tower].x,
            game.units[tower].z,
            game.units[tower].destination,
        ) = (x, z, (x, z));
        let id = game.units[tower].id;
        select_first_group(&mut game);
        let unit = game.units[tower];
        let (px, py) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.handle(Event::MouseMove(px, py));
        assert!(game.cursor_means_attack());
        click_at(&mut game, px, py);
        assert!(
            game.units
                .iter()
                .filter(|u| u.selected && u.weapon != crate::weapons::WeaponKind::Unarmed)
                .all(|u| u.target == Some(crate::units::Target::Unit(id)))
        );

        for _ in 0..4000 {
            game.update(0.05);
            if !game.units.iter().any(|u| u.id == id) {
                break;
            }
        }
        assert!(!game.units.iter().any(|u| u.id == id), "it fell");
        assert_eq!(game.killed.buildings, 1);
    }

    #[test]
    fn a_battle_is_not_won_while_an_enemy_tower_stands_nor_lost_while_ones_own_does() {
        let mut game = in_battle();
        let enemies = all_enemies(&game);
        for unit in game
            .units
            .iter_mut()
            .filter(|u| enemies.contains(&u.owner) && !u.kind.is_building())
        {
            unit.alive = false;
        }
        game.update(0.01);
        assert_eq!(game.outcome, None, "towers still stand");

        let mut game = in_battle();
        for unit in game
            .units
            .iter_mut()
            .filter(|u| u.owner == 0 && !u.kind.is_building())
        {
            unit.alive = false;
        }
        game.update(0.01);
        assert_eq!(game.outcome, None, "the player's tower still stands");
    }

    #[test]
    fn each_infantry_button_makes_its_unit_at_once_beside_the_tower_in_the_players_color() {
        let names = [
            "Scout",
            "Infantry",
            "Sniper",
            "Engineer",
            "Kindjal Infantry",
        ];
        let mut game = in_battle();
        for (cell, name) in names.into_iter().enumerate() {
            let before = game.units.len();
            click_hud(&mut game, Action::BuildCell(cell));
            assert_eq!(game.units.len(), before + 1, "{name}");
            let new = game.units[before];
            assert_eq!(new.name(), name);
            assert_eq!(new.owner, 0);
            assert_eq!(new.color, game.units[0].color);
            let tower = game.units[tower_of(&game, 0)];
            assert!((new.x - tower.x).hypot(new.z - tower.z) < 543.1, "{new:?}");
            assert!(
                game.units[..before].iter().all(|u| u.id != new.id),
                "its id is its own"
            );
        }
    }

    #[test]
    fn the_vehicles_menu_lists_its_houses_own_in_the_originals_order_with_the_superweapon_after_the_hangars()
     {
        use Entry::{Make, Superweapon};
        for (house, ground, hangar, drone) in [
            (
                Faction::Atreides,
                &[
                    Role::AtTrike,
                    Role::AtMongoose,
                    Role::AtApc,
                    Role::AtRepairUnit,
                    Role::AtMinotaurus,
                    Role::AtSonicTank,
                ][..],
                &[Role::AtOrni][..],
                Role::AtAdp,
            ),
            (
                Faction::Harkonnen,
                &[
                    Role::HkBuzzsaw,
                    Role::HkAssault,
                    Role::HkFlame,
                    Role::HkInkVine,
                    Role::HkMissile,
                    Role::HkDevastator,
                ][..],
                &[Role::HkGunship][..],
                Role::HkAdp,
            ),
            (
                Faction::Ordos,
                &[
                    Role::OrDustScout,
                    Role::OrLaserTank,
                    Role::OrApc,
                    Role::OrKobra,
                    Role::OrDeviator,
                ][..],
                &[Role::OrEits][..],
                Role::OrAdp,
            ),
        ] {
            let mut game = in_battle_as(house);
            give_palace(&mut game);
            let mut expected: Vec<Entry> = ground.iter().chain(hangar).map(|&r| Make(r)).collect();
            expected.extend([
                Make(Role::AdvCarryall),
                Superweapon,
                Make(drone),
                Make(Role::Harvester),
                Make(Role::Mcv),
                Make(Role::Carryall),
            ]);
            assert_eq!(game.menu(BuildTab::Vehicles), expected, "{house:?}");
            click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
            for (cell, &role) in ground.iter().enumerate() {
                let before = game.units.len();
                click_hud(&mut game, Action::BuildCell(cell));
                assert_eq!(game.units.len(), before + 1, "{house:?} {role:?}");
                assert_eq!(game.units[before].role, role);
                assert_eq!(game.units[before].kind, UnitKind::Vehicle);
                assert_eq!(game.units[before].house, house);
            }
            let before = game.units.len();
            let cell = game.superweapon_cell().unwrap();
            ready_superweapon(&mut game);
            click_hud(&mut game, Action::BuildCell(cell));
            assert!(game.aiming_strike);
            assert_eq!(game.units.len(), before);
        }
    }

    #[test]
    fn a_menu_shows_only_what_can_be_made_now_packed_from_its_first_cell() {
        let mut game = in_battle();
        game.units.retain(|u| {
            u.owner != 0 || !matches!(u.role, Role::Factory | Role::Hanger | Role::Helipad)
        });
        assert_eq!(
            game.menu(BuildTab::Vehicles),
            [],
            "nothing makes vehicles or aircraft"
        );
        let buildings = game.menu(BuildTab::Buildings);
        assert_eq!(
            buildings,
            [
                Role::Windtrap,
                Role::Barracks,
                Role::Wall,
                Role::Refinery,
                Role::Factory,
                Role::Outpost,
                Role::AtPillbox,
                Role::AtRocketTurret,
                Role::Palace(Faction::Atreides),
            ]
            .map(Entry::Make),
            "towers need the barracks; the hangar, the pad and the starport wait: the palace \
             needs only the starport, which stands"
        );
        game.units
            .retain(|u| u.owner != 0 || u.role != Role::Barracks);
        assert!(!offers(&game, BuildTab::Buildings, Role::AtPillbox));
        assert_eq!(game.menu(BuildTab::Infantry), []);
    }

    #[test]
    fn the_buildings_menu_lists_in_the_originals_order_and_ordos_have_no_landing_pad() {
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            let game = in_battle_as(house);
            let [lesser, greater] = Role::towers_of(house);
            let mut expected = vec![
                Role::Windtrap,
                Role::Barracks,
                Role::Wall,
                Role::Refinery,
                Role::Factory,
                Role::Outpost,
                lesser,
                greater,
                Role::Hanger,
                Role::Helipad,
                Role::Starport,
                Role::Palace(house),
            ];
            if house == Faction::Ordos {
                expected.retain(|&role| role != Role::Helipad);
            }
            assert_eq!(
                game.menu(BuildTab::Buildings),
                expected.into_iter().map(Entry::Make).collect::<Vec<_>>(),
                "{house:?}"
            );
            assert_eq!(Role::Helipad.made_by(house), house != Faction::Ordos);
        }
    }

    #[test]
    fn the_infantry_menu_lists_in_the_originals_order() {
        for (house, expected) in [
            (
                Faction::Atreides,
                &[
                    Role::Scout,
                    Role::AtInfantry,
                    Role::AtSniper,
                    Role::Engineer,
                    Role::AtKindjal,
                ][..],
            ),
            (
                Faction::Harkonnen,
                &[
                    Role::Scout,
                    Role::HkLightInf,
                    Role::HkTrooper,
                    Role::Engineer,
                    Role::HkFlamer,
                ][..],
            ),
            (
                Faction::Ordos,
                &[
                    Role::Scout,
                    Role::OrChemical,
                    Role::OrAaTrooper,
                    Role::Engineer,
                    Role::OrMortar,
                    Role::OrSaboteur,
                ][..],
            ),
        ] {
            let game = in_battle_as(house);
            assert_eq!(
                game.menu(BuildTab::Infantry),
                expected
                    .iter()
                    .copied()
                    .map(Entry::Make)
                    .collect::<Vec<_>>(),
                "{house:?}"
            );
        }
    }

    #[test]
    fn a_selected_machine_shows_the_land_cursor_over_its_own_pad_and_a_click_lands_it_there() {
        let mut game = in_battle();
        game.fog = None;
        let pad = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Helipad)
            .unwrap();
        let machine = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Aircraft)
            .unwrap();
        game.units[machine].role = Role::AtOrni;
        let at = game.units[pad];
        game.camera.look_at(at.x, at.z);
        let (x, y) = game.view().project(at.x, at.pick_height(), at.z).unwrap();
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::Arrow, "nothing selected");
        game.units[machine].selected = true;
        assert_eq!(game.cursor_look(), CursorLook::Land);
        click_at(&mut game, x, y);
        assert!(
            game.units[machine].selected,
            "the pad is not picked instead"
        );
        assert!(!game.units[pad].selected);
        assert_eq!(game.units[machine].destination, at.landing_spot());
        // An enemy's pad is no place to land.
        game.units[pad].owner = 1;
        assert_ne!(game.cursor_look(), CursorLook::Land);
    }

    #[test]
    fn a_selected_carryall_shows_the_carry_cursor_over_a_vehicle_and_the_deploy_one_where_it_can_put_one_down()
     {
        let mut game = in_battle();
        let carryall = game
            .units
            .iter()
            .position(|u| u.role == Role::AdvCarryall && u.owner == 0);
        let carryall = carryall.expect("the player starts with some");
        let tank = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::HkAssault)
            .unwrap();
        let unit = game.units[tank];
        let (x, y) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::Arrow, "nothing selected");
        game.units[carryall].selected = true;
        assert_eq!(game.cursor_look(), CursorLook::Carry);
        click_at(&mut game, x, y);
        assert_eq!(
            game.units[carryall].target,
            Some(crate::units::Target::Unit(unit.id))
        );

        let carrier = game.units[carryall];
        game.units.retain(|u| u.id == carrier.id);
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        assert_eq!(game.cursor_look(), CursorLook::Move, "nothing in hand");
        game.units[0].carrying = true;
        assert_eq!(game.cursor_look(), CursorLook::Deploy, "to put it down");
        assert!(!crate::render::build(&game).is_empty());
    }

    #[test]
    fn a_vehicle_carried_when_its_carryall_is_lost_is_counted_lost_too() {
        let mut game = in_battle();
        let tank = game
            .units
            .iter()
            .find(|u| u.owner == 0 && u.role == Role::HkAssault)
            .unwrap();
        let (tank_id, at) = (tank.id, (tank.x, tank.z));
        let carryall = game
            .units
            .iter()
            .position(|u| u.role == Role::AdvCarryall && u.owner == 0);
        let carryall = carryall.unwrap();
        game.units[carryall].x = at.0;
        game.units[carryall].z = at.1;
        game.units[carryall].destination = at;
        game.units[carryall].target = Some(crate::units::Target::Unit(tank_id));
        use mission::Battle;
        assert!(!game.is_carried(Some(tank_id)));
        game.update(0.05);
        assert_eq!(game.carried.len(), 1);
        assert!(!game.units.iter().any(|u| u.id == tank_id));
        assert!(!crate::render::build(&game).is_empty(), "it draws, hanging");
        assert!(game.is_carried(Some(tank_id)), "as a script asks it");

        let carrier_id = game.carried[0].carrier;
        game.units
            .iter_mut()
            .find(|u| u.id == carrier_id)
            .unwrap()
            .alive = false;
        game.update(0.05);
        assert!(game.carried.is_empty());
        assert!(!game.units.iter().any(|u| u.id == tank_id));
        assert_eq!(game.lost.aircraft, 1);
        assert_eq!(game.lost.vehicles, 1);
    }

    #[test]
    fn without_its_building_a_button_is_not_offered_and_makes_nothing() {
        let mut game = in_battle();
        game.units.retain(|u| u.role != Role::Barracks);
        let before = game.units.len();
        assert!(game.menu(BuildTab::Infantry).is_empty(), "nothing to offer");
        click_hud(&mut game, Action::BuildTab(BuildTab::Infantry));
        click_hud(&mut game, Action::BuildCell(0));
        assert_eq!(game.units.len(), before);
        let b = hud::grid_cells(W, H)[0];
        game.handle(Event::MouseMove(b.x + b.w / 2.0, b.y + b.h / 2.0));
        assert_eq!(game.tip(), None);
        assert!(!game.chat.iter().any(|line| line.text == "Scout ready"));
        assert!(!crate::render::build(&game).is_empty());

        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        click_hud(&mut game, Action::BuildCell(0));
        assert_eq!(game.units.len(), before + 1, "the factory stands");
    }

    #[test]
    fn a_build_menu_past_its_cells_pages_on_with_its_arrows_each_tab_keeping_its_page() {
        let mut game = in_battle();
        let theirs = game
            .units
            .iter()
            .position(|u| u.role == Role::Factory && u.owner != 0)
            .unwrap();
        game.units[theirs].house = Faction::Harkonnen;
        game.units[theirs].owner = 0;
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        let menu = game.menu(BuildTab::Vehicles);
        assert!(menu.len() > hud::GRID_CELLS, "{}", menu.len());
        assert_eq!(game.build_pages_beside(BuildTab::Vehicles), (true, false));
        click_hud(&mut game, Action::BuildPage(false));
        assert_eq!(
            game.build_page(BuildTab::Vehicles),
            0,
            "no page before the first"
        );
        click_hud(&mut game, Action::BuildPage(true));
        assert_eq!(game.build_page(BuildTab::Vehicles), 1);
        assert_eq!(
            game.build_entry(BuildTab::Vehicles, 0),
            Some(menu[hud::GRID_CELLS])
        );
        assert_eq!(game.build_pages_beside(BuildTab::Vehicles), (false, true));
        click_hud(&mut game, Action::BuildTab(BuildTab::Infantry));
        assert_eq!(game.build_page(BuildTab::Infantry), 0);
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        assert_eq!(game.build_page(BuildTab::Vehicles), 1, "it keeps its page");
        // Once it no longer fills a second page, it shows its first.
        game.units[theirs].alive = false;
        assert_eq!(game.build_page(BuildTab::Vehicles), 0);
    }

    #[test]
    fn taking_another_houses_factory_offers_what_that_house_makes_its_mcv_among_them() {
        let mut game = in_battle();
        assert_eq!(game.faction_of(0), Faction::Atreides);
        game.units
            .retain(|u| u.role != Role::Factory || u.owner != 0);
        assert!(!game.can_produce(Role::Mcv));
        let theirs = game
            .units
            .iter()
            .position(|u| u.role == Role::Factory)
            .unwrap();
        game.units[theirs].house = Faction::Harkonnen;
        game.units[theirs].owner = 0;
        let menu = game.menu(BuildTab::Vehicles);
        for role in [Role::HkAssault, Role::Mcv] {
            assert!(
                menu.contains(&Entry::MakeOf(role, Faction::Harkonnen)),
                "{role:?}"
            );
        }
        assert!(
            !menu.contains(&Entry::Make(Role::Mcv)),
            "no Atreides factory"
        );
        let cell = menu
            .iter()
            .position(|&entry| entry == Entry::MakeOf(Role::Mcv, Faction::Harkonnen))
            .unwrap();
        game.build_tab = BuildTab::Vehicles;
        game.money[0] = 100_000;
        let before: Vec<u32> = game.units.iter().map(|u| u.id).collect();
        click_hud(&mut game, Action::BuildCell(cell));
        let made = game
            .units
            .iter()
            .find(|u| u.role == Role::Mcv && u.owner == 0 && !before.contains(&u.id));
        assert_eq!(
            made.map(|u| u.house),
            Some(Faction::Harkonnen),
            "a Harkonnen MCV"
        );
    }

    #[test]
    fn a_taken_mini_houses_building_makes_its_units_and_upgrades_in_a_campaigns_battle() {
        for house in [Faction::Atreides, Faction::Harkonnen] {
            for mini in Ally::MINI_HOUSES {
                let mut game = in_battle();
                let mut campaign = Campaign::new(Faction::Atreides, 1);
                campaign.tech = MOST_TECH;
                game.campaign = Some(campaign);
                game.battle_kind = BattleKind::Campaign;
                game.money[0] = 100_000;
                let building = mini.main_building().unwrap();
                let (unit, upgraded) = (mini.unit().unwrap(), mini.upgraded_unit().unwrap());
                let entry = |role| match house {
                    Faction::Atreides => Entry::Make(role),
                    _ => Entry::MakeOf(role, house),
                };
                let tab = |role: Role| match role.kind() {
                    UnitKind::Infantry => BuildTab::Infantry,
                    _ => BuildTab::Vehicles,
                };
                assert!(!game.menu(tab(unit)).contains(&entry(unit)));
                let mut taken = *game
                    .units
                    .iter()
                    .find(|u| u.owner == 0 && u.role == Role::Barracks)
                    .unwrap();
                (taken.role, taken.house, taken.upgrades) = (building, house, 0);
                taken.id = game.next_unit_id;
                game.next_unit_id += 1;
                let at = game.units.len();
                game.units.push(taken);

                assert!(!offers(&game, BuildTab::Buildings, building));
                assert!(
                    game.menu(BuildTab::Upgrades)
                        .contains(&Entry::Upgrade(building)),
                    "{building:?}"
                );
                assert!(!game.menu(tab(upgraded)).contains(&entry(upgraded)));
                let menu = game.menu(tab(unit));
                let cell = menu.iter().position(|&e| e == entry(unit));
                let cell = cell.unwrap_or_else(|| panic!("{unit:?} of {house:?}"));
                click_hud(&mut game, Action::BuildTab(tab(unit)));
                click_hud(&mut game, Action::BuildCell(cell));
                let made = game.units[at + 1..].iter().find(|u| u.role == unit);
                assert_eq!(made.map(|u| (u.owner, u.house)), Some((0, house)));
                game.units[at].upgrades = 1;
                let menu = game.menu(tab(upgraded));
                let shown = menu.iter().filter(|&&e| e == entry(upgraded)).count();
                assert_eq!(shown, 1, "{upgraded:?}");
            }
        }
    }

    #[test]
    fn a_wreck_destroyed_leaves_a_money_crate_where_it_stood_and_other_props_none() {
        let mut game = in_battle();
        let terrain = battlefield::terrain(game.battle_map);
        let (x, z) = game.home;
        let at = |dx: f32| (x + dx, z + 600.0);
        let side = (units::NEUTRAL, TeamColor::Yellow);
        let crates_before = game.crates.len();
        for (dx, prop) in [(0.0, units::Prop::BuggyWreck), (200.0, units::Prop::Barrel)] {
            let mut prop = units::new_building(terrain, at(dx), Role::Prop(prop), side, 7_000);
            prop.id += dx as u32;
            prop.alive = false;
            game.units.push(prop);
        }
        game.update(0.05);
        let left: Vec<_> = game.crates[crates_before..].to_vec();
        assert_eq!(left.len(), 1, "only the wreck's");
        assert_eq!(left[0].kind, units::CrateKind::Money);
        assert!((left[0].x - at(0.0).0).abs() < 1.0 && (left[0].z - at(0.0).1).abs() < 1.0);
    }

    #[test]
    fn a_tleilaxu_transports_wreck_leaves_a_leech_and_wrecks_go_by_their_own_names() {
        let (tleilaxu, _) = Role::named("TLTransport").unwrap();
        assert_eq!(tleilaxu.crate_when_gone(), Some(units::CrateKind::Leech));
        assert_eq!(
            units::CrateKind::Leech.gift(),
            units::Gift::Unit(Role::TlLeech)
        );
        assert_eq!(
            units::CrateKind::named("LeechCrate"),
            Some(units::CrateKind::Leech)
        );
        for (name, shown) in [
            ("INBuggyWreck", "Wrecked Sand Buggy"),
            ("INHarvesterWreck", "Wrecked Harvester"),
            ("INSandCrawlerWreck", "Wrecked Sandcrawler"),
            ("INMedicalWreck", "Wrecked Medical Vehicle"),
            ("INCrash", "Crash Wreckage"),
        ] {
            let (role, _) = Role::named(name).unwrap();
            assert_eq!(role.name(), shown);
        }
    }

    #[test]
    fn a_second_click_on_a_building_makes_it_the_primary_of_its_kind() {
        let mut game = in_battle();
        let first = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Barracks)
            .unwrap();
        let mut second = game.units[first];
        second.id = 9_999;
        second.x += 300.0;
        game.units.push(second);
        let second = game.units.len() - 1;
        assert!(units::is_primary_of_several(
            &game.units,
            &game.units[first]
        ));
        game.pick_twice_for_primary(second);
        assert!(!game.units[second].primary, "one click only selects");
        game.pick_twice_for_primary(second);
        assert!(units::is_primary_of_several(
            &game.units,
            &game.units[second]
        ));
    }

    #[test]
    fn striders_draw_at_rest_on_the_move_and_with_their_cannons_recoiling() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        click_role(&mut game, BuildTab::Vehicles, Role::AtMongoose);
        click_role(&mut game, BuildTab::Vehicles, Role::AtMinotaurus);
        assert!(!crate::render::build(&game).is_empty());
        let strider = game.units.last_mut().unwrap();
        assert_eq!(strider.role, Role::AtMinotaurus);
        strider.recoil = [1.0, 0.5, 0.0, 0.0];
        strider.stride = 58.83;
        strider.destination.0 += 226.3;
        strider.selected = true;
        assert!(!crate::render::build(&game).is_empty());
    }

    #[test]
    fn whatever_is_destroyed_goes_up_in_an_explosion() {
        let mut game = in_battle();
        let on_ground = game
            .units
            .iter()
            .position(|u| u.altitude <= 0.0 && u.kind != UnitKind::Infantry)
            .unwrap();
        game.units[on_ground].alive = false;
        game.update(0.01);
        assert!(!game.combat.bursts.is_empty());
    }

    #[test]
    fn an_atreides_opponent_makes_repair_vehicles_once_its_refineries_have_their_harvesters() {
        let mut game = in_setup();
        game.skirmish.opponents[0].faction = Faction::Atreides;
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        with_bases(&mut game);
        game.money[1] = 100_000;
        opponents_building(&mut game, Role::Refinery);
        opponents_building(&mut game, Role::Factory);
        let refineries = game
            .units
            .iter()
            .filter(|u| u.owner == 1 && u.role == Role::Refinery)
            .count();
        for _ in 0..2 * refineries {
            let mut harvester = Unit::for_test(0.0, 0.0, UnitKind::Vehicle);
            (harvester.owner, harvester.role, harvester.id) =
                (1, Role::Harvester, game.next_unit_id);
            game.next_unit_id += 1;
            game.units.push(harvester);
        }
        game.update(0.01);
        assert!(
            game.units
                .iter()
                .any(|u| u.owner == 1 && u.orders_for(Role::AtRepairUnit) > 0)
        );
    }

    #[test]
    fn opponents_make_an_mcv_to_spare_and_another_when_they_lose_their_yard() {
        let mut game = in_battle();
        game.money[1] = 100_000;
        opponents_building(&mut game, Role::Factory);
        let mcvs = |game: &Game| {
            game.units
                .iter()
                .filter(|u| u.alive && u.owner == 1)
                .map(|u| usize::from(u.role == Role::Mcv) + u.orders_for(Role::Mcv))
                .sum::<usize>()
        };
        assert_eq!(mcvs(&game), 1, "its yard");
        game.update(0.01);
        assert_eq!(mcvs(&game), OPPONENT_MCVS, "and one on its way");
        game.finish_all_making();
        game.units
            .retain(|u| u.owner != 1 || u.role != Role::Mcv || !u.deployed);
        game.update(0.01);
        assert_eq!(mcvs(&game), OPPONENT_MCVS, "the spare, and the next");
    }

    #[test]
    fn opponents_keep_every_building_busy_and_send_what_comes_out_to_their_rally_point() {
        let mut game = in_battle();
        let owners = 1..game.teams.len();
        let makers = |game: &Game, owner: usize| {
            game.units
                .iter()
                .filter(|u| u.owner == owner && u.role.makes_units())
                .collect::<Vec<_>>()
                .len()
        };
        let of = |game: &Game, owner: usize| game.units.iter().filter(|u| u.owner == owner).count();
        let before: Vec<usize> = owners.clone().map(|owner| of(&game, owner)).collect();
        game.update(0.01);
        for owner in owners.clone() {
            assert!(makers(&game, owner) > 0);
            assert!(
                game.units
                    .iter()
                    .filter(|u| u.owner == owner && u.role.makes_units())
                    .all(|u| u.making.is_some()),
                "owner {owner} starts on everything at once"
            );
        }
        let known = game.units.len();
        assert_eq!(
            known,
            before.iter().sum::<usize>() + of(&game, 0),
            "it takes time"
        );
        game.finish_all_making();
        for (owner, before) in owners.clone().zip(before) {
            assert_eq!(
                of(&game, owner),
                before + makers(&game, owner),
                "owner {owner}"
            );
        }
        // As soon as they are done, they are busy again.
        game.update(0.01);
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner != 0 && u.role.makes_units())
                .all(|u| u.making.is_some())
        );
        let new = &game.units[known..];
        assert!(
            new.iter()
                .all(|u| u.owner != 0 && u.is_moving() && !u.selected)
        );
        for unit in new {
            let rally = game.strategies[unit.owner - 1]
                .rally(&game.units, &game.teams)
                .unwrap();
            let off = (unit.destination.0 - rally.0).hypot(unit.destination.1 - rally.1);
            assert!(off < 271.5, "{unit:?} goes to {rally:?}");
        }
        assert!(
            !game.chat.iter().any(|line| line.text.ends_with("ready")),
            "only yours"
        );
    }

    #[test]
    fn opponents_gather_their_army_then_send_it_all_off_together_against_an_enemy_base() {
        let mut game = in_battle();
        assert_eq!(game.strategies.len(), game.teams.len() - 1);
        let rally = game.strategies[0].rally(&game.units, &game.teams).unwrap();
        let soldiers = |game: &Game| -> Vec<Unit> {
            game.units
                .iter()
                .filter(|u| u.alive && u.owner == 1 && !u.kind.is_building())
                .copied()
                .collect()
        };
        // A competent opponent waits a minute and a half, gathering what it makes.
        while game.battle_time < 85.0 {
            game.update(0.25);
        }
        assert!(game.strategies[0].attackers.is_empty(), "still waiting");
        let gathered = soldiers(&game)
            .iter()
            .filter(|u| (u.x - rally.0).hypot(u.z - rally.1) < 407.3)
            .count();
        assert!(
            gathered * 3 >= soldiers(&game).len() * 2,
            "most stand at the rally"
        );
        assert!(gathered >= 8, "enough for an attack");

        while game.battle_time < 100.0 {
            game.update(0.25);
        }
        let plan = &game.strategies[0];
        assert!(plan.attackers.len() >= 8, "they set off together");
        assert!(plan.wave_size > 8, "and the next attack waits for more");
        let enemy = |id: u32| {
            game.units
                .iter()
                .find(|u| u.id == id)
                .is_some_and(|u| units::are_enemies(&game.teams, 1, u.owner))
        };
        let attacking = soldiers(&game)
            .iter()
            .filter(|u| plan.attackers.contains(&u.id))
            .filter(|u| matches!(u.target, Some(units::Target::Unit(id)) if enemy(id)))
            .count();
        assert!(attacking * 2 >= plan.attackers.len(), "after the enemy");
    }

    #[test]
    fn opponents_stop_making_more_at_a_limit_and_start_again_when_they_lose_some() {
        let mut game = in_battle();
        let terrain = battlefield::terrain(game.battle_map);
        let side = (1, TeamColor::Red);
        let standing = game.units.iter().filter(|u| u.owner == 1).count();
        for i in standing..OPPONENT_UNITS_AT_MOST {
            let at = (9051.0 + i as f32, 1810.0);
            let extra = units::new_building(terrain, at, Role::HkAssault, side, 5000 + i as u32);
            game.units.push(extra);
        }
        game.units
            .iter_mut()
            .filter(|u| u.owner == 1)
            .for_each(|u| u.making = None);
        let idle = |game: &Game| {
            game.units
                .iter()
                .filter(|u| u.owner == 1 && u.role.makes_units())
                .all(|u| u.making.is_none())
        };
        game.run_opponents();
        assert!(idle(&game), "at the limit");
        let tank = game.units.iter().position(|u| u.id == 5079).unwrap();
        game.units[tank].alive = false;
        game.run_opponents();
        assert!(!idle(&game), "under it again");
    }

    #[test]
    fn opponents_without_their_buildings_build_nothing_but_with_one_left_only_its_kind() {
        let mut game = in_battle();
        let enemy = |u: &Unit| u.owner != 0;
        game.units
            .retain(|u| !(enemy(u) && u.kind == UnitKind::Building));
        let known = game.units.len();
        for _ in 0..4 {
            game.run_opponents();
            game.finish_all_making();
        }
        assert_eq!(game.units.len(), known);

        let mut game = in_battle();
        game.units
            .retain(|u| u.owner == 0 || u.role != Role::Factory && u.role != Role::Hanger);
        let known = game.units.len();
        for _ in 0..4 {
            game.run_opponents();
            game.finish_all_making();
        }
        assert!(game.units.len() > known);
        assert!(
            game.units[known..]
                .iter()
                .all(|u| u.kind == UnitKind::Infantry)
        );
    }

    #[test]
    fn a_click_starts_a_unit_that_appears_when_done_and_the_button_shows_how_far_it_is() {
        let mut game = in_battle();
        game.units.retain(|u| u.owner == 0 || !u.role.makes_units());
        let cell = hud::grid_cells(W, H)[1];
        let known = game.units.len();
        assert_eq!(game.making_progress(Role::AtInfantry), None);
        click_at(&mut game, cell.x + cell.w / 2.0, cell.y + cell.h / 2.0);
        assert_eq!(game.units.len(), known, "not at once");
        assert_eq!(game.making_progress(Role::AtInfantry), Some(0.0));
        let dim = crate::render::MAKING_DIM;
        assert!(line_vertices(&game, dim) > 0, "the button goes dim");

        let seconds = Role::AtInfantry.build_seconds(Faction::Atreides);
        game.update(seconds / 2.0);
        let progress = game.making_progress(Role::AtInfantry).unwrap();
        assert!((progress - 0.5).abs() < 0.01, "{progress}");
        assert_eq!(game.units.len(), known);
        let half_dim = line_vertices(&game, dim);

        game.update(seconds / 2.0 + 0.01);
        assert_eq!(game.making_progress(Role::AtInfantry), None);
        assert_eq!(game.units.len(), known + 1);
        assert_eq!(game.units[known].name(), "Infantry");
        assert!(game.chat.iter().any(|l| l.text == "Infantry ready"));
        assert!(half_dim > 0);
        assert_eq!(line_vertices(&game, dim), 0, "the button is back");
    }

    #[test]
    fn repeat_clicks_count_on_the_button_and_units_come_out_in_the_order_clicked() {
        let mut game = in_battle();
        let cells = hud::grid_cells(W, H);
        let press = |game: &mut Game, cell: usize| {
            let b = cells[cell];
            click_at(game, b.x + b.w / 2.0, b.y + b.h / 2.0);
        };
        let (scout, light) = (Role::Scout, Role::AtInfantry);
        let known = game.units.len();

        press(&mut game, 1);
        assert_eq!(game.queue_badge(light), None, "the dimming shows this one");
        assert!(game.making_progress(light).is_some());
        press(&mut game, 1);
        assert_eq!(game.queue_badge(light), Some(2));
        press(&mut game, 1);
        assert_eq!(game.queue_badge(light), Some(3));

        press(&mut game, 0);
        assert_eq!(game.queue_badge(scout), Some(1), "waiting, so it shows a 1");
        assert_eq!(game.making_progress(scout), None, "and it is not dim");
        assert_eq!(game.queue_badge(light), Some(3));
        press(&mut game, 1);
        assert_eq!(game.queue_badge(light), Some(4));

        let with_badges = crate::render::build(&game).len();
        game.units.iter_mut().for_each(|u| u.making = None);
        assert!(with_badges > crate::render::build(&game).len(), "they draw");
        let mut game = in_battle();
        for cell in [1, 1, 0, 1] {
            press(&mut game, cell);
        }

        let mut made = Vec::new();
        for _ in 0..200 {
            game.update(0.5);
            made = game.units[known..]
                .iter()
                .filter(|u| u.owner == 0)
                .map(|u| u.role)
                .collect();
            if made.len() == 4 {
                break;
            }
        }
        assert_eq!(made, [light, light, scout, light]);
        assert_eq!(game.queue_badge(light), None);
        assert_eq!(game.queue_badge(scout), None);
    }

    #[test]
    fn a_right_click_on_a_button_takes_one_of_that_type_off_and_keeps_the_selection() {
        let mut game = in_battle();
        select_first_group(&mut game);
        let cell = hud::grid_cells(W, H)[1];
        let at = (cell.x + cell.w / 2.0, cell.y + cell.h / 2.0);
        for _ in 0..3 {
            click_at(&mut game, at.0, at.1);
        }
        let other = hud::grid_cells(W, H)[0];
        click_at(&mut game, other.x + other.w / 2.0, other.y + other.h / 2.0);
        let role = Role::AtInfantry;
        assert_eq!(game.queue_badge(role), Some(3));

        game.handle(Event::MouseMove(at.0, at.1));
        game.handle(Event::RightDown);
        assert_eq!(game.queue_badge(role), Some(2), "one less");
        assert_eq!(
            game.queue_badge(Role::Scout),
            Some(1),
            "the other type is untouched"
        );
        assert_eq!(selected_count(&game), FIRST_GROUP, "the selection stands");

        game.handle(Event::RightDown);
        assert_eq!(game.queue_badge(role), None);
        assert!(
            game.making_progress(role).is_some(),
            "the one being made goes last"
        );
        game.handle(Event::RightDown);
        assert_eq!(game.making_progress(role), None, "and then that goes");
        assert!(
            game.making_progress(Role::Scout).is_some(),
            "so the next starts"
        );
        game.handle(Event::RightDown);
        assert_eq!(
            game.queue_badge(Role::Scout),
            None,
            "nothing more of this type"
        );

        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game.handle(Event::RightDown);
        assert_eq!(selected_count(&game), 0, "elsewhere it still deselects");
    }

    #[test]
    fn the_factory_and_the_hangar_keep_queues_of_their_own() {
        let mut game = in_battle();
        let cells = hud::grid_cells(W, H);
        let press = |game: &mut Game, cell: usize| {
            let b = cells[cell];
            click_at(game, b.x + b.w / 2.0, b.y + b.h / 2.0);
        };
        press(&mut game, 0);
        press(&mut game, 0);
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        press(&mut game, 0);
        let cell = cell_of(&game, BuildTab::Vehicles, Role::AtAdp);
        press(&mut game, cell);
        assert!(game.making_progress(Role::Scout).is_some());
        assert!(
            game.making_progress(Role::AtTrike).is_some(),
            "not behind the scouts"
        );
        assert!(game.making_progress(Role::AtAdp).is_some());
        let cell = cell_of(&game, BuildTab::Vehicles, Role::AtRepairUnit);
        press(&mut game, cell);
        assert_eq!(game.queue_badge(Role::AtRepairUnit), Some(1));
        assert_eq!(game.queue_badge(Role::Scout), Some(2));
    }

    #[test]
    fn the_dim_part_shrinks_clockwise_from_twelve_oclock() {
        use crate::render::making_dim_wedges;
        let square = (0.0, 0.0, 100.0, 100.0);
        // At the start it covers everything.
        let full = making_dim_wedges(square, 0.0);
        assert!(
            full.iter()
                .any(|w| w.iter().any(|p| p.0 < 1.0 && p.1 > 50.0))
        );
        // A quarter through, the upper right is clear and the rest is not.
        let wedges = making_dim_wedges(square, 0.25);
        let centers = |wedge: &[(f32, f32); 3]| {
            (
                (wedge[0].0 + wedge[1].0 + wedge[2].0) / 3.0,
                (wedge[0].1 + wedge[1].1 + wedge[2].1) / 3.0,
            )
        };
        assert!(
            wedges
                .iter()
                .map(centers)
                .all(|c| !(c.0 > 55.0 && c.1 < 45.0))
        );
        assert!(wedges.iter().map(centers).any(|c| c.0 < 45.0 && c.1 < 45.0));
        assert!(wedges.iter().map(centers).any(|c| c.0 > 55.0 && c.1 > 55.0));
        assert!(making_dim_wedges(square, 1.0).is_empty());
    }

    #[test]
    fn the_buildings_menu_builds_with_the_clock_then_a_click_places_it_on_the_map() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
        let cells = hud::grid_cells(W, H);
        let press = |game: &mut Game, cell: usize| {
            let b = cells[cell];
            click_at(game, b.x + b.w / 2.0, b.y + b.h / 2.0);
        };
        let ours = |game: &Game| game.units.iter().filter(|u| u.owner == 0).count();
        let known = ours(&game);
        let (barracks, factory) = (
            cell_of(&game, BuildTab::Buildings, Role::Barracks),
            cell_of(&game, BuildTab::Buildings, Role::Factory),
        );

        press(&mut game, factory);
        assert_eq!(game.making_progress(Role::Factory), Some(0.0));
        assert!(
            line_vertices(&game, crate::render::MAKING_DIM) > 0,
            "it dims"
        );
        press(&mut game, barracks);
        assert_eq!(game.making_progress(Role::Barracks), None, "one at a time");
        press(&mut game, factory);
        assert_eq!(
            game.queue_badge(Role::Factory),
            None,
            "buildings have no queue"
        );

        game.update(Role::Factory.build_seconds(Faction::Atreides) + 0.1);
        assert_eq!(game.site, Site::Ready(Role::Factory));
        assert!(game.is_ready_to_place(Role::Factory));
        assert!(game.chat.iter().any(|l| l.text == "Factory ready to place"));
        assert_eq!(ours(&game), known, "not on the map yet");
        assert_eq!(game.making_progress(Role::Factory), None);

        press(&mut game, factory);
        assert_eq!(game.site, Site::Placing(Role::Factory));

        // On top of the first group it cannot go.
        let unit = game
            .units
            .iter()
            .find(|u| u.role == Role::HkAssault)
            .copied()
            .unwrap();
        let (x, y) = game.view().project(unit.x, unit.y, unit.z).unwrap();
        game.handle(Event::MouseMove(x, y));
        assert!(!game.placing_preview().unwrap().1);
        assert!(!crate::render::build(&game).is_empty());
        click_at(&mut game, x, y);
        assert_eq!(ours(&game), known);
        assert_eq!(
            game.site,
            Site::Placing(Role::Factory),
            "it waits for a good click"
        );

        // A right click puts it down again, ready.
        game.handle(Event::RightDown);
        assert_eq!(game.site, Site::Ready(Role::Factory));
        press(&mut game, factory);
        assert_eq!(
            game.cursor_look(),
            CursorLook::Arrow,
            "no orders while placing"
        );
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.site, Site::Ready(Role::Factory), "Escape as well");
        assert_eq!(game.screen, Screen::InGame);
        press(&mut game, factory);

        let (x, y) = buildable_spot_on_screen(&mut game);
        let known = ours(&game);
        let terrain = battlefield::terrain(game.battle_map);
        let spot = game.view().land_at(terrain, x, y).unwrap();
        game.handle(Event::MouseMove(x, y));
        assert!(game.placing_preview().unwrap().1, "{spot:?}");
        assert!(!crate::render::build(&game).is_empty());
        click_at(&mut game, x, y);
        assert_eq!(game.site, Site::Idle);
        assert_eq!(ours(&game), known + 1);
        let built = *game.units.last().unwrap();
        assert_eq!((built.role, built.owner), (Role::Factory, 0));
        assert_eq!(
            (built.x, built.z),
            Role::Factory.plot_at(game.faction_of(0), spot).center()
        );
        assert_eq!(built.color, game.units[0].color);
    }

    #[test]
    fn an_invisible_unit_shows_for_its_own_side_and_not_for_its_enemies() {
        let mut game = in_battle();
        let scout = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Infantry)
            .unwrap();
        game.units[scout].role = Role::Scout;
        assert!(game.shows(&game.units[scout]), "its own side sees it");
        game.units[scout].owner = 1;
        assert!(!game.shows(&game.units[scout]), "its enemies not at all");
    }

    #[test]
    fn a_battle_starts_with_one_packed_up_mcv_each_and_opponents_grow_a_base_from_theirs() {
        let mut game = in_setup();
        game.skirmish.units = 0;
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        let owners = game.teams.len();
        assert_eq!(game.units.len(), owners, "nothing but MCVs");
        for (owner, unit) in game.units.iter().enumerate() {
            assert_eq!((unit.owner, unit.role), (owner, Role::Mcv));
            assert!(!unit.deployed && unit.kind == UnitKind::Vehicle);
        }
        let mcv = game.units[0];
        assert!(
            (game.camera.x - mcv.x).hypot(game.camera.z - mcv.z) < 135.8,
            "in view"
        );
        for tab in [BuildTab::Infantry, BuildTab::Vehicles, BuildTab::Buildings] {
            assert!(!game.tab_enabled(tab), "nothing to make {tab:?} yet");
        }

        // A windtrap first, another for the greater tower, and the yard's upgrade it needs.
        let mut made_soldiers = vec![false; owners];
        while game.battle_time < 250.0 {
            game.update(0.25);
            for soldier in game.units.iter().filter(|u| u.kind == UnitKind::Infantry) {
                made_soldiers[soldier.owner] = true;
            }
        }
        assert!(!game.units[0].deployed, "the player deploys their own");
        let has = |game: &Game, owner: usize, role: Role| {
            game.units
                .iter()
                .filter(|u| u.alive && u.owner == owner && u.role == role)
                .count()
        };
        for owner in 1..owners {
            let mcv = game
                .units
                .iter()
                .find(|u| u.owner == owner && u.role == Role::Mcv);
            assert!(mcv.is_some_and(|u| u.deployed), "owner {owner} deploys");
            let [lesser, greater] = Role::towers_of(mcv.unwrap().house);
            assert!(
                has(&game, owner, Role::Windtrap) > 0,
                "owner {owner} powers it"
            );
            assert!(
                !units::is_short_of_power(&game.units, owner),
                "owner {owner} is not short of power"
            );
            for role in [Role::Barracks, Role::Factory] {
                assert_eq!(
                    has(&game, owner, role),
                    1,
                    "owner {owner} builds a {role:?}"
                );
            }
            // Its order has each tower twice, and it may be on to the second by now.
            for role in [lesser, greater] {
                assert!(
                    has(&game, owner, role) >= 1,
                    "owner {owner} builds a {role:?}"
                );
            }
            assert!(made_soldiers[owner], "owner {owner} makes an army");
        }

        // What it loses, it builds again, with the money for it.
        game.units
            .retain(|u| u.owner != 1 || u.role != Role::Barracks);
        game.money[1] += 4000;
        // After what it already has on its way.
        let back = game.battle_time + 80.0;
        while game.battle_time < back {
            game.update(0.25);
        }
        assert_eq!(has(&game, 1, Role::Barracks), 1);
    }

    /// A spot on the sand with rock close enough to drive to.
    fn sand_by_upland(terrain: &battlefield::Terrain) -> (f32, f32) {
        // Clear of the map's edge, which nobody gets right up to.
        (8..256)
            .flat_map(|i| (8..256).map(move |j| (i as f32 * 32.0 + 16.0, j as f32 * 32.0 + 16.0)))
            .find(|&(x, z)| {
                terrain.can_walk(x, z)
                    && !terrain.is_rock(x, z)
                    && units::deploy_spot_near(&[], terrain, Faction::Atreides, (x, z)).is_some()
            })
            .unwrap()
    }

    #[test]
    fn an_mcv_cannot_deploy_on_the_sand_and_an_opponents_drives_off_it_first() {
        let mut game = in_setup();
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        let terrain = battlefield::terrain(game.battle_map);
        let sand = sand_by_upland(terrain);
        for mcv in &mut game.units {
            (mcv.x, mcv.z) = sand;
            mcv.destination = sand;
        }
        game.units.truncate(2);
        // Theirs by the rock of the opposite corner, where nothing of the player's gets in its way.
        let (right, bottom) = terrain.extent();
        let theirs = (right - sand.0, bottom - sand.1);
        (game.units[1].x, game.units[1].z) = theirs;
        game.units[1].destination = theirs;
        game.units[0].selected = true;
        let hover = |game: &mut Game| {
            let mcv = game.units[0];
            game.camera.look_at(mcv.x, mcv.z);
            let (px, py) = game
                .view()
                .project(mcv.x, mcv.pick_height(), mcv.z)
                .unwrap();
            game.handle(Event::MouseMove(px, py));
            game.cursor_look()
        };
        assert_ne!(
            hover(&mut game),
            CursorLook::Deploy,
            "no deploy cursor on the sand"
        );
        game.handle(Event::KeyDown(Key::Char('d')));
        assert!(!game.units[0].deployed, "not on the sand");
        assert_eq!(chat_texts(&game), [CANNOT_DEPLOY]);
        let upland =
            units::deploy_spot_near(&game.units, terrain, game.units[0].house, sand).unwrap();
        (game.units[0].x, game.units[0].z) = upland;
        game.units[0].destination = upland;
        assert_eq!(
            hover(&mut game),
            CursorLook::Deploy,
            "up there it offers one"
        );
        game.handle(Event::KeyDown(Key::Char('d')));
        for _ in 0..240 {
            game.update(0.05);
        }
        assert!(game.units[0].deployed, "up there it can");

        let their_mcv = game.units[1].id;
        for _ in 0..3000 {
            game.update(0.05);
            if game.units.iter().any(|u| u.id == their_mcv && u.deployed) {
                break;
            }
        }
        let theirs = *game.units.iter().find(|u| u.id == their_mcv).unwrap();
        assert!(theirs.deployed, "{theirs:?}");
        assert!(terrain.is_rock(theirs.x, theirs.z));
    }

    #[test]
    fn a_deployed_mcv_packs_up_into_a_vehicle_and_deploys_again() {
        let mut game = in_battle();
        for owner in 0..game.teams.len() {
            let mcvs: Vec<&Unit> = game
                .units
                .iter()
                .filter(|u| u.owner == owner && u.role == Role::Mcv)
                .collect();
            assert_eq!(mcvs.len(), 1, "owner {owner}");
            assert!(mcvs[0].deployed && mcvs[0].kind == UnitKind::Building);
        }
        let mcv = mcv_of(&game);
        let at = (game.units[mcv].x, game.units[mcv].z);
        units::switch_deployed(&mut game.units[mcv]);
        assert_eq!(game.units[mcv].kind, UnitKind::Vehicle);
        assert!(
            game.units[mcv].radius() > UnitKind::Vehicle.radius(),
            "huge"
        );
        game.units[mcv].destination = (at.0, at.1 + 271.5);
        for _ in 0..100 {
            game.update(0.05);
        }
        let moved = (game.units[mcv].x - at.0).hypot(game.units[mcv].z - at.1);
        assert!(moved > 135.8, "it drives: {moved}");
        units::switch_deployed(&mut game.units[mcv]);
        assert_eq!(game.units[mcv].kind, UnitKind::Building);
        assert!(!game.units[mcv].is_moving(), "and stays put");
        assert!(!crate::render::build(&game).is_empty());
    }

    #[test]
    fn buildings_need_a_deployed_mcv_and_each_tab_something_that_makes_what_is_on_it() {
        let mut game = in_battle();
        for tab in [BuildTab::Infantry, BuildTab::Vehicles, BuildTab::Buildings] {
            assert!(game.tab_enabled(tab), "{tab:?}");
        }
        let mcv = mcv_of(&game);
        units::switch_deployed(&mut game.units[mcv]);
        assert!(!game.tab_enabled(BuildTab::Buildings), "packed up");
        click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
        assert_eq!(
            game.build_tab,
            BuildTab::Infantry,
            "a greyed tab does not open"
        );
        game.build_tab = BuildTab::Buildings;
        click_hud(&mut game, Action::BuildCell(0));
        assert_eq!(game.site, Site::Idle, "nothing to build it");

        units::switch_deployed(&mut game.units[mcv]);
        let barracks = cell_of(&game, BuildTab::Buildings, Role::Barracks);
        click_hud(&mut game, Action::BuildCell(barracks));
        assert!(matches!(game.site, Site::Building(Role::Barracks, _)));
        units::switch_deployed(&mut game.units[mcv]);
        let before = game.site;
        game.update(1.0);
        assert_eq!(game.site, before, "its clock stops meanwhile");

        let gone = |game: &mut Game, roles: &[Role]| {
            game.units
                .retain(|u| u.owner != 0 || !roles.contains(&u.role));
        };
        gone(&mut game, &[Role::Factory]);
        assert!(
            game.tab_enabled(BuildTab::Vehicles),
            "the hangar still makes aircraft"
        );
        gone(&mut game, &[Role::Hanger]);
        assert!(!game.tab_enabled(BuildTab::Vehicles));
        assert!(game.tab_enabled(BuildTab::Infantry));
        gone(&mut game, &[Role::Barracks]);
        assert!(!game.tab_enabled(BuildTab::Infantry));
    }

    #[test]
    fn a_factory_makes_a_spare_mcv() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        click_role(&mut game, BuildTab::Vehicles, Role::Mcv);
        game.finish_all_making();
        let made = *game.units.last().unwrap();
        assert_eq!((made.role, made.owner), (Role::Mcv, 0));
        assert_eq!(made.kind, UnitKind::Vehicle);
        assert!(!made.deployed, "it comes out on its tracks");
    }

    fn mcv_of(game: &Game) -> usize {
        game.units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Mcv)
            .unwrap()
    }

    #[test]
    fn each_house_builds_its_own_two_towers_of_two_by_two() {
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            let game = in_battle_as(house);
            let towers = Role::towers_of(house);
            for role in towers {
                assert!(offers(&game, BuildTab::Buildings, role));
                assert!(role.made_by(house));
                assert_eq!(role.kind(), UnitKind::Tower);
                assert_eq!(role.plot_size(house), (2, 2));
                assert!(role.build_seconds(Faction::Atreides) > 0.0, "{role:?}");
            }
            for other in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
                let foreign = Role::towers_of(other).iter().any(|r| r.made_by(house));
                assert_eq!(foreign, other == house);
            }
            assert!(offers(&game, BuildTab::Buildings, Role::Palace(house)));
        }
    }

    #[test]
    fn an_allied_mini_houses_main_building_is_offered_once_allied_needing_what_rules_say() {
        let mut game = in_battle();
        let own = game.menu(BuildTab::Buildings);
        game.skirmish.allies = [Ally::Fremen, Ally::Guild];
        let mut allied = own.clone();
        allied.extend([Role::FrCamp, Role::GuPalace].map(Entry::Make));
        assert_eq!(
            game.menu(BuildTab::Buildings),
            allied,
            "after the house's own"
        );
        for (ally, role, needs) in [
            (Ally::Tleilaxu, Role::TlFleshVat, Role::Factory),
            (Ally::Ix, Role::IxResCentre, Role::Factory),
            (Ally::Guild, Role::GuPalace, Role::Factory),
            (Ally::Sardaukar, Role::ImBarracks, Role::Barracks),
            (Ally::Fremen, Role::FrCamp, Role::Barracks),
        ] {
            assert_eq!(ally.main_building(), Some(role));
            assert_eq!(role.kind(), UnitKind::Building);
            assert_eq!(role.needs(), Some(needs));
            assert!(game.can_produce(role), "{role:?}");
            let kept = game.units.clone();
            game.units.retain(|u| u.owner != 0 || u.role != needs);
            assert!(!game.can_produce(role), "{role:?} without a {needs:?}");
            game.units = kept;
        }
        assert_eq!(
            [Role::FrCamp, Role::GuPalace].map(|r| r.rules_name(Faction::Atreides)),
            ["FRCamp", "GUPalace"]
        );
        assert_eq!(Ally::None.main_building(), None);
    }

    #[test]
    fn an_allied_mini_houses_unit_is_offered_once_allied_and_made_in_its_main_building() {
        for (ally, role, building) in [
            (Ally::Tleilaxu, Role::TlContaminator, Role::TlFleshVat),
            (Ally::Ix, Role::IxInfiltrator, Role::IxResCentre),
            (Ally::Guild, Role::GuMaker, Role::GuPalace),
            (Ally::Sardaukar, Role::ImSardaukar, Role::ImBarracks),
            (Ally::Fremen, Role::FrFremen, Role::FrCamp),
        ] {
            let mut game = in_battle();
            // The Ix infiltrator is a vehicle, the rest are soldiers.
            let tab = if role.kind() == UnitKind::Infantry {
                BuildTab::Infantry
            } else {
                BuildTab::Vehicles
            };
            let own = game.menu(tab).len();
            game.skirmish.allies = [Ally::None, ally];
            assert!(!offers(&game, tab, role), "not without its building");
            assert_eq!(ally.unit(), Some(role));
            assert_eq!(role.made_in(), Some(building));
            if let Some(upgraded) = ally.upgraded_unit() {
                assert!(matches!(
                    upgraded,
                    Role::GuNiabTank
                        | Role::IxProjector
                        | Role::FrAdvFremen
                        | Role::ImAdvSardaukar
                        | Role::TlLeech
                ));
                assert_eq!(upgraded.made_in(), Some(building));
                assert!(upgraded.needs_upgraded_maker());
                let tab = if upgraded.kind() == UnitKind::Infantry {
                    BuildTab::Infantry
                } else {
                    BuildTab::Vehicles
                };
                assert!(!offers(&game, tab, upgraded));
            }
            assert!(!game.can_produce(role), "{role:?} needs its {building:?}");
            // Its main building, up and standing beside the player's barracks.
            let mut made_in = *game
                .units
                .iter()
                .find(|u| u.owner == 0 && u.role == Role::Barracks)
                .unwrap();
            made_in.role = building;
            made_in.id = game.next_unit_id;
            game.next_unit_id += 1;
            game.units.push(made_in);
            assert!(game.can_produce(role), "{role:?}");
            let before = game.units.len();
            assert_eq!(cell_of(&game, tab, role), own, "after the house's own");
            click_hud(&mut game, Action::BuildTab(tab));
            click_hud(&mut game, Action::BuildCell(own));
            game.update(role.build_seconds(Faction::Atreides) + 0.5);
            let made = game.units[before..].iter().find(|u| u.role == role);
            let made = made.unwrap_or_else(|| panic!("{role:?} is made"));
            assert_eq!((made.owner, made.kind), (0, role.kind()));
        }
    }

    #[test]
    fn each_mini_houses_main_building_is_built_and_placed_like_other_buildings() {
        for ally in [
            Ally::Tleilaxu,
            Ally::Ix,
            Ally::Guild,
            Ally::Sardaukar,
            Ally::Fremen,
        ] {
            let mut game = in_battle();
            game.skirmish.allies = [ally, Ally::None];
            let role = ally.main_building().unwrap();
            let cell = cell_of(&game, BuildTab::Buildings, role);
            click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
            let money = game.player_money();
            click_hud(&mut game, Action::BuildCell(cell));
            game.update(role.build_seconds(Faction::Atreides) + 0.1);
            assert_eq!(game.site, Site::Ready(role), "{ally:?}");
            assert_eq!(
                game.player_money(),
                money - role.cost(Faction::Atreides),
                "{ally:?}"
            );
            click_hud(&mut game, Action::BuildCell(cell));
            let (x, y) = buildable_spot_on_screen(&mut game);
            game.handle(Event::MouseMove(x, y));
            click_at(&mut game, x, y);
            let built = *game.units.last().unwrap();
            assert_eq!((built.role, built.owner), (role, 0), "{ally:?}");
            assert_eq!(built.kind, UnitKind::Building);
        }
    }

    #[test]
    fn only_one_building_goes_up_at_a_time_and_the_others_are_greyed_out() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
        let (first, second) = (Role::Barracks, Role::Factory);
        assert!(!game.is_held_up_by_site(second), "nothing on its way");
        let cell = cell_of(&game, BuildTab::Buildings, first);
        click_hud(&mut game, Action::BuildCell(cell));
        assert_eq!(
            game.site,
            Site::Building(first, first.build_seconds(Faction::Atreides))
        );
        assert!(game.is_held_up_by_site(second));
        assert!(!game.is_held_up_by_site(first), "it shows its own progress");
        assert!(
            !game.is_held_up_by_site(Role::AtInfantry),
            "a unit waits for no site"
        );
        let other = cell_of(&game, BuildTab::Buildings, second);
        click_hud(&mut game, Action::BuildCell(other));
        assert_eq!(
            game.site,
            Site::Building(first, first.build_seconds(Faction::Atreides)),
            "no queue"
        );
        game.update(first.build_seconds(Faction::Atreides) + 0.1);
        assert_eq!(game.site, Site::Ready(first));
        assert!(game.is_held_up_by_site(second), "until it is placed");
        let other = cell_of(&game, BuildTab::Buildings, second);
        click_hud(&mut game, Action::BuildCell(other));
        assert_eq!(game.site, Site::Ready(first));
    }

    #[test]
    fn rocket_and_gun_turrets_are_built_and_placed_like_other_buildings() {
        for (cell, role, name) in [
            (6, Role::AtPillbox, "Machinegun Post"),
            (7, Role::AtRocketTurret, "Rocket Turret"),
        ] {
            let mut game = in_battle();
            click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
            assert_eq!(game.build_role(BuildTab::Buildings, cell), Some(role));
            click_hud(&mut game, Action::BuildCell(cell));
            game.update(role.build_seconds(Faction::Atreides) + 0.1);
            assert_eq!(game.site, Site::Ready(role));
            click_hud(&mut game, Action::BuildCell(cell));
            let (x, y) = buildable_spot_on_screen(&mut game);
            game.handle(Event::MouseMove(x, y));
            click_at(&mut game, x, y);
            let built = *game.units.last().unwrap();
            assert_eq!((built.role, built.owner), (role, 0));
            assert_eq!(built.kind, UnitKind::Tower);
            assert_eq!(built.name(), name);
        }
    }

    #[test]
    fn a_lost_building_can_be_built_again_and_its_units_made_again() {
        let mut game = in_battle();
        game.units
            .retain(|u| u.role != Role::Barracks || u.owner != 0);
        assert!(!game.can_produce(Role::Scout));
        click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
        let cell = cell_of(&game, BuildTab::Buildings, Role::Barracks);
        click_hud(&mut game, Action::BuildCell(cell));
        game.update(Role::Barracks.build_seconds(Faction::Atreides) + 0.1);
        click_hud(&mut game, Action::BuildCell(cell));
        let (x, y) = buildable_spot_on_screen(&mut game);
        click_at(&mut game, x, y);
        assert!(!game.can_produce(Role::Scout), "still going up");
        game.update(units::CONSTRUCTION_SECONDS + 0.01);
        assert!(game.can_produce(Role::Scout));
    }

    #[test]
    fn a_right_click_on_a_buildings_button_calls_it_off_at_any_stage() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
        let b = hud::grid_cells(W, H)[cell_of(&game, BuildTab::Buildings, Role::Hanger)];
        let at = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        click_at(&mut game, at.0, at.1);
        assert!(matches!(game.site, Site::Building(Role::Hanger, _)));
        game.handle(Event::MouseMove(at.0, at.1));
        game.handle(Event::RightDown);
        assert_eq!(game.site, Site::Idle);

        game.site = Site::Ready(Role::Hanger);
        game.handle(Event::RightDown);
        assert_eq!(game.site, Site::Idle);
    }

    #[test]
    fn other_build_cells_still_make_nothing_nor_does_a_finished_battle() {
        let mut game = in_battle();
        let before = game.units.len();
        click_hud(&mut game, Action::BuildCell(7));
        click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
        click_hud(&mut game, Action::BuildCell(0));
        assert_eq!(game.units.len(), before);

        let mut game = in_battle();
        let enemies = all_enemies(&game);
        kill_owners(&mut game, &enemies);
        assert!(game.outcome.is_some());
        let before = game.units.len();
        click_hud(&mut game, Action::BuildCell(0));
        assert_eq!(game.units.len(), before);
    }

    #[test]
    fn new_units_can_be_selected_and_sent_at_once() {
        let mut game = in_battle();
        let before = game.units.len();
        click_hud(&mut game, Action::BuildCell(1));
        let new = game.units[before];
        let (x, y) = game
            .view()
            .project(new.x, new.pick_height(), new.z)
            .unwrap();
        click_at(&mut game, x, y);
        assert!(game.units[before].selected);
        let (cx, cy) = clear_spot_on_screen();
        click_at(&mut game, cx, cy);
        assert!(game.units[before].is_moving());
    }

    fn select_new(game: &mut Game, cell: usize) -> usize {
        let index = game.units.len();
        click_hud(game, Action::BuildCell(cell));
        let new = game.units[index];
        let (x, y) = game
            .view()
            .project(new.x, new.pick_height(), new.z)
            .unwrap();
        click_at(game, x, y);
        assert!(game.units[index].selected);
        index
    }

    #[test]
    fn the_deploy_button_and_the_d_key_switch_selected_kindjal_infantry() {
        let mut game = in_battle();
        let k = select_new(&mut game, 4);
        game.handle(Event::KeyDown(Key::Char('d')));
        assert!(game.units[k].deployed);
        game.handle(Event::KeyDown(Key::Char('d')));
        assert!(!game.units[k].deployed);
    }

    #[test]
    fn a_scout_alone_never_turns_the_cursor_into_a_bullseye() {
        let mut game = in_battle();
        let (_, (x, y)) = enemy_beside_first_group(&mut game);
        select_new(&mut game, 0);
        game.handle(Event::MouseMove(x, y));
        assert!(!game.cursor_means_attack());
    }

    #[test]
    fn an_engineer_goes_into_an_enemy_building_and_takes_it_which_then_wins_the_battle() {
        let mut game = in_setup();
        let ai = slider(&game, SliderId::AiPlayers);
        drag(&mut game, SliderId::AiPlayers, ai.x_of(1));
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        with_bases(&mut game);
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        // All the enemy has left is a building the rules let an engineer take.
        let id = game
            .units
            .iter()
            .find(|u| {
                u.owner == 1
                    && u.kind == UnitKind::Building
                    && u.role.counts_for_losing()
                    && u.role.can_be_engineered(u.house)
            })
            .unwrap()
            .id;
        game.units.retain(|u| u.owner != 1 || u.id == id);
        // Nor anything to make more with.
        game.money[1] = 0;
        game.update(0.01);
        let engineer = select_new(&mut game, 3);
        let engineer_id = game.units[engineer].id;
        let enemy = game.units.iter().position(|u| u.id == id).unwrap();
        game.units[enemy].health = 1e9;
        // On the far side from the player's group, so that nobody stands in the way.
        let (x, z) = beside((game.units[engineer].x, game.units[engineer].z), -226.3);
        (
            game.units[enemy].x,
            game.units[enemy].z,
            game.units[enemy].destination,
        ) = (x, z, (x, z));
        let unit = game.units[enemy];
        let (px, py) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.handle(Event::MouseMove(px, py));
        assert_eq!(game.cursor_look(), CursorLook::Capture);
        click_at(&mut game, px, py);
        for _ in 0..800 {
            game.update(0.05);
            if game.outcome.is_some() {
                break;
            }
        }
        assert_eq!(game.outcome, Some(Outcome::Victory));
        let captured = game.units.iter().find(|u| u.id == id).unwrap();
        assert_eq!(captured.owner, 0);
        assert!(
            game.units.iter().all(|u| u.id != engineer_id),
            "the engineer went into it"
        );
        assert_eq!(game.killed.buildings, 0, "taken, not destroyed");
    }

    #[test]
    fn an_engineer_sent_into_its_own_damaged_building_mends_it_under_the_enter_cursor() {
        let mut game = in_setup();
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        with_bases(&mut game);
        let engineer = select_new(&mut game, 3);
        let engineer_id = game.units[engineer].id;
        let own = game
            .units
            .iter()
            .position(|u| {
                u.owner == 0 && u.kind == UnitKind::Building && u.role.can_be_engineered(u.house)
            })
            .unwrap();
        let id = game.units[own].id;
        let (x, z) = beside((game.units[engineer].x, game.units[engineer].z), -226.3);
        (
            game.units[own].x,
            game.units[own].z,
            game.units[own].destination,
        ) = (x, z, (x, z));
        let unit = game.units[own];
        let (px, py) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.handle(Event::MouseMove(px, py));
        assert_ne!(
            game.cursor_look(),
            CursorLook::Capture,
            "not while unharmed"
        );
        game.units[own].health = unit.max_health() / 2.0;
        assert_eq!(game.cursor_look(), CursorLook::Capture);
        click_at(&mut game, px, py);
        for _ in 0..400 {
            game.update(0.05);
            if game.units.iter().all(|u| u.id != engineer_id) {
                break;
            }
        }
        assert!(
            game.units.iter().all(|u| u.id != engineer_id),
            "the engineer went into it"
        );
        let mended = game.units.iter().find(|u| u.id == id).unwrap();
        assert_eq!(mended.health, mended.max_health());
    }

    #[test]
    fn each_house_makes_only_its_own_aircraft() {
        let all = [
            Role::AtOrni,
            Role::AtAdp,
            Role::HkGunship,
            Role::HkAdp,
            Role::OrEits,
            Role::OrAdp,
        ];
        for (house, own) in [
            (Faction::Atreides, [Role::AtOrni, Role::AtAdp]),
            (Faction::Harkonnen, [Role::HkGunship, Role::HkAdp]),
            (Faction::Ordos, [Role::OrEits, Role::OrAdp]),
        ] {
            let mut game = in_battle_as(house);
            click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
            for role in all {
                assert_eq!(
                    offers(&game, BuildTab::Vehicles, role),
                    own.contains(&role),
                    "{house:?} {role:?}"
                );
            }
            for role in own {
                let before = game.units.len();
                click_role(&mut game, BuildTab::Vehicles, role);
                assert_eq!(game.units[before].role, role, "{house:?}");
                assert_eq!(game.units[before].kind, UnitKind::Aircraft);
            }
            assert!(!crate::render::build(&game).is_empty());
        }
    }

    #[test]
    fn the_vehicles_menu_makes_both_carryalls_above_the_bottom_row() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        for (role, name) in [
            (Role::AdvCarryall, "Advanced Carryall"),
            (Role::Carryall, "Carryall"),
        ] {
            let before = game.units.len();
            click_role(&mut game, BuildTab::Vehicles, role);
            assert_eq!(game.units[before].name(), name);
            assert!(game.units[before].altitude > 0.0, "it flies");
        }
    }

    #[test]
    fn each_houses_barracks_makes_its_own_three_besides_scouts_and_engineers() {
        for (house, names) in [
            (
                Faction::Atreides,
                &[
                    "Scout",
                    "Infantry",
                    "Sniper",
                    "Engineer",
                    "Kindjal Infantry",
                ][..],
            ),
            (
                Faction::Harkonnen,
                &[
                    "Scout",
                    "Light Infantry",
                    "Trooper",
                    "Engineer",
                    "Flamethrower Infantry",
                ][..],
            ),
            (
                Faction::Ordos,
                &[
                    "Scout",
                    "Chemical Trooper",
                    "AA Trooper",
                    "Engineer",
                    "Mortar Infantry",
                    "Saboteur",
                ][..],
            ),
        ] {
            let mut game = in_battle_as(house);
            let all = names;
            for (cell, &name) in all.iter().enumerate() {
                let before = game.units.len();
                click_hud(&mut game, Action::BuildCell(cell));
                assert_eq!(game.units[before].name(), name, "{house:?}");
                assert_eq!(game.units[before].house, house);
            }
            assert_eq!(game.build_role(BuildTab::Infantry, all.len()), None);
        }
    }

    #[test]
    fn tip_text_names_units_under_the_cursor_and_what_buttons_make() {
        let mut game = in_battle();
        give_palace(&mut game);
        let cell = |i: usize| {
            hud::all_buttons(W, H)
                .into_iter()
                .find(|b| b.action == Action::BuildCell(i))
                .unwrap()
        };
        for (i, name) in [
            "Scout",
            "Infantry",
            "Sniper",
            "Engineer",
            "Kindjal Infantry",
        ]
        .into_iter()
        .enumerate()
        {
            let b = cell(i);
            game.handle(Event::MouseMove(b.x + b.w / 2.0, b.y + b.h / 2.0));
            assert_eq!(game.tip(), Some(name));
        }
        let b = cell(7);
        game.handle(Event::MouseMove(b.x + b.w / 2.0, b.y + b.h / 2.0));
        assert_eq!(game.tip(), None, "that cell makes nothing");

        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        for (i, name) in [
            Some("Sand Bike"),
            Some("Mongoose"),
            Some("APC"),
            Some("Repair Vehicle"),
            Some("Minotaurus"),
            Some("Sonic Tank"),
            Some("Ornithopter"),
            Some("Advanced Carryall"),
            Some("Hawk Strike"),
            Some("Air Drone"),
            Some("Harvester"),
            Some("MCV"),
            Some("Carryall"),
            None,
        ]
        .into_iter()
        .enumerate()
        {
            let b = cell(i);
            game.handle(Event::MouseMove(b.x + b.w / 2.0, b.y + b.h / 2.0));
            assert_eq!(game.tip(), name);
        }

        let tower = game.units[tower_of(&game, 0)];
        let (x, y) = game
            .view()
            .project(tower.x, tower.pick_height(), tower.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.tip(), Some("Rocket Turret"), "one's own");
        let (_, (x, y)) = enemy_beside_first_group(&mut game);
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.tip(), Some("Infantry"), "and enemies");
        assert!(!crate::render::build(&game).is_empty());

        let (cx, cy) = clear_spot_in(&mut game);
        game.handle(Event::MouseMove(cx, cy));
        assert_eq!(game.tip(), None, "bare ground");
    }

    #[test]
    fn the_tool_tips_option_turns_tip_text_off() {
        let mut game = in_battle();
        let tower = game.units[tower_of(&game, 0)];
        let (x, y) = game
            .view()
            .project(tower.x, tower.pick_height(), tower.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        assert!(game.tip().is_some());
        game.flip(Toggle::ToolTips);
        assert_eq!(game.tip(), None);
    }

    #[test]
    fn the_a_key_selects_those_on_screen_then_the_whole_map() {
        let mut game = in_battle();
        let everyone = game
            .units
            .iter()
            .filter(|u| u.is_selectable(0) && !u.kind.is_building())
            .count();
        assert!(everyone > FIRST_GROUP, "including the group off screen");
        game.handle(Event::KeyDown(Key::Char('a')));
        let on_screen = selected_count(&game);
        assert!(on_screen > 0 && on_screen < everyone, "{on_screen}");

        // Part of them selected: still those on screen.
        let chosen = game.units.iter().position(|u| u.selected).unwrap();
        game.units[chosen].selected = false;
        game.handle(Event::KeyDown(Key::Char('a')));
        assert_eq!(selected_count(&game), on_screen);

        // All of them already: now the whole map.
        game.handle(Event::KeyDown(Key::Char('a')));
        assert_eq!(selected_count(&game), everyone);
        assert!(
            game.units
                .iter()
                .filter(|u| u.selected)
                .all(|u| u.owner == 0),
            "no enemies"
        );
        assert!(
            game.units
                .iter()
                .filter(|u| u.selected)
                .all(|u| !u.kind.is_building()),
            "only what can move"
        );

        game.handle(Event::RightDown);
        game.handle(Event::KeyDown(Key::Char('A')));
        assert_eq!(
            selected_count(&game),
            on_screen,
            "with Shift or Caps Lock too"
        );

        // A selected unit off screen is let go when only those on screen are taken.
        game.handle(Event::KeyDown(Key::Char('a')));
        assert_eq!(selected_count(&game), everyone);
        game.units[chosen].selected = false;
        game.handle(Event::KeyDown(Key::Char('a')));
        assert_eq!(selected_count(&game), on_screen);
    }

    #[test]
    fn with_none_of_the_players_units_on_screen_the_a_key_selects_the_whole_map() {
        let mut game = in_battle();
        let everyone = game
            .units
            .iter()
            .filter(|u| u.is_selectable(0) && !u.kind.is_building())
            .count();
        for unit in game.units.iter_mut().filter(|u| u.owner == 0) {
            unit.x += 22630.0;
        }
        game.handle(Event::KeyDown(Key::Char('a')));
        assert_eq!(selected_count(&game), everyone);
    }

    #[test]
    fn the_h_key_sends_the_selected_home_and_nobody_else() {
        let mut game = in_battle();
        let tank = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::HkAssault)
            .unwrap();
        let other = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::AtInfantry)
            .unwrap();
        let away = beside((game.units[tank].x, game.units[tank].z), 905.1);
        game.units[tank].x = away.0;
        game.units[tank].destination = away;
        let stays = game.units[other].destination;
        game.units[tank].selected = true;
        game.handle(Event::KeyDown(Key::Char('h')));
        let sent = game.units[tank].destination;
        assert!(
            (sent.0 - game.home().0).hypot(sent.1 - game.home().1) < 362.0,
            "{sent:?}"
        );
        assert_ne!(sent, away);
        assert_eq!(game.units[other].destination, stays, "not selected");

        game.units[tank].destination = away;
        game.handle(Event::KeyDown(Key::Char('H')));
        assert_ne!(
            game.units[tank].destination, away,
            "with Shift or Caps Lock too"
        );

        game.units[tank].destination = away;
        game.handle(Event::KeyDown(Key::Pause));
        game.handle(Event::KeyDown(Key::Char('h')));
        assert_eq!(game.units[tank].destination, away, "not while paused");
    }

    fn tank_of(game: &Game) -> usize {
        game.units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::HkAssault)
            .unwrap()
    }

    #[test]
    fn following_lets_go_of_an_mcv_once_it_has_deployed_and_never_takes_a_building() {
        let mut game = in_battle();
        let mcv = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Vehicle)
            .unwrap();
        game.units[mcv].role = Role::Mcv;
        game.units[mcv].selected = true;
        game.handle(Event::KeyDown(Key::Char('f')));
        assert!(game.following.is_some(), "it can be followed on its tracks");
        units::switch_deployed(&mut game.units[mcv]);
        game.update(0.05);
        assert_eq!(game.following, None, "deployed, it is a building");
        game.handle(Event::KeyDown(Key::Char('f')));
        assert_eq!(game.following, None, "and stays that way");
    }

    #[test]
    fn the_f_key_keeps_the_camera_on_the_selected_unit_until_pressed_again() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Char('f')));
        assert_eq!(game.following, None, "nobody selected");

        let tank = tank_of(&game);
        game.units[tank].selected = true;
        game.units[tank].destination = beside((game.units[tank].x, game.units[tank].z), 271.5);
        game.handle(Event::KeyDown(Key::Char('F')));
        let id = game.units[tank].id;
        assert_eq!(game.following, Some(id));
        let close = |game: &Game| {
            let unit = game.units.iter().find(|u| u.id == id).unwrap();
            (unit.x - game.camera.x).hypot(unit.z - game.camera.z) < 0.4525
        };
        assert!(close(&game), "at once");
        let start = (game.camera.x, game.camera.z);
        for _ in 0..20 {
            game.update(0.05);
            assert!(close(&game));
        }
        let gone = (game.camera.x - start.0).hypot(game.camera.z - start.1);
        assert!(gone > 0.4525, "it went along");

        game.handle(Event::KeyDown(Key::Char('f')));
        assert_eq!(game.following, None, "released");
        let (x, z) = (game.camera.x, game.camera.z);
        game.update(0.5);
        assert_eq!((game.camera.x, game.camera.z), (x, z), "and it stays");
    }

    #[test]
    fn the_camera_lets_go_of_a_unit_that_is_gone_or_when_the_minimap_is_used() {
        let mut game = in_battle();
        let tank = tank_of(&game);
        game.units[tank].selected = true;
        game.handle(Event::KeyDown(Key::Char('f')));
        game.units[tank].alive = false;
        game.update(0.05);
        assert_eq!(game.following, None);

        let tank = tank_of(&game);
        game.units[tank].selected = true;
        game.handle(Event::KeyDown(Key::Char('f')));
        assert!(game.following.is_some());
        let (x, y, size) = hud::minimap_rect(W, H);
        click_at(&mut game, x + size / 3.0, y + size / 2.0);
        assert_eq!(game.following, None, "a click takes the camera away");
        game.handle(Event::KeyDown(Key::Char('f')));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(x + size / 2.0, y + size / 2.0));
        assert_eq!(game.following, None, "a drag takes the camera away");
        game.handle(Event::MouseUp);
    }

    #[test]
    fn the_t_key_takes_the_types_selected_on_screen_then_on_the_whole_map() {
        let mut game = in_battle();
        let roles_of = |game: &Game| -> Vec<Role> {
            let mut roles: Vec<Role> = game.selected_units().iter().map(|u| u.role).collect();
            roles.dedup();
            roles
        };
        let tanks = |game: &Game| {
            game.units
                .iter()
                .filter(|u| u.owner == 0 && u.role == Role::HkAssault)
                .count()
        };
        game.handle(Event::KeyDown(Key::Char('t')));
        assert_eq!(selected_count(&game), 0, "nothing to go by");

        let tank = tank_of(&game);
        game.units[tank].selected = true;
        game.handle(Event::KeyDown(Key::Char('T')));
        let on_screen = selected_count(&game);
        assert!(on_screen > 1 && on_screen < tanks(&game), "{on_screen}");
        assert_eq!(roles_of(&game), [Role::HkAssault]);

        game.handle(Event::KeyDown(Key::Char('t')));
        assert_eq!(
            selected_count(&game),
            tanks(&game),
            "the second press: everywhere"
        );
        assert_eq!(roles_of(&game), [Role::HkAssault]);
        assert!(
            game.selected_units().iter().all(|u| u.owner == 0),
            "not the enemy's"
        );

        // Two types selected, one of them off screen: both, then both everywhere.
        game.handle(Event::RightDown);
        let away = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::AdvCarryall)
            .unwrap();
        game.units[tank].selected = true;
        game.units[away].selected = true;
        (game.units[away].x, game.units[away].z) = (0.0, 0.0);
        game.handle(Event::KeyDown(Key::Char('t')));
        assert!(game.units[away].selected, "kept off screen");
        game.handle(Event::KeyDown(Key::Char('t')));
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 0 && [Role::HkAssault, Role::AdvCarryall].contains(&u.role))
                .all(|u| u.selected),
            "the second press: both types everywhere"
        );

        game.handle(Event::RightDown);
        let carryall = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::AdvCarryall)
            .unwrap();
        game.units[tank].selected = true;
        game.units[carryall].selected = true;
        game.handle(Event::KeyDown(Key::Char('t')));
        assert!(
            game.selected_units()
                .iter()
                .any(|u| u.role == Role::AdvCarryall)
        );
        assert!(
            game.selected_units()
                .iter()
                .any(|u| u.role == Role::HkAssault)
        );
        assert!(selected_count(&game) > 2);
    }

    #[test]
    fn the_p_key_takes_the_armed_on_screen_then_on_the_whole_map() {
        let mut game = in_battle();
        let armed = |u: &Unit| u.owner == 0 && !u.kind.is_building() && u.weapon.is_armed();
        let everyone = game.units.iter().filter(|u| armed(u)).count();
        game.handle(Event::KeyDown(Key::Char('p')));
        let on_screen = selected_count(&game);
        assert!(
            on_screen > 0 && on_screen < everyone,
            "{on_screen} {everyone}"
        );
        assert!(game.selected_units().iter().all(|u| armed(u)));
        assert!(
            !game
                .selected_units()
                .iter()
                .any(|u| u.role == Role::AdvCarryall),
            "carryalls carry no weapon"
        );
        game.handle(Event::KeyDown(Key::Char('P')));
        assert_eq!(selected_count(&game), everyone);
        use crate::weapons::WeaponKind;
        assert!(WeaponKind::Laser.is_armed());
        assert!(!WeaponKind::Repair.is_armed() && !WeaponKind::Unarmed.is_armed());

        game.handle(Event::RightDown);
        game.handle(Event::KeyDown(Key::Pause));
        game.handle(Event::KeyDown(Key::Char('p')));
        assert_eq!(selected_count(&game), 0, "not while paused");
    }

    #[test]
    fn the_a_key_leaves_a_selected_tower_out() {
        let mut game = in_battle();
        let tower = tower_of(&game, 0);
        game.units[tower].selected = true;
        game.handle(Event::KeyDown(Key::Char('a')));
        assert!(!game.units[tower].selected);
    }

    #[test]
    fn the_a_key_does_nothing_while_paused_in_menus_or_typing_a_name() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Pause));
        game.handle(Event::KeyDown(Key::Char('a')));
        assert_eq!(selected_count(&game), 0, "paused");

        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Escape));
        game.handle(Event::KeyDown(Key::Char('a')));
        assert_eq!(selected_count(&game), 0, "in the menu");
    }

    #[test]
    fn the_main_menus_scene_carries_on_between_its_screens() {
        let mut game = in_menu();
        game.update(5.0);
        let before = game.menu_seconds();
        click(&mut game, Action::SinglePlayer);
        assert_eq!(
            game.menu_seconds(),
            before,
            "no jump on the way to the submenu"
        );
    }

    /// Whether a vertex shows this color. One fully clear shows no color at all.
    fn shows_color(v: &Vertex, color: [f32; 3]) -> bool {
        v.a > 0.0 && [v.r, v.g, v.b] == color.map(|c| c * v.a)
    }

    fn alphas_of(game: &Game, color: [f32; 3]) -> Vec<f32> {
        crate::render::build(game)
            .iter()
            .filter(|v| shows_color(v, color))
            .map(|v| v.a)
            .collect()
    }

    #[test]
    fn buttons_are_blue_fading_sideways_between_orange_lines_that_only_half_fade() {
        use crate::render::{BANNER_BLUE, BANNER_LINE, BANNER_LINE_END_ALPHA};
        let mut game = in_menu();
        game.handle(Event::MouseMove(1.0, 1.0));
        let fill = alphas_of(&game, BANNER_BLUE);
        assert!(fill.contains(&1.0), "opaque in the middle");
        let lines = alphas_of(&game, BANNER_LINE);
        assert!(lines.contains(&1.0), "lines are solid in the middle");
        assert!(
            lines.contains(&BANNER_LINE_END_ALPHA),
            "and semi-opaque at the ends"
        );
        assert!(lines.iter().all(|&alpha| alpha >= BANNER_LINE_END_ALPHA));

        let vertices = crate::render::build(&game);
        let b = buttons(game.screen, W, H)[0];
        let at = |x: f32, y: f32| {
            vertices
                .iter()
                .find(|v| {
                    (v.a == 0.0 || shows_color(v, BANNER_BLUE))
                        && (v.x - x).abs() < 0.5
                        && (v.y - y).abs() < 0.5
                })
                .map(|v| v.a)
        };
        assert_eq!(at(b.x, b.y), Some(0.0), "the left end");
        assert_eq!(at(b.x + b.w, b.y), Some(0.0), "the right end");
        assert_eq!(at(b.x + b.w / 2.0, b.y), Some(1.0), "the middle");
    }

    #[test]
    fn a_button_under_the_cursor_changes_its_band() {
        use crate::render::BANNER_BLUE;
        let mut game = in_menu();
        game.handle(Event::MouseMove(1.0, 1.0));
        let quiet = alphas_of(&game, BANNER_BLUE).len();
        let b = buttons(game.screen, W, H)[0];
        game.handle(Event::MouseMove(b.x + b.w / 2.0, b.y + b.h / 2.0));
        assert!(alphas_of(&game, BANNER_BLUE).len() < quiet);
    }

    #[test]
    fn the_sidebars_small_square_buttons_stay_solid() {
        use crate::render::BANNER_BLUE;
        let mut game = in_battle();
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        let drawn = crate::render::build(&game);
        let wide = hud::command_buttons(W, H)
            .into_iter()
            .filter(|b| matches!(b.action, Action::HudWide(_)))
            .count();
        let bands = drawn.iter().filter(|v| shows_color(v, BANNER_BLUE)).count();
        // Half of a band's twelve corners are its clear ends.
        assert_eq!(bands, wide * 6, "only the wide ones have a band");
    }

    /// Where on the ground an enemy can stand to be pointed at on its own: seen on the screen
    /// away from its edges and the HUD, on open ground, clear of what else is seen there and
    /// of where `clear_spot_on_screen` is.
    fn room_for_an_enemy(game: &Game) -> (f32, f32) {
        // How far it is seen from anything else, and from the clear spot, in pixels.
        const APART: f32 = 160.0;
        let view = game.view();
        let terrain = battlefield::terrain(game.battle_map);
        let clear = clear_spot_on_screen();
        let seen: Vec<(f32, f32)> = game
            .units
            .iter()
            .filter(|u| u.alive)
            .filter_map(|u| view.project(u.x, u.pick_height(), u.z))
            .collect();
        let wanted = (W / 2.0 + 300.0, H / 2.0 - 300.0);
        let mut spots: Vec<(f32, f32)> = (4..45)
            .flat_map(|i| (3..27).map(move |j| (i as f32 * W / 48.0, j as f32 * H / 30.0)))
            .filter(|&(x, y)| !hud::covers(x, y, W, H))
            .filter(|&(x, y)| (x - clear.0).hypot(y - clear.1) > APART)
            .filter(|&(x, y)| seen.iter().all(|&(sx, sy)| (sx - x).hypot(sy - y) > APART))
            .collect();
        spots.sort_by(|a, b| {
            let far = |p: &(f32, f32)| (p.0 - wanted.0).hypot(p.1 - wanted.1);
            far(a).total_cmp(&far(b))
        });
        spots
            .into_iter()
            .filter_map(|(x, y)| view.ground_at(x, y))
            .find(|&(x, z)| terrain.can_walk(x, z))
            .expect("room for an enemy on the screen")
    }

    /// A point on the screen over open ground, away from the HUD and well away from
    /// everything on the map: as near as there is one to the lower left of the middle.
    fn clear_spot_on_screen() -> (f32, f32) {
        clear_spot_in(&mut in_battle())
    }

    /// The same in this battle, as it is seen now, where the cursor also picks nothing.
    fn clear_spot_in(game: &mut Game) -> (f32, f32) {
        // How far it is from anything on the map, past that thing's own reach.
        const CLEAR: f32 = 200.0;
        let view = game.view();
        let wanted = (W / 2.0 - 800.0, H / 2.0 + 300.0);
        let terrain = battlefield::terrain(game.battle_map);
        // Kept off the screen's edges, where the cursor scrolls.
        let mut spots: Vec<(f32, f32)> = (4..45)
            .flat_map(|i| (3..27).map(move |j| (i as f32 * W / 48.0, j as f32 * H / 30.0)))
            .filter(|&(x, y)| !hud::covers(x, y, W, H))
            .collect();
        spots.sort_by(|a, b| {
            let far = |p: &(f32, f32)| (p.0 - wanted.0).hypot(p.1 - wanted.1);
            far(a).total_cmp(&far(b))
        });
        let open: Vec<(f32, f32)> = spots
            .into_iter()
            .filter(|&(x, y)| {
                view.ground_at(x, y).is_some_and(|(gx, gz)| {
                    terrain.can_walk(gx, gz)
                        && game
                            .units
                            .iter()
                            .all(|u| (u.x - gx).hypot(u.z - gz) > CLEAR + u.radius())
                })
            })
            .collect();
        let mouse = game.mouse;
        let found = open.into_iter().find(|&spot| {
            game.mouse = spot;
            game.unit_near_cursor(|_| true).is_none()
        });
        game.mouse = mouse;
        found.expect("a clear spot on the screen")
    }

    /// A point on the screen over rock clear enough for a building, away from the HUD.
    fn buildable_spot_on_screen(game: &mut Game) -> (f32, f32) {
        let terrain = battlefield::terrain(game.battle_map);
        // The base standing by the map's middle is on the sand: put up a tower on rock.
        let at = terrain.starts()[2];
        let (x, z) = at;
        if !game.units.iter().any(|u| u.owner == 0 && (u.x, u.z) == at) {
            let tower = game
                .units
                .iter()
                .position(|u| u.kind == UnitKind::Tower && u.owner == 0);
            let mut outpost = game.units[tower.unwrap()];
            (outpost.x, outpost.z, outpost.destination) = (x, z, at);
            outpost.y = terrain.height_at(x, z);
            outpost.id = game.next_unit_id;
            game.next_unit_id += 1;
            game.units.push(outpost);
        }
        game.camera.look_at(x, z);
        game.update_fog();
        let role = match game.site {
            Site::Placing(role) | Site::Ready(role) => role,
            _ => Role::Factory,
        };
        (1..100)
            .flat_map(|i| (1..60).map(move |j| (i as f32 * W / 100.0, j as f32 * H / 60.0)))
            .filter(|&(x, y)| !hud::covers(x, y, W, H))
            .find(|&(x, y)| {
                game.view().land_at(terrain, x, y).is_some_and(|at| {
                    let plot = role.plot_facing(game.faction_of(0), at, game.placing_facing);
                    units::can_place_building(
                        &game.units,
                        terrain,
                        role,
                        game.faction_of(0),
                        plot,
                        game.placing_facing,
                    ) && units::is_near_building_of(&game.units, plot, 0)
                })
            })
            .expect("somewhere to build")
    }

    #[test]
    fn what_is_nobodys_is_attacked_only_with_control_held() {
        for prop in [units::Prop::HungFigure, units::Prop::Barrel] {
            let mut game = in_battle();
            let (x, y) = clear_spot_on_screen();
            let spot = game.view().ground_at(x, y).unwrap();
            let terrain = battlefield::terrain(game.battle_map);
            let side = (units::NEUTRAL, TeamColor::Yellow);
            let thing = units::new_building(terrain, spot, Role::Prop(prop), side, 7_000);
            game.units.push(thing);
            select_first_group(&mut game);
            let (x, y) = game
                .view()
                .project(thing.x, thing.pick_height(), thing.z)
                .unwrap();
            let is_after_it = |u: &Unit| {
                u.target
                    .is_some_and(|target| target == units::Target::Unit(thing.id))
            };

            game.handle(Event::MouseMove(x, y));
            assert!(!game.cursor_means_attack(), "{prop:?}, plainly");
            click_at(&mut game, x, y);
            assert!(!game.units.iter().any(is_after_it), "{prop:?}, plainly");

            game.handle(Event::Control(true));
            assert!(game.cursor_means_attack(), "{prop:?}, with Control");
            click_at(&mut game, x, y);
            assert!(game.units.iter().any(is_after_it), "{prop:?}, with Control");
        }
    }

    #[test]
    fn control_turns_the_cursor_red_over_bare_ground_only_for_those_able_to_fire() {
        let mut game = in_battle();
        let (x, y) = clear_spot_on_screen();
        game.handle(Event::MouseMove(x, y));
        game.handle(Event::Control(true));
        assert!(!game.cursor_means_attack(), "nobody selected");

        select_first_group(&mut game);
        game.handle(Event::MouseMove(x, y));
        assert!(game.cursor_means_attack());
        game.handle(Event::Control(false));
        assert!(!game.cursor_means_attack(), "let go, and it turns back");

        game.handle(Event::Control(true));
        game.handle(Event::Focus(false));
        assert!(!game.cursor_means_attack(), "losing focus lets go of it");

        // Only a scout selected.
        let mut game = in_battle();
        select_new(&mut game, 0);
        game.handle(Event::Control(true));
        game.handle(Event::MouseMove(x, y));
        assert!(!game.cursor_means_attack(), "unarmed");
    }

    #[test]
    fn a_control_click_on_bare_ground_attacks_that_place_with_a_red_line_and_no_green() {
        let mut game = in_battle();
        select_first_group(&mut game);
        let (x, y) = clear_spot_on_screen();
        let place = game.view().ground_at(x, y).unwrap();
        game.handle(Event::Control(true));
        click_at(&mut game, x, y);
        for unit in game
            .units
            .iter()
            .filter(|u| u.selected && u.weapon != crate::weapons::WeaponKind::Unarmed)
        {
            assert_eq!(
                unit.target,
                Some(crate::units::Target::Place(place.0, place.1))
            );
        }
        assert_eq!(selected_count(&game), FIRST_GROUP);
        game.update(0.05);
        assert!(line_vertices(&game, crate::render::ATTACK_LINE) > 0);
        assert_eq!(line_vertices(&game, crate::render::ORDER_LINE), 0);

        game.handle(Event::RightDown);
        assert_eq!(line_vertices(&game, crate::render::ATTACK_LINE), 0);
        select_first_group(&mut game);
        assert!(
            line_vertices(&game, crate::render::ATTACK_LINE) > 0,
            "it shows again"
        );
    }

    #[test]
    fn a_control_click_on_a_friend_makes_it_the_target_and_its_death_frees_everyone() {
        let mut game = in_battle();
        let (friend_index, _) = infantry_on_screen(&game, 7);
        let friend = game.units[friend_index];
        let (x, y) = game
            .view()
            .project(friend.x, friend.pick_height(), friend.z)
            .unwrap();
        select_first_group(&mut game);
        game.units[friend_index].selected = false;
        game.handle(Event::Control(true));
        game.handle(Event::MouseMove(x, y));
        assert!(game.cursor_means_attack());
        click_at(&mut game, x, y);
        game.handle(Event::Control(false));
        assert!(!game.units[friend_index].selected, "not selected, targeted");
        let forced = crate::units::Target::Forced(friend.id);
        let on_it = game
            .units
            .iter()
            .filter(|u| u.target == Some(forced))
            .count();
        assert!(on_it > 0, "the selected turn on it");

        for _ in 0..1200 {
            game.update(0.05);
            if !game.units.iter().any(|u| u.id == friend.id) {
                break;
            }
        }
        assert!(!game.units.iter().any(|u| u.id == friend.id), "it dies");
        game.update(0.05);
        assert!(
            game.units.iter().all(|u| u.target != Some(forced)),
            "and everyone is free"
        );
    }

    #[test]
    fn a_selected_repair_vehicle_shows_the_heal_cursor_over_a_friendly_vehicle_and_goes_there() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        let tank = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::HkAssault)
            .unwrap();
        let repair = cell_of(&game, BuildTab::Vehicles, Role::AtRepairUnit);
        let fixer = select_new(&mut game, repair);
        game.units[tank].health = 50.0;
        let unit = game.units[tank];
        let (x, y) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        assert_eq!(
            game.cursor_look(),
            CursorLook::Heal,
            "not the attack cursor, and without Control"
        );
        click_at(&mut game, x, y);
        assert_eq!(
            game.units[fixer].target,
            Some(crate::units::Target::Unit(unit.id))
        );
        assert!(game.units[fixer].selected, "the selection stands");
        assert!(!game.units[tank].selected);
        assert!(
            line_vertices(&game, crate::render::HEAL_LINE) > 0,
            "a blue line leads there"
        );
        assert_eq!(line_vertices(&game, crate::render::ATTACK_LINE), 0);
    }

    #[test]
    fn a_selected_repair_vehicle_changes_no_cursor_over_infantry_enemies_or_itself() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        let repair = cell_of(&game, BuildTab::Vehicles, Role::AtRepairUnit);
        let fixer = select_new(&mut game, repair);
        let own = game.units[fixer];
        let (x, y) = game
            .view()
            .project(own.x, own.pick_height(), own.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::Arrow, "itself");

        let (_, (x, y)) = infantry_on_screen(&game, 7);
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::Arrow, "infantry");

        let (_, (x, y)) = enemy_beside_first_group(&mut game);
        game.handle(Event::MouseMove(x, y));
        assert_eq!(
            game.cursor_look(),
            CursorLook::Move,
            "an enemy it cannot harm, which a click just walks up to"
        );
    }

    #[test]
    fn with_armed_units_selected_too_only_control_turns_a_friendly_vehicle_red() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        let tank = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::HkAssault)
            .unwrap();
        let repair = cell_of(&game, BuildTab::Vehicles, Role::AtRepairUnit);
        let fixer = select_new(&mut game, repair);
        let gunner = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Infantry)
            .unwrap();
        game.units[gunner].selected = true;
        assert!(game.units[fixer].selected);
        let unit = game.units[tank];
        let (x, y) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::Heal);
        game.handle(Event::Control(true));
        assert_eq!(game.cursor_look(), CursorLook::Attack);
    }

    #[test]
    fn each_level_of_experience_is_a_rank_of_friend_and_foe() {
        let mut game = in_battle();
        let (enemy, _) = enemy_beside_first_group(&mut game);
        let ours = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role.veterancy(u.house).is_some())
            .unwrap();
        let levels = game.units[ours]
            .role
            .veterancy(game.units[ours].house)
            .unwrap();
        for (rank, level) in (1..).zip(levels) {
            let experience = level.score();
            game.units[ours].experience = experience;
            assert_eq!(game.units[ours].rank(), rank);
        }
        game.units[enemy].experience = 1000;
        assert_eq!(game.units[enemy].rank(), 3);
    }

    #[test]
    fn a_kill_in_a_real_battle_earns_a_medal() {
        let mut game = in_battle();
        let (enemy, _) = enemy_beside_first_group(&mut game);
        let id = game.units[enemy].id;
        game.units[enemy].health = 1.0;
        for _ in 0..200 {
            game.update(0.05);
            if !game.units.iter().any(|u| u.id == id) {
                break;
            }
        }
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 0)
                .any(|u| u.experience > 0)
        );
    }

    fn in_fog_battle() -> Game {
        let mut game = in_setup();
        click_widget(&mut game, Action::Toggle(Toggle::FogOfWar));
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        assert_eq!(game.screen, Screen::InGame);
        with_bases(&mut game);
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game
    }

    fn drawn_black(game: &Game) -> usize {
        crate::render::build(game)
            .iter()
            .filter(|v| [v.r, v.g, v.b, v.a] == [0.0, 0.0, 0.0, 1.0])
            .count()
    }

    #[test]
    fn fog_follows_the_setup_checkbox_in_a_skirmish_and_is_always_on_elsewhere() {
        assert!(in_battle().fog.is_none(), "off by default");
        assert!(in_fog_battle().fog.is_some());
        let mut game = in_menu();
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        assert!(game.fog.is_some());
        // An enemy once seen in the campaign shows on, nobody of the player's near it.
        let mut game = campaign_battle();
        let enemy = game.units.iter().position(|u| u.owner != 0).unwrap();
        let (x, z) = (game.units[enemy].x, game.units[enemy].z);
        let scout = game.units.iter().position(|u| u.owner == 0).unwrap();
        let home = (game.units[scout].x, game.units[scout].z);
        (game.units[scout].x, game.units[scout].z) = (x, z);
        game.update_fog();
        (game.units[scout].x, game.units[scout].z) = home;
        game.update_fog();
        assert_eq!(game.sight_at(x, z), Sight::Visible);
        assert!(game.shows(&game.units[enemy]));
    }

    #[test]
    fn without_fog_everything_shows_and_with_it_the_unexplored_is_black() {
        let plain = in_battle();
        assert_eq!(plain.sight_at(1358.0, 1358.0), Sight::Visible);
        assert!(plain.units.iter().all(|u| plain.shows(u)));

        let fog = in_fog_battle();
        let tower = fog.units[tower_of(&fog, 1)];
        assert_eq!(fog.sight_at(tower.x, tower.z), Sight::Unexplored);
        assert!(!fog.shows(&tower));
        assert!(
            drawn_black(&fog) > drawn_black(&plain),
            "the unknown is drawn black"
        );
    }

    #[test]
    fn the_player_starts_seeing_around_their_own_units_and_allies_share_what_they_see() {
        let game = in_fog_battle();
        for unit in game.units.iter().filter(|u| u.owner == 0) {
            assert_eq!(game.sight_at(unit.x, unit.z), Sight::Visible, "{unit:?}");
            assert!(game.shows(unit));
        }

        let mut game = in_fog_battle();
        game.teams.set(1, 0, units::Stance::Friend);
        game.update(0.01);
        let ally = *game.units.iter().find(|u| u.owner == 1).unwrap();
        assert_ne!(
            game.sight_at(ally.x, ally.z),
            Sight::Visible,
            "a friend one way only shares nothing"
        );
        game.teams.set(0, 1, units::Stance::Friend);
        game.update(0.01);
        assert_eq!(game.sight_at(ally.x, ally.z), Sight::Visible);
        assert!(game.shows(&ally));
    }

    #[test]
    fn hidden_enemies_are_not_drawn_named_or_targeted_until_seen() {
        let mut game = in_fog_battle();
        let enemy = game.units.iter().position(|u| u.owner == 1).unwrap();
        let drawn_with = crate::render::build(&game).len();
        let (id, unit) = (game.units[enemy].id, game.units.remove(enemy));
        assert_eq!(
            crate::render::build(&game).len(),
            drawn_with,
            "not on the map or the minimap"
        );
        game.units.insert(enemy, unit);

        select_first_group(&mut game);
        let (x, z) = beside((game.camera.x, game.camera.z), -271.5);
        let unit = &mut game.units[enemy];
        (unit.x, unit.z, unit.destination, unit.cooldown) = (x, z, (x, z), 1e9);
        let unit = game.units[enemy];
        assert_eq!(unit.id, id);
        let (px, py) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.handle(Event::MouseMove(px, py));
        assert!(game.shows(&unit), "in view, it can be pointed at");
        assert!(game.cursor_means_attack());
        assert_eq!(game.tip(), Some("Infantry"));
        assert!(
            crate::render::build(&game).len() > drawn_with,
            "and it is drawn"
        );
    }

    #[test]
    fn an_enemy_in_land_the_player_only_remembers_does_not_show_and_cannot_be_clicked() {
        let mut game = in_fog_battle();
        game.units
            .retain(|u| u.owner != 0 || u.kind == UnitKind::Vehicle);
        let keep = game.units.iter().position(|u| u.owner == 0).unwrap();
        let (x, z) = (game.camera.x, game.camera.z);
        game.units[keep].cooldown = 1e9;
        game.update(0.01);
        assert_eq!(game.sight_at(x, z), Sight::Visible);

        // Off it goes, and an enemy walks in behind it.
        let kept = game.units[keep].id;
        game.units.retain(|u| u.owner != 0 || u.id == kept);
        let keep = game.units.iter().position(|u| u.owner == 0).unwrap();
        (game.units[keep].x, game.units[keep].destination.0) = (x + 1810.0, x + 1810.0);
        let enemy = game.units.iter().position(|u| u.owner == 1).unwrap();
        (
            game.units[enemy].x,
            game.units[enemy].z,
            game.units[enemy].destination,
        ) = (x, z, (x, z));
        game.units[enemy].cooldown = 1e9;
        game.update(0.01);
        assert_eq!(game.sight_at(x, z), Sight::Explored);
        let unit = game.units[enemy];
        assert!(!game.shows(&unit));

        game.units[keep].selected = true;
        let (px, py) = game
            .view()
            .project(unit.x, unit.pick_height(), unit.z)
            .unwrap();
        game.handle(Event::MouseMove(px, py));
        assert!(!game.cursor_means_attack());
        assert_eq!(game.tip(), None);
    }

    #[test]
    fn moving_units_uncover_more_of_the_map() {
        let mut game = in_fog_battle();
        let (far_x, far_z) = beside((game.camera.x, game.camera.z), -1131.0);
        assert_eq!(game.sight_at(far_x, far_z), Sight::Unexplored);
        let scout = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Aircraft)
            .unwrap();
        game.units[scout].destination = (far_x, far_z);
        // An enemy base stands out there, and its guards shoot back.
        game.units[scout].health = 1e9;
        for _ in 0..200 {
            game.update(0.05);
        }
        assert_eq!(
            game.sight_at(far_x, far_z),
            Sight::Visible,
            "explored by flying there"
        );
    }

    #[test]
    fn fog_draws_without_trouble_with_effects_in_and_out_of_view() {
        let mut game = in_fog_battle();
        let (x, z) = (game.camera.x, game.camera.z);
        for (x, z) in [(x, z), (0.0, 226.3)] {
            game.combat.stains.push(crate::weapons::Stain {
                at: (x, 0.0, z),
                age: 0.0,
            });
            game.combat.blasts.push(crate::weapons::Blast {
                at: (x, 0.0, z),
                radius: 90.51,
                life: 0.5,
            });
            game.combat.flares.push(crate::weapons::Flare {
                at: (x, 45.25, z),
                direction: (1.0, 0.0, 0.0),
                size: 7.0,
                life: 0.5,
            });
        }
        assert!(!crate::render::build(&game).is_empty());
    }

    #[test]
    fn a_box_with_shift_adds_to_the_selection() {
        let mut game = in_battle();
        let (first, _) = infantry_on_screen(&game, 0);
        let (last, _) = infantry_on_screen(&game, 7);
        // Boxes go by the spot on the ground where a unit stands.
        let view = game.view();
        let around = |index: usize| {
            let unit = &game.units[index];
            let (x, y) = view.project(unit.x, unit.y, unit.z).unwrap();
            ((x - 40.0, y - 40.0), (x + 40.0, y + 40.0))
        };
        let ((from, to), (next_from, next_to)) = (around(first), around(last));
        drag_select(&mut game, from, to);
        assert_eq!(selected_count(&game), 1);

        let (from, to) = (next_from, next_to);
        shift_drag_select(&mut game, from, to);
        assert!(game.units[first].selected, "the old selection stays");
        assert!(game.units[last].selected, "and the new one joins it");
        assert_eq!(selected_count(&game), 2);

        drag_select(&mut game, from, to);
        assert_eq!(
            selected_count(&game),
            1,
            "without Shift a box still replaces"
        );
    }

    #[test]
    fn a_click_on_a_unit_with_shift_adds_it_and_a_second_click_keeps_it() {
        let mut game = in_battle();
        let (first, (x, y)) = infantry_on_screen(&game, 0);
        let (second, (other_x, other_y)) = infantry_on_screen(&game, 7);
        click_at(&mut game, x, y);
        for _ in 0..2 {
            game.handle(Event::MouseMove(other_x, other_y));
            game.handle(Event::MouseDown);
            game.handle(Event::ShiftMouseUp);
            assert!(game.units[first].selected && game.units[second].selected);
            assert_eq!(selected_count(&game), 2);
        }
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 0)
                .all(|u| !u.is_moving()),
            "nobody was sent anywhere"
        );
    }

    #[test]
    fn with_shift_picking_nothing_neither_clears_nor_sends_anyone() {
        let mut game = in_battle();
        select_first_group(&mut game);

        // A box around nothing.
        let (cx, cy) = clear_spot_on_screen();
        shift_drag_select(&mut game, (cx - 50.0, cy - 50.0), (cx + 50.0, cy + 50.0));
        assert_eq!(selected_count(&game), FIRST_GROUP);

        // A click on bare ground.
        let (cx, cy) = clear_spot_on_screen();
        game.handle(Event::MouseMove(cx, cy));
        game.handle(Event::MouseDown);
        game.handle(Event::ShiftMouseUp);
        assert_eq!(selected_count(&game), FIRST_GROUP);
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 0)
                .all(|u| !u.is_moving())
        );
    }

    #[test]
    fn shift_still_lets_go_of_buttons_and_launches_the_superweapon() {
        let mut game = in_menu();
        let (x, y) = {
            let b = game
                .buttons()
                .into_iter()
                .find(|b| b.action == Action::SinglePlayer)
                .unwrap();
            (b.x + b.w / 2.0, b.y + b.h / 2.0)
        };
        game.handle(Event::MouseMove(x, y));
        game.handle(Event::MouseDown);
        game.handle(Event::ShiftMouseUp);
        assert_eq!(game.screen, Screen::SinglePlayerMenu);

        let mut game = in_battle();
        pick_superweapon(&mut game);
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game.handle(Event::MouseDown);
        game.handle(Event::ShiftMouseUp);
        assert_eq!(game.combat.launches.len(), 1);
    }

    #[test]
    fn a_box_works_dragged_in_any_direction() {
        let [a, b, c, d] = first_group_corners();
        for (from, to) in [(a, c), (c, a), (d, b), (b, d)] {
            let mut game = in_battle();
            drag_select(&mut game, from, to);
            assert_eq!(selected_count(&game), FIRST_GROUP);
        }
    }

    #[test]
    fn opponents_units_are_never_selected() {
        let mut game = in_battle();
        let first_enemy = game.units.iter().position(|u| u.owner != 0).unwrap();
        game.units[first_enemy].x = game.camera.x;
        game.units[first_enemy].z = game.camera.z;
        let (from, to) = around_first_group();
        drag_select(&mut game, from, to);
        assert!(!game.units[first_enemy].selected);
        assert_eq!(selected_count(&game), FIRST_GROUP);
    }

    #[test]
    fn a_new_box_replaces_the_selection_and_a_small_one_picks_or_clears() {
        let mut game = in_battle();
        let (from, to) = around_first_group();
        drag_select(&mut game, from, to);

        let view = game.view();
        let unit = game.units[5];
        let (x, y) = view
            .project(unit.x, unit.y + units::HEIGHT / 2.0, unit.z)
            .unwrap();
        click_at(&mut game, x, y);
        assert_eq!(selected_count(&game), 1, "a click picks one");
        assert!(game.units[5].selected);

        drag_select(&mut game, (200.0, H - 400.0), (500.0, H - 200.0));
        assert_eq!(selected_count(&game), 0, "a box around nothing clears");
    }

    fn select_first_group(game: &mut Game) {
        let (from, to) = around_first_group();
        drag_select(game, from, to);
        assert_eq!(selected_count(game), FIRST_GROUP);
    }

    #[test]
    fn units_answer_being_selected_sent_somewhere_and_told_to_attack() {
        let mut game = in_battle();
        game.fog = None;
        let _ = game.take_reply();
        select_first_group(&mut game);
        let (said, speakers) = game.take_reply().expect("the group answers");
        assert_eq!(said, Said::Selected);
        assert_eq!(speakers.len(), FIRST_GROUP);
        assert!(
            speakers
                .iter()
                .all(|&(_, house)| house == game.faction_of(0))
        );

        let (x, y) = clear_spot_on_screen();
        click_at(&mut game, x, y);
        assert_eq!(game.take_reply().map(|(said, _)| said), Some(Said::Moving));
        click_at(&mut game, x, y);
        assert_eq!(
            game.take_reply().map(|(said, _)| said),
            Some(Said::Moving),
            "the same again"
        );

        let (_, (x, y)) = enemy_beside_first_group(&mut game);
        click_at(&mut game, x, y);
        assert_eq!(
            game.take_reply().map(|(said, _)| said),
            Some(Said::Attacking)
        );

        // Nothing new selected, nothing said.
        game.handle(Event::MouseMove(x + 1.0, y));
        assert_eq!(game.take_reply(), None);
    }

    #[test]
    fn a_click_sends_the_selected_units_to_separate_spots_there() {
        let mut game = in_battle();
        select_first_group(&mut game);
        let clicked = clear_spot_on_screen();
        let target = game.view().ground_at(clicked.0, clicked.1).unwrap();
        click_at(&mut game, clicked.0, clicked.1);
        assert_eq!(selected_count(&game), FIRST_GROUP, "they stay selected");

        // The air and the ground reserve their spots separately.
        for flying in [false, true] {
            let sent: Vec<(f32, f32)> = game
                .units
                .iter()
                .filter(|u| u.selected && !u.kind.is_building() && u.kind.flies() == flying)
                .map(|u| u.destination)
                .collect();
            assert!(!sent.is_empty());
            for (i, a) in sent.iter().enumerate() {
                assert!(
                    (a.0 - target.0).hypot(a.1 - target.1) < 226.3,
                    "near the click"
                );
                for b in &sent[i + 1..] {
                    assert!((a.0 - b.0).hypot(a.1 - b.1) > 45.25, "not one point");
                }
            }
        }
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 0 && !u.selected)
                .all(|u| !u.is_moving()),
            "others stay"
        );

        for _ in 0..400 {
            game.update(0.05);
        }
        for unit in game.units.iter().filter(|u| u.selected) {
            assert!(!unit.is_moving(), "arrived: {unit:?}");
        }
    }

    #[test]
    fn a_click_while_the_zoom_is_still_easing_sends_them_and_keeps_them_selected() {
        let mut game = in_battle();
        select_first_group(&mut game);
        game.camera.zoom_by(4.0);
        let clicked = clear_spot_on_screen();
        game.handle(Event::MouseMove(clicked.0, clicked.1));
        game.handle(Event::MouseDown);
        game.update(0.05);
        game.handle(Event::MouseUp);
        assert_eq!(selected_count(&game), FIRST_GROUP, "they stay selected");
        assert!(game.units.iter().any(|u| u.selected && u.is_moving()));
    }

    #[test]
    fn the_right_button_deselects_and_units_keep_their_orders() {
        let mut game = in_battle();
        select_first_group(&mut game);
        let (cx, cy) = clear_spot_on_screen();
        click_at(&mut game, cx, cy);
        let sent: Vec<(f32, f32)> = game.units.iter().map(|u| u.destination).collect();

        game.handle(Event::RightDown);
        assert_eq!(selected_count(&game), 0);
        let after: Vec<(f32, f32)> = game.units.iter().map(|u| u.destination).collect();
        assert_eq!(after, sent, "they still go where they were sent");

        let moving = game
            .units
            .iter()
            .filter(|u| u.owner == 0 && u.is_moving())
            .count();
        assert!(moving > 0);
        click_at(&mut game, W / 2.0 + 800.0, H / 2.0 + 300.0);
        let later: Vec<(f32, f32)> = game.units.iter().map(|u| u.destination).collect();
        assert_eq!(later, sent, "a left click now sends nobody");
    }

    #[test]
    fn the_right_button_cancels_a_box_being_dragged() {
        let mut game = in_battle();
        let (from, to) = around_first_group();
        game.handle(Event::MouseMove(from.0, from.1));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(to.0, to.1));
        game.handle(Event::RightDown);
        assert!(game.selection_ground().is_none());
        game.handle(Event::MouseUp);
        assert_eq!(selected_count(&game), 0);
    }

    #[test]
    fn the_right_button_does_nothing_in_menus_or_while_paused() {
        let mut game = in_battle();
        select_first_group(&mut game);
        game.handle(Event::KeyDown(Key::Escape));
        game.handle(Event::RightDown);
        assert_eq!(selected_count(&game), FIRST_GROUP, "in the menu");
        game.handle(Event::KeyDown(Key::Escape));
        game.handle(Event::KeyDown(Key::Pause));
        game.handle(Event::RightDown);
        assert_eq!(selected_count(&game), FIRST_GROUP, "while paused");
    }

    #[test]
    fn a_click_with_nothing_selected_sends_nobody() {
        let mut game = in_battle();
        let (cx, cy) = clear_spot_on_screen();
        click_at(&mut game, cx, cy);
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 0)
                .all(|u| !u.is_moving())
        );
    }

    #[test]
    fn a_click_on_ones_own_unit_selects_it_rather_than_sending_anyone() {
        let mut game = in_battle();
        select_first_group(&mut game);
        let unit = *game
            .units
            .iter()
            .find(|u| u.kind == UnitKind::Infantry)
            .unwrap();
        let (x, y) = game
            .view()
            .project(unit.x, unit.y + units::HEIGHT / 2.0, unit.z)
            .unwrap();
        click_at(&mut game, x, y);
        assert_eq!(selected_count(&game), 1);
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 0)
                .all(|u| !u.is_moving())
        );
    }

    #[test]
    fn dragging_a_new_box_gives_no_order() {
        let mut game = in_battle();
        select_first_group(&mut game);
        let (from, to) = around_first_group();
        drag_select(&mut game, from, to);
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 0)
                .all(|u| !u.is_moving())
        );
    }

    #[test]
    fn units_stand_still_while_the_game_is_paused() {
        let mut game = in_battle();
        select_first_group(&mut game);
        let (cx, cy) = clear_spot_on_screen();
        click_at(&mut game, cx, cy);
        game.handle(Event::KeyDown(Key::Escape));
        let before: Vec<(f32, f32)> = game.units.iter().map(|u| (u.x, u.z)).collect();
        game.update(1.0);
        let after: Vec<(f32, f32)> = game.units.iter().map(|u| (u.x, u.z)).collect();
        assert_eq!(before, after);
    }

    #[test]
    fn units_keep_going_when_the_screen_scrolls_away_or_they_are_deselected() {
        let mut game = in_battle();
        select_first_group(&mut game);
        let (cx, cy) = clear_spot_on_screen();
        click_at(&mut game, cx, cy);
        drag_select(&mut game, (200.0, H - 400.0), (500.0, H - 200.0));
        assert_eq!(selected_count(&game), 0);
        let walking = game
            .units
            .iter()
            .filter(|u| u.owner == 0 && u.is_moving())
            .count();
        assert!(walking > 0);
        for _ in 0..400 {
            game.update(0.05);
        }
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 0)
                .all(|u| !u.is_moving()),
            "they still arrive"
        );
    }

    #[test]
    fn the_start_of_a_box_stays_on_the_map_while_the_camera_moves() {
        let mut game = in_battle();
        let start = (W / 2.0, H / 2.0);
        game.handle(Event::MouseMove(start.0, start.1));
        game.handle(Event::MouseDown);
        let anchored = game.selection_anchor.unwrap();
        game.handle(Event::MouseMove(W - 1.0, H / 2.0));

        game.update(0.2);
        assert!(
            game.camera.x > Camera::centered().x,
            "the edge still scrolls during a drag"
        );
        assert_eq!(game.selection_anchor, Some(anchored), "fixed on the map");
        let (west, _, east, _) = game.selection_ground().unwrap();
        assert_eq!(
            west,
            battlefield::across_and_down(anchored.0, anchored.1).0,
            "the start stays where it was on the ground"
        );
        let under_cursor = game.view().ground_at(W - 1.0, H / 2.0).unwrap();
        let under_cursor = battlefield::across_and_down(under_cursor.0, under_cursor.1);
        assert!(
            (east - under_cursor.0).abs() < 0.04525,
            "the other corner stays under the cursor"
        );
        let on_screen = game.view().project(anchored.0, 0.0, anchored.1).unwrap();
        assert!(
            on_screen.0 < start.0 - 10.0,
            "on screen the start slid away: {on_screen:?}"
        );
    }

    #[test]
    fn the_selection_is_a_rectangle_on_the_ground_seen_in_perspective() {
        let mut game = in_battle();
        game.handle(Event::Wheel(10.0));
        settle_zoom(&mut game);
        assert_eq!(game.camera.zoom, 1.25, "near in shows perspective best");
        game.handle(Event::MouseMove(W / 2.0 - 300.0, H / 2.0 - 300.0));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(W / 2.0 + 300.0, H / 2.0 + 300.0));

        let edges = game.selection_edges();
        assert_eq!(edges.len(), 4);
        // Clockwise from the far edge: far, right, near, left.
        let (far, right, near, left) = (edges[0], edges[1], edges[2], edges[3]);
        let width = |edge: ((f32, f32), (f32, f32))| (edge.1.0 - edge.0.0).abs();
        assert!(
            width(far) < width(near) * 0.95,
            "the far edge looks shorter"
        );
        assert!(
            (far.0.1 - far.1.1).abs() < 0.01,
            "far and near edges stay level"
        );
        assert!(
            width(right) > 1.0 && width(left) > 1.0,
            "the sides lean inward"
        );
        for edge in edges {
            assert!((edge.0.0 - edge.1.0).abs() + (edge.0.1 - edge.1.1).abs() > 1.0);
        }
    }

    #[test]
    fn the_selection_decides_by_ground_position_not_screen_position() {
        let mut game = in_battle();
        game.handle(Event::Wheel(10.0));
        settle_zoom(&mut game);
        let view = game.view();
        let a = (W / 2.0 - 500.0, H / 2.0 - 400.0);
        let b = (W / 2.0 + 500.0, H / 2.0 + 400.0);
        let corner = |(x, y): (f32, f32)| {
            let (x, z) = view.ground_at(x, y).unwrap();
            game.camera.across_and_down(x, z)
        };
        let (corner_a, corner_b) = (corner(a), corner(b));
        // Just inside the far edge's right end on the ground, and just outside it: on the
        // screen both are left of where the near edge ends.
        let place = |across: f32| {
            game.camera
                .world_at_across_and_down(across, corner_a.1 + 4.525)
        };
        (game.units[0].x, game.units[0].z) = place(corner_b.0 - 4.525);
        (game.units[1].x, game.units[1].z) = place(corner_b.0 + 4.525);
        drag_select(&mut game, a, b);
        assert!(game.units[0].selected, "inside on the ground");
        assert!(!game.units[1].selected, "outside on the ground");
    }

    #[test]
    fn edges_past_the_screen_are_cut_at_its_border() {
        let mut game = in_battle();
        let (from, _) = around_first_group();
        game.handle(Event::MouseMove(from.0, from.1));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(W - 1.0, H - 1.0));
        for _ in 0..100 {
            game.update(0.05);
            for (a, b) in game.selection_edges() {
                for (x, y) in [a, b] {
                    assert!(
                        (-0.01..=W + 0.01).contains(&x) && (-0.01..=H + 0.01).contains(&y),
                        "{x}, {y}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_box_scrolled_along_the_edge_selects_across_more_than_one_screen() {
        let mut game = in_battle();
        let (from, _) = around_first_group();
        game.handle(Event::MouseMove(from.0, from.1));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(W - 1.0, H / 2.0 + 400.0));
        let across = |u: &&Unit| battlefield::across_and_down(u.x, u.z).0;
        let far = game
            .units
            .iter()
            .filter(|u| u.owner == 0)
            .max_by(|a, b| across(a).total_cmp(&across(b)))
            .map(|u| (u.x, u.z))
            .unwrap();
        for _ in 0..400 {
            game.update(0.05);
            let (sx, _) = game.view().project(far.0, 0.0, far.1).unwrap();
            if sx < W - 100.0 {
                break;
            }
        }
        game.handle(Event::MouseUp);
        let players = game
            .units
            .iter()
            .filter(|u| u.is_selected_in_groups(0))
            .count();
        assert!(players > FIRST_GROUP, "there is a second group");
        assert_eq!(
            selected_count(&game),
            players,
            "both groups, a screen apart"
        );
    }

    #[test]
    fn a_box_can_scroll_upward_past_its_start_at_the_bottom_position() {
        let mut game = in_battle();
        game.handle(Event::Wheel(100.0));
        settle_zoom(&mut game);
        game.handle(Event::MouseMove(W / 2.0, H - 100.0));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(W / 2.0 + 200.0, 0.0));
        for _ in 0..200 {
            game.update(0.05);
        }
        let anchor = game
            .selection_anchor
            .expect("the drag survives the start leaving the screen");
        assert!(
            game.view().project(anchor.0, 0.0, anchor.1).is_none(),
            "its start is behind the camera"
        );
        assert!(game.selection_ground().is_some());
        assert!(
            !game.selection_edges().is_empty(),
            "the visible part still draws"
        );
        game.handle(Event::MouseUp);
        assert!(game.selection_ground().is_none());
    }

    #[test]
    fn a_selection_cannot_start_on_the_sidebar_minimap_or_while_paused() {
        let mut game = in_battle();
        let cell = hud::grid_cells(W, H)[0];
        game.handle(Event::MouseMove(cell.x + 1.0, cell.y + 1.0));
        game.handle(Event::MouseDown);
        assert!(game.selection_ground().is_none(), "button");
        game.handle(Event::MouseUp);

        // The gap between two sidebar blocks has no button, but it is not battlefield.
        game.handle(Event::MouseMove(cell.x + 1.0, cell.y - 2.0));
        game.handle(Event::MouseDown);
        assert!(game.selection_ground().is_none(), "gap");
        game.handle(Event::MouseUp);

        let (x, y, size) = hud::minimap_rect(W, H);
        game.handle(Event::MouseMove(x + size / 2.0, y + size / 2.0));
        game.handle(Event::MouseDown);
        assert!(game.selection_ground().is_none(), "minimap");
        game.handle(Event::MouseUp);

        game.handle(Event::KeyDown(Key::Pause));
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game.handle(Event::MouseDown);
        assert!(game.selection_ground().is_none(), "paused");
        game.handle(Event::MouseUp);
        game.handle(Event::KeyDown(Key::Pause));

        game.handle(Event::KeyDown(Key::Tab));
        game.handle(Event::MouseDown);
        assert!(game.selection_ground().is_none(), "diplomacy window open");
    }

    #[test]
    fn interrupting_a_drag_cancels_it_and_keeps_the_old_selection() {
        let (from, to) = around_first_group();
        let begin = |game: &mut Game| {
            game.handle(Event::MouseMove(100.0, H - 200.0));
            game.handle(Event::MouseDown);
            assert!(game.selection_ground().is_some());
        };

        let mut game = in_battle();
        drag_select(&mut game, from, to);
        begin(&mut game);
        game.handle(Event::KeyDown(Key::Escape));
        assert!(game.selection_ground().is_none(), "the menu cancels");
        assert_eq!(selected_count(&game), FIRST_GROUP);

        let mut game = in_battle();
        drag_select(&mut game, from, to);
        begin(&mut game);
        game.handle(Event::Focus(false));
        assert!(game.selection_ground().is_none(), "losing focus cancels");
        game.handle(Event::Focus(true));
        game.handle(Event::MouseUp);
        assert_eq!(selected_count(&game), FIRST_GROUP);

        let mut game = in_battle();
        drag_select(&mut game, from, to);
        begin(&mut game);
        game.handle(Event::KeyDown(Key::Pause));
        assert!(game.selection_ground().is_none(), "pausing cancels");
    }

    #[test]
    fn dragging_a_box_does_not_light_up_or_press_sidebar_buttons() {
        let mut game = in_battle();
        let tab = hud::build_tabs(W, H)[1];
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(tab.x + 1.0, tab.y + 1.0));
        assert_eq!(game.hovered(), None);
        game.handle(Event::MouseUp);
        assert_eq!(game.build_tab, BuildTab::Infantry);
    }

    #[test]
    fn the_drag_previews_who_it_would_select() {
        let mut game = in_battle();
        let (from, to) = around_first_group();
        game.handle(Event::MouseMove(from.0, from.1));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(to.0, to.1));
        let previewed = game
            .units
            .iter()
            .filter(|u| game.in_selection_drag(u))
            .count();
        assert_eq!(previewed, FIRST_GROUP);
        assert_eq!(selected_count(&game), 0, "not selected until release");
    }

    #[test]
    fn every_player_gets_units_when_a_battle_starts() {
        let mut game = in_setup();
        let ai = slider(&game, SliderId::AiPlayers);
        drag(&mut game, SliderId::AiPlayers, ai.x_of(3));
        click_widget(&mut game, Action::StartBattle);
        for owner in 0..=3 {
            assert!(game.units.iter().any(|u| u.owner == owner), "owner {owner}");
        }
        assert!(game.units.iter().all(|u| u.owner <= 3));
        assert!(game.units.iter().all(|u| !u.selected));
    }

    #[test]
    fn input_cannot_interrupt_loading() {
        let mut game = in_menu();
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        game.handle(Event::KeyDown(Key::Escape));
        game.handle(Event::KeyDown(Key::Other));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseUp);
        assert_eq!(game.screen, Screen::Loading);
    }

    #[test]
    fn replaying_the_tutorial_restarts_the_loading_timer() {
        let mut game = in_menu();
        for _ in 0..2 {
            click(&mut game, Action::SinglePlayer);
            click(&mut game, Action::Tutorial);
            assert_eq!(game.loading_frame(), 0);
            game.update(LOADING_SECONDS);
            assert_eq!(game.screen, Screen::InGame);
            leave_battle(&mut game);
        }
    }

    fn in_faction_select() -> Game {
        let mut game = in_menu();
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::StartCampaign);
        game
    }

    /// Picks a faction and lets its movie play out, leaving the message box up.
    fn pick(game: &mut Game, faction: Faction) {
        click(game, Action::Faction(faction));
        game.update(MOVIE_SECONDS);
    }

    #[test]
    fn factions_form_a_triangle_of_circles() {
        let game = in_faction_select();
        assert_eq!(game.screen, Screen::FactionSelect);
        let find = |f| {
            *game
                .buttons()
                .iter()
                .find(|b| b.action == Action::Faction(f))
                .unwrap()
        };
        let (a, b, c) = (
            find(Faction::Atreides),
            find(Faction::Harkonnen),
            find(Faction::Ordos),
        );
        assert!(a.y < b.y && b.y == c.y, "A above, B and C level below it");
        assert!(b.x < a.x && a.x < c.x, "A between B and C");
        assert!((a.x - b.x - (c.x - a.x)).abs() < 0.5, "symmetric");
        for button in [a, b, c] {
            assert!(button.is_round());
            assert_eq!(button.w, button.h);
        }
    }

    #[test]
    fn round_buttons_ignore_clicks_in_their_corners() {
        let mut game = in_faction_select();
        let a = game
            .buttons()
            .into_iter()
            .find(|b| b.action == Action::Faction(Faction::Atreides))
            .unwrap();
        game.handle(Event::MouseMove(a.x + 2.0, a.y + 2.0));
        assert_eq!(game.hovered(), None);
        game.handle(Event::MouseMove(a.x + a.w / 2.0, a.y + 2.0));
        assert_eq!(game.hovered(), Some(Action::Faction(Faction::Atreides)));
    }

    #[test]
    fn picking_plays_that_factions_movie_then_asks() {
        for faction in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            let mut game = in_faction_select();
            click(&mut game, Action::Faction(faction));
            assert_eq!(game.screen, Screen::Movie(faction));
            assert_eq!(game.confirming, None);
            game.update(MOVIE_SECONDS);
            assert_eq!(
                game.screen,
                Screen::FactionSelect,
                "returns to the same screen"
            );
            assert_eq!(game.confirming, Some(faction));
        }
    }

    #[test]
    fn a_factions_movie_from_the_disc_lasts_until_it_ends_then_asks() {
        let mut game = in_faction_select();
        click(&mut game, Action::Faction(Faction::Ordos));
        game.start_movie();
        game.update(MOVIE_SECONDS * 10.0);
        assert_eq!(game.screen, Screen::Movie(Faction::Ordos));
        assert!(game.is_playing_movie());
        game.end_movie();
        assert_eq!(game.screen, Screen::FactionSelect);
        assert_eq!(game.confirming, Some(Faction::Ordos));
        assert!(!game.is_playing_movie());
    }

    #[test]
    fn a_skipped_movie_leaves_the_next_movie_screen_on_its_own_time() {
        let mut game = Game::new(W, H);
        game.start_movie();
        game.handle(Event::KeyDown(Key::Other));
        assert_eq!(game.screen, Screen::MainMenu);
        assert!(!game.is_playing_movie());
        game.end_movie();
        assert_eq!(
            game.screen,
            Screen::MainMenu,
            "ending a skipped movie does nothing"
        );

        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::StartCampaign);
        pick(&mut game, Faction::Atreides);
        assert_eq!(game.confirming, Some(Faction::Atreides));
    }

    #[test]
    fn movie_can_be_skipped_by_click_or_key() {
        let mut game = in_faction_select();
        click(&mut game, Action::Faction(Faction::Harkonnen));
        game.handle(Event::KeyDown(Key::Other));
        assert_eq!(game.confirming, Some(Faction::Harkonnen));

        let mut game = in_faction_select();
        click(&mut game, Action::Faction(Faction::Harkonnen));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseUp);
        assert_eq!(game.confirming, Some(Faction::Harkonnen));
    }

    #[test]
    fn cancel_lets_the_player_pick_again() {
        let mut game = in_faction_select();
        pick(&mut game, Faction::Atreides);
        click(&mut game, Action::CancelFaction);
        assert_eq!(game.screen, Screen::FactionSelect);
        assert_eq!(game.confirming, None);

        pick(&mut game, Faction::Ordos);
        assert_eq!(game.confirming, Some(Faction::Ordos));

        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.confirming, None, "escape cancels the message box");
        assert_eq!(game.screen, Screen::FactionSelect);
    }

    #[test]
    fn ok_loads_the_fake_game_whose_only_button_is_back() {
        let mut game = in_faction_select();
        pick(&mut game, Faction::Ordos);
        click(&mut game, Action::ConfirmFaction);
        game.update(OPENING_WAIT_SECONDS + 0.05);
        assert_eq!(game.screen, Screen::Loading);
        assert_eq!(game.loading_frame(), 0);
        game.update(LOADING_SECONDS);
        assert_eq!(game.screen, Screen::InGame);
        assert_eq!(game.faction, Some(Faction::Ordos));
        assert!(game.buttons().is_empty());
    }

    #[test]
    fn message_box_blocks_the_screen_behind_it() {
        let mut game = in_faction_select();
        let behind = buttons(Screen::FactionSelect, W, H);
        pick(&mut game, Faction::Atreides);
        for b in behind {
            game.handle(Event::MouseMove(b.x + b.w / 2.0, b.y + b.h / 2.0));
            game.handle(Event::MouseDown);
            game.handle(Event::MouseUp);
            assert_eq!(game.screen, Screen::FactionSelect, "{} is blocked", b.label);
            assert_eq!(game.confirming, Some(Faction::Atreides));
        }
    }

    #[test]
    fn tutorial_after_a_campaign_has_no_faction() {
        let mut game = in_faction_select();
        pick(&mut game, Faction::Harkonnen);
        click(&mut game, Action::ConfirmFaction);
        game.update(OPENING_WAIT_SECONDS + 0.05);
        game.update(LOADING_SECONDS);
        leave_battle(&mut game);
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        assert_eq!(game.faction, None);
    }

    #[test]
    fn faction_screen_and_message_box_fit() {
        use crate::font::text_width;
        for (w, h) in [
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2880.0, 1800.0),
            (1024.0, 768.0),
            (5120.0, 1440.0),
        ] {
            let (mx, my, mw, mh) = modal_rect(w, h);
            assert!(text_width(CONFIRM_MESSAGE) * small_text_px(h) < mw);
            for b in modal_buttons(w, h) {
                assert!(b.x >= mx && b.x + b.w <= mx + mw && b.y >= my && b.y + b.h <= my + mh);
            }
            let (a, b) = (modal_buttons(w, h)[0], modal_buttons(w, h)[1]);
            assert!(a.x + a.w <= b.x);
            // Their names, under them, reach neither each other nor the screen's edges.
            let houses = faction_buttons(w, h).into_iter().map(|b| {
                let half = text_width(b.label) * 4.0 * ui_scale(h) / 2.0;
                let (middle, under) = (b.x + b.w / 2.0, b.y + b.h);
                (middle - half, middle + half, under)
            });
            let houses: Vec<_> = houses.collect();
            for (i, &(left, right, under)) in houses.iter().enumerate() {
                assert!(left > 0.0 && right < w, "on the screen at {h}");
                for &(other, _, its) in houses.iter().skip(i + 1).filter(|o| o.2 == under) {
                    assert!(right < other, "apart at {h}: {under} {its}");
                }
            }
        }
    }

    fn in_setup() -> Game {
        let mut game = in_menu();
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::SkirmishBattle);
        game
    }

    /// Clicks a setup widget or checkbox row, which `game.buttons()` does not list.
    fn click_widget(game: &mut Game, action: Action) {
        let (w, h) = (game.width, game.height);
        let b = setup_widgets(w, h)
            .into_iter()
            .chain(setup_checkboxes(w, h))
            .chain(opponent_widgets(game.skirmish.ai_players as usize, w, h))
            .find(|b| b.action == action)
            .unwrap();
        game.handle(Event::MouseMove(b.x + b.w / 2.0, b.y + b.h / 2.0));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseUp);
    }

    fn type_key(game: &mut Game, key: Key) {
        game.handle(Event::KeyDown(key));
    }

    #[test]
    fn skirmish_opens_setup_with_the_requested_defaults() {
        let game = in_setup();
        assert_eq!(game.screen, Screen::SkirmishSetup);
        assert_eq!(actions(&game)[0], Action::Back);
        let back = game.buttons()[0];
        assert!(back.x < W / 2.0 && back.y > H / 2.0, "back is bottom left");
        let s = &game.skirmish;
        assert!(s.superweapons && s.living_world && s.crates);
        assert!(
            !s.prebuilt_base && !s.fog_of_war,
            "these two start unchecked"
        );
        assert_eq!(s.allies, [Ally::None, Ally::None]);
    }

    #[test]
    fn setup_columns_sit_in_the_outer_thirds() {
        for (w, h) in [
            (1280.0, 720.0),
            (2880.0, 1800.0),
            (1024.0, 768.0),
            (5120.0, 1440.0),
        ] {
            for b in setup_widgets(w, h) {
                let right = matches!(b.action, Action::MapDropdown | Action::SetDifficulty(_));
                if right {
                    assert!(
                        b.x >= w * 2.0 / 3.0 - 0.5 && b.x + b.w <= w + 0.5,
                        "{}",
                        b.label
                    );
                } else {
                    assert!(b.x >= 0.0 && b.x + b.w <= w / 3.0 + 0.5, "{}", b.label);
                }
            }
            let (mx, _, size) = minimap_rect(w, h);
            assert!(mx >= w * 2.0 / 3.0 && mx + size <= w, "minimap at {w}x{h}");
        }
    }

    #[test]
    fn setup_slider_ranges_match_the_request() {
        let range: Vec<_> = setup_sliders(W, H)
            .iter()
            .map(|s| (s.label, s.min, s.max))
            .collect();
        assert_eq!(
            range,
            [("AI Players", 1, 7), ("Money", 0, 30000), ("Units", 0, 30)]
        );
    }

    #[test]
    fn setup_sliders_drag_and_money_snaps_to_500() {
        let mut game = in_setup();
        let money = slider(&game, SliderId::Money);
        drag(
            &mut game,
            SliderId::Money,
            money.track_x + money.track_w * 0.5,
        );
        assert_eq!(game.skirmish.money, 15000);
        drag(&mut game, SliderId::Money, money.x_of(12340));
        assert_eq!(game.skirmish.money % 500, 0);
        drag(&mut game, SliderId::Money, W + 1000.0);
        assert_eq!(game.skirmish.money, 30000);
        drag(&mut game, SliderId::AiPlayers, -1000.0);
        assert_eq!(game.skirmish.ai_players, 1);
        drag(&mut game, SliderId::Units, W + 1000.0);
        assert_eq!(game.skirmish.units, 30);
    }

    #[test]
    fn map_dropdown_opens_selects_and_closes() {
        let mut game = in_setup();
        click_widget(&mut game, Action::MapDropdown);
        assert!(game.dropdown_open);
        click(&mut game, Action::SelectMap(3));
        assert_eq!(game.skirmish.map, 3);
        assert!(!game.dropdown_open);
    }

    #[test]
    fn the_whole_map_list_fits_the_screen_and_every_map_can_be_played() {
        for (w, h) in [
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2880.0, 1800.0),
            (1024.0, 768.0),
            (5120.0, 1440.0),
        ] {
            let items = map_items(MapFolder::Skirmish, 0, w, h);
            assert_eq!(items.len(), maps::list().len());
            let last = items.last().unwrap();
            assert!(last.y + last.h <= h, "at {w}x{h}");
            for item in &items {
                let Action::SelectMap(map) = item.action else {
                    continue;
                };
                // The name from the left, and how many players from the right, apart.
                let text = |text: &str| crate::font::text_width(text) * small_text_px(h);
                let note = text(&players_note(maps::list()[map].players));
                assert!(
                    text(item.label) + note + 48.0 * ui_scale(h) <= item.w,
                    "{} at {w}x{h}",
                    item.label
                );
            }
        }
        assert_eq!(players_note(4), "4 players");
        for map in 0..maps::list().len() {
            let mut game = in_setup();
            click_widget(&mut game, Action::MapDropdown);
            click(&mut game, Action::SelectMap(map));
            click_widget(&mut game, Action::StartBattle);
            game.update(LOADING_SECONDS);
            assert_eq!(game.screen, Screen::InGame);
            assert_eq!(game.battle_map, map);
            assert!(!game.units.is_empty());
        }
    }

    #[test]
    fn as_many_maps_as_the_disc_has_can_be_scrolled_to_on_the_screen_with_their_names() {
        const NAMES: [&str; 3] = ["Giedi Prime : Three Bridges", "Fishers Plain", "Sihaya"];
        for (w, h) in [
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2880.0, 1800.0),
            (1024.0, 768.0),
            (5120.0, 1440.0),
        ] {
            for (count, tabs) in [(34, false), (48, true)] {
                let entries = NAMES.iter().copied().cycle().take(count).enumerate();
                let most =
                    ListLayout::new(entries.clone().map(|(_, l)| l), tabs, w, h).most_scroll();
                let mut seen = Vec::new();
                for scroll in 0..=most + 1 {
                    let items = list_items(entries.clone(), tabs, scroll, w, h);
                    for item in &items {
                        assert!(item.x >= 0.0 && item.x + item.w <= w, "at {w}x{h}");
                        assert!(item.y + item.h <= h, "at {w}x{h}");
                        let width = crate::font::text_width(item.label) * small_text_px(h);
                        assert!(width + 16.0 * ui_scale(h) < item.w, "at {w}x{h}");
                        seen.push(item.action);
                    }
                }
                seen.sort_by_key(|action| match action {
                    Action::SelectMap(map) => *map,
                    _ => usize::MAX,
                });
                seen.dedup();
                assert_eq!(seen.len(), count, "each in some column at {w}x{h}");
            }
            let first = list_items([(0, "Sihaya")].into_iter(), false, 0, w, h)[0];
            assert_eq!(first.x, setup_column(false, w, h).0, "under the dropdown");
        }
    }

    #[test]
    fn the_wheel_scrolls_the_open_map_list_no_further_than_it_goes() {
        let mut game = in_setup();
        click_widget(&mut game, Action::MapDropdown);
        let zoom = game.camera.zoom;
        game.handle(Event::Wheel(-3.0));
        assert_eq!(game.map_scroll, 0, "the test maps all fit");
        game.handle(Event::Wheel(1.0));
        assert_eq!(game.map_scroll, 0);
        assert_eq!(game.camera.zoom, zoom);
        assert!(game.dropdown_open);
    }

    #[test]
    fn open_dropdown_blocks_what_is_under_it_and_closes_on_outside_click() {
        let mut game = in_setup();
        click_widget(&mut game, Action::MapDropdown);
        let item = map_items(MapFolder::Skirmish, 0, W, H)[0];
        game.handle(Event::MouseMove(
            item.x + item.w / 2.0,
            item.y + item.h / 2.0,
        ));
        assert!(matches!(game.hovered(), Some(Action::SelectMap(_))));

        game.handle(Event::MouseMove(1.0, 1.0));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseUp);
        assert!(!game.dropdown_open);
        assert_eq!(game.skirmish.difficulty, Difficulty::Normal);

        click_widget(&mut game, Action::MapDropdown);
        game.handle(Event::KeyDown(Key::Escape));
        assert!(!game.dropdown_open);
        assert_eq!(
            game.screen,
            Screen::SkirmishSetup,
            "escape only closed the list"
        );
    }

    #[test]
    fn difficulty_radios_are_exclusive() {
        let mut game = in_setup();
        for difficulty in [Difficulty::Hard, Difficulty::Easy, Difficulty::Normal] {
            click_widget(&mut game, Action::SetDifficulty(difficulty));
            assert_eq!(game.skirmish.difficulty, difficulty);
        }
    }

    #[test]
    fn setup_checkboxes_flip_only_themselves() {
        let mut game = in_setup();
        click_widget(&mut game, Action::Toggle(Toggle::FogOfWar));
        click_widget(&mut game, Action::Toggle(Toggle::Crates));
        assert!(game.skirmish.fog_of_war);
        assert!(!game.skirmish.crates);
        assert!(
            game.skirmish.superweapons
                && !game.skirmish.prebuilt_base
                && game.skirmish.living_world
        );
    }

    #[test]
    fn commander_name_accepts_typing_and_stops_at_the_limit() {
        let mut game = in_setup();
        type_key(&mut game, Key::Char('x'));
        assert_eq!(
            game.skirmish.commander, "Commander",
            "ignored until the field is clicked"
        );

        click_widget(&mut game, Action::NameField);
        assert!(game.name_focused);
        for _ in 0.."Commander".len() {
            type_key(&mut game, Key::Backspace);
        }
        type_key(&mut game, Key::Backspace);
        assert_eq!(game.skirmish.commander, "");
        for c in "Lana".chars() {
            type_key(&mut game, Key::Char(c));
        }
        assert_eq!(game.skirmish.commander, "Lana");
        for _ in 0..40 {
            type_key(&mut game, Key::Char('z'));
        }
        assert_eq!(game.skirmish.commander.len(), COMMANDER_NAME_MAX);
    }

    #[test]
    fn name_focus_ends_on_enter_escape_or_click_elsewhere() {
        let mut game = in_setup();
        click_widget(&mut game, Action::NameField);
        type_key(&mut game, Key::Enter);
        assert!(!game.name_focused);

        click_widget(&mut game, Action::NameField);
        type_key(&mut game, Key::Escape);
        assert!(!game.name_focused);
        assert_eq!(
            game.screen,
            Screen::SkirmishSetup,
            "escape did not leave the screen"
        );

        click_widget(&mut game, Action::NameField);
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseUp);
        assert!(!game.name_focused);
    }

    #[test]
    fn faction_planet_cycles_a_h_o() {
        let mut game = in_setup();
        assert_eq!(game.skirmish.faction, Faction::Atreides);
        for expected in [Faction::Harkonnen, Faction::Ordos, Faction::Atreides] {
            click_widget(&mut game, Action::CycleFaction);
            assert_eq!(game.skirmish.faction, expected);
        }
    }

    #[test]
    fn a_side_cannot_befriend_the_same_mini_faction_twice() {
        let mut game = in_setup();
        // Every combination reachable by clicking either slot stays free of duplicates.
        for click_slot in [
            0, 1, 1, 0, 1, 0, 0, 1, 1, 1, 0, 0, 0, 1, 0, 1, 1, 0, 1, 1, 1, 0,
        ] {
            click_widget(&mut game, Action::CycleAlly(click_slot));
            let [left, right] = game.skirmish.allies;
            assert!(left == Ally::None || left != right, "{left:?} twice");
        }

        let mut allies = [Ally::Tleilaxu, Ally::None];
        cycle_ally(&mut allies, 1);
        assert_eq!(allies, [Ally::Tleilaxu, Ally::Ix], "T is skipped");

        let mut allies = [Ally::Sardaukar, Ally::Fremen];
        cycle_ally(&mut allies, 1);
        assert_eq!(
            allies,
            [Ally::Sardaukar, Ally::None],
            "S is skipped, none is still allowed"
        );

        let mut allies = [Ally::None, Ally::None];
        cycle_ally(&mut allies, 0);
        cycle_ally(&mut allies, 0);
        cycle_ally(&mut allies, 1);
        assert_eq!(
            allies,
            [Ally::Ix, Ally::Tleilaxu],
            "both slots can be filled"
        );
    }

    #[test]
    fn opponents_cannot_befriend_the_same_mini_faction_twice() {
        let mut game = in_setup();
        click_widget(&mut game, Action::CycleOpponentAlly(0, 0));
        click_widget(&mut game, Action::CycleOpponentAlly(0, 1));
        assert_eq!(
            game.skirmish.opponents[0].allies,
            [Ally::Tleilaxu, Ally::Ix]
        );
    }

    #[test]
    fn each_ally_cycles_through_five_shapes_and_none_on_its_own() {
        let mut game = in_setup();
        let mut seen = Vec::new();
        for _ in 0..6 {
            click_widget(&mut game, Action::CycleAlly(1));
            seen.push(game.skirmish.allies[1]);
        }
        assert_eq!(
            seen,
            [
                Ally::Tleilaxu,
                Ally::Ix,
                Ally::Guild,
                Ally::Fremen,
                Ally::Sardaukar,
                Ally::None
            ]
        );
        assert_eq!(game.skirmish.allies[0], Ally::None);
        click_widget(&mut game, Action::CycleAlly(0));
        assert_eq!(game.skirmish.allies, [Ally::Tleilaxu, Ally::None]);
    }

    fn set_ai_players(game: &mut Game, count: i32) {
        let s = slider(game, SliderId::AiPlayers);
        drag(game, SliderId::AiPlayers, s.x_of(count));
        assert_eq!(game.skirmish.ai_players, count);
    }

    fn active_colors(game: &Game) -> Vec<TeamColor> {
        game.skirmish.opponents[..game.skirmish.ai_players as usize]
            .iter()
            .map(|o| o.color)
            .collect()
    }

    #[test]
    fn ai_players_slider_fills_and_empties_the_opponent_slots() {
        let mut game = in_setup();
        let row_of = |game: &Game, slot| {
            let (x, y, _, h) = opponent_row(slot, game.width, game.height);
            (x + 1.0, y + h / 2.0)
        };
        for count in [1, 7, 2] {
            set_ai_players(&mut game, count);
            for slot in 0..OPPONENT_SLOTS {
                let (x, y) = row_of(&game, slot);
                game.handle(Event::MouseMove(x, y));
                let expected = (slot < count as usize).then_some(Action::CycleOpponentKind(slot));
                assert_eq!(game.hovered(), expected, "slot {slot} with {count} players");
            }
        }
    }

    #[test]
    fn every_player_holds_a_different_color_at_any_count() {
        let mut game = in_setup();
        for count in [1, 7, 3, 5, 7] {
            set_ai_players(&mut game, count);
            let mut colors = active_colors(&game);
            colors.push(game.skirmish.color);
            let total = colors.len();
            colors.dedup_by(|a, b| a == b);
            for (i, a) in colors.iter().enumerate() {
                assert!(
                    !colors[i + 1..].contains(a),
                    "{a:?} is held twice at {count}"
                );
            }
            assert_eq!(colors.len(), total);
        }
    }

    #[test]
    fn colors_held_by_opponents_are_not_offered_to_the_player() {
        let mut game = in_setup();
        for count in 1..=7 {
            set_ai_players(&mut game, count);
            let offered = game.skirmish.available_colors();
            assert_eq!(offered.len(), 8 - count as usize);
            assert!(offered.contains(&game.skirmish.color), "own color stays");
            for held in active_colors(&game) {
                assert!(!offered.contains(&held));
            }
        }
    }

    #[test]
    fn color_bar_opens_into_slots_and_closes_on_pick() {
        let mut game = in_setup();
        set_ai_players(&mut game, 3);
        let free = game.skirmish.available_colors();
        let pick = *free.last().unwrap();
        click_widget(&mut game, Action::ColorBar);
        assert!(game.color_open);
        assert_eq!(game.buttons().len(), free.len());
        click(&mut game, Action::PickColor(pick));
        assert_eq!(game.skirmish.color, pick);
        assert!(!game.color_open);
    }

    #[test]
    fn open_color_bar_blocks_other_controls_and_escape_closes_it() {
        let mut game = in_setup();
        click_widget(&mut game, Action::ColorBar);
        let play = setup_widgets(W, H)
            .into_iter()
            .find(|b| b.action == Action::StartBattle)
            .unwrap();
        game.handle(Event::MouseMove(play.x + 1.0, play.y + 1.0));
        assert_eq!(game.hovered(), None);
        let ai = slider(&game, SliderId::AiPlayers);
        game.handle(Event::MouseMove(ai.x_of(7), ai.cy));
        assert_eq!(game.hovered_slider(), None);
        game.handle(Event::KeyDown(Key::Escape));
        assert!(!game.color_open);
        assert_eq!(game.screen, Screen::SkirmishSetup);
    }

    #[test]
    fn picking_a_color_leaves_opponents_alone_and_new_opponents_avoid_it() {
        let mut game = in_setup();
        set_ai_players(&mut game, 3);
        let before = active_colors(&game);
        let pick = *game.skirmish.available_colors().last().unwrap();
        click_widget(&mut game, Action::ColorBar);
        click(&mut game, Action::PickColor(pick));
        assert_eq!(active_colors(&game), before);

        set_ai_players(&mut game, 7);
        assert!(!active_colors(&game).contains(&pick));
        assert_eq!(&active_colors(&game)[..3], &before[..]);
    }

    #[test]
    fn removing_an_opponent_frees_its_color() {
        let mut game = in_setup();
        set_ai_players(&mut game, 7);
        let last = active_colors(&game)[6];
        assert!(!game.skirmish.available_colors().contains(&last));
        set_ai_players(&mut game, 6);
        assert!(game.skirmish.available_colors().contains(&last));
    }

    #[test]
    fn opponent_controls_cycle_independently() {
        let mut game = in_setup();
        set_ai_players(&mut game, 2);
        let mut kinds = Vec::new();
        for _ in 0..3 {
            click_widget(&mut game, Action::CycleOpponentKind(1));
            kinds.push(game.skirmish.opponents[1].kind.label());
        }
        assert_eq!(kinds, ["Attacker", "Defensive", "Competent"]);

        let before = game.skirmish.opponents[1].faction;
        click_widget(&mut game, Action::CycleOpponentFaction(1));
        assert_eq!(game.skirmish.opponents[1].faction, before.next());
        for _ in 0..2 {
            click_widget(&mut game, Action::CycleOpponentAlly(1, 1));
        }
        assert_eq!(game.skirmish.opponents[1].allies, [Ally::None, Ally::Ix]);
        assert_eq!(game.skirmish.opponents[0].allies, [Ally::None, Ally::None]);
    }

    #[test]
    fn opponent_rows_fit_the_middle_third_and_above_nothing() {
        use crate::font::text_width;
        for (w, h) in [
            (1280.0, 720.0),
            (1440.0, 900.0),
            (1920.0, 1080.0),
            (2880.0, 1800.0),
            (1024.0, 768.0),
            (5120.0, 1440.0),
        ] {
            let px = small_text_px(h);
            for b in opponent_widgets(OPPONENT_SLOTS, w, h) {
                assert!(
                    b.x >= w / 3.0 && b.x + b.w <= w * 2.0 / 3.0,
                    "{} at {w}x{h}",
                    b.label
                );
                assert!(b.y + b.h < buttons(Screen::SkirmishSetup, w, h)[0].y);
                if let Action::CycleOpponentKind(_) = b.action {
                    for kind in [
                        OpponentKind::Defensive,
                        OpponentKind::Competent,
                        OpponentKind::Attacker,
                    ] {
                        assert!(
                            text_width(kind.label()) * px < b.w,
                            "{} at {h}",
                            kind.label()
                        );
                    }
                }
            }
            let all = opponent_widgets(OPPONENT_SLOTS, w, h);
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    assert!(
                        a.x + a.w <= b.x + 0.01
                            || b.x + b.w <= a.x + 0.01
                            || a.y + a.h <= b.y + 0.01
                            || b.y + b.h <= a.y + 0.01,
                        "{:?} overlaps {:?} at {w}x{h}",
                        a.action,
                        b.action
                    );
                }
            }
        }
    }

    #[test]
    fn color_bar_sits_under_the_faction_and_play_just_under_it() {
        let all = setup_widgets(W, H);
        let find = |action| *all.iter().find(|b| b.action == action).unwrap();
        let (faction, bar, play) = (
            find(Action::CycleFaction),
            find(Action::ColorBar),
            find(Action::StartBattle),
        );
        assert!(faction.y + faction.h < bar.y);
        assert!(bar.y + bar.h <= play.y);
        assert!(
            play.y - (bar.y + bar.h) < 30.0 * ui_scale(H),
            "play is just under the bar"
        );
    }

    /// The ids of the first two of the player's units that can be selected in groups.
    fn two_soldiers(game: &Game) -> (u32, u32) {
        let mut soldiers = game
            .units
            .iter()
            .filter(|u| u.is_selected_in_groups(0))
            .map(|u| u.id);
        (soldiers.next().unwrap(), soldiers.next().unwrap())
    }

    fn select_ids(game: &mut Game, ids: &[u32]) {
        for unit in &mut game.units {
            unit.selected = ids.contains(&unit.id);
        }
    }

    fn selected_ids(game: &Game) -> Vec<u32> {
        game.selected_units().iter().map(|u| u.id).collect()
    }

    #[test]
    fn a_number_key_selects_those_assigned_to_it_even_out_of_view() {
        let mut game = in_battle();
        let (first, second) = two_soldiers(&game);
        select_ids(&mut game, &[first]);
        game.handle(Event::NumberKey(1, Some(Modifier::Control)));
        select_ids(&mut game, &[second]);

        let enemy = game.units.iter().find(|u| u.owner == 1).copied().unwrap();
        game.camera.look_at(enemy.x, enemy.z);
        game.handle(Event::NumberKey(1, None));
        assert_eq!(selected_ids(&game), [first]);
    }

    #[test]
    fn shift_and_a_number_key_adds_to_the_selection() {
        let mut game = in_battle();
        let (first, second) = two_soldiers(&game);
        select_ids(&mut game, &[first]);
        game.handle(Event::NumberKey(9, Some(Modifier::Control)));
        select_ids(&mut game, &[second]);
        game.handle(Event::NumberKey(9, Some(Modifier::Shift)));
        assert_eq!(selected_ids(&game), [first, second]);
    }

    #[test]
    fn assigning_a_number_key_replaces_what_it_held() {
        let mut game = in_battle();
        let (first, second) = two_soldiers(&game);
        select_ids(&mut game, &[first]);
        game.handle(Event::NumberKey(2, Some(Modifier::Control)));
        select_ids(&mut game, &[second]);
        game.handle(Event::NumberKey(2, Some(Modifier::Control)));
        select_ids(&mut game, &[]);
        game.handle(Event::NumberKey(2, None));
        assert_eq!(selected_ids(&game), [second]);
    }

    #[test]
    fn assigning_with_nothing_selected_keeps_what_the_key_held() {
        let mut game = in_battle();
        let (first, _) = two_soldiers(&game);
        select_ids(&mut game, &[first]);
        game.handle(Event::NumberKey(3, Some(Modifier::Control)));
        select_ids(&mut game, &[]);
        game.handle(Event::NumberKey(3, Some(Modifier::Control)));
        game.handle(Event::NumberKey(3, None));
        assert_eq!(selected_ids(&game), [first]);
    }

    #[test]
    fn a_number_key_with_none_left_keeps_the_selection() {
        let mut game = in_battle();
        let (first, second) = two_soldiers(&game);
        select_ids(&mut game, &[first]);
        game.handle(Event::NumberKey(4, Some(Modifier::Control)));
        game.units.retain(|u| u.id != first);
        select_ids(&mut game, &[second]);
        game.handle(Event::NumberKey(4, None));
        assert_eq!(
            selected_ids(&game),
            [second],
            "an empty key changes nothing"
        );
        game.handle(Event::NumberKey(5, None));
        assert_eq!(selected_ids(&game), [second], "as does one never assigned");
    }

    #[test]
    fn number_keys_do_nothing_while_paused() {
        let mut game = in_battle();
        let (first, second) = two_soldiers(&game);
        select_ids(&mut game, &[first]);
        game.handle(Event::NumberKey(1, Some(Modifier::Control)));
        select_ids(&mut game, &[second]);
        game.handle(Event::KeyDown(Key::Pause));
        game.handle(Event::NumberKey(1, None));
        assert_eq!(selected_ids(&game), [second]);
    }

    #[test]
    fn a_unit_knows_the_lowest_number_key_it_is_under() {
        let mut game = in_battle();
        let (first, second) = two_soldiers(&game);
        assert_eq!(game.group_number(first), None);
        select_ids(&mut game, &[first]);
        game.handle(Event::NumberKey(4, Some(Modifier::Control)));
        game.handle(Event::NumberKey(2, Some(Modifier::Control)));
        assert_eq!(game.group_number(first), Some(2));
        assert_eq!(game.group_number(second), None);
    }

    #[test]
    fn dragging_while_placing_turns_the_squares_and_the_next_click_builds_it_that_way() {
        let mut game = in_battle();
        click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
        game.site = Site::Placing(Role::Factory);
        // Somewhere there is room for it the way it will end up.
        game.placing_facing = units::Facing::RightBottom;
        let (x, y) = buildable_spot_on_screen(&mut game);
        game.placing_facing = units::Facing::LeftBottom;
        let before = game.units.len();
        game.handle(Event::MouseMove(x, y));
        let exits = |game: &Game| {
            game.placing_squares()
                .iter()
                .filter(|(_, square)| *square == PlaceSquare::Exit)
                .count()
        };
        let plain = game.placing_plot().unwrap().1;

        game.handle(Event::MouseDown);
        assert_eq!(game.placing_arrow(), None, "no arrow before it turns");
        game.handle(Event::MouseMove(x + 60.0, y - 60.0));
        assert_eq!(
            game.placing_plot().unwrap().1.u,
            plain.u,
            "the squares stay put"
        );
        assert_eq!(game.placing_facing, units::Facing::RightTop);
        assert!(game.selection_ground().is_none(), "no selection box");
        assert_eq!(
            game.placing_arrow().map(|(_, way)| way),
            Some(units::Facing::RightTop.way_out()),
            "an arrow points the way it looks"
        );
        game.handle(Event::MouseMove(x + 60.0, y + 60.0));
        assert_eq!(game.placing_facing, units::Facing::RightBottom);
        assert_eq!(exits(&game), 2);
        let turned = game.placing_plot().unwrap().1;
        assert_eq!((turned.cols, turned.rows), (plain.rows, plain.cols));
        game.handle(Event::MouseUp);
        assert_eq!(game.placing_arrow(), None, "the arrow goes with the button");
        assert_eq!(game.units.len(), before, "a drag builds nothing");
        assert_eq!(game.site, Site::Placing(Role::Factory), "still placing");

        game.handle(Event::MouseMove(x, y));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseUp);
        assert_eq!(game.units.len(), before + 1, "the next click does");
        let built = *game.units.last().unwrap();
        assert_eq!(built.facing, units::Facing::RightBottom);
        assert_eq!((built.plot().unwrap().cols, built.plot().unwrap().rows), {
            let (cols, rows) = Role::Factory.plot_size(built.house);
            (rows, cols)
        });
    }

    #[test]
    fn an_explosion_shows_nothing_of_ours_over_it() {
        let mut game = cursor_on_open_ground();
        let before = crate::render::build_frame(&game).effects.len();
        let at = (game.camera.x, 22.63, game.camera.z);
        game.combat.explode(at, 45.25);
        assert_eq!(crate::render::build_frame(&game).effects.len(), before);
    }

    #[test]
    fn a_new_battle_forgets_the_number_keys() {
        let mut game = in_battle();
        let (first, _) = two_soldiers(&game);
        select_ids(&mut game, &[first]);
        game.handle(Event::NumberKey(1, Some(Modifier::Control)));
        game.start_battle(0, None, BattleKind::Tutorial);
        assert!(game.control_groups[0].is_empty());
    }

    fn in_battle() -> Game {
        in_battle_as(Faction::Atreides)
    }

    /// A skirmish with the player of this house.
    fn in_battle_as(house: Faction) -> Game {
        let mut game = in_setup();
        game.skirmish.faction = house;
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        assert_eq!(game.screen, Screen::InGame);
        with_bases(&mut game);
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game
    }

    /// Swaps a battle's lone MCVs for bases already built and armies standing by them, the way a
    /// battle well under way looks.
    fn with_bases(game: &mut Game) {
        let colors: Vec<TeamColor> = game.stats_rows().iter().map(|row| row.color).collect();
        game.units = units::spawn_bases(battlefield::terrain(game.battle_map), &colors);
        let houses: Vec<Faction> = (0..colors.len()).map(|o| game.faction_of(o)).collect();
        for unit in &mut game.units {
            unit.house = houses[unit.owner];
        }
        game.next_unit_id = game.units.len() as u32;
        game.home = battlefield::MAP_MIDDLE;
        game.camera = Camera::centered();
        game.update_fog();
    }

    #[test]
    fn play_uses_the_selected_map_and_looks_at_the_players_mcv() {
        let mut game = in_setup();
        click_widget(&mut game, Action::MapDropdown);
        click(&mut game, Action::SelectMap(2));
        click_widget(&mut game, Action::StartBattle);
        assert_eq!(game.battle_map, 2);
        assert_eq!((game.camera.x, game.camera.z), game.home());
    }

    #[test]
    fn the_cursor_at_an_edge_scrolls_only_on_the_battlefield() {
        let mut game = in_battle();
        let start = game.camera;
        game.update(0.5);
        assert_eq!(game.camera, start, "cursor in the middle");

        let on_screen = |camera: Camera| battlefield::across_and_down(camera.x, camera.z);
        game.handle(Event::MouseMove(W - 1.0, H / 2.0));
        game.update(0.5);
        let (across, down) = on_screen(game.camera);
        assert!(across > on_screen(start).0, "the right edge moves right");
        assert!((down - on_screen(start).1).abs() < 0.01);

        let before = game.camera;
        game.handle(Event::MouseMove(W / 2.0, 0.0));
        game.update(0.5);
        assert!(
            on_screen(game.camera).1 < on_screen(before).1,
            "the top edge moves up"
        );

        let before = game.camera;
        leave_battle(&mut game);
        game.handle(Event::MouseMove(W - 1.0, H / 2.0));
        game.update(0.5);
        assert_eq!(game.camera, before, "menus do not scroll");
    }

    #[test]
    fn scroll_rate_option_sets_the_speed() {
        let moved = |rate: i32| {
            let mut game = in_battle();
            game.settings.scroll_rate = rate;
            game.handle(Event::MouseMove(W - 1.0, H / 2.0));
            game.update(0.1);
            game.camera.x - Camera::centered().x
        };
        assert!((moved(10) - moved(5) * 2.0).abs() < 1e-3);
    }

    #[test]
    fn scrolling_stops_while_another_app_is_in_front() {
        let mut game = in_battle();
        let start = game.camera;
        game.handle(Event::MouseMove(W - 1.0, H / 2.0));
        game.handle(Event::Focus(false));
        game.update(0.5);
        assert_eq!(game.camera, start);
        game.handle(Event::Focus(true));
        game.update(0.5);
        assert!(game.camera.x > start.x);
    }

    fn settle_zoom(game: &mut Game) {
        // Parked mid-screen so that edge scrolling stays out of the way.
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        for _ in 0..300 {
            game.update(0.016);
        }
    }

    #[test]
    fn the_wheel_and_a_pinch_zoom_and_keys_and_fingers_turn_only_on_the_battlefield() {
        let mut game = in_battle();
        settle_zoom(&mut game);
        let usual = game.camera;
        game.handle(Event::Wheel(100.0));
        settle_zoom(&mut game);
        assert!(
            game.camera.zoom > usual.zoom,
            "wheel away from the player zooms in"
        );
        let near_in = game.camera.zoom;
        game.handle(Event::Wheel(-100.0));
        settle_zoom(&mut game);
        assert!(game.camera.zoom < usual.zoom);
        game.handle(Event::Magnify(0.2));
        assert!(game.camera.zoom > usual.zoom * 0.0 && game.camera.zoom < near_in);
        let pinched = game.camera.zoom;
        game.handle(Event::Magnify(0.2));
        assert!(game.camera.zoom > pinched, "fingers spread apart zoom in");
        game.handle(Event::Rotate(90.0));
        assert!((game.camera.yaw - usual.yaw - 90f32.to_radians()).abs() < 1e-4);
        game.handle(Event::KeyDown(Key::Char('/')));
        settle_zoom(&mut game);
        assert!(
            (game.camera.yaw - usual.yaw).abs() < 1e-3,
            "and back as it was"
        );
        game.handle(Event::KeyDown(Key::Char('.')));
        settle_zoom(&mut game);
        assert!(game.camera.yaw > usual.yaw);

        let mut game = in_setup();
        let before = game.camera;
        game.handle(Event::Wheel(100.0));
        game.handle(Event::Magnify(0.5));
        game.handle(Event::Rotate(45.0));
        for _ in 0..50 {
            game.update(0.016);
        }
        assert_eq!(
            (game.camera.zoom, game.camera.yaw),
            (before.zoom, before.yaw),
            "menus ignore it"
        );
    }

    #[test]
    fn a_new_battle_opens_with_the_originals_sweep_in_whatever_the_last_one_ended_at() {
        let mut game = in_battle();
        settle_zoom(&mut game);
        let usual = game.camera;
        game.handle(Event::Wheel(5.0));
        game.handle(Event::Rotate(30.0));
        settle_zoom(&mut game);
        assert!(game.camera.zoom > usual.zoom);
        leave_battle(&mut game);
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        game.update(LOADING_SECONDS);
        assert!(game.camera.zoom < usual.zoom, "it starts out far");
        settle_zoom(&mut game);
        assert_eq!((game.camera.zoom, game.camera.yaw), (usual.zoom, usual.yaw));
    }

    fn type_into(game: &mut Game, text: &str) {
        for c in text.chars() {
            game.handle(Event::KeyDown(Key::Char(c)));
        }
    }

    #[test]
    fn the_console_opens_with_a_tilde_takes_the_keys_and_closes_again() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Char('~')));
        assert!(game.console.open);
        type_into(&mut game, "adds");
        game.handle(Event::KeyDown(Key::Backspace));
        game.handle(Event::KeyDown(Key::Tab));
        game.handle(Event::NumberKey(1, None));
        assert_eq!(
            game.console.line, "add ",
            "the s taken off, the word completed"
        );
        assert!(!game.stats_open, "Tab stays in the console");
        game.handle(Event::KeyDown(Key::Char('`')));
        assert!(!game.console.open);
        assert_eq!(game.console.line, "add ", "kept for when it opens again");
        game.handle(Event::KeyDown(Key::Tab));
        assert!(game.stats_open, "the game has its keys back");
    }

    #[test]
    fn tab_completes_what_add_puts_or_lists_what_fits() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Char('~')));
        type_into(&mut game, "add hkdev");
        game.handle(Event::KeyDown(Key::Tab));
        assert_eq!(game.console.line, "add HKDevastator ");
        game.console.line = "add AT".to_string();
        let before = game.console.lines.len();
        game.handle(Event::KeyDown(Key::Tab));
        assert_eq!(game.console.line, "add AT", "too many fit to go further");
        let listed: Vec<&str> = game.console.lines[before..]
            .iter()
            .map(|(kind, line)| {
                assert_eq!(*kind, ConsoleLine::Help);
                line.as_str()
            })
            .collect();
        let listed = listed.join("  ");
        assert!(listed.contains("ATSonicTank") && listed.contains("ATConYard"));
        assert!(!listed.contains("HKDevastator"));
    }

    #[test]
    fn add_puts_one_where_the_map_is_clicked_until_called_off() {
        let mut game = in_battle();
        let (x, y) = buildable_spot_on_screen(&mut game);
        let count = |game: &Game, role, owner| {
            game.units
                .iter()
                .filter(|u| u.role == role && u.owner == owner)
                .count()
        };
        let devastators = count(&game, Role::HkDevastator, 1);
        game.handle(Event::KeyDown(Key::Char('~')));
        type_into(&mut game, "add hkdevastator 1");
        game.handle(Event::KeyDown(Key::Enter));
        assert!(game.console.line.is_empty());
        click_at(&mut game, x, y);
        click_at(&mut game, x, y);
        assert_eq!(count(&game, Role::HkDevastator, 1), devastators + 2);
        game.handle(Event::RightDown);
        click_at(&mut game, x, y);
        assert_eq!(count(&game, Role::HkDevastator, 1), devastators + 2);

        let barracks = count(&game, Role::Barracks, 0);
        type_into(&mut game, "add ORBarracks");
        game.handle(Event::KeyDown(Key::Enter));
        click_at(&mut game, x, y);
        assert_eq!(count(&game, Role::Barracks, 0), barracks + 1);
        let built = game.units.last().unwrap();
        assert_eq!(built.house, Faction::Ordos);

        type_into(&mut game, "add Nothing");
        game.handle(Event::KeyDown(Key::Enter));
        assert_eq!(
            game.console.lines.last().unwrap(),
            &(ConsoleLine::Said, "Nothing is called Nothing".to_string())
        );
        type_into(&mut game, "add HKDevastator 9");
        game.handle(Event::KeyDown(Key::Enter));
        assert!(
            game.console
                .lines
                .last()
                .unwrap()
                .1
                .starts_with("There is no side 9")
        );
    }

    #[test]
    fn up_brings_back_the_commands_typed_before_and_down_goes_forward_again() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Char('~')));
        game.handle(Event::KeyDown(Key::Up));
        assert_eq!(game.console.line, "", "nothing typed yet");
        for command in ["help", "add Nothing", "add Nothing", "help"] {
            type_into(&mut game, command);
            game.handle(Event::KeyDown(Key::Enter));
        }
        let up = |game: &mut Game| {
            game.handle(Event::KeyDown(Key::Up));
            game.console.line.clone()
        };
        assert_eq!(up(&mut game), "help");
        assert_eq!(
            up(&mut game),
            "add Nothing",
            "the same twice running kept once"
        );
        assert_eq!(up(&mut game), "help");
        assert_eq!(up(&mut game), "help", "the first stays");
        game.handle(Event::KeyDown(Key::Down));
        assert_eq!(game.console.line, "add Nothing");
        game.handle(Event::KeyDown(Key::Down));
        game.handle(Event::KeyDown(Key::Down));
        assert_eq!(game.console.line, "", "past the last, an empty line");
        assert_eq!(
            game.console.lines.last().unwrap().0,
            ConsoleLine::Help,
            "help's own colour"
        );
    }

    /// Types a line into the open console and gives back the last line it answered.
    fn command(game: &mut Game, line: &str) -> String {
        game.console.open = true;
        type_into(game, line);
        game.handle(Event::KeyDown(Key::Enter));
        game.console.lines.last().unwrap().1.clone()
    }

    #[test]
    fn the_console_gives_money_lifts_the_fog_and_ends_a_battle() {
        let mut game = in_fog_battle();
        let money = game.money[0];
        assert_eq!(
            command(&mut game, "money 500"),
            format!("Side 0 has {} credits", money + 500)
        );
        assert_eq!(game.money[0], money + 500);
        command(&mut game, "money 7 1");
        assert!(command(&mut game, "money 7 9").starts_with("There is no side 9"));
        assert_eq!(command(&mut game, "reveal"), "The fog of war is lifted");
        assert!(game.fog.is_none());
        assert_eq!(
            command(&mut game, "reveal"),
            "This battle has no fog of war"
        );
        command(&mut game, "win");
        assert_eq!(game.outcome, Some(Outcome::Victory));
        assert_eq!(
            command(&mut game, "lose"),
            "Only in a battle not yet over",
            "already decided"
        );
        assert_eq!(game.outcome, Some(Outcome::Victory));

        let mut game = in_battle();
        command(&mut game, "lose");
        assert_eq!(game.outcome, Some(Outcome::Defeat));
    }

    #[test]
    fn the_console_tells_of_the_selected_units_and_sets_their_rank() {
        let mut game = in_battle();
        let ours = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role.veterancy(u.house).is_some())
            .unwrap();
        assert_eq!(command(&mut game, "info"), "Nothing is selected");
        game.units[ours].selected = true;
        let share = game.units[ours].health / game.units[ours].max_health();
        assert_eq!(command(&mut game, "veteran 2"), "1 put at rank 2");
        assert_eq!(game.units[ours].rank(), 2);
        let health = game.units[ours].health / game.units[ours].max_health();
        assert!((health - share).abs() < 1e-5, "the same share of health");
        assert!(command(&mut game, "info").contains("rank 2"));
        assert_eq!(command(&mut game, "veteran 4"), "0 put at rank 4");
        assert_eq!(game.units[ours].rank(), 2, "no fourth rank");
        command(&mut game, "veteran 0");
        assert_eq!(game.units[ours].rank(), 0);
    }

    #[test]
    fn the_console_sets_a_campaigns_tech_level() {
        let mut game = in_battle();
        assert_eq!(command(&mut game, "tech 3"), "Only in a campaign");
        let mut game = campaign_battle();
        game.update(LOADING_SECONDS);
        assert_eq!(
            command(&mut game, "tech 3"),
            "The campaign's tech level is 3; its battles offer 4"
        );
        assert_eq!(game.tech(), 4);
        command(&mut game, "tech 99");
        assert_eq!(game.tech(), MOST_TECH);
    }

    #[test]
    fn the_console_plays_a_movie_and_goes_back_to_the_battle() {
        let mut game = campaign_battle();
        game.update(LOADING_SECONDS);
        let files = campaign::movie_files();
        let before = game.console.lines.len();
        command(&mut game, "movies");
        let listed: String = game.console.lines[before + 1..]
            .iter()
            .map(|(_, line)| line.as_str())
            .collect();
        assert!(files.iter().all(|file| listed.contains(file)));
        let file = files[0];
        assert_eq!(
            command(&mut game, &file.to_ascii_lowercase()),
            format!(
                "Unknown command: {}; help lists them",
                file.to_ascii_lowercase()
            ),
        );
        assert_eq!(
            command(&mut game, &format!("movie {}", file.to_ascii_lowercase())),
            format!("Playing {file}")
        );
        assert_eq!(game.screen, Screen::Interlude(0));
        assert_eq!(game.interlude_movie(), Some(file));
        assert!(!game.console.open);
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::InGame);
        assert!(command(&mut game, "movie Nothing").starts_with("No movie is called"));
    }

    #[test]
    fn the_console_adds_the_guild_flyer_no_map_puts_down() {
        let mut game = in_battle();
        let (x, y) = buildable_spot_on_screen(&mut game);
        let flyer = Role::named("GUScavenger").unwrap().0;
        assert_eq!(flyer.kind(), UnitKind::Aircraft);
        game.handle(Event::KeyDown(Key::Char('~')));
        type_into(&mut game, "add guscavenger");
        game.handle(Event::KeyDown(Key::Enter));
        click_at(&mut game, x, y);
        let added = game.units.iter().find(|u| u.role == flyer && u.owner == 0);
        assert_eq!(added.map(|u| u.health), Some(2000.0), "the rules' health");
    }

    #[test]
    fn an_ix_or_guild_refinery_put_down_brings_its_harvester() {
        for name in ["IXRefinery", "GURefinery"] {
            let mut game = in_battle();
            let (x, y) = buildable_spot_on_screen(&mut game);
            let harvesters = |game: &Game| {
                game.units
                    .iter()
                    .filter(|u| u.owner == 0 && u.role == Role::Harvester)
                    .count()
            };
            let before = harvesters(&game);
            game.handle(Event::KeyDown(Key::Char('~')));
            type_into(&mut game, &format!("add {name}"));
            game.handle(Event::KeyDown(Key::Enter));
            click_at(&mut game, x, y);
            for _ in 0..200 {
                game.update(0.05);
            }
            assert_eq!(harvesters(&game), before + 1, "{name}");
        }
    }

    #[test]
    fn exit_in_the_console_quits() {
        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Char('~')));
        type_into(&mut game, "exit");
        assert!(!game.quit);
        game.handle(Event::KeyDown(Key::Enter));
        assert!(game.quit);
    }

    #[test]
    fn every_name_tab_offers_is_one_add_knows() {
        let names = units::rules_names();
        assert!(names.len() > 150);
        assert!(names.iter().all(|name| Role::named(name).is_some()));
        for name in [
            "MCV",
            "Harvester",
            "HKSmWindtrap",
            "ATPalace",
            "INMaleCiv",
            "IMTank",
        ] {
            assert!(names.iter().any(|known| known == name), "{name}");
        }
        // Each of the rules' units and buildings the disc has a model of, in any case.
        for name in [
            "IMTANK",
            "IMAPC",
            "ORGeneral",
            "GUAdvisor",
            "CubScout",
            "IMDropShip",
            "TLINFlyer",
            "StuntFrigate",
            "Frigate",
            "GUScavenger",
            "HKINStepHouse",
            "ORINSnakehouse",
            "ATINEagleHouse",
            "Ship",
            "AKINSilo",
        ] {
            assert!(Role::named(name).is_some(), "{name}");
        }
    }

    fn click_at(game: &mut Game, x: f32, y: f32) {
        game.handle(Event::MouseMove(x, y));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseUp);
    }

    /// A point on the minimap well inside its diamond, and the map's place under it.
    fn minimap_point() -> ((f32, f32), (f32, f32)) {
        let rect = hud::minimap_rect(W, H);
        let at = (rect.0 + rect.2 * 0.6, rect.1 + rect.2 * 0.5);
        (
            at,
            battlefield::minimap_to_world(rect, battlefield::terrain(0).extent(), at.0, at.1)
                .unwrap(),
        )
    }

    #[test]
    fn a_click_on_the_minimap_moves_the_camera_there_and_gives_no_order() {
        let mut game = in_battle();
        let tank = tank_of(&game);
        game.units[tank].selected = true;
        let stays = game.units[tank].destination;
        let (at, world) = minimap_point();
        click_at(&mut game, at.0, at.1);
        let mut expected = game.camera;
        expected.look_at(world.0, world.1);
        assert_eq!((game.camera.x, game.camera.z), (expected.x, expected.z));
        assert_eq!(game.units[tank].destination, stays);
        assert!(game.units[tank].selected, "the selection stands");
    }

    #[test]
    fn a_click_or_the_cursor_anywhere_on_a_machine_picks_it_not_only_at_its_middle() {
        let mut game = in_battle();
        game.fog = None;
        let i = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Vehicle)
            .unwrap();
        game.units[i].role = Role::Harvester;
        game.units.iter_mut().for_each(|u| u.selected = false);
        let unit = game.units[i];
        game.units.retain(|u| u.id == unit.id);
        game.camera.look_at(unit.x, unit.z);
        for _ in 0..100 {
            game.camera.zoom_by(1.0);
            game.camera.ease_zoom(0.05);
        }
        let view = game.view();
        let (middle_x, middle_y) = view.project(unit.x, unit.pick_height(), unit.z).unwrap();
        let [corner, ..] = unit.selection_box();
        // By its nose, just inside its box.
        let near = |a: f32, b: f32| b + (a - b) * 0.9;
        let (nose_x, nose_y) = view
            .project(
                near(corner.0, unit.x),
                unit.pick_height(),
                near(corner.2, unit.z),
            )
            .unwrap();
        let reach = PICK_RADIUS * ui_scale(game.height);
        assert!(
            (nose_x - middle_x).hypot(nose_y - middle_y) > reach,
            "out of the old reach"
        );
        game.handle(Event::MouseMove(nose_x, nose_y));
        assert_eq!(game.tip(), Some(unit.name()), "its name shows");
        click_at(&mut game, nose_x, nose_y);
        assert!(game.units[0].selected);
    }

    #[test]
    fn a_click_anywhere_on_a_building_selects_it_not_only_at_its_middle() {
        let mut game = in_battle();
        let i = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Factory)
            .unwrap();
        let unit = game.units[i];
        game.camera.look_at(unit.x, unit.z);
        let view = game.view();
        let (middle_x, middle_y) = view.project(unit.x, unit.pick_height(), unit.z).unwrap();
        let plot = unit
            .role
            .plot_facing(unit.house, (unit.x, unit.z), unit.facing);
        let (x, z) = battlefield::grid_to_world(
            plot.u as f32 + plot.cols as f32 - 0.5,
            plot.v as f32 + plot.rows as f32 / 2.0,
        );
        let (edge_x, edge_y) = view.project(x, unit.y, z).unwrap();
        let reach = PICK_RADIUS * ui_scale(game.height);
        assert!(
            (edge_x - middle_x).hypot(edge_y - middle_y) > reach,
            "out of the old reach"
        );
        game.handle(Event::MouseMove(edge_x, edge_y));
        assert_eq!(
            game.unit_near_cursor(|_| true).map(|(found, _)| found),
            Some(i)
        );
    }

    #[test]
    fn the_menus_are_where_the_intro_and_the_battle_are_not() {
        let mut game = Game::new(1920.0, 1080.0);
        assert!(!game.is_in_menus(), "the intro");
        game.set_screen(Screen::MainMenu);
        assert!(game.is_in_menus());
        game.set_screen(Screen::Options);
        assert!(game.is_in_menus());
        assert!(!in_battle().is_in_menus());
    }

    #[test]
    fn every_house_makes_harvesters_in_its_factory_and_refineries_from_its_mcv() {
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            let mut game = in_battle_as(house);
            assert!(offers(&game, BuildTab::Buildings, Role::Refinery));
            assert_eq!(Role::Harvester.made_in(), Some(Role::Factory));
            assert!(Role::Refinery.made_by(house));
            click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
            let before = game.units.len();
            click_role(&mut game, BuildTab::Vehicles, Role::Harvester);
            assert_eq!(game.units.len(), before + 1, "{house:?}");
            assert_eq!(game.units[before].role, Role::Harvester);
        }
    }

    #[test]
    fn a_harvester_emptying_at_a_refinery_adds_to_its_owners_money() {
        let mut game = in_battle();
        let terrain = battlefield::terrain(game.battle_map);
        let at = (game.units[0].x, game.units[0].z);
        let refinery =
            units::new_building(terrain, at, Role::Refinery, (0, game.units[0].color), 9_999);
        game.units.push(refinery);
        let refinery = game.units.len() - 1;
        let mut harvester = game.units[refinery];
        harvester.role = Role::Harvester;
        harvester.kind = UnitKind::Vehicle;
        harvester.id = 10_000;
        (harvester.x, harvester.z) = game.units[refinery].refinery_pads()[0];
        harvester.load = units::HARVESTER_LOAD;
        harvester.harvest = units::Harvest::Dumping(units::Dock {
            refinery: 9_999,
            pad: 0,
        });
        game.units.push(harvester);
        let before = game.player_money();
        for _ in 0..(units::DUMP_SECONDS * 20.0) as usize + 10 {
            game.update(0.05);
        }
        assert_eq!(game.player_money(), before + 700);
    }

    #[test]
    fn selected_harvesters_show_the_land_cursor_over_a_refinery_and_red_over_sand() {
        let mut game = in_battle();
        game.fog = None;
        let terrain = battlefield::terrain(game.battle_map);
        let at = (game.units[0].x + 633.6, game.units[0].z + 633.6);
        let refinery =
            units::new_building(terrain, at, Role::Refinery, (0, game.units[0].color), 9_999);
        game.units.push(refinery);
        let refinery = game.units.len() - 1;
        let harvester = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::HkAssault)
            .unwrap();
        game.units[harvester].role = Role::Harvester;
        game.units[harvester].load = 50.0;
        let at = game.units[refinery];
        game.camera.look_at(at.x, at.z);
        let (x, y) = game.view().project(at.x, at.pick_height(), at.z).unwrap();
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::Arrow, "nothing selected");
        game.units[harvester].selected = true;
        assert_eq!(game.cursor_look(), CursorLook::Land);
        click_at(&mut game, x, y);
        assert!(game.units[harvester].selected, "the refinery is not picked");
        assert!(matches!(
            game.units[harvester].harvest,
            units::Harvest::ToPad(units::Dock {
                refinery: 9_999,
                ..
            })
        ));

        // Somewhere on the sand on screen, with nobody there.
        let (width, height) = (game.width, game.height);
        let sand = (0..40)
            .flat_map(|i| (0..30).map(move |j| (i, j)))
            .map(|(i, j)| (width * i as f32 / 40.0, height * j as f32 / 30.0))
            .find(|&(x, y)| {
                game.handle(Event::MouseMove(x, y));
                game.cursor_on_battlefield()
                    && game.unit_under_cursor().is_none()
                    && game
                        .land_under_cursor()
                        .is_some_and(|at| units::has_substance(terrain, at))
            })
            .unwrap();
        game.handle(Event::MouseMove(sand.0, sand.1));
        assert_eq!(game.cursor_look(), CursorLook::Harvest);
        click_at(&mut game, sand.0, sand.1);
        assert_eq!(game.units[harvester].harvest, units::Harvest::Seeking);

        let tank = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::HkAssault)
            .unwrap();
        game.units[tank].selected = true;
        game.handle(Event::MouseMove(sand.0, sand.1));
        assert_eq!(
            game.cursor_look(),
            CursorLook::Move,
            "not with a tank along"
        );
    }

    #[test]
    fn an_outpost_shows_the_whole_map_and_goes_on_the_buildings_menu_of_every_house() {
        for house in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            let game = in_battle_as(house);
            assert!(offers(&game, BuildTab::Buildings, Role::Outpost));
            assert!(Role::Outpost.made_by(house));
        }
        let mut game = in_battle();
        game.fog = Some(Fog::new());
        game.update_fog();
        let (x, z) = (game.units[0].x + 2715.0, game.units[0].z + 2715.0);
        assert_ne!(game.sight_at(x, z), Sight::Visible);
        assert!(!game.has_outpost());
        let at = (game.units[0].x, game.units[0].z);
        let outpost = units::new_building(
            battlefield::terrain(game.battle_map),
            at,
            Role::Outpost,
            (0, game.units[0].color),
            9_999,
        );
        game.units.push(outpost);
        let last = game.units.len() - 1;
        game.units[last].constructing = 0.0;
        assert!(game.has_outpost());
        game.update_fog();
        assert_eq!(game.sight_at(x, z), Sight::Visible);
        game.units[last].alive = false;
        game.update_fog();
        assert_eq!(
            game.sight_at(x, z),
            Sight::Explored,
            "the radar went with it"
        );
    }

    #[test]
    fn a_drag_on_the_minimap_still_moves_the_camera_with_units_selected_and_gives_no_order() {
        let mut game = in_battle();
        let tank = tank_of(&game);
        game.units[tank].selected = true;
        let stays = game.units[tank].destination;
        let (at, _) = minimap_point();
        let far = (at.0 + 40.0, at.1 + 20.0);
        game.handle(Event::MouseMove(at.0, at.1));
        game.handle(Event::MouseDown);
        let camera = (game.camera.x, game.camera.z);
        game.handle(Event::MouseMove(far.0, far.1));
        assert_ne!((game.camera.x, game.camera.z), camera);
        game.handle(Event::MouseUp);
        assert_eq!(game.units[tank].destination, stays);
    }

    #[test]
    fn a_click_on_the_minimap_moves_the_camera_with_only_a_tower_selected() {
        let mut game = in_battle();
        let tower = tower_of(&game, 0);
        game.units[tower].selected = true;
        let camera = (game.camera.x, game.camera.z);
        let (at, _) = minimap_point();
        click_at(&mut game, at.0, at.1);
        assert_ne!((game.camera.x, game.camera.z), camera);
    }

    #[test]
    fn clicking_the_minimap_sends_the_camera_there() {
        let mut game = in_battle();
        let rect = hud::minimap_rect(W, H);
        let (x, y, size) = rect;
        assert!(x + size <= W && x > W / 2.0 && y < H / 2.0, "top right");

        // The east corner of the diamond.
        click_at(&mut game, x + size - 1.0, y + size / 2.0);
        let expected =
            battlefield::minimap_to_world(rect, game.map_extent(), x + size - 1.0, y + size / 2.0)
                .unwrap();
        assert!(
            (game.camera.x - expected.0).abs() < 45.25,
            "went east: {}",
            game.camera.x
        );
        assert!(game.camera.x > Camera::centered().x);

        click_at(&mut game, x + size / 2.0, y + size / 2.0);
        assert!((game.camera.x - Camera::centered().x).abs() < 0.4525);
        assert!(
            (game.camera.z - Camera::centered().z).abs() < 0.4525,
            "the middle is the map's middle"
        );
    }

    #[test]
    fn dragging_on_the_minimap_moves_the_camera_until_release() {
        let mut game = in_battle();
        let rect = hud::minimap_rect(W, H);
        let (x, y, size) = rect;
        let at = |fx: f32, fy: f32| (x + size * fx, y + size * fy);
        let extent = game.map_extent();
        let world = |p: (f32, f32)| battlefield::minimap_to_world(rect, extent, p.0, p.1).unwrap();

        let start = at(0.5, 0.3);
        game.handle(Event::MouseMove(start.0, start.1));
        game.handle(Event::MouseDown);
        assert!(
            (game.camera.z - world(start).1).abs() < 0.4525,
            "moves on press"
        );

        let next = at(0.6, 0.45);
        game.handle(Event::MouseMove(next.0, next.1));
        assert!(
            (game.camera.x - world(next).0).abs() < 0.4525,
            "follows the drag"
        );
        assert!(
            (game.camera.z - world(next).1).abs() < 0.4525,
            "follows the drag"
        );

        game.handle(Event::MouseUp);
        let released = game.camera;
        let later = at(0.4, 0.5);
        game.handle(Event::MouseMove(later.0, later.1));
        assert_eq!(game.camera, released, "release ends it");
    }

    #[test]
    fn a_minimap_drag_can_leave_the_minimap_without_scrolling_the_screen() {
        let mut game = in_battle();
        let rect = hud::minimap_rect(W, H);
        let (x, y, size) = rect;
        game.handle(Event::MouseMove(x + size / 2.0, y + size / 2.0));
        game.handle(Event::MouseDown);

        // Off the right edge of the screen, past the minimap's edge.
        game.handle(Event::MouseMove(W - 1.0, y + size / 2.0));
        let (east_x, _) =
            battlefield::minimap_to_world(rect, game.map_extent(), x + size - 0.01, y + size / 2.0)
                .unwrap();
        assert!(
            (game.camera.x - east_x).abs() < 0.4525,
            "holds to the minimap's edge"
        );
        let held = game.camera;
        game.update(0.5);
        assert_eq!(game.camera, held, "edge scrolling waits for the release");

        game.handle(Event::MouseUp);
        game.update(0.5);
        assert_ne!(game.camera, held, "edge scrolling resumes");
    }

    #[test]
    fn a_press_outside_the_minimap_does_not_start_a_drag() {
        let mut game = in_battle();
        let (x, y, size) = hud::minimap_rect(W, H);
        let start = game.camera;
        game.handle(Event::MouseMove(W / 2.0, H / 2.0));
        game.handle(Event::MouseDown);
        game.handle(Event::MouseMove(x + size / 2.0, y + size / 2.0));
        assert_eq!(game.camera, start);
    }

    #[test]
    fn opening_the_menu_ends_a_minimap_drag() {
        let mut game = in_battle();
        let (x, y, size) = hud::minimap_rect(W, H);
        game.handle(Event::MouseMove(x + size / 2.0, y + size / 2.0));
        game.handle(Event::MouseDown);
        game.handle(Event::KeyDown(Key::Escape));
        let held = game.camera;
        game.handle(Event::MouseMove(x + size * 0.7, y + size * 0.7));
        assert_eq!(game.camera, held);
    }

    #[test]
    fn a_minimap_click_outside_the_diamond_stays_on_the_map() {
        let mut game = in_battle();
        let (x, y, _) = hud::minimap_rect(W, H);
        click_at(&mut game, x + 1.0, y + 1.0);
        let before = game.camera;
        let mut landed = game.camera;
        landed.look_at(before.x, before.z);
        assert!(
            (landed.x - before.x).abs() < 0.4525 && (landed.z - before.z).abs() < 0.4525,
            "already on the map"
        );
    }

    #[test]
    fn clicks_elsewhere_and_on_other_screens_leave_the_camera_alone() {
        let mut game = in_battle();
        let start = game.camera;
        click_at(&mut game, W / 2.0, H / 2.0);
        assert_eq!(game.camera, start);

        let (x, y, size) = hud::minimap_rect(W, H);
        let mut game = in_setup();
        let start = game.camera;
        click_at(&mut game, x + size - 1.0, y + size / 2.0);
        assert_eq!(game.camera, start);
    }

    #[test]
    fn the_battle_minimap_does_not_touch_the_scroll_edges() {
        for (w, h) in [
            (1280.0, 720.0),
            (2880.0, 1800.0),
            (1024.0, 768.0),
            (5120.0, 1440.0),
        ] {
            let (x, y, size) = hud::minimap_rect(w, h);
            assert_eq!(
                battlefield::edge_direction((x + size - 1.0, y), w, h),
                (0.0, 0.0),
                "at {w}x{h}"
            );
        }
    }

    #[test]
    fn a_new_battle_brings_the_camera_back_to_the_players_mcv() {
        let mut game = in_battle();
        game.handle(Event::MouseMove(W - 1.0, H / 2.0));
        game.update(0.5);
        leave_battle(&mut game);
        click(&mut game, Action::SinglePlayer);
        click(&mut game, Action::Tutorial);
        game.update(LOADING_SECONDS);
        assert_eq!((game.camera.x, game.camera.z), game.home());
    }

    #[test]
    fn play_runs_loading_then_a_single_battle_and_keeps_the_setup() {
        let mut game = in_setup();
        click_widget(&mut game, Action::SetDifficulty(Difficulty::Hard));
        click_widget(&mut game, Action::StartBattle);
        assert_eq!(game.screen, Screen::Loading);
        game.update(LOADING_SECONDS);
        assert_eq!(game.screen, Screen::InGame);
        assert_eq!(game.faction, None);
        assert!(game.buttons().is_empty());
        leave_battle(&mut game);
        assert_eq!(game.skirmish.difficulty, Difficulty::Hard);
    }

    #[test]
    fn setup_content_fits_and_does_not_collide() {
        use crate::font::text_width;
        for (w, h) in [
            (1280.0, 720.0),
            (1440.0, 900.0),
            (1920.0, 1080.0),
            (2880.0, 1800.0),
            (1024.0, 768.0),
            (5120.0, 1440.0),
        ] {
            let px = small_text_px(h);
            let widest = "W".repeat(COMMANDER_NAME_MAX);
            let all = setup_widgets(w, h);
            let name = all.iter().find(|b| b.action == Action::NameField).unwrap();
            assert!(text_width(&widest) * px < name.w, "name at {h}");
            for b in all
                .iter()
                .filter(|b| matches!(b.action, Action::SetDifficulty(_)))
            {
                let circle = 30.0 * ui_scale(h);
                assert!(
                    circle + text_width(b.label) * px <= b.w,
                    "{} at {h}",
                    b.label
                );
            }
            for s in setup_sliders(w, h) {
                let value = text_width("30000") * px;
                assert!(
                    s.label_x + text_width(s.label) * px < s.value_right - value,
                    "{} at {h}",
                    s.label
                );
            }
            for b in setup_checkboxes(w, h) {
                assert!(
                    text_width(b.label) * px < b.w - checkbox_size(h),
                    "{} at {h}",
                    b.label
                );
            }
            let mut rows: Vec<_> = all.clone();
            rows.extend(setup_checkboxes(w, h));
            rows.extend(buttons(Screen::SkirmishSetup, w, h));
            for (i, a) in rows.iter().enumerate() {
                for b in &rows[i + 1..] {
                    let apart = a.x + a.w <= b.x + 0.01
                        || b.x + b.w <= a.x + 0.01
                        || a.y + a.h <= b.y + 0.01
                        || b.y + b.h <= a.y + 0.01;
                    assert!(apart, "{} overlaps {} at {w}x{h}", a.label, b.label);
                }
            }
        }
    }

    #[test]
    fn options_content_fits_at_common_resolutions() {
        use crate::font::text_width;
        for (w, h) in [
            (1280.0, 720.0),
            (1440.0, 900.0),
            (1920.0, 1080.0),
            (2560.0, 1600.0),
            (2880.0, 1800.0),
            (1024.0, 768.0),
            (5120.0, 1440.0),
        ] {
            let px = small_text_px(h);
            let (panel_x, panel_y, panel_w, panel_h) = options_panel(w, h);
            assert!(panel_x + panel_w <= w);
            for tab in TABS.iter().map(|t| t.0) {
                for s in sliders(tab, w, h) {
                    assert!(
                        s.label_x + text_width(s.label) * px < s.track_x,
                        "{} at {h}",
                        s.label
                    );
                    assert!(s.track_x + s.track_w < panel_x + panel_w);
                    assert!(s.cy < panel_y + panel_h);
                }
                for b in checkboxes(tab, w, h) {
                    assert!(text_width(b.label) * px < b.w - checkbox_size(h));
                    assert!(b.y + b.h <= panel_y + panel_h);
                }
                if let Some(text) = tab.placeholder() {
                    assert!(text_width(text) * px < panel_w);
                }
            }
            for b in tab_buttons(w, h) {
                assert!(text_width(b.label) * px < b.w, "{} at {h}", b.label);
                assert!(
                    b.y + b.h <= panel_y + panel_h + 0.5,
                    "tabs fit the panel height"
                );
            }
        }
    }

    #[test]
    fn layout_stays_on_screen_across_aspect_ratios() {
        for (w, h) in [
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2880.0, 1800.0),
            (5120.0, 1440.0),
            (1024.0, 768.0),
        ] {
            for screen in [
                Screen::MainMenu,
                Screen::SinglePlayerMenu,
                Screen::Options,
                Screen::Credits,
                Screen::EscapeMenu,
                Screen::FactionSelect,
                Screen::SkirmishSetup,
            ] {
                let all = buttons(screen, w, h);
                for b in &all {
                    assert!(b.x >= 0.0 && b.y >= 0.0 && b.x + b.w <= w && b.y + b.h <= h);
                }
                for (i, a) in all.iter().enumerate() {
                    for b in &all[i + 1..] {
                        let apart = a.x + a.w <= b.x
                            || b.x + b.w <= a.x
                            || a.y + a.h <= b.y
                            || b.y + b.h <= a.y;
                        assert!(apart, "{} overlaps {}", a.label, b.label);
                    }
                }
            }
        }
    }

    /// A spot on screen where a building of this role can go up for the player now.
    fn placeable_on_screen(game: &Game, role: Role) -> Option<(f32, f32)> {
        let terrain = battlefield::terrain(game.battle_map);
        (1..100)
            .flat_map(|i| (1..60).map(move |j| (i as f32 * W / 100.0, j as f32 * H / 60.0)))
            .filter(|&(x, y)| !hud::covers(x, y, W, H))
            .find(|&(x, y)| {
                game.view().land_at(terrain, x, y).is_some_and(|at| {
                    let plot = role.plot_facing(game.faction_of(0), at, game.placing_facing);
                    units::can_place_building(
                        &game.units,
                        terrain,
                        role,
                        game.faction_of(0),
                        plot,
                        game.placing_facing,
                    ) && units::is_near_building_of(&game.units, plot, 0)
                })
            })
    }

    /// Builds one from the Buildings menu as the player does: clicks it, waits, clicks it
    /// again and puts it down on screen.
    fn build_and_place(game: &mut Game, role: Role) {
        let cell = cell_of(game, BuildTab::Buildings, role);
        click_hud(game, Action::BuildTab(BuildTab::Buildings));
        click_hud(game, Action::BuildCell(cell));
        let ticks = ((role.build_seconds(Faction::Atreides) + 1.0) * 10.0) as usize;
        for _ in 0..ticks {
            game.update(0.1);
        }
        assert_eq!(game.site, Site::Ready(role));
        // The menu may have changed meanwhile.
        let cell = cell_of(game, BuildTab::Buildings, role);
        click_hud(game, Action::BuildCell(cell));
        let (x, y) = placeable_on_screen(game, role).unwrap_or_else(|| panic!("room for {role:?}"));
        game.handle(Event::MouseMove(x, y));
        let had = |game: &Game| {
            game.units
                .iter()
                .filter(|u| u.alive && u.owner == 0 && u.role == role)
                .count()
        };
        let before = had(game);
        click_at(game, x, y);
        assert_eq!(had(game), before + 1, "{role:?} put down");
        assert_eq!(game.site, Site::Idle);
    }

    #[test]
    fn allies_picked_in_the_setup_have_their_buildings_built_once_a_factory_and_barracks_stand() {
        let mut game = in_setup();
        click_widget(&mut game, Action::CycleAlly(0));
        click_widget(&mut game, Action::CycleAlly(1));
        // Opponents with no army and nothing to spend on one, so that no attack of theirs
        // holds the player up.
        game.skirmish.units = 0;
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        assert_eq!(game.player_allies(), [Ally::Tleilaxu, Ally::Ix]);
        game.money[1..].fill(0);
        game.units[0].selected = true;
        game.order(Order::ToggleDeploy(game.chosen()));
        for _ in 0..200 {
            game.update(0.1);
        }
        let mcv = game.units[0];
        assert!(mcv.deployed);
        game.camera.look_at(mcv.x, mcv.z);
        game.update_fog();
        let menu = |game: &Game| game.menu(BuildTab::Buildings);
        assert!(
            !menu(&game).contains(&Entry::Make(Role::TlFleshVat)),
            "not before a factory"
        );
        // Power first: the barracks and the factory need a windtrap standing.
        assert!(!menu(&game).contains(&Entry::Make(Role::Barracks)));
        // Two: one is too little for all four buildings, and short of power all goes slower.
        build_and_place(&mut game, Role::Windtrap);
        build_and_place(&mut game, Role::Windtrap);
        game.update(units::CONSTRUCTION_SECONDS + 0.1);
        build_and_place(&mut game, Role::Barracks);
        build_and_place(&mut game, Role::Factory);
        assert!(
            !menu(&game).contains(&Entry::Make(Role::TlFleshVat)),
            "not while the factory is still going up"
        );
        while game
            .units
            .iter()
            .any(|u| u.owner == 0 && u.is_under_construction())
        {
            game.update(0.1);
        }
        for role in [Role::TlFleshVat, Role::IxResCentre] {
            assert!(menu(&game).contains(&Entry::Make(role)), "{role:?}");
            build_and_place(&mut game, role);
        }
    }

    /// Puts the cursor over the middle of a grid square.
    fn point_at_square(game: &mut Game, (u, v): (i32, i32)) {
        let terrain = battlefield::terrain(game.battle_map);
        let (x, z) = battlefield::grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
        let (sx, sy) = game.view().project(x, terrain.height_at(x, z), z).unwrap();
        game.handle(Event::MouseMove(sx, sy));
        assert_eq!(game.square_under_cursor(), Some((u, v)));
    }

    /// Clicks where the cursor is.
    fn click_here(game: &mut Game) {
        let (x, y) = game.mouse;
        click_at(game, x, y);
    }

    /// A square a wall can start on, with free rock for five more squares along +x, by one
    /// of the player's buildings up on rock.
    fn wall_start_square(game: &mut Game) -> (i32, i32) {
        buildable_spot_on_screen(game);
        let squares: Vec<(i32, i32)> = game
            .units
            .iter()
            .filter(|u| u.owner == 0)
            .filter_map(Unit::plot)
            .flat_map(|plot| {
                (plot.u - 6..plot.u + plot.cols + 6)
                    .flat_map(move |u| (plot.v - 6..plot.v + plot.rows + 6).map(move |v| (u, v)))
            })
            .collect();
        let start = squares
            .into_iter()
            .find(|&(u, v)| {
                game.can_start_wall((u, v)) && (1..6).all(|i| game.can_wall((u + i, v)))
            })
            .expect("room for a wall");
        game.camera.look_at(
            (start.0 as f32 + 3.0) * battlefield::CELL_SIDE,
            (start.1 as f32 + 0.5) * battlefield::CELL_SIDE,
        );
        game.update_fog();
        start
    }

    #[test]
    fn a_wall_is_placed_from_one_click_to_the_next_and_goes_up_a_square_at_a_time() {
        let mut game = in_battle();
        // Nobody of the player's wanders onto the wall's squares meanwhile.
        game.units.retain(|u| u.owner != 0 || u.kind.is_building());
        let cell = cell_of(&game, BuildTab::Buildings, Role::Wall);
        click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
        let money = game.player_money();
        click_hud(&mut game, Action::BuildCell(cell));
        assert_eq!(
            game.site,
            Site::Placing(Role::Wall),
            "placed before it is built"
        );
        assert_eq!(game.player_money(), money, "nothing paid yet");
        let start = wall_start_square(&mut game);
        point_at_square(&mut game, start);
        assert_eq!(
            game.placing_squares(),
            [(start, PlaceSquare::Free)],
            "the cursor is one square"
        );
        click_here(&mut game);
        assert_eq!(game.wall_start, Some(start));

        let end = (start.0 + 4, start.1);
        point_at_square(&mut game, end);
        let shown: Vec<_> = game.placing_squares().into_iter().map(|(c, _)| c).collect();
        assert_eq!(
            shown,
            (0..5).map(|i| (start.0 + i, start.1)).collect::<Vec<_>>()
        );
        // A right click lets go of the start, and another of the wall.
        game.handle(Event::RightDown);
        assert_eq!(
            (game.site, game.wall_start),
            (Site::Placing(Role::Wall), None)
        );
        game.handle(Event::RightDown);
        assert_eq!(game.site, Site::Idle);

        click_hud(&mut game, Action::BuildCell(cell));
        point_at_square(&mut game, start);
        click_here(&mut game);
        point_at_square(&mut game, end);
        click_here(&mut game);
        assert_eq!(
            game.site,
            Site::Building(Role::Wall, Role::Wall.build_seconds(Faction::Atreides))
        );
        assert_eq!(game.queue_badge(Role::Wall), Some(5));
        let walls = |game: &Game| -> Vec<Unit> {
            game.units
                .iter()
                .filter(|u| u.role == Role::Wall)
                .copied()
                .collect()
        };
        game.update(Role::Wall.build_seconds(Faction::Atreides) * 0.5);
        assert!(walls(&game).is_empty(), "the first still going up");
        assert!(
            game.making_progress(Role::Wall)
                .is_some_and(|p| p > 0.4 && p < 0.6)
        );
        game.update(Role::Wall.build_seconds(Faction::Atreides) * 0.5 + 0.01);
        assert_eq!(walls(&game).len(), 1, "one square at a time");
        for _ in 0..40 {
            game.update(0.25);
        }
        let built = walls(&game);
        assert_eq!(built.len(), 5);
        assert_eq!(game.site, Site::Idle);
        assert_eq!(
            game.player_money(),
            money - 5 * Role::Wall.cost(Faction::Atreides)
        );
        let pieces: Vec<_> = built
            .iter()
            .map(|w| units::WallPiece::of(w.wall_joins))
            .collect();
        use units::WallPiece::{End, Middle};
        assert_eq!(
            pieces,
            [(End, 0), (Middle, 0), (Middle, 0), (Middle, 0), (End, 2)]
        );
        assert!(
            built.iter().all(|w| !w.is_selectable(0)),
            "walls are never picked"
        );
        // Nobody stands on a wall's square, and walls alone do not keep a side in the battle.
        assert!(!units::cell_is_free(
            &game.units,
            battlefield::terrain(game.battle_map),
            start
        ));
        game.units.retain(|u| u.owner != 0 || u.role == Role::Wall);
        game.update(0.1);
        assert_eq!(game.outcome, Some(Outcome::Defeat));
    }

    #[test]
    fn a_wall_goes_round_a_building_in_its_way() {
        let mut game = in_battle();
        // Nobody of the player's wanders onto the wall's squares meanwhile.
        game.units.retain(|u| u.owner != 0 || u.kind.is_building());
        click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
        let cell = cell_of(&game, BuildTab::Buildings, Role::Wall);
        click_hud(&mut game, Action::BuildCell(cell));
        let start = wall_start_square(&mut game);
        let end = (start.0 + 4, start.1);
        // A tower stands on the way between.
        let mut post = *game
            .units
            .iter()
            .find(|u| u.owner == 0 && u.kind == UnitKind::Tower)
            .unwrap();
        (post.x, post.z) = battlefield::grid_to_world(start.0 as f32 + 2.5, start.1 as f32 + 0.5);
        post.id = game.next_unit_id;
        game.next_unit_id += 1;
        let plot = post.plot().unwrap();
        game.units.push(post);
        game.wall_start = Some(start);
        game.camera.look_at(post.x, post.z);
        point_at_square(&mut game, end);
        let route = game.wall_route().expect("a way round");
        assert_eq!((route[0], *route.last().unwrap()), (start, end));
        let on_post = |(u, v): (i32, i32)| {
            (plot.u..plot.u + plot.cols).contains(&u) && (plot.v..plot.v + plot.rows).contains(&v)
        };
        assert!(route.iter().all(|&cell| !on_post(cell)), "{route:?}");
        assert!(route.len() > 5);
        let shown: Vec<_> = game.placing_squares().into_iter().map(|(c, _)| c).collect();
        assert_eq!(shown, route);
    }

    #[test]
    fn windtraps_make_the_power_buildings_use_and_short_of_it_turrets_stop_and_work_slows() {
        let mut game = in_battle();
        let (made, used) = game.player_power();
        assert_eq!(made, 400, "four windtraps");
        // The hangar, the factory, the barracks, the pad, the starport and the rocket turret.
        assert_eq!(used, 50 + 40 + 20 + 30 + 100 + 75);
        assert!(game.power_to_spare() > 0.0 && game.power_to_spare() < 1.0);
        game.update(0.1);
        let turret = |game: &Game| {
            *game
                .units
                .iter()
                .find(|u| u.owner == 0 && u.role == Role::AtRocketTurret)
                .unwrap()
        };
        assert!(!turret(&game).unpowered);

        // Three windtraps gone: short of power.
        let mut left = 3;
        game.units.retain(|u| {
            let goes = u.owner == 0 && u.role == Role::Windtrap && left > 0;
            left -= usize::from(goes);
            !goes
        });
        assert!(units::is_short_of_power(&game.units, 0));
        assert_eq!(game.power_to_spare(), 0.0);
        game.update(0.1);
        assert!(turret(&game).unpowered, "the advanced turret stops");
        assert!(
            game.units
                .iter()
                .filter(|u| u.owner == 0 && u.role == Role::HkFlameTurret)
                .all(|u| !u.unpowered),
            "the lesser one needs none"
        );
        // And what is built goes up at half the pace.
        let cell = cell_of(&game, BuildTab::Buildings, Role::Windtrap);
        click_hud(&mut game, Action::BuildTab(BuildTab::Buildings));
        click_hud(&mut game, Action::BuildCell(cell));
        game.update(Role::Windtrap.build_seconds(Faction::Atreides) + 0.1);
        assert!(matches!(game.site, Site::Building(Role::Windtrap, _)));
        game.update(Role::Windtrap.build_seconds(Faction::Atreides));
        assert_eq!(game.site, Site::Ready(Role::Windtrap));

        // With none at all, what needs a windtrap is not on offer.
        game.units
            .retain(|u| u.owner != 0 || u.role != Role::Windtrap);
        for role in [Role::Barracks, Role::Refinery, Role::Factory, Role::Outpost] {
            assert_eq!(role.needs(), Some(Role::Windtrap));
            assert!(!game.can_produce(role), "{role:?}");
        }
    }

    #[test]
    fn the_upgrades_menu_upgrades_and_shows_the_house_of_the_building_it_upgrades() {
        let mut game = in_battle();
        assert_eq!(game.faction_of(0), Faction::Atreides);
        let factory = |game: &Game| {
            game.units
                .iter()
                .position(|u| u.owner == 0 && u.role == Role::Factory)
                .unwrap()
        };
        let own = factory(&game);
        game.units[own].upgrades = 1;
        assert_eq!(
            game.upgrade_house(Role::Factory),
            Faction::Atreides,
            "none to upgrade"
        );
        // A Harkonnen factory taken, not yet upgraded, is the one the menu upgrades.
        let theirs = game
            .units
            .iter()
            .position(|u| u.role == Role::Factory && u.owner != 0)
            .unwrap();
        game.units[theirs].owner = 0;
        game.units[theirs].house = Faction::Harkonnen;
        game.units[theirs].upgrades = 0;
        assert_eq!(game.upgrade_house(Role::Factory), Faction::Harkonnen);
        assert!(units::start_upgrade(&mut game.units, 0, Role::Factory));
        assert!(game.units[theirs].upgrading.is_some());
        assert_eq!(game.upgrade_house(Role::Factory), Faction::Harkonnen);
    }

    #[test]
    fn buildings_are_upgraded_from_the_upgrades_tab_and_what_needs_it_waits_for_it() {
        let mut game = in_battle();
        // Nothing left to upgrade on a base upgraded all the way.
        assert!(!game.tab_enabled(BuildTab::Upgrades));
        for unit in game.units.iter_mut().filter(|u| u.owner == 0) {
            unit.upgrades = 0;
        }
        assert_eq!(
            game.menu(BuildTab::Upgrades),
            [Role::Barracks, Role::Factory, Role::Hanger, Role::Mcv].map(Entry::Upgrade),
            "no refinery to give a pad to"
        );
        for role in [
            Role::AtKindjal,
            Role::Engineer,
            Role::AtMinotaurus,
            Role::AtOrni,
        ] {
            assert!(role.needs_upgraded_maker());
            assert!(!game.can_produce(role), "{role:?} waits for the upgrade");
        }
        assert!(!game.can_produce(Role::AtRocketTurret), "the yard's");
        assert!(game.can_produce(Role::AtInfantry) && game.can_produce(Role::AtPillbox));

        click_hud(&mut game, Action::HudWide(hud::UPGRADE_BUTTON));
        let money = game.player_money();
        click_hud(&mut game, Action::BuildCell(0));
        game.update(Role::Barracks.upgrade_seconds(Faction::Atreides) / 2.0);
        let progress = game.upgrade_progress(Role::Barracks).unwrap();
        assert!(progress > 0.4 && progress < 0.6, "{progress}");
        assert!(!game.can_produce(Role::AtKindjal), "not yet");
        // A right click calls it off and pays back.
        game.handle(Event::RightDown);
        assert_eq!(game.upgrade_progress(Role::Barracks), None);
        assert_eq!(game.player_money(), money);

        click_hud(&mut game, Action::BuildCell(0));
        game.update(Role::Barracks.upgrade_seconds(Faction::Atreides) + 0.1);
        assert_eq!(
            game.player_money(),
            money - 800,
            "the original's UpgradeCost"
        );
        assert!(game.can_produce(Role::AtKindjal) && game.can_produce(Role::Engineer));
        assert!(!game.can_produce(Role::AtMinotaurus), "the factory is not");
        assert!(
            !game
                .menu(BuildTab::Upgrades)
                .contains(&Entry::Upgrade(Role::Barracks)),
            "once is all"
        );
        assert_eq!(Role::Mcv.upgrade_cost(), Some(600));
        assert_eq!(Role::Factory.upgrade_cost(), Some(1200));
        assert_eq!(Role::Wall.upgrade_cost(), None);
    }

    #[test]
    fn a_refinery_gains_a_pad_and_a_harvester_with_each_of_its_two_upgrades() {
        let mut game = in_battle();
        let mut refinery = *game
            .units
            .iter()
            .find(|u| u.owner == 0 && u.role == Role::Barracks)
            .unwrap();
        refinery.role = Role::Refinery;
        refinery.upgrades = 0;
        refinery.id = game.next_unit_id;
        game.next_unit_id += 1;
        game.refineries_served.push(refinery.id);
        game.units.push(refinery);
        let at = game.units.len() - 1;
        assert_eq!(game.units[at].working_pads().collect::<Vec<_>>(), [1]);
        let harvesters = |game: &Game| {
            game.units
                .iter()
                .filter(|u| u.owner == 0 && u.role == Role::Harvester)
                .count()
        };
        let before = harvesters(&game);
        let (_, used) = game.player_power();
        click_hud(&mut game, Action::HudWide(hud::UPGRADE_BUTTON));
        let money = game.player_money();
        for pads in [2, 3] {
            let cell = game
                .menu(BuildTab::Upgrades)
                .iter()
                .position(|&entry| entry == Entry::Upgrade(Role::Refinery))
                .expect("a pad on offer");
            click_hud(&mut game, Action::BuildCell(cell));
            game.update(Role::Refinery.upgrade_seconds(Faction::Atreides) + 0.1);
            assert_eq!(game.units[at].working_pads().count(), pads);
            assert!(game.units[at].popped < 1.0, "its new pad sliding out");
            game.update(0.5);
            assert_eq!(game.units[at].popped, 1.0, "and out");
        }
        assert_eq!(game.units[at].working_pads().collect::<Vec<_>>(), [1, 2, 0]);
        assert_eq!(game.player_money(), money - 2 * 1200);
        assert_eq!(
            harvesters(&game),
            before + 2,
            "each pad brings its harvester"
        );
        assert_eq!(game.player_power().1, used + 2 * 20, "and uses its power");
        let carryalls = |game: &Game| {
            game.units
                .iter()
                .filter(|u| u.alive && u.owner == 0 && u.role == Role::Carryall)
                .count()
        };
        game.update(60.0);
        assert_eq!(
            carryalls(&game),
            2,
            "the carryalls that brought them are the player's and stay"
        );
        assert!(!game.can_upgrade(Role::Refinery), "three pads are all");
    }

    #[test]
    fn the_five_small_buttons_repair_sell_lay_routes_retreat_and_guard_as_the_originals() {
        let labels: Vec<&str> = hud::command_buttons(W, H).iter().map(|b| b.label).collect();
        assert_eq!(
            labels,
            ["Fix", "$", "Way", "Out", "Grd", "Upgrade", "Starport"]
        );
        let mut game = in_battle();

        // Repair: a click on a hurt building mends it, paid for as it goes.
        let barracks = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Barracks)
            .unwrap();
        let whole = game.units[barracks].max_health();
        game.units[barracks].health = whole / 2.0;
        click_hud(&mut game, Action::HudSmall(hud::REPAIR_BUTTON));
        assert_eq!(game.click_mode, Some(ClickMode::Repair));
        assert!(game.hud_small_lit(hud::REPAIR_BUTTON));
        let (x, z, y) = (
            game.units[barracks].x,
            game.units[barracks].z,
            game.units[barracks].y,
        );
        game.camera.look_at(x, z);
        let (sx, sy) = game.view().project(x, y, z).unwrap();
        let money = game.player_money();
        click_at(&mut game, sx, sy);
        assert!(game.units[barracks].repairing);
        game.update(5.0);
        let mended = game.units[barracks].health;
        assert!(mended > whole / 2.0 && mended < whole, "{mended}");
        assert!(game.player_money() < money, "it costs");
        // At the rules' RepairRate, 12 every 10 updates: 30 a second.
        for _ in 0..((whole / 2.0 / 30.0 / 0.5) as usize + 2) {
            game.update(0.5);
        }
        assert_eq!(game.units[barracks].health, whole);
        assert!(!game.units[barracks].repairing, "done");
        let cost = money - game.player_money();
        assert!(
            (cost - Role::Barracks.cost(Faction::Atreides) / 4).abs() <= 2,
            "half of half its price: {cost}"
        );
        click_hud(&mut game, Action::HudSmall(hud::REPAIR_BUTTON));
        assert_eq!(game.click_mode, None, "and off again");

        // The wide Upgrade button opens the Upgrades menu, when there is anything in it.
        for unit in game.units.iter_mut().filter(|u| u.owner == 0) {
            unit.upgrades = 0;
        }
        click_hud(&mut game, Action::HudWide(hud::UPGRADE_BUTTON));
        assert_eq!(game.build_tab, BuildTab::Upgrades);

        // Retreat asks first, and gives the battle up on the second click.
        click_hud(&mut game, Action::HudSmall(hud::RETREAT_BUTTON));
        assert_eq!(game.outcome, None);
        assert!(game.hud_small_lit(hud::RETREAT_BUTTON));
        game.update(RETREAT_CONFIRM_SECONDS + 0.5);
        assert!(!game.hud_small_lit(hud::RETREAT_BUTTON), "it stops waiting");
        click_hud(&mut game, Action::HudSmall(hud::RETREAT_BUTTON));
        click_hud(&mut game, Action::HudSmall(hud::RETREAT_BUTTON));
        assert_eq!(game.outcome, Some(Outcome::Defeat));
    }

    #[test]
    fn a_route_of_waypoints_is_followed_one_after_another_and_guards_come_back_to_their_post() {
        let mut game = in_battle();
        let rifleman = cell_of(&game, BuildTab::Infantry, Role::AtInfantry);
        let soldier = select_new(&mut game, rifleman);
        let id = game.units[soldier].id;
        let (x, z) = (game.units[soldier].x, game.units[soldier].z);
        let first = (x + 150.0, z);
        let second = (x + 150.0, z + 150.0);
        game.camera.look_at(x + 80.0, z + 80.0);
        game.update_fog();
        click_hud(&mut game, Action::HudSmall(hud::WAYPOINT_BUTTON));
        let terrain = battlefield::terrain(game.battle_map);
        for (wx, wz) in [first, second] {
            let (sx, sy) = game
                .view()
                .project(wx, terrain.height_at(wx, wz), wz)
                .unwrap();
            click_at(&mut game, sx, sy);
        }
        assert_eq!(game.click_mode, Some(ClickMode::Route), "it stays down");
        assert_eq!(game.waypoints().len(), 1, "one still ahead");
        let near = |game: &Game, (px, pz): (f32, f32)| {
            let unit = game.units.iter().find(|u| u.id == id).unwrap();
            (unit.x - px).hypot(unit.z - pz) < 60.0
        };
        let mut reached_first = false;
        for _ in 0..400 {
            game.update(0.1);
            reached_first |= near(&game, first);
        }
        assert!(reached_first, "by the first waypoint");
        assert!(near(&game, second), "and on to the second");
        assert!(game.waypoints().is_empty() && game.routes.is_empty());

        // Guard mode: on for the selected, lit, and off again.
        click_hud(&mut game, Action::HudSmall(hud::WAYPOINT_BUTTON));
        click_hud(&mut game, Action::HudSmall(hud::GUARD_BUTTON));
        let post = game.units.iter().find(|u| u.id == id).unwrap().guard;
        assert!(post.is_some() && game.hud_small_lit(hud::GUARD_BUTTON));
        click_hud(&mut game, Action::HudSmall(hud::GUARD_BUTTON));
        assert!(
            game.units
                .iter()
                .find(|u| u.id == id)
                .unwrap()
                .guard
                .is_none()
        );
    }

    #[test]
    fn a_devastator_is_made_only_once_its_maker_has_a_starport_standing() {
        let mut game = in_battle_as(Faction::Harkonnen);
        assert!(
            game.can_produce(Role::HkDevastator),
            "with a starport, as a base has one"
        );
        let starports: Vec<usize> = (0..game.units.len())
            .filter(|&i| game.units[i].owner == 0 && game.units[i].role == Role::Starport)
            .collect();
        for &i in &starports {
            game.units[i].alive = false;
        }
        assert!(
            !game.can_produce(Role::HkDevastator),
            "its SecondaryBuilding"
        );
        game.units[starports[0]].alive = true;
        assert!(game.can_produce(Role::HkDevastator));
        assert_eq!(Role::AtAdp.needs(), Some(Role::Starport));
        assert_eq!(Role::OrAdp.needs(), Some(Role::Starport));
    }

    #[test]
    fn a_starport_sells_at_moving_prices_what_it_has_and_a_frigate_brings_the_order() {
        let mut game = in_battle();
        assert_eq!(Role::Starport.needs(), Some(Role::Hanger));
        assert_eq!(
            Role::Palace(Faction::Atreides).needs(),
            Some(Role::Starport)
        );
        assert!(game.has_starport());
        click_hud(&mut game, Action::HudWide(hud::STARPORT_BUTTON));
        assert_eq!(game.build_tab, BuildTab::Starport);
        let menu = game.menu(BuildTab::Starport);
        assert_eq!(
            menu[0],
            Entry::Order(Role::AtTrike),
            "the house's own, as the original lists"
        );
        assert_eq!(
            menu[menu.len() - 2..],
            [Entry::Purchase, Entry::CancelOrder]
        );
        assert!(!menu.contains(&Entry::Order(Role::HkDevastator)));
        for offer in &game.market().offers {
            let cost = offer.role.cost(game.faction_of(0)) as f32;
            let (low, high) = (cost * 0.6 - 10.0, cost * 1.4 + 10.0);
            assert!((low..=high).contains(&(offer.price as f32)), "{offer:?}");
            assert!(offer.stock <= STARPORT_STARTING_STOCK);
        }
        // Prices move every minute; stock comes in.
        let before: Vec<i32> = game.market().offers.iter().map(|o| o.price).collect();
        game.market.offers[0].stock = 2;
        game.update(STARPORT_PRICE_SECONDS + 1.0);
        let after: Vec<i32> = game.market().offers.iter().map(|o| o.price).collect();
        assert_ne!(before, after);
        assert!(game.market().offers[0].stock >= 2);

        // Only what is in stock goes on the order, and a right click takes one off.
        game.market.offers[0].stock = 2;
        for _ in 0..3 {
            click_hud(&mut game, Action::BuildCell(0));
        }
        assert_eq!(game.market().ordered(Role::AtTrike), 2);
        let cell = hud::grid_cells(W, H)[0];
        game.handle(Event::MouseMove(cell.x + 1.0, cell.y + 1.0));
        game.handle(Event::RightDown);
        assert_eq!(game.market().ordered(Role::AtTrike), 1);
        let price = game.market().offers[0].price;
        assert_eq!(game.market().total(), price);

        // Paid at once; the frigate comes after its countdown and sets the trike down.
        let trikes = |game: &Game| {
            game.units
                .iter()
                .filter(|u| u.owner == 0 && u.role == Role::AtTrike)
                .count()
        };
        let (money, had) = (game.player_money(), trikes(&game));
        let purchase = menu.len() - 2;
        click_hud(&mut game, Action::BuildCell(purchase));
        assert_eq!(game.player_money(), money - price);
        assert!(game.market().order.is_empty() && game.market().frigate.is_some());
        assert_eq!(game.market().offers[0].stock, 1);
        click_hud(&mut game, Action::BuildCell(0));
        assert_eq!(
            game.market().ordered(Role::AtTrike),
            0,
            "not while a frigate is coming"
        );
        // Kept standing against the enemy's attacks while the frigate comes, and its engineers.
        let run = |game: &mut Game, seconds: f32| {
            for _ in 0..(seconds * 10.0).round() as usize {
                game.units
                    .retain(|u| u.owner == 0 || u.role != Role::Engineer);
                game.update(0.1);
                for starport in game.units.iter_mut().filter(|u| u.role == Role::Starport) {
                    starport.health = starport.max_health();
                }
            }
        };
        run(&mut game, FRIGATE_SECONDS - 0.5);
        assert_eq!(trikes(&game), had, "not yet");
        let frigate = game.frigate.as_ref().expect("on its way in");
        assert!(frigate.cargo == [Role::AtTrike] && frigate.flight != units::Flight::Down);
        run(&mut game, 0.6);
        assert!(game.market().frigate.is_none());
        assert!(
            matches!(
                game.frigate.as_ref().map(|f| f.flight),
                Some(units::Flight::Landing | units::Flight::Down)
            ),
            "coming down on the starport as the countdown runs out"
        );
        run(&mut game, 1.5);
        assert_eq!(trikes(&game), had + 1, "let out by the starport");
        run(&mut game, 60.0);
        assert!(game.frigate.is_none(), "flown off the map");

        // No more than six in a delivery.
        for offer in &mut game.market.offers {
            offer.stock = STARPORT_MOST_STOCK;
        }
        for cell in [0, 1] {
            for _ in 0..5 {
                click_hud(&mut game, Action::BuildCell(cell));
            }
        }
        assert_eq!(game.market().order.len(), STARPORT_MOST_IN_A_DELIVERY);
        click_hud(&mut game, Action::BuildCell(purchase + 1));
        assert!(game.market().order.is_empty(), "cancelled");
    }

    #[test]
    fn a_campaign_opens_with_its_houses_movie_then_its_first_battle_with_ten_thousand() {
        let mut game = in_setup();
        game.set_screen(Screen::FactionSelect);
        game.confirming = Some(Faction::Atreides);
        game.activate(Action::ConfirmFaction);
        assert_eq!(game.screen, Screen::Opening(Faction::Atreides));
        // The movie plays as long as it lasts, and a key skips it.
        game.start_movie();
        game.update(5.0);
        assert_eq!(game.screen, Screen::Opening(Faction::Atreides));
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::Loading);
        assert_eq!(game.battle_kind, BattleKind::Campaign);
        assert_eq!(game.faction_of(0), Faction::Atreides);
        assert_eq!(
            game.faction_of(1),
            Faction::Harkonnen,
            "the Atreides' first enemy"
        );
        // What the player starts with is what the start script gives.
        assert_eq!(game.player_money(), 10_000);
        // Without the house's disc it goes straight on.
        let mut game = in_setup();
        game.confirming = Some(Faction::Ordos);
        game.activate(Action::ConfirmFaction);
        game.update(OPENING_WAIT_SECONDS + 0.05);
        assert_eq!(game.screen, Screen::Loading);
        assert_eq!(game.faction_of(0), Faction::Ordos);
    }

    #[test]
    fn the_battlefield_says_what_happens_and_does_not_repeat_itself() {
        let mut game = in_battle();
        game.update(0.1);
        game.take_speeches();
        let rifleman = cell_of(&game, BuildTab::Infantry, Role::AtInfantry);
        click_hud(&mut game, Action::BuildCell(rifleman));
        assert_eq!(game.take_speeches()[0], Speech::Training);
        let trike = cell_of(&game, BuildTab::Vehicles, Role::AtTrike);
        click_hud(&mut game, Action::BuildTab(BuildTab::Vehicles));
        click_hud(&mut game, Action::BuildCell(trike));
        assert_eq!(
            game.take_speeches(),
            [Speech::Building],
            "a machine is not trained"
        );
        click_hud(&mut game, Action::BuildTab(BuildTab::Infantry));
        game.update(Role::AtInfantry.build_seconds(Faction::Atreides) + 0.5);
        game.take_speeches();

        // A building hit by the enemy: the base is under attack, once in a while.
        let barracks = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.role == Role::Barracks)
            .unwrap();
        for _ in 0..3 {
            game.units[barracks].health -= 1.0;
            game.update(0.1);
        }
        let said = game.take_speeches();
        let warnings = said
            .iter()
            .filter(|&&s| s == Speech::BaseUnderAttack)
            .count();
        assert_eq!(warnings, 1, "{said:?}");
        for _ in 0..(Speech::BaseUnderAttack.quiet_for() * 2.0) as usize {
            game.update(0.5);
        }
        game.units[barracks].health -= 1.0;
        game.update(0.1);
        assert!(
            game.take_speeches().contains(&Speech::BaseUnderAttack),
            "again later"
        );

        // Losing it, and running short of power.
        game.units
            .retain(|u| u.owner != 0 || u.role != Role::Windtrap);
        game.units[barracks].alive = false;
        game.update(0.1);
        let said = game.take_speeches();
        assert!(said.contains(&Speech::BuildingLost) && said.contains(&Speech::LowPower));
    }

    #[test]
    fn a_deployed_mcv_throws_no_searchlight_on_the_ground() {
        let mut game = in_battle();
        game.fog = None;
        let mcv = *game
            .units
            .iter()
            .find(|u| u.owner == 0 && u.role == Role::Mcv)
            .unwrap();
        game.camera.look_at(mcv.x, mcv.z);
        let frame = crate::render::build_frame(&game);
        let pale = frame
            .lights
            .iter()
            .any(|light| light.color == crate::render::SEARCHLIGHT_COLOR);
        assert!(!pale, "{:?}", frame.lights);
    }

    #[test]
    fn a_skirmish_starts_each_side_with_its_houses_units_and_a_prebuilt_base_if_asked() {
        let mut game = in_setup();
        game.skirmish.units = 3;
        game.skirmish.prebuilt_base = true;
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        for owner in 0..game.teams.len() {
            let house = game.faction_of(owner);
            let mine: Vec<&Unit> = game.units.iter().filter(|u| u.owner == owner).collect();
            assert!(
                mine.iter().any(|u| u.role == Role::Mcv && u.deployed),
                "{house:?} dug in"
            );
            for role in PREBUILT_BASE {
                assert!(mine.iter().any(|u| u.role == role), "{house:?} {role:?}");
            }
            let made: Vec<Role> = units::skirmish_units(house, 3)
                .iter()
                .map(|r| r.0)
                .collect();
            let started: Vec<Role> = mine
                .iter()
                .filter(|u| !u.kind.is_building() && u.role != Role::Mcv)
                .map(|u| u.role)
                .collect();
            assert_eq!(started, made, "{house:?}: the first three of its list");
        }
        assert_eq!(
            units::skirmish_units(Faction::Atreides, 2)
                .iter()
                .map(|r| r.0)
                .collect::<Vec<_>>(),
            [Role::AtMinotaurus, Role::AtKindjal]
        );
        // Without, an MCV alone and no one else.
        let mut game = in_setup();
        game.skirmish.units = 0;
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        assert!(
            game.units
                .iter()
                .all(|u| u.role == Role::Mcv && !u.deployed)
        );
    }

    #[test]
    fn a_projected_replica_is_heard_coming_and_a_faded_one_leaves_nothing_behind() {
        let mut game = in_battle();
        let tank = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Vehicle);
        let tank = game.units[tank.unwrap()];
        let mut projector = tank;
        (projector.role, projector.id, projector.selected) = (Role::IxProjector, 900, true);
        projector.x += 8.0 * battlefield::CELL_SIDE;
        units::switch_deployed(&mut projector);
        // Nothing else where the replica is to come up and go on to.
        let spot = (projector.x, projector.z + 4.0 * battlefield::CELL_SIDE);
        game.units
            .retain(|u| u.id == tank.id || (u.x - spot.0).hypot(u.z - spot.1) > 300.0);
        game.units.push(projector);
        let at = game.units.iter().position(|u| u.id == tank.id).unwrap();
        units::order_attack(&mut game.units, at, &game.teams);
        game.combat.noises.clear();
        game.advance_world(0.04);
        let replica = game
            .units
            .iter()
            .position(super::super::units::Unit::is_replica);
        assert!(replica.is_some(), "projected");
        assert!(game.combat.noises.iter().any(|n| n.made == Made::Projected));
        let count = game.units.len();
        game.units[replica.unwrap()].fade();
        game.advance_world(units::REPLICA_FADES_SECONDS + 0.04);
        assert_eq!(
            game.units.len(),
            count - 1,
            "gone, and nothing in its place"
        );
    }

    #[test]
    fn pointing_a_deployed_projector_at_a_friend_offers_to_copy_it_and_a_click_does() {
        let mut game = in_battle();
        game.fog = None;
        let tank = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Vehicle);
        let mut tank = game.units[tank.unwrap()];
        tank.selected = false;
        let mut projector = tank;
        (projector.role, projector.id, projector.selected) = (Role::IxProjector, 900, true);
        projector.x += 8.0 * battlefield::CELL_SIDE;
        units::switch_deployed(&mut projector);
        game.units = vec![tank, projector];
        let (x, y) = game
            .view()
            .project(tank.x, tank.pick_height(), tank.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.cursor_look(), CursorLook::Attack);
        assert_eq!(game.tip_note(), None);

        game.handle(Event::Control(true));
        assert_eq!(game.projectable_under_cursor(), None, "with Control");
        game.handle(Event::Control(false));

        // Something in the way: the cursor says it cannot, and a click does nothing.
        let mut blocker = tank;
        (blocker.id, blocker.owner) = (901, 1);
        (blocker.x, blocker.z) = (projector.x, projector.z + 3.0 * battlefield::CELL_SIDE);
        game.units.push(blocker);
        assert_eq!(game.cursor_look(), CursorLook::CantAttack);
        click_at(&mut game, x, y);
        assert_eq!(game.units[1].projecting, None);
        assert!(game.units[1].selected, "nor does it pick the tank");
        game.units.pop();

        click_at(&mut game, x, y);
        assert_eq!(game.units[1].projecting, Some(tank.id));
        game.advance_world(0.04);
        let replica = game.units[2];
        assert!(replica.is_replica());
        let (x, y) = game
            .view()
            .project(replica.x, replica.pick_height(), replica.z)
            .unwrap();
        game.handle(Event::MouseMove(x, y));
        assert_eq!(game.tip_note(), Some("Replica"));
        game.units[2].owner = 1;
        assert_eq!(game.tip_note(), None, "to its own side only");
    }

    #[test]
    fn a_tab_lights_up_while_it_has_something_ready() {
        let mut game = in_battle();
        assert!(!game.tab_has_ready(BuildTab::Buildings));
        game.site = Site::Ready(Role::Windtrap);
        assert!(
            game.tab_has_ready(BuildTab::Buildings),
            "a building to put down"
        );
        assert!(!game.tab_has_ready(BuildTab::Infantry));
        game.site = Site::Placing(Role::Windtrap);
        assert!(!game.tab_has_ready(BuildTab::Buildings), "taken");
        // A charged superweapon is ready in the Vehicles tab, where its cell is.
        give_palace(&mut game);
        game.recharges.resize(game.money.len(), None);
        game.recharges[0] = Some(1.0);
        assert!(!game.tab_has_ready(BuildTab::Vehicles));
        game.recharges[0] = Some(0.0);
        assert!(game.tab_has_ready(BuildTab::Vehicles));
    }

    #[test]
    fn a_thumpers_worm_shows_its_sign_before_it_comes() {
        let mut game = in_battle();
        let mut fedaykin = game.units[0];
        (fedaykin.role, fedaykin.kind, fedaykin.id) = (Role::FrAdvFremen, UnitKind::Infantry, 900);
        fedaykin.worm_ride = units::WormRide::Thumping {
            left: 10.0,
            signed: false,
        };
        game.units.push(fedaykin);
        let signs = game.worms.signs.len();
        game.advance_world(0.04);
        assert_eq!(game.worms.signs.len(), signs, "not yet");
        game.units.last_mut().unwrap().worm_ride = units::WormRide::Thumping {
            left: units::WORMSIGN_AHEAD,
            signed: false,
        };
        game.advance_world(0.04);
        assert_eq!(game.worms.signs.len(), signs + 1);
    }

    #[test]
    fn a_tank_firing_on_a_surface_worm_wears_it_down_through_the_battle() {
        let mut game = in_battle();
        let tank = game
            .units
            .iter()
            .position(|u| u.owner == 0 && u.kind == UnitKind::Vehicle);
        let tank = game.units[tank.unwrap()];
        // A worm by the tank, with nothing else around.
        game.units.retain(|u| u.id == tank.id);
        let terrain = battlefield::terrain(game.battle_map);
        let mut worms = units::Worms::new(3);
        worms
            .surface
            .push(units::SurfaceWorm::at(tank.x + 120.0, tank.z));
        game.worms = worms;
        game.worms
            .embody(&mut game.units, terrain, &mut game.next_unit_id);
        let body = game
            .units
            .iter()
            .position(|u| u.role == Role::SurfaceWorm)
            .unwrap();
        let tank_at = game.units.iter().position(|u| u.id == tank.id).unwrap();
        game.units[tank_at].selected = true;
        units::order_attack(&mut game.units, body, &game.teams);
        assert!(
            game.units[tank_at].target.is_some(),
            "it can be sent at a worm"
        );
        for _ in 0..50 {
            game.advance_world(0.04);
        }
        assert!(
            game.worms
                .surface
                .first()
                .is_none_or(|w| w.health < units::SURFACE_WORM_HEALTH),
            "hurt, or gone below"
        );
    }

    /// A folder of saved games of a test's own, empty.
    fn empty_saves_folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("oe-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn type_text(game: &mut Game, text: &str) {
        for c in text.chars() {
            game.handle(Event::KeyDown(Key::Char(c)));
        }
    }

    fn battle_bytes(game: &Game) -> Vec<u8> {
        let mut out = save::Writer::default();
        game.put_battle(&mut out);
        out.into_bytes()
    }

    /// Saves the battle under this name from the battlefield's menu, and returns to it.
    fn save_battle_as(game: &mut Game, name: &str) {
        game.handle(Event::KeyDown(Key::Escape));
        click(game, Action::SaveGame);
        assert_eq!(game.screen, Screen::SaveGame);
        type_text(game, name);
        click(game, Action::WriteSave);
    }

    fn open_load_screen(game: &mut Game) {
        click(game, Action::SinglePlayer);
        click(game, Action::LoadGame);
        assert_eq!(game.screen, Screen::LoadGame);
    }

    #[test]
    fn a_battle_keeps_the_computer_opponent_it_began_with_saves_included() {
        let mut game = in_setup();
        let row = Toggle::OriginalOpponent;
        assert!(!game.toggle_value(row), "ours, unless asked");
        game.flip(row);
        click_widget(&mut game, Action::StartBattle);
        game.update(LOADING_SECONDS);
        assert_eq!(game.original_ais.len(), game.strategies.len());
        assert!(!game.original_ais.is_empty());
        game.flip(row);
        for _ in 0..50 {
            game.update(0.04);
        }
        assert!(!game.original_ais.is_empty(), "the battle's choice holds");

        let bytes = battle_bytes(&game);
        let mut loaded = Game::new(W, H);
        loaded.take_battle(&mut save::Reader::new(&bytes)).unwrap();
        assert_eq!(loaded.original_ais, game.original_ais);

        // Ours, the next battle.
        game.start_battle(0, None, BattleKind::Skirmish);
        assert!(game.original_ais.is_empty());
    }

    #[test]
    fn a_skirmish_is_saved_from_its_menu_and_loaded_back_as_it_was() {
        let mut game = in_battle();
        game.saves_folder = Some(empty_saves_folder("skirmish"));
        for _ in 0..50 {
            game.update(0.04);
        }
        let before = battle_bytes(&game);
        save_battle_as(&mut game, "Before the attack");
        assert_eq!(
            game.screen,
            Screen::EscapeMenu,
            "back where it was saved from"
        );
        assert!(game.chat.iter().any(|line| line.text == "Game saved"));
        click(&mut game, Action::ExitGame);
        assert!(!game.in_battle);

        open_load_screen(&mut game);
        let names: Vec<&str> = game.saves.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Before the attack"]);
        click(&mut game, Action::SavedGame(0));
        assert_eq!(game.save_name, "Before the attack");
        click(&mut game, Action::ReadSave);
        assert_eq!(game.screen, Screen::Loading);
        game.update(LOADING_SECONDS);
        assert_eq!(game.screen, Screen::InGame);
        assert!(game.in_battle);
        assert_eq!(battle_bytes(&game), before, "the battle as it was saved");
    }

    #[test]
    fn a_loaded_battle_is_a_new_one_and_goes_on_as_the_saved_one_would() {
        let mut game = in_battle();
        game.saves_folder = Some(empty_saves_folder("goes-on"));
        save_battle_as(&mut game, "Here");
        let begun = game.battle();
        let file = save::read(game.saves_folder.as_ref().unwrap(), "Here").unwrap();
        let mut other = in_menu();
        assert!(other.load(&file).is_some());
        other.update(LOADING_SECONDS);
        assert_ne!(other.battle(), None);
        assert!(game.load(&file).is_some());
        assert_ne!(
            game.battle(),
            begun,
            "the Mentat's lines of the old one end"
        );
        game.update(LOADING_SECONDS);
        for _ in 0..25 {
            game.update(0.04);
            other.update(0.04);
        }
        assert_eq!(battle_bytes(&game), battle_bytes(&other));
    }

    #[test]
    fn the_campaign_is_saved_on_its_map_and_taken_up_there_again() {
        let mut game = in_menu();
        game.saves_folder = Some(empty_saves_folder("campaign"));
        let mut campaign = Campaign::new(Faction::Ordos, 5);
        campaign.tech = 3;
        game.campaign = Some(campaign.clone());
        game.picked = Some(4);
        game.set_screen(Screen::CampaignMap);
        click(&mut game, Action::SaveGame);
        assert_eq!(game.screen, Screen::SaveGame);
        type_text(&mut game, "Ordos");
        click(&mut game, Action::WriteSave);
        assert_eq!(game.screen, Screen::CampaignMap);
        let file = save::read(game.saves_folder.as_ref().unwrap(), "Ordos").unwrap();
        assert!(!file.header.battle, "saved between battles");

        click(&mut game, Action::CampaignMenu);
        assert_eq!(game.campaign, None);
        open_load_screen(&mut game);
        click(&mut game, Action::SavedGame(0));
        click(&mut game, Action::ReadSave);
        assert_eq!(game.screen, Screen::CampaignMap);
        assert_eq!(game.campaign, Some(campaign));
        assert_eq!(game.picked, Some(4));
        assert_eq!(game.battle_kind, BattleKind::Campaign);
    }

    #[test]
    fn a_name_saved_over_is_asked_about_first_and_a_picked_name_can_be_changed() {
        let mut game = in_battle();
        game.saves_folder = Some(empty_saves_folder("overwrite"));
        save_battle_as(&mut game, "One");
        game.handle(Event::KeyDown(Key::Escape));
        game.handle(Event::KeyDown(Key::Escape));
        click(&mut game, Action::SaveGame);
        click(&mut game, Action::SavedGame(0));
        assert_eq!(game.save_name, "One");
        click(&mut game, Action::WriteSave);
        assert_eq!(game.save_question, Some(SaveQuestion::Overwrite));
        click(&mut game, Action::Answer(false));
        assert_eq!(game.screen, Screen::SaveGame, "nothing saved");
        assert_eq!(game.save_question, None);

        game.handle(Event::KeyDown(Key::Backspace));
        type_text(&mut game, "e more");
        assert_eq!(game.save_name, "One more");
        click(&mut game, Action::WriteSave);
        assert_eq!(
            game.screen,
            Screen::EscapeMenu,
            "a new name is not asked about"
        );

        click(&mut game, Action::SaveGame);
        assert_eq!(game.saves.len(), 2);
        click(&mut game, Action::SavedGame(0));
        game.handle(Event::KeyDown(Key::Enter));
        assert_eq!(game.save_question, Some(SaveQuestion::Overwrite));
        click(&mut game, Action::Answer(true));
        assert_eq!(game.screen, Screen::EscapeMenu);
        let folder = game.saves_folder.clone().unwrap();
        assert_eq!(save::list(&folder).len(), 2);
    }

    #[test]
    fn a_saved_game_is_deleted_once_that_is_answered_yes() {
        let mut game = in_battle();
        game.saves_folder = Some(empty_saves_folder("delete"));
        save_battle_as(&mut game, "Doomed");
        click(&mut game, Action::LoadGame);
        click(&mut game, Action::SavedGame(0));
        click(&mut game, Action::DeleteSave);
        assert_eq!(game.save_question, Some(SaveQuestion::Delete));
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.save_question, None, "Escape answers no");
        assert_eq!(game.saves.len(), 1);
        click(&mut game, Action::DeleteSave);
        click(&mut game, Action::Answer(true));
        assert!(game.saves.is_empty());
        assert_eq!(game.screen, Screen::LoadGame);
        assert!(save::list(game.saves_folder.as_ref().unwrap()).is_empty());
    }

    #[test]
    fn the_originals_saved_games_are_listed_but_not_loaded() {
        let mut game = in_menu();
        let folder = empty_saves_folder("original");
        game.saves_folder = Some(folder.clone());
        let original = save::File {
            header: save::Header {
                build: 0,
                game: 2,
                battle: false,
                seed: 1,
                names: 0,
            },
            tags: vec![("CampaignManager Territory".to_string(), vec![0; 16])],
        };
        save::write(&folder, "ATREIDES Chapter 1", &original).unwrap();
        open_load_screen(&mut game);
        assert!(game.saves[0].original);
        click(&mut game, Action::SavedGame(0));
        click(&mut game, Action::ReadSave);
        assert_eq!(game.save_notice, Some(ORIGINALS_SAVE));
        assert_eq!(game.screen, Screen::LoadGame);
        click(&mut game, Action::Dismiss);
        assert_eq!(game.save_notice, None);
    }

    #[test]
    fn the_campaign_saves_itself_as_a_chapter_opens() {
        assert_eq!(
            autosave_name(Faction::Atreides, 1).as_deref(),
            Some("ATREIDES Chapter 1")
        );
        assert_eq!(
            autosave_name(Faction::Harkonnen, 14).as_deref(),
            Some("HARKONNEN Civil War")
        );
        assert_eq!(autosave_name(Faction::Ordos, 5), None);

        let mut game = in_menu();
        game.saves_folder = Some(empty_saves_folder("autosave"));
        game.campaign = Some(Campaign::new(Faction::Ordos, 5));
        game.battle_kind = BattleKind::Campaign;
        game.mission = Some(Mission::Start);
        game.outcome = Some(Outcome::Victory);
        game.leave_battle_stats();
        let phase = game.campaign.as_ref().unwrap().phase;
        let saved = save::list(game.saves_folder.as_ref().unwrap());
        match autosave_name(Faction::Ordos, phase) {
            Some(name) => {
                assert_eq!(saved.len(), 1);
                assert_eq!(saved[0].name, name);
            }
            None => assert!(saved.is_empty(), "phase {phase} is not saved at"),
        }
    }

    #[test]
    fn the_load_and_save_screens_are_laid_out_as_the_originals() {
        let mut game = in_menu();
        game.saves_folder = Some(empty_saves_folder("layout"));
        open_load_screen(&mut game);
        let has = |game: &Game, action| actions(game).contains(&action);
        assert!(has(&game, Action::ReadSave) && !has(&game, Action::WriteSave));
        let load = *game
            .buttons()
            .iter()
            .find(|b| b.action == Action::ReadSave)
            .unwrap();
        assert!(
            (load.x - (W / 2.0 - 0.367 * H)).abs() < 0.5,
            "left of the list"
        );
        assert!((load.y - 0.364 * H).abs() < 0.5);
        let rows = actions(&game)
            .iter()
            .filter(|a| matches!(a, Action::SavedGame(_)))
            .count();
        assert_eq!(rows, SAVE_ROWS);
        type_text(&mut game, "x");
        assert_eq!(game.save_name, "", "no name is typed to load");
        game.handle(Event::KeyDown(Key::Escape));
        assert_eq!(game.screen, Screen::SinglePlayerMenu);

        let mut game = in_battle();
        game.handle(Event::KeyDown(Key::Escape));
        click(&mut game, Action::SaveGame);
        assert!(
            has(&game, Action::WriteSave) && has(&game, Action::ReadSave),
            "over a game, Load, Save and Delete, as the original's scene has lines to"
        );
        let place = |action| {
            let b = *game.buttons().iter().find(|b| b.action == action).unwrap();
            (b.y / H, b.h / H)
        };
        let ((load, height), (save, _), (delete, _)) = (
            place(Action::ReadSave),
            place(Action::WriteSave),
            place(Action::DeleteSave),
        );
        assert!(
            load + height < save && save + height < delete,
            "in that order"
        );
        type_text(&mut game, "a:b");
        assert_eq!(game.save_name, "ab", "only what a file name can have");
        assert!(game.is_paused(), "the battle waits");
        click(&mut game, Action::Back);
        assert_eq!(game.screen, Screen::EscapeMenu);
    }

    #[test]
    fn a_long_list_of_saved_games_scrolls() {
        let mut game = in_battle();
        let folder = empty_saves_folder("scroll");
        game.saves_folder = Some(folder.clone());
        let file = game.saved_file();
        for n in 0..14 {
            save::write(&folder, &format!("Save {n:02}"), &file).unwrap();
        }
        click_widget_free_load(&mut game);
        assert_eq!(game.saved_game_in_row(0).unwrap().1.name, "Save 00");
        click(&mut game, Action::ScrollSaves(false));
        assert_eq!(game.saved_game_in_row(0).unwrap().1.name, "Save 01");
        game.handle(Event::Wheel(-10.0));
        assert_eq!(
            game.saves_scroll,
            14 - SAVE_ROWS,
            "no further than the last row"
        );
        click(&mut game, Action::SavedGame(SAVE_ROWS - 1));
        assert_eq!(game.save_name, "Save 13");
        game.handle(Event::Wheel(10.0));
        assert_eq!(game.saves_scroll, 0);
    }

    /// Opens the load screen from the battlefield's menu.
    fn click_widget_free_load(game: &mut Game) {
        game.handle(Event::KeyDown(Key::Escape));
        click(game, Action::LoadGame);
        assert_eq!(game.screen, Screen::LoadGame);
    }

    #[test]
    fn cash_comes_with_no_spice_now_and_then_as_much_as_the_rules_say() {
        let mut random = 7;
        let (due, cash) = cash_delivery(None, 10.0, &mut random);
        let due = due.unwrap();
        assert_eq!(cash, 0);
        assert!((10.0 + 160.0..=10.0 + 320.0).contains(&due), "{due}");
        assert_eq!(
            cash_delivery(Some(due), due - 1.0, &mut random),
            (Some(due), 0)
        );
        let (next, cash) = cash_delivery(Some(due), due, &mut random);
        assert_eq!(next, None, "then the next is set");
        assert!((10_000..=20_000).contains(&cash), "{cash}");
    }

    /// Plays copies of the game on side by side until this holds of them, the network between
    /// them being the real one. Whether it came to.
    fn play_on(games: &mut [Game], mut until: impl FnMut(&[Game]) -> bool) -> bool {
        (0..30_000).any(|_| {
            for game in games.iter_mut() {
                game.update(TURN_STEPS as f32 * STEP_SECONDS);
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
            until(games)
        })
    }

    /// The first hosts a game under this name, and the rest find and join it, all by the menus.
    fn games_joined(host: &str, guests: usize) -> Vec<Game> {
        games_joined_by(Action::HostGame, host, guests)
    }

    fn games_joined_by(action: Action, host: &str, guests: usize) -> Vec<Game> {
        let mut games: Vec<Game> = (0..=guests)
            .map(|n| {
                let mut game = Game::new(W, H).with_start_seed(40 + n as u32);
                game.set_screen(Screen::MainMenu);
                game.skirmish.commander = match n {
                    0 => host.to_string(),
                    _ => format!("Guest {n}"),
                };
                click(&mut game, Action::Multiplayer);
                game
            })
            .collect();
        click(&mut games[0], action);
        assert_eq!(games[0].screen, Screen::SkirmishSetup);
        for n in 1..games.len() {
            let row = |game: &Game| {
                let mut found = game.games_found().iter();
                found.position(|found| found.notice.name == host)
            };
            assert!(play_on(&mut games, |games| row(&games[n]).is_some()));
            let row = row(&games[n]).unwrap();
            click(&mut games[n], Action::PickGame(row));
            click(&mut games[n], Action::JoinGame);
            assert!(play_on(&mut games, |games| {
                games[n].screen == Screen::SkirmishSetup
                    && games.iter().take(n + 1).all(|game| {
                        let session = game.session.as_ref().unwrap();
                        session.room.members.len() == n + 1
                    })
            }));
        }
        games
    }

    /// Leaves no side to the computer.
    fn fight_alone(games: &mut [Game]) {
        games[0].skirmish.ai_players = games.len() as i32 - 1;
        assert!(play_on(games, |games| {
            games.iter().all(|game| game.skirmish == games[0].skirmish)
        }));
    }

    /// Has every guest accept, and the host start, and plays on until all fight.
    fn start_together(games: &mut [Game]) {
        for guest in &mut games[1..] {
            click_widget(guest, Action::StartBattle);
        }
        let is_ready = |game: &Game| game.session.as_ref().unwrap().room.is_ready();
        assert!(play_on(games, |games| games.iter().all(is_ready)));
        click_widget(&mut games[0], Action::StartBattle);
        assert!(play_on(games, |games| {
            games.iter().all(|game| game.screen == Screen::InGame)
        }));
    }

    /// Plays so many turns on, the same on every copy.
    fn play_turns(games: &mut [Game], turns: usize) {
        for _ in 0..turns {
            let before: Vec<f32> = games.iter().map(Game::battle_time).collect();
            let moved_on = play_on(games, |games| {
                games.iter().all(|game| game.battle_time() > before[0])
            });
            assert!(
                moved_on && level(games),
                "stuck at {before:?}: {:?}",
                games.iter().map(|g| &g.lobby_notice).collect::<Vec<_>>()
            );
        }
    }

    /// Steps only the copies behind until all stand at one time. Copies in step may be a step
    /// apart, and stay so for good when each is updated in its turn.
    fn level(games: &mut [Game]) -> bool {
        (0..30_000).any(|_| {
            let latest = games.iter().map(Game::battle_time).fold(f32::MIN, f32::max);
            for game in games.iter_mut().filter(|game| game.battle_time() < latest) {
                game.update(STEP_SECONDS);
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
            games.iter().all(|game| game.battle_time() == latest)
        })
    }

    fn is_alike(games: &[Game]) -> bool {
        games
            .iter()
            .all(|game| game.battle_sum() == games[0].battle_sum())
    }

    #[test]
    fn one_hosts_a_game_on_the_network_and_another_joins_and_they_set_it_up_together() {
        let mut games = games_joined("Setting Up", 1);
        for game in &games {
            let room = &game.session.as_ref().unwrap().room;
            let names: Vec<&str> = room.members.iter().map(|m| m.name.as_str()).collect();
            assert_eq!(names, ["Setting Up", "Guest 1"]);
            assert_eq!(game.member_in_slot(0).unwrap().name, "Guest 1");
            crate::render::build_frame(game);
        }
        let codes: Vec<String> = games
            .iter()
            .map(|g| g.session.as_ref().unwrap().code())
            .collect();
        assert_eq!(codes[0], codes[1]);

        // The guest sees to their own side alone, and the host to the rest.
        let before = games[0].skirmish.clone();
        click_widget(&mut games[1], Action::CycleFaction);
        click_widget(&mut games[0], Action::CycleOpponentFaction(0));
        click_widget(&mut games[1], Action::CycleOpponentFaction(0));
        click_widget(&mut games[1], Action::CycleOpponentAlly(0, 1));
        click_widget(&mut games[1], Action::CycleOpponentKind(0));
        let wanted = games[1].skirmish.opponents[0];
        assert!(play_on(&mut games, |games| games[0].skirmish.opponents[0] == wanted));
        assert_eq!(wanted.faction, before.opponents[0].faction.next());
        assert_ne!(wanted.color, before.opponents[0].color);
        assert_eq!(games[0].skirmish.faction, before.faction);

        // A change of the host's reaches the guest, who has to accept it anew.
        let has_accepted = |game: &Game| game.member_in_slot(0).unwrap().accepted;
        click_widget(&mut games[0], Action::StartBattle);
        assert_eq!(games[0].screen, Screen::SkirmishSetup, "not accepted yet");
        click_widget(&mut games[1], Action::StartBattle);
        assert!(play_on(&mut games, |games| games.iter().all(has_accepted)));
        click_widget(&mut games[0], Action::CycleFaction);
        assert!(play_on(&mut games, |games| {
            games[1].skirmish == games[0].skirmish && !games.iter().any(has_accepted)
        }));

        // Gone again, the guest has their own choices back, and the host is alone.
        games[1].handle(Event::KeyDown(Key::Escape));
        assert_eq!(games[1].screen, Screen::Lobby);
        assert_eq!(games[1].skirmish.commander, "Guest 1");
        assert!(play_on(&mut games, |games| games[0]
            .member_in_slot(0)
            .is_none()));
        // And who hosts no more leaves nobody in their room.
        let mut games = games_joined("Closing Soon", 1);
        games[0].handle(Event::KeyDown(Key::Escape));
        assert!(play_on(&mut games, |games| games[1].screen == Screen::Lobby));
        assert!(games[1].lobby_notice.is_some());
    }

    #[test]
    fn two_who_joined_play_one_battle_in_step_by_the_orders_of_both() {
        let mut games = games_joined("In Step", 1);
        games[0].skirmish.ai_players = 2;
        games[0].skirmish.prebuilt_base = true;
        games[0].skirmish.units = 12;
        games[0].skirmish.money = 20_000;
        assert!(play_on(&mut games, |games| games[1].skirmish == games[0].skirmish));
        start_together(&mut games);
        for (owner, game) in games.iter().enumerate() {
            assert_eq!((game.player, game.teams.people()), (owner, &[0, 1][..]));
            assert!(!game.is_paused());
        }
        play_turns(&mut games, 10);
        assert!(is_alike(&games));

        // Both build, train and send theirs at each other, each with only theirs selected.
        for owner in 0..2 {
            let game = &mut games[owner];
            let foe = game.units.iter().find(|u| u.owner == 1 - owner).unwrap();
            let (foe, at) = (foe.id, (foe.x, foe.z));
            game.select_among(|u| !u.kind.is_building());
            for unit in &mut game.units {
                unit.selected = unit.owner == owner && !unit.kind.is_building();
            }
            let mine = game.chosen();
            assert!(!mine.is_empty());
            game.order(Order::Go {
                units: mine.clone(),
                to: at,
                marching: true,
                holding: false,
            });
            game.order(Order::Attack(mine[..2].to_vec(), foe));
            // What is not theirs does not listen.
            game.order(Order::Sell(foe));
            let house = game.faction_of(owner);
            game.order(Order::Construct(Role::Windtrap, house));
            let soldier = Role::Barracks.survivor(house).unwrap();
            game.order(Order::Make(soldier, house));
        }
        play_turns(&mut games, 2);
        // The screens and messages of one do not hold up the other.
        games[1].handle(Event::KeyDown(Key::Escape));
        assert_eq!(games[1].screen, Screen::EscapeMenu);
        play_turns(&mut games, 600);
        assert!(is_alike(&games));
        for game in &games {
            assert!(game.session.is_some(), "{:?}", game.lobby_notice);
        }
    }

    #[test]
    fn battles_that_are_not_alike_any_more_are_told_to_both() {
        let mut games = games_joined("Out Of Step", 1);
        start_together(&mut games);
        games[1].money[0] += 1;
        assert!(play_on(&mut games, |games| {
            games.iter().all(|game| game.screen == Screen::Lobby)
        }));
        for game in &games {
            assert_eq!(
                game.lobby_notice.as_deref(),
                Some("The games are out of step")
            );
        }
    }

    #[test]
    fn who_leaves_a_battle_loses_it_and_the_others_play_on() {
        // The host retires first: its copy passes on what the other two order.
        let mut games = games_joined("Leaving", 2);
        fight_alone(&mut games);
        start_together(&mut games);
        click_hud(&mut games[0], Action::HudSmall(hud::RETREAT_BUTTON));
        click_hud(&mut games[0], Action::HudSmall(hud::RETREAT_BUTTON));
        assert!(play_on(&mut games, |games| games[0].screen == Screen::BattleStats));
        assert_eq!(games[0].outcome, Some(Outcome::Defeat));
        assert!(
            games[1..]
                .iter()
                .all(|game| game.is_defeated(0) && game.outcome.is_none())
        );
        assert!(play_on(&mut games, |games| {
            games[1].battle_time() > games[0].battle_time() + 5.0
        }));
        // Then one of them goes without a word, and the last has won.
        games.remove(1);
        assert!(play_on(&mut games, |games| {
            games[1].outcome == Some(Outcome::Victory)
        }));
        assert!(play_on(&mut games, |games| games[1].screen == Screen::BattleStats));
        click(&mut games[1], Action::LeaveBattleStats);
        assert_eq!(games[1].screen, Screen::Lobby);
        assert_eq!(games[1].skirmish.commander, "Guest 2");

        // With the host gone without a word, the only guest has won.
        let mut games = games_joined("Vanishing", 1);
        fight_alone(&mut games);
        start_together(&mut games);
        games.remove(0);
        assert!(play_on(&mut games, |games| {
            games[0].outcome == Some(Outcome::Victory)
        }));
    }

    #[test]
    fn two_play_a_campaign_together_through_its_battles_and_its_map() {
        let mut games = games_joined_by(Action::HostCampaign, "Campaigning", 1);
        for game in &games {
            assert!(game.sets_up_campaign());
            render_all(game);
        }
        click_widget(&mut games[0], Action::CycleFaction);
        click_widget(&mut games[0], Action::SetDifficulty(Difficulty::Hard));
        assert!(play_on(&mut games, |games| games[1].skirmish == games[0].skirmish));
        let house = games[0].skirmish.faction;
        start_together(&mut games);

        // Each has a side of their own of the one house, allied, against the same enemy.
        for (game, owner) in games.iter().zip([0, SECOND_PLAYER]) {
            assert_eq!(
                (game.player, game.teams.people()),
                (owner, &[0, SECOND_PLAYER][..])
            );
            assert_eq!(
                (game.faction_of(0), game.faction_of(SECOND_PLAYER)),
                (house, house)
            );
            assert!(units::are_friends(&game.teams, 0, SECOND_PLAYER));
            assert!(units::are_enemies(&game.teams, owner, 1));
            let theirs = |u: &&Unit| u.owner == owner && u.role == Role::Mcv;
            assert!(game.units.iter().any(|u| theirs(&u)));
            let row = &game.stats_rows()[SECOND_PLAYER];
            assert_eq!(row.name, "Guest 1");
        }
        for game in &mut games {
            let own = game.units.iter().find(|u| u.owner == game.player).unwrap();
            let (id, to) = (own.id, (own.x + 200.0, own.z + 100.0));
            game.order(Order::Go {
                units: vec![id],
                to,
                marching: false,
                holding: false,
            });
        }
        play_turns(&mut games, 150);
        assert!(is_alike(&games));

        // What a script asks of the player's side it asks of both, and the second is its own.
        let game = &mut games[0];
        let paid = game.money.clone();
        mission::Battle::pay(game, 0, 500);
        assert_eq!(game.money[0], paid[0] + 500);
        assert_eq!(game.money[SECOND_PLAYER], paid[SECOND_PLAYER] + 500);
        mission::Battle::pay(game, 0, -500);
        assert!(mission::Battle::has_second_player(game));
        let (owner, _) = game.side_owner(mission::SECOND_SIDE).unwrap();
        assert_eq!(owner, SECOND_PLAYER);

        // Won for both at once, the campaign goes on alike.
        for game in &mut games {
            game.lose_side(1);
        }
        assert!(play_on(&mut games, |games| {
            games.iter().all(|game| game.screen == Screen::BattleStats)
        }));
        let won = |game: &Game| game.outcome == Some(Outcome::Victory);
        assert!(games.iter().all(won));
        // The quicker one waits on the map for the other.
        click(&mut games[0], Action::LeaveBattleStats);
        for _ in 0..8 {
            games[0].handle(Event::KeyDown(Key::Enter));
        }
        assert_eq!(games[0].screen, Screen::CampaignMap);
        let target = games[0].campaign.as_ref().unwrap().targets()[0];
        games[0].activate(Action::Territory(target));
        games[0].activate(Action::CampaignAttack);
        assert!(play_on(&mut games, |games| games[0].briefing.is_some()));
        assert_eq!(games[1].screen, Screen::BattleStats);
        click(&mut games[1], Action::LeaveBattleStats);
        for _ in 0..8 {
            games[1].handle(Event::KeyDown(Key::Enter));
        }
        assert!(play_on(&mut games, |games| games[1].briefing == games[0].briefing));
        assert_eq!(games[0].campaign, games[1].campaign);
        // Either may accept it, and both go in.
        games[1].activate(Action::AcceptBriefing);
        assert!(play_on(&mut games, |games| {
            games.iter().all(|game| game.screen == Screen::InGame)
        }));
        play_turns(&mut games, 60);
        assert!(is_alike(&games));

        // With one gone, the other has what they had and goes on alone.
        games.remove(0);
        assert!(play_on(&mut games, |games| games[0].session.is_none()));
        let game = &mut games[0];
        assert!(!game.units.iter().any(|u| u.owner == 0));
        assert_eq!(game.side_owner(0).unwrap().0, SECOND_PLAYER);
        let before = game.battle_time();
        game.update(0.1);
        assert!(game.battle_time() > before);
    }

    /// Has the discs' own maps, missions and models play, whose battles have far more going on
    /// than the tests' blank sand. Alone in its process, as they are for all in it:
    /// `cargo test --release of_the_disc -- --ignored`.
    #[test]
    #[ignore = "needs the first disc and a process of its own"]
    fn battles_of_the_disc_stay_in_step() {
        let disc = std::path::Path::new("/Volumes/EMPEROR1");
        assert!(maps::load(disc, false) && campaign::load(disc));
        assert!(crate::render::load_original_models(disc));
        units::fire_from(crate::render::original_muzzles);
        crate::weapons::launch_from(crate::render::original_launch_point);
        crate::weapons::give_off_particles_with(crate::render::original_model_particles());

        let mut games = games_joined("Disc Skirmish", 1);
        let setup = &mut games[0].skirmish;
        setup.map = maps::list()
            .iter()
            .position(|map| map.players >= 4)
            .unwrap();
        setup.ai_players = 3;
        setup.units = 20;
        (setup.crates, setup.living_world, setup.prebuilt_base) = (true, true, true);
        assert!(play_on(&mut games, |games| games[1].skirmish == games[0].skirmish));
        start_together(&mut games);
        for minute in 0..5 {
            play_turns(&mut games, 900);
            assert!(is_alike(&games), "minute {minute}");
        }

        // All of them, or those from the one named in the environment on.
        let from = std::env::var("FROM_MISSION").unwrap_or_default();
        let names = campaign::mission_names().into_iter();
        for name in names.skip_while(|&name| !from.is_empty() && name != from) {
            let Some((house, phase, mission)) = campaign::named_mission(name) else {
                continue;
            };
            let mut games = games_joined_by(Action::HostCampaign, "Disc Campaign", 1);
            while games[0].skirmish.faction != house {
                click_widget(&mut games[0], Action::CycleFaction);
            }
            for guest in &mut games[1..] {
                click_widget(guest, Action::StartBattle);
            }
            assert!(play_on(&mut games, |games| {
                games[0].session.as_ref().unwrap().room.is_ready()
            }));
            click_widget(&mut games[0], Action::StartBattle);
            assert!(play_on(&mut games, |games| {
                games.iter().all(Game::has_started_together)
            }));
            for game in &mut games {
                game.campaign = Some(Campaign::at(house, phase, mission, 1));
                game.fight(mission);
            }
            assert!(play_on(&mut games, |games| {
                games.iter().all(|game| game.screen == Screen::InGame)
            }));
            let mine = |game: &Game, owner| game.units.iter().filter(|u| u.owner == owner).count();
            let started = [mine(&games[0], 0), mine(&games[0], SECOND_PLAYER)];
            // Until the minute is over or the battle is.
            let over = |game: &Game| game.outcome.is_some() || game.session.is_none();
            assert!(play_on(&mut games, |games| {
                games
                    .iter()
                    .all(|game| over(game) || game.battle_time() > 60.0)
            }));
            let notice = games[1].lobby_notice.as_deref();
            println!("{name}: {started:?} {:?} {notice:?}", games[0].outcome);
            assert!(
                games.iter().all(|game| game.session.is_some()),
                "{name}: {notice:?}"
            );
        }
    }

    fn render_all(game: &Game) {
        crate::render::build_frame(game);
    }
}
