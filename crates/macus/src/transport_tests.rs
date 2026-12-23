use super::*;
use crate::discovery::Endpoint;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{ServerConfig, pki_types::PrivatePkcs8KeyDer},
};

pub(crate) async fn server() -> (Endpoint, TcpListener, TlsAcceptor) {
    let pair = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let key = PrivatePkcs8KeyDer::from(pair.signing_key.serialize_der());
    let cert = pair.cert.der().clone();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = Endpoint {
        url: format!("https://{}", listener.local_addr().unwrap())
            .parse()
            .unwrap(),
        fingerprint: hex::encode(Sha256::digest(&cert)),
        token: format!("macus.0123456789abcdef.{}", "s".repeat(43)),
    };
    let config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key.into())
        .unwrap();
    (endpoint, listener, TlsAcceptor::from(Arc::new(config)))
}

#[tokio::test]
async fn wrong_pin_stops_before_upgrade() {
    let (mut endpoint, listener, tls) = server().await;
    endpoint.fingerprint = "00".repeat(32);
    let peer = async {
        let (tcp, _) = listener.accept().await.unwrap();
        assert!(tls.accept(tcp).await.is_err());
    };
    let (result, _) = tokio::join!(connect(&endpoint), peer);
    assert_eq!(result.err(), Some(Failure::Pin));
}

#[tokio::test]
async fn pinned_upgrade_is_read_only_and_does_not_follow_redirects() {
    for (status, failure) in [
        (403, Failure::Refused),
        (401, Failure::Refused),
        (302, Failure::Protocol),
        (404, Failure::Outdated),
        (503, Failure::Transient),
    ] {
        let (endpoint, listener, tls) = server().await;
        let peer = async {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut stream = tls.accept(tcp).await.unwrap();
            let mut bytes = Vec::new();
            while !bytes.ends_with(b"\r\n\r\n") {
                bytes.push(stream.read_u8().await.unwrap());
            }
            let request = String::from_utf8(bytes).unwrap();
            assert!(request.starts_with("GET /live/websocket?vsn=2.0.0 HTTP/1.1\r\n"));
            assert!(!request.contains(&endpoint.token));
            let encoded = STANDARD_NO_PAD.encode(&endpoint.token);
            assert!(request.contains(&format!(": phoenix, base64url.bearer.phx.{encoded}\r\n")));
            assert_eq!(request.matches(&encoded).count(), 1);
            stream.write_all(format!("HTTP/1.1 {status} Rejected\r\nLocation: /other\r\nContent-Length: 0\r\n\r\n").as_bytes()).await.unwrap();
        };
        let (result, _) = tokio::join!(connect(&endpoint), peer);
        assert_eq!(result.err(), Some(failure));
    }
}
