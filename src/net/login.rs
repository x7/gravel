use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use bytes::Bytes;
use md5::{Digest, Md5};
use rand::Rng;
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

use super::codec::{BadPacket, PacketReader, PacketWriter, old_kick};
use super::connection::{FrameReader, FrameWriter, packet_queue};
use super::crypto::{ciphers, session_hash};
use super::packets::OLD_ID;
use super::{Gate, Joined, Profile, Property, Question, Status, parse_uuid};
use crate::text;
use crate::version::{self, wire};

const LOGIN_TIMEOUT: Duration = Duration::from_secs(30);
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const PACKET_BACKLOG: usize = 1024;
const OLD_HANDSHAKE: u8 = 0x02;
const OLD_LOGIN: u8 = 0x01;
const OLD_PING: u8 = 0xfe;

struct Session {
    reader: FrameReader,
    writer: FrameWriter,
    address: SocketAddr,
    gate: Arc<Gate>,
}

struct Handshake {
    protocol: i32,
    host: String,
    next_state: i32,
    name: Option<String>,
    server_id: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Greeting {
    Modern,
    Named,
    Plain,
}

pub struct KeyExchange {
    pub server_id: String,
    pub request: i32,
    pub response: u8,
    pub confirmed: bool,
}

enum Failure {
    Closed,
    Kick(String),
}

impl From<io::Error> for Failure {
    fn from(_: io::Error) -> Self {
        Failure::Closed
    }
}

impl From<BadPacket> for Failure {
    fn from(_: BadPacket) -> Self {
        Failure::Closed
    }
}

fn kick<T>(message: &str) -> Result<T, Failure> {
    Err(Failure::Kick(message.to_string()))
}

pub async fn handle(socket: TcpStream, address: SocketAddr, gate: Arc<Gate>) {
    let (read, write) = socket.into_split();
    let mut session = Session {
        reader: FrameReader::new(read),
        writer: FrameWriter::new(write),
        address,
        gate,
    };

    let Ok(Ok(Some((profile, host)))) = timeout(LOGIN_TIMEOUT, session.greet()).await else {
        session.writer.close().await;
        return;
    };

    session.play(profile, host).await;
}

impl Session {
    async fn greet(&mut self) -> io::Result<Option<(Profile, String)>> {
        self.reader.fill().await?;
        while self.reader.byte(0) == Some(OLD_HANDSHAKE) && self.reader.byte(1).is_none() {
            self.reader.fill().await?;
        }

        let handshake = match (self.reader.byte(0), wire().greeting()) {
            (Some(OLD_PING), _) => {
                self.old_status().await?;
                return Ok(None);
            }
            (Some(OLD_HANDSHAKE), greeting) if greeting != self.old_greeting() => {
                self.writer.send_raw(&old_kick(&wrong_version())).await?;
                return Ok(None);
            }
            (Some(OLD_HANDSHAKE), Greeting::Plain) => self.plain_handshake().await,
            (Some(OLD_HANDSHAKE), _) => self.old_handshake().await,
            _ => self.handshake().await,
        };
        let Ok(handshake) = handshake else {
            return Ok(None);
        };

        if handshake.next_state == 1 {
            let _ = self.status().await;
            return Ok(None);
        }

        match self.login(&handshake).await {
            Ok(profile) => Ok(Some((profile, handshake.host))),
            Err(Failure::Closed) => Ok(None),
            Err(Failure::Kick(message)) => {
                self.send(wire().refuse(&message)).await?;
                Ok(None)
            }
        }
    }

    async fn send(&mut self, packet: Bytes) -> io::Result<()> {
        self.writer.send(&[packet]).await
    }

    async fn handshake(&mut self) -> Result<Handshake, Failure> {
        let frame = self.reader.next().await?;
        let mut packet = PacketReader::new(&frame);
        if packet.varint()? != 0 {
            return Err(Failure::Closed);
        }

        let protocol = packet.varint()?;
        let host = packet.string(8192)?;
        packet.u16()?;

        Ok(Handshake {
            protocol,
            host,
            next_state: packet.varint()?,
            name: None,
            server_id: None,
        })
    }

    async fn old_handshake(&mut self) -> Result<Handshake, Failure> {
        let frame = self.reader.next().await?;
        let mut packet = PacketReader::new(&frame[1..]);

        Ok(Handshake {
            protocol: packet.u8()? as i32,
            name: Some(packet.string(64)?),
            host: packet.string(8192)?,
            next_state: 2,
            server_id: None,
        })
    }

    fn old_greeting(&self) -> Greeting {
        const NO_PROTOCOL: u8 = 0;

        match self.reader.byte(1) {
            Some(NO_PROTOCOL) => Greeting::Plain,
            _ => Greeting::Named,
        }
    }

    async fn plain_handshake(&mut self) -> Result<Handshake, Failure> {
        let frame = self.reader.next().await?;
        let greeting = PacketReader::new(&frame[1..]).string(8192)?;
        let host = greeting.split_once(';').map_or("", |(_, host)| host);
        let server_id = server_id(self.gate.online_mode);
        self.send(PacketWriter::new(OLD_ID | OLD_HANDSHAKE as i32).string(&server_id).finish()).await?;

        let frame = self.reader.next().await?;
        if frame[0] != OLD_LOGIN {
            return Err(Failure::Closed);
        }

        let mut packet = PacketReader::new(&frame[1..]);

        Ok(Handshake {
            protocol: packet.i32()?,
            name: Some(packet.string(16)?),
            host: host.to_string(),
            next_state: 2,
            server_id: Some(server_id),
        })
    }

    async fn old_status(&mut self) -> io::Result<()> {
        let status = self.current_status().await;
        if wire().lists_plainly() {
            let answer = format!("{}§{}§{}", text::strip(&status.motd), status.online, status.max_players);
            return self.writer.send_raw(&old_kick(&answer)).await;
        }

        let version = version::current();
        let answer = format!(
            "§1\0{}\0Gravel {}\0{}\0{}\0{}",
            version.protocol, version.name, status.motd, status.online, status.max_players
        );

        self.writer.send_raw(&old_kick(&answer)).await
    }

    async fn read_name(&mut self) -> Result<String, Failure> {
        let frame = self.reader.next().await?;
        let mut packet = PacketReader::new(&frame);
        if packet.varint()? != 0 {
            return Err(Failure::Closed);
        }

        Ok(packet.string(16)?)
    }

    async fn status(&mut self) -> io::Result<()> {
        loop {
            let frame = self.reader.next().await?;
            let response = match frame.first() {
                Some(0) => {
                    let status = self.current_status().await;
                    PacketWriter::new(0).string(&status_json(status)).finish()
                }
                Some(1) => Bytes::from(frame),
                _ => return Ok(()),
            };
            self.send(response).await?;
        }
    }

    async fn ask<T>(&self, question: impl FnOnce(oneshot::Sender<T>) -> Question) -> Option<T> {
        if !self.gate.asks.load(Ordering::Relaxed) {
            return None;
        }

        let (reply, answer) = oneshot::channel();
        self.gate.questions.send(question(reply)).ok()?;

        timeout(LOGIN_TIMEOUT, answer).await.ok()?.ok()
    }

    async fn current_status(&self) -> Status {
        let ip = self.address.ip().to_string();
        let answer = self.ask(|reply| Question::Ping { ip, reply }).await;

        answer.unwrap_or_else(|| self.gate.status.lock().unwrap().clone())
    }

    async fn login(&mut self, handshake: &Handshake) -> Result<Profile, Failure> {
        if handshake.next_state != 2 {
            return Err(Failure::Closed);
        }

        if handshake.protocol != version::current().protocol {
            return kick(&wrong_version());
        }

        let name = match &handshake.name {
            Some(name) => name.clone(),
            None => self.read_name().await?,
        };
        if !is_valid_name(&name) {
            return kick("Your name has characters that are not allowed");
        }

        let profile = self.identify(name, handshake).await?;
        let ip = self.address.ip().to_string();
        let asked = profile.clone();
        let refusal = self.ask(|reply| Question::Login {
            profile: asked,
            ip,
            reply,
        });
        if let Some(Some(refusal)) = refusal.await {
            return Err(Failure::Kick(refusal));
        }

        if let Some(threshold) = self.gate.compression.filter(|_| wire().compresses()) {
            self.send(PacketWriter::new(3).varint(threshold as i32).finish()).await?;
            self.writer.compress(threshold);
            self.reader.compress();
        }

        self.send(wire().accept(&profile)).await?;

        Ok(profile)
    }

    async fn identify(&mut self, name: String, handshake: &Handshake) -> Result<Profile, Failure> {
        if self.gate.bungeecord {
            return self.forwarded(name, &handshake.host);
        }

        let online = self.gate.online_mode;
        let hash = match wire().key_exchange(online) {
            Some(exchange) => self.exchange_keys(exchange).await?,
            None => handshake.server_id.clone().unwrap_or_default(),
        };
        if online {
            return verify(name, hash).await;
        }

        Ok(Profile {
            uuid: offline_uuid(&name),
            name,
            properties: Vec::new(),
        })
    }

    fn forwarded(&mut self, name: String, host: &str) -> Result<Profile, Failure> {
        let parts: Vec<&str> = host.split('\0').collect();
        let uuid = parts.get(2).and_then(|text| parse_uuid(text));
        let Some(uuid) = uuid else {
            return kick("Join through the proxy, not directly");
        };

        if let Ok(ip) = parts[1].parse::<IpAddr>() {
            self.address.set_ip(ip);
        }

        let properties = parts.get(3).and_then(|text| serde_json::from_str(text).ok());

        Ok(Profile {
            uuid,
            name,
            properties: read_properties(&properties.unwrap_or(Value::Null)),
        })
    }

    async fn exchange_keys(&mut self, exchange: KeyExchange) -> Result<String, Failure> {
        let gate = self.gate.clone();
        let token: [u8; 4] = rand::thread_rng().r#gen();
        let request = PacketWriter::new(exchange.request).string(&exchange.server_id);
        let request = wire().key(request, &gate.key.public_der);
        self.send(wire().key(request, &token).finish()).await?;

        let frame = self.reader.next().await?;
        let mut packet = PacketReader::new(&frame);
        if packet.u8()? != exchange.response {
            return Err(Failure::Closed);
        }

        let secret = gate.key.decrypt(&wire().read_key(&mut packet)?);
        let answer = gate.key.decrypt(&wire().read_key(&mut packet)?);
        let secret: Option<[u8; 16]> = secret.and_then(|secret| secret.try_into().ok());
        let Some(secret) = secret.filter(|_| answer.as_deref() == Some(&token)) else {
            return Err(Failure::Closed);
        };

        if exchange.confirmed {
            let answer = wire().key(PacketWriter::new(exchange.response as i32), &[]);
            self.send(wire().key(answer, &[]).finish()).await?;
        }

        let (encryptor, decryptor) = ciphers(&secret);
        self.writer.encrypt(encryptor);
        self.reader.encrypt(decryptor);

        Ok(session_hash(&[exchange.server_id.as_bytes(), &secret, &gate.key.public_der]))
    }

    async fn play(self, profile: Profile, host: String) {
        let (sender, queue) = packet_queue();
        let (incoming, receiver) = mpsc::channel(PACKET_BACKLOG);
        let joined = Joined {
            profile,
            host: host.split('\0').next().unwrap_or("").to_string(),
            address: self.address,
            incoming: receiver,
            outgoing: sender,
        };
        if self.gate.joined.send(joined).is_err() {
            return;
        }

        let writer = tokio::spawn(queue.drain_into(self.writer));
        let mut reader = self.reader;
        while let Ok(Ok(frame)) = timeout(IDLE_TIMEOUT, reader.next()).await {
            if incoming.send(frame).await.is_err() {
                break;
            }
        }

        drop(incoming);
        let _ = timeout(Duration::from_secs(5), writer).await;
    }
}

async fn verify(name: String, hash: String) -> Result<Profile, Failure> {
    let lookup = tokio::task::spawn_blocking(move || ask_mojang(&name, &hash));

    match lookup.await {
        Ok(Lookup::Found(profile)) => Ok(profile),
        Ok(Lookup::Unknown) => kick("Failed to verify your account, restart your game"),
        _ => kick("The login servers are down, try again later"),
    }
}

pub fn server_id(online: bool) -> String {
    const OFFLINE: &str = "-";

    match online {
        true => format!("{:016x}", rand::random::<u64>()),
        false => OFFLINE.to_string(),
    }
}

fn wrong_version() -> String {
    format!("This server runs Minecraft {}", version::current().name)
}

fn status_json(status: Status) -> String {
    let sample = status.sample.iter().map(|(name, uuid)| json!({ "name": name, "id": wire().player_id(*uuid) }));
    let mut ret = json!({
        "version": { "name": format!("Gravel {}", version::current().name), "protocol": version::current().protocol },
        "players": {
            "max": status.max_players,
            "online": status.online,
            "sample": sample.collect::<Vec<_>>(),
        },
        "description": { "text": status.motd },
    });
    if let Some(favicon) = status.favicon {
        ret["favicon"] = favicon.into();
    }

    ret.to_string()
}

enum Lookup {
    Found(Profile),
    Unknown,
    Down,
}

fn ask_mojang(name: &str, hash: &str) -> Lookup {
    let request = ureq::get("https://sessionserver.mojang.com/session/minecraft/hasJoined")
        .timeout(Duration::from_secs(10))
        .query("username", name)
        .query("serverId", hash);
    let Ok(response) = request.call() else {
        return Lookup::Down;
    };

    if response.status() != 200 {
        return ask_old_service(name, hash);
    }

    let body: Value = response.into_json().unwrap_or(Value::Null);

    read_profile(&body).map_or(Lookup::Unknown, Lookup::Found)
}

fn ask_old_service(name: &str, hash: &str) -> Lookup {
    if wire().greeting() == Greeting::Modern {
        return Lookup::Unknown;
    }

    let request = ureq::get("http://session.minecraft.net/game/checkserver.jsp")
        .timeout(Duration::from_secs(10))
        .query("user", name)
        .query("serverId", hash);
    let Ok(answer) = request.call().map_err(io::Error::other).and_then(|response| response.into_string()) else {
        return Lookup::Down;
    };

    if answer.trim() != "YES" {
        return Lookup::Unknown;
    }

    skin_of(name).map_or(Lookup::Down, Lookup::Found)
}

fn read_profile(body: &Value) -> Option<Profile> {
    Some(Profile {
        uuid: parse_uuid(body["id"].as_str()?)?,
        name: body["name"].as_str()?.to_string(),
        properties: read_properties(&body["properties"]),
    })
}

pub fn look_up(name: &str) -> Option<(u128, String)> {
    if !is_valid_name(name) {
        return None;
    }

    let found = fetch_profile(&format!("https://api.mojang.com/users/profiles/minecraft/{name}"))?;

    Some((found.uuid, found.name))
}

pub fn skin_of(name: &str) -> Option<Profile> {
    let (uuid, _) = look_up(name)?;

    fetch_profile(&format!("https://sessionserver.mojang.com/session/minecraft/profile/{uuid:032x}?unsigned=false"))
}

fn fetch_profile(url: &str) -> Option<Profile> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(3)).build();
    let body: Value = agent.get(url).call().ok()?.into_json().ok()?;

    read_profile(&body)
}

fn read_properties(list: &Value) -> Vec<Property> {
    let entries = list.as_array().into_iter().flatten();

    entries
        .filter_map(|entry| {
            Some(Property {
                name: entry["name"].as_str()?.to_string(),
                value: entry["value"].as_str()?.to_string(),
                signature: entry["signature"].as_str().map(str::to_string),
            })
        })
        .collect()
}

fn is_valid_name(name: &str) -> bool {
    let allowed = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';

    !name.is_empty() && name.chars().all(allowed)
}

pub fn offline_uuid(name: &str) -> u128 {
    let mut digest: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}")).into();
    digest[6] = digest[6] & 0x0f | 0x30;
    digest[8] = digest[8] & 0x3f | 0x80;

    u128::from_be_bytes(digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::format_uuid;

    #[test]
    fn offline_ids_match_vanilla() {
        assert_eq!(format_uuid(offline_uuid("Notch")), "b50ad385-829d-3141-a216-7e7d7539ba7f");
    }
}
