//! End-to-end explicit (`AUTH TLS` + `PROT P`) and implicit FTPS integration tests.

use bytes::Bytes;
use fery_core::StorageBackend;
use fery_ftps::{FtpsBackend, FtpsConfig};
use rcgen::generate_simple_self_signed;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use suppaftp::tokio_rustls::TlsAcceptor;
use suppaftp::tokio_rustls::rustls::pki_types::PrivateKeyDer;
use suppaftp::tokio_rustls::rustls::{HandshakeKind, ServerConfig, crypto};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

fn der_to_pem(der: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut b64 = String::with_capacity(der.len().div_ceil(3) * 4);
    for chunk in der.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        b64.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        b64.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            b64.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            b64.push('=');
        }
        if chunk.len() > 2 {
            b64.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            b64.push('=');
        }
    }
    let mut pem = String::from("-----BEGIN CERTIFICATE-----\n");
    for line in b64.as_bytes().chunks(64) {
        pem.push_str(std::str::from_utf8(line).expect("ascii"));
        pem.push('\n');
    }
    pem.push_str("-----END CERTIFICATE-----\n");
    pem
}

struct MockServer {
    addr: String,
    port: u16,
    _cert_file: tempfile::NamedTempFile,
    data_handshakes: Arc<Mutex<Vec<Option<HandshakeKind>>>>,
    plain_user_rejected: Arc<Mutex<bool>>,
    saw_pbsz: Arc<Mutex<bool>>,
    saw_prot_p: Arc<Mutex<bool>>,
}

async fn spawn_mock_ftps_server(reject_plain_user: bool, implicit_tls: bool) -> MockServer {
    let cert = generate_simple_self_signed(vec!["localhost".to_string()]).expect("self-signed");
    let cert_der = cert.cert.der().clone();
    let cert_pem = der_to_pem(cert_der.as_ref());
    let key_der = PrivateKeyDer::try_from(cert.signing_key.serialize_der()).expect("key der");

    let mut cert_file = tempfile::NamedTempFile::new().expect("temp cert");
    std::io::Write::write_all(&mut cert_file, cert_pem.as_bytes()).expect("write cert");

    #[allow(deprecated)]
    let provider = Arc::new(crypto::ring::default_provider());
    let mut server_config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("tls versions")
        .with_no_client_auth()
        .with_single_cert(vec![cert_der], key_der)
        .expect("server cert");
    #[allow(deprecated)]
    let ticketer = crypto::ring::Ticketer::new().expect("ticketer");
    server_config.ticketer = ticketer;

    let acceptor = TlsAcceptor::from(Arc::new(server_config));
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().expect("local addr").port();

    let data_handshakes = Arc::new(Mutex::new(Vec::new()));
    let handshakes_ref = Arc::clone(&data_handshakes);
    let plain_user_rejected = Arc::new(Mutex::new(false));
    let rejected_ref = Arc::clone(&plain_user_rejected);
    let saw_pbsz = Arc::new(Mutex::new(false));
    let pbsz_ref = Arc::clone(&saw_pbsz);
    let saw_prot_p = Arc::new(Mutex::new(false));
    let prot_ref = Arc::clone(&saw_prot_p);

    tokio::spawn(async move {
        let Ok((tcp, _)) = listener.accept().await else {
            return;
        };
        let mut line = String::new();
        let tls = if implicit_tls {
            let mut tls_stream = acceptor.accept(tcp).await.expect("implicit control tls");
            let _ = tls_stream.write_all(b"220 mock-ftps ready\r\n").await;
            tls_stream
        } else {
            let mut plain = BufReader::new(tcp);
            let _ = plain.get_mut().write_all(b"220 mock-ftps ready\r\n").await;
            let upgraded_tcp: TcpStream = loop {
                line.clear();
                if plain.read_line(&mut line).await.unwrap_or(0) == 0 {
                    return;
                }
                let cmd = line.trim();
                if cmd.eq_ignore_ascii_case("AUTH TLS") {
                    let _ = plain.get_mut().write_all(b"234 AUTH TLS OK\r\n").await;
                    break plain.into_inner();
                } else if cmd.to_ascii_uppercase().starts_with("USER ") && reject_plain_user {
                    *rejected_ref.lock().unwrap() = true;
                    let _ = plain
                        .get_mut()
                        .write_all(b"530 Must issue AUTH TLS first\r\n")
                        .await;
                } else {
                    let _ = plain.get_mut().write_all(b"500 Unknown command\r\n").await;
                }
            };
            acceptor.accept(upgraded_tcp).await.expect("control tls")
        };
        let mut reader = BufReader::new(tls);
        let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        files.insert("hello.txt".to_string(), b"hello-from-ftps".to_vec());
        let mut data_listener: Option<TcpListener> = None;

        loop {
            line.clear();
            if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                break;
            }
            let cmd = line.trim();
            let (verb, arg) = cmd.split_once(' ').unwrap_or((cmd, ""));
            let verb = verb.to_ascii_uppercase();

            match verb.as_str() {
                "PBSZ" => {
                    if arg == "0" {
                        *pbsz_ref.lock().unwrap() = true;
                    }
                    let _ = reader.get_mut().write_all(b"200 OK\r\n").await;
                }
                "PROT" => {
                    if arg.eq_ignore_ascii_case("P") {
                        *prot_ref.lock().unwrap() = true;
                    }
                    let _ = reader.get_mut().write_all(b"200 OK\r\n").await;
                }
                "TYPE" | "NOOP" => {
                    let _ = reader.get_mut().write_all(b"200 OK\r\n").await;
                }
                "USER" => {
                    let _ = reader
                        .get_mut()
                        .write_all(b"331 Password required\r\n")
                        .await;
                }
                "PASS" => {
                    if arg == "secret" {
                        let _ = reader.get_mut().write_all(b"230 Login OK\r\n").await;
                    } else {
                        let _ = reader.get_mut().write_all(b"530 Login failed\r\n").await;
                    }
                }
                "PASV" => {
                    let dl = TcpListener::bind("127.0.0.1:0").await.expect("pasv bind");
                    let dp = dl.local_addr().expect("pasv addr").port();
                    data_listener = Some(dl);
                    let reply = format!(
                        "227 Entering Passive Mode (127,0,0,1,{},{})\r\n",
                        dp >> 8,
                        dp & 0xff
                    );
                    let _ = reader.get_mut().write_all(reply.as_bytes()).await;
                }
                "MLSD" => {
                    let dl = data_listener.take().expect("pasv before mlsd");
                    let _ = reader
                        .get_mut()
                        .write_all(b"150 Opening data channel\r\n")
                        .await;
                    let (dtcp, _) = dl.accept().await.expect("data accept");
                    let mut dtls = acceptor.accept(dtcp).await.expect("data tls");
                    handshakes_ref
                        .lock()
                        .unwrap()
                        .push(dtls.get_ref().1.handshake_kind());
                    let mut listing = String::from("type=cdir;modify=20261229120000; .\r\n");
                    for (name, body) in &files {
                        listing.push_str(&format!(
                            "type=file;size={};modify=20261229120000; {name}\r\n",
                            body.len()
                        ));
                    }
                    let _ = dtls.write_all(listing.as_bytes()).await;
                    let _ = dtls.shutdown().await;
                    let _ = reader
                        .get_mut()
                        .write_all(b"226 Transfer complete\r\n")
                        .await;
                }
                "RETR" => {
                    let key = arg.trim_start_matches('/');
                    let Some(payload) = files.get(key).cloned() else {
                        data_listener = None;
                        let _ = reader.get_mut().write_all(b"550 Not found\r\n").await;
                        continue;
                    };
                    let dl = data_listener.take().expect("pasv before retr");
                    let _ = reader
                        .get_mut()
                        .write_all(b"150 Opening data channel\r\n")
                        .await;
                    let (dtcp, _) = dl.accept().await.expect("data accept");
                    let mut dtls = acceptor.accept(dtcp).await.expect("data tls");
                    handshakes_ref
                        .lock()
                        .unwrap()
                        .push(dtls.get_ref().1.handshake_kind());
                    let _ = dtls.write_all(&payload).await;
                    let _ = dtls.shutdown().await;
                    let _ = reader
                        .get_mut()
                        .write_all(b"226 Transfer complete\r\n")
                        .await;
                }
                "STOR" => {
                    let key = arg.trim_start_matches('/').to_string();
                    let dl = data_listener.take().expect("pasv before stor");
                    let _ = reader
                        .get_mut()
                        .write_all(b"150 Opening data channel\r\n")
                        .await;
                    let (dtcp, _) = dl.accept().await.expect("data accept");
                    let mut dtls = acceptor.accept(dtcp).await.expect("data tls");
                    handshakes_ref
                        .lock()
                        .unwrap()
                        .push(dtls.get_ref().1.handshake_kind());
                    let mut body = Vec::new();
                    let _ = dtls.read_to_end(&mut body).await;
                    files.insert(key, body);
                    let _ = reader
                        .get_mut()
                        .write_all(b"226 Transfer complete\r\n")
                        .await;
                }
                "MKD" => {
                    let _ = reader
                        .get_mut()
                        .write_all(format!("257 \"{arg}\" created\r\n").as_bytes())
                        .await;
                }
                "DELE" => {
                    let key = arg.trim_start_matches('/');
                    if files.remove(key).is_some() {
                        let _ = reader.get_mut().write_all(b"250 Deleted\r\n").await;
                    } else {
                        let _ = reader.get_mut().write_all(b"550 Not found\r\n").await;
                    }
                }
                "QUIT" => {
                    let _ = reader.get_mut().write_all(b"221 Bye\r\n").await;
                    break;
                }
                _ => {
                    let _ = reader.get_mut().write_all(b"502 Not implemented\r\n").await;
                }
            }
        }
    });

    MockServer {
        addr: "localhost".to_string(),
        port,
        _cert_file: cert_file,
        data_handshakes,
        plain_user_rejected,
        saw_pbsz,
        saw_prot_p,
    }
}

#[tokio::test]
async fn explicit_ftps_crud_and_tls_session_resumption() {
    let server = spawn_mock_ftps_server(true, false).await;

    let mut cfg = FtpsConfig::new(&server.addr, "alice", "secret");
    cfg.port = server.port;
    cfg.ca_pem_path = Some(server._cert_file.path().to_path_buf());

    let backend = FtpsBackend::connect(cfg).await.expect("connect ftps");
    assert_eq!(backend.backend_name(), "ftps");

    // Initial listing + read.
    let items = backend.list("").await.expect("list");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "hello.txt");
    let body = backend.read_bytes("hello.txt").await.expect("read");
    assert_eq!(body, Bytes::from_static(b"hello-from-ftps"));

    // Write + stat + list + delete.
    backend
        .write_bytes("upload.bin", Bytes::from_static(b"0123456789"))
        .await
        .expect("write");
    let st = backend.stat("upload.bin").await.expect("stat");
    assert_eq!(st.size, 10);
    backend.mkdir("nested").await.expect("mkdir");
    backend.delete("upload.bin").await.expect("delete");
    let items_after = backend.list("").await.expect("list after delete");
    assert_eq!(items_after.len(), 1);

    backend.quit().await.expect("quit");

    assert!(!*server.plain_user_rejected.lock().unwrap());
    let handshakes = server.data_handshakes.lock().unwrap();
    assert!(
        !handshakes.is_empty(),
        "expected at least one data TLS handshake"
    );
    assert!(
        handshakes
            .iter()
            .all(|h| *h == Some(HandshakeKind::Resumed)),
        "expected every data channel to resume the control TLS session, got: {handshakes:?}"
    );
}

#[tokio::test]
async fn implicit_ftps_crud_and_tls_session_resumption() {
    let server = spawn_mock_ftps_server(false, true).await;

    let mut cfg = FtpsConfig::new(&server.addr, "alice", "secret");
    cfg.port = server.port;
    cfg.implicit_tls = true;
    cfg.ca_pem_path = Some(server._cert_file.path().to_path_buf());

    let backend = FtpsBackend::connect(cfg)
        .await
        .expect("connect implicit ftps");
    assert_eq!(backend.list("").await.expect("list").len(), 1);
    assert_eq!(
        backend.read_bytes("hello.txt").await.expect("read"),
        Bytes::from_static(b"hello-from-ftps")
    );
    backend
        .write_bytes("imp.bin", Bytes::from_static(b"abc"))
        .await
        .expect("write");
    backend.delete("imp.bin").await.expect("delete");
    backend.quit().await.expect("quit");

    assert!(*server.saw_pbsz.lock().unwrap(), "expected PBSZ 0");
    assert!(*server.saw_prot_p.lock().unwrap(), "expected PROT P");
    let handshakes = server.data_handshakes.lock().unwrap();
    assert!(!handshakes.is_empty());
    assert!(
        handshakes
            .iter()
            .all(|h| *h == Some(HandshakeKind::Resumed)),
        "expected every implicit FTPS data channel to resume TLS session: {handshakes:?}"
    );
}

#[tokio::test]
async fn untrusted_ca_is_rejected() {
    let server = spawn_mock_ftps_server(false, false).await;
    let mut cfg = FtpsConfig::new(&server.addr, "alice", "secret");
    cfg.port = server.port;
    // No custom CA bundle supplied -> self-signed cert must be rejected.
    let res = FtpsBackend::connect(cfg).await;
    assert!(res.is_err());
}
