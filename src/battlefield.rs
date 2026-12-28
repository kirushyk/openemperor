//! The battlefield: one of the original's maps, and the camera over it, projected on the CPU.
//!
//! A map is the original's own: square cells `CELL_SIDE` across, `width` of them along world x
//! and `height` along world z, a height at each corner of a cell, one of the original's kinds of
//! ground in each, spice in some, and the places its sides start from. World x runs along the
//! columns, y up and z along the rows, in the original's own coordinates. Grid points (u, v) are
//! the corners of the cells: column u, row v.
//!
//! The camera looks at the map turned an eighth of a turn, as the original's does, so that it
//! shows as a diamond: its first corner, (0, 0), at the top.

use crate::archive::u32_at;
use crate::fog::Fog;
use crate::vector::{cross, dot, unit_vector};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};
use std::sync::OnceLock;

/// The middle of the biggest map, which tests are mostly set on.
#[cfg(test)]
pub const MAP_MIDDLE: (f32, f32) = (
    MOST_CELLS as f32 * CELL_SIDE / 2.0,
    MOST_CELLS as f32 * CELL_SIDE / 2.0,
);

/// Along each side of the biggest map. Every map's grid is kept to this stride, so a grid point
/// is found the same way on all of them.
pub const MOST_CELLS: usize = 256;
pub const GRID_POINTS: usize = (MOST_CELLS + 1) * (MOST_CELLS + 1);
/// The steps a route takes from one grid point to the next: straight, then diagonal.
const STEPS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// How long the side of a cell is, in world units: a coordinate of the original game, whose
/// cells are 32 across and whose models, speeds and sizes are all given in those coordinates.
pub const CELL_SIDE: f32 = 32.0;
/// The way to the sun, as a unit vector: high up on the screen's left and a little behind what
/// it lights, so that shadows fall to the right and towards the camera.
pub const SUN: [f32; 3] = [-0.5869, 0.80, 0.1202];
/// How a map is lit when it does not say: from `SUN`, by a cool sky and a warm sun.
pub const DAYLIGHT: Light = Light {
    sun: SUN,
    ambient: [0.42, 0.45, 0.52],
    sunlight: [0.62, 0.58, 0.50],
    model_ambient: [0.42, 0.45, 0.52],
    model_sunlight: [0.62, 0.58, 0.50],
};
/// The sand's color, for the dust thrown up from it.
pub const SAND: [f32; 3] = [0.78, 0.64, 0.40];

/// The original's camera, as its `CAMERA.INI` has it. It stands this far from what it looks
/// at, divided by its zoom, which goes from far out to near in between these two. It looks
/// down at the ground this many degrees at the usual zoom, down to the least of these near in
/// and up to the most far out, and turned this far: at that turn the map's columns run down
/// the screen to the right and its rows down to the left.
const DISTANCE: f32 = 1290.0;
const MIN_ZOOM: f32 = 0.5;
const MAX_ZOOM: f32 = 1.25;
const DEFAULT_ZOOM: f32 = 1.0;
const TILT_DEGREES: f32 = 50.0;
const MIN_TILT_DEGREES: f32 = 30.0;
const MAX_TILT_DEGREES: f32 = 70.0;
const DEFAULT_ANGLE_DEGREES: f32 = 45.0;
/// How a battle opens in the original: from this far out, turning through this many degrees
/// to the usual view in this many seconds.
const START_ZOOM: f32 = 0.35;
const START_SPIN_DEGREES: f32 = 45.0;
const START_SECONDS: f32 = 4.0;
/// Share of the whole zoom per wheel notch.
const ZOOM_PER_NOTCH: f32 = 0.05;
/// How far one press of a key turns the camera.
const TURN_PER_PRESS_DEGREES: f32 = 15.0;
/// How quickly the camera catches up with the wheel and the keys; higher is snappier.
const ZOOM_EASING: f32 = 10.0;
/// The original's battlefield camera (0x575d39) has a focal length of 1000 pixels on a
/// 640-pixel-wide screen, as long as the screen is wide. Its projection (0x41ff2f) then sees
/// across `atan(320 / 1000)` to either side, about 35.5 degrees in all whatever the screen,
/// and down that angle as many times smaller as the screen is wider than it is tall.
const FOCAL_PER_WIDTH: f32 = 1000.0 / 640.0;
const NEAR: f32 = 45.25;
/// Nothing is farther than this from the camera.
const FAR: f32 = 22630.0;

/// Pixels from the screen edge that start scrolling, on a 1080-pixel-tall screen.
const EDGE_MARGIN: f32 = 4.0;
/// World units per second, per point of the Scroll Rate option.
const SCROLL_PER_RATE: f32 = 678.8;

/// The original's kinds of ground, in the order its `Rules.txt` lists them, which is the order
/// its maps number them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Sand,
    /// Where buildings go up.
    Rock,
    Cliff,
    /// Rock that can be driven on but not built on.
    NbRock,
    /// Rock only infantry can cross.
    InfRock,
    DustBowl,
    MapEdge,
    Ramp,
}

impl Ground {
    fn of(number: u8) -> Self {
        match number {
            1 => Ground::Rock,
            2 => Ground::Cliff,
            3 => Ground::NbRock,
            4 => Ground::InfRock,
            5 => Ground::DustBowl,
            6 => Ground::MapEdge,
            7 => Ground::Ramp,
            _ => Ground::Sand,
        }
    }

    /// Whether it can be gone over this way: cliffs only in the air, the rock with its stairs
    /// on foot too.
    fn lets(self, going: Going) -> bool {
        if going == Going::Burrowing {
            return self == Ground::Sand;
        }
        match self {
            Ground::Cliff | Ground::MapEdge => going == Going::Flying,
            Ground::InfRock => going != Going::Driving,
            _ => true,
        }
    }
}

/// How someone gets about, which decides where they can go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Going {
    OnFoot,
    Driving,
    Flying,
    /// Through the sand, and only there, as a worm with its rider goes.
    Burrowing,
}

/// The parts of a map's file the original keeps its map in, ahead of the map's shape: each a
/// tag, its length and then itself.
const SIZE: u32 = 0xa000_0002;
const HEIGHTS: u32 = 0xa000_0001;
const GROUNDS: u32 = 0xa000_0003;
const SPICE: u32 = 0xa000_0004;
const AREAS: u32 = 0xa000_0005;
const OBJECTS: u32 = 0xa000_0007;
/// How long an area's or a list's name is, and one of its points: a number, then x and z.
const AREA_NAME: usize = 20;
const AREA_POINT: usize = 20;
/// The area holding the places the sides start from.
const BASES: &[u8] = b"Base";
/// The lists of places for bases where a mission's main enemy base may stand, and where a
/// computer's side starts a campaign battle.
pub const PRIMARY_BASE: &str = "Primary";
pub const DEFAULT_BASE: &str = "Default";
/// The area holding where things come onto the map and leave it, at its edges.
const ENTRANCES: &[u8] = b"Entrance";
/// As much spice as a cell holds.
const FULL_SPICE: u8 = 255;
/// How wide the map's radar picture is, in its pixels, one to a cell.
const RADAR_SIDE: usize = 256;

pub struct Terrain {
    width: usize,
    height: usize,
    /// How high each grid point is, by `grid_index`.
    heights: Vec<f32>,
    /// The ground of each cell, row by row.
    grounds: Vec<Ground>,
    /// How much spice each cell has, row by row: none at 0, as much as a cell holds at 255.
    spice: Vec<u8>,
    /// Where each side may start, as world points.
    starts: Vec<(f32, f32)>,
    /// The map's entrances, in the order of its file, as world points.
    entrances: Vec<(f32, f32)>,
    /// The territory each entrance leads to, by its place in the campaign's list, in the same
    /// order: the map numbers them from 1, and 99 for none.
    entrances_to: Vec<u32>,
    /// Every point of the map's named lists of points, by its list's name, such as `Primary`
    /// and `Default` where bases stand, or `Script1` where a mission's script places something.
    points: Vec<(String, (f32, f32))>,
    /// What the map has standing on it from the start.
    objects: Vec<MapObject>,
    /// The color of each cell on the radar, row by row.
    radar: Vec<[f32; 3]>,
    light: Light,
    /// Which grid points a route may go through, each way of going, worked out the first time
    /// it is needed.
    walkable: [OnceLock<Vec<bool>>; 4],
    /// Which stretch of ground each grid point is on, each way of going, worked out the first
    /// time it is needed.
    regions: [OnceLock<Vec<u32>>; 4],
    /// How high its highest and lowest grid points are, worked out the first time asked.
    span: OnceLock<(f32, f32)>,
}

/// How a map is lit: the way to its sun as a unit vector, the light its ground gets from all
/// around, and the light a face turned to the sun gets on top of that; then the same two for
/// the models standing on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub sun: [f32; 3],
    pub ambient: [f32; 3],
    pub sunlight: [f32; 3],
    pub model_ambient: [f32; 3],
    pub model_sunlight: [f32; 3],
}

impl Light {
    /// A map's light as its `test.lit` has it: the way to the sun as x, y and z, with z the
    /// other way along from ours, then the ambient light and the sunlight, each as red, green
    /// and blue from 0 to 255, by which the ground and its wash are lit; then, darker on every
    /// map in the same hue, the two the models are lit by. A map without them lights its models
    /// as its ground.
    pub fn read(text: &str) -> Option<Self> {
        let mut lines = text.lines().map(|line| {
            line.split_whitespace()
                .map(str::parse::<f32>)
                .collect::<Result<Vec<_>, _>>()
                .ok()
                .filter(|numbers| numbers.len() == 3)
                .map(|numbers| [numbers[0], numbers[1], numbers[2]])
        });
        let [x, y, z] = lines.next()??;
        let length = (x * x + y * y + z * z).sqrt();
        let mut color = || lines.next().flatten().map(|rgb| rgb.map(|c| c / 255.0));
        let (ambient, sunlight) = (color()?, color()?);
        let (model_ambient, model_sunlight) = match (color(), color()) {
            (Some(model_ambient), Some(model_sunlight)) => (model_ambient, model_sunlight),
            _ => (ambient, sunlight),
        };
        (length > 0.0).then_some(Light {
            sun: [x / length, y / length, -z / length],
            ambient,
            sunlight,
            model_ambient,
            model_sunlight,
        })
    }
}

/// Xorshift: repeatable, and it needs no dependency.
pub fn xorshift(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

/// A repeatable random number from 0 to 1.
pub fn next_random(state: &mut u32) -> f32 {
    (xorshift(state) & 0xFFFF) as f32 / 65535.0
}

pub fn grid_index(u: usize, v: usize) -> usize {
    v * (MOST_CELLS + 1) + u
}

fn f64_at(data: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?))
}

/// The parts of a map's file, by their tags.
fn parts(file: &[u8]) -> Option<Vec<(u32, &[u8])>> {
    let length = u32_at(file, 4)? as usize;
    let end = 8 + length;
    let mut at = 8;
    let mut parts = Vec::new();
    while at + 8 <= end {
        let (tag, size) = (u32_at(file, at)?, u32_at(file, at + 4)? as usize);
        parts.push((tag, file.get(at + 8..at + 8 + size)?));
        at += 8 + size;
    }
    Some(parts)
}

/// Something a map has standing on it from the start, as its `test.xbf` lists it: by the
/// rules' name for it, the square it stands on, which of four ways it faces, as a mission's
/// script gives one, and whose it is.
#[derive(Clone, Debug, PartialEq)]
pub struct MapObject {
    pub name: String,
    pub cell: (usize, usize),
    pub facing: i32,
    pub owner: MapOwner,
}

/// Whose a map's object is, as GAME.EXE gives it out (0x4e65c1): the player's, the first
/// computer player's, or nobody's; the map's number for it runs 0 to 3, and 2 and 3 are two
/// sides of nobody's, 15 and 14.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapOwner {
    Player,
    Computer,
    Nobody,
}

/// The objects a map's part lists: how many, then each one's name ending in a 0, its column
/// and whose it is in two bytes each, its row and its facing in four each.
fn map_objects(part: &[u8]) -> Vec<MapObject> {
    let mut objects = Vec::new();
    let mut at = 4;
    for _ in 0..u32_at(part, 0).unwrap_or(0) {
        let Some(length) = part
            .get(at..)
            .and_then(|rest| rest.iter().position(|&b| b == 0))
        else {
            break;
        };
        let name = String::from_utf8_lossy(&part[at..at + length]).into_owned();
        at += length + 1;
        let (Some(column), Some(owner), Some(row), Some(facing)) = (
            part.get(at..at + 2)
                .map(|b| u16::from_le_bytes([b[0], b[1]])),
            part.get(at + 2..at + 4)
                .map(|b| u16::from_le_bytes([b[0], b[1]])),
            u32_at(part, at + 4),
            u32_at(part, at + 8),
        ) else {
            break;
        };
        at += 12;
        objects.push(MapObject {
            name,
            cell: (usize::from(column), row as usize),
            facing: facing as i32,
            owner: match owner {
                0 => MapOwner::Player,
                1 => MapOwner::Computer,
                _ => MapOwner::Nobody,
            },
        });
    }
    objects
}

/// A point of a map's area: the number it is given, as an entrance the territory it leads to,
/// and where it is.
type NumberedPoint = (u32, (f32, f32));

/// The points of the lists in the area of this name, one list after another.
fn area_points(areas: &[u8], wanted: &[u8]) -> Option<Vec<(f32, f32)>> {
    let points = numbered_area_points(areas, wanted)?;
    Some(points.into_iter().map(|(_, at)| at).collect())
}

/// The same, each with its number.
fn numbered_area_points(areas: &[u8], wanted: &[u8]) -> Option<Vec<NumberedPoint>> {
    area_lists(areas)?
        .into_iter()
        .find(|(area, _, _)| area.as_bytes() == wanted)
        .map(|(_, _, points)| points)
}

/// Each area's lists, as (area, list, points): the areas are a count of them, then each: its
/// name, a count of its lists, and each list: its name, a count of its points, and the
/// points, each a number, then x and z. An area's points are all its lists' together, one
/// after another.
fn area_lists(areas: &[u8]) -> Option<Vec<(String, String, Vec<NumberedPoint>)>> {
    let named = |bytes: &[u8]| {
        let name = bytes.split(|&byte| byte == 0).next().unwrap_or_default();
        String::from_utf8_lossy(name).into_owned()
    };
    let mut lists: Vec<(String, String, Vec<NumberedPoint>)> = Vec::new();
    let mut whole: Vec<(String, String, Vec<NumberedPoint>)> = Vec::new();
    let mut at = 4;
    for _ in 0..u32_at(areas, 0)? {
        let area = named(areas.get(at..at + AREA_NAME)?);
        let count = u32_at(areas, at + AREA_NAME)?;
        at += AREA_NAME + 4;
        let mut all = Vec::new();
        for _ in 0..count {
            let list = named(areas.get(at..at + AREA_NAME)?);
            let points = u32_at(areas, at + AREA_NAME)? as usize;
            at += AREA_NAME + 4;
            let mut these = Vec::new();
            for point in 0..points {
                let start = at + point * AREA_POINT;
                these.push((
                    u32_at(areas, start)?,
                    (
                        f64_at(areas, start + 4)? as f32,
                        f64_at(areas, start + 12)? as f32,
                    ),
                ));
            }
            at += points * AREA_POINT;
            all.extend(&these);
            lists.push((area.clone(), list, these));
        }
        whole.push((area, String::new(), all));
    }
    // The whole areas first, for `area_points`; then their lists, for the named points.
    whole.extend(lists);
    Some(whole)
}

/// Every point of each named list of the map's areas, by its list's name, the lists in turn.
fn named_points(areas: &[u8]) -> Vec<(String, (f32, f32))> {
    area_lists(areas)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, list, _)| !list.is_empty())
        .flat_map(|(_, list, points)| points.into_iter().map(move |(_, at)| (list.clone(), at)))
        .collect()
}

/// How many places to start from a map's `test.xbf` has.
pub fn starts_in(file: &[u8]) -> usize {
    parts(file)
        .and_then(|parts| parts.into_iter().find(|&(tag, _)| tag == AREAS))
        .and_then(|(_, areas)| area_points(areas, BASES))
        .map_or(0, |points| points.len())
}

/// Something a route keeps clear of: a square, or just its middle for what is round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    pub x: f32,
    pub z: f32,
    /// Half the square's side; 0 for what is round.
    pub half: f32,
    /// How near the square a route may come.
    pub reach: f32,
}

impl Obstacle {
    /// Whether a place is nearer it than a route may come.
    pub fn covers(&self, (x, z): (f32, f32)) -> bool {
        /// Going right along the edge of it is not too near.
        const EDGE: f32 = 0.5;
        let off = |d: f32| (d.abs() - self.half).max(0.0);
        off(x - self.x).hypot(off(z - self.z)) < self.reach - EDGE
    }
}

/// The first leg of a route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteStep {
    /// The place to head for first.
    pub through: (f32, f32),
    /// Whether that is the route's last.
    pub is_last: bool,
    /// Whether the route goes all the way, rather than as near as can be got to.
    pub gets_there: bool,
}

impl Terrain {
    /// One of the original's maps: its `test.xbf`, and its radar picture if it has one.
    pub fn read(file: &[u8], radar: Option<&[u8]>) -> Option<Self> {
        let parts = parts(file)?;
        let part = |tag: u32| parts.iter().find(|&&(t, _)| t == tag).map(|&(_, d)| d);
        let size = part(SIZE)?;
        let (width, height) = (u32_at(size, 0)? as usize, u32_at(size, 4)? as usize);
        if width == 0 || height == 0 || width > MOST_CELLS || height > MOST_CELLS {
            return None;
        }
        let cells = width * height;
        let corners = part(HEIGHTS)?;
        let mut heights = vec![0.0; GRID_POINTS];
        for v in 0..=height {
            for u in 0..=width {
                let at = (v * (width + 1) + u) * 4;
                heights[grid_index(u, v)] =
                    f32::from_le_bytes(corners.get(at..at + 4)?.try_into().ok()?);
            }
        }
        let grounds = part(GROUNDS)?
            .get(..cells)?
            .iter()
            .map(|&n| Ground::of(n))
            .collect();
        let spice = part(SPICE)?.get(..cells)?.to_vec();
        let starts = part(AREAS)
            .and_then(|areas| area_points(areas, BASES))
            .unwrap_or_default();
        let (entrances_to, entrances) = part(AREAS)
            .and_then(|areas| numbered_area_points(areas, ENTRANCES))
            .unwrap_or_default()
            .into_iter()
            .unzip();
        let points = part(AREAS).map(named_points).unwrap_or_default();
        let radar = (0..cells)
            .map(|cell| {
                let (u, v) = (cell % width, cell / width);
                let at = (v * RADAR_SIDE + u) * 2;
                radar
                    .and_then(|picture| picture.get(at..at + 2))
                    .map_or(SAND, |pixel| {
                        rgb565(u16::from_le_bytes([pixel[0], pixel[1]]))
                    })
            })
            .collect();
        Some(Terrain {
            width,
            height,
            heights,
            grounds,
            spice,
            starts,
            entrances,
            entrances_to,
            points,
            objects: part(OBJECTS).map(map_objects).unwrap_or_default(),
            radar,
            light: DAYLIGHT,
            walkable: Default::default(),
            regions: Default::default(),
            span: OnceLock::new(),
        })
    }

    /// The same with an entrance from the territory of this place in the campaign's list,
    /// for tests.
    #[cfg(test)]
    pub fn with_entrance(mut self, from: usize, at: (f32, f32)) -> Self {
        self.entrances_to.push(from as u32 + 1);
        self.entrances.push(at);
        self
    }

    /// The same with a point added to the list of this name, for tests.
    #[cfg(test)]
    pub fn with_point(mut self, name: &str, at: (f32, f32)) -> Self {
        self.points.push((name.to_string(), at));
        self
    }

    /// The same, lit this way.
    pub fn lit(self, light: Light) -> Self {
        Terrain { light, ..self }
    }

    /// Flat sand full of spice, this many cells each way, with a side starting on rock in each
    /// corner, for when a map cannot be read and for tests.
    pub fn blank(width: usize, height: usize) -> Self {
        /// How many cells each way the rock under a start reaches.
        const BASE: usize = 32;
        let (right, bottom) = (width as f32 * CELL_SIDE, height as f32 * CELL_SIDE);
        let inset = BASE as f32 / 2.0 * CELL_SIDE;
        let sand = Terrain {
            width,
            height,
            heights: vec![0.0; GRID_POINTS],
            grounds: vec![Ground::Sand; width * height],
            spice: vec![FULL_SPICE; width * height],
            starts: vec![
                (inset, inset),
                (right - inset, bottom - inset),
                (right - inset, inset),
                (inset, bottom - inset),
            ],
            entrances: Vec::new(),
            entrances_to: Vec::new(),
            points: Vec::new(),
            objects: Vec::new(),
            radar: vec![SAND; width * height],
            light: DAYLIGHT,
            walkable: Default::default(),
            regions: Default::default(),
            span: OnceLock::new(),
        };
        let (far_u, far_v) = (width.saturating_sub(BASE), height.saturating_sub(BASE));
        [(0, 0), (far_u, far_v), (far_u, 0), (0, far_v)]
            .into_iter()
            .fold(sand, |terrain, corner| {
                terrain.with_ground(Ground::Rock, corner, (BASE, BASE))
            })
    }

    /// Flat sand as big as the biggest map, for tests.
    #[cfg(test)]
    pub fn open() -> Self {
        Self::blank(MOST_CELLS, MOST_CELLS)
    }

    /// Flat rock as big as the biggest map, where buildings may go up, for tests.
    #[cfg(test)]
    pub fn open_rock() -> Self {
        Self::open().with_ground(Ground::Rock, (0, 0), (MOST_CELLS, MOST_CELLS))
    }

    /// The same, its ground rising this much from each corner of the grid to the next going
    /// east, for tests.
    #[cfg(test)]
    pub fn with_rise_east(mut self, rise: f32) -> Self {
        for v in 0..=self.height {
            for u in 0..=self.width {
                self.heights[grid_index(u, v)] = u as f32 * rise;
            }
        }
        self
    }

    /// Flat sand with a round cliff of this radius in the way, for tests of how units get
    /// around it.
    #[cfg(test)]
    pub fn open_with_cliff(x: f32, z: f32, radius: f32) -> Self {
        let mut terrain = Self::open();
        for cell in 0..terrain.grounds.len() {
            let (u, v) = (cell % terrain.width, cell / terrain.width);
            let (cx, cz) = grid_to_world(u as f32 + 0.5, v as f32 + 0.5);
            if (cx - x).hypot(cz - z) < radius {
                terrain.grounds[cell] = Ground::Cliff;
            }
        }
        terrain
    }

    /// The same with the ground of the cells in a rectangle of them, from (u, v) on, changed,
    /// and spice left only on sand.
    pub fn with_ground(
        mut self,
        ground: Ground,
        (u, v): (usize, usize),
        (across, down): (usize, usize),
    ) -> Self {
        for row in v..(v + down).min(self.height) {
            for column in u..(u + across).min(self.width) {
                self.grounds[row * self.width + column] = ground;
                if ground != Ground::Sand {
                    self.spice[row * self.width + column] = 0;
                }
            }
        }
        self.walkable = Default::default();
        self.regions = Default::default();
        self
    }

    /// The same with spice in the cells of a rectangle of them.
    #[cfg(test)]
    pub fn with_spice(mut self, (u, v): (usize, usize), (across, down): (usize, usize)) -> Self {
        for row in v..(v + down).min(self.height) {
            for column in u..(u + across).min(self.width) {
                self.spice[row * self.width + column] = FULL_SPICE;
            }
        }
        self
    }

    /// How many cells along x and along z.
    pub fn cells(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// How far the map reaches along x and along z, in world units.
    pub fn extent(&self) -> (f32, f32) {
        (
            self.width as f32 * CELL_SIDE,
            self.height as f32 * CELL_SIDE,
        )
    }

    /// How much of its light the land lets out at a point: all of it but near the map's
    /// edges, where it fades smoothly to none. The darkness lies on the ground: what stands
    /// up from it is as light as the ground that much further in, which it is seen against,
    /// so that no rock by an edge is a black shape over lit land.
    pub fn edge_light(&self, [x, y, z]: [f32; 3]) -> f32 {
        let (right, bottom) = self.extent();
        let inside = x.min(right - x).min(z).min(bottom - z);
        let above = (y - self.height_at(x, z)).max(0.0);
        let t = ((inside + above) / EDGE_FADE).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Where the sides may start, as world points.
    pub fn starts(&self) -> &[(f32, f32)] {
        &self.starts
    }

    /// The map's entrances, in the order of its file.
    pub fn entrances(&self) -> &[(f32, f32)] {
        &self.entrances
    }

    /// What the map has standing on it from the start.
    pub fn objects(&self) -> &[MapObject] {
        &self.objects
    }

    /// The map's entrance from the territory of this place in the campaign's list, if it has
    /// one: GAME.EXE keeps each entrance's number less one, and looks for it so (0x4b6181).
    pub fn entrance_from(&self, territory: usize) -> Option<(f32, f32)> {
        let place = self
            .entrances_to
            .iter()
            .position(|&number| number as usize == territory + 1)?;
        self.entrances.get(place).copied()
    }

    /// Where the player's side starts a campaign battle, as GAME.EXE puts the human's side
    /// whether it attacks or defends (0x4b616b): at the entrance from the territory the attack
    /// comes from, or, when there is none, the map's first entrance.
    pub fn player_start(&self, from: Option<usize>) -> Option<(f32, f32)> {
        from.and_then(|territory| self.entrance_from(territory))
            .or_else(|| self.entrances.first().copied())
    }

    /// Where a computer's side starts a campaign battle, as GAME.EXE puts it (0x4b5fee,
    /// 0x4b6202): by its base kept from an earlier battle here, at the `Primary` or `Default`
    /// point nearest the first of its buildings (0x4b62b0); else at the map's `Default` point.
    pub fn computer_start(&self, kept: Option<(f32, f32)>) -> Option<(f32, f32)> {
        let Some((x, z)) = kept else {
            return self.point(DEFAULT_BASE);
        };
        let distance = |&(px, pz): &(f32, f32)| (px - x).hypot(pz - z);
        self.points_named(PRIMARY_BASE)
            .chain(self.points_named(DEFAULT_BASE))
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
    }

    /// The map's point of this name, such as `Script1`, if it has it: the first of its list.
    pub fn point(&self, name: &str) -> Option<(f32, f32)> {
        self.points_named(name).next()
    }

    /// Every point of the map's list of this name, such as `Primary`.
    pub fn points_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (f32, f32)> + 'a {
        self.points
            .iter()
            .filter(move |(named, _)| named.eq_ignore_ascii_case(name))
            .map(|&(_, at)| at)
    }

    /// The cell a world point is in, if it is on the map.
    fn cell_at(&self, x: f32, z: f32) -> Option<usize> {
        if !self.on_map(x, z) {
            return None;
        }
        let column = ((x / CELL_SIDE) as usize).min(self.width - 1);
        let row = ((z / CELL_SIDE) as usize).min(self.height - 1);
        Some(row * self.width + column)
    }

    /// The ground under a world point; off the map, its edge.
    pub fn ground_at(&self, x: f32, z: f32) -> Ground {
        self.cell_at(x, z)
            .map_or(Ground::MapEdge, |cell| self.grounds[cell])
    }

    /// Whether a machine may stand here: on the map, on ground that can be driven over.
    pub fn can_walk(&self, x: f32, z: f32) -> bool {
        self.can_go(Going::Driving, x, z)
    }

    /// Whether someone going this way may be here. Aircraft only have to stay on the map.
    pub fn can_go(&self, going: Going, x: f32, z: f32) -> bool {
        match going {
            Going::Flying => self.on_map(x, z),
            _ => self.ground_at(x, z).lets(going),
        }
    }

    /// Whether a place is on rock, where buildings may go up.
    pub fn is_rock(&self, x: f32, z: f32) -> bool {
        self.ground_at(x, z) == Ground::Rock
    }

    pub fn on_map(&self, x: f32, z: f32) -> bool {
        let (right, bottom) = self.extent();
        (0.0..=right).contains(&x) && (0.0..=bottom).contains(&z)
    }

    /// A point anywhere on the map.
    pub fn random_point(&self, random: &mut u32) -> (f32, f32) {
        let (right, bottom) = self.extent();
        (next_random(random) * right, next_random(random) * bottom)
    }

    /// Whether the map has any spice at all.
    pub fn has_any_spice(&self) -> bool {
        self.spice.iter().any(|&amount| amount > 0)
    }

    /// Whether a place has spice.
    pub fn has_substance(&self, x: f32, z: f32) -> bool {
        self.cell_at(x, z).is_some_and(|cell| self.spice[cell] > 0)
    }

    /// How much spice the cell at column `u` and row `v` has, from 0 to `FULL_SPICE`.
    pub fn spice_in(&self, u: usize, v: usize) -> u8 {
        if u < self.width && v < self.height {
            self.spice[v * self.width + u]
        } else {
            0
        }
    }

    /// The middle of the cell of spice nearest to a place, if the map has any.
    pub fn nearest_field(&self, (x, z): (f32, f32)) -> Option<(f32, f32)> {
        let middle = |cell: usize| {
            let (u, v) = (cell % self.width, cell / self.width);
            ((u as f32 + 0.5) * CELL_SIDE, (v as f32 + 0.5) * CELL_SIDE)
        };
        let away = |&(cx, cz): &(f32, f32)| (cx - x).hypot(cz - z);
        (0..self.spice.len())
            .filter(|&cell| self.spice[cell] > 0)
            .map(middle)
            .min_by(|a, b| away(a).total_cmp(&away(b)))
    }

    /// The middles of the cells with spice within a square of this reach about a point.
    pub fn fields_within(&self, (x, z): (f32, f32), reach: f32) -> Vec<(f32, f32)> {
        let span = |at: f32, cells: usize| {
            let first = ((at - reach) / CELL_SIDE).floor().max(0.0) as usize;
            let last = ((at + reach) / CELL_SIDE).ceil().max(0.0) as usize;
            first..last.min(cells)
        };
        span(z, self.height)
            .flat_map(|v| span(x, self.width).map(move |u| (u, v)))
            .filter(|&(u, v)| self.spice[v * self.width + u] > 0)
            .map(|(u, v)| ((u as f32 + 0.5) * CELL_SIDE, (v as f32 + 0.5) * CELL_SIDE))
            .collect()
    }

    /// How the map is lit.
    pub fn light(&self) -> Light {
        self.light
    }

    /// The color of a cell on the radar.
    pub fn radar_at(&self, u: usize, v: usize) -> [f32; 3] {
        self.radar[v * self.width + u]
    }

    /// Which grid points a route may go through: those all of whose cells can be gone over,
    /// or on foot, those beside two cells side by side that can, so that a soldier may take a
    /// passage or a bridge only a cell wide.
    fn route_grid(&self, going: Going) -> &[bool] {
        self.walkable[going as usize].get_or_init(|| {
            let mut grid = vec![false; GRID_POINTS];
            for v in 0..=self.height {
                for u in 0..=self.width {
                    let column = |u: usize| u.min(self.width - 1);
                    let row = |v: usize| v.min(self.height - 1);
                    let cells = [
                        (column(u.saturating_sub(1)), row(v.saturating_sub(1))),
                        (column(u), row(v.saturating_sub(1))),
                        (column(u.saturating_sub(1)), row(v)),
                        (column(u), row(v)),
                    ];
                    let [up_left, up_right, down_left, down_right] =
                        cells.map(|(c, r)| self.grounds[r * self.width + c].lets(going));
                    grid[grid_index(u, v)] = if going == Going::OnFoot {
                        up_left && (up_right || down_left) || down_right && (up_right || down_left)
                    } else {
                        up_left && up_right && down_left && down_right
                    };
                }
            }
            grid
        })
    }

    /// Calls back with each grid point on the map within a square around a place.
    fn for_points_near(&self, x: f32, z: f32, reach: f32, mut visit: impl FnMut(usize, f32, f32)) {
        let (u, v) = world_to_grid(x, z);
        let span = reach / CELL_SIDE + 1.0;
        let range = |center: f32, last: usize| {
            ((center - span).floor().max(0.0) as usize)
                ..=((center + span).ceil().max(0.0) as usize).min(last)
        };
        for point_v in range(v, self.height) {
            for point_u in range(u, self.width) {
                let (px, pz) = grid_to_world(point_u as f32, point_v as f32);
                visit(grid_index(point_u, point_v), px, pz);
            }
        }
    }

    /// Whether a step from one grid point to the next runs beside a cell that can be gone
    /// over, or across one, diagonally: not along a cliff a cell thick from one side of it
    /// to the other.
    fn step_is_open(&self, going: Going, (u, v): (i32, i32), (du, dv): (i32, i32)) -> bool {
        let open = |c: i32, r: i32| {
            c >= 0
                && r >= 0
                && (c as usize) < self.width
                && (r as usize) < self.height
                && self.grounds[r as usize * self.width + c as usize].lets(going)
        };
        let (c, r) = (u.min(u + du), v.min(v + dv));
        match (du, dv) {
            (0, _) => open(u - 1, r) || open(u, r),
            (_, 0) => open(c, v - 1) || open(c, v),
            _ => open(c, r),
        }
    }

    /// Whether someone could walk straight from one point to the other. How much room there is
    /// right at either end is no matter: it may well stand beside a cliff.
    pub fn line_is_clear(&self, going: Going, from: (f32, f32), to: (f32, f32)) -> bool {
        self.line_is_clear_on(going, self.route_grid(going), from, to)
    }

    /// Whether the grid's points along a line are all open, and the ground itself can be walked
    /// along it with room for a vehicle each side: a line between two open points can still cut
    /// across the corner of a cliff between them.
    fn line_is_clear_on(
        &self,
        going: Going,
        grid: &[bool],
        from: (f32, f32),
        to: (f32, f32),
    ) -> bool {
        const ENDS: f32 = 33.94;
        /// How far each side of the line the ground has to be open too.
        const ROOM: f32 = 20.36;
        let length = (to.0 - from.0).hypot(to.1 - from.1);
        let steps = (length / LINE_STEP).ceil().max(1.0) as usize;
        let (side_x, side_z) = (
            -(to.1 - from.1) / length.max(0.004525) * ROOM,
            (to.0 - from.0) / length.max(0.004525) * ROOM,
        );
        let has_room = |i: usize| {
            let t = i as f32 / steps as f32;
            let along = t * length;
            if along < ENDS || length - along < ENDS {
                return true;
            }
            let (x, z) = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            let (u, v) = world_to_grid(x, z);
            let (u, v) = (u.round(), v.round());
            u >= 0.0
                && v >= 0.0
                && u <= self.width as f32
                && v <= self.height as f32
                && grid[grid_index(u as usize, v as usize)]
                && [-1.0, 0.0, 1.0]
                    .iter()
                    .all(|&k| self.can_go(going, x + side_x * k, z + side_z * k))
        };
        self.line_is_open(going, from, to) && (1..=steps).all(has_room)
    }

    /// Whether the ground right on a line can be gone over, whatever is beside it. The cells
    /// its ends are in are no matter.
    pub fn line_is_open(&self, going: Going, from: (f32, f32), to: (f32, f32)) -> bool {
        let (dx, dz) = (to.0 - from.0, to.1 - from.1);
        let steps = (dx.hypot(dz) / LINE_STEP).ceil().max(1.0) as usize;
        let ends = [from, to].map(|(x, z)| self.cell_at(x, z));
        (1..steps).all(|i| {
            let t = i as f32 / steps as f32;
            let (x, z) = (from.0 + dx * t, from.1 + dz * t);
            self.can_go(going, x, z) || ends.contains(&self.cell_at(x, z))
        })
    }

    /// The nearest point to this one that can be walked on, if any is near enough to matter.
    pub fn nearest_walkable(&self, going: Going, (x, z): (f32, f32)) -> Option<(f32, f32)> {
        const RINGS: usize = 40;
        const PER_RING: usize = 24;
        if self.can_set_off(going, (x, z)) {
            return Some((x, z));
        }
        (1..=RINGS).find_map(|ring| {
            let reach = ring as f32 * CELL_SIDE * FRAC_1_SQRT_2;
            (0..PER_RING).find_map(|i| {
                let (sin, cos) = (i as f32 / PER_RING as f32 * std::f32::consts::TAU).sin_cos();
                let spot = (x + cos * reach, z + sin * reach);
                self.can_set_off(going, spot).then_some(spot)
            })
        })
    }

    /// The first place to head for on the way around whatever lies between two points: as far
    /// along the shortest route as can be reached in a straight line. `None` if there is no
    /// way there at all.
    #[cfg(test)]
    pub fn next_on_route(
        &self,
        going: Going,
        from: (f32, f32),
        to: (f32, f32),
    ) -> Option<(f32, f32)> {
        let nobody = vec![false; GRID_POINTS];
        self.next_on_grid(going, self.route_grid(going), &nobody, from, to)
            .filter(|step| step.gets_there)
            .map(|step| step.through)
    }

    /// As `next_on_route`, keeping clear of these as well: off the solid ones altogether, and
    /// through those that only stand about where going round them is much longer or there is
    /// no other way. Where there is no way at all, it leads to the nearest place that can be
    /// got to.
    pub fn next_on_route_around(
        &self,
        going: Going,
        from: (f32, f32),
        to: (f32, f32),
        solid: &[Obstacle],
        costly: &[Obstacle],
    ) -> Option<RouteStep> {
        let mut grid = self.route_grid(going).to_vec();
        let mut crowded = vec![false; GRID_POINTS];
        for (obstacles, points, mark) in [(solid, &mut grid, false), (costly, &mut crowded, true)] {
            for obstacle in obstacles {
                let reach = obstacle.half + obstacle.reach;
                self.for_points_near(obstacle.x, obstacle.z, reach, |index, px, pz| {
                    if obstacle.covers((px, pz)) {
                        points[index] = mark;
                    }
                });
            }
        }
        self.next_on_grid(going, &grid, &crowded, from, to)
    }

    /// The grid point one step this way from a point leads to, if the step can be taken: onto
    /// an open point, cutting no corner that cannot be walked on, and on foot up no cliff.
    fn step_on_grid(
        &self,
        going: Going,
        grid_walkable: &[bool],
        (u, v): (i32, i32),
        (du, dv): (i32, i32),
    ) -> Option<usize> {
        let (last_u, last_v) = (self.width as i32, self.height as i32);
        let (nu, nv) = (u + du, v + dv);
        if nu < 0 || nv < 0 || nu > last_u || nv > last_v {
            return None;
        }
        let walkable = |u: i32, v: i32| grid_walkable[grid_index(u as usize, v as usize)];
        let diagonal = du != 0 && dv != 0;
        let open = walkable(nu, nv)
            && !(diagonal && (!walkable(nu, v) || !walkable(u, nv)))
            && !(going == Going::OnFoot && !self.step_is_open(going, (u, v), (du, dv)));
        open.then(|| grid_index(nu as usize, nv as usize))
    }

    /// Which stretch of ground each grid point is on, going this way: those a route can join
    /// share a number, starting at 1; closed points have 0. Worked out the first time asked.
    fn regions(&self, going: Going) -> &[u32] {
        self.regions[going as usize].get_or_init(|| {
            let grid = self.route_grid(going);
            let mut regions = vec![0; GRID_POINTS];
            let mut next = 0;
            for v in 0..=self.height as i32 {
                for u in 0..=self.width as i32 {
                    let start = grid_index(u as usize, v as usize);
                    if !grid[start] || regions[start] != 0 {
                        continue;
                    }
                    next += 1;
                    regions[start] = next;
                    let mut open = vec![(u, v)];
                    while let Some((u, v)) = open.pop() {
                        for step in STEPS {
                            if let Some(to) = self.step_on_grid(going, grid, (u, v), step)
                                && regions[to] == 0
                            {
                                regions[to] = next;
                                open.push((u + step.0, v + step.1));
                            }
                        }
                    }
                }
            }
            regions
        })
    }

    /// Whether what goes this way at one place could get to another over the ground: some
    /// corner of the square each is in is on the same stretch. What flies always could.
    pub fn joins(&self, going: Going, from: (f32, f32), to: (f32, f32)) -> bool {
        if going == Going::Flying {
            return true;
        }
        self.stretches(going, from)
            .any(|a| self.stretches(going, to).any(|b| a == b))
    }

    /// The stretches of ground the corners of the square a place is in are on, going this way.
    fn stretches(&self, going: Going, (x, z): (f32, f32)) -> impl Iterator<Item = u32> + '_ {
        let regions = self.regions(going);
        let (u, v) = world_to_grid(x, z);
        let (u, v) = (u.floor().max(0.0) as usize, v.floor().max(0.0) as usize);
        [(u, v), (u + 1, v), (u, v + 1), (u + 1, v + 1)]
            .into_iter()
            .filter(|&(u, v)| u <= self.width && v <= self.height)
            .map(move |(u, v)| regions[grid_index(u, v)])
            .filter(|&region| region != 0)
    }

    /// Whether what goes this way can stand at a place and set off from it along a route: not
    /// on a lone square no step leads off, as the top of a crate.
    fn can_set_off(&self, going: Going, (x, z): (f32, f32)) -> bool {
        self.can_go(going, x, z)
            && (going == Going::Flying || self.stretches(going, (x, z)).next().is_some())
    }

    fn next_on_grid(
        &self,
        going: Going,
        grid_walkable: &[bool],
        crowded: &[bool],
        from: (f32, f32),
        to: (f32, f32),
    ) -> Option<RouteStep> {
        const STRAIGHT: u32 = 10;
        const DIAGONAL: u32 = 14;
        /// What each point someone stands about on costs on top: getting past one tank is
        /// worth going some forty cells round for.
        const CROWDED: u32 = 100;
        const NOWHERE: usize = usize::MAX;
        let (last_u, last_v) = (self.width as i32, self.height as i32);
        let walkable = |index: usize| grid_walkable[index];
        let grid = |index: usize| {
            (
                (index % (MOST_CELLS + 1)) as i32,
                (index / (MOST_CELLS + 1)) as i32,
            )
        };
        // The walkable grid point nearest a world point, truly nearest: by a square ring at
        // a time, one across a cliff's corner could come before one just beside it.
        let snap = |(x, z): (f32, f32)| -> Option<usize> {
            const REACH: i32 = 4;
            let (u, v) = world_to_grid(x, z);
            let (u, v) = (u.round() as i32, v.round() as i32);
            (-REACH..=REACH)
                .flat_map(|du| (-REACH..=REACH).map(move |dv| (u + du, v + dv)))
                .filter(|&(u, v)| u >= 0 && v >= 0 && u <= last_u && v <= last_v)
                .map(|(u, v)| grid_index(u as usize, v as usize))
                .filter(|&index| walkable(index))
                .min_by(|&a, &b| {
                    let away = |index: usize| {
                        let (u, v) = grid(index);
                        let (px, pz) = grid_to_world(u as f32, v as f32);
                        (px - x).hypot(pz - z)
                    };
                    away(a).total_cmp(&away(b))
                })
        };
        let (start, goal) = (snap(from)?, snap(to)?);
        let (goal_u, goal_v) = grid(goal);
        let estimate = |index: usize| {
            let (u, v) = grid(index);
            let (du, dv) = ((u - goal_u).unsigned_abs(), (v - goal_v).unsigned_abs());
            STRAIGHT * du.max(dv) + (DIAGONAL - STRAIGHT) * du.min(dv)
        };
        let mut cost = vec![u32::MAX; GRID_POINTS];
        let mut came_from = vec![NOWHERE; GRID_POINTS];
        let mut open = BinaryHeap::new();
        cost[start] = 0;
        open.push((Reverse(estimate(start)), start));
        while let Some((_, index)) = open.pop() {
            if index == goal {
                break;
            }
            let (u, v) = grid(index);
            for (du, dv) in STEPS {
                let Some(next) = self.step_on_grid(going, grid_walkable, (u, v), (du, dv)) else {
                    continue;
                };
                let diagonal = du != 0 && dv != 0;
                let step = if diagonal { DIAGONAL } else { STRAIGHT };
                let reached = cost[index] + step + if crowded[next] { CROWDED } else { 0 };
                if reached < cost[next] {
                    cost[next] = reached;
                    came_from[next] = index;
                    open.push((Reverse(reached + estimate(next)), next));
                }
            }
        }
        let gets_there = cost[goal] != u32::MAX;
        let end = if gets_there {
            goal
        } else {
            (0..GRID_POINTS)
                .filter(|&index| cost[index] != u32::MAX)
                .min_by_key(|&index| (estimate(index), cost[index]))?
        };
        let mut route = vec![end];
        while let Some(&last) = route.last() {
            match came_from[last] {
                NOWHERE => break,
                earlier => route.push(earlier),
            }
        }
        // On foot, the middle of the open cells about it, where all four are not: a point at
        // a passage's side lies on its cliff.
        let point = |index: usize| {
            let (u, v) = grid(index);
            let corner = grid_to_world(u as f32, v as f32);
            if going != Going::OnFoot {
                return corner;
            }
            let open: Vec<(f32, f32)> = [(-1, -1), (0, -1), (-1, 0), (0, 0)]
                .into_iter()
                .map(|(du, dv)| (u + du, v + dv))
                .filter(|&(c, r)| c >= 0 && r >= 0 && c < last_u && r < last_v)
                .map(|(c, r)| grid_to_world(c as f32 + 0.5, r as f32 + 0.5))
                .filter(|&(x, z)| self.can_go(going, x, z))
                .collect();
            if open.is_empty() || open.len() == 4 {
                return corner;
            }
            let share = open.len() as f32;
            let (x, z) = open.iter().fold((0.0, 0.0), |(x, z), p| (x + p.0, z + p.1));
            (x / share, z / share)
        };
        let clear: Vec<bool> = grid_walkable
            .iter()
            .zip(crowded)
            .map(|(&walkable, &crowded)| walkable && !crowded)
            .collect();
        // The route runs from the goal back to here, so the first clear point is the farthest.
        // With none clear it is the one after the first, or the first itself if what it starts
        // beside is in between.
        let first = route.len() - 1;
        let second = first.saturating_sub(1);
        let next = route
            .iter()
            .position(|&index| self.line_is_clear_on(going, &clear, from, point(index)))
            .unwrap_or(if self.line_is_open(going, from, point(route[second])) {
                second
            } else {
                first
            });
        Some(RouteStep {
            through: point(route[next]),
            is_last: next == 0,
            gets_there,
        })
    }

    /// The terrain's height under a world point, between the heights at the corners of its cell.
    /// How high its lowest and highest grid points are.
    pub fn span(&self) -> (f32, f32) {
        *self.span.get_or_init(|| {
            self.heights
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), &h| {
                    (low.min(h), high.max(h))
                })
        })
    }

    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let (u, v) = world_to_grid(x, z);
        let (last_u, last_v) = (self.width as f32, self.height as f32);
        let (u, v) = (u.clamp(0.0, last_u), v.clamp(0.0, last_v));
        let (u0, v0) = (u.floor().min(last_u - 1.0), v.floor().min(last_v - 1.0));
        let (tu, tv) = (u - u0, v - v0);
        let at =
            |du: usize, dv: usize| self.heights[grid_index(u0 as usize + du, v0 as usize + dv)];
        let near = at(0, 0) * (1.0 - tu) + at(1, 0) * tu;
        let far = at(0, 1) * (1.0 - tu) + at(1, 1) * tu;
        near * (1.0 - tv) + far * tv
    }
}

/// A color as the radar picture keeps it, in five bits of red, six of green and five of blue.
fn rgb565(pixel: u16) -> [f32; 3] {
    [
        f32::from(pixel >> 11) / 31.0,
        f32::from((pixel >> 5) & 63) / 63.0,
        f32::from(pixel & 31) / 31.0,
    ]
}

/// The original's map of this number in the list the disc gives, read the first time it is
/// needed. One that cannot be read is blank sand.
pub fn terrain(map: usize) -> &'static Terrain {
    static TERRAINS: OnceLock<Vec<OnceLock<Terrain>>> = OnceLock::new();
    static BLANK: OnceLock<Terrain> = OnceLock::new();
    let terrains = TERRAINS.get_or_init(|| {
        (0..crate::maps::list().len())
            .map(|_| OnceLock::new())
            .collect()
    });
    let blank = || BLANK.get_or_init(|| Terrain::blank(MOST_CELLS, MOST_CELLS));
    terrains.get(map).map_or_else(blank, |terrain| {
        terrain.get_or_init(|| {
            let light = crate::maps::file(map, "test.lit")
                .and_then(|text| Light::read(&String::from_utf8_lossy(&text)))
                .unwrap_or(DAYLIGHT);
            crate::maps::file(map, "test.xbf")
                .and_then(|file| {
                    Terrain::read(&file, crate::maps::file(map, "test.CPF").as_deref())
                })
                .unwrap_or_else(|| Terrain::blank(MOST_CELLS, MOST_CELLS))
                .lit(light)
        })
    })
}

/// What the backend makes of a distance `d` from the camera as a depth from 0 to 1: a + b / d.
fn depth_terms() -> (f32, f32) {
    (FAR / (FAR - NEAR), -NEAR * FAR / (FAR - NEAR))
}

/// Which ways on the ground the screen's right and its bottom are, as (x, z), with the camera
/// turned this many radians.
fn screen_axes(yaw: f32) -> ((f32, f32), (f32, f32)) {
    let (sin, cos) = yaw.sin_cos();
    ((cos, -sin), (sin, cos))
}

#[cfg(test)]
/// A point on the ground as how far across the screen and down it, the camera turned the
/// original's usual way.
pub fn across_and_down(x: f32, z: f32) -> (f32, f32) {
    turned_across_and_down(DEFAULT_ANGLE_DEGREES.to_radians(), x, z)
}

#[cfg(test)]
/// The world point that is this far across the screen and down it, the camera turned the
/// original's usual way.
pub fn world_at_across_and_down(across: f32, down: f32) -> (f32, f32) {
    turned_world_at_across_and_down(DEFAULT_ANGLE_DEGREES.to_radians(), across, down)
}

fn turned_across_and_down(yaw: f32, x: f32, z: f32) -> (f32, f32) {
    let (right, down) = screen_axes(yaw);
    (x * right.0 + z * right.1, x * down.0 + z * down.1)
}

fn turned_world_at_across_and_down(yaw: f32, across: f32, down: f32) -> (f32, f32) {
    let (right, below) = screen_axes(yaw);
    (
        across * right.0 + down * below.0,
        across * right.1 + down * below.1,
    )
}

pub fn grid_to_world(u: f32, v: f32) -> (f32, f32) {
    (u * CELL_SIDE, v * CELL_SIDE)
}

pub fn world_to_grid(x: f32, z: f32) -> (f32, f32) {
    (x / CELL_SIDE, z / CELL_SIDE)
}

/// The ground point the camera looks at, and how far it has zoomed: 0 is the top position
/// with the widest field of view, 1 the bottom position with the narrowest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub x: f32,
    pub z: f32,
    /// How near in it is, as the original's zoom: what its distance is divided by.
    pub zoom: f32,
    zoom_target: f32,
    /// How far it is turned about the point it looks at, in radians, and where the keys have
    /// sent it.
    pub yaw: f32,
    yaw_target: f32,
    /// Seconds left of the battle's opening sweep in.
    opening: f32,
    /// How far the map it is kept on reaches along x and along z.
    extent: (f32, f32),
    /// What a mission's script has it do: glide somewhere, circle round at so many radians a
    /// second, and come back to where it was kept.
    glide: Option<Glide>,
    /// A zoom a script asks for: from how near in to how near, over so many seconds, and how
    /// many have gone.
    zooming: Option<(f32, f32, f32, f32)>,
    circling: f32,
    kept: Option<(f32, f32, f32)>,
}

/// A glide of the camera, as a mission's script asks for one: from where it looks and how it
/// is turned to where and how, over so many seconds, easing in and out as a pan does or at
/// one pace as a scroll does.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glide {
    from: (f32, f32, f32),
    to: (f32, f32, f32),
    seconds: f32,
    gone: f32,
    eased: bool,
}

impl Camera {
    /// Looking at the middle of the biggest map from the top position.
    pub fn centered() -> Self {
        let side = MOST_CELLS as f32 * CELL_SIDE;
        Self::centered_on((side, side))
    }

    /// Looking at the middle of a map reaching this far along x and z, as the original's
    /// camera usually does.
    pub fn centered_on(extent: (f32, f32)) -> Self {
        let yaw = DEFAULT_ANGLE_DEGREES.to_radians();
        Camera {
            x: extent.0 / 2.0,
            z: extent.1 / 2.0,
            zoom: DEFAULT_ZOOM,
            zoom_target: DEFAULT_ZOOM,
            yaw,
            yaw_target: yaw,
            opening: 0.0,
            extent,
            glide: None,
            zooming: None,
            circling: 0.0,
            kept: None,
        }
    }

    /// Where this one looks, turned and zoomed as it is, with nothing a script had it do.
    pub fn still(&self) -> Self {
        Camera {
            zoom: self.zoom_target,
            yaw: self.yaw_target,
            opening: 0.0,
            glide: None,
            zooming: None,
            circling: 0.0,
            kept: None,
            ..*self
        }
    }

    /// Starts the sweep a battle opens with: far out and turned back, gliding in to the usual
    /// view.
    pub fn open(&mut self) {
        self.opening = START_SECONDS;
        self.zoom = START_ZOOM;
        self.yaw = self.yaw_target - START_SPIN_DEGREES.to_radians();
    }

    /// Positive notches zoom in.
    pub fn zoom_by(&mut self, notches: f32) {
        let step = notches * ZOOM_PER_NOTCH * (MAX_ZOOM - MIN_ZOOM);
        self.zoom_target = (self.zoom_target + step).clamp(MIN_ZOOM, MAX_ZOOM);
    }

    /// Zooms in by this factor, as fingers spread apart on a trackpad, or out below 1.
    pub fn magnify(&mut self, factor: f32) {
        self.zoom_target = (self.zoom_target * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if self.opening <= 0.0 {
            self.zoom = self.zoom_target;
        }
    }

    /// Turns the camera about the point it looks at by this many radians, as fingers turn on
    /// a trackpad: the ground goes round the other way.
    pub fn turn(&mut self, radians: f32) {
        self.yaw_target += radians;
        if self.opening <= 0.0 {
            self.yaw = self.yaw_target;
        }
    }

    /// Turns the camera a step, as a key does, to the left for less than nothing.
    pub fn turn_step(&mut self, way: f32) {
        self.yaw_target += way * TURN_PER_PRESS_DEGREES.to_radians();
    }

    /// Back to the usual turn, the short way round, and the usual zoom.
    pub fn reset(&mut self) {
        let usual = DEFAULT_ANGLE_DEGREES.to_radians();
        let turns = ((self.yaw - usual) / TAU).round();
        self.yaw_target = usual + turns * TAU;
        self.zoom_target = DEFAULT_ZOOM;
    }

    /// One frame of the camera gliding towards where the wheel and keys left it, or of the
    /// battle's opening sweep.
    pub fn ease_zoom(&mut self, dt: f32) {
        if self.opening > 0.0 {
            self.opening = (self.opening - dt).max(0.0);
            let done = 1.0 - self.opening / START_SECONDS;
            let eased = done * done * (3.0 - 2.0 * done);
            let spin = START_SPIN_DEGREES.to_radians() * (1.0 - eased);
            self.zoom = START_ZOOM + (self.zoom_target - START_ZOOM) * eased;
            self.yaw = self.yaw_target - spin;
            return;
        }
        let share = 1.0 - (-ZOOM_EASING * dt).exp();
        self.zoom += (self.zoom_target - self.zoom) * share;
        self.yaw += (self.yaw_target - self.yaw) * share;
        if (self.zoom_target - self.zoom).abs() < 0.001 {
            self.zoom = self.zoom_target;
        }
        if (self.yaw_target - self.yaw).abs() < 0.0005 {
            self.yaw = self.yaw_target;
        }
    }

    /// Keeps where it looks and how it is turned, to glide back to.
    pub fn keep(&mut self) {
        self.kept = Some((self.x, self.z, self.yaw_target));
    }

    /// Glides to look at a place over so many seconds, turned as it is.
    pub fn glide_to(&mut self, (x, z): (f32, f32), seconds: f32) {
        self.glide((x, z, self.yaw_target), seconds, true);
    }

    /// Slides to look at a place over so many seconds at one pace, turned and zoomed as it is.
    pub fn scroll_to(&mut self, (x, z): (f32, f32), seconds: f32) {
        self.glide((x, z, self.yaw_target), seconds, false);
    }

    /// Zooms at one rate over so many seconds to this share of the way from farthest out to
    /// nearest in, as a script asks in hundredths.
    pub fn zoom_to(&mut self, share: f32, seconds: f32) {
        self.opening = 0.0;
        self.yaw = self.yaw_target;
        let to = MIN_ZOOM + share.clamp(0.0, 1.0) * (MAX_ZOOM - MIN_ZOOM);
        self.zooming = Some((self.zoom_target, to, seconds, 0.0));
    }

    /// Whether it is gliding somewhere, or sliding, as a script had it.
    pub fn is_panning(&self) -> bool {
        self.glide.is_some_and(|glide| glide.eased)
    }

    pub fn is_scrolling(&self) -> bool {
        self.glide.is_some_and(|glide| !glide.eased)
    }

    /// Whether it is circling round where it looks.
    pub fn is_spinning(&self) -> bool {
        self.circling != 0.0
    }

    /// Stops circling and glides back to where it was kept over so many seconds, turning back
    /// the short way round.
    pub fn glide_back(&mut self, seconds: f32) {
        self.circling = 0.0;
        if let Some((x, z, yaw)) = self.kept {
            let turns = ((self.yaw_target - yaw) / TAU).round();
            self.glide((x, z, yaw + turns * TAU), seconds, true);
        }
    }

    fn glide(&mut self, to: (f32, f32, f32), seconds: f32, eased: bool) {
        self.opening = 0.0;
        self.zoom = self.zoom_target;
        self.yaw = self.yaw_target;
        let from = (self.x, self.z, self.yaw_target);
        self.glide = Some(Glide {
            from,
            to,
            seconds,
            gone: 0.0,
            eased,
        });
    }

    /// Circles round the point it looks at, this many radians a second; none stops it.
    pub fn circle(&mut self, radians_per_second: f32) {
        self.circling = radians_per_second;
    }

    /// One frame of what a mission's script has the camera do.
    pub fn play(&mut self, dt: f32) {
        if let Some(mut glide) = self.glide.take() {
            glide.gone += dt;
            let done = if glide.seconds > 0.0 {
                (glide.gone / glide.seconds).min(1.0)
            } else {
                1.0
            };
            let eased = if glide.eased {
                done * done * (3.0 - 2.0 * done)
            } else {
                done
            };
            let between = |from: f32, to: f32| from + (to - from) * eased;
            let (from, to) = (glide.from, glide.to);
            self.look_at(between(from.0, to.0), between(from.1, to.1));
            self.yaw_target = between(from.2, to.2);
            self.yaw = self.yaw_target;
            if done < 1.0 {
                self.glide = Some(glide);
            }
        }
        if let Some((from, to, seconds, gone)) = self.zooming.take() {
            let gone = gone + dt;
            let done = if seconds > 0.0 {
                (gone / seconds).min(1.0)
            } else {
                1.0
            };
            self.zoom_target = from + (to - from) * done;
            self.zoom = self.zoom_target;
            if done < 1.0 {
                self.zooming = Some((from, to, seconds, gone));
            }
        }
        if self.circling != 0.0 {
            self.yaw_target += self.circling * dt;
            self.yaw = self.yaw_target;
        }
    }

    /// A point on the ground as how far across the screen and down it, as it is turned.
    pub fn across_and_down(&self, x: f32, z: f32) -> (f32, f32) {
        turned_across_and_down(self.yaw, x, z)
    }

    /// The world point that is this far across the screen and down it, as it is turned.
    pub fn world_at_across_and_down(&self, across: f32, down: f32) -> (f32, f32) {
        turned_world_at_across_and_down(self.yaw, across, down)
    }

    /// Centers the view on a world point, kept on the map.
    pub fn look_at(&mut self, x: f32, z: f32) {
        (self.x, self.z) = (x, z);
        self.move_by(0.0, 0.0);
    }

    /// Moves the target, sliding along the map's edges rather than leaving it.
    fn move_by(&mut self, dx: f32, dz: f32) {
        self.x = (self.x + dx).clamp(0.0, self.extent.0);
        self.z = (self.z + dz).clamp(0.0, self.extent.1);
    }

    /// One frame of edge scrolling, `direction` given on the screen. Slower when low, so the
    /// ground crosses the screen at about the same pace from either position.
    pub fn scroll(&mut self, direction: (f32, f32), scroll_rate: i32, dt: f32) {
        let pace = self.distance() / DISTANCE;
        let distance = SCROLL_PER_RATE * scroll_rate as f32 * pace * dt;
        let (dx, dz) =
            self.world_at_across_and_down(direction.0 * distance, direction.1 * distance);
        self.move_by(dx, dz);
    }

    /// How far it stands from the point it looks at.
    fn distance(self) -> f32 {
        DISTANCE / self.zoom.max(0.01)
    }

    /// How far it looks down below the horizon, in radians. As GAME.EXE's camera (0x5324f0)
    /// it tilts with the zoom, by what its distance is multiplied by: from the least tilt near
    /// in to the usual one at the usual zoom, and on to the most far out. While a battle opens
    /// it looks from straight down to that tilt as it comes in (0x531f6a).
    fn tilt(self) -> f32 {
        let times = |zoom: f32| 1.0 / zoom.max(0.01);
        let (least, usual, most) = (
            MIN_TILT_DEGREES.to_radians(),
            TILT_DEGREES.to_radians(),
            MAX_TILT_DEGREES.to_radians(),
        );
        let zoomed = |zoom: f32| {
            let (near, usual_times, far) = (times(MAX_ZOOM), times(DEFAULT_ZOOM), times(MIN_ZOOM));
            let times = times(zoom).clamp(near, far);
            if times < usual_times {
                least + (usual - least) * (times - near) / (usual_times - near)
            } else {
                usual + (most - usual) * (times - usual_times) / (far - usual_times)
            }
        };
        let landing = zoomed(self.zoom_target);
        if self.opening > 0.0 {
            let (start, end) = (times(START_ZOOM), times(self.zoom_target));
            let still = ((times(self.zoom) - end) / (start - end)).clamp(0.0, 1.0);
            return landing + (std::f32::consts::FRAC_PI_2 - landing) * still;
        }
        zoomed(self.zoom)
    }
}

/// The focal lengths across and down for a screen this big, as the original's projection has
/// them: across from its focal length, down from the angle across scaled to the screen.
fn focal_lengths(width: f32, height: f32) -> (f32, f32) {
    let (width, height) = (width.max(1.0), height.max(1.0));
    let across = width * FOCAL_PER_WIDTH;
    let half_across = (width / 2.0 / across).atan();
    let half_down = half_across * height / width;
    (across, height / 2.0 / half_down.tan())
}

/// A camera pose ready for projecting, for one frame on one screen.
pub struct View {
    position: [f32; 3],
    /// Which ways on the ground the screen's right and its bottom are, as (x, z).
    right: (f32, f32),
    down: (f32, f32),
    /// Unit vectors in the plane of up and the screen's bottom on the ground: the camera never
    /// rolls.
    forward: [f32; 2],
    up: [f32; 2],
    /// How many pixels across and down a point one unit aside sees at one unit deep.
    focal: (f32, f32),
    center: (f32, f32),
}

impl View {
    pub fn new(camera: Camera, width: f32, height: f32) -> Self {
        let (sin, cos) = camera.tilt().sin_cos();
        let (altitude, back) = (camera.distance() * sin, camera.distance() * cos);
        let (right, down) = screen_axes(camera.yaw);
        View {
            position: [camera.x + down.0 * back, altitude, camera.z + down.1 * back],
            right,
            down,
            forward: [-sin, -cos],
            up: [cos, -sin],
            focal: focal_lengths(width, height),
            center: (width / 2.0, height / 2.0),
        }
    }

    /// The way along the ground from the camera to what it looks at, as (x, z).
    pub fn away(&self) -> (f32, f32) {
        (-self.down.0, -self.down.1)
    }

    /// What the backend places the world with, by columns. It lands on the same pixels as
    /// `project`, with depth from 0 at the near limit to 1 at the far one.
    pub fn matrix(&self) -> [f32; 16] {
        let (sx, sy) = (self.focal.0 / self.center.0, self.focal.1 / self.center.1);
        let [px, py, pz] = self.position;
        let (a, b) = depth_terms();
        let [f0, f1] = self.forward;
        let [u0, u1] = self.up;
        let (r0, r1) = self.right;
        let (d0, d1) = self.down;
        let side = r0 * px + r1 * pz;
        let back = d0 * px + d1 * pz;
        let along = f0 * py + f1 * back;
        [
            sx * r0,
            sy * u1 * d0,
            a * f1 * d0,
            f1 * d0,
            0.0,
            sy * u0,
            a * f0,
            f0,
            sx * r1,
            sy * u1 * d1,
            a * f1 * d1,
            f1 * d1,
            -sx * side,
            -sy * (u0 * py + u1 * back),
            -a * along + b,
            -along,
        ]
    }

    /// `matrix` with everything as it looks in a mirror lying at this height: what is above
    /// it as far below it.
    pub fn mirror_matrix(&self, height: f32) -> [f32; 16] {
        let mut matrix = self.matrix();
        for row in 0..4 {
            matrix[12 + row] += 2.0 * height * matrix[4 + row];
            matrix[4 + row] = -matrix[4 + row];
        }
        matrix
    }

    /// The depth the backend gives a world point, or `None` behind the camera.
    pub fn project_deep(&self, x: f32, y: f32, z: f32) -> Option<(f32, f32, f32)> {
        let (side, up, depth) = self.relative(x, y, z);
        let (a, b) = depth_terms();
        (depth >= NEAR).then(|| {
            let (px, py) = self.to_screen(side, up, depth);
            (px, py, a + b / depth)
        })
    }

    /// The part of the sand plane the screen shows, as (least x, least z, most x, most z), or
    /// `None` if the view reaches past the horizon.
    pub fn ground_seen(&self, width: f32, height: f32) -> Option<(f32, f32, f32, f32)> {
        let corners = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)];
        let mut seen = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (px, py) in corners {
            let (x, z) = self.ground_at(px, py)?;
            seen = (seen.0.min(x), seen.1.min(z), seen.2.max(x), seen.3.max(z));
        }
        Some(seen)
    }

    /// The world as the sun sees it, by columns: over what the camera sees, in steps of the
    /// shadow map's pixels so that shadows do not crawl as the camera moves.
    pub fn sun_matrix(
        &self,
        focus: (f32, f32),
        sun: [f32; 3],
        width: f32,
        height: f32,
    ) -> [f32; 16] {
        /// The pixels across the backend's shadow map.
        const SHADOW_MAP: f32 = 4096.0;
        const MOST_REACH: f32 = 4073.0;
        const ROOM: f32 = 362.0;
        /// How far along the sun's rays it takes in.
        const THROUGH: f32 = 4073.0;
        let reach = self.ground_seen(width, height).map_or(MOST_REACH, |seen| {
            let far_x = (seen.0 - focus.0).abs().max((seen.2 - focus.0).abs());
            let far_z = (seen.1 - focus.1).abs().max((seen.3 - focus.1).abs());
            (far_x.hypot(far_z) + ROOM).min(MOST_REACH)
        });
        // In whole steps, so that it does not change size with every small move.
        let reach = (reach / 181.0).ceil() * 181.0;
        let sun = unit_vector(sun);
        let right = unit_vector(cross([0.0, 0.0, 1.0], sun));
        let up = cross(sun, right);
        let texel = reach * 2.0 / SHADOW_MAP;
        let focus = [focus.0, 0.0, focus.1];
        let snap = |value: f32| (value / texel).round() * texel;
        let (x, y) = (snap(dot(focus, right)), snap(dot(focus, up)));
        let along = dot(focus, sun);
        let depth = -0.5 / THROUGH;
        [
            right[0] / reach,
            up[0] / reach,
            sun[0] * depth,
            0.0,
            right[1] / reach,
            up[1] / reach,
            sun[1] * depth,
            0.0,
            right[2] / reach,
            up[2] / reach,
            sun[2] * depth,
            0.0,
            -x / reach,
            -y / reach,
            0.5 - along * depth,
            1.0,
        ]
    }

    pub fn position(&self) -> [f32; 3] {
        self.position
    }

    /// A world point seen from the camera: how far to the side, how far up, and how deep.
    fn relative(&self, x: f32, y: f32, z: f32) -> (f32, f32, f32) {
        let [px, py, pz] = self.position;
        let (dx, rel_y, dz) = (x - px, y - py, z - pz);
        let side = dx * self.right.0 + dz * self.right.1;
        let back = dx * self.down.0 + dz * self.down.1;
        let up = rel_y * self.up[0] + back * self.up[1];
        (side, up, rel_y * self.forward[0] + back * self.forward[1])
    }

    fn to_screen(&self, side: f32, up: f32, depth: f32) -> (f32, f32) {
        (
            self.center.0 + self.focal.0 * side / depth,
            self.center.1 - self.focal.1 * up / depth,
        )
    }

    /// How many pixels a ball of this radius spans from its middle on the screen, if any of it
    /// is on the screen.
    pub fn ball_on_screen(&self, (x, y, z): (f32, f32, f32), radius: f32) -> Option<f32> {
        let (side, up, depth) = self.relative(x, y, z);
        if depth + radius < NEAR {
            return None;
        }
        let depth = depth.max(NEAR);
        let (px, py) = self.to_screen(side, up, depth);
        let pixels = self.focal.0.max(self.focal.1) * radius / depth;
        let (width, height) = (self.center.0 * 2.0, self.center.1 * 2.0);
        let on = px + pixels >= 0.0
            && px - pixels <= width
            && py + pixels >= 0.0
            && py - pixels <= height;
        on.then_some(pixels)
    }

    /// A world point's place on screen; `None` if it is behind the camera.
    pub fn project(&self, x: f32, y: f32, z: f32) -> Option<(f32, f32)> {
        let (side, up, depth) = self.relative(x, y, z);
        (depth >= NEAR).then(|| self.to_screen(side, up, depth))
    }

    /// A straight line on the sand plane as it appears on screen, cut where it passes behind
    /// the camera; `None` if all of it is behind.
    pub fn project_ground_line(
        &self,
        a: (f32, f32),
        b: (f32, f32),
    ) -> Option<((f32, f32), (f32, f32))> {
        let depth = |point: (f32, f32)| self.relative(point.0, 0.0, point.1).2;
        let (depth_a, depth_b) = (depth(a), depth(b));
        // Just in front of the limit, so that rounding cannot put a cut end behind it.
        let limit = NEAR + 0.4525;
        if depth_a < limit && depth_b < limit {
            return None;
        }
        let cut = |behind: (f32, f32), ahead: (f32, f32), d_behind: f32, d_ahead: f32| {
            let t = (limit - d_behind) / (d_ahead - d_behind);
            (
                behind.0 + (ahead.0 - behind.0) * t,
                behind.1 + (ahead.1 - behind.1) * t,
            )
        };
        let from = if depth_a < limit {
            cut(a, b, depth_a, depth_b)
        } else {
            a
        };
        let to = if depth_b < limit {
            cut(b, a, depth_b, depth_a)
        } else {
            b
        };
        Some((
            self.project(from.0, 0.0, from.1)?,
            self.project(to.0, 0.0, to.1)?,
        ))
    }

    /// Like `project`, but a point behind the camera lands far off the screen's bottom edge
    /// on its own side, which is enough for drawing lines towards it.
    pub fn project_clamped(&self, x: f32, y: f32, z: f32) -> (f32, f32) {
        let (side, up, depth) = self.relative(x, y, z);
        self.to_screen(side, up, depth.max(NEAR))
    }

    /// The world (x, z) on the land itself under a screen point, up on what stands high too.
    pub fn land_at(&self, terrain: &Terrain, screen_x: f32, screen_y: f32) -> Option<(f32, f32)> {
        // Down the ray from over the highest ground, the first place it is at or under the
        // ground there, then narrowed down: what it meets first, a deck's edge over a void too.
        const STEP: f32 = 4.0;
        let (low, high) = terrain.span();
        let under = |y: f32| {
            let at = self.plane_at(screen_x, screen_y, y)?;
            Some((at, terrain.height_at(at.0, at.1) >= y))
        };
        let mut above = high + STEP;
        under(above)?;
        let mut y = high;
        while y > low - STEP {
            let (at, hit) = under(y)?;
            if hit {
                let mut below = y;
                let mut found = at;
                for _ in 0..8 {
                    let middle = (above + below) / 2.0;
                    let (at, hit) = under(middle)?;
                    if hit {
                        (below, found) = (middle, at);
                    } else {
                        above = middle;
                    }
                }
                return Some(found);
            }
            above = y;
            y -= STEP;
        }
        self.ground_at(screen_x, screen_y)
    }

    /// The world (x, z) on the sand plane under a screen point; `None` above the horizon.
    pub fn ground_at(&self, screen_x: f32, screen_y: f32) -> Option<(f32, f32)> {
        self.plane_at(screen_x, screen_y, 0.0)
    }

    /// The world (x, z) at some height under a screen point; `None` above the horizon.
    fn plane_at(&self, screen_x: f32, screen_y: f32, height: f32) -> Option<(f32, f32)> {
        let side = (screen_x - self.center.0) / self.focal.0;
        let lift = (self.center.1 - screen_y) / self.focal.1;
        let ray_y = self.forward[0] + lift * self.up[0];
        let ray_back = self.forward[1] + lift * self.up[1];
        if ray_y >= 0.0 {
            return None;
        }
        let [px, py, pz] = self.position;
        let t = (height - py) / ray_y;
        let (side, back) = (side * t, ray_back * t);
        Some((
            px + self.right.0 * side + self.down.0 * back,
            pz + self.right.1 * side + self.down.1 * back,
        ))
    }

    /// Where the screen's corners fall on the ground, clockwise from the top left. The far
    /// edge is the wider one, so this is the view's true trapezium rather than a rectangle.
    pub fn ground_corners(&self) -> Option<[(f32, f32); 4]> {
        let (right, bottom) = (self.center.0 * 2.0, self.center.1 * 2.0);
        Some([
            self.ground_at(0.0, 0.0)?,
            self.ground_at(right, 0.0)?,
            self.ground_at(right, bottom)?,
            self.ground_at(0.0, bottom)?,
        ])
    }
}

/// How far across the map shows on the minimap, turned as the camera turns it: the square a
/// map reaching this far along x and z fits in, as a diamond.
pub fn minimap_span((width, height): (f32, f32)) -> f32 {
    (width + height) * FRAC_1_SQRT_2
}

/// A world point's place on a minimap square showing a map reaching this far, turned as the
/// camera turns it: the map's first corner at the top.
pub fn world_to_minimap(
    (x, y, size): (f32, f32, f32),
    extent: (f32, f32),
    world_x: f32,
    world_z: f32,
) -> (f32, f32) {
    let scale = size / minimap_span(extent);
    let across = (world_x - world_z) * FRAC_1_SQRT_2 + extent.1 * FRAC_1_SQRT_2;
    let down = (world_x + world_z) * FRAC_1_SQRT_2;
    (x + across * scale, y + down * scale)
}

/// The world point under a minimap position, or `None` outside the minimap's square.
pub fn minimap_to_world(
    (x, y, size): (f32, f32, f32),
    extent: (f32, f32),
    px: f32,
    py: f32,
) -> Option<(f32, f32)> {
    if px < x || px >= x + size || py < y || py >= y + size {
        return None;
    }
    let scale = minimap_span(extent) / size;
    let across = (px - x) * scale - extent.1 * FRAC_1_SQRT_2;
    let down = (py - y) * scale;
    Some((
        (across + down) * FRAC_1_SQRT_2,
        (down - across) * FRAC_1_SQRT_2,
    ))
}

/// The part of a segment inside a square, if any.
pub fn clip_to_square(
    a: (f32, f32),
    b: (f32, f32),
    (x, y, size): (f32, f32, f32),
) -> Option<((f32, f32), (f32, f32))> {
    clip_to_rect(a, b, (x, y, size, size))
}

/// The part of a segment inside a rectangle, if any (Liang-Barsky).
pub fn clip_to_rect(
    a: (f32, f32),
    b: (f32, f32),
    (x, y, width, height): (f32, f32, f32, f32),
) -> Option<((f32, f32), (f32, f32))> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    for (delta, distance) in [
        (-dx, a.0 - x),
        (dx, x + width - a.0),
        (-dy, a.1 - y),
        (dy, y + height - a.1),
    ] {
        if delta == 0.0 {
            if distance < 0.0 {
                return None;
            }
        } else if delta < 0.0 {
            from = from.max(distance / delta);
        } else {
            to = to.min(distance / delta);
        }
    }
    (from <= to).then_some((
        (a.0 + dx * from, a.1 + dy * from),
        (a.0 + dx * to, a.1 + dy * to),
    ))
}

/// Which way the cursor pushes the camera on the screen, with length 1 or 0. Corners push
/// diagonally.
pub fn edge_direction(mouse: (f32, f32), width: f32, height: f32) -> (f32, f32) {
    let margin = EDGE_MARGIN * crate::menu::ui_scale(height);
    let push = |position: f32, size: f32| {
        if position <= margin {
            -1.0
        } else if position >= size - 1.0 - margin {
            1.0
        } else {
            0.0
        }
    };
    let (dx, dz) = (push(mouse.0, width), push(mouse.1, height));
    let length = f32::hypot(dx, dz);
    if length > 0.0 {
        (dx / length, dz / length)
    } else {
        (0.0, 0.0)
    }
}

/// How far apart along a line the ground is looked at.
const LINE_STEP: f32 = 9.051;
/// How far in from the map's edges its land darkens, down to black at them: a square, our
/// guess, as the disc gives no figure.
const EDGE_FADE: f32 = CELL_SIDE;

/// How far into what is seen now and what was ever seen a place lies, for a corner of the
/// ground to be shaded by: all clear with no fog.
pub fn fog_at(fog: Option<&Fog>, x: f32, z: f32) -> [f32; 2] {
    fog.map_or(crate::platform::FOG_CLEAR, |fog| fog.edges_at(x, z))
}

// What of this goes into a saved game: see `crate::save`.
crate::save::saved! {
    struct Camera { x, z, zoom, zoom_target, yaw, yaw_target, opening, extent, glide, zooming, circling, kept }
    struct Glide { from, to, seconds, gone, eased }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn the_player_starts_at_the_entrance_from_where_the_attack_comes_and_the_computer_at_default() {
        let map = Terrain::blank(64, 64)
            .with_entrance(6, (100.0, 0.0))
            .with_entrance(11, (0.0, 900.0))
            .with_point(PRIMARY_BASE, (1500.0, 1500.0))
            .with_point(PRIMARY_BASE, (300.0, 1800.0))
            .with_point(DEFAULT_BASE, (1800.0, 200.0));
        assert_eq!(map.entrance_from(11), Some((0.0, 900.0)));
        assert_eq!(map.player_start(Some(11)), Some((0.0, 900.0)));
        // From a territory with no entrance here, or none at all, the first entrance.
        assert_eq!(map.player_start(Some(3)), Some((100.0, 0.0)));
        assert_eq!(map.player_start(None), Some((100.0, 0.0)));
        assert_eq!(map.computer_start(None), Some((1800.0, 200.0)));
        // By a base kept from before, at the place for a base nearest it.
        assert_eq!(
            map.computer_start(Some((350.0, 1700.0))),
            Some((300.0, 1800.0))
        );
        assert_eq!(Terrain::blank(64, 64).player_start(Some(1)), None);
    }

    #[test]
    fn the_land_fades_smoothly_to_black_at_the_maps_edges() {
        let terrain = Terrain::blank(64, 112);
        let light = |x, z| terrain.edge_light([x, terrain.height_at(x, z), z]);
        assert_eq!(light(1024.0, 1792.0), 1.0, "in the middle");
        assert_eq!(light(1024.0, EDGE_FADE), 1.0);
        for edge in [
            light(0.0, 1792.0),
            light(2048.0, 1792.0),
            light(1024.0, 3584.0),
        ] {
            assert_eq!(edge, 0.0, "at an edge");
        }
        let steps: Vec<f32> = (0..=16)
            .map(|n| light(n as f32 * EDGE_FADE / 16.0, 1792.0))
            .collect();
        assert!(
            steps
                .windows(2)
                .all(|pair| pair[1] > pair[0] && pair[1] - pair[0] < 0.15)
        );
    }

    #[test]
    fn a_rock_standing_by_the_maps_edge_is_as_light_as_the_ground_behind_it() {
        let terrain = Terrain::blank(64, 112);
        let (x, z) = (1024.0, 3584.0 - EDGE_FADE / 4.0);
        let ground = terrain.height_at(x, z);
        let light = |z, above| terrain.edge_light([x, ground + above, z]);
        for above in [EDGE_FADE / 4.0, EDGE_FADE / 2.0, EDGE_FADE] {
            assert_eq!(light(z, above), light(z - above, 0.0), "{above} up");
        }
        assert_eq!(light(z, -EDGE_FADE), light(z, 0.0), "under the ground");
    }

    const W: f32 = 2880.0;
    const H: f32 = 1800.0;

    /// The camera this share of the way from as far out as it zooms, at 0, to as near in, at 1.
    fn at_zoom(share: f32) -> Camera {
        let mut camera = Camera::centered();
        camera.zoom = MIN_ZOOM + (MAX_ZOOM - MIN_ZOOM) * share;
        camera.zoom_target = camera.zoom;
        camera
    }

    /// The camera's pitch below the horizon, in degrees.
    fn pitch(camera: Camera) -> f32 {
        let view = View::new(camera, W, H);
        (-view.forward[0]).atan2(-view.forward[1]).to_degrees()
    }

    fn through(matrix: [f32; 16], (x, y, z): (f32, f32, f32)) -> (f32, f32, f32) {
        let row = |i: usize| matrix[i] * x + matrix[4 + i] * y + matrix[8 + i] * z + matrix[12 + i];
        let w = row(3);
        (
            (row(0) / w + 1.0) / 2.0 * W,
            (1.0 - row(1) / w) / 2.0 * H,
            row(2) / w,
        )
    }

    fn near(a: f32, b: f32, by: f32) -> bool {
        (a - b).abs() < by
    }

    /// A map's file as the original writes one: its version, the length of its parts, and
    /// the parts, with nothing of its shape after them.
    fn map_file(
        width: u32,
        height: u32,
        grounds: &[u8],
        spice: &[u8],
        bases: &[(f64, f64)],
    ) -> Vec<u8> {
        let mut parts = Vec::new();
        let mut part = |tag: u32, data: &[u8]| {
            parts.extend(tag.to_le_bytes());
            parts.extend((data.len() as u32).to_le_bytes());
            parts.extend(data);
        };
        let size: Vec<u8> = [width, height]
            .iter()
            .flat_map(|n| n.to_le_bytes())
            .collect();
        part(SIZE, &size);
        let heights: Vec<u8> = (0..(width + 1) * (height + 1))
            .flat_map(|n| (n as f32).to_le_bytes())
            .collect();
        part(HEIGHTS, &heights);
        part(GROUNDS, grounds);
        part(SPICE, spice);
        let name = |name: &[u8]| {
            let mut field = name.to_vec();
            field.resize(AREA_NAME, 0);
            field
        };
        let mut areas = 2u32.to_le_bytes().to_vec();
        areas.extend(name(b"Mission"));
        areas.extend(0u32.to_le_bytes());
        areas.extend(name(BASES));
        areas.extend(2u32.to_le_bytes());
        for (list, points) in [
            (&b"Primary"[..], &bases[1..]),
            (&b"Default"[..], &bases[..1]),
        ] {
            areas.extend(name(list));
            areas.extend((points.len() as u32).to_le_bytes());
            for &(x, z) in points {
                areas.extend((-1i32).to_le_bytes());
                areas.extend(x.to_le_bytes());
                areas.extend(z.to_le_bytes());
            }
        }
        part(AREAS, &areas);
        let mut file = 1u32.to_le_bytes().to_vec();
        file.extend((parts.len() as u32).to_le_bytes());
        file.extend(parts);
        file
    }

    #[test]
    fn a_map_is_read_as_the_original_keeps_it() {
        // Three columns and two rows: rock, cliff, sand, then ramp, spice-laden sand, map edge.
        let file = map_file(
            3,
            2,
            &[1, 2, 0, 7, 0, 6],
            &[0, 0, 0, 0, 255, 0],
            &[(16.0, 48.0), (80.0, 16.0)],
        );
        let terrain = Terrain::read(&file, None).unwrap();
        assert_eq!(terrain.cells(), (3, 2));
        assert_eq!(terrain.extent(), (96.0, 64.0));
        assert_eq!(terrain.ground_at(16.0, 16.0), Ground::Rock);
        assert_eq!(terrain.ground_at(48.0, 16.0), Ground::Cliff);
        assert_eq!(terrain.ground_at(16.0, 48.0), Ground::Ramp);
        assert_eq!(terrain.ground_at(80.0, 48.0), Ground::MapEdge);
        assert!(terrain.is_rock(16.0, 16.0) && !terrain.is_rock(80.0, 16.0));
        assert!(!terrain.can_walk(48.0, 16.0) && terrain.can_walk(80.0, 16.0));
        assert!(terrain.has_substance(48.0, 48.0) && !terrain.has_substance(16.0, 48.0));
        assert_eq!(
            terrain.starts(),
            [(80.0, 16.0), (16.0, 48.0)],
            "its primary bases, then its default"
        );
        assert_eq!(terrain.height_at(32.0, 0.0), 1.0, "heights go row by row");
        assert_eq!(terrain.height_at(0.0, 32.0), 4.0);
        assert_eq!(terrain.height_at(16.0, 0.0), 0.5, "and between them");
    }

    #[test]
    fn a_route_goes_around_cliff_and_there_is_none_through_it() {
        let terrain = Terrain::blank(40, 40).with_ground(Ground::Cliff, (20, 0), (1, 30));
        let (from, to) = (
            (10.0 * CELL_SIDE, 10.0 * CELL_SIDE),
            (30.0 * CELL_SIDE, 10.0 * CELL_SIDE),
        );
        assert!(!terrain.line_is_clear(Going::OnFoot, from, to));
        let next = terrain.next_on_route(Going::OnFoot, from, to).unwrap();
        assert!(
            next.1 > 29.0 * CELL_SIDE,
            "down past the end of the cliff: {next:?}"
        );
        let walled = terrain.with_ground(Ground::Cliff, (20, 30), (1, 10));
        assert_eq!(walled.next_on_route(Going::OnFoot, from, to), None);
    }

    #[test]
    fn a_lone_square_walled_round_joins_no_ground_and_nobody_is_put_on_it() {
        // A crate's top: one open square with cliff all round, in a wall across the map.
        let terrain = Terrain::blank(40, 40)
            .with_ground(Ground::Cliff, (19, 0), (3, 40))
            .with_ground(Ground::Rock, (20, 20), (1, 1));
        let middle = |u: f32, v: f32| ((u + 0.5) * CELL_SIDE, (v + 0.5) * CELL_SIDE);
        let (west, east, top) = (middle(5.0, 5.0), middle(30.0, 5.0), middle(20.0, 20.0));
        assert!(terrain.joins(Going::OnFoot, west, middle(10.0, 30.0)));
        assert!(
            !terrain.joins(Going::OnFoot, west, east),
            "the wall between"
        );
        assert!(terrain.can_go(Going::OnFoot, top.0, top.1));
        assert!(!terrain.joins(Going::OnFoot, top, west));
        let off = terrain.nearest_walkable(Going::OnFoot, top).unwrap();
        assert!(off != top && terrain.joins(Going::OnFoot, off, off));
        assert!(terrain.joins(Going::Flying, west, east));
    }

    #[test]
    fn infantry_climb_the_stairs_of_their_rock_that_machines_drive_around() {
        let terrain = Terrain::blank(40, 40).with_ground(Ground::InfRock, (20, 0), (1, 30));
        let (from, to) = (
            (10.0 * CELL_SIDE, 10.0 * CELL_SIDE),
            (30.0 * CELL_SIDE, 10.0 * CELL_SIDE),
        );
        assert!(terrain.line_is_clear(Going::OnFoot, from, to));
        assert!(!terrain.line_is_clear(Going::Driving, from, to));
        let next = terrain.next_on_route(Going::Driving, from, to).unwrap();
        assert!(next.1 > 29.0 * CELL_SIDE, "around the end: {next:?}");
        let (x, z) = (20.5 * CELL_SIDE, 10.0 * CELL_SIDE);
        assert!(terrain.can_go(Going::OnFoot, x, z) && !terrain.can_walk(x, z));
    }

    #[test]
    fn a_maps_objects_are_read_by_name_square_facing_and_owner() {
        let mut part = 3u32.to_le_bytes().to_vec();
        for (name, column, owner, row, facing) in [
            ("HKWall", 89u16, 1u16, 27u32, 0u32),
            ("INBarrel2", 85, 3, 15, 3),
            ("ATFactoryFrigate", 51, 2, 66, 1),
        ] {
            part.extend(name.as_bytes());
            part.push(0);
            part.extend(column.to_le_bytes());
            part.extend(owner.to_le_bytes());
            part.extend(row.to_le_bytes());
            part.extend(facing.to_le_bytes());
        }
        let objects = map_objects(&part);
        assert_eq!(objects.len(), 3);
        assert_eq!(objects[1].name, "INBarrel2");
        assert_eq!((objects[1].cell, objects[1].facing), ((85, 15), 3));
        let owners: Vec<_> = objects.iter().map(|o| o.owner).collect();
        // The Atreides' Heighliner's frigates are nobody's, not the Atreides player's.
        assert_eq!(
            owners,
            [MapOwner::Computer, MapOwner::Nobody, MapOwner::Nobody]
        );
        assert_eq!(
            map_objects(&part[..part.len() - 3]).len(),
            2,
            "a cut-off one is left out"
        );
    }

    #[test]
    fn a_map_is_lit_as_its_light_file_says_with_its_z_turned_to_ours() {
        let light = Light::read("1 1.8 1\r\n74 67 56\r\n242 178 127\r\n55 45 33\r\n").unwrap();
        let length = (1.0f32 + 1.8 * 1.8 + 1.0).sqrt();
        assert_eq!(light.sun, [1.0 / length, 1.8 / length, -1.0 / length]);
        assert_eq!(light.ambient, [74.0 / 255.0, 67.0 / 255.0, 56.0 / 255.0]);
        assert_eq!(
            light.sunlight,
            [242.0 / 255.0, 178.0 / 255.0, 127.0 / 255.0]
        );
        assert_eq!(
            light.model_ambient, light.ambient,
            "no models' sunlight: as the ground"
        );
        let light = Light::read("1 1 1\n30 30 104\n157 150 255\n20 20 70\n124 120 255\n").unwrap();
        assert_eq!(
            light.model_ambient,
            [20.0 / 255.0, 20.0 / 255.0, 70.0 / 255.0]
        );
        assert_eq!(light.model_sunlight, [124.0 / 255.0, 120.0 / 255.0, 1.0]);
        assert_eq!(Light::read("1 1\n2 2 2\n3 3 3"), None);
    }

    #[test]
    fn spice_is_found_nearest_first() {
        let rock = Terrain::blank(40, 40).with_ground(Ground::Rock, (0, 0), (40, 40));
        let terrain = rock.with_spice((30, 30), (2, 2)).with_spice((5, 5), (1, 1));
        assert_eq!(
            terrain.nearest_field((0.0, 0.0)),
            Some((5.5 * CELL_SIDE, 5.5 * CELL_SIDE))
        );
        assert_eq!(Terrain::blank(4, 4).nearest_field((0.0, 0.0)), None);
    }

    #[test]
    fn the_camera_tilts_with_the_zoom_as_the_originals_does() {
        // Its distance is multiplied by 0.8 near in, 1 at the usual zoom and 2 far out.
        let tilt_at = |zoom: f32| {
            let mut camera = Camera::centered();
            (camera.zoom, camera.zoom_target) = (zoom, zoom);
            pitch(camera)
        };
        let near_by = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(near_by(tilt_at(MAX_ZOOM), MIN_TILT_DEGREES), "near in");
        assert!(near_by(tilt_at(DEFAULT_ZOOM), TILT_DEGREES));
        assert!(near_by(tilt_at(MIN_ZOOM), MAX_TILT_DEGREES), "far out");
        // Halfway along the distance from the usual to the farthest, halfway up the tilt.
        assert!(near_by(tilt_at(1.0 / 1.5), 60.0));
        assert!(near_by(tilt_at(1.0 / 0.9), 40.0));
        assert!(
            near_by(tilt_at(0.1), MAX_TILT_DEGREES),
            "no farther than the farthest"
        );

        // A battle opens looking straight down, and comes to the usual tilt as it comes in.
        let mut camera = Camera::centered();
        camera.open();
        assert!(near_by(pitch(camera), 90.0), "{}", pitch(camera));
        let mut last = 90.0;
        for _ in 0..40 {
            camera.ease_zoom(START_SECONDS / 40.0);
            let now = pitch(camera);
            assert!(now <= last + 0.01, "{now} after {last}");
            last = now;
        }
        assert!(near_by(last, TILT_DEGREES), "{last}");
    }

    #[test]
    fn the_camera_stands_as_far_as_the_original_puts_it_looking_down_as_it_does() {
        let camera = Camera::centered();
        let view = View::new(camera, W, H);
        let [x, y, z] = view.position;
        let away = (x - camera.x).hypot(y).hypot(z - camera.z);
        assert!(near(away, DISTANCE, 0.5), "{away}");
        assert!((pitch(camera) - TILT_DEGREES).abs() < 0.01);
        let away = |camera: Camera| {
            let [x, y, z] = View::new(camera, W, H).position;
            (x - camera.x).hypot(y).hypot(z - camera.z)
        };
        let (far, near_in) = (away(at_zoom(0.0)), away(at_zoom(1.0)));
        assert!(near(far / near_in, MAX_ZOOM / MIN_ZOOM, 0.01));
        let mut camera = Camera::centered();
        camera.zoom_by(1000.0);
        camera.ease_zoom(10.0);
        assert_eq!(camera.zoom, MAX_ZOOM);
        camera.zoom_by(-1000.0);
        camera.ease_zoom(10.0);
        assert_eq!(camera.zoom, MIN_ZOOM);
    }

    #[test]
    fn a_battle_opens_far_out_and_turned_and_sweeps_in_to_the_usual_view() {
        let mut camera = Camera::centered();
        let usual = (camera.zoom, camera.yaw);
        camera.open();
        assert_eq!(camera.zoom, START_ZOOM);
        assert!(near(
            camera.yaw,
            usual.1 - START_SPIN_DEGREES.to_radians(),
            1e-5
        ));
        camera.ease_zoom(START_SECONDS / 2.0);
        assert!(camera.zoom > START_ZOOM && camera.zoom < usual.0);
        camera.ease_zoom(START_SECONDS / 2.0);
        assert_eq!((camera.zoom, camera.yaw), usual);
    }

    #[test]
    fn the_camera_turns_about_what_it_looks_at_and_back() {
        let mut camera = Camera::centered();
        let usual = camera.yaw;
        let middle = |camera: Camera| View::new(camera, W, H).ground_at(W / 2.0, H / 2.0).unwrap();
        let looked_at = middle(camera);
        camera.turn(FRAC_PI_2);
        assert!(
            near(camera.yaw, usual + FRAC_PI_2, 1e-5),
            "at once, as fingers turn"
        );
        let (x, z) = middle(camera);
        assert!(near(x, looked_at.0, 0.5) && near(z, looked_at.1, 0.5));
        // The screen's right is now where its bottom was.
        let (right, _) = screen_axes(camera.yaw);
        let (_, down) = screen_axes(usual);
        assert!(near(right.0, -down.0, 1e-5) && near(right.1, -down.1, 1e-5));
        camera.turn_step(1.0);
        camera.ease_zoom(10.0);
        let stepped = usual + FRAC_PI_2 + TURN_PER_PRESS_DEGREES.to_radians();
        assert!(near(camera.yaw, stepped, 1e-4));
        camera.reset();
        camera.ease_zoom(10.0);
        assert!(near(camera.yaw, usual, 1e-4), "the short way back");
        // A box lined up with the screen turns with it.
        let (across, down) = camera.across_and_down(100.0, 50.0);
        assert_eq!(
            camera.world_at_across_and_down(across, down).0.round(),
            100.0
        );
    }

    #[test]
    fn zooming_keeps_the_same_ground_point_at_screen_center() {
        for zoom in [0.0, 0.3, 0.5, 0.7, 1.0] {
            let camera = at_zoom(zoom);
            let (x, y) = View::new(camera, W, H)
                .project(camera.x, 0.0, camera.z)
                .unwrap();
            assert!(
                near(x, W / 2.0, 0.01) && near(y, H / 2.0, 0.01),
                "at {zoom}"
            );
        }
    }

    #[test]
    fn the_map_shows_as_a_diamond_with_its_first_corner_at_the_top() {
        let camera = Camera::centered();
        let view = View::new(camera, W, H);
        let at = |dx: f32, dz: f32| view.project(camera.x + dx, 0.0, camera.z + dz).unwrap();
        let (top, bottom) = (at(-200.0, -200.0), at(200.0, 200.0));
        let (right, left) = (at(200.0, -200.0), at(-200.0, 200.0));
        assert!(
            top.1 < right.1 && right.1 < bottom.1,
            "first corner up, last down"
        );
        assert!(near(top.0, W / 2.0, 0.5) && near(bottom.0, W / 2.0, 0.5));
        assert!(
            left.0 < W / 2.0 && W / 2.0 < right.0,
            "columns run down to the right"
        );
        assert!(near(right.1, left.1, 0.5));
    }

    #[test]
    fn ground_at_reverses_projection() {
        for zoom in [0.0, 0.5, 1.0] {
            let camera = at_zoom(zoom);
            let view = View::new(camera, W, H);
            let (x, z) = (camera.x + 226.3, camera.z - 135.8);
            let (sx, sy) = view.project(x, 0.0, z).unwrap();
            let (gx, gz) = view.ground_at(sx, sy).unwrap();
            assert!(near(gx, x, 0.4525) && near(gz, z, 0.4525), "at {zoom}");
        }
    }

    #[test]
    fn the_matrix_the_backend_gets_lands_on_the_same_pixels_and_depth_as_the_game_works_with() {
        for zoom in [0.0, 0.5, 1.0] {
            let camera = at_zoom(zoom);
            let view = View::new(camera, W, H);
            let (x, z) = (camera.x, camera.z);
            for point in [
                (x, 0.0, z),
                (x + 135.8, 90.51, z - 181.0),
                (x - 271.5, 31.68, z + 45.25),
            ] {
                let (px, py, depth) = through(view.matrix(), point);
                let (sx, sy, sd) = view.project_deep(point.0, point.1, point.2).unwrap();
                assert!(
                    near(px, sx, 0.05) && near(py, sy, 0.05),
                    "{zoom}: {px},{py} {sx},{sy}"
                );
                assert!(near(depth, sd, 1e-4), "{depth} {sd}");
                assert!(depth > 0.0 && depth < 1.0);
            }
        }
    }

    #[test]
    fn a_mirror_shows_what_is_above_it_lower_on_the_screen_and_what_is_at_it_in_place() {
        let camera = Camera::centered();
        let view = View::new(camera, W, H);
        let above = through(view.matrix(), (camera.x, 90.51, camera.z));
        let reflected = through(view.mirror_matrix(0.0), (camera.x, 90.51, camera.z));
        assert!(reflected.1 > above.1);
        let at_it = through(view.matrix(), (camera.x, 0.0, camera.z));
        let at_it_reflected = through(view.mirror_matrix(0.0), (camera.x, 0.0, camera.z));
        assert!(near(at_it.1, at_it_reflected.1, 0.01));
        // A sea lower down mirrors what is above it as far below it.
        let low = through(view.mirror_matrix(-131.0), (camera.x, 90.51, camera.z));
        let under = through(view.matrix(), (camera.x, -352.51, camera.z));
        assert!(near(low.0, under.0, 0.01) && near(low.1, under.1, 0.01));
    }

    #[test]
    fn the_sun_sees_the_camera_area_with_what_is_nearer_it_at_less_depth() {
        let camera = at_zoom(0.0);
        let view = View::new(camera, W, H);
        let sun_view = view.sun_matrix((camera.x, camera.z), SUN, W, H);
        let at = |y: f32| {
            let (x, z) = (camera.x, camera.z);
            let row = |i: usize| {
                sun_view[i] * x + sun_view[4 + i] * y + sun_view[8 + i] * z + sun_view[12 + i]
            };
            (row(0), row(1), row(2))
        };
        let (ground_x, ground_y, ground) = at(0.0);
        assert!(
            ground_x.abs() < 0.01 && ground_y.abs() < 0.01,
            "in the middle of its map"
        );
        let (_, _, high) = at(226.3);
        assert!(high < ground, "nearer the sun");
        assert!(ground > 0.0 && ground < 1.0);
    }

    #[test]
    fn scrolling_moves_the_way_the_screen_is_pushed_and_slows_as_the_view_narrows() {
        let moved = |zoom: f32, direction: (f32, f32)| {
            let mut camera = at_zoom(zoom);
            camera.scroll(direction, 5, 0.1);
            let view = View::new(at_zoom(zoom), W, H);
            let (sx, sy) = view.project(camera.x, 0.0, camera.z).unwrap();
            (sx - W / 2.0, sy - H / 2.0)
        };
        let right = moved(0.0, (1.0, 0.0));
        assert!(right.0 > 0.0 && near(right.1, 0.0, 0.5), "{right:?}");
        let down = moved(0.0, (0.0, 1.0));
        assert!(down.1 > 0.0 && near(down.0, 0.0, 0.5), "{down:?}");
        assert!(moved(1.0, (1.0, 0.0)).0 < right.0 * 2.0);
    }

    #[test]
    fn the_camera_stays_on_the_map_and_slides_along_its_edges() {
        let mut camera = Camera::centered_on((3200.0, 1600.0));
        assert_eq!(
            (camera.x, camera.z),
            (1600.0, 800.0),
            "starts in its middle"
        );
        for _ in 0..400 {
            camera.scroll((0.0, -1.0), 10, 0.1);
        }
        assert_eq!((camera.x, camera.z), (0.0, 0.0), "up into its first corner");
        for _ in 0..400 {
            camera.scroll((1.0, 0.0), 10, 0.1);
        }
        assert_eq!(
            (camera.x, camera.z),
            (3200.0, 0.0),
            "then right along its edge"
        );
        camera.look_at(-50.0, 99999.0);
        assert_eq!((camera.x, camera.z), (0.0, 1600.0));
    }

    #[test]
    fn minimap_positions_put_the_map_in_a_diamond_and_round_trip() {
        let rect = (1000.0, 100.0, 400.0);
        let extent = (3200.0, 3200.0);
        let corner = |x, z| world_to_minimap(rect, extent, x, z);
        let near_by = |(a, b): (f32, f32), (c, d): (f32, f32)| near(a, c, 0.01) && near(b, d, 0.01);
        assert!(
            near_by(corner(0.0, 0.0), (1200.0, 100.0)),
            "first corner top middle"
        );
        assert!(
            near_by(corner(3200.0, 3200.0), (1200.0, 500.0)),
            "last bottom middle"
        );
        assert!(
            near_by(corner(3200.0, 0.0), (1400.0, 300.0)),
            "first row to the right"
        );
        assert!(
            near_by(corner(0.0, 3200.0), (1000.0, 300.0)),
            "first column to the left"
        );
        let (x, z) = minimap_to_world(rect, extent, 1250.0, 260.0).unwrap();
        assert!(near_by(
            world_to_minimap(rect, extent, x, z),
            (1250.0, 260.0)
        ));
        assert_eq!(minimap_to_world(rect, extent, 999.0, 300.0), None);
        let wide = (6400.0, 3200.0);
        let (x, z) = minimap_to_world(rect, wide, 1100.0, 380.0).unwrap();
        assert!(near_by(world_to_minimap(rect, wide, x, z), (1100.0, 380.0)));
    }

    #[test]
    fn segments_clip_to_a_rectangle_and_a_square() {
        let area = (0.0, 0.0, 20.0, 10.0);
        assert_eq!(
            clip_to_rect((-5.0, 5.0), (25.0, 5.0), area),
            Some(((0.0, 5.0), (20.0, 5.0)))
        );
        assert_eq!(clip_to_rect((5.0, 12.0), (15.0, 12.0), area), None);
        assert_eq!(
            clip_to_square((5.0, -5.0), (5.0, 5.0), (0.0, 0.0, 10.0)),
            Some(((5.0, 0.0), (5.0, 5.0)))
        );
    }

    #[test]
    fn edges_push_their_way_and_corners_push_diagonally() {
        let d = FRAC_1_SQRT_2;
        let (r, b) = (W - 1.0, H - 1.0);
        for (mouse, expected) in [
            ((W / 2.0, H / 2.0), (0.0, 0.0)),
            ((0.0, H / 2.0), (-1.0, 0.0)),
            ((r, H / 2.0), (1.0, 0.0)),
            ((W / 2.0, 0.0), (0.0, -1.0)),
            ((W / 2.0, b), (0.0, 1.0)),
            ((0.0, 0.0), (-d, -d)),
            ((r, b), (d, d)),
        ] {
            let got = edge_direction(mouse, W, H);
            assert!(
                near(got.0, expected.0, 1e-5) && near(got.1, expected.1, 1e-5),
                "{mouse:?} gave {got:?}"
            );
        }
    }

    #[test]
    fn a_scripts_camera_zooms_at_one_rate_to_a_share_of_its_range() {
        let mut camera = Camera::centered_on((4000.0, 4000.0));
        camera.ease_zoom(START_SECONDS);
        assert_eq!(camera.zoom, DEFAULT_ZOOM);
        camera.zoom_to(0.0, 2.0);
        camera.play(1.0);
        assert!(
            (camera.zoom - (DEFAULT_ZOOM + MIN_ZOOM) / 2.0).abs() < 1e-4,
            "halfway"
        );
        camera.play(1.0);
        assert_eq!(camera.zoom, MIN_ZOOM, "all the way out");
        camera.zoom_to(1.0, 0.0);
        camera.play(0.1);
        assert_eq!(camera.zoom, MAX_ZOOM);
        camera.ease_zoom(1.0);
        assert_eq!(camera.zoom, MAX_ZOOM, "and stays");
    }

    #[test]
    fn a_scripts_camera_scrolls_at_one_pace_and_says_what_it_is_doing() {
        let mut camera = Camera::centered_on((4000.0, 4000.0));
        let (x, z) = (camera.x, camera.z);
        camera.scroll_to((x + 1000.0, z), 4.0);
        assert!(camera.is_scrolling() && !camera.is_panning());
        camera.play(1.0);
        assert!(
            (camera.x - (x + 250.0)).abs() < 1e-3,
            "a quarter in a quarter of the time"
        );
        camera.play(3.0);
        assert_eq!(camera.x, x + 1000.0);
        assert!(!camera.is_scrolling());
        camera.glide_to((x, z), 2.0);
        assert!(camera.is_panning() && !camera.is_scrolling());
        assert!(!camera.is_spinning());
        camera.circle(1.0);
        assert!(camera.is_spinning());
    }

    #[test]
    fn a_scripts_camera_glides_there_circles_and_glides_back_the_short_way() {
        let mut camera = Camera::centered_on((4000.0, 4000.0));
        let (home, usual) = ((camera.x, camera.z), camera.yaw);
        camera.keep();
        camera.glide_to((3000.0, 1000.0), 5.0);
        camera.play(2.5);
        assert!(
            (camera.x - (home.0 + 3000.0) / 2.0).abs() < 1.0,
            "halfway at half time"
        );
        camera.play(2.5);
        assert_eq!((camera.x, camera.z, camera.yaw), (3000.0, 1000.0, usual));
        camera.circle(20f32.to_radians());
        for _ in 0..18 {
            camera.play(1.0);
        }
        assert!(
            (camera.yaw - usual - TAU).abs() < 1e-3,
            "once round in 18 seconds"
        );
        camera.glide_back(6.0);
        camera.play(6.0);
        camera.play(1.0);
        assert_eq!((camera.x, camera.z), home);
        assert!(
            (camera.yaw - usual - TAU).abs() < 1e-3,
            "not turned back round"
        );
    }

    #[test]
    fn the_cursor_finds_the_first_ground_its_ray_meets_a_raised_deck_over_a_void_too() {
        // A deck 160 high round the middle, as the Heighliner's, and the rest down at 0.
        let mut terrain = Terrain::open();
        let middle = MOST_CELLS / 2;
        for v in middle - 20..=middle + 20 {
            for u in middle - 20..=middle + 20 {
                terrain.heights[grid_index(u, v)] = 160.0;
            }
        }
        let view = View::new(Camera::centered(), W, H);
        let mut on_deck = 0;
        for row in 1..20 {
            for column in 1..20 {
                let (sx, sy) = (W * column as f32 / 20.0, H * row as f32 / 20.0);
                let Some(at) = view.land_at(&terrain, sx, sy) else {
                    continue;
                };
                let height = terrain.height_at(at.0, at.1);
                // Where the ray is at that height, so the ground it meets.
                let met = view.plane_at(sx, sy, height).unwrap();
                assert!((met.0 - at.0).hypot(met.1 - at.1) < 8.0, "{sx},{sy}");
                // And nothing higher along the ray before it.
                let before = view.plane_at(sx, sy, height + 8.0).unwrap();
                assert!(terrain.height_at(before.0, before.1) < height + 8.0);
                on_deck += usize::from(height == 160.0);
            }
        }
        assert!(on_deck > 0);
    }

    #[test]
    fn a_soldier_takes_a_bridge_a_cell_wide_that_a_machine_cannot_but_not_a_thin_cliff() {
        // Two rooms of rock in cliffs, joined by a bridge one cell wide; a third below the
        // first, behind a cliff one cell thick.
        let terrain = Terrain::open()
            .with_ground(Ground::Cliff, (0, 0), (MOST_CELLS, MOST_CELLS))
            .with_ground(Ground::Rock, (10, 10), (10, 10))
            .with_ground(Ground::Rock, (30, 10), (10, 10))
            .with_ground(Ground::NbRock, (20, 15), (10, 1))
            .with_ground(Ground::Rock, (10, 21), (10, 10));
        let walk = |going: Going, from: (f32, f32), to: (f32, f32)| {
            let mut at = from;
            for _ in 0..200 {
                let next = terrain.next_on_route(going, at, to)?;
                if next == at {
                    break;
                }
                assert!(terrain.can_go(going, next.0, next.1), "{next:?}");
                at = next;
            }
            Some(at)
        };
        let (from, to) = (grid_to_world(15.0, 15.0), grid_to_world(35.0, 15.0));
        let reached = walk(Going::OnFoot, from, to).unwrap();
        assert!((reached.0 - to.0).hypot(reached.1 - to.1) < CELL_SIDE);
        assert_eq!(walk(Going::Driving, from, to), None, "too narrow to drive");
        assert_eq!(
            walk(Going::OnFoot, from, grid_to_world(15.0, 25.0)),
            None,
            "not through the cliff"
        );
    }
}
