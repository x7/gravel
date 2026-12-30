use std::collections::HashMap;

use super::Source;
use crate::game::Game;
use crate::game::player::Player;
use crate::game::scores::MAIN;
use crate::version::rules;
use crate::world::Dimension;
use crate::world::aabb::Aabb;
use crate::world::position::Vec3;

const PLACE_ARGS: [&str; 8] = ["x", "y", "z", "r", "rm", "dx", "dy", "dz"];
const KNOWN_ARGS: [&str; 18] = [
    "x", "y", "z", "r", "rm", "dx", "dy", "dz", "c", "m", "l", "lm", "team", "name", "type", "rx", "rxm", "ry",
];

type Args<'a> = HashMap<&'a str, &'a str>;

fn split(text: &str) -> Option<(char, Args<'_>)> {
    let mut letters = text.strip_prefix('@')?.chars();
    let kind = letters.next().filter(|kind| "apres".contains(*kind))?;
    if kind == 'e' && !rules().picks_entities {
        return None;
    }

    let rest = letters.as_str();
    if rest.is_empty() {
        return Some((kind, Args::new()));
    }

    let inside = rest.strip_prefix('[')?.strip_suffix(']')?;
    let mut ret = Args::new();
    for (idx, part) in inside.split(',').filter(|part| !part.is_empty()).enumerate() {
        let (name, value) = part.split_once('=').unwrap_or((PLACE_ARGS.get(idx)?, part));
        ret.insert(name.trim(), value.trim());
    }

    Some((kind, ret))
}

fn matches_word(found: &str, wanted: Option<&&str>) -> bool {
    let Some(wanted) = wanted else {
        return true;
    };

    match wanted.strip_prefix('!') {
        Some(unwanted) => !found.eq_ignore_ascii_case(unwanted),
        None => found.eq_ignore_ascii_case(wanted),
    }
}

fn wrap(angle: f32) -> i32 {
    (angle.floor() as i32 + 180).rem_euclid(360) - 180
}

struct Search<'a> {
    args: Args<'a>,
    origin: Vec3,
    dimension: Option<Dimension>,
    area: Option<Aabb>,
}

impl<'a> Search<'a> {
    fn new(source: &Source, args: Args<'a>) -> Result<Self, String> {
        let known = |name: &&&str| KNOWN_ARGS.contains(*name) || **name == "rym" || name.starts_with("score_");
        if let Some(name) = args.keys().find(|name| !known(name)) {
            return Err(format!("Selectors have no option called {name}"));
        }

        let words = ["team", "name", "type"];
        let broken = args.iter().find(|(name, value)| !words.contains(name) && value.parse::<i32>().is_err());
        if let Some((name, value)) = broken {
            return Err(format!("'{value}' is not a valid number for {name}"));
        }

        let number = |name: &str| args.get(name).and_then(|value| value.parse::<f64>().ok());
        let axis = |name: &str, base: f64| number(name).map_or(base, |value| value + 0.5);
        let pos = source.pos;
        let origin = Vec3::new(axis("x", pos.x), number("y").unwrap_or(pos.y), axis("z", pos.z));
        let size = ["dx", "dy", "dz"].map(number);
        let area = size.iter().any(Option::is_some).then(|| {
            let [x, y, z] = size.map(|size| size.unwrap_or(0.0));
            let corner = Vec3::new(origin.x.floor(), origin.y.floor(), origin.z.floor());
            Aabb::new(corner, corner + Vec3::new(1.0, 1.0, 1.0)).stretched(Vec3::new(x, y, z))
        });
        let placed = PLACE_ARGS.iter().any(|name| args.contains_key(name));

        Ok(Search {
            origin,
            area,
            dimension: placed.then_some(source.dimension),
            args,
        })
    }

    fn number(&self, name: &str) -> Option<i32> {
        self.args.get(name)?.parse().ok()
    }

    fn within(&self, low: &str, high: &str, value: i32) -> bool {
        self.number(low).is_none_or(|low| value >= low) && self.number(high).is_none_or(|high| value <= high)
    }

    fn turned(&self, low: &str, high: &str, angle: f32) -> bool {
        let (low, high) = (self.number(low), self.number(high));
        if low.is_none() && high.is_none() {
            return true;
        }

        let low = wrap(low.unwrap_or(0) as f32);
        let high = wrap(high.unwrap_or(359) as f32);
        let angle = wrap(angle);

        match low > high {
            true => angle >= low || angle <= high,
            false => (low..=high).contains(&angle),
        }
    }

    fn fits(&self, game: &Game, id: i32) -> bool {
        let body = game.body(id).unwrap();
        let far = body.pos.distance_squared(self.origin);
        let square = |name: &str| self.number(name).map(|value| value as f64 * value as f64);
        let near = square("r").is_none_or(|limit| far <= limit) && square("rm").is_none_or(|limit| far >= limit);
        let inside = self.area.is_none_or(|area| body.aabb().intersects(&area));
        let here = self.dimension.is_none_or(|dimension| dimension == body.dimension);
        let faces = self.turned("rym", "ry", body.yaw) && self.turned("rxm", "rx", body.pitch);
        if body.removed || !near || !inside || !here || !faces {
            return false;
        }

        let entity = game.entities.get(&id);
        let kind = entity.map_or("Player", |entity| entity.kind.name());
        let name = game.entity_name(id).unwrap_or_default();
        let named = matches_word(&name, self.args.get("name"));

        named && matches_word(kind, self.args.get("type")) && self.fits_player(game, id) && self.fits_scores(game, id)
    }

    fn fits_player(&self, game: &Game, id: i32) -> bool {
        let only_players = ["m", "l", "lm"].iter().any(|name| self.args.contains_key(name));
        let Some(player) = game.players.get(&id) else {
            return !only_players;
        };

        let mode = self.number("m").filter(|mode| *mode >= 0);

        mode.is_none_or(|mode| mode == player.mode.id() as i32) && self.within("lm", "l", player.level)
    }

    fn fits_scores(&self, game: &Game, id: i32) -> bool {
        let wants = |name: &&&str| name.starts_with("score_") || **name == "team";
        if !self.args.keys().any(|name| wants(&name)) {
            return true;
        }

        let holder = game.holder_name(id);
        let team = game.board(MAIN).team_of(&holder).map_or("", |(name, _)| name);
        let scores = self.args.iter().filter_map(|(name, value)| Some((name.strip_prefix("score_")?, value)));
        let fits = |(name, limit): (&str, &&str)| {
            let (objective, low) = match name.strip_suffix("_min") {
                Some(objective) => (objective, true),
                None => (name, false),
            };
            let limit: i32 = limit.parse().unwrap_or(0);
            let score = game.board(MAIN).score(&holder, objective);
            score.is_some_and(|score| [score <= limit, score >= limit][low as usize])
        };

        matches_word(team, self.args.get("team")) && scores.into_iter().all(fits)
    }
}

impl Game {
    fn shuffled(&mut self, mut ids: Vec<i32>, wanted: bool) -> Vec<i32> {
        for idx in (1..ids.len()).rev().filter(|_| wanted) {
            ids.swap(idx, self.random.below(idx as i32 + 1) as usize);
        }

        ids
    }

    pub fn select(&mut self, source: &Source, text: &str) -> Result<Option<Vec<i32>>, String> {
        let Some((kind, args)) = split(text) else {
            return Ok(None);
        };

        let search = Search::new(source, args)?;
        let everyone: Vec<i32> = self.players.values().filter(|player| player.is_alive()).map(Player::id).collect();
        let anything = kind == 'e' || kind == 'r' && search.args.contains_key("type");
        let entities = self.entities.keys().copied().filter(|_| anything);
        let pool: Vec<i32> = match kind {
            's' => source.entity.into_iter().collect(),
            _ => everyone.into_iter().chain(entities).collect(),
        };
        let found: Vec<i32> = pool.into_iter().filter(|id| search.fits(self, *id)).collect();
        let fallback = [0, 1][matches!(kind, 'p' | 'r') as usize];
        let count = search.number("c").unwrap_or(fallback);
        let mut found = self.shuffled(found, kind == 'r');
        let far = |id: &i32| self.body(*id).unwrap().pos.distance_squared(search.origin);
        if kind != 'r' {
            found.sort_by(|first, second| far(first).total_cmp(&far(second)));
        }

        if count < 0 {
            found.reverse();
        }

        if count != 0 {
            found.truncate(count.unsigned_abs() as usize);
        }

        Ok(Some(found))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_selectors() {
        let (kind, args) = split("@a[name=Steve,r=5,score_kills_min=3]").unwrap();
        assert_eq!((kind, args["name"], args["r"], args["score_kills_min"]), ('a', "Steve", "5", "3"));
        let (kind, args) = split("@p[1,2,3,4]").unwrap();
        assert_eq!((kind, args["x"], args["y"], args["z"], args["r"]), ('p', "1", "2", "3", "4"));
        assert!(split("@q").is_none() && split("steve").is_none() && split("@a[r=1").is_none());
    }

    #[test]
    fn words_can_be_negated() {
        assert!(matches_word("Pig", Some(&"pig")) && !matches_word("Pig", Some(&"!Pig")));
        assert!(matches_word("Pig", None) && matches_word("Cow", Some(&"!Pig")));
    }
}
