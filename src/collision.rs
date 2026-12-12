//! A small, allocation-free kinematic collision world: axis-aligned boxes and
//! ramps ("wedges"). Written by hand instead of pulling a physics engine so the
//! game cannot hit physics-engine panics, tunnelling or solver explosions:
//! movement is sub-stepped, every value is sanitised and bodies that end up
//! inside geometry are pushed out.
use bevy::prelude::*;

pub const STEP_UP: f32 = 0.55;
pub const SNAP: f32 = 0.45;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tag {
    None,
    Lava,
    Jump,
    Boost,
    Bounce,
}

#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub min: Vec3,
    pub max: Vec3,
    /// `Some(dir)`: ramp whose surface rises along `dir` (unit X or Z axis in XZ).
    pub wedge: Option<Vec2>,
    pub tag: Tag,
    pub dir: Vec3,
    pub power: f32,
    pub active: bool,
}

impl Solid {
    pub fn boxed(min: Vec3, max: Vec3) -> Self {
        Self { min, max, wedge: None, tag: Tag::None, dir: Vec3::ZERO, power: 0.0, active: true }
    }
    pub fn ramp(min: Vec3, max: Vec3, dir: Vec2) -> Self {
        Self { wedge: Some(dir), ..Self::boxed(min, max) }
    }
    pub fn tagged(mut self, tag: Tag, dir: Vec3, power: f32) -> Self {
        self.tag = tag;
        self.dir = dir;
        self.power = power;
        self
    }
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    /// Height of the walkable top surface at (x, z).
    pub fn top_at(&self, x: f32, z: f32) -> f32 {
        let Some(d) = self.wedge else { return self.max.y };
        let along_x = d.x.abs() > 0.5;
        let (len, start, c, sign) = if along_x {
            (self.max.x - self.min.x, if d.x > 0.0 { self.min.x } else { self.max.x }, x, d.x.signum())
        } else {
            (self.max.z - self.min.z, if d.y > 0.0 { self.min.z } else { self.max.z }, z, d.y.signum())
        };
        let t = ((c - start) * sign / len.max(1e-4)).clamp(0.0, 1.0);
        self.min.y + (self.max.y - self.min.y) * t
    }

    pub fn surface_normal(&self) -> Vec3 {
        let Some(d) = self.wedge else { return Vec3::Y };
        let along_x = d.x.abs() > 0.5;
        let len = if along_x { self.max.x - self.min.x } else { self.max.z - self.min.z };
        let slope = (self.max.y - self.min.y) / len.max(1e-4);
        Vec3::new(-d.x * slope, 1.0, -d.y * slope).normalize()
    }

    fn footprint_overlap(&self, x: f32, z: f32, r: f32) -> bool {
        x + r > self.min.x && x - r < self.max.x && z + r > self.min.z && z - r < self.max.z
    }
}

#[derive(Resource, Default)]
pub struct Level {
    pub solids: Vec<Solid>,
    pub hooks: Vec<Vec3>,
}

impl Level {
    pub fn add(&mut self, s: Solid) -> usize {
        self.solids.push(s);
        self.solids.len() - 1
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    /// Feet centre.
    pub pos: Vec3,
    pub vel: Vec3,
    pub radius: f32,
    pub height: f32,
    pub grounded: bool,
    pub ground: Option<usize>,
    pub ground_normal: Vec3,
    pub bumped: bool,
    pub bump_normal: Vec3,
    pub head_hit: bool,
}

impl Body {
    pub fn new(pos: Vec3, radius: f32, height: f32) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            radius,
            height,
            grounded: false,
            ground: None,
            ground_normal: Vec3::Y,
            bumped: false,
            bump_normal: Vec3::ZERO,
            head_hit: false,
        }
    }
}

/// Move a body through the level. Gravity etc. must already be in `vel`.
pub fn step(level: &Level, b: &mut Body, dt: f32) {
    if !b.pos.is_finite() {
        b.pos = Vec3::new(0.0, 3.0, 0.0);
    }
    b.vel = crate::util::sane(b.vel);
    let dt = dt.clamp(0.0, 0.1);
    let was_grounded = b.grounded;
    b.bumped = false;
    b.head_hit = false;
    let sp = b.vel.length();
    let n = ((sp * dt / 0.28).ceil() as usize).clamp(1, 20);
    let h = dt / n as f32;
    let snap = was_grounded;
    b.grounded = false;
    b.ground = None;
    b.ground_normal = Vec3::Y;
    for _ in 0..n {
        sub_step(level, b, h, snap);
    }
    unstick(level, b);
}

fn sub_step(level: &Level, b: &mut Body, h: f32, snap: bool) {
    move_axis(level, b, 0, b.vel.x * h);
    move_axis(level, b, 2, b.vel.z * h);
    move_y(level, b, h, snap);
}

fn move_axis(level: &Level, b: &mut Body, axis: usize, delta: f32) {
    if delta == 0.0 {
        return;
    }
    if axis == 0 {
        b.pos.x += delta;
    } else {
        b.pos.z += delta;
    }
    let r = b.radius;
    for s in level.solids.iter().filter(|s| s.active) {
        if b.pos.y + b.height <= s.min.y + 0.001 {
            continue;
        }
        if !s.footprint_overlap(b.pos.x, b.pos.z, r) {
            continue;
        }
        let top = s.top_at(b.pos.x.clamp(s.min.x, s.max.x), b.pos.z.clamp(s.min.z, s.max.z));
        if b.pos.y >= top - 0.001 {
            continue;
        }
        if top - b.pos.y <= STEP_UP && b.vel.y <= 2.5 {
            b.pos.y = top;
            continue;
        }
        // blocked: push out along the axis we moved on
        let (lo, hi) = if axis == 0 { (s.min.x, s.max.x) } else { (s.min.z, s.max.z) };
        let p = if axis == 0 { &mut b.pos.x } else { &mut b.pos.z };
        if delta > 0.0 {
            *p = lo - r - 0.0005;
        } else {
            *p = hi + r + 0.0005;
        }
        let mut n = Vec3::ZERO;
        if axis == 0 {
            n.x = -delta.signum();
            b.vel.x = 0.0;
        } else {
            n.z = -delta.signum();
            b.vel.z = 0.0;
        }
        b.bumped = true;
        b.bump_normal = n;
    }
}

fn move_y(level: &Level, b: &mut Body, h: f32, snap: bool) {
    let dy = b.vel.y * h;
    let prev = b.pos.y;
    b.pos.y += dy;
    let r = b.radius * 0.9;
    if b.vel.y > 0.0 {
        let head = b.pos.y + b.height;
        for s in level.solids.iter().filter(|s| s.active) {
            if prev + b.height <= s.min.y + 0.02 && head > s.min.y && s.footprint_overlap(b.pos.x, b.pos.z, r) {
                b.pos.y = s.min.y - b.height - 0.001;
                b.vel.y = 0.0;
                b.head_hit = true;
            }
        }
        return;
    }
    let snap_d = if snap { SNAP } else { 0.002 };
    let mut best: Option<(f32, usize)> = None;
    for (i, s) in level.solids.iter().enumerate() {
        if !s.active || !s.footprint_overlap(b.pos.x, b.pos.z, r) {
            continue;
        }
        let top = s.top_at(b.pos.x.clamp(s.min.x, s.max.x), b.pos.z.clamp(s.min.z, s.max.z));
        if b.pos.y <= top + snap_d && prev >= top - STEP_UP && best.is_none_or(|(t, _)| top > t) {
            best = Some((top, i));
        }
    }
    if let Some((top, i)) = best {
        b.pos.y = top;
        if b.vel.y < 0.0 {
            b.vel.y = 0.0;
        }
        b.grounded = true;
        b.ground = Some(i);
        b.ground_normal = level.solids[i].surface_normal();
    }
}

fn unstick(level: &Level, b: &mut Body) {
    for s in level.solids.iter().filter(|s| s.active) {
        let (cx, cz) = (b.pos.x, b.pos.z);
        if cx > s.min.x && cx < s.max.x && cz > s.min.z && cz < s.max.z {
            let top = s.top_at(cx, cz);
            if b.pos.y < top - 0.05 && b.pos.y + b.height > s.min.y + 0.05 && top - b.pos.y < 6.0 {
                b.pos.y = top;
                b.vel.y = b.vel.y.max(0.0);
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub t: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub solid: usize,
}

fn ray_aabb_broad(o: Vec3, inv: Vec3, min: Vec3, max: Vec3, tmax: f32) -> bool {
    let t1 = (min - o) * inv;
    let t2 = (max - o) * inv;
    let tmin = t1.min(t2).max_element();
    let tmx = t1.max(t2).min_element();
    tmx >= tmin.max(0.0) && tmin <= tmax
}

fn ray_convex(planes: &[(Vec3, f32)], o: Vec3, d: Vec3, tmax: f32) -> Option<(f32, Vec3)> {
    let (mut t0, mut t1) = (0.0f32, tmax);
    let mut n0 = -d;
    for &(n, c) in planes {
        let denom = n.dot(d);
        let dist = n.dot(o) - c;
        if denom.abs() < 1e-8 {
            if dist > 0.0 {
                return None;
            }
            continue;
        }
        let t = -dist / denom;
        if denom < 0.0 {
            if t > t0 {
                t0 = t;
                n0 = n;
            }
        } else if t < t1 {
            t1 = t;
        }
        if t0 > t1 {
            return None;
        }
    }
    Some((t0, n0))
}

fn planes_of(s: &Solid, out: &mut [(Vec3, f32); 6]) -> usize {
    out[0] = (Vec3::X, s.max.x);
    out[1] = (Vec3::NEG_X, -s.min.x);
    out[2] = (Vec3::Z, s.max.z);
    out[3] = (Vec3::NEG_Z, -s.min.z);
    out[4] = (Vec3::NEG_Y, -s.min.y);
    match s.wedge {
        None => {
            out[5] = (Vec3::Y, s.max.y);
        }
        Some(d) => {
            let n = s.surface_normal();
            let low = if d.x > 0.5 {
                Vec3::new(s.min.x, s.min.y, s.min.z)
            } else if d.x < -0.5 {
                Vec3::new(s.max.x, s.min.y, s.min.z)
            } else if d.y > 0.5 {
                Vec3::new(s.min.x, s.min.y, s.min.z)
            } else {
                Vec3::new(s.min.x, s.min.y, s.max.z)
            };
            out[5] = (n, n.dot(low));
        }
    }
    6
}

pub fn raycast(level: &Level, o: Vec3, dir: Vec3, max_dist: f32) -> Option<Hit> {
    let d = dir.normalize_or_zero();
    if d == Vec3::ZERO || !o.is_finite() {
        return None;
    }
    let inv = Vec3::new(
        if d.x.abs() > 1e-9 { 1.0 / d.x } else { 1e9 },
        if d.y.abs() > 1e-9 { 1.0 / d.y } else { 1e9 },
        if d.z.abs() > 1e-9 { 1.0 / d.z } else { 1e9 },
    );
    let mut best: Option<Hit> = None;
    let mut planes = [(Vec3::ZERO, 0.0f32); 6];
    for (i, s) in level.solids.iter().enumerate() {
        if !s.active || !ray_aabb_broad(o, inv, s.min, s.max, max_dist) {
            continue;
        }
        let n = planes_of(s, &mut planes);
        if let Some((t, nrm)) = ray_convex(&planes[..n], o, d, max_dist)
            && best.is_none_or(|b| t < b.t)
        {
            best = Some(Hit { t, point: o + d * t, normal: nrm, solid: i });
        }
    }
    best
}

pub fn los(level: &Level, a: Vec3, b: Vec3) -> bool {
    let d = b - a;
    let l = d.length();
    l < 0.01 || raycast(level, a, d, l - 0.15).is_none()
}

/// Highest walkable surface at (x,z) not above `from_y`.
pub fn ground_y(level: &Level, x: f32, z: f32, from_y: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for s in level.solids.iter().filter(|s| s.active) {
        if x >= s.min.x && x <= s.max.x && z >= s.min.z && z <= s.max.z {
            let top = s.top_at(x, z);
            if top <= from_y + 0.01 && best.is_none_or(|b| top > b) {
                best = Some(top);
            }
        }
    }
    best
}

pub fn ray_sphere(o: Vec3, d: Vec3, c: Vec3, r: f32) -> Option<f32> {
    let m = o - c;
    let b = m.dot(d);
    let cc = m.dot(m) - r * r;
    if cc > 0.0 && b > 0.0 {
        return None;
    }
    let disc = b * b - cc;
    if disc < 0.0 {
        return None;
    }
    Some((-b - disc.sqrt()).max(0.0))
}

/// Ray vs upright cylinder (base centre, radius, height).
pub fn ray_vcylinder(o: Vec3, d: Vec3, base: Vec3, r: f32, h: f32) -> Option<f32> {
    let (ox, oz) = (o.x - base.x, o.z - base.z);
    let a = d.x * d.x + d.z * d.z;
    let mut best: Option<f32> = None;
    if a > 1e-8 {
        let b = ox * d.x + oz * d.z;
        let c = ox * ox + oz * oz - r * r;
        let disc = b * b - a * c;
        if disc >= 0.0 {
            let t = (-b - disc.sqrt()) / a;
            if t >= 0.0 {
                let y = o.y + d.y * t;
                if y >= base.y && y <= base.y + h {
                    best = Some(t);
                }
            }
        }
    }
    for (py, ) in [(base.y,), (base.y + h,)] {
        if d.y.abs() > 1e-6 {
            let t = (py - o.y) / d.y;
            if t >= 0.0 {
                let (x, z) = (o.x + d.x * t - base.x, o.z + d.z * t - base.z);
                if x * x + z * z <= r * r && best.is_none_or(|b| t < b) {
                    best = Some(t);
                }
            }
        }
    }
    best
}
