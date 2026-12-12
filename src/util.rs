//! Small helpers: lock-free RNG, smoothing, NaN guards, tiny i18n.
use crate::settings::Lang;
use bevy::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

static SEED: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

pub fn next_u32() -> u32 {
    let mut x = SEED.load(Ordering::Relaxed);
    loop {
        let mut y = x;
        y ^= y << 13;
        y ^= y >> 7;
        y ^= y << 17;
        match SEED.compare_exchange_weak(x, y, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return (y >> 32) as u32,
            Err(c) => x = c,
        }
    }
}
pub fn reseed(s: u64) {
    SEED.store(s | 1, Ordering::Relaxed);
}
/// Uniform in [0,1)
pub fn rf() -> f32 {
    (next_u32() >> 8) as f32 / 16_777_216.0
}
pub fn rr(a: f32, b: f32) -> f32 {
    a + (b - a) * rf()
}
pub fn chance(p: f32) -> bool {
    rf() < p
}
pub fn rdir() -> Vec3 {
    for _ in 0..8 {
        let v = Vec3::new(rr(-1.0, 1.0), rr(-1.0, 1.0), rr(-1.0, 1.0));
        let l = v.length_squared();
        if l > 0.01 && l <= 1.0 {
            return v / l.sqrt();
        }
    }
    Vec3::Y
}
pub fn pick<T: Copy>(s: &[T]) -> T {
    s[(next_u32() as usize) % s.len()]
}

/// Frame-rate independent exponential smoothing.
pub fn damp(a: f32, b: f32, rate: f32, dt: f32) -> f32 {
    a + (b - a) * (1.0 - (-rate * dt).exp())
}
pub fn damp3(a: Vec3, b: Vec3, rate: f32, dt: f32) -> Vec3 {
    a + (b - a) * (1.0 - (-rate * dt).exp())
}
pub fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn approach(v: f32, target: f32, step: f32) -> f32 {
    if v < target { (v + step).min(target) } else { (v - step).max(target) }
}
/// Replace NaN/inf with zero so one bad frame can never poison the simulation.
pub fn sane(v: Vec3) -> Vec3 {
    if v.is_finite() { v } else { Vec3::ZERO }
}
pub fn norm_or(v: Vec3, fallback: Vec3) -> Vec3 {
    let l = v.length();
    if l > 1e-5 && l.is_finite() { v / l } else { fallback }
}
pub fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}
pub fn lerp_color(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// Tiny i18n: pick the string for the current language.
pub fn t(lang: Lang, en: &'static str, ru: &'static str) -> &'static str {
    match lang {
        Lang::En => en,
        Lang::Ru => ru,
    }
}
