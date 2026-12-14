//! Visual effects: particles, tracers, explosions, shock-rings, flash lights,
//! speed lines and gibs. Every effect is budgeted so a busy fight can't tank
//! the frame-rate (or memory) on a phone.
use crate::core::*;
use crate::gfx::Gfx;
use crate::player::Player;
use crate::settings::Settings;
use crate::util::*;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct FxBudget {
    pub particles: usize,
    pub lights: usize,
    pub gibs: usize,
    pub max_particles: usize,
}

#[derive(Component)]
pub struct Particle {
    pub vel: Vec3,
    pub life: f32,
    pub max: f32,
    pub grav: f32,
    pub drag: f32,
    pub s0: f32,
    pub s1: f32,
    pub stretch: bool,
}

#[derive(Component)]
pub struct Tracer {
    pub life: f32,
    pub max: f32,
    pub width: f32,
    pub len: f32,
}

#[derive(Component)]
pub struct FireBall {
    pub life: f32,
    pub max: f32,
    pub radius: f32,
}

#[derive(Component)]
pub struct Ring {
    pub life: f32,
    pub max: f32,
    pub radius: f32,
}

#[derive(Component)]
pub struct FlashLight {
    pub life: f32,
    pub max: f32,
    pub peak: f32,
}

#[derive(Component)]
pub struct Gib {
    pub vel: Vec3,
    pub ang: Vec3,
    pub life: f32,
    pub scale: Vec3,
}

#[derive(Component)]
pub struct SpeedLine {
    pub seed: f32,
}

pub fn count_budget(
    settings: Res<Settings>,
    mut b: ResMut<FxBudget>,
    p: Query<(), With<Particle>>,
    l: Query<(), With<FlashLight>>,
    g: Query<(), With<Gib>>,
) {
    b.particles = p.iter().count();
    b.lights = l.iter().count();
    b.gibs = g.iter().count();
    b.max_particles = settings.quality.particles();
}

#[allow(clippy::too_many_arguments)]
pub fn particle(c: &mut Commands, g: &Gfx, b: &mut FxBudget, kind: u8, pos: Vec3, vel: Vec3, life: f32, size: f32, grav: f32, drag: f32, stretch: bool) {
    if b.particles >= b.max_particles {
        return;
    }
    b.particles += 1;
    let (mesh, mat) = match kind {
        0 => (g.cube.clone(), g.spark.clone()),
        1 => (g.sphere.clone(), g.fire.clone()),
        2 => (g.sphere.clone(), g.smoke.clone()),
        4 => (g.cube.clone(), g.brass.clone()),
        _ => (g.cube.clone(), g.debris.clone()),
    };
    let rot = if stretch { Quat::from_rotation_arc(Vec3::Z, norm_or(vel, Vec3::Z)) } else { Quat::from_euler(EulerRot::XYZ, rf() * 6.0, rf() * 6.0, 0.0) };
    c.spawn((
        Particle { vel, life, max: life, grav, drag, s0: size, s1: 0.0, stretch },
        Mesh3d(mesh),
        MeshMaterial3d(mat),
        Transform::from_translation(pos).with_rotation(rot).with_scale(Vec3::splat(size)),
        NotShadowCaster,
    ));
}

pub fn sparks(c: &mut Commands, g: &Gfx, b: &mut FxBudget, pos: Vec3, normal: Vec3, n: usize) {
    for _ in 0..n {
        let v = (normal * rr(2.0, 6.0) + rdir() * rr(2.0, 7.0)).clamp_length_max(10.0);
        particle(c, g, b, 0, pos, v, rr(0.18, 0.4), rr(0.03, 0.06), 14.0, 0.5, true);
    }
}

pub fn flash_light(c: &mut Commands, b: &mut FxBudget, pos: Vec3, color: Color, peak: f32, life: f32, range: f32) {
    if b.lights >= 5 {
        return;
    }
    b.lights += 1;
    c.spawn((
        PointLight { color, intensity: peak, range, shadow_maps_enabled: false, ..default() },
        Transform::from_translation(pos),
        FlashLight { life, max: life, peak },
    ));
}

pub fn tracer(c: &mut Commands, g: &Gfx, from: Vec3, to: Vec3, alt: bool, width: f32) {
    let d = to - from;
    let l = d.length();
    if l < 0.05 {
        return;
    }
    c.spawn((
        Tracer { life: 0.07, max: 0.07, width, len: l },
        Mesh3d(g.cube.clone()),
        MeshMaterial3d(if alt { g.tracer_alt.clone() } else { g.tracer.clone() }),
        Transform::from_translation(from + d * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Z, d / l)).with_scale(Vec3::new(width, width, l)),
        NotShadowCaster,
    ));
}

pub fn explosion(c: &mut Commands, g: &Gfx, b: &mut FxBudget, pos: Vec3, radius: f32) {
    c.spawn((
        FireBall { life: 0.45, max: 0.45, radius },
        Mesh3d(g.sphere.clone()),
        MeshMaterial3d(g.fire.clone()),
        Transform::from_translation(pos).with_scale(Vec3::splat(0.2)),
        NotShadowCaster,
    ));
    c.spawn((
        Ring { life: 0.5, max: 0.5, radius: radius * 1.5 },
        Mesh3d(g.cyl.clone()),
        MeshMaterial3d(g.spark.clone()),
        Transform::from_translation(pos).with_scale(Vec3::new(0.2, 0.05, 0.2)),
        NotShadowCaster,
    ));
    let n = (radius * 7.0) as usize;
    for _ in 0..n.min(40) {
        particle(c, g, b, 1, pos + rdir() * radius * 0.2, rdir() * rr(3.0, radius * 3.0) + Vec3::Y * 3.0, rr(0.4, 0.9), rr(0.3, 0.7) * radius * 0.4, -2.0, 1.5, false);
    }
    for _ in 0..(n / 2).min(20) {
        particle(c, g, b, 2, pos + rdir() * radius * 0.3, rdir() * rr(1.0, radius) + Vec3::Y * 4.0, rr(1.0, 2.0), rr(0.5, 1.0) * radius * 0.4, -1.0, 1.0, false);
    }
    for _ in 0..(n / 2).min(18) {
        particle(c, g, b, 3, pos, rdir().with_y(rr(0.4, 1.0)) * rr(5.0, radius * 3.0), rr(0.8, 1.6), rr(0.08, 0.2), 22.0, 0.2, false);
    }
    flash_light(c, b, pos + Vec3::Y * 0.5, Color::srgb(1.0, 0.6, 0.25), 6_000_000.0 * radius, 0.35, radius * 4.0 + 8.0);
}

pub fn update_particles(time: Res<Time>, mut c: Commands, mut q: Query<(Entity, &mut Particle, &mut Transform)>) {
    let dt = time.delta_secs().clamp(0.0, 0.05);
    for (e, mut p, mut t) in &mut q {
        p.life -= dt;
        if p.life <= 0.0 || !t.translation.is_finite() {
            c.entity(e).despawn();
            continue;
        }
        let drag = (1.0 - p.drag * dt).max(0.0);
        p.vel.y -= p.grav * dt;
        p.vel *= drag;
        let v = p.vel;
        t.translation += v * dt;
        if t.translation.y < 0.02 && p.vel.y < 0.0 {
            if p.stretch {
                p.life = 0.0;
            } else {
                t.translation.y = 0.02;
                p.vel.y *= -0.3;
                p.vel.x *= 0.6;
                p.vel.z *= 0.6;
            }
        }
        let k = (p.life / p.max).clamp(0.0, 1.0);
        let s = p.s1 + (p.s0 - p.s1) * k;
        t.scale = if p.stretch { Vec3::new(s, s, s * (1.0 + p.vel.length() * 0.5)) } else { Vec3::splat(s) };
    }
}

pub fn update_tracers(time: Res<Time>, mut c: Commands, mut q: Query<(Entity, &mut Tracer, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut tr, mut t) in &mut q {
        tr.life -= dt;
        if tr.life <= 0.0 {
            c.entity(e).despawn();
            continue;
        }
        let k = tr.life / tr.max;
        t.scale = Vec3::new(tr.width * k, tr.width * k, tr.len);
    }
}

pub fn update_fireballs(
    time: Res<Time>,
    mut c: Commands,
    mut fb: Query<(Entity, &mut FireBall, &mut Transform), Without<Ring>>,
    mut rg: Query<(Entity, &mut Ring, &mut Transform), Without<FireBall>>,
) {
    let dt = time.delta_secs();
    for (e, mut f, mut t) in &mut fb {
        f.life -= dt;
        if f.life <= 0.0 {
            c.entity(e).despawn();
            continue;
        }
        let k = 1.0 - f.life / f.max;
        t.scale = Vec3::splat(f.radius * 2.0 * (1.0 - (1.0 - k).powi(3)) * (1.0 - k * 0.5));
    }
    for (e, mut r, mut t) in &mut rg {
        r.life -= dt;
        if r.life <= 0.0 {
            c.entity(e).despawn();
            continue;
        }
        let k = 1.0 - r.life / r.max;
        let s = r.radius * 2.0 * (1.0 - (1.0 - k).powi(2));
        t.scale = Vec3::new(s, 0.06 * (1.0 - k), s);
    }
}

pub fn update_lights(time: Res<Time>, mut c: Commands, mut q: Query<(Entity, &mut FlashLight, &mut PointLight)>) {
    let dt = time.delta_secs();
    for (e, mut f, mut l) in &mut q {
        f.life -= dt;
        if f.life <= 0.0 {
            c.entity(e).despawn();
            continue;
        }
        l.intensity = f.peak * (f.life / f.max).powi(2);
    }
}

pub fn update_gibs(time: Res<Time>, mut c: Commands, level: Res<crate::collision::Level>, mut q: Query<(Entity, &mut Gib, &mut Transform)>) {
    let dt = time.delta_secs().clamp(0.0, 0.05);
    for (e, mut g, mut t) in &mut q {
        g.life -= dt;
        if g.life <= 0.0 || !t.translation.is_finite() {
            c.entity(e).despawn();
            continue;
        }
        g.vel.y -= 26.0 * dt;
        t.translation += g.vel * dt;
        t.rotate(Quat::from_euler(EulerRot::XYZ, g.ang.x * dt, g.ang.y * dt, g.ang.z * dt));
        let floor = crate::collision::ground_y(&level, t.translation.x, t.translation.z, t.translation.y + 0.6).unwrap_or(0.0) + 0.06;
        if t.translation.y < floor {
            t.translation.y = floor;
            g.vel.y *= -0.35;
            g.vel.x *= 0.65;
            g.vel.z *= 0.65;
            g.ang *= 0.6;
        }
        let k = (g.life / 0.8).clamp(0.0, 1.0);
        t.scale = g.scale * k;
    }
}

/// Turn player events into dust / sparks / lights.
#[allow(clippy::too_many_arguments)]
pub fn player_fx(
    mut ev: MessageReader<PEvent>,
    mut c: Commands,
    g: Res<Gfx>,
    mut b: ResMut<FxBudget>,
    pq: Query<&Player>,
) {
    let Ok(p) = pq.single() else { return };
    let feet = p.body.pos;
    for e in ev.read() {
        match *e {
            PEvent::Jump => {
                for _ in 0..4 {
                    particle(&mut c, &g, &mut b, 2, feet + Vec3::Y * 0.1, Vec3::new(rr(-1.5, 1.5), rr(0.5, 1.5), rr(-1.5, 1.5)), 0.5, 0.25, 0.0, 2.0, false);
                }
            }
            PEvent::AirJump => {
                for _ in 0..8 {
                    let d = rdir().with_y(0.0).normalize_or_zero();
                    particle(&mut c, &g, &mut b, 0, feet + Vec3::Y * 0.2, d * rr(3.0, 6.0) + Vec3::Y * 0.5, 0.3, 0.05, 2.0, 1.0, true);
                }
            }
            PEvent::Land(imp) if imp > 6.0 => {
                for _ in 0..(imp as usize / 3).min(10) {
                    let d = rdir().with_y(0.0).normalize_or_zero();
                    particle(&mut c, &g, &mut b, 2, feet + Vec3::Y * 0.1, d * rr(2.0, 5.0) + Vec3::Y * 0.7, 0.6, 0.3, 0.0, 2.0, false);
                }
            }
            PEvent::SlideStart | PEvent::Dash => {
                sparks(&mut c, &g, &mut b, feet + Vec3::Y * 0.1, Vec3::Y, 8);
            }
            PEvent::WallJump(n) => {
                sparks(&mut c, &g, &mut b, feet + Vec3::Y, n, 10);
            }
            PEvent::HookFire(pt) => {
                sparks(&mut c, &g, &mut b, pt, Vec3::Y, 6);
                flash_light(&mut c, &mut b, pt, Color::srgb(0.3, 0.8, 1.0), 300_000.0, 0.2, 10.0);
            }
            _ => {}
        }
    }
}

/// Continuous trails: slide sparks, wall-run sparks, speed lines.
pub fn motion_fx(time: Res<Time>, mut c: Commands, g: Res<Gfx>, mut b: ResMut<FxBudget>, pq: Query<&Player>, mut acc: Local<f32>) {
    let Ok(p) = pq.single() else { return };
    *acc += time.delta_secs();
    if *acc < 0.04 {
        return;
    }
    *acc = 0.0;
    let feet = p.body.pos;
    let v = p.body.vel;
    if p.sliding && p.body.grounded {
        let back = -norm_or(Vec3::new(v.x, 0.0, v.z), Vec3::Z);
        particle(&mut c, &g, &mut b, 0, feet + Vec3::Y * 0.05, back * rr(1.0, 4.0) + Vec3::Y * rr(1.0, 3.0) + rdir() * 1.0, 0.25, 0.04, 12.0, 0.8, true);
    }
    if let Some((n, _)) = p.wallrun {
        particle(&mut c, &g, &mut b, 0, feet + Vec3::Y * 1.0 - n * 0.4, n * 1.5 + Vec3::Y * rr(0.0, 2.0) - Vec3::new(v.x, 0.0, v.z) * 0.1, 0.3, 0.05, 8.0, 0.5, true);
    }
}

pub fn setup_speed_lines(mut c: Commands, g: Res<Gfx>, cam: Single<Entity, With<WorldCamera>>) {
    for i in 0..22 {
        let e = c
            .spawn((SpeedLine { seed: i as f32 * 1.618 }, Mesh3d(g.cube.clone()), MeshMaterial3d(g.tracer.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster))
            .id();
        c.entity(*cam).add_child(e);
    }
}

pub fn update_speed_lines(time: Res<Time>, pq: Query<&Player>, mut q: Query<(&SpeedLine, &mut Transform, &mut Visibility)>) {
    let Ok(p) = pq.single() else { return };
    let amount = ((p.flat_speed - 22.0) / 40.0).clamp(0.0, 1.0);
    let t = time.elapsed_secs();
    for (l, mut tr, mut v) in &mut q {
        if amount <= 0.02 {
            *v = Visibility::Hidden;
            continue;
        }
        *v = Visibility::Inherited;
        // each line loops front->back along the view direction at a ring radius around the screen centre
        let ph = (t * (1.6 + (l.seed * 3.7).fract()) + l.seed).fract();
        let ang = l.seed * 2.399;
        let rad = 0.9 + (l.seed * 5.1).fract() * 1.8;
        let z = -2.0 - ph * 9.0;
        let len = 1.2 + amount * 4.0;
        tr.translation = Vec3::new(ang.cos() * rad, ang.sin() * rad * 0.7, z);
        tr.scale = Vec3::new(0.012, 0.012, len * amount);
    }
}

/// Hit-stop & bullet-time through the virtual clock.
pub fn time_fx(real: Res<Time<Real>>, mut v: ResMut<Time<Virtual>>, mut fx: ResMut<TimeFx>) {
    let dt = real.delta_secs().min(0.1);
    fx.hitstop = (fx.hitstop - dt).max(0.0);
    fx.bullet = (fx.bullet - dt).max(0.0);
    let target = if fx.hitstop > 0.0 { 0.08 } else if fx.bullet > 0.0 { 0.3 } else { 1.0 };
    let cur = v.relative_speed();
    v.set_relative_speed(cur + (target - cur) * (1.0 - (-18.0 * dt).exp()));
}
