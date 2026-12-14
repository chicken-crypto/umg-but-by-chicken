//! Re-bindable keyboard / mouse controls and the editable touch-button layout.
use crate::settings::Lang;
use crate::util::t;
use bevy::input::ButtonInput;
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Action {
    Forward,
    Back,
    Left,
    Right,
    Jump,
    Slide,
    Dash,
    Fire,
    Alt,
    HookL,
    HookR,
    Kick,
    Item,
    View,
    Reload,
}

pub const ACTIONS: [Action; 15] = [
    Action::Forward,
    Action::Back,
    Action::Left,
    Action::Right,
    Action::Jump,
    Action::Slide,
    Action::Dash,
    Action::Fire,
    Action::Alt,
    Action::HookL,
    Action::HookR,
    Action::Kick,
    Action::Item,
    Action::View,
    Action::Reload,
];

impl Action {
    pub fn idx(self) -> usize {
        ACTIONS.iter().position(|a| *a == self).unwrap_or(0)
    }
    pub fn id(self) -> &'static str {
        match self {
            Action::Forward => "forward",
            Action::Back => "back",
            Action::Left => "left",
            Action::Right => "right",
            Action::Jump => "jump",
            Action::Slide => "slide",
            Action::Dash => "dash",
            Action::Fire => "fire",
            Action::Alt => "alt",
            Action::HookL => "hookl",
            Action::HookR => "hookr",
            Action::Kick => "kick",
            Action::Item => "item",
            Action::View => "view",
            Action::Reload => "reload",
        }
    }
    pub fn name(self, l: Lang) -> &'static str {
        match self {
            Action::Forward => t(l, "Forward", "Вперёд"),
            Action::Back => t(l, "Back", "Назад"),
            Action::Left => t(l, "Left", "Влево"),
            Action::Right => t(l, "Right", "Вправо"),
            Action::Jump => t(l, "Jump", "Прыжок"),
            Action::Slide => t(l, "Slide / crouch", "Слайд / присесть"),
            Action::Dash => t(l, "Dash", "Рывок"),
            Action::Fire => t(l, "Fire", "Огонь"),
            Action::Alt => t(l, "Aim", "Прицел"),
            Action::HookL => t(l, "Hook left", "Левый крюк"),
            Action::HookR => t(l, "Hook right", "Правый крюк"),
            Action::Kick => t(l, "Kick", "Удар ногой"),
            Action::Item => t(l, "Item", "Предмет"),
            Action::View => t(l, "Camera view", "Вид камеры"),
            Action::Reload => t(l, "Reload", "Перезарядка"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Binding {
    Key(KeyCode),
    Mouse(MouseButton),
}

macro_rules! key_table {
    ($($k:ident),* $(,)?) => { &[$((stringify!($k), KeyCode::$k)),*] };
}

const KEYS: &[(&str, KeyCode)] = key_table![
    KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    Space, ShiftLeft, ShiftRight, ControlLeft, ControlRight, AltLeft, AltRight, Tab, Enter, Backspace, CapsLock,
    ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
    Comma, Period, Slash, Semicolon, Quote, BracketLeft, BracketRight, Minus, Equal, Backslash, Backquote,
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
];

impl Binding {
    pub fn to_str(self) -> String {
        match self {
            Binding::Key(k) => KEYS.iter().find(|(_, c)| *c == k).map(|(n, _)| format!("K:{n}")).unwrap_or_default(),
            Binding::Mouse(m) => format!(
                "M:{}",
                match m {
                    MouseButton::Left => "Left",
                    MouseButton::Right => "Right",
                    MouseButton::Middle => "Middle",
                    MouseButton::Back => "Back",
                    MouseButton::Forward => "Forward",
                    _ => "Left",
                }
            ),
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        if let Some(n) = s.strip_prefix("K:") {
            return KEYS.iter().find(|(name, _)| *name == n).map(|(_, c)| Binding::Key(*c));
        }
        match s.strip_prefix("M:")? {
            "Left" => Some(Binding::Mouse(MouseButton::Left)),
            "Right" => Some(Binding::Mouse(MouseButton::Right)),
            "Middle" => Some(Binding::Mouse(MouseButton::Middle)),
            "Back" => Some(Binding::Mouse(MouseButton::Back)),
            "Forward" => Some(Binding::Mouse(MouseButton::Forward)),
            _ => None,
        }
    }
    /// Short human readable name.
    pub fn label(self) -> String {
        match self {
            Binding::Mouse(m) => match m {
                MouseButton::Left => "LMB".into(),
                MouseButton::Right => "RMB".into(),
                MouseButton::Middle => "MMB".into(),
                MouseButton::Back => "M4".into(),
                _ => "M5".into(),
            },
            Binding::Key(k) => {
                let n = KEYS.iter().find(|(_, c)| *c == k).map(|(n, _)| *n).unwrap_or("?");
                if let Some(x) = n.strip_prefix("Key") {
                    x.to_string()
                } else if let Some(x) = n.strip_prefix("Digit") {
                    x.to_string()
                } else if let Some(x) = n.strip_prefix("Numpad") {
                    format!("Num{x}")
                } else {
                    match n {
                        "ShiftLeft" => "L Shift".into(),
                        "ShiftRight" => "R Shift".into(),
                        "ControlLeft" => "L Ctrl".into(),
                        "ControlRight" => "R Ctrl".into(),
                        "AltLeft" => "L Alt".into(),
                        "AltRight" => "R Alt".into(),
                        "ArrowUp" => "Up".into(),
                        "ArrowDown" => "Down".into(),
                        "ArrowLeft" => "Left".into(),
                        "ArrowRight" => "Right".into(),
                        other => other.to_string(),
                    }
                }
            }
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Bindings(pub [Binding; 15]);

impl Default for Bindings {
    fn default() -> Self {
        use Binding::*;
        Self([
            Key(KeyCode::KeyW),
            Key(KeyCode::KeyS),
            Key(KeyCode::KeyA),
            Key(KeyCode::KeyD),
            Key(KeyCode::Space),
            Key(KeyCode::ControlLeft),
            Key(KeyCode::ShiftLeft),
            Mouse(MouseButton::Left),
            Mouse(MouseButton::Right),
            Key(KeyCode::KeyQ),
            Key(KeyCode::KeyE),
            Key(KeyCode::KeyF),
            Key(KeyCode::KeyX),
            Key(KeyCode::KeyV),
            Key(KeyCode::KeyR),
        ])
    }
}

impl Bindings {
    pub fn get(&self, a: Action) -> Binding {
        self.0[a.idx()]
    }
    /// Assign; if another action already uses this binding the two swap, so no action is ever left unbound.
    pub fn set(&mut self, a: Action, b: Binding) {
        let old = self.0[a.idx()];
        for other in ACTIONS {
            if other != a && self.0[other.idx()] == b {
                self.0[other.idx()] = old;
            }
        }
        self.0[a.idx()] = b;
    }
    pub fn pressed(&self, a: Action, k: &ButtonInput<KeyCode>, m: &ButtonInput<MouseButton>) -> bool {
        match self.get(a) {
            Binding::Key(c) => k.pressed(c),
            Binding::Mouse(b) => m.pressed(b),
        }
    }
    pub fn just_pressed(&self, a: Action, k: &ButtonInput<KeyCode>, m: &ButtonInput<MouseButton>) -> bool {
        match self.get(a) {
            Binding::Key(c) => k.just_pressed(c),
            Binding::Mouse(b) => m.just_pressed(b),
        }
    }
    pub fn lines(&self) -> String {
        ACTIONS.iter().map(|a| format!("bind.{}={}\n", a.id(), self.get(*a).to_str())).collect()
    }
    pub fn parse_line(&mut self, key: &str, val: &str) {
        if let Some(id) = key.strip_prefix("bind.")
            && let Some(a) = ACTIONS.iter().find(|a| a.id() == id)
            && let Some(b) = Binding::parse(val)
        {
            self.0[a.idx()] = b;
        }
    }
}

// ---------------------------------------------------------------- touch ----

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Btn {
    Fire,
    Alt,
    Jump,
    Slide,
    Dash,
    HookL,
    HookR,
    Kick,
    Pause,
    Item,
    Reload,
}

pub const NB: usize = 11;
pub const BTNS: [Btn; NB] = [Btn::Fire, Btn::Alt, Btn::Jump, Btn::Slide, Btn::Dash, Btn::HookL, Btn::HookR, Btn::Kick, Btn::Pause, Btn::Item, Btn::Reload];

impl Btn {
    pub fn idx(self) -> usize {
        self as usize
    }
    pub fn id(self) -> &'static str {
        match self {
            Btn::Fire => "fire",
            Btn::Alt => "alt",
            Btn::Jump => "jump",
            Btn::Slide => "slide",
            Btn::Dash => "dash",
            Btn::HookL => "hookl",
            Btn::HookR => "hookr",
            Btn::Kick => "kick",
            Btn::Pause => "pause",
            Btn::Item => "item",
            Btn::Reload => "reload",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Btn::Fire => "FIRE",
            Btn::Alt => "AIM",
            Btn::Jump => "JUMP",
            Btn::Slide => "SLIDE",
            Btn::Dash => "DASH",
            Btn::HookL => "HOOK L",
            Btn::HookR => "HOOK R",
            Btn::Kick => "KICK",
            Btn::Pause => "II",
            Btn::Item => "ITEM",
            Btn::Reload => "RELOAD",
        }
    }
    /// Default radius in design units (design space is 720 high).
    pub fn base_radius(self) -> f32 {
        match self {
            Btn::Fire => 78.0,
            Btn::Alt => 50.0,
            Btn::Jump => 66.0,
            Btn::Slide => 50.0,
            Btn::Dash => 46.0,
            Btn::Kick => 44.0,
            Btn::HookL | Btn::HookR => 40.0,
            Btn::Item => 34.0,
            Btn::Reload => 44.0,
            Btn::Pause => 32.0,
        }
    }
    /// Default centre as a fraction of the screen (x from left, y from top).
    fn default_pos(self) -> Vec2 {
        let (w, h) = (1280.0, 720.0);
        let (rx, by) = match self {
            Btn::Fire => (110.0, 230.0),
            Btn::Alt => (118.0, 390.0),
            Btn::Jump => (265.0, 120.0),
            Btn::Slide => (278.0, 275.0),
            Btn::Dash => (415.0, 250.0),
            Btn::Kick => (415.0, 110.0),
            Btn::HookL => (265.0, 420.0),
            Btn::HookR => (385.0, 385.0),
            Btn::Item => (60.0, 520.0),
            Btn::Reload => (545.0, 130.0),
            Btn::Pause => (50.0, 0.0),
        };
        if self == Btn::Pause { Vec2::new((w - rx) / w, 50.0 / h) } else { Vec2::new((w - rx) / w, (h - by) / h) }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct TouchLayout {
    pub pos: [Vec2; NB],
    pub scale: [f32; NB],
}

impl Default for TouchLayout {
    fn default() -> Self {
        let mut pos = [Vec2::ZERO; NB];
        for b in BTNS {
            pos[b.idx()] = b.default_pos();
        }
        Self { pos, scale: [1.0; NB] }
    }
}

impl TouchLayout {
    pub fn lines(&self) -> String {
        BTNS.iter().map(|b| format!("tl.{}={:.4},{:.4},{:.2}\n", b.id(), self.pos[b.idx()].x, self.pos[b.idx()].y, self.scale[b.idx()])).collect()
    }
    pub fn parse_line(&mut self, key: &str, val: &str) {
        let Some(id) = key.strip_prefix("tl.") else { return };
        let Some(b) = BTNS.iter().find(|b| b.id() == id) else { return };
        let v: Vec<f32> = val.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if v.len() == 3 && v.iter().all(|x| x.is_finite()) {
            self.pos[b.idx()] = Vec2::new(v[0].clamp(0.03, 0.97), v[1].clamp(0.05, 0.95));
            self.scale[b.idx()] = v[2].clamp(0.5, 2.0);
        }
    }
    pub fn center_radius(&self, b: Btn, w: f32, h: f32, global: f32) -> (Vec2, f32) {
        (Vec2::new(self.pos[b.idx()].x * w, self.pos[b.idx()].y * h), b.base_radius() * self.scale[b.idx()] * global)
    }
}
