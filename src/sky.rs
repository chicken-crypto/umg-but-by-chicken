//! Day/night cycle: moving sun + moon, procedural sky dome, stars, clouds,
//! fog, ambient light and street lamps. Fully CPU driven and shader-free, so it
//! works on every GPU/driver (no compute-shader atmosphere needed).
use crate::core::WorldCamera;
use crate::gfx::{self, Gfx};
use crate::settings::Settings;
use crate::util::{lerp_color, rr, smooth};
use crate::world::LampLight;
use bevy::asset::RenderAssetUsages;
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, GlobalAmbientLight, NotShadowCaster};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use std::f32::consts::TAU;

#[derive(Resource)]
pub struct TimeOfDay {
    pub hour: f32,
}

#[derive(Resource, Default, Clone, Copy)]
pub struct SkyState {
    pub sun_dir: Vec3,
    /// sun elevation sine, -1..1
    pub e: f32,
    pub day: f32,
    pub night: f32,
    pub dusk: f32,
}

#[derive(Component)]
pub struct Sun;
#[derive(Component)]
pub struct SkyRoot;
#[derive(Component)]
pub struct SkyDome;
#[derive(Component)]
pub struct SunDisc;
#[derive(Component)]
pub struct MoonDisc;
#[derive(Component)]
pub struct StarField;
#[derive(Component)]
pub struct Cloud {
    pub speed: f32,
}

#[derive(Resource)]
pub struct SkyAssets {
    pub dome: Handle<Mesh>,
    pub dirs: Vec<Vec3>,
    pub sun_mat: Handle<StandardMaterial>,
    pub moon_mat: Handle<StandardMaterial>,
    pub star_mat: Handle<StandardMaterial>,
    pub cloud_mat: Handle<StandardMaterial>,
}

pub fn sun_direction(hour: f32) -> Vec3 {
    let a = (hour - 6.0) / 24.0 * TAU;
    Vec3::new(a.cos(), a.sin(), 0.42).normalize()
}

pub fn compute_state(hour: f32) -> SkyState {
    let sun_dir = sun_direction(hour);
    let e = sun_dir.y;
    let dusk = (-((e - 0.02) / 0.17).powi(2)).exp();
    SkyState { sun_dir, e, day: smooth(-0.04, 0.28, e), night: 1.0 - smooth(-0.24, 0.02, e), dusk }
}

fn lin(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b)
}

struct SkyColors {
    zenith: Vec3,
    horizon: Vec3,
}

fn sky_colors(s: &SkyState) -> SkyColors {
    let night_z = lin(0.0015, 0.003, 0.010);
    let night_h = lin(0.008, 0.012, 0.032);
    let day_z = lin(0.06, 0.19, 0.62);
    let day_h = lin(0.52, 0.70, 0.95);
    let dusk_z = lin(0.05, 0.09, 0.26);
    let dusk_h = lin(0.95, 0.36, 0.12);
    let z = lerp_color(night_z, day_z, s.day);
    let h = lerp_color(night_h, day_h, s.day);
    SkyColors { zenith: lerp_color(z, dusk_z, s.dusk * 0.7), horizon: lerp_color(h, dusk_h, s.dusk * 0.85) }
}

pub fn setup_sky(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    g: Res<Gfx>,
    settings: Res<Settings>,
) {
    commands.insert_resource(TimeOfDay { hour: settings.hour });
    commands.insert_resource(SkyState::default());
    commands.insert_resource(ClearColor(Color::BLACK));
    commands.insert_resource(GlobalAmbientLight { color: Color::srgb(0.7, 0.8, 1.0), brightness: 400.0, ..default() });
    commands.insert_resource(DirectionalLightShadowMap { size: settings.quality.shadow_size() });

    // sun / moon light
    commands.spawn((
        Sun,
        DirectionalLight { illuminance: 10_000.0, shadow_maps_enabled: true, ..default() },
        bevy::camera::visibility::RenderLayers::from_layers(&[0, crate::core::VIEW_LAYER]),
        CascadeShadowConfigBuilder {
            num_cascades: settings.quality.cascades(),
            minimum_distance: 0.1,
            maximum_distance: 130.0,
            first_cascade_far_bound: 9.0,
            overlap_proportion: 0.25,
        }
        .build(),
        Transform::from_xyz(0.0, 50.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // dome
    let dome_mesh = gfx::sky_dome(900.0);
    let dirs = gfx::dome_dirs(&dome_mesh);
    let dome = meshes.add(dome_mesh);
    let dome_mat = mats.add(StandardMaterial { base_color: Color::WHITE, unlit: true, fog_enabled: false, cull_mode: None, ..default() });
    let sun_mat = mats.add(StandardMaterial { base_color: Color::LinearRgba(LinearRgba::rgb(60.0, 48.0, 28.0)), unlit: true, fog_enabled: false, ..default() });
    let moon_mat = mats.add(StandardMaterial { base_color: Color::LinearRgba(LinearRgba::rgb(2.0, 2.2, 3.0)), unlit: true, fog_enabled: false, ..default() });
    let star_mat = mats.add(StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(5.0, 5.0, 6.0, 0.0)),
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    let cloud_mat = mats.add(StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(1.0, 1.0, 1.0, 0.92)),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });

    commands
        .spawn((SkyRoot, Transform::default(), Visibility::default()))
        .with_children(|p| {
            p.spawn((SkyDome, Mesh3d(dome.clone()), MeshMaterial3d(dome_mat), NotShadowCaster));
            p.spawn((SunDisc, Mesh3d(g.sphere.clone()), MeshMaterial3d(sun_mat.clone()), Transform::from_scale(Vec3::splat(70.0)), NotShadowCaster));
            p.spawn((MoonDisc, Mesh3d(g.sphere.clone()), MeshMaterial3d(moon_mat.clone()), Transform::from_scale(Vec3::splat(46.0)), NotShadowCaster));
            p.spawn((StarField, Mesh3d(meshes.add(gfx::star_field(520, 860.0))), MeshMaterial3d(star_mat.clone()), NotShadowCaster));
        });

    // clouds (world-fixed so they drift past)
    for _ in 0..18 {
        let c = Vec3::new(rr(-700.0, 700.0), rr(150.0, 260.0), rr(-700.0, 700.0));
        commands
            .spawn((Cloud { speed: rr(2.0, 6.0) }, Transform::from_translation(c), Visibility::default()))
            .with_children(|p| {
                for _ in 0..5 {
                    p.spawn((
                        Mesh3d(g.sphere.clone()),
                        MeshMaterial3d(cloud_mat.clone()),
                        Transform::from_translation(Vec3::new(rr(-55.0, 55.0), rr(-4.0, 6.0), rr(-35.0, 35.0)))
                            .with_scale(Vec3::new(rr(60.0, 110.0), rr(14.0, 24.0), rr(40.0, 70.0))),
                        NotShadowCaster,
                    ));
                }
            });
    }
    commands.insert_resource(SkyAssets { dome, dirs, sun_mat, moon_mat, star_mat, cloud_mat });
}

/// Advance time of day.
pub fn advance_time(time: Res<Time<Real>>, settings: Res<Settings>, mut tod: ResMut<TimeOfDay>) {
    if settings.auto_cycle {
        tod.hour = (tod.hour + time.delta_secs() * 24.0 / (settings.day_minutes * 60.0)).rem_euclid(24.0);
    }
    if !tod.hour.is_finite() {
        tod.hour = 12.0;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn update_sky(
    tod: Res<TimeOfDay>,
    time: Res<Time>,
    sky_assets: Res<SkyAssets>,
    mut state: ResMut<SkyState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    cam: Query<&Transform, (With<WorldCamera>, Without<SkyRoot>, Without<Sun>)>,
    mut sun: Query<(&mut Transform, &mut DirectionalLight), (With<Sun>, Without<SkyRoot>, Without<WorldCamera>)>,
    mut root: Query<&mut Transform, (With<SkyRoot>, Without<Sun>, Without<WorldCamera>, Without<SunDisc>, Without<MoonDisc>, Without<StarField>, Without<Cloud>)>,
    mut discs: ParamSet<(
        Query<&mut Transform, (With<SunDisc>, Without<SkyRoot>, Without<Sun>, Without<WorldCamera>)>,
        Query<&mut Transform, (With<MoonDisc>, Without<SkyRoot>, Without<Sun>, Without<WorldCamera>)>,
        Query<&mut Transform, (With<StarField>, Without<SkyRoot>, Without<Sun>, Without<WorldCamera>)>,
        Query<&mut Transform, (With<Cloud>, Without<SkyRoot>, Without<Sun>, Without<WorldCamera>)>,
    )>,
    mut fog: Query<&mut DistanceFog>,
    mut lamps: Query<(&mut PointLight, &LampLight)>,
) {
    let s = compute_state(tod.hour);
    *state = s;
    let col = sky_colors(&s);

    // follow camera
    if let (Ok(c), Ok(mut r)) = (cam.single(), root.single_mut()) {
        r.translation = c.translation;
    }

    // light: sun by day, moon by night
    let sun_i = 15_000.0 * smooth(-0.03, 0.30, s.e);
    let moon_i = 1_300.0 * (1.0 - smooth(-0.30, -0.05, s.e));
    if let Ok((mut tr, mut light)) = sun.single_mut() {
        let (dir, i, color) = if sun_i >= moon_i {
            (s.sun_dir, sun_i, lerp_color(lin(1.0, 0.52, 0.28), lin(1.0, 0.95, 0.86), smooth(0.0, 0.4, s.e)))
        } else {
            (-s.sun_dir, moon_i, lin(0.55, 0.68, 1.0))
        };
        let mut d = dir;
        d.y = d.y.max(0.14);
        let d = d.normalize();
        *tr = Transform::from_translation(d * 60.0).looking_at(Vec3::ZERO, Vec3::Y);
        light.illuminance = i;
        light.color = Color::linear_rgb(color.x, color.y, color.z);
    }

    let amb = lerp_color(lin(0.30, 0.42, 0.85), lin(0.72, 0.84, 1.0), s.day);
    ambient.color = Color::linear_rgb(amb.x, amb.y, amb.z);
    ambient.brightness = 45.0 + 600.0 * s.day + 140.0 * s.dusk;

    let fog_c = col.horizon * 0.9;
    clear.0 = Color::linear_rgb(col.horizon.x, col.horizon.y, col.horizon.z);
    for mut f in &mut fog {
        f.color = Color::linear_rgb(fog_c.x, fog_c.y, fog_c.z);
        f.directional_light_color = Color::linear_rgb(1.0 * s.day, 0.8 * s.day, 0.55 * s.day);
        f.falloff = FogFalloff::Exponential { density: 0.0052 - 0.0024 * s.day + 0.0012 * s.dusk };
    }

    // dome colours
    if let Some(mut mesh) = meshes.get_mut(&sky_assets.dome) {
        let glow_col = lerp_color(lin(1.0, 0.55, 0.25), lin(1.0, 0.92, 0.75), smooth(0.0, 0.4, s.e));
        let vis = smooth(-0.18, 0.06, s.e);
        let moon_dir = -s.sun_dir;
        let colors: Vec<[f32; 4]> = sky_assets
            .dirs
            .iter()
            .map(|d| {
                let t = d.y.max(0.0).powf(0.45);
                let mut c = lerp_color(col.horizon, col.zenith, t);
                if d.y < 0.0 {
                    c = lerp_color(col.horizon, col.horizon * 0.55, smooth(0.0, 0.5, -d.y));
                }
                let gs = d.dot(s.sun_dir).max(0.0);
                c += glow_col * (gs.powi(48) * 1.4 + gs.powi(7) * 0.28) * vis;
                let gm = d.dot(moon_dir).max(0.0);
                c += lin(0.5, 0.6, 0.9) * gm.powi(60) * 0.25 * s.night;
                [c.x, c.y, c.z, 1.0]
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, VertexAttributeValues::Float32x4(colors));
    }
    let _ = RenderAssetUsages::default();

    // discs / stars
    for mut t in &mut discs.p0() {
        t.translation = s.sun_dir * 830.0;
    }
    for mut t in &mut discs.p1() {
        t.translation = -s.sun_dir * 830.0;
    }
    for mut t in &mut discs.p2() {
        t.rotation = Quat::from_axis_angle(Vec3::new(0.3, 1.0, 0.2).normalize(), tod.hour / 24.0 * TAU);
    }
    if let Some(mut m) = mats.get_mut(&sky_assets.sun_mat) {
        let v = smooth(-0.08, 0.04, s.e);
        m.base_color = Color::LinearRgba(LinearRgba::rgb(60.0 * v, 46.0 * v, 26.0 * v + (1.0 - v) * 0.0));
    }
    if let Some(mut m) = mats.get_mut(&sky_assets.moon_mat) {
        let v = smooth(-0.04, -0.2, s.e) * 1.0;
        m.base_color = Color::LinearRgba(LinearRgba::rgb(2.4 * v, 2.6 * v, 3.4 * v));
    }
    if let Some(mut m) = mats.get_mut(&sky_assets.star_mat) {
        m.base_color = Color::LinearRgba(LinearRgba::new(5.0, 5.0, 6.0, (s.night - 0.15).max(0.0) * 1.2));
    }
    if let Some(mut m) = mats.get_mut(&sky_assets.cloud_mat) {
        let day_c = lerp_color(lin(0.04, 0.05, 0.09), lin(1.0, 1.0, 1.0), s.day);
        let c = lerp_color(day_c, lin(1.0, 0.5, 0.3), s.dusk * 0.8 * (0.4 + 0.6 * s.day));
        m.base_color = Color::LinearRgba(LinearRgba::new(c.x, c.y, c.z, 0.9));
    }
    for mut t in &mut discs.p3() {
        t.translation.x += 3.0 * time.delta_secs();
        if t.translation.x > 760.0 {
            t.translation.x = -760.0;
        }
    }

    // lamps turn on at dusk
    let lamp_on = 1.0 - smooth(0.0, 0.22, s.e);
    for (mut pl, lamp) in &mut lamps {
        pl.intensity = lamp.base * lamp_on;
    }
}
