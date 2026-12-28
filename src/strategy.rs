//! What an opponent does with the army it makes: it gathers what comes out at a rally point in
//! front of its base, holds it there until there are enough, then sends them all off together
//! against the nearest enemy base, fighting whatever they meet on the way and going first for
//! an enemy's factory and yard while it has both. Its aircraft gather apart and raid together.
//! Meanwhile whatever is still at home turns on enemies that come too close, some of its
//! vehicles hold the ways up onto its rock, its repair vehicles wait by its refineries and its
//! army, and an MCV to spare waits in its base. It starts from nothing but its MCV: it deploys
//! that where it stands and builds its base around it, one building at a time, paying for
//! each bit by bit as it goes up, its later towers at the edge of its rock. Its engineers
//! go for enemy buildings they can take, and now and then several of its APCs carry them
//! there together. GAME.EXE's own computer makes no engineers (`ai.ini` gives `Special`, its
//! engineers and the like, a share of 0); ours does, as asked.

use std::collections::BTreeSet;

use crate::battlefield::{CELL_SIDE, Ground, Terrain, grid_to_world, next_random, world_to_grid};
use crate::game::{Faction, OpponentKind};
use crate::units::{self, BuildTerms, Facing, Plot, Relations, Role, Unit, UnitKind};
use crate::weapons::WeaponKind;

/// How many empty APCs at home an engineers' raid takes at the least, and the chance each
/// second that one sets off once there are those and engineers enough to fill them.
const ENGINEER_RAID_APCS: usize = 2;
const ENGINEER_RAID_CHANCE: f32 = 0.02;
/// How near the building it is after an APC on an engineers' raid lets them out.
const ENGINEER_RAID_DROP: f32 = 271.5;

/// Seconds between one look at the battle and the next.
const THINK_SECONDS: f32 = 1.0;
/// How far ahead of its base, towards the nearest enemy base, an opponent gathers its army.
const RALLY_AHEAD: f32 = 135.8;
/// How near the rally point a unit has to be to count as gathered.
const RALLY_REACH: f32 = 271.5;
/// How near its base an enemy has to come for what is at home to go after it.
const GUARD_REACH: f32 = 633.6;
/// How many vehicles an opponent posts at the top of each way up onto its rock, and how near
/// that a vehicle has to be headed to count as there.
const HOLD_EACH: usize = 2;
const HOLD_REACH: f32 = 135.8;
/// The largest army an opponent waits for before setting off.
const WAVE_AT_MOST: usize = 30;
/// How many aircraft an opponent gathers, apart from its army on the ground, before they set
/// off together on a raid.
const RAID_SIZE: usize = 4;
/// What an opponent builds from its MCV, in order. It always builds the first of these it has
/// fewer of than the list holds up to there, so it also builds again what it loses.
fn build_order(house: Faction) -> [Role; 12] {
    let [lesser, greater] = Role::towers_of(house);
    [
        Role::Barracks,
        Role::Refinery,
        Role::Factory,
        lesser,
        greater,
        Role::Hanger,
        Role::Helipad,
        lesser,
        greater,
        Role::Refinery,
        Role::Factory,
        Role::Barracks,
    ]
}
/// What an opponent upgrades, in this order.
const UPGRADE_ORDER: [Role; 5] = [
    Role::Mcv,
    Role::Barracks,
    Role::Factory,
    Role::Hanger,
    Role::Refinery,
];
/// How many fighters an opponent has before it spends on upgrades other than its yard's.
const FIGHTERS_BEFORE_UPGRADES: usize = 4;
/// How far from its MCV an opponent looks for room for a building, ring by ring, and how many
/// places it tries on the first ring: as many again on each ring further out.
const BUILD_RINGS: [f32; 8] = [153.9, 262.5, 371.1, 479.7, 588.3, 696.9, 805.5, 914.1];
const BUILD_TRIES: usize = 12;
/// How many empty squares an opponent leaves between its buildings, for its harvesters and
/// the rest of its army to drive through.
const LANE: i32 = 3;
/// How few squares from the rock's end a tower stands to count as at the edge of its upland.
const EDGE: i32 = 2;
/// The chance, each look at the battle, that a Kobra with an enemy in its deployed reach
/// deploys, and that a deployed one with nobody left in reach packs up.
const OR_KOBRA_DEPLOY_CHANCE: f32 = 0.2;
const OR_KOBRA_PACK_UP_CHANCE: f32 = 0.25;

/// How many an opponent of a kind first gathers before attacking, how many more each attack
/// after that waits for, and the seconds before it may first set off: an attacker sets off
/// early and often; a defensive one keeps a big army home first.
fn waves(kind: OpponentKind) -> (usize, usize, f32) {
    match kind {
        OpponentKind::Attacker => (5, 2, 45.0),
        OpponentKind::Competent => (8, 2, 90.0),
        OpponentKind::Defensive => (14, 3, 150.0),
    }
}

/// One opponent's plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Strategy {
    owner: usize,
    /// How many have to be gathered before the next attack sets off.
    pub wave_size: usize,
    /// How many more the attack after that waits for.
    growth: usize,
    /// Ids of those sent to attack: they never come back.
    pub attackers: Vec<u32>,
    /// Seconds until it looks at the battle again.
    think_in: f32,
    /// Seconds of battle before its first attack may set off, however many have gathered.
    first_attack_in: f32,
    /// What its MCV is building and the seconds left, if anything.
    pub building: Option<(Role, f32)>,
    /// What its chances are drawn from.
    random: u32,
    /// How long it takes to make things and what it pays, for the battle's difficulty.
    pub terms: BuildTerms,
    /// The tech level it is at, which what it builds and upgrades waits for, as each side's
    /// does in GAME.EXE.
    pub tech: u32,
    /// Ids of its APCs on an engineers' raid: filling up, or carrying them to an enemy's
    /// building to take over.
    pub raids: Vec<u32>,
}

impl Strategy {
    pub fn new(owner: usize, kind: OpponentKind) -> Self {
        let (wave_size, growth, first_attack_in) = waves(kind);
        Strategy {
            owner,
            wave_size,
            growth,
            attackers: Vec::new(),
            think_in: THINK_SECONDS,
            first_attack_in,
            building: None,
            random: owner as u32 * 2 + 1,
            terms: BuildTerms::NORMAL,
            tech: u32::MAX,
            raids: Vec::new(),
        }
    }

    /// Plays as an opponent of this kind from now on, as a script's SetAiSideBehaviour has
    /// GAME.EXE's computer take on another personality (0x431f70): its next attacks wait for
    /// as many as that kind's do, and its first, if it has not set off yet, comes no later.
    pub fn take_on(&mut self, kind: OpponentKind) {
        let (wave_size, growth, first_attack_in) = waves(kind);
        self.wave_size = wave_size;
        self.growth = growth;
        self.first_attack_in = self.first_attack_in.min(first_attack_in);
    }

    /// Calls back all it sent to attack, as GAME.EXE's retreat tactic moves a side's army to
    /// its retreat point (0x44fbd0): they gather in front of its base again with the rest.
    pub fn fall_back(&mut self) {
        self.attackers.clear();
    }

    /// Deploys its MCV where it has stopped, and works on its base from there, paying for it
    /// out of `money` as it goes: once a building is done and there is room for it near the
    /// MCV, it is returned, with this id, to go up.
    pub fn grow(
        &mut self,
        units: &mut [Unit],
        terrain: &Terrain,
        money: &mut i32,
        dt: f32,
        id: u32,
    ) -> Option<Unit> {
        let owner = self.owner;
        let mcv = deployed_mcv(units, terrain, owner)?;
        self.upgrade(units, *money);
        let (role, left) = match self.building {
            Some(building) => building,
            None => {
                let role = self.next_building(units)?;
                (role, role.build_seconds(units[mcv].house))
            }
        };
        let dt = dt * units::work_pace(units, owner, role, units[mcv].house);
        let left = units::work_and_pay((role, units[mcv].house), left, dt, money, self.terms);
        self.building = Some((role, left));
        if left > 0.0 {
            return None;
        }
        // Done: it waits for room, if there is none just now.
        let maker = units[mcv];
        let at = spot_for(units, terrain, owner, role, maker.house, (maker.x, maker.z))?;
        self.building = None;
        let mut building = units::new_building(terrain, at, role, (owner, maker.color), id);
        building.join_house(maker.house);
        building.start_construction();
        Some(building)
    }

    /// Starts upgrading one of its buildings, one at a time, once it has the money for that,
    /// for what its base needs next, and as much again to go on making its army.
    fn upgrade(&self, units: &mut [Unit], money: i32) {
        let owner = self.owner;
        if units
            .iter()
            .any(|u| u.owner == owner && u.upgrading.is_some())
        {
            return;
        }
        let fighters = units
            .iter()
            .filter(|u| u.alive && u.owner == owner && !u.kind.is_building() && u.weapon.is_armed())
            .count();
        // Its yard at once, for the towers that need it; the rest once it has a few fighters.
        let role = UPGRADE_ORDER.into_iter().find(|&role| {
            (role == Role::Mcv || fighters >= FIGHTERS_BEFORE_UPGRADES)
                && units.iter().any(|u| {
                    u.owner == owner
                        && u.role == role
                        && u.can_be_upgraded()
                        && role.upgrade_tech_level(u.house) <= self.tech
                })
        });
        // Twice its cost: the other half is left for its army meanwhile.
        if let Some(role) = role
            && money >= 2 * role.upgrade_cost().unwrap_or(0) + self.saving_for(units)
        {
            units::start_upgrade(units, owner, role);
        }
    }

    /// What its base still needs paid: the rest of the building on its way, or all of the
    /// next one it will build. It keeps that much back from its army.
    pub fn saving_for(&self, units: &[Unit]) -> i32 {
        // Its house is its units'.
        let Some(house) = units
            .iter()
            .find(|u| u.owner == self.owner)
            .map(|u| u.house)
        else {
            return 0;
        };
        match self.building {
            Some((role, left)) => {
                self.terms.cost_of(role, house) - units::paid_for(role, house, left, self.terms)
            }
            None => self
                .next_building(units)
                .map_or(0, |role| self.terms.cost_of(role, house)),
        }
    }

    /// The first building of the build order it has fewer of than the order asks for so far.
    fn next_building(&self, units: &[Unit]) -> Option<Role> {
        let has = |role: Role| {
            units
                .iter()
                .filter(|u| u.alive && u.owner == self.owner && u.role == role)
                .count()
        };
        let house = units
            .iter()
            .find(|u| u.alive && u.owner == self.owner && u.role == Role::Mcv)?
            .house;
        let order = build_order(house);
        let makes = |role: Role| {
            units
                .iter()
                .any(|u| u.owner == self.owner && u.can_make(role))
        };
        let next = order.iter().copied().enumerate().find_map(|(i, role)| {
            let wanted = order[..=i].iter().filter(|&&r| r == role).count();
            let can = makes(role)
                && role.tech_level(house) <= self.tech
                && role.needs().is_none_or(|needed| has(needed) > 0);
            (can && has(role) < wanted).then_some(role)
        });
        // Power first: a windtrap before anything, and another whenever what comes next
        // would use more than there is, counting what is still going up.
        let (made, used) = units
            .iter()
            .filter(|u| u.alive && u.owner == self.owner)
            .fold((0, 0), |(made, used), u| {
                (made + u.role.power_made(), used + u.power_used())
            });
        let short = next.is_none_or(|role| used + role.power_used() > made);
        let all_built = next.is_none() && used <= made && has(Role::Windtrap) > 0;
        if short && !all_built {
            Some(Role::Windtrap)
        } else {
            next
        }
    }

    /// Where its buildings stand, on average, if it has any.
    fn base(&self, units: &[Unit]) -> Option<(f32, f32)> {
        middle(
            units
                .iter()
                .filter(|u| u.alive && u.owner == self.owner && u.kind.is_building()),
        )
    }

    /// The enemy building nearest to a place, for this owner.
    fn nearest_enemy_building(
        &self,
        units: &[Unit],
        teams: &Relations,
        (x, z): (f32, f32),
    ) -> Option<usize> {
        nearest(units, (x, z), |u| {
            u.kind.is_building()
                && u.role.counts_for_losing()
                && units::are_enemies(teams, self.owner, u.owner)
                && !u.hidden_from(self.owner, teams)
        })
    }

    /// Where it gathers its army: a little out from its base towards the nearest enemy base.
    pub fn rally(&self, units: &[Unit], teams: &Relations) -> Option<(f32, f32)> {
        let base = self.base(units)?;
        let Some(enemy) = self.nearest_enemy_building(units, teams, base) else {
            return Some(base);
        };
        let (dx, dz) = (units[enemy].x - base.0, units[enemy].z - base.1);
        let away = dx.hypot(dz).max(0.04525);
        let ahead = RALLY_AHEAD.min(away / 2.0);
        Some((base.0 + dx / away * ahead, base.1 + dz / away * ahead))
    }

    /// Gives its army its orders, once a second: all of its armed units but those `held` to
    /// other orders, a script's.
    pub fn think(
        &mut self,
        units: &mut Vec<Unit>,
        terrain: &Terrain,
        teams: &Relations,
        held: &[u32],
        dt: f32,
    ) {
        self.think_in -= dt;
        self.first_attack_in -= dt;
        if self.think_in > 0.0 {
            return;
        }
        self.think_in += THINK_SECONDS;
        self.attackers
            .retain(|&id| units.iter().any(|u| u.alive && u.id == id));
        let (Some(base), Some(rally)) = (self.base(units), self.rally(units, teams)) else {
            return;
        };
        self.work_or_kobras(units, teams);
        self.post_repairers(units, terrain, held, rally);
        self.keep_spares_home(units, terrain, held, base);
        let owner = self.owner;
        // What is deployed stays where it is, out of the army's orders until it packs up.
        let soldier = |u: &Unit| {
            u.alive
                && u.owner == owner
                && !held.contains(&u.id)
                && !u.deployed
                && !u.kind.is_building()
                && u.weapon.is_armed()
                && u.has_rockets()
        };
        self.go_on_raids(units, terrain, teams);
        let mut home: Vec<usize> = (0..units.len())
            .filter(|&i| {
                soldier(&units[i])
                    && !self.attackers.contains(&units[i].id)
                    && !self.raids.contains(&units[i].id)
                    && units[i].boarding().is_none()
            })
            .collect();
        if self.first_attack_in <= 0.0 {
            self.start_raid(units, &home);
        }

        // Those at home go after enemies that come too near, unless they are too fast to catch.
        for &i in &home {
            if units[i].target.is_some() {
                continue;
            }
            let shooter = units[i];
            let intruder = nearest(units, (shooter.x, shooter.z), |u| {
                !u.kind.is_building()
                    && shooter.can_attack(u, teams)
                    && shooter.can_catch(u)
                    && (u.x - base.0).hypot(u.z - base.1) <= GUARD_REACH
            });
            if let Some(intruder) = intruder {
                let id = units[intruder].id;
                units[i].go_after(id);
            }
        }

        // Some of its vehicles hold the ways up onto its rock; the rest gather at the rally point.
        let holding = self.hold_ways_up(units, terrain, &home, base, rally);
        home.retain(|i| !holding.contains(i));
        for &i in &home {
            let unit = &units[i];
            let off = (unit.destination.0 - rally.0).hypot(unit.destination.1 - rally.1);
            if unit.target.is_none() && off > RALLY_REACH {
                units::send_to_spot(units, i, rally, terrain);
            }
        }

        // Once enough have gathered, they set off together: those on the ground as a wave,
        // and its aircraft, counted apart, as a raid.
        home.retain(|&i| {
            let unit = &units[i];
            unit.target.is_none()
                && !unit.is_moving()
                && (unit.x - rally.0).hypot(unit.z - rally.1) <= RALLY_REACH * 1.5
        });
        let (air, ground): (Vec<usize>, Vec<usize>) =
            home.into_iter().partition(|&i| units[i].kind.flies());
        if self.first_attack_in <= 0.0 {
            if ground.len() >= self.wave_size {
                self.attackers.extend(ground.iter().map(|&i| units[i].id));
                self.wave_size = (self.wave_size + self.growth).min(WAVE_AT_MOST);
            }
            if air.len() >= RAID_SIZE {
                self.attackers.extend(air.iter().map(|&i| units[i].id));
            }
        }

        for i in 0..units.len() {
            if self.attackers.contains(&units[i].id) && soldier(&units[i]) {
                self.press_on(units, i, terrain, teams);
            }
        }
    }

    /// Now and then, with empty APCs and engineers enough to fill them all waiting at home,
    /// puts the engineers aboard for a raid.
    fn start_raid(&mut self, units: &mut [Unit], home: &[usize]) {
        let apcs: Vec<u32> = home
            .iter()
            .map(|&i| units[i])
            .filter(|u| u.role.carries_infantry() && u.passengers.iter().all(Option::is_none))
            .map(|u| u.id)
            .collect();
        let engineers: Vec<u32> = home
            .iter()
            .map(|&i| units[i])
            .filter(|u| u.role == Role::Engineer && u.target.is_none())
            .map(|u| u.id)
            .collect();
        if apcs.len() < ENGINEER_RAID_APCS
            || engineers.len() < apcs.len()
            || next_random(&mut self.random) >= ENGINEER_RAID_CHANCE
        {
            return;
        }
        for (n, &engineer) in engineers
            .iter()
            .enumerate()
            .take(apcs.len() * units::APC_ROOM)
        {
            units::put_aboard(units, engineer, apcs[n % apcs.len()]);
        }
        self.raids.extend(apcs);
    }

    /// Takes its APCs on an engineers' raid on their way: once all bound for one are aboard,
    /// to the nearest enemy building an engineer can take, where it lets them out to take it
    /// and joins the attack itself; and one that has nobody aboard or coming, straight there.
    fn go_on_raids(&mut self, units: &mut Vec<Unit>, terrain: &Terrain, teams: &Relations) {
        let raids = std::mem::take(&mut self.raids);
        for id in raids {
            let Some(apc) = units.iter().position(|u| u.alive && u.id == id) else {
                continue;
            };
            if units.iter().any(|u| u.alive && u.boarding() == Some(id)) {
                // Waiting for them to get in.
                units[apc].destination = (units[apc].x, units[apc].z);
                self.raids.push(id);
                continue;
            }
            let aboard: Vec<u32> = units[apc]
                .passengers
                .iter()
                .flatten()
                .map(|p| p.id)
                .collect();
            let carrier = units[apc];
            let mut engineer = carrier;
            engineer.role = Role::Engineer;
            let quarry = nearest(units, (carrier.x, carrier.z), |u| {
                engineer.can_capture(u, teams) && !u.hidden_from(self.owner, teams)
            });
            let Some(quarry) = quarry.filter(|_| !aboard.is_empty()) else {
                units::unload(units, terrain, apc);
                self.attackers.push(id);
                self.attackers.extend(aboard);
                continue;
            };
            let at = (units[quarry].x, units[quarry].z);
            if (at.0 - carrier.x).hypot(at.1 - carrier.z) > ENGINEER_RAID_DROP {
                if !carrier.is_moving() {
                    units::send_to_spot(units, apc, at, terrain);
                }
                self.raids.push(id);
                continue;
            }
            units::unload(units, terrain, apc);
            let building = units[quarry].id;
            for unit in units.iter_mut().filter(|u| aboard.contains(&u.id)) {
                unit.go_after(building);
            }
            self.attackers.push(id);
            self.attackers.extend(aboard);
        }
    }

    /// Keeps its repair vehicles at their posts, those with nothing to mend: one by each of its
    /// refineries, for the harvesters, and one by its army at home, in turn. From there they
    /// see to whoever near them is hurt.
    fn post_repairers(
        &self,
        units: &mut [Unit],
        terrain: &Terrain,
        held: &[u32],
        guards: (f32, f32),
    ) {
        let owner = self.owner;
        let posts: Vec<(f32, f32)> = units
            .iter()
            .filter(|u| u.alive && u.owner == owner && u.role == Role::Refinery)
            .map(|u| (u.x, u.z))
            .chain([guards])
            .collect();
        let repairers: Vec<usize> = (0..units.len())
            .filter(|&i| {
                let u = &units[i];
                u.alive
                    && u.owner == owner
                    && u.weapon == WeaponKind::Repair
                    && !held.contains(&u.id)
            })
            .collect();
        for (&i, &post) in repairers.iter().zip(posts.iter().cycle()) {
            let unit = &units[i];
            let off = (unit.destination.0 - post.0).hypot(unit.destination.1 - post.1);
            if unit.target.is_none() && off > RALLY_REACH {
                units::send_to_spot(units, i, post, terrain);
            }
        }
    }

    /// Posts up to half of its vehicles at home at the tops of the ways up onto the rock its
    /// base stands on, a few at each, those nearest the rally point first: where the enemy
    /// comes from. Returns those posted.
    fn hold_ways_up(
        &self,
        units: &mut [Unit],
        terrain: &Terrain,
        home: &[usize],
        base: (f32, f32),
        rally: (f32, f32),
    ) -> Vec<usize> {
        let mut free: Vec<usize> = home
            .iter()
            .copied()
            .filter(|&i| units[i].kind == UnitKind::Vehicle)
            .collect();
        let most = free.len() / 2;
        let mut ways = ways_up(units, self.owner, terrain, base);
        let off = |(x, z): (f32, f32), at: (f32, f32)| (x - at.0).hypot(z - at.1);
        ways.sort_by(|&a, &b| off(a, rally).total_cmp(&off(b, rally)));
        let mut holding = Vec::new();
        for way in ways {
            for _ in 0..HOLD_EACH {
                if holding.len() >= most {
                    return holding;
                }
                let Some(n) = (0..free.len()).min_by(|&a, &b| {
                    let away = |i: usize| off((units[i].x, units[i].z), way);
                    away(free[a]).total_cmp(&away(free[b]))
                }) else {
                    return holding;
                };
                let i = free.swap_remove(n);
                holding.push(i);
                if units[i].target.is_none() && off(units[i].destination, way) > HOLD_REACH {
                    units::send_to_spot(units, i, way, terrain);
                }
            }
        }
        holding
    }

    /// Keeps the MCVs it has to spare, while its yard stands, in the middle of its base rather
    /// than out with its army.
    fn keep_spares_home(
        &self,
        units: &mut [Unit],
        terrain: &Terrain,
        held: &[u32],
        base: (f32, f32),
    ) {
        let owner = self.owner;
        let mcv = |u: &Unit| u.alive && u.owner == owner && u.role == Role::Mcv;
        if !units.iter().any(|u| mcv(u) && u.deployed) {
            return;
        }
        for i in 0..units.len() {
            let unit = &units[i];
            let off = (unit.destination.0 - base.0).hypot(unit.destination.1 - base.1);
            if mcv(unit) && !unit.deployed && !held.contains(&unit.id) && off > RALLY_REACH {
                units::send_to_spot(units, i, base, terrain);
            }
        }
    }

    /// Now and then deploys a Kobra that has an enemy in its deployed reach, and packs up
    /// one that has nobody left in it, so that it can move on.
    fn work_or_kobras(&mut self, units: &mut [Unit], teams: &Relations) {
        for i in 0..units.len() {
            let unit = units[i];
            if !unit.alive || unit.owner != self.owner || unit.role != Role::OrKobra {
                continue;
            }
            let mut set_up = unit;
            set_up.weapon = WeaponKind::Siege;
            let in_reach = units.iter().any(|u| {
                set_up.can_attack(u, teams)
                    && (u.x - unit.x).hypot(u.z - unit.z) <= WeaponKind::Siege.range()
            });
            let chance = match (unit.deployed, in_reach) {
                (false, true) => OR_KOBRA_DEPLOY_CHANCE,
                (true, false) => OR_KOBRA_PACK_UP_CHANCE,
                _ => continue,
            };
            if next_random(&mut self.random) < chance {
                units::switch_deployed(&mut units[i]);
            }
        }
    }

    /// Keeps an attacker going: it fights the nearest enemy it can see and catch, and otherwise
    /// heads for the nearest enemy building; first, though, for an enemy's factory or yard
    /// while it has both, which together would build all the rest again.
    fn press_on(&self, units: &mut [Unit], i: usize, terrain: &Terrain, teams: &Relations) {
        let unit = units[i];
        let current = match unit.target {
            Some(units::Target::Unit(id)) => units.iter().find(|u| u.alive && u.id == id).copied(),
            _ => None,
        };
        // An engineer goes to take over the nearest building it can, fighting nobody.
        if unit.role == Role::Engineer {
            if current.is_some_and(|u| unit.can_capture(&u, teams)) {
                return;
            }
            let quarry = nearest(units, (unit.x, unit.z), |u| {
                unit.can_capture(u, teams) && !u.hidden_from(self.owner, teams)
            });
            if let Some(quarry) = quarry {
                let id = units[quarry].id;
                units[i].go_after(id);
                return;
            }
        }
        if current.is_some_and(|u| !u.kind.is_building()) {
            return;
        }
        let in_sight = nearest(units, (unit.x, unit.z), |u| {
            !u.kind.is_building()
                && unit.can_attack(u, teams)
                && unit.can_catch(u)
                && (u.x - unit.x).hypot(u.z - unit.z) <= unit.sight()
        });
        if let Some(enemy) = in_sight {
            let id = units[enemy].id;
            units[i].go_after(id);
            return;
        }
        let pair =
            |u: &Unit| matches!(u.role, Role::Factory | Role::Mcv) && rebuilds(units, u.owner);
        let first = nearest(units, (unit.x, unit.z), |u| {
            pair(u) && unit.can_attack(u, teams)
        });
        if current.is_some_and(|u| first.is_none() || pair(&u)) {
            return;
        }
        let building = first.or_else(|| {
            nearest(units, (unit.x, unit.z), |u| {
                u.kind.is_building() && u.role.counts_for_losing() && unit.can_attack(u, teams)
            })
        });
        if let Some(building) = building {
            let id = units[building].id;
            units[i].go_after(id);
        } else if !unit.is_moving()
            && let Some(building) = self.nearest_enemy_building(units, teams, (unit.x, unit.z))
        {
            // What cannot harm buildings, such as an air drone, still goes along.
            let at = (units[building].x, units[building].z);
            units::send_to_spot(units, i, at, terrain);
        }
    }
}

/// Where a building of an owner's goes up, around its yard at this point: the nearest place
/// with room for it; but once it has its first pair of towers by the yard, the rest at the
/// edge of the rock its base stands on, if there is room there, to hold the ways up. They
/// come after the hangar and the helipad in its order, so as not to take their room.
pub(crate) fn spot_for(
    units: &[Unit],
    terrain: &Terrain,
    owner: usize,
    role: Role,
    house: Faction,
    at: (f32, f32),
) -> Option<(f32, f32)> {
    let towers = Role::towers_of(house);
    let standing = units
        .iter()
        .filter(|u| u.alive && u.owner == owner && towers.contains(&u.role))
        .count();
    let to_edge = towers.contains(&role) && standing >= towers.len();
    let open = |plot| units::leaves_lanes(units, plot, LANE);
    to_edge
        .then(|| {
            room_near(units, terrain, role, house, at, |plot| {
                open(plot) && at_edge(terrain, plot)
            })
        })
        .flatten()
        .or_else(|| room_near(units, terrain, role, house, at, open))
        .or_else(|| last_room_near(units, terrain, role, house, at))
}

/// An owner's construction yard, once its MCV has deployed. Until then, it has the MCV
/// deploy where it stands, or drive off the sand first onto higher ground.
pub(crate) fn deployed_mcv(units: &mut [Unit], terrain: &Terrain, owner: usize) -> Option<usize> {
    let mcv = units
        .iter()
        .position(|u| u.alive && u.owner == owner && u.role == Role::Mcv)?;
    if units[mcv].deployed {
        return Some(mcv);
    }
    if units[mcv].is_moving() {
        return None;
    }
    if units::can_deploy_here(&units[mcv], terrain) {
        units::start_deploying(&mut units[mcv]);
    } else if let Some(spot) = units::deploy_spot_near(
        units,
        terrain,
        units[mcv].house,
        (units[mcv].x, units[mcv].z),
    ) {
        units[mcv].destination = spot;
    }
    None
}

/// The tops of the ways up onto the rock an owner's base stands on, near enough to hold: the
/// rock its buildings stand on that can be driven over, out to where it guards, and one place
/// for each stretch of its edge where it can be driven down onto lower ground.
fn ways_up(units: &[Unit], owner: usize, terrain: &Terrain, base: (f32, f32)) -> Vec<(f32, f32)> {
    let middle = |(u, v): (i32, i32)| grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
    let high = |cell: (i32, i32)| {
        let (x, z) = middle(cell);
        matches!(terrain.ground_at(x, z), Ground::Rock | Ground::NbRock)
            && (x - base.0).hypot(z - base.1) <= GUARD_REACH
    };
    let lower = |cell: (i32, i32)| {
        let (x, z) = middle(cell);
        terrain.can_walk(x, z) && !matches!(terrain.ground_at(x, z), Ground::Rock | Ground::NbRock)
    };
    let side_by_side = |(u, v): (i32, i32)| [(u + 1, v), (u - 1, v), (u, v + 1), (u, v - 1)];
    let mut upland = BTreeSet::new();
    let mut todo: Vec<(i32, i32)> = units
        .iter()
        .filter(|u| u.alive && u.owner == owner && u.kind.is_building())
        .map(|u| {
            let (gu, gv) = world_to_grid(u.x, u.z);
            (gu.floor() as i32, gv.floor() as i32)
        })
        .filter(|&cell| high(cell))
        .collect();
    while let Some(cell) = todo.pop() {
        if upland.insert(cell) {
            todo.extend(side_by_side(cell).into_iter().filter(|&n| high(n)));
        }
    }
    let mut edge: BTreeSet<(i32, i32)> = upland
        .into_iter()
        .filter(|&cell| side_by_side(cell).into_iter().any(lower))
        .collect();
    // Each stretch of edge, held at its square nearest its middle.
    let mut ways = Vec::new();
    while let Some(first) = edge.pop_first() {
        let mut stretch = vec![first];
        let mut todo = vec![first];
        while let Some((u, v)) = todo.pop() {
            for n in (-1..=1).flat_map(|du| (-1..=1).map(move |dv| (u + du, v + dv))) {
                if edge.remove(&n) {
                    stretch.push(n);
                    todo.push(n);
                }
            }
        }
        let count = stretch.len() as f32;
        let (su, sv) = stretch.iter().fold((0.0, 0.0), |(su, sv), &(u, v)| {
            (su + u as f32, sv + v as f32)
        });
        let (mu, mv) = (su / count, sv / count);
        let held = stretch.into_iter().min_by(|&(au, av), &(bu, bv)| {
            let off = |u: i32, v: i32| (u as f32 - mu).hypot(v as f32 - mv);
            off(au, av).total_cmp(&off(bu, bv))
        });
        ways.extend(held.map(middle));
    }
    ways
}

/// Whether the rock ends, at a cliff or down onto sand, a few squares from a plot.
fn at_edge(terrain: &Terrain, plot: Plot) -> bool {
    let around = Plot {
        u: plot.u - EDGE,
        v: plot.v - EDGE,
        cols: plot.cols + 2 * EDGE,
        rows: plot.rows + 2 * EDGE,
    };
    around.cells().any(|(u, v)| {
        let (x, z) = grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
        terrain.on_map(x, z) && !(terrain.is_rock(x, z) && terrain.can_walk(x, z))
    })
}

/// Whether an owner has both a factory and a yard or MCV, to build all it loses again.
fn rebuilds(units: &[Unit], owner: usize) -> bool {
    let has = |role: Role| {
        units
            .iter()
            .any(|u| u.alive && u.owner == owner && u.role == role)
    };
    has(Role::Factory) && has(Role::Mcv)
}

/// The nearest place around a point with room for a building, ring by ring, among those
/// that also fit.
fn room_near(
    units: &[Unit],
    terrain: &Terrain,
    role: Role,
    house: Faction,
    (x, z): (f32, f32),
    fit: impl Fn(Plot) -> bool,
) -> Option<(f32, f32)> {
    BUILD_RINGS.iter().enumerate().find_map(|(ring, &reach)| {
        // The wider the ring, the more places on it: as far apart on each.
        let tries = BUILD_TRIES * (ring + 1);
        (0..tries).find_map(|n| {
            // Each ring starts a little further round, so that rings do not line up.
            let angle = (n as f32 + ring as f32 * 0.5) / tries as f32 * std::f32::consts::TAU;
            let plot = role.plot_at(house, (x + reach * angle.cos(), z + reach * angle.sin()));
            let fits =
                units::can_place_building(units, terrain, role, house, plot, Facing::default())
                    && fit(plot);
            fits.then(|| plot.center())
        })
    })
}

/// The middle of the plot nearest a point that a building fits on, any within its widest ring,
/// for when there is no room with lanes round it: it makes do with the least lane that can be
/// driven through.
fn last_room_near(
    units: &[Unit],
    terrain: &Terrain,
    role: Role,
    house: Faction,
    (x, z): (f32, f32),
) -> Option<(f32, f32)> {
    let farthest = (BUILD_RINGS[BUILD_RINGS.len() - 1] / CELL_SIDE) as i32;
    let first = role.plot_at(house, (x, z));
    (1..=farthest).find_map(|ring| {
        (-ring..=ring)
            .flat_map(|du| (-ring..=ring).map(move |dv| (du, dv)))
            .filter(|&(du, dv)| du.abs() == ring || dv.abs() == ring)
            .map(|(du, dv)| Plot {
                u: first.u + du,
                v: first.v + dv,
                ..first
            })
            .find(|&plot| {
                units::leaves_lanes(units, plot, 1)
                    && units::can_place_building(
                        units,
                        terrain,
                        role,
                        house,
                        plot,
                        Facing::default(),
                    )
            })
            .map(|plot| plot.center())
    })
}

/// The middle of some units, if there are any.
fn middle<'a>(units: impl Iterator<Item = &'a Unit>) -> Option<(f32, f32)> {
    let (count, x, z) = units.fold((0, 0.0, 0.0), |(n, x, z), u| (n + 1, x + u.x, z + u.z));
    (count > 0).then(|| (x / count as f32, z / count as f32))
}

/// The living unit nearest to a place among those that fit.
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
    struct Strategy { owner, wave_size, growth, attackers, think_in, first_attack_in, building, random, terms, tech, raids }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEAMS: [usize; 2] = [0, 1];

    /// An opponent's base and Kobra in the open, and an enemy this far from the tank.
    fn or_kobra_at(enemy_away: f32) -> [Unit; 3] {
        let mut base = Unit::for_test(1358.0, 2715.0, UnitKind::Building);
        base.id = 1;
        base.owner = 1;
        let mut tank = Unit::for_test(1358.0, 2715.0, UnitKind::Vehicle);
        tank.id = 2;
        tank.owner = 1;
        tank.role = Role::OrKobra;
        tank.weapon = WeaponKind::Cannon;
        let mut enemy = Unit::for_test(1358.0 + enemy_away, 2715.0, UnitKind::Infantry);
        enemy.id = 3;
        [base, tank, enemy]
    }

    fn think_for(strategy: &mut Strategy, units: &mut Vec<Unit>, seconds: usize) {
        let terrain = crate::battlefield::terrain(0);
        for _ in 0..seconds {
            strategy.think(
                units,
                terrain,
                &Relations::of_teams(&TEAMS),
                &[],
                THINK_SECONDS,
            );
        }
    }

    #[test]
    fn a_kobra_deploys_sometimes_with_an_enemy_in_reach_and_packs_up_when_there_is_none() {
        let mut units = or_kobra_at(WeaponKind::Siege.range() - 45.25).to_vec();
        let mut strategy = Strategy::new(1, OpponentKind::Competent);
        think_for(&mut strategy, &mut units, 60);
        assert!(units[1].deployed, "it sets up");
        assert_eq!(units[1].weapon, WeaponKind::Siege);
        units[2].alive = false;
        think_for(&mut strategy, &mut units, 60);
        assert!(!units[1].deployed, "and moves on");
    }

    #[test]
    fn those_at_home_go_after_an_intruder_they_can_catch_and_let_a_faster_one_go() {
        for (intruder, chased) in [(Role::HkDevastator, true), (Role::AtTrike, false)] {
            let mut units = or_kobra_at(452.5).to_vec();
            units[1].role = Role::AtMongoose;
            units[2].kind = UnitKind::Vehicle;
            units[2].role = intruder;
            let mut strategy = Strategy::new(1, OpponentKind::Competent);
            think_for(&mut strategy, &mut units, 1);
            assert_eq!(
                units[1].target,
                chased.then_some(units::Target::Unit(3)),
                "{intruder:?}"
            );
        }
    }

    #[test]
    fn what_a_script_holds_to_its_orders_is_neither_rallied_nor_sent_after_intruders() {
        let mut units = or_kobra_at(452.5).to_vec();
        units[1].role = Role::AtMongoose;
        units[1].x += 2000.0;
        units[2].x += 2000.0;
        let (sent, at) = (units[1].destination, (units[1].x, units[1].z));
        let mut strategy = Strategy::new(1, OpponentKind::Competent);
        let terrain = crate::battlefield::terrain(0);
        for _ in 0..5 {
            strategy.think(
                &mut units,
                terrain,
                &Relations::of_teams(&TEAMS),
                &[2],
                THINK_SECONDS,
            );
        }
        assert_eq!(units[1].target, None);
        assert_eq!(units[1].destination, sent, "it was at {at:?}");
    }

    #[test]
    fn repair_vehicles_take_turns_at_posts_by_the_refineries_and_by_the_army_at_home() {
        let [mut base, ..] = or_kobra_at(0.0);
        base.role = Role::Refinery;
        let mut refinery = base;
        refinery.id = 2;
        refinery.x += 1086.0;
        let mut units = vec![base, refinery];
        for id in 3..6 {
            let mut fixer = Unit::for_test(4000.0, 4000.0, UnitKind::Vehicle);
            fixer.id = id;
            fixer.owner = 1;
            fixer.role = Role::AtRepairUnit;
            fixer.weapon = WeaponKind::Repair;
            units.push(fixer);
        }
        let mut strategy = Strategy::new(1, OpponentKind::Competent);
        think_for(&mut strategy, &mut units, 1);
        let rally = strategy
            .rally(&units, &Relations::of_teams(&TEAMS))
            .unwrap();
        let posts = [(base.x, base.z), (refinery.x, refinery.z), rally];
        for (fixer, post) in units[2..].iter().zip(posts) {
            let (x, z) = fixer.destination;
            let off = (x - post.0).hypot(z - post.1);
            assert!(off <= RALLY_REACH, "{} is {off} off {post:?}", fixer.id);
        }
    }

    #[test]
    fn the_first_pair_of_towers_goes_up_by_the_yard_and_the_rest_at_the_edge_of_the_rock() {
        use crate::battlefield::{CELL_SIDE, Ground, MAP_MIDDLE, world_to_grid};
        // A plateau 40 squares across, the yard in its middle.
        let (u, v) = world_to_grid(MAP_MIDDLE.0, MAP_MIDDLE.1);
        let corner = (u as usize - 20, v as usize - 20);
        let terrain = Terrain::open().with_ground(Ground::Rock, corner, (40, 40));
        let mut yard = Unit::for_test(MAP_MIDDLE.0, MAP_MIDDLE.1, UnitKind::Building);
        (yard.id, yard.owner, yard.role) = (1, 1, Role::Mcv);
        let mut units = vec![yard];
        let house = Faction::Atreides;
        for (n, role) in Role::towers_of(house)
            .into_iter()
            .cycle()
            .take(4)
            .enumerate()
        {
            let at = (yard.x, yard.z);
            let spot = spot_for(&units, &terrain, 1, role, house, at).unwrap();
            let plot = role.plot_at(house, spot);
            let away = (spot.0 - at.0).hypot(spot.1 - at.1);
            if n >= 2 {
                assert!(at_edge(&terrain, plot), "tower {n} at {away}");
            } else {
                assert!(away < BUILD_RINGS[2], "tower {n} at {away}");
                assert!(!at_edge(&terrain, plot));
            }
            assert!(away < 20.0 * CELL_SIDE);
            let mut tower = Unit::for_test(spot.0, spot.1, UnitKind::Building);
            (tower.id, tower.owner, tower.role) = (n as u32 + 2, 1, role);
            units.push(tower);
        }
    }

    #[test]
    fn half_the_vehicles_at_home_hold_the_way_up_onto_a_rock_walled_by_cliffs() {
        use crate::battlefield::MAP_MIDDLE;
        // A plateau 30 squares across in cliffs, with a gap three squares wide to the east.
        let (u, v) = world_to_grid(MAP_MIDDLE.0, MAP_MIDDLE.1);
        let (u, v) = (u as usize, v as usize);
        let terrain = Terrain::open()
            .with_ground(Ground::Cliff, (u - 16, v - 16), (32, 32))
            .with_ground(Ground::Rock, (u - 15, v - 15), (30, 30))
            .with_ground(Ground::Sand, (u + 15, v - 1), (1, 3));
        let mut yard = Unit::for_test(MAP_MIDDLE.0, MAP_MIDDLE.1, UnitKind::Building);
        (yard.id, yard.owner, yard.role) = (1, 1, Role::Mcv);
        let gap = grid_to_world(u as f32 + 14.5, v as f32 + 0.5);
        assert_eq!(ways_up(&[yard], 1, &terrain, (yard.x, yard.z)), [gap]);
        let mut units = vec![yard];
        for id in 2..6 {
            let mut tank =
                Unit::for_test(yard.x - 160.0, yard.z + id as f32 * 64.0, UnitKind::Vehicle);
            (tank.id, tank.owner, tank.role) = (id, 1, Role::AtMongoose);
            tank.weapon = WeaponKind::Cannon;
            units.push(tank);
        }
        let mut strategy = Strategy::new(1, OpponentKind::Competent);
        strategy.think(
            &mut units,
            &terrain,
            &Relations::of_teams(&TEAMS),
            &[],
            THINK_SECONDS,
        );
        let at_gap = units[1..]
            .iter()
            .filter(|u| {
                let (x, z) = u.destination;
                (x - gap.0).hypot(z - gap.1) <= HOLD_REACH
            })
            .count();
        assert_eq!(at_gap, HOLD_EACH);
    }

    #[test]
    fn aircraft_wait_apart_for_enough_of_them_then_raid_together() {
        let [base, _, mut enemy] = or_kobra_at(4000.0);
        enemy.kind = UnitKind::Building;
        let mut units = vec![base, enemy];
        let mut strategy = Strategy::new(1, OpponentKind::Attacker);
        strategy.first_attack_in = 0.0;
        let rally = strategy
            .rally(&units, &Relations::of_teams(&TEAMS))
            .unwrap();
        for id in 3..3 + RAID_SIZE as u32 {
            let mut orni = Unit::for_test(rally.0, rally.1 + id as f32 * 32.0, UnitKind::Aircraft);
            (orni.id, orni.owner, orni.role) = (id, 1, Role::AtOrni);
            orni.weapon = WeaponKind::Cannon;
            orni.destination = (orni.x, orni.z);
            units.push(orni);
            think_for(&mut strategy, &mut units, 1);
            let all = units.len() - 2 == RAID_SIZE;
            let raiding = units[2..]
                .iter()
                .filter(|u| strategy.attackers.contains(&u.id));
            assert_eq!(raiding.count(), if all { RAID_SIZE } else { 0 });
        }
        assert_eq!(strategy.wave_size, 5, "no ground wave went");
    }

    #[test]
    fn now_and_then_apcs_full_of_engineers_raid_an_enemy_building_and_take_it() {
        let teams = Relations::of_teams(&TEAMS);
        let terrain = crate::battlefield::terrain(0);
        let [base, _, mut windtrap] = or_kobra_at(2500.0);
        (windtrap.kind, windtrap.role, windtrap.owner) = (UnitKind::Building, Role::Windtrap, 0);
        let mut units = vec![base, windtrap];
        let mut strategy = Strategy::new(1, OpponentKind::Defensive);
        strategy.first_attack_in = 0.0;
        let rally = strategy.rally(&units, &teams).unwrap();
        let mut at_rally = |id: u32, kind: UnitKind, role: Role, weapon: WeaponKind| {
            let mut unit = Unit::for_test(rally.0 + id as f32 * 20.0, rally.1, kind);
            (unit.id, unit.owner, unit.role, unit.weapon) = (id, 1, role, weapon);
            unit.destination = (unit.x, unit.z);
            units.push(unit);
        };
        at_rally(10, UnitKind::Vehicle, Role::AtApc, WeaponKind::Bullet);
        at_rally(11, UnitKind::Vehicle, Role::AtApc, WeaponKind::Bullet);
        for id in 20..26 {
            at_rally(id, UnitKind::Infantry, Role::Engineer, WeaponKind::Pistol);
        }
        let mut raided = false;
        for _ in 0..900 {
            strategy.think(&mut units, terrain, &teams, &[], THINK_SECONDS);
            raided |= !strategy.raids.is_empty();
            for _ in 0..20 {
                units::advance(&mut units, terrain, &teams, THINK_SECONDS / 20.0);
                units::board_apcs(&mut units);
                units::enter_buildings(&mut units, &teams);
            }
            if units[1].owner == 1 {
                break;
            }
        }
        assert!(raided, "they went by APC");
        assert_eq!(units[1].owner, 1, "and took the windtrap");
    }

    #[test]
    fn a_computer_side_builds_and_upgrades_only_what_its_tech_level_has_brought() {
        // A yard with a windtrap, barracks and refinery up: next, its factory.
        let base = [Role::Mcv, Role::Windtrap, Role::Barracks, Role::Refinery];
        let mut units: Vec<Unit> = (0..)
            .zip(base)
            .map(|(n, role)| {
                let mut building = Unit::for_test(n as f32 * 400.0, 0.0, UnitKind::Building);
                (building.id, building.owner, building.role) = (n + 1, 1, role);
                building.house = Faction::Atreides;
                building.deployed = true;
                building
            })
            .collect();
        units[0].upgrades = 0;
        let mut strategy = Strategy::new(1, OpponentKind::Competent);
        assert_eq!(strategy.next_building(&units), Some(Role::Factory));
        strategy.upgrade(&mut units, 100_000);
        assert!(
            units[0].upgrading.is_some(),
            "its yard, with every tech level"
        );

        // At the first campaign battle's tech level, as the player's side.
        units[0].upgrading = None;
        strategy.tech = 1;
        assert!(Role::Factory.tech_level(Faction::Atreides) > 1);
        assert_ne!(strategy.next_building(&units), Some(Role::Factory));
        strategy.upgrade(&mut units, 100_000);
        assert!(
            units.iter().all(|u| u.upgrading.is_none()),
            "no upgrade at 1"
        );
    }

    #[test]
    fn a_spare_mcv_waits_in_the_base_while_the_yard_stands() {
        let [mut yard, ..] = or_kobra_at(0.0);
        yard.role = Role::Mcv;
        yard.deployed = true;
        let mut spare = Unit::for_test(yard.x + 1600.0, yard.z, UnitKind::Vehicle);
        (spare.id, spare.owner, spare.role) = (2, 1, Role::Mcv);
        let mut units = vec![yard, spare];
        let mut strategy = Strategy::new(1, OpponentKind::Competent);
        think_for(&mut strategy, &mut units, 1);
        let (x, z) = units[1].destination;
        assert!((x - yard.x).hypot(z - yard.z) <= RALLY_REACH);
    }

    #[test]
    fn attackers_go_first_for_a_factory_or_yard_of_an_enemy_with_both() {
        for (with_yard, chosen) in [(true, 7), (false, 5)] {
            let [_, mut tank, _] = or_kobra_at(0.0);
            tank.role = Role::AtMongoose;
            let mut units = vec![tank];
            for (id, role, away) in [
                (5, Role::Refinery, 1000.0),
                (6, Role::Mcv, 2000.0),
                (7, Role::Factory, 1500.0),
            ] {
                let mut building = Unit::for_test(tank.x + away, tank.z, UnitKind::Building);
                (building.id, building.owner, building.role) = (id, 0, role);
                building.deployed = true;
                building.alive = role != Role::Mcv || with_yard;
                units.push(building);
            }
            // Already on its way to another building, it turns to the pair.
            units[0].go_after(5);
            let strategy = Strategy::new(1, OpponentKind::Competent);
            let terrain = crate::battlefield::terrain(0);
            strategy.press_on(&mut units, 0, terrain, &Relations::of_teams(&TEAMS));
            assert_eq!(
                units[0].target,
                Some(units::Target::Unit(chosen)),
                "{with_yard}"
            );
        }
    }

    #[test]
    fn a_kobra_with_nobody_in_reach_stays_on_its_tracks() {
        let mut units = or_kobra_at(WeaponKind::Siege.range() + 45.25).to_vec();
        let mut strategy = Strategy::new(1, OpponentKind::Competent);
        think_for(&mut strategy, &mut units, 60);
        assert!(!units[1].deployed);
    }

    #[test]
    fn a_deployed_kobra_takes_no_marching_orders() {
        let mut units = or_kobra_at(WeaponKind::Siege.range() - 45.25).to_vec();
        units::switch_deployed(&mut units[1]);
        let stays = units[1].destination;
        let mut strategy = Strategy::new(1, OpponentKind::Competent);
        strategy.random = 2;
        strategy.think(
            &mut units,
            crate::battlefield::terrain(0),
            &Relations::of_teams(&TEAMS),
            &[],
            THINK_SECONDS,
        );
        assert_eq!(units[1].destination, stays);
    }
}
