//! Enemies (7 archetypes with realistic articulated models), projectiles,
//! death gibs and the wave director.
use crate::collision::{self, Body, Level};
use crate::core::*;
use crate::fx::{self, FxBudget, Gib};
use crate::gfx::Gfx;
use crate::models::{self, Look, Pose, Rig};
use crate::perks::Perks;
use crate::player::{self, Player};
use crate::settings::{ModelStyle, Settings};
use crate::util::*;
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Grunt,
    Runner,
    Hopper,
    Thrower,
    Bomber,
    Heavy,
    Boss,
}

pub struct Def {
    pub hp: f32,
    pub speed: f32,
    pub scale: f32,
    pub melee: f32,
    pub dmg: f32,
    pub score: u32,
}

pub fn def(k: Kind) -> Def {
    match k {
        Kind::Grunt => Def { hp: 40.0, speed: 6.5, scale: 1.0, melee: 1.7, dmg: 12.0, score: 100 },
        Kind::Runner => Def { hp: 26.0, speed: 10.5, scale: 0.95, melee: 1.6, dmg: 8.0, score: 120 },
        Kind::Hopper => Def { hp: 36.0, speed: 7.5, scale: 1.0, melee: 1.7, dmg: 12.0, score: 150 },
        Kind::Thrower => Def { hp: 30.0, speed: 6.0, scale: 1.0, melee: 1.5, dmg: 14.0, score: 200 },
        Kind::Bomber => Def { hp: 30.0, speed: 9.0, scale: 1.05, melee: 3.0, dmg: 45.0, score: 250 },
        Kind::Heavy => Def { hp: 240.0, speed: 4.2, scale: 1.45, melee: 2.6, dmg: 28.0, score: 400 },
        Kind::Boss => Def { hp: 1500.0, speed: 5.2, scale: 2.7, melee: 4.5, dmg: 35.0, score: 3000 },
    }
}

#[derive(Component)]
pub struct Enemy {
    pub kind: Kind,
    pub body: Body,
    pub hp: f32,
    pub max_hp: f32,
    pub scale: f32,
    pub rig: Rig,
    pub yaw: f32,
    pub phase: f32,
    pub stun: f32,
    pub atk_cd: f32,
    pub atk_wind: f32,
    pub jump_cd: f32,
    pub strafe: f32,
    pub fuse: Option<f32>,
    pub throw_cd: f32,
    pub boss_t: f32,
    pub stomping: bool,
    pub hurt_t: f32,
}

#[derive(Component)]
pub struct Projectile {
    pub vel: Vec3,
    pub dmg: f32,
    pub life: f32,
    pub grav: f32,
    pub spin: Vec3,
}

#[derive(Resource, Default)]
pub struct Horde {
    pub wave: u32,
    pub queue: Vec<Kind>,
    pub spawn_cd: f32,
    pub intermission: f32,
    pub active: bool,
    pub fresh: bool,
    pub boss_wave: bool,
}

#[derive(Resource, Default)]
pub struct HitMark {
    pub t: f32,
    pub kill: bool,
    pub head: bool,
}

fn look_for(k: Kind, style: ModelStyle) -> Look {
    let shirts: [[u8; 3]; 6] = [[150, 60, 55], [60, 110, 150], [90, 120, 70], [140, 120, 60], [110, 70, 130], [70, 70, 78]];
    let mut l = Look { shirt: pick(&shirts), pants: pick(&[[40, 44, 58], [60, 52, 44], [30, 34, 30]]), skin: pick(&[[214, 164, 130], [168, 118, 88], [236, 190, 160], [120, 84, 62]]), hair: pick(&[[40, 30, 22], [20, 18, 18], [120, 90, 50], [150, 60, 30]]), ..default() };
    if style == ModelStyle::Roblox {
        l.skin = pick(&[[245, 205, 48], [245, 205, 48], [237, 197, 120], [165, 189, 71], [226, 155, 64]]);
        l.shirt = pick(&[[13, 105, 172], [196, 40, 28], [75, 151, 75], [107, 50, 124], [245, 205, 48], [218, 134, 122]]);
        l.pants = pick(&[[40, 127, 71], [16, 42, 220], [27, 42, 53], [196, 40, 28], [105, 64, 40]]);
    }
    match k {
        Kind::Grunt => {}
        Kind::Runner => {
            l.bulk = 0.88;
            l.shirt = [220, 120, 30];
        }
        Kind::Hopper => l.shirt = [70, 150, 80],
        Kind::Thrower => {
            l.shirt = [90, 90, 60];
            l.pants = [70, 60, 40];
        }
        Kind::Bomber => {
            l.vest_glow = true;
            l.shirt = [150, 40, 36];
            l.bulk = 1.1;
        }
        Kind::Heavy => {
            l.armor = true;
            l.helmet = true;
            l.bulk = 1.25;
            l.shirt = [60, 62, 70];
        }
        Kind::Boss => {
            l.armor = true;
            l.helmet = true;
            l.eye_glow = true;
            l.bulk = 1.3;
            l.shirt = [40, 36, 42];
            l.pants = [24, 22, 26];
            l.skin = [90, 70, 66];
        }
    }
    l
}

pub fn spawn_enemy(c: &mut Commands, g: &mut Gfx, mats: &mut Assets<StandardMaterial>, kind: Kind, pos: Vec3, style: ModelStyle) {
    let d = def(kind);
    let root = c.spawn((Transform::from_translation(pos).with_scale(Vec3::splat(d.scale)), Visibility::default())).id();
    let rig = models::spawn_humanoid(c, root, g, mats, look_for(kind, style), style);
    c.entity(root).insert(Enemy {
        kind,
        body: Body::new(pos, 0.38 * d.scale.min(1.7), 1.8 * d.scale),
        hp: d.hp,
        max_hp: d.hp,
        scale: d.scale,
        rig,
        yaw: rf() * 6.28,
        phase: rf() * 6.28,
        stun: 0.0,
        atk_cd: 0.5,
        atk_wind: 0.0,
        jump_cd: rr(0.5, 2.0),
        strafe: if chance(0.5) { 1.0 } else { -1.0 },
        fuse: None,
        throw_cd: rr(1.0, 2.5),
        boss_t: 3.0,
        stomping: false,
        hurt_t: 0.0,
    });
}

pub fn damage_enemy(e: &mut Enemy, dmg: f32, impulse: Vec3) {
    e.hp -= dmg;
    e.hurt_t = 0.12;
    let m = match e.kind {
        Kind::Boss => 0.05,
        Kind::Heavy => 0.35,
        _ => 1.0,
    };
    e.body.vel += sane(impulse) * m;
    if impulse.length() > 6.0 && e.kind != Kind::Boss {
        e.stun = e.stun.max(0.35);
        e.body.grounded = false;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn enemy_ai(
    time: Res<Time>,
    level: Res<Level>,
    g: Res<Gfx>,
    mut c: Commands,
    mut budget: ResMut<FxBudget>,
    mut pq: Query<&mut Player>,
    mut eq: Query<(&mut Enemy, &mut Transform)>,
    mut hurt: MessageWriter<Hurt>,
    mut boom: MessageWriter<Boom>,
    mut shake: ResMut<Shake>,
) {
    let Ok(mut p) = pq.single_mut() else { return };
    let dt = time.delta_secs().clamp(0.0, 0.05);
    if dt <= 0.0 {
        return;
    }
    let pp = p.body.pos;
    let pcenter = pp + Vec3::Y * 1.0;
    let others: Vec<(Vec3, f32)> = eq.iter().map(|(e, _)| (e.body.pos, e.scale)).collect();
    let mut idx = 0usize;
    for (mut e, mut tr) in &mut eq {
        let me = idx;
        idx += 1;
        let d = def(e.kind);
        e.stun = (e.stun - dt).max(0.0);
        e.atk_cd = (e.atk_cd - dt).max(0.0);
        e.jump_cd = (e.jump_cd - dt).max(0.0);
        e.throw_cd = (e.throw_cd - dt).max(0.0);
        e.hurt_t = (e.hurt_t - dt).max(0.0);
        let to = pp - e.body.pos;
        let flat = Vec3::new(to.x, 0.0, to.z);
        let dist = flat.length();
        let dir = norm_or(flat, Vec3::Z);
        let perp = Vec3::new(-dir.z, 0.0, dir.x);
        let tgt_yaw = dir.x.atan2(dir.z);
        let mut dy = tgt_yaw - e.yaw;
        while dy > std::f32::consts::PI { dy -= std::f32::consts::TAU; }
        while dy < -std::f32::consts::PI { dy += std::f32::consts::TAU; }
        e.yaw += dy * (1.0 - (-9.0 * dt).exp());

        let mut want = dir;
        let mut speed = d.speed * (1.0 + (p.hspeed() * 0.004).min(0.2));
        match e.kind {
            Kind::Thrower => {
                want = if dist > 19.0 { dir } else if dist < 11.0 { -dir } else { Vec3::ZERO };
                want += perp * e.strafe * 0.7;
            }
            Kind::Boss => {
                if e.stomping {
                    speed *= 0.2;
                }
            }
            _ => {}
        }
        if e.fuse.is_some() {
            want = Vec3::ZERO;
        }
        if e.atk_wind > 0.0 {
            speed *= 0.2;
        }
        // separation
        for (j, (op, os)) in others.iter().enumerate() {
            if j == me {
                continue;
            }
            let dd = Vec3::new(e.body.pos.x - op.x, 0.0, e.body.pos.z - op.z);
            let l = dd.length();
            let rad = 0.9 * (e.scale + os) * 0.6;
            if l < rad && l > 0.001 {
                want += dd / l * (rad - l) * 2.0;
            }
        }
        if e.body.bumped && e.body.grounded {
            if e.jump_cd <= 0.0 && e.kind != Kind::Boss {
                e.body.vel.y = 9.5;
                e.jump_cd = 1.0;
            } else {
                e.strafe = -e.strafe;
                want += perp * e.strafe * 1.2;
            }
        }
        let mut vh = Vec3::new(e.body.vel.x, 0.0, e.body.vel.z);
        if e.stun <= 0.0 {
            let tv = norm_or(want, Vec3::ZERO) * speed * want.length().min(1.0);
            let dv = tv - vh;
            let step = 45.0 * dt;
            vh = if dv.length() <= step { tv } else { vh + dv / dv.length() * step };
        } else {
            vh *= (1.0 - 2.5 * dt).max(0.0);
        }
        e.body.vel.x = vh.x;
        e.body.vel.z = vh.z;
        let was_air = !e.body.grounded;
        if e.body.grounded {
            e.body.vel.y = e.body.vel.y.max(-2.0);
        }
        e.body.vel.y -= 32.0 * dt;
        collision::step(&level, &mut e.body, dt);
        if e.body.pos.y < -20.0 {
            e.hp = 0.0;
        }

        // per-kind behaviour
        match e.kind {
            Kind::Hopper if e.body.grounded && e.jump_cd <= 0.0 && dist < 28.0 && dist > 3.0 => {
                e.body.vel.y = 11.0;
                e.body.vel.x += dir.x * 6.0;
                e.body.vel.z += dir.z * 6.0;
                e.jump_cd = rr(0.9, 1.6);
            }
            Kind::Thrower if e.throw_cd <= 0.0 && dist < 34.0 && collision::los(&level, e.body.pos + Vec3::Y * 1.5, pcenter) => {
                e.throw_cd = rr(1.8, 2.6);
                let from = e.body.pos + Vec3::Y * 1.6 * e.scale;
                let flight = (dist / 24.0).clamp(0.4, 1.4);
                let target = pcenter + Vec3::new(p.body.vel.x, 0.0, p.body.vel.z) * flight * 0.6;
                let v = (target - from) / flight + Vec3::Y * 0.5 * 30.0 * flight;
                c.spawn((
                    Projectile { vel: v, dmg: d.dmg, life: 4.0, grav: 30.0, spin: rdir() * 9.0 },
                    Mesh3d(g.cube.clone()),
                    MeshMaterial3d(g.crack.clone()),
                    Transform::from_translation(from).with_scale(Vec3::splat(0.38)),
                ));
                e.atk_wind = 0.0;
            }
            Kind::Bomber => {
                if e.fuse.is_none() && dist < 3.4 {
                    e.fuse = Some(0.7);
                }
                if let Some(f) = e.fuse {
                    let nf = f - dt;
                    if nf <= 0.0 {
                        boom.write(Boom { pos: e.body.pos + Vec3::Y, radius: 6.5, dmg: d.dmg, push: 22.0, by_player: false });
                        e.hp = -1.0;
                        e.fuse = None;
                    } else {
                        e.fuse = Some(nf);
                    }
                }
            }
            Kind::Boss => {
                e.boss_t -= dt;
                if e.boss_t <= 0.0 && e.body.grounded && !e.stomping {
                    e.stomping = true;
                    e.body.vel = Vec3::new(dir.x * 9.0, 17.0, dir.z * 9.0);
                    e.boss_t = 4.5;
                }
                if e.stomping && e.body.grounded && was_air {
                    e.stomping = false;
                    boom.write(Boom { pos: e.body.pos + Vec3::Y * 0.5, radius: 11.0, dmg: d.dmg, push: 17.0, by_player: false });
                    shake.add(0.6);
                }
                if e.throw_cd <= 0.0 && dist < 45.0 && !e.stomping {
                    e.throw_cd = 2.6;
                    let from = e.body.pos + Vec3::Y * 4.0;
                    let flight = (dist / 26.0).clamp(0.5, 1.6);
                    let v = (pcenter - from) / flight + Vec3::Y * 15.0 * flight;
                    c.spawn((
                        Projectile { vel: v, dmg: 26.0, life: 5.0, grav: 30.0, spin: rdir() * 5.0 },
                        Mesh3d(g.cube.clone()),
                        MeshMaterial3d(g.steel.clone()),
                        Transform::from_translation(from).with_scale(Vec3::splat(1.3)),
                    ));
                }
            }
            _ => {}
        }

        // melee
        if matches!(e.kind, Kind::Grunt | Kind::Runner | Kind::Hopper | Kind::Heavy | Kind::Boss | Kind::Thrower) {
            if e.atk_wind > 0.0 {
                e.atk_wind -= dt;
                if e.atk_wind <= 0.0 {
                    let near = Vec3::new(p.body.pos.x - e.body.pos.x, 0.0, p.body.pos.z - e.body.pos.z).length();
                    if near < d.melee * 1.35 && (p.body.pos.y - e.body.pos.y).abs() < 2.4 * e.scale {
                        hurt.write(Hurt { amount: d.dmg, from: e.body.pos, pierce: false });
                        if matches!(e.kind, Kind::Heavy | Kind::Boss) {
                            player::push_player(&mut p, dir * 12.0 + Vec3::Y * 7.0);
                            fx::sparks(&mut c, &g, &mut budget, pcenter, Vec3::Y, 8);
                        }
                    }
                }
            } else if e.atk_cd <= 0.0 && dist < d.melee && e.kind != Kind::Thrower {
                e.atk_wind = if e.kind == Kind::Boss { 0.7 } else { 0.4 };
                e.atk_cd = if e.kind == Kind::Heavy || e.kind == Kind::Boss { 1.6 } else { 1.0 };
            }
        }

        e.phase += (vh.length() * 0.5).min(6.0) * dt * 2.2 + dt * 1.0;
        tr.translation = e.body.pos;
        tr.rotation = Quat::from_rotation_y(e.yaw);
    }
}

pub fn animate_enemies(q: Query<&Enemy>, mut tr: Query<&mut Transform>) {
    for e in &q {
        let sp = Vec3::new(e.body.vel.x, 0.0, e.body.vel.z).length();
        let pose = Pose {
            phase: e.phase * 2.2,
            speed: (sp / 8.0).min(1.0),
            air: !e.body.grounded,
            sliding: false,
            attack: if e.atk_wind > 0.0 { 1.0 - e.atk_wind / 0.45 } else { 0.0 },
            lean: (sp / 10.0).min(1.0),
        };
        models::animate(&e.rig, pose, &mut tr);
        if e.fuse.is_some()
            && let Ok(mut t) = tr.get_mut(e.rig.torso)
        {
            t.scale = Vec3::splat(1.0 + (e.phase * 30.0).sin().abs() * 0.12);
        }
    }
}

pub fn update_projectiles(
    time: Res<Time>,
    level: Res<Level>,
    g: Res<Gfx>,
    mut c: Commands,
    mut budget: ResMut<FxBudget>,
    pq: Query<&Player>,
    mut q: Query<(Entity, &mut Projectile, &mut Transform)>,
    mut hurt: MessageWriter<Hurt>,
) {
    let Ok(p) = pq.single() else { return };
    let dt = time.delta_secs().clamp(0.0, 0.05);
    for (e, mut pr, mut t) in &mut q {
        pr.life -= dt;
        pr.vel.y -= pr.grav * dt;
        let step = pr.vel * dt;
        let l = step.length();
        let mut dead = pr.life <= 0.0;
        if l > 1e-4
            && let Some(h) = collision::raycast(&level, t.translation, step, l + 0.2)
        {
            fx::sparks(&mut c, &g, &mut budget, h.point, h.normal, 6);
            dead = true;
        }
        t.translation += step;
        let sp = pr.spin;
        t.rotate(Quat::from_euler(EulerRot::XYZ, sp.x * dt, sp.y * dt, sp.z * dt));
        // hit player (capsule vs point)
        let a = p.body.pos + Vec3::Y * 0.3;
        let b = p.body.pos + Vec3::Y * (p.body.height - 0.2);
        let ab = b - a;
        let k = ((t.translation - a).dot(ab) / ab.length_squared().max(1e-4)).clamp(0.0, 1.0);
        if (a + ab * k).distance(t.translation) < 0.55 + t.scale.x * 0.5 && !p.dead {
            hurt.write(Hurt { amount: pr.dmg, from: t.translation, pierce: false });
            fx::sparks(&mut c, &g, &mut budget, t.translation, Vec3::Y, 8);
            dead = true;
        }
        if dead || t.translation.y < -30.0 {
            c.entity(e).despawn();
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn reap_enemies(
    mut c: Commands,
    g: Res<Gfx>,
    mut budget: ResMut<FxBudget>,
    perks: Res<Perks>,
    settings: Res<Settings>,
    mut stats: ResMut<Stats>,
    mut tfx: ResMut<TimeFx>,
    mut shake: ResMut<Shake>,
    mut hitmark: ResMut<HitMark>,
    mut say: MessageWriter<Say>,
    mut boom: MessageWriter<Boom>,
    mut pq: Query<&mut Player>,
    gt: Query<&GlobalTransform>,
    q: Query<(Entity, &Enemy)>,
) {
    for (ent, e) in &q {
        if e.hp > 0.0 {
            continue;
        }
        let d = def(e.kind);
        let pos = e.body.pos + Vec3::Y * 1.0 * e.scale;
        stats.kills += 1;
        stats.combo += 1;
        stats.combo_t = 3.5;
        stats.add_style(10.0 + d.score as f32 / 60.0);
        let mult = (1.0 + stats.combo as f32 * 0.08) * (1.0 + stats.rank as f32 * 0.2);
        let pts = (d.score as f32 * mult) as u32;
        stats.score += pts;
        say.write(Say { text: format!("+{pts}"), big: false, color: Color::srgb(1.0, 0.85, 0.4) });
        if stats.combo >= 3 && stats.combo % 3 == 0 {
            say.write(Say { text: format!("x{} {}", stats.combo, t(settings.lang, "COMBO", "КОМБО")), big: true, color: Color::srgb(1.0, 0.5, 0.2) });
        }
        hitmark.t = 0.25;
        hitmark.kill = true;
        tfx.hitstop = tfx.hitstop.max(if e.kind == Kind::Boss { 0.4 } else { 0.05 });
        shake.add(if e.kind == Kind::Boss { 0.8 } else { 0.1 });
        if perks.vampire && let Ok(mut p) = pq.single_mut() {
            p.hp = (p.hp + 6.0).min(p.max_hp);
        }
        if e.kind == Kind::Boss {
            stats.bosses += 1;
            boom.write(Boom { pos, radius: 12.0, dmg: 0.0, push: 0.0, by_player: true });
        }
        // puff + detached body parts
        for _ in 0..6 {
            fx::particle(&mut c, &g, &mut budget, 2, pos + rdir() * 0.3, rdir() * rr(1.0, 3.0) + Vec3::Y * 1.5, rr(0.5, 1.0), rr(0.25, 0.5) * e.scale, -0.5, 1.5, false);
        }
        fx::sparks(&mut c, &g, &mut budget, pos, Vec3::Y, 10);
        if budget.gibs < 90 {
            for (i, part) in e.rig.parts.iter().enumerate() {
                if i % 3 != 0 {
                    continue;
                }
                if let Ok(gtf) = gt.get(*part) {
                    let (s, r, tr) = gtf.to_scale_rotation_translation();
                    let away = norm_or(tr - e.body.pos, Vec3::Y);
                    c.entity(*part).remove::<ChildOf>().insert((
                        Transform { translation: tr, rotation: r, scale: s },
                        Gib { vel: away * rr(2.0, 8.0) + Vec3::Y * rr(3.0, 9.0) + e.body.vel * 0.3, ang: rdir() * 10.0, life: rr(2.5, 4.0), scale: s },
                    ));
                    budget.gibs += 1;
                }
            }
        }
        c.entity(ent).despawn();
    }
}

pub fn spawn_pos(level: &Level, player: Vec3) -> Vec3 {
    for _ in 0..24 {
        let a = rf() * std::f32::consts::TAU;
        let r = rr(18.0, 62.0);
        let (x, z) = (a.cos() * r, a.sin() * r);
        let p = Vec3::new(x, 0.0, z);
        if (p - Vec3::new(player.x, 0.0, player.z)).length() < 22.0 {
            continue;
        }
        if let Some(y) = collision::ground_y(level, x, z, 4.0)
            && y < 3.0
        {
            return Vec3::new(x, y + 0.1, z);
        }
    }
    Vec3::new(-55.0, 0.2, -55.0)
}

pub fn wave_kinds(wave: u32) -> (Vec<Kind>, bool) {
    let boss = wave % 5 == 0;
    let mut budget = 6 + wave as i32 * 3;
    let mut v = Vec::new();
    if boss {
        v.push(Kind::Boss);
        budget = budget / 2;
    }
    while budget > 0 {
        let mut pool = vec![Kind::Grunt, Kind::Grunt];
        if wave >= 2 { pool.push(Kind::Runner); }
        if wave >= 3 { pool.push(Kind::Hopper); }
        if wave >= 4 { pool.push(Kind::Thrower); }
        if wave >= 5 { pool.push(Kind::Bomber); }
        if wave >= 7 { pool.push(Kind::Heavy); }
        let k = pick(&pool);
        budget -= match k {
            Kind::Heavy => 5,
            Kind::Thrower | Kind::Bomber => 2,
            _ => 1,
        };
        v.push(k);
    }
    if boss {
        // boss first, the rest shuffled behind it
        let boss_k = v.remove(0);
        v.reverse();
        v.push(boss_k);
        v.reverse();
        let last = v.len() - 1;
        v.swap(0, last);
    }
    (v, boss)
}

#[allow(clippy::too_many_arguments)]
pub fn horde_update(
    time: Res<Time>,
    level: Res<Level>,
    settings: Res<Settings>,
    mut horde: ResMut<Horde>,
    mut stats: ResMut<Stats>,
    mut c: Commands,
    mut g: ResMut<Gfx>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    pq: Query<&Player>,
    eq: Query<&Enemy>,
    mut say: MessageWriter<Say>,
    mut next: ResMut<NextState<GameState>>,
) {
    let Ok(p) = pq.single() else { return };
    let dt = time.delta_secs().clamp(0.0, 0.1);
    let alive = eq.iter().count();
    if !horde.active {
        horde.intermission -= dt;
        if horde.intermission <= 0.0 {
            horde.wave += 1;
            stats.wave = horde.wave;
            let (q, boss) = wave_kinds(horde.wave);
            horde.queue = q;
            horde.boss_wave = boss;
            horde.active = true;
            horde.spawn_cd = 0.5;
            stats.hurt_this_wave = false;
            let txt = if boss { format!("{} {} — BOSS", t(settings.lang, "WAVE", "ВОЛНА"), horde.wave) } else { format!("{} {}", t(settings.lang, "WAVE", "ВОЛНА"), horde.wave) };
            say.write(Say { text: txt, big: true, color: if boss { Color::srgb(1.0, 0.3, 0.25) } else { Color::WHITE } });
        }
        return;
    }
    horde.spawn_cd -= dt;
    if horde.spawn_cd <= 0.0 && !horde.queue.is_empty() && alive < settings.quality.max_enemies() {
        if let Some(k) = horde.queue.pop() {
            let pos = spawn_pos(&level, p.body.pos);
            spawn_enemy(&mut c, &mut g, &mut mats, k, pos, settings.style);
        }
        horde.spawn_cd = (1.1 - horde.wave as f32 * 0.04).max(0.35);
    }
    if horde.queue.is_empty() && alive == 0 {
        horde.active = false;
        horde.intermission = 1.2;
        let bonus = 2 + horde.wave / 3 + if horde.boss_wave { 3 } else { 0 };
        stats.tokens += bonus;
        if !stats.hurt_this_wave {
            stats.flawless += 1;
            stats.score += 500 * horde.wave;
            say.write(Say { text: t(settings.lang, "FLAWLESS +bonus", "БЕЗ ЦАРАПИН +бонус").into(), big: true, color: Color::srgb(0.5, 1.0, 0.6) });
        }
        say.write(Say { text: format!("{} +{}", t(settings.lang, "tokens", "жетоны"), bonus), big: false, color: Color::srgb(1.0, 0.9, 0.4) });
        next.set(GameState::Shop);
    }
}

/// Combo timer, style decay and rank.
pub fn stats_update(time: Res<Time>, mut s: ResMut<Stats>) {
    let dt = time.delta_secs().clamp(0.0, 0.1);
    s.combo_t = (s.combo_t - dt).max(0.0);
    if s.combo_t <= 0.0 {
        s.combo = 0;
    }
    if s.style > 4.0 {
        s.style = (s.style - dt * (2.0 + s.style * 0.07)).max(0.0);
    }
    s.rank = ((s.style / 14.5) as usize).min(6);
    if s.score > s.best {
        s.best = s.score;
    }
}
