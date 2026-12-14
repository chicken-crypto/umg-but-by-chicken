//! First-person AK-47 + thin blocky arms (second camera, own FOV so 120-160 degree world FOV never
//! stretches them), recoil / reload / aim-down-sights animation, and the grapple ropes.
use crate::core::*;
use crate::gfx::Gfx;
use crate::input::PlayerInput;
use crate::player::Player;
use crate::progress::{self, Progress};
use crate::util::*;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct ViewState {
    pub recoil: f32,
    pub kick_t: f32,
    pub flash: f32,
    /// 0..1 reload progress (0 = not reloading)
    pub reload: f32,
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
pub struct Rope(pub usize);
#[derive(Component)]
pub struct RopeAnchor(pub usize);

/// Muzzle position in gun space (for tracers / flash).
pub const HIP: Vec3 = Vec3::new(0.21, -0.285, -0.56);
pub const ADS: Vec3 = Vec3::new(0.0, -0.118, -0.40);

pub fn setup_viewmodel(mut commands: Commands, mut g: ResMut<Gfx>, mut mats: ResMut<Assets<StandardMaterial>>, cam: Single<Entity, With<ViewCamera>>) {
    commands.insert_resource(ViewState::default());
    let layer = RenderLayers::layer(VIEW_LAYER);
    let skin = g.mat(&mut mats, [226, 180, 148], 0.55, 0.0);
    let sleeve = g.mat(&mut mats, [60, 66, 52], 0.85, 0.0);
    let trouser = g.mat(&mut mats, [38, 42, 56], 0.85, 0.0);
    let shoe = g.mat(&mut mats, [28, 26, 26], 0.55, 0.1);
    let (cube, flash_mat, m_ak, ak) = (g.cube.clone(), g.flash.clone(), g.m_ak.clone(), g.ak.clone());
    let sphere = g.sphere.clone();

    let root = commands.spawn((ViewRoot, Transform::default(), Visibility::default(), layer.clone())).id();
    commands.entity(*cam).add_child(root);
    let gun = commands.spawn((GunRoot, Transform::from_translation(HIP), Visibility::default(), layer.clone())).id();
    commands.entity(root).add_child(gun);
    // the rifle
    let rifle = commands.spawn((Mesh3d(m_ak), MeshMaterial3d(ak), Transform::default(), layer.clone(), NotShadowCaster)).id();
    commands.entity(gun).add_child(rifle);
    let flash = commands.spawn((MuzzleFlash, Mesh3d(sphere), MeshMaterial3d(flash_mat), Transform::from_translation(Vec3::new(0.0, 0.035, -0.56)).with_scale(Vec3::ZERO), layer.clone(), NotShadowCaster)).id();
    commands.entity(gun).add_child(flash);

    let part = |commands: &mut Commands, parent: Entity, mat: &Handle<StandardMaterial>, pos: Vec3, scale: Vec3| {
        let e = commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(pos).with_scale(scale), layer.clone(), NotShadowCaster)).id();
        commands.entity(parent).add_child(e);
    };
    // thin blocky arm: sleeve, forearm, hand, thumb; the hand ends at -0.70 m from the pivot
    let make_arm = |commands: &mut Commands, target: Vec3, dir: Vec3, side: f32| -> Entity {
        let d = dir.normalize();
        let pivot_pos = target - d * 0.70;
        let pivot = commands.spawn((Transform::from_translation(pivot_pos).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, d)), Visibility::default(), layer.clone())).id();
        part(commands, pivot, &sleeve, Vec3::new(0.0, 0.0, -0.17), Vec3::new(0.05, 0.05, 0.34));
        part(commands, pivot, &skin, Vec3::new(0.0, 0.0, -0.47), Vec3::new(0.038, 0.038, 0.28));
        part(commands, pivot, &skin, Vec3::new(0.0, 0.0, -0.66), Vec3::new(0.048, 0.03, 0.09));
        part(commands, pivot, &skin, Vec3::new(-0.027 * side, 0.01, -0.67), Vec3::new(0.016, 0.02, 0.055));
        for i in 0..3 {
            part(commands, pivot, &skin, Vec3::new((-0.014 + 0.014 * i as f32) * side, -0.002, -0.715), Vec3::new(0.012, 0.016, 0.04));
        }
        commands.entity(gun).add_child(pivot);
        pivot
    };
    let arm_r = make_arm(&mut commands, Vec3::new(0.0, -0.105, 0.11), Vec3::new(-0.30, 0.62, -1.0), 1.0);
    commands.entity(arm_r).insert(ArmR);
    let arm_l = make_arm(&mut commands, Vec3::new(0.0, -0.045, -0.33), Vec3::new(0.50, 0.55, -1.0), -1.0);
    commands.entity(arm_l).insert(ArmL);

    // kick boot
    let boot = commands.spawn((Boot, Transform::from_translation(Vec3::new(0.1, -1.2, -0.2)), Visibility::Hidden, layer.clone())).id();
    commands.entity(root).add_child(boot);
    part(&mut commands, boot, &trouser, Vec3::new(0.0, 0.0, 0.25), Vec3::new(0.16, 0.16, 0.5));
    part(&mut commands, boot, &shoe, Vec3::new(0.0, -0.02, -0.12), Vec3::new(0.17, 0.12, 0.3));

    for slot in 0..2 {
        commands.spawn((Rope(slot), Mesh3d(g.cyl.clone()), MeshMaterial3d(g.rope.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
        commands.spawn((RopeAnchor(slot), Mesh3d(g.sphere.clone()), MeshMaterial3d(g.rope.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
    }
}

type GunQ<'w, 's> = Query<'w, 's, &'static mut Transform, (With<GunRoot>, Without<ArmL>, Without<Boot>, Without<MuzzleFlash>)>;

#[allow(clippy::too_many_arguments)]
pub fn update_viewmodel(
    time: Res<Time>,
    input: Res<PlayerInput>,
    state: Res<crate::input::GameState_>,
    progress: Res<Progress>,
    g: Res<Gfx>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut vs: ResMut<ViewState>,
    pq: Query<&Player>,
    mut root: Query<&mut Visibility, (With<ViewRoot>, Without<Boot>)>,
    (mut gun, mut arm_l, mut boot, mut flash): (
        GunQ,
        Query<&mut Transform, (With<ArmL>, Without<GunRoot>, Without<Boot>, Without<MuzzleFlash>)>,
        Query<(&mut Transform, &mut Visibility), (With<Boot>, Without<GunRoot>, Without<ArmL>, Without<MuzzleFlash>, Without<ViewRoot>)>,
        Query<&mut Transform, (With<MuzzleFlash>, Without<GunRoot>, Without<ArmL>, Without<Boot>)>,
    ),
) {
    let Ok(p) = pq.single() else { return };
    let dt = time.delta_secs().clamp(0.0, 0.05);
    vs.recoil = damp(vs.recoil, 0.0, 16.0, dt);
    vs.flash = (vs.flash - dt * 18.0).max(0.0);
    vs.kick_t = (vs.kick_t - dt).max(0.0);
    vs.sway = vs.sway.lerp(-input.look * 3.0, 1.0 - (-12.0 * dt).exp()).clamp_length_max(0.1);
    // weapon skin tint
    if let Some(mut m) = mats.get_mut(&g.ak) {
        let c = progress::skin_color(progress.equipped, time.elapsed_secs());
        if m.base_color != c {
            m.base_color = c;
        }
    }

    let aim = p.aim;
    let moving = (p.flat_speed / 13.0).min(1.5) * if p.body.grounded && !p.sliding { 1.0 } else { 0.0 } * (1.0 - 0.8 * aim);
    let bob = Vec3::new(p.bob.cos() * 0.012, (p.bob * 2.0).sin() * 0.016, 0.0) * moving;
    let air = if p.body.grounded { 0.0 } else { 0.012 };
    let slide = if p.sliding { 1.0 } else { 0.0 };
    let dash = if p.dash_t > 0.0 { 1.0 } else { 0.0 };
    let rl = vs.reload;
    let rl_dip = (rl * std::f32::consts::PI).sin();
    let playing = state.0 == GameState::Playing;
    for mut v in &mut root {
        *v = if p.dead || !playing || p.third_person { Visibility::Hidden } else { Visibility::Inherited };
    }
    let base = HIP.lerp(ADS, aim);
    for mut t in &mut gun {
        t.translation = base + bob + Vec3::new(vs.sway.x * 0.5 * (1.0 - aim), vs.sway.y * 0.4 * (1.0 - aim) - air - slide * 0.07 - rl_dip * 0.09 - dash * 0.05, vs.recoil * 0.07 + dash * 0.04 + rl_dip * 0.06);
        t.rotation = Quat::from_euler(EulerRot::YXZ, vs.sway.x * 0.4 * (1.0 - aim) + rl_dip * 0.25, vs.recoil * 0.045 + vs.sway.y * 0.3 - rl_dip * 0.55 - dash * 0.15, -slide * 0.4 + rl_dip * 0.2);
    }
    // left hand drops to the magazine during the reload
    for mut t in &mut arm_l {
        let drop = (rl * 1.4).min(1.0) * (1.0 - rl).max(0.0) * 4.0;
        t.translation.y = -0.045 - 0.04 - drop.min(1.0) * 0.16 * rl_dip.max(0.2) + 0.04;
    }
    for mut t in &mut flash {
        t.scale = Vec3::splat(0.17 * vs.flash * (0.6 + 0.4 * (time.elapsed_secs() * 90.0).sin().abs()));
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
