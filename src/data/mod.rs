pub mod blocks;
pub mod effects;
pub mod enchantments;
pub mod items;
pub mod recipes;
pub mod smelting;
pub mod special;

use serde_json::Value;

macro_rules! table {
    ($name:literal) => {
        $crate::data::parse(include_str!(concat!("../../data/1.8.9/", $name, ".json")))
    };
}

pub(crate) use table;

pub fn parse(text: &str) -> Value {
    serde_json::from_str(text).expect("a built-in data file is broken")
}

macro_rules! ids {
    ($kind:ty; $($name:ident = $value:expr),* $(,)?) => {
        $(pub const $name: $kind = $value;)*
    };
}

pub(crate) use ids;
