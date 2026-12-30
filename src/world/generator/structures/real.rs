use super::plan::Bounds;
use crate::world::position::{ChunkPos, Face};

const FACINGS: [Face; 4] = [Face::South, Face::West, Face::North, Face::East];

pub fn row(name: &str, depth: i32, facing: Option<Face>, bounds: &Bounds) -> String {
    let facing = facing.and_then(|facing| FACINGS.iter().position(|face| *face == facing));
    let facing = facing.map_or("-".into(), |index| index.to_string());
    let (low, high) = (bounds.low, bounds.high);

    format!("{name} {depth} {facing} {} {} {} {} {} {}", low.x, low.y, low.z, high.x, high.y, high.z)
}

pub fn compare(kind: &str, ours: impl Fn(i64, ChunkPos) -> Vec<String>, real: impl Fn(Vec<&str>, &str) -> String) {
    let folder = std::env::var("GRAVEL_REFERENCE").unwrap();
    let files = std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.path());
    let files: Vec<_> = files.filter(|path| path.extension().is_some_and(|end| end == kind)).collect();
    assert!(!files.is_empty(), "no {kind} lists");
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        let (head, lines) = text.split_once('\n').unwrap();
        let head: Vec<i64> = head.split(' ').map(|part| part.parse().unwrap()).collect();
        let ours = ours(head[0], ChunkPos::new(head[1] as i32, head[2] as i32));
        let real: Vec<String> = lines.lines().map(|line| real(line.split(' ').take(9).collect(), line)).collect();
        let lost: Vec<&String> = real.iter().filter(|line| !ours.contains(line)).collect();
        println!("{kind} {head:?}: {} rooms, {} real, {} missing", ours.len(), real.len(), lost.len());
        assert!(lost.is_empty(), "{lost:#?}");
    }
}
