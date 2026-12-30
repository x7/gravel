use crate::data::blocks::BlockState;
use crate::item::{ItemStack, Slot};
use crate::nbt::{Compound, Tag};
use crate::world::Dimension;
use crate::world::level::double_list;
use crate::world::position::{BlockPos, ChunkPos, Vec3};

pub type Value = Option<Tag>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub dimension: Dimension,
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spot(pub Dimension, pub BlockPos);

pub trait Pack {
    fn pack(self) -> Value;
}

macro_rules! pack_plain {
    ($($kind:ty),* $(,)?) => {
        $(impl Pack for $kind {
            fn pack(self) -> Value {
                Some(self.into())
            }
        })*
    };
}

pack_plain!(i8, i16, i32, i64, f32, f64, bool, &str, String, Vec<u8>, Vec<i32>, Vec<Tag>, Compound, Tag);

impl<T: Pack> Pack for Option<T> {
    fn pack(self) -> Value {
        self.and_then(Pack::pack)
    }
}

impl Pack for u8 {
    fn pack(self) -> Value {
        Some(Tag::Int(self as i32))
    }
}

impl Pack for &Slot {
    fn pack(self) -> Value {
        self.as_ref().and_then(Pack::pack)
    }
}

impl Pack for &ItemStack {
    fn pack(self) -> Value {
        Some(item_tag(self))
    }
}

impl Pack for Vec3 {
    fn pack(self) -> Value {
        Some(double_list(&[self.x, self.y, self.z]))
    }
}

impl Pack for Place {
    fn pack(self) -> Value {
        let Place { pos, yaw, pitch, .. } = self;

        Some(double_list(&[
            self.dimension.id() as f64,
            pos.x,
            pos.y,
            pos.z,
            yaw as f64,
            pitch as f64,
        ]))
    }
}

impl Pack for Spot {
    fn pack(self) -> Value {
        Some(Tag::IntArray(vec![self.0.id(), self.1.x, self.1.y, self.1.z]))
    }
}

impl Pack for BlockState {
    fn pack(self) -> Value {
        Some(Tag::Int(self.0 as i32))
    }
}

pub fn item_tag(stack: &ItemStack) -> Tag {
    let mut ret = Compound::new().with("id", stack.id).with("Count", stack.count as i32).with("Damage", stack.damage);
    if let Some(tag) = &stack.tag {
        ret.set("tag", tag.as_ref().clone());
    }

    Tag::Compound(ret)
}

pub fn read_item(tag: &Tag) -> Slot {
    ItemStack::from_nbt(tag.as_compound()?)
}

pub fn items_tag<'a>(stacks: impl IntoIterator<Item = &'a ItemStack>) -> Tag {
    Tag::List(stacks.into_iter().map(item_tag).collect())
}

pub fn slots_tag(slots: &[Slot]) -> Tag {
    let one = |slot: &Slot| slot.as_ref().map_or_else(|| Tag::Compound(Compound::new()), item_tag);

    Tag::List(slots.iter().map(one).collect())
}

pub fn spots_tag(dimension: Dimension, spots: &[BlockPos]) -> Tag {
    let spots = spots.iter().flat_map(|pos| [pos.x, pos.y, pos.z]);

    Tag::IntArray(std::iter::once(dimension.id()).chain(spots).collect())
}

pub fn replaced_tag(dimension: Dimension, spots: &[(BlockPos, BlockState)]) -> Tag {
    let one = |(pos, state): &(BlockPos, BlockState)| {
        Tag::IntArray(vec![dimension.id(), pos.x, pos.y, pos.z, state.0 as i32])
    };

    Tag::List(spots.iter().map(one).collect())
}

pub fn strings_tag<T: AsRef<str>>(texts: impl IntoIterator<Item = T>) -> Tag {
    Tag::List(texts.into_iter().map(|text| Tag::from(text.as_ref())).collect())
}

pub fn ids_tag(ids: impl IntoIterator<Item = i32>) -> Tag {
    Tag::List(ids.into_iter().map(Tag::Int).collect())
}

impl Tag {
    pub fn truth(&self) -> bool {
        self.as_f64().is_some_and(|value| value != 0.0)
    }

    pub fn number(&self) -> i32 {
        self.as_f64().unwrap_or(0.0) as i32
    }

    pub fn as_list(&self) -> &[Tag] {
        match self {
            Tag::List(list) => list,
            _ => &[],
        }
    }

    pub fn as_ints(&self) -> &[i32] {
        match self {
            Tag::IntArray(ints) => ints,
            _ => &[],
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Tag::ByteArray(bytes) => bytes,
            _ => &[],
        }
    }

    pub fn as_vec(&self) -> Option<Vec3> {
        let parts: Vec<f64> = self.as_list().iter().filter_map(Tag::as_f64).collect();

        (parts.len() >= 3).then(|| Vec3::new(parts[0], parts[1], parts[2]))
    }

    pub fn as_place(&self) -> Option<Place> {
        let parts: Vec<f64> = self.as_list().iter().filter_map(Tag::as_f64).collect();
        if parts.len() < 6 {
            return None;
        }

        Some(Place {
            dimension: Dimension::from_id(parts[0] as i32),
            pos: Vec3::new(parts[1], parts[2], parts[3]),
            yaw: parts[4] as f32,
            pitch: parts[5] as f32,
        })
    }

    pub fn as_spot(&self) -> Option<Spot> {
        let ints = self.as_ints();
        if ints.len() < 4 {
            return None;
        }

        Some(Spot(Dimension::from_id(ints[0]), BlockPos::new(ints[1], ints[2], ints[3])))
    }

    pub fn as_spots(&self) -> Vec<BlockPos> {
        self.as_ints().as_chunks().0.iter().map(|[x, y, z]| BlockPos::new(*x, *y, *z)).collect()
    }
}

pub struct Args(pub Vec<Value>);

impl Args {
    pub fn get(&self, index: usize) -> Option<&Tag> {
        self.0.get(index + 1)?.as_ref()
    }

    pub fn number(&self, index: usize) -> i32 {
        self.get(index).map_or(0, Tag::number)
    }

    pub fn decimal(&self, index: usize) -> f64 {
        self.get(index).and_then(Tag::as_f64).unwrap_or(0.0)
    }

    pub fn flag(&self, index: usize) -> bool {
        self.get(index).is_some_and(Tag::truth)
    }

    pub fn text(&self, index: usize) -> &str {
        self.get(index).and_then(Tag::as_str).unwrap_or("")
    }

    pub fn id(&self, index: usize) -> Option<i32> {
        self.get(index).map(Tag::number)
    }

    pub fn item(&self, index: usize) -> Slot {
        read_item(self.get(index)?)
    }

    pub fn dimension(&self, index: usize) -> Dimension {
        Dimension::from_id(self.number(index))
    }

    pub fn block(&self, index: usize) -> BlockPos {
        BlockPos::new(self.number(index), self.number(index + 1), self.number(index + 2))
    }

    pub fn chunk(&self, index: usize) -> ChunkPos {
        ChunkPos::new(self.number(index), self.number(index + 1))
    }

    pub fn spot(&self, index: usize) -> Spot {
        self.get(index).and_then(Tag::as_spot).unwrap_or(Spot(Dimension::Overworld, BlockPos::default()))
    }

    pub fn place(&self, index: usize) -> Place {
        let nowhere = Place {
            dimension: Dimension::Overworld,
            pos: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
        };

        self.get(index).and_then(Tag::as_place).unwrap_or(nowhere)
    }
}
