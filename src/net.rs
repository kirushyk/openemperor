//! Games between copies of the game on one network: the host tells of its game to who asks
//! over the LAN, others join it over a link encrypted with TLS, they set the game up together,
//! and then each runs the same battle, kept in step by the orders of all.
//!
//! It does what the original's protocol does (`docs/network-protocol.md`), but not in its way:
//! guests talk to the host alone, who puts everyone's orders together, a turn of them at a time.
//! Nothing here waits for the network: `Session::service` sees to it once a frame.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use crate::game::{
    Ally, COMMANDER_NAME_MAX, Faction, OPPONENT_SLOTS, Order, SkirmishConfig, Step, TeamColor,
};
use crate::platform::{Fingerprint, TlsLink, TlsListener, TlsState};
use crate::save::{bytes_of, value_of};

/// What two copies must have alike to play together: raised whenever what is sent, or how a
/// battle runs, changes.
pub const VERSION: u32 = 1;
/// The UDP ports a host listens on for who looks for games, the first that is free: several, so
/// that several copies on one machine can host.
const PORTS: std::ops::Range<u16> = 48927..48935;
/// How often a game is looked for, as often as the original asks (0x4dadd0), and how long one
/// that answers no more is still listed.
const LOOK_EVERY: Duration = Duration::from_millis(2000);
const LISTED_FOR: Duration = Duration::from_millis(6500);
/// How often each says it is still there, and how long one who says nothing is waited for, as
/// long as the original waits on a LAN.
const PING_EVERY: Duration = Duration::from_secs(1);
const SILENT_FOR: Duration = Duration::from_secs(90);
/// How long the next turn is waited for before the player is told of it, as the original's
/// first warning (0x508363).
const STALL_SHOWN: Duration = Duration::from_secs(5);
/// How many turns after it is given an order is carried out, time enough for it to reach
/// everyone.
pub const DELAY: u32 = 2;
/// Every how many turns the battles are compared.
const SUMMED_EVERY: u32 = 8;
/// The longest message there is.
const LONGEST: usize = 1 << 20;
/// As much of a map's name as is listed.
const LONGEST_MAP_NAME: usize = 40;
/// What is said when the other who played a campaign together is gone.
const ALLY_GONE: &str = "Your ally has left";
/// How many links may wait to say who they are, and how long.
const MOST_STRANGERS: usize = 8;
const STRANGE_FOR: Duration = Duration::from_secs(10);
/// How many turns ahead of the one being put together orders can be for.
const FURTHEST: u32 = 64;

/// What a host tells who looks for games.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    version: u32,
    pub name: String,
    pub map: String,
    pub players: usize,
    pub most: usize,
    port: u16,
    pub fingerprint: Fingerprint,
}

/// What is asked of everyone on the network by who looks for games.
const ASKING: &[u8] = b"OpenEmperor?";

/// The host's answers to who looks for games.
#[derive(Debug)]
struct Beacon(UdpSocket);

impl Beacon {
    fn open() -> Option<Self> {
        let socket =
            { PORTS }.find_map(|port| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).ok())?;
        socket.set_nonblocking(true).ok()?;
        Some(Beacon(socket))
    }

    fn service(&self, notice: &Notice) {
        let mut heard = [0; 64];
        while let Ok((length, from)) = self.0.recv_from(&mut heard) {
            if &heard[..length] == ASKING {
                let _ = self.0.send_to(&bytes_of(notice), from);
            }
        }
    }
}

/// A game found on the network.
#[derive(Clone, Debug)]
pub struct Found {
    pub notice: Notice,
    address: SocketAddr,
    seen: Instant,
}

/// Looks for games on the network, for as long as it is kept.
#[derive(Debug)]
pub struct Search {
    socket: UdpSocket,
    asked: Option<Instant>,
    pub found: Vec<Found>,
}

impl Search {
    pub fn open() -> Option<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.set_broadcast(true).ok()?;
        socket.set_nonblocking(true).ok()?;
        Some(Search {
            socket,
            asked: None,
            found: Vec::new(),
        })
    }

    /// Asks again once it is time, and takes in the answers.
    pub fn service(&mut self) {
        let now = Instant::now();
        if self.asked.is_none_or(|asked| now - asked >= LOOK_EVERY) {
            self.asked = Some(now);
            // This machine too, where another copy may host; tests stay on it.
            let everywhere = (!cfg!(test)).then_some(Ipv4Addr::BROADCAST);
            for to in everywhere.into_iter().chain([Ipv4Addr::LOCALHOST]) {
                for port in PORTS {
                    let _ = self.socket.send_to(ASKING, (to, port));
                }
            }
        }
        let mut heard = [0; 1024];
        while let Ok((length, address)) = self.socket.recv_from(&mut heard) {
            let Some(notice) = value_of::<Notice>(&heard[..length]) else {
                continue;
            };
            let notice = Notice {
                name: clean_name(&notice.name),
                map: notice.map.chars().take(LONGEST_MAP_NAME).collect(),
                ..notice
            };
            // One game may answer from several of its host's addresses.
            let known = self
                .found
                .iter_mut()
                .find(|found| found.notice.fingerprint == notice.fingerprint);
            match known {
                Some(found) => (found.notice, found.seen) = (notice, now),
                None => self.found.push(Found {
                    notice,
                    address,
                    seen: now,
                }),
            }
        }
        self.found.retain(|found| now - found.seen < LISTED_FOR);
    }
}

/// Who is in a game: its host first, then the guests as they came.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub name: String,
    /// Whether they are content with how the game is set up.
    pub accepted: bool,
}

/// A game as it is being set up, the same for all in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub members: Vec<Member>,
    /// The battle: the host plays its player's side, and the guests those of the first
    /// opponents, the computer those after.
    pub setup: SkirmishConfig,
    /// Whether the campaign of the host's house is played together in place of a battle.
    pub is_campaign: bool,
    /// The step of the Game Speed slider it is played at, the host's.
    pub speed: i32,
}

impl Room {
    /// How many can be in it.
    pub fn most(&self) -> usize {
        if self.is_campaign {
            return 2;
        }
        crate::maps::list()
            .get(self.setup.map)
            .map_or(0, |map| map.players)
    }

    /// Whether it can start: there is somebody to play with, and all are content.
    pub fn is_ready(&self) -> bool {
        self.members.len() > 1 && self.members.iter().all(|member| member.accepted)
    }

    /// Whether a room the host tells of can be, its `you` in it.
    fn is_sound(&self, you: usize) -> bool {
        let (guests, setup) = (self.members.len().saturating_sub(1), &self.setup);
        (1..=guests).contains(&you)
            && self.members.iter().all(|m| m.name == clean_name(&m.name))
            && self.members.len() <= self.most()
            && (1..=OPPONENT_SLOTS as i32).contains(&setup.ai_players)
            && guests <= setup.ai_players as usize
    }

    /// Somebody comes in, and plays the first side of the computer's, or one more.
    fn let_in(&mut self, name: String) {
        self.members.push(Member {
            name,
            accepted: false,
        });
        let guests = self.members.len() as i32 - 1;
        if self.setup.ai_players < guests {
            self.setup.ai_players = guests;
            let slot = guests as usize - 1;
            self.setup.assign_opponent_colors(slot, slot + 1);
        }
        self.is_changed();
    }

    /// A guest has left, and their side with them.
    fn let_go(&mut self, member: usize) {
        self.members.remove(member);
        let sides = self.setup.ai_players as usize;
        self.setup.opponents[member - 1..sides].rotate_left(1);
        self.setup.ai_players = (sides as i32 - 1).max(1);
        self.is_changed();
    }

    /// Gives a guest the side they want, in a color nobody has.
    fn grant(&mut self, member: usize, wish: &Wish) {
        let free =
            self.setup.available_colors().contains(&wish.color) && wish.color != self.setup.color;
        let side = &mut self.setup.opponents[member - 1];
        side.faction = wish.faction;
        if wish.allies[0] != wish.allies[1] || wish.allies[0] == Ally::None {
            side.allies = wish.allies;
        }
        if free {
            side.color = wish.color;
        }
        self.is_changed();
    }

    /// Something has changed, so each guest must look again. The host is always content.
    fn is_changed(&mut self) {
        for member in self.members.iter_mut().skip(1) {
            member.accepted = false;
        }
    }
}

/// What a guest wants their own side to be.
#[derive(Clone, Debug, PartialEq)]
pub struct Wish {
    pub faction: Faction,
    pub allies: [Ally; 2],
    pub color: TeamColor,
}

/// What all carry out in one turn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    /// Each one's orders, with who gave them by their place among the members.
    pub orders: Vec<(usize, Vec<Order>)>,
    /// Who plays no more.
    pub gone: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    /// A guest's first: who they are, and a sum of what their game is played with.
    Hello {
        version: u32,
        name: String,
        data: u64,
    },
    /// The host's last, to one who cannot stay: why.
    Refused(String),
    Wish(Wish),
    Accept(bool),
    /// How the game is set up now, and which of its members the one told is.
    Room {
        room: Room,
        you: usize,
    },
    Start {
        seed: u32,
    },
    /// A guest has the battle of this number loaded; and once all have, it begins.
    Ready(u32),
    Go,
    /// A guest's orders for a turn, with a sum of its battle as it was `DELAY` turns before.
    Orders {
        turn: u32,
        orders: Vec<Order>,
        sum: u64,
    },
    Turn(u32, Turn),
    /// The battles are not alike any more.
    OutOfStep,
    /// What one does between a campaign's battles; and what all do then, in the host's order.
    Step(Step),
    Ping,
}

/// A link with what has come in of a message still to be read whole.
#[derive(Debug)]
struct Wire {
    link: TlsLink,
    buffer: Vec<u8>,
    since: Instant,
    heard: Instant,
    said: Instant,
}

impl Wire {
    fn new(link: TlsLink) -> Self {
        let now = Instant::now();
        Wire {
            link,
            buffer: Vec::new(),
            since: now,
            heard: now,
            said: now,
        }
    }

    fn send(&mut self, message: &Message) {
        let bytes = bytes_of(message);
        let mut framed = (bytes.len() as u32).to_le_bytes().to_vec();
        framed.extend(bytes);
        self.link.send(&framed);
        self.said = Instant::now();
    }

    /// What has come in; and whether the other side is still there and makes sense.
    fn service(&mut self) -> (Vec<Message>, bool) {
        // First whether it is over, so as to read all that came before it was.
        let over = self.link.state() == TlsState::Over;
        let before = self.buffer.len();
        self.link.receive(&mut self.buffer);
        let now = Instant::now();
        if self.buffer.len() > before {
            self.heard = now;
        }
        if now - self.said >= PING_EVERY {
            self.send(&Message::Ping);
        }
        let (mut messages, mut read) = (Vec::new(), 0);
        while let Some((length, rest)) = self.buffer[read..].split_first_chunk::<4>() {
            let length = u32::from_le_bytes(*length) as usize;
            if length > LONGEST {
                return (messages, false);
            }
            let Some(bytes) = rest.get(..length) else {
                break;
            };
            let Some(message) = value_of(bytes) else {
                return (messages, false);
            };
            messages.push(message);
            read += 4 + length;
        }
        self.buffer.drain(..read);
        (messages, !over && now - self.heard < SILENT_FOR)
    }
}

/// How a battle is kept in step: the turns all have given orders for, waiting to be run.
#[derive(Debug)]
struct Lockstep {
    /// The turn that runs next.
    next: u32,
    /// What this player has ordered since the last turn began.
    given: Vec<Order>,
    turns: BTreeMap<u32, Turn>,
    /// Since when the next turn has been waited for, if it has.
    waiting: Option<Instant>,
}

impl Lockstep {
    fn new() -> Self {
        Lockstep {
            next: 0,
            given: Vec::new(),
            // There was no time to order anything for the first.
            turns: (0..DELAY).map(|turn| (turn, Turn::default())).collect(),
            waiting: None,
        }
    }
}

/// What each has sent the host for a turn: orders, and the sum of their battle.
type Gathered = BTreeMap<u32, BTreeMap<usize, (Vec<Order>, u64)>>;

#[derive(Debug)]
struct Guest {
    wire: Wire,
    /// Their place among the members. It does not change once the game has started.
    member: usize,
    /// The last battle they have loaded.
    loaded: u32,
}

#[derive(Debug)]
struct Host {
    /// Where guests come in, until the game has started.
    listener: Option<TlsListener>,
    /// None too if every port it could answer on is taken.
    beacon: Option<Beacon>,
    strangers: Vec<Wire>,
    guests: Vec<Guest>,
    gathered: Gathered,
    /// The turn to be put together next, and who has gone since the last.
    putting: u32,
    gone: Vec<usize>,
    /// Whether the host itself is done with the battle and only sees to the guests'.
    retired: bool,
}

#[derive(Debug)]
enum Side {
    Host(Host),
    Guest(Wire),
}

#[derive(Debug)]
enum Phase {
    SettingUp,
    /// The game has started, and no battle is loaded or fought.
    Between,
    /// The battle is being loaded, by this copy too until `ready`.
    Loading {
        ready: bool,
    },
    Playing(Lockstep),
}

/// What has happened that the game has to see to.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// The room is not as it was.
    Room,
    /// The game starts, its chances drawn from this seed.
    Started(u32),
    /// What all do now between a campaign's battles.
    Step(Step),
    /// The battles are not alike any more.
    OutOfStep,
    /// There is no game any more: why.
    Over(String),
}

/// A game this copy is in with others, from its setting up on.
#[derive(Debug)]
pub struct Session {
    pub room: Room,
    /// Which of the members plays here.
    pub me: usize,
    side: Side,
    phase: Phase,
    /// How many battles have been gone into.
    battle: u32,
    /// A sum of what the game is played with, which all must have alike.
    data: u64,
    /// What the game's host is told from anyone posing as it by.
    fingerprint: Fingerprint,
}

/// A sum of these bytes, by which two copies tell that they hold the same (FNV-1a).
pub fn sum_of(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, &byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

/// A name as it is shown, whatever was sent for one.
fn clean_name(name: &str) -> String {
    let shown = name.chars().filter(|c| (' '..='~').contains(c));
    let name: String = shown.take(COMMANDER_NAME_MAX).collect();
    match name.trim() {
        "" => "Commander".to_string(),
        name => name.to_string(),
    }
}

impl Session {
    /// Opens a game for others to join.
    pub fn host(setup: SkirmishConfig, is_campaign: bool, speed: i32, data: u64) -> Option<Self> {
        let listener = TlsListener::open()?;
        let fingerprint = listener.fingerprint;
        let host = Member {
            name: clean_name(&setup.commander),
            accepted: true,
        };
        Some(Session {
            room: Room {
                members: vec![host],
                setup,
                is_campaign,
                speed,
            },
            me: 0,
            side: Side::Host(Host {
                listener: Some(listener),
                beacon: Beacon::open(),
                strangers: Vec::new(),
                guests: Vec::new(),
                gathered: Gathered::new(),
                putting: DELAY,
                gone: Vec::new(),
                retired: false,
            }),
            phase: Phase::SettingUp,
            battle: 0,
            data,
            fingerprint,
        })
    }

    /// Asks to join a game that was found. Its room is empty until the host lets one in.
    pub fn join(found: &Found, setup: SkirmishConfig, data: u64) -> Option<Self> {
        let address = found.address.ip().to_string();
        let link = TlsLink::connect(&address, found.notice.port, &found.notice.fingerprint)?;
        let mut wire = Wire::new(link);
        wire.send(&Message::Hello {
            version: VERSION,
            name: clean_name(&setup.commander),
            data,
        });
        Some(Session {
            room: Room {
                members: Vec::new(),
                setup,
                is_campaign: false,
                speed: 0,
            },
            me: 0,
            side: Side::Guest(wire),
            phase: Phase::SettingUp,
            battle: 0,
            data,
            fingerprint: found.notice.fingerprint,
        })
    }

    pub fn is_host(&self) -> bool {
        matches!(self.side, Side::Host(_))
    }

    /// Whether the host has let this copy in.
    pub fn is_in(&self) -> bool {
        self.me < self.room.members.len()
    }

    /// Whether the game has started, its battle loading or fought.
    pub fn has_started(&self) -> bool {
        !matches!(self.phase, Phase::SettingUp)
    }

    /// Whether the battle is fought, everyone having loaded it.
    pub fn is_playing(&self) -> bool {
        matches!(self.phase, Phase::Playing(_))
    }

    /// A few letters of the host's fingerprint: the same on every member's screen, unless
    /// somebody stands between them.
    pub fn code(&self) -> String {
        let hex = self.fingerprint.iter().take(4);
        hex.map(|byte| format!("{byte:02X}")).collect()
    }

    /// The host has changed how the game is set up.
    pub fn change(&mut self, setup: SkirmishConfig) {
        if self.is_host() && !self.has_started() {
            self.room.members[0].name = clean_name(&setup.commander);
            self.room.setup = setup;
            self.room.is_changed();
            self.tell_room();
        }
    }

    /// A guest wants their own side to be like this.
    pub fn wish(&mut self, wish: Wish) {
        if let Side::Guest(wire) = &mut self.side {
            wire.send(&Message::Wish(wish));
        }
    }

    pub fn accept(&mut self, accepted: bool) {
        if let Side::Guest(wire) = &mut self.side {
            wire.send(&Message::Accept(accepted));
        }
    }

    /// The host starts the game, if all are content. Whether it did.
    pub fn start(&mut self, seed: u32) -> bool {
        if self.has_started() || !self.room.is_ready() {
            return false;
        }
        let Side::Host(host) = &mut self.side else {
            return false;
        };
        // Nobody comes in any more.
        (host.listener, host.beacon) = (None, None);
        host.strangers.clear();
        host.tell(&Message::Start { seed });
        self.phase = Phase::Between;
        true
    }

    /// A battle is gone into, and waits for all to have loaded it.
    pub fn load_battle(&mut self) {
        self.battle += 1;
        self.phase = Phase::Loading { ready: false };
        if let Side::Host(host) = &mut self.side {
            host.gathered.clear();
            host.putting = DELAY;
        }
    }

    /// The battle has come to its end, the same for all, and more may follow.
    pub fn finish_battle(&mut self) {
        self.phase = Phase::Between;
    }

    /// Does something between a campaign's battles: what to do now, if this is the host's. A
    /// guest's comes back from the host, after what others did before it.
    pub fn step(&mut self, step: Step) -> Option<Step> {
        match &mut self.side {
            Side::Host(host) => {
                host.tell(&Message::Step(step));
                Some(step)
            }
            Side::Guest(wire) => {
                wire.send(&Message::Step(step));
                None
            }
        }
    }

    /// The battle is loaded here.
    pub fn loaded(&mut self) {
        if let Phase::Loading { ready } = &mut self.phase
            && !std::mem::replace(ready, true)
            && let Side::Guest(wire) = &mut self.side
        {
            wire.send(&Message::Ready(self.battle));
        }
    }

    /// The host is done with the battle, and only sees to the guests' from now on.
    pub fn retire(&mut self) {
        if let Side::Host(host) = &mut self.side {
            host.retired = true;
            host.gone.push(0);
        }
    }

    /// Whether anybody else is still in the game.
    pub fn has_company(&self) -> bool {
        match &self.side {
            Side::Host(host) => !host.guests.is_empty(),
            Side::Guest(_) => true,
        }
    }

    /// Orders something in the battle, to be carried out by all in a turn to come.
    pub fn order(&mut self, order: Order) {
        if let Phase::Playing(lockstep) = &mut self.phase {
            lockstep.given.push(order);
        }
    }

    /// What to carry out before the battle's next turn is run, or None if it must wait for the
    /// others. `sum` sums up the battle as it is, which all must have alike.
    pub fn next_turn(&mut self, sum: impl FnOnce() -> u64) -> Option<Turn> {
        let Phase::Playing(lockstep) = &mut self.phase else {
            return None;
        };
        let Some(turn) = lockstep.turns.remove(&lockstep.next) else {
            lockstep.waiting.get_or_insert_with(Instant::now);
            return None;
        };
        lockstep.waiting = None;
        let is_summed = lockstep.next.is_multiple_of(SUMMED_EVERY);
        let sum = if is_summed { sum() } else { 0 };
        let orders = std::mem::take(&mut lockstep.given);
        let given_for = lockstep.next + DELAY;
        lockstep.next += 1;
        match &mut self.side {
            Side::Host(host) => {
                let gathered = host.gathered.entry(given_for).or_default();
                gathered.insert(0, (orders, sum));
            }
            Side::Guest(wire) => wire.send(&Message::Orders {
                turn: given_for,
                orders,
                sum,
            }),
        }
        Some(turn)
    }

    /// How many turns could be run at once, more than one when this copy has fallen behind.
    pub fn turns_ready(&self) -> usize {
        match &self.phase {
            Phase::Playing(lockstep) => lockstep.turns.len(),
            _ => 0,
        }
    }

    /// Whether the others have been waited for so long that the player should be told.
    pub fn is_stalled(&self) -> bool {
        matches!(&self.phase, Phase::Playing(lockstep)
            if lockstep.waiting.is_some_and(|since| since.elapsed() >= STALL_SHOWN))
    }

    fn tell_room(&mut self) {
        if let Side::Host(host) = &mut self.side {
            for guest in &mut host.guests {
                guest.wire.send(&Message::Room {
                    room: self.room.clone(),
                    you: guest.member,
                });
            }
        }
    }

    /// Sees to the network. To be called every frame, for as long as the session is kept.
    pub fn service(&mut self) -> Vec<News> {
        match &mut self.side {
            Side::Host(_) => self.service_host(),
            Side::Guest(_) => self.service_guest(),
        }
    }

    fn service_host(&mut self) -> Vec<News> {
        let mut news = Vec::new();
        let Side::Host(host) = &mut self.side else {
            return news;
        };
        let room = &mut self.room;
        let was = room.clone();
        if let Some(listener) = &host.listener {
            while let Some(link) = listener.accept() {
                if host.strangers.len() < MOST_STRANGERS {
                    host.strangers.push(Wire::new(link));
                }
            }
            if let Some(beacon) = &host.beacon {
                beacon.service(&Notice {
                    version: VERSION,
                    name: room.members[0].name.clone(),
                    map: match crate::maps::list().get(room.setup.map) {
                        _ if room.is_campaign => {
                            format!("{} campaign", room.setup.faction.label())
                        }
                        map => map.map_or_else(String::new, |map| map.name.clone()),
                    },
                    players: room.members.len(),
                    most: room.most(),
                    port: listener.port,
                    fingerprint: listener.fingerprint,
                });
            }
        }
        for mut stranger in std::mem::take(&mut host.strangers) {
            let (messages, is_there) = stranger.service();
            let Some(first) = messages.into_iter().next() else {
                if is_there && stranger.since.elapsed() < STRANGE_FOR {
                    host.strangers.push(stranger);
                }
                continue;
            };
            let refused = match &first {
                Message::Hello { version, .. } if *version != VERSION => {
                    "The host has another version of the game"
                }
                Message::Hello { data, .. } if *data != self.data => {
                    "The host's game data is not the same as yours"
                }
                Message::Hello { .. } if room.members.len() >= room.most() => "The game is full",
                Message::Hello { name, .. } => {
                    room.let_in(clean_name(name));
                    host.guests.push(Guest {
                        wire: stranger,
                        member: room.members.len() - 1,
                        loaded: 0,
                    });
                    continue;
                }
                _ => continue,
            };
            stranger.send(&Message::Refused(refused.to_string()));
        }

        let setting_up = matches!(self.phase, Phase::SettingUp);
        let mut left = Vec::new();
        for guest in &mut host.guests {
            let member = guest.member;
            let (messages, mut is_there) = guest.wire.service();
            for message in messages {
                match message {
                    Message::Ping => {}
                    // What was said before the game started may come just after.
                    Message::Wish(_) | Message::Accept(_) if !setting_up => {}
                    Message::Wish(wish) => room.grant(member, &wish),
                    Message::Accept(accepted) => room.members[member].accepted = accepted,
                    Message::Ready(battle) => guest.loaded = battle,
                    // Of the battle before, done here already.
                    Message::Orders { .. } if guest.loaded != self.battle => {}
                    Message::Orders { turn, orders, sum }
                        if (host.putting..host.putting + FURTHEST).contains(&turn) =>
                    {
                        let gathered = host.gathered.entry(turn).or_default();
                        gathered.insert(member, (orders, sum));
                    }
                    Message::Step(step) if room.is_campaign && !setting_up => {
                        news.push(News::Step(step));
                    }
                    _ => is_there = false,
                }
            }
            if !is_there {
                left.push(member);
            }
        }
        // The last to have come first, so that the places of those before them stay.
        for &member in left.iter().rev() {
            host.guests.retain(|guest| guest.member != member);
            if setting_up {
                room.let_go(member);
                for guest in &mut host.guests {
                    guest.member -= usize::from(guest.member > member);
                }
            } else {
                host.gone.push(member);
            }
        }

        for step in &news {
            if let News::Step(step) = step {
                host.tell(&Message::Step(*step));
            }
        }
        // A campaign is for two: without the other there is no game together any more.
        if room.is_campaign && !setting_up && host.guests.is_empty() {
            news.push(News::Over(ALLY_GONE.to_string()));
            return news;
        }

        if matches!(self.phase, Phase::Loading { ready: true })
            && host.guests.iter().all(|guest| guest.loaded == self.battle)
        {
            host.tell(&Message::Go);
            self.phase = Phase::Playing(Lockstep::new());
        }
        if let Phase::Playing(lockstep) = &mut self.phase {
            while let Some((number, turn)) = host.put_together() {
                let Some(turn) = turn else {
                    host.tell(&Message::OutOfStep);
                    news.push(News::OutOfStep);
                    break;
                };
                host.tell(&Message::Turn(number, turn.clone()));
                if !host.retired {
                    lockstep.turns.insert(number, turn);
                }
            }
        }
        if *room != was {
            news.push(News::Room);
            self.tell_room();
        }
        news
    }

    fn service_guest(&mut self) -> Vec<News> {
        let mut news = Vec::new();
        let Side::Guest(wire) = &mut self.side else {
            return news;
        };
        let (messages, mut is_there) = wire.service();
        for message in messages {
            match (message, &mut self.phase) {
                (Message::Ping, _) => {}
                (Message::Refused(why), _) => {
                    news.push(News::Over(why));
                    return news;
                }
                (Message::Room { room, you }, Phase::SettingUp) if room.is_sound(you) => {
                    (self.room, self.me) = (room, you);
                    news.push(News::Room);
                }
                (Message::Start { seed }, Phase::SettingUp)
                    if self.me < self.room.members.len() =>
                {
                    self.phase = Phase::Between;
                    news.push(News::Started(seed));
                }
                (Message::Go, Phase::Loading { ready: true }) => {
                    self.phase = Phase::Playing(Lockstep::new());
                }
                (Message::Turn(number, turn), Phase::Playing(lockstep)) => {
                    lockstep.turns.insert(number, turn);
                }
                // Of the battle before, done here already.
                (Message::Turn(..), _) => {}
                (Message::OutOfStep, _) => news.push(News::OutOfStep),
                (Message::Step(step), _) if self.room.is_campaign => news.push(News::Step(step)),
                _ => is_there = false,
            }
        }
        if !is_there {
            let why = match self.is_in() {
                true if self.room.is_campaign && self.has_started() => ALLY_GONE,
                true => "The connection to the host has been lost",
                false => "Cannot connect to the host",
            };
            news.push(News::Over(why.to_string()));
        }
        news
    }
}

impl Host {
    fn tell(&mut self, message: &Message) {
        for guest in &mut self.guests {
            guest.wire.send(message);
        }
    }

    /// The next turn, once all who play have sent theirs; with None for it if their battles
    /// are not alike any more.
    fn put_together(&mut self) -> Option<(u32, Option<Turn>)> {
        let people = self.guests.iter().map(|guest| guest.member);
        let people: Vec<usize> = (!self.retired)
            .then_some(0)
            .into_iter()
            .chain(people)
            .collect();
        if people.is_empty() {
            return None;
        }
        let sent = self.gathered.get(&self.putting)?;
        if !people.iter().all(|member| sent.contains_key(member)) {
            return None;
        }
        let number = self.putting;
        self.putting += 1;
        let sent = self.gathered.remove(&number)?;
        let alike = {
            let mut sums = people.iter().map(|member| sent[member].1);
            let first = sums.next();
            sums.all(|sum| Some(sum) == first)
        };
        let turn = alike.then(|| Turn {
            orders: sent
                .into_iter()
                .filter(|(_, (orders, _))| !orders.is_empty())
                .map(|(member, (orders, _))| (member, orders))
                .collect(),
            gone: std::mem::take(&mut self.gone),
        });
        Some((number, turn))
    }
}

crate::save::saved! {
    struct Notice { version, name, map, players, most, port, fingerprint }
    struct Member { name, accepted }
    struct Room { members, setup, is_campaign, speed }
    struct Wish { faction, allies, color }
    struct Turn { orders, gone }
    enum Message {
        Hello { version, name, data },
        Refused(why),
        Wish(wish),
        Accept(accepted),
        Room { room, you },
        Start { seed },
        Ready(battle),
        Go,
        Orders { turn, orders, sum },
        Turn(number, turn),
        OutOfStep,
        Step(step),
        Ping,
    }
}
