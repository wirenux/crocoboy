use std::io::{self, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};

pub struct LanLink {
    stream: TcpStream,
}

impl LanLink {
    pub fn host(port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        let (stream, _client_addr) = listener.accept()?;
        stream.set_nodelay(true)?;
        Ok(Self { stream })
    }

    pub fn join(host_ip: &str, port: u16) -> std::io::Result<Self> {
        let ip: IpAddr = host_ip
            .trim()
            .parse()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Invalid IP Address"))?;

        let stream = TcpStream::connect((ip, port))?;
        stream.set_nodelay(true)?;
        Ok(Self { stream })
    }

    pub fn transfer_byte(&mut self, sb_out: u8) -> io::Result<u8> {
        self.stream.write_all(&[sb_out])?;

        let mut sb_in = [0u8; 1];
        self.stream.read_exact(&mut sb_in)?;
        println!("Sent: {sb_out:#04X} | Received: {:#04X}", sb_in[0]);

        Ok(sb_in[0])
    }
}
