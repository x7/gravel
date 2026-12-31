use crate::data::effects;
use crate::random::Random;

pub type Bite = (u8, u8, i32);

pub struct Strike {
    pub weapon: f32,
    pub strength: i32,
    pub weakness: i32,
    pub sharpness: i32,
    pub fitting: i32,
    pub critical: bool,
}

pub struct Fight {
    pub strike: fn(&Strike, &mut Random) -> (f32, f32),
    pub whole_hearts: bool,
    pub hurt_zombies_rage: bool,
    pub regeneration_every: i32,
    pub instant_health: f32,
    pub healing_tires: f32,
    pub golden_apple: &'static [Bite],
    pub enchanted_apple: &'static [Bite],
}

pub const MODERN: Fight = Fight {
    strike: modern_strike,
    whole_hearts: false,
    hurt_zombies_rage: false,
    regeneration_every: 50,
    instant_health: 4.0,
    healing_tires: 3.0,
    golden_apple: &[(effects::REGENERATION, 1, 100), (effects::ABSORPTION, 0, 2400)],
    enchanted_apple: &[
        (effects::REGENERATION, 4, 600),
        (effects::RESISTANCE, 0, 6000),
        (effects::FIRE_RESISTANCE, 0, 6000),
        (effects::ABSORPTION, 0, 2400),
    ],
};

fn modern_strike(strike: &Strike, _random: &mut Random) -> (f32, f32) {
    let base = (1.0 + strike.weapon - strike.weakness as f32 * 0.5).max(0.0);
    let damage = base * (1.0 + strike.strength as f32 * 1.3) * [1.0, 1.5][strike.critical as usize];

    (damage, strike.sharpness as f32 * 1.25 + strike.fitting as f32 * 2.5)
}
