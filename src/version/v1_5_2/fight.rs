use crate::data::effects;
use crate::game::fight::{Fight, MODERN, PROTECTION, Strike};
use crate::random::Random;

pub const FIGHT: Fight = Fight {
    armor: MODERN.armor,
    sword_step: MODERN.sword_step,
    criticals: MODERN.criticals,
    leaps_are_critical: MODERN.leaps_are_critical,
    sprint_push: MODERN.sprint_push,
    easy: MODERN.easy,
    protection: PROTECTION,
    armor_perks: true,
    strike,
    whole_hearts: true,
    hurt_zombies_rage: true,
    blasts_hit_back: true,
    regeneration_every: 25,
    instant_health: 6.0,
    healing_tires: 0.0,
    golden_apple: &[(effects::REGENERATION, 0, 100)],
    enchanted_apple: &[
        (effects::REGENERATION, 3, 600),
        (effects::RESISTANCE, 0, 6000),
        (effects::FIRE_RESISTANCE, 0, 6000),
    ],
};

fn doubled(first: i32, level: i32) -> i32 {
    match level {
        0 => 0,
        _ => first << (level - 1).min(16),
    }
}

fn strike(strike: &Strike, random: &mut Random) -> (f32, f32) {
    let stronger = doubled(3, strike.strength) - doubled(2, strike.weakness);
    let damage = ((strike.weapon as i32).max(1) + stronger).max(0);
    let lucky = match strike.critical && damage > 0 {
        true => random.below(damage / 2 + 2),
        false => 0,
    };

    let most = (strike.sharpness as f32 * 2.75) as i32 + (strike.fitting as f32 * 4.5) as i32;
    let extra = match most {
        0 => 0,
        _ => 1 + random.below(most),
    };

    ((damage + lucky) as f32, extra as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(sword: Strike) -> (i32, i32) {
        let mut random = Random::new(7);
        let hits: Vec<i32> = (0..2000).map(|_| strike(&sword, &mut random)).map(|(a, b)| (a + b) as i32).collect();

        (*hits.iter().min().unwrap(), *hits.iter().max().unwrap())
    }

    fn sword() -> Strike {
        Strike {
            weapon: 7.0,
            strength: 0,
            weakness: 0,
            sharpness: 0,
            fitting: 0,
            critical: false,
        }
    }

    #[test]
    fn hits_like_the_real_server() {
        assert_eq!(range(sword()), (7, 7));
        assert_eq!(
            range(Strike {
                critical: true,
                ..sword()
            }),
            (7, 11)
        );
        assert_eq!(
            range(Strike {
                sharpness: 1,
                ..sword()
            }),
            (8, 9)
        );
        assert_eq!(
            range(Strike {
                sharpness: 5,
                ..sword()
            }),
            (8, 20)
        );
        assert_eq!(
            range(Strike {
                weapon: 4.0,
                strength: 2,
                ..sword()
            }),
            (10, 10)
        );
        assert_eq!(range(Strike { weakness: 2, ..sword() }), (3, 3));
        assert_eq!(
            range(Strike {
                weapon: 0.0,
                weakness: 1,
                ..sword()
            }),
            (0, 0)
        );
    }
}
