pub mod blocks;
pub mod effects;
pub mod enchantments;
pub mod items;
pub mod recipes;
pub mod smelting;
pub mod special;

use serde_json::Value;

use crate::version::{self, Data};

pub fn table(pick: impl Fn(&Data) -> &'static str) -> Value {
    serde_json::from_str(pick(&version::current().data)).expect("a built-in data file is broken")
}

macro_rules! ids {
    ($kind:ty; $($name:ident = $value:expr),* $(,)?) => {
        $(pub const $name: $kind = $value;)*
    };
}

pub(crate) use ids;
