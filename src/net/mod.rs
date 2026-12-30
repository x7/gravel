pub mod codec;
pub mod connection;
pub mod crypto;
pub mod login;
pub mod packets;
pub mod serverbound;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};

pub use connection::PacketSender;
use crypto::ServerKey;
pub use login::{look_up, offline_uuid, skin_of};

#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Profile {
    pub uuid: u128,
    pub name: String,
    pub properties: Vec<Property>,
}

pub enum Question {
    Login {
        profile: Profile,
        ip: String,
        reply: oneshot::Sender<Option<String>>,
    },
    Ping {
        ip: String,
        reply: oneshot::Sender<Status>,
    },
}

pub type Skins = Arc<Mutex<HashMap<String, Option<Profile>>>>;

pub struct Joined {
    pub profile: Profile,
    pub host: String,
    pub address: SocketAddr,
    pub incoming: mpsc::Receiver<Vec<u8>>,
    pub outgoing: PacketSender,
}

#[derive(Clone, Default)]
pub struct Status {
    pub motd: String,
    pub online: usize,
    pub max_players: usize,
    pub sample: Vec<(String, u128)>,
    pub favicon: Option<String>,
}

pub struct Gate {
    pub online_mode: bool,
    pub bungeecord: bool,
    pub compression: Option<usize>,
    pub key: ServerKey,
    pub status: Mutex<Status>,
    pub joined: crossbeam_channel::Sender<Joined>,
    pub asks: AtomicBool,
    pub questions: crossbeam_channel::Sender<Question>,
}

pub async fn listen(listener: TcpListener, gate: Arc<Gate>) {
    loop {
        let Ok((socket, address)) = listener.accept().await else {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            continue;
        };

        let _ = socket.set_nodelay(true);
        tokio::spawn(login::handle(socket, address, gate.clone()));
    }
}

pub async fn wait_for_shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};

        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }

            return;
        }
    }

    let _ = tokio::signal::ctrl_c().await;
}

pub fn base64(data: &[u8]) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let mut ret = String::with_capacity(data.len().div_ceil(3) * 4);
    for group in data.chunks(3) {
        let bits = group.iter().enumerate().fold(0u32, |bits, (idx, byte)| bits | (*byte as u32) << (16 - idx * 8));
        for idx in 0..4 {
            let letter = LETTERS[(bits >> (18 - idx * 6) & 63) as usize] as char;
            ret.push([letter, '='][(idx > group.len()) as usize]);
        }
    }

    ret
}

pub fn format_uuid(uuid: u128) -> String {
    let hex = format!("{uuid:032x}");

    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

pub fn parse_uuid(text: &str) -> Option<u128> {
    let hex: String = text.chars().filter(|letter| *letter != '-').collect();
    if hex.len() != 32 {
        return None;
    }

    u128::from_str_radix(&hex, 16).ok()
}
