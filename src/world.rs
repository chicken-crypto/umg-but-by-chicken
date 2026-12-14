//! The arena, rebuilt from the supplied model packs: asphalt ground, brick-wall perimeter and
//! cover, stairs for small climbs, pump-track rollers, concrete platforms and lego lamp posts.
//! No lava. All surfaces use the pack textures (no procedural textures).
use crate::collision::{Level, Solid, Tag};
use crate::gfx::{self, Gfx};
use crate::util::{rf, rr};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

pub const ARENA: f32 = 70.0;
pub const SPAWN: Vec3 = Vec3::new(0.0, 0.1, 30.0);

#[derive(Component)]
pub struct WorldEntity;

/// Destructible / explosive scenery.
#[derive(Component)]
pub struct Prop {
    pub solid: usize,
    pub hp: f32,
    pub explosive: bool,
}

#[derive(Component)]
pub struct LampLight {
    pub base: f32,
}

struct Ctx<'a, 'w, 's> {
    c: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    level: &'a mut Level,
}

/// Rotate a local XZ point by `q` quarter turns about Y (matches `Quat::from_rotation_y(q * 90deg)`).
fn rot(x: f32, z: f32, q: u32) -> (f32, f32) {
    match q % 4 {
        0 => (x, z),
        1 => (z, -x),
        2 => (-x, -z),
        _ => (-z, x),
    }
}

impl Ctx<'_, '_, '_> {
    /// Box collider + textured box mesh.
    fn block(&mut self, mat: &Handle<StandardMaterial>, min: Vec3, max: Vec3, uv: f32) -> usize {
        let id = self.level.add(Solid::boxed(min, max));
        self.c.spawn((Mesh3d(self.meshes.add(gfx::box_mesh(max - min, uv))), MeshMaterial3d(mat.clone()), Transform::from_translation((min + max) * 0.5), WorldEntity));
        id
    }

    fn pad(&mut self, g: &Gfx, kind: Tag, x: f32, z: f32, y: f32, size: f32, dir: Vec3, power: f32) {
        let mat = match kind {
            Tag::Jump => &g.pad_jump,
            Tag::Boost => &g.pad_boost,
            _ => &g.pad_bounce,
        };
        let (min, max) = (Vec3::new(x - size, y, z - size), Vec3::new(x + size, y + 0.18, z + size));
        self.level.add(Solid::boxed(min, max).tagged(kind, dir, power));
        self.c.spawn((Mesh3d(self.meshes.add(gfx::box_mesh(max - min, 0.5))), MeshMaterial3d(mat.clone()), Transform::from_translation((min + max) * 0.5), WorldEntity));
    }

    /// Wedge ramp (collision + mesh) rising toward `dir`.
    fn ramp(&mut self, mat: &Handle<StandardMaterial>, centre: Vec2, y0: f32, len: f32, width: f32, height: f32, dir: Vec2) {
        let along_x = dir.x.abs() > 0.5;
        let (sx, sz) = if along_x { (len, width) } else { (width, len) };
        let min = Vec3::new(centre.x - sx * 0.5, y0, centre.y - sz * 0.5);
        let max = Vec3::new(centre.x + sx * 0.5, y0 + height, centre.y + sz * 0.5);
        self.level.add(Solid::ramp(min, max, dir));
        let yaw = if dir.x > 0.5 { 0.0 } else if dir.x < -0.5 { std::f32::consts::PI } else if dir.y > 0.5 { -FRAC_PI_2 } else { FRAC_PI_2 };
        self.c.spawn((
            Mesh3d(self.meshes.add(gfx::wedge_mesh(len, height, width, 0.3))),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(Vec3::new(centre.x, y0, centre.y)).with_rotation(Quat::from_rotation_y(yaw)),
            WorldEntity,
        ));
    }

    /// Stairs model (5 steps of 0.5 m, rising toward local -Z). `origin` is the outer edge centre.
    fn stairs(&mut self, g: &Gfx, origin: Vec3, q: u32, width: f32) {
        let sx = width / 5.0;
        for i in 0..5 {
            let h = (i + 1) as f32 * 0.5;
            let (ax, az) = rot(-2.5 * sx, -h, q);
            let (bx, bz) = rot(2.5 * sx, 0.0, q);
            let (min, max) = (Vec3::new(ax.min(bx), origin.y, az.min(bz)) + Vec3::new(origin.x, 0.0, origin.z), Vec3::new(ax.max(bx), origin.y + h, az.max(bz)) + Vec3::new(origin.x, 0.0, origin.z));
            self.level.add(Solid::boxed(min, max));
        }
        self.c.spawn((Mesh3d(g.m_stairs.clone()), MeshMaterial3d(g.crack.clone()), Transform::from_translation(origin).with_rotation(Quat::from_rotation_y(q as f32 * FRAC_PI_2)).with_scale(Vec3::new(sx, 1.0, 1.0)), WorldEntity));
    }

    /// Brick wall model piece: `s` = uniform scale, `q` = quarter turns (0: long axis along X).
    fn wall(&mut self, g: &Gfx, x: f32, z: f32, s: f32, q: u32, solid: bool) {
        let (hl, hh, ht) = (30.5 * s, 13.65 * s, 2.45 * s * 0.85);
        if solid {
            let (hx, hz) = if q % 2 == 0 { (hl, ht) } else { (ht, hl) };
            self.level.add(Solid::boxed(Vec3::new(x - hx, -1.0, z - hz), Vec3::new(x + hx, hh, z + hz)));
        }
        self.c.spawn((Mesh3d(g.m_wall.clone()), MeshMaterial3d(g.brick.clone()), Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(q as f32 * FRAC_PI_2)).with_scale(Vec3::splat(s)), WorldEntity));
    }

    /// Pump-track roller (3 m long along X); collision = up-ramp + down-ramp.
    fn roller(&mut self, g: &Gfx, x: f32, z: f32) {
        self.level.add(Solid::ramp(Vec3::new(x - 1.5, 0.0, z - 1.0), Vec3::new(x, 0.5, z + 1.0), Vec2::new(1.0, 0.0)));
        self.level.add(Solid::ramp(Vec3::new(x, 0.0, z - 1.0), Vec3::new(x + 1.5, 0.5, z + 1.0), Vec2::new(-1.0, 0.0)));
        self.c.spawn((Mesh3d(g.m_roller.clone()), MeshMaterial3d(g.ramp.clone()), Transform::from_xyz(x, 0.0, z), WorldEntity));
    }

    fn pillar(&mut self, g: &Gfx, x: f32, z: f32, r: f32, h: f32) {
        self.level.add(Solid::boxed(Vec3::new(x - r, -2.0, z - r), Vec3::new(x + r, h, z + r)));
        self.c.spawn((Mesh3d(g.cyl.clone()), MeshMaterial3d(g.steel.clone()), Transform::from_translation(Vec3::new(x, h * 0.5 - 1.0, z)).with_scale(Vec3::new(r * 2.0, h + 2.0, r * 2.0)), WorldEntity));
    }

    fn hook_pylon(&mut self, g: &Gfx, x: f32, z: f32, h: f32) {
        self.pillar(g, x, z, 0.35, h);
        let top = Vec3::new(x, h + 1.4, z);
        self.level.hooks.push(top);
        self.c.spawn((Mesh3d(g.sphere.clone()), MeshMaterial3d(g.hook.clone()), Transform::from_translation(top).with_scale(Vec3::splat(1.3)), NotShadowCaster, WorldEntity));
        self.c.spawn((PointLight { color: Color::srgb(0.3, 0.8, 1.0), intensity: 40_000.0, range: 12.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(top), WorldEntity));
    }

    /// LEGO lamp post model with a real light at night.
    fn lamp(&mut self, g: &Gfx, x: f32, z: f32, y: f32, light: bool) {
        self.level.add(Solid::boxed(Vec3::new(x - 0.2, y, z - 0.2), Vec3::new(x + 0.2, y + 5.6, z + 0.2)));
        self.c.spawn((Mesh3d(g.m_lamp.clone()), MeshMaterial3d(g.lamp.clone()), Transform::from_xyz(x, y, z), WorldEntity));
        if light {
            self.c.spawn((
                PointLight { color: Color::srgb(1.0, 0.82, 0.55), intensity: 0.0, range: 26.0, shadow_maps_enabled: false, ..default() },
                Transform::from_xyz(x, y + 4.8, z),
                LampLight { base: 900_000.0 },
                WorldEntity,
            ));
        }
    }

    fn barrel(&mut self, g: &Gfx, x: f32, z: f32, y: f32) {
        let (r, h) = (0.45, 1.15);
        let id = self.level.add(Solid::boxed(Vec3::new(x - r, y, z - r), Vec3::new(x + r, y + h, z + r)));
        self.c.spawn((Mesh3d(g.cyl.clone()), MeshMaterial3d(g.barrel.clone()), Transform::from_translation(Vec3::new(x, y + h * 0.5, z)).with_scale(Vec3::new(r * 2.0, h, r * 2.0)), Prop { solid: id, hp: 1.0, explosive: true }, WorldEntity));
    }

    /// Breakable concrete block.
    fn crate_(&mut self, g: &Gfx, x: f32, z: f32, y: f32, s: f32) {
        let id = self.level.add(Solid::boxed(Vec3::new(x - s * 0.5, y, z - s * 0.5), Vec3::new(x + s * 0.5, y + s, z + s * 0.5)));
        self.c.spawn((Mesh3d(self.meshes.add(gfx::box_mesh(Vec3::splat(s), 0.7))), MeshMaterial3d(g.crack.clone()), Transform::from_translation(Vec3::new(x, y + s * 0.5, z)), Prop { solid: id, hp: 30.0, explosive: false }, WorldEntity));
    }
}

pub fn build_world(mut commands: Commands, g: Res<Gfx>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut level: ResMut<Level>) {
    *level = Level::default();
    let mut cx = Ctx { c: &mut commands, meshes: &mut meshes, level: &mut level };
    let a = ARENA;
    let g = &*g;

    // --- asphalt ground (+ far ground)
    cx.block(&g.asphalt, Vec3::new(-a, -4.0, -a), Vec3::new(a, 0.0, a), 0.25);
    let far = cx.meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(1800.0)).mesh().build());
    let far_mat = mats.add(StandardMaterial { base_color: Color::srgb(0.16, 0.17, 0.15), perceptual_roughness: 1.0, ..default() });
    cx.c.spawn((Mesh3d(far), MeshMaterial3d(far_mat), Transform::from_xyz(0.0, -0.3, 0.0), NotShadowCaster, WorldEntity));

    // --- perimeter: big brick wall pieces (3 per side) over thick invisible colliders
    let t = 4.0;
    let hh = 11.0;
    cx.level.add(Solid::boxed(Vec3::new(-a - t, -4.0, -a - t), Vec3::new(a + t, hh, -a)));
    cx.level.add(Solid::boxed(Vec3::new(-a - t, -4.0, a), Vec3::new(a + t, hh, a + t)));
    cx.level.add(Solid::boxed(Vec3::new(-a - t, -4.0, -a), Vec3::new(-a, hh, a)));
    cx.level.add(Solid::boxed(Vec3::new(a, -4.0, -a), Vec3::new(a + t, hh, a)));
    for i in -1..=1 {
        let p = i as f32 * 48.8;
        cx.wall(g, p, -a - 1.0, 0.8, 0, false);
        cx.wall(g, p, a + 1.0, 0.8, 2, false);
        cx.wall(g, -a - 1.0, p, 0.8, 1, false);
        cx.wall(g, a + 1.0, p, 0.8, 3, false);
    }

    // --- distant mountains (plain colour, no texture)
    let mountain = mats.add(StandardMaterial { base_color: Color::srgb(0.30, 0.34, 0.42), perceptual_roughness: 1.0, ..default() });
    let snow = mats.add(StandardMaterial { base_color: Color::srgb(0.92, 0.94, 1.0), perceptual_roughness: 0.9, ..default() });
    for i in 0..26 {
        let ang = i as f32 / 26.0 * std::f32::consts::TAU + rr(-0.1, 0.1);
        let d = rr(330.0, 520.0);
        let (w, h) = (rr(160.0, 320.0), rr(90.0, 230.0));
        let pos = Vec3::new(ang.cos() * d, h * 0.5 - 6.0, ang.sin() * d);
        cx.c.spawn((Mesh3d(g.cone.clone()), MeshMaterial3d(mountain.clone()), Transform::from_translation(pos).with_scale(Vec3::new(w, h, w * rr(0.8, 1.2))), NotShadowCaster, WorldEntity));
        if h > 150.0 {
            cx.c.spawn((Mesh3d(g.cone.clone()), MeshMaterial3d(snow.clone()), Transform::from_translation(pos + Vec3::Y * h * 0.3).with_scale(Vec3::new(w * 0.4, h * 0.42, w * 0.4)), NotShadowCaster, WorldEntity));
        }
    }

    // --- central plaza (2.5 m) with stairs on all four sides
    cx.block(&g.crack, Vec3::new(-12.0, 0.0, -12.0), Vec3::new(12.0, 2.5, 12.0), 0.25);
    cx.stairs(g, Vec3::new(0.0, 0.0, 14.5), 0, 6.0);
    cx.stairs(g, Vec3::new(0.0, 0.0, -14.5), 2, 6.0);
    cx.stairs(g, Vec3::new(14.5, 0.0, 0.0), 1, 6.0);
    cx.stairs(g, Vec3::new(-14.5, 0.0, 0.0), 3, 6.0);
    cx.pillar(g, 0.0, 0.0, 1.5, 26.0);
    for k in 0..4 {
        let ang = k as f32 * FRAC_PI_2 + 0.78;
        let p = Vec3::new(ang.cos() * 3.4, 18.0 + k as f32 * 2.0, ang.sin() * 3.4);
        cx.level.hooks.push(p);
        cx.c.spawn((Mesh3d(g.sphere.clone()), MeshMaterial3d(g.hook.clone()), Transform::from_translation(p).with_scale(Vec3::splat(1.1)), NotShadowCaster, WorldEntity));
    }
    for (x, z) in [(-10.0, -10.0), (10.0, -10.0), (-10.0, 10.0), (10.0, 10.0)] {
        cx.lamp(g, x, z, 2.5, true);
    }
    cx.pad(g, Tag::Jump, 0.0, 8.0, 2.5, 1.6, Vec3::Y, 24.0);

    // --- NE: pump track (three lanes of rollers) + wall-run wall
    for lane in 0..3 {
        for i in 0..10 {
            cx.roller(g, 16.0 + i as f32 * 3.3, -52.0 + lane as f32 * 4.5);
        }
    }
    cx.wall(g, 60.0, -30.0, 0.5, 1, true);
    cx.pad(g, Tag::Boost, 10.0, -47.0, 0.0, 1.6, Vec3::X, 30.0);
    cx.hook_pylon(g, 44.0, -38.0, 16.0);

    // --- NW: stepped tower built from stairs
    cx.block(&g.crack, Vec3::new(-52.0, 0.0, -52.0), Vec3::new(-38.0, 2.5, -38.0), 0.25);
    cx.stairs(g, Vec3::new(-45.0, 0.0, -35.5), 0, 6.0);
    cx.block(&g.crack, Vec3::new(-49.0, 2.5, -49.0), Vec3::new(-41.0, 5.0, -41.0), 0.25);
    cx.stairs(g, Vec3::new(-45.0, 2.5, -38.0), 0, 5.0);
    cx.block(&g.crack, Vec3::new(-47.0, 5.0, -47.0), Vec3::new(-43.0, 7.5, -43.0), 0.25);
    cx.pad(g, Tag::Jump, -30.0, -45.0, 0.0, 1.6, Vec3::Y, 21.0);
    cx.lamp(g, -50.0, -40.0, 2.5, true);
    cx.hook_pylon(g, -56.0, -28.0, 22.0);

    // --- SE: launch ramp onto a raised platform
    cx.ramp(&g.crack, Vec2::new(30.0, 40.0), 0.0, 16.0, 12.0, 5.0, Vec2::new(1.0, 0.0));
    cx.block(&g.crack, Vec3::new(38.0, 0.0, 34.0), Vec3::new(62.0, 5.0, 46.0), 0.25);
    cx.stairs(g, Vec3::new(50.0, 0.0, 49.0), 2, 5.0);
    cx.stairs(g, Vec3::new(50.0, 2.5, 49.0), 2, 5.0);
    for i in 0..4 {
        let d = 20.0 + i as f32 * 6.0;
        cx.pad(g, if i % 2 == 0 { Tag::Bounce } else { Tag::Boost }, d, 22.0 + i as f32 * 3.0, 0.0, 1.2, Vec3::new(1.0, 0.0, 0.0), 26.0);
    }
    cx.hook_pylon(g, 46.0, 30.0, 18.0);
    cx.lamp(g, 62.0, 50.0, 0.0, true);

    // --- SW: cover walls, concrete blocks and barrels
    for (x, z, q) in [(-30.0, 30.0, 0u32), (-52.0, 40.0, 1), (-22.0, 52.0, 0), (-46.0, 20.0, 0), (-12.0, 38.0, 1)] {
        cx.wall(g, x, z, 0.25, q, true);
    }
    for _ in 0..14 {
        let (x, z) = (rr(-62.0, -18.0), rr(24.0, 62.0));
        if rf() < 0.45 {
            cx.barrel(g, x, z, 0.0);
            cx.barrel(g, x + 1.1, z + 0.3, 0.0);
        } else {
            let s = rr(1.1, 2.2);
            cx.crate_(g, x, z, 0.0, s);
        }
    }
    cx.hook_pylon(g, -30.0, 44.0, 17.0);

    // --- ring road pads + lamps
    for i in 0..6 {
        cx.pad(g, Tag::Boost, -50.0 + i as f32 * 20.0, 62.0, 0.0, 1.5, Vec3::X, 28.0);
    }
    cx.pad(g, Tag::Bounce, -62.0, 0.0, 0.0, 1.8, Vec3::Y, 30.0);
    cx.pad(g, Tag::Bounce, 0.0, -62.0, 0.0, 1.8, Vec3::Y, 30.0);
    for (x, z) in [(-62.0, -62.0), (62.0, 62.0), (62.0, -62.0), (-62.0, 62.0), (0.0, 50.0), (-55.0, 0.0), (55.0, 0.0), (0.0, -30.0)] {
        cx.lamp(g, x, z, 0.0, true);
    }
    for (x, z) in [(-20.0, 40.0), (20.0, 55.0), (-48.0, 8.0), (48.0, 10.0)] {
        cx.barrel(g, x, z, 0.0);
        cx.barrel(g, x + 1.1, z, 0.0);
        cx.barrel(g, x + 0.5, z + 0.95, 0.0);
    }
    cx.hook_pylon(g, 0.0, -34.0, 15.0);
    cx.hook_pylon(g, 0.0, 36.0, 15.0);
}
