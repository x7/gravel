use super::Game;
use super::commands;
use super::plugins::wire::strings_tag;
use crate::log;
use crate::nbt::Tag;
use crate::text;
use crate::version::{rules, wire};
use crate::{fire, values};

const SPAM_PER_LINE: i32 = 20;
const SPAM_LIMIT: i32 = 200;
const MAX_LENGTH: usize = 100;

fn texts(reply: &Tag) -> Vec<String> {
    reply.as_list().iter().filter_map(|text| Some(text.as_str()?.to_string())).collect()
}

impl Game {
    pub fn chat(&mut self, id: i32, message: &str) {
        let illegal = message.chars().any(|letter| letter == '§' || letter.is_control());
        if illegal || message.chars().count() > MAX_LENGTH {
            return self.kick(id, "Illegal characters in chat");
        }

        let operator = self.is_operator(id);
        let player = self.players.get_mut(&id).unwrap();
        player.chat_heat += SPAM_PER_LINE;
        if player.chat_heat > SPAM_LIMIT && !operator {
            return self.kick(id, "Kicked for spamming");
        }

        if message.starts_with('/') {
            return self.type_command(id, message);
        }

        self.say(id, message, false);
    }

    pub fn say_as(&mut self, id: i32, message: &str) {
        if !self.players.contains_key(&id) {
            return;
        }

        if message.starts_with('/') {
            return self.type_command(id, message);
        }

        self.say(id, message, true);
    }

    fn type_command(&mut self, id: i32, typed: &str) {
        let typed = match fire!(self, "command", id, typed) {
            Some(reply) if reply.is_refusal() => return,
            Some(reply) => reply.as_str().unwrap_or(typed).to_string(),
            None => typed.to_string(),
        };
        let command = typed.trim_start_matches('/');
        let Some(player) = self.players.get(&id) else {
            return;
        };

        log::info(&format!("{} used /{command}", player.name()));
        self.run_command(Some(id), command);
    }

    fn say(&mut self, id: i32, message: &str, at_once: bool) {
        let message = message.trim();
        let taken = self.ask("chat", values![id, message, at_once]);
        if message.is_empty() || taken.is_some_and(|taken| taken.truth()) {
            return;
        }

        let line = format!("<{}> {message}", self.styled_name(id));
        self.broadcast(&line);
    }

    pub fn whisper(&mut self, from: Option<i32>, to: i32, message: &str) {
        let plain = rules().olden.whispers_are_plain;
        let console = ["Server", "CONSOLE"][plain as usize].to_string();
        let sender = from.map_or(console, |id| self.players[&id].name().to_string());
        let target = self.players.get_mut(&to).unwrap();
        target.tell(&match plain {
            true => format!("§7{sender} whispers {message}"),
            false => format!("§7§o{sender} whispers to you: {message}"),
        });
        target.last_message = Some(sender);
        let name = target.name().to_string();
        if plain {
            return;
        }

        self.answer(from, &format!("§7§oYou whisper to {name}: {message}"));
    }

    pub fn answer(&self, to: Option<i32>, message: &str) {
        match to.and_then(|id| self.players.get(&id)) {
            Some(player) => player.tell(message),
            None => log::info(message),
        }
    }

    fn plugin_words(&mut self, id: i32, line: &str) -> Option<Vec<String>> {
        if !self.has_plugins() {
            return None;
        }

        self.ask("command.complete", values![id, line]).map(|reply| texts(&reply))
    }

    pub fn plugin_commands(&mut self, id: i32) -> Vec<String> {
        if !self.has_plugins() {
            return Vec::new();
        }

        self.ask("command.list", values![id]).map_or(Vec::new(), |reply| texts(&reply))
    }

    pub fn complete(&mut self, id: i32, typed: &str) {
        let last = typed.rsplit(' ').next().unwrap_or("").to_lowercase();
        let command = typed.strip_prefix('/');
        if let Some(list) = command.filter(|command| command.contains(' ')).and_then(|line| self.plugin_words(id, line))
        {
            return self.players[&id].send(wire().tab_complete(&list));
        }

        let mut options = match command {
            Some(command) => commands::completions(self, id, command),
            None => self.players.values().map(|player| player.name().to_string()).collect(),
        };
        if command.is_some_and(|command| !command.contains(' ')) {
            options.extend(self.plugin_commands(id).into_iter().map(|name| format!("/{name}")));
        }

        let mut matches: Vec<String> =
            options.into_iter().filter(|option| text::strip(option).to_lowercase().starts_with(&last)).collect();
        matches.sort();
        matches.dedup();
        matches.truncate(100);
        if command.is_none()
            && let Some(reply) = fire!(self, "complete_chat", id, typed, strings_tag(&matches))
        {
            matches = texts(&reply);
        }

        self.players[&id].send(wire().tab_complete(&matches));
    }
}
