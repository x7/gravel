use super::{blocks, items};
use crate::item::{ItemStack, Slot};
use crate::nbt::{Compound, Tag};
use crate::version::{Copies, rules};

const MAX_PATTERNS: usize = 6;
const MAX_STARS: usize = 7;

const PATTERNS: [(&str, [&str; 3]); 32] = [
    ("bl", ["   ", "   ", "#  "]),
    ("br", ["   ", "   ", "  #"]),
    ("tl", ["#  ", "   ", "   "]),
    ("tr", ["  #", "   ", "   "]),
    ("bs", ["   ", "   ", "###"]),
    ("ts", ["###", "   ", "   "]),
    ("ls", ["#  ", "#  ", "#  "]),
    ("rs", ["  #", "  #", "  #"]),
    ("cs", [" # ", " # ", " # "]),
    ("ms", ["   ", "###", "   "]),
    ("drs", ["#  ", " # ", "  #"]),
    ("dls", ["  #", " # ", "#  "]),
    ("ss", ["# #", "# #", "   "]),
    ("cr", ["# #", " # ", "# #"]),
    ("sc", [" # ", "###", " # "]),
    ("bt", ["   ", " # ", "# #"]),
    ("tt", ["# #", " # ", "   "]),
    ("bts", ["   ", "# #", " # "]),
    ("tts", [" # ", "# #", "   "]),
    ("ld", ["## ", "#  ", "   "]),
    ("rd", ["   ", "  #", " ##"]),
    ("lud", ["   ", "#  ", "## "]),
    ("rud", [" ##", "  #", "   "]),
    ("mc", ["   ", " # ", "   "]),
    ("mr", [" # ", "# #", " # "]),
    ("vh", ["## ", "## ", "## "]),
    ("hh", ["###", "###", "   "]),
    ("vhr", [" ##", " ##", " ##"]),
    ("hhb", ["   ", "###", "###"]),
    ("bo", ["###", "# #", "###"]),
    ("gra", ["# #", " # ", " # "]),
    ("gru", [" # ", " # ", "# #"]),
];

const ARMOR_COLORS: [(i32, i32, i32); 16] = [
    (25, 25, 25),
    (153, 51, 51),
    (102, 127, 51),
    (102, 76, 51),
    (51, 76, 178),
    (127, 63, 178),
    (76, 127, 153),
    (153, 153, 153),
    (76, 76, 76),
    (242, 127, 165),
    (127, 204, 25),
    (229, 229, 51),
    (102, 153, 216),
    (178, 76, 216),
    (216, 127, 51),
    (255, 255, 255),
];

const SPARK_COLORS: [i32; 16] = [
    0x1e1b1b, 0xb3312c, 0x3b511a, 0x51301a, 0x253192, 0x7b2fbe, 0x287697, 0xababab, 0x434343, 0xd88198, 0x41cd34,
    0xdecf2a, 0x6689d3, 0xc354cd, 0xeb8844, 0xf0f0f0,
];

type Stacks<'a> = [&'a ItemStack];

fn split<'a>(stacks: &Stacks<'a>, wanted: impl Fn(&ItemStack) -> bool) -> (Vec<&'a ItemStack>, Vec<&'a ItemStack>) {
    stacks.iter().partition(|stack| wanted(stack))
}

fn is_leather(id: i16) -> bool {
    (298..=301).contains(&id)
}

pub fn tag_of(stack: &ItemStack) -> Compound {
    stack.tag.as_deref().cloned().unwrap_or_default()
}

fn dyed_armor(stacks: &Stacks) -> Slot {
    if !rules().handling.leather_takes_dye {
        return None;
    }

    let (armor, dyes) = split(stacks, |stack| is_leather(stack.id));
    let all_dyes = !dyes.is_empty() && dyes.iter().all(|dye| dye.id == items::DYE);
    let [armor] = armor.as_slice() else {
        return None;
    };

    if !all_dyes {
        return None;
    }

    let mut tag = tag_of(armor);
    let mut display = tag.compound("display").cloned().unwrap_or_default();
    let mut colors: Vec<(i32, i32, i32)> = display
        .int("color")
        .map(|old| old as i32)
        .map(|old| (old >> 16 & 255, old >> 8 & 255, old & 255))
        .into_iter()
        .collect();
    colors.extend(dyes.iter().map(|dye| ARMOR_COLORS[dye.damage as usize & 15]));
    let count = colors.len() as i32;
    let brightest: i32 = colors.iter().map(|color| color.0.max(color.1).max(color.2)).sum();
    let sum = colors.iter().fold((0, 0, 0), |sum, color| (sum.0 + color.0, sum.1 + color.1, sum.2 + color.2));
    let mean = (sum.0 / count, sum.1 / count, sum.2 / count);
    let gain = (brightest as f32 / count as f32) / mean.0.max(mean.1).max(mean.2).max(1) as f32;
    let [red, green, blue] = [mean.0, mean.1, mean.2].map(|part| ((part as f32 * gain) as i32).min(255));
    display.set("color", red << 16 | green << 8 | blue);
    tag.set("display", display);

    Some(ItemStack {
        tag: Some(tag.into()),
        ..armor.with_count(1)
    })
}

fn spark_colors(dyes: &[&ItemStack]) -> Tag {
    Tag::IntArray(dyes.iter().map(|dye| SPARK_COLORS[dye.damage as usize & 15]).collect())
}

fn star_shape(stack: &ItemStack) -> Option<i8> {
    match stack.id {
        items::FIRE_CHARGE => Some(1),
        items::GOLD_NUGGET => Some(2),
        items::SKULL => Some(3),
        items::FEATHER => Some(4),
        _ => None,
    }
}

fn firework_star(stacks: &Stacks) -> Slot {
    let (powder, rest) = split(stacks, |stack| stack.id == items::GUNPOWDER);
    let (dyes, rest) = split(&rest, |stack| stack.id == items::DYE);
    let (glow, rest) = split(&rest, |stack| stack.id == items::GLOWSTONE_DUST);
    let (trail, shape) = split(&rest, |stack| stack.id == items::DIAMOND);
    let valid = powder.len() == 1 && !dyes.is_empty() && glow.len() < 2 && trail.len() < 2 && shape.len() < 2;
    let kind = shape.first().map_or(Some(0), |stack| star_shape(stack)).filter(|_| valid)?;
    let explosion = Compound::new()
        .with("Type", kind)
        .with("Flicker", !glow.is_empty())
        .with("Trail", !trail.is_empty())
        .with("Colors", spark_colors(&dyes));

    Some(ItemStack {
        tag: Some(Compound::new().with("Explosion", explosion).into()),
        ..ItemStack::new(items::FIREWORK_CHARGE, 1, 0)
    })
}

fn faded_star(stacks: &Stacks) -> Slot {
    let (star, dyes) = split(stacks, |stack| stack.id == items::FIREWORK_CHARGE);
    let all_dyes = !dyes.is_empty() && dyes.iter().all(|dye| dye.id == items::DYE);
    let [star] = star.as_slice() else {
        return None;
    };

    let mut tag = tag_of(star);
    let mut explosion = tag.compound("Explosion").cloned().filter(|_| all_dyes)?;
    explosion.set("FadeColors", spark_colors(&dyes));
    tag.set("Explosion", explosion);

    Some(ItemStack {
        tag: Some(tag.into()),
        ..star.with_count(1)
    })
}

fn rocket(stacks: &Stacks) -> Slot {
    let (powder, rest) = split(stacks, |stack| stack.id == items::GUNPOWDER);
    let (paper, stars) = split(&rest, |stack| stack.id == items::PAPER);
    let only_stars = stars.iter().all(|star| star.id == items::FIREWORK_CHARGE);
    if paper.len() != 1 || !(1..=3).contains(&powder.len()) || !only_stars || stars.len() > MAX_STARS {
        return None;
    }

    let explosions = stars.iter().filter_map(|star| tag_of(star).compound("Explosion").cloned().map(Tag::Compound));
    let explosions: Vec<Tag> = explosions.collect();
    let mut fireworks = Compound::new().with("Flight", powder.len() as i8);
    if !explosions.is_empty() {
        fireworks.set("Explosions", explosions);
    }

    Some(ItemStack {
        tag: Some(Compound::new().with("Fireworks", fireworks).into()),
        ..ItemStack::new(items::FIREWORKS, 1, 0)
    })
}

fn unscaled(map: &ItemStack, count: u8) -> ItemStack {
    let mut tag = tag_of(map);
    tag.remove("map_is_scaling");

    ItemStack {
        tag: (!tag.is_empty()).then(|| tag.into()),
        ..map.with_count(count)
    }
}

fn copied_map(stacks: &Stacks) -> Slot {
    let (drawn, empty) = split(stacks, |stack| stack.id == items::FILLED_MAP);
    let all_empty = !empty.is_empty() && empty.iter().all(|stack| stack.id == items::MAP);

    match drawn.as_slice() {
        [map] if all_empty => Some(unscaled(map, empty.len() as u8 + 1)),
        _ => None,
    }
}

fn larger_map(slots: &[Slot]) -> Slot {
    if rules().handling.compass_draws_map {
        return None;
    }

    let is = |idx: usize, id: i16| slots[idx].as_ref().is_some_and(|stack| stack.id == id);
    let framed = slots.len() == 9 && (0..9).all(|idx| is(idx, [items::PAPER, items::FILLED_MAP][(idx == 4) as usize]));
    let map = slots.get(4)?.as_ref().filter(|_| framed)?;
    let tag = tag_of(map).with("map_is_scaling", true);

    Some(ItemStack {
        tag: Some(tag.into()),
        ..map.with_count(1)
    })
}

fn copied_book(stacks: &Stacks) -> Slot {
    let (written, blank) = split(stacks, |stack| stack.id == items::WRITTEN_BOOK);
    let all_blank = !blank.is_empty() && blank.iter().all(|stack| stack.id == items::WRITABLE_BOOK);
    let [book] = written.as_slice() else {
        return None;
    };

    let copies = rules().handling.book_copies;
    if copies == Copies::Never || !all_blank {
        return None;
    }

    if copies == Copies::Alike {
        return Some(book.with_count(blank.len() as u8 + 1));
    }

    let tag = tag_of(book);
    let generation = tag.int_or("generation", 0) as i32;

    (generation < 2).then(|| ItemStack {
        tag: Some(tag.with("generation", generation + 1).into()),
        ..ItemStack::new(items::WRITTEN_BOOK, blank.len() as u8, 0)
    })
}

pub fn banner_patterns(stack: &ItemStack) -> Vec<Tag> {
    let inner = stack.tag.as_ref().and_then(|tag| tag.compound("BlockEntityTag"));

    inner.map_or(Vec::new(), |inner| inner.list("Patterns").to_vec())
}

pub fn with_patterns(stack: &ItemStack, patterns: Vec<Tag>) -> ItemStack {
    let mut tag = tag_of(stack);
    let mut inner = tag.compound("BlockEntityTag").cloned().unwrap_or_default();
    inner.set("Patterns", patterns.clone());
    tag.set("BlockEntityTag", inner);
    if patterns.is_empty() {
        tag.remove("BlockEntityTag");
    }

    ItemStack {
        tag: (!tag.is_empty()).then(|| tag.into()),
        ..stack.with_count(1)
    }
}

fn new_banner(slots: &[Slot]) -> Slot {
    let wool = slots.first()?.as_ref().filter(|stack| stack.id == blocks::WOOL as i16 && slots.len() == 9)?;
    let fits = (0..9).all(|idx| match (idx, &slots[idx]) {
        (0..6, Some(stack)) => stack.id == wool.id && stack.damage == wool.damage,
        (7, Some(stack)) => stack.id == items::STICK,
        (6 | 8, None) => true,
        _ => false,
    });

    fits.then(|| ItemStack::new(items::BANNER, 1, 15 - wool.damage))
}

fn copied_banner(stacks: &Stacks) -> Slot {
    let [first, second] = stacks else {
        return None;
    };

    let banners = first.id == items::BANNER && second.id == items::BANNER && first.damage == second.damage;
    let (drawn, blank) = (banner_patterns(first), banner_patterns(second));

    match (banners, drawn.is_empty(), blank.is_empty()) {
        (true, false, true) => Some(with_patterns(first, drawn)),
        (true, true, false) => Some(with_patterns(second, blank)),
        _ => None,
    }
}

fn pattern_item(stack: &ItemStack) -> Option<&'static str> {
    match (stack.id, stack.damage) {
        (id, _) if id == blocks::VINE as i16 => Some("cbo"),
        (id, _) if id == blocks::BRICK_BLOCK as i16 => Some("bri"),
        (id, 8) if id == blocks::RED_FLOWER as i16 => Some("flo"),
        (items::SKULL, 4) => Some("cre"),
        (items::SKULL, 1) => Some("sku"),
        (items::GOLDEN_APPLE, 1) => Some("moj"),
        _ => None,
    }
}

fn drawn_banner(slots: &[Slot], stacks: &Stacks) -> Slot {
    let (banner, rest) = split(stacks, |stack| stack.id == items::BANNER);
    let [banner] = banner.as_slice() else {
        return None;
    };

    let (dyes, others) = split(&rest, |stack| stack.id == items::DYE);
    let same = dyes.windows(2).all(|pair| pair[0].damage == pair[1].damage);
    let color = dyes.first().map_or(0, |dye| dye.damage as i32);
    let code = match others.as_slice() {
        [item] if dyes.len() < 2 => pattern_item(item)?,
        [] if slots.len() == 9 && !dyes.is_empty() => {
            let inked = |idx: usize| slots[idx].as_ref().is_some_and(|stack| stack.id == items::DYE);
            let drawn = |rows: &[&str; 3]| (0..9).all(|idx| (rows[idx / 3].as_bytes()[idx % 3] == b'#') == inked(idx));
            PATTERNS.iter().find(|(_, rows)| drawn(rows))?.0
        }
        _ => return None,
    };
    let mut patterns = banner_patterns(banner);
    if !same || patterns.len() >= MAX_PATTERNS {
        return None;
    }

    patterns.push(Tag::Compound(Compound::new().with("Pattern", code).with("Color", color)));

    Some(with_patterns(banner, patterns))
}

pub fn craft(slots: &[Slot]) -> Slot {
    let stacks: Vec<&ItemStack> = slots.iter().flatten().collect();
    let by_items = [
        dyed_armor,
        firework_star,
        faded_star,
        rocket,
        copied_map,
        copied_book,
        copied_banner,
    ];
    let found = by_items.iter().find_map(|recipe| recipe(&stacks));

    found
        .or_else(|| larger_map(slots))
        .or_else(|| new_banner(slots))
        .or_else(|| drawn_banner(slots, &stacks))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(id: i16, damage: i16) -> Slot {
        Some(ItemStack::new(id, 1, damage))
    }

    #[test]
    fn leather_takes_a_dye() {
        let red = craft(&[stack(299, 0), stack(items::DYE, 1), None, None]);
        if !rules().handling.leather_takes_dye {
            return assert!(red.is_none());
        }

        let red = red.unwrap();
        assert_eq!(tag_of(&red).compound("display").unwrap().int("color"), Some(0x993333));
        assert!(craft(&[stack(307, 0), stack(items::DYE, 1)]).is_none());
    }

    #[test]
    fn fireworks_go_from_dye_to_rocket() {
        let star = craft(&[
            stack(items::GUNPOWDER, 0),
            stack(items::DYE, 1),
            stack(items::DIAMOND, 0),
        ])
        .unwrap();
        let explosion = tag_of(&star).compound("Explosion").cloned().unwrap();
        assert_eq!((star.id, explosion.int("Trail")), (items::FIREWORK_CHARGE, Some(1)));
        let powder = stack(items::GUNPOWDER, 0);
        let rocket = craft(&[powder.clone(), powder, stack(items::PAPER, 0), Some(star)]).unwrap();
        let fireworks = tag_of(&rocket).compound("Fireworks").cloned().unwrap();
        assert_eq!((fireworks.int("Flight"), fireworks.list("Explosions").len()), (Some(2), 1));
    }

    #[test]
    fn banners_are_drawn_by_shape_and_by_item() {
        let dye = || stack(items::DYE, 1);
        let mut grid: Vec<Slot> = vec![dye(), None, dye(), None, dye(), None, dye(), None, dye()];
        grid[1] = stack(items::BANNER, 15);
        let cross = craft(&grid).unwrap();
        let first = banner_patterns(&cross)[0].as_compound().cloned().unwrap();
        assert_eq!((first.string("Pattern"), first.int("Color")), (Some("cr"), Some(1)));
        let copy = craft(&[Some(cross), stack(items::BANNER, 15)]).unwrap();
        assert_eq!(banner_patterns(&copy).len(), 1);
        let creeper = craft(&[stack(items::BANNER, 0), stack(items::SKULL, 4)]).unwrap();
        assert_eq!(banner_patterns(&creeper)[0].as_compound().unwrap().string("Pattern"), Some("cre"));
    }

    #[test]
    fn books_and_maps_are_copied() {
        let book = craft(&[
            stack(items::WRITTEN_BOOK, 0),
            stack(items::WRITABLE_BOOK, 0),
            stack(items::WRITABLE_BOOK, 0),
        ]);
        let copies = match rules().handling.book_copies {
            Copies::Never => None,
            Copies::Alike => Some(3),
            Copies::Numbered => Some(2),
        };
        assert_eq!(book.map(|book| book.count), copies);
        let maps = craft(&[stack(items::FILLED_MAP, 3), stack(items::MAP, 0)]).unwrap();
        assert_eq!((maps.count, maps.damage), (2, 3));
    }
}
