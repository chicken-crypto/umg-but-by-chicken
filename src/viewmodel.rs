//! First-person hands + blaster (rendered by a second camera with its own,
//! narrower FOV so 120-160 degree world FOV never stretches the arms) and the
//! grapple ropes.
use crate::core::*;
use crate::gfx::Gfx;
use crate::input::PlayerInput;
use crate::player::Player;
use crate::util::*;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct ViewState {
    pub recoil: f32,
    pub kick_t: f32,
    pub flash: f32,
    pub pump: f32,
    sway: Vec2,
}

#[derive(Component)]
pub struct ViewRoot;
#[derive(Component)]
pub struct ArmR;
#[derive(Component)]
pub struct ArmL;
#[derive(Component)]
pub struct GunRoot;
#[derive(Component)]
pub struct Boot;
#[derive(Component)]
pub struct MuzzleFlash;
#[derive(Component)]
pub struct Pump;
#[derive(Component)]
pub struct Rope(pub usize);
#[derive(Component)]
pub struct RopeAnchor(pub usize);

pub fn setup_viewmodel(
    mut commands: Commands,
    mut g: ResMut<Gfx>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    cam: Single<Entity, With<ViewCamera>>,
) {
    commands.insert_resource(ViewState::default());
    let layer = RenderLayers::layer(VIEW_LAYER);
    let skin = g.mat(&mut mats, [226, 180, 148], 0.55, 0.0);
    let sleeve = g.mat(&mut mats, [215, 118, 38], 0.8, 0.0);
    let metal = g.mat(&mut mats, [48, 50, 58], 0.35, 0.9);
    let metal2 = g.mat(&mut mats, [120, 124, 134], 0.3, 0.9);
    let wood = g.mat(&mut mats, [92, 58, 36], 0.7, 0.0);
    let trouser = g.mat(&mut mats, [38, 42, 56], 0.85, 0.0);
    let shoe = g.mat(&mut mats, [28, 26, 26], 0.55, 0.1);
    let cube = g.cube.clone();
    let cyl = g.cyl.clone();
    let sphere = g.sphere.clone();
    let flash_mat = g.flash.clone();
    let glow = g.hook.clone();

    let root = commands
        .spawn((ViewRoot, Transform::default(), Visibility::default(), layer.clone()))
        .id();
    commands.entity(*cam).add_child(root);

    let part = |commands: &mut Commands, parent: Entity, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, pos: Vec3, scale: Vec3, rot: Quat| {
        let e = commands
            .spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(pos).with_scale(scale).with_rotation(rot), layer.clone(), NotShadowCaster))
            .id();
        commands.entity(parent).add_child(e);
        e
    };

    // thin Roblox-style blocky arms: sleeve, forearm, hand, thumb
    let make_arm = |commands: &mut Commands, side: f32| -> Entity {
        let pivot = commands
            .spawn((Transform::from_translation(Vec3::new(0.27 * side, -0.33, 0.05)).with_rotation(Quat::from_euler(EulerRot::YXZ, -0.16 * side, 0.1, 0.0)), Visibility::default(), layer.clone()))
            .id();
        part(commands, pivot, &cube, &sleeve, Vec3::new(0.0, 0.0, -0.17), Vec3::new(0.072, 0.072, 0.34), Quat::IDENTITY);
        part(commands, pivot, &cube, &skin, Vec3::new(0.0, 0.0, -0.47), Vec3::new(0.056, 0.056, 0.28), Quat::IDENTITY);
        part(commands, pivot, &cube, &skin, Vec3::new(0.0, -0.002, -0.65), Vec3::new(0.066, 0.04, 0.095), Quat::IDENTITY);
        part(commands, pivot, &cube, &skin, Vec3::new(-0.036 * side, 0.01, -0.66), Vec3::new(0.022, 0.026, 0.06), Quat::from_rotation_y(0.4 * side));
        for i in 0..3 {
            part(commands, pivot, &cube, &skin, Vec3::new((-0.02 + 0.02 * i as f32) * side, 0.0, -0.715), Vec3::new(0.017, 0.022, 0.045), Quat::IDENTITY);
        }
        commands.entity(root).add_child(pivot);
        pivot
    };
    let arm_r = make_arm(&mut commands, 1.0);
    commands.entity(arm_r).insert(ArmR);
    let arm_l = make_arm(&mut commands, -1.0);
    commands.entity(arm_l).insert(ArmL);
    // left arm reaches under the barrel
    commands.entity(arm_l).insert(Transform::from_translation(Vec3::new(-0.24, -0.33, 0.05)).with_rotation(Quat::from_euler(EulerRot::YXZ, -0.5, 0.12, 0.0)));

    // blaster
    let gun = commands.spawn((GunRoot, Transform::from_translation(Vec3::new(0.17, -0.2, -0.46)), Visibility::default(), layer.clone())).id();
    commands.entity(root).add_child(gun);
    part(&mut commands, gun, &cube, &metal, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.062, 0.088, 0.46), Quat::IDENTITY);
    part(&mut commands, gun, &cube, &wood, Vec3::new(0.0, -0.05, 0.2), Vec3::new(0.05, 0.12, 0.2), Quat::from_rotation_x(-0.5));
    part(&mut commands, gun, &cyl, &metal2, Vec3::new(0.0, 0.028, -0.35), Vec3::new(0.034, 0.34, 0.034), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    part(&mut commands, gun, &cyl, &metal2, Vec3::new(0.0, -0.02, -0.28), Vec3::new(0.04, 0.3, 0.04), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    let pump = part(&mut commands, gun, &cube, &wood, Vec3::new(0.0, -0.05, -0.28), Vec3::new(0.062, 0.05, 0.14), Quat::IDENTITY);
    commands.entity(pump).insert(Pump);
    part(&mut commands, gun, &cube, &metal, Vec3::new(0.0, 0.058, -0.06), Vec3::new(0.016, 0.026, 0.05), Quat::IDENTITY);
    part(&mut commands, gun, &sphere, &glow, Vec3::new(0.0, 0.052, 0.12), Vec3::splat(0.014), Quat::IDENTITY);
    let flash = part(&mut commands, gun, &sphere, &flash_mat, Vec3::new(0.0, 0.028, -0.58), Vec3::splat(0.0), Quat::IDENTITY);
    commands.entity(flash).insert(MuzzleFlash);

    // kick boot (comes up from below)
    let boot = commands.spawn((Boot, Transform::from_translation(Vec3::new(0.1, -1.2, -0.2)), Visibility::Hidden, layer.clone())).id();
    commands.entity(root).add_child(boot);
    part(&mut commands, boot, &cube, &trouser, Vec3::new(0.0, 0.0, 0.25), Vec3::new(0.16, 0.16, 0.5), Quat::IDENTITY);
    part(&mut commands, boot, &cube, &shoe, Vec3::new(0.0, -0.02, -0.12), Vec3::new(0.17, 0.12, 0.3), Quat::IDENTITY);

    // ropes (world layer)
    for slot in 0..2 {
        commands.spawn((Rope(slot), Mesh3d(g.cyl.clone()), MeshMaterial3d(g.rope.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
        commands.spawn((RopeAnchor(slot), Mesh3d(g.sphere.clone()), MeshMaterial3d(g.rope.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn update_viewmodel(
    time: Res<Time>,
    input: Res<PlayerInput>,
    mut vs: ResMut<ViewState>,
    state: Res<crate::input::GameState_>,
    pq: Query<&Player>,
    mut root: Query<&mut Visibility, (With<ViewRoot>, Without<Boot>)>,
    mut gun: Query<&mut Transform, (With<GunRoot>, Without<ArmL>, Without<ArmR>, Without<Boot>, Without<MuzzleFlash>, Without<Pump>)>,
    mut arm_l: Query<&mut Transform, (With<ArmL>, Without<GunRoot>, Without<ArmR>, Without<Boot>, Without<MuzzleFlash>, Without<Pump>)>,
    mut arm_r: Query<&mut Transform, (With<ArmR>, Without<GunRoot>, Without<ArmL>, Without<Boot>, Without<MuzzleFlash>, Without<Pump>)>,
    mut boot: Query<(&mut Transform, &mut Visibility), (With<Boot>, Without<GunRoot>, Without<ArmL>, Without<ArmR>, Without<MuzzleFlash>, Without<Pump>, Without<ViewRoot>)>,
    mut flash: Query<&mut Transform, (With<MuzzleFlash>, Without<GunRoot>, Without<ArmL>, Without<ArmR>, Without<Boot>, Without<Pump>)>,
    mut pump: Query<&mut Transform, (With<Pump>, Without<GunRoot>, Without<ArmL>, Without<ArmR>, Without<Boot>, Without<MuzzleFlash>)>,
) {
    let Ok(p) = pq.single() else { return };
    let dt = time.delta_secs().clamp(0.0, 0.05);
    vs.recoil = damp(vs.recoil, 0.0, 14.0, dt);
    vs.flash = (vs.flash - dt * 14.0).max(0.0);
    vs.pump = (vs.pump - dt * 3.5).max(0.0);
    vs.kick_t = (vs.kick_t - dt).max(0.0);
    vs.sway = vs.sway.lerp(-input.look * 3.0, 1.0 - (-12.0 * dt).exp()).clamp_length_max(0.12);

    let moving = (p.flat_speed / 13.0).min(1.5) * if p.body.grounded && !p.sliding { 1.0 } else { 0.0 };
    let bob = Vec3::new((p.bob).cos() * 0.012, (p.bob * 2.0).sin() * 0.016, 0.0) * moving;
    let air = if p.body.grounded { 0.0 } else { 0.015 };
    let slide = if p.sliding { 1.0 } else { 0.0 };
    let wall = if p.wallrun.is_some() { 1.0 } else { 0.0 };
    let dash = if p.dash_t > 0.0 { 1.0 } else { 0.0 };

    for mut v in &mut root {
        *v = if p.dead || state.0 != GameState::Playing { Visibility::Hidden } else { Visibility::Inherited };
    }
    let base_gun = Vec3::new(0.17, -0.2, -0.46);
    for mut t in &mut gun {
        t.translation = base_gun + bob + Vec3::new(vs.sway.x * 0.5, vs.sway.y * 0.4 - air - slide * 0.07 - dash * 0.05, vs.recoil * 0.1 + dash * 0.04);
        t.rotation = Quat::from_euler(EulerRot::YXZ, vs.sway.x * 0.5, vs.recoil * 0.22 + vs.sway.y * 0.3 - dash * 0.15, -slide * 0.4 + wall * 0.1);
    }
    for mut t in &mut arm_r {
        t.translation = Vec3::new(0.27, -0.33, 0.05) + bob + Vec3::new(vs.sway.x * 0.5, vs.sway.y * 0.4 - air - slide * 0.07, vs.recoil * 0.1);
        t.rotation = Quat::from_euler(EulerRot::YXZ, -0.16 + vs.sway.x * 0.5, 0.1 + vs.recoil * 0.2, -slide * 0.4);
    }
    // left arm: reaches to the foregrip normally, shoots out toward the hook when grappling
    let hooking = p.hooks.iter().any(|h| h.is_some());
    for mut t in &mut arm_l {
        let (px, py) = if hooking { (0.55, 0.15) } else { (0.12, 0.1) };
        let k = if hooking { 0.35 } else { 0.0 };
        t.translation = Vec3::new(-0.24 + k * 0.1, -0.33 + k * 0.1, 0.05) + bob + Vec3::new(vs.sway.x * 0.5, vs.sway.y * 0.4 - air - slide * 0.07, vs.recoil * 0.06);
        t.rotation = Quat::from_euler(EulerRot::YXZ, if hooking { -0.12 } else { -0.5 } + vs.sway.x * 0.3, py + vs.recoil * 0.1 + if hooking { 0.3 } else { 0.0 }, 0.0);
        let _ = px;
    }
    for mut t in &mut pump {
        t.translation.z = -0.28 + 0.1 * (vs.pump * 3.1).sin().max(0.0);
    }
    for mut t in &mut flash {
        t.scale = Vec3::splat(0.14 * vs.flash * (0.6 + 0.4 * (time.elapsed_secs() * 90.0).sin().abs()));
    }
    for (mut t, mut v) in &mut boot {
        if vs.kick_t > 0.0 {
            let k = 1.0 - vs.kick_t / 0.32;
            let swing = (k * std::f32::consts::PI).sin();
            *v = Visibility::Inherited;
            t.translation = Vec3::new(0.12, -0.75 + swing * 0.5, -0.1 - swing * 0.75);
            t.rotation = Quat::from_rotation_x(0.9 * (1.0 - swing));
        } else {
            *v = Visibility::Hidden;
        }
    }
}

pub fn update_ropes(
    pq: Query<&Player>,
    cam: Query<&Transform, (With<WorldCamera>, Without<Rope>, Without<RopeAnchor>)>,
    mut ropes: Query<(&Rope, &mut Transform, &mut Visibility), (Without<RopeAnchor>, Without<WorldCamera>)>,
    mut anchors: Query<(&RopeAnchor, &mut Transform, &mut Visibility), (Without<Rope>, Without<WorldCamera>)>,
) {
    let (Ok(p), Ok(c)) = (pq.single(), cam.single()) else { return };
    let rot = c.rotation;
    for (r, mut t, mut v) in &mut ropes {
        match p.hooks[r.0] {
            Some(h) => {
                let side = if r.0 == 0 { -1.0 } else { 1.0 };
                let start = c.translation + rot * Vec3::new(0.28 * side, -0.24, -0.7);
                let d = h.point - start;
                let l = d.length().max(0.01);
                *v = Visibility::Inherited;
                t.translation = start + d * 0.5;
                t.rotation = Quat::from_rotation_arc(Vec3::Y, d / l);
                t.scale = Vec3::new(0.035, l, 0.035);
            }
            None => *v = Visibility::Hidden,
        }
    }
    for (a, mut t, mut v) in &mut anchors {
        match p.hooks[a.0] {
            Some(h) => {
                *v = Visibility::Inherited;
                t.translation = h.point;
                t.scale = Vec3::splat(0.32);
            }
            None => *v = Visibility::Hidden,
        }
    }
}
