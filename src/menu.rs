//! Menus in the style and structure of the original game (title: evil dudes / tutorial / umod /
//! skins / achievements / settings; pause; settings with aim / video / audio sections), drawn with
//! the original Comic Neue font. Buttons are plain UI nodes with picking observers (mouse + touch).
use crate::combat::Weapon;
use crate::controls::{Action, Binding, Bindings, TouchLayout, ACTIONS};
use crate::enemy::{Enemy, Horde, Projectile};
use crate::fx::{Gib, Particle};
use crate::gfx::Gfx;
use crate::input::{GameState_, LayoutEdit, PlayerInput};
use crate::perks::{self, PerkId, Perks};
use crate::player::{Player, HP_MAX};
use crate::progress::{self, Progress, ACHS, ROLL_COST, SKINS};
use crate::core::*;
use crate::settings::{self, Lang, Settings, UiFont, FOV_MAX, FOV_MIN};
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
    Skins,
    Achievements,
    Tutorial,
    Umod,
    Shop,
    Dead,
}

#[derive(Resource)]
pub struct Menu {
    pub view: View,
    pub back: View,
    pub layout_from: View,
    pub dirty: bool,
    pub offers: Vec<PerkId>,
    pub capture: Option<Action>,
    pub armed: u8,
}
impl Default for Menu {
    fn default() -> Self {
        Self { view: View::Title, back: View::Title, layout_from: View::Settings, dirty: true, offers: Vec::new(), capture: None, armed: 0 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Play,
    Resume,
    Respawn,
    Settings,
    Back,
    ToTitle,
    Quit,
    NextWave,
    Buy(usize),
    Fov(f32),
    Sens(f32),
    LookSpeed(f32),
    StickSize(f32),
    StickSlide,
    Volume(f32),
    Hour(f32),
    SetHour(f32),
    DayLen(f32),
    Shake(f32),
    TouchScale(f32),
    AutoCycle,
    Bloom,
    Bodycam,
    Vsync,
    Fps,
    AutoQuality,
    Quality,
    Language,
    Style,
    Font,
    OpenControls,
    OpenLayout,
    Capture(Action),
    ResetBindings,
    LayoutSize(f32),
    LayoutReset,
    OpenSkins,
    OpenAchievements,
    OpenTutorial,
    OpenUmod,
    TutorialDone,
    EquipSkin(usize),
    RollSkin,
}

#[derive(Message, Clone, Copy)]
pub struct MenuAct(pub Act);

#[derive(Component)]
pub struct MenuRoot;
#[derive(Component)]
pub struct MenuBtn(pub Act);
#[derive(Component)]
pub struct BtnColor(pub Color);

// original-game flavoured palette
const BG: Color = Color::srgba(0.09, 0.08, 0.13, 0.88);
const BTN: Color = Color::srgba(0.19, 0.17, 0.29, 1.0);
const BTN_HOVER: Color = Color::srgba(0.33, 0.29, 0.52, 1.0);
const TEXT: Color = Color::srgb(0.96, 0.94, 0.9);
const DIM: Color = Color::srgb(0.72, 0.7, 0.8);
const ACCENT: Color = Color::srgb(1.0, 0.76, 0.24);

fn on_click(trigger: On<PointerClick>, q: Query<&MenuBtn>, mut w: MessageWriter<MenuAct>) {
    if let Ok(b) = q.get(trigger.event_target()) {
        w.write(MenuAct(b.0));
    }
}
fn on_over(trigger: On<PointerOver>, mut q: Query<(&mut BackgroundColor, &BtnColor)>) {
    if let Ok((mut bg, _)) = q.get_mut(trigger.event_target()) {
        bg.0 = BTN_HOVER;
    }
}
fn on_out(trigger: On<PointerOut>, mut q: Query<(&mut BackgroundColor, &BtnColor)>) {
    if let Ok((mut bg, c)) = q.get_mut(trigger.event_target()) {
        bg.0 = c.0;
    }
}

fn label(_g: &Gfx, size: f32, color: Color, s: impl Into<String>) -> impl Bundle {
    crate::gfx::RichLabel::new(s, size, color).bundle()
}

fn button(p: &mut ChildSpawnerCommands, g: &Gfx, text: String, act: Act, w: f32, h: f32, bg: Color) {
    p.spawn((
        MenuBtn(act),
        BtnColor(bg),
        Node { width: px(w), height: px(h), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(12)), ..default() },
        BackgroundColor(bg),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22)),
    ))
    .observe(on_click)
    .observe(on_over)
    .observe(on_out)
    .with_child(label(g, (h * 0.46).min(26.0), TEXT, text));
}

fn heading(p: &mut ChildSpawnerCommands, g: &Gfx, s: &str) {
    p.spawn((Node { margin: UiRect::vertical(px(4)), ..default() }, Pickable::IGNORE)).with_child(label(g, 20.0, ACCENT, s));
}

fn spin_row(p: &mut ChildSpawnerCommands, g: &Gfx, name: &str, value: String, minus: Act, plus: Act) {
    p.spawn((Node { width: px(370), height: px(42), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE)).with_children(|p| {
        p.spawn((Node { width: px(150), ..default() }, Pickable::IGNORE)).with_child(label(g, 17.0, DIM, name));
        button(p, g, "-".into(), minus, 40.0, 36.0, BTN);
        p.spawn((Node { width: px(92), justify_content: JustifyContent::Center, ..default() }, Pickable::IGNORE)).with_child(label(g, 19.0, ACCENT, value));
        button(p, g, "+".into(), plus, 40.0, 36.0, BTN);
    });
}

fn toggle_row(p: &mut ChildSpawnerCommands, g: &Gfx, name: &str, value: String, act: Act) {
    p.spawn((Node { width: px(370), height: px(42), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE)).with_children(|p| {
        p.spawn((Node { width: px(190), ..default() }, Pickable::IGNORE)).with_child(label(g, 17.0, DIM, name));
        button(p, g, value, act, 170.0, 36.0, BTN);
    });
}

fn onoff(l: Lang, v: bool) -> String {
    if v { t(l, "on", "вкл").into() } else { t(l, "off", "выкл").into() }
}

fn hour_name(h: f32) -> String {
    format!("{:02}:{:02}", h.floor() as i32, ((h - h.floor()) * 60.0) as i32)
}

#[allow(clippy::too_many_arguments)]
pub fn menu_rebuild(
    mut c: Commands,
    g: Res<Gfx>,
    mut menu: ResMut<Menu>,
    settings: Res<Settings>,
    stats: Res<Stats>,
    perks: Res<Perks>,
    horde: Res<Horde>,
    progress: Res<Progress>,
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
    let view = menu.view;
    let shade = match view {
        View::Title => 0.12,
        View::Layout => 0.0,
        _ => 0.5,
    };
    let top_aligned = view == View::Layout;
    let title = view == View::Title;
    let capturing = menu.capture;
    let offers = menu.offers.clone();
    c.spawn((
        MenuRoot,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100.0),
            height: percent(100.0),
            justify_content: if title { JustifyContent::FlexStart } else { JustifyContent::Center },
            align_items: if top_aligned { AlignItems::FlexStart } else { AlignItems::Center },
            padding: UiRect { left: px(if title { 70 } else { 0 }), top: px(if top_aligned { 10 } else { 0 }), ..default() },
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, shade)),
        GlobalZIndex(20),
        Pickable::IGNORE,
    ))
    .with_children(|root| {
        root.spawn((
            Node { flex_direction: FlexDirection::Column, align_items: if title { AlignItems::FlexStart } else { AlignItems::Center }, row_gap: px(if title { 5 } else { 8 }), padding: UiRect::all(px(if title { 8 } else { 22 })), border_radius: BorderRadius::all(px(20)), ..default() },
            BackgroundColor(if title { Color::NONE } else { BG }),
        ))
        .with_children(|p| match view {
            View::Title => {
                p.spawn(label(&g, 52.0, TEXT, "untitled"));
                p.spawn(label(&g, 52.0, ACCENT, "momentum game"));
                p.spawn(label(&g, 16.0, DIM, "v0.1.1  -  umg but by chicken (Rust)"));
                p.spawn(Node { height: px(4), ..default() });
                button(p, &g, t(l, "evil dudes", "злые чуваки").into(), Act::Play, 340.0, 48.0, Color::srgba(0.95, 0.55, 0.15, 1.0));
                button(p, &g, t(l, "tutorial", "обучение").into(), Act::OpenTutorial, 340.0, 42.0, BTN);
                button(p, &g, "umod".into(), Act::OpenUmod, 340.0, 42.0, BTN);
                button(p, &g, format!("{} ({})", t(l, "skins", "скины"), progress.coins), Act::OpenSkins, 340.0, 42.0, BTN);
                button(p, &g, t(l, "achievements", "достижения").into(), Act::OpenAchievements, 340.0, 42.0, BTN);
                button(p, &g, t(l, "settings", "настройки").into(), Act::Settings, 340.0, 42.0, BTN);
                if cfg!(not(target_os = "android")) {
                    button(p, &g, t(l, "quit", "выход").into(), Act::Quit, 340.0, 40.0, BTN);
                }
                p.spawn(label(&g, 16.0, DIM, format!("{}: {}", t(l, "best score", "рекорд"), stats.best)));
                p.spawn((Node { column_gap: px(10), margin: UiRect::top(px(6)), align_items: AlignItems::Center, ..default() }, Pickable::IGNORE)).with_children(|r| {
                    for h in [g.icon_telegram.clone(), g.icon_discord.clone(), g.icon_github.clone()] {
                        r.spawn((ImageNode::new(h), Node { width: px(34), height: px(34), ..default() }, Pickable::IGNORE));
                    }
                });
                p.spawn((Node { column_gap: px(12), margin: UiRect::top(px(4)), align_items: AlignItems::Center, ..default() }, Pickable::IGNORE)).with_children(|r| {
                    r.spawn(label(&g, 15.0, DIM, t(l, "tip of the day:", "совет дня:")));
                    r.spawn((ImageNode::new(g.icon_tip.clone()), Node { width: px(190), ..default() }, Pickable::IGNORE));
                });
            }
            View::Pause => {
                p.spawn(label(&g, 44.0, TEXT, t(l, "paused", "пауза")));
                p.spawn(label(&g, 17.0, DIM, format!("{} - {} {} - {} {}", t(l, "evil dudes", "злые чуваки"), t(l, "wave", "волна"), horde.wave, stats.score, t(l, "points", "очков"))));
                button(p, &g, t(l, "resume", "продолжить").into(), Act::Resume, 340.0, 54.0, Color::srgba(0.95, 0.55, 0.15, 1.0));
                button(p, &g, t(l, "respawn", "заново").into(), Act::Respawn, 340.0, 48.0, BTN);
                button(p, &g, t(l, "settings", "настройки").into(), Act::Settings, 340.0, 48.0, BTN);
                button(p, &g, t(l, "edit touch buttons", "кнопки на экране").into(), Act::OpenLayout, 340.0, 48.0, BTN);
                button(p, &g, t(l, "main menu", "главное меню").into(), Act::ToTitle, 340.0, 48.0, BTN);
                if cfg!(not(target_os = "android")) {
                    button(p, &g, t(l, "quit", "выход").into(), Act::Quit, 340.0, 44.0, BTN);
                }
            }
            View::Settings => {
                p.spawn(label(&g, 34.0, TEXT, t(l, "settings", "настройки")));
                p.spawn((Node { column_gap: px(26), ..default() }, Pickable::IGNORE)).with_children(|cols| {
                    cols.spawn((Node { flex_direction: FlexDirection::Column, ..default() }, Pickable::IGNORE)).with_children(|p| {
                        heading(p, &g, t(l, "aim", "прицел"));
                        spin_row(p, &g, t(l, "mouse sens", "мышь"), format!("{:.1}", settings.sens), Act::Sens(-0.1), Act::Sens(0.1));
                        spin_row(p, &g, t(l, "touch look", "камера (тач)"), format!("{:.1}", settings.look_speed), Act::LookSpeed(-0.1), Act::LookSpeed(0.1));
                        spin_row(p, &g, t(l, "stick size", "размер стика"), format!("{:.0}%", settings.stick_size * 100.0), Act::StickSize(-0.1), Act::StickSize(0.1));
                        toggle_row(p, &g, t(l, "slide by pushing stick", "слайд стиком"), onoff(l, settings.stick_slide), Act::StickSlide);
                        heading(p, &g, t(l, "audio", "звук"));
                        spin_row(p, &g, t(l, "volume", "громкость"), format!("{:.0}%", settings.volume * 100.0), Act::Volume(-0.1), Act::Volume(0.1));
                        heading(p, &g, t(l, "controls", "управление"));
                        p.spawn((Node { column_gap: px(8), ..default() }, Pickable::IGNORE)).with_children(|r| {
                            button(r, &g, t(l, "keys", "клавиши").into(), Act::OpenControls, 180.0, 40.0, BTN);
                            button(r, &g, t(l, "touch buttons", "кнопки").into(), Act::OpenLayout, 180.0, 40.0, BTN);
                        });
                    });
                    cols.spawn((Node { flex_direction: FlexDirection::Column, ..default() }, Pickable::IGNORE)).with_children(|p| {
                        heading(p, &g, t(l, "video", "видео"));
                        spin_row(p, &g, "FOV", format!("{:.0}", settings.fov), Act::Fov(-5.0), Act::Fov(5.0));
                        toggle_row(p, &g, t(l, "graphics", "графика"), settings.quality.name(l).into(), Act::Quality);
                        toggle_row(p, &g, t(l, "v-sync (fps cap)", "верт. синхр."), onoff(l, settings.vsync), Act::Vsync);
                        toggle_row(p, &g, t(l, "bloom", "свечение"), onoff(l, settings.bloom), Act::Bloom);
                        toggle_row(p, &g, t(l, "bodycam filter", "bodycam фильтр"), onoff(l, settings.bodycam), Act::Bodycam);
                        toggle_row(p, &g, t(l, "character style", "стиль моделей"), settings.style.name(l).into(), Act::Style);
                        toggle_row(p, &g, t(l, "auto quality", "авто-качество"), onoff(l, settings.auto_quality), Act::AutoQuality);
                        spin_row(p, &g, t(l, "screen shake", "тряска"), format!("{:.0}%", settings.shake * 100.0), Act::Shake(-0.25), Act::Shake(0.25));
                    });
                    cols.spawn((Node { flex_direction: FlexDirection::Column, ..default() }, Pickable::IGNORE)).with_children(|p| {
                        heading(p, &g, t(l, "time of day", "время суток"));
                        spin_row(p, &g, t(l, "time", "время"), hour_name(settings.hour), Act::Hour(-0.5), Act::Hour(0.5));
                        toggle_row(p, &g, t(l, "day/night cycle", "смена дня и ночи"), onoff(l, settings.auto_cycle), Act::AutoCycle);
                        spin_row(p, &g, t(l, "day length", "длина суток"), format!("{:.1} {}", settings.day_minutes, t(l, "min", "мин")), Act::DayLen(-0.5), Act::DayLen(0.5));
                        p.spawn((Node { column_gap: px(5), height: px(44), align_items: AlignItems::Center, ..default() }, Pickable::IGNORE)).with_children(|r| {
                            button(r, &g, t(l, "dawn", "рассвет").into(), Act::SetHour(6.0), 86.0, 36.0, Color::srgba(0.7, 0.4, 0.25, 1.0));
                            button(r, &g, t(l, "noon", "день").into(), Act::SetHour(13.0), 86.0, 36.0, Color::srgba(0.25, 0.45, 0.7, 1.0));
                            button(r, &g, t(l, "dusk", "закат").into(), Act::SetHour(18.2), 86.0, 36.0, Color::srgba(0.7, 0.28, 0.2, 1.0));
                            button(r, &g, t(l, "night", "ночь").into(), Act::SetHour(0.0), 86.0, 36.0, Color::srgba(0.2, 0.22, 0.5, 1.0));
                        });
                        heading(p, &g, t(l, "interface", "интерфейс"));
                        toggle_row(p, &g, t(l, "language", "язык"), if l == Lang::Ru { "Русский".into() } else { "English".into() }, Act::Language);
                        toggle_row(p, &g, t(l, "font", "шрифт"), if settings.font == UiFont::Game { "Comic Neue".into() } else { "Bages 3D".into() }, Act::Font);
                        spin_row(p, &g, t(l, "touch ui size", "размер кнопок"), format!("{:.0}%", settings.touch_scale * 100.0), Act::TouchScale(-0.1), Act::TouchScale(0.1));
                        toggle_row(p, &g, t(l, "show fps", "показать FPS"), onoff(l, settings.show_fps), Act::Fps);
                    });
                });
                button(p, &g, t(l, "back", "назад").into(), Act::Back, 260.0, 48.0, Color::srgba(0.95, 0.55, 0.15, 1.0));
            }
            View::Controls => {
                p.spawn(label(&g, 30.0, TEXT, t(l, "controls", "управление")));
                p.spawn(label(&g, 15.0, DIM, t(l, "click an action, then press a key or mouse button (Esc cancels)", "нажмите на действие, затем клавишу или кнопку мыши (Esc - отмена)")));
                p.spawn((Node { column_gap: px(36), ..default() }, Pickable::IGNORE)).with_children(|cols| {
                    for chunk in ACTIONS.chunks(8) {
                        cols.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }, Pickable::IGNORE)).with_children(|col| {
                            for a in chunk {
                                col.spawn((Node { width: px(380), height: px(44), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE)).with_children(|row| {
                                    row.spawn(label(&g, 18.0, DIM, a.name(l)));
                                    let txt = if capturing == Some(*a) { "...".to_string() } else { settings.bindings.get(*a).label() };
                                    let bg = if capturing == Some(*a) { Color::srgba(0.95, 0.55, 0.15, 1.0) } else { BTN };
                                    button(row, &g, txt, Act::Capture(*a), 150.0, 38.0, bg);
                                });
                            }
                        });
                    }
                });
                p.spawn((Node { column_gap: px(14), ..default() }, Pickable::IGNORE)).with_children(|row| {
                    button(row, &g, t(l, "reset", "сброс").into(), Act::ResetBindings, 200.0, 46.0, BTN);
                    button(row, &g, t(l, "back", "назад").into(), Act::Back, 200.0, 46.0, Color::srgba(0.95, 0.55, 0.15, 1.0));
                });
            }
            View::Layout => {
                p.spawn(label(&g, 18.0, TEXT, t(l, "drag a button to move it - tap to select - use - / + to resize", "перетаскивайте кнопки - нажмите, чтобы выбрать - '-' и '+' меняют размер")));
                p.spawn((Node { column_gap: px(10), ..default() }, Pickable::IGNORE)).with_children(|row| {
                    button(row, &g, "-".into(), Act::LayoutSize(-0.1), 56.0, 40.0, BTN);
                    button(row, &g, "+".into(), Act::LayoutSize(0.1), 56.0, 40.0, BTN);
                    button(row, &g, t(l, "reset", "сброс").into(), Act::LayoutReset, 130.0, 40.0, BTN);
                    button(row, &g, t(l, "done", "готово").into(), Act::Back, 130.0, 40.0, Color::srgba(0.95, 0.55, 0.15, 1.0));
                });
            }
            View::Skins => {
                p.spawn(label(&g, 34.0, TEXT, t(l, "weapon skins", "скины оружия")));
                p.spawn(label(&g, 20.0, ACCENT, format!("{}: {}", t(l, "coins", "монеты"), progress.coins)));
                p.spawn((Node { flex_wrap: FlexWrap::Wrap, width: px(920), column_gap: px(10), row_gap: px(10), justify_content: JustifyContent::Center, ..default() }, Pickable::IGNORE)).with_children(|grid| {
                    for (i, s) in SKINS.iter().enumerate() {
                        let owned = progress.owns(i);
                        let eq = progress.equipped == i;
                        let bg = if eq { Color::srgba(0.95, 0.55, 0.15, 1.0) } else if owned { BTN } else { Color::srgba(0.12, 0.11, 0.17, 1.0) };
                        grid.spawn((
                            MenuBtn(Act::EquipSkin(i)),
                            BtnColor(bg),
                            Node { width: px(215), height: px(110), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(4), border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(12)), ..default() },
                            BackgroundColor(bg),
                            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22)),
                        ))
                        .observe(on_click)
                        .observe(on_over)
                        .observe(on_out)
                        .with_children(|c| {
                            c.spawn(label(&g, 20.0, if owned { TEXT } else { DIM }, if owned { t(l, s.name.0, s.name.1) } else { "???" }));
                            c.spawn(label(&g, 14.0, DIM, if owned { t(l, s.desc.0, s.desc.1) } else { t(l, "locked", "закрыт") }));
                            c.spawn(label(&g, 14.0, ACCENT, if eq { t(l, "equipped", "надето") } else if owned { t(l, "tap to equip", "надеть") } else { "" }));
                        });
                    }
                });
                p.spawn((Node { column_gap: px(14), ..default() }, Pickable::IGNORE)).with_children(|row| {
                    button(row, &g, format!("{} ({} {})", t(l, "roll random skin", "случайный скин"), ROLL_COST, t(l, "coins", "монет")), Act::RollSkin, 380.0, 48.0, Color::srgba(0.95, 0.55, 0.15, 1.0));
                    button(row, &g, t(l, "back", "назад").into(), Act::Back, 200.0, 48.0, BTN);
                });
            }
            View::Achievements => {
                p.spawn(label(&g, 34.0, TEXT, t(l, "achievements", "достижения")));
                p.spawn((Node { column_gap: px(24), ..default() }, Pickable::IGNORE)).with_children(|cols| {
                    for chunk in ACHS.chunks(6) {
                        cols.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }, Pickable::IGNORE)).with_children(|col| {
                            for a in chunk {
                                let got = progress.unlocked(a.id);
                                col.spawn((Node { width: px(430), height: px(58), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, padding: UiRect::horizontal(px(14)), border_radius: BorderRadius::all(px(10)), ..default() }, BackgroundColor(if got { Color::srgba(0.4, 0.32, 0.1, 1.0) } else { Color::srgba(0.13, 0.12, 0.18, 1.0) }), Pickable::IGNORE)).with_children(|r| {
                                    r.spawn(label(&g, 19.0, if got { ACCENT } else { DIM }, t(l, a.name.0, a.name.1)));
                                    r.spawn(label(&g, 14.0, DIM, t(l, a.desc.0, a.desc.1)));
                                });
                            }
                        });
                    }
                });
                p.spawn(label(&g, 15.0, DIM, format!("{} / {}", progress.ach.count_ones(), ACHS.len())));
                button(p, &g, t(l, "back", "назад").into(), Act::Back, 220.0, 46.0, BTN);
            }
            View::Tutorial => {
                p.spawn(label(&g, 34.0, TEXT, t(l, "tutorial", "обучение")));
                for line in [
                    t(l, "WASD / left stick - move. Space (hold) - jump, hold it to bunnyhop.", "WASD / левый стик - ходьба. Пробел (держать) - прыжок, держите для банихопа."),
                    t(l, "Hit the ground and jump again right away: bunnyhop x1, x2, x3... keeps your speed.", "Приземлился и сразу прыгнул: bunnyhop x1, x2, x3... скорость не теряется."),
                    t(l, "Ctrl - slide (also push the touch stick out). Shift - dash. Run along walls and jump off them.", "Ctrl - слайд (на телефоне - оттолкните стик). Shift - рывок. Бегите по стенам и отпрыгивайте."),
                    t(l, "Q / E - left / right grapple hook. Hold to reel in, hold both to swing.", "Q / E - левый и правый крюк. Держите, чтобы подтягиваться, оба - чтобы раскачиваться."),
                    t(l, "LMB - fire the AK, RMB - aim, R - reload, F - kick. Recoil climbs: fire in bursts.", "ЛКМ - огонь из АК, ПКМ - прицел, R - перезарядка, F - удар ногой. Отдача растёт: стреляйте очередями."),
                    t(l, "Clear waves, spend tokens on perks, earn coins for weapon skins.", "Проходите волны, тратьте жетоны на перки, копите монеты на скины."),
                ] {
                    p.spawn((Node { max_width: px(900), ..default() }, Pickable::IGNORE)).with_child(crate::gfx::RichLabel::new(line, 19.0, TEXT).regular().bundle());
                }
                button(p, &g, t(l, "got it", "понятно").into(), Act::TutorialDone, 260.0, 50.0, Color::srgba(0.95, 0.55, 0.15, 1.0));
            }
            View::Umod => {
                p.spawn(label(&g, 34.0, TEXT, "umod"));
                p.spawn(label(&g, 20.0, DIM, t(l, "no mods here yet, sorry :p", "модов пока нет, извини :p")));
                button(p, &g, t(l, "back", "назад").into(), Act::Back, 220.0, 46.0, BTN);
            }
            View::Shop => {
                p.spawn(label(&g, 36.0, TEXT, format!("{} {} {}", t(l, "wave", "волна"), horde.wave, t(l, "cleared", "пройдена"))));
                p.spawn(label(&g, 22.0, ACCENT, format!("{}: {}", t(l, "tokens", "жетоны"), stats.tokens)));
                p.spawn((Node { column_gap: px(14), ..default() }, Pickable::IGNORE)).with_children(|row| {
                    for (i, id) in offers.iter().enumerate() {
                        let (name, desc, cost) = id.info(l);
                        let can = stats.tokens >= cost;
                        let bg = if can { Color::srgba(0.4, 0.28, 0.12, 1.0) } else { Color::srgba(0.13, 0.12, 0.18, 1.0) };
                        row.spawn((
                            MenuBtn(Act::Buy(i)),
                            BtnColor(bg),
                            Node { width: px(210), height: px(170), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, padding: UiRect::all(px(12)), border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(14)), ..default() },
                            BackgroundColor(bg),
                            BorderColor::all(if can { ACCENT } else { Color::srgba(1.0, 1.0, 1.0, 0.2) }),
                        ))
                        .observe(on_click)
                        .observe(on_over)
                        .observe(on_out)
                        .with_children(|card| {
                            card.spawn(label(&g, 21.0, TEXT, name));
                            card.spawn((Node { width: percent(100.0), justify_content: JustifyContent::Center, ..default() }, Pickable::IGNORE)).with_child((crate::gfx::RichLabel::new(desc, 15.0, DIM).regular().bundle(), TextLayout::justify(Justify::Center)));
                            card.spawn(label(&g, 20.0, if can { ACCENT } else { DIM }, format!("{} {}", cost, t(l, "tokens", "жет."))));
                        });
                    }
                });
                button(p, &g, t(l, "next wave", "следующая волна").into(), Act::NextWave, 320.0, 54.0, Color::srgba(0.95, 0.55, 0.15, 1.0));
            }
            View::Dead => {
                p.spawn(label(&g, 48.0, Color::srgb(1.0, 0.33, 0.28), t(l, "you died", "ты погиб")));
                p.spawn(label(&g, 24.0, TEXT, format!("{}: {}", t(l, "score", "очки"), stats.score)));
                p.spawn(label(&g, 18.0, DIM, format!("{} {}   {} {}   {}: {}", t(l, "wave", "волна"), horde.wave, t(l, "kills", "убийств"), stats.kills, t(l, "best", "рекорд"), stats.best)));
                button(p, &g, t(l, "try again", "ещё раз").into(), Act::Play, 320.0, 54.0, Color::srgba(0.95, 0.55, 0.15, 1.0));
                button(p, &g, t(l, "main menu", "в меню").into(), Act::ToTitle, 320.0, 48.0, BTN);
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
    menu.capture = None;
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
    mut progress: ResMut<Progress>,
    edit: Res<LayoutEdit>,
    mut next: ResMut<NextState<GameState>>,
    mut exit: MessageWriter<AppExit>,
) {
    for MenuAct(a) in reader.read() {
        menu.dirty = true;
        match *a {
            Act::Play | Act::Respawn => {
                horde.fresh = true;
                next.set(GameState::Playing);
            }
            Act::Resume | Act::NextWave => next.set(GameState::Playing),
            Act::Settings => {
                menu.back = menu.view;
                menu.view = View::Settings;
            }
            Act::Back => {
                menu.capture = None;
                menu.view = match menu.view {
                    View::Controls => View::Settings,
                    View::Layout => menu.layout_from,
                    View::Settings => menu.back,
                    _ => View::Title,
                };
            }
            Act::ToTitle => next.set(GameState::Title),
            Act::Quit => {
                exit.write(AppExit::Success);
            }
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
            Act::LookSpeed(d) => settings.look_speed = (settings.look_speed + d).clamp(0.3, 3.0),
            Act::StickSize(d) => settings.stick_size = (settings.stick_size + d).clamp(0.6, 1.8),
            Act::StickSlide => settings.stick_slide = !settings.stick_slide,
            Act::Volume(d) => settings.volume = (settings.volume + d).clamp(0.0, 1.0),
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
            Act::Bodycam => settings.bodycam = !settings.bodycam,
            Act::Vsync => settings.vsync = !settings.vsync,
            Act::Fps => settings.show_fps = !settings.show_fps,
            Act::AutoQuality => settings.auto_quality = !settings.auto_quality,
            Act::Quality => settings.quality = settings.quality.next(),
            Act::Language => settings.lang = if settings.lang == Lang::Ru { Lang::En } else { Lang::Ru },
            Act::Style => settings.style = settings.style.toggle(),
            Act::Font => settings.font = if settings.font == UiFont::Game { UiFont::Bages } else { UiFont::Game },
            Act::OpenControls => {
                menu.capture = None;
                menu.view = View::Controls;
            }
            Act::OpenLayout => {
                menu.layout_from = if menu.view == View::Pause { View::Pause } else { View::Settings };
                menu.view = View::Layout;
            }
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
            Act::OpenSkins => menu.view = View::Skins,
            Act::OpenAchievements => menu.view = View::Achievements,
            Act::OpenTutorial => menu.view = View::Tutorial,
            Act::OpenUmod => menu.view = View::Umod,
            Act::TutorialDone => {
                progress.tutorial_done = true;
                menu.view = View::Title;
            }
            Act::EquipSkin(i) => {
                if progress.owns(i) {
                    progress.equipped = i;
                }
            }
            Act::RollSkin => {
                if progress.coins >= ROLL_COST {
                    let free: Vec<usize> = (1..SKINS.len()).filter(|i| !progress.owns(*i)).collect();
                    if !free.is_empty() {
                        let pick = free[(next_u32() as usize) % free.len()];
                        progress.coins -= ROLL_COST;
                        progress.owned |= 1 << pick;
                        progress.equipped = pick;
                    }
                }
            }
        }
    }
}

/// Esc / pause button.
pub fn pause_toggle(input: Res<PlayerInput>, state: Res<State<GameState>>, mut menu: ResMut<Menu>, mut next: ResMut<NextState<GameState>>) {
    if !input.pause_pressed || menu.capture.is_some() {
        return;
    }
    match menu.view {
        View::Controls => {
            menu.view = View::Settings;
            menu.dirty = true;
            return;
        }
        View::Layout => {
            menu.view = menu.layout_from;
            menu.dirty = true;
            return;
        }
        View::Skins | View::Achievements | View::Tutorial | View::Umod => {
            menu.view = View::Title;
            menu.dirty = true;
            return;
        }
        View::Settings => {
            menu.view = menu.back;
            menu.dirty = true;
            return;
        }
        _ => {}
    }
    match state.get() {
        GameState::Playing => next.set(GameState::Paused),
        GameState::Paused => next.set(GameState::Playing),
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
    mut weapon: ResMut<Weapon>,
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
    *weapon = Weapon::default();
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
