use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    process::{Child, Command, Stdio},
    time::Duration,
};

struct Hub {
    process: Child,
    address: String,
}

impl Hub {
    fn start() -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_security-hub"))
            .stdout(Stdio::piped())
            .spawn()
            .expect("cannot start the security hub");

        let mut address = String::new();
        BufReader::new(process.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();

        Self {
            process,
            address: address.trim().to_owned(),
        }
    }

    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect(&self.address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        stream
    }

    fn open(&self) -> TcpStream {
        let mut stream = self.connect();

        stream
            .write_all(
                b"GET / HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\n\
                  Connection: Upgrade\r\nSec-WebSocket-Version: 13\r\n\
                  Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n",
            )
            .unwrap();

        let mut response = Vec::new();

        while !response.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            response.push(byte[0]);
        }

        stream
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn send(stream: &mut TcpStream, payload: &[u8]) {
    let mut frame = vec![0x81, 0x80 | payload.len() as u8, 0, 0, 0, 0];
    frame.extend_from_slice(payload);
    stream.write_all(&frame).unwrap();
}

fn ping(stream: &mut TcpStream) -> String {
    send(stream, br#"{"type":"ping"}"#);

    let mut header = [0; 2];
    stream.read_exact(&mut header).unwrap();

    let mut payload = vec![0; usize::from(header[1])];
    stream.read_exact(&mut payload).unwrap();

    String::from_utf8(payload).unwrap()
}

#[test]
fn idle_and_stalled_clients_do_not_delay_others() {
    let hub = Hub::start();

    let mut idle = hub.open();
    let _stalled = hub.connect();
    let mut active = hub.open();

    assert_eq!(ping(&mut active), r#"{"type":"pong"}"#);
    assert_eq!(ping(&mut idle), r#"{"type":"pong"}"#);
}

#[test]
fn a_failing_connection_neither_stops_the_server_nor_the_others() {
    let hub = Hub::start();
    let mut steady = hub.open();

    // An unreadable request is ignored, then an unmasked frame breaks the protocol.
    let mut faulty = hub.open();
    send(&mut faulty, b"not a request");
    assert_eq!(ping(&mut faulty), r#"{"type":"pong"}"#);
    faulty.write_all(&[0x81, 1, b'a']).unwrap();

    drop(hub.open());

    let mut refused = hub.connect();
    refused.write_all(b"not HTTP\r\n\r\n").unwrap();

    assert_eq!(ping(&mut steady), r#"{"type":"pong"}"#);
    assert_eq!(ping(&mut hub.open()), r#"{"type":"pong"}"#);
}
