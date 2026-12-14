//! untitled momentum game — Rust / Bevy rewrite.
//!
//! Layout: `player` (movement) / `collision` (own physics) / `world` (arena) /
//! `sky` (day-night) / `enemy` + `combat` + `fx` (action) / `hud` + `menu` (UI).
mod collision;
mod combat;
mod controls;
mod core;
mod enemy;
mod fx;
mod gfx;
mod hud;
mod input;
mod menu;
mod models;
mod perks;
mod player;
mod progress;
mod settings;
mod sky;
mod sys;
mod util;
mod viewmodel;
mod world;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};

#[bevy_main]
pub fn main() {
    sys::install_panic_hook();
    util::reseed(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(12345),
    );
    let settings = settings::load();
    let settings_vsync = settings.vsync;
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "umg but by chicken".into(),
            resolution: WindowResolution::new(1280, 720),
            present_mode: if settings_vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync },
            ..default()
        }),
        ..default()
    }))
    .add_plugins(sys::BodycamPlugin)
    .insert_resource(settings)
    .init_state::<core::GameState>()
    .insert_resource(collision::Level::default())
    .insert_resource(perks::Perks::default())
    .insert_resource(core::Stats { best: settings::load_best(), ..default() })
    .insert_resource(core::Shake::default())
    .insert_resource(core::TimeFx { hitstop: 0.0, bullet: 0.0 })
    .insert_resource(core::TouchMode(cfg!(target_os = "android")))
    .insert_resource(input::PlayerInput::default())
    .insert_resource(input::LayoutEdit::default())
    .insert_resource(input::TouchState::default())
    .insert_resource(input::GameState_(core::GameState::Title))
    .insert_resource(enemy::Horde::default())
    .insert_resource(enemy::HitMark::default())
    .insert_resource(combat::Weapon::default())
    .insert_resource(fx::FxBudget::default())
    .insert_resource(menu::Menu::default())
    .insert_resource(progress::load())
    .add_message::<core::Hurt>()
    .add_message::<core::Boom>()
    .add_message::<core::Say>()
    .add_message::<core::PEvent>()
    .add_message::<menu::MenuAct>()
    .add_systems(
        Startup,
        (
            gfx::setup_gfx,
            (world::build_world, sky::setup_sky, player::spawn_player, input::spawn_touch_ui, hud::setup_hud),
            (viewmodel::setup_viewmodel, fx::setup_speed_lines),
        )
            .chain(),
    );

    if let Ok(prefix) = std::env::var("UMG_SMOKE") {
        app.insert_resource(sys::Smoke { prefix, frame: 0 });
    }

    // always-on systems (menus, sky, cameras, UI)
    app.add_systems(
        Update,
        (
            input::mirror_state,
            input::gather_input,
            sys::smoke_driver,
            input::ui_scale_system,
            input::touch_ui_layout,
            menu::on_enter_state,
            menu::pause_toggle,
            menu::capture_binding,
            input::layout_editor,
            menu::menu_act,
            menu::begin_run,
            menu::menu_rebuild,
            menu::title_spin,
            sky::advance_time,
            sky::update_sky,
        )
            .chain(),
    )
    .add_systems(
        Update,
        (
            fx::time_fx,
            fx::count_budget,
            player::camera_update,
            player::rebuild_hero,
            gfx::rich_label_system,
            player::animate_hero,
            viewmodel::update_viewmodel,
            viewmodel::update_ropes,
            hud::hud_update,
            input::cursor_grab,
            sys::apply_quality,
            sys::bodycam_update,
            progress::achievement_check,
            progress::autosave,
            sys::adaptive_quality,
            settings::autosave,
        )
            .chain()
            .after(menu::title_spin),
    );

    // gameplay simulation (only while playing)
    app.add_systems(
        Update,
        (
            player::player_update,
            player::player_damage,
            combat::weapons_update,
            enemy::enemy_ai,
            enemy::animate_enemies,
            enemy::update_projectiles,
            combat::props_update,
            combat::handle_booms,
            enemy::reap_enemies,
            enemy::horde_update,
            enemy::stats_update,
        )
            .chain()
            .after(input::gather_input)
            .before(player::camera_update)
            .run_if(in_state(core::GameState::Playing)),
    )
    // effects (time-scaled; harmless while paused)
    .add_systems(
        Update,
        (
            fx::player_fx,
            fx::motion_fx,
            fx::update_particles,
            fx::update_tracers,
            fx::update_fireballs,
            fx::update_lights,
            fx::update_gibs,
            fx::update_speed_lines,
        )
            .after(player::camera_update),
    );
    app.run();
}
