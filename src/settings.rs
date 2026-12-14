//! Persistent settings (FOV, day/night, quality ...). Loading never fails:
//! bad / missing files fall back to defaults and every value is clamped.
use crate::controls::{Bindings, TouchLayout};
use bevy::prelude::*;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Ru,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UiFont {
    Game,
    Bages,
}

/// Look of the characters: the original blocky "Roblox" figures or realistic humans.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModelStyle {
    Roblox,
    Realistic,
}
impl ModelStyle {
    pub fn toggle(self) -> Self {
        match self {
            ModelStyle::Roblox => ModelStyle::Realistic,
            ModelStyle::Realistic => ModelStyle::Roblox,
        }
    }
    pub fn name(self, l: Lang) -> &'static str {
        match (self, l) {
            (ModelStyle::Roblox, _) => "Roblox",
            (ModelStyle::Realistic, Lang::En) => "Realistic",
            (ModelStyle::Realistic, Lang::Ru) => "Реалистичный",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quality {
    Low,
    Medium,
    High,
}
impl Quality {
    pub fn next(self) -> Self {
        match self {
            Quality::Low => Quality::Medium,
            Quality::Medium => Quality::High,
            Quality::High => Quality::Low,
        }
    }
    pub fn down(self) -> Self {
        match self {
            Quality::High => Quality::Medium,
            _ => Quality::Low,
        }
    }
    pub fn name(self, l: Lang) -> &'static str {
        match (self, l) {
            (Quality::Low, Lang::En) => "low",
            (Quality::Medium, Lang::En) => "medium",
            (Quality::High, Lang::En) => "high",
            (Quality::Low, Lang::Ru) => "низкое",
            (Quality::Medium, Lang::Ru) => "среднее",
            (Quality::High, Lang::Ru) => "высокое",
        }
    }
    pub fn id(self) -> u8 {
        self as u8
    }
    pub fn from_id(i: u8) -> Self {
        match i {
            0 => Quality::Low,
            1 => Quality::Medium,
            _ => Quality::High,
        }
    }
    /// Max simultaneous particles.
    pub fn particles(self) -> usize {
        match self {
            Quality::Low => 90,
            Quality::Medium => 220,
            Quality::High => 420,
        }
    }
    pub fn max_enemies(self) -> usize {
        match self {
            Quality::Low => 10,
            Quality::Medium => 16,
            Quality::High => 24,
        }
    }
    pub fn shadow_size(self) -> usize {
        match self {
            Quality::Low => 1024,
            Quality::Medium => 2048,
            Quality::High => 4096,
        }
    }
    pub fn cascades(self) -> usize {
        match self {
            Quality::Low => 2,
            _ => 3,
        }
    }
}

#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Settings {
    /// Horizontal field of view in degrees (60..=160).
    pub fov: f32,
    pub sens: f32,
    pub quality: Quality,
    /// 0..24
    pub hour: f32,
    pub auto_cycle: bool,
    /// Length of a full in-game day in minutes.
    pub day_minutes: f32,
    pub lang: Lang,
    pub show_fps: bool,
    pub shake: f32,
    pub touch_scale: f32,
    pub bloom: bool,
    pub auto_quality: bool,
    pub style: ModelStyle,
    pub font: UiFont,
    pub vsync: bool,
    pub bodycam: bool,
    pub volume: f32,
    pub stick_size: f32,
    pub stick_slide: bool,
    pub look_speed: f32,
    pub bindings: Bindings,
    pub layout: TouchLayout,
}

pub const FOV_MIN: f32 = 60.0;
pub const FOV_MAX: f32 = 160.0;

impl Default for Settings {
    fn default() -> Self {
        Self {
            fov: 120.0,
            sens: 1.0,
            quality: if cfg!(target_os = "android") { Quality::Medium } else { Quality::High },
            hour: 14.0,
            auto_cycle: true,
            day_minutes: 6.0,
            lang: Lang::Ru,
            show_fps: false,
            shake: 1.0,
            touch_scale: 1.0,
            bloom: true,
            auto_quality: true,
            style: ModelStyle::Roblox,
            font: UiFont::Game,
            vsync: false,
            bodycam: true,
            volume: 0.8,
            stick_size: 1.0,
            stick_slide: true,
            look_speed: 1.0,
            bindings: Bindings::default(),
            layout: TouchLayout::default(),
        }
    }
}

impl Settings {
    pub fn clamp(&mut self) {
        let f = |v: f32, d: f32| if v.is_finite() { v } else { d };
        self.fov = f(self.fov, 120.0).clamp(FOV_MIN, FOV_MAX);
        self.sens = f(self.sens, 1.0).clamp(0.2, 3.0);
        self.hour = f(self.hour, 14.0).rem_euclid(24.0);
        self.day_minutes = f(self.day_minutes, 6.0).clamp(0.5, 60.0);
        self.shake = f(self.shake, 1.0).clamp(0.0, 1.5);
        self.touch_scale = f(self.touch_scale, 1.0).clamp(0.6, 1.6);
        self.volume = f(self.volume, 0.8).clamp(0.0, 1.0);
        self.stick_size = f(self.stick_size, 1.0).clamp(0.6, 1.8);
        self.look_speed = f(self.look_speed, 1.0).clamp(0.3, 3.0);
    }

    pub fn to_text(&self) -> String {
        let extra = format!("style={}\nfont={}\nvsync={}\nbodycam={}\nvolume={}\nstick_size={}\nstick_slide={}\nlook_speed={}\n{}{}", if self.style == ModelStyle::Roblox { "roblox" } else { "real" }, if self.font == UiFont::Bages { "bages" } else { "game" }, self.vsync as u8, self.bodycam as u8, self.volume, self.stick_size, self.stick_slide as u8, self.look_speed, self.bindings.lines(), self.layout.lines());
        format!(
            "fov={}\nsens={}\nquality={}\nhour={}\nauto_cycle={}\nday_minutes={}\nlang={}\nshow_fps={}\nshake={}\ntouch_scale={}\nbloom={}\nauto_quality={}\n{}",
            self.fov,
            self.sens,
            self.quality.id(),
            self.hour,
            self.auto_cycle as u8,
            self.day_minutes,
            if self.lang == Lang::Ru { "ru" } else { "en" },
            self.show_fps as u8,
            self.shake,
            self.touch_scale,
            self.bloom as u8,
            self.auto_quality as u8,
            extra,
        )
    }

    pub fn from_text(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let num = v.parse::<f32>().ok();
            let flag = v == "1" || v == "true";
            match k {
                "fov" => s.fov = num.unwrap_or(s.fov),
                "sens" => s.sens = num.unwrap_or(s.sens),
                "quality" => s.quality = Quality::from_id(num.unwrap_or(1.0) as u8),
                "hour" => s.hour = num.unwrap_or(s.hour),
                "auto_cycle" => s.auto_cycle = flag,
                "day_minutes" => s.day_minutes = num.unwrap_or(s.day_minutes),
                "lang" => s.lang = if v == "en" { Lang::En } else { Lang::Ru },
                "show_fps" => s.show_fps = flag,
                "shake" => s.shake = num.unwrap_or(s.shake),
                "touch_scale" => s.touch_scale = num.unwrap_or(s.touch_scale),
                "bloom" => s.bloom = flag,
                "auto_quality" => s.auto_quality = flag,
                "font" => s.font = if v == "bages" { UiFont::Bages } else { UiFont::Game },
                "vsync" => s.vsync = flag,
                "bodycam" => s.bodycam = flag,
                "volume" => s.volume = num.unwrap_or(s.volume),
                "stick_size" => s.stick_size = num.unwrap_or(s.stick_size),
                "stick_slide" => s.stick_slide = flag,
                "look_speed" => s.look_speed = num.unwrap_or(s.look_speed),
                "style" => s.style = if v == "real" { ModelStyle::Realistic } else { ModelStyle::Roblox },
                k if k.starts_with("bind.") => s.bindings.parse_line(k, v),
                k if k.starts_with("tl.") => s.layout.parse_line(k, v),
                _ => {}
            }
        }
        s.clamp();
        s
    }
}

fn data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        return bevy::android::ANDROID_APP.get().and_then(|a| a.internal_data_path());
    }
    #[cfg(not(target_os = "android"))]
    {
        if let Ok(h) = std::env::var("HOME") {
            return Some(PathBuf::from(h).join(".umg_rs"));
        }
        Some(PathBuf::from("."))
    }
}

pub fn load() -> Settings {
    let Some(dir) = data_dir() else { return Settings::default() };
    match std::fs::read_to_string(dir.join("settings.cfg")) {
        Ok(t) => Settings::from_text(&t),
        Err(_) => Settings::default(),
    }
}

pub fn save(s: &Settings) {
    let Some(dir) = data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("settings.cfg"), s.to_text());
}

pub fn load_best() -> u32 {
    let Some(dir) = data_dir() else { return 0 };
    std::fs::read_to_string(dir.join("best.txt")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}
pub fn save_best(v: u32) {
    let Some(dir) = data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("best.txt"), v.to_string());
}

/// Save settings a moment after the last change (avoids disk spam while dragging).
pub fn autosave(s: Res<Settings>, time: Res<Time<Real>>, mut dirty_at: Local<Option<f32>>) {
    if s.is_changed() && !s.is_added() {
        *dirty_at = Some(time.elapsed_secs() + 1.0);
    }
    if let Some(t) = *dirty_at {
        if time.elapsed_secs() >= t {
            save(&s);
            *dirty_at = None;
        }
    }
}

/// Append a crash report next to the settings file (best effort, never panics).
pub fn write_crash_log(msg: &str) {
    if let Some(dir) = data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("crash.log"), msg);
    }
}

pub fn read_file(name: &str) -> Option<String> {
    std::fs::read_to_string(data_dir()?.join(name)).ok()
}
pub fn write_file(name: &str, text: &str) {
    if let Some(dir) = data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(name), text);
    }
}
