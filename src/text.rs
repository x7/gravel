use serde_json::{Map, Value, json};

pub const COLORS: [&str; 16] = [
    "black",
    "dark_blue",
    "dark_green",
    "dark_aqua",
    "dark_red",
    "dark_purple",
    "gold",
    "gray",
    "dark_gray",
    "blue",
    "green",
    "aqua",
    "red",
    "light_purple",
    "yellow",
    "white",
];

const STYLES: [(char, &str); 5] = [
    ('k', "obfuscated"),
    ('l', "bold"),
    ('m', "strikethrough"),
    ('n', "underlined"),
    ('o', "italic"),
];

pub fn color_index(name: &str) -> Option<usize> {
    COLORS.iter().position(|color| *color == name)
}

fn is_code(letter: char) -> bool {
    matches!(letter.to_ascii_lowercase(), '0'..='9' | 'a'..='f' | 'k'..='o' | 'r')
}

pub fn colorize(text: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    let convert = |(idx, letter): (usize, &char)| match letter {
        '&' if letters.get(idx + 1).is_some_and(|next| is_code(*next)) => '§',
        other => *other,
    };

    letters.iter().enumerate().map(convert).collect()
}

pub fn strip(text: &str) -> String {
    let mut ret = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        if letter == '§' {
            letters.next();
            continue;
        }

        ret.push(letter);
    }

    ret
}

fn apply(style: &mut Map<String, Value>, code: char) {
    let code = code.to_ascii_lowercase();
    if let Some(color) = code.to_digit(16) {
        style.clear();
        style.insert("color".into(), COLORS[color as usize].into());
        return;
    }

    match STYLES.iter().find(|(known, _)| *known == code) {
        Some((_, name)) => {
            style.insert((*name).into(), true.into());
        }
        None => style.clear(),
    }
}

pub fn component(text: &str) -> Value {
    let mut parts = Vec::new();
    let mut style = Map::new();
    let mut pieces = text.split('§');
    let mut push = |style: &Map<String, Value>, text: &str| {
        if text.is_empty() {
            return;
        }

        let mut part = style.clone();
        part.insert("text".into(), text.into());
        parts.push(Value::Object(part));
    };
    push(&style, pieces.next().unwrap_or(""));
    for piece in pieces {
        let Some(code) = piece.chars().next() else {
            continue;
        };
        apply(&mut style, code);
        push(&style, &piece[code.len_utf8()..]);
    }

    if parts.len() == 1 {
        return parts.remove(0);
    }

    json!({ "text": "", "extra": parts })
}

pub fn json(text: &str) -> String {
    component(text).to_string()
}

fn is_component(value: &Value) -> bool {
    value.is_string() || value.is_object() || value.as_array().is_some_and(|list| list.iter().all(is_component))
}

pub fn parse_json(raw: &str) -> Result<Value, String> {
    let value = serde_json::from_str(raw).map_err(|error| format!("The text is not valid JSON: {error}"))?;

    Some(value)
        .filter(is_component)
        .ok_or_else(|| "The text has to be a JSON string, object or list".to_string())
}

pub fn plain_from_json(raw: &str) -> String {
    match serde_json::from_str(raw) {
        Ok(value) => flatten(&value),
        Err(_) => raw.to_string(),
    }
}

pub fn legacy_from_json(raw: &str) -> String {
    let value = serde_json::from_str(raw).unwrap_or_else(|_| raw.into());

    legacy(&value, "").trim_end_matches("§r").to_string()
}

fn legacy(value: &Value, outer: &str) -> String {
    if let Some(text) = value.as_str() {
        return format!("{outer}{text}");
    }

    if let Some(list) = value.as_array() {
        return list.iter().map(|part| legacy(part, outer)).collect();
    }

    let color = value["color"].as_str().and_then(color_index);
    let color = color.map_or(outer.to_string(), |index| format!("§{index:x}"));
    let marks = STYLES.iter().filter(|(_, name)| value[name].as_bool() == Some(true));
    let style = marks.fold(color, |style, (code, _)| format!("{style}§{code}"));
    let own = value["text"].as_str().or(value["translate"].as_str()).unwrap_or("");
    let own = match own.is_empty() {
        true => String::new(),
        false => format!("{style}{own}"),
    };
    let extra = value["extra"].as_array().into_iter().flatten().map(|part| legacy(part, &style));

    own + &extra.collect::<String>()
}

fn flatten(value: &Value) -> String {
    if let Some(text) = value.as_str() {
        return text.to_string();
    }

    if let Some(list) = value.as_array() {
        return list.iter().map(flatten).collect();
    }

    let own = value["text"].as_str().unwrap_or("");
    let extra: String = value["extra"].as_array().into_iter().flatten().map(flatten).collect();

    format!("{own}{extra}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_become_components() {
        let component = component("§chi §lyou");

        assert_eq!(component["extra"][0], json!({ "text": "hi ", "color": "red" }));
        assert_eq!(component["extra"][1], json!({ "text": "you", "color": "red", "bold": true }));
    }

    #[test]
    fn colors_survive_a_round_trip() {
        for text in ["plain", "§chi §lyou", "§6gold§r plain"] {
            assert_eq!(strip(&legacy_from_json(&json(text))), strip(text));
        }

        assert_eq!(legacy_from_json(&json("§chi §lyou")), "§chi §c§lyou");
        assert_eq!(legacy_from_json("{\"translate\":\"container.chest\"}"), "container.chest");
    }

    #[test]
    fn only_real_codes_are_replaced() {
        assert_eq!(colorize("&aTom & Jerry"), "§aTom & Jerry");
        assert_eq!(strip("§aTom"), "Tom");
    }
}
