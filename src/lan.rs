use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::Duration;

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

pub struct Pending {
    state: Receiver<io::Result<LanLink>>,
    cancel_flag: Arc<AtomicBool>,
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

    pub fn start_host(port: u16) -> Pending {
        let (tx, rx) = mpsc::channel();
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel_thread = cancel_flag.clone();

        thread::spawn(move || {
            let listener = match TcpListener::bind(("0.0.0.0", port)) {
                Ok(l) => l,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };

            if let Err(e) = listener.set_nonblocking(true) {
                let _ = tx.send(Err(e));
                return;
            }

            loop {
                match listener.accept() {
                    Ok((stream, _addr)) => {
                        let result = stream
                            .set_nonblocking(false)
                            .and_then(|_| Self::from_stream(stream));
                        let _ = tx.send(result);
                        return;
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        if cancel_thread.load(Ordering::Relaxed) {
                            return;
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        return;
                    }
                }
            }
        });

        Pending {
            state: rx,
            cancel_flag,
        }
    }

    pub fn start_join(host_ip: &str, port: u16) -> Pending {
        let (tx, rx) = mpsc::channel();
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel_thread = cancel_flag.clone();
        let host_ip = host_ip.trim().to_string();

        thread::spawn(move || {
            let ip: IpAddr = match host_ip.parse() {
                Ok(ip) => ip,
                Err(_) => {
                    let _ = tx.send(Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "Invalid IP Address",
                    )));
                    return;
                }
            };

            let addr = SocketAddr::new(ip, port);

            match TcpStream::connect_timeout(&addr, Duration::from_secs(5)) {
                Ok(stream) => {
                    if cancel_thread.load(Ordering::Relaxed) {
                        return; // cancelled while connecting, drop the stream
                    }
                    let _ = tx.send(Self::from_stream(stream));
                }
                Err(e) => {
                    let _ = tx.send(Err(e));
                }
            }
        });

        Pending {
            state: rx,
            cancel_flag,
        }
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

impl Pending {
    pub fn poll(&self) -> Option<io::Result<LanLink>> {
        self.state.try_recv().ok()
    }

    pub fn cancel(&mut self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.cancel();
    }
}
