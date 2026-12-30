mod being;
mod boards;
pub mod desk;
pub mod hooks;
mod java;
mod libraries;
pub mod person;
pub mod pockets;
mod realm;
pub mod wire;

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use jni_sys::{JNIEnv, jbyteArray, jclass};

use super::Game;
use crate::log;
use crate::nbt::{Tag, pack, unpack};
use java::Java;
use wire::{Args, Value};

const FOLDER: &str = "plugins";

type Call = fn(&mut Game, &Args) -> Value;
type Calls = &'static [(&'static str, Call)];

thread_local! {
    static GAME: Cell<*mut Game> = const { Cell::new(null_mut()) };
}

pub struct Plugins {
    java: Rc<Java>,
    calls: HashMap<&'static str, Call>,
    wanted: HashSet<String>,
}

#[macro_export]
macro_rules! values {
    ($($value:expr),* $(,)?) => {
        vec![$($crate::game::plugins::wire::Pack::pack($value)),*]
    };
}

#[macro_export]
macro_rules! fire {
    ($game:expr, $name:expr $(, $value:expr)* $(,)?) => {
        match $game.wants($name) {
            true => {
                let values = $crate::values![$($value),*];
                $game.ask($name, values)
            }
            false => None,
        }
    };
}

#[macro_export]
macro_rules! refused {
    ($($part:tt)*) => {
        $crate::fire!($($part)*).is_some_and(|reply| reply.is_refusal())
    };
}

extern "system" fn answer(env: *mut JNIEnv, _: jclass, request: jbyteArray) -> jbyteArray {
    let request = unsafe { java::read_bytes(env, request) };
    let reply = catch_unwind(AssertUnwindSafe(|| {
        let game = GAME.get();
        match game.is_null() {
            true => Err("The server is not ready".to_string()),
            false => unsafe { &mut *game }.answer_plugin(&request),
        }
    }));

    match reply.unwrap_or_else(|_| Err("The server could not do this".into())) {
        Ok(reply) => unsafe { java::write_bytes(env, &reply) },
        Err(problem) => unsafe { java::throw(env, &problem) },
    }
}

fn has_plugins() -> bool {
    let files = std::fs::read_dir(FOLDER).into_iter().flatten().flatten();

    files.into_iter().any(|file| file.path().extension().is_some_and(|kind| kind == "jar"))
}

fn names(list: &Tag) -> HashSet<String> {
    list.as_list().iter().filter_map(Tag::as_str).map(str::to_string).collect()
}

impl Tag {
    pub fn is_refusal(&self) -> bool {
        matches!(self, Tag::Byte(1))
    }
}

impl Game {
    pub fn start_plugins(&mut self) {
        if !has_plugins() {
            return;
        }

        if let Err(problem) = self.start_java() {
            log::error(&format!("Plugins are off. {problem}"));
        }
    }

    fn start_java(&mut self) -> Result<(), String> {
        let library = java::find(&self.config.plugins.java)?;
        let class_path = libraries::class_path()?;
        log::info(&format!("Starting plugins with {}", library.display()));
        let java = Java::start(Path::new(&library), &class_path, answer)?;
        let calls = [
            being::CALLS,
            boards::CALLS,
            desk::CALLS,
            person::CALLS,
            pockets::CALLS,
            realm::CALLS,
        ];
        self.plugins = Some(Plugins {
            java: Rc::new(java),
            calls: calls.into_iter().flatten().copied().collect(),
            wanted: HashSet::new(),
        });
        self.gate.asks.store(true, Ordering::Relaxed);
        let wanted = self.ask("start", Vec::new());
        if wanted.is_none() {
            self.plugins = None;
            self.gate.asks.store(false, Ordering::Relaxed);
            return Err("They could not start, the problem is printed above".into());
        }

        self.listen_for(wanted);

        Ok(())
    }

    fn listen_for(&mut self, wanted: Value) {
        if let (Some(plugins), Some(wanted)) = (&mut self.plugins, wanted) {
            plugins.wanted = names(&wanted);
        }
    }

    pub fn stop_plugins(&mut self) {
        self.ask("stop", Vec::new());
        self.plugins = None;
    }

    pub fn tick_plugins(&mut self) {
        let wanted = self.ask("tick", Vec::new());
        self.listen_for(wanted);
    }

    pub fn pause(&mut self, time: Duration) {
        if self.plugins.is_none() {
            return std::thread::sleep(time);
        }

        self.ask("rest", values![time.as_nanos() as i64]);
    }

    pub fn has_plugins(&self) -> bool {
        self.plugins.is_some()
    }

    pub fn wants(&self, event: &str) -> bool {
        self.plugins.as_ref().is_some_and(|plugins| plugins.wanted.contains(event))
    }

    pub fn ask(&mut self, name: &str, args: Vec<Value>) -> Value {
        let java = self.plugins.as_ref()?.java.clone();
        let mut values = Vec::with_capacity(args.len() + 1);
        values.push(Some(name.into()));
        values.extend(args);
        let request = pack(&values);
        let before = GAME.replace(self);
        let reply = java.call(&request);
        GAME.set(before);

        unpack(&reply).ok()?.into_iter().next()?
    }

    fn answer_plugin(&mut self, request: &[u8]) -> Result<Vec<u8>, String> {
        let args = Args(unpack(request).map_err(|error| error.to_string())?);
        let name = args.0.first().and_then(Option::as_ref).and_then(Tag::as_str).unwrap_or("");
        let call = self.plugins.as_ref().and_then(|plugins| plugins.calls.get(name)).copied();
        let call = call.ok_or_else(|| format!("Gravel does not know {name}"))?;

        Ok(pack(&[call(self, &args)]))
    }
}
