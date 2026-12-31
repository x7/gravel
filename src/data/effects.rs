use super::ids;
use crate::version::rules;

ids! { u8;
    SPEED = 1, SLOWNESS = 2, HASTE = 3, MINING_FATIGUE = 4, STRENGTH = 5, INSTANT_HEALTH = 6,
    INSTANT_DAMAGE = 7, JUMP_BOOST = 8, NAUSEA = 9, REGENERATION = 10, RESISTANCE = 11,
    FIRE_RESISTANCE = 12, WATER_BREATHING = 13, INVISIBILITY = 14, BLINDNESS = 15, NIGHT_VISION = 16,
    HUNGER = 17, WEAKNESS = 18, POISON = 19, WITHER = 20, HEALTH_BOOST = 21, ABSORPTION = 22,
    SATURATION = 23,
}

const NAMES: [&str; 23] = [
    "speed",
    "slowness",
    "haste",
    "mining_fatigue",
    "strength",
    "instant_health",
    "instant_damage",
    "jump_boost",
    "nausea",
    "regeneration",
    "resistance",
    "fire_resistance",
    "water_breathing",
    "invisibility",
    "blindness",
    "night_vision",
    "hunger",
    "weakness",
    "poison",
    "wither",
    "health_boost",
    "absorption",
    "saturation",
];

const COLORS: [u32; 23] = [
    8171462, 5926017, 14270531, 4866583, 9643043, 16262179, 4393481, 2293580, 5578058, 13458603, 10044730, 14981690,
    3035801, 8356754, 2039587, 2039713, 5797459, 4738376, 5149489, 3484199, 16284963, 2445989, 16262179,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    pub id: u8,
    pub amplifier: u8,
    pub duration: i32,
    pub particles: bool,
}

impl Effect {
    pub fn new(id: u8, amplifier: u8, duration: i32) -> Self {
        Effect {
            id,
            amplifier,
            duration,
            particles: true,
        }
    }
}

pub fn exists(id: u8) -> bool {
    (1..=rules().last_effect).contains(&id)
}

pub fn is_instant(id: u8) -> bool {
    matches!(id, INSTANT_HEALTH | INSTANT_DAMAGE | SATURATION)
}

pub fn find(name: &str) -> Option<u8> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    if let Ok(id) = name.parse::<u8>() {
        return exists(id).then_some(id);
    }

    all_names().position(|known| known == name).map(|idx| idx as u8 + 1)
}

pub fn name(id: u8) -> &'static str {
    NAMES[id as usize - 1]
}

pub fn all_names() -> impl Iterator<Item = &'static str> {
    NAMES.iter().copied().take(rules().last_effect as usize)
}

pub fn mixed_color(effects: impl Iterator<Item = Effect>) -> i32 {
    let (mut red, mut green, mut blue, mut total) = (0, 0, 0, 0);
    for effect in effects.filter(|effect| effect.particles) {
        let (color, weight) = (COLORS[effect.id as usize - 1], effect.amplifier as u32 + 1);
        red += (color >> 16 & 255) * weight;
        green += (color >> 8 & 255) * weight;
        blue += (color & 255) * weight;
        total += weight;
    }

    if total == 0 {
        return 0;
    }

    (((red / total) << 16) | ((green / total) << 8) | (blue / total)) as i32
}

pub fn from_potion(damage: i16) -> Vec<Effect> {
    let (long, strong, splash) = (damage & 0x40 != 0, damage & 0x20 != 0, damage & 0x4000 != 0);
    let (id, seconds) = match damage & 15 {
        1 => (REGENERATION, 45),
        2 => (SPEED, 180),
        3 => (FIRE_RESISTANCE, 180),
        4 => (POISON, 45),
        5 => (INSTANT_HEALTH, 0),
        6 => (NIGHT_VISION, 180),
        8 => (WEAKNESS, 90),
        9 => (STRENGTH, 180),
        10 => (SLOWNESS, 90),
        11 => (JUMP_BOOST, 180),
        12 => (INSTANT_DAMAGE, 0),
        13 => (WATER_BREATHING, 180),
        14 => (INVISIBILITY, 180),
        _ => return Vec::new(),
    };

    let mut ticks = seconds * 20;
    if long {
        ticks = ticks * 8 / 3;
    }

    if strong {
        ticks /= 2;
    }

    if splash {
        ticks = ticks * 3 / 4;
    }

    vec![Effect::new(id, strong as u8, ticks.max(1))]
}
