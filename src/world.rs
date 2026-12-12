//! The arena: a walled plateau with a hub, a skate park, a stepped tower, a lava
//! bowl and a junk yard, surrounded by distant mountains. Everything is
//! procedurally generated and registered in the collision [`Level`].
use crate::collision::{Level, Solid, Tag};
use crate::gfx::{self, Gfx};
use crate::util::{rf, rr};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

pub const ARENA: f32 = 70.0;
pub const SPAWN: Vec3 = Vec3::new(0.0, 1.25, 12.0);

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

#[derive(Component)]
pub struct LavaGlow;

struct Ctx<'a, 'w, 's> {
    c: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    level: &'a mut Level,
}

impl Ctx<'_, '_, '_> {
    fn block(&mut self, mat: &Handle<StandardMaterial>, min: Vec3, max: Vec3, uv: f32) -> usize {
        let size = max - min;
        let id = self.level.add(Solid::boxed(min, max));
        self.c.spawn((
            Mesh3d(self.meshes.add(gfx::box_mesh(size, uv))),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation((min + max) * 0.5),
            WorldEntity,
        ));
        id
    }

    fn tagged_block(&mut self, mat: &Handle<StandardMaterial>, min: Vec3, max: Vec3, tag: Tag, dir: Vec3, power: f32) -> usize {
        let id = self.level.add(Solid::boxed(min, max).tagged(tag, dir, power));
        let e = self.c.spawn((
            Mesh3d(self.meshes.add(gfx::box_mesh(max - min, 0.5))),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation((min + max) * 0.5),
            WorldEntity,
        ));
        if tag == Tag::Lava {
            let mut e = e;
            e.insert(LavaGlow);
        }
        id
    }

    /// Ramp rising toward `dir` (unit X/Z). `centre` is the footprint centre on y=`y0`.
    fn ramp(&mut self, mat: &Handle<StandardMaterial>, centre: Vec2, y0: f32, len: f32, width: f32, height: f32, dir: Vec2) {
        let along_x = dir.x.abs() > 0.5;
        let (sx, sz) = if along_x { (len, width) } else { (width, len) };
        let min = Vec3::new(centre.x - sx * 0.5, y0, centre.y - sz * 0.5);
        let max = Vec3::new(centre.x + sx * 0.5, y0 + height, centre.y + sz * 0.5);
        self.level.add(Solid::ramp(min, max, dir));
        let yaw = if dir.x > 0.5 {
            0.0
        } else if dir.x < -0.5 {
            std::f32::consts::PI
        } else if dir.y > 0.5 {
            -std::f32::consts::FRAC_PI_2
        } else {
            std::f32::consts::FRAC_PI_2
        };
        self.c.spawn((
            Mesh3d(self.meshes.add(gfx::wedge_mesh(len, height, width, 0.3))),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(Vec3::new(centre.x, y0, centre.y)).with_rotation(Quat::from_rotation_y(yaw)),
            WorldEntity,
        ));
    }

    fn pillar(&mut self, g: &Gfx, mat: &Handle<StandardMaterial>, x: f32, z: f32, r: f32, h: f32) {
        self.level.add(Solid::boxed(Vec3::new(x - r, -2.0, z - r), Vec3::new(x + r, h, z + r)));
        self.c.spawn((
            Mesh3d(g.cyl.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(Vec3::new(x, h * 0.5 - 1.0, z)).with_scale(Vec3::new(r * 2.0, h + 2.0, r * 2.0)),
            WorldEntity,
        ));
    }

    fn pad(&mut self, g: &Gfx, kind: Tag, x: f32, z: f32, y: f32, size: f32, dir: Vec3, power: f32) {
        let mat = match kind {
            Tag::Jump => &g.pad_jump,
            Tag::Boost => &g.pad_boost,
            _ => &g.pad_bounce,
        };
        let h = 0.18;
        self.tagged_block(mat, Vec3::new(x - size, y, z - size), Vec3::new(x + size, y + h, z + size), kind, dir, power);
    }

    fn hook_pylon(&mut self, g: &Gfx, x: f32, z: f32, h: f32) {
        self.pillar(g, &g.metal.clone(), x, z, 0.35, h);
        let top = Vec3::new(x, h + 1.4, z);
        self.level.hooks.push(top);
        self.c.spawn((
            Mesh3d(g.sphere.clone()),
            MeshMaterial3d(g.hook.clone()),
            Transform::from_translation(top).with_scale(Vec3::splat(1.3)),
            NotShadowCaster,
            WorldEntity,
        ));
        self.c.spawn((
            PointLight { color: Color::srgb(0.3, 0.8, 1.0), intensity: 40_000.0, range: 12.0, shadow_maps_enabled: false, ..default() },
            Transform::from_translation(top),
            WorldEntity,
        ));
    }

    fn lamp(&mut self, g: &Gfx, x: f32, z: f32, y: f32, with_light: bool) {
        self.level.add(Solid::boxed(Vec3::new(x - 0.12, y, z - 0.12), Vec3::new(x + 0.12, y + 6.0, z + 0.12)));
        self.c.spawn((
            Mesh3d(g.cyl.clone()),
            MeshMaterial3d(g.metal.clone()),
            Transform::from_translation(Vec3::new(x, y + 3.0, z)).with_scale(Vec3::new(0.24, 6.0, 0.24)),
            WorldEntity,
        ));
        let bulb = Vec3::new(x, y + 6.3, z);
        self.c.spawn((
            Mesh3d(g.sphere.clone()),
            MeshMaterial3d(g.fire.clone()),
            Transform::from_translation(bulb).with_scale(Vec3::splat(0.6)),
            NotShadowCaster,
            WorldEntity,
        ));
        if with_light {
            self.c.spawn((
                PointLight { color: Color::srgb(1.0, 0.82, 0.55), intensity: 0.0, range: 26.0, shadow_maps_enabled: false, ..default() },
                Transform::from_translation(bulb - Vec3::Y * 0.3),
                LampLight { base: 900_000.0 },
                WorldEntity,
            ));
        }
    }

    fn barrel(&mut self, g: &Gfx, x: f32, z: f32, y: f32) {
        let (r, h) = (0.45, 1.15);
        let id = self.level.add(Solid::boxed(Vec3::new(x - r, y, z - r), Vec3::new(x + r, y + h, z + r)));
        self.c.spawn((
            Mesh3d(g.cyl.clone()),
            MeshMaterial3d(g.barrel.clone()),
            Transform::from_translation(Vec3::new(x, y + h * 0.5, z)).with_scale(Vec3::new(r * 2.0, h, r * 2.0)),
            Prop { solid: id, hp: 1.0, explosive: true },
            WorldEntity,
        ));
    }

    fn crate_(&mut self, g: &Gfx, x: f32, z: f32, y: f32, s: f32) {
        let id = self.level.add(Solid::boxed(Vec3::new(x - s * 0.5, y, z - s * 0.5), Vec3::new(x + s * 0.5, y + s, z + s * 0.5)));
        self.c.spawn((
            Mesh3d(self.meshes.add(gfx::box_mesh(Vec3::splat(s), 0.8))),
            MeshMaterial3d(g.wood.clone()),
            Transform::from_translation(Vec3::new(x, y + s * 0.5, z)),
            Prop { solid: id, hp: 30.0, explosive: false },
            WorldEntity,
        ));
    }
}

pub fn build_world(
    mut commands: Commands,
    g: Res<Gfx>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut level: ResMut<Level>,
) {
    *level = Level::default();
    let mut cx = Ctx { c: &mut commands, meshes: &mut meshes, level: &mut level };
    let a = ARENA;

    // --- ground + far ground
    cx.block(&g.ground, Vec3::new(-a, -4.0, -a), Vec3::new(a, 0.0, a), 0.25);
    let far = cx.meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(1800.0)).mesh().build());
    cx.c.spawn((Mesh3d(far), MeshMaterial3d(g.ground.clone()), Transform::from_xyz(0.0, -0.3, 0.0), NotShadowCaster, WorldEntity));

    // --- perimeter cliffs (colliders) + jagged rocks (decor)
    let t = 4.0;
    let hh = 11.0;
    cx.block(&g.rock, Vec3::new(-a - t, -4.0, -a - t), Vec3::new(a + t, hh, -a), 0.12);
    cx.block(&g.rock, Vec3::new(-a - t, -4.0, a), Vec3::new(a + t, hh, a + t), 0.12);
    cx.block(&g.rock, Vec3::new(-a - t, -4.0, -a), Vec3::new(-a, hh, a), 0.12);
    cx.block(&g.rock, Vec3::new(a, -4.0, -a), Vec3::new(a + t, hh, a), 0.12);
    for i in 0..44 {
        let side = i % 4;
        let p = rr(-a - 4.0, a + 4.0);
        let off = a + rr(1.0, 6.0);
        let (x, z) = match side {
            0 => (p, -off),
            1 => (p, off),
            2 => (-off, p),
            _ => (off, p),
        };
        let size = Vec3::new(rr(3.0, 9.0), rr(5.0, 16.0), rr(3.0, 9.0));
        cx.c.spawn((
            Mesh3d(cx.meshes.add(gfx::box_mesh(size, 0.12))),
            MeshMaterial3d(g.rock.clone()),
            Transform::from_xyz(x, hh + size.y * 0.3 - 2.0, z).with_rotation(Quat::from_euler(EulerRot::YXZ, rf() * 6.28, rr(-0.25, 0.25), rr(-0.25, 0.25))),
            WorldEntity,
        ));
    }

    // --- distant mountains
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

    // --- hub plaza with ramps and a hook tower
    let conc = g.concrete.clone();
    cx.block(&conc, Vec3::new(-14.0, 0.0, -14.0), Vec3::new(14.0, 1.2, 14.0), 0.33);
    cx.ramp(&conc, Vec2::new(0.0, 20.0), 0.0, 12.0, 14.0, 1.2, Vec2::new(0.0, -1.0));
    cx.ramp(&conc, Vec2::new(0.0, -20.0), 0.0, 12.0, 14.0, 1.2, Vec2::new(0.0, 1.0));
    cx.ramp(&conc, Vec2::new(20.0, 0.0), 0.0, 12.0, 14.0, 1.2, Vec2::new(-1.0, 0.0));
    cx.ramp(&conc, Vec2::new(-20.0, 0.0), 0.0, 12.0, 14.0, 1.2, Vec2::new(1.0, 0.0));
    cx.pillar(&g, &g.metal, 0.0, 0.0, 1.6, 26.0);
    for k in 0..4 {
        let ang = k as f32 * std::f32::consts::FRAC_PI_2 + 0.78;
        let p = Vec3::new(ang.cos() * 3.4, 18.0 + k as f32 * 2.0, ang.sin() * 3.4);
        cx.level.hooks.push(p);
        cx.c.spawn((Mesh3d(g.sphere.clone()), MeshMaterial3d(g.hook.clone()), Transform::from_translation(p).with_scale(Vec3::splat(1.1)), NotShadowCaster, WorldEntity));
    }
    for (x, z) in [(-10.0, -10.0), (10.0, -10.0), (-10.0, 10.0), (10.0, 10.0)] {
        cx.lamp(&g, x, z, 1.2, true);
    }
    cx.pad(&g, Tag::Jump, 0.0, 8.0, 1.2, 1.6, Vec3::Y, 24.0);

    // --- NE skate park: two kickers over a lava pit + wall-run wall
    cx.ramp(&conc, Vec2::new(30.0, -40.0), 0.0, 14.0, 12.0, 5.0, Vec2::new(1.0, 0.0));
    cx.ramp(&conc, Vec2::new(58.0, -40.0), 0.0, 14.0, 12.0, 5.0, Vec2::new(-1.0, 0.0));
    cx.tagged_block(&g.lava, Vec3::new(37.0, 0.0, -46.0), Vec3::new(51.0, 0.35, -34.0), Tag::Lava, Vec3::ZERO, 0.0);
    cx.c.spawn((PointLight { color: Color::srgb(1.0, 0.45, 0.1), intensity: 600_000.0, range: 22.0, shadow_maps_enabled: false, ..default() }, Transform::from_xyz(44.0, 2.5, -40.0), WorldEntity));
    cx.block(&g.metal, Vec3::new(62.0, 0.0, -66.0), Vec3::new(64.0, 14.0, -14.0), 0.25);
    cx.pad(&g, Tag::Boost, 14.0, -40.0, 0.0, 1.6, Vec3::X, 30.0);
    cx.hook_pylon(&g, 44.0, -52.0, 16.0);

    // --- NW stepped tower
    for (i, half) in [11.0f32, 9.0, 7.0, 5.0, 3.0, 1.8].iter().enumerate() {
        let (cxp, czp) = (-40.0, -40.0);
        cx.block(&conc, Vec3::new(cxp - half, 0.0, czp - half), Vec3::new(cxp + half, 1.8 * (i as f32 + 1.0), czp + half), 0.33);
    }
    cx.ramp(&conc, Vec2::new(-40.0, -22.0), 0.0, 10.0, 8.0, 1.8, Vec2::new(0.0, -1.0));
    cx.hook_pylon(&g, -52.0, -26.0, 22.0);
    cx.pad(&g, Tag::Jump, -26.0, -40.0, 0.0, 1.6, Vec3::Y, 21.0);
    cx.lamp(&g, -40.0, -40.0, 10.8, true);

    // --- SE lava bowl with boost line and bounce pads
    cx.tagged_block(&g.lava, Vec3::new(30.0, 0.0, 30.0), Vec3::new(62.0, 0.3, 62.0), Tag::Lava, Vec3::ZERO, 0.0);
    cx.c.spawn((PointLight { color: Color::srgb(1.0, 0.45, 0.1), intensity: 1_500_000.0, range: 40.0, shadow_maps_enabled: false, ..default() }, Transform::from_xyz(46.0, 3.0, 46.0), WorldEntity));
    for i in 0..4 {
        let d = 34.0 + i as f32 * 8.0;
        cx.block(&conc, Vec3::new(d - 1.8, 0.0, d - 1.8), Vec3::new(d + 1.8, 0.9, d + 1.8), 0.33);
        cx.pad(&g, if i % 2 == 0 { Tag::Bounce } else { Tag::Boost }, d, d, 0.9, 1.0, Vec3::new(1.0, 0.0, 1.0).normalize(), 26.0);
    }
    cx.hook_pylon(&g, 46.0, 30.0, 18.0);
    cx.hook_pylon(&g, 30.0, 46.0, 18.0);
    cx.block(&conc, Vec3::new(20.0, 0.0, 28.0), Vec3::new(30.0, 1.2, 64.0), 0.33);

    // --- SW junk yard
    for i in 0..22 {
        let (x, z) = (rr(-62.0, -18.0), rr(18.0, 62.0));
        if i % 3 == 0 {
            cx.barrel(&g, x, z, 0.0);
            cx.barrel(&g, x + 1.1, z + 0.3, 0.0);
        } else {
            let s = rr(1.0, 2.2);
            cx.crate_(&g, x, z, 0.0, s);
            if i % 2 == 0 {
                cx.crate_(&g, x + 0.1, z, s, s * 0.8);
            }
        }
    }
    for i in 0..6 {
        cx.pillar(&g, &g.metal, -62.0 + i as f32 * 8.0, 20.0, 0.6, 8.0 + (i % 3) as f32 * 3.0);
    }
    cx.hook_pylon(&g, -30.0, 40.0, 17.0);
    cx.ramp(&g.metal, Vec2::new(-45.0, 52.0), 0.0, 14.0, 9.0, 4.5, Vec2::new(-1.0, 0.0));

    // --- ring road boost pads + extra pads/props
    for i in 0..6 {
        cx.pad(&g, Tag::Boost, -50.0 + i as f32 * 20.0, 62.0, 0.0, 1.5, Vec3::X, 28.0);
    }
    cx.pad(&g, Tag::Bounce, -62.0, 0.0, 0.0, 1.8, Vec3::Y, 30.0);
    cx.pad(&g, Tag::Bounce, 0.0, -62.0, 0.0, 1.8, Vec3::Y, 30.0);
    for (x, z) in [(-62.0, -62.0), (62.0, 62.0), (62.0, -62.0), (-62.0, 62.0), (0.0, 50.0), (0.0, -50.0), (-55.0, 0.0), (55.0, 0.0)] {
        cx.lamp(&g, x, z, 0.0, true);
    }
    for (x, z) in [(-20.0, 40.0), (20.0, 45.0), (-48.0, 8.0), (48.0, 10.0)] {
        cx.barrel(&g, x, z, 0.0);
        cx.barrel(&g, x + 1.1, z, 0.0);
        cx.barrel(&g, x + 0.5, z + 0.95, 0.0);
    }
    cx.hook_pylon(&g, 0.0, -34.0, 15.0);
    cx.hook_pylon(&g, 0.0, 36.0, 15.0);
}

/// Scroll the lava texture a little so it feels alive.
pub fn animate_lava(time: Res<Time>, g: Res<Gfx>, mut mats: ResMut<Assets<StandardMaterial>>) {
    if let Some(mut m) = mats.get_mut(&g.lava) {
        let t = time.elapsed_secs();
        m.uv_transform = bevy::math::Affine2::from_translation(Vec2::new(t * 0.012, t * 0.007));
        let pulse = 80.0 + (t * 1.7).sin() * 18.0;
        m.emissive = LinearRgba::rgb(1.4, 0.45, 0.08) * pulse;
    }
}
