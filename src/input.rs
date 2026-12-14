//! Unified input: keyboard + mouse on desktop, multi-touch virtual controls on
//! phones. Everything is converted into the [`PlayerInput`] resource.
use crate::core::*;
use crate::settings::Settings;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

#[derive(Resource, Default, Clone)]
pub struct PlayerInput {
    pub mv: Vec2,
    pub look: Vec2,
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub slide_held: bool,
    pub slide_pressed: bool,
    pub dash_pressed: bool,
    pub fire_held: bool,
    pub fire_pressed: bool,
    pub alt_pressed: bool,
    pub alt_held: bool,
    pub reload_pressed: bool,
    pub hook_l_pressed: bool,
    pub hook_l_held: bool,
    pub hook_r_pressed: bool,
    pub hook_r_held: bool,
    pub kick_pressed: bool,
    pub pause_pressed: bool,
    pub item_pressed: bool,
    pub view_pressed: bool,
}

pub use crate::controls::Btn;
use crate::controls::{Action, BTNS, NB};

/// Design space is always 720 units high.
pub const DESIGN_H: f32 = 720.0;

#[derive(Component)]
pub struct TouchBtn {
    pub id: Btn,
    pub label: &'static str,
}
#[derive(Component)]
pub struct StickBase;
#[derive(Component)]
pub struct StickKnob;
#[derive(Component)]
pub struct TouchUiRoot;

/// State of the touch-layout editor (Settings -> Touch layout).
#[derive(Resource, Default)]
pub struct LayoutEdit {
    pub selected: Option<Btn>,
    drag_offset: Option<Vec2>,
    was_down: bool,
}

#[derive(Resource, Default)]
pub struct TouchState {
    stick_id: Option<u64>,
    stick_origin: Vec2,
    stick_vec: Vec2,
    held: [bool; NB],
    pressed: [bool; NB],
}

fn idx(b: Btn) -> usize {
    b.idx()
}

fn btn_layout(b: Btn, w: f32, h: f32, s: &Settings) -> (Vec2, f32) {
    s.layout.center_radius(b, w, h, s.touch_scale)
}

pub fn spawn_touch_ui(mut commands: Commands, g: Res<crate::gfx::Gfx>) {
    let _ = &g;
    commands
        .spawn((
            TouchUiRoot,
            Node { position_type: PositionType::Absolute, width: percent(100.0), height: percent(100.0), ..default() },
            GlobalZIndex(5),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            for (id, label) in [
                (Btn::Fire, "FIRE"),
                (Btn::Alt, "AIM"),
                (Btn::Jump, "JUMP"),
                (Btn::Slide, "SLIDE"),
                (Btn::Dash, "DASH"),
                (Btn::Kick, "KICK"),
                (Btn::HookL, "HOOK L"),
                (Btn::HookR, "HOOK R"),
                (Btn::Item, "ITEM"),
                (Btn::Reload, "RELOAD"),
                (Btn::Pause, "II"),
            ] {
                p.spawn((
                    TouchBtn { id, label },
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(10),
                        height: px(10),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(3)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)),
                    BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.55)),
                    Pickable::IGNORE,
                ))
                .with_child(crate::gfx::RichLabel::new(label, 20.0, Color::srgba(1.0, 1.0, 1.0, 0.95)).bundle());
            }
            p.spawn((
                StickBase,
                Node { position_type: PositionType::Absolute, width: px(150), height: px(150), border: UiRect::all(px(3)), border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08)),
                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.4)),
                Pickable::IGNORE,
            ));
            p.spawn((
                StickKnob,
                Node { position_type: PositionType::Absolute, width: px(64), height: px(64), border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.35)),
                Pickable::IGNORE,
            ));
        });
}

pub fn ui_scale_system(window: Single<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let s = (window.height() / DESIGN_H).max(0.3);
    if (scale.0 - s).abs() > 0.001 {
        scale.0 = s;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn touch_ui_layout(
    window: Single<&Window, With<PrimaryWindow>>,
    mode: Res<TouchMode>,
    state: Res<GameState_>,
    settings: Res<Settings>,
    ts: Res<TouchState>,
    menu: Res<crate::menu::Menu>,
    edit: Res<LayoutEdit>,
    mut root: Query<&mut Visibility, With<TouchUiRoot>>,
    mut btns: Query<(&TouchBtn, &mut Node, &mut BackgroundColor, &mut BorderColor), (Without<StickBase>, Without<StickKnob>)>,
    mut base: Query<&mut Node, (With<StickBase>, Without<StickKnob>)>,
    mut knob: Query<&mut Node, (With<StickKnob>, Without<StickBase>)>,
) {
    let h = DESIGN_H;
    let w = window.width() / (window.height() / DESIGN_H).max(0.3);
    let editing = menu.view == crate::menu::View::Layout;
    let show = (mode.0 && state.0 == GameState::Playing) || editing;
    for mut v in &mut root {
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
    }
    if !show {
        return;
    }
    for (b, mut n, mut bg, mut bc) in &mut btns {
        let (c, r) = btn_layout(b.id, w, h, &settings);
        n.left = px(c.x - r);
        n.top = px(c.y - r);
        n.width = px(r * 2.0);
        n.height = px(r * 2.0);
        *bg = BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if ts.held[idx(b.id)] { 0.38 } else { 0.14 }));
        let sel = editing && edit.selected == Some(b.id);
        *bc = BorderColor::all(if sel { Color::srgb(1.0, 0.7, 0.2) } else { Color::srgba(1.0, 1.0, 1.0, 0.55) });
        if editing {
            *bg = BackgroundColor(if sel { Color::srgba(1.0, 0.6, 0.15, 0.35) } else { Color::srgba(1.0, 1.0, 1.0, 0.2) });
        }
    }
    let origin = if ts.stick_id.is_some() { ts.stick_origin } else { Vec2::new(170.0, h - 170.0) };
    for mut n in &mut base {
        n.left = px(origin.x - 75.0 * settings.stick_size);
        n.top = px(origin.y - 75.0 * settings.stick_size);
        n.width = px(150.0 * settings.stick_size);
        n.height = px(150.0 * settings.stick_size);
    }
    for mut n in &mut knob {
        let k = origin + ts.stick_vec * 55.0 * settings.stick_size;
        n.left = px(k.x - 32.0);
        n.top = px(k.y - 32.0);
    }
}

/// Mirror of the state resource so UI systems do not need `State<GameState>` generics everywhere.
#[derive(Resource)]
pub struct GameState_(pub GameState);

pub fn mirror_state(state: Res<State<GameState>>, mut m: ResMut<GameState_>) {
    if m.0 != *state.get() {
        m.0 = *state.get();
    }
}

#[allow(clippy::too_many_arguments)]
pub fn gather_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    touches: Res<Touches>,
    settings: Res<Settings>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut touch_mode: ResMut<TouchMode>,
    mut ts: ResMut<TouchState>,
    mut input: ResMut<PlayerInput>,
    state: Res<State<GameState>>,
) {
    let mut i = PlayerInput::default();
    let playing = *state.get() == GameState::Playing;
    let b = &settings.bindings;
    let down = |a: Action| b.pressed(a, &keys, &mouse);
    let jp = |a: Action| b.just_pressed(a, &keys, &mouse);

    if playing {
        let mut mv = Vec2::ZERO;
        if down(Action::Forward) || keys.pressed(KeyCode::ArrowUp) { mv.y += 1.0; }
        if down(Action::Back) || keys.pressed(KeyCode::ArrowDown) { mv.y -= 1.0; }
        if down(Action::Right) || keys.pressed(KeyCode::ArrowRight) { mv.x += 1.0; }
        if down(Action::Left) || keys.pressed(KeyCode::ArrowLeft) { mv.x -= 1.0; }
        i.mv = mv;
        i.jump_pressed = jp(Action::Jump);
        i.jump_held = down(Action::Jump);
        i.slide_held = down(Action::Slide);
        i.slide_pressed = jp(Action::Slide);
        i.dash_pressed = jp(Action::Dash);
        i.fire_held = down(Action::Fire);
        i.fire_pressed = jp(Action::Fire);
        i.alt_pressed = jp(Action::Alt);
        i.alt_held = down(Action::Alt);
        i.reload_pressed = jp(Action::Reload);
        i.hook_l_pressed = jp(Action::HookL);
        i.hook_l_held = down(Action::HookL);
        i.hook_r_pressed = jp(Action::HookR);
        i.hook_r_held = down(Action::HookR);
        i.kick_pressed = jp(Action::Kick);
        i.item_pressed = jp(Action::Item);
        i.view_pressed = jp(Action::View);
        i.look = motion.delta * 0.0022 * settings.sens;
    }
    i.pause_pressed = keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyP);

    // --- touch
    if touches.iter().next().is_some() && !touch_mode.0 {
        touch_mode.0 = true;
    }
    ts.pressed = [false; NB];
    ts.held = [false; NB];
    let scale = (window.height() / DESIGN_H).max(0.3);
    let w = window.width() / scale;
    let h = DESIGN_H;
    let mut stick_seen = false;
    let mut stick_vec = Vec2::ZERO;
    for t in touches.iter() {
        let sp = t.start_position() / scale;
        let p = t.position() / scale;
        let on_btn = BTNS
            .into_iter()
            .find(|b| {
                let (c, r) = btn_layout(*b, w, h, &settings);
                sp.distance(c) <= r * 1.18
            });
        if !playing {
            continue;
        }
        if let Some(b) = on_btn {
            ts.held[idx(b)] = true;
            if touches.just_pressed(t.id()) {
                ts.pressed[idx(b)] = true;
            }
        } else if sp.x < w * 0.42 {
            if ts.stick_id.is_none() || ts.stick_id == Some(t.id()) {
                if ts.stick_id.is_none() {
                    ts.stick_origin = sp;
                }
                ts.stick_id = Some(t.id());
                stick_seen = true;
                let d = (p - ts.stick_origin) / (75.0 * settings.stick_size);
                if settings.stick_slide && d.length() > 1.5 {
                    i.slide_held = true;
                }
                stick_vec = d.clamp_length_max(1.0);
            }
        } else {
            i.look += t.delta() * 0.0042 * settings.sens * settings.look_speed;
        }
    }
    if !stick_seen {
        ts.stick_id = None;
    }
    ts.stick_vec = stick_vec;
    if ts.stick_id.is_some() {
        let m = Vec2::new(stick_vec.x, -stick_vec.y);
        let dead = if m.length() < 0.15 { Vec2::ZERO } else { m };
        i.mv = (i.mv + dead).clamp_length_max(1.0);
    }
    let hd = |b: Btn| ts.held[idx(b)];
    let pr = |b: Btn| ts.pressed[idx(b)];
    i.jump_held |= hd(Btn::Jump);
    i.jump_pressed |= pr(Btn::Jump);
    i.slide_held |= hd(Btn::Slide);
    i.slide_pressed |= pr(Btn::Slide);
    i.dash_pressed |= pr(Btn::Dash);
    i.fire_held |= hd(Btn::Fire);
    i.fire_pressed |= pr(Btn::Fire);
    i.alt_pressed |= pr(Btn::Alt);
    i.alt_held |= hd(Btn::Alt);
    i.reload_pressed |= pr(Btn::Reload);
    i.hook_l_held |= hd(Btn::HookL);
    i.hook_l_pressed |= pr(Btn::HookL);
    i.hook_r_held |= hd(Btn::HookR);
    i.hook_r_pressed |= pr(Btn::HookR);
    i.kick_pressed |= pr(Btn::Kick);
    i.item_pressed |= pr(Btn::Item);
    i.pause_pressed |= pr(Btn::Pause);
    *input = i;
}

/// Hide + lock the mouse while playing on desktop.
pub fn cursor_grab(state: Res<State<GameState>>, touch: Res<TouchMode>, mut q: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    let Ok(mut c) = q.single_mut() else { return };
    let lock = *state.get() == GameState::Playing && !touch.0;
    let (vis, mode) = if lock { (false, CursorGrabMode::Locked) } else { (true, CursorGrabMode::None) };
    if c.visible != vis || c.grab_mode != mode {
        c.visible = vis;
        c.grab_mode = mode;
    }
}

/// Drag a button with finger/mouse to move it; tap to select it (size buttons are in the panel).
pub fn layout_editor(
    menu: Res<crate::menu::Menu>,
    window: Single<&Window, With<PrimaryWindow>>,
    touches: Res<Touches>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut settings: ResMut<Settings>,
    mut edit: ResMut<LayoutEdit>,
) {
    if menu.view != crate::menu::View::Layout {
        edit.drag_offset = None;
        edit.was_down = false;
        return;
    }
    let scale = (window.height() / DESIGN_H).max(0.3);
    let (w, h) = (window.width() / scale, DESIGN_H);
    let (pos, down) = if let Some(t) = touches.iter().next() {
        (Some(t.position() / scale), true)
    } else {
        (window.cursor_position().map(|p| p / scale), mouse.pressed(MouseButton::Left))
    };
    let Some(p) = pos else { return };
    // the settings panel lives at the top centre: ignore presses there
    if p.y < 110.0 && (p.x - w * 0.5).abs() < 360.0 {
        edit.was_down = down;
        return;
    }
    if down && !edit.was_down {
        let mut best: Option<(f32, Btn)> = None;
        for b in BTNS {
            let (c, r) = settings.layout.center_radius(b, w, h, settings.touch_scale);
            let d = c.distance(p);
            if d <= r * 1.25 && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, b));
            }
        }
        if let Some((_, b)) = best {
            let (c, _) = settings.layout.center_radius(b, w, h, settings.touch_scale);
            edit.selected = Some(b);
            edit.drag_offset = Some(c - p);
        }
    }
    if down && let (Some(b), Some(off)) = (edit.selected, edit.drag_offset) {
        let (_, r) = settings.layout.center_radius(b, w, h, settings.touch_scale);
        let c = (p + off).clamp(Vec2::new(r, r), Vec2::new(w - r, h - r));
        let np = Vec2::new(c.x / w, c.y / h);
        if settings.layout.pos[b.idx()] != np {
            settings.layout.pos[b.idx()] = np;
        }
    }
    if !down {
        edit.drag_offset = None;
    }
    edit.was_down = down;
}
