use super::mob::{self, MobKind};
use crate::random::Random;
use crate::version::rules;
use crate::world::generator::biome::{FOREST, TAIGA};

#[derive(Clone, Copy)]
pub struct Herd {
    pub kind: MobKind,
    pub weight: i32,
    pub pack: [i32; 2],
}

pub const fn herd(kind: MobKind, weight: i32, pack: [i32; 2]) -> Herd {
    Herd { kind, weight, pack }
}

pub struct Fauna {
    pub monsters: &'static [Herd],
    pub nether: &'static [Herd],
    pub fortress: &'static [Herd],
    pub farm: &'static [Herd],
    pub slime_ceiling: i32,
    pub slimes_like_swamps: bool,
    pub snow_feeds_animals: bool,
    pub animals_everywhere: bool,
    pub crowds: [i32; 2],
    pub reach: i32,
    pub tries_per_herd: i32,
}

const FEW: [i32; 2] = [4, 4];

pub const PROWLERS: &[Herd] = &[
    herd(MobKind::Spider, 100, FEW),
    herd(MobKind::Zombie, 100, FEW),
    herd(MobKind::Skeleton, 100, FEW),
    herd(MobKind::Creeper, 100, FEW),
    herd(MobKind::Slime, 100, FEW),
    herd(MobKind::Enderman, 10, [1, 4]),
];

pub const MODERN: Fauna = Fauna {
    monsters: &[
        PROWLERS[0],
        PROWLERS[1],
        PROWLERS[2],
        PROWLERS[3],
        PROWLERS[4],
        PROWLERS[5],
        herd(MobKind::Witch, 5, [1, 1]),
    ],
    nether: &[
        herd(MobKind::Ghast, 50, FEW),
        herd(MobKind::PigZombie, 100, FEW),
        herd(MobKind::MagmaCube, 1, FEW),
    ],
    fortress: &[
        herd(MobKind::Blaze, 10, [2, 3]),
        herd(MobKind::PigZombie, 5, FEW),
        herd(MobKind::Skeleton, 10, FEW),
        herd(MobKind::MagmaCube, 3, FEW),
    ],
    farm: &[
        herd(MobKind::Sheep, 12, FEW),
        herd(MobKind::Rabbit, 10, [3, 3]),
        herd(MobKind::Pig, 10, FEW),
        herd(MobKind::Chicken, 10, FEW),
        herd(MobKind::Cow, 8, FEW),
    ],
    slime_ceiling: 40,
    slimes_like_swamps: true,
    snow_feeds_animals: false,
    animals_everywhere: false,
    crowds: [70, 12],
    reach: 7,
    tries_per_herd: 1,
};

const ENDERMEN: &[Herd] = &[herd(MobKind::Enderman, 10, FEW)];
const OCELOT: Herd = herd(MobKind::Ocelot, 20, [1, 1]);

pub fn monsters(biome: u8) -> Vec<Herd> {
    let fauna = &rules().wild.fauna;
    let hidden = matches!(biome, 21 | 22).then_some(OCELOT);

    match biome {
        14 | 15 => Vec::new(),
        _ => fauna.monsters.iter().copied().chain(hidden).collect(),
    }
}

pub fn animals(biome: u8) -> Vec<Herd> {
    let fauna = &rules().wild.fauna;
    if fauna.animals_everywhere {
        let wolves = matches!(biome, FOREST | TAIGA).then_some(herd(MobKind::Wolf, 2, FEW));
        return fauna.farm.iter().copied().chain(wolves).collect();
    }

    let extra = match biome {
        0 | 2 | 7..=11 | 16 | 17 | 24..=26 | 37..=39 => return Vec::new(),
        12 | 13 if !fauna.snow_feeds_animals => return Vec::new(),
        14 | 15 => return vec![herd(MobKind::Mooshroom, 8, [4, 8])],
        1 => Some(herd(MobKind::Horse, 5, [2, 6])),
        35 | 36 => Some(herd(MobKind::Horse, 1, [2, 6])),
        4 | 18 => Some(herd(MobKind::Wolf, 5, FEW)),
        5 | 19 | 30..=33 => Some(herd(MobKind::Wolf, 8, FEW)),
        21..=23 => Some(herd(MobKind::Chicken, 10, FEW)),
        _ => None,
    };

    fauna.farm.iter().copied().chain(extra).collect()
}

pub fn nether(on_bricks: bool) -> &'static [Herd] {
    let fauna = &rules().wild.fauna;

    [fauna.nether, fauna.fortress][on_bricks as usize]
}

pub fn end() -> &'static [Herd] {
    ENDERMEN
}

pub fn choose(herds: &[Herd], random: &mut Random) -> Option<Herd> {
    let known: Vec<&Herd> = herds.iter().filter(|herd| mob::exists(herd.kind)).collect();
    let mut roll = random.below(known.iter().map(|herd| herd.weight).sum());
    let found = known.into_iter().find(|herd| {
        roll -= herd.weight;
        roll < 0
    });

    found.copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::version::before;
    use crate::world::generator::biome::{DESERT, PLAINS};

    const TRIES: i32 = 40_000;

    fn share(kind: MobKind) -> f64 {
        let mut random = Random::new(3);
        let herds = monsters(PLAINS);
        let hits = (0..TRIES).filter(|_| choose(&herds, &mut random).unwrap().kind == kind).count();

        hits as f64 / TRIES as f64
    }

    #[test]
    fn endermen_are_rarer_than_zombies() {
        let ratio = share(MobKind::Zombie) / share(MobKind::Enderman);
        if !mob::exists(MobKind::Enderman) {
            return;
        }

        assert!((4.0..13.0).contains(&ratio), "{ratio} zombies for every enderman");
    }

    #[test]
    fn witches_roam_and_snow_is_empty_since_1_7() {
        const ICE_PLAINS: u8 = 12;

        let modern = !before("1.7.5");
        assert_eq!(share(MobKind::Witch) > 0.0, modern);
        assert_eq!(animals(ICE_PLAINS).is_empty(), modern);
    }

    #[test]
    fn early_beta_has_animals_in_deserts_and_wolves_in_forests() {
        let early = before("b1.8.1");
        let wolves = |biome: u8| animals(biome).iter().any(|herd| herd.kind == MobKind::Wolf);
        assert_eq!(animals(DESERT).is_empty(), !early);
        assert!(wolves(FOREST) && wolves(TAIGA) && !wolves(PLAINS));
    }

    #[test]
    fn unknown_mobs_never_spawn() {
        let mut random = Random::new(5);
        assert!(choose(&[], &mut random).is_none());
        let bats = choose(&[herd(MobKind::Bat, 1, FEW)], &mut random);
        assert_eq!(bats.is_some(), mob::exists(MobKind::Bat));
        for biome in 0..40 {
            let herds: Vec<Herd> = monsters(biome).into_iter().chain(animals(biome)).collect();
            let strange = (0..200).filter_map(|_| choose(&herds, &mut random)).find(|herd| !mob::exists(herd.kind));
            assert!(strange.is_none());
        }
    }
}
