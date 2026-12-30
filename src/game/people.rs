use std::collections::{BTreeMap, HashMap};
use std::sync::{LazyLock, RwLock};

use super::access;
use crate::net::{format_uuid, offline_uuid, parse_uuid};
use crate::version::rules;

#[derive(Default)]
struct People {
    names: BTreeMap<u128, String>,
    ids: HashMap<String, u128>,
}

static PEOPLE: LazyLock<RwLock<People>> = LazyLock::new(|| {
    let mut people = People::default();
    access::read_names().into_iter().for_each(|(uuid, name)| people.add(uuid, name));

    RwLock::new(people)
});

impl People {
    fn add(&mut self, uuid: u128, name: String) {
        self.ids.insert(name.to_lowercase(), uuid);
        self.names.insert(uuid, name);
    }
}

pub fn remember(uuid: u128, name: &str) {
    let mut people = PEOPLE.write().unwrap();
    let is_new = people.names.get(&uuid).is_none_or(|known| known != name);
    people.add(uuid, name.to_string());
    if is_new {
        access::write_names(&people.names);
    }
}

pub fn name_of(uuid: u128) -> Option<String> {
    PEOPLE.read().unwrap().names.get(&uuid).cloned()
}

pub fn id_of(name: &str) -> Option<u128> {
    PEOPLE.read().unwrap().ids.get(&name.to_lowercase()).copied()
}

pub fn label(uuid: u128) -> String {
    let id = || format_uuid(uuid);

    match rules().people_by_name {
        true => name_of(uuid).unwrap_or_else(id),
        false => id(),
    }
}

pub fn identify(label: &str) -> Option<u128> {
    if label.is_empty() {
        return None;
    }

    if let Some(known) = parse_uuid(label).or_else(|| id_of(label)) {
        return Some(known);
    }

    let uuid = offline_uuid(label);
    PEOPLE.write().unwrap().add(uuid, label.to_string());

    Some(uuid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_are_found_by_id_and_by_name() {
        let uuid = offline_uuid("Notch");
        assert_eq!(identify(&format_uuid(uuid)), Some(uuid));
        assert_eq!(identify("Notch"), Some(uuid));
        assert_eq!(id_of("notch"), Some(uuid));
        assert_eq!(name_of(uuid).as_deref(), Some("Notch"));
        assert_eq!(identify(""), None);

        let written = [format_uuid(uuid), "Notch".to_string()][rules().people_by_name as usize].clone();
        assert_eq!(label(uuid), written);
    }
}
