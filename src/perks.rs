//! Between-wave upgrades ("perks") and the stat block they modify.
use crate::settings::Lang;
use crate::util::t;
use bevy::prelude::*;

#[derive(Resource, Clone)]
pub struct Perks {
    pub run: f32,
    pub hp_add: f32,
    pub air: u32,
    pub rate: f32,
    pub kick: f32,
    pub hook: f32,
    pub pyro: f32,
    pub mag: u32,
    pub shield: u32,
    pub boom_shots: u32,
    pub lives: u32,
    pub slowmo: u32,
    pub nukes: u32,
    pub vampire: bool,
    pub giga_kick: bool,
    pub chain: bool,
    pub owned: Vec<PerkId>,
}

impl Default for Perks {
    fn default() -> Self {
        Self {
            run: 1.0,
            hp_add: 0.0,
            air: 1,
            rate: 1.0,
            kick: 1.0,
            hook: 1.0,
            pyro: 1.0,
            mag: 0,
            shield: 0,
            boom_shots: 0,
            lives: 0,
            slowmo: 0,
            nukes: 0,
            vampire: false,
            giga_kick: false,
            chain: false,
            owned: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PerkId {
    Sprinter,
    Bunny,
    Tank,
    Vampire,
    Trigger,
    Boots,
    Rope,
    Pyro,
    Mag,
    Shield,
    Boom,
    Life,
    Slowmo,
    Nuke,
    GigaKick,
    Chain,
}

pub const ALL: [PerkId; 16] = [
    PerkId::Sprinter,
    PerkId::Bunny,
    PerkId::Tank,
    PerkId::Vampire,
    PerkId::Trigger,
    PerkId::Boots,
    PerkId::Rope,
    PerkId::Pyro,
    PerkId::Mag,
    PerkId::Shield,
    PerkId::Boom,
    PerkId::Life,
    PerkId::Slowmo,
    PerkId::Nuke,
    PerkId::GigaKick,
    PerkId::Chain,
];

impl PerkId {
    pub fn info(self, l: Lang) -> (&'static str, &'static str, u32) {
        match self {
            PerkId::Sprinter => (t(l, "Sprinter", "Спринтер"), t(l, "+15% run speed", "+15% к скорости бега"), 1),
            PerkId::Bunny => (t(l, "Bunny legs", "Кроличьи ноги"), t(l, "+1 air jump", "+1 прыжок в воздухе"), 2),
            PerkId::Tank => (t(l, "Thick skin", "Толстая кожа"), t(l, "+30 max health", "+30 к максимуму здоровья"), 1),
            PerkId::Vampire => (t(l, "Vampire", "Вампир"), t(l, "every kill heals 6", "каждое убийство лечит на 6"), 2),
            PerkId::Trigger => (t(l, "Hair trigger", "Лёгкий спуск"), t(l, "+30% fire rate", "+30% к скорострельности"), 1),
            PerkId::Boots => (t(l, "Steel boots", "Стальные ботинки"), t(l, "kicks hit 40% harder", "удары ногой сильнее на 40%"), 1),
            PerkId::Rope => (t(l, "Long rope", "Длинный трос"), t(l, "hooks reach 50% further", "крюк дальше на 50%"), 1),
            PerkId::Pyro => (t(l, "Pyromaniac", "Пироман"), t(l, "explosions 40% bigger", "взрывы больше на 40%"), 2),
            PerkId::Mag => (t(l, "Extended mag", "Расширенный магазин"), t(l, "+15 rounds per magazine", "+15 патронов в магазине"), 2),
            PerkId::Shield => (t(l, "Bubble shield", "Пузырь-щит"), t(l, "blocks the next 3 hits", "блокирует 3 удара"), 2),
            PerkId::Boom => (t(l, "Boom rounds", "Взрывные патроны"), t(l, "next 40 shots explode", "следующие 40 выстрелов взрываются"), 3),
            PerkId::Life => (t(l, "Extra life", "Доп. жизнь"), t(l, "come back once at full health", "вернись один раз с полным HP"), 3),
            PerkId::Slowmo => (t(l, "Bullet time", "Замедление времени"), t(l, "3 uses: slow time 4 s", "3 раза: время замедляется на 4 с"), 2),
            PerkId::Nuke => (t(l, "Pocket nuke", "Карманная бомба"), t(l, "1 use: blow up everything around", "1 раз: взрыв вокруг тебя"), 3),
            PerkId::GigaKick => (t(l, "Giga kick", "Гига-удар"), t(l, "every kick explodes", "каждый удар ногой взрывается"), 3),
            PerkId::Chain => (t(l, "Chain lightning", "Цепная молния"), t(l, "every shot arcs to 2 more enemies", "выстрел бьёт ещё двоих"), 3),
        }
    }

    pub fn apply(self, p: &mut Perks) {
        match self {
            PerkId::Sprinter => p.run *= 1.15,
            PerkId::Bunny => p.air += 1,
            PerkId::Tank => p.hp_add += 30.0,
            PerkId::Vampire => p.vampire = true,
            PerkId::Trigger => p.rate *= 1.3,
            PerkId::Boots => p.kick *= 1.4,
            PerkId::Rope => p.hook *= 1.5,
            PerkId::Pyro => p.pyro *= 1.4,
            PerkId::Mag => p.mag += 15,
            PerkId::Shield => p.shield += 3,
            PerkId::Boom => p.boom_shots += 40,
            PerkId::Life => p.lives += 1,
            PerkId::Slowmo => p.slowmo += 3,
            PerkId::Nuke => p.nukes += 1,
            PerkId::GigaKick => p.giga_kick = true,
            PerkId::Chain => p.chain = true,
        }
        p.owned.push(self);
    }
}
