use std::fmt::Write;
use std::fs;
use std::time::{Duration, Instant};

use super::Game;
use crate::world::level::write_safely;

type Phase = (&'static str, fn(&mut Game));

pub const PHASES: [Phase; 21] = [
    ("console", Game::run_console),
    ("logins", Game::accept_players),
    ("plugins", Game::tick_plugins),
    ("packets", Game::read_packets),
    ("time and weather", Game::tick_time_and_weather),
    ("new chunks", Game::receive_chunks),
    ("pistons", Game::tick_pistons),
    ("block ticks", Game::tick_blocks),
    ("containers", Game::tick_containers),
    ("entities", Game::tick_entities),
    ("players", Game::tick_players),
    ("maps", Game::tick_maps),
    ("spawning", Game::spawn_mobs),
    ("sieges", Game::tick_siege),
    ("dragon", Game::wake_dragon),
    ("block changes", Game::send_block_changes),
    ("entity tracking", Game::track_entities),
    ("chunk sending", Game::stream_chunks),
    ("windows", Game::sync_windows),
    ("connections", Game::keep_connections),
    ("saving", Game::autosave),
];

pub struct Profile {
    started: Instant,
    first_tick: i64,
    spent: [Duration; PHASES.len()],
}

impl Game {
    pub fn run_phases(&mut self) {
        for (idx, (_, phase)) in PHASES.iter().enumerate() {
            let started = Instant::now();
            phase(self);
            if let Some(profile) = &mut self.profile {
                profile.spent[idx] += started.elapsed();
            }
        }
    }

    pub fn start_profile(&mut self) -> Result<String, String> {
        if self.profile.is_some() {
            return Err("The profiler is already running".into());
        }

        self.profile = Some(Profile {
            started: Instant::now(),
            first_tick: self.tick,
            spent: [Duration::ZERO; PHASES.len()],
        });

        Ok("Started the profiler, /debug stop writes the results".into())
    }

    pub fn stop_profile(&mut self) -> Result<String, String> {
        let profile = self.profile.take().ok_or("The profiler is not running, use /debug start")?;
        let ticks = self.tick - profile.first_tick;
        let seconds = profile.started.elapsed().as_secs_f64();
        let total: Duration = profile.spent.iter().sum();
        let mut report = format!("Ticks: {ticks} in {seconds:.2} seconds\n\n");
        let mut parts: Vec<(&str, Duration)> = PHASES.iter().map(|(name, _)| *name).zip(profile.spent).collect();
        parts.sort_by_key(|(_, spent)| std::cmp::Reverse(*spent));
        for (name, spent) in parts {
            let share = spent.as_secs_f64() / total.as_secs_f64().max(1e-9) * 100.0;
            let average = spent.as_secs_f64() * 1000.0 / ticks.max(1) as f64;
            writeln!(report, "{name:<18} {share:>6.2}%  {average:>8.3} ms per tick").unwrap();
        }

        let numbers = fs::read_dir("debug").map_or(0, |files| files.count());
        let path = format!("debug/profile-{}.txt", numbers + 1);
        write_safely(path.as_ref(), report.as_bytes()).map_err(|error| format!("Could not write {path}: {error}"))?;

        Ok(format!("Watched {ticks} ticks, {:.1} per second. Wrote {path}", ticks as f64 / seconds))
    }
}
