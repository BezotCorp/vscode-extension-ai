/*
 * The same raw client drives the Rust server and the TypeScript server
 * generated from it: both must accept and refuse the same traffic.
 */
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use websocket::{LocalServer, TransportError, TransportLimits};

const TEXT: u8 = 0x1;
const BINARY: u8 = 0x2;
const CONTINUATION: u8 = 0x0;
const CLOSE: u8 = 0x8;
const PING: u8 = 0x9;
const FIN: u8 = 0x80;

fn limits() -> TransportLimits {
    TransportLimits {
        max_message_bytes: 16,
        max_frame_bytes: 8,
        handshake_timeout: Duration::from_millis(500),
    }
}

/* Echoes messages; "big" asks for a reply above the outgoing limit. */
const NODE_SERVER: &str = r#"
import { pathToFileURL } from 'node:url';
const { LocalServer } = await import(pathToFileURL(process.argv[1]).href);
const bound = await LocalServer.bind({
  max_message_bytes: 16n,
  max_frame_bytes: 8n,
  handshake_timeout: { seconds: 0n, nanoseconds: 500000000 },
});
const server = bound.Ok;
console.log(server.address().Ok);
const accepted = await server.accept();
if ('Err' in accepted) {
  console.log(accepted.Err === 'HandshakeTimeout' ? 'timeout' : 'refused');
} else {
  for (;;) {
    const received = await accepted.Ok.receive();
    if ('Err' in received) { console.log('error'); break; }
    if (received.Ok === null) { console.log('closed'); break; }
    if (Buffer.from(received.Ok).toString() === 'big') {
      const sent = await accepted.Ok.send_binary(new Array(17).fill(0));
      console.log('MessageTooLarge' in (sent.Err ?? {}) ? 'too-large' : 'sent');
    } else {
      await accepted.Ok.send_binary(received.Ok);
    }
  }
}
process.exit(0);
"#;

struct Server {
    address: String,
    outcomes: mpsc::Receiver<String>,
    process: Option<Child>,
}

impl Server {
    fn rust() -> Self {
        let (sender, outcomes) = mpsc::channel();
        let (address_sender, address) = mpsc::channel();

        thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();

            runtime.block_on(async move {
                let server = LocalServer::bind(limits()).await.unwrap();
                address_sender
                    .send(server.address().unwrap().to_string())
                    .unwrap();

                let mut connection = match server.accept().await {
                    Ok(connection) => connection,
                    Err(error) => {
                        let outcome = match error {
                            TransportError::HandshakeTimeout => "timeout",
                            _ => "refused",
                        };

                        sender.send(outcome.to_owned()).unwrap();
                        return;
                    }
                };

                let outcome = loop {
                    match connection.receive().await {
                        Err(_) => break "error",
                        Ok(None) => break "closed",
                        Ok(Some(payload)) if payload == b"big" => {
                            let sent = connection.send_binary(vec![0; 17]).await;
                            let outcome = match sent {
                                Err(TransportError::MessageTooLarge { .. }) => "too-large",
                                _ => "sent",
                            };

                            sender.send(outcome.to_owned()).unwrap();
                        }
                        Ok(Some(payload)) => connection.send_binary(payload).await.unwrap(),
                    }
                };

                sender.send(outcome.to_owned()).unwrap();
            });
        });

        Self {
            address: address.recv().unwrap(),
            outcomes,
            process: None,
        }
    }

    fn typescript() -> Self {
        let library = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../typescript/websocket/dist/index.js")
            .canonicalize()
            .expect("build the TypeScript libraries first");

        let mut process = Command::new("node")
            .args(["--input-type=module", "-e", NODE_SERVER])
            .arg(&library)
            .stdout(Stdio::piped())
            .spawn()
            .expect("cannot start node");

        let mut lines = BufReader::new(process.stdout.take().unwrap()).lines();
        let address = lines
            .next()
            .expect("the TypeScript server did not report its address")
            .expect("cannot read the TypeScript server address");
        let (sender, outcomes) = mpsc::channel();

        thread::spawn(move || {
            for line in lines.map_while(Result::ok) {
                let _ = sender.send(line);
            }
        });

        Self {
            address,
            outcomes,
            process: Some(process),
        }
    }

    fn outcome(&self) -> String {
        self.outcomes
            .recv_timeout(Duration::from_secs(10))
            .expect("the server reported nothing")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(process) = &mut self.process {
            let _ = process.kill();
            let _ = process.wait();
        }
    }
}

struct Client(TcpStream);

impl Client {
    fn connect(server: &Server) -> Self {
        let stream = TcpStream::connect(&server.address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();

        let mut client = Self(stream);

        client
            .0
            .write_all(
                b"GET / HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\n\
                  Connection: Upgrade\r\nSec-WebSocket-Version: 13\r\n\
                  Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n",
            )
            .unwrap();

        let mut response = Vec::new();

        while !response.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            client.0.read_exact(&mut byte).unwrap();
            response.push(byte[0]);
        }

        assert!(response.starts_with(b"HTTP/1.1 101"));

        client
    }

    /* A zero mask leaves the payload readable. */
    fn send(&mut self, first_byte: u8, payload: &[u8]) {
        let mut frame = vec![first_byte, 0x80 | payload.len() as u8, 0, 0, 0, 0];
        frame.extend_from_slice(payload);
        self.0.write_all(&frame).unwrap();
    }

    fn receive(&mut self) -> (u8, Vec<u8>) {
        let mut header = [0; 2];
        self.0.read_exact(&mut header).unwrap();

        let mut payload = vec![0; usize::from(header[1] & 0x7f)];
        self.0.read_exact(&mut payload).unwrap();

        (header[0] & 0x0f, payload)
    }
}

fn servers() -> [Server; 2] {
    [Server::rust(), Server::typescript()]
}

#[test]
fn fragments_are_reassembled_around_a_ping_and_closing_is_answered() {
    for server in servers() {
        let mut client = Client::connect(&server);

        client.send(TEXT, b"hel");
        client.send(FIN | PING, b"p");
        client.send(FIN | CONTINUATION, b"lo");

        let mut frame = client.receive();
        assert_eq!(frame, (0xa, b"p".to_vec()));

        while frame.0 == 0xa {
            frame = client.receive();
        }

        assert_eq!(frame, (BINARY, b"hello".to_vec()));

        client.send(FIN | CLOSE, &1000u16.to_be_bytes());

        let mut frame = client.receive();

        while frame.0 == 0xa {
            frame = client.receive();
        }

        assert_eq!(frame, (CLOSE, 1000u16.to_be_bytes().to_vec()));
        assert_eq!(server.outcome(), "closed");
    }
}

#[test]
fn invalid_traffic_ends_the_connection_with_an_error() {
    let scenarios: [&[(u8, &[u8])]; 5] = [
        &[(FIN | BINARY, b"123456789")],
        &[
            (BINARY, b"12345678"),
            (CONTINUATION, b"12345678"),
            (FIN | CONTINUATION, b"9"),
        ],
        &[(FIN | TEXT, &[0xff, 0xfe])],
        &[(FIN | CONTINUATION, b"a")],
        &[(FIN | 0x40 | TEXT, b"a")],
    ];

    for frames in scenarios {
        for server in servers() {
            let mut client = Client::connect(&server);

            for (first_byte, payload) in frames {
                client.send(*first_byte, payload);
            }

            assert_eq!(server.outcome(), "error", "{frames:?}");
        }
    }
}

#[test]
fn unmasked_frames_and_abrupt_disconnections_are_errors() {
    for server in servers() {
        let mut client = Client::connect(&server);
        client.0.write_all(&[FIN | TEXT, 1, b'a']).unwrap();
        assert_eq!(server.outcome(), "error");
    }

    for server in servers() {
        drop(Client::connect(&server));
        assert_eq!(server.outcome(), "error");
    }
}

#[test]
fn an_oversized_reply_is_returned_as_an_error() {
    for server in servers() {
        let mut client = Client::connect(&server);
        client.send(FIN | TEXT, b"big");
        assert_eq!(server.outcome(), "too-large");
    }
}

#[test]
fn a_stalled_handshake_times_out_and_releases_the_socket() {
    for server in servers() {
        let mut stream = TcpStream::connect(&server.address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        stream.write_all(b"GET / HTTP/1.1\r\n").unwrap();

        assert_eq!(server.outcome(), "timeout");

        let mut rest = Vec::new();
        // A reset is as good as an end of stream here: the socket is gone.
        let _ = stream.read_to_end(&mut rest);
        assert!(rest.is_empty());
    }
}
