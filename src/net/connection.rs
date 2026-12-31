use std::io::{self, Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bytes::Bytes;
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::mpsc;

use super::codec::push_varint;
use super::crypto::{Decryptor, Encryptor};
use crate::version::wire;

const MAX_FRAME: usize = 1 << 21;
const MAX_QUEUED: usize = 64 << 20;
const READ_CHUNK: usize = 8192;

pub struct FrameReader {
    socket: OwnedReadHalf,
    buffer: Vec<u8>,
    decryptor: Option<Decryptor>,
    compressed: bool,
}

pub struct FrameWriter {
    socket: OwnedWriteHalf,
    encryptor: Option<Encryptor>,
    threshold: Option<usize>,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub fn peek_varint(data: &[u8], max_bytes: usize) -> io::Result<Option<(usize, usize)>> {
    let mut ret = 0usize;
    for (idx, byte) in data.iter().take(max_bytes).enumerate() {
        ret |= ((byte & 0x7f) as usize) << (idx * 7);
        if byte & 0x80 == 0 {
            return Ok(Some((ret, idx + 1)));
        }
    }

    if data.len() >= max_bytes {
        return Err(invalid("length is too long"));
    }

    Ok(None)
}

impl FrameReader {
    pub fn new(socket: OwnedReadHalf) -> Self {
        FrameReader {
            socket,
            buffer: Vec::new(),
            decryptor: None,
            compressed: false,
        }
    }

    pub fn encrypt(&mut self, mut decryptor: Decryptor) {
        decryptor.apply(&mut self.buffer);
        self.decryptor = Some(decryptor);
    }

    pub fn compress(&mut self) {
        self.compressed = true;
    }

    pub fn byte(&self, idx: usize) -> Option<u8> {
        self.buffer.get(idx).copied()
    }

    pub async fn fill(&mut self) -> io::Result<()> {
        let start = self.buffer.len();
        self.buffer.resize(start + READ_CHUNK, 0);
        let result = self.socket.read(&mut self.buffer[start..]).await;
        let len = *result.as_ref().unwrap_or(&0);
        self.buffer.truncate(start + len);
        result?;
        if len == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }

        if let Some(decryptor) = &mut self.decryptor {
            decryptor.apply(&mut self.buffer[start..]);
        }

        Ok(())
    }

    pub async fn next(&mut self) -> io::Result<Vec<u8>> {
        loop {
            if let Some(frame) = self.take_frame()? {
                return Ok(frame);
            }

            self.fill().await?;
        }
    }

    fn take_frame(&mut self) -> io::Result<Option<Vec<u8>>> {
        let split = wire().split(&self.buffer).map_err(|error| invalid(error.0))?;
        let Some((header, len)) = split else {
            return Ok(None);
        };

        if len == 0 || len > MAX_FRAME {
            return Err(invalid("frame has a bad length"));
        }

        if self.buffer.len() < header + len {
            return Ok(None);
        }

        let body: Vec<u8> = self.buffer.drain(..header + len).skip(header).collect();
        if !self.compressed {
            return Ok(Some(body));
        }

        inflate(body).map(Some)
    }
}

fn inflate(body: Vec<u8>) -> io::Result<Vec<u8>> {
    let (len, header) = peek_varint(&body, 5)?.ok_or_else(|| invalid("missing data length"))?;
    if len == 0 {
        return Ok(body[header..].to_vec());
    }

    if len > MAX_FRAME {
        return Err(invalid("packet is too big"));
    }

    let mut ret = Vec::with_capacity(len);
    ZlibDecoder::new(&body[header..]).take(len as u64 + 1).read_to_end(&mut ret)?;
    if ret.len() != len {
        return Err(invalid("packet size does not match"));
    }

    Ok(ret)
}

impl FrameWriter {
    pub fn new(socket: OwnedWriteHalf) -> Self {
        FrameWriter {
            socket,
            encryptor: None,
            threshold: None,
        }
    }

    pub fn encrypt(&mut self, encryptor: Encryptor) {
        self.encryptor = Some(encryptor);
    }

    pub fn compress(&mut self, threshold: usize) {
        self.threshold = Some(threshold);
    }

    pub async fn send(&mut self, packets: &[Bytes]) -> io::Result<()> {
        let mut out = Vec::with_capacity(packets.iter().map(|packet| packet.len() + 8).sum());
        for packet in packets.iter().filter(|packet| !packet.is_empty()) {
            self.frame(&mut out, &wire().seal(packet.clone()))?;
        }

        if let Some(encryptor) = &mut self.encryptor {
            encryptor.apply(&mut out);
        }

        self.socket.write_all(&out).await
    }

    pub async fn send_raw(&mut self, data: &[u8]) -> io::Result<()> {
        self.socket.write_all(data).await
    }

    fn frame(&self, out: &mut Vec<u8>, packet: &[u8]) -> io::Result<()> {
        let Some(threshold) = self.threshold else {
            wire().write_length(out, packet.len());
            out.extend(packet);
            return Ok(());
        };

        let mut body = Vec::new();
        if packet.len() < threshold {
            body.push(0);
            body.extend(packet);
        }

        if packet.len() >= threshold {
            push_varint(&mut body, packet.len() as i32);
            let mut encoder = ZlibEncoder::new(body, Compression::fast());
            encoder.write_all(packet)?;
            body = encoder.finish()?;
        }

        push_varint(out, body.len() as i32);
        out.extend(body);

        Ok(())
    }

    pub async fn close(&mut self) {
        let _ = self.socket.shutdown().await;
    }
}

#[derive(Clone)]
pub struct PacketSender {
    channel: mpsc::UnboundedSender<Bytes>,
    queued: Arc<AtomicUsize>,
}

pub struct PacketQueue {
    channel: mpsc::UnboundedReceiver<Bytes>,
    queued: Arc<AtomicUsize>,
}

pub fn packet_queue() -> (PacketSender, PacketQueue) {
    let (sender, receiver) = mpsc::unbounded_channel();
    let queued = Arc::new(AtomicUsize::new(0));
    let queue = PacketQueue {
        channel: receiver,
        queued: queued.clone(),
    };

    (
        PacketSender {
            channel: sender,
            queued,
        },
        queue,
    )
}

impl PacketSender {
    pub fn send(&self, packet: Bytes) {
        if packet.is_empty() {
            return;
        }

        self.queued.fetch_add(packet.len(), Ordering::Relaxed);
        let _ = self.channel.send(packet);
    }

    pub fn is_overflowing(&self) -> bool {
        self.queued.load(Ordering::Relaxed) > MAX_QUEUED
    }

    pub fn is_closed(&self) -> bool {
        self.channel.is_closed()
    }
}

impl PacketQueue {
    pub async fn drain_into(mut self, mut writer: FrameWriter) {
        let mut batch = Vec::new();
        while self.channel.recv_many(&mut batch, 256).await > 0 {
            let size = batch.iter().map(Bytes::len).sum();
            self.queued.fetch_sub(size, Ordering::Relaxed);
            if writer.send(&batch).await.is_err() {
                return;
            }

            batch.clear();
        }

        writer.close().await;
    }
}
