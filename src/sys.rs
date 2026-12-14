//! Engine-level glue: quality presets, adaptive quality, panic hook and the
//! headless smoke-test driver used by CI / development.
use crate::core::*;
use crate::enemy::Horde;
use crate::input::PlayerInput;
use crate::settings::{Quality, Settings};
use crate::sky::{Sun, TimeOfDay};
use bevy::asset::embedded_asset;
use bevy::core_pipeline::fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin};
use bevy::render::extract_component::ExtractComponent;
use bevy::render::render_resource::ShaderType;
use bevy::render::RenderApp;
use bevy::shader::ShaderRef;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

/// Body-camera post-process (see `shaders/bodycam.wesl`).
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub struct BodycamFx {
    pub time: f32,
    pub strength: f32,
    pub grain: f32,
    pub aberration: f32,
}

impl FullscreenMaterial for BodycamFx {
    fn fragment_shader() -> ShaderRef {
        "embedded://umg_rs/shaders/bodycam.wesl".into()
    }
}

pub struct BodycamPlugin;
impl Plugin for BodycamPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/bodycam.wesl");
        app.add_plugins(FullscreenMaterialPlugin::<BodycamFx>::default());
    }
}

/// Keeps the effect on the world camera in sync with the setting; animates grain.
pub fn bodycam_update(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    pq: Query<&crate::player::Player>,
    mut c: Commands,
    mut cams: Query<(Entity, Option<&mut BodycamFx>), With<WorldCamera>>,
) {
    let aim = pq.single().map(|p| p.aim).unwrap_or(0.0);
    for (e, fx) in &mut cams {
        match (settings.bodycam, fx) {
            (true, None) => {
                c.entity(e).insert(BodycamFx { time: 0.0, strength: 0.15, grain: 0.05, aberration: 0.006 });
            }
            (true, Some(mut f)) => {
                f.time = time.elapsed_secs() % 100.0;
                f.strength = 0.15 * (1.0 - 0.5 * aim);
            }
            (false, Some(_)) => {
                c.entity(e).remove::<BodycamFx>();
            }
            _ => {}
        }
    }
}

pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("PANIC: {info}\n{}", std::backtrace::Backtrace::force_capture());
        eprintln!("{msg}");
        crate::settings::write_crash_log(&msg);
        default(info);
    }));
}

pub fn apply_quality(
    settings: Res<Settings>,
    mut c: Commands,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    mut cascades: Query<&mut CascadeShadowConfig, With<Sun>>,
    cams: Query<(Entity, Has<Bloom>), With<WorldCamera>>,
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    mut gv: ResMut<bevy::audio::GlobalVolume>,
) {
    if !settings.is_changed() {
        return;
    }
    // uncapped frame-rate unless the player turns V-Sync on
    let pm = if settings.vsync { bevy::window::PresentMode::AutoVsync } else { bevy::window::PresentMode::AutoNoVsync };
    for mut w in &mut windows {
        if w.present_mode != pm {
            w.present_mode = pm;
        }
    }
    gv.volume = bevy::audio::Volume::Linear(settings.volume);
    let size = settings.quality.shadow_size();
    if shadow_map.size != size {
        shadow_map.size = size;
    }
    for mut cfg in &mut cascades {
        *cfg = CascadeShadowConfigBuilder {
            num_cascades: settings.quality.cascades(),
            minimum_distance: 0.1,
            maximum_distance: if settings.quality == Quality::Low { 90.0 } else { 130.0 },
            first_cascade_far_bound: 9.0,
            overlap_proportion: 0.25,
        }
        .build();
    }
    for (e, has) in &cams {
        if settings.bloom && !has {
            c.entity(e).insert(Bloom::NATURAL);
        } else if !settings.bloom && has {
            c.entity(e).remove::<Bloom>();
        }
    }
}

/// If the game stays below ~28 fps for a few seconds, step the quality down.
pub fn adaptive_quality(time: Res<Time<Real>>, state: Res<State<GameState>>, mut settings: ResMut<Settings>, mut acc: Local<(f32, u32, f32)>) {
    if *state.get() != GameState::Playing || !settings.auto_quality {
        *acc = (0.0, 0, acc.2);
        return;
    }
    acc.0 += time.delta_secs();
    acc.1 += 1;
    acc.2 -= time.delta_secs();
    if acc.0 >= 3.0 {
        let fps = acc.1 as f32 / acc.0;
        if fps < 28.0 && settings.quality != Quality::Low && acc.2 <= 0.0 {
            settings.quality = settings.quality.down();
            acc.2 = 6.0;
        }
        acc.0 = 0.0;
        acc.1 = 0;
    }
}

#[derive(Resource)]
pub struct Smoke {
    pub prefix: String,
    pub frame: u32,
}

/// `UMG_SMOKE=/path/prefix` : start a run, move, shoot, grab screenshots at
/// several times of day, then exit. Used to verify rendering without a GPU.
#[allow(clippy::too_many_arguments)]
pub fn smoke_driver(
    mut c: Commands,
    smoke: Option<ResMut<Smoke>>,
    mut horde: ResMut<Horde>,
    mut next: ResMut<NextState<GameState>>,
    mut input: ResMut<PlayerInput>,
    mut tod: ResMut<TimeOfDay>,
    mut settings: ResMut<Settings>,
    mut perks: ResMut<crate::perks::Perks>,
    mut menu: ResMut<crate::menu::Menu>,
    mut edit: ResMut<crate::input::LayoutEdit>,
    mut pq: Query<&mut crate::player::Player>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(mut s) = smoke else { return };
    s.frame += 1;
    let f = s.frame;
    let scene = std::env::var("UMG_SCENE").unwrap_or_default();
    if matches!(scene.as_str(), "title" | "settings" | "controls" | "layout" | "skins" | "achievements" | "tutorial" | "pause") {
        use crate::menu::View;
        if f == 3 {
            menu.back = View::Title;
            menu.view = match scene.as_str() {
                "controls" => View::Controls,
                "layout" => View::Layout,
                "skins" => View::Skins,
                "achievements" => View::Achievements,
                "tutorial" => View::Tutorial,
                "pause" => View::Pause,
                "title" => View::Title,
                _ => View::Settings,
            };
            menu.dirty = true;
            if scene == "controls" {
                menu.capture = Some(crate::controls::Action::Jump);
                menu.armed = 200;
            }
            if scene == "layout" {
                edit.selected = Some(crate::controls::Btn::Fire);
            }
        }
        if f == 30 {
            let p = format!("{}_{}.png", s.prefix, scene);
            c.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
        }
        if f == 40 {
            exit.write(AppExit::Success);
        }
        return;
    }
    if scene == "style" {
        if f == 3 {
            horde.fresh = true;
            next.set(GameState::Playing);
            tod.hour = 13.0;
        }
        perks.lives = 99;
        settings.auto_cycle = false;
        if f > 20 {
            input.mv = Vec2::new(0.0, 1.0);
            input.look = Vec2::new(0.006, 0.0);
        }
        if f == 60 && let Ok(mut p) = pq.single_mut() {
            p.third_person = true;
        }
        if f == 150 {
            let p = format!("{}_style.png", s.prefix);
            c.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
        }
        if f == 156 {
            exit.write(AppExit::Success);
        }
        return;
    }
    if settings.auto_cycle {
        settings.auto_cycle = false;
    }
    perks.lives = 99;
    if f == 3 {
        horde.fresh = true;
        next.set(GameState::Playing);
        tod.hour = 13.0;
    }
    if f > 20 {
        input.mv = Vec2::new(0.0, 1.0);
        input.fire_held = f % 6 < 3;
        input.jump_pressed = f % 50 == 0;
        input.look = Vec2::new(0.004, 0.0);
    }
    if std::env::var("UMG_SMOKE_PAUSE").is_ok() {
        match f {
            40 => next.set(GameState::Paused),
            80 => {
                let p = format!("{}_paused.png", s.prefix);
                c.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            }
            90 => {
                exit.write(AppExit::Success);
            }
            _ => {}
        }
        return;
    }
    let shot = |c: &mut Commands, name: &str| {
        let p = format!("{}_{}.png", s.prefix, name);
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
    };
    match f {
        73 => shot(&mut c, "day"),
        74 => tod.hour = 18.4,
        103 => shot(&mut c, "dusk"),
        104 => tod.hour = 0.5,
        133 => shot(&mut c, "night"),
        134 => tod.hour = 7.0,
        163 => shot(&mut c, "dawn"),
        175 => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}
