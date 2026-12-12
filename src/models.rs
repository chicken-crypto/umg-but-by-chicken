//! Articulated, realistically proportioned humanoids built from primitives.
//! Pivot hierarchy (hip -> knee, shoulder -> elbow) is animated procedurally.
use crate::gfx::Gfx;
use crate::settings::ModelStyle;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

#[derive(Component, Clone)]
pub struct Rig {
    pub head: Entity,
    pub torso: Entity,
    pub arm_l: Entity,
    pub arm_r: Entity,
    pub elbow_l: Entity,
    pub elbow_r: Entity,
    pub leg_l: Entity,
    pub leg_r: Entity,
    pub knee_l: Entity,
    pub knee_r: Entity,
    pub parts: Vec<Entity>,
    /// Top-level pivots under the model root (for rebuilding the model).
    pub roots: Vec<Entity>,
}

#[derive(Clone, Copy)]
pub struct Look {
    pub skin: [u8; 3],
    pub shirt: [u8; 3],
    pub pants: [u8; 3],
    pub shoes: [u8; 3],
    pub hair: [u8; 3],
    pub bulk: f32,
    pub armor: bool,
    pub vest_glow: bool,
    pub eye_glow: bool,
    pub helmet: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self { skin: [214, 164, 130], shirt: [70, 90, 130], pants: [40, 44, 58], shoes: [28, 26, 26], hair: [50, 35, 25], bulk: 1.0, armor: false, vest_glow: false, eye_glow: false, helmet: false }
    }
}

/// Spawns the humanoid as children of `root`; returns the rig. Height of the standing model is ~1.8 m.
pub fn spawn_humanoid(commands: &mut Commands, root: Entity, g: &mut Gfx, mats: &mut Assets<StandardMaterial>, look: Look, style: ModelStyle) -> Rig {
    match style {
        ModelStyle::Roblox => spawn_roblox(commands, root, g, mats, look),
        ModelStyle::Realistic => spawn_realistic(commands, root, g, mats, look),
    }
}

/// Classic blocky R6-style figure (1 stud = 0.39 m): box limbs, cylinder head with a smiley.
fn spawn_roblox(commands: &mut Commands, root: Entity, g: &mut Gfx, mats: &mut Assets<StandardMaterial>, look: Look) -> Rig {
    let skin = g.mat(mats, look.skin, 0.6, 0.0);
    let shirt = g.mat(mats, look.shirt, 0.7, 0.0);
    let pants = g.mat(mats, look.pants, 0.7, 0.0);
    let dark = g.mat(mats, [18, 18, 20], 0.4, 0.0);
    let armor_m = g.mat(mats, [96, 100, 110], 0.4, 0.8);
    let s = 0.39;
    let mut parts = Vec::new();
    let part = |commands: &mut Commands, parent: Entity, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, pos: Vec3, scale: Vec3, parts: &mut Vec<Entity>| {
        let e = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(pos).with_scale(scale))).id();
        commands.entity(parent).add_child(e);
        parts.push(e);
    };
    let pivot = |commands: &mut Commands, parent: Entity, pos: Vec3| {
        let e = commands.spawn((Transform::from_translation(pos), Visibility::default())).id();
        commands.entity(parent).add_child(e);
        e
    };
    // torso 2x2x1 studs, pivot at its bottom
    let torso = pivot(commands, root, Vec3::new(0.0, 2.0 * s, 0.0));
    part(commands, torso, &g.cube, &shirt, Vec3::new(0.0, s, 0.0), Vec3::new(2.0 * s, 2.0 * s, s), &mut parts);
    if look.armor {
        part(commands, torso, &g.cube, &armor_m, Vec3::new(0.0, s, 0.5 * s + 0.02), Vec3::new(1.7 * s, 1.5 * s, 0.06), &mut parts);
        part(commands, torso, &g.cube, &armor_m, Vec3::new(0.0, s, -0.5 * s - 0.02), Vec3::new(1.7 * s, 1.5 * s, 0.06), &mut parts);
    }
    if look.vest_glow {
        part(commands, torso, &g.cyl, &g.enemy_glow.clone(), Vec3::new(0.0, s * 1.1, 0.5 * s + 0.05), Vec3::new(0.2, 0.34, 0.2), &mut parts);
    }
    // head: pivot on top of the torso, 1.2 x 1 x 1.2 studs, with a face
    let head = pivot(commands, torso, Vec3::new(0.0, 2.0 * s, 0.0));
    part(commands, head, &g.cyl, &skin, Vec3::new(0.0, 0.5 * s, 0.0), Vec3::new(1.2 * s, s, 1.2 * s), &mut parts);
    let eye_m = if look.eye_glow { g.enemy_glow.clone() } else { dark.clone() };
    let fz = 0.6 * s + 0.005;
    for sx in [-1.0f32, 1.0] {
        part(commands, head, &g.cube, &eye_m, Vec3::new(0.24 * s * sx, 0.62 * s, fz), Vec3::new(0.17 * s, 0.26 * s, 0.02), &mut parts);
    }
    part(commands, head, &g.cube, &dark, Vec3::new(0.0, 0.27 * s, fz), Vec3::new(0.5 * s, 0.07 * s, 0.02), &mut parts);
    for sx in [-1.0f32, 1.0] {
        part(commands, head, &g.cube, &dark, Vec3::new(0.3 * s * sx, 0.34 * s, fz), Vec3::new(0.08 * s, 0.14 * s, 0.02), &mut parts);
    }
    if look.helmet {
        part(commands, head, &g.cube, &armor_m, Vec3::new(0.0, 0.95 * s, 0.0), Vec3::new(1.3 * s, 0.35 * s, 1.3 * s), &mut parts);
    }
    // arms 1x2x1 studs (pivot at the shoulder; empty elbow pivot keeps the animation rig uniform)
    let mut arm = |commands: &mut Commands, side: f32, parts: &mut Vec<Entity>| -> (Entity, Entity) {
        let sh = pivot(commands, torso, Vec3::new(1.5 * s * side, 2.0 * s, 0.0));
        part(commands, sh, &g.cube, &skin, Vec3::new(0.0, -s, 0.0), Vec3::new(s, 2.0 * s, s), parts);
        part(commands, sh, &g.cube, &shirt, Vec3::new(0.0, -0.3 * s, 0.0), Vec3::new(s + 0.01, 0.6 * s, s + 0.01), parts);
        if look.armor {
            part(commands, sh, &g.cube, &armor_m, Vec3::new(0.0, 0.05, 0.0), Vec3::new(1.2 * s, 0.35 * s, 1.2 * s), parts);
        }
        let el = pivot(commands, sh, Vec3::new(0.0, -s, 0.0));
        (sh, el)
    };
    let (arm_l, elbow_l) = arm(commands, -1.0, &mut parts);
    let (arm_r, elbow_r) = arm(commands, 1.0, &mut parts);
    let mut leg = |commands: &mut Commands, side: f32, parts: &mut Vec<Entity>| -> (Entity, Entity) {
        let hip = pivot(commands, root, Vec3::new(0.5 * s * side, 2.0 * s, 0.0));
        part(commands, hip, &g.cube, &pants, Vec3::new(0.0, -s, 0.0), Vec3::new(s, 2.0 * s, s), parts);
        let knee = pivot(commands, hip, Vec3::new(0.0, -s, 0.0));
        (hip, knee)
    };
    let (leg_l, knee_l) = leg(commands, -1.0, &mut parts);
    let (leg_r, knee_r) = leg(commands, 1.0, &mut parts);
    Rig { head, torso, arm_l, arm_r, elbow_l, elbow_r, leg_l, leg_r, knee_l, knee_r, parts, roots: vec![torso, leg_l, leg_r] }
}

fn spawn_realistic(commands: &mut Commands, root: Entity, g: &mut Gfx, mats: &mut Assets<StandardMaterial>, look: Look) -> Rig {
    let skin = g.mat(mats, look.skin, 0.55, 0.0);
    let shirt = g.mat(mats, look.shirt, 0.8, 0.0);
    let pants = g.mat(mats, look.pants, 0.85, 0.0);
    let shoes = g.mat(mats, look.shoes, 0.6, 0.1);
    let hair = g.mat(mats, look.hair, 0.9, 0.0);
    let dark = g.mat(mats, [12, 12, 14], 0.3, 0.0);
    let armor_m = g.mat(mats, [90, 94, 104], 0.35, 0.85);
    let b = look.bulk;
    let mut parts = Vec::new();

    let mut mesh_child = |commands: &mut Commands, parent: Entity, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, pos: Vec3, scale: Vec3, parts: &mut Vec<Entity>| {
        let e = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(pos).with_scale(scale))).id();
        commands.entity(parent).add_child(e);
        parts.push(e);
        e
    };
    let pivot = |commands: &mut Commands, parent: Entity, pos: Vec3| {
        let e = commands.spawn((Transform::from_translation(pos), Visibility::default())).id();
        commands.entity(parent).add_child(e);
        e
    };

    // torso (lower spine + chest)
    let torso = pivot(commands, root, Vec3::new(0.0, 1.0, 0.0));
    mesh_child(commands, torso, &g.cube, &shirt, Vec3::new(0.0, 0.14, 0.0), Vec3::new(0.34 * b, 0.34, 0.2 * b), &mut parts);
    mesh_child(commands, torso, &g.cube, &shirt, Vec3::new(0.0, 0.40, 0.0), Vec3::new(0.40 * b, 0.28, 0.22 * b), &mut parts);
    mesh_child(commands, torso, &g.cube, &pants, Vec3::new(0.0, -0.06, 0.0), Vec3::new(0.33 * b, 0.16, 0.2 * b), &mut parts);
    if look.armor {
        mesh_child(commands, torso, &g.cube, &armor_m, Vec3::new(0.0, 0.36, 0.115 * b), Vec3::new(0.38 * b, 0.26, 0.06), &mut parts);
        mesh_child(commands, torso, &g.cube, &armor_m, Vec3::new(0.0, 0.36, -0.115 * b), Vec3::new(0.38 * b, 0.26, 0.06), &mut parts);
    }
    if look.vest_glow {
        let glow = g.enemy_glow.clone();
        mesh_child(commands, torso, &g.cyl, &glow, Vec3::new(0.0, 0.3, 0.13 * b), Vec3::new(0.12, 0.2, 0.12), &mut parts);
        mesh_child(commands, torso, &g.cube, &dark, Vec3::new(0.0, 0.18, 0.13 * b), Vec3::new(0.34 * b, 0.05, 0.05), &mut parts);
    }
    // neck + head
    let neck = pivot(commands, torso, Vec3::new(0.0, 0.56, 0.0));
    mesh_child(commands, neck, &g.cyl, &skin, Vec3::new(0.0, 0.03, 0.0), Vec3::new(0.09, 0.1, 0.09), &mut parts);
    let head = pivot(commands, neck, Vec3::new(0.0, 0.2, 0.0));
    mesh_child(commands, head, &g.sphere, &skin, Vec3::ZERO, Vec3::new(0.22, 0.27, 0.24), &mut parts);
    mesh_child(commands, head, &g.sphere, &skin, Vec3::new(0.0, -0.03, 0.12), Vec3::new(0.04, 0.05, 0.05), &mut parts);
    let eye_mat = if look.eye_glow { g.enemy_glow.clone() } else { dark.clone() };
    for sx in [-1.0f32, 1.0] {
        mesh_child(commands, head, &g.sphere, &eye_mat, Vec3::new(0.05 * sx, 0.02, 0.1), Vec3::splat(0.035), &mut parts);
    }
    if look.helmet {
        mesh_child(commands, head, &g.sphere, &armor_m, Vec3::new(0.0, 0.03, -0.005), Vec3::new(0.26, 0.27, 0.27), &mut parts);
    } else {
        mesh_child(commands, head, &g.sphere, &hair, Vec3::new(0.0, 0.06, -0.02), Vec3::new(0.235, 0.23, 0.25), &mut parts);
    }

    // arms
    let mut arm = |commands: &mut Commands, side: f32, parts: &mut Vec<Entity>| -> (Entity, Entity) {
        let sh = pivot(commands, torso, Vec3::new(0.25 * side * b, 0.5, 0.0));
        mesh_child(commands, sh, &g.sphere, &shirt, Vec3::ZERO, Vec3::splat(0.12), parts);
        mesh_child(commands, sh, &g.cyl, &shirt, Vec3::new(0.0, -0.14, 0.0), Vec3::new(0.095, 0.3, 0.095), parts);
        let el = pivot(commands, sh, Vec3::new(0.0, -0.3, 0.0));
        mesh_child(commands, el, &g.sphere, &skin, Vec3::ZERO, Vec3::splat(0.085), parts);
        mesh_child(commands, el, &g.cyl, &skin, Vec3::new(0.0, -0.13, 0.0), Vec3::new(0.075, 0.27, 0.075), parts);
        mesh_child(commands, el, &g.sphere, &skin, Vec3::new(0.0, -0.3, 0.0), Vec3::new(0.085, 0.1, 0.06), parts);
        if look.armor {
            mesh_child(commands, sh, &g.cube, &armor_m, Vec3::new(0.05 * side, 0.06, 0.0), Vec3::new(0.17, 0.07, 0.17), parts);
        }
        (sh, el)
    };
    let (arm_l, elbow_l) = arm(commands, -1.0, &mut parts);
    let (arm_r, elbow_r) = arm(commands, 1.0, &mut parts);

    // legs
    let mut leg = |commands: &mut Commands, side: f32, parts: &mut Vec<Entity>| -> (Entity, Entity) {
        let hip = pivot(commands, root, Vec3::new(0.105 * side * b, 0.93, 0.0));
        mesh_child(commands, hip, &g.cyl, &pants, Vec3::new(0.0, -0.22, 0.0), Vec3::new(0.15, 0.46, 0.15), parts);
        let knee = pivot(commands, hip, Vec3::new(0.0, -0.45, 0.0));
        mesh_child(commands, knee, &g.sphere, &pants, Vec3::ZERO, Vec3::splat(0.125), parts);
        mesh_child(commands, knee, &g.cyl, &pants, Vec3::new(0.0, -0.21, 0.0), Vec3::new(0.115, 0.44, 0.115), parts);
        mesh_child(commands, knee, &g.cube, &shoes, Vec3::new(0.0, -0.45, 0.05), Vec3::new(0.12, 0.08, 0.27), parts);
        (hip, knee)
    };
    let (leg_l, knee_l) = leg(commands, -1.0, &mut parts);
    let (leg_r, knee_r) = leg(commands, 1.0, &mut parts);

    Rig { head, torso, arm_l, arm_r, elbow_l, elbow_r, leg_l, leg_r, knee_l, knee_r, parts, roots: vec![torso, leg_l, leg_r] }
}

#[derive(Clone, Copy, Default)]
pub struct Pose {
    /// walk-cycle phase (radians)
    pub phase: f32,
    /// 0..1 how fast we are moving (blend between idle and run)
    pub speed: f32,
    pub air: bool,
    pub sliding: bool,
    /// 0..1 punch/throw/attack wind
    pub attack: f32,
    pub lean: f32,
}

pub fn animate(rig: &Rig, pose: Pose, tr: &mut Query<&mut Transform>) {
    let s = pose.speed.clamp(0.0, 1.0);
    let sw = pose.phase.sin() * s;
    let sw2 = (pose.phase + std::f32::consts::PI).sin() * s;
    let mut set = |e: Entity, q: Quat| {
        if let Ok(mut t) = tr.get_mut(e) {
            t.rotation = q;
        }
    };
    if pose.air {
        set(rig.leg_l, Quat::from_rotation_x(-0.6));
        set(rig.leg_r, Quat::from_rotation_x(0.35));
        set(rig.knee_l, Quat::from_rotation_x(0.9));
        set(rig.knee_r, Quat::from_rotation_x(0.5));
        set(rig.arm_l, Quat::from_rotation_x(-1.2) * Quat::from_rotation_z(0.35));
        set(rig.arm_r, Quat::from_rotation_x(-1.2) * Quat::from_rotation_z(-0.35));
        set(rig.elbow_l, Quat::from_rotation_x(-0.5));
        set(rig.elbow_r, Quat::from_rotation_x(-0.5));
    } else if pose.sliding {
        set(rig.leg_l, Quat::from_rotation_x(-1.2));
        set(rig.leg_r, Quat::from_rotation_x(-1.0));
        set(rig.knee_l, Quat::from_rotation_x(0.2));
        set(rig.knee_r, Quat::from_rotation_x(0.8));
        set(rig.arm_l, Quat::from_rotation_x(0.6));
        set(rig.arm_r, Quat::from_rotation_x(0.6));
        set(rig.elbow_l, Quat::from_rotation_x(-0.3));
        set(rig.elbow_r, Quat::from_rotation_x(-0.3));
    } else {
        let idle = (pose.phase * 0.35).sin() * 0.03 * (1.0 - s);
        set(rig.leg_l, Quat::from_rotation_x(sw * 0.95));
        set(rig.leg_r, Quat::from_rotation_x(sw2 * 0.95));
        set(rig.knee_l, Quat::from_rotation_x((-sw).max(0.0) * 1.2 * s));
        set(rig.knee_r, Quat::from_rotation_x((-sw2).max(0.0) * 1.2 * s));
        let atk = pose.attack;
        let arm_swing = |v: f32| Quat::from_rotation_x(-v * 0.9 + idle);
        set(rig.arm_l, arm_swing(sw) * Quat::from_rotation_z(0.05));
        set(rig.arm_r, if atk > 0.0 { Quat::from_rotation_x(-1.4 - atk * 1.0) } else { arm_swing(sw2) * Quat::from_rotation_z(-0.05) });
        set(rig.elbow_l, Quat::from_rotation_x(-0.25 - s * 0.7));
        set(rig.elbow_r, Quat::from_rotation_x(-0.25 - s * 0.7 - atk * 0.8));
    }
    set(rig.torso, Quat::from_rotation_x(pose.lean * 0.25 + s * 0.12 + pose.attack * -0.2) * Quat::from_rotation_y(sw * 0.12));
}

/// Make all parts of a model skip shadow casting (cheap far-LOD).
pub fn no_shadows(commands: &mut Commands, rig: &Rig) {
    for p in &rig.parts {
        commands.entity(*p).insert(NotShadowCaster);
    }
}
