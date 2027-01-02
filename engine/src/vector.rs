//! Small 3D maths helpers: a point or direction, and a 4 by 4 matrix.

use std::ops::{Add, Mul, Neg, Sub};

/// Lengths below this are treated as zero, to avoid dividing by nothing.
const TINY_LENGTH: f32 = 1e-12;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// A short way to write a Vec3.
pub fn vec3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };

    pub fn dot(self, other: Vec3) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Vec3) -> Vec3 {
        vec3(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// The same direction with a length of 1. A zero vector stays zero.
    pub fn normalized(self) -> Vec3 {
        let length = self.length();
        if length < TINY_LENGTH {
            return Vec3::ZERO;
        }
        self * (1.0 / length)
    }

    pub fn min(self, other: Vec3) -> Vec3 {
        vec3(self.x.min(other.x), self.y.min(other.y), self.z.min(other.z))
    }

    pub fn max(self, other: Vec3) -> Vec3 {
        vec3(self.x.max(other.x), self.y.max(other.y), self.z.max(other.z))
    }

    /// Moves part of the way to another point. 0 stays here, 1 goes all the way.
    pub fn toward(self, other: Vec3, amount: f32) -> Vec3 {
        self + (other - self) * amount
    }

    /// The mirror image across the X axis.
    pub fn mirrored_x(self) -> Vec3 {
        vec3(-self.x, self.y, self.z)
    }

    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    /// Any direction at a right angle to this one.
    pub fn any_perpendicular(self) -> Vec3 {
        let helper = if self.z.abs() < 0.9 { vec3(0.0, 0.0, 1.0) } else { vec3(1.0, 0.0, 0.0) };
        helper.cross(self).normalized()
    }

    /// Turns this vector around an axis that has a length of 1.
    pub fn rotated_around(self, axis: Vec3, angle_radians: f32) -> Vec3 {
        let cosine = angle_radians.cos();
        let sine = angle_radians.sin();
        let along_axis = axis * (axis.dot(self) * (1.0 - cosine));
        self * cosine + axis.cross(self) * sine + along_axis
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, other: Vec3) -> Vec3 {
        vec3(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, other: Vec3) -> Vec3 {
        vec3(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Vec3;
    fn mul(self, amount: f32) -> Vec3 {
        vec3(self.x * amount, self.y * amount, self.z * amount)
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        self * -1.0
    }
}

/// A 4 by 4 matrix stored column by column, which is what graphics cards expect.
#[derive(Clone, Copy, Debug)]
pub struct Matrix {
    pub values: [f32; 16],
}

impl Matrix {
    pub fn from_columns(x: Vec3, y: Vec3, z: Vec3, origin: Vec3) -> Matrix {
        Matrix {
            values: [
                x.x, x.y, x.z, 0.0, y.x, y.y, y.z, 0.0, z.x, z.y, z.z, 0.0, origin.x, origin.y,
                origin.z, 1.0,
            ],
        }
    }

    pub fn multiply(&self, other: &Matrix) -> Matrix {
        let mut values = [0.0; 16];
        for column in 0..4 {
            for row in 0..4 {
                let mut sum = 0.0;
                for step in 0..4 {
                    sum += self.values[step * 4 + row] * other.values[column * 4 + step];
                }
                values[column * 4 + row] = sum;
            }
        }
        Matrix { values }
    }
}

/// Where a part sits in the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub position: Vec3,
    pub rotation_degrees: Vec3,
    pub scale: Vec3,
}

impl Default for Placement {
    fn default() -> Placement {
        Placement {
            position: Vec3::ZERO,
            rotation_degrees: Vec3::ZERO,
            scale: vec3(1.0, 1.0, 1.0),
        }
    }
}

impl Placement {
    /// The directions that the part's own X, Y and Z axes point in.
    pub fn axes(&self) -> [Vec3; 3] {
        let turn = |vector: Vec3| {
            let after_x = vector.rotated_around(vec3(1.0, 0.0, 0.0), self.rotation_degrees.x.to_radians());
            let after_y = after_x.rotated_around(vec3(0.0, 1.0, 0.0), self.rotation_degrees.y.to_radians());
            after_y.rotated_around(vec3(0.0, 0.0, 1.0), self.rotation_degrees.z.to_radians())
        };
        [turn(vec3(1.0, 0.0, 0.0)), turn(vec3(0.0, 1.0, 0.0)), turn(vec3(0.0, 0.0, 1.0))]
    }

    /// Works out the axes once, so many points can be converted quickly.
    pub fn converter(&self) -> PlacementConverter {
        PlacementConverter { axes: self.axes(), position: self.position, scale: self.scale }
    }

    /// Turns the part around a place in the scene. The axis must have a length of 1.
    pub fn turned_around(&self, pivot: Vec3, axis: Vec3, radians: f32) -> Placement {
        let axes = self.axes().map(|direction| direction.rotated_around(axis, radians));
        Placement {
            position: pivot + (self.position - pivot).rotated_around(axis, radians),
            rotation_degrees: rotation_from_axes(&axes),
            scale: self.scale,
        }
    }

    /// The placement as the four columns of a matrix, the way most 3D files store it.
    pub fn matrix_columns(&self) -> [[f32; 4]; 4] {
        let [x, y, z] = self.axes();
        let x = x * self.scale.x;
        let y = y * self.scale.y;
        let z = z * self.scale.z;
        let position = self.position;
        [
            [x.x, x.y, x.z, 0.0],
            [y.x, y.y, y.z, 0.0],
            [z.x, z.y, z.z, 0.0],
            [position.x, position.y, position.z, 1.0],
        ]
    }

    pub fn average_scale(&self) -> f32 {
        (self.scale.x.abs() + self.scale.y.abs() + self.scale.z.abs()) / 3.0
    }
}

/// Finds the X, Y and Z rotation that gives these axes. The opposite of `axes`.
fn rotation_from_axes(axes: &[Vec3; 3]) -> Vec3 {
    // Tilted straight up or down, X and Z turn the same way. Z is then left at 0.
    const ALMOST_STRAIGHT: f32 = 0.99999;
    let [x, y, z] = *axes;
    let is_straight = x.z.abs() > ALMOST_STRAIGHT;
    let turn_y = (-x.z).clamp(-1.0, 1.0).asin();
    let (turn_x, turn_z) = if is_straight { ((-z.y).atan2(y.y), 0.0) } else { (y.z.atan2(z.z), x.y.atan2(x.x)) };
    vec3(tidy_degrees(turn_x), tidy_degrees(turn_y), tidy_degrees(turn_z))
}

/// Removes tiny rounding errors, so a quarter turn shows as 90 and not 89.99999.
fn tidy_degrees(radians: f32) -> f32 {
    const STEPS_PER_DEGREE: f32 = 1000.0;
    let rounded = (radians.to_degrees() * STEPS_PER_DEGREE).round() / STEPS_PER_DEGREE;
    // Adding zero turns -0 into 0.
    rounded + 0.0
}

/// Converts points between a part's own space and the scene.
pub struct PlacementConverter {
    axes: [Vec3; 3],
    position: Vec3,
    scale: Vec3,
}

impl PlacementConverter {
    pub fn direction_to_scene(&self, direction: Vec3) -> Vec3 {
        self.axes[0] * (direction.x * self.scale.x)
            + self.axes[1] * (direction.y * self.scale.y)
            + self.axes[2] * (direction.z * self.scale.z)
    }

    pub fn point_to_scene(&self, point: Vec3) -> Vec3 {
        self.direction_to_scene(point) + self.position
    }

    /// Surface normals need the opposite scaling to points, or they would
    /// lean the wrong way on a stretched part.
    pub fn normal_to_scene(&self, normal: Vec3) -> Vec3 {
        let turned = self.axes[0] * (normal.x / self.scale.x)
            + self.axes[1] * (normal.y / self.scale.y)
            + self.axes[2] * (normal.z / self.scale.z);
        turned.normalized()
    }

    pub fn direction_to_part(&self, direction: Vec3) -> Vec3 {
        vec3(
            self.axes[0].dot(direction) / self.scale.x,
            self.axes[1].dot(direction) / self.scale.y,
            self.axes[2].dot(direction) / self.scale.z,
        )
    }

    pub fn point_to_part(&self, point: Vec3) -> Vec3 {
        self.direction_to_part(point - self.position)
    }
}
