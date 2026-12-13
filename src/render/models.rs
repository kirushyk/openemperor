//! What the original's models are made into triangles with: the place each stands in, and who
//! looks at it. Faces that neither the camera nor the sun can see are left out as they are made.

use super::{Canvas, cross, offset, unit_vector};
use crate::platform::WorldVertex;
use crate::units::Unit;

/// What a surface is made of: its color, and how much it shines, from 0 for none through paint
/// to 1 for bare polished metal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub color: [f32; 3],
    pub shine: f32,
}

/// What looks at the faces being made: the camera, from where it is, and whether its mirror
/// image under the water does too. The sun always does, for the shadows. With no camera, the
/// model only casts a shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Watchers {
    pub eye: [f32; 3],
    /// The way to the sun.
    pub sun: [f32; 3],
    pub camera: bool,
    pub mirrored: bool,
}

impl Watchers {
    /// Whether any of them sees the face of a triangle with these corners and normals. A little
    /// past edge-on still counts, for faces whose corner normals bend around a round part.
    fn see(&self, points: &[[f32; 3]; 3], normals: &[[f32; 3]; 3]) -> bool {
        let [x, y, z] = self.eye;
        facing(points, normals, self.sun, false)
            || self.camera
                && (facing(points, normals, self.eye, true)
                    || self.mirrored && facing(points, normals, [x, -y, z], true))
    }

    /// Whether the camera, or its mirror image, sees the front of a triangle with these
    /// corners and normals. With no camera, nothing is seen to be hidden.
    fn see_front(&self, points: &[[f32; 3]; 3], normals: &[[f32; 3]; 3]) -> bool {
        let [x, y, z] = self.eye;
        !self.camera
            || facing(points, normals, self.eye, true)
            || self.mirrored && facing(points, normals, [x, -y, z], true)
    }
}

/// Whether a triangle with these corners and normals faces toward a point, or toward a way
/// if `point` is false, a little past edge-on still counting.
fn facing(points: &[[f32; 3]; 3], normals: &[[f32; 3]; 3], to: [f32; 3], point: bool) -> bool {
    const SLACK: f32 = -0.05;
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let [n0, n1, n2] = *normals;
    let normal = unit_vector(offset(offset(n0, n1, 1.0), n2, 1.0));
    if !point {
        return dot(normal, to) > SLACK;
    }
    let [p0, p1, p2] = *points;
    let middle = offset(offset(p0, p1, 1.0), p2, 1.0).map(|c| c / 3.0);
    dot(normal, unit_vector(offset(to, middle, -1.0))) > SLACK
}

impl Watchers {
    /// Whether the camera looks at the back of a triangle with these corners and normals.
    fn sees_back(&self, points: &[[f32; 3]; 3], normals: &[[f32; 3]; 3]) -> bool {
        self.camera && !facing(points, normals, self.eye, true)
    }
}

/// Where a model stands and which way it faces: its origin in the world, and the world ways of
/// its own along (to its nose), up and across (to its right).
#[derive(Clone, Copy, Debug)]
pub struct Place {
    origin: [f32; 3],
    along: [f32; 3],
    up: [f32; 3],
    across: [f32; 3],
}

impl Place {
    /// Standing on the ground under the unit, turned to its heading and lying as it leans along
    /// the slope.
    pub(super) fn level(unit: &Unit) -> Self {
        let [nose_up, right_down] = unit.lean;
        Place::turned([unit.x, unit.y, unit.z], unit.heading)
            .pitched([0.0; 3], nose_up)
            .banked(right_down)
    }

    /// Standing at a point, level, turned to a heading.
    pub(super) fn turned(origin: [f32; 3], heading: f32) -> Self {
        let (sin, cos) = heading.sin_cos();
        Place {
            origin,
            along: [cos, 0.0, sin],
            up: [0.0, 1.0, 0.0],
            across: [-sin, 0.0, cos],
        }
    }

    /// At a point, its own ways [along, up, across] these in the world.
    pub(super) fn oriented(origin: [f32; 3], [along, up, across]: [[f32; 3]; 3]) -> Self {
        Place {
            origin,
            along,
            up,
            across,
        }
    }

    /// Where the unit is up in the air, leaning with it into its turns.
    pub(super) fn flying(unit: &Unit) -> Self {
        let mut place = Place::level(unit);
        place.origin[1] += unit.altitude;
        if unit.role.lands() {
            place.origin[1] += crate::units::AIRCRAFT_HEIGHT_OFFSET;
        }
        place.banked(unit.bank)
    }

    /// The same place rolled about its length by an angle, its right side down.
    fn banked(self, angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        let (right, up) = (self.across, self.up);
        Place {
            across: [0, 1, 2].map(|i| right[i] * cos - up[i] * sin),
            up: [0, 1, 2].map(|i| right[i] * sin + up[i] * cos),
            ..self
        }
    }

    /// A surface's normal given as [along, up, across], in the world: still at right angles to
    /// the surface however the place is stretched.
    pub(super) fn normal(&self, [a, u, c]: [f32; 3]) -> [f32; 3] {
        let (along, up, across) = (self.along, self.up, self.across);
        let (to_along, to_up, to_across) =
            (cross(up, across), cross(across, along), cross(along, up));
        // A mirrored place turns the faces inside out, and these back with them.
        let turned = (0..3).map(|i| along[i] * to_along[i]).sum::<f32>().signum();
        unit_vector([0, 1, 2].map(|i| (to_along[i] * a + to_up[i] * u + to_across[i] * c) * turned))
    }

    /// A point given as [along, up, across] from the origin, in the world.
    pub fn point(&self, point: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = self.way(point);
        [self.origin[0] + x, self.origin[1] + y, self.origin[2] + z]
    }

    /// A way given as [along, up, across], in the world. Spelled out, as it is made for every
    /// corner of every model.
    pub fn way(&self, [a, u, c]: [f32; 3]) -> [f32; 3] {
        let (along, up, across) = (self.along, self.up, self.across);
        [
            along[0] * a + up[0] * u + across[0] * c,
            along[1] * a + up[1] * u + across[1] * c,
            along[2] * a + up[2] * u + across[2] * c,
        ]
    }

    /// The same place turned about its own up by an angle, the way a unit turns.
    pub(super) fn yawed(self, angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        let (along, across) = (self.along, self.across);
        Place {
            along: [0, 1, 2].map(|i| along[i] * cos + across[i] * sin),
            across: [0, 1, 2].map(|i| across[i] * cos - along[i] * sin),
            ..self
        }
    }

    /// The same place with its origin moved by [along, up, across].
    pub(super) fn moved(self, by: [f32; 3]) -> Self {
        Place {
            origin: self.point(by),
            ..self
        }
    }

    /// The same place pitched nose up by an angle about an axis across it through a point given
    /// as [along, up, across], which stays where it was.
    pub(super) fn pitched(self, about: [f32; 3], angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        let along = [0, 1, 2].map(|i| self.along[i] * cos + self.up[i] * sin);
        let up = [0, 1, 2].map(|i| self.up[i] * cos - self.along[i] * sin);
        let [a, u, _] = about;
        let pivot = self.point(about);
        Place {
            origin: [0, 1, 2].map(|i| pivot[i] - along[i] * a - up[i] * u),
            along,
            up,
            ..self
        }
    }
}

/// Makes a model's triangles, into the canvas's solid objects.
pub struct Model<'a> {
    out: &'a mut Vec<WorldVertex>,
    watchers: Option<Watchers>,
    place: Place,
}

impl<'a> Model<'a> {
    pub fn new(canvas: &'a mut Canvas, place: Place) -> Self {
        Model {
            out: &mut canvas.objects,
            watchers: canvas.watchers,
            place,
        }
    }

    /// The same model, made from another place for a while.
    pub(super) fn at(&mut self, place: Place) -> Model<'_> {
        Model {
            out: self.out,
            watchers: self.watchers,
            place,
        }
    }

    /// Whether the front of a triangle of the model, with these corners and normals, is seen, as
    /// it must be for one that shows only its front. With no one watching, it is.
    pub(super) fn sees_front(&self, points: [[f32; 3]; 3], normals: [[f32; 3]; 3]) -> bool {
        let points = points.map(|p| self.place.point(p));
        let normals = normals.map(|n| self.place.normal(n));
        self.watchers.is_none_or(|w| w.see_front(&points, &normals))
    }

    /// A triangle painted with a picture, where each corner is on it, with the house color for
    /// its house parts; `paint` for a backend that does not paint with pictures. One that is
    /// `two_sided`, as what can be seen through is, shows its back too, lit as its front.
    pub(super) fn pictured(
        &mut self,
        points: [[f32; 3]; 3],
        normals: [[f32; 3]; 3],
        paint: Paint,
        picture: [[f32; 3]; 3],
        team: [f32; 3],
        two_sided: bool,
    ) {
        let points = points.map(|p| self.place.point(p));
        let mut normals = normals.map(|n| self.place.normal(n));
        if two_sided
            && self
                .watchers
                .is_some_and(|w| w.sees_back(&points, &normals))
        {
            normals = normals.map(|n| n.map(|c| -c));
        }
        if self.watchers.is_some_and(|w| !w.see(&points, &normals)) {
            return;
        }
        self.out.extend((0..3).map(|i| {
            let [x, y, z] = points[i];
            WorldVertex {
                picture: picture[i],
                team,
                ..WorldVertex::shiny((x, y, z), normals[i], paint.color, paint.shine)
            }
        }));
    }
}
