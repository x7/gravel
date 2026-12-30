use std::io::{self, Read};

use flate2::Compression;
use flate2::read::{GzDecoder, ZlibDecoder};
use flate2::write::{GzEncoder, ZlibEncoder};

const MAX_DEPTH: usize = 512;

#[derive(Clone, Debug, PartialEq)]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List(Vec<Tag>),
    Compound(Compound),
    IntArray(Vec<i32>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Compound {
    entries: Vec<(String, Tag)>,
}

impl Tag {
    fn kind(&self) -> u8 {
        match self {
            Tag::Byte(_) => 1,
            Tag::Short(_) => 2,
            Tag::Int(_) => 3,
            Tag::Long(_) => 4,
            Tag::Float(_) => 5,
            Tag::Double(_) => 6,
            Tag::ByteArray(_) => 7,
            Tag::String(_) => 8,
            Tag::List(_) => 9,
            Tag::Compound(_) => 10,
            Tag::IntArray(_) => 11,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Tag::Byte(value) => Some(*value as f64),
            Tag::Short(value) => Some(*value as f64),
            Tag::Int(value) => Some(*value as f64),
            Tag::Long(value) => Some(*value as f64),
            Tag::Float(value) => Some(*value as f64),
            Tag::Double(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Tag::Long(value) => Some(*value),
            other => other.as_f64().map(|value| value as i64),
        }
    }

    pub fn as_compound(&self) -> Option<&Compound> {
        match self {
            Tag::Compound(compound) => Some(compound),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Tag::String(text) => Some(text),
            _ => None,
        }
    }
}

macro_rules! tag_from {
    ($($source:ty => $variant:ident),* $(,)?) => {
        $(impl From<$source> for Tag {
            fn from(value: $source) -> Self {
                Tag::$variant(value)
            }
        })*
    };
}

tag_from! {
    i8 => Byte,
    i16 => Short,
    i32 => Int,
    i64 => Long,
    f32 => Float,
    f64 => Double,
    String => String,
    Vec<u8> => ByteArray,
    Vec<i32> => IntArray,
    Vec<Tag> => List,
    Compound => Compound,
}

impl From<bool> for Tag {
    fn from(value: bool) -> Self {
        Tag::Byte(value as i8)
    }
}

impl From<&str> for Tag {
    fn from(value: &str) -> Self {
        Tag::String(value.to_string())
    }
}

impl Compound {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, name: &str, value: impl Into<Tag>) -> Self {
        self.set(name, value);

        self
    }

    pub fn set(&mut self, name: &str, value: impl Into<Tag>) {
        let value = value.into();
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.0 == name) {
            entry.1 = value;
            return;
        }

        self.entries.push((name.to_string(), value));
    }

    pub fn remove(&mut self, name: &str) {
        self.entries.retain(|entry| entry.0 != name);
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Tag)> {
        self.entries.iter().map(|(name, tag)| (name.as_str(), tag))
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<&Tag> {
        let entry = self.entries.iter().find(|entry| entry.0 == name)?;

        Some(&entry.1)
    }

    pub fn number(&self, name: &str) -> Option<f64> {
        self.get(name)?.as_f64()
    }

    pub fn int(&self, name: &str) -> Option<i64> {
        self.get(name)?.as_i64()
    }

    pub fn int_or(&self, name: &str, fallback: i64) -> i64 {
        self.int(name).unwrap_or(fallback)
    }

    pub fn string(&self, name: &str) -> Option<&str> {
        self.get(name)?.as_str()
    }

    pub fn compound(&self, name: &str) -> Option<&Compound> {
        self.get(name)?.as_compound()
    }

    pub fn list(&self, name: &str) -> &[Tag] {
        match self.get(name) {
            Some(Tag::List(list)) => list,
            _ => &[],
        }
    }

    pub fn bytes(&self, name: &str) -> Option<&[u8]> {
        match self.get(name) {
            Some(Tag::ByteArray(bytes)) => Some(bytes),
            _ => None,
        }
    }

    pub fn doubles<const N: usize>(&self, name: &str) -> Option<[f64; N]> {
        let list = self.list(name);
        if list.len() != N {
            return None;
        }

        let mut ret = [0.0; N];
        for (idx, tag) in list.iter().enumerate() {
            ret[idx] = tag.as_f64()?;
        }

        Some(ret)
    }
}

fn write_string(out: &mut Vec<u8>, text: &str) {
    let len = text.floor_char_boundary(u16::MAX as usize);
    out.extend((len as u16).to_be_bytes());
    out.extend(&text.as_bytes()[..len]);
}

fn write_payload(out: &mut Vec<u8>, tag: &Tag) {
    match tag {
        Tag::Byte(value) => out.push(*value as u8),
        Tag::Short(value) => out.extend(value.to_be_bytes()),
        Tag::Int(value) => out.extend(value.to_be_bytes()),
        Tag::Long(value) => out.extend(value.to_be_bytes()),
        Tag::Float(value) => out.extend(value.to_be_bytes()),
        Tag::Double(value) => out.extend(value.to_be_bytes()),
        Tag::ByteArray(bytes) => {
            out.extend((bytes.len() as i32).to_be_bytes());
            out.extend(bytes);
        }
        Tag::String(text) => write_string(out, text),
        Tag::List(list) => {
            out.push(list.first().map_or(0, Tag::kind));
            out.extend((list.len() as i32).to_be_bytes());
            list.iter().for_each(|item| write_payload(out, item));
        }
        Tag::Compound(compound) => write_compound(out, compound),
        Tag::IntArray(ints) => {
            out.extend((ints.len() as i32).to_be_bytes());
            ints.iter().for_each(|value| out.extend(value.to_be_bytes()));
        }
    }
}

fn write_compound(out: &mut Vec<u8>, compound: &Compound) {
    for (name, tag) in &compound.entries {
        out.push(tag.kind());
        write_string(out, name);
        write_payload(out, tag);
    }

    out.push(0);
}

pub fn write_root(out: &mut Vec<u8>, root: &Compound) {
    out.push(10);
    write_string(out, "");
    write_compound(out, root);
}

pub fn pack(values: &[Option<Tag>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(64);
    out.extend((values.len() as u16).to_be_bytes());
    for value in values {
        out.push(value.as_ref().map_or(0, Tag::kind));
        value.iter().for_each(|tag| write_payload(&mut out, tag));
    }

    out
}

pub fn unpack(mut input: &[u8]) -> io::Result<Vec<Option<Tag>>> {
    let len = u16::from_be_bytes(take_array(&mut input)?);
    let mut read = || match take(&mut input, 1)?[0] {
        0 => Ok(None),
        kind => read_payload(&mut input, kind, 0).map(Some),
    };

    (0..len).map(|_| read()).collect()
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn take<'a>(input: &mut &'a [u8], len: usize) -> io::Result<&'a [u8]> {
    if input.len() < len {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }

    let (head, tail) = input.split_at(len);
    *input = tail;

    Ok(head)
}

fn take_array<const N: usize>(input: &mut &[u8]) -> io::Result<[u8; N]> {
    Ok(take(input, N)?.try_into().unwrap())
}

fn read_string(input: &mut &[u8]) -> io::Result<String> {
    let len = u16::from_be_bytes(take_array(input)?);
    let bytes = take(input, len as usize)?;

    Ok(String::from_utf8_lossy(bytes).into_owned())
}

fn read_len(input: &mut &[u8]) -> io::Result<usize> {
    let len = i32::from_be_bytes(take_array(input)?);

    Ok(len.max(0) as usize)
}

fn read_payload(input: &mut &[u8], kind: u8, depth: usize) -> io::Result<Tag> {
    if depth > MAX_DEPTH {
        return Err(invalid("nbt is nested too deeply"));
    }

    let tag = match kind {
        1 => Tag::Byte(i8::from_be_bytes(take_array(input)?)),
        2 => Tag::Short(i16::from_be_bytes(take_array(input)?)),
        3 => Tag::Int(i32::from_be_bytes(take_array(input)?)),
        4 => Tag::Long(i64::from_be_bytes(take_array(input)?)),
        5 => Tag::Float(f32::from_be_bytes(take_array(input)?)),
        6 => Tag::Double(f64::from_be_bytes(take_array(input)?)),
        7 => {
            let len = read_len(input)?;
            Tag::ByteArray(take(input, len)?.to_vec())
        }
        8 => Tag::String(read_string(input)?),
        9 => read_list(input, depth)?,
        10 => Tag::Compound(read_compound(input, depth)?),
        11 => {
            let len = read_len(input)?;
            let bytes = take(input, len.saturating_mul(4))?;
            let ints = bytes.as_chunks().0.iter().map(|raw| i32::from_be_bytes(*raw));
            Tag::IntArray(ints.collect())
        }
        _ => return Err(invalid("unknown nbt tag")),
    };

    Ok(tag)
}

fn read_list(input: &mut &[u8], depth: usize) -> io::Result<Tag> {
    let kind = take(input, 1)?[0];
    let len = read_len(input)?;
    if kind == 0 {
        return Ok(Tag::List(Vec::new()));
    }

    let mut list = Vec::with_capacity(len.min(1024));
    for _ in 0..len {
        list.push(read_payload(input, kind, depth + 1)?);
    }

    Ok(Tag::List(list))
}

fn read_compound(input: &mut &[u8], depth: usize) -> io::Result<Compound> {
    let mut compound = Compound::new();
    loop {
        let kind = take(input, 1)?[0];
        if kind == 0 {
            return Ok(compound);
        }

        let name = read_string(input)?;
        let tag = read_payload(input, kind, depth + 1)?;
        compound.entries.push((name, tag));
    }
}

pub fn read_root(input: &mut &[u8]) -> io::Result<Compound> {
    if take(input, 1)?[0] != 10 {
        return Err(invalid("nbt root is not a compound"));
    }

    read_string(input)?;

    read_compound(input, 0)
}

fn read_from(mut source: impl Read) -> io::Result<Compound> {
    let mut raw = Vec::new();
    source.read_to_end(&mut raw)?;

    read_root(&mut raw.as_slice())
}

pub fn read_gzip(data: &[u8]) -> io::Result<Compound> {
    read_from(GzDecoder::new(data))
}

pub fn read_zlib(data: &[u8]) -> io::Result<Compound> {
    read_from(ZlibDecoder::new(data))
}

pub fn write_gzip(root: &Compound) -> io::Result<Vec<u8>> {
    let mut raw = Vec::new();
    write_root(&mut raw, root);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    io::Write::write_all(&mut encoder, &raw)?;

    encoder.finish()
}

pub fn write_zlib(root: &Compound) -> io::Result<Vec<u8>> {
    let mut raw = Vec::new();
    write_root(&mut raw, root);
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    io::Write::write_all(&mut encoder, &raw)?;

    encoder.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Compound {
        Compound::new()
            .with("name", "Bananrama")
            .with("numbers", vec![1, -2, 3])
            .with("list", vec![Tag::Double(0.5), Tag::Double(-1.0)])
            .with("inner", Compound::new().with("flag", true).with("long", i64::MIN))
    }

    #[test]
    fn survives_a_round_trip() {
        let packed = write_gzip(&sample()).unwrap();

        assert_eq!(read_gzip(&packed).unwrap(), sample());
    }

    #[test]
    fn rejects_cut_off_data() {
        let mut raw = Vec::new();
        write_root(&mut raw, &sample());
        for len in 0..raw.len() {
            assert!(read_root(&mut &raw[..len]).is_err());
        }
    }
}
