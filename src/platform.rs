//! Safe wrapper over the C shim. Mirrors `shim/oe_shim.h`; the same code serves every OS.

use std::ffi::{CString, c_char, c_void};
use std::ptr::NonNull;

/// A corner of a triangle, its color already multiplied by its alpha. The backends blend it
/// over what is there by adding its color to what its alpha leaves showing. One with a picture
/// shows that picture there, tinted by its color.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
    /// Where in its picture it is, from 0 to 1 across and down.
    pub u: f32,
    pub v: f32,
    /// Which of the pictures given with `Platform::set_pictures` it shows, or `NO_LAYER`.
    pub layer: f32,
}

/// The layer of a corner that shows no picture, only its color.
pub const NO_LAYER: f32 = -1.0;

impl Vertex {
    pub fn new((x, y): (f32, f32), [r, g, b, a]: [f32; 4]) -> Self {
        Vertex::premultiplied((x, y), [r * a, g * a, b * a, a])
    }

    /// A corner whose color has already been multiplied by its alpha.
    pub fn premultiplied((x, y): (f32, f32), [r, g, b, a]: [f32; 4]) -> Self {
        Vertex {
            x,
            y,
            r,
            g,
            b,
            a,
            u: 0.0,
            v: 0.0,
            layer: NO_LAYER,
        }
    }

    /// A corner of a picture, at this place in it, shown as it is.
    pub fn pictured((x, y): (f32, f32), (u, v): (f32, f32), layer: usize) -> Self {
        Vertex {
            u,
            v,
            layer: layer as f32,
            ..Vertex::new((x, y), [1.0; 4])
        }
    }

    /// Light: it adds its color to what is there and covers none of it.
    pub fn light((x, y): (f32, f32), [r, g, b]: [f32; 3]) -> Self {
        Vertex::premultiplied((x, y), [r, g, b, 0.0])
    }
}

/// A corner of something solid in the world. The backend places it through the camera's matrix,
/// lights it by its normal and keeps what is nearest by depth.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldVertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub normal: [f32; 3],
    pub r: f32,
    pub g: f32,
    pub b: f32,
    /// How much of the light the fog of war lets through.
    pub seen: f32,
    /// On the ground, its height; where a liquid lies, how far under its surface it is, below 0.
    /// On an object, how much it shines: 0 for not at all, through paint, to 1 for bare metal.
    /// On a decal, how much of its picture shows; below 0, a light's glow, adding as much of
    /// its picture to what lies behind it; above 1, a model's part seen through, showing this
    /// less 1 of its picture, lit as the models are.
    pub level: f32,
    /// Where on its unit it is, for the backend to lay black stains by, and how black they go.
    /// Below 0, the unit is invisible to its enemies and shimmers for its own side.
    pub stain: [f32; 3],
    /// Where on a picture given to `Platform::set_pictures` it is, and which: below 0, none,
    /// and it takes its color.
    pub picture: [f32; 3],
    /// The house color that its picture's house parts take.
    pub team: [f32; 3],
    /// How far into what is seen right now, and into what was ever seen, it lies, in squares,
    /// below 0 outside: the backend shades it seen, dimmed or black by where each crosses 0
    /// between its corners, so that the fog's edges run round. `FOG_CLEAR` where there is none.
    pub fog: [f32; 2],
}

/// What a corner has for its `fog` where nothing hides it.
pub const FOG_CLEAR: [f32; 2] = [1.0; 2];

/// What a corner with no picture has for one.
pub const NO_PICTURE: [f32; 3] = [0.0, 0.0, -1.0];

impl WorldVertex {
    /// A corner of an object standing on the map, not shining.
    pub fn solid(point: (f32, f32, f32), normal: [f32; 3], color: [f32; 3]) -> Self {
        WorldVertex::shiny(point, normal, color, 0.0)
    }

    /// A corner of an object standing on the map, shining by `shine`.
    pub fn shiny(
        (x, y, z): (f32, f32, f32),
        normal: [f32; 3],
        [r, g, b]: [f32; 3],
        shine: f32,
    ) -> Self {
        WorldVertex {
            x,
            y,
            z,
            normal,
            r,
            g,
            b,
            seen: 1.0,
            level: shine,
            stain: [0.0; 3],
            picture: NO_PICTURE,
            team: [0.0; 3],
            fog: FOG_CLEAR,
        }
    }
}

/// A corner of something see-through in the world: placed on the screen already, with the depth
/// the backend tests it against what is solid. Its color is multiplied by its alpha.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectVertex {
    pub x: f32,
    pub y: f32,
    pub depth: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl EffectVertex {
    pub fn of(v: Vertex, depth: f32) -> Self {
        EffectVertex {
            x: v.x,
            y: v.y,
            depth,
            r: v.r,
            g: v.g,
            b: v.b,
            a: v.a,
        }
    }
}

/// A light that burns for a moment somewhere on the map, for the backend to light things with.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointLight {
    pub place: [f32; 3],
    pub radius: f32,
    pub color: [f32; 3],
    pub unused: f32,
}

/// How many lights the backends take. Further ones are left out.
pub const MAX_LIGHTS: usize = 16;

/// A frame: the world, for the backend to place, light and shade, then what goes on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub ground: Vec<WorldVertex>,
    /// The sea's surface, drawn as water, each corner as deep below it as its level says
    /// below 0.
    pub water: Vec<WorldVertex>,
    /// What lies on the ground and lets it show through, unlit, and lights' glows: each corner
    /// as much of its picture as its level says.
    pub decals: Vec<WorldVertex>,
    /// Everything solid standing on the map.
    pub objects: Vec<WorldVertex>,
    /// What casts a shadow without being drawn as solid.
    pub casters: Vec<WorldVertex>,
    /// What hides what is behind it, drawn into the depth only, before what is solid: models'
    /// parts seen through, which are drawn among the decals.
    pub screens: Vec<WorldVertex>,
    pub effects: Vec<EffectVertex>,
    /// What goes over all of it, on the screen.
    pub over: Vec<Vertex>,
    pub lights: Vec<PointLight>,
    /// Seconds, to keep the ground moving.
    pub time: f32,
    pub view: [f32; 16],
    /// The same view with everything seen in a mirror at the height of the sea, `sea`.
    pub mirror: [f32; 16],
    pub sea: f32,
    /// The world as the sun sees it, for shadows.
    pub sun_view: [f32; 16],
    pub camera: [f32; 3],
    pub sun: [f32; 3],
    /// The light everything gets from all around, and what a face turned to the sun gets.
    pub ambient: [f32; 3],
    pub sunlight: [f32; 3],
    /// The same two for the models on the map, as against its ground.
    pub model_ambient: [f32; 3],
    pub model_sunlight: [f32; 3],
    /// How far along x and z the picture given to `Platform::set_wash` reaches over the
    /// ground; 0 for none.
    pub wash: [f32; 2],
    pub size: (f32, f32),
    pub pip: Option<PipFrame>,
}

/// The picture-in-picture: the world as its own camera sees it, drawn in a box of the screen
/// after the frame's world and before what goes over it, its every color multiplied by `tint`.
#[derive(Clone, Debug, PartialEq)]
pub struct PipFrame {
    pub ground: Vec<WorldVertex>,
    pub water: Vec<WorldVertex>,
    pub decals: Vec<WorldVertex>,
    pub objects: Vec<WorldVertex>,
    pub casters: Vec<WorldVertex>,
    pub screens: Vec<WorldVertex>,
    pub view: [f32; 16],
    pub sun_view: [f32; 16],
    pub camera: [f32; 3],
    /// Its box on the screen: x, y, width and height, in pixels.
    pub rect: [f32; 4],
    /// What shows where nothing is, before the tint.
    pub clear: [f32; 3],
    pub tint: [f32; 3],
}

impl Frame {
    /// The frame as plain colored triangles in the order given, placed and lit here, for a
    /// backend with no world pipeline. It has no depth and no shadows, and no decals, which
    /// are only their pictures.
    #[cfg(any(test, not(target_os = "macos")))]
    pub fn flattened(&self) -> Vec<Vertex> {
        let place = |v: &WorldVertex| {
            let m = &self.view;
            let w = m[3] * v.x + m[7] * v.y + m[11] * v.z + m[15];
            let x = (m[0] * v.x + m[4] * v.y + m[8] * v.z + m[12]) / w;
            let y = (m[1] * v.x + m[5] * v.y + m[9] * v.z + m[13]) / w;
            (w > 0.0).then_some(((x + 1.0) / 2.0 * self.size.0, (1.0 - y) / 2.0 * self.size.1))
        };
        let shade = |v: &WorldVertex| {
            let facing: f32 = (0..3).map(|i| v.normal[i] * self.sun[i]).sum();
            let light = (0.45 + 0.55 * facing.max(0.0)) * v.seen;
            [v.r * light, v.g * light, v.b * light, 1.0]
        };
        let mut flat = Vec::new();
        let solid = self.ground.chunks(3).chain(self.water.chunks(3));
        for triangle in solid.chain(self.objects.chunks(3)) {
            let placed: Option<Vec<(f32, f32)>> = triangle.iter().map(place).collect();
            if let Some(placed) = placed {
                flat.extend(
                    placed
                        .iter()
                        .zip(triangle)
                        .map(|(&point, v)| Vertex::new(point, shade(v))),
                );
            }
        }
        flat.extend(
            self.effects
                .iter()
                .map(|v| Vertex::premultiplied((v.x, v.y), [v.r, v.g, v.b, v.a])),
        );
        flat.extend(self.over.iter().copied());
        flat
    }
}

#[repr(C)]
struct RawEvent {
    kind: i32,
    a: i32,
    b: i32,
    x: f32,
    y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Escape,
    Backspace,
    Enter,
    Tab,
    /// Pause/Break, which Mac keyboards do not have.
    Pause,
    /// The up and down arrows.
    Up,
    Down,
    /// A printable ASCII character.
    Char(char),
    Other,
}

/// A modifier held while a number key is pressed. Control wins if both are down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modifier {
    Shift,
    Control,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Quit,
    Resize(i32, i32),
    MouseMove(f32, f32),
    MouseDown,
    MouseUp,
    /// The left button let go with Shift held.
    ShiftMouseUp,
    KeyDown(Key),
    Focus(bool),
    /// Notches turned, positive away from the player.
    Wheel(f32),
    /// The right button, or a two-finger click or tap on a Mac trackpad.
    RightDown,
    /// A Control key pressed or let go.
    Control(bool),
    /// 1 to 9 pressed on the number row, as well as the `KeyDown` for the same press.
    NumberKey(usize, Option<Modifier>),
    /// A pinch on a trackpad: how much bigger it makes things, 0.1 for a tenth bigger, below 0
    /// for smaller.
    Magnify(f32),
    /// Fingers turning on a trackpad, in degrees, anticlockwise.
    Rotate(f32),
}

/// Mirrors `OeWorld` in `shim/oe_shim.h`.
#[cfg(target_os = "macos")]
#[repr(C)]
struct RawWorld {
    ground: *const WorldVertex,
    ground_count: u32,
    water: *const WorldVertex,
    water_count: u32,
    decals: *const WorldVertex,
    decals_count: u32,
    objects: *const WorldVertex,
    objects_count: u32,
    casters: *const WorldVertex,
    casters_count: u32,
    screens: *const WorldVertex,
    screens_count: u32,
    effects: *const EffectVertex,
    effects_count: u32,
    over: *const Vertex,
    over_count: u32,
    lights: *const PointLight,
    lights_count: u32,
    time: f32,
    view: [f32; 16],
    mirror: [f32; 16],
    sun_view: [f32; 16],
    camera: [f32; 3],
    sun: [f32; 3],
    ambient: [f32; 3],
    sunlight: [f32; 3],
    wash: [f32; 2],
    sea: f32,
    model_ambient: [f32; 3],
    model_sunlight: [f32; 3],
    pip: *const RawPip,
}

#[cfg(target_os = "macos")]
#[repr(C)]
struct RawPip {
    ground: *const WorldVertex,
    ground_count: u32,
    water: *const WorldVertex,
    water_count: u32,
    decals: *const WorldVertex,
    decals_count: u32,
    objects: *const WorldVertex,
    objects_count: u32,
    casters: *const WorldVertex,
    casters_count: u32,
    screens: *const WorldVertex,
    screens_count: u32,
    view: [f32; 16],
    sun_view: [f32; 16],
    camera: [f32; 3],
    rect: [f32; 4],
    clear: [f32; 3],
    tint: [f32; 3],
}

unsafe extern "C" {
    fn oe_init(title: *const std::ffi::c_char, width: *mut i32, height: *mut i32) -> i32;
    fn oe_poll_event(event: *mut RawEvent) -> i32;
    #[cfg(not(target_os = "macos"))]
    fn oe_draw(vertices: *const Vertex, count: u32, r: f32, g: f32, b: f32);
    #[cfg(target_os = "macos")]
    fn oe_draw_world(world: *const RawWorld, clear_r: f32, clear_g: f32, clear_b: f32);
    fn oe_set_backdrop(rgba: *const u8, width: i32, height: i32);
    fn oe_set_pictures(rgba: *const u8, side: i32, count: i32);
    fn oe_set_wash(rgba: *const u8, width: i32, height: i32);
    fn oe_play_sound(samples: *const f32, frames: u32, channels: i32, rate: i32, looped: i32);
    fn oe_stop_sound();
    fn oe_sound_playing() -> i32;
    fn oe_play_line(samples: *const f32, frames: u32, channels: i32, rate: i32);
    fn oe_stop_line();
    fn oe_pause_line(paused: i32);
    fn oe_play_effect(samples: *const f32, frames: u32, channels: i32, rate: i32, volume: f32);
    fn oe_set_volumes(music: f32, lines: f32, effects: f32);
    fn oe_shutdown();
    fn oe_alert(title: *const c_char, message: *const c_char);
    #[cfg(target_os = "macos")]
    fn oe_mono_letters(
        cell_w: i32,
        cell_h: i32,
        coverage: *mut u8,
        line: *mut i32,
        capital: *mut i32,
        left: *mut f32,
        advance: *mut f32,
    ) -> i32;
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn oe_tls_listen(fingerprint: *mut u8, port: *mut u16) -> *mut c_void;
    fn oe_tls_accept(listener: *mut c_void) -> *mut c_void;
    fn oe_tls_stop(listener: *mut c_void);
    fn oe_tls_connect(host: *const c_char, port: u16, fingerprint: *const u8) -> *mut c_void;
    fn oe_tls_state(link: *mut c_void) -> i32;
    fn oe_tls_send(link: *mut c_void, bytes: *const u8, length: u32);
    fn oe_tls_receive(link: *mut c_void, into: *mut u8, most: u32) -> u32;
    fn oe_tls_close(link: *mut c_void);
}

/// No link can be made on the other systems yet: no listener starts and no one connects, so
/// the rest of these are never reached.
#[cfg(not(target_os = "macos"))]
mod no_tls {
    use std::ffi::{c_char, c_void};
    pub unsafe fn oe_tls_listen(_: *mut u8, _: *mut u16) -> *mut c_void {
        std::ptr::null_mut()
    }
    pub unsafe fn oe_tls_accept(_: *mut c_void) -> *mut c_void {
        std::ptr::null_mut()
    }
    pub unsafe fn oe_tls_stop(_: *mut c_void) {}
    pub unsafe fn oe_tls_connect(_: *const c_char, _: u16, _: *const u8) -> *mut c_void {
        std::ptr::null_mut()
    }
    pub unsafe fn oe_tls_state(_: *mut c_void) -> i32 {
        -1
    }
    pub unsafe fn oe_tls_send(_: *mut c_void, _: *const u8, _: u32) {}
    pub unsafe fn oe_tls_receive(_: *mut c_void, _: *mut u8, _: u32) -> u32 {
        0
    }
    pub unsafe fn oe_tls_close(_: *mut c_void) {}
}
#[cfg(not(target_os = "macos"))]
use no_tls::*;

/// The SHA-256 of the certificate a listener shows, which tells it from any other.
pub type Fingerprint = [u8; 32];

/// Takes in links from other copies of the game, encrypted with TLS by the system's library.
#[derive(Debug)]
pub struct TlsListener {
    raw: NonNull<c_void>,
    pub fingerprint: Fingerprint,
    pub port: u16,
}

impl TlsListener {
    /// Listens on a port the system picks, under a certificate made for it alone.
    pub fn open() -> Option<Self> {
        let (mut fingerprint, mut port) = ([0; 32], 0);
        // SAFETY: both point at room for what is written into them.
        let raw = unsafe { oe_tls_listen(fingerprint.as_mut_ptr(), &mut port) };
        NonNull::new(raw).map(|raw| TlsListener {
            raw,
            fingerprint,
            port,
        })
    }

    /// The next link that has come in, if one has.
    pub fn accept(&self) -> Option<TlsLink> {
        // SAFETY: the listener lives until it is dropped.
        NonNull::new(unsafe { oe_tls_accept(self.raw.as_ptr()) }).map(TlsLink)
    }
}

impl Drop for TlsListener {
    fn drop(&mut self) {
        // SAFETY: the listener was made by `oe_tls_listen` and is not used again.
        unsafe { oe_tls_stop(self.raw.as_ptr()) };
    }
}

/// How far a link has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TlsState {
    Opening,
    Open,
    Over,
}

/// One end of an encrypted link between two copies of the game. Nothing it does waits.
#[derive(Debug)]
pub struct TlsLink(NonNull<c_void>);

// SAFETY: the shim guards what a link holds with a lock, and the system's connections and
// listeners may be used from any thread.
unsafe impl Sync for TlsLink {}
unsafe impl Sync for TlsListener {}

impl TlsLink {
    /// Begins a link to the listener with this fingerprint, and to no other.
    pub fn connect(host: &str, port: u16, fingerprint: &Fingerprint) -> Option<Self> {
        let host = CString::new(host).ok()?;
        // SAFETY: the host is a C string and the fingerprint 32 bytes, both copied.
        let raw = unsafe { oe_tls_connect(host.as_ptr(), port, fingerprint.as_ptr()) };
        NonNull::new(raw).map(TlsLink)
    }

    pub fn state(&self) -> TlsState {
        // SAFETY: the link lives until it is dropped, here and below.
        match unsafe { oe_tls_state(self.0.as_ptr()) } {
            0 => TlsState::Opening,
            1 => TlsState::Open,
            _ => TlsState::Over,
        }
    }

    /// Sends these bytes, once the link is open if it is not yet.
    pub fn send(&self, bytes: &[u8]) {
        // SAFETY: the bytes are copied before it returns.
        unsafe { oe_tls_send(self.0.as_ptr(), bytes.as_ptr(), bytes.len() as u32) };
    }

    /// Adds what has come in since last asked to `into`.
    pub fn receive(&self, into: &mut Vec<u8>) {
        let mut piece = [0; 4096];
        loop {
            // SAFETY: the piece has room for as many bytes as it is said to.
            let taken =
                unsafe { oe_tls_receive(self.0.as_ptr(), piece.as_mut_ptr(), piece.len() as u32) };
            if taken == 0 {
                return;
            }
            into.extend_from_slice(&piece[..taken as usize]);
        }
    }
}

impl Drop for TlsLink {
    fn drop(&mut self) {
        // SAFETY: the link is not used again.
        unsafe { oe_tls_close(self.0.as_ptr()) };
    }
}

/// The letters of the characters `' '` to `'~'` in the system's monospace font, as
/// `system_mono_letters` draws them.
pub struct MonoLetters {
    /// Each letter's cell after the one before, rows from the top, how much each pixel is
    /// covered.
    pub coverage: Vec<u8>,
    /// How many pixels across and down each cell is.
    pub cell: (usize, usize),
    /// The row from a cell's top that the letters stand on.
    pub line: usize,
    /// How tall the capitals are, in pixels.
    pub capital: usize,
    /// How far from a cell's left each letter starts, in pixels.
    pub left: f32,
    /// How far on from each letter the next starts, in pixels.
    pub advance: f32,
}

/// How many characters `MonoLetters` has letters for: `' '` to `'~'`.
pub const MONO_CHARACTERS: usize = 95;

/// Tells the player something in a message box of the system's, and waits until they close it.
pub fn alert(title: &str, message: &str) {
    let (Ok(title), Ok(message)) = (CString::new(title), CString::new(message)) else {
        return;
    };
    // SAFETY: both are strings that end in a zero and outlive the call.
    unsafe { oe_alert(title.as_ptr(), message.as_ptr()) };
}

/// The system's monospace font drawn into cells this big, where the system has one.
#[cfg(target_os = "macos")]
pub fn system_mono_letters(cell: (usize, usize)) -> Option<MonoLetters> {
    let mut coverage = vec![0; cell.0 * cell.1 * MONO_CHARACTERS];
    let (mut line, mut capital, mut left, mut advance) = (0, 0, 0.0, 0.0);
    // SAFETY: `coverage` holds a cell for each character, as the shim fills them.
    let drawn = unsafe {
        oe_mono_letters(
            cell.0 as i32,
            cell.1 as i32,
            coverage.as_mut_ptr(),
            &raw mut line,
            &raw mut capital,
            &raw mut left,
            &raw mut advance,
        )
    };
    (drawn != 0 && capital > 0 && advance > 0.0).then_some(MonoLetters {
        coverage,
        cell,
        line: line as usize,
        capital: capital as usize,
        left,
        advance,
    })
}

/// The system's monospace font, which the shims of other systems do not draw.
#[cfg(not(target_os = "macos"))]
pub fn system_mono_letters(_cell: (usize, usize)) -> Option<MonoLetters> {
    None
}

pub struct Platform;

impl Platform {
    /// Opens the fullscreen window and returns it with its size in pixels.
    pub fn new(title: &str) -> Result<(Self, i32, i32), String> {
        let title = CString::new(title).map_err(|e| e.to_string())?;
        let (mut width, mut height) = (0, 0);
        // SAFETY: the pointers are valid for the duration of the call.
        let ok = unsafe { oe_init(title.as_ptr(), &raw mut width, &raw mut height) };
        if ok == 0 {
            return Err("could not create the fullscreen window".into());
        }
        Ok((Platform, width, height))
    }

    pub fn poll_event(&mut self) -> Option<Event> {
        let mut raw = RawEvent {
            kind: 0,
            a: 0,
            b: 0,
            x: 0.0,
            y: 0.0,
        };
        loop {
            // SAFETY: `raw` is a valid, correctly laid out OeEvent.
            if unsafe { oe_poll_event(&raw mut raw) } == 0 {
                return None;
            }
            let event = match raw.kind {
                1 => Event::Quit,
                2 => Event::Resize(raw.a, raw.b),
                3 => Event::MouseMove(raw.x, raw.y),
                4 => Event::MouseDown,
                5 if raw.a != 0 => Event::ShiftMouseUp,
                5 => Event::MouseUp,
                6 => Event::KeyDown(match (raw.a, raw.b) {
                    (1, _) => Key::Escape,
                    (2, _) => Key::Backspace,
                    (3, _) => Key::Enter,
                    (4, _) => Key::Tab,
                    (5, _) => Key::Pause,
                    (6, _) => Key::Up,
                    (7, _) => Key::Down,
                    (_, 0x20..=0x7E) => Key::Char(raw.b as u8 as char),
                    _ => Key::Other,
                }),
                7 => Event::Focus(raw.a != 0),
                8 => Event::Wheel(raw.y),
                9 => Event::RightDown,
                10 => Event::Control(raw.a != 0),
                11 => Event::NumberKey(
                    raw.a as usize,
                    match raw.b {
                        1 => Some(Modifier::Shift),
                        2 => Some(Modifier::Control),
                        _ => None,
                    },
                ),
                12 => Event::Magnify(raw.y),
                13 => Event::Rotate(raw.y),
                _ => continue,
            };
            return Some(event);
        }
    }

    #[cfg(target_os = "macos")]
    pub fn draw(&mut self, frame: &Frame, clear: [f32; 3]) {
        let pip = frame.pip.as_ref().map(|pip| RawPip {
            ground: pip.ground.as_ptr(),
            ground_count: pip.ground.len() as u32,
            water: pip.water.as_ptr(),
            water_count: pip.water.len() as u32,
            decals: pip.decals.as_ptr(),
            decals_count: pip.decals.len() as u32,
            objects: pip.objects.as_ptr(),
            objects_count: pip.objects.len() as u32,
            casters: pip.casters.as_ptr(),
            casters_count: pip.casters.len() as u32,
            screens: pip.screens.as_ptr(),
            screens_count: pip.screens.len() as u32,
            view: pip.view,
            sun_view: pip.sun_view,
            camera: pip.camera,
            rect: pip.rect,
            clear: pip.clear,
            tint: pip.tint,
        });
        let world = RawWorld {
            ground: frame.ground.as_ptr(),
            ground_count: frame.ground.len() as u32,
            water: frame.water.as_ptr(),
            water_count: frame.water.len() as u32,
            decals: frame.decals.as_ptr(),
            decals_count: frame.decals.len() as u32,
            objects: frame.objects.as_ptr(),
            objects_count: frame.objects.len() as u32,
            casters: frame.casters.as_ptr(),
            casters_count: frame.casters.len() as u32,
            screens: frame.screens.as_ptr(),
            screens_count: frame.screens.len() as u32,
            effects: frame.effects.as_ptr(),
            effects_count: frame.effects.len() as u32,
            over: frame.over.as_ptr(),
            over_count: frame.over.len() as u32,
            lights: frame.lights.as_ptr(),
            lights_count: frame.lights.len().min(MAX_LIGHTS) as u32,
            time: frame.time,
            view: frame.view,
            mirror: frame.mirror,
            sun_view: frame.sun_view,
            camera: frame.camera,
            sun: frame.sun,
            ambient: frame.ambient,
            sunlight: frame.sunlight,
            wash: frame.wash,
            sea: frame.sea,
            model_ambient: frame.model_ambient,
            model_sunlight: frame.model_sunlight,
            pip: pip
                .as_ref()
                .map_or(std::ptr::null(), |pip| pip as *const RawPip),
        };
        // SAFETY: the pointers are valid for their counts, and the shim copies them all before
        // returning.
        unsafe { oe_draw_world(&raw const world, clear[0], clear[1], clear[2]) }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn draw(&mut self, frame: &Frame, clear: [f32; 3]) {
        let vertices = frame.flattened();
        // SAFETY: the shim copies the slice before returning.
        unsafe {
            oe_draw(
                vertices.as_ptr(),
                vertices.len() as u32,
                clear[0],
                clear[1],
                clear[2],
            );
        }
    }
}

/// A picture of rows of RGBA bytes, top row first.
pub struct Image<'a> {
    pub rgba: &'a [u8],
    pub width: u32,
    pub height: u32,
}

impl Platform {
    /// Shows a picture under all that is drawn from now on, as large as fits the screen, or
    /// takes it away.
    pub fn set_backdrop(&mut self, image: Option<Image>) {
        match image {
            Some(image) if image.rgba.len() >= (image.width * image.height * 4) as usize => {
                // SAFETY: the bytes hold the whole picture, and the shim copies them.
                unsafe {
                    oe_set_backdrop(image.rgba.as_ptr(), image.width as i32, image.height as i32);
                }
            }
            // SAFETY: a null picture takes the backdrop away.
            _ => unsafe { oe_set_backdrop(std::ptr::null(), 0, 0) },
        }
    }

    /// Gives the pictures objects are painted with: squares `side` pixels wide, one after
    /// another, each of rows of RGBA bytes, top row first. Alpha 0 is a hole; from 128 up it
    /// says how much house color shows there, none at 255.
    pub fn set_pictures(&mut self, rgba: &[u8], side: u32) {
        let square = (side * side * 4) as usize;
        if square == 0 || rgba.len() < square {
            return;
        }
        let count = rgba.len() / square;
        // SAFETY: the bytes hold `count` whole squares, and the shim copies them.
        unsafe { oe_set_pictures(rgba.as_ptr(), side as i32, count as i32) }
    }

    /// The picture laid over the ground, rows of RGBA from the top: each pixel's color, and in
    /// its alpha how much of it shows over the ground lit. An empty one takes it away.
    pub fn set_wash(&mut self, rgba: &[u8], width: u32, height: u32) {
        let pixels = (width * height * 4) as usize;
        let rgba = if pixels > 0 && rgba.len() >= pixels {
            rgba.as_ptr()
        } else {
            std::ptr::null()
        };
        // SAFETY: the bytes hold `width` by `height` pixels or none are given, and the shim
        // copies them.
        unsafe { oe_set_wash(rgba, width as i32, height as i32) }
    }

    /// Plays interleaved samples, once or over and over, in place of whatever was playing.
    pub fn play_sound(&mut self, samples: &[f32], channels: u32, rate: u32, looped: bool) {
        let frames = samples.len() / channels.max(1) as usize;
        // SAFETY: the samples hold `frames` frames of `channels`, and the shim copies them.
        unsafe {
            oe_play_sound(
                samples.as_ptr(),
                frames as u32,
                channels as i32,
                rate as i32,
                i32::from(looped),
            );
        }
    }

    pub fn stop_sound(&mut self) {
        // SAFETY: stopping is always safe, playing or not.
        unsafe { oe_stop_sound() }
    }

    /// Whether the sound is still playing: not once it has played out, nor once the system
    /// has stopped it, as it may while the machine sleeps.
    pub fn sound_playing(&self) -> bool {
        // SAFETY: it only asks.
        unsafe { oe_sound_playing() != 0 }
    }

    /// Plays interleaved samples once over the sound, cutting off the line played before.
    pub fn play_line(&mut self, samples: &[f32], channels: u32, rate: u32) {
        let frames = samples.len() / channels.max(1) as usize;
        // SAFETY: the samples hold `frames` frames of `channels`, and the shim copies them.
        unsafe {
            oe_play_line(
                samples.as_ptr(),
                frames as u32,
                channels as i32,
                rate as i32,
            );
        }
    }

    /// Stops the line being said, if one is.
    pub fn stop_line(&mut self) {
        // SAFETY: stopping is always safe, saying or not.
        unsafe { oe_stop_line() }
    }

    /// Holds the line being said where it is, or goes on with it from there.
    pub fn pause_line(&mut self, paused: bool) {
        // SAFETY: it takes a plain number, a line being said or not.
        unsafe { oe_pause_line(i32::from(paused)) }
    }

    /// How loud, from 0 to 1, the music and movies play, the lines units speak, and the
    /// battlefield's sounds, from now on and for what is playing.
    pub fn set_volumes(&mut self, music: f32, lines: f32, effects: f32) {
        // SAFETY: it takes plain numbers.
        unsafe { oe_set_volumes(music, lines, effects) }
    }

    /// Plays interleaved samples once at `volume`, from 0 to 1, over everything else and over
    /// each other.
    pub fn play_effect(&mut self, samples: &[f32], channels: u32, rate: u32, volume: f32) {
        let frames = samples.len() / channels.max(1) as usize;
        // SAFETY: the samples hold `frames` frames of `channels`, and the shim copies them.
        unsafe {
            oe_play_effect(
                samples.as_ptr(),
                frames as u32,
                channels as i32,
                rate as i32,
                volume,
            );
        }
    }
}

/// The folder this user's saved games are kept in: see `app_folder_in`.
pub fn saves_folder() -> Option<std::path::PathBuf> {
    saves_folder_in(std::env::consts::OS, |name| std::env::var_os(name))
}

/// The folder the game's discs are imported into, beside the saved games.
pub fn discs_folder() -> Option<std::path::PathBuf> {
    let os = std::env::consts::OS;
    let named = if matches!(os, "macos" | "windows") {
        "Discs"
    } else {
        "discs"
    };
    Some(app_folder_in(os, |name| std::env::var_os(name))?.join(named))
}

fn saves_folder_in(
    os: &str,
    var: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<std::path::PathBuf> {
    let named = if matches!(os, "macos" | "windows") {
        "Saved Games"
    } else {
        "saves"
    };
    Some(app_folder_in(os, var)?.join(named))
}

/// Where each system keeps a program's data for its user: `~/Library/Application Support` on
/// macOS, `%APPDATA%` on Windows, and the XDG data folder elsewhere, `~/.local/share` unless
/// `XDG_DATA_HOME` says otherwise.
fn app_folder_in(
    os: &str,
    var: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let set = |name| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    match os {
        "macos" => Some(set("HOME")?.join("Library/Application Support/OpenEmperor")),
        "windows" => Some(set("APPDATA")?.join("OpenEmperor")),
        _ => Some(
            set("XDG_DATA_HOME")
                .or_else(|| Some(set("HOME")?.join(".local/share")))?
                .join("openemperor"),
        ),
    }
}

/// Every disc and disc image the system has mounted, each where its files show.
pub fn mounted_volumes() -> Vec<std::path::PathBuf> {
    let os = std::env::consts::OS;
    if os == "windows" {
        return (b'A'..=b'Z')
            .map(|letter| std::path::PathBuf::from(format!("{}:\\", letter as char)))
            .filter(|drive| drive.is_dir())
            .collect();
    }
    let user = std::env::var("USER").unwrap_or_default();
    mount_folders_in(os, &user)
        .into_iter()
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flat_map(|entries| entries.flatten().map(|entry| entry.path()))
        .filter(|volume| volume.is_dir())
        .collect()
}

/// The folders each system mounts discs in: macOS in `/Volumes`; Linux's desktops in
/// `/run/media/USER` or `/media/USER`, and by hand often `/media` or `/mnt`.
fn mount_folders_in(os: &str, user: &str) -> Vec<std::path::PathBuf> {
    let folders: Vec<String> = match os {
        "macos" => vec!["/Volumes".into()],
        _ if user.is_empty() => vec!["/media".into(), "/mnt".into()],
        _ => vec![
            format!("/run/media/{user}"),
            format!("/media/{user}"),
            "/media".into(),
            "/mnt".into(),
        ],
    };
    folders.into_iter().map(std::path::PathBuf::from).collect()
}

impl Drop for Platform {
    fn drop(&mut self) {
        // SAFETY: `Platform` only exists after a successful oe_init.
        unsafe { oe_shutdown() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Waits for something the network brings, as the game does a frame at a time.
    fn wait_for(mut done: impl FnMut() -> bool) -> bool {
        (0..500).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            done()
        })
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_encrypted_link_carries_bytes_both_ways_and_only_to_the_listener_meant() {
        let host = TlsListener::open().unwrap();
        let guest = TlsLink::connect("127.0.0.1", host.port, &host.fingerprint).unwrap();
        // Sent before it is open, it goes once it is.
        guest.send(b"hello");
        let mut accepted = None;
        assert!(wait_for(|| {
            accepted = host.accept();
            accepted.is_some()
        }));
        let accepted = accepted.unwrap();
        let mut heard = Vec::new();
        assert!(wait_for(|| {
            accepted.receive(&mut heard);
            heard == b"hello"
        }));
        // More than is taken in at once comes whole and in order.
        let long: Vec<u8> = (0..3_000_000_u32).map(|n| (n % 251) as u8).collect();
        accepted.send(&long);
        let mut heard = Vec::new();
        assert!(wait_for(|| {
            guest.receive(&mut heard);
            heard.len() >= long.len()
        }));
        assert!(heard == long);
        assert_eq!(
            (guest.state(), accepted.state()),
            (TlsState::Open, TlsState::Open)
        );
        drop(accepted);
        assert!(wait_for(|| guest.state() == TlsState::Over));

        let mut other = host.fingerprint;
        other[0] ^= 1;
        let stranger = TlsLink::connect("127.0.0.1", host.port, &other).unwrap();
        assert!(wait_for(|| stranger.state() == TlsState::Over));
        // Nor does a listener take in who does not speak TLS.
        let plain = std::net::TcpStream::connect(("127.0.0.1", host.port)).unwrap();
        std::io::Write::write_all(&mut &plain, b"GET / HTTP/1.0\r\n\r\n").unwrap();
        let mut came = Vec::new();
        assert!(wait_for(|| {
            came.extend(host.accept());
            came.last()
                .is_some_and(|link| link.state() == TlsState::Over)
        }));
    }

    #[test]
    fn a_flattened_frame_places_the_world_under_the_rest() {
        let mut identity = [0.0; 16];
        for i in [0, 5, 10, 15] {
            identity[i] = 1.0;
        }
        let corner =
            |blue: f32| WorldVertex::solid((0.0, 0.0, 0.0), [0.0, 1.0, 0.0], [0.5, 0.5, blue]);
        let over = Vertex::new((3.0, 4.0), [1.0, 1.0, 1.0, 1.0]);
        let frame = Frame {
            ground: vec![corner(1.0), corner(1.0), corner(0.5)],
            water: Vec::new(),
            decals: Vec::new(),
            objects: Vec::new(),
            casters: Vec::new(),
            screens: Vec::new(),
            effects: Vec::new(),
            over: vec![over],
            lights: Vec::new(),
            time: 0.0,
            view: identity,
            mirror: identity,
            sea: 0.0,
            sun_view: identity,
            camera: [0.0; 3],
            sun: [0.0, 1.0, 0.0],
            ambient: [0.5; 3],
            sunlight: [0.5; 3],
            model_ambient: [0.5; 3],
            model_sunlight: [0.5; 3],
            wash: [0.0; 2],
            size: (100.0, 100.0),
            pip: None,
        };
        let flat = frame.flattened();
        assert_eq!(flat.len(), 4);
        assert_eq!(
            (flat[0].x, flat[0].y),
            (50.0, 50.0),
            "the middle of the screen"
        );
        assert_eq!([flat[0].r, flat[0].b], [0.5, 1.0]);
        assert_eq!(flat[2].b, 0.5);
        assert_eq!(flat[3], over);
    }

    #[test]
    fn saved_games_are_kept_where_each_system_keeps_a_users_data() {
        use std::path::PathBuf;
        let vars = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| value.into())
            }
        };
        assert_eq!(
            saves_folder_in("macos", vars(&[("HOME", "/Users/paul")])),
            Some(PathBuf::from(
                "/Users/paul/Library/Application Support/OpenEmperor/Saved Games"
            ))
        );
        assert_eq!(
            saves_folder_in(
                "windows",
                vars(&[("APPDATA", r"C:\Users\paul\AppData\Roaming")])
            ),
            Some(
                PathBuf::from(r"C:\Users\paul\AppData\Roaming")
                    .join("OpenEmperor")
                    .join("Saved Games")
            )
        );
        assert_eq!(
            saves_folder_in("linux", vars(&[("HOME", "/home/paul")])),
            Some(PathBuf::from("/home/paul/.local/share/openemperor/saves"))
        );
        assert_eq!(
            saves_folder_in(
                "linux",
                vars(&[("HOME", "/home/paul"), ("XDG_DATA_HOME", "/data")])
            ),
            Some(PathBuf::from("/data/openemperor/saves"))
        );
        assert_eq!(saves_folder_in("linux", vars(&[])), None);
    }

    #[test]
    fn discs_are_looked_for_where_each_system_mounts_them() {
        use std::path::PathBuf;
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(mount_folders_in("macos", "paul"), paths(&["/Volumes"]));
        assert_eq!(
            mount_folders_in("linux", "paul"),
            paths(&["/run/media/paul", "/media/paul", "/media", "/mnt"])
        );
        assert_eq!(mount_folders_in("linux", ""), paths(&["/media", "/mnt"]));
    }

    #[test]
    fn a_vertex_carries_its_color_multiplied_by_its_alpha_and_light_covers_nothing() {
        let v = Vertex::new((0.0, 0.0), [1.0, 0.5, 0.0, 0.5]);
        assert_eq!([v.r, v.g, v.b, v.a], [0.5, 0.25, 0.0, 0.5]);
        let v = Vertex::light((0.0, 0.0), [0.3, 0.3, 0.3]);
        assert_eq!([v.r, v.g, v.b, v.a], [0.3, 0.3, 0.3, 0.0]);
    }
}
