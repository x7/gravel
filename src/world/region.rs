use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::nbt::{self, Compound};

const SECTOR: usize = 4096;
const MAX_SECTORS: usize = 255;

pub struct RegionFile {
    file: File,
    locations: [u32; 1024],
    used: Vec<bool>,
}

fn sectors_of(location: u32) -> std::ops::Range<usize> {
    let start = (location >> 8) as usize;

    start..start + (location & 255) as usize
}

impl RegionFile {
    pub fn open(path: &Path) -> io::Result<Self> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }

        let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
        let len = file.metadata()?.len() as usize;
        if len < SECTOR * 2 {
            file.set_len(SECTOR as u64 * 2)?;
        }

        let mut header = [0; SECTOR];
        file.seek(SeekFrom::Start(0))?;
        file.read_exact(&mut header)?;
        let locations: [u32; 1024] =
            std::array::from_fn(|idx| u32::from_be_bytes(header[idx * 4..idx * 4 + 4].try_into().unwrap()));
        let mut used = vec![false; len.div_ceil(SECTOR).max(2)];
        used[..2].fill(true);
        for sector in locations.iter().flat_map(|location| sectors_of(*location)) {
            if let Some(slot) = used.get_mut(sector) {
                *slot = true;
            }
        }

        Ok(RegionFile { file, locations, used })
    }

    pub fn read(&mut self, index: usize) -> io::Result<Option<Compound>> {
        let sectors = sectors_of(self.locations[index]);
        if sectors.start < 2 || sectors.is_empty() {
            return Ok(None);
        }

        let mut header = [0; 5];
        self.file.seek(SeekFrom::Start((sectors.start * SECTOR) as u64))?;
        self.file.read_exact(&mut header)?;
        let len = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        if len == 0 || len > sectors.len() * SECTOR {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "chunk has a bad length"));
        }

        let mut data = vec![0; len - 1];
        self.file.read_exact(&mut data)?;
        match header[4] {
            1 => nbt::read_gzip(&data).map(Some),
            _ => nbt::read_zlib(&data).map(Some),
        }
    }

    fn find_space(&mut self, count: usize) -> usize {
        let mut run = 0;
        for (sector, used) in self.used.iter().enumerate().skip(2) {
            run = match used {
                true => 0,
                false => run + 1,
            };
            if run == count {
                return sector + 1 - count;
            }
        }

        let start = self.used.len() - run;
        self.used.resize(start + count, false);

        start
    }

    pub fn write(&mut self, index: usize, root: &Compound) -> io::Result<()> {
        let data = nbt::write_zlib(root)?;
        let count = (data.len() + 5).div_ceil(SECTOR);
        if count > MAX_SECTORS {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "chunk is too big to save"));
        }

        let start = self.find_space(count);
        let mut sector = Vec::with_capacity(count * SECTOR);
        sector.extend((data.len() as u32 + 1).to_be_bytes());
        sector.push(2);
        sector.extend(data);
        sector.resize(count * SECTOR, 0);
        self.file.seek(SeekFrom::Start((start * SECTOR) as u64))?;
        self.file.write_all(&sector)?;

        let old = sectors_of(self.locations[index]);
        let location = (start as u32) << 8 | count as u32;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as u32);
        self.write_header(index * 4, location)?;
        self.write_header(SECTOR + index * 4, now)?;
        self.locations[index] = location;
        self.used[start..start + count].fill(true);
        for sector in old.filter(|sector| *sector >= 2) {
            self.used[sector] = false;
        }

        Ok(())
    }

    fn write_header(&mut self, offset: usize, value: u32) -> io::Result<()> {
        self.file.seek(SeekFrom::Start(offset as u64))?;

        self.file.write_all(&value.to_be_bytes())
    }
}
