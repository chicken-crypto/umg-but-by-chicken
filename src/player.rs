//! First-person momentum controller: run, slide, bunny-hop, air jumps, dash,
//! wall-run / wall-jump, twin grapple hooks and the cameras that follow it.
use crate::collision::{self, Body, Level, Tag};
use crate::core::*;
use crate::gfx::Gfx;
use crate::input::PlayerInput;
use crate::models::{self, Look, Pose, Rig};
use crate::perks::Perks;
use crate::settings::{ModelStyle, Settings};
use crate::util::*;
use crate::world::SPAWN;
use bevy::anti_alias::fxaa::Fxaa;
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::ui::IsDefaultUiCamera;
use bevy::window::PrimaryWindow;

pub const RUN: f32 = 13.0;
pub const CROUCH_SPEED: f32 = 5.0;
pub const GROUND_ACCEL: f32 = 80.0;
pub const GRAV: f32 = 34.0;
pub const JUMP_V: f32 = 11.5;
pub const AIR_JUMP_V: f32 = 10.5;
pub const COYOTE: f32 = 0.12;
pub const JUMP_BUFFER: f32 = 0.14;
pub const BHOP_GRACE: f32 = 0.2;
pub const AIR_ACCEL: f32 = 38.0;
pub const MAX_SPEED: f32 = 95.0;
pub const DASH_SPEED: f32 = 38.0;
pub const DASH_TIME: f32 = 0.17;
pub const WALLRUN_TIME: f32 = 1.7;
pub const WALLRUN_SPEED: f32 = 16.0;
pub const HOOK_RANGE: f32 = 75.0;
pub const HOOK_PULL: f32 = 46.0;
pub const HOOK_REEL: f32 = 15.0;
pub const STAND_H: f32 = 1.8;
pub const CROUCH_H: f32 = 1.0;
pub const HP_MAX: f32 = 100.0;

#[derive(Clone, Copy)]
pub struct Hook {
    pub point: Vec3,
    pub len: f32,
}

#[derive(Component)]
pub struct Player {
    pub body: Body,
    pub yaw: f32,
    pub pitch: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub since_hurt: f32,
    pub invuln: f32,
    pub coyote: f32,
    pub jump_buf: f32,
    pub bhop_t: f32,
    pub air_jumps: u32,
    pub sliding: bool,
    pub slide_cd: f32,
    pub dash_t: f32,
    pub dash_dir: Vec3,
    pub dash_pre: f32,
    pub dash_charges: f32,
    pub wallrun: Option<(Vec3, f32)>,
    pub wall_cd: f32,
    pub hooks: [Option<Hook>; 2],
    pub bob: f32,
    pub roll: f32,
    pub eye: f32,
    pub land_dip: f32,
    pub fov_extra: f32,
    pub dead: bool,
    pub third_person: bool,
    pub pad_cd: f32,
    pub lava_cd: f32,
    pub last_normal: Vec3,
    pub air_time: f32,
    pub flat_speed: f32,
    pub anim_phase: f32,
    pub bhop_chain: u32,
    pub bhop_show: f32,
    pub recoil: f32,
    pub since_shot: f32,
    pub aim: f32,
}

impl Player {
    pub fn new() -> Self {
        Self {
            body: Body::new(SPAWN, 0.38, STAND_H),
            yaw: 0.0,
            pitch: 0.0,
            hp: HP_MAX,
            max_hp: HP_MAX,
            since_hurt: 99.0,
            invuln: 1.5,
            coyote: 0.0,
            jump_buf: 0.0,
            bhop_t: 9.0,
            air_jumps: 1,
            sliding: false,
            slide_cd: 0.0,
            dash_t: 0.0,
            dash_dir: Vec3::Z,
            dash_pre: 0.0,
            dash_charges: 2.0,
            wallrun: None,
            wall_cd: 0.0,
            hooks: [None, None],
            bob: 0.0,
            roll: 0.0,
            eye: 1.62,
            land_dip: 0.0,
            fov_extra: 0.0,
            dead: false,
            third_person: false,
            pad_cd: 0.0,
            lava_cd: 0.0,
            last_normal: Vec3::Y,
            air_time: 0.0,
            flat_speed: 0.0,
            anim_phase: 0.0,
            bhop_chain: 0,
            bhop_show: 0.0,
            recoil: 0.0,
            since_shot: 9.0,
            aim: 0.0,
        }
    }
    pub fn eye_pos(&self) -> Vec3 {
        self.body.pos + Vec3::Y * self.eye
    }
    pub fn rot(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }
    pub fn forward(&self) -> Vec3 {
        self.rot() * Vec3::NEG_Z
    }
    pub fn hspeed(&self) -> f32 {
        Vec3::new(self.body.vel.x, 0.0, self.body.vel.z).length()
    }
    pub fn reset(&mut self, hp: f32) {
        *self = Player { third_person: self.third_person, ..Player::new() };
        self.max_hp = hp;
        self.hp = hp;
    }
}

#[derive(Component)]
pub struct Hero {
    pub rig: Rig,
    pub style: ModelStyle,
}

fn hero_look(style: ModelStyle) -> Look {
    match style {
        ModelStyle::Roblox => Look { skin: [245, 205, 48], shirt: [196, 40, 28], pants: [40, 127, 71], ..default() },
        ModelStyle::Realistic => Look { shirt: [210, 120, 40], pants: [38, 42, 56], skin: [225, 178, 146], hair: [30, 24, 20], ..default() },
    }
}

/// Rebuild the third-person body when the model style is switched in the settings.
pub fn rebuild_hero(settings: Res<Settings>, mut c: Commands, mut g: ResMut<Gfx>, mut mats: ResMut<Assets<StandardMaterial>>, mut q: Query<(Entity, &mut Hero)>) {
    let Ok((e, mut hero)) = q.single_mut() else { return };
    if hero.style == settings.style {
        return;
    }
    for r in &hero.rig.roots {
        c.entity(*r).despawn();
    }
    hero.rig = models::spawn_humanoid(&mut c, e, &mut g, &mut mats, hero_look(settings.style), settings.style);
    hero.style = settings.style;
}

/// Horizontal FOV (deg) -> vertical FOV (rad) for a given aspect.
pub fn vfov(h_deg: f32, aspect: f32) -> f32 {
    let h = h_deg.clamp(30.0, 165.0).to_radians();
    (2.0 * ((h * 0.5).tan() / aspect.max(0.3)).atan()).clamp(0.2, 2.9)
}

fn steer(v: Vec3, wish: Vec3, rate: f32, dt: f32) -> Vec3 {
    let sp = v.length();
    if sp < 0.01 || wish.length() < 0.01 {
        return v;
    }
    let cur = v / sp;
    let tgt = wish.normalize();
    let ang = cur.angle_between(tgt);
    if ang < 1e-4 {
        return v;
    }
    let t = (rate * dt / ang).min(1.0);
    cur.lerp(tgt, t).normalize_or_zero() * sp
}

fn move_towards3(v: Vec3, t: Vec3, step: f32) -> Vec3 {
    let d = t - v;
    let l = d.length();
    if l <= step || l < 1e-6 { t } else { v + d / l * step }
}

pub fn spawn_player(mut commands: Commands, mut g: ResMut<Gfx>, mut mats: ResMut<Assets<StandardMaterial>>, settings: Res<Settings>) {
    let root = commands.spawn((PlayerTag, Transform::from_translation(SPAWN), Visibility::default())).id();
    let rig = models::spawn_humanoid(&mut commands, root, &mut g, &mut mats, hero_look(settings.style), settings.style);
    commands.entity(root).insert((Player::new(), Hero { rig, style: settings.style }));

    let aspect = 16.0 / 9.0;
    let fov = vfov(settings.fov, aspect);
    commands.spawn((
        WorldCamera,
        IsDefaultUiCamera, // UI lives on the world camera: a translucent UI layer on the second camera would black out the world
        Camera3d::default(),
        Camera { order: 0, ..default() },
        Projection::from(PerspectiveProjection { fov, near: 0.06, far: 2200.0, ..default() }),
        Tonemapping::TonyMcMapface,
        Bloom::NATURAL,
        Msaa::Sample4,
        DistanceFog { color: Color::srgb(0.6, 0.7, 0.85), falloff: FogFalloff::Exponential { density: 0.003 }, ..default() },
        RenderLayers::layer(0),
        Transform::from_translation(SPAWN + Vec3::Y * 1.6),
    ));
    commands.spawn((
        ViewCamera,
        Camera3d::default(),
        Camera { order: 1, clear_color: ClearColorConfig::None, ..default() },
        Projection::from(PerspectiveProjection { fov: vfov(78.0, aspect), near: 0.02, far: 20.0, ..default() }),
        Tonemapping::TonyMcMapface,
        Msaa::Sample4,
        RenderLayers::layer(VIEW_LAYER),
        Transform::from_translation(SPAWN + Vec3::Y * 1.6),
    ));
    let _ = Fxaa::default();
}

pub fn ceiling_blocked(level: &Level, pos: Vec3) -> bool {
    collision::raycast(level, pos + Vec3::Y * 0.9, Vec3::Y, 0.95).is_some()
}

/// Pick a grapple target: anchors near the crosshair first, else any surface.
pub fn pick_hook(level: &Level, eye: Vec3, fwd: Vec3, range: f32) -> Option<Vec3> {
    let mut best: Option<(f32, Vec3)> = None;
    for a in &level.hooks {
        let to = *a - eye;
        let d = to.length();
        if d < 3.0 || d > range {
            continue;
        }
        let ang = fwd.angle_between(to);
        if ang < 0.17 && best.is_none_or(|(b, _)| ang < b) && collision::los(level, eye, *a) {
            best = Some((ang, *a));
        }
    }
    if let Some((_, p)) = best {
        return Some(p);
    }
    collision::raycast(level, eye, fwd, range).map(|h| h.point + h.normal * 0.05)
}

#[allow(clippy::too_many_arguments)]
pub fn player_update(
    time: Res<Time>,
    input: Res<PlayerInput>,
    level: Res<Level>,
    perks: Res<Perks>,
    mut stats: ResMut<Stats>,
    mut q: Query<(&mut Player, &mut Transform)>,
    mut hurt: MessageWriter<Hurt>,
    mut ev: MessageWriter<PEvent>,
    mut say: MessageWriter<Say>,
    mut shake: ResMut<Shake>,
    settings: Res<Settings>,
) {
    let Ok((mut p, mut tr)) = q.single_mut() else { return };
    let dt = time.delta_secs().clamp(0.0, 0.05);
    if dt <= 0.0 {
        return;
    }
    if p.dead {
        return;
    }
    p.yaw -= input.look.x;
    p.pitch = (p.pitch - input.look.y).clamp(-1.54, 1.54);
    if input.view_pressed {
        p.third_person = !p.third_person;
    }
    p.max_hp = HP_MAX + perks.hp_add;

    // ---- timers
    p.since_hurt += dt;
    p.invuln = (p.invuln - dt).max(0.0);
    p.slide_cd = (p.slide_cd - dt).max(0.0);
    p.wall_cd = (p.wall_cd - dt).max(0.0);
    p.pad_cd = (p.pad_cd - dt).max(0.0);
    p.lava_cd = (p.lava_cd - dt).max(0.0);
    p.bhop_show = (p.bhop_show - dt).max(0.0);
    p.since_shot += dt;
    // recoil recovery: the view settles back down once you stop firing
    if p.since_shot > 0.14 && p.recoil > 0.0 {
        let rec = (p.recoil * 4.0 + 0.02) * dt;
        let rec = rec.min(p.recoil);
        p.pitch = (p.pitch - rec).max(-1.54);
        p.recoil -= rec;
    }
    p.dash_charges = (p.dash_charges + dt / 1.1).min(2.0);
    if p.since_hurt > 4.0 && p.hp < p.max_hp {
        p.hp = (p.hp + 7.0 * dt).min(p.max_hp);
    }
    // holding jump = automatic bunny-hop
    p.jump_buf = if input.jump_pressed || (input.jump_held && p.body.grounded) { JUMP_BUFFER } else { (p.jump_buf - dt).max(0.0) };

    let yawq = Quat::from_rotation_y(p.yaw);
    let fwd = yawq * Vec3::NEG_Z;
    let right = yawq * Vec3::X;
    let wish_raw = fwd * input.mv.y + right * input.mv.x;
    let wish = if wish_raw.length() > 1.0 { wish_raw.normalize() } else { wish_raw };
    let has_wish = wish.length() > 0.08;
    let run_speed = RUN * perks.run;
    let grounded = p.body.grounded;
    let mut vel = p.body.vel;
    let flat_v = |v: Vec3| Vec3::new(v.x, 0.0, v.z);

    p.coyote = if grounded { COYOTE } else { (p.coyote - dt).max(0.0) };
    if grounded {
        p.air_jumps = perks.air;
        p.bhop_t += dt;
        if p.bhop_t > BHOP_GRACE + 0.25 {
            p.bhop_chain = 0;
        }
        p.air_time = 0.0;
        p.wallrun = None;
    } else {
        p.air_time += dt;
    }

    // ---- pads / lava underfoot
    if grounded && let Some(gi) = p.body.ground {
        let s = level.solids[gi];
        match s.tag {
            Tag::Jump if p.pad_cd <= 0.0 => {
                vel.y = s.power;
                p.pad_cd = 0.25;
                p.body.grounded = false;
                stats.add_style(4.0);
                say.write(Say { text: t(settings.lang, "BOOST!", "БУСТ!").into(), big: false, color: Color::srgb(0.4, 1.0, 0.5) });
            }
            Tag::Bounce if p.pad_cd <= 0.0 => {
                vel.y = s.power;
                vel += flat_v(vel) * 0.1;
                p.pad_cd = 0.25;
                p.body.grounded = false;
            }
            Tag::Boost if p.pad_cd <= 0.0 => {
                let d = norm_or(Vec3::new(s.dir.x, 0.0, s.dir.z), fwd);
                let sp = flat_v(vel).length().max(s.power);
                vel.x = d.x * sp;
                vel.z = d.z * sp;
                vel.y = vel.y.max(2.5);
                p.pad_cd = 0.25;
                p.body.grounded = false;
                stats.add_style(3.0);
            }
            Tag::Lava if p.lava_cd <= 0.0 => {
                p.lava_cd = 0.3;
                vel.y = 9.0;
                p.body.grounded = false;
                hurt.write(Hurt { amount: 14.0, from: p.body.pos, pierce: true });
            }
            _ => {}
        }
    }
    let grounded = p.body.grounded;

    // ---- slide / crouch
    let hsp = flat_v(vel).length();
    if grounded && input.slide_pressed && !p.sliding && hsp > 6.5 && p.slide_cd <= 0.0 {
        p.sliding = true;
        p.slide_cd = 0.5;
        let boost = (hsp * 1.1 + 1.5).min(hsp + 6.0);
        let d = norm_or(flat_v(vel), fwd);
        vel.x = d.x * boost;
        vel.z = d.z * boost;
        ev.write(PEvent::SlideStart);
        stats.add_style(3.0);
    }
    if p.sliding && (!input.slide_held || hsp < 3.0 || !grounded && p.air_time > 0.35) {
        p.sliding = false;
    }
    let crouching = p.sliding || (input.slide_held && grounded);
    let target_h = if crouching { CROUCH_H } else { STAND_H };
    if target_h < p.body.height {
        p.body.height = target_h;
    } else if target_h > p.body.height && !ceiling_blocked(&level, p.body.pos) {
        p.body.height = target_h;
    }
    p.eye = damp(p.eye, if p.body.height < 1.5 { 0.85 } else { 1.62 }, 14.0, dt);

    // ---- dash
    if input.dash_pressed && p.dash_charges >= 1.0 && p.dash_t <= 0.0 {
        let d = if has_wish { wish.normalize() } else if grounded { fwd } else { p.forward() };
        p.dash_charges -= 1.0;
        p.dash_t = DASH_TIME;
        p.dash_dir = d;
        p.dash_pre = flat_v(vel).length();
        ev.write(PEvent::Dash);
        shake.add(0.18);
        stats.add_style(3.0);
        p.sliding = false;
    }

    if p.dash_t > 0.0 {
        p.dash_t -= dt;
        vel = p.dash_dir * DASH_SPEED;
        if p.dash_dir.y.abs() < 0.2 {
            vel.y = if grounded { 0.0 } else { vel.y.max(-1.0) * 0.0 + 0.5 };
        }
        if p.dash_t <= 0.0 {
            let keep = p.dash_pre.max(18.0);
            let d = norm_or(flat_v(p.dash_dir), fwd);
            vel = Vec3::new(d.x * keep, p.dash_dir.y * 6.0, d.z * keep);
        }
        if p.jump_buf > 0.0 && grounded {
            p.dash_t = 0.0;
            let d = norm_or(flat_v(p.dash_dir), fwd);
            vel = Vec3::new(d.x * 26.0, JUMP_V + 1.0, d.z * 26.0);
            p.jump_buf = 0.0;
            p.coyote = 0.0;
            ev.write(PEvent::Jump);
            stats.add_style(4.0);
        }
    } else if grounded {
        // ---- ground movement
        let mut vh = flat_v(vel);
        let speed = vh.length();
        if p.sliding {
            let n = p.body.ground_normal;
            let gt = Vec3::NEG_Y * GRAV - n * (Vec3::NEG_Y * GRAV).dot(n);
            let new_speed = (speed - (0.8 + speed * 0.012) * dt).max(0.0);
            if speed > 0.01 {
                vh *= new_speed / speed;
            }
            vh += Vec3::new(gt.x, 0.0, gt.z) * dt * 1.15;
            vh = steer(vh, wish, 1.7, dt);
        } else {
            let tgt_speed = if crouching { CROUCH_SPEED } else { run_speed };
            if has_wish {
                if speed <= tgt_speed * 1.02 {
                    vh = move_towards3(vh, wish * tgt_speed, GROUND_ACCEL * dt);
                } else {
                    vh = steer(vh, wish, 7.0, dt);
                    let ns = (speed - (2.5 + speed * 0.045) * dt).max(tgt_speed);
                    vh = norm_or(vh, fwd) * ns;
                }
            } else if p.jump_buf <= 0.0 {
                let dec = if speed > run_speed { 10.0 } else { 70.0 };
                vh = move_towards3(vh, Vec3::ZERO, dec * dt);
            }
            // gravity along ramps while running
            let n = p.body.ground_normal;
            if n.y < 0.98 {
                let gt = Vec3::NEG_Y * GRAV - n * (Vec3::NEG_Y * GRAV).dot(n);
                vh += Vec3::new(gt.x, 0.0, gt.z) * dt * 0.35;
            }
        }
        vel.x = vh.x;
        vel.z = vh.z;
        vel.y = -2.0;
        p.last_normal = p.body.ground_normal;

        // ---- jump
        if p.jump_buf > 0.0 && p.coyote > 0.0 {
            let sp = vh.length();
            let d = norm_or(vh, fwd);
            let mut new_sp = sp;
            let mut jv = JUMP_V;
            if p.sliding {
                new_sp = (sp * 1.14).min(46.0);
                jv = JUMP_V * 0.92;
                p.sliding = false;
                stats.add_style(7.0);
                say.write(Say { text: t(settings.lang, "slide hop", "слайд-хоп").into(), big: false, color: Color::srgb(0.5, 0.9, 1.0) });
            } else if p.bhop_t < BHOP_GRACE && sp > run_speed * 0.9 {
                new_sp = (sp * 1.035).min(42.0);
                p.bhop_chain += 1;
                p.bhop_show = 1.8;
                stats.max_bhop = stats.max_bhop.max(p.bhop_chain);
                stats.add_style(2.0 + p.bhop_chain as f32 * 0.5);
            } else {
                p.bhop_chain = 0;
            }
            if p.body.ground_normal.y < 0.97 {
                // jumping off a ramp keeps the slope's vertical speed
                let up = -(p.body.ground_normal.x * d.x + p.body.ground_normal.z * d.z) / p.body.ground_normal.y.max(0.3);
                jv += (up * sp * 0.6).clamp(0.0, 9.0);
            }
            vel.x = d.x * new_sp;
            vel.z = d.z * new_sp;
            vel.y = jv;
            p.jump_buf = 0.0;
            p.coyote = 0.0;
            p.bhop_t = 0.0;
            p.body.grounded = false;
            ev.write(PEvent::Jump);
        }
    } else {
        // ---- air movement
        let hooking = p.hooks.iter().any(|h| h.is_some());
        let g = if p.wallrun.is_some() { GRAV * 0.12 } else if hooking { GRAV * 0.75 } else { GRAV };
        vel.y = (vel.y - g * dt).max(-75.0);
        let mut vh = flat_v(vel);
        let sp = vh.length();
        if has_wish {
            if sp > run_speed {
                vh = steer(vh, wish, 3.4, dt);
            } else {
                vh = move_towards3(vh, wish * run_speed, AIR_ACCEL * dt);
            }
        }
        vh *= 1.0 - 0.02 * dt;
        vel.x = vh.x;
        vel.z = vh.z;

        // wall-run detection
        let chest = p.body.pos + Vec3::Y * 1.0;
        if p.wallrun.is_none() && p.wall_cd <= 0.0 && sp > 6.0 && vel.y < 7.0 && p.air_time > 0.12 && !crouching {
            for side in [-1.0f32, 1.0] {
                if let Some(h) = collision::raycast(&level, chest, right * side, 0.8)
                    && h.normal.y.abs() < 0.3
                    && (has_wish || sp > 10.0)
                {
                    p.wallrun = Some((h.normal, 0.0));
                    stats.add_style(5.0);
                    break;
                }
            }
        }
        let mut wall_jump_from: Option<Vec3> = None;
        if let Some((n0, wt)) = p.wallrun {
            let still = [right, -right].iter().find_map(|d| collision::raycast(&level, chest, *d, 1.0).filter(|h| h.normal.dot(n0) > 0.7));
            match still {
                Some(h) if wt < WALLRUN_TIME && p.air_time > 0.0 => {
                    let n = h.normal;
                    let mut tan = n.cross(Vec3::Y).normalize_or_zero();
                    if tan.dot(vh) < 0.0 || (vh.length() < 1.0 && tan.dot(fwd) < 0.0) {
                        tan = -tan;
                    }
                    let spd = sp.max(WALLRUN_SPEED).min(60.0);
                    let tv = tan * spd - n * 2.0;
                    vel.x = damp(vel.x, tv.x, 12.0, dt);
                    vel.z = damp(vel.z, tv.z, 12.0, dt);
                    vel.y = approach(vel.y, -1.2, 28.0 * dt);
                    p.wallrun = Some((n, wt + dt));
                    if p.jump_buf > 0.0 {
                        wall_jump_from = Some(n);
                    }
                }
                _ => {
                    p.wallrun = None;
                    p.wall_cd = 0.25;
                }
            }
        } else if p.jump_buf > 0.0 && p.body.bumped && p.body.bump_normal.y.abs() < 0.3 && p.coyote <= 0.0 {
            wall_jump_from = Some(p.body.bump_normal);
        }
        if let Some(n) = wall_jump_from {
            let tan = norm_or(n.cross(Vec3::Y), fwd);
            let tan = if tan.dot(vh) < 0.0 { -tan } else { tan };
            let spd = sp.max(10.0) * 1.05;
            vel = n * 9.0 + tan * spd + Vec3::Y * 11.0;
            p.wallrun = None;
            p.wall_cd = 0.3;
            p.jump_buf = 0.0;
            p.air_jumps = p.air_jumps.max(perks.air);
            ev.write(PEvent::WallJump(n));
            stats.add_style(8.0);
        } else if p.jump_buf > 0.0 && p.air_jumps > 0 && p.coyote <= 0.0 && p.wallrun.is_none() {
            p.air_jumps -= 1;
            vel.y = AIR_JUMP_V;
            if has_wish {
                let sp2 = flat_v(vel).length().max(run_speed * 0.9);
                vel.x = wish.x * sp2;
                vel.z = wish.z * sp2;
            }
            p.jump_buf = 0.0;
            ev.write(PEvent::AirJump);
        }
    }

    // ---- grapple hooks
    let eye = p.eye_pos();
    let fwd3 = p.forward();
    for slot in 0..2 {
        let (pr, held) = if slot == 0 { (input.hook_l_pressed, input.hook_l_held) } else { (input.hook_r_pressed, input.hook_r_held) };
        if pr && let Some(pt) = pick_hook(&level, eye, fwd3, HOOK_RANGE * perks.hook) {
            p.hooks[slot] = Some(Hook { point: pt, len: (pt - eye).length() });
            ev.write(PEvent::HookFire(pt));
        }
        if !held {
            p.hooks[slot] = None;
        }
    }
    let n_hooks = p.hooks.iter().flatten().count();
    if n_hooks > 0 {
        let center = p.body.pos + Vec3::Y * 1.0;
        for slot in 0..2 {
            if let Some(mut h) = p.hooks[slot] {
                let to = h.point - center;
                let dist = to.length();
                if dist < 2.5 {
                    p.hooks[slot] = None;
                    continue;
                }
                let dir = to / dist;
                vel += dir * HOOK_PULL * dt * if n_hooks == 2 { 0.8 } else { 1.0 };
                h.len = (h.len.min(dist) - HOOK_REEL * dt).max(2.0);
                if dist > h.len {
                    let out = -vel.dot(dir);
                    if out > 0.0 {
                        vel += dir * out * 0.85;
                    }
                    vel += dir * (dist - h.len) * 6.0 * dt;
                }
                p.hooks[slot] = Some(h);
            }
        }
        p.sliding = false;
        if n_hooks == 2 {
            stats.add_style(1.5 * dt * 10.0);
            stats.dual_hook = true;
        }
    }

    // ---- integrate
    if vel.length() > MAX_SPEED {
        vel = vel.normalize() * MAX_SPEED;
    }
    let was_grounded = p.body.grounded || grounded;
    let pre_vy = vel.y;
    p.body.vel = sane(vel);
    collision::step(&level, &mut p.body, dt);

    // landing / ramp launch
    if !was_grounded && p.body.grounded {
        let impact = (-pre_vy).max(0.0);
        p.land_dip = (impact / 25.0).clamp(0.0, 1.0);
        ev.write(PEvent::Land(impact));
        if impact > 14.0 {
            shake.add(0.12 + impact * 0.004);
        }
        p.bhop_t = 0.0;
    } else if was_grounded && !p.body.grounded && p.body.vel.y <= 0.5 && p.jump_buf <= 0.0 {
        let n = p.last_normal;
        let vh = flat_v(p.body.vel);
        let d = norm_or(vh, fwd);
        let up = -(n.x * d.x + n.z * d.z) / n.y.max(0.3);
        if up > 0.12 && p.dash_t <= 0.0 {
            p.body.vel.y = (vh.length() * up * 0.95).clamp(0.0, 22.0);
            stats.add_style(2.0);
        }
    }
    if p.body.head_hit {
        p.body.vel.y = p.body.vel.y.min(0.0);
    }

    // fell out of the world
    if p.body.pos.y < -25.0 {
        p.body.pos = SPAWN;
        p.body.vel = Vec3::ZERO;
        hurt.write(Hurt { amount: 25.0, from: SPAWN, pierce: true });
    }

    p.flat_speed = damp(p.flat_speed, p.hspeed(), 10.0, dt);
    p.anim_phase += p.hspeed().min(28.0) * 0.52 * dt;
    tr.translation = p.body.pos;
    tr.rotation = Quat::from_rotation_y(p.yaw);
}

pub fn player_damage(
    mut hurt: MessageReader<Hurt>,
    mut q: Query<&mut Player>,
    mut perks: ResMut<Perks>,
    mut stats: ResMut<Stats>,
    mut shake: ResMut<Shake>,
    mut next: ResMut<NextState<GameState>>,
    mut ev: MessageWriter<PEvent>,
    mut say: MessageWriter<Say>,
    settings: Res<Settings>,
) {
    let Ok(mut p) = q.single_mut() else { return };
    for h in hurt.read() {
        if p.dead || p.invuln > 0.0 || h.amount <= 0.0 {
            continue;
        }
        if !h.pierce && perks.shield > 0 {
            perks.shield -= 1;
            shake.add(0.2);
            p.invuln = 0.35;
            say.write(Say { text: t(settings.lang, "shield!", "щит!").into(), big: false, color: Color::srgb(0.4, 0.8, 1.0) });
            continue;
        }
        p.hp -= h.amount;
        p.since_hurt = 0.0;
        stats.hurt_this_wave = true;
        stats.combo = 0;
        stats.style = (stats.style - 18.0).max(0.0);
        shake.add((h.amount / 60.0).clamp(0.08, 0.5));
        if p.hp <= 0.0 {
            if perks.lives > 0 {
                perks.lives -= 1;
                p.hp = p.max_hp;
                p.invuln = 2.5;
                say.write(Say { text: t(settings.lang, "EXTRA LIFE!", "ЕЩЁ ЖИЗНЬ!").into(), big: true, color: Color::srgb(1.0, 0.9, 0.3) });
            } else {
                p.hp = 0.0;
                p.dead = true;
                ev.write(PEvent::Died);
                next.set(GameState::Dead);
            }
        }
    }
}

/// External push (explosions, kicks of enemies...) applied to the player.
pub fn push_player(p: &mut Player, impulse: Vec3) {
    p.body.vel += sane(impulse);
    p.body.grounded = false;
    p.coyote = 0.0;
}

#[allow(clippy::too_many_arguments)]
pub fn camera_update(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    level: Res<Level>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut shake: ResMut<Shake>,
    mut pq: Query<&mut Player>,
    mut wc: Query<(&mut Transform, &mut Projection, &mut Msaa), (With<WorldCamera>, Without<ViewCamera>)>,
    mut vc: Query<(&mut Transform, &mut Projection, &mut Camera, &mut Msaa), (With<ViewCamera>, Without<WorldCamera>)>,
) {
    let (Ok(mut p), Ok((mut wt, mut wp, mut wm)), Ok((mut vt, mut vp, mut vcam, mut vm))) = (pq.single_mut(), wc.single_mut(), vc.single_mut()) else { return };
    let dt = time.delta_secs().clamp(0.0, 0.1);
    let t = time.elapsed_secs();
    let aspect = window.width() / window.height().max(1.0);

    let right = Quat::from_rotation_y(p.yaw) * Vec3::X;
    let vel = p.body.vel;
    let mut roll_target = -(vel.dot(right) / 25.0).clamp(-1.0, 1.0) * 0.05;
    if let Some((n, _)) = p.wallrun {
        roll_target += -n.dot(right).signum() * 0.2;
    }
    p.roll = damp(p.roll, roll_target, 9.0, dt);
    p.land_dip = damp(p.land_dip, 0.0, 7.0, dt);
    if p.body.grounded && !p.sliding {
        p.bob += dt * p.hspeed().min(26.0) * 0.55;
    }
    let sp_n = (p.hspeed() / RUN).min(1.5);
    let bob_amt = if p.body.grounded && !p.sliding { sp_n } else { 0.0 };
    let bob = Vec3::new((p.bob).cos() * 0.025, (p.bob * 2.0).sin() * 0.035, 0.0) * bob_amt;

    shake.trauma = (shake.trauma - dt * 1.6).max(0.0);
    let amp = shake.trauma * shake.trauma * settings.shake;
    let sh = Vec3::new((t * 53.0).sin(), (t * 61.0 + 1.3).sin(), (t * 47.0 + 2.1).sin()) * amp * 0.1;
    let sh_roll = (t * 43.0 + 0.7).sin() * amp * 0.07;

    let kick_t = ((p.flat_speed - 14.0) / 70.0).clamp(0.0, 1.0) * 16.0 + if p.dash_t > 0.0 { 9.0 } else { 0.0 };
    p.fov_extra = damp(p.fov_extra, kick_t, 5.0, dt);
    let hfov = ((settings.fov + p.fov_extra) * (1.0 - 0.38 * p.aim)).min(165.0);

    // bodycam: slow breathing / chest sway
    let (sy, sp_, sr) = if settings.bodycam {
        let k = 1.0 - 0.6 * p.aim;
        ((t * 0.9).sin() * 0.0022 * k, (t * 1.3 + 1.0).sin() * 0.0018 * k, (t * 0.6).sin() * 0.003 * k)
    } else {
        (0.0, 0.0, 0.0)
    };
    let rot = Quat::from_euler(EulerRot::YXZ, p.yaw + sy, p.pitch + sp_, p.roll + sh_roll + sr);
    let eye = p.eye_pos() - Vec3::Y * (p.land_dip * 0.22);
    let mut pos = eye + rot * (bob + sh);
    if p.third_person {
        let back = rot * Vec3::Z;
        let want = 4.2;
        let d = collision::raycast(&level, eye, back + Vec3::Y * 0.1, want).map(|h| (h.t - 0.3).max(0.4)).unwrap_or(want);
        pos = eye + (back + Vec3::Y * 0.1).normalize() * d + Vec3::Y * 0.25;
    }
    wt.translation = pos;
    wt.rotation = rot;
    if let Projection::Perspective(pp) = wp.as_mut() {
        let f = vfov(hfov, aspect);
        if (pp.fov - f).abs() > 1e-4 {
            pp.fov = f;
        }
    }
    vt.translation = pos;
    vt.rotation = rot;
    if let Projection::Perspective(pp) = vp.as_mut() {
        let f = vfov(78.0 * (1.0 - 0.18 * p.aim), aspect);
        if (pp.fov - f).abs() > 1e-4 {
            pp.fov = f;
        }
    }
    vcam.is_active = !p.third_person;

    let want = match settings.quality {
        crate::settings::Quality::Low => Msaa::Off,
        crate::settings::Quality::Medium | crate::settings::Quality::High => Msaa::Sample4, // only 1 and 4 samples are guaranteed everywhere
    };
    if *wm != want {
        *wm = want;
    }
    if *vm != want {
        *vm = want;
    }
}

pub fn animate_hero(
    time: Res<Time>,
    pq: Query<(Entity, &Player, &Hero)>,
    mut tr: Query<&mut Transform>,
    mut vis: Query<&mut Visibility>,
) {
    let _ = time;
    let Ok((e, p, hero)) = pq.single() else { return };
    if let Ok(mut v) = vis.get_mut(e) {
        let want = if p.third_person { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if let Ok(mut t) = tr.get_mut(e) {
        t.rotation = Quat::from_rotation_y(p.yaw + std::f32::consts::PI);
    }
    if !p.third_person {
        return;
    }
    let pose = Pose {
        phase: p.anim_phase,
        speed: (p.flat_speed / 11.0).min(1.0),
        air: !p.body.grounded,
        sliding: p.sliding,
        attack: 0.0,
        lean: (p.flat_speed / 40.0).min(1.0),
    };
    models::animate(&hero.rig, pose, &mut tr);
}
