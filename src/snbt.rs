use crate::nbt::{Compound, Tag};
use crate::version::rules;

struct Parser<'a> {
    text: &'a [u8],
    pos: usize,
    depth: usize,
}

const MAX_DEPTH: usize = 64;

pub fn parse(text: &str) -> Result<Compound, String> {
    let mut parser = Parser {
        text: text.as_bytes(),
        pos: 0,
        depth: 0,
    };
    let tag = parser.value()?;
    parser.skip_spaces();
    if parser.pos < parser.text.len() {
        return Err(parser.problem("unexpected text"));
    }

    match tag {
        Tag::Compound(compound) => Ok(compound),
        _ => Err("The data tag has to start with {".into()),
    }
}

fn number(text: &str) -> Option<Tag> {
    let (digits, suffix) = text.split_at(text.len().checked_sub(1)?);
    let ret = match suffix {
        "b" | "B" => Tag::Byte(digits.parse().ok()?),
        "s" | "S" => Tag::Short(digits.parse().ok()?),
        "l" | "L" => Tag::Long(digits.parse().ok()?),
        "f" | "F" => Tag::Float(digits.parse().ok()?),
        "d" | "D" => Tag::Double(digits.parse().ok()?),
        _ if text.contains('.') => Tag::Double(text.parse().ok()?),
        _ => Tag::Int(text.parse().ok()?),
    };

    Some(ret)
}

fn plain(text: &str) -> Tag {
    let looks_numeric = text.starts_with(|letter: char| letter.is_ascii_digit() || matches!(letter, '-' | '+' | '.'));
    let parsed = number(text).filter(|_| looks_numeric);

    parsed.unwrap_or_else(|| match text {
        "true" => Tag::Byte(1),
        "false" => Tag::Byte(0),
        _ => Tag::String(text.to_string()),
    })
}

fn exact(name: &str, tag: Tag) -> Tag {
    let Tag::Int(value) = tag else {
        return tag;
    };

    match name {
        _ if !rules().exact_numbers => tag,
        "Count" | "Slot" | "Flight" | "Flicker" | "Trail" | "Type" | "Id" | "Amplifier" | "Ambient" | "SkullType"
        | "Rot" | "note" => Tag::Byte(value as i8),
        "id"
        | "lvl"
        | "Damage"
        | "Delay"
        | "MinSpawnDelay"
        | "MaxSpawnDelay"
        | "SpawnCount"
        | "SpawnRange"
        | "MaxNearbyEntities"
        | "RequiredPlayerRange"
        | "BurnTime"
        | "CookTime"
        | "BrewTime" => Tag::Short(value as i16),
        _ => tag,
    }
}

fn as_ints(tags: &[Tag]) -> Option<Vec<i32>> {
    let whole = |tag: &Tag| match tag {
        Tag::Int(value) => Some(*value),
        _ => None,
    };

    tags.iter().map(whole).collect::<Option<_>>().filter(|_| !tags.is_empty())
}

impl Parser<'_> {
    fn problem(&self, what: &str) -> String {
        format!("The data tag is broken at character {}: {what}", self.pos + 1)
    }

    fn peek(&self) -> u8 {
        self.text.get(self.pos).copied().unwrap_or(0)
    }

    fn skip_spaces(&mut self) {
        while self.peek().is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn eat(&mut self, wanted: u8) -> bool {
        self.skip_spaces();
        let found = self.peek() == wanted;
        self.pos += found as usize;

        found
    }

    fn quoted(&mut self) -> Result<String, String> {
        let mut ret = Vec::new();
        self.pos += 1;
        loop {
            let letter = self.peek();
            self.pos += 1;
            match letter {
                0 => return Err(self.problem("a quote is never closed")),
                b'"' => return Ok(String::from_utf8_lossy(&ret).into_owned()),
                b'\\' => {
                    ret.push(self.peek());
                    self.pos += 1;
                }
                _ => ret.push(letter),
            }
        }
    }

    fn word(&mut self, stops: &[u8]) -> String {
        let start = self.pos;
        while self.pos < self.text.len() && !stops.contains(&self.peek()) {
            self.pos += 1;
        }

        String::from_utf8_lossy(&self.text[start..self.pos]).trim().to_string()
    }

    fn value(&mut self) -> Result<Tag, String> {
        self.skip_spaces();
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.problem("too many levels"));
        }

        let ret = match self.peek() {
            b'{' => self.compound(),
            b'[' => self.list(),
            b'"' => self.quoted().map(Tag::String),
            _ => Ok(plain(&self.word(b",]}"))),
        };
        self.depth -= 1;

        ret
    }

    fn compound(&mut self) -> Result<Tag, String> {
        let mut ret = Compound::new();
        self.pos += 1;
        while !self.eat(b'}') {
            self.skip_spaces();
            let name = match self.peek() {
                b'"' => self.quoted()?,
                _ => self.word(b":,{}[]"),
            };
            if name.is_empty() || !self.eat(b':') {
                return Err(self.problem("expected a name and a colon"));
            }

            let value = exact(&name, self.value()?);
            ret.set(&name, value);
            if !self.eat(b',') && self.peek() != b'}' {
                return Err(self.problem("expected , or }"));
            }
        }

        Ok(Tag::Compound(ret))
    }

    fn skip_index(&mut self) {
        let digits = self.text[self.pos..].iter().take_while(|letter| letter.is_ascii_digit()).count();
        if digits > 0 && self.text.get(self.pos + digits) == Some(&b':') {
            self.pos += digits + 1;
        }
    }

    fn list(&mut self) -> Result<Tag, String> {
        let mut ret = Vec::new();
        self.pos += 1;
        while !self.eat(b']') {
            self.skip_spaces();
            self.skip_index();
            ret.push(self.value()?);
            if !self.eat(b',') && self.peek() != b']' {
                return Err(self.problem("expected , or ]"));
            }
        }

        let kind = |tag: &Tag| std::mem::discriminant(tag);
        if ret.windows(2).any(|pair| kind(&pair[0]) != kind(&pair[1])) {
            return Err(self.problem("a list can only hold one kind of value"));
        }

        Ok(as_ints(&ret).map_or(Tag::List(ret), Tag::IntArray))
    }
}

pub fn contains(whole: &Compound, wanted: &Compound) -> bool {
    wanted.iter().all(|(name, tag)| whole.get(name).is_some_and(|found| holds(found, tag)))
}

fn holds(found: &Tag, wanted: &Tag) -> bool {
    match (found, wanted) {
        (Tag::Compound(found), Tag::Compound(wanted)) => contains(found, wanted),
        (Tag::List(found), Tag::List(wanted)) => {
            wanted.iter().all(|wanted| found.iter().any(|found| holds(found, wanted)))
        }
        _ => match (found.as_f64(), wanted.as_f64()) {
            (Some(found), Some(wanted)) => found == wanted,
            _ => found == wanted,
        },
    }
}

pub fn merge(whole: &mut Compound, extra: &Compound) {
    for (name, tag) in extra.iter() {
        let Tag::Compound(inner) = tag else {
            whole.set(name, tag.clone());
            continue;
        };

        let mut merged = whole.compound(name).cloned().unwrap_or_default();
        merge(&mut merged, inner);
        whole.set(name, merged);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_players_type() {
        let tag =
            parse(r#"{id:1s,Name:"a \"b\", c",list:[1b,2b],deep:{x:-2.5f,word:minecraft:stone},on:true}"#).unwrap();
        assert_eq!(tag.int("id"), Some(1));
        assert_eq!(tag.string("Name"), Some("a \"b\", c"));
        assert_eq!(tag.list("list").len(), 2);
        let deep = tag.compound("deep").unwrap();
        assert_eq!(deep.number("x"), Some(-2.5));
        assert_eq!(deep.string("word"), Some("minecraft:stone"));
        assert_eq!(parse("{colors:[255,-1]}").unwrap().get("colors"), Some(&Tag::IntArray(vec![255, -1])));
        let enchant = parse("{lvl:3}").unwrap();
        assert_eq!(enchant.get("lvl"), Some(&[Tag::Int(3), Tag::Short(3)][rules().exact_numbers as usize]));
        assert!(parse("{a:1").is_err() && parse("{a}").is_err() && parse("[1,2]").is_err());
    }

    #[test]
    fn finds_and_merges_parts() {
        let mut whole = parse("{a:1,b:{c:2,d:3},list:[{x:1},{x:2}]}").unwrap();
        assert!(contains(&whole, &parse("{b:{c:2b},list:[{x:2}]}").unwrap()));
        assert!(!contains(&whole, &parse("{b:{c:3}}").unwrap()));
        merge(&mut whole, &parse("{b:{c:9}}").unwrap());
        assert!(contains(&whole, &parse("{b:{c:9,d:3}}").unwrap()));
    }
}
