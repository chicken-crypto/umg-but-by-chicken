//! Title / pause / settings / perk shop / death screens. Buttons are plain UI
//! nodes with picking observers (works for mouse and touch).
use crate::core::*;
use crate::enemy::{Enemy, Horde, Projectile};
use crate::controls::{Action, Binding, Bindings, TouchLayout, ACTIONS};
use crate::fx::{Gib, Particle};
use crate::gfx::Gfx;
use crate::input::{GameState_, LayoutEdit, PlayerInput};
use crate::perks::{self, PerkId, Perks};
use crate::player::{Player, HP_MAX};
use crate::settings::{self, Lang, Settings, FOV_MAX, FOV_MIN};
use crate::sky::TimeOfDay;
use crate::util::*;
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    None,
    Title,
    Pause,
    Settings,
    Controls,
    Layout,
    Shop,
    Dead,
}

#[derive(Resource)]
pub struct Menu {
    pub view: View,
    pub back: View,
    pub dirty: bool,
    pub offers: Vec<PerkId>,
    pub capture: Option<Action>,
    pub armed: u8,
}
impl Default for Menu {
    fn default() -> Self {
        Self { view: View::Title, back: View::Title, dirty: true, offers: Vec::new(), capture: None, armed: 0 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Play,
    Resume,
    Settings,
    Back,
    ToTitle,
    Quit,
    NextWave,
    Buy(usize),
    Fov(f32),
    Sens(f32),
    Hour(f32),
    SetHour(f32),
    DayLen(f32),
    Shake(f32),
    TouchScale(f32),
    AutoCycle,
    Bloom,
    Fps,
    AutoQuality,
    Quality,
    Language,
    Style,
    OpenControls,
    OpenLayout,
    Capture(Action),
    ResetBindings,
    LayoutSize(f32),
    LayoutReset,
}

#[derive(Message, Clone, Copy)]
pub struct MenuAct(pub Act);

#[derive(Component)]
pub struct MenuRoot;
#[derive(Component)]
pub struct MenuBtn(pub Act);

const ACCENT: Color = Color::srgb(0.95, 0.55, 0.15);

fn on_click(trigger: On<PointerClick>, q: Query<&MenuBtn>, mut w: MessageWriter<MenuAct>) {
    if let Ok(b) = q.get(trigger.event_target()) {
        w.write(MenuAct(b.0));
    }
}

fn label(_g: &Gfx, size: f32, color: Color, s: impl Into<String>) -> impl Bundle {
    crate::gfx::RichLabel::new(s, size, color).bundle()
}

fn button(p: &mut ChildSpawnerCommands, g: &Gfx, text: String, act: Act, w: f32, h: f32, bg: Color) {
    p.spawn((
        MenuBtn(act),
        Node { width: px(w), height: px(h), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(10)), ..default() },
        BackgroundColor(bg),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.35)),
    ))
    .observe(on_click)
    .with_child(label(g, 22.0, Color::WHITE, text));
}

fn spin_row(p: &mut ChildSpawnerCommands, g: &Gfx, name: &str, value: String, minus: Act, plus: Act) {
    p.spawn((Node { width: px(430), height: px(46), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE))
        .with_children(|p| {
            p.spawn((Node { width: px(170), ..default() }, Pickable::IGNORE)).with_child(label(g, 19.0, Color::srgb(0.85, 0.88, 0.95), name));
            button(p, g, "−".into(), minus, 46.0, 40.0, Color::srgba(1.0, 1.0, 1.0, 0.14));
            p.spawn((Node { width: px(110), justify_content: JustifyContent::Center, ..default() }, Pickable::IGNORE)).with_child(label(g, 20.0, ACCENT, value));
            button(p, g, "+".into(), plus, 46.0, 40.0, Color::srgba(1.0, 1.0, 1.0, 0.14));
        });
}

fn toggle_row(p: &mut ChildSpawnerCommands, g: &Gfx, name: &str, value: String, act: Act) {
    p.spawn((Node { width: px(430), height: px(46), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE))
        .with_children(|p| {
            p.spawn((Node { width: px(220), ..default() }, Pickable::IGNORE)).with_child(label(g, 19.0, Color::srgb(0.85, 0.88, 0.95), name));
            button(p, g, value, act, 190.0, 40.0, Color::srgba(1.0, 1.0, 1.0, 0.14));
        });
}

fn hour_name(h: f32, l: Lang) -> String {
    let hh = h.floor() as i32;
    let mm = ((h - h.floor()) * 60.0) as i32;
    let _ = l;
    format!("{:02}:{:02}", hh, mm)
}

pub fn menu_rebuild(
    mut c: Commands,
    g: Res<Gfx>,
    mut menu: ResMut<Menu>,
    settings: Res<Settings>,
    stats: Res<Stats>,
    perks: Res<Perks>,
    horde: Res<Horde>,
    old: Query<Entity, With<MenuRoot>>,
) {
    if !menu.dirty {
        return;
    }
    menu.dirty = false;
    for e in &old {
        c.entity(e).despawn();
    }
    if menu.view == View::None {
        return;
    }
    let l = settings.lang;
    let shade = match menu.view {
        View::Title => 0.15,
        View::Layout => 0.0,
        _ => 0.55,
    };
    let top_aligned = menu.view == View::Layout;
    let capturing = menu.capture;
    let view = menu.view;
    let offers = menu.offers.clone();
    c.spawn((
        MenuRoot,
        Node { position_type: PositionType::Absolute, width: percent(100.0), height: percent(100.0), justify_content: JustifyContent::Center, align_items: if top_aligned { AlignItems::FlexStart } else { AlignItems::Center }, padding: UiRect::top(px(if top_aligned { 10 } else { 0 })), ..default() },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, shade)),
        GlobalZIndex(20),
        Pickable::IGNORE,
    ))
    .with_children(|root| {
        root.spawn((
            Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(10), padding: UiRect::all(px(24)), border_radius: BorderRadius::all(px(18)), ..default() },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.82)),
        ))
        .with_children(|p| match view {
            View::Title => {
                p.spawn(label(&g, 46.0, Color::WHITE, "untitled momentum game"));
                p.spawn(label(&g, 18.0, ACCENT, "RS  —  Rust / Bevy"));
                p.spawn(Node { height: px(14), ..default() });
                button(p, &g, t(l, "PLAY", "ИГРАТЬ").into(), Act::Play, 320.0, 58.0, ACCENT.with_alpha(0.85));
                button(p, &g, t(l, "SETTINGS", "НАСТРОЙКИ").into(), Act::Settings, 320.0, 52.0, Color::srgba(1.0, 1.0, 1.0, 0.16));
                if cfg!(not(target_os = "android")) {
                    button(p, &g, t(l, "QUIT", "ВЫХОД").into(), Act::Quit, 320.0, 52.0, Color::srgba(1.0, 1.0, 1.0, 0.1));
                }
                p.spawn(label(&g, 16.0, Color::srgb(0.7, 0.75, 0.85), format!("{}: {}", t(l, "best score", "рекорд"), stats.best)));
                p.spawn(label(&g, 14.0, Color::srgba(1.0, 1.0, 1.0, 0.45), t(l, "WASD move · Space jump · Ctrl slide · Shift dash · Q/E hooks · LMB fire · RMB blast · F kick", "WASD ходьба · Пробел прыжок · Ctrl слайд · Shift рывок · Q/E крюки · ЛКМ огонь · ПКМ залп · F удар")));
            }
            View::Pause => {
                p.spawn(label(&g, 38.0, Color::WHITE, t(l, "PAUSED", "ПАУЗА")));
                button(p, &g, t(l, "RESUME", "ПРОДОЛЖИТЬ").into(), Act::Resume, 320.0, 56.0, ACCENT.with_alpha(0.85));
                button(p, &g, t(l, "SETTINGS", "НАСТРОЙКИ").into(), Act::Settings, 320.0, 52.0, Color::srgba(1.0, 1.0, 1.0, 0.16));
                button(p, &g, t(l, "QUIT TO TITLE", "В ГЛАВНОЕ МЕНЮ").into(), Act::ToTitle, 320.0, 52.0, Color::srgba(1.0, 1.0, 1.0, 0.1));
            }
            View::Settings => {
                p.spawn(label(&g, 30.0, Color::WHITE, t(l, "SETTINGS", "НАСТРОЙКИ")));
                p.spawn((Node { column_gap: px(30), ..default() }, Pickable::IGNORE)).with_children(|cols| {
                    cols.spawn((Node { flex_direction: FlexDirection::Column, ..default() }, Pickable::IGNORE)).with_children(|p| {
                        spin_row(p, &g, t(l, "Field of view", "Угол обзора (FOV)"), format!("{:.0}°", settings.fov), Act::Fov(-5.0), Act::Fov(5.0));
                        spin_row(p, &g, t(l, "Sensitivity", "Чувствительность"), format!("{:.1}", settings.sens), Act::Sens(-0.1), Act::Sens(0.1));
                        spin_row(p, &g, t(l, "Time of day", "Время суток"), hour_name(settings.hour, l), Act::Hour(-0.5), Act::Hour(0.5));
                        toggle_row(p, &g, t(l, "Day / night cycle", "Смена дня и ночи"), if settings.auto_cycle { t(l, "ON", "ВКЛ").into() } else { t(l, "OFF", "ВЫКЛ").into() }, Act::AutoCycle);
                        spin_row(p, &g, t(l, "Day length", "Длина суток"), format!("{:.1} {}", settings.day_minutes, t(l, "min", "мин")), Act::DayLen(-0.5), Act::DayLen(0.5));
                        p.spawn((Node { column_gap: px(8), height: px(52), align_items: AlignItems::Center, ..default() }, Pickable::IGNORE)).with_children(|p| {
                            button(p, &g, t(l, "Controls", "Управление").into(), Act::OpenControls, 210.0, 42.0, Color::srgba(0.4, 0.7, 1.0, 0.3));
                            button(p, &g, t(l, "Touch layout", "Кнопки").into(), Act::OpenLayout, 210.0, 42.0, Color::srgba(0.4, 0.7, 1.0, 0.3));
                        });
                        p.spawn((Node { column_gap: px(6), height: px(48), align_items: AlignItems::Center, ..default() }, Pickable::IGNORE)).with_children(|p| {
                            button(p, &g, t(l, "Dawn", "Рассвет").into(), Act::SetHour(6.0), 100.0, 38.0, Color::srgba(1.0, 0.6, 0.3, 0.3));
                            button(p, &g, t(l, "Noon", "День").into(), Act::SetHour(13.0), 100.0, 38.0, Color::srgba(0.4, 0.7, 1.0, 0.3));
                            button(p, &g, t(l, "Dusk", "Закат").into(), Act::SetHour(18.2), 100.0, 38.0, Color::srgba(1.0, 0.4, 0.2, 0.3));
                            button(p, &g, t(l, "Night", "Ночь").into(), Act::SetHour(0.0), 100.0, 38.0, Color::srgba(0.2, 0.25, 0.6, 0.4));
                        });
                    });
                    cols.spawn((Node { flex_direction: FlexDirection::Column, ..default() }, Pickable::IGNORE)).with_children(|p| {
                        toggle_row(p, &g, t(l, "Graphics", "Графика"), settings.quality.name(l).into(), Act::Quality);
                        toggle_row(p, &g, t(l, "Auto quality", "Авто-качество"), if settings.auto_quality { t(l, "ON", "ВКЛ").into() } else { t(l, "OFF", "ВЫКЛ").into() }, Act::AutoQuality);
                        toggle_row(p, &g, t(l, "Bloom glow", "Свечение"), if settings.bloom { t(l, "ON", "ВКЛ").into() } else { t(l, "OFF", "ВЫКЛ").into() }, Act::Bloom);
                        spin_row(p, &g, t(l, "Screen shake", "Тряска экрана"), format!("{:.0}%", settings.shake * 100.0), Act::Shake(-0.25), Act::Shake(0.25));
                        spin_row(p, &g, t(l, "Touch UI size", "Размер кнопок"), format!("{:.0}%", settings.touch_scale * 100.0), Act::TouchScale(-0.1), Act::TouchScale(0.1));
                        toggle_row(p, &g, t(l, "Show FPS", "Показать FPS"), if settings.show_fps { t(l, "ON", "ВКЛ").into() } else { t(l, "OFF", "ВЫКЛ").into() }, Act::Fps);
                        toggle_row(p, &g, t(l, "Character style", "Стиль моделей"), settings.style.name(l).into(), Act::Style);
                        toggle_row(p, &g, t(l, "Language", "Язык"), if l == Lang::Ru { "Русский".into() } else { "English".into() }, Act::Language);
                    });
                });
                button(p, &g, t(l, "BACK", "НАЗАД").into(), Act::Back, 260.0, 50.0, ACCENT.with_alpha(0.85));
            }
            View::Controls => {
                p.spawn(label(&g, 30.0, Color::WHITE, t(l, "CONTROLS", "УПРАВЛЕНИЕ")));
                p.spawn(label(&g, 15.0, Color::srgba(1.0, 1.0, 1.0, 0.6), t(l, "Click an action, then press a key or mouse button (Esc cancels)", "Нажмите на действие, затем клавишу или кнопку мыши (Esc — отмена)")));
                p.spawn((Node { column_gap: px(36), ..default() }, Pickable::IGNORE)).with_children(|cols| {
                    for chunk in ACTIONS.chunks(7) {
                        cols.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }, Pickable::IGNORE)).with_children(|col| {
                            for a in chunk {
                                col.spawn((Node { width: px(380), height: px(46), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE)).with_children(|row| {
                                    row.spawn(label(&g, 19.0, Color::srgb(0.85, 0.88, 0.95), a.name(l)));
                                    let txt = if capturing == Some(*a) { "...".to_string() } else { settings.bindings.get(*a).label() };
                                    let bg = if capturing == Some(*a) { ACCENT.with_alpha(0.8) } else { Color::srgba(1.0, 1.0, 1.0, 0.14) };
                                    button(row, &g, txt, Act::Capture(*a), 150.0, 40.0, bg);
                                });
                            }
                        });
                    }
                });
                p.spawn((Node { column_gap: px(14), ..default() }, Pickable::IGNORE)).with_children(|row| {
                    button(row, &g, t(l, "RESET", "СБРОС").into(), Act::ResetBindings, 200.0, 48.0, Color::srgba(1.0, 1.0, 1.0, 0.14));
                    button(row, &g, t(l, "BACK", "НАЗАД").into(), Act::Back, 200.0, 48.0, ACCENT.with_alpha(0.85));
                });
            }
            View::Layout => {
                p.spawn(label(&g, 18.0, Color::WHITE, t(l, "Drag a button to move it · tap to select · use − / + to resize", "Перетаскивайте кнопки · нажмите, чтобы выбрать · − / + меняют размер")));
                p.spawn((Node { column_gap: px(10), ..default() }, Pickable::IGNORE)).with_children(|row| {
                    button(row, &g, "−".into(), Act::LayoutSize(-0.1), 56.0, 40.0, Color::srgba(1.0, 1.0, 1.0, 0.2));
                    button(row, &g, "+".into(), Act::LayoutSize(0.1), 56.0, 40.0, Color::srgba(1.0, 1.0, 1.0, 0.2));
                    button(row, &g, t(l, "RESET", "СБРОС").into(), Act::LayoutReset, 130.0, 40.0, Color::srgba(1.0, 1.0, 1.0, 0.2));
                    button(row, &g, t(l, "DONE", "ГОТОВО").into(), Act::Back, 130.0, 40.0, ACCENT.with_alpha(0.9));
                });
            }
            View::Shop => {
                p.spawn(label(&g, 34.0, Color::WHITE, format!("{} {} {}", t(l, "WAVE", "ВОЛНА"), horde.wave, t(l, "CLEARED", "ПРОЙДЕНА"))));
                p.spawn(label(&g, 22.0, Color::srgb(1.0, 0.9, 0.4), format!("{}: {}", t(l, "tokens", "жетоны"), stats.tokens)));
                p.spawn((Node { column_gap: px(14), ..default() }, Pickable::IGNORE)).with_children(|row| {
                    for (i, id) in offers.iter().enumerate() {
                        let (name, desc, cost) = id.info(l);
                        let can = stats.tokens >= cost;
                        row.spawn((
                            MenuBtn(Act::Buy(i)),
                            Node { width: px(200), height: px(170), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, padding: UiRect::all(px(12)), border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(12)), ..default() },
                            BackgroundColor(if can { Color::srgba(0.95, 0.55, 0.15, 0.3) } else { Color::srgba(1.0, 1.0, 1.0, 0.07) }),
                            BorderColor::all(if can { ACCENT } else { Color::srgba(1.0, 1.0, 1.0, 0.2) }),
                        ))
                        .observe(on_click)
                        .with_children(|card| {
                            card.spawn(label(&g, 21.0, Color::WHITE, name));
                            card.spawn((Node { width: percent(100.0), justify_content: JustifyContent::Center, ..default() }, Pickable::IGNORE)).with_child((crate::gfx::RichLabel::new(desc, 15.0, Color::srgb(0.85, 0.88, 0.95)).regular().bundle(), TextLayout::justify(Justify::Center)));
                            card.spawn(label(&g, 20.0, if can { Color::srgb(1.0, 0.9, 0.4) } else { Color::srgb(0.6, 0.6, 0.6) }, format!("{} {}", cost, t(l, "tokens", "жет."))));
                        });
                    }
                });
                p.spawn(label(&g, 14.0, Color::srgba(1.0, 1.0, 1.0, 0.5), if perks.owned.is_empty() { String::new() } else { format!("{}: {}", t(l, "owned", "куплено"), perks.owned.len()) }));
                button(p, &g, t(l, "NEXT WAVE", "СЛЕДУЮЩАЯ ВОЛНА").into(), Act::NextWave, 320.0, 56.0, ACCENT.with_alpha(0.85));
            }
            View::Dead => {
                p.spawn(label(&g, 44.0, Color::srgb(1.0, 0.3, 0.25), t(l, "YOU DIED", "ТЫ ПОГИБ")));
                p.spawn(label(&g, 24.0, Color::WHITE, format!("{}: {}", t(l, "score", "очки"), stats.score)));
                p.spawn(label(&g, 18.0, Color::srgb(0.8, 0.85, 0.95), format!("{} {}   {} {}   {}: {}", t(l, "wave", "волна"), horde.wave, t(l, "kills", "убийств"), stats.kills, t(l, "best", "рекорд"), stats.best)));
                button(p, &g, t(l, "TRY AGAIN", "ЕЩЁ РАЗ").into(), Act::Play, 320.0, 56.0, ACCENT.with_alpha(0.85));
                button(p, &g, t(l, "TITLE", "В МЕНЮ").into(), Act::ToTitle, 320.0, 50.0, Color::srgba(1.0, 1.0, 1.0, 0.12));
            }
            View::None => {}
        });
    });
}

fn roll_offers(perks: &Perks) -> Vec<PerkId> {
    let mut pool: Vec<PerkId> = perks::ALL
        .iter()
        .copied()
        .filter(|p| !(matches!(p, PerkId::Vampire | PerkId::GigaKick | PerkId::Chain) && perks.owned.contains(p)))
        .collect();
    let mut out = Vec::new();
    while out.len() < 3 && !pool.is_empty() {
        let i = next_u32() as usize % pool.len();
        out.push(pool.swap_remove(i));
    }
    out
}

pub fn on_enter_state(state: Res<State<GameState>>, mut menu: ResMut<Menu>, perks: Res<Perks>, mut vt: ResMut<Time<Virtual>>, mut stats: ResMut<Stats>, mut last: Local<Option<GameState>>) {
    let s = *state.get();
    if *last == Some(s) {
        return;
    }
    let prev = *last;
    *last = Some(s);
    menu.dirty = true;
    match s {
        GameState::Title => {
            menu.view = View::Title;
            vt.pause();
        }
        GameState::Playing => {
            menu.view = View::None;
            vt.unpause();
        }
        GameState::Paused => {
            menu.view = View::Pause;
            vt.pause();
        }
        GameState::Shop => {
            menu.view = View::Shop;
            menu.offers = roll_offers(&perks);
            vt.pause();
        }
        GameState::Dead => {
            menu.view = View::Dead;
            if prev != Some(GameState::Dead) && stats.score > settings::load_best() {
                settings::save_best(stats.score);
            }
            stats.best = stats.best.max(stats.score);
            vt.pause();
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn menu_act(
    mut reader: MessageReader<MenuAct>,
    mut menu: ResMut<Menu>,
    mut settings: ResMut<Settings>,
    mut tod: ResMut<TimeOfDay>,
    mut stats: ResMut<Stats>,
    mut perks: ResMut<Perks>,
    mut horde: ResMut<Horde>,
    edit: Res<LayoutEdit>,
    state: Res<State<GameState>>,
    mut next: ResMut<NextState<GameState>>,
    mut exit: MessageWriter<AppExit>,
) {
    for MenuAct(a) in reader.read() {
        menu.dirty = true;
        match *a {
            Act::Play => {
                horde.fresh = true;
                next.set(GameState::Playing);
            }
            Act::Resume => next.set(GameState::Playing),
            Act::Settings => {
                menu.back = menu.view;
                menu.view = View::Settings;
            }
            Act::Back => {
                menu.capture = None;
                menu.view = if matches!(menu.view, View::Controls | View::Layout) { View::Settings } else { menu.back };
            }
            Act::ToTitle => next.set(GameState::Title),
            Act::Quit => {
                exit.write(AppExit::Success);
            }
            Act::NextWave => next.set(GameState::Playing),
            Act::Buy(i) => {
                if let Some(id) = menu.offers.get(i).copied() {
                    let (_, _, cost) = id.info(settings.lang);
                    if stats.tokens >= cost {
                        stats.tokens -= cost;
                        id.apply(&mut perks);
                        menu.offers.remove(i);
                    }
                }
            }
            Act::Fov(d) => settings.fov = (settings.fov + d).clamp(FOV_MIN, FOV_MAX),
            Act::Sens(d) => settings.sens = (settings.sens + d).clamp(0.2, 3.0),
            Act::Hour(d) => {
                settings.hour = (settings.hour + d).rem_euclid(24.0);
                tod.hour = settings.hour;
            }
            Act::SetHour(h) => {
                settings.hour = h;
                tod.hour = h;
            }
            Act::DayLen(d) => settings.day_minutes = (settings.day_minutes + d).clamp(0.5, 60.0),
            Act::Shake(d) => settings.shake = (settings.shake + d).clamp(0.0, 1.5),
            Act::TouchScale(d) => settings.touch_scale = (settings.touch_scale + d).clamp(0.6, 1.6),
            Act::AutoCycle => settings.auto_cycle = !settings.auto_cycle,
            Act::Bloom => settings.bloom = !settings.bloom,
            Act::Fps => settings.show_fps = !settings.show_fps,
            Act::AutoQuality => settings.auto_quality = !settings.auto_quality,
            Act::Quality => settings.quality = settings.quality.next(),
            Act::Style => settings.style = settings.style.toggle(),
            Act::OpenControls => {
                menu.capture = None;
                menu.view = View::Controls;
            }
            Act::OpenLayout => menu.view = View::Layout,
            Act::Capture(a) => {
                menu.capture = Some(a);
                menu.armed = 2;
            }
            Act::ResetBindings => settings.bindings = Bindings::default(),
            Act::LayoutSize(d) => {
                if let Some(b) = edit.selected {
                    let v = settings.layout.scale[b.idx()];
                    settings.layout.scale[b.idx()] = (v + d).clamp(0.5, 2.0);
                }
            }
            Act::LayoutReset => settings.layout = TouchLayout::default(),
            Act::Language => settings.lang = if settings.lang == Lang::Ru { Lang::En } else { Lang::Ru },
        }
        let _ = &state;
    }
}

/// Esc / pause button.
pub fn pause_toggle(input: Res<PlayerInput>, state: Res<State<GameState>>, mut menu: ResMut<Menu>, mut next: ResMut<NextState<GameState>>) {
    if !input.pause_pressed || menu.capture.is_some() {
        return;
    }
    if matches!(menu.view, View::Controls | View::Layout) {
        menu.view = View::Settings;
        menu.dirty = true;
        return;
    }
    match state.get() {
        GameState::Playing => next.set(GameState::Paused),
        GameState::Paused => {
            if menu.view == View::Settings {
                menu.view = View::Pause;
                menu.dirty = true;
            } else {
                next.set(GameState::Playing);
            }
        }
        GameState::Title if menu.view == View::Settings => {
            menu.view = View::Title;
            menu.dirty = true;
        }
        _ => {}
    }
}

/// Start of a brand new run: reset everything.
#[allow(clippy::too_many_arguments)]
pub fn begin_run(
    mut c: Commands,
    mut horde: ResMut<Horde>,
    mut stats: ResMut<Stats>,
    mut perks: ResMut<Perks>,
    mut shake: ResMut<Shake>,
    mut tfx: ResMut<TimeFx>,
    mut pq: Query<(&mut Player, &mut Transform)>,
    junk: Query<Entity, Or<(With<Enemy>, With<Projectile>, With<Gib>, With<Particle>)>>,
) {
    if !horde.fresh {
        return;
    }
    horde.fresh = false;
    for e in &junk {
        c.entity(e).despawn();
    }
    let best = stats.best;
    *stats = Stats { best, ..default() };
    *perks = Perks::default();
    *horde = Horde { intermission: 1.8, ..default() };
    shake.trauma = 0.0;
    tfx.hitstop = 0.0;
    tfx.bullet = 0.0;
    if let Ok((mut p, mut t)) = pq.single_mut() {
        p.reset(HP_MAX);
        t.translation = p.body.pos;
    }
}

/// Slow camera orbit behind the title screen.
pub fn title_spin(time: Res<Time<Real>>, state: Res<GameState_>, mut pq: Query<&mut Player>) {
    if state.0 != GameState::Title {
        return;
    }
    if let Ok(mut p) = pq.single_mut() {
        p.yaw += time.delta_secs() * 0.12;
        p.pitch = -0.12;
        p.body.pos = Vec3::new(0.0, 3.5, 4.0);
        p.dead = false;
    }
}

/// While a row in the Controls screen is armed, the next key / mouse button becomes its binding.
pub fn capture_binding(keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, mut menu: ResMut<Menu>, mut settings: ResMut<Settings>) {
    let Some(a) = menu.capture else { return };
    if menu.armed > 0 {
        menu.armed -= 1;
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        menu.capture = None;
        menu.dirty = true;
        return;
    }
    let mut got: Option<Binding> = None;
    for k in keys.get_just_pressed() {
        let b = Binding::Key(*k);
        if !b.to_str().is_empty() {
            got = Some(b);
            break;
        }
    }
    for m in [MouseButton::Left, MouseButton::Right, MouseButton::Middle, MouseButton::Back, MouseButton::Forward] {
        if got.is_none() && mouse.just_pressed(m) {
            got = Some(Binding::Mouse(m));
        }
    }
    if let Some(b) = got {
        settings.bindings.set(a, b);
        menu.capture = None;
        menu.dirty = true;
    }
}
