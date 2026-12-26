//! Turns game state into a triangle list. Backends only ever see colored triangles.

use crate::battlefield;
use crate::campaign::{self, Next};
use crate::fog::{Fog, Sight};
use crate::font;
use crate::game::{
    self, Action, Ally, BuildTab, Button, ConsoleLine, CursorLook, Entry, Faction, Game,
    OPPONENT_SLOTS, Outcome, PlaceSquare, Screen, TeamColor,
};
use crate::hud;
use crate::menu::{
    self, CONFIRM_MESSAGE, STATS_ROW_STEP, STATS_ROW_TOP, buttons, checkbox_size, color_slots,
    map_items, minimap_rect, modal_rect, opponent_row, opponent_widgets, options_panel,
    players_note, setup_widgets, small_text_px, stats_rect, ui_scale,
};
use crate::platform::{
    EffectVertex, Frame, MAX_LIGHTS, MonoLetters, PipFrame, PointLight, Vertex, WorldVertex,
};
use crate::units::{self, Role, Target, Unit, UnitKind};
use crate::vector::{cross, unit_vector};
use crate::weapons::DEATH_HAND_SPLAT_SIZE;
use std::f32::consts::TAU;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

mod frontend;
mod lettering;
mod models;
mod original;

#[cfg(test)]
pub use original::names_icon;
pub use original::{
    PICTURE_SIDE, Symbol, icon as original_icon, launch_point as original_launch_point,
    load as load_original_models, load_land as load_original_land,
    model_particles as original_model_particles, muzzles as original_muzzles,
    needed as needed_originals, needed_new_units, noise_sounds as original_noise_sounds,
    pictures as original_pictures, spectacle_sounds as original_spectacle_sounds,
    unit_sounds as original_unit_sounds, upgrade_icon as original_upgrade_icon,
    wash as original_wash, wormsign_sounds as original_wormsign_sounds,
};

type Color = [f32; 4];

/// How big a cell each letter of the console's font is drawn in: as big as a tall screen
/// shows it.
pub const CONSOLE_LETTER_CELL: (usize, usize) = (32, 64);

/// The system's monospace font for the console, once the platform has drawn it: its letters,
/// and the pictures they are on.
static CONSOLE_FONT: OnceLock<(lettering::Lettering, Vec<u8>)> = OnceLock::new();

/// Where the console font's pictures start among those last given to the backend; none
/// before they have been.
static CONSOLE_FONT_FROM: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Takes the system's monospace font for the console.
pub fn set_console_font(font: &MonoLetters) {
    let (mut pictures, mut layers) = (Vec::new(), 0);
    let lettering = lettering::monospace(font, &mut pictures, &mut layers);
    let _ = CONSOLE_FONT.set((lettering, pictures));
}

/// The console's font and where its pictures start, once they are with the backend.
fn console_font() -> Option<(&'static lettering::Lettering, usize)> {
    let from = CONSOLE_FONT_FROM.load(Ordering::Relaxed);
    let (lettering, _) = CONSOLE_FONT.get()?;
    (from != usize::MAX).then_some((lettering, from))
}

/// The pictures to give the backend for a battle on the map of this number: the disc's, once
/// read, then the console font's. Their places are kept for drawing with them.
pub fn pictures(map: usize) -> Vec<u8> {
    let mut pictures = original_pictures(map).unwrap_or_default();
    if let Some((_, font)) = CONSOLE_FONT.get() {
        let given = pictures.len() / (PICTURE_SIDE * PICTURE_SIDE * 4);
        CONSOLE_FONT_FROM.store(given, Ordering::Relaxed);
        pictures.extend_from_slice(font);
    }
    pictures
}

pub const CLEAR: [f32; 3] = [0.05, 0.05, 0.08];
const INTRO_CLEAR: Color = [0.0, 0.0, 0.0, 1.0];
const CLEAR_RGBA: Color = [CLEAR[0], CLEAR[1], CLEAR[2], 1.0];
const TEXT: Color = [0.93, 0.89, 0.78, 1.0];
/// How far a house's logo reaches from its middle, as a share of the circle it is shown in.
const LOGO_SHARE: f32 = 0.85;
/// How far a mini-house's logo reaches from its middle, for each of what its shape would.
const ALLY_LOGO_SHARE: f32 = 1.4;
const SMOKE: [f32; 3] = [0.16, 0.15, 0.14];
pub const MAKING_DIM: Color = [0.0, 0.0, 0.0, 0.62];
const PLACE_OK: [f32; 3] = [0.3, 1.0, 0.4];
const PLACE_NOT: [f32; 3] = [1.0, 0.25, 0.2];
const PLACE_EXIT: [f32; 3] = [1.0, 0.85, 0.15];
const CABLE: [f32; 3] = [0.1, 0.1, 0.1];
const GATHERING_FLAG: [f32; 3] = [0.95, 0.1, 0.08];
const ROCKET_PIP: Color = [0.95, 0.8, 0.25, 1.0];
const ROCKET_PIP_GONE: Color = [0.1, 0.1, 0.1, 0.8];
const QUIET: Color = [0.55, 0.53, 0.48, 1.0];
const GOLD: Color = [0.95, 0.76, 0.32, 1.0];
const GOLD_DIM: Color = [0.62, 0.50, 0.24, 1.0];
/// What a building's picture on its button is multiplied by once it is made and waiting to be
/// put down.
const READY_TINT: Color = [0.45, 1.0, 0.45, 1.0];
/// How bright a sidebar symbol glows on a button that is greyed out.
const DIMMED_SYMBOL: f32 = 0.35;
const PANEL: Color = [0.09, 0.09, 0.13, 1.0];
const BUTTON: Color = [0.13, 0.13, 0.18, 1.0];
const BUTTON_HOVER: Color = [0.22, 0.21, 0.27, 1.0];
const BUTTON_PRESSED: Color = [0.32, 0.27, 0.18, 1.0];
const BORDER: Color = [0.38, 0.35, 0.28, 1.0];
pub const BANNER_BLUE: [f32; 3] = [0.10, 0.20, 0.44];
const BANNER_HOVER: [f32; 3] = [0.18, 0.33, 0.66];
const BANNER_PRESSED: [f32; 3] = [0.07, 0.13, 0.30];
pub const BANNER_LINE: [f32; 3] = [0.98, 0.70, 0.20];
/// How opaque a button's lines are at their two ends; they are solid in the middle.
pub const BANNER_LINE_END_ALPHA: f32 = 0.5;
const DIM: Color = [0.0, 0.0, 0.0, 0.6];
const INK: Color = [0.05, 0.05, 0.08, 1.0];
const WINDOW: Color = [0.07, 0.07, 0.10, 0.78];
const CHAT_BACKING: Color = [0.0, 0.0, 0.0, 0.45];
const CONSOLE_BACKING: Color = [0.0, 0.0, 0.0, 0.6];
/// The console's help and the names Tab lists: a cooler, dimmer shade of the text.
const CONSOLE_HELP_TEXT: Color = [0.72, 0.8, 0.86, 1.0];
pub const ORDER_LINE: Color = [0.35, 1.0, 0.45, 0.85];
pub const ATTACK_LINE: Color = [1.0, 0.2, 0.15, 0.85];
pub const HEAL_LINE: Color = [0.3, 0.6, 1.0, 0.85];
const POISON_FILL: [f32; 3] = [0.25, 0.95, 0.25];
const LASER_GLOW: Color = [1.0, 0.25, 0.2, 0.35];
const LASER_CORE: Color = [1.0, 0.9, 0.85, 1.0];
const REPAIR_GLOW: Color = [0.3, 1.0, 0.5, 0.35];
const REPAIR_CORE: Color = [0.85, 1.0, 0.9, 1.0];

const GUN_STREAK: Color = [1.0, 0.93, 0.6, 1.0];
const GUN_TRAIL: Color = [1.0, 0.8, 0.4, 0.45];
const DEFEAT_RED: Color = [0.92, 0.22, 0.18, 1.0];
const BOLT_GLOW: Color = [0.35, 0.55, 1.0, 0.25];
const BOLT_HALO: Color = [0.55, 0.75, 1.0, 0.65];
const BOLT_CORE: Color = [0.95, 0.98, 1.0, 1.0];
const ENERGY_LOW: [f32; 3] = [0.90, 0.15, 0.12];
const ENERGY_HIGH: [f32; 3] = [0.20, 0.85, 0.25];
const GAUGE_EMPTY: Color = [0.10, 0.10, 0.13, 1.0];
const VIEW_OUTLINE: Color = [1.0, 1.0, 1.0, 1.0];
/// A script's alert on the radar.
const RADAR_ALERT_COLOR: Color = [1.0, 0.25, 0.2, 1.0];

/// How many pixels the original's cursors are drawn to their unit, on a screen 1080 tall.
const CURSOR_SCALE: f32 = 1.6;
/// How far the sidebar's frame reaches past its buttons, on a screen 1080 tall.
const SIDEBAR_FRAME_MARGIN: f32 = 16.0;

pub const TITLE: &str = "OpenEmperor";
pub const VERSION: &str = "v2.00";

/// A color with this opacity.
fn with_alpha([r, g, b]: [f32; 3], alpha: f32) -> Color {
    [r, g, b, alpha]
}

/// A color with its opacity scaled down by `life`, as it fades out.
fn faded([r, g, b, a]: Color, life: f32) -> Color {
    [r, g, b, a * life]
}

/// The thin border most of the interface is drawn with.
fn border_px(height: f32) -> f32 {
    (2.0 * ui_scale(height)).round().max(1.0)
}

#[derive(Default)]
struct Canvas {
    /// What goes on the screen over the whole world.
    vertices: Vec<Vertex>,
    ground: Vec<WorldVertex>,
    /// The sea's surface.
    water: Vec<WorldVertex>,
    /// What lies on the ground, see-through.
    decals: Vec<WorldVertex>,
    /// All that stands on the map, solid.
    objects: Vec<WorldVertex>,
    /// What casts a shadow without being drawn as solid.
    casters: Vec<WorldVertex>,
    /// What hides what is behind it without being drawn there: models' parts seen through.
    screens: Vec<WorldVertex>,
    /// What is see-through, hidden by whatever solid is in front of it.
    effects: Vec<EffectVertex>,
    /// What looks at the models being made, so that faces none of it sees are left out; none
    /// keeps them all.
    watchers: Option<models::Watchers>,
}

/// A point in the world, as (x, height, z).
type Point = (f32, f32, f32);

impl Canvas {
    /// A solid face, with its first two corners at its foot and the others at its head.
    fn solid_quad(
        &mut self,
        [a, b, c, d]: [Point; 4],
        normal: [f32; 3],
        (foot, head): ([f32; 3], [f32; 3]),
    ) {
        let corner = |point: Point, color: [f32; 3]| WorldVertex::solid(point, normal, color);
        self.objects.extend([
            corner(a, foot),
            corner(b, foot),
            corner(c, head),
            corner(a, foot),
            corner(c, head),
            corner(d, head),
        ]);
    }

    /// A long square bar between two points, its flat sides along `side`, a unit vector across
    /// the way it runs.
    fn solid_bar(&mut self, a: Point, b: Point, half: f32, side: [f32; 3], color: [f32; 3]) {
        let way = unit_vector([b.0 - a.0, b.1 - a.1, b.2 - a.2]);
        let up = unit_vector(cross(way, side));
        let at = |point: Point, s: f32, u: f32| {
            (
                point.0 + (side[0] * s + up[0] * u) * half,
                point.1 + (side[1] * s + up[1] * u) * half,
                point.2 + (side[2] * s + up[2] * u) * half,
            )
        };
        for (s0, u0, s1, u1, normal) in [
            (1.0, -1.0, 1.0, 1.0, side),
            (-1.0, 1.0, -1.0, -1.0, side.map(|c| -c)),
            (1.0, 1.0, -1.0, 1.0, up),
            (-1.0, -1.0, 1.0, -1.0, up.map(|c| -c)),
        ] {
            self.solid_quad(
                [at(a, s0, u0), at(a, s1, u1), at(b, s1, u1), at(b, s0, u0)],
                normal,
                (color, color),
            );
        }
    }

    /// A line in the world of a thickness in pixels, hidden by whatever solid is in front of it.
    fn deep_line(
        &mut self,
        view: &battlefield::View,
        a: Point,
        b: Point,
        thickness: f32,
        c: Color,
    ) {
        let (Some(from), Some(to)) = (
            view.project_deep(a.0, a.1, a.2),
            view.project_deep(b.0, b.1, b.2),
        ) else {
            return;
        };
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = dx.hypot(dy);
        if length == 0.0 {
            return;
        }
        let (nx, ny) = (
            -dy / length * thickness / 2.0,
            dx / length * thickness / 2.0,
        );
        let corner = |(x, y, depth): (f32, f32, f32), sign: f32| {
            EffectVertex::of(Vertex::new((x + nx * sign, y + ny * sign), c), depth)
        };
        let (p, q) = (corner(from, 1.0), corner(to, 1.0));
        let (r, t) = (corner(to, -1.0), corner(from, -1.0));
        self.effects.extend([p, q, r, p, r, t]);
    }

    /// A see-through triangle in the world, each corner of its own color.
    fn deep_fill(&mut self, view: &battlefield::View, corners: [(Point, Color); 3]) {
        let placed = corners.map(|((x, y, z), color)| {
            view.project_deep(x, y, z)
                .map(|(px, py, depth)| EffectVertex::of(Vertex::new((px, py), color), depth))
        });
        if let [Some(a), Some(b), Some(c)] = placed {
            self.effects.extend([a, b, c]);
        }
    }

    /// A triangle of light in the world, each corner of its own brightness.
    fn deep_light(&mut self, view: &battlefield::View, corners: [(Point, [f32; 3]); 3]) {
        let placed = corners.map(|((x, y, z), color)| {
            view.project_deep(x, y, z)
                .map(|(px, py, depth)| EffectVertex::of(Vertex::light((px, py), color), depth))
        });
        if let [Some(a), Some(b), Some(c)] = placed {
            self.effects.extend([a, b, c]);
        }
    }

    fn triangle(&mut self, points: [(f32, f32); 3], c: Color) {
        self.vertices
            .extend(points.map(|point| Vertex::new(point, c)));
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        self.triangle([(x, y), (x + w, y), (x, y + h)], c);
        self.triangle([(x + w, y), (x + w, y + h), (x, y + h)], c);
    }

    /// A rectangle with a border of another color inside its edges.
    fn bordered_rect(
        &mut self,
        (x, y, w, h): (f32, f32, f32, f32),
        border: f32,
        edge: Color,
        fill: Color,
    ) {
        self.rect(x, y, w, h, edge);
        self.rect(
            x + border,
            y + border,
            w - border * 2.0,
            h - border * 2.0,
            fill,
        );
    }

    /// A circle with a border of another color inside its edge.
    fn bordered_circle(
        &mut self,
        (cx, cy): (f32, f32),
        r: f32,
        border: f32,
        edge: Color,
        fill: Color,
    ) {
        self.circle(cx, cy, r, edge);
        self.circle(cx, cy, r - border, fill);
    }

    /// A rectangle of one color, opaque along its middle and fading sideways to `end_alpha`.
    fn fading_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 3], end_alpha: f32) {
        let vertex = |x: f32, y: f32, a: f32| Vertex::new((x, y), with_alpha(color, a));
        let middle = x + w / 2.0;
        for (from, to) in [(x, middle), (x + w, middle)] {
            self.vertices.extend([
                vertex(from, y, end_alpha),
                vertex(to, y, 1.0),
                vertex(to, y + h, 1.0),
                vertex(from, y, end_alpha),
                vertex(to, y + h, 1.0),
                vertex(from, y + h, end_alpha),
            ]);
        }
    }

    /// A blue band fading out to both sides, between two orange lines.
    fn banner(&mut self, x: f32, y: f32, w: f32, h: f32, thickness: f32, fill: [f32; 3]) {
        self.fading_rect(x, y, w, h, fill, 0.0);
        self.fading_rect(x, y, w, thickness, BANNER_LINE, BANNER_LINE_END_ALPHA);
        self.fading_rect(
            x,
            y + h - thickness,
            w,
            thickness,
            BANNER_LINE,
            BANNER_LINE_END_ALPHA,
        );
    }

    /// One of the pictures given to the backend, square, `half` across from its middle each way.
    fn picture(&mut self, at: (f32, f32), half: f32, layer: usize) {
        self.picture_tinted(at, half, layer, [1.0; 4]);
    }

    /// A picture with each of its colors multiplied by `tint`'s.
    fn picture_tinted(&mut self, (cx, cy): (f32, f32), half: f32, layer: usize, tint: Color) {
        let corner = |(u, v): (f32, f32)| {
            let at = (cx + (u * 2.0 - 1.0) * half, cy + (v * 2.0 - 1.0) * half);
            Vertex {
                r: tint[0],
                g: tint[1],
                b: tint[2],
                ..Vertex::pictured(at, (u, v), layer)
            }
        };
        self.vertices.extend(
            [
                (0.0, 0.0),
                (1.0, 0.0),
                (1.0, 1.0),
                (0.0, 0.0),
                (1.0, 1.0),
                (0.0, 1.0),
            ]
            .map(corner),
        );
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        const SEGMENTS: usize = 96;
        let point = |i: usize| {
            let angle = i as f32 / SEGMENTS as f32 * TAU;
            (cx + r * angle.cos(), cy + r * angle.sin())
        };
        for i in 0..SEGMENTS {
            self.triangle([(cx, cy), point(i), point(i + 1)], c);
        }
    }

    fn line(&mut self, a: (f32, f32), b: (f32, f32), thickness: f32, c: Color) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        if length == 0.0 {
            return;
        }
        let (nx, ny) = (
            -dy / length * thickness / 2.0,
            dx / length * thickness / 2.0,
        );
        let (p, q) = ((a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny));
        let (r, t) = ((b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny));
        self.triangle([p, q, r], c);
        self.triangle([p, r, t], c);
    }

    /// Draws text in the disc's letters, their capitals as tall as ours `px` big and centered
    /// on `cy`, squeezed if need be into the width ours would take.
    fn letters(
        &mut self,
        lettering: &lettering::Lettering,
        text: &str,
        (x, cy): (f32, f32),
        px: f32,
        c: Color,
    ) {
        let capital = font::CAP_HEIGHT * px;
        let scale = capital / lettering.capital;
        let (natural, room) = lettering_widths(lettering, text, px);
        let across = scale * (room / natural.max(1.0)).min(1.0);
        self.lay_letters(
            (lettering, 0),
            text,
            (x, cy + capital / 2.0),
            (scale, across),
            c,
        );
    }

    /// Draws text in the system's monospace font, as the console has it: capitals as tall as
    /// ours `px` big, centered on `cy`, each letter as wide as the font has it.
    fn mono_letters(
        &mut self,
        (lettering, first_layer): (&lettering::Lettering, usize),
        text: &str,
        (x, cy): (f32, f32),
        px: f32,
        c: Color,
    ) {
        let capital = font::CAP_HEIGHT * px;
        let scale = capital / lettering.capital;
        let line = cy + capital / 2.0;
        self.lay_letters((lettering, first_layer), text, (x, line), (scale, scale), c);
    }

    /// Lays a font's letters from `x` along a line at `line`, each `scale` times as tall as
    /// on its picture and `across` times as wide, the font's pictures starting at
    /// `first_layer` among those given to the backend.
    fn lay_letters(
        &mut self,
        (lettering, first_layer): (&lettering::Lettering, usize),
        text: &str,
        (x, line): (f32, f32),
        (scale, across): (f32, f32),
        c: Color,
    ) {
        let mut at = x;
        for (ch, advance) in text.chars().zip(lettering.advances(text)) {
            if let Some(letter) = lettering.letter(ch) {
                let [u0, v0, u1, v1] = letter.uv;
                let left = at - letter.before * across;
                let right = left + letter.width * across;
                let (top, bottom) = (line - letter.above * scale, line + letter.below * scale);
                let corner = |at: (f32, f32), (u, v): (f32, f32)| Vertex {
                    u,
                    v,
                    layer: (first_layer + letter.layer) as f32,
                    ..Vertex::new(at, c)
                };
                let [a, b, d, e] = [
                    corner((left, top), (u0, v0)),
                    corner((right, top), (u1, v0)),
                    corner((right, bottom), (u1, v1)),
                    corner((left, bottom), (u0, v1)),
                ];
                self.vertices.extend([a, b, d, a, d, e]);
            }
            at += advance * across;
        }
    }

    /// Draws `text` with its cap height centered on `cy`, one font pixel = `px` screen pixels.
    fn text_centered(&mut self, text: &str, cx: f32, cy: f32, px: f32, c: Color) {
        // Snap to whole pixels so the font stays crisp at any UI scale.
        let px = px.round().max(1.0);
        self.text_left(text, cx - drawn_width(text, px) / 2.0, cy, px, c);
    }

    /// Same as `text_centered`, starting at `x`. `px` must already be a whole number.
    fn text_left(&mut self, text: &str, x: f32, cy: f32, px: f32, c: Color) {
        if let Some(lettering) = original::lettering() {
            self.letters(lettering, text, (x, cy), px, c);
        }
    }
}

/// The first-run screen, over nothing of a world: as there are none of the original's
/// pictures yet, its boxes are plain and its letters the system's monospace font's.
pub fn build_first_run_frame(screen: &crate::first_run::FirstRun) -> Frame {
    const IDENTITY: [f32; 16] = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let mut canvas = Canvas::default();
    draw_first_run(&mut canvas, screen);
    Frame {
        lights: Vec::new(),
        ground: Vec::new(),
        water: Vec::new(),
        decals: Vec::new(),
        objects: Vec::new(),
        casters: Vec::new(),
        screens: Vec::new(),
        effects: Vec::new(),
        over: canvas.vertices,
        time: 0.0,
        view: IDENTITY,
        mirror: IDENTITY,
        sea: 0.0,
        sun_view: IDENTITY,
        camera: [0.0; 3],
        sun: [0.0, 1.0, 0.0],
        ambient: [1.0; 3],
        sunlight: [0.0; 3],
        model_ambient: [1.0; 3],
        model_sunlight: [0.0; 3],
        wash: [0.0; 2],
        size: (screen.width, screen.height),
        pip: None,
    }
}

/// What the first-run screen says, then the discs it lists, the path being typed, how the
/// import goes, and its buttons.
fn draw_first_run(canvas: &mut Canvas, screen: &crate::first_run::FirstRun) {
    use crate::first_run::Stage;
    const INTRO: [&str; 3] = [
        "The game plays with the original Emperor: Battle for Dune's data, from its discs.",
        "Pick the discs or their images below and import them once: after that none need",
        "be in the drive. The first disc is needed; the other three add each house's movies.",
    ];
    let Some(font) = console_font() else {
        return;
    };
    let layout = screen.layout();
    let s = ui_scale(screen.height);
    let px = (3.0 * s).round().max(1.0);
    let small = (2.0 * s).round().max(1.0);
    let text = |canvas: &mut Canvas, line: &str, x: f32, y: f32, px: f32, c: Color| {
        canvas.mono_letters(font, line, (x, y), px, c);
    };
    let title_px = (6.0 * s).round().max(1.0);
    let title = "OpenEmperor";
    let title_x = screen.width / 2.0 - font::text_width(title) * title_px / 2.0;
    text(canvas, title, title_x, layout.title_y, title_px, GOLD);
    for (i, line) in INTRO.iter().enumerate() {
        let y = layout.text_y + i as f32 * 14.0 * px;
        text(canvas, line, layout.left, y, small, TEXT);
    }
    let border = (2.0 * s).max(1.0);
    for (found, &row) in screen.found.iter().zip(&layout.rows) {
        let edge = if screen.hovered(row) { GOLD } else { BORDER };
        canvas.bordered_rect(row, border, edge, PANEL);
        let mark = if found.picked { "[x]" } else { "[ ]" };
        let kind = if found.source.is_image() {
            "image"
        } else {
            "disc"
        };
        let line = format!(
            "{mark} {}  {kind}  {}",
            found.source.name(),
            found.source.path().display()
        );
        let color = if found.picked { TEXT } else { QUIET };
        text(
            canvas,
            &line,
            row.0 + 12.0 * s,
            row.1 + row.3 / 2.0,
            small,
            color,
        );
    }
    if screen.found.is_empty() {
        let y = layout.text_y + 4.0 * 14.0 * px;
        let none = "No disc or image of the game is in sight: type where they are below.";
        text(canvas, none, layout.left, y, small, QUIET);
    }
    let field = layout.field;
    canvas.bordered_rect(field, border, BORDER, PANEL);
    let typed = if screen.typed.is_empty() {
        "Type a folder or an image's path here, then Enter".to_string()
    } else {
        format!("{}_", screen.typed)
    };
    let color = if screen.typed.is_empty() { QUIET } else { TEXT };
    text(
        canvas,
        &typed,
        field.0 + 12.0 * s,
        field.1 + field.3 / 2.0,
        small,
        color,
    );
    match &screen.stage {
        Stage::Choosing(Some(told)) => {
            text(canvas, told, layout.left, layout.told_y, small, GOLD);
        }
        Stage::Importing { .. } => {
            if let Some((done, total, file)) = screen.progress() {
                let (x, y, w, h) = layout.progress;
                canvas.bordered_rect(layout.progress, border, BORDER, PANEL);
                let share = if total == 0 {
                    0.0
                } else {
                    done as f32 / total as f32
                };
                canvas.rect(
                    x + border,
                    y + border,
                    (w - border * 2.0) * share,
                    h - border * 2.0,
                    GOLD,
                );
                let line = format!("Importing {:.0}%  {file}", share * 100.0);
                text(canvas, &line, layout.left, layout.told_y, small, TEXT);
            }
        }
        _ => {}
    }
    for (rect, label, on) in [
        (layout.quit, "Quit", true),
        (layout.import, "Import", screen.can_import()),
    ] {
        let edge = if on && screen.hovered(rect) {
            GOLD
        } else {
            BORDER
        };
        canvas.bordered_rect(rect, border, edge, PANEL);
        let x = rect.0 + rect.2 / 2.0 - font::text_width(label) * px / 2.0;
        text(
            canvas,
            label,
            x,
            rect.1 + rect.3 / 2.0,
            px,
            if on { TEXT } else { QUIET },
        );
    }
}

pub fn clear_color(game: &Game) -> [f32; 3] {
    if game.in_battle
        || matches!(
            game.screen,
            Screen::Intro | Screen::Movie(_) | Screen::Opening(_)
        )
    {
        [INTRO_CLEAR[0], INTRO_CLEAR[1], INTRO_CLEAR[2]]
    } else {
        CLEAR
    }
}

/// All that is drawn on the screen and as effects, with the solid world left out.
#[cfg(test)]
pub fn build(game: &Game) -> Vec<Vertex> {
    let frame = build_frame(game);
    let effects = frame
        .effects
        .iter()
        .map(|v| Vertex::premultiplied((v.x, v.y), [v.r, v.g, v.b, v.a]));
    effects.chain(frame.over.iter().copied()).collect()
}

/// The way to the sun of the map being fought on.
fn sun_of(game: &Game) -> [f32; 3] {
    battlefield::terrain(game.battle_map).light().sun
}

/// The whole frame: the battlefield, if it shows, and what goes over it.
pub fn build_frame(game: &Game) -> Frame {
    let terrain = battlefield::terrain(game.battle_map);
    let light = terrain.light();
    let canvas = canvas_of(game);
    let view = battlefield::View::new(game.camera, game.width, game.height);
    let focus = (game.camera.x, game.camera.z);
    let sea = original::sea_level(game.battle_map).unwrap_or(0.0);
    Frame {
        lights: if game.in_battle {
            lights_of(game)
        } else {
            Vec::new()
        },
        ground: canvas.ground,
        water: canvas.water,
        decals: canvas.decals,
        objects: canvas.objects,
        casters: canvas.casters,
        screens: canvas.screens,
        effects: canvas.effects,
        over: canvas.vertices,
        time: game.battle_time(),
        view: view.matrix(),
        mirror: view.mirror_matrix(sea),
        sea,
        sun_view: view.sun_matrix(focus, light.sun, game.width, game.height),
        camera: view.position(),
        sun: light.sun,
        ambient: light.ambient,
        sunlight: light.sunlight,
        model_ambient: light.model_ambient,
        model_sunlight: light.model_sunlight,
        wash: original::wash_reach(game.battle_map),
        size: (game.width, game.height),
        pip: pip_frame(game),
    }
}

/// What the picture-in-picture multiplies its colors by: GAME.EXE's 0x8070ff70 (0x60da88),
/// laid over its picture with its color as the factor (0x40b270).
const PIP_TINT: [f32; 3] = [0x70 as f32 / 255.0, 1.0, 0x70 as f32 / 255.0];
/// The pale green line on the radar round the ground the picture-in-picture shows.
const PIP_OUTLINE: Color = [PIP_TINT[0], PIP_TINT[1], PIP_TINT[2], 1.0];

/// The world as the picture-in-picture's camera sees it, while a script shows something in it
/// on the battlefield.
fn pip_frame(game: &Game) -> Option<PipFrame> {
    let pip = game
        .pip
        .as_ref()
        .filter(|_| game.in_battle && game.screen == Screen::InGame)?;
    let (x, y, w, h) = hud::pip_rect(game.width, game.height);
    let view = battlefield::View::new(pip.camera, w, h);
    let mut canvas = Canvas::default();
    draw_world(&mut canvas, game, &view, (w, h));
    let focus = (pip.camera.x, pip.camera.z);
    Some(PipFrame {
        ground: canvas.ground,
        water: canvas.water,
        decals: canvas.decals,
        objects: canvas.objects,
        casters: canvas.casters,
        screens: canvas.screens,
        view: view.matrix(),
        sun_view: view.sun_matrix(focus, sun_of(game), w, h),
        camera: view.position(),
        rect: [x, y, w, h],
        clear: clear_color(game),
        tint: PIP_TINT,
    })
}

/// The reticule over the picture-in-picture, its green added to what it shows (0x40b270), once
/// the disc's pictures are read.
fn draw_pip_frame(canvas: &mut Canvas, game: &Game) {
    let (Some(_), Some(layer)) = (&game.pip, original::reticule()) else {
        return;
    };
    let (x, y, w, h) = hud::pip_rect(game.width, game.height);
    let corner = |(u, v): (f32, f32)| Vertex {
        u,
        v,
        layer: layer as f32,
        ..Vertex::light((x + u * w, y + v * h), [1.0; 3])
    };
    canvas.vertices.extend(
        [
            (0.0, 0.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
        ]
        .map(corner),
    );
}

/// How far above where a searchlight's beam ends its light hangs, how far it reaches at least
/// and for how wide that end is, to light all of it, and its pale white.
const SEARCHLIGHT_ABOVE: f32 = 18.1;
const SEARCHLIGHT_REACH: f32 = 90.51;
const SEARCHLIGHT_SPREAD: f32 = 1.5;
pub const SEARCHLIGHT_COLOR: [f32; 3] = [1.0, 1.0, 0.92];

/// What burns on the map right now and lights what is around it: explosions, the newest first;
/// then where searchlights point.
fn lights_of(game: &Game) -> Vec<PointLight> {
    let seen = |(x, _, z): (f32, f32, f32)| game.sight_at(x, z) == Sight::Visible;
    let blasts = game
        .combat
        .blasts
        .iter()
        .rev()
        .filter(|blast| seen(blast.at))
        .map(|blast| {
            let light = blast.life * blast.life * 1.3;
            PointLight {
                place: [blast.at.0, blast.at.1 + 27.15, blast.at.2],
                radius: blast.radius * 3.0 + 67.88,
                color: [light, light * 0.55, light * 0.2],
                unused: 0.0,
            }
        });
    let fires = game
        .units
        .iter()
        .filter(|unit| unit.wear() > units::BURNS_PAST && game.shows(unit))
        .map(|unit| {
            let flicker = 0.8 + 0.2 * (game.battle_time() * 17.0 + unit.id as f32).sin();
            PointLight {
                place: [unit.x, unit.pick_height() + 22.63, unit.z],
                radius: 135.8 + unit.radius() * 2.0,
                color: [0.9 * flicker, 0.42 * flicker, 0.1 * flicker],
                unused: 0.0,
            }
        });
    // Where searchlights point, a pool of their white light on the ground, as the original's
    // beams light it.
    let beams = game
        .units
        .iter()
        .filter(|unit| unit.alive && game.shows(unit))
        .flat_map(|unit| original::searchlight_spots(unit, game.battle_time()))
        .filter(|&([x, _, z], _)| seen((x, 0.0, z)))
        .collect::<Vec<_>>();
    // There are more than lights to go round: those nearest where the camera looks first.
    let (look_x, look_z) = (game.camera.x, game.camera.z);
    let mut beams = beams;
    beams.sort_by(|a, b| {
        let away = |(p, _): &([f32; 3], f32)| (p[0] - look_x).hypot(p[2] - look_z);
        away(a).total_cmp(&away(b))
    });
    let beams = beams.into_iter().map(|([x, y, z], spread)| PointLight {
        place: [x, y + SEARCHLIGHT_ABOVE, z],
        radius: (spread * SEARCHLIGHT_SPREAD).max(SEARCHLIGHT_REACH),
        color: SEARCHLIGHT_COLOR,
        unused: 0.0,
    });
    // Gunfire goes last: it is many and brief, and must not put out what burns on.
    let shots = game
        .combat
        .flares
        .iter()
        .rev()
        .filter(|flare| seen(flare.at))
        .map(|flare| {
            let light = flare.life * flare.size * 0.07;
            PointLight {
                place: [flare.at.0, flare.at.1 + 9.051, flare.at.2],
                radius: 54.31 + flare.size * 6.336,
                color: [light, light * 0.68, light * 0.3],
                unused: 0.0,
            }
        });
    blasts
        .chain(fires)
        .chain(beams)
        .chain(shots)
        .take(MAX_LIGHTS)
        .collect()
}

/// A point this far along a way from another. Spelled out, as it is worked out for corners of
/// models by the thousand every frame.
fn offset(from: [f32; 3], way: [f32; 3], by: f32) -> [f32; 3] {
    [
        from[0] + way[0] * by,
        from[1] + way[1] * by,
        from[2] + way[2] * by,
    ]
}

fn canvas_of(game: &Game) -> Canvas {
    let mut canvas = Canvas::default();
    let s = ui_scale(game.height);
    let cx = game.width / 2.0;

    match game.screen {
        Screen::Movie(_) | Screen::Intro | Screen::Opening(_) | Screen::Interlude(_) => {}
        Screen::Loading => draw_loading(&mut canvas, game),
        Screen::MainMenu
        | Screen::SinglePlayerMenu
        | Screen::Options
        | Screen::Credits
        | Screen::FactionSelect
        | Screen::SkirmishSetup
        | Screen::EscapeMenu
        | Screen::BattleStats
        | Screen::CampaignMap
        | Screen::Briefing
        | Screen::NewUnits
        | Screen::LoadGame
        | Screen::SaveGame
        | Screen::Lobby
        | Screen::InGame => {
            if game.in_battle {
                draw_battle(&mut canvas, game);
                if game.screen != Screen::InGame {
                    canvas.rect(0.0, 0.0, game.width, game.height, DIM);
                }
            }
            if matches!(game.screen, Screen::MainMenu | Screen::SinglePlayerMenu) && !game.in_battle
            {
                // The original's own scene, which has its own title.
                let screen = (game.width, game.height);
                let main = original::MenuScene::Main;
                original::draw_menu(&mut canvas.vertices, main, screen, game.menu_seconds());
                canvas.text_left(
                    VERSION,
                    24.0 * s,
                    30.0 * s,
                    small_text_px(game.height),
                    TEXT,
                );
            } else if let Some(menu) = menu_scene(game).filter(|_| !game.in_battle) {
                // The screen's own scene off the disc, its parts coming in as it opens.
                let screen = (game.width, game.height);
                original::draw_menu(&mut canvas.vertices, menu, screen, game.screen_elapsed());
            }
            let title = match game.screen {
                Screen::Options => Some("Main Options"),
                Screen::Credits => Some("Credits"),
                Screen::FactionSelect => Some("Choose Faction"),
                _ => None,
            };
            if let Some(title) = title {
                canvas.text_centered(title, cx, 170.0 * s, 16.0 * s, GOLD);
            }
            if game.screen == Screen::InGame {
                if game.key_paused {
                    canvas.rect(0.0, 0.0, game.width, game.height, DIM);
                    canvas.text_centered("Paused", cx, game.height / 2.0, 12.0 * s, GOLD);
                }
                if game.is_waiting_for_others() {
                    let waiting = "Waiting for the others";
                    canvas.text_centered(waiting, cx, game.height / 2.0, 6.0 * s, GOLD);
                }
                if game.stats_open {
                    draw_diplomacy(&mut canvas, game);
                }
                if let Some(outcome) = game.outcome {
                    let (text, color) = outcome_look(outcome);
                    canvas.text_centered(text, cx, game.height * 0.4, 16.0 * s, color);
                    let hint_y = game.height * 0.4 + 110.0 * s;
                    canvas.text_centered(
                        "Esc to continue",
                        cx,
                        hint_y,
                        small_text_px(game.height),
                        TEXT,
                    );
                }
            }
            if game.screen == Screen::BattleStats {
                draw_battle_stats(&mut canvas, game);
            }
            if game.screen == Screen::SkirmishSetup {
                draw_skirmish_setup(&mut canvas, game);
            }
            if game.screen == Screen::Options {
                draw_options_panel(&mut canvas, game);
            }
            match game.screen {
                Screen::CampaignMap => draw_campaign_map(&mut canvas, game),
                Screen::Briefing => draw_briefing(&mut canvas, game),
                Screen::NewUnits => draw_new_units(&mut canvas, game),
                Screen::LoadGame | Screen::SaveGame => draw_load_save(&mut canvas, game),
                Screen::Lobby => draw_lobby(&mut canvas, game),
                _ => {}
            }
            for b in buttons(game.screen, game.width, game.height) {
                // The marks of the campaign map's territories are drawn with the map, and the
                // load and save screen's list with it.
                let drawn = match b.action {
                    Action::Territory(_) => b.label.is_empty(),
                    Action::SavedGame(_) | Action::ScrollSaves(_) => true,
                    _ => false,
                };
                if !drawn {
                    draw_button(&mut canvas, game, b);
                }
            }
            if game.save_question.is_some() || game.save_notice.is_some() {
                draw_save_message(&mut canvas, game);
            }
            if game.question().is_some() {
                draw_question(&mut canvas, game);
            }
            if game.confirming.is_some() {
                draw_message_box(&mut canvas, game);
            }
            if game.dropdown_open {
                // Last, so the list covers the controls below the dropdown.
                for item in map_items(game.map_folder, game.map_scroll, game.width, game.height) {
                    draw_field(&mut canvas, game, item);
                    let chosen = [
                        Action::SelectMap(game.skirmish.map),
                        Action::MapFolder(game.map_folder),
                    ];
                    let color = if chosen.contains(&item.action) {
                        GOLD
                    } else {
                        TEXT
                    };
                    let px = small_text_px(game.height);
                    let cy = item.y + item.h / 2.0;
                    canvas.text_left(item.label, item.x + 16.0 * s, cy, px, color);
                    if let Action::SelectMap(map) = item.action
                        && let Some(map) = crate::maps::list().get(map)
                    {
                        let note = players_note(map.players);
                        let x = item.x + item.w - 16.0 * s - crate::font::text_width(&note) * px;
                        canvas.text_left(&note, x, cy, px, color);
                    }
                }
            }
        }
    }

    if let Some(tip) = game.tip() {
        draw_tip(&mut canvas, game, tip, game.tip_note());
    }
    if game.console.open {
        draw_console(&mut canvas, game);
    }
    let look = game.cursor_look();
    let cursor_drawn = canvas.vertices.len();
    let time = game.screen_elapsed();
    original::draw_cursor(
        &mut canvas.vertices,
        look,
        game.mouse,
        CURSOR_SCALE * s,
        time,
    );
    let lies_on_map = matches!(
        look,
        CursorLook::Attack
            | CursorLook::Harvest
            | CursorLook::Carry
            | CursorLook::Move
            | CursorLook::March
            | CursorLook::Deploy
            | CursorLook::Undeploy
    );
    if lies_on_map {
        lay_cursor_on_map(&mut canvas, game, cursor_drawn);
    }
    canvas
}

/// Lays what was just drawn of a cursor flat on the land under it, as wide as it was drawn.
fn lay_cursor_on_map(canvas: &mut Canvas, game: &Game, drawn: usize) {
    let terrain = battlefield::terrain(game.battle_map);
    let view = game.view();
    let Some((x, z)) = game.land_under_cursor() else {
        return;
    };
    let y = terrain.height_at(x, z);
    const STEP: f32 = 45.25;
    let (Some(middle), Some(east), Some(south)) = (
        view.project(x, y, z),
        view.project(x + STEP, y, z),
        view.project(x, y, z + STEP),
    ) else {
        return;
    };
    // How far the screen moves a step east and a step south on the land, and from that the
    // ways on the land that go across the screen and down it, however the camera is turned.
    let (ex, ey) = (east.0 - middle.0, east.1 - middle.1);
    let (sx, sy) = (south.0 - middle.0, south.1 - middle.1);
    let det = ex * sy - sx * ey;
    if det.abs() < 1e-6 {
        return;
    }
    let way = |(px, py): (f32, f32)| {
        let (wx, wz) = ((sy * px - sx * py) / det, (ex * py - ey * px) / det);
        let steps = wx.hypot(wz);
        (wx / steps, wz / steps, steps * STEP)
    };
    let (across_x, across_z, world_per_pixel) = way((1.0, 0.0));
    let (down_x, down_z, _) = way((0.0, 1.0));
    for vertex in &mut canvas.vertices[drawn..] {
        let (dx, dy) = (
            (vertex.x - game.mouse.0) * world_per_pixel,
            (vertex.y - game.mouse.1) * world_per_pixel,
        );
        let (px, pz) = (
            x + across_x * dx + down_x * dy,
            z + across_z * dx + down_z * dy,
        );
        if let Some((screen_x, screen_y)) = view.project(px, y, pz) {
            (vertex.x, vertex.y) = (screen_x, screen_y);
        }
    }
}

/// A small label below and to the right of the cursor, kept on the screen.
fn draw_tip(canvas: &mut Canvas, game: &Game, text: &str, note: Option<&str>) {
    let s = ui_scale(game.height);
    let px = small_text_px(game.height);
    let pad = 6.0 * s;
    let border = border_px(game.height);
    let lines = || [Some(text), note].into_iter().flatten();
    let line = font::CAP_HEIGHT * px + pad;
    let (w, h) = (
        lines().map(font::text_width).fold(0.0, f32::max) * px + pad * 2.0,
        line * lines().count() as f32 + pad,
    );
    let x = (game.mouse.0 + 26.0 * s).min(game.width - w);
    let y = (game.mouse.1 + 34.0 * s).min(game.height - h);
    canvas.rect(
        x - border,
        y - border,
        w + border * 2.0,
        h + border * 2.0,
        BORDER,
    );
    canvas.rect(x, y, w, h, PANEL);
    for (n, text) in lines().enumerate() {
        let middle = y + (line * (2 * n + 1) as f32 + pad) / 2.0;
        canvas.text_left(text, x + pad, middle, px, TEXT);
    }
}

fn draw_button(canvas: &mut Canvas, game: &Game, b: Button) {
    let s = ui_scale(game.height);
    let border = border_px(game.height);
    let hovered = game.hovered();
    let selected = b.action == Action::Tab(game.tab);
    let fill = if selected {
        PANEL
    } else {
        button_fill(b.action, hovered, game.pressed)
    };
    let edge = if selected { GOLD } else { BORDER };
    let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    if let Action::Faction(faction) = b.action {
        let ring = if hovered == Some(b.action) {
            GOLD
        } else {
            BORDER
        };
        draw_faction(canvas, game, faction, button_circle(b), ring);
        // The name goes below: the moving surface would make it hard to read on top.
        canvas.text_centered(b.label, cx, b.y + b.h + 28.0 * s, 4.0 * s, TEXT);
        return;
    }
    // The sidebar's small square buttons keep solid edges: their labels and symbols sit
    // there, over whatever the battlefield shows.
    if matches!(b.action, Action::BuildCell(_) | Action::HudSmall(_)) {
        canvas.bordered_rect((b.x, b.y, b.w, b.h), border, edge, fill);
    } else {
        let banner = match (
            hovered == Some(b.action) || selected,
            game.pressed == Some(b.action),
        ) {
            (true, true) => BANNER_PRESSED,
            (true, false) => BANNER_HOVER,
            _ => BANNER_BLUE,
        };
        canvas.banner(b.x, b.y, b.w, b.h, border, banner);
    }
    let px = match b.action {
        Action::Tab(_) | Action::HudSmall(_) | Action::HudWide(_) => small_text_px(game.height),
        _ => 4.0 * s,
    };
    // A command button shows the disc's symbol for it, gold while it is on; a wide one beside
    // its name.
    let lit = match b.action {
        Action::HudSmall(button) => game.hud_small_lit(button),
        Action::HudWide(hud::UPGRADE_BUTTON) => game.build_tab == BuildTab::Upgrades,
        Action::HudWide(hud::STARPORT_BUTTON) => game.build_tab == BuildTab::Starport,
        _ => false,
    };
    let color = if lit { GOLD } else { TEXT };
    if let Some(symbol) = command_symbol(b.action) {
        let wide = matches!(b.action, Action::HudWide(_));
        let at = if wide {
            (b.x + b.h / 2.0, cy)
        } else {
            (cx, cy)
        };
        draw_symbol(canvas, symbol, at, b.h * 0.7, color, None);
        if wide {
            // Its name beside it, in the rest of the button.
            let rest = (b.x + b.h + b.x + b.w) / 2.0;
            canvas.text_centered(b.label, rest, cy, px, color);
        }
        return;
    }
    canvas.text_centered(b.label, cx, cy, px, color);
}

fn draw_message_box(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let border = border_px(game.height);
    let (x, y, w, h) = modal_rect(game.width, game.height);
    canvas.rect(0.0, 0.0, game.width, game.height, DIM);
    canvas.bordered_rect((x, y, w, h), border, GOLD, PANEL);
    canvas.text_centered(
        CONFIRM_MESSAGE,
        x + w / 2.0,
        y + 90.0 * s,
        small_text_px(game.height),
        TEXT,
    );
    for b in game.buttons() {
        draw_button(canvas, game, b);
    }
}

/// What the load and save screen asks or says, in the message box with its answers.
fn draw_save_message(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let border = border_px(game.height);
    let (x, y, w, h) = modal_rect(game.width, game.height);
    canvas.rect(0.0, 0.0, game.width, game.height, DIM);
    canvas.bordered_rect((x, y, w, h), border, GOLD, PANEL);
    let text = game
        .save_question
        .map(game::SaveQuestion::text)
        .or(game.save_notice)
        .unwrap_or_default();
    let px = small_text_px(game.height);
    for (n, row) in font::wrapped(text, w - 60.0 * s, px).iter().enumerate() {
        let row_y = y + (70.0 + n as f32 * 40.0) * s;
        canvas.text_centered(row, x + w / 2.0, row_y, px, TEXT);
    }
    for b in game.buttons() {
        draw_button(canvas, game, b);
    }
}

/// The highlight over the saved game picked in the list, as the original's `highlight01`.
const SAVE_PICKED: Color = [0.95, 0.55, 0.15, 0.45];
const SAVE_HOVERED: Color = [0.95, 0.76, 0.32, 0.15];

/// The popup a battle loads under, as GAME.EXE's `progress.xbf` with its title and the lines
/// its loading has reported.
fn draw_loading(canvas: &mut Canvas, game: &Game) {
    let screen = (game.width, game.height);
    let frame = game.loading_frame();
    let layout = hud::progress_layout(game.width, game.height);
    let scene = original::MenuScene::Progress;
    original::draw_menu_frame(&mut canvas.vertices, scene, screen, frame);
    if !game.loading_popup_open() {
        return;
    }
    let px = small_text_px(game.height);
    let (x, y, w, h) = layout.title;
    // GAME.EXE's own words for it, `HandshakeLoad`.
    canvas.text_centered("Loading game…", x + w / 2.0, y + h / 2.0, px, GOLD);
    let (x, mut y, w, _) = layout.list;
    let row = (font::CAP_HEIGHT * 2.0 * px).round();
    for line in game.loading_lines() {
        for text in font::wrapped(line, w, px) {
            y += row;
            canvas.text_left(&text, x, y, px, TEXT);
        }
    }
    if let Some(briefing) = game.loading_briefing() {
        let (x, mut y, w, _) = layout.briefing;
        for text in font::wrapped(briefing, w, px) {
            y += row;
            canvas.text_centered(&text, x + w / 2.0, y, px, TEXT);
        }
    }
}

/// The load and save screen, laid out as the original's `loadsave.xbf`: its title, its panel,
/// the box with the name of the game to load or save, and the list of saved games with its
/// scroll bar. Its buttons are drawn with the rest.
/// The games on the network, on the load and save screen's scene, under the player's name.
fn draw_lobby(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let px = small_text_px(game.height);
    let border = border_px(game.height);
    let layout = menu::load_save_layout(game.width, game.height);
    let title_y = menu::LOAD_SAVE_TITLE * game.height;
    canvas.text_centered("MULTIPLAYER", game.width / 2.0, title_y, 8.0 * s, GOLD);
    canvas.bordered_rect(layout.panel, border, GOLD, PANEL);

    let (x, y, _, h) = layout.name;
    canvas.bordered_rect(layout.name, border, BORDER, BUTTON);
    let (text_x, cy) = (x + 12.0 * s, y + h / 2.0);
    let name = &game.skirmish.commander;
    canvas.text_left(name, text_x, cy, px, TEXT);
    if game.screen_elapsed().fract() < 0.5 {
        let caret_x = text_x + drawn_width(name, px);
        canvas.rect(caret_x, cy - 4.0 * px, px, 8.0 * px, GOLD);
    }

    canvas.bordered_rect(layout.list, border, BORDER, BUTTON);
    let (lx, ly, lw, lh) = layout.list;
    let row = menu::load_save_row_height(game.height);
    if game.games_found().is_empty() {
        let middle = lx + lw / 2.0;
        canvas.text_centered("Looking for games...", middle, ly + row / 2.0, px, QUIET);
    }
    for b in buttons(game.screen, game.width, game.height) {
        let Action::PickGame(row) = b.action else {
            continue;
        };
        let Some(found) = game.games_found().get(row) else {
            continue;
        };
        if game.is_picked_game(found) {
            canvas.rect(b.x, b.y, b.w, b.h, SAVE_PICKED);
        } else if game.hovered() == Some(b.action) {
            canvas.rect(b.x, b.y, b.w, b.h, SAVE_HOVERED);
        }
        let (notice, row_y) = (&found.notice, b.y + b.h / 2.0);
        canvas.text_left(&notice.name, b.x + 12.0 * s, row_y, px, TEXT);
        let note = format!("{} {}/{}", notice.map, notice.players, notice.most);
        let note_x = b.x + b.w - 12.0 * s - font::text_width(&note) * px;
        canvas.text_left(&note, note_x, row_y, px, QUIET);
    }
    if let Some(notice) = &game.lobby_notice {
        let below = ly + lh + 60.0 * s;
        canvas.text_centered(notice, game.width / 2.0, below, px, GOLD);
    }
}

fn draw_load_save(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let px = small_text_px(game.height);
    let border = border_px(game.height);
    let layout = menu::load_save_layout(game.width, game.height);
    let title_y = menu::LOAD_SAVE_TITLE * game.height;
    // The original's own words for it, `LoadSaveTitle`.
    canvas.text_centered("LOAD / SAVE", game.width / 2.0, title_y, 8.0 * s, GOLD);
    canvas.bordered_rect(layout.panel, border, GOLD, PANEL);

    let (x, y, _, h) = layout.name;
    canvas.bordered_rect(layout.name, border, BORDER, BUTTON);
    let (text_x, cy) = (x + 12.0 * s, y + h / 2.0);
    canvas.text_left(&game.save_name, text_x, cy, px, TEXT);
    let blink_on = game.screen_elapsed().fract() < 0.5;
    if game.screen == Screen::SaveGame && blink_on {
        let caret_x = text_x + drawn_width(&game.save_name, px);
        canvas.rect(caret_x, cy - 4.0 * px, px, 8.0 * px, GOLD);
    }

    canvas.bordered_rect(layout.list, border, BORDER, BUTTON);
    let all = buttons(game.screen, game.width, game.height);
    if game.saves.is_empty() {
        let (lx, ly, lw, _) = layout.list;
        let row_y = ly + menu::load_save_row_height(game.height) / 2.0;
        canvas.text_centered("No saved games", lx + lw / 2.0, row_y, px, QUIET);
    }
    for b in &all {
        match b.action {
            Action::SavedGame(row) => {
                let Some((at, listed)) = game.saved_game_in_row(row) else {
                    continue;
                };
                if game.saves_picked == Some(at) {
                    canvas.rect(b.x, b.y, b.w, b.h, SAVE_PICKED);
                } else if game.hovered() == Some(b.action) {
                    canvas.rect(b.x, b.y, b.w, b.h, SAVE_HOVERED);
                }
                let color = if listed.original { QUIET } else { TEXT };
                let row_y = b.y + b.h / 2.0;
                canvas.text_left(&listed.name, b.x + 12.0 * s, row_y, px, color);
                if listed.original {
                    let note = "original";
                    let note_x = b.x + b.w - 12.0 * s - font::text_width(note) * px;
                    canvas.text_left(note, note_x, row_y, px, QUIET);
                }
            }
            Action::ScrollSaves(up) => {
                let lit = game.hovered() == Some(b.action);
                let edge = if lit { GOLD } else { BORDER };
                canvas.bordered_rect((b.x, b.y, b.w, b.h), border, edge, BUTTON);
                let (cx, cy, half) = (b.x + b.w / 2.0, b.y + b.h / 2.0, b.w * 0.3);
                let (tip, base) = if up {
                    (cy - half * 0.6, cy + half * 0.6)
                } else {
                    (cy + half * 0.6, cy - half * 0.6)
                };
                canvas.triangle([(cx - half, base), (cx + half, base), (cx, tip)], TEXT);
            }
            _ => {}
        }
    }

    // The scroll bar's caret: as tall as the share of the list shown, where it is scrolled to.
    let (bx, by, bw, bh) = layout.bar;
    canvas.bordered_rect(layout.bar, border, BORDER, BUTTON);
    let total = game.saves.len().max(menu::SAVE_ROWS) as f32;
    let caret_h = bh * menu::SAVE_ROWS as f32 / total;
    let caret_y =
        by + (bh - caret_h) * game.saves_scroll as f32 / (total - menu::SAVE_ROWS as f32).max(1.0);
    canvas.rect(bx, caret_y, bw, caret_h, BORDER);
}

/// The colours the original's campaign map paints each house's territories in.
fn territory_color(house: Faction) -> [f32; 3] {
    match house {
        Faction::Atreides => [0.25, 0.45, 0.95],
        Faction::Harkonnen => [0.9, 0.22, 0.18],
        Faction::Ordos => [0.25, 0.8, 0.35],
    }
}

/// The campaign's map of Arrakis: each territory in the colour of who holds it, the ones that
/// can be attacked rimmed in gold, the one picked lit; and beside it what is picked and what
/// the campaign waits for.
/// The original's scene of a menu screen other than the main menus, which it draws its
/// controls on: a briefing's that of the player's house.
fn menu_scene(game: &Game) -> Option<original::MenuScene> {
    use original::MenuScene;
    Some(match game.screen {
        Screen::Options => MenuScene::Options,
        Screen::Credits => MenuScene::Credits,
        Screen::FactionSelect => MenuScene::Houses,
        Screen::SkirmishSetup => MenuScene::Skirmish,
        Screen::SaveGame | Screen::Lobby => MenuScene::LoadSave,
        Screen::LoadGame => MenuScene::Load,
        Screen::Briefing => MenuScene::Briefing(game.campaign.as_ref()?.house),
        Screen::NewUnits => MenuScene::NewUnits,
        Screen::BattleStats => MenuScene::Score,
        Screen::CampaignMap => MenuScene::Campaign,
        _ => return None,
    })
}

fn draw_campaign_map(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let px = small_text_px(game.height);
    let border = border_px(game.height);
    canvas.text_centered(
        "Strategic Battle Map",
        game.width / 2.0,
        80.0 * s,
        8.0 * s,
        GOLD,
    );
    let (Some(data), Some(campaign)) = (campaign::data(), &game.campaign) else {
        return;
    };
    let (mx, my, mw, mh) = menu::campaign_map_rect(game.width, game.height);
    canvas.bordered_rect((mx, my, mw, mh), border, BORDER, WINDOW);
    let place = menu::campaign_place(game.width, game.height);
    let targets = campaign.targets();
    let hovered = match game.hovered() {
        Some(Action::Territory(at)) => Some(at),
        _ => None,
    };
    for (at, territory) in data.territories.iter().enumerate() {
        let Some(&owner) = campaign.owners.get(at) else {
            continue;
        };
        let color = territory_color(owner);
        let lit = game.picked == Some(at) || hovered == Some(at);
        let fill = with_alpha(color, if lit { 0.85 } else { 0.5 });
        for triangle in &territory.fill {
            canvas.triangle(triangle.map(&place), fill);
        }
        let rim = if targets.contains(&at) {
            GOLD
        } else {
            with_alpha(color, 1.0)
        };
        for triangle in &territory.rim {
            canvas.triangle(triangle.map(&place), rim);
        }
        if let Some(centre) = territory.centre {
            let (cx, cy) = place(centre);
            let r = 10.0 * s;
            canvas.circle(cx, cy, r + border, rim);
            canvas.circle(cx, cy, r, with_alpha(color, 1.0));
        }
    }
    let (px0, py0, pw, ph) = menu::campaign_panel(game.width, game.height);
    canvas.bordered_rect((px0, py0, pw, ph), border, BORDER, WINDOW);
    let left = px0 + 24.0 * s;
    let mut y = py0 + 40.0 * s;
    let mut line = |canvas: &mut Canvas, text: &str, color: Color| {
        for row in font::wrapped(text, pw - 48.0 * s, px) {
            canvas.text_left(&row, left, y, px, color);
            y += 40.0 * s;
        }
    };
    line(canvas, "COMMANDER : ISSUE ORDERS", GOLD);
    line(
        canvas,
        &format!("Phase {}   Tech level {}", campaign.phase, campaign.tech),
        QUIET,
    );
    let shown = hovered.or(game.picked);
    if let Some(territory) = shown.and_then(|at| data.territories.get(at)) {
        let at = shown.unwrap_or(0);
        line(canvas, &territory.name, TEXT);
        line(canvas, campaign.owners[at].label(), QUIET);
    }
    let waiting = match campaign.next() {
        Next::Won => "The campaign is won.".to_string(),
        Next::Lost => "The campaign is lost.".to_string(),
        Next::Pick => match game.next_battle() {
            Some(mission) => campaign.title(mission),
            None => "Pick a territory to attack.".to_string(),
        },
        Next::Fight(mission) => campaign.title(mission),
        Next::Defend(..) | Next::Side => String::new(),
    };
    line(canvas, &waiting, TEXT);
    if campaign.warned {
        line(
            canvas,
            "Take ground soon, or the campaign is lost.",
            DEFEAT_RED,
        );
    }
}

/// The question the campaign's map asks, in the message box with its answers.
fn draw_question(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let border = border_px(game.height);
    let (x, y, w, h) = modal_rect(game.width, game.height);
    canvas.rect(0.0, 0.0, game.width, game.height, DIM);
    canvas.bordered_rect((x, y, w, h), border, GOLD, PANEL);
    let text = game.question_text().unwrap_or_default();
    let px = small_text_px(game.height);
    for (n, row) in font::wrapped(&text, w - 60.0 * s, px).iter().enumerate() {
        let row_y = y + (70.0 + n as f32 * 40.0) * s;
        canvas.text_centered(row, x + w / 2.0, row_y, px, TEXT);
    }
    for b in game.buttons() {
        draw_button(canvas, game, b);
    }
}

/// The Mentat's briefing: the battle, whom it is against and where.
fn draw_briefing(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let cx = game.width / 2.0;
    canvas.text_centered("Mentat's Briefing", cx, 150.0 * s, 8.0 * s, GOLD);
    let (Some(campaign), Some(mission)) = (&game.campaign, game.briefing) else {
        return;
    };
    let map = crate::maps::by_id(&campaign.map_id(mission))
        .and_then(|map| crate::maps::list().get(map))
        .map_or("", |map| map.name.as_str());
    let rows = [
        (campaign.title(mission), 6.0 * s, TEXT),
        (
            format!("Against {}", campaign.enemy(mission).label()),
            4.0 * s,
            TEXT,
        ),
        (format!("On {map}"), 4.0 * s, QUIET),
        (format!("Tech level {}", campaign.tech), 4.0 * s, QUIET),
    ];
    for (n, (text, px, color)) in rows.iter().enumerate() {
        canvas.text_centered(text, cx, (320.0 + n as f32 * 90.0) * s, *px, *color);
    }
}

/// The new unit the screen shows, as the original's scene lays it: its name at the title, its
/// model on the stand, swung round to face the eye as it comes, and what it is in the window,
/// as big as the window holds it, up to the screens' small text.
fn draw_new_units(canvas: &mut Canvas, game: &Game) {
    /// How far apart rows are, in letters' pixels, and the window's margin, as a share of the
    /// screen's height.
    const ROW: f32 = 11.0;
    const MARGIN: f32 = 0.012;
    let s = ui_scale(game.height);
    let (cx, h) = (game.width / 2.0, game.height);
    let Some((unit, seconds)) = game.new_unit_shown() else {
        canvas.text_centered("No new units.", cx, h / 2.0, small_text_px(h), QUIET);
        return;
    };
    canvas.text_centered(&unit.name, cx, menu::NEW_UNITS_TITLE * h, 8.0 * s, GOLD);
    original::draw_new_unit(&mut canvas.vertices, &unit.model, (game.width, h), seconds);
    let [left, top, right, bottom] = menu::NEW_UNITS_TEXT;
    let x = cx + (left + MARGIN) * h;
    let (width, room) = (
        (right - left - 2.0 * MARGIN) * h,
        (bottom - top - 2.0 * MARGIN) * h,
    );
    let mut px = small_text_px(h);
    let mut rows = font::wrapped(&unit.about, width, px);
    while rows.len() as f32 * ROW * px > room && px > 1.0 {
        px -= 1.0;
        rows = font::wrapped(&unit.about, width, px);
    }
    let first = (top + MARGIN) * h + ROW * px / 2.0;
    for (n, row) in rows.iter().enumerate() {
        canvas.text_left(row, x, first + n as f32 * ROW * px, px, TEXT);
    }
}

fn draw_options_panel(canvas: &mut Canvas, game: &Game) {
    let px = small_text_px(game.height);
    let border = border_px(game.height);
    let (x, y, w, h) = options_panel(game.width, game.height);
    canvas.bordered_rect((x, y, w, h), border, BORDER, PANEL);

    if let Some(text) = game.tab.placeholder() {
        canvas.text_centered(text, x + w / 2.0, y + h / 2.0, px, QUIET);
    }

    draw_sliders(canvas, game);
    draw_checkboxes(canvas, game, game.checkboxes());
}

/// The name of a faction's logo among the disc's pictures.
fn faction_logo(faction: Faction) -> &'static str {
    match faction {
        Faction::Atreides => "atlogo",
        Faction::Harkonnen => "hklogo",
        Faction::Ordos => "orlogo",
    }
}

/// The name of a mini-house's logo among the disc's pictures, if it is one.
fn ally_logo(ally: Ally) -> Option<&'static str> {
    match ally {
        Ally::None => None,
        Ally::Tleilaxu => Some("tllogo"),
        Ally::Ix => Some("ixlogo"),
        Ally::Guild => Some("gulogo"),
        Ally::Fremen => Some("frlogo"),
        Ally::Sardaukar => Some("imlogo"),
    }
}

/// A faction's logo from the disc inside a thin ring filling the
/// given circle.
fn draw_faction(
    canvas: &mut Canvas,
    game: &Game,
    faction: Faction,
    (cx, cy, r): (f32, f32, f32),
    ring: Color,
) {
    canvas.bordered_circle((cx, cy), r, border_px(game.height), ring, BUTTON);
    if let Some(layer) = original::logo(faction_logo(faction)) {
        canvas.picture((cx, cy), r * LOGO_SHARE, layer);
    }
}

/// How wide text `px` big is in the disc's lettering as it comes, and the room the built-in
/// font would take, which it is never drawn wider than.
fn lettering_widths(lettering: &lettering::Lettering, text: &str, px: f32) -> (f32, f32) {
    let scale = font::CAP_HEIGHT * px / lettering.capital;
    let natural = lettering.advances(text).sum::<f32>() * scale;
    (natural, font::text_width(text) * px)
}

/// How wide text `px` big is drawn in the disc's lettering.
fn drawn_width(text: &str, px: f32) -> f32 {
    match original::lettering() {
        Some(lettering) => {
            let (natural, room) = lettering_widths(lettering, text, px);
            natural.min(room)
        }
        None => font::text_width(text) * px,
    }
}

fn outcome_look(outcome: Outcome) -> (&'static str, Color) {
    match outcome {
        Outcome::Victory => ("Victory", GOLD),
        Outcome::Defeat => ("Defeat", DEFEAT_RED),
    }
}

/// Where the original's scene of the battle's statistics, `SCORE.XBF`, has its title and its
/// outcome, `#title01` and `#accept`, down the screen as a share of its height; and its
/// window, `textbox`, across from the middle and down, as shares of it, which the table of
/// what was killed and lost fills.
const SCORE_TITLE: f32 = 0.086;
const SCORE_OUTCOME: f32 = 0.224;
const SCORE_WINDOW: [f32; 4] = [-0.230, 0.274, 0.210, 0.781];

/// What was killed and lost in the battle just ended, by kind, in the scene's window.
fn draw_battle_stats(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let px = 4.0 * s;
    let (cx, h) = (game.width / 2.0, game.height);
    canvas.text_centered("Battle Statistics", cx, SCORE_TITLE * h, 8.0 * s, GOLD);
    if let Some(outcome) = game.outcome {
        let (text, color) = outcome_look(outcome);
        canvas.text_centered(text, cx, SCORE_OUTCOME * h, 6.0 * s, color);
    }
    let [left, top, right, bottom] = SCORE_WINDOW;
    let across = |share: f32| cx + (left + share * (right - left)) * h;
    let (kind_x, killed_x, lost_x) = (across(0.08), across(0.62), across(0.86));
    // A row for the heading and each kind, the window's height shared among them.
    let step = (bottom - top) * h / 5.0;
    let header_y = top * h + step / 2.0;
    canvas.text_centered("Killed", killed_x, header_y, px, QUIET);
    canvas.text_centered("Lost", lost_x, header_y, px, QUIET);
    let rows = [
        ("Infantry", game.killed.infantry, game.lost.infantry),
        ("Vehicles", game.killed.vehicles, game.lost.vehicles),
        ("Aircraft", game.killed.aircraft, game.lost.aircraft),
        ("Buildings", game.killed.buildings, game.lost.buildings),
    ];
    for (i, (name, killed, lost)) in rows.into_iter().enumerate() {
        let y = header_y + (i + 1) as f32 * step;
        canvas.text_left(name, kind_x, y, px.round().max(1.0), TEXT);
        canvas.text_centered(&killed.to_string(), killed_x, y, px, TEXT);
        canvas.text_centered(&lost.to_string(), lost_x, y, px, TEXT);
    }
}

fn button_circle(b: Button) -> (f32, f32, f32) {
    (b.x + b.w / 2.0, b.y + b.h / 2.0, b.w / 2.0)
}

/// The terrain, the faction name in a campaign, and the minimap.
fn draw_battle(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let view = battlefield::View::new(game.camera, game.width, game.height);
    draw_world(canvas, game, &view, (game.width, game.height));
    draw_tower_ranges(canvas, game, &view);
    draw_strike_aim(canvas, game, &view);
    if !game.aiming_strike {
        draw_selection_box(canvas, game);
    }
    if let (Some(faction), Some(campaign), Some(mission)) =
        (game.faction, &game.campaign, game.mission)
    {
        let label = format!("{} - {}", faction.label(), campaign.title(mission));
        canvas.text_centered(&label, game.width / 2.0, 40.0 * s, 4.0 * s, TEXT);
    }
    draw_pip_frame(canvas, game);
    draw_energy_gauge(canvas, game);
    draw_battle_minimap(canvas, game);
    draw_money(canvas, game);
    draw_sidebar(canvas, game);
    draw_chat(canvas, game);
}

/// The battlefield as a camera sees it on a screen this wide and high: the ground, what lies
/// on it, and all that stands and goes on it.
fn draw_world(
    canvas: &mut Canvas,
    game: &Game,
    view: &battlefield::View,
    (width, height): (f32, f32),
) {
    let fog = game.fog.as_ref();
    original::draw_land(
        &mut canvas.ground,
        &mut canvas.water,
        game.battle_map,
        fog,
        view,
        width,
        height,
    );
    original::draw_spice(
        &mut canvas.decals,
        battlefield::terrain(game.battle_map),
        fog,
        view,
        width,
        height,
    );
    // The ink inkvine catapults' shells left, where the player sees it.
    let terrain = battlefield::terrain(game.battle_map);
    for splat in &game.combat.splats {
        let (x, _, z) = splat.at;
        if game.sight_at(x, z) == Sight::Visible {
            original::draw_splat(&mut canvas.decals, terrain, fog, splat);
        }
    }
    // And the radiation the Death Hand left.
    for stain in &game.combat.stains {
        let (x, _, z) = stain.at;
        if game.sight_at(x, z) == Sight::Visible {
            original::draw_stain(&mut canvas.decals, terrain, fog, stain);
        }
    }
    draw_map_objects(canvas, game, view);
    draw_combat(canvas, game, view);
}

/// Units as simple boxes, farthest first, for a backend with no depth to go by. Whatever
/// flies goes last.
fn draw_map_objects(canvas: &mut Canvas, game: &Game, view: &battlefield::View) {
    draw_order_lines(canvas, game, view);
    canvas.watchers = Some(models::Watchers {
        eye: view.position(),
        sun: sun_of(game),
        camera: true,
        mirrored: false,
    });
    let is_marked = |unit: &Unit| unit.selected || game.in_selection_drag(unit);
    let mut flying: Vec<&Unit> = game
        .units
        .iter()
        .filter(|u| u.altitude > 0.0 && game.shows(u))
        .collect();
    flying.sort_by(|a, b| (a.x + a.z).total_cmp(&(b.x + b.z)));
    // Farthest first: the screen's bottom lies where x and z both grow.
    let mut order: Vec<&Unit> = game
        .units
        .iter()
        .filter(|u| u.altitude <= 0.0 && game.shows(u))
        .collect();
    order.sort_by(|a, b| (a.x + a.z).total_cmp(&(b.x + b.z)));
    draw_on_threads(canvas, &order, |canvas, &unit| {
        draw_unit(canvas, game, view, unit);
        if is_marked(unit) {
            draw_selected_ring(canvas, game, view, unit);
        }
        draw_pips(canvas, game, view, unit);
        draw_medals(canvas, view, unit);
        draw_group_number(canvas, game, view, unit);
        draw_primary(canvas, game, view, unit);
    });
    for ruin in game
        .combat
        .ruins
        .iter()
        .filter(|r| game.sight_at(r.unit.x, r.unit.z) == Sight::Visible)
    {
        let [r, g, b, _] = team_color(ruin.unit.color);
        original::draw_ruin(canvas, ruin, [r, g, b]);
    }
    for wreck in game
        .combat
        .wrecks
        .iter()
        .filter(|w| game.sight_at(w.unit.x, w.unit.z) == Sight::Visible)
    {
        let seen = seen_by(game, view, &wreck.unit);
        draw_seen_model(canvas, game, &wreck.unit, seen);
        if seen == Seen::OnScreen {
            draw_flames(canvas, game, view, &wreck.unit);
        }
    }
    let terrain = battlefield::terrain(game.battle_map);
    for found in game
        .crates
        .iter()
        .filter(|c| game.sight_at(c.x, c.z) == Sight::Visible)
    {
        let (x, z) = (found.x, found.z);
        let y = terrain.height_at(x, z);
        original::draw_crate(canvas, found.kind, [x, y, z], game.battle_time());
    }
    for piece in &game.combat.debris {
        let ((x, y, z), ways) = piece.place();
        if game.sight_at(x, z) == Sight::Visible {
            original::draw_debris(canvas, piece.debris, [x, y, z], ways);
        }
    }
    // A body reaches no farther than this from where it fell.
    const BODY_REACH: f32 = 67.88;
    // The dead lie with the original's models, dying as it shows them.
    let bodies: Vec<_> = game
        .combat
        .bodies
        .iter()
        .filter(|body| {
            let (x, y, z) = (body.unit.x, body.unit.y, body.unit.z);
            game.sight_at(x, z) == Sight::Visible
                && view.ball_on_screen((x, y, z), BODY_REACH).is_some()
        })
        .collect();
    draw_on_threads(canvas, &bodies, |canvas, body| {
        let [r, g, b, _] = team_color(body.unit.color);
        original::draw_body(canvas, body, [r, g, b]);
    });
    draw_placing_squares(canvas, game, view);
    draw_placing_arrow(canvas, game, view);
    draw_on_threads(canvas, &flying, |canvas, &unit| {
        draw_carried(canvas, game, view, unit);
        draw_unit(canvas, game, view, unit);
        if is_marked(unit) {
            draw_selected_ring(canvas, game, view, unit);
        }
        draw_pips(canvas, game, view, unit);
        draw_medals(canvas, view, unit);
        draw_group_number(canvas, game, view, unit);
    });
    canvas.watchers = None;
}

/// Draws these things in their order, sharing them out over the CPU's cores once there are
/// enough of them to be worth it. Each share is drawn on a canvas of its own, and the shares
/// are put together in order, so what comes out is the same as drawing them one by one.
fn draw_on_threads<T: Sync>(
    canvas: &mut Canvas,
    things: &[T],
    draw: impl Fn(&mut Canvas, &T) + Sync,
) {
    /// How many things a thread must have to be worth starting.
    const THINGS_PER_THREAD: usize = 12;
    const THREADS_AT_MOST: usize = 8;
    static CORES: OnceLock<usize> = OnceLock::new();
    let cores = *CORES.get_or_init(|| thread::available_parallelism().map_or(1, usize::from));
    let threads = cores
        .min(THREADS_AT_MOST)
        .min(things.len() / THINGS_PER_THREAD);
    if threads < 2 {
        for thing in things {
            draw(canvas, thing);
        }
        return;
    }
    let watchers = canvas.watchers;
    let draw = &draw;
    let shares: Vec<Canvas> = thread::scope(|scope| {
        let workers: Vec<_> = things
            .chunks(things.len().div_ceil(threads))
            .map(|share| {
                scope.spawn(move || {
                    let mut own = Canvas {
                        watchers,
                        ..Canvas::default()
                    };
                    for thing in share {
                        draw(&mut own, thing);
                    }
                    own
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().expect("a drawing thread panicked"))
            .collect()
    });
    canvas
        .objects
        .reserve(shares.iter().map(|s| s.objects.len()).sum());
    for mut share in shares {
        canvas.objects.append(&mut share.objects);
        canvas.casters.append(&mut share.casters);
        canvas.screens.append(&mut share.screens);
        canvas.effects.append(&mut share.effects);
        canvas.decals.append(&mut share.decals);
        canvas.vertices.append(&mut share.vertices);
    }
}

/// Something small in the air that shows only by its shadow on the ground.
fn cast_only(canvas: &mut Canvas, (x, y, z): Point, half: f32) {
    let drawn = canvas.objects.len();
    draw_turned_box(
        canvas,
        (x, z, half, half, 0.0),
        (y - half, y + half),
        [0.0; 3],
    );
    let moved: Vec<WorldVertex> = canvas.objects.drain(drawn..).collect();
    canvas.casters.extend(moved);
}

/// How far over the ground what lies on it goes, to show over it in the depth test.
const OVER_GROUND: f32 = 1.81;

/// A disc lying on the ground, following the terrain under it.
/// The little squares a building being placed would take, each half as wide as its grid cell
/// and in its middle, lying on the ground: green where it can go, yellow for the way out of
/// what makes units, and red where it cannot go.
fn draw_placing_squares(canvas: &mut Canvas, game: &Game, view: &battlefield::View) {
    /// How far in from its grid lines each square stops.
    const INSET: f32 = 0.25;
    const ALPHA: f32 = 0.6;
    let terrain = battlefield::terrain(game.battle_map);
    for ((u, v), square) in game.placing_squares() {
        let color = match square {
            PlaceSquare::Free => PLACE_OK,
            PlaceSquare::Exit => PLACE_EXIT,
            PlaceSquare::Blocked => PLACE_NOT,
        };
        let color = with_alpha(color, ALPHA);
        let corner = |along: f32, across: f32| {
            let (x, z) = battlefield::grid_to_world(u as f32 + along, v as f32 + across);
            (
                (x, terrain.height_at(x, z).max(0.0) + OVER_GROUND, z),
                color,
            )
        };
        let (near, far) = (INSET, 1.0 - INSET);
        let [a, b, c, d] = [
            corner(near, near),
            corner(far, near),
            corner(far, far),
            corner(near, far),
        ];
        canvas.deep_fill(view, [a, b, c]);
        canvas.deep_fill(view, [a, c, d]);
    }
}

/// While a drag turns the building being placed, a small arrow lying on the ground just out
/// from the edge of its squares, pointing the way it will look.
fn draw_placing_arrow(canvas: &mut Canvas, game: &Game, view: &battlefield::View) {
    /// How long it is, about a square and a half, how long and wide its head is, and how wide
    /// its shaft.
    const LENGTH: f32 = 1.5 * battlefield::CELL_SIDE;
    const HEAD: (f32, f32) = (0.45, 0.25);
    const SHAFT: f32 = 0.08;
    const COLOR: [f32; 4] = [1.0, 1.0, 1.0, 0.8];
    let Some((plot, (out_x, out_z))) = game.placing_arrow() else {
        return;
    };
    let terrain = battlefield::terrain(game.battle_map);
    let (x, z) = plot.center();
    let corners = [
        (0, 0),
        (plot.cols, 0),
        (plot.cols, plot.rows),
        (0, plot.rows),
    ];
    let edge = corners
        .map(|(u, v)| {
            let (cx, cz) = battlefield::grid_to_world((plot.u + u) as f32, (plot.v + v) as f32);
            (cx - x) * out_x + (cz - z) * out_z
        })
        .into_iter()
        .fold(0.0, f32::max);
    let point = |along: f32, across: f32| {
        let (px, pz) = (
            x + out_x * along - out_z * across,
            z + out_z * along + out_x * across,
        );
        (
            (
                px,
                terrain.height_at(px, pz).max(0.0) + OVER_GROUND * 2.0,
                pz,
            ),
            COLOR,
        )
    };
    let tip = edge + LENGTH;
    let neck = tip - HEAD.0;
    let [a, b, c, d] = [
        point(edge, -SHAFT),
        point(neck, -SHAFT),
        point(neck, SHAFT),
        point(edge, SHAFT),
    ];
    canvas.deep_fill(view, [a, b, c]);
    canvas.deep_fill(view, [a, c, d]);
    canvas.deep_fill(
        view,
        [point(neck, -HEAD.1), point(tip, 0.0), point(neck, HEAD.1)],
    );
}

fn draw_draped_disc(
    canvas: &mut Canvas,
    game: &Game,
    view: &battlefield::View,
    center: (f32, f32),
    radius: f32,
    color: [f32; 3],
    alphas: (f32, f32),
) {
    let terrain = battlefield::terrain(game.battle_map);
    draw_disc(canvas, view, center, radius, color, alphas, |x, z| {
        terrain.height_at(x, z).max(0.0) + OVER_GROUND
    });
}

fn draw_disc(
    canvas: &mut Canvas,
    view: &battlefield::View,
    (x, z): (f32, f32),
    radius: f32,
    color: [f32; 3],
    (center_alpha, rim_alpha): (f32, f32),
    height: impl Fn(f32, f32) -> f32,
) {
    const WEDGES: usize = 40;
    let rim = |i: usize| {
        let (sin, cos) = (i as f32 / WEDGES as f32 * TAU).sin_cos();
        let (px, pz) = (x + radius * cos, z + radius * sin);
        (px, height(px, pz), pz)
    };
    let (middle, rim_color) = (
        with_alpha(color, center_alpha),
        with_alpha(color, rim_alpha),
    );
    for i in 0..WEDGES {
        canvas.deep_fill(
            view,
            [
                ((x, height(x, z), z), middle),
                (rim(i), rim_color),
                (rim(i + 1), rim_color),
            ],
        );
    }
}

/// Shots in the air and explosions, hidden by what is solid in front of them.
fn draw_combat(canvas: &mut Canvas, game: &Game, view: &battlefield::View) {
    let s = ui_scale(game.height);
    // What happens where the player cannot see stays hidden.
    let seen = |(x, _, z): (f32, f32, f32)| game.sight_at(x, z) == Sight::Visible;
    for beam in game
        .combat
        .beams
        .iter()
        .filter(|b| seen(b.from) || seen(b.to))
    {
        let (glow, core) = if beam.repair {
            (REPAIR_GLOW, REPAIR_CORE)
        } else {
            (LASER_GLOW, LASER_CORE)
        };
        canvas.deep_line(view, beam.from, beam.to, 9.0 * s, faded(glow, beam.life));
        let thin = (2.5 * s).max(1.0);
        canvas.deep_line(view, beam.from, beam.to, thin, faded(core, beam.life));
    }
    for flamelet in game.combat.flamelets.iter().filter(|f| seen(f.position)) {
        draw_flamelet(canvas, view, flamelet);
    }
    for streak in game.combat.streaks.iter().filter(|s| seen(s.from)) {
        // A short bright dash racing from the gun to what it hit, with a fainter line behind.
        let at = |t: f32| {
            (
                streak.from.0 + (streak.to.0 - streak.from.0) * t,
                streak.from.1 + (streak.to.1 - streak.from.1) * t,
                streak.from.2 + (streak.to.2 - streak.from.2) * t,
            )
        };
        let head = (1.0 - streak.life) * 1.3;
        let (front, back) = (head.min(1.0), (head - 0.4).clamp(0.0, 1.0));
        let thick = (3.0 * s).max(1.5);
        canvas.deep_line(
            view,
            at(0.0),
            at(front),
            thick * 0.5,
            faded(GUN_TRAIL, streak.life),
        );
        canvas.deep_line(view, at(back), at(front), thick, GUN_STREAK);
    }
    for effect in game.combat.effects.iter().filter(|e| seen(e.at)) {
        original::draw_effect(canvas, effect);
    }
    for missile in game.combat.missiles.iter().filter(|m| seen(m.position)) {
        let flight = (missile.position, missile.direction);
        original::draw_shot(canvas, flight, missile.gun(), missile.flown());
        cast_only(canvas, missile.position, 2.263);
    }
    for shell in game.combat.shells.iter().filter(|s| seen(s.position())) {
        let (x, y, z) = shell.position();
        let (bx, by, bz) = shell.a_moment_ago();
        let (dx, dy, dz) = (x - bx, y - by, z - bz);
        let length = (dx * dx + dy * dy + dz * dz).sqrt().max(0.004525);
        let flight = ((x, y, z), (dx / length, dy / length, dz / length));
        original::draw_shot(canvas, flight, shell.gun(), shell.flown());
        cast_only(canvas, (x, y, z), 3.62);
    }
    // The palaces' superweapons, as the disc has them: the Death Hand's missile on its way,
    // seen from wherever it is, and their sights.
    for launch in &game.combat.launches {
        if let Some((at, way)) = launch.missile() {
            original::draw_death_hand(canvas, at, way, launch.age);
        }
    }
    for spectacle in game.combat.spectacles.iter().filter(|p| seen(p.at)) {
        let palace = spectacle
            .palace
            .and_then(|id| game.units.iter().find(|u| u.alive && u.id == id));
        original::draw_spectacle(canvas, spectacle, palace);
    }
    // What went up, in the rules' explosions as the disc has them.
    for burst in game.combat.bursts.iter().filter(|b| seen(b.at)) {
        original::draw_burst(canvas, burst);
    }
    for particle in game.combat.particles.iter().filter(|p| seen(p.position)) {
        draw_particle(canvas, view, particle);
    }
    for wisp in game.combat.wisps.iter().filter(|w| seen(w.position)) {
        draw_wisp(canvas, view, wisp);
    }
    for mote in game.combat.motes.iter().filter(|m| seen(m.position)) {
        draw_mote(canvas, game, view, mote);
    }
    // The starport's frigate, as the disc has it.
    for frigate in game.frigates() {
        let [r, g, b, _] = team_color(frigate.color);
        original::draw_frigate(canvas, frigate, [r, g, b], game.battle_time());
    }
    // The sandworms and their signs, as the disc has them.
    let terrain = battlefield::terrain(game.battle_map);
    let ground = |(x, z): (f32, f32)| terrain.height_at(x, z);
    for sign in game
        .worms
        .signs
        .iter()
        .filter(|s| seen((s.at.0, ground(s.at), s.at.1)))
    {
        original::draw_wormsign(canvas, sign, ground(sign.at));
    }
    for worm in &game.worms.surface {
        let at = (worm.x, worm.z);
        if seen((at.0, ground(at), at.1)) {
            original::draw_surface_worm(canvas, worm, ground(at), game.battle_time());
        }
    }
    if let Some(worm) = game
        .worms
        .rising
        .as_ref()
        .filter(|w| seen((w.at.0, ground(w.at), w.at.1)))
    {
        original::draw_rising_worm(canvas, worm, ground(worm.at));
    }
    for tornado in game.combat.tornados.iter().filter(|t| seen(t.at)) {
        original::draw_tornado(canvas, tornado, game.battle_time());
    }
}

/// A soft round puff: a spark adds its light and shrinks as it cools, and smoke covers what is
/// behind it and spreads as it fades.
fn draw_particle(
    canvas: &mut Canvas,
    view: &battlefield::View,
    particle: &crate::weapons::Particle,
) {
    let life = particle.life;
    let grown = if particle.smoke {
        particle.size * (2.0 - life)
    } else {
        particle.size * (0.4 + 0.6 * life)
    };
    let tint = particle.smoke.then_some(SMOKE);
    draw_puff(canvas, view, particle.position, grown, life, tint);
}

/// A wisp of vapor or dust, spreading and thinning as it goes.
fn draw_wisp(canvas: &mut Canvas, view: &battlefield::View, wisp: &crate::weapons::Wisp) {
    let grown = wisp.size * (2.0 - wisp.life);
    let opacity = 0.7 * wisp.life;
    draw_puff(
        canvas,
        view,
        wisp.position,
        grown,
        opacity,
        Some(wisp.color),
    );
}

/// A puff this big at a point: smoke of a tint covering what is behind it, or without one a
/// spark adding its light, as strong as its life left.
fn draw_puff(
    canvas: &mut Canvas,
    view: &battlefield::View,
    (x, y, z): Point,
    grown: f32,
    life: f32,
    tint: Option<[f32; 3]>,
) {
    let (Some((mx, my, depth)), Some(above)) =
        (view.project_deep(x, y, z), view.project(x, y + grown, z))
    else {
        return;
    };
    const WEDGES: usize = 8;
    let reach = (my - above.1).abs().max(1.0);
    let rim = |i: usize| {
        let (sin, cos) = (i as f32 / WEDGES as f32 * TAU).sin_cos();
        (mx + reach * cos, my + reach * sin)
    };
    for i in 0..WEDGES {
        let corners = [(mx, my), rim(i), rim(i + 1)];
        let (middle, edge) = if let Some(tint) = tint {
            let dark = Vertex::new(corners[0], with_alpha(tint, 0.85 * life));
            (dark, with_alpha(tint, 0.0))
        } else {
            let glow = [life, life * (0.3 + 0.6 * life), 0.3 * life * life];
            (Vertex::light(corners[0], glow), [0.0; 4])
        };
        canvas.effects.extend([
            EffectVertex::of(middle, depth),
            EffectVertex::of(Vertex::new(corners[1], edge), depth),
            EffectVertex::of(Vertex::new(corners[2], edge), depth),
        ]);
    }
}

/// A particle of one of the models' particle systems: its picture facing the camera, colored
/// as its system has it, added to what is behind it or seen through, as the original draws
/// them. It is brought towards the camera by half its width, and shrunk to look as big as it
/// is, so that the ground or the wall it is given off at does not cut it.
fn draw_mote(
    canvas: &mut Canvas,
    game: &Game,
    view: &battlefield::View,
    mote: &crate::weapons::Mote,
) {
    let Some(look) = original::mote_look(mote) else {
        return;
    };
    let (x, y, z) = mote.position;
    let eye = view.position();
    let toward = [eye[0] - x, eye[1] - y, eye[2] - z];
    let far = (toward[0] * toward[0] + toward[1] * toward[1] + toward[2] * toward[2]).sqrt();
    if far <= look.half * 2.0 {
        return;
    }
    let toward = toward.map(|c| c / far);
    let right = unit_vector(cross([0.0, 1.0, 0.0], toward));
    let up = cross(toward, right);
    let half = look.half * (far - look.half) / far;
    let middle = offset([x, y, z], toward, look.half);
    let terrain = battlefield::terrain(game.battle_map);
    let corner = |across: f32, down: f32| {
        let at = offset(offset(middle, right, across * half), up, -down * half);
        WorldVertex {
            x: at[0],
            y: at[1],
            z: at[2],
            normal: toward,
            r: look.color[0],
            g: look.color[1],
            b: look.color[2],
            seen: battlefield::edge_light(terrain.extent(), at[0], at[2]),
            level: look.level,
            stain: [0.0; 3],
            picture: [(across + 1.0) / 2.0, (down + 1.0) / 2.0, look.layer as f32],
            team: [0.0; 3],
            fog: battlefield::fog_at(game.fog.as_ref(), at[0], at[2]),
        }
    };
    let [a, b, c, d] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(across, down)| corner(across, down));
    canvas.decals.extend([a, b, c, a, c, d]);
}

/// A flame turret's tongue of fire: yellow down the middle of the blast, then orange, and red
/// out at its edge and as it dies away.
fn draw_flamelet(
    canvas: &mut Canvas,
    view: &battlefield::View,
    flamelet: &crate::weapons::Flamelet,
) {
    const CORE: [f32; 3] = [1.0, 0.85, 0.25];
    const MIDDLE: [f32; 3] = [1.0, 0.42, 0.06];
    const RIM: [f32; 3] = [0.85, 0.1, 0.03];
    let mix = |from: [f32; 3], to: [f32; 3], by: f32| -> [f32; 3] {
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * by)
    };
    let heat = flamelet.heat * flamelet.life.sqrt();
    let color = if heat > 0.5 {
        mix(MIDDLE, CORE, (heat - 0.5) * 2.0)
    } else {
        mix(RIM, MIDDLE, heat * 2.0)
    };
    let size = flamelet.size * (1.8 - flamelet.life * 0.8);
    let glow = color.map(|c| c * flamelet.life.min(0.5) * 1.2);
    draw_glare(canvas, view, flamelet.position, size, glow);
}

/// Around each of the player's selected things whose rules give it a `RangeIndicator`, the wall
/// GAME.EXE stands on its range (0x51d660): 90 pieces round a circle half a tile past that many
/// tiles, from 20 under the lowest ground on it to 32 over the highest, painted down its
/// picture as `range_wall_bands` says, and seen through by its alpha. GAME.EXE paints
/// its outside whole and its inside two thirds as bright, each seen from its own side only.
fn draw_tower_ranges(canvas: &mut Canvas, game: &Game, view: &battlefield::View) {
    const PIECES: usize = 90;
    /// How many points round the circle GAME.EXE finds the ground's height at, 8 degrees
    /// apart from the first at 8 (0x51d9a9).
    const SOUNDINGS: usize = 44;
    const OVER: f32 = 32.0;
    const UNDER: f32 = 20.0;
    const INSIDE: f32 = 2.0 / 3.0;
    let Some(colors) = original::range_wall() else {
        return;
    };
    let terrain = battlefield::terrain(game.battle_map);
    let [ex, _, ez] = view.position();
    for thing in game
        .units
        .iter()
        .filter(|u| u.selected && u.owner == game.player)
    {
        let Some(tiles) = thing.role.range_indicator() else {
            continue;
        };
        let radius = f32::from(tiles) * battlefield::CELL_SIDE + battlefield::CELL_SIDE / 2.0;
        let round = |angle: f32| {
            let (sin, cos) = angle.sin_cos();
            (thing.x + radius * cos, thing.z + radius * sin)
        };
        let heights = (1..=SOUNDINGS).map(|n| {
            let (x, z) = round(n as f32 / SOUNDINGS as f32 * TAU * 44.0 / 45.0);
            terrain.height_at(x, z)
        });
        let (low, high) = heights.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
        let bands = range_wall_bands(high + OVER, low - UNDER, colors);
        for piece in 0..PIECES {
            let (a, b) = (
                round(piece as f32 / PIECES as f32 * TAU),
                round((piece + 1) as f32 / PIECES as f32 * TAU),
            );
            // Its outside is seen where the eye is beyond the piece, away from the middle.
            let (mx, mz) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            let outside = (mx - thing.x) * (ex - mx) + (mz - thing.z) * (ez - mz) > 0.0;
            let shade = if outside { 1.0 } else { INSIDE };
            let color = |[r, g, b, a]: [f32; 4]| [r * shade, g * shade, b * shade, a];
            for pair in bands.windows(2) {
                let [(upper, above), (lower, below)] = [pair[0], pair[1]];
                let corner = |(x, z): (f32, f32), y: f32| (x, y, z);
                let (above, below) = (color(above), color(below));
                canvas.deep_fill(
                    view,
                    [
                        (corner(a, upper), above),
                        (corner(b, upper), above),
                        (corner(b, lower), below),
                    ],
                );
                canvas.deep_fill(
                    view,
                    [
                        (corner(a, upper), above),
                        (corner(b, lower), below),
                        (corner(a, lower), below),
                    ],
                );
            }
        }
    }
}

/// The heights a range wall from `top` down to `bottom` changes color at, from its top, and
/// its color at each, as GAME.EXE paints it down the picture whose colors down its edge are
/// `colors`: from 1/64 of the way down at its top to a 256th of its height at its foot, but no
/// further than 63/64 (0x51dbdc), evenly between, blending from one texel's middle to the
/// next's.
fn range_wall_bands(top: f32, bottom: f32, colors: &[[f32; 4]]) -> Vec<(f32, [f32; 4])> {
    const FIRST: f32 = 1.0 / 64.0;
    const LAST: f32 = 63.0 / 64.0;
    const PER_UNIT: f32 = 1.0 / 256.0;
    let rows = colors.len() as f32;
    let foot = ((top - bottom) * PER_UNIT).min(LAST);
    let color_at = |v: f32| {
        let at = (v * rows - 0.5).clamp(0.0, rows - 1.0);
        let (row, share) = (at.floor() as usize, at.fract());
        let next = (row + 1).min(colors.len() - 1);
        std::array::from_fn(|n| colors[row][n] + (colors[next][n] - colors[row][n]) * share)
    };
    let height_at = |v: f32| top - (v - FIRST) / (foot - FIRST).max(f32::EPSILON) * (top - bottom);
    let middles = (0..colors.len())
        .map(|row| (row as f32 + 0.5) / rows)
        .filter(|&v| v > FIRST && v < foot);
    [FIRST]
        .into_iter()
        .chain(middles)
        .chain([foot])
        .map(|v| (height_at(v), color_at(v)))
        .collect()
}

/// While the superweapon waits for a click, a ring on the ground shows what it would hit.
fn draw_strike_aim(canvas: &mut Canvas, game: &Game, view: &battlefield::View) {
    const SIDES: usize = 48;
    if !game.aiming_strike {
        return;
    }
    let Some((x, z)) = game.land_under_cursor() else {
        return;
    };
    let Some(radius) = game.superweapon().map(super::weapons::Superweapon::reach) else {
        return;
    };
    draw_draped_disc(canvas, game, view, (x, z), radius, POISON_FILL, (0.05, 0.2));
    let thickness = (3.0 * ui_scale(game.height)).max(1.0);
    let point = |i: usize| {
        let (sin, cos) = (i as f32 / SIDES as f32 * TAU).sin_cos();
        view.project(x + radius * cos, 0.9051, z + radius * sin)
    };
    for i in (0..SIDES).step_by(2) {
        if let (Some(a), Some(c)) = (point(i), point(i + 1)) {
            canvas.line(a, c, thickness, with_alpha(POISON_FILL, 1.0));
        }
    }
}

/// The number key a selected unit is under, beside it.
fn draw_group_number(canvas: &mut Canvas, game: &Game, view: &battlefield::View, unit: &Unit) {
    if !unit.selected {
        return;
    }
    let Some(number) = game.group_number(unit.id) else {
        return;
    };
    let Some((x, y)) = view.project(unit.x, unit.pick_height() + 45.25, unit.z) else {
        return;
    };
    let s = ui_scale(game.height);
    let px = small_text_px(game.height);
    canvas.text_centered(&number.to_string(), x + 22.0 * s, y, px, TEXT);
}

/// A row of pips over a unit: for a machine short of rockets, lit for those
/// it has left and dark for those it has fired; and for an APC of the player's with anyone on
/// board, lit for the seats taken.
fn draw_pips(canvas: &mut Canvas, game: &Game, view: &battlefield::View, unit: &Unit) {
    let pips = match (unit.rockets_left(), unit.role.rocket_load()) {
        (Some(left), Some(load)) if left < load => Some((left, load)),
        _ if unit.owner == game.player && unit.role.carries_infantry() => {
            let aboard = unit.passengers.iter().flatten().count() as u8;
            (aboard > 0).then_some((aboard, units::APC_ROOM as u8))
        }
        _ => None,
    };
    let Some((left, load)) = pips else {
        return;
    };
    let Some((x, y)) = view.project(unit.x, unit.pick_height() + 45.25, unit.z) else {
        return;
    };
    let s = ui_scale(game.height);
    let (pip, gap) = ((3.0 * s).max(2.0), (1.5 * s).max(1.0));
    let width = f32::from(load) * (pip + gap) - gap;
    let top = y + (7.0 * s).max(4.0);
    for i in 0..load {
        let color = if i < left {
            ROCKET_PIP
        } else {
            ROCKET_PIP_GONE
        };
        let px = x - width / 2.0 + f32::from(i) * (pip + gap);
        canvas.rect(px, top, pip, pip, color);
    }
}

/// "Primary" over the player's selected building that makes the units of its kind, once there
/// is more than one of them.
fn draw_primary(canvas: &mut Canvas, game: &Game, view: &battlefield::View, unit: &Unit) {
    if !unit.selected
        || unit.owner != game.player
        || !units::is_primary_of_several(&game.units, unit)
    {
        return;
    }
    let Some((x, y)) = view.project(unit.x, unit.pick_height() + 45.25, unit.z) else {
        return;
    };
    let s = ui_scale(game.height);
    canvas.text_centered("Primary", x, y - 12.0 * s, chat_px(game), GOLD);
}

/// A unit's chevrons over it, the disc's for its rank added to what is behind them, as the
/// original hangs them.
fn draw_medals(canvas: &mut Canvas, view: &battlefield::View, unit: &Unit) {
    if let Some((layer, size, top, over)) = original::chevrons(unit) {
        let y = unit.y + unit.altitude;
        let (Some((x, high)), Some((_, low))) = (
            view.project(unit.x, y + top, unit.z),
            view.project(unit.x, y + top - size, unit.z),
        ) else {
            return;
        };
        let side = low - high;
        let corner = |(u, v): (f32, f32)| {
            let at = (x + (u - 0.5) * side, high + v * side);
            if over {
                Vertex::pictured(at, (u, v), layer)
            } else {
                Vertex {
                    u,
                    v,
                    layer: layer as f32,
                    ..Vertex::light(at, [1.0; 3])
                }
            }
        };
        canvas.vertices.extend(
            [
                (0.0, 0.0),
                (1.0, 0.0),
                (1.0, 1.0),
                (0.0, 0.0),
                (1.0, 1.0),
                (0.0, 1.0),
            ]
            .map(corner),
        );
    }
}

/// For each selected unit, a dashed line along the ground to what it was told to do: red to
/// the unit or place it is after, for as long as it is after one, or green to where it is
/// going.
fn draw_order_lines(canvas: &mut Canvas, game: &Game, view: &battlefield::View) {
    for unit in game.units.iter().filter(|u| u.selected) {
        let after = match unit.target {
            Some(Target::Place(x, z)) => Some((x, z)),
            Some(
                Target::Unit(id) | Target::Forced(id) | Target::Rescue(id) | Target::RunOver(id),
            ) => game
                .units
                .iter()
                .find(|u| u.alive && u.id == id && game.shows(u))
                .map(|u| (u.x, u.z)),
            None => None,
        };
        let from = (unit.x, unit.z);
        match after {
            Some(to)
                if matches!(unit.role, Role::AtRepairUnit | Role::AdvCarryall)
                    && !matches!(unit.target, Some(Target::RunOver(_))) =>
            {
                draw_dashed_line(canvas, game, view, from, to, HEAL_LINE);
            }
            Some(to) => draw_dashed_line(canvas, game, view, from, to, ATTACK_LINE),
            None if unit.is_moving() => {
                draw_dashed_line(canvas, game, view, from, unit.destination, ORDER_LINE);
            }
            None => {
                if let Some(point) = unit.gathering {
                    draw_dashed_line(canvas, game, view, from, point, ORDER_LINE);
                    draw_gathering_flag(canvas, game, point);
                }
            }
        }
    }
    // The waypoints still ahead on the selected units' routes, a flag at each.
    for point in game.waypoints() {
        draw_gathering_flag(canvas, game, point);
    }
}

/// A red triangular flag on a pole, stirring a little, where a building sends what it makes. It
/// leans towards the camera, or from straight above it would hardly show.
fn draw_gathering_flag(canvas: &mut Canvas, game: &Game, (x, z): (f32, f32)) {
    const POLE_HEIGHT: f32 = 67.88;
    const FLAG_TALL: f32 = 22.63;
    const FLAG_LEANS: f32 = 31.68;
    const FLAG_LONG: f32 = 45.25;
    let ground = battlefield::terrain(game.battle_map)
        .height_at(x, z)
        .max(0.0);
    let top = ground + POLE_HEIGHT;
    draw_turned_box(
        canvas,
        (x, z, 1.584, 1.584, 0.0),
        (ground, top),
        [0.82, 0.82, 0.8],
    );
    let stir = (game.screen_elapsed() * 3.0 + x * 0.0221).sin() * 3.168;
    let normal = unit_vector([0.0, FLAG_LEANS, FLAG_TALL]);
    canvas.objects.extend(
        [
            (x, top, z),
            (x, top - FLAG_TALL, z + FLAG_LEANS),
            (
                x + FLAG_LONG,
                top - FLAG_TALL / 2.0 + stir,
                z + FLAG_LEANS / 2.0,
            ),
        ]
        .map(|point| WorldVertex::solid(point, normal, GATHERING_FLAG)),
    );
}

fn draw_dashed_line(
    canvas: &mut Canvas,
    game: &Game,
    view: &battlefield::View,
    from: (f32, f32),
    to: (f32, f32),
    color: Color,
) {
    const DASH: f32 = 20.36;
    const GAP: f32 = 13.58;
    let thickness = (2.0 * ui_scale(game.height)).max(1.0);
    let screen = (0.0, 0.0, game.width, game.height);
    let terrain = battlefield::terrain(game.battle_map);
    let (to_x, to_z) = (to.0 - from.0, to.1 - from.1);
    let length = to_x.hypot(to_z);
    let (dir_x, dir_z) = (to_x / length, to_z / length);
    let mut along = 0.0;
    while along < length {
        let end = (along + DASH).min(length);
        let a = (from.0 + dir_x * along, from.1 + dir_z * along);
        let b = (from.0 + dir_x * end, from.1 + dir_z * end);
        // Along the land itself, so that it meets what stands at its end.
        let on_land = |(x, z): (f32, f32)| view.project(x, terrain.height_at(x, z).max(0.0), z);
        let visible = on_land(a)
            .zip(on_land(b))
            .and_then(|(a, b)| battlefield::clip_to_rect(a, b, screen));
        if let Some((a, b)) = visible {
            canvas.line(a, b, thickness, color);
        }
        along += DASH + GAP;
    }
}

/// A vehicle hanging under its carryall on two cables.
fn draw_carried(canvas: &mut Canvas, game: &Game, view: &battlefield::View, carrier: &Unit) {
    let cables = |canvas: &mut Canvas, bottom_y: f32| {
        let (sin, cos) = carrier.heading.sin_cos();
        for side in [-6.788, 6.788] {
            let (x, z) = (carrier.x - sin * side, carrier.z + cos * side);
            let top = (x, carrier.y + carrier.altitude, z);
            let bottom = (x, bottom_y + 11.31, z);
            canvas.solid_bar(top, bottom, 0.5431, [cos, 0.0, sin], CABLE);
        }
    };
    if let Some(stolen) = stolen_by(game, carrier) {
        // It draws itself, being in the battle still.
        cables(canvas, stolen.y + stolen.altitude);
    }
    if let Some(load) = game.carried.iter().find(|load| load.carrier == carrier.id) {
        cables(canvas, load.vehicle.y);
        draw_seen_model(canvas, game, &load.vehicle, seen_by(game, view, carrier));
    }
}

/// The enemy vehicle this carryall has hold of, if any.
fn stolen_by<'a>(game: &'a Game, carrier: &Unit) -> Option<&'a Unit> {
    game.units
        .iter()
        .find(|u| u.alive && u.theft.is_some_and(|theft| theft.carrier == carrier.id))
}

/// Which way, and how far, the fight throws something that is in one right now, as it is seen.
fn shaken(game: &Game, unit: &Unit, seed: f32) -> Unit {
    let time = game.battle_time() * 37.0 + seed;
    let mut shown = *unit;
    shown.x += 3.168 * time.sin();
    shown.z += 2.263 * (time * 1.3).cos();
    shown.heading += 0.12 * (time * 0.7).sin();
    shown
}

/// How much of a unit is worth drawing this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Seen {
    OnScreen,
    /// Off the screen, with its shadow reaching onto it.
    ShadowOnly,
    /// Neither it nor its shadow is on the screen.
    Unseen,
}

/// A ball around all of a unit that is drawn: its middle and its radius.
fn bounds(unit: &Unit) -> (Point, f32) {
    let height = match (unit.kind, unit.role) {
        (UnitKind::Infantry, _) => 31.68,
        (_, Role::AtMinotaurus) => 61.09,
        (_, Role::AtMongoose) => 42.99,
        (_, Role::HkDevastator) => 144.8,
        // Its pipe stands high once it is deployed.
        // Its drill sticks out a long way in front.
        (_, Role::Mcv) => 135.8,
        // Its cannon stands high once it is deployed.
        (_, Role::OrKobra) => 104.1,
        // It may have a vehicle hanging under it.
        (_, Role::AdvCarryall | Role::Carryall) => 99.56,
        (_, Role::Harvester) => 63.36,
        (UnitKind::Vehicle | UnitKind::Aircraft, _) => 22.63,
        (UnitKind::Tower, _) => (units::TUBE_HEIGHT + 0.4) * unit.stretch()[1],
        (UnitKind::Building, role) => role.building_top(unit.house),
    };
    let middle = (unit.x, unit.y + unit.altitude + height / 2.0, unit.z);
    (middle, unit.radius() * 1.5 + height / 2.0)
}

/// How much of a unit the camera can see: of it, or of its shadow on the ground.
fn seen_by(game: &Game, view: &battlefield::View, unit: &Unit) -> Seen {
    let (middle, radius) = bounds(unit);
    if view.ball_on_screen(middle, radius).is_some() {
        return Seen::OnScreen;
    }
    // The shadow lies between its foot and where the sun throws its top, on the ground.
    let top = middle.1 + radius - unit.y;
    let [sx, sy, sz] = sun_of(game);
    let thrown = (-sx / sy * top, -sz / sy * top);
    let shadow = (unit.x + thrown.0 / 2.0, unit.y, unit.z + thrown.1 / 2.0);
    let reach = radius + thrown.0.hypot(thrown.1) / 2.0;
    if view.ball_on_screen(shadow, reach).is_some() {
        Seen::ShadowOnly
    } else {
        Seen::Unseen
    }
}

fn draw_unit(canvas: &mut Canvas, game: &Game, view: &battlefield::View, unit: &Unit) {
    // A sandworm's body is drawn as the worm.
    if unit.role == Role::SurfaceWorm {
        return;
    }
    let seen = seen_by(game, view, unit);
    if let Some(theft) = unit.theft {
        // A vehicle's model stands on its y, however high it has been lifted.
        let mut lifted = *unit;
        lifted.y += unit.altitude;
        lifted.altitude = 0.0;
        let shown = if theft.struggle > 0.0 {
            shaken(game, &lifted, 0.0)
        } else {
            lifted
        };
        draw_seen_model(canvas, game, &shown, seen);
        return;
    }
    let is_fighting = unit.role == Role::AdvCarryall
        && stolen_by(game, unit)
            .is_some_and(|stolen| stolen.theft.is_some_and(|theft| theft.struggle > 0.0));
    let shaken_unit = is_fighting.then(|| shaken(game, unit, 2.0));
    let unit = shaken_unit.as_ref().unwrap_or(unit);
    draw_seen_model(canvas, game, unit, seen);
    if seen == Seen::OnScreen && !unit.is_under_construction() {
        for glint in original::glints(unit, game.battle_time()) {
            draw_glare(canvas, view, glint, GLINT_SIZE, GLINT_COLOR);
        }
    }
    if seen == Seen::OnScreen && burns_with_flames(unit) {
        draw_flames(canvas, game, view, unit);
    }
}

/// A unit's model with as much of it as can be seen, stained as it is: on the screen, or off
/// it only as what casts its shadow.
fn draw_seen_model(canvas: &mut Canvas, game: &Game, unit: &Unit, seen: Seen) {
    let drawn = canvas.objects.len();
    match seen {
        Seen::OnScreen => {
            draw_standing_model(canvas, game, unit);
            stain_model(canvas, drawn, unit);
            if unit.is_cloaked()
                && let Some(shimmer) = original::stealth(game.battle_time())
            {
                cloak_model(canvas, drawn, shimmer);
            }
        }
        Seen::ShadowOnly => {
            let watchers = canvas.watchers;
            canvas.watchers = watchers.map(|w| models::Watchers { camera: false, ..w });
            draw_standing_model(canvas, game, unit);
            canvas.watchers = watchers;
            let shadow: Vec<WorldVertex> = canvas.objects.drain(drawn..).collect();
            canvas.casters.extend(shadow);
        }
        Seen::Unseen => {}
    }
}

/// A unit's model as it stands now, with what marks it as stricken.
fn draw_standing_model(canvas: &mut Canvas, game: &Game, unit: &Unit) {
    draw_unit_model(canvas, game, unit);
    if unit.is_stricken() {
        original::draw_mark(canvas, unit, game.battle_time());
    }
}

/// How big the glow is where a model marks a light, and its warm white.
const GLINT_SIZE: f32 = 9.051;
const GLINT_COLOR: [f32; 3] = [1.0, 0.92, 0.75];

/// A round glow of light, brightest in its middle.
fn draw_glare(canvas: &mut Canvas, view: &battlefield::View, at: Point, size: f32, glow: [f32; 3]) {
    const WEDGES: usize = 8;
    let (x, y, z) = at;
    let (Some((mx, my, depth)), Some(above)) =
        (view.project_deep(x, y, z), view.project(x, y + size, z))
    else {
        return;
    };
    let reach = (my - above.1).abs().max(1.0);
    let rim = |i: usize| {
        let (sin, cos) = (i as f32 / WEDGES as f32 * TAU).sin_cos();
        (mx + reach * cos, my + reach * sin)
    };
    for i in 0..WEDGES {
        canvas.effects.extend([
            EffectVertex::of(Vertex::light((mx, my), glow), depth),
            EffectVertex::of(Vertex::new(rim(i), [0.0; 4]), depth),
            EffectVertex::of(Vertex::new(rim(i + 1), [0.0; 4]), depth),
        ]);
    }
}

/// Shows what was just drawn of an invisible unit as the original does, painted all over
/// with the picture of its shimmer, `shimmer`, and seen through as much as that shows. Only
/// its own side ever sees it.
fn cloak_model(canvas: &mut Canvas, drawn: usize, shimmer: usize) {
    let painted = canvas.objects.drain(drawn..).map(|vertex| WorldVertex {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        level: original::SEEN_THROUGH,
        stain: [0.0; 3],
        team: [0.0; 3],
        picture: [vertex.picture[0], vertex.picture[1], shimmer as f32],
        ..vertex
    });
    canvas.decals.extend(painted);
}

/// Marks what was just drawn of a unit with how black it has gone, and where on the unit each
/// corner is, so that the stains stay put on it as it moves and turns.
fn stain_model(canvas: &mut Canvas, drawn: usize, unit: &Unit) {
    let amount = (unit.wear() - units::STAINS_PAST) / (1.0 - units::STAINS_PAST);
    if amount <= 0.0 {
        return;
    }
    let (sin, cos) = unit.heading.sin_cos();
    // Each unit has its own stains, from a small number that keeps the noise precise.
    let own = (unit.id % 23) as f32 * 3.7;
    for vertex in &mut canvas.objects[drawn..] {
        let (dx, dy, dz) = (vertex.x - unit.x, vertex.y - unit.y, vertex.z - unit.z);
        vertex.stain = [
            (dx * cos + dz * sin + dy * 0.7) * 0.0221 + own,
            (dz * cos - dx * sin - dy * 0.6) * 0.0221,
            amount,
        ];
    }
}

/// Whether flames stand on it: what is badly damaged, but a building or a tower, which burns
/// as its badly damaged model shows it, with that model's own fire, as the original's do.
fn burns_with_flames(unit: &Unit) -> bool {
    unit.wear() > units::BURNS_PAST && !unit.kind.is_building()
}

/// Flames standing on what is badly damaged: blades of light licking up from it, more of them
/// on what is bigger.
fn draw_flames(canvas: &mut Canvas, game: &Game, view: &battlefield::View, unit: &Unit) {
    let size = unit.radius().max(18.1);
    let count = (size * 0.08839) as usize + 2;
    let time = game.battle_time();
    let top = unit.pick_height();
    for i in 0..count {
        // Spread out over the unit by the golden angle, each flickering in its own time.
        let seed = i as f32 * 2.4 + unit.id as f32;
        let (sin, cos) = seed.sin_cos();
        let out = size * 0.55 * ((i as f32 + 0.5) / count as f32).sqrt();
        let (x, z) = (unit.x + cos * out, unit.z + sin * out);
        let tall = (0.35 + 0.25 * (time * 11.0 + seed).sin()) * (31.68 + size * 0.5);
        let half = 4.073 + 0.05 * size;
        let tip = (x + 2.715 * (time * 7.0 + seed).sin(), top + tall, z);
        let hot = [0.75, 0.32, 0.05];
        canvas.deep_light(
            view,
            [
                ((x - half, top - 4.525, z), hot),
                ((x + half, top - 4.525, z), hot),
                (tip, [0.0; 3]),
            ],
        );
        canvas.deep_light(
            view,
            [
                ((x, top - 4.525, z - half), hot),
                ((x, top - 4.525, z + half), hot),
                (tip, [0.0; 3]),
            ],
        );
    }
}

/// A unit's model, a projector's replica's made to look like one.
fn draw_unit_model(canvas: &mut Canvas, game: &Game, unit: &Unit) {
    let drawn = [&canvas.objects, &canvas.decals, &canvas.screens].map(Vec::len);
    let [r, g, b, _] = team_color(unit.looks());
    original::draw(canvas, unit, [r, g, b], game.battle_time());
    if unit.is_replica() {
        show_as_replica(canvas, drawn, unit);
    }
}

/// Makes what was drawn since there were this many corners of objects, decals and screens look
/// a replica: unshaded, at its pictures' own brightness, as GAME.EXE draws one, its corners
/// white with no normals to light them by (0x4f8260, 0x411fad), and swelling or shrinking as it
/// comes or fades.
fn show_as_replica(canvas: &mut Canvas, drawn: [usize; 3], unit: &Unit) {
    let scale = unit.projection_scale();
    let place = |vertex: &mut WorldVertex| {
        vertex.x = unit.x + (vertex.x - unit.x) * scale;
        vertex.y = unit.y + (vertex.y - unit.y) * scale;
        vertex.z = unit.z + (vertex.z - unit.z) * scale;
    };
    let [objects, decals, screens] = drawn;
    for vertex in &mut canvas.objects[objects..] {
        vertex.level = original::UNSHADED;
        place(vertex);
    }
    for vertex in &mut canvas.decals[decals..] {
        // What is seen through and lit as the model is shown in its own colors.
        vertex.level = vertex.level.min(original::SEEN_THROUGH);
        place(vertex);
    }
    canvas.screens[screens..].iter_mut().for_each(place);
}

/// A box turned to any heading: (x, z, half length, half width, heading). The air reaches its
/// foot less, so its sides darken towards it.
fn draw_turned_box(
    canvas: &mut Canvas,
    (x, z, half_length, half_width, heading): (f32, f32, f32, f32, f32),
    (base, top): (f32, f32),
    color: [f32; 3],
) {
    const FOOT: f32 = 0.72;
    let (forward_x, forward_z) = (heading.cos(), heading.sin());
    let (right_x, right_z) = (-forward_z, forward_x);
    let corner = |along: f32, across: f32| {
        (
            x + forward_x * along * half_length + right_x * across * half_width,
            z + forward_z * along * half_length + right_z * across * half_width,
        )
    };
    let corners = [
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
        corner(-1.0, -1.0),
    ];
    let foot = color.map(|channel| channel * FOOT);
    for i in 0..corners.len() {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        let (mid_x, mid_z) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let normal = unit_vector([mid_x - x, 0.0, mid_z - z]);
        canvas.solid_quad(
            [
                (a.0, base, a.1),
                (b.0, base, b.1),
                (b.0, top, b.1),
                (a.0, top, a.1),
            ],
            normal,
            (foot, color),
        );
    }
    let [a, b, c, d] = corners;
    let flat = |y: f32| [(a.0, y, a.1), (b.0, y, b.1), (c.0, y, c.1), (d.0, y, d.1)];
    canvas.solid_quad(flat(top), [0.0, 1.0, 0.0], (color, color));
    canvas.solid_quad(flat(base), [0.0, -1.0, 0.0], (foot, foot));
}

fn draw_selected_ring(canvas: &mut Canvas, game: &Game, view: &battlefield::View, unit: &Unit) {
    let updates = game.battle_time() * units::UPDATES_PER_SECOND;
    original::draw_halo(
        &mut canvas.vertices,
        view,
        unit,
        rings(unit, game.player),
        updates,
    );
}

/// What a selected thing's halo shows this side: its health, what a harvester carries or an APC has on
/// board, and its shield.
fn rings(unit: &Unit, viewer: usize) -> original::Rings {
    let carry = if unit.role == Role::Harvester {
        Some(unit.load / units::HARVESTER_LOAD)
    } else if unit.role.carries_infantry() {
        let aboard = unit.passengers.iter().flatten().count();
        Some(aboard as f32 / units::APC_ROOM as f32)
    } else {
        None
    };
    original::Rings {
        health: unit.health_share(viewer).clamp(0.0, 1.0),
        carry,
        spice: None,
        shield: unit.shield_share().map(|(left, _)| left),
    }
}

/// The selection's four edges as flickering lightning, where they lie on the ground.
fn draw_selection_box(canvas: &mut Canvas, game: &Game) {
    /// New bolts per second.
    const FLICKER: f32 = 24.0;
    let s = ui_scale(game.height);
    let frame = (game.screen_elapsed() * FLICKER) as u32;
    for (i, (a, b)) in game.selection_edges().into_iter().enumerate() {
        let seed = frame.wrapping_mul(31).wrapping_add(i as u32 * 1009);
        let bolt = units::lightning_points(a, b, seed, 26.0 * s, 9.0 * s);
        for layer in [(9.0, BOLT_GLOW), (4.0, BOLT_HALO), (1.6, BOLT_CORE)] {
            for pair in bolt.windows(2) {
                canvas.line(pair[0], pair[1], (layer.0 * s).max(1.0), layer.1);
            }
        }
        // Thin forks spitting off every few points.
        for (j, &start) in bolt.iter().enumerate().skip(2).step_by(4) {
            let side = if (frame + j as u32).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let length = dx.hypot(dy).max(1.0);
            let reach = 22.0 * s;
            let end = (
                start.0 + dx / length * reach * 0.6 - dy / length * reach * side,
                start.1 + dy / length * reach * 0.6 + dx / length * reach * side,
            );
            let fork =
                units::lightning_points(start, end, seed.wrapping_add(j as u32), 9.0 * s, 4.0 * s);
            for pair in fork.windows(2) {
                canvas.line(pair[0], pair[1], (1.2 * s).max(1.0), BOLT_HALO);
            }
        }
    }
}

fn draw_money(canvas: &mut Canvas, game: &Game) {
    let px = small_text_px(game.height);
    let text = format!("${}", game.player_money());
    let (right, cy) = hud::money_anchor(game.width, game.height);
    canvas.text_left(&text, right - font::text_width(&text) * px, cy, px, GOLD);
}

/// An arc from 7 o'clock to 12 o'clock around the minimap. The filled part shows the energy,
/// shading from red at its start towards green at the far end of the scale.
fn draw_energy_gauge(canvas: &mut Canvas, game: &Game) {
    const SEGMENTS: usize = 48;
    let (cx, cy, inner, outer) = hud::gauge(game.width, game.height);
    let span = hud::GAUGE_END_DEGREES - hud::GAUGE_START_DEGREES;
    let filled = game.power_to_spare();
    let shade = |t: f32| -> Color {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        [
            mix(ENERGY_LOW[0], ENERGY_HIGH[0]),
            mix(ENERGY_LOW[1], ENERGY_HIGH[1]),
            mix(ENERGY_LOW[2], ENERGY_HIGH[2]),
            1.0,
        ]
    };
    for i in 0..SEGMENTS {
        let (from, to) = (i as f32 / SEGMENTS as f32, (i + 1) as f32 / SEGMENTS as f32);
        let at = |t: f32, r: f32| hud::clock_point(cx, cy, r, hud::GAUGE_START_DEGREES + t * span);
        let (a, b) = (at(from, inner), at(to, inner));
        let (c, d) = (at(to, outer), at(from, outer));
        let lit = from < filled;
        let (color_from, color_to) = if lit {
            (shade(from), shade(to))
        } else {
            (GAUGE_EMPTY, GAUGE_EMPTY)
        };
        canvas.vertices.extend(
            [
                (a, color_from),
                (b, color_to),
                (c, color_to),
                (a, color_from),
                (c, color_to),
                (d, color_from),
            ]
            .map(|(point, color)| Vertex::new(point, color)),
        );
    }
    let (x, y) = hud::energy_label_center(game.width, game.height);
    canvas.text_centered(
        // What is to spare: below nothing while short of power.
        &{
            let (made, used) = game.player_power();
            (made - used).to_string()
        },
        x,
        y,
        small_text_px(game.height),
        TEXT,
    );
}

/// The fake buttons, the tabs with their symbols, and the active tab's grid.
fn draw_sidebar(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    // The disc's frame behind all of the sidebar's buttons, a little round them.
    let buttons = hud::all_buttons(game.width, game.height);
    let around = buttons.iter().fold(None, |around, b| {
        let (l, t, r, d) = around.unwrap_or((b.x, b.y, b.x + b.w, b.y + b.h));
        Some((l.min(b.x), t.min(b.y), r.max(b.x + b.w), d.max(b.y + b.h)))
    });
    if let Some((left, top, right, bottom)) = around {
        let margin = SIDEBAR_FRAME_MARGIN * s;
        let rect = (
            left - margin,
            top - margin,
            right - left + margin * 2.0,
            bottom - top + margin * 2.0,
        );
        original::draw_sidebar_frame(&mut canvas.vertices, rect);
    }
    for b in hud::command_buttons(game.width, game.height) {
        draw_button(canvas, game, b);
    }
    let letter = match game.build_tab {
        BuildTab::Infantry => 'I',
        BuildTab::Vehicles => 'V',
        BuildTab::Buildings => 'B',
        BuildTab::Upgrades => 'U',
        BuildTab::Starport => 'S',
    };
    for (i, cell) in hud::grid_cells(game.width, game.height)
        .into_iter()
        .enumerate()
    {
        draw_button(canvas, game, cell);
        let (cx, cy) = (cell.x + cell.w / 2.0, cell.y + cell.h / 2.0);
        if game.build_tab == BuildTab::Vehicles && game.superweapon_cell() == Some(i) {
            let weapon = game.superweapon();
            let armed = weapon.is_some();
            let ready = armed && game.recharge(0) == Some(0.0);
            // The disc's button of its palace's superweapon, grey while it charges and green
            // while it waits for where to strike.
            if let Some(layer) =
                weapon.and_then(|weapon| original::superweapon_icon(weapon, !ready))
            {
                let half = cell.w / 2.0 - border_px(game.height) * 2.0;
                let tint = if ready && game.aiming_strike {
                    READY_TINT
                } else {
                    [1.0; 4]
                };
                canvas.picture_tinted((cx, cy), half, layer, tint);
            }
            if let Some(left) = game.recharge(0).filter(|&left| armed && left > 0.0) {
                let seconds = (left.ceil() as i32).to_string();
                canvas.text_centered(&seconds, cx, cy, small_text_px(game.height), TEXT);
            }
            continue;
        }
        match game.build_entry(game.build_tab, i) {
            Some(Entry::Upgrade(role)) => {
                draw_upgrade_cell(canvas, game, cell, role);
                continue;
            }
            Some(entry @ (Entry::Order(_) | Entry::Purchase | Entry::CancelOrder)) => {
                draw_starport_cell(canvas, game, cell, entry);
                continue;
            }
            _ => {}
        }
        // Tip text gives the full name of what it makes.
        let made = game.build_make(game.build_tab, i);
        let makes = made.map(|(role, _)| role);
        let can_make = made.is_some_and(|(role, house)| {
            game.can_produce_of(role, house) && !game.is_held_up_by_site(role)
        });
        // The disc's picture of what it makes, of the house that makes it, grey while it
        // cannot be made, inside a ring of the button that still lights up; or else a symbol
        // and a short name.
        let icon = made.and_then(|(role, house)| original_icon(role, house, !can_make));
        let ready = made.is_some_and(|(role, house)| game.is_ready_to_place_of(role, house));
        if let Some(layer) = icon {
            let half = cell.w / 2.0 - border_px(game.height) * 2.0;
            // A building made and waiting to be put down shows green, as the original's does.
            let tint = if ready { READY_TINT } else { [1.0; 4] };
            canvas.picture_tinted((cx, cy), half, layer, tint);
        } else {
            let symbol = if can_make { GOLD } else { GOLD_DIM };
            draw_symbol(
                canvas,
                tab_symbol(game.build_tab),
                (cx, cy),
                cell.w * 0.5,
                symbol,
                None,
            );
            let label = makes.map_or(format!("{letter}{}", i + 1), |role| {
                short_name(role).to_string()
            });
            canvas.text_left(
                &label,
                cell.x + 6.0 * s,
                cell.y + 14.0 * s,
                chat_px(game),
                if can_make || makes.is_none() {
                    TEXT
                } else {
                    QUIET
                },
            );
        }
        if let Some(progress) = made.and_then(|(role, house)| game.making_progress_of(role, house))
        {
            for wedge in making_dim_wedges((cell.x, cell.y, cell.w, cell.h), progress) {
                canvas.triangle(wedge, MAKING_DIM);
            }
        }
        if ready {
            canvas.text_centered("Ready", cx, cell.y + cell.h - 12.0 * s, chat_px(game), GOLD);
        } else if let Some(role) = makes {
            // Its price, dimmed while there is not that much money.
            let house = made.map_or(game.faction_of(game.player), |(_, house)| house);
            let price = format!("${}", role.cost(house));
            let affordable = role.cost(house) <= game.player_money();
            let color = if can_make && affordable { TEXT } else { QUIET };
            let y = cell.y + cell.h - 12.0 * s;
            canvas.text_left(&price, cell.x + 6.0 * s, y, chat_px(game), color);
        }
        if let Some(count) = made.and_then(|(role, house)| game.queue_badge_of(role, house)) {
            let px = small_text_px(game.height);
            let (x, y) = (cell.x + cell.w - 12.0 * s, cell.y + cell.h - 12.0 * s);
            canvas.text_centered(&count.to_string(), x, y, px, GOLD);
        }
    }
    // The arrows to the menu's other pages, each while there is one, as GAME.EXE shows them.
    let (later, earlier) = game.build_pages_beside(game.build_tab);
    let [prev, next] = hud::page_arrows(game.width, game.height);
    for (arrow, shown) in [(prev, earlier), (next, later)] {
        if shown {
            draw_button(canvas, game, arrow);
        }
    }
    for tab in hud::build_tabs(game.width, game.height) {
        let Action::BuildTab(kind) = tab.action else {
            continue;
        };
        let selected = kind == game.build_tab;
        // A tab with nothing to make it greys out and does not light up.
        let enabled = game.tab_enabled(kind);
        let hovered = enabled && game.hovered() == Some(tab.action);
        let border = border_px(game.height);
        canvas.rect(
            tab.x,
            tab.y,
            tab.w,
            tab.h,
            if selected || hovered { GOLD } else { BORDER },
        );
        let fill = if selected {
            PANEL
        } else {
            button_fill(tab.action, game.hovered(), game.pressed)
        };
        canvas.rect(
            tab.x + border,
            tab.y + border,
            tab.w - border * 2.0,
            tab.h - border * 2.0,
            fill,
        );
        let color = if !enabled {
            QUIET
        } else if selected {
            GOLD
        } else {
            TEXT
        };
        let middle = (tab.x + tab.w / 2.0, tab.y + tab.h / 2.0);
        // Something ready and waiting in it lights its glow, as the original's sidebar does.
        if enabled && game.tab_has_ready(kind) {
            original::draw_tab_glow(&mut canvas.vertices, tab_symbol(kind), middle, tab.w);
        }
        // The shown tab's symbol turns round as its model's own run plays; the others stand
        // at its start.
        let turning = Some(game.tab_turned(kind));
        draw_symbol(
            canvas,
            tab_symbol(kind),
            middle,
            tab.w * 0.7,
            color,
            turning,
        );
    }
}

/// A name short enough for a build menu cell.
fn short_name(role: Role) -> &'static str {
    match role {
        Role::AtInfantry => "Inf",
        Role::Engineer => "Engin",
        Role::AtKindjal => "Kindjal",
        Role::AtRepairUnit => "Repair",
        Role::HkInkVine => "Inkvine",
        Role::HkMissile => "MslTank",
        Role::AtMongoose => "Mongse",
        Role::AtMinotaurus => "Minotr",
        Role::AdvCarryall => "AdvCarry",
        Role::Carryall => "Carry",
        Role::HkAdp => "AirDef",
        Role::AtAdp => "Drone",
        Role::AtOrni => "Ornith",
        Role::HkGunship => "Gunship",
        Role::Helipad => "Pad",
        Role::Refinery => "Refnry",
        Role::Harvester => "Harvest",
        Role::Palace(_) => "Palace",
        Role::TlFleshVat => "FleshVat",
        Role::IxResCentre => "Ix",
        Role::GuPalace => "Guild",
        Role::ImBarracks => "Sardkr",
        Role::FrCamp => "Fremen",
        Role::Wall => "Wall",
        Role::Windtrap => "Windtrap",
        Role::Starport => "Starport",
        Role::FrFremen => "Warrior",
        Role::ImSardaukar => "Sardaukr",
        Role::TlContaminator => "Contam",
        Role::IxInfiltrator => "Infiltr",
        Role::GuMaker => "Maker",
        Role::GuNiabTank => "NIAB",
        Role::AtRocketTurret => "R Turret",
        Role::HkGunTurret => "Gun Trt",
        Role::AtPillbox => "MG Post",
        Role::Outpost => "Outpost",
        Role::OrGasTurret => "Gas Trt",
        Role::OrPopUpTurret => "Pop-up",
        Role::HkFlamer => "Flame",
        Role::OrChemical => "Chem",
        Role::HkLightInf => "Light",
        Role::HkTrooper => "Trooper",
        Role::OrSaboteur => "Sabotr",
        Role::OrMortar => "Mortar",
        Role::AtTrike => "Bike",
        Role::HkBuzzsaw => "Buzzsaw",
        Role::HkFlame => "FlmTank",
        Role::HkDevastator => "Devastator",
        Role::OrLaserTank => "Laser",
        Role::OrKobra => "Kobra",
        Role::OrApc | Role::AtApc => "APC",
        Role::OrAdp => "AA Mine",
        Role::OrEits => "Eye",
        Role::HkAssault => "Assault",
        _ => role.name(),
    }
}

fn chat_px(game: &Game) -> f32 {
    hud::chat_text_px(game.height)
}

/// The part of a button still dimmed while its unit is made: all of it at first, then less as
/// a clear sector grows clockwise from twelve o'clock.
pub fn making_dim_wedges(
    (x, y, w, h): (f32, f32, f32, f32),
    progress: f32,
) -> Vec<[(f32, f32); 3]> {
    const WEDGES: usize = 48;
    let middle = (x + w / 2.0, y + h / 2.0);
    // The button's edge straight out from its middle, clockwise from straight up.
    let edge = |turn: f32| {
        let (sin, cos) = (turn * TAU).sin_cos();
        let reach = (w / 2.0 / sin.abs().max(0.0001)).min(h / 2.0 / cos.abs().max(0.0001));
        (middle.0 + sin * reach, middle.1 - cos * reach)
    };
    let start = progress.clamp(0.0, 1.0);
    if start >= 1.0 {
        return Vec::new();
    }
    let step = (1.0 - start) / WEDGES as f32;
    (0..WEDGES)
        .map(|i| {
            let from = start + step * i as f32;
            [middle, edge(from), edge(from + step)]
        })
        .collect()
}

/// Draws one of the original sidebar's symbols, this big.
fn draw_symbol(
    canvas: &mut Canvas,
    symbol: Symbol,
    at: (f32, f32),
    size: f32,
    c: Color,
    turning: Option<f32>,
) {
    // Glowing in its own pictures as the original's sidebar has it, dimmer when greyed out.
    let tint = if c == QUIET || c == GOLD_DIM {
        DIMMED_SYMBOL
    } else {
        1.0
    };
    original::draw_turning_symbol(&mut canvas.vertices, symbol, at, size, tint, turning);
}

/// The symbol of one of the sidebar's command buttons, as the original's has it.
fn command_symbol(action: Action) -> Option<Symbol> {
    match action {
        Action::HudSmall(hud::REPAIR_BUTTON) => Some(Symbol::Repair),
        Action::HudSmall(hud::SELL_BUTTON) => Some(Symbol::Sell),
        Action::HudSmall(hud::WAYPOINT_BUTTON) => Some(Symbol::Waypoint),
        Action::HudSmall(hud::RETREAT_BUTTON) => Some(Symbol::Retreat),
        Action::HudSmall(hud::GUARD_BUTTON) => Some(Symbol::Guard),
        Action::HudWide(hud::UPGRADE_BUTTON) => Some(Symbol::Upgrades),
        Action::HudWide(hud::STARPORT_BUTTON) => Some(Symbol::Starport),
        Action::BuildPage(false) => Some(Symbol::PrevPage),
        Action::BuildPage(true) => Some(Symbol::NextPage),
        _ => None,
    }
}

/// The original sidebar's symbol for each tab.
fn tab_symbol(tab: BuildTab) -> Symbol {
    match tab {
        BuildTab::Infantry => Symbol::Infantry,
        BuildTab::Vehicles => Symbol::Vehicles,
        BuildTab::Buildings => Symbol::Buildings,
        BuildTab::Upgrades => Symbol::Upgrades,
        BuildTab::Starport => Symbol::Starport,
    }
}

/// A cell of the Upgrades menu: the disc's picture of the building, or of the pad a refinery
/// gains, grey while it cannot be upgraded; what the upgrade costs; and how far along it is.
fn draw_upgrade_cell(canvas: &mut Canvas, game: &Game, cell: Button, role: Role) {
    let s = ui_scale(game.height);
    let (cx, cy) = (cell.x + cell.w / 2.0, cell.y + cell.h / 2.0);
    let can = game.can_upgrade(role);
    let cost = role.upgrade_cost().unwrap_or(0);
    if let Some(layer) = original_upgrade_icon(role, game.upgrade_house(role), !can) {
        let half = cell.w / 2.0 - border_px(game.height) * 2.0;
        canvas.picture((cx, cy), half, layer);
    }
    if let Some(progress) = game.upgrade_progress(role) {
        for wedge in making_dim_wedges((cell.x, cell.y, cell.w, cell.h), progress) {
            canvas.triangle(wedge, MAKING_DIM);
        }
    }
    let affordable = cost <= game.player_money();
    let color = if can && affordable { TEXT } else { QUIET };
    let y = cell.y + cell.h - 12.0 * s;
    canvas.text_left(
        &format!("${cost}"),
        cell.x + 6.0 * s,
        y,
        chat_px(game),
        color,
    );
}

/// A cell of the Starport menu: a kind on offer, with its picture, its price now and how many
/// of the merchants' stock are on the order; or the cell that pays for the order, with what
/// it comes to or the seconds until the frigate lands; or the one that empties it.
fn draw_starport_cell(canvas: &mut Canvas, game: &Game, cell: Button, entry: Entry) {
    let s = ui_scale(game.height);
    let (cx, cy) = (cell.x + cell.w / 2.0, cell.y + cell.h / 2.0);
    let market = game.market();
    let px = chat_px(game);
    let low = cell.y + cell.h - 12.0 * s;
    match entry {
        Entry::Order(role) => {
            let offer = market.offers.iter().find(|offer| offer.role == role);
            let (price, stock) = offer.map_or((0, 0), |offer| (offer.price, offer.stock));
            let can = stock > 0 && market.frigate.is_none();
            if let Some(layer) = original_icon(role, game.faction_of(game.player), !can) {
                let half = cell.w / 2.0 - border_px(game.height) * 2.0;
                canvas.picture((cx, cy), half, layer);
            }
            let affordable = price <= game.player_money();
            let color = if can && affordable { TEXT } else { QUIET };
            canvas.text_left(&format!("${price}"), cell.x + 6.0 * s, low, px, color);
            let count = format!("{}/{stock}", market.ordered(role));
            let x = cell.x + cell.w - 6.0 * s - font::text_width(&count) * px;
            canvas.text_left(&count, x, cell.y + 14.0 * s, px, GOLD);
        }
        Entry::Purchase => {
            let (label, below) = match &market.frigate {
                Some((_, left)) => ("Frigate", format!("{}s", left.ceil() as i32)),
                None => ("Purchase", format!("${}", market.total())),
            };
            let affordable = market.total() <= game.player_money() && !market.order.is_empty();
            let color = if affordable { GOLD } else { QUIET };
            canvas.text_centered(label, cx, cy - 8.0 * s, px, color);
            canvas.text_centered(&below, cx, cy + 12.0 * s, px, TEXT);
        }
        _ => canvas.text_centered("Cancel", cx, cy, px, TEXT),
    }
}

/// The console over the screen's upper half, see-through, in the system's monospace font, or
/// the disc's lettering where the system gives none: the line being typed at its bottom, and
/// above it what was typed and answered before, as many as fit.
fn draw_console(canvas: &mut Canvas, game: &Game) {
    let px = chat_px(game);
    canvas.rect(
        0.0,
        0.0,
        game.width,
        hud::console_bottom(game.height),
        CONSOLE_BACKING,
    );
    let typing = format!("> {}_", game.console.line);
    let said = game.console.lines.iter().rev().map(|(kind, text)| {
        let color = match kind {
            ConsoleLine::Said => TEXT,
            ConsoleLine::Help => CONSOLE_HELP_TEXT,
        };
        (color, text.as_str())
    });
    let lines = std::iter::once((TEXT, typing.as_str())).chain(said);
    for (up, (color, text)) in lines.enumerate() {
        let (x, cy) = hud::console_line(up, game.height);
        if cy < font::CAP_HEIGHT * px {
            break;
        }
        match console_font() {
            Some(font) => canvas.mono_letters(font, text, (x, cy), px, color),
            None => canvas.text_left(text, x, cy, px, color),
        }
    }
}

/// The last few messages, on small dark strips so they read over any terrain.
fn draw_chat(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let px = chat_px(game);
    // A script's timer stands first, above the messages.
    let timer = game.timer_text();
    let lines = timer
        .iter()
        .map(String::as_str)
        .chain(game.chat.iter().map(|line| line.text.as_str()));
    for (i, text) in lines.enumerate() {
        let (x, cy) = hud::chat_line(i, game.height);
        let (w, h) = (font::text_width(text) * px, font::CAP_HEIGHT * px);
        let pad = 4.0 * s;
        canvas.rect(
            x - pad,
            cy - h / 2.0 - pad,
            w + pad * 2.0,
            h + pad * 2.0,
            CHAT_BACKING,
        );
        canvas.text_left(text, x, cy, px, TEXT);
    }
    if let Some(text) = game.reinforcement_timer_text() {
        let (cx, cy) = hud::reinforcement_timer(game.width, game.height);
        canvas.text_centered(&text, cx, cy - font::CAP_HEIGHT * px / 2.0, px, TEXT);
    }
}

/// Everyone in this battle, in a window the battlefield shows through.
fn draw_diplomacy(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let px = small_text_px(game.height);
    let border = border_px(game.height);
    let (x, y, w, h) = stats_rect(game.width, game.height);
    canvas.rect(x, y, w, border, BORDER);
    canvas.rect(x, y + h - border, w, border, BORDER);
    canvas.rect(x, y + border, border, h - border * 2.0, BORDER);
    canvas.rect(x + w - border, y + border, border, h - border * 2.0, BORDER);
    canvas.rect(
        x + border,
        y + border,
        w - border * 2.0,
        h - border * 2.0,
        WINDOW,
    );

    canvas.text_centered("Diplomacy", x + w / 2.0, y + 40.0 * s, 5.0 * s, GOLD);
    let (swatch_x, name_x, money_x, planet_x, faction_x, ally_x) = (
        x + 30.0 * s,
        x + 90.0 * s,
        x + 390.0 * s,
        x + 520.0 * s,
        x + 570.0 * s,
        x + 800.0 * s,
    );
    let header_y = y + 88.0 * s;
    canvas.text_left("Player", name_x, header_y, px, QUIET);
    canvas.text_left("Money", money_x, header_y, px, QUIET);
    canvas.text_left("Faction", faction_x, header_y, px, QUIET);
    canvas.text_left("Allies", ally_x - 22.0 * s, header_y, px, QUIET);

    for (i, (row, defeated)) in game.diplomacy_rows().into_iter().enumerate() {
        let cy = y + (STATS_ROW_TOP + (i as f32 + 0.5) * STATS_ROW_STEP) * s;
        canvas.rect(
            swatch_x,
            cy - 18.0 * s,
            36.0 * s,
            36.0 * s,
            team_color(row.color),
        );
        let (name_color, money_color) = if defeated {
            (QUIET, QUIET)
        } else {
            (TEXT, GOLD)
        };
        canvas.text_left(&row.name, name_x, cy, px, name_color);
        canvas.text_left(&format!("${}", row.money), money_x, cy, px, money_color);
        match row.faction {
            _ if defeated => canvas.text_left("Defeated", faction_x, cy, px, DEFEAT_RED),
            Some(faction) => {
                draw_faction(canvas, game, faction, (planet_x, cy, 26.0 * s), BORDER);
                canvas.text_left(faction.label(), faction_x, cy, px, TEXT);
            }
            None => canvas.text_left("None", faction_x, cy, px, QUIET),
        }
        for (slot, ally) in row.allies.iter().enumerate() {
            let ally_cx = ally_x + slot as f32 * 70.0 * s;
            canvas.bordered_circle((ally_cx, cy), 26.0 * s, border, BORDER, BUTTON);
            draw_ally(canvas, *ally, ally_cx, cy, 17.0 * s, (px - 1.0).max(1.0));
        }
    }
}

/// Each side's colour, as the disc's ArtIni.txt gives `Recolor` for each `Side`, the colour
/// GAME.EXE multiplies its models' house parts by (0x4b7495, 0x4fb541).
fn team_color(color: TeamColor) -> Color {
    let [r, g, b] = match color {
        TeamColor::Blue => [0, 133, 226],
        TeamColor::Red => [175, 36, 22],
        TeamColor::Cyan => [146, 253, 202],
        TeamColor::Orange => [255, 121, 25],
        TeamColor::Green => [64, 255, 0],
        TeamColor::Violet => [127, 72, 189],
        TeamColor::Yellow => [255, 240, 106],
        TeamColor::LightPink => [255, 163, 224],
    };
    let [r, g, b] = [r, g, b].map(|c: u8| f32::from(c) / 255.0);
    [r, g, b, 1.0]
}

/// Text color that stays readable on top of `color`.
fn text_on(color: TeamColor) -> Color {
    match color {
        TeamColor::Blue | TeamColor::Red | TeamColor::Violet => TEXT,
        TeamColor::Cyan
        | TeamColor::Orange
        | TeamColor::Green
        | TeamColor::Yellow
        | TeamColor::LightPink => INK,
    }
}

fn draw_opponents(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let px = small_text_px(game.height);
    let border = border_px(game.height);
    let setup = &game.skirmish;
    let count = setup.ai_players as usize;
    let hovered = game.hovered();

    let (first_x, first_y, row_w, _) = opponent_row(0, game.width, game.height);
    canvas.text_centered(
        "Opponents",
        first_x + row_w / 2.0,
        first_y - 24.0 * s,
        px,
        TEXT,
    );

    for slot in count..OPPONENT_SLOTS {
        let (x, y, w, h) = opponent_row(slot, game.width, game.height);
        canvas.bordered_rect((x, y, w, h), border, BUTTON, CLEAR_RGBA);
        canvas.text_centered("Empty", x + w / 2.0, y + h / 2.0, px, QUIET);
    }

    for b in opponent_widgets(count, game.width, game.height) {
        let lit = hovered == Some(b.action);
        let edge = if lit { GOLD } else { BORDER };
        let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        match b.action {
            Action::CycleOpponentKind(slot) => {
                let opponent = setup.opponents[slot];
                canvas.rect(b.x, b.y, b.w, b.h, edge);
                let fill = team_color(opponent.color);
                canvas.rect(
                    b.x + border,
                    b.y + border,
                    b.w - border * 2.0,
                    b.h - border * 2.0,
                    fill,
                );
                // A person's side has their name, and a tick once they are content.
                let ink = text_on(opponent.color);
                match game.member_in_slot(slot) {
                    Some(member) => {
                        let widest = (b.w - border * 4.0) / font::text_width(&member.name).max(1.0);
                        canvas.text_centered(&member.name, cx, cy, px.min(widest), ink);
                        if member.accepted {
                            canvas.circle(b.x + 10.0 * s, b.y + 10.0 * s, 6.0 * s, GOLD);
                        }
                    }
                    None => canvas.text_centered(opponent.kind.label(), cx, cy, px, ink),
                }
            }
            Action::CycleOpponentFaction(slot) => {
                draw_faction(
                    canvas,
                    game,
                    setup.opponents[slot].faction,
                    button_circle(b),
                    edge,
                );
            }
            Action::CycleOpponentAlly(slot, ally) => {
                canvas.bordered_circle((cx, cy), b.w / 2.0, border, edge, BUTTON);
                let label_px = (px - 1.0).max(1.0);
                draw_ally(
                    canvas,
                    setup.opponents[slot].allies[ally],
                    cx,
                    cy,
                    b.w * 0.32,
                    label_px,
                );
            }
            _ => {}
        }
    }
}

/// A bordered rectangle that lights up under the cursor.
fn draw_field(canvas: &mut Canvas, game: &Game, b: Button) {
    let border = border_px(game.height);
    let lit = game.hovered() == Some(b.action);
    canvas.bordered_rect(
        (b.x, b.y, b.w, b.h),
        border,
        if lit { GOLD } else { BORDER },
        BUTTON,
    );
}

fn draw_skirmish_setup(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let px = small_text_px(game.height);
    let border = border_px(game.height);
    let setup = &game.skirmish;

    canvas.text_centered("Game Setup", game.width / 2.0, 80.0 * s, 6.0 * s, GOLD);
    if let Some(session) = &game.session {
        // Who is in it can tell by it that they are all in the same.
        let code = format!("Game {}", session.code());
        canvas.text_centered(&code, game.width / 2.0, 1040.0 * s, px, QUIET);
    }
    if game.sets_up_campaign() {
        draw_ally_in_campaign(canvas, game);
    } else {
        draw_minimap(canvas, game);
        draw_opponents(canvas, game);
    }

    let widgets = setup_widgets(game.width, game.height);
    for b in widgets.into_iter().filter(|b| game.setup_shows(b.action)) {
        let lit = game.hovered() == Some(b.action);
        let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        let edge = if lit { GOLD } else { BORDER };
        match b.action {
            Action::NameField => {
                canvas.text_left(b.label, b.x, b.y - 24.0 * s, px, TEXT);
                draw_field(canvas, game, b);
                let text_x = b.x + 16.0 * s;
                canvas.text_left(&setup.commander, text_x, cy, px, TEXT);
                let blink_on = game.screen_elapsed().fract() < 0.5;
                if game.name_focused && blink_on {
                    let caret_x = text_x + drawn_width(&setup.commander, px);
                    canvas.rect(caret_x, cy - 4.0 * px, px, 8.0 * px, GOLD);
                }
            }
            Action::MapDropdown => {
                draw_field(canvas, game, b);
                if let Some(map) = crate::maps::list().get(setup.map) {
                    canvas.text_left(&map.name, b.x + 16.0 * s, cy, px, TEXT);
                    // Beside the name, before the arrow, where the name leaves room.
                    let note = players_note(map.players);
                    let x = b.x + b.w - 48.0 * s - crate::font::text_width(&note) * px;
                    let name_ends = b.x + 16.0 * s + crate::font::text_width(&map.name) * px;
                    if x >= name_ends + 16.0 * s {
                        canvas.text_left(&note, x, cy, px, TEXT);
                    }
                }
                let (ax, half) = (b.x + b.w - 28.0 * s, 10.0 * s);
                let tip = if game.dropdown_open {
                    cy - half * 0.6
                } else {
                    cy + half * 0.6
                };
                let base = if game.dropdown_open {
                    cy + half * 0.6
                } else {
                    cy - half * 0.6
                };
                canvas.triangle([(ax - half, base), (ax + half, base), (ax, tip)], TEXT);
            }
            Action::SetDifficulty(difficulty) => {
                let r = 12.0 * s;
                let dot_x = b.x + r;
                canvas.bordered_circle((dot_x, cy), r, border, edge, BUTTON);
                if setup.difficulty == difficulty {
                    canvas.circle(dot_x, cy, r * 0.55, GOLD);
                }
                canvas.text_left(b.label, dot_x + r + 6.0 * s, cy, px, TEXT);
            }
            Action::ColorBar if game.color_open => {
                for slot in color_slots(&setup.available_colors(), game.width, game.height) {
                    let Action::PickColor(color) = slot.action else {
                        continue;
                    };
                    let lit = game.hovered() == Some(slot.action);
                    let current = color == setup.color;
                    canvas.bordered_rect(
                        (slot.x, slot.y, slot.w, slot.h),
                        border,
                        if lit || current { GOLD } else { INK },
                        team_color(color),
                    );
                }
            }
            Action::ColorBar => {
                canvas.rect(b.x, b.y, b.w, b.h, edge);
                let fill = team_color(setup.color);
                canvas.rect(
                    b.x + border,
                    b.y + border,
                    b.w - border * 2.0,
                    b.h - border * 2.0,
                    fill,
                );
            }
            // The host of a game starts it once all accept; a guest only accepts it.
            Action::StartBattle => {
                let label = match &game.session {
                    Some(session) if session.is_host() && !session.room.is_ready() => "Waiting",
                    Some(session) if !session.is_host() => {
                        let me = session.room.members.get(session.me);
                        match me.is_some_and(|me| me.accepted) {
                            true => "Accepted",
                            false => "Accept",
                        }
                    }
                    _ => b.label,
                };
                draw_button(canvas, game, game::Button { label, ..b });
            }
            Action::CycleFaction => {
                canvas.text_centered(setup.faction.label(), cx, b.y - 24.0 * s, px, TEXT);
                draw_faction(canvas, game, setup.faction, button_circle(b), edge);
                canvas.text_centered("Click to change", cx, b.y + b.h + 32.0 * s, px, QUIET);
            }
            Action::CycleAlly(slot) => {
                canvas.text_centered(b.label, cx, b.y - 24.0 * s, px, TEXT);
                canvas.bordered_circle((cx, cy), b.w / 2.0, border, edge, BUTTON);
                draw_ally(canvas, setup.allies[slot], cx, cy, b.w * 0.32, px);
            }
            _ => {}
        }
    }

    draw_sliders(canvas, game);
    draw_checkboxes(canvas, game, game.checkboxes());
}

/// Who plays the campaign along with the host, once somebody has come, and whether they are
/// content.
fn draw_ally_in_campaign(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let px = small_text_px(game.height);
    let (x, y, w, h) = opponent_row(0, game.width, game.height);
    let middle = x + w / 2.0;
    canvas.text_centered("Co-op Campaign", middle, y - 24.0 * s, px, TEXT);
    canvas.bordered_rect((x, y, w, h), border_px(game.height), BORDER, BUTTON);
    let (text, color) = match game.member_in_slot(0) {
        Some(ally) if ally.accepted => (format!("{} is ready", ally.name), GOLD),
        Some(ally) => (ally.name.clone(), TEXT),
        None => ("Waiting for an ally".to_string(), QUIET),
    };
    canvas.text_centered(&text, middle, y + h / 2.0, px, color);
}

/// A mini-house's logo from the disc, `r` across from its middle, or "None".
fn draw_ally(canvas: &mut Canvas, ally: Ally, cx: f32, cy: f32, r: f32, px: f32) {
    match ally_logo(ally) {
        Some(name) => {
            if let Some(layer) = original::logo(name) {
                canvas.picture((cx, cy), r * ALLY_LOGO_SHARE, layer);
            }
        }
        None => canvas.text_centered("None", cx, cy, px, QUIET),
    }
}

/// The selected map's real terrain as a diamond, with its four corners named.
fn draw_minimap(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let px = small_text_px(game.height);
    let (x, y, size) = minimap_rect(game.width, game.height);
    draw_map_diamond(canvas, game, game.skirmish.map, None, (x, y, size));

    let (mid_x, mid_y) = (x + size / 2.0, y + size / 2.0);
    let inset = 16.0 * s;
    canvas.text_centered("N", mid_x + inset * 1.5, y + inset, px, TEXT);
    canvas.text_centered("S", mid_x + inset * 1.5, y + size - inset, px, TEXT);
    canvas.text_centered("E", x + size - inset, mid_y - inset * 1.5, px, TEXT);
    canvas.text_centered("W", x + inset, mid_y - inset * 1.5, px, TEXT);
}

/// The battlefield's minimap: terrain, a radar sweep, then the outline of the view.
fn draw_battle_minimap(canvas: &mut Canvas, game: &Game) {
    let rect = hud::minimap_rect(game.width, game.height);
    draw_map_diamond(canvas, game, game.battle_map, game.fog.as_ref(), rect);
    for stain in game
        .combat
        .stains
        .iter()
        .filter(|z| game.sight_at(z.at.0, z.at.2) == Sight::Visible)
    {
        let (x, y) = battlefield::world_to_minimap(rect, game.map_extent(), stain.at.0, stain.at.2);
        let half = DEATH_HAND_SPLAT_SIZE * battlefield::CELL_SIDE / 2.0;
        let radius = half / battlefield::minimap_span(game.map_extent()) * rect.2;
        canvas.circle(x, y, radius, with_alpha(POISON_FILL, 0.45 * stain.shown()));
    }
    let dot = (3.0 * ui_scale(game.height)).round().max(2.0);
    let enemies_on_radar = game.has_outpost();
    // A carryall bringing a harvester shows once it is over the map.
    let terrain = battlefield::terrain(game.battle_map);
    for unit in game.units.iter().filter(|u| {
        // A worm's body is no unit of anyone's to mark.
        u.role != Role::SurfaceWorm
            && game.shows(u)
            && terrain.on_map(u.x, u.z)
            && (enemies_on_radar || !game.is_enemy_of_player(u))
    }) {
        let (x, y) = battlefield::world_to_minimap(rect, game.map_extent(), unit.x, unit.z);
        let color = if unit.selected {
            VIEW_OUTLINE
        } else {
            team_color(unit.color)
        };
        let size = if unit.kind.is_building() {
            dot * 2.0
        } else {
            dot
        };
        canvas.rect(x - size / 2.0, y - size / 2.0, size, size, color);
    }
    if let Some(((x, z), through)) = game.radar_alert() {
        draw_radar_alert(canvas, rect, game, (x, z), through);
    }
    draw_radar_sweep(canvas, rect, game.battle_time());

    let view = battlefield::View::new(game.camera, game.width, game.height);
    outline_on_radar(canvas, game, rect, &view, VIEW_OUTLINE);
    if let Some(pip) = &game.pip {
        let (_, _, w, h) = hud::pip_rect(game.width, game.height);
        let view = battlefield::View::new(pip.camera, w, h);
        outline_on_radar(canvas, game, rect, &view, PIP_OUTLINE);
    }
}

/// The ground a camera sees, outlined on the radar.
fn outline_on_radar(
    canvas: &mut Canvas,
    game: &Game,
    rect: (f32, f32, f32),
    view: &battlefield::View,
    color: Color,
) {
    let Some(corners) = view.ground_corners() else {
        return;
    };
    let on_map = corners.map(|(x, z)| battlefield::world_to_minimap(rect, game.map_extent(), x, z));
    let thickness = (2.0 * ui_scale(game.height)).max(1.0);
    for i in 0..on_map.len() {
        let (a, b) = (on_map[i], on_map[(i + 1) % on_map.len()]);
        if let Some((a, b)) = battlefield::clip_to_square(a, b, rect) {
            canvas.line(a, b, thickness, color);
        }
    }
}

/// A script's alert on the radar: a square closing in on its place, blinking.
fn draw_radar_alert(
    canvas: &mut Canvas,
    rect: (f32, f32, f32),
    game: &Game,
    (x, z): (f32, f32),
    through: f32,
) {
    const BLINKS: f32 = 6.0;
    if (through * BLINKS).fract() > 0.5 {
        return;
    }
    let (cx, cy) = battlefield::world_to_minimap(rect, game.map_extent(), x, z);
    let half = rect.2 * (0.12 - 0.09 * through);
    let thickness = (2.0 * ui_scale(game.height)).max(1.0);
    let corners = [
        (cx - half, cy - half),
        (cx + half, cy - half),
        (cx + half, cy + half),
        (cx - half, cy + half),
    ];
    for i in 0..corners.len() {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        if let Some((a, b)) = battlefield::clip_to_square(a, b, rect) {
            canvas.line(a, b, thickness, RADAR_ALERT_COLOR);
        }
    }
}

/// A line turning around the minimap's center, fading out over the area it just crossed.
fn draw_radar_sweep(canvas: &mut Canvas, (x, y, size): (f32, f32, f32), seconds: f32) {
    const SECONDS_PER_TURN: f32 = 4.0;
    const TRAIL: f32 = 1.2;
    const WEDGES: usize = 40;
    const STRONGEST_ALPHA: f32 = 0.45;
    const SWEEP: [f32; 3] = [0.35, 1.0, 0.45];

    let half = size / 2.0;
    let center = (x + half, y + half);
    let leading = seconds / SECONDS_PER_TURN * TAU;
    // Reaches the square's edge in every direction, so the sweep fills the whole minimap.
    let on_edge = |angle: f32| {
        let (sin, cos) = angle.sin_cos();
        let reach = half / sin.abs().max(cos.abs());
        (center.0 + cos * reach, center.1 + sin * reach)
    };
    let vertex = |point: (f32, f32), a: f32| Vertex::new(point, with_alpha(SWEEP, a));
    for wedge in 0..WEDGES {
        let (near, far) = (
            wedge as f32 / WEDGES as f32,
            (wedge + 1) as f32 / WEDGES as f32,
        );
        let (a_near, a_far) = (
            STRONGEST_ALPHA * (1.0 - near),
            STRONGEST_ALPHA * (1.0 - far),
        );
        canvas.vertices.extend([
            vertex(center, a_near),
            vertex(on_edge(leading - near * TRAIL), a_near),
            vertex(on_edge(leading - far * TRAIL), a_far),
        ]);
    }
    canvas.line(
        center,
        on_edge(leading),
        (size / 150.0).max(1.0),
        with_alpha(SWEEP, 0.9),
    );
}

fn draw_map_diamond(
    canvas: &mut Canvas,
    game: &Game,
    map: usize,
    fog: Option<&Fog>,
    (x, y, size): (f32, f32, f32),
) {
    /// The most blocks of cells the minimap shows along a side of the map.
    const MOST_BLOCKS: usize = 96;
    let border = border_px(game.height);
    canvas.rect(
        x - border,
        y - border,
        size + border * 2.0,
        size + border * 2.0,
        BORDER,
    );
    canvas.rect(x, y, size, size, CLEAR_RGBA);

    let terrain = battlefield::terrain(map);
    let (width, height) = terrain.cells();
    let extent = terrain.extent();
    let step = width.max(height).div_ceil(MOST_BLOCKS);
    let to_screen = |u: usize, v: usize| {
        let (wx, wz) = battlefield::grid_to_world(u.min(width) as f32, v.min(height) as f32);
        battlefield::world_to_minimap((x, y, size), extent, wx, wz)
    };
    for v in (0..height).step_by(step) {
        for u in (0..width).step_by(step) {
            let (mid_u, mid_v) = (
                (u + step / 2).min(width - 1),
                (v + step / 2).min(height - 1),
            );
            let shade = fog.map_or(1.0, |fog| fog.at_grid(mid_u, mid_v).shade());
            let base = terrain.radar_at(mid_u, mid_v);
            let color = with_alpha(base.map(|channel| channel * shade), 1.0);
            let (a, b) = (to_screen(u, v), to_screen(u + step, v));
            let (c, d) = (to_screen(u + step, v + step), to_screen(u, v + step));
            canvas.triangle([a, b, c], color);
            canvas.triangle([a, c, d], color);
        }
    }
}

fn draw_sliders(canvas: &mut Canvas, game: &Game) {
    let s = ui_scale(game.height);
    let px = small_text_px(game.height);
    let hovered_slider = if game.pressed.is_none() {
        game.hovered_slider()
    } else {
        None
    };
    for slider in game.sliders() {
        let value = game.slider_value(slider.id);
        let active = game.dragging == Some(slider.id)
            || (game.dragging.is_none() && hovered_slider == Some(slider.id));
        let track_h = (8.0 * s).round().max(2.0);
        let track_y = slider.cy - track_h / 2.0;
        let handle_x = slider.x_of(value);
        let handle_w = 20.0 * s;

        canvas.text_left(slider.label, slider.label_x, slider.label_cy, px, TEXT);
        canvas.rect(slider.track_x, track_y, slider.track_w, track_h, BORDER);
        canvas.rect(
            slider.track_x,
            track_y,
            handle_x - slider.track_x,
            track_h,
            GOLD_DIM,
        );
        canvas.rect(
            handle_x - handle_w / 2.0,
            slider.cy - slider.handle_h / 2.0,
            handle_w,
            slider.handle_h,
            if active { GOLD } else { TEXT },
        );

        if slider.stops.is_empty() {
            let text = value.to_string();
            let text_x = slider.value_right - crate::font::text_width(&text) * px;
            canvas.text_left(&text, text_x, slider.label_cy, px, TEXT);
        } else {
            for (i, stop) in slider.stops.iter().enumerate() {
                let color = if i as i32 == value { GOLD } else { QUIET };
                let stop_x = slider.x_of(slider.min + i as i32);
                canvas.text_centered(stop, stop_x, slider.cy + 44.0 * s, px, color);
            }
        }
    }
}

fn draw_checkboxes(canvas: &mut Canvas, game: &Game, rows: Vec<Button>) {
    let px = small_text_px(game.height);
    let border = border_px(game.height);
    let hovered = game.hovered();
    let size = checkbox_size(game.height);
    for row in rows {
        let Action::Toggle(toggle) = row.action else {
            continue;
        };
        let cy = row.y + row.h / 2.0;
        canvas.text_left(row.label, row.x, cy, px, TEXT);
        let box_x = row.x + row.w - size;
        let box_y = cy - size / 2.0;
        canvas.bordered_rect(
            (box_x, box_y, size, size),
            border,
            if hovered == Some(row.action) {
                GOLD
            } else {
                BORDER
            },
            BUTTON,
        );
        if game.toggle_value(toggle) {
            let inset = size * 0.25;
            canvas.rect(
                box_x + inset,
                box_y + inset,
                size - inset * 2.0,
                size - inset * 2.0,
                GOLD,
            );
        }
    }
}

fn button_fill(action: Action, hovered: Option<Action>, pressed: Option<Action>) -> Color {
    match (hovered == Some(action), pressed == Some(action)) {
        (true, true) => BUTTON_PRESSED,
        (true, false) => BUTTON_HOVER,
        _ => BUTTON,
    }
}

#[cfg(test)]
mod thread_tests {
    use super::*;

    #[test]
    fn what_is_drawn_on_threads_comes_out_in_the_order_given() {
        let things: Vec<f32> = (0..500).map(|i| i as f32).collect();
        let mut canvas = Canvas::default();
        draw_on_threads(&mut canvas, &things, |canvas, &thing| {
            canvas.vertices.push(Vertex::new((thing, 0.0), [1.0; 4]));
        });
        let drawn: Vec<f32> = canvas.vertices.iter().map(|v| v.x).collect();
        assert_eq!(drawn, things);
    }

    #[test]
    fn the_glows_drawn_on_threads_are_kept_as_well_as_what_is_solid() {
        let things: Vec<f32> = (0..500).map(|i| i as f32).collect();
        let mut canvas = Canvas::default();
        draw_on_threads(&mut canvas, &things, |canvas, &thing| {
            let corner = WorldVertex::solid((thing, 0.0, 0.0), [0.0, 1.0, 0.0], [1.0; 3]);
            canvas.objects.push(corner);
            canvas.decals.push(corner);
        });
        let drawn: Vec<f32> = canvas.decals.iter().map(|v| v.x).collect();
        assert_eq!(
            drawn, things,
            "a searchlight's beam and a windtrap's wind among them"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badly_damaged_building_burns_only_with_its_models_own_fire() {
        let mut factory = Unit::for_test(0.0, 0.0, UnitKind::Building);
        factory.role = Role::Factory;
        let mut tank = Unit::for_test(0.0, 0.0, UnitKind::Vehicle);
        for unit in [&mut factory, &mut tank] {
            unit.health = unit.max_health() * 0.1;
        }
        assert!(!burns_with_flames(&factory));
        assert!(burns_with_flames(&tank));
        // Its badly damaged model, `_h2`, gives off its own `!fire`.
        let disc = std::path::Path::new("/Volumes/EMPEROR1");
        let Some(index) =
            crate::archive::from_cabinet(&disc.join("INSTALL/Game1.cab"), "\\data\\3DDATA0001.RFH")
        else {
            return;
        };
        let data = disc.join("INSTALL/DATA/3DDATA0001.RFD");
        let archive = crate::archive::Archive::open(&index, &data).unwrap();
        let model = crate::xbf::parse(&archive.read("Buildings\\at_Factory_h2.xbf").unwrap());
        let systems = model.unwrap().particle_systems;
        assert!(systems.iter().any(|system| system.picture == "!fire"));
    }

    #[test]
    fn each_sides_colour_is_the_recolor_the_discs_artini_gives_it() {
        let disc = std::path::Path::new("/Volumes/EMPEROR1");
        let cabinet = disc.join("INSTALL/Game1.cab");
        let Ok(cabinet) = std::fs::read(cabinet) else {
            return;
        };
        let index = crate::archive::in_cabinet(&cabinet, "\\data\\MODEL0001.RFH").unwrap();
        let data = crate::archive::in_cabinet(&cabinet, "\\data\\MODEL0001.RFD").unwrap();
        let text = crate::archive::read_in(&index, &data, "ArtIni.txt").unwrap();
        let text = String::from_utf8_lossy(&text);
        // `Recolor (r, g, b);` after each `Side (n);`, the first eight being the sides'.
        let recolors: Vec<[f32; 4]> = text
            .lines()
            .filter_map(|line| line.trim().strip_prefix("Recolor"))
            .map(|rest| {
                let inside = rest.trim().trim_start_matches('(');
                let inside = inside.split(')').next().unwrap();
                let rgb: Vec<f32> = inside
                    .split(',')
                    .map(|n| n.trim().parse::<f32>().unwrap() / 255.0)
                    .collect();
                [rgb[0], rgb[1], rgb[2], 1.0]
            })
            .collect();
        let ours: Vec<Color> = crate::game::TEAM_COLORS
            .iter()
            .map(|&c| team_color(c))
            .collect();
        assert_eq!(ours, recolors[..ours.len()]);
    }

    #[test]
    fn a_range_wall_is_painted_down_its_picture_from_a_64th_to_a_256th_of_its_height() {
        // A picture 32 texels tall, its alpha the texel's row.
        let colors: Vec<[f32; 4]> = (0..32).map(|row| [1.0, 1.0, 1.0, row as f32]).collect();
        // On flat ground: 52 tall, its foot 52/256 of the way down.
        let bands = range_wall_bands(132.0, 80.0, &colors);
        let (top, first) = bands[0];
        let (foot, last) = *bands.last().unwrap();
        assert_eq!((top, foot), (132.0, 80.0));
        assert!(first[3].abs() < 1e-4, "the top row's middle: {first:?}");
        let v = 52.0 / 256.0;
        assert!((last[3] - (v * 32.0 - 0.5)).abs() < 1e-3, "{last:?}");
        // A band at each texel's middle between, evenly down from the top to the foot.
        assert_eq!(bands.len(), 2 + 5);
        for &(height, color) in &bands[1..bands.len() - 1] {
            let v = 1.0 / 64.0 + (132.0 - height) / 52.0 * (52.0 / 256.0 - 1.0 / 64.0);
            assert!(
                (color[3] - (v * 32.0 - 0.5)).abs() < 1e-3,
                "{height} {color:?}"
            );
        }
        // A tall one is painted no further than 63/64 of the way down at its foot.
        let tall = range_wall_bands(1000.0, 0.0, &colors);
        assert!((tall.last().unwrap().1[3] - 31.0).abs() < 1e-3);
        assert_eq!(tall.last().unwrap().0, 0.0);
    }

    #[test]
    fn each_menu_screen_has_its_own_scene_a_briefing_its_houses() {
        use original::MenuScene;
        let mut game = Game::new(1280.0, 720.0);
        let scene = |game: &mut Game, screen| {
            game.screen = screen;
            menu_scene(game)
        };
        assert_eq!(scene(&mut game, Screen::Options), Some(MenuScene::Options));
        assert_eq!(
            scene(&mut game, Screen::FactionSelect),
            Some(MenuScene::Houses)
        );
        assert_eq!(
            scene(&mut game, Screen::SaveGame),
            Some(MenuScene::LoadSave)
        );
        assert_eq!(scene(&mut game, Screen::LoadGame), Some(MenuScene::Load));
        assert_eq!(
            scene(&mut game, Screen::BattleStats),
            Some(MenuScene::Score)
        );
        assert_eq!(scene(&mut game, Screen::Briefing), None, "no campaign");
        game.campaign = Some(campaign::Campaign::new(Faction::Ordos, 1));
        let briefing = scene(&mut game, Screen::Briefing);
        assert_eq!(briefing, Some(MenuScene::Briefing(Faction::Ordos)));
        assert_eq!(scene(&mut game, Screen::InGame), None);
    }

    #[test]
    fn the_console_is_drawn_in_the_system_font_once_its_pictures_are_given() {
        let (width, height) = CONSOLE_LETTER_CELL;
        let font = MonoLetters {
            coverage: vec![255; width * height * crate::platform::MONO_CHARACTERS],
            cell: CONSOLE_LETTER_CELL,
            line: 40,
            capital: 30,
            left: 3.0,
            advance: 26.0,
        };
        set_console_font(&font);
        let mut game = Game::new(1280.0, 720.0);
        game.handle(crate::platform::Event::KeyDown(crate::platform::Key::Char(
            '~',
        )));
        let side = PICTURE_SIDE * PICTURE_SIDE * 4;
        let given = pictures(game.battle_map).len() / side;
        let from = given - CONSOLE_FONT.get().unwrap().1.len() / side;
        let lettered = build_frame(&game)
            .over
            .iter()
            .filter(|v| (from as f32..given as f32).contains(&v.layer))
            .count();
        // The `> _` of the empty line, six corners a letter.
        assert_eq!(lettered, 3 * 6);
    }

    #[test]
    fn every_house_and_mini_house_has_a_logo_the_disc_has() {
        for faction in [Faction::Atreides, Faction::Harkonnen, Faction::Ordos] {
            assert!(original::LOGOS.contains(&faction_logo(faction)));
        }
        let allies = [
            Ally::Tleilaxu,
            Ally::Ix,
            Ally::Guild,
            Ally::Fremen,
            Ally::Sardaukar,
        ];
        for ally in allies {
            assert!(original::LOGOS.contains(&ally_logo(ally).unwrap()));
        }
        assert_eq!(ally_logo(Ally::None), None);
    }

    #[test]
    fn a_picture_is_a_square_showing_all_of_it() {
        let mut canvas = Canvas::default();
        canvas.picture((100.0, 50.0), 10.0, 3);
        assert_eq!(canvas.vertices.len(), 6);
        assert!(canvas.vertices.iter().all(|v| v.layer == 3.0));
        let corner = |(x, y)| canvas.vertices.iter().find(|v| (v.x, v.y) == (x, y));
        assert_eq!(corner((90.0, 40.0)).map(|v| (v.u, v.v)), Some((0.0, 0.0)));
        assert_eq!(corner((110.0, 60.0)).map(|v| (v.u, v.v)), Some((1.0, 1.0)));
    }

    #[test]
    fn a_replica_is_shown_unshaded_and_all_of_it_shrinks_as_it_fades() {
        let corner =
            |level| WorldVertex::shiny((40.0, 20.0, 0.0), [0.0, 1.0, 0.0], [1.0; 3], level);
        let mut canvas = Canvas::default();
        canvas.objects.extend([corner(0.3), corner(0.3)]);
        canvas.decals.extend([corner(2.0), corner(-1.0)]);
        canvas.screens.push(corner(2.0));
        let mut tank = Unit::for_test(0.0, 0.0, units::UnitKind::Vehicle);
        tank.replica = Some(units::Replica {
            projector: 7,
            looks: tank.color,
            phase: units::Projection::Fading(units::REPLICA_FADES_SECONDS),
            left: 100.0,
            fresh: false,
        });
        show_as_replica(&mut canvas, [1, 0, 0], &tank);
        assert_eq!(
            canvas.objects[0],
            corner(0.3),
            "what was drawn before stays"
        );
        assert_eq!(canvas.objects[1].level, original::UNSHADED);
        assert_eq!(canvas.decals[0].level, original::SEEN_THROUGH);
        assert_eq!(canvas.decals[1].level, -1.0, "a glow still adds");
        for vertex in [canvas.objects[1], canvas.decals[0], canvas.screens[0]] {
            assert!(vertex.x < 1.0 && vertex.y < 1.0, "all but gone");
        }
    }

    #[test]
    fn an_invisible_unit_is_painted_with_the_discs_shimmer_and_seen_through() {
        let corner = |u| WorldVertex {
            picture: [u, 0.5, 2.0],
            ..WorldVertex::shiny((0.0, 0.0, 0.0), [0.0, 1.0, 0.0], [0.3, 0.2, 0.1], 0.0)
        };
        let mut canvas = Canvas::default();
        canvas.objects.push(corner(0.0));
        canvas
            .objects
            .extend([corner(0.25), corner(0.75), corner(1.0)]);
        cloak_model(&mut canvas, 1, 9);
        assert_eq!(canvas.objects.len(), 1, "what was drawn before stays");
        assert_eq!(canvas.decals.len(), 3);
        for (vertex, u) in canvas.decals.iter().zip([0.25, 0.75, 1.0]) {
            assert_eq!(
                vertex.picture,
                [u, 0.5, 9.0],
                "its own place on the shimmer"
            );
            assert_eq!(vertex.level, original::SEEN_THROUGH);
            assert_eq!([vertex.r, vertex.g, vertex.b], [1.0; 3]);
        }
    }

    #[test]
    fn machines_off_the_screen_are_left_out_or_only_cast_their_shadow() {
        let game = Game::new(1280.0, 720.0);
        let view = battlefield::View::new(game.camera, game.width, game.height);
        let (cx, cz) = view.ground_at(640.0, 360.0).unwrap();
        let at = |x: f32, z: f32| {
            let mut tank = Unit::for_test(x, z, UnitKind::Vehicle);
            tank.y = 0.0;
            seen_by(&game, &view, &tank)
        };
        assert_eq!(at(cx, cz), Seen::OnScreen);
        assert_eq!(at(cx + 22630.0, cz), Seen::Unseen);
        // Just past the screen's edge the sun comes from, it throws its shadow back onto it.
        let [sx, _, sz] = sun_of(&game);
        let long = sx.hypot(sz);
        let leaving = (0..2000).map(|step| {
            let away = step as f32 * 2.0;
            at(cx + sx / long * away, cz + sz / long * away)
        });
        let first_off = leaving.into_iter().find(|&seen| seen != Seen::OnScreen);
        assert_eq!(first_off, Some(Seen::ShadowOnly));
    }
}
