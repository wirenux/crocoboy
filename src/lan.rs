use std::io::{self, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Packet {
    Clock(u8),
    Reply(u8),
}

pub struct LanLink {
    stream: TcpStream,
    rx: Receiver<Packet>,
    alive: Arc<AtomicBool>,
}

impl LanLink {
    fn from_stream(stream: TcpStream) -> io::Result<Self> {
        stream.set_nodelay(true)?;
        let mut reader = stream.try_clone()?;
        let (tx, rx) = mpsc::channel();
        let alive = Arc::new(AtomicBool::new(true));
        let alive_thread = alive.clone();

        thread::spawn(move || {
            let mut buf = [0u8; 2];
            while reader.read_exact(&mut buf).is_ok() {
                let packet = match buf[0] {
                    0 => Packet::Clock(buf[1]),
                    1 => Packet::Reply(buf[1]),
                    _ => continue,
                };
                if tx.send(packet).is_err() {
                    break;
                }
            }
            alive_thread.store(false, Ordering::Relaxed);
        });

        Ok(Self { stream, rx, alive })
    }

    pub fn host(port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        let (stream, _client_addr) = listener.accept()?;
        Self::from_stream(stream)
    }

    pub fn join(host_ip: &str, port: u16) -> std::io::Result<Self> {
        let ip: IpAddr = host_ip
            .trim()
            .parse()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Invalid IP Address"))?;

        let stream = TcpStream::connect((ip, port))?;
        Self::from_stream(stream)
    }

    pub fn send_clock(&mut self, byte: u8) -> io::Result<()> {
        self.stream.write_all(&[0, byte])
    }

    pub fn send_reply(&mut self, byte: u8) -> io::Result<()> {
        self.stream.write_all(&[1, byte])
    }

    pub fn poll(&self) -> Option<Packet> {
        self.rx.try_recv().ok()
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Relaxed)
    }
}
