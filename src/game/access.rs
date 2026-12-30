use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::log;
use crate::net::{format_uuid, parse_uuid};

#[derive(Clone, PartialEq, Default)]
pub struct Entry {
    pub uuid: u128,
    pub name: String,
    pub reason: String,
    pub source: String,
    pub created: i64,
    pub expires: Option<i64>,
}

#[derive(Default)]
pub struct Access {
    pub operators: Vec<Entry>,
    pub whitelist: Vec<Entry>,
    pub banned: Vec<Entry>,
    pub addresses: Vec<Entry>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum List {
    Operators,
    Whitelist,
    Banned,
    Addresses,
}

impl List {
    fn key(self) -> &'static str {
        ["name", "ip"][(self == List::Addresses) as usize]
    }

    fn is_ban(self) -> bool {
        matches!(self, List::Banned | List::Addresses)
    }

    fn file(self) -> &'static str {
        match self {
            List::Operators => "ops.json",
            List::Whitelist => "whitelist.json",
            List::Banned => "banned-players.json",
            List::Addresses => "banned-ips.json",
        }
    }
}

const DAY_SECONDS: i64 = 86400;
const NAME_DAYS: i64 = 30;
const NAMES: &str = "usercache.json";
const FOREVER: &str = "forever";

fn write_date(millis: i64) -> String {
    let seconds = millis.div_euclid(1000);
    let (days, clock) = (seconds.div_euclid(DAY_SECONDS), seconds.rem_euclid(DAY_SECONDS));
    let shifted = days + 719_468;
    let (era, day) = (shifted.div_euclid(146_097), shifted.rem_euclid(146_097));
    let years = (day - day / 1460 + day / 36524 - day / 146_096) / 365;
    let day = day - (365 * years + years / 4 - years / 100);
    let month = (5 * day + 2) / 153;
    let date = day - (153 * month + 2) / 5 + 1;
    let month = month + [3, -9][(month >= 10) as usize];
    let year = years + era * 400 + (month <= 2) as i64;
    let (hour, minute, second) = (clock / 3600, clock / 60 % 60, clock % 60);

    format!("{year:04}-{month:02}-{date:02} {hour:02}:{minute:02}:{second:02} +0000")
}

fn read_date(text: &str) -> Option<i64> {
    let parts: Vec<i64> = text.split([' ', '-', ':', '+']).filter_map(|part| part.parse().ok()).collect();
    let [year, month, date, hour, minute, second, zone] = *parts.as_slice() else {
        return None;
    };

    let year = year - (month <= 2) as i64;
    let day = (153 * (month + [-3, 9][(month <= 2) as usize]) + 2) / 5 + date - 1;
    let (era, years) = (year.div_euclid(400), year.rem_euclid(400));
    let days = era * 146_097 + years * 365 + years / 4 - years / 100 + day - 719_468;
    let away = (zone / 100 * 3600 + zone % 100 * 60) * [1, -1][text.contains(" -") as usize];

    Some((days * DAY_SECONDS + hour * 3600 + minute * 60 + second - away) * 1000)
}

pub fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);

    since.map_or(0, |since| since.as_millis() as i64)
}

fn read(file: &str) -> Vec<Value> {
    let Ok(text) = fs::read_to_string(file) else {
        return Vec::new();
    };

    match serde_json::from_str(&text) {
        Ok(Value::Array(list)) => list,
        _ => {
            log::error(&format!("{file} is broken, ignoring it"));
            Vec::new()
        }
    }
}

fn read_entries(list: List) -> Vec<Entry> {
    let entries = read(list.file());

    entries
        .iter()
        .filter_map(|entry| {
            let text = |key: &str| entry[key].as_str().unwrap_or("").to_string();
            let uuid = entry["uuid"].as_str().and_then(parse_uuid);
            let name = entry[list.key()].as_str()?.to_string();

            Some(Entry {
                uuid: uuid.or((list == List::Addresses).then_some(0))?,
                name,
                reason: text("reason"),
                source: text("source"),
                created: read_date(&text("created")).unwrap_or(0),
                expires: read_date(&text("expires")),
            })
        })
        .collect()
}

fn write(file: &str, entries: Vec<Value>) {
    let text = serde_json::to_string_pretty(&entries).unwrap();
    if let Err(error) = crate::world::level::write_safely(Path::new(file), text.as_bytes()) {
        log::error(&format!("Could not save {file}: {error}"));
    }
}

pub fn read_names() -> BTreeMap<u128, String> {
    let known = read(NAMES).into_iter();

    known
        .filter_map(|entry| Some((parse_uuid(entry["uuid"].as_str()?)?, entry["name"].as_str()?.to_string())))
        .collect()
}

pub fn write_names(names: &BTreeMap<u128, String>) {
    let entries = names.iter().map(|(uuid, name)| {
        json!({ "uuid": format_uuid(*uuid), "name": name, "expiresOn": write_date(now() + NAME_DAYS * DAY_SECONDS * 1000) })
    });

    write(NAMES, entries.collect());
}

impl Access {
    pub fn load() -> Self {
        Access {
            operators: read_entries(List::Operators),
            whitelist: read_entries(List::Whitelist),
            banned: read_entries(List::Banned),
            addresses: read_entries(List::Addresses),
        }
    }

    pub fn entries(&self, list: List) -> &Vec<Entry> {
        match list {
            List::Operators => &self.operators,
            List::Whitelist => &self.whitelist,
            List::Banned => &self.banned,
            List::Addresses => &self.addresses,
        }
    }

    fn entries_mut(&mut self, list: List) -> &mut Vec<Entry> {
        match list {
            List::Operators => &mut self.operators,
            List::Whitelist => &mut self.whitelist,
            List::Banned => &mut self.banned,
            List::Addresses => &mut self.addresses,
        }
    }

    fn save(&self, list: List) {
        let entries = self.entries(list).iter().map(|entry| {
            let mut ret = json!({ list.key(): entry.name });
            if list != List::Addresses {
                ret["uuid"] = format_uuid(entry.uuid).into();
            }

            if list == List::Operators {
                ret["level"] = 4.into();
            }

            if list.is_ban() {
                ret["created"] = write_date(entry.created).into();
                ret["source"] = entry.source.as_str().into();
                ret["expires"] = entry.expires.map_or(FOREVER.into(), write_date).into();
                ret["reason"] = entry.reason.as_str().into();
            }

            ret
        });

        write(list.file(), entries.collect());
    }

    pub fn contains(&self, list: List, uuid: u128) -> bool {
        self.entries(list).iter().any(|entry| entry.uuid == uuid)
    }

    pub fn add(&mut self, list: List, entry: Entry) {
        let entries = self.entries_mut(list);
        entries.retain(|known| known.uuid != entry.uuid || known.uuid == 0 && known.name != entry.name);
        entries.push(entry);
        self.save(list);
    }

    pub fn remove(&mut self, list: List, name: &str) -> bool {
        let entries = self.entries_mut(list);
        let before = entries.len();
        entries.retain(|entry| !entry.name.eq_ignore_ascii_case(name));
        let removed = entries.len() < before;
        self.save(list);

        removed
    }

    pub fn ban(&self, uuid: u128, ip: &str) -> Option<&Entry> {
        let now = now();
        let active = |entry: &&Entry| entry.expires.is_none_or(|expires| expires > now);
        let banned = self.banned.iter().filter(active).find(|entry| entry.uuid == uuid);

        banned.or_else(|| self.addresses.iter().filter(active).find(|entry| entry.name == ip))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ban_dates_survive_a_round_trip() {
        for (millis, text) in [
            (0, "1970-01-01 00:00:00 +0000"),
            (951_827_696_000, "2000-02-29 12:34:56 +0000"),
            (1_767_225_599_000, "2025-12-31 23:59:59 +0000"),
        ] {
            assert_eq!(write_date(millis), text);
            assert_eq!(read_date(text), Some(millis));
        }

        assert_eq!(read_date("2000-02-29 14:34:56 +0200"), Some(951_827_696_000));
        assert_eq!(read_date(FOREVER), None);
    }
}
