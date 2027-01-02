mod config;
mod data;
mod game;
mod item;
mod log;
mod nbt;
mod net;
mod random;
mod snbt;
mod text;
mod version;
mod world;

use std::io::BufRead;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crossbeam_channel::{Receiver, Sender, unbounded};
use tokio::net::TcpListener;
use tokio::runtime::Runtime;

use config::Config;
use game::{Game, Setup};
use net::crypto::ServerKey;
use net::{Gate, Joined, Question, Status};
use world::generator::Generator;
use world::level::Level;
use world::loader::ChunkLoader;
use world::storage::Storage;
use world::{Dimension, World};

const CONFIG: &str = "gravel.toml";
const HELP: &str = "Gravel, a Minecraft server

Usage: gravel [options]

  --version <version>   Minecraft version to run, from a1.2.0 to 1.8.9
  --port <port>         Port to listen on
  --world <folder>      World folder
  --offline             Let anyone join without checking their account
  --help                Show this text

Everything else is in gravel.toml, which is created on the first start.";

fn read_arguments(config: &mut Config) -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--version" => config.version = value()?,
            "--port" => config.port = value()?.parse().map_err(|_| "The port has to be a number".to_string())?,
            "--world" => config.world.folder = value()?,
            "--offline" => config.online_mode = false,
            other => return Err(format!("Unknown option {other}, try --help")),
        }
    }

    Ok(())
}

fn open_world(config: &Config, level: &Level, dimension: Dimension) -> World {
    let folder = Path::new(&config.world.folder).join(dimension.folder()).join("region");
    let generator = Generator::new(&config.world.generator, dimension, level.seed, config.world.structures);
    let cores = std::thread::available_parallelism().map_or(2, |cores| cores.get());
    let threads = match dimension {
        Dimension::Overworld => (cores / 2).clamp(1, 6),
        _ => (cores / 4).clamp(1, 2),
    };
    let loader = ChunkLoader::start(Storage::new(folder), generator, dimension.has_sky(), threads);

    World::new(dimension, loader, level.age)
}

fn read_favicon() -> Option<String> {
    let image = std::fs::read("server-icon.png").ok()?;

    Some(format!("data:image/png;base64,{}", net::base64(&image)))
}

fn listen(
    runtime: &Runtime,
    config: &Config,
    joined: Sender<Joined>,
    questions: Sender<Question>,
) -> Result<Arc<Gate>, String> {
    let address = format!("{}:{}", config.address, config.port);
    let listener = runtime.block_on(TcpListener::bind(&address));
    let listener = listener.map_err(|error| format!("Could not listen on {address}: {error}"))?;
    let gate = Arc::new(Gate {
        online_mode: config.online_mode && !config.bungeecord,
        bungeecord: config.bungeecord,
        compression: usize::try_from(config.compression).ok(),
        key: ServerKey::generate(),
        status: Mutex::new(Status {
            motd: text::colorize(&config.motd),
            max_players: config.max_players,
            favicon: read_favicon(),
            ..Status::default()
        }),
        joined,
        asks: AtomicBool::new(false),
        questions,
    });
    runtime.spawn(net::listen(listener, gate.clone()));

    Ok(gate)
}

fn read_console(runtime: &Runtime) -> Receiver<String> {
    let (lines, console) = unbounded();
    let signals = lines.clone();
    runtime.spawn(async move {
        net::wait_for_shutdown().await;
        let _ = signals.send("stop".to_string());
    });
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock().lines();
        while let Some(Ok(line)) = input.next() {
            let _ = lines.send(line);
        }
    });

    console
}

fn start() -> Result<(), String> {
    if std::env::args().any(|arg| matches!(arg.as_str(), "--help" | "-h")) {
        println!("{HELP}");
        return Ok(());
    }

    let mut config = config::load(Path::new(CONFIG))?;
    read_arguments(&mut config)?;

    let Some(chosen) = version::find(&config.version) else {
        let known: Vec<&str> = version::ALL.iter().map(|version| version.name).collect();
        return Err(format!("Gravel can not run {} yet, only {}", config.version, known.join(" and ")));
    };
    version::select(chosen);

    let started = Instant::now();
    config.view_distance = config.view_distance.clamp(2, 16);
    log::open(Path::new("logs"));
    log::info(&format!("Starting Gravel {} for Minecraft {}", env!("CARGO_PKG_VERSION"), chosen.name));
    let folder = PathBuf::from(&config.world.folder);
    let level = Level::load(&folder).map_err(|error| format!("Could not read level.dat: {error}"))?;
    let mut level = level.unwrap_or_else(|| Level::new(config.seed()));
    let worlds: Vec<World> = Dimension::ALL.map(|dimension| open_world(&config, &level, dimension)).into();
    level.spawn = level.spawn.or_else(|| worlds[0].loader.spawn_height());

    let runtime = Runtime::new().map_err(|error| format!("Could not start: {error}"))?;
    let (sender, joined) = unbounded();
    let (asker, questions) = unbounded();
    let gate = listen(&runtime, &config, sender, asker)?;
    let console = read_console(&runtime);
    if !config.online_mode && !config.bungeecord {
        log::warn("Online mode is off, so people can join with any name");
    }

    let port = config.port;
    let mut game = Game::new(Setup {
        config,
        gate,
        joined,
        console,
        questions,
        folder,
        level,
        worlds,
    });
    game.prepare();
    log::info(&format!("Ready in {:.1}s on port {port}, type help for commands", started.elapsed().as_secs_f32()));
    if catch_unwind(AssertUnwindSafe(|| game.run())).is_err() {
        log::error("The server crashed, saving the world");
        game.shut_down();
        return Err("The server crashed, the problem is printed above".into());
    }

    Ok(())
}

fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            log::error(&problem);
            ExitCode::FAILURE
        }
    }
}
