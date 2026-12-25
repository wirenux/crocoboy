use crocoboy::lan::LanLink;
use std::{env, thread, time::Duration};

const PORT: u16 = 1234;

fn parse_port(arg: Option<&String>) -> u16 {
    match arg {
        Some(p) => p.parse().unwrap_or_else(|_| {
            eprintln!("Invalid port: {p}");
            std::process::exit(1);
        }),
        None => PORT,
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();

    let (mut link, base) = match args.get(1).map(String::as_str) {
        Some("host") => {
            let port = parse_port(args.get(2));
            println!("Waiting for a client on port {port}...");
            (LanLink::host(port).expect("host failed"), 0xA0u8)
        }
        Some("join") => {
            let Some(ip) = args.get(2) else {
                eprintln!("usage: linktest join <host-ip> [port]");
                return;
            };
            let port = parse_port(args.get(3));
            println!("Connecting to {ip}:{port}...");
            (LanLink::join(ip, port).expect("join failed"), 0xB0u8)
        }
        _ => {
            eprintln!("usage: linktest host [port] | linktest join <host-ip> [port]");
            return;
        }
    };

    for i in 0..5u8 {
        let out = base + i;
        let got = link.transfer_byte(out).expect("transfer failed");
        println!("Sent {out:#04X} | Received {got:#04X}");
        thread::sleep(Duration::from_millis(500));
    }
}
