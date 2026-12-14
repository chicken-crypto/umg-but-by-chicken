//! Weapons (hitscan blaster, shotgun blast, kick, items), explosions and
//! destructible props.
use crate::collision::{self, Level};
use crate::core::*;
use crate::enemy::{self, Enemy, HitMark};
use crate::fx::{self, FxBudget};
use crate::gfx::{Gfx, Sfx};
use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use crate::input::PlayerInput;
use crate::perks::Perks;
use crate::player::{self, Player};
use crate::settings::Settings;
use crate::util::*;
use crate::viewmodel::ViewState;
use crate::world::Prop;
use bevy::prelude::*;
use std::collections::VecDeque;

#[derive(Resource)]
pub struct Weapon {
    pub cd: f32,
    pub kick_cd: f32,
    pub kick_pending: f32,
    pub mag: u32,
    /// seconds left of the current reload (0 = not reloading)
    pub reload: f32,
    pub burst: u32,
    pub idle: f32,
    pub tail_pending: bool,
}

impl Default for Weapon {
    fn default() -> Self {
        Self { cd: 0.0, kick_cd: 0.0, kick_pending: 0.0, mag: 30, reload: 0.0, burst: 0, idle: 9.0, tail_pending: false }
    }
}

pub const RELOAD_TIME: f32 = 2.3;

fn play(c: &mut Commands, h: Handle<AudioSource>, vol: f32, speed: f32) {
    c.spawn((AudioPlayer::<AudioSource>(h), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(vol)).with_speed(speed)));
}

#[derive(Clone, Copy)]
enum Target {
    World,
    Enemy(Entity, bool),
    Prop(Entity),
}

struct Impact {
    pos: Vec3,
    normal: Vec3,
    target: Target,
    t: f32,
}

fn trace(level: &Level, o: Vec3, d: Vec3, max: f32, enemies: &[(Entity, Vec3, f32)], props: &[(Entity, usize)]) -> Option<Impact> {
    let world = collision::raycast(level, o, d, max);
    let tw = world.map(|h| h.t).unwrap_or(max);
    let mut best: Option<Impact> = None;
    for (e, pos, sc) in enemies {
        let head_c = *pos + Vec3::Y * 1.76 * sc;
        let th = collision::ray_sphere(o, d, head_c, 0.17 * sc);
        let tb = collision::ray_vcylinder(o, d, *pos, 0.36 * sc, 1.62 * sc);
        let (t, head) = match (th, tb) {
            (Some(a), Some(b)) => if a <= b + 0.02 { (a, true) } else { (b, false) },
            (Some(a), None) => (a, true),
            (None, Some(b)) => (b, false),
            _ => continue,
        };
        if t < tw && t < max && best.as_ref().is_none_or(|b| t < b.t) {
            best = Some(Impact { pos: o + d * t, normal: -d, target: Target::Enemy(*e, head), t });
        }
    }
    if best.is_some() {
        return best;
    }
    world.map(|h| {
        let target = props.iter().find(|(_, s)| *s == h.solid).map(|(e, _)| Target::Prop(*e)).unwrap_or(Target::World);
        Impact { pos: h.point, normal: h.normal, target, t: h.t }
    })
}

#[allow(clippy::too_many_arguments)]
pub fn weapons_update(
    time: Res<Time>,
    input: Res<PlayerInput>,
    settings: Res<Settings>,
    touch: Res<TouchMode>,
    mut level: ResMut<Level>,
    mut perks: ResMut<Perks>,
    g: Res<Gfx>,
    mut c: Commands,
    mut budget: ResMut<FxBudget>,
    (mut vs, mut w, mut hm, mut shake, mut tfx): (ResMut<ViewState>, ResMut<Weapon>, ResMut<HitMark>, ResMut<Shake>, ResMut<TimeFx>),
    mut pq: Query<&mut Player>,
    mut eq: Query<(Entity, &mut Enemy)>,
    mut props: Query<(Entity, &mut Prop)>,
    (mut boom, mut say): (MessageWriter<Boom>, MessageWriter<Say>),
    sfx: Res<Sfx>,
) {
    let Ok(mut p) = pq.single_mut() else { return };
    let dt = time.delta_secs().clamp(0.0, 0.05);
    w.cd = (w.cd - dt).max(0.0);
    w.kick_cd = (w.kick_cd - dt).max(0.0);
    w.idle += dt;
    hm.t = (hm.t - dt).max(0.0);
    if p.dead {
        return;
    }
    let mag_size = 30 + perks.mag;
    // ---- reload
    if w.reload > 0.0 {
        w.reload -= dt;
        vs.reload = 1.0 - (w.reload / RELOAD_TIME).clamp(0.0, 1.0);
        if w.reload <= 0.0 {
            w.reload = 0.0;
            w.mag = mag_size;
            vs.reload = 0.0;
        }
    } else if (input.reload_pressed && w.mag < mag_size) || (w.mag == 0 && input.fire_pressed) {
        w.reload = RELOAD_TIME;
        vs.reload = 0.0;
    }
    let want_aim = if input.alt_held && w.reload <= 0.0 { 1.0 } else { 0.0 };
    p.aim = damp(p.aim, want_aim, 13.0, dt);
    let aim_k = p.aim;

    let rot = p.rot();
    let eye = p.eye_pos();
    let fwd = p.forward();
    let right = rot * Vec3::X;
    let up = rot * Vec3::Y;
    let muzzle = eye + rot * crate::viewmodel::HIP.lerp(crate::viewmodel::ADS, aim_k) + rot * Vec3::new(0.0, 0.035, -0.56);
    let enemies: Vec<(Entity, Vec3, f32)> = eq.iter().map(|(e, en)| (e, en.body.pos, en.scale)).collect();
    let prop_ids: Vec<(Entity, usize)> = props.iter().map(|(e, pr)| (e, pr.solid)).collect();

    // touch aim assist: nudge toward the enemy closest to the crosshair
    let mut aim = fwd;
    if touch.0 {
        let mut best = 0.1f32;
        for (_, pos, sc) in &enemies {
            let to = *pos + Vec3::Y * 1.2 * sc - eye;
            let ang = fwd.angle_between(to);
            if ang < best && to.length() < 60.0 {
                best = ang;
                aim = fwd.lerp(norm_or(to, fwd), 0.6).normalize();
            }
        }
    }

    let mut apply = |imp: &Impact,
                     dmg: f32,
                     push: f32,
                     dir: Vec3,
                     c: &mut Commands,
                     budget: &mut FxBudget,
                     eq: &mut Query<(Entity, &mut Enemy)>,
                     props: &mut Query<(Entity, &mut Prop)>,
                     boom: &mut MessageWriter<Boom>,
                     hm: &mut HitMark|
     -> bool {
        match imp.target {
            Target::Enemy(e, head) => {
                if let Ok((_, mut en)) = eq.get_mut(e) {
                    let d = if head { dmg * 2.5 } else { dmg };
                    enemy::damage_enemy(&mut en, d, dir * push + Vec3::Y * push * 0.2);
                    hm.t = 0.18;
                    hm.head = head;
                    hm.kill = false;
                    fx::sparks(c, &g, budget, imp.pos, imp.normal, if head { 8 } else { 4 });
                    if head {
                        fx::flash_light(c, budget, imp.pos, Color::srgb(1.0, 0.8, 0.3), 120_000.0, 0.08, 6.0);
                    }
                    return true;
                }
            }
            Target::Prop(e) => {
                if let Ok((_, mut pr)) = props.get_mut(e) {
                    pr.hp -= dmg;
                    fx::sparks(c, &g, budget, imp.pos, imp.normal, 4);
                    if pr.explosive || pr.hp <= 0.0 {
                        pr.hp = -1.0;
                    }
                    let _ = boom;
                }
            }
            Target::World => {
                fx::sparks(c, &g, budget, imp.pos, imp.normal, 3);
                fx::particle(c, &g, budget, 2, imp.pos + imp.normal * 0.05, imp.normal * 0.8, 0.5, 0.18, 0.0, 1.0, false);
            }
        }
        false
    };

    // ---- AK-47: full-auto, 600 rpm, climbing recoil with random drift
    if w.idle > 0.28 {
        w.burst = 0;
    }
    if input.fire_held && w.cd <= 0.0 && w.reload <= 0.0 && w.mag > 0 {
        w.mag -= 1;
        w.cd = 0.1 / perks.rate;
        w.burst += 1;
        w.idle = 0.0;
        w.tail_pending = true;
        p.since_shot = 0.0;
        let spread = (0.0035 + (w.burst as f32 * 0.0007).min(0.013) + (p.hspeed() / 60.0 * 0.012).min(0.012)) * (1.0 - 0.6 * aim_k);
        let d = norm_or(aim + right * rr(-spread, spread) + up * rr(-spread, spread), fwd);
        if let Some(imp) = trace(&level, eye, d, 150.0, &enemies, &prop_ids) {
            if w.burst % 3 == 1 {
                fx::tracer(&mut c, &g, muzzle, imp.pos, false, 0.03);
            }
            let fall = if imp.t > 45.0 { 0.75 } else { 1.0 };
            let hit_enemy = apply(&imp, 26.0 * fall, 3.0, d, &mut c, &mut budget, &mut eq, &mut props, &mut boom, &mut hm);
            if perks.boom_shots > 0 {
                perks.boom_shots -= 1;
                boom.write(Boom { pos: imp.pos + imp.normal * 0.3, radius: 3.5, dmg: 35.0, push: 12.0, by_player: true });
            }
            if perks.chain && hit_enemy {
                let mut n = 0;
                for (e2, pos2, sc) in &enemies {
                    if matches!(imp.target, Target::Enemy(e, _) if e == *e2) {
                        continue;
                    }
                    if pos2.distance(imp.pos) < 11.0 && n < 2 {
                        n += 1;
                        fx::tracer(&mut c, &g, imp.pos, *pos2 + Vec3::Y * 1.2 * sc, true, 0.05);
                        if let Ok((_, mut en)) = eq.get_mut(*e2) {
                            enemy::damage_enemy(&mut en, 9.0, Vec3::ZERO);
                        }
                    }
                }
            }
        } else if w.burst % 3 == 1 {
            fx::tracer(&mut c, &g, muzzle, eye + d * 150.0, false, 0.03);
        }
        // recoil: the view climbs and drifts; ADS tames it
        let kick = (0.0072 + rr(0.0, 0.0032) + (w.burst as f32).min(8.0) * 0.00035) * (1.0 - 0.42 * aim_k);
        p.pitch = (p.pitch + kick).min(1.5);
        p.recoil += kick;
        p.yaw += (rr(-0.0026, 0.0026) + (w.burst as f32 * 0.55).sin() * 0.0013) * (1.0 - 0.4 * aim_k);
        vs.recoil = 1.0;
        vs.flash = 1.0;
        shake.add(0.045 * (1.0 - 0.5 * aim_k));
        // sound: a shot sample, slightly detuned per round
        let idx = (next_u32() as usize) % sfx.shots.len();
        play(&mut c, sfx.shots[idx].clone(), 0.9, rr(0.96, 1.04));
        // ejected brass + muzzle effects
        let port = eye + rot * Vec3::new(0.2, -0.17, -0.45);
        fx::particle(&mut c, &g, &mut budget, 4, port, right * rr(2.0, 3.5) + up * rr(1.5, 2.6) + fwd * rr(-0.4, 0.6), 0.9, 0.032, 14.0, 0.2, false);
        fx::particle(&mut c, &g, &mut budget, 0, muzzle, fwd * rr(3.0, 9.0) + right * rr(-2.0, 2.0) + up * rr(-1.0, 2.0), 0.12, 0.05, 0.0, 2.0, true);
        fx::particle(&mut c, &g, &mut budget, 2, muzzle, fwd * rr(1.0, 3.0), 0.5, 0.12, 0.0, 2.0, false);
        fx::flash_light(&mut c, &mut budget, muzzle, Color::srgb(1.0, 0.8, 0.45), 260_000.0, 0.05, 11.0);
    } else if input.fire_held && w.cd <= 0.0 && w.reload <= 0.0 && w.mag == 0 {
        // empty: start reloading
        w.reload = RELOAD_TIME;
    }
    if !input.fire_held && w.tail_pending && w.burst >= 3 {
        w.tail_pending = false;
        play(&mut c, sfx.tail.clone(), 0.5, 1.0);
    } else if !input.fire_held {
        w.tail_pending = false;
    }

    // ---- kick
    if input.kick_pressed && w.kick_cd <= 0.0 {
        w.kick_cd = 0.6;
        w.kick_pending = 0.1;
        vs.kick_t = 0.32;
    }
    if w.kick_pending > 0.0 {
        w.kick_pending -= dt;
        if w.kick_pending <= 0.0 {
            let ff = norm_or(Vec3::new(fwd.x, 0.0, fwd.z), Vec3::NEG_Z);
            let reach = 3.1;
            let mut hit_any = false;
            for (e, pos, sc) in &enemies {
                let to = *pos + Vec3::Y * 0.9 - (p.body.pos + Vec3::Y * 0.9);
                if to.length() < reach * sc.max(1.0) && norm_or(Vec3::new(to.x, 0.0, to.z), ff).dot(ff) > 0.25 {
                    if let Ok((_, mut en)) = eq.get_mut(*e) {
                        enemy::damage_enemy(&mut en, 32.0 * perks.kick, ff * 17.0 * perks.kick + Vec3::Y * 5.5);
                        fx::sparks(&mut c, &g, &mut budget, *pos + Vec3::Y, Vec3::Y, 10);
                        hit_any = true;
                    }
                }
            }
            for (_, mut pr) in &mut props {
                pr.hp -= 40.0 * perks.kick;
            }
            if hit_any {
                shake.add(0.3);
                tfx.hitstop = tfx.hitstop.max(0.06);
                hm.t = 0.2;
                hm.kill = false;
                p.body.vel += ff * 3.0;
            }
            if perks.giga_kick {
                boom.write(Boom { pos: p.body.pos + ff * 2.0 + Vec3::Y * 0.8, radius: 4.0, dmg: 55.0, push: 14.0, by_player: true });
            }
        }
    }

    // ---- items
    if input.item_pressed {
        if perks.nukes > 0 {
            perks.nukes -= 1;
            boom.write(Boom { pos: p.body.pos + Vec3::Y, radius: 20.0, dmg: 400.0, push: 24.0, by_player: true });
        } else if perks.slowmo > 0 && tfx.bullet <= 0.0 {
            perks.slowmo -= 1;
            tfx.bullet = 4.0;
            say.write(Say { text: t(settings.lang, "BULLET TIME", "ЗАМЕДЛЕНИЕ").into(), big: true, color: Color::srgb(0.6, 0.8, 1.0) });
        }
    }
    let _ = &mut level;
}

/// Props that ran out of HP break (barrels explode).
pub fn props_update(
    mut c: Commands,
    g: Res<Gfx>,
    mut budget: ResMut<FxBudget>,
    mut level: ResMut<Level>,
    q: Query<(Entity, &Prop, &Transform)>,
    mut boom: MessageWriter<Boom>,
) {
    for (e, pr, t) in &q {
        if pr.hp > 0.0 {
            continue;
        }
        if let Some(s) = level.solids.get_mut(pr.solid) {
            s.active = false;
        }
        if pr.explosive {
            boom.write(Boom { pos: t.translation + Vec3::Y * 0.5, radius: 5.0, dmg: 70.0, push: 17.0, by_player: true });
        } else {
            for _ in 0..8 {
                fx::particle(&mut c, &g, &mut budget, 3, t.translation, rdir() * rr(2.0, 6.0) + Vec3::Y * 3.0, rr(0.6, 1.2), rr(0.08, 0.2), 22.0, 0.3, false);
            }
        }
        c.entity(e).despawn();
    }
}

#[allow(clippy::too_many_arguments)]
pub fn handle_booms(
    mut reader: MessageReader<Boom>,
    perks: Res<Perks>,
    g: Res<Gfx>,
    mut c: Commands,
    mut budget: ResMut<FxBudget>,
    mut shake: ResMut<Shake>,
    mut tfx: ResMut<TimeFx>,
    mut pq: Query<&mut Player>,
    mut eq: Query<&mut Enemy>,
    mut props: Query<(&mut Prop, &Transform)>,
    mut hurt: MessageWriter<Hurt>,
) {
    let mut queue: VecDeque<Boom> = reader.read().copied().collect();
    let mut guard = 0;
    while let Some(mut b) = queue.pop_front() {
        guard += 1;
        if guard > 24 {
            break;
        }
        if b.by_player {
            b.radius *= perks.pyro;
        }
        fx::explosion(&mut c, &g, &mut budget, b.pos, b.radius);
        tfx.hitstop = tfx.hitstop.max(0.04);
        if let Ok(mut p) = pq.single_mut() {
            let center = p.body.pos + Vec3::Y;
            let dist = center.distance(b.pos);
            shake.add(((1.0 - dist / (b.radius * 5.0 + 5.0)).clamp(0.0, 1.0) * 0.8).min(0.9));
            if dist < b.radius * 1.4 && b.push > 0.0 {
                let f = (1.0 - dist / (b.radius * 1.4)).clamp(0.0, 1.0);
                let dir = norm_or(center - b.pos + Vec3::Y * 0.3, Vec3::Y);
                player::push_player(&mut p, dir * b.push * f * if b.by_player { 0.8 } else { 1.0 });
                if !b.by_player && dist < b.radius {
                    hurt.write(Hurt { amount: b.dmg * (1.0 - dist / b.radius).clamp(0.2, 1.0), from: b.pos, pierce: false });
                }
            }
        }
        if b.by_player {
            for mut e in &mut eq {
                let ec = e.body.pos + Vec3::Y * e.scale;
                let dist = ec.distance(b.pos);
                if dist < b.radius {
                    let f = 1.0 - dist / b.radius;
                    let dir = norm_or(ec - b.pos, Vec3::Y);
                    enemy::damage_enemy(&mut e, b.dmg * (0.3 + 0.7 * f), dir * b.push * (0.4 + f) + Vec3::Y * 6.0);
                }
            }
        }
        for (mut pr, t) in &mut props {
            if pr.hp > 0.0 && t.translation.distance(b.pos) < b.radius * 0.95 && b.dmg > 0.0 {
                pr.hp -= b.dmg;
                if pr.explosive && pr.hp <= 0.0 {
                    // chain reaction handled next frame via props_update
                }
            }
        }
    }
}
