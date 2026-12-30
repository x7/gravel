use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::log;
use crate::world::level::write_safely;

const FOLDER: &str = "libraries";
const BRIDGE: &[u8] = include_bytes!("../../../data/bridge.jar");
const LARGEST: u64 = 32 << 20;

struct Library {
    url: &'static str,
    sha256: &'static str,
}

const fn library(url: &'static str, sha256: &'static str) -> Library {
    Library { url, sha256 }
}

const LIBRARIES: [Library; 10] = [
    library(
        "https://hub.spigotmc.org/nexus/content/repositories/snapshots/org/spigotmc/spigot-api/1.8.8-R0.1-SNAPSHOT/spigot-api-1.8.8-R0.1-20160221.082514-43.jar",
        "bc50bbc4d8226d75d0d75460828567b4580841d5987cae5c1d89b321f8ffc071",
    ),
    library(
        "https://hub.spigotmc.org/nexus/content/groups/public/net/md-5/bungeecord-chat/1.8-SNAPSHOT/bungeecord-chat-1.8-20160221.214602-128.jar",
        "a9396cc8ac1a58ba7063341aa9a875cb1694d516f8cb3b2896297be27cb89d79",
    ),
    library(
        "https://repo1.maven.org/maven2/com/google/guava/guava/17.0/guava-17.0.jar",
        "8c36a80ea613d0b6b8040a17cf837c5bbe3677bc1b06a058a6c174fdb787ebbc",
    ),
    library(
        "https://repo1.maven.org/maven2/commons-lang/commons-lang/2.6/commons-lang-2.6.jar",
        "50f11b09f877c294d56f24463f47d28f929cf5044f648661c0f0cfbae9a2f49c",
    ),
    library(
        "https://repo1.maven.org/maven2/org/yaml/snakeyaml/1.15/snakeyaml-1.15.jar",
        "79ea8aac6590f49ee8390c2f17ed9343079e85b44158a097b301dfee42af86ec",
    ),
    library(
        "https://repo1.maven.org/maven2/com/googlecode/json-simple/json-simple/1.1.1/json-simple-1.1.1.jar",
        "4e69696892b88b41c55d49ab2fdcc21eead92bf54acc588c0050596c3b75199c",
    ),
    library(
        "https://repo1.maven.org/maven2/com/google/code/gson/gson/2.2.4/gson-2.2.4.jar",
        "c0328cd07ca9e363a5acd00c1cf4afe8cf554bd6d373834981ba05cebec687fb",
    ),
    library(
        "https://repo1.maven.org/maven2/org/avaje/ebean/2.8.1/ebean-2.8.1.jar",
        "5702b648180bce594895d7af12c6f5d156dbe140615becb624f797c64d833c90",
    ),
    library(
        "https://repo1.maven.org/maven2/org/xerial/sqlite-jdbc/3.7.2/sqlite-jdbc-3.7.2.jar",
        "f1191cabd6ae91f32bb606241c4010e039a595fecc2c6921f09504c88a431774",
    ),
    library(
        "https://repo1.maven.org/maven2/mysql/mysql-connector-java/5.1.14/mysql-connector-java-5.1.14.jar",
        "16494132a687aebb71c6390ee57d36da2dff8a1e6198d4755bf838e438f4214c",
    ),
];

impl Library {
    fn name(&self) -> &'static str {
        self.url.rsplit('/').next().unwrap()
    }

    fn matches(&self, data: &[u8]) -> bool {
        let hash = Sha256::digest(data);

        hash.iter().map(|byte| format!("{byte:02x}")).collect::<String>() == self.sha256
    }

    fn ready(&self) -> Result<PathBuf, String> {
        let path = Path::new(FOLDER).join(self.name());
        if fs::read(&path).is_ok_and(|data| self.matches(&data)) {
            return Ok(path);
        }

        log::info(&format!("Downloading {}", self.name()));
        let fail = |error: String| format!("Could not download {}: {error}", self.url);
        let reply = ureq::get(self.url).call().map_err(|error| fail(error.to_string()))?;
        let mut data = Vec::new();
        reply.into_reader().take(LARGEST).read_to_end(&mut data).map_err(|error| fail(error.to_string()))?;
        if !self.matches(&data) {
            return Err(fail("the file is not the expected one".into()));
        }

        write_safely(&path, &data).map_err(|error| fail(error.to_string()))?;

        Ok(path)
    }
}

pub fn class_path() -> Result<String, String> {
    let bridge = Path::new(FOLDER).join("gravel-bridge.jar");
    write_safely(&bridge, BRIDGE).map_err(|error| format!("Could not write {}: {error}", bridge.display()))?;
    let mut paths = vec![bridge];
    for library in &LIBRARIES {
        paths.push(library.ready()?);
    }

    let joined = std::env::join_paths(paths).map_err(|error| error.to_string())?;

    joined.into_string().map_err(|_| "The server folder has a name Java can not read".into())
}
