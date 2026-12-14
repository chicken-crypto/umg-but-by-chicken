//! In-game HUD: health, speed, dash charges, wave, score, style rank, crosshair,
//! hit-markers, kill feed, announcer and damage vignette.
use crate::core::*;
use crate::enemy::{Enemy, Horde, HitMark, Kind};
use crate::gfx::Gfx;
use crate::input::GameState_;
use crate::player::Player;
use crate::settings::Settings;
use crate::util::*;
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct HudState {
    announce: Option<(String, Color, f32)>,
    feed: Vec<(String, Color, f32)>,
    hurt: f32,
    last_hp: f32,
}

#[derive(Component)] pub struct HudRoot;
#[derive(Component)] pub struct HpFill;
#[derive(Component)] pub struct HpText;
#[derive(Component)] pub struct SpeedText;
#[derive(Component)] pub struct DashPip(pub usize);
#[derive(Component)] pub struct WaveText;
#[derive(Component)] pub struct LeftText;
#[derive(Component)] pub struct BossBar;
#[derive(Component)] pub struct BossFill;
#[derive(Component)] pub struct ScoreText;
#[derive(Component)] pub struct ComboText;
#[derive(Component)] pub struct RankText;
#[derive(Component)] pub struct Cross(pub usize);
#[derive(Component)] pub struct HitX;
#[derive(Component)] pub struct Announce;
#[derive(Component)] pub struct FeedLine(pub usize);
#[derive(Component)] pub struct Vignette;
#[derive(Component)] pub struct FpsText;
#[derive(Component)] pub struct PerkText;
#[derive(Component, Clone, Copy, PartialEq)]
pub enum HudId { Hp, Speed, Wave, Left, Score, Fps, Perk, Combo, Rank, Announce, Feed(usize), HitX, Ammo, Rec, Bhop }

fn txt(_g: &Gfx, size: f32, color: Color, s: &str) -> impl Bundle {
    crate::gfx::RichLabel::new(s, size, color).bundle()
}

pub fn setup_hud(mut c: Commands, g: Res<Gfx>) {
    c.insert_resource(HudState::default());
    c.spawn((
        HudRoot,
        Node { position_type: PositionType::Absolute, width: percent(100.0), height: percent(100.0), ..default() },
        GlobalZIndex(2),
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        // damage vignette
        p.spawn((Vignette, Node { position_type: PositionType::Absolute, width: percent(100.0), height: percent(100.0), border: UiRect::all(px(34)), ..default() }, BorderColor::all(Color::srgba(0.9, 0.05, 0.05, 0.0)), Pickable::IGNORE));
        // top-left: hp
        p.spawn((Node { position_type: PositionType::Absolute, left: px(22), top: px(18), flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }, Pickable::IGNORE))
            .with_children(|p| {
                p.spawn((Node { width: px(300), height: px(24), border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(6)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.5)), Pickable::IGNORE))
                    .with_children(|p| {
                        p.spawn((HpFill, Node { width: percent(100.0), height: percent(100.0), ..default() }, BackgroundColor(Color::srgb(0.85, 0.2, 0.2)), Pickable::IGNORE));
                    });
                p.spawn((HpText, HudId::Hp, txt(&g, 18.0, Color::WHITE, "100")));
                p.spawn((SpeedText, HudId::Speed, txt(&g, 22.0, Color::srgb(0.7, 0.9, 1.0), "0 m/s")));
                p.spawn((Node { column_gap: px(6), ..default() }, Pickable::IGNORE)).with_children(|p| {
                    for i in 0..2 {
                        p.spawn((DashPip(i), Node { width: px(46), height: px(8), border_radius: BorderRadius::all(px(4)), ..default() }, BackgroundColor(Color::srgb(0.4, 0.8, 1.0)), Pickable::IGNORE));
                    }
                });
                p.spawn((PerkText, HudId::Perk, txt(&g, 15.0, Color::srgb(1.0, 0.9, 0.5), "")));
                for i in 0..5 {
                    p.spawn((FeedLine(i), HudId::Feed(i), txt(&g, 17.0, Color::srgba(1.0, 1.0, 1.0, 0.0), "")));
                }
            });
        // top-centre
        p.spawn((Node { position_type: PositionType::Absolute, top: px(12), width: percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }, Pickable::IGNORE))
            .with_children(|p| {
                p.spawn((WaveText, HudId::Wave, txt(&g, 26.0, Color::WHITE, "")));
                p.spawn((LeftText, HudId::Left, txt(&g, 17.0, Color::srgb(0.8, 0.8, 0.85), "")));
                p.spawn((BossBar, Node { width: px(420), height: px(14), margin: UiRect::top(px(6)), border_radius: BorderRadius::all(px(7)), overflow: Overflow::clip(), display: Display::None, ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)), Pickable::IGNORE))
                    .with_children(|p| {
                        p.spawn((BossFill, Node { width: percent(100.0), height: percent(100.0), ..default() }, BackgroundColor(Color::srgb(0.9, 0.15, 0.15)), Pickable::IGNORE));
                    });
                p.spawn((FpsText, HudId::Fps, txt(&g, 14.0, Color::srgba(1.0, 1.0, 1.0, 0.6), "")));
            });
        // top-right
        p.spawn((Node { position_type: PositionType::Absolute, right: px(110), top: px(14), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, ..default() }, Pickable::IGNORE))
            .with_children(|p| {
                p.spawn((ScoreText, HudId::Score, txt(&g, 28.0, Color::WHITE, "0")));
                p.spawn((ComboText, HudId::Combo, txt(&g, 20.0, Color::srgb(1.0, 0.6, 0.2), "")));
                p.spawn((RankText, HudId::Rank, txt(&g, 34.0, Color::srgb(1.0, 0.8, 0.2), "")));
            });
        // crosshair
        p.spawn((Node { position_type: PositionType::Absolute, width: percent(100.0), height: percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, Pickable::IGNORE))
            .with_children(|p| {
                p.spawn((Node { width: px(0), height: px(0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, Pickable::IGNORE)).with_children(|p| {
                    p.spawn((Cross(4), Node { position_type: PositionType::Absolute, width: px(4), height: px(4), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.9)), Pickable::IGNORE));
                    for (i, (dx, dy, w, h)) in [(-14.0, -1.0, 9.0, 2.0), (5.0, -1.0, 9.0, 2.0), (-1.0, -14.0, 2.0, 9.0), (-1.0, 5.0, 2.0, 9.0)].into_iter().enumerate() {
                        p.spawn((Cross(i), Node { position_type: PositionType::Absolute, left: px(dx), top: px(dy), width: px(w), height: px(h), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.85)), Pickable::IGNORE));
                    }
                    p.spawn((HitX, HudId::HitX, Node { position_type: PositionType::Absolute, left: px(-14), top: px(-22), ..default() }, crate::gfx::RichLabel::new("X", 28.0, Color::srgba(1.0, 1.0, 1.0, 0.0)).bundle()));
                });
            });
        // bottom centre: ammo + bodycam REC line
        p.spawn((Node { position_type: PositionType::Absolute, bottom: px(10), width: percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(0), ..default() }, Pickable::IGNORE))
            .with_children(|p| {
                p.spawn((HudId::Ammo, txt(&g, 36.0, Color::WHITE, "")));
                p.spawn((HudId::Rec, txt(&g, 15.0, Color::srgba(1.0, 1.0, 1.0, 0.8), "")));
            });
        // bunnyhop counter
        p.spawn((Node { position_type: PositionType::Absolute, top: percent(63.0), width: percent(100.0), justify_content: JustifyContent::Center, ..default() }, Pickable::IGNORE))
            .with_children(|p| {
                p.spawn((HudId::Bhop, txt(&g, 44.0, Color::srgba(1.0, 0.9, 0.3, 0.0), "")));
            });
        // announcer
        p.spawn((Node { position_type: PositionType::Absolute, top: percent(24.0), width: percent(100.0), justify_content: JustifyContent::Center, ..default() }, Pickable::IGNORE))
            .with_children(|p| {
                p.spawn((Announce, HudId::Announce, txt(&g, 54.0, Color::srgba(1.0, 1.0, 1.0, 0.0), "")));
            });
    });
}

#[allow(clippy::too_many_arguments)]
pub fn hud_update(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    stats: Res<Stats>,
    horde: Res<Horde>,
    hit: Res<HitMark>,
    perks: Res<crate::perks::Perks>,
    weapon: Res<crate::combat::Weapon>,
    state: Res<GameState_>,
    mut hs: ResMut<HudState>,
    mut say: MessageReader<Say>,
    pq: Query<&Player>,
    eq: Query<&Enemy>,
    mut root: Query<&mut Visibility, With<HudRoot>>,
    mut sets: ParamSet<(
        Query<&mut Node, With<HpFill>>,
        Query<&mut Node, With<BossBar>>,
        Query<&mut Node, (With<BossFill>, Without<BossBar>)>,
        Query<(&DashPip, &mut BackgroundColor)>,
    )>,
    mut tq: Query<(&HudId, &mut crate::gfx::RichLabel)>,
    mut vig: Query<&mut BorderColor, With<Vignette>>,
) {
    let dt = time.delta_secs().clamp(0.0, 0.1);
    let show = matches!(state.0, GameState::Playing | GameState::Paused | GameState::Shop | GameState::Dead);
    for mut v in &mut root {
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
    }
    for m in say.read() {
        if m.big {
            hs.announce = Some((m.text.clone(), m.color, 1.8));
        } else {
            hs.feed.push((m.text.clone(), m.color, 2.6));
            if hs.feed.len() > 5 {
                hs.feed.remove(0);
            }
        }
    }
    let Ok(p) = pq.single() else { return };
    if hs.last_hp > p.hp + 0.5 {
        hs.hurt = 1.0;
    }
    hs.last_hp = p.hp;
    hs.hurt = (hs.hurt - dt * 2.2).max(0.0);

    let hp_pct = (p.hp / p.max_hp * 100.0).clamp(0.0, 100.0);
    for mut n in &mut sets.p0() {
        n.width = percent(hp_pct);
    }
    let alive = eq.iter().count() + horde.queue.len();
    let boss = eq.iter().find(|e| e.kind == Kind::Boss);
    let mut perk_s = String::new();
    if perks.slowmo > 0 { perk_s += &format!("[X] {} x{}  ", t_(&settings, "bullet time", "замедление"), perks.slowmo); }
    if perks.nukes > 0 { perk_s += &format!("[X] {} x{}  ", t_(&settings, "nuke", "бомба"), perks.nukes); }
    if perks.boom_shots > 0 { perk_s += &format!("{} {}", t_(&settings, "boom", "взрыв"), perks.boom_shots); }
    for (pip, mut bg) in &mut sets.p3() {
        let fill = (p.dash_charges - pip.0 as f32).clamp(0.0, 1.0);
        *bg = BackgroundColor(Color::srgba(0.4, 0.8, 1.0, 0.18 + 0.82 * fill));
    }
    for mut n in &mut sets.p1() {
        n.display = if boss.is_some() { Display::Flex } else { Display::None };
    }
    if let Some(b) = boss {
        for mut n in &mut sets.p2() {
            n.width = percent((b.hp / b.max_hp * 100.0).clamp(0.0, 100.0));
        }
    }
    // announcer / feed timers
    if let Some(a) = hs.announce.as_mut() {
        a.2 -= dt;
    }
    if hs.announce.as_ref().is_some_and(|a| a.2 <= 0.0) {
        hs.announce = None;
    }
    for (_, _, l) in hs.feed.iter_mut() {
        *l -= dt;
    }
    hs.feed.retain(|f| f.2 > 0.0);

    for (id, mut rl) in &mut tq {
        match *id {
            HudId::Hp => rl.set(format!("{} {:.0}{}", t_(&settings, "HP", "ЗДОР."), p.hp.ceil(), if perks.shield > 0 { format!("  [{}]", perks.shield) } else { String::new() })),
            HudId::Speed => rl.set(format!("{:.0} {}", p.flat_speed, t_(&settings, "m/s", "м/с"))),
            HudId::Wave => rl.set(if horde.wave > 0 { format!("{} {}", t_(&settings, "WAVE", "ВОЛНА"), horde.wave) } else { String::new() }),
            HudId::Left => rl.set(if horde.active { format!("{}: {}", t_(&settings, "enemies", "врагов"), alive) } else { String::new() }),
            HudId::Score => rl.set(format!("{}", stats.score)),
            HudId::Fps => rl.set(if settings.show_fps { format!("{:.0} fps", 1.0 / dt.max(0.0001)) } else { String::new() }),
            HudId::Perk => rl.set(perk_s.clone()),
            HudId::Combo => {
                if stats.combo >= 2 {
                    rl.set(format!("x{}  {:.1}s", stats.combo, stats.combo_t));
                    rl.color = Color::srgba(1.0, 0.6, 0.2, 1.0);
                } else {
                    rl.set(String::new());
                }
            }
            HudId::Rank => {
                rl.set(RANKS[stats.rank].to_string());
                let k = stats.rank as f32 / 6.0;
                rl.color = Color::srgb(1.0, 0.85 - 0.5 * k, 0.2 + 0.1 * k);
            }
            HudId::Announce => {
                if let Some((s, c, life)) = hs.announce.as_ref() {
                    rl.set(s.clone());
                    rl.color = c.with_alpha((*life / 0.5).clamp(0.0, 1.0));
                } else {
                    rl.color = rl.color.with_alpha(0.0);
                }
            }
            HudId::Feed(i) => {
                if let Some((s, c, l)) = hs.feed.get(i) {
                    rl.set(s.clone());
                    rl.color = c.with_alpha((*l / 0.6).clamp(0.0, 1.0));
                } else {
                    rl.color = rl.color.with_alpha(0.0);
                }
            }
            HudId::Ammo => {
                if weapon.reload > 0.0 {
                    rl.set(t_(&settings, "RELOADING", "ПЕРЕЗАРЯДКА").to_string());
                    rl.color = Color::srgb(1.0, 0.8, 0.3);
                } else {
                    rl.set(format!("{} / ∞", weapon.mag));
                    rl.color = if weapon.mag <= 6 { Color::srgb(1.0, 0.35, 0.3) } else { Color::WHITE };
                }
            }
            HudId::Rec => {
                rl.set(format!("● REC   {}   UMG BODYCAM 01", crate::util::timestamp()));
                let blink = if (time.elapsed_secs() * 1.6) as i32 % 2 == 0 { 0.95 } else { 0.45 };
                rl.color = Color::srgba(1.0, 0.35, 0.3, blink);
            }
            HudId::Bhop => {
                if p.bhop_chain >= 1 && p.bhop_show > 0.0 {
                    rl.set(format!("bunnyhop x{}", p.bhop_chain));
                    rl.color = Color::srgba(1.0, 0.9, 0.3, (p.bhop_show / 0.5).clamp(0.0, 1.0));
                } else {
                    rl.color = rl.color.with_alpha(0.0);
                }
            }
            HudId::HitX => {
                let a = (hit.t / 0.18).clamp(0.0, 1.0);
                rl.color = if hit.kill { Color::srgba(1.0, 0.2, 0.2, a) } else if hit.head { Color::srgba(1.0, 0.85, 0.2, a) } else { Color::srgba(1.0, 1.0, 1.0, a) };
            }
        }
    }
    let low = if p.hp < 30.0 { (time.elapsed_secs() * 6.0).sin().abs() * 0.35 } else { 0.0 };
    for mut b in &mut vig {
        *b = BorderColor::all(Color::srgba(0.9, 0.05, 0.05, (hs.hurt * 0.3 + low * 0.5).min(0.35)));
    }
}

fn t_(s: &Settings, en: &'static str, ru: &'static str) -> &'static str {
    t(s.lang, en, ru)
}
