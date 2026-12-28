//! The original's main menu scene, `frontend\main.xbf` on its disc: the ring frame, the title,
//! Arrakis under its clouds, glows, nebulas and horizons, seen from where the original's
//! camera stands. Read once with the disc's models, and drawn flat behind the menus' buttons.

use super::original::{IDENTITY, PICTURE_SIDE, point, times};
use crate::archive::Archive;
use crate::platform::Vertex;
use crate::vector::{dot, sub};
use crate::xbf::{self, Animation, Image, Object};
use std::collections::HashMap;

/// Where the scene is in the disc's interface archive.
pub(super) const SCENE: &str = "FRONTEND\\MAIN.XBF";
/// The folder of the pictures its faces show, in the models' archive.
const TEXTURES: &str = "Textures\\";
/// How many frames of its animation go by each second, as the original's models'.
const FRAMES_PER_SECOND: f32 = 25.0;
/// How far up and down the original's screen reaches at a depth of 1: its ring frame stands
/// 300 tall each way at a depth of 525.
const HALF_DOWN: f32 = 300.0 / 525.0;
/// Nothing nearer the eye than this is drawn.
const NEAREST: f32 = 1.0;
/// The most tiles to a side a picture is cut into: one of 512 pixels into four.
const MOST_TILES: usize = 4;
/// Twice the area, in pixels, under which a piece of a face is not worth drawing.
const SLIVER: f32 = 1e-3;
/// How many times as tall as it is deep a scene drawn flat stands, to be seen from its front.
const STANDING: f32 = 2.0;
/// What starts the name of an object that only marks a place.
const MARKER: char = '#';
/// The part marking the screen of a scene laid out flat on it, as the original's popups are.
const FLAT_SCREEN: &str = "#screen";
/// What in front of a picture's name says it is light, added to what is behind it.
const LIGHT: [char; 2] = ['%', '!'];
/// What in front of a picture's name has it added whole where its alpha shows nothing of it,
/// as GAME.EXE adds a model's picture not marked `@` (0x54ba9c): the left half of the progress
/// popup's ring.
const ADDED: char = '!';

/// A picture of the scene as the backend has it: cut into `tiles` squares a side, each one of
/// the backend's pictures, the first of them its `first`th, row by row from the top left.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Picture {
    first: usize,
    tiles: usize,
    light: bool,
}

/// The pictures already given to the backend for scenes, by their names, so that scenes
/// showing the same picture share its layers: none for a picture that cannot be read.
#[derive(Default)]
pub(super) struct Given(HashMap<String, Option<Picture>>);

/// A triangle of the scene: its corners, where each is on its picture, and which picture.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Face {
    corners: [[f32; 3]; 3],
    uv: [[f32; 2]; 3],
    picture: usize,
    /// How far its picture slides over it each frame, as the model's slides have its part's:
    /// the script on the bands, the clouds and Arrakis turning.
    slide: [f32; 2],
    /// The middle of the round shell it is part of, if it is, as Arrakis and its clouds are.
    shell: Option<[f32; 3]>,
}

/// A part of the scene that moves: its faces as it is made, how it stands at each frame, if it
/// moves itself, and where it stands in the moving part it sits in, if it sits in one, as the
/// progress popup's insides sit in its backdrop, which opens out with them.
#[derive(Clone, Debug, PartialEq)]
struct Moving {
    faces: Vec<Face>,
    animation: Option<Animation>,
    above: [[f32; 4]; 4],
    /// The moving part it sits in, earlier among the scene's.
    within: Option<usize>,
}

/// The scene, ready to draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Scene {
    pictures: Vec<Option<Picture>>,
    /// What never moves, where it stands.
    still: Vec<Face>,
    moving: Vec<Moving>,
    /// How far up and down its screen reaches, if it is laid out flat on the screen rather than
    /// seen from its camera: in its `#screen`, as the progress popup is.
    flat: Option<f32>,
}

/// Reads the scene out of its model, adding its pictures to those given to the backend:
/// `pictures` their bytes so far and `layers` how many they are.
pub(super) fn read(
    model: &[u8],
    textures: &Archive,
    pictures: &mut Vec<u8>,
    layers: &mut usize,
    given: &mut Given,
) -> Option<Scene> {
    read_without(model, &[], textures, pictures, layers, given)
}

/// Reads a model as a scene, as `read` does, leaving out its parts whose names start with
/// any of these, in any case, and what sits in them: a briefing's other houses' glows.
pub(super) fn read_without(
    model: &[u8],
    left_out: &[&str],
    textures: &Archive,
    pictures: &mut Vec<u8>,
    layers: &mut usize,
    given: &mut Given,
) -> Option<Scene> {
    let model = xbf::parse(model)?;
    let kept = |object: &Object| {
        let name = object.name.to_lowercase();
        !left_out
            .iter()
            .any(|start| name.starts_with(&start.to_lowercase()))
    };
    let roots = model
        .objects
        .iter()
        .filter(|object| kept(object))
        .map(|object| (object, IDENTITY))
        .collect();
    build(&model, roots, textures, pictures, layers, given)
}

/// Reads a unit's model for a scene's stand, as `read` does, its pictures painted as they
/// are: their `!%` marks it lit in battle, not a light.
pub(super) fn read_model(
    model: &[u8],
    textures: &Archive,
    pictures: &mut Vec<u8>,
    layers: &mut usize,
    given: &mut Given,
) -> Option<Scene> {
    let mut scene = read(model, textures, pictures, layers, given)?;
    for picture in scene.pictures.iter_mut().flatten() {
        picture.light = false;
    }
    Some(scene)
}

/// A part of a scene something else is placed on, as the original places a unit on the new
/// units screen's: where what the part sits in puts it, and its own frames.
pub(super) struct Stand {
    above: [[f32; 4]; 4],
    animation: Animation,
}

impl Stand {
    /// Where it puts what is placed on it this many seconds after it began to turn, its frames
    /// played up to `last` and held there.
    pub(super) fn place(&self, seconds: f32, last: usize) -> [[f32; 4]; 4] {
        let frame = ((seconds * FRAMES_PER_SECOND) as usize).min(last);
        let pose = self.animation.at(frame).map_or(IDENTITY, affine);
        times(&pose, &self.above)
    }
}

/// The part of a model of this name, as a stand.
pub(super) fn stand(model: &[u8], name: &str) -> Option<Stand> {
    fn find(object: &Object, above: [[f32; 4]; 4], name: &str) -> Option<Stand> {
        if object.name.eq_ignore_ascii_case(name) {
            let animation = object.animation.clone()?;
            return Some(Stand { above, animation });
        }
        let world = times(&affine(&object.transform), &above);
        object
            .children
            .iter()
            .find_map(|child| find(child, world, name))
    }
    let model = xbf::parse(model)?;
    model.objects.iter().find_map(|o| find(o, IDENTITY, name))
}

/// Reads only the parts of a model of these names, and what sits in them, as a scene, the
/// parts in the order of their names, each where its own transform puts it.
pub(super) fn read_parts(
    model: &[u8],
    parts: &[&str],
    textures: &Archive,
    pictures: &mut Vec<u8>,
    layers: &mut usize,
    given: &mut Given,
) -> Option<Scene> {
    fn find<'a>(
        object: &'a Object,
        above: [[f32; 4]; 4],
        name: &str,
    ) -> Option<(&'a Object, [[f32; 4]; 4])> {
        // A part stands as its own transform has it: what it sits in may hide it.
        if object.name.eq_ignore_ascii_case(name) {
            return Some((object, IDENTITY));
        }
        let world = times(&affine(&object.transform), &above);
        object
            .children
            .iter()
            .find_map(|child| find(child, world, name))
    }
    /// Whether a part of this name sits somewhere in this one.
    fn holds(object: &Object, name: &str) -> bool {
        object
            .children
            .iter()
            .any(|child| child.name.eq_ignore_ascii_case(name) || holds(child, name))
    }
    let model = xbf::parse(model)?;
    let roots: Vec<_> = parts
        .iter()
        .filter_map(|name| model.objects.iter().find_map(|o| find(o, IDENTITY, name)))
        .collect();
    // A part that sits in another of them comes with it, where that one puts it.
    let roots = roots
        .iter()
        .filter(|(part, _)| !roots.iter().any(|(other, _)| holds(other, &part.name)))
        .copied()
        .collect();
    build(&model, roots, textures, pictures, layers, given)
}

/// A scene of these parts of a model, each with where what it sits in stands.
fn build(
    model: &xbf::Model,
    roots: Vec<(&Object, [[f32; 4]; 4])>,
    textures: &Archive,
    pictures: &mut Vec<u8>,
    layers: &mut usize,
    given: &mut Given,
) -> Option<Scene> {
    let mut scene = Scene::default();
    for name in &model.textures {
        let picture = given.0.entry(name.clone()).or_insert_with(|| {
            let image = textures
                .read(&format!("{TEXTURES}{name}"))
                .and_then(|data| xbf::tga(&data));
            image.map(|mut image| {
                if name.starts_with(ADDED) && image.pixels.iter().all(|pixel| pixel[3] == 0) {
                    image.pixels.iter_mut().for_each(|pixel| pixel[3] = u8::MAX);
                }
                let tiles = (image.width / PICTURE_SIDE).clamp(1, MOST_TILES);
                let picture = Picture {
                    first: *layers,
                    tiles,
                    light: name.starts_with(LIGHT),
                };
                // Light adds only as much as its picture shows, none where it is see-through, as
                // round the triangle of the hourglass's and the pointer's pictures: the backend
                // weighs each texel by its alpha once, as GAME.EXE blends a picture with one.
                for (across, down) in (0..tiles * tiles).map(|n| (n % tiles, n / tiles)) {
                    pictures.extend(tile(&image, tiles, (across, down)));
                }
                *layers += tiles * tiles;
                picture
            })
        });
        scene.pictures.push(*picture);
    }
    scene.flat = model
        .objects
        .iter()
        .find(|object| object.name.eq_ignore_ascii_case(FLAT_SCREEN))
        .and_then(|screen| {
            screen
                .vertices
                .iter()
                .map(|v| v.position[1])
                .reduce(f32::max)
        });
    for (object, above) in roots {
        gather(object, &above, Some(None), &model.slides, &mut scene);
    }
    (!scene.still.is_empty() || !scene.moving.is_empty()).then_some(scene)
}

/// One of the squares a picture is cut into, `PICTURE_SIDE` wide, as the backend takes it.
fn tile(image: &Image, tiles: usize, (across, down): (usize, usize)) -> Vec<u8> {
    let side = PICTURE_SIDE * tiles;
    let mut bytes = Vec::with_capacity(PICTURE_SIDE * PICTURE_SIDE * 4);
    for y in 0..PICTURE_SIDE {
        for x in 0..PICTURE_SIDE {
            let from_x = (across * PICTURE_SIDE + x) * image.width / side;
            let from_y = (down * PICTURE_SIDE + y) * image.height / side;
            bytes.extend(image.pixels[from_y * image.width + from_x]);
        }
    }
    bytes
}

/// Adds an object's faces to the scene, and those of what sits in it: where they stand if
/// nothing moves them, or else as a moving part of their own. `above` places it in the moving
/// part it sits `within`, if it does, or else in the scene; if `within` is not given at all,
/// what sits in a moving part stands where the part's own transform puts it.
fn gather(
    object: &Object,
    above: &[[f32; 4]; 4],
    within: Option<Option<usize>>,
    slides: &[xbf::Slide],
    scene: &mut Scene,
) {
    let mut world = times(&affine(&object.transform), above);
    let mut within = within;
    let inside = within.flatten();
    let slide = slides
        .iter()
        .find(|slide| slide.part == object.name)
        .map_or([0.0; 2], |slide| slide.step);
    let mut faces = Vec::new();
    if !object.name.starts_with(MARKER) {
        let shell = shell_middle(object);
        faces.extend(object.faces.iter().filter_map(|face| {
            let picture = face.texture?;
            scene.pictures.get(picture)?.as_ref()?;
            let corner = |n: usize| object.vertices.get(face.corners[n]).map(|v| v.position);
            Some(Face {
                corners: [corner(0)?, corner(1)?, corner(2)?],
                uv: face.uv,
                picture,
                slide,
                shell,
            })
        }));
    }
    let animation = object.animation.as_ref().filter(|a| a.frames.len() > 1);
    if let Some(animation) = animation {
        scene.moving.push(Moving {
            faces,
            animation: Some(animation.clone()),
            above: *above,
            within: inside,
        });
        // What sits in it moves with it.
        if within.is_some() {
            (world, within) = (IDENTITY, Some(Some(scene.moving.len() - 1)));
        }
    } else if inside.is_some() {
        if !faces.is_empty() {
            scene.moving.push(Moving {
                faces,
                animation: None,
                above: world,
                within: inside,
            });
        }
    } else {
        scene.still.extend(faces.into_iter().map(|face| Face {
            corners: face.corners.map(|corner| point(&world, corner)),
            shell: face.shell.map(|middle| point(&world, middle)),
            ..face
        }));
    }
    for child in &object.children {
        gather(child, &world, within, slides, scene);
    }
}

/// The middle of the sphere a part lies on, if it is a round shell or a piece of one, all its
/// corners about as far from it: Arrakis, and the cap of clouds just over it.
fn shell_middle(object: &Object) -> Option<[f32; 3]> {
    /// The fewest corners a shell has, and how much nearer or farther any may be, as a share.
    const LEAST: usize = 20;
    const ROUND: f64 = 0.03;
    if object.vertices.len() < LEAST {
        return None;
    }
    // The sphere that fits best: where x² + y² + z² = 2ax + 2by + 2cz + d over the corners,
    // solved for its middle (a, b, c) by least squares.
    let mut sums = [[0.0f64; 5]; 4];
    for vertex in &object.vertices {
        let [x, y, z] = vertex.position.map(f64::from);
        let row = [2.0 * x, 2.0 * y, 2.0 * z, 1.0];
        for i in 0..4 {
            for j in 0..4 {
                sums[i][j] += row[i] * row[j];
            }
            sums[i][4] += row[i] * (x * x + y * y + z * z);
        }
    }
    for column in 0..4 {
        let pivot =
            (column..4).max_by(|&a, &b| sums[a][column].abs().total_cmp(&sums[b][column].abs()))?;
        sums.swap(column, pivot);
        if sums[column][column].abs() < f64::EPSILON {
            return None;
        }
        for row in (0..4).filter(|&row| row != column) {
            let share = sums[row][column] / sums[column][column];
            for k in column..5 {
                sums[row][k] -= share * sums[column][k];
            }
        }
    }
    let middle: [f64; 3] = std::array::from_fn(|i| sums[i][4] / sums[i][i]);
    let (near, far) = object
        .vertices
        .iter()
        .map(|vertex| {
            (0..3)
                .map(|i| (f64::from(vertex.position[i]) - middle[i]).powi(2))
                .sum::<f64>()
                .sqrt()
        })
        .fold((f64::MAX, 0.0f64), |(near, far), away| {
            (near.min(away), far.max(away))
        });
    (far > 0.0 && (far - near) / far < ROUND).then(|| middle.map(|c| c as f32))
}

/// A transform as the affine one it is: some of the original's models, its cursors among
/// them, leave rubbish where its last column has nothing but a 1 at its foot.
fn affine(transform: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut fixed = *transform;
    for (row, line) in fixed.iter_mut().enumerate() {
        line[3] = if row == 3 { 1.0 } else { 0.0 };
    }
    fixed
}

/// A scene as its front shows it: see `Scene::front`.
struct Front {
    faces: Vec<Face>,
    low: [f32; 3],
    high: [f32; 3],
    right: usize,
    up: usize,
}

/// A corner of a face on the screen, and where it is on its picture.
type Corner = ((f32, f32), [f32; 2]);

impl Scene {
    /// Draws the scene on a screen this wide and tall, as it is this many seconds on: what is
    /// farthest first. The original's 4:3 view fills the screen's height.
    pub(super) fn draw(&self, vertices: &mut Vec<Vertex>, screen: (f32, f32), time: f32) {
        self.lay_faces(vertices, screen, self.posed(time));
    }

    /// Draws the scene as `draw` does, but playing this run of its frames once and holding its
    /// last, as the original plays one of a scene's runs: a part with fewer frames than the run
    /// reaches plays on as in `draw`.
    pub(super) fn draw_run(
        &self,
        vertices: &mut Vec<Vertex>,
        screen: (f32, f32),
        time: f32,
        (first, last): (usize, usize),
    ) {
        let played = (time * FRAMES_PER_SECOND) as usize;
        let frame = first + played.min(last - first);
        let faces = self.posed_with(
            time,
            |count| {
                if count > last {
                    frame
                } else {
                    played % count.max(1)
                }
            },
            false,
        );
        self.lay_faces(vertices, screen, faces);
    }

    /// Draws the scene with each part at this frame of its own, or at its last if it has fewer,
    /// as the original sets its popups' frames.
    pub(super) fn draw_frame(&self, vertices: &mut Vec<Vertex>, screen: (f32, f32), frame: usize) {
        let faces = self.posed_at(|count| frame.min(count.saturating_sub(1)));
        self.lay_faces(vertices, screen, faces);
    }

    /// Draws it where `place` puts it, each face as bright as it faces the light from above,
    /// to the left and in front, as a unit stands lit on the new units screen.
    pub(super) fn draw_placed(
        &self,
        vertices: &mut Vec<Vertex>,
        screen: (f32, f32),
        place: &[[f32; 4]; 4],
    ) {
        let faces = self.posed(0.0).into_iter().map(|face| Face {
            corners: face.corners.map(|corner| point(place, corner)),
            ..face
        });
        self.lay_shaded(vertices, screen, faces.collect(), true);
    }

    /// Lays these faces of it on a screen this wide and tall: what is farthest first. The
    /// original's 4:3 view fills the screen's height.
    fn lay_faces(&self, vertices: &mut Vec<Vertex>, screen: (f32, f32), faces: Vec<Face>) {
        self.lay_shaded(vertices, screen, faces, false);
    }

    /// Lays faces as `lay_faces` does, and if `shaded` each as bright as it faces the light.
    fn lay_shaded(
        &self,
        vertices: &mut Vec<Vertex>,
        (width, height): (f32, f32),
        mut faces: Vec<Face>,
        shaded: bool,
    ) {
        /// Toward the light: up, to the left and toward the eye. How bright a face turned from
        /// it still is.
        const LIGHT: [f32; 3] = [-0.4, 0.6, -0.7];
        const SHADE: f32 = 0.45;
        faces.retain(|face| face.corners.iter().all(|corner| corner[2] > NEAREST));
        // Far to near: a face by its middle, and a shell's all by its nearest point, so that
        // the clouds lie over Arrakis rather than in among its faces.
        let depth = |face: &Face| match face.shell {
            Some(middle) => {
                let corner = face.corners[0];
                let radius = (0..3).map(|i| (corner[i] - middle[i]).powi(2)).sum::<f32>();
                middle[2] - radius.sqrt()
            }
            None => face.corners.iter().map(|c| c[2]).sum::<f32>() / 3.0,
        };
        faces.sort_by(|a, b| depth(b).total_cmp(&depth(a)));
        // Laid flat, its screen's height is the screen's; else the original's 4:3 view fills it.
        let (scale, depth_shrinks) = match self.flat {
            Some(half) => (height / 2.0 / half, false),
            None => (height / 2.0 / HALF_DOWN, true),
        };
        let on_screen = |[x, y, z]: [f32; 3]| {
            let z = if depth_shrinks { z } else { 1.0 };
            (width / 2.0 + x / z * scale, height / 2.0 - y / z * scale)
        };
        for face in faces {
            let Some(Some(picture)) = self.pictures.get(face.picture) else {
                continue;
            };
            let corners: [Corner; 3] =
                std::array::from_fn(|n| (on_screen(face.corners[n]), face.uv[n]));
            // Wholly off the screen to one side: not worth cutting up.
            let off = |low: bool, most: f32, of: fn(&Corner) -> f32| {
                corners
                    .iter()
                    .all(|c| if low { of(c) < 0.0 } else { of(c) > most })
            };
            if off(true, 0.0, |c| c.0.0)
                || off(false, width, |c| c.0.0)
                || off(true, 0.0, |c| c.0.1)
                || off(false, height, |c| c.0.1)
            {
                continue;
            }
            // Seen from behind: the original draws no face from its back.
            let [(a, _), (b, _), (c, _)] = corners;
            if (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1) < 0.0 {
                continue;
            }
            let tint = if shaded {
                let [a, b, c] = face.corners;
                let (u, v) = (sub(b, a), sub(c, a));
                let n = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                // Turned toward the eye, which is where the faces drawn face.
                let toward = if dot(n, a) > 0.0 { -1.0 } else { 1.0 };
                let length = dot(n, n).sqrt().max(f32::EPSILON);
                let light = dot(LIGHT, LIGHT).sqrt();
                let facing = (dot(n, LIGHT) * toward / length / light).max(0.0);
                SHADE + (1.0 - SHADE) * facing
            } else {
                1.0
            };
            lay(vertices, &corners, *picture, tint);
        }
    }
}

impl Scene {
    /// Its faces where they stand this many seconds on.
    fn posed(&self, time: f32) -> Vec<Face> {
        self.posed_staying(time, false)
    }

    /// As `posed`, but if it `stays`, each part only turns where it ends its animation: the
    /// sidebar's tab symbols' runs also carry them from their tabs to its middle and back.
    fn posed_staying(&self, time: f32, stays: bool) -> Vec<Face> {
        let frame = (time * FRAMES_PER_SECOND) as usize;
        self.posed_with(time, |count| frame % count.max(1), stays)
    }

    /// Its faces this many seconds on, each part at the frame `frame` picks of its frames.
    fn posed_with(&self, time: f32, frame: impl Fn(usize) -> usize, stays: bool) -> Vec<Face> {
        let frames = time * FRAMES_PER_SECOND;
        let mut faces = self.posed_at_staying(frame, stays);
        // Only how far into its picture it has slid: a whole picture on looks the same.
        for face in &mut faces {
            let by = face.slide.map(|step| (step * frames).fract());
            face.uv = face.uv.map(|[u, v]| [u + by[0], v + by[1]]);
        }
        faces
    }

    /// Its faces where they stand at the frame `frame` picks of each part's frames.
    fn posed_at(&self, frame: impl Fn(usize) -> usize) -> Vec<Face> {
        self.posed_at_staying(frame, false)
    }

    fn posed_at_staying(&self, frame: impl Fn(usize) -> usize, stays: bool) -> Vec<Face> {
        let mut worlds: Vec<[[f32; 4]; 4]> = Vec::with_capacity(self.moving.len());
        for part in &self.moving {
            let pose = part.animation.as_ref().map_or(IDENTITY, |animation| {
                let frames = animation.frames.len();
                let mut pose = animation.at(frame(frames)).map_or(IDENTITY, affine);
                if stays {
                    let end = animation.at(frames.saturating_sub(1));
                    pose[3] = end.map_or(IDENTITY, affine)[3];
                }
                pose
            });
            let placed = times(&pose, &part.above);
            worlds.push(match part.within {
                Some(within) => times(&placed, &worlds[within]),
                None => placed,
            });
        }
        let moved = self.moving.iter().zip(worlds).flat_map(|(part, world)| {
            part.faces.iter().map(move |face| Face {
                corners: face.corners.map(|corner| point(&world, corner)),
                shell: face.shell.map(|middle| point(&world, middle)),
                ..*face
            })
        });
        self.still.iter().copied().chain(moved).collect()
    }

    /// Draws the scene as its front shows it, stretched over a box (x, y, w, h), as it is once
    /// its animation is over: seen along the axis it is flattest along, the first of the
    /// others going right and the second up.
    pub(super) fn draw_fitted(
        &self,
        vertices: &mut Vec<Vertex>,
        (x, y, w, h): (f32, f32, f32, f32),
    ) {
        let Front {
            faces,
            low,
            high,
            right,
            up,
        } = self.front();
        let span = |axis: usize| (high[axis] - low[axis]).max(SLIVER);
        for face in faces {
            let Some(Some(picture)) = self.pictures.get(face.picture) else {
                continue;
            };
            let corners: [Corner; 3] = std::array::from_fn(|n| {
                let corner = face.corners[n];
                let at = (
                    x + (corner[right] - low[right]) / span(right) * w,
                    y + (high[up] - corner[up]) / span(up) * h,
                );
                (at, face.uv[n])
            });
            lay(vertices, &corners, *picture, 1.0);
        }
    }

    /// Draws the scene as its front shows it, as big as fits a square `size` wide with its
    /// middle at `at`, keeping its shape, its colors times `tint`: as the sidebar's symbols are
    /// drawn on its buttons.
    pub(super) fn draw_icon(
        &self,
        vertices: &mut Vec<Vertex>,
        (cx, cy): (f32, f32),
        size: f32,
        tint: f32,
    ) {
        self.draw_icon_at(vertices, (cx, cy), size, tint, None);
    }

    /// As `draw_icon`, but posed this many seconds into its animation, if it is given one: as
    /// the sidebar's tab symbols turn, each where it stands at the end. It is fitted as it
    /// stands then, so that it keeps its place and size as it turns.
    pub(super) fn draw_icon_at(
        &self,
        vertices: &mut Vec<Vertex>,
        (cx, cy): (f32, f32),
        size: f32,
        tint: f32,
        time: Option<f32>,
    ) {
        // Seen as the sidebar's camera sees it, along its depth.
        let Front {
            faces, low, high, ..
        } = self.front();
        let faces = time.map_or(faces, |time| self.posed_staying(time, true));
        let (right, up) = (0, 1);
        let (wide, tall) = (
            (high[right] - low[right]).max(SLIVER),
            (high[up] - low[up]).max(SLIVER),
        );
        let fit = size / wide.max(tall);
        for face in faces {
            let Some(Some(picture)) = self.pictures.get(face.picture) else {
                continue;
            };
            let corners: [Corner; 3] = std::array::from_fn(|n| {
                let corner = face.corners[n];
                let middle = |axis: usize| (low[axis] + high[axis]) / 2.0;
                // In the disc's left-handed space, x runs to the left as its camera sees it.
                let at = (
                    cx - (corner[right] - middle(right)) * fit,
                    cy - (corner[up] - middle(up)) * fit,
                );
                (at, face.uv[n])
            });
            lay(vertices, &corners, *picture, tint);
        }
    }

    /// Its faces where it has come to at the end of its animation, as the sidebar has slid
    /// in, with how far they reach each way, and which ways go right and up as its front
    /// shows it: seen along the axis it is flattest along.
    fn front(&self) -> Front {
        let faces = self.posed_at(|frames| frames.saturating_sub(1));
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for corner in faces.iter().flat_map(|face| face.corners) {
            for axis in 0..3 {
                low[axis] = low[axis].min(corner[axis]);
                high[axis] = high[axis].max(corner[axis]);
            }
        }
        let span = |axis: usize| (high[axis] - low[axis]).max(SLIVER);
        let flattest = (0..3)
            .min_by(|&a, &b| span(a).total_cmp(&span(b)))
            .unwrap_or(0);
        let [right, up] = match flattest {
            0 => [1, 2],
            1 => [0, 2],
            _ => [0, 1],
        };
        Front {
            faces,
            low,
            high,
            right,
            up,
        }
    }

    /// Draws the scene flat, its middle at `at` and `scale` pixels to its unit, as it is this
    /// many seconds on. The original's cursors are such scenes: most lie on the ground and are
    /// seen from above, what stands highest last, tipped `tilt` radians towards the viewer
    /// about their across so that what turns over end to end, as the hourglass does, is seen
    /// to; one that stands up, `STANDING` times as tall as it is deep, is seen from its front.
    pub(super) fn draw_tilted(
        &self,
        vertices: &mut Vec<Vertex>,
        (x, y): (f32, f32),
        scale: f32,
        time: f32,
        tilt: f32,
    ) {
        let (sin, cos) = tilt.sin_cos();
        let tilted = |mut faces: Vec<Face>| {
            for face in &mut faces {
                face.corners = face
                    .corners
                    .map(|[cx, cy, cz]| [cx, cy * cos - cz * sin, cy * sin + cz * cos]);
            }
            faces
        };
        let mut faces = tilted(self.posed(time));
        // Whether it stands is told by how it starts, not by where its animation has turned
        // it: the hourglass turning over end to end would otherwise be seen from above and
        // from its front by turns, snapping between them.
        let first = tilted(self.posed_at(|_| 0));
        let span = |axis: usize| {
            let along = first.iter().flat_map(|face| face.corners.map(|c| c[axis]));
            let (low, high) = along.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
            high - low
        };
        let (deep, near) = if span(1) > STANDING * span(2) {
            (1, 2)
        } else {
            (2, 1)
        };
        let nearness = |face: &Face| {
            face.corners
                .iter()
                .map(|c| c[near])
                .fold(f32::MIN, f32::max)
        };
        faces.sort_by(|a, b| nearness(a).total_cmp(&nearness(b)));
        let down = if deep == 1 { -1.0 } else { 1.0 };
        // Lying down, it is seen from above in the disc's left-handed space, its x running
        // to the left on the screen; standing, from its front, its x to the right.
        let across = if deep == 1 { 1.0 } else { -1.0 };
        for face in faces {
            let Some(Some(picture)) = self.pictures.get(face.picture) else {
                continue;
            };
            let corners: [Corner; 3] = std::array::from_fn(|n| {
                let corner = face.corners[n];
                let at = (
                    x + corner[0] * scale * across,
                    y + corner[deep] * scale * down,
                );
                (at, face.uv[n])
            });
            lay(vertices, &corners, *picture, 1.0);
        }
    }
}

/// Lays a triangle on the screen with its picture, cut along the edges of the picture's
/// tiles, each piece shown with its own tile.
fn lay(vertices: &mut Vec<Vertex>, corners: &[Corner; 3], picture: Picture, tint: f32) {
    let tiles = picture.tiles as f32;
    // In tiles, from a whole picture's top left: a picture repeats past its edges.
    let least = |n: usize| {
        corners
            .iter()
            .map(|c| c.1[n])
            .fold(f32::MAX, f32::min)
            .floor()
    };
    let shift = [least(0), least(1)];
    let in_tiles: Vec<Corner> = corners
        .iter()
        .map(|&(at, uv)| (at, [(uv[0] - shift[0]) * tiles, (uv[1] - shift[1]) * tiles]))
        .collect();
    let reach = |n: usize| {
        let most = in_tiles.iter().map(|c| c.1[n]).fold(0.0, f32::max);
        (most.ceil() as usize).clamp(1, picture.tiles * 4)
    };
    for down in 0..reach(1) {
        for across in 0..reach(0) {
            let (left, top) = (across as f32, down as f32);
            let mut piece = in_tiles.clone();
            for (axis, edge, keep_above) in [
                (0, left, true),
                (0, left + 1.0, false),
                (1, top, true),
                (1, top + 1.0, false),
            ] {
                piece = cut(&piece, axis, edge, keep_above);
            }
            let layer =
                picture.first + (down % picture.tiles) * picture.tiles + across % picture.tiles;
            let corner = |&(at, uv): &Corner| {
                let (u, v) = (uv[0] - left, uv[1] - top);
                if picture.light {
                    Vertex {
                        u,
                        v,
                        layer: layer as f32,
                        ..Vertex::premultiplied(at, [tint, tint, tint, 0.0])
                    }
                } else {
                    Vertex {
                        r: tint,
                        g: tint,
                        b: tint,
                        ..Vertex::pictured(at, (u, v), layer)
                    }
                }
            };
            for n in 1..piece.len().saturating_sub(1) {
                let [a, b, c] = [piece[0].0, piece[n].0, piece[n + 1].0];
                // A piece that only touches the tile covers nothing.
                if ((b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1)).abs() > SLIVER {
                    vertices.extend([&piece[0], &piece[n], &piece[n + 1]].map(corner));
                }
            }
        }
    }
}

/// What is left of a shape on one side of a line across its picture: where its `axis`th
/// place on the picture is at least `edge`, or at most.
fn cut(shape: &[Corner], axis: usize, edge: f32, keep_above: bool) -> Vec<Corner> {
    let inside = |corner: &Corner| {
        if keep_above {
            corner.1[axis] >= edge
        } else {
            corner.1[axis] <= edge
        }
    };
    let mut kept = Vec::with_capacity(shape.len() + 1);
    for (n, from) in shape.iter().enumerate() {
        let to = &shape[(n + 1) % shape.len()];
        if inside(from) {
            kept.push(*from);
        }
        if inside(from) != inside(to) {
            let share = (edge - from.1[axis]) / (to.1[axis] - from.1[axis]);
            let between = |a: f32, b: f32| a + (b - a) * share;
            kept.push((
                (between(from.0.0, to.0.0), between(from.0.1, to.0.1)),
                [between(from.1[0], to.1[0]), between(from.1[1], to.1[1])],
            ));
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle_over_four_tiles_is_cut_into_a_piece_for_each() {
        let picture = Picture {
            first: 10,
            tiles: 2,
            light: false,
        };
        // A right triangle over the whole picture's top left half.
        let corners = [
            ((0.0, 0.0), [0.0, 0.0]),
            ((100.0, 0.0), [1.0, 0.0]),
            ((0.0, 100.0), [0.0, 1.0]),
        ];
        let mut vertices = Vec::new();
        lay(&mut vertices, &corners, picture, 1.0);
        let layers: std::collections::BTreeSet<usize> =
            vertices.iter().map(|v| v.layer as usize).collect();
        assert_eq!(layers.into_iter().collect::<Vec<_>>(), [10, 11, 12]);
        assert!(vertices.iter().all(|v| (0.0..=1.0).contains(&v.u)));
        assert!(vertices.iter().all(|v| (0.0..=1.0).contains(&v.v)));
        // Together the pieces cover what the triangle does.
        let area: f32 = vertices
            .chunks(3)
            .map(|t| {
                ((t[1].x - t[0].x) * (t[2].y - t[0].y) - (t[2].x - t[0].x) * (t[1].y - t[0].y))
                    .abs()
                    / 2.0
            })
            .sum();
        assert!((area - 5000.0).abs() < 1.0, "{area}");
    }

    #[test]
    fn light_adds_to_what_is_behind_it_and_a_picture_repeats_past_its_edges() {
        let glow = Picture {
            first: 3,
            tiles: 1,
            light: true,
        };
        let corners = [
            ((0.0, 0.0), [1.25, 2.0]),
            ((10.0, 0.0), [1.75, 2.0]),
            ((0.0, 10.0), [1.25, 2.5]),
        ];
        let mut vertices = Vec::new();
        lay(&mut vertices, &corners, glow, 1.0);
        assert_eq!(vertices.len(), 3);
        assert!(vertices.iter().all(|v| v.a == 0.0 && v.layer == 3.0));
        assert_eq!((vertices[0].u, vertices[0].v), (0.25, 0.0));
    }

    #[test]
    fn a_parts_picture_slides_over_it_by_its_step_each_frame() {
        let face = Face {
            corners: [[0.0, 0.0, 10.0], [1.0, 0.0, 10.0], [0.0, 1.0, 10.0]],
            uv: [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            picture: 0,
            slide: [0.004, 0.0],
            shell: None,
        };
        let scene = Scene {
            still: vec![face],
            ..Scene::default()
        };
        let at = |seconds: f32| scene.posed(seconds)[0].uv[0][0];
        assert_eq!(at(0.0), 0.0);
        assert!((at(2.0) - 0.004 * 2.0 * FRAMES_PER_SECOND).abs() < 1e-5);
    }

    #[test]
    fn a_cap_lying_on_a_sphere_is_found_round_about_the_spheres_middle() {
        // A cap of corners on a sphere of 320 about (0, 0, 2600), only on its near side.
        let mut object = Object {
            name: "cloud".into(),
            transform: IDENTITY,
            animation: None,
            bending: None,
            vertices: Vec::new(),
            faces: Vec::new(),
            children: Vec::new(),
        };
        for ring in 0..6 {
            let down = 0.2 + ring as f32 * 0.2;
            for step in 0..8 {
                let round = step as f32 * std::f32::consts::TAU / 8.0;
                let position = [
                    320.0 * down.sin() * round.cos(),
                    320.0 * down.sin() * round.sin(),
                    2600.0 - 320.0 * down.cos(),
                ];
                object.vertices.push(xbf::Vertex {
                    position,
                    normal: [0.0, 0.0, -1.0],
                });
            }
        }
        let middle = shell_middle(&object).unwrap();
        assert!((middle[2] - 2600.0).abs() < 1.0, "{middle:?}");
        object.vertices[0].position[2] -= 100.0;
        assert_eq!(shell_middle(&object), None, "no longer round");
    }

    #[test]
    fn what_sits_in_a_moving_part_moves_with_it_as_the_progress_popup_opens() {
        let part = |name: &str, transform, animation, faces: bool| Object {
            name: name.into(),
            transform,
            animation,
            bending: None,
            vertices: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
                .map(|position| xbf::Vertex {
                    position,
                    normal: [0.0, 0.0, -1.0],
                })
                .to_vec(),
            faces: faces
                .then_some(xbf::Face {
                    corners: [0, 1, 2],
                    texture: Some(0),
                    uv: [[0.0; 2]; 3],
                })
                .into_iter()
                .collect(),
            children: Vec::new(),
        };
        let scaled = |by: f32, z: f32| {
            let mut pose = IDENTITY;
            pose[0][0] = by;
            pose[3] = [0.0, 0.0, z, 1.0];
            pose
        };
        // A backdrop opening out across from nothing, with a box sitting 100 right of its
        // middle and 10 nearer, as the popup's insides sit in its `black`.
        let opening = Animation {
            poses: vec![scaled(0.0, 60.0), scaled(1.0, 60.0)],
            frames: vec![0, 1],
        };
        let mut inside = IDENTITY;
        inside[3] = [100.0, 0.0, -10.0, 1.0];
        let mut backdrop = part("black", scaled(0.0, 60.0), Some(opening), true);
        backdrop.children.push(part("box", inside, None, true));
        let mut scene = Scene {
            pictures: vec![Some(Picture {
                first: 0,
                tiles: 1,
                light: false,
            })],
            ..Scene::default()
        };
        gather(&backdrop, &IDENTITY, Some(None), &[], &mut scene);
        assert!(scene.still.is_empty(), "the box moves with the backdrop");
        let boxed = |frame: usize| scene.posed_at(|_| frame)[1].corners;
        assert_eq!(
            boxed(0)[1],
            [0.0, 0.0, 50.0],
            "shut, all across lies at its middle"
        );
        assert_eq!(boxed(1)[1], [101.0, 0.0, 50.0], "open");
    }

    #[test]
    fn rubbish_in_a_transforms_last_column_is_taken_as_the_affine_one_it_is() {
        let mut transform = IDENTITY;
        transform[3] = [5.0, 6.0, 7.0, -107_374_180.0];
        transform[0][3] = 3.0;
        let fixed = affine(&transform);
        assert_eq!(fixed[3], [5.0, 6.0, 7.0, 1.0]);
        assert_eq!(fixed[0][3], 0.0);
        let world = times(&fixed, &fixed);
        assert_eq!(point(&world, [0.0; 3]), [10.0, 12.0, 14.0]);
    }
}
