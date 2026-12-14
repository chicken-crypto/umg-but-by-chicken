//! Persistent progress: coins, weapon skins and achievements (mirrors the original game's menus).
use crate::settings::{Lang, UiFont};
use crate::util::t;
use bevy::prelude::*;

#[derive(Resource, Default, Clone)]
pub struct Progress {
    pub coins: u32,
    pub owned: u32,
    pub equipped: usize,
    pub ach: u32,
    pub tutorial_done: bool,
}

pub struct SkinDef {
    pub id: &'static str,
    pub name: (&'static str, &'static str),
    pub desc: (&'static str, &'static str),
    pub color: [f32; 3],
}

pub const SKINS: [SkinDef; 8] = [
    SkinDef { id: "classic", name: ("classic", "классика"), desc: ("AK-47 Jormungandr", "АК-47 Ёрмунганд"), color: [1.0, 1.0, 1.0] },
    SkinDef { id: "mint", name: ("margy mint", "мятный"), desc: ("mint finish", "мятная отделка"), color: [0.55, 1.2, 0.85] },
    SkinDef { id: "gold", name: ("golden blox", "золотой"), desc: ("24k gold finish", "золото 24 карата"), color: [1.9, 1.45, 0.35] },
    SkinDef { id: "cyber", name: ("hyper rail", "кибер"), desc: ("cyan neon tint", "бирюзовый неон"), color: [0.4, 1.3, 1.9] },
    SkinDef { id: "void", name: ("void cannon", "бездна"), desc: ("dark-matter black", "тёмная материя"), color: [0.25, 0.2, 0.4] },
    SkinDef { id: "foam", name: ("foam dart", "поролон"), desc: ("bright orange foam", "ярко-оранжевый"), color: [1.9, 0.8, 0.25] },
    SkinDef { id: "zapper", name: ("8-bit zapper", "8-бит"), desc: ("retro red lightgun", "ретро красный"), color: [1.9, 0.35, 0.35] },
    SkinDef { id: "rainbow", name: ("UNTITLED!!", "UNTITLED!!"), desc: ("chaotic rgb", "хаотичный RGB"), color: [1.0, 1.0, 1.0] },
];

pub const ROLL_COST: u32 = 20;

pub fn skin_color(id: usize, t: f32) -> Color {
    if id == 7 {
        let h = (t * 80.0) % 360.0;
        return Color::hsl(h, 0.9, 0.62);
    }
    let c = SKINS[id.min(7)].color;
    Color::linear_rgb(c[0], c[1], c[2])
}

pub struct AchDef {
    pub id: u32,
    pub name: (&'static str, &'static str),
    pub desc: (&'static str, &'static str),
}

pub const ACHS: [AchDef; 12] = [
    AchDef { id: 0, name: ("oof", "оуф"), desc: ("die for the first time", "умри в первый раз") },
    AchDef { id: 1, name: ("survivor", "выживший"), desc: ("reach wave 10", "дойди до 10 волны") },
    AchDef { id: 2, name: ("UNTITLED!!", "UNTITLED!!"), desc: ("reach the top style rank", "достигни высшего ранга стиля") },
    AchDef { id: 3, name: ("piggy bank", "копилка"), desc: ("have 100 coins", "накопи 100 монет") },
    AchDef { id: 4, name: ("dripped out", "при параде"), desc: ("unlock a weapon skin", "открой скин оружия") },
    AchDef { id: 5, name: ("full arsenal", "полный арсенал"), desc: ("unlock every weapon skin", "открой все скины") },
    AchDef { id: 6, name: ("untouchable", "неуязвимый"), desc: ("clear a wave without getting hit", "пройди волну без урона") },
    AchDef { id: 7, name: ("spider-blox", "паук"), desc: ("swing with two hooks at once", "качайся на двух крюках") },
    AchDef { id: 8, name: ("noob slayer", "убийца босса"), desc: ("defeat the mega noob", "победи босса") },
    AchDef { id: 9, name: ("bunnyhop", "банихоп"), desc: ("chain 10 bunnyhops", "цепочка из 10 банихопов") },
    AchDef { id: 10, name: ("frequent flyer", "частый гость"), desc: ("reach 60 m/s", "разгонись до 60 м/с") },
    AchDef { id: 11, name: ("graduate", "выпускник"), desc: ("finish the tutorial", "пройди обучение") },
];

impl Progress {
    pub fn unlocked(&self, id: u32) -> bool {
        self.ach & (1 << id) != 0
    }
    pub fn owns(&self, skin: usize) -> bool {
        skin == 0 || self.owned & (1 << skin) != 0
    }
    pub fn to_text(&self) -> String {
        format!("coins={}\nowned={}\nequipped={}\nach={}\ntutorial={}\n", self.coins, self.owned, self.equipped, self.ach, self.tutorial_done as u8)
    }
    pub fn from_text(s: &str) -> Self {
        let mut p = Progress::default();
        for l in s.lines() {
            let Some((k, v)) = l.split_once('=') else { continue };
            let n: u32 = v.trim().parse().unwrap_or(0);
            match k.trim() {
                "coins" => p.coins = n.min(1_000_000),
                "owned" => p.owned = n,
                "equipped" => p.equipped = (n as usize).min(7),
                "ach" => p.ach = n,
                "tutorial" => p.tutorial_done = n == 1,
                _ => {}
            }
        }
        if !p.owns(p.equipped) {
            p.equipped = 0;
        }
        p
    }
}

pub fn load() -> Progress {
    crate::settings::read_file("progress.cfg").map(|s| Progress::from_text(&s)).unwrap_or_default()
}

pub fn autosave(p: Res<Progress>) {
    if p.is_changed() && !p.is_added() {
        crate::settings::write_file("progress.cfg", &p.to_text());
    }
}

pub fn skin_name(i: usize, l: Lang) -> &'static str {
    t(l, SKINS[i].name.0, SKINS[i].name.1)
}
pub fn _unused(_: UiFont) {}

/// Unlocks achievements from the live game state and pays out coins.
pub fn achievement_check(
    stats: Res<crate::core::Stats>,
    state: Res<State<crate::core::GameState>>,
    horde: Res<crate::enemy::Horde>,
    pq: Query<&crate::player::Player>,
    mut progress: ResMut<Progress>,
    mut say: MessageWriter<crate::core::Say>,
    settings: Res<crate::settings::Settings>,
    mut paid_wave: Local<u32>,
) {
    let mut earn = |id: u32, progress: &mut Progress| {
        if !progress.unlocked(id) {
            progress.ach |= 1 << id;
            let name = t(settings.lang, ACHS[id as usize].name.0, ACHS[id as usize].name.1);
            say.write(crate::core::Say { text: format!("{}: {}", t(settings.lang, "achievement", "достижение"), name), big: false, color: Color::srgb(1.0, 0.85, 0.3) });
        }
    };
    if *state.get() == crate::core::GameState::Dead {
        earn(0, &mut progress);
    }
    if horde.wave >= 10 {
        earn(1, &mut progress);
    }
    if stats.rank >= 6 {
        earn(2, &mut progress);
    }
    if progress.coins >= 100 {
        earn(3, &mut progress);
    }
    if progress.owned != 0 {
        earn(4, &mut progress);
    }
    if progress.owned.count_ones() >= 7 {
        earn(5, &mut progress);
    }
    if stats.flawless > 0 {
        earn(6, &mut progress);
    }
    if stats.dual_hook {
        earn(7, &mut progress);
    }
    if stats.bosses > 0 {
        earn(8, &mut progress);
    }
    if stats.max_bhop >= 10 {
        earn(9, &mut progress);
    }
    if let Ok(p) = pq.single()
        && p.flat_speed >= 60.0
    {
        earn(10, &mut progress);
    }
    if progress.tutorial_done {
        earn(11, &mut progress);
    }
    // 1 coin per cleared wave number (paid once per wave)
    if horde.wave > *paid_wave && !horde.active && horde.wave > 0 {
        progress.coins += horde.wave;
        *paid_wave = horde.wave;
    }
    if horde.wave == 0 {
        *paid_wave = 0;
    }
}
