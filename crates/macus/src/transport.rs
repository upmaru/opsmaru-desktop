//! The publication authenticates the leaf. Rustls still checks possession of
//! its private key. Construct the credential-bearing upgrade only after TLS.
use crate::{discovery::Endpoint, identity::Identity};
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use sha2::{Digest, Sha256};
use std::{sync::Arc, time::Duration};
use tokio::{net::TcpStream, time::timeout};
use tokio_rustls::{
    TlsConnector,
    client::TlsStream,
    rustls::{
        self,
        client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        crypto::aws_lc_rs,
        pki_types::{CertificateDer, ServerName, UnixTime},
    },
};
use tokio_tungstenite::{
    WebSocketStream, client_async_with_config,
    tungstenite::{
        Error,
        client::IntoClientRequest,
        handshake::client::{Request, Response},
        http::header::SEC_WEBSOCKET_PROTOCOL,
        protocol::WebSocketConfig,
    },
};

pub type Socket = WebSocketStream<TlsStream<TcpStream>>;

/// The largest message read. A list of 100,000 instances fits.
pub const MESSAGE_LIMIT: usize = 16 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Pin,
    Refused,
    Transient,
    Protocol,
    /// This Macus has no live channel.
    Outdated,
}

#[derive(Debug)]
struct Leaf(String);

impl ServerCertVerifier for Leaf {
    fn verify_server_cert(
        &self,
        leaf: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if hex::encode(Sha256::digest(leaf.as_ref())) != self.0 {
            return Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ));
        }
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.3 required".into()))
    }
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signature: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            signature,
            &aws_lc_rs::default_provider().signature_verification_algorithms,
        )
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        aws_lc_rs::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The bearer credential admits the connection. A certificate that Macus does
/// not trust counts as none.
pub async fn connect(endpoint: &Endpoint, identity: Option<&Identity>) -> Result<Socket, Failure> {
    timeout(CONNECT_TIMEOUT, upgrade(endpoint, identity))
        .await
        .map_err(|_| Failure::Transient)?
}

/// A TLS 1.3 connection to the published certificate, with this app's own if
/// it has one.
pub async fn connect_tls(
    endpoint: &Endpoint,
    identity: Option<&Identity>,
) -> Result<TlsStream<TcpStream>, Failure> {
    let url = &endpoint.url;
    let host = url
        .host_str()
        .ok_or(Failure::Protocol)?
        .trim_matches(['[', ']']);
    let name = ServerName::try_from(host.to_string()).map_err(|_| Failure::Protocol)?;
    let config =
        rustls::ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|_| Failure::Protocol)?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Leaf(endpoint.fingerprint.clone())));
    let config = match identity {
        Some(identity) => config
            .with_client_auth_cert(vec![identity.certificate.clone()], identity.key.clone_key())
            .map_err(|_| Failure::Protocol)?,
        None => config.with_no_client_auth(),
    };
    let tcp = TcpStream::connect((host, url.port().unwrap_or(443)))
        .await
        .map_err(|_| Failure::Transient)?;
    TlsConnector::from(Arc::new(config))
        .connect(name, tcp)
        .await
        .map_err(|e| {
            match e
                .get_ref()
                .and_then(|cause| cause.downcast_ref::<rustls::Error>())
            {
                Some(rustls::Error::InvalidCertificate(_)) => Failure::Pin,
                _ => Failure::Transient,
            }
        })
}

/// A WebSocket of the native API. Only this app's certificate admits it. The
/// error is the status, if the server gave one.
pub async fn connect_native(
    endpoint: &Endpoint,
    identity: &Identity,
    path: &str,
    limit: usize,
) -> Result<Socket, Option<u16>> {
    let tls = connect_tls(endpoint, Some(identity))
        .await
        .map_err(|_| None)?;
    let uri = format!("wss://{}{path}", endpoint.authority());
    let request = uri.into_client_request().map_err(|_| None)?;
    Ok(handshake(request, tls, limit).await?.0)
}

/// Never follows redirects, and never passes on a raw HTTP error.
async fn handshake(
    request: Request,
    tls: TlsStream<TcpStream>,
    limit: usize,
) -> Result<(Socket, Response), Option<u16>> {
    let config = WebSocketConfig::default()
        .max_frame_size(Some(limit))
        .max_message_size(Some(limit));
    client_async_with_config(request, tls, Some(config))
        .await
        .map_err(|error| match error {
            Error::Http(response) => Some(response.status().as_u16()),
            _ => None,
        })
}

async fn upgrade(endpoint: &Endpoint, identity: Option<&Identity>) -> Result<Socket, Failure> {
    let tls = connect_tls(endpoint, identity).await?;
    let uri = format!("wss://{}/live/websocket?vsn=2.0.0", endpoint.authority());
    let mut request = uri.into_client_request().map_err(|_| Failure::Protocol)?;
    let mut header = tokio_tungstenite::tungstenite::http::HeaderValue::from_str(&format!(
        "phoenix, base64url.bearer.phx.{}",
        STANDARD_NO_PAD.encode(&endpoint.token)
    ))
    .map_err(|_| Failure::Protocol)?;
    header.set_sensitive(true);
    request.headers_mut().insert(SEC_WEBSOCKET_PROTOCOL, header);
    let (socket, response) = handshake(request, tls, MESSAGE_LIMIT)
        .await
        .map_err(|status| match status {
            Some(401 | 403) => Failure::Refused,
            Some(404) => Failure::Outdated,
            Some(300..=399) => Failure::Protocol,
            _ => Failure::Transient,
        })?;
    if response
        .headers()
        .get(SEC_WEBSOCKET_PROTOCOL)
        .is_none_or(|v| v != "phoenix")
    {
        return Err(Failure::Protocol);
    }
    Ok(socket)
}

#[cfg(test)]
#[path = "transport_tests.rs"]
pub(crate) mod tests;
