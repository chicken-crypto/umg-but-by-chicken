//! Shared types: game state, markers, cross-module messages and run statistics.
use bevy::prelude::*;

#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GameState {
    #[default]
    Title,
    Playing,
    Paused,
    Shop,
    Dead,
}

#[derive(Component)]
pub struct WorldCamera;
#[derive(Component)]
pub struct ViewCamera;
#[derive(Component)]
pub struct PlayerTag;

pub const VIEW_LAYER: usize = 1;

/// Damage dealt to the player.
#[derive(Message, Clone, Copy)]
pub struct Hurt {
    pub amount: f32,
    pub from: Vec3,
    /// Ignores bubble shield (lava, falling out of the world).
    pub pierce: bool,
}

/// Things the player did, consumed by FX/HUD.
#[derive(Message, Clone, Copy)]
pub enum PEvent {
    Jump,
    AirJump,
    Land(f32),
    SlideStart,
    Dash,
    WallJump(Vec3),
    HookFire(Vec3),
    Died,
}

/// An explosion anywhere in the world.
#[derive(Message, Clone, Copy)]
pub struct Boom {
    pub pos: Vec3,
    pub radius: f32,
    pub dmg: f32,
    pub push: f32,
    pub by_player: bool,
}

/// A line of text for the kill-feed / big announcer.
#[derive(Message, Clone)]
pub struct Say {
    pub text: String,
    pub big: bool,
    pub color: Color,
}

#[derive(Resource, Default)]
pub struct Shake {
    pub trauma: f32,
}
impl Shake {
    pub fn add(&mut self, v: f32) {
        self.trauma = (self.trauma + v).min(1.0);
    }
}

#[derive(Resource, Default)]
pub struct Stats {
    pub score: u32,
    pub best: u32,
    pub kills: u32,
    pub wave: u32,
    pub combo: u32,
    pub combo_t: f32,
    pub style: f32,
    pub rank: usize,
    pub tokens: u32,
    pub hurt_this_wave: bool,
    pub flawless: u32,
    pub bosses: u32,
    pub bhop_chain: u32,
    pub max_bhop: u32,
    pub dual_hook: bool,
}

pub const RANKS: [&str; 7] = ["", "COOL", "NICE", "SICK", "INSANE", "UNREAL", "UNTITLED!!"];

/// True once a touch has been seen (or on Android from the start).
#[derive(Resource)]
pub struct TouchMode(pub bool);

/// Effective gameplay time scale (hit-stop, bullet-time).
#[derive(Resource)]
pub struct TimeFx {
    pub hitstop: f32,
    pub bullet: f32,
}

impl Stats {
    pub fn add_style(&mut self, v: f32) {
        self.style = (self.style + v).min(100.0);
    }
}
