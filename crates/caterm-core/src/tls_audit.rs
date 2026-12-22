//! TLS certificate audit: connects to a server from this computer, reads the certificate it
//! really presents, and reports it as is.
//!
//! The handshake accepts every certificate on purpose (expired, self-signed, wrong name): an
//! audit has to be able to look at a broken certificate. Trust is evaluated separately and
//! reported in [`TlsAuditResult::trusted`]. No application data is ever sent on the connection.
//!
//! There are no default values here. If the certificate cannot be read, the audit is an error.

use crate::error::{CatermError, IoError, ValidationError};
use openssl::asn1::{Asn1Time, Asn1TimeRef};
use openssl::x509::{X509, X509NameRef};
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore, SignatureScheme,
};
use serde::{Deserialize, Serialize};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);
const EXPIRING_SOON_DAYS: i64 = 15;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TlsAuditResult {
    pub target_host: String,
    pub target_port: u16,
    pub subject: String,
    pub issuer: String,
    pub valid_from: String,
    pub valid_to: String,
    /// Whole days until `notAfter`; negative once the certificate has expired.
    pub days_remaining: i64,
    pub protocol: String,
    pub cipher_suite: String,
    pub is_expired: bool,
    pub is_self_signed: bool,
    /// Whether the chain and host name verify against the Mozilla and operating system roots.
    pub trusted: bool,
    pub trust_error: Option<String>,
    /// "HEALTHY", "EXPIRING_SOON", "EXPIRED", "NOT_YET_VALID", "UNTRUSTED"
    pub status: String,
}

fn invalid(msg: impl Into<String>) -> CatermError {
    CatermError::Validation(ValidationError::Generic(msg.into()))
}

fn failed(msg: impl Into<String>) -> CatermError {
    CatermError::Io(IoError::Generic(msg.into()))
}

/// Accepts any certificate, and remembers what a normal client would have said about it.
#[derive(Debug)]
struct RecordingVerifier {
    webpki: Arc<WebPkiServerVerifier>,
    outcome: Mutex<Option<Result<(), String>>>,
}

impl ServerCertVerifier for RecordingVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let outcome = self
            .webpki
            .verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
            .map(|_| ())
            .map_err(|e| e.to_string());
        if let Ok(mut slot) = self.outcome.lock() {
            *slot = Some(outcome);
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.webpki.supported_verify_schemes()
    }
}

fn roots() -> Arc<RootCertStore> {
    static ROOTS: OnceLock<Arc<RootCertStore>> = OnceLock::new();
    ROOTS
        .get_or_init(|| {
            let mut store = RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            };
            // Company or locally installed CAs. A failure here only means fewer extra roots.
            store.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
            Arc::new(store)
        })
        .clone()
}

/// The ring backend. rustls marks `ring::default_provider` deprecated because it has no
/// post-quantum key exchange; this client only reads the certificate and sends no application
/// data, so ring stays until the app chooses a provider as a whole.
#[allow(deprecated)]
fn crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

pub fn run_tls_audit(target_host: &str, port: Option<u16>) -> Result<TlsAuditResult, CatermError> {
    let port = port.unwrap_or(443);
    let target = target_host.trim();
    if target.is_empty() {
        return Err(invalid("Target host cannot be empty"));
    }
    let server_name = ServerName::try_from(target.to_string()).map_err(|_| {
        invalid(format!(
            "'{target}' is not a valid host name or IP address (enter it without https:// or a path)"
        ))
    })?;

    let mut tcp = connect(target, port)?;
    let provider = crypto_provider();
    let webpki = WebPkiServerVerifier::builder_with_provider(roots(), provider.clone())
        .build()
        .map_err(|e| failed(format!("Could not load the trusted root certificates: {e}")))?;
    let verifier = Arc::new(RecordingVerifier {
        webpki,
        outcome: Mutex::new(None),
    });
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| failed(format!("TLS setup failed: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(verifier.clone())
        .with_no_client_auth();
    let mut conn = ClientConnection::new(Arc::new(config), server_name)
        .map_err(|e| failed(format!("TLS setup failed: {e}")))?;
    while conn.is_handshaking() {
        let (read, written) = conn.complete_io(&mut tcp).map_err(|e| {
            failed(format!(
                "TLS handshake with {target}:{port} failed, no certificate was read: {e}"
            ))
        })?;
        if read == 0 && written == 0 {
            return Err(failed(format!(
                "{target}:{port} closed the connection during the TLS handshake"
            )));
        }
    }

    let leaf = conn
        .peer_certificates()
        .and_then(|chain| chain.first())
        .ok_or_else(|| failed(format!("{target}:{port} did not present a certificate")))?;
    let trust = verifier
        .outcome
        .lock()
        .ok()
        .and_then(|slot| slot.clone())
        .unwrap_or_else(|| Err("The certificate was not verified".to_string()));
    let protocol = conn.protocol_version().map(|v| format!("{v:?}"));
    let cipher = conn
        .negotiated_cipher_suite()
        .map(|s| format!("{:?}", s.suite()));
    let (Some(protocol), Some(cipher)) = (protocol, cipher) else {
        return Err(failed("The TLS handshake finished without a cipher suite"));
    };
    let now = jiff::Timestamp::now().as_second();
    describe_certificate(target, port, leaf, trust, protocol, cipher, now)
}

fn connect(host: &str, port: u16) -> Result<TcpStream, CatermError> {
    let addrs = (host, port)
        .to_socket_addrs()
        .map_err(|e| failed(format!("Could not resolve '{host}': {e}")))?;
    let mut last = "no address found".to_string();
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, TIMEOUT) {
            Ok(tcp) => {
                tcp.set_read_timeout(Some(TIMEOUT))
                    .and_then(|()| tcp.set_write_timeout(Some(TIMEOUT)))
                    .map_err(|e| failed(format!("Could not set a connection timeout: {e}")))?;
                return Ok(tcp);
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(failed(format!(
        "Could not connect to {host}:{port}: {last}"
    )))
}

/// Builds the report from a DER certificate. `now` is a parameter so expiry can be tested.
fn describe_certificate(
    target: &str,
    port: u16,
    der: &[u8],
    trust: Result<(), String>,
    protocol: String,
    cipher_suite: String,
    now: i64,
) -> Result<TlsAuditResult, CatermError> {
    let bad = |e: openssl::error::ErrorStack| {
        failed(format!(
            "The certificate of {target} could not be parsed: {e}"
        ))
    };
    let cert = X509::from_der(der).map_err(bad)?;
    let not_before = unix_seconds(cert.not_before()).map_err(bad)?;
    let not_after = unix_seconds(cert.not_after()).map_err(bad)?;

    let days_remaining = (not_after - now).div_euclid(86_400);
    let is_expired = now > not_after;
    let status = if is_expired {
        "EXPIRED"
    } else if now < not_before {
        "NOT_YET_VALID"
    } else if trust.is_err() {
        "UNTRUSTED"
    } else if days_remaining < EXPIRING_SOON_DAYS {
        "EXPIRING_SOON"
    } else {
        "HEALTHY"
    };

    let subject_der = cert.subject_name().to_der().map_err(bad)?;
    let issuer_der = cert.issuer_name().to_der().map_err(bad)?;
    Ok(TlsAuditResult {
        target_host: target.to_string(),
        target_port: port,
        subject: name_text(cert.subject_name()),
        issuer: name_text(cert.issuer_name()),
        valid_from: iso(not_before),
        valid_to: iso(not_after),
        days_remaining,
        protocol,
        cipher_suite,
        is_expired,
        is_self_signed: subject_der == issuer_der,
        trusted: trust.is_ok(),
        trust_error: trust.err(),
        status: status.to_string(),
    })
}

fn unix_seconds(time: &Asn1TimeRef) -> Result<i64, openssl::error::ErrorStack> {
    let diff = Asn1Time::from_unix(0)?.diff(time)?;
    Ok(i64::from(diff.days) * 86_400 + i64::from(diff.secs))
}

fn iso(seconds: i64) -> String {
    jiff::Timestamp::from_second(seconds)
        .map(|t| t.to_string())
        .unwrap_or_else(|_| format!("@{seconds}"))
}

fn name_text(name: &X509NameRef) -> String {
    name.entries()
        .map(|entry| {
            let key = entry.object().nid().short_name().unwrap_or("OID");
            let value = entry
                .data()
                .to_string()
                .unwrap_or_else(|_| "(unreadable)".to_string());
            format!("{key}={value}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use openssl::hash::MessageDigest;
    use openssl::pkey::{PKey, Private};
    use openssl::rsa::Rsa;
    use openssl::x509::X509NameBuilder;
    use std::net::TcpListener;

    const DAY: i64 = 86_400;

    fn self_signed(from: i64, to: i64) -> (X509, PKey<Private>) {
        let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
        let mut name = X509NameBuilder::new().unwrap();
        name.append_entry_by_text("CN", "audit.test").unwrap();
        let name = name.build();
        let mut b = X509::builder().unwrap();
        b.set_version(2).unwrap();
        b.set_subject_name(&name).unwrap();
        b.set_issuer_name(&name).unwrap();
        b.set_pubkey(&key).unwrap();
        b.set_not_before(&Asn1Time::from_unix(from).unwrap())
            .unwrap();
        b.set_not_after(&Asn1Time::from_unix(to).unwrap()).unwrap();
        b.sign(&key, MessageDigest::sha256()).unwrap();
        (b.build(), key)
    }

    fn describe(from: i64, to: i64, now: i64, trust: Result<(), String>) -> TlsAuditResult {
        let der = self_signed(from, to).0.to_der().unwrap();
        describe_certificate("audit.test", 443, &der, trust, "P".into(), "C".into(), now).unwrap()
    }

    #[test]
    fn days_and_status_come_from_the_real_dates() {
        let t = 1_800_000_000;
        let healthy = describe(t - DAY, t + 40 * DAY, t, Ok(()));
        assert_eq!(
            (healthy.days_remaining, healthy.status.as_str()),
            (40, "HEALTHY")
        );
        assert_eq!(healthy.subject, "CN=audit.test");
        assert_eq!(healthy.valid_to, iso(t + 40 * DAY));

        assert_eq!(
            describe(t - DAY, t + 3 * DAY, t, Ok(())).status,
            "EXPIRING_SOON"
        );
        assert_eq!(
            describe(t + DAY, t + 40 * DAY, t, Ok(())).status,
            "NOT_YET_VALID"
        );

        let untrusted = describe(t - DAY, t + 40 * DAY, t, Err("unknown issuer".into()));
        assert_eq!(untrusted.status, "UNTRUSTED");
        assert!(!untrusted.trusted && untrusted.is_self_signed);

        let expired = describe(t - 90 * DAY, t - 1, t, Err("expired".into()));
        assert!(expired.is_expired);
        assert_eq!(
            (expired.days_remaining, expired.status.as_str()),
            (-1, "EXPIRED")
        );
    }

    #[test]
    fn unreadable_certificate_is_an_error() {
        for der in [&b""[..], &b"not a certificate"[..]] {
            assert!(
                describe_certificate("x", 443, der, Ok(()), "P".into(), "C".into(), 0).is_err()
            );
        }
    }

    /// One real handshake against a local TLS server using the given certificate.
    #[allow(deprecated)]
    fn audit_local_server(from: i64, to: i64) -> TlsAuditResult {
        let (cert, key) = self_signed(from, to);
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(cert.to_der().unwrap())],
            rustls::pki_types::PrivatePkcs8KeyDer::from(key.private_key_to_pkcs8().unwrap()).into(),
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut tcp, _) = listener.accept().unwrap();
            let mut conn = rustls::ServerConnection::new(Arc::new(config)).unwrap();
            while conn.is_handshaking() {
                if conn.complete_io(&mut tcp).is_err() {
                    break;
                }
            }
        });
        let result = run_tls_audit("127.0.0.1", Some(port)).unwrap();
        server.join().unwrap();
        result
    }

    #[test]
    fn expired_and_self_signed_servers_are_still_read() {
        let now = jiff::Timestamp::now().as_second();
        let expired = audit_local_server(now - 100 * DAY, now - 10 * DAY - 60);
        assert_eq!(
            (expired.status.as_str(), expired.days_remaining),
            ("EXPIRED", -11)
        );

        let own = audit_local_server(now - DAY, now + 200 * DAY + 600);
        assert_eq!(
            (own.status.as_str(), own.days_remaining),
            ("UNTRUSTED", 200)
        );
        assert!(own.is_self_signed && own.trust_error.is_some());
        assert_eq!(own.protocol, "TLSv1_3");
    }

    #[test]
    fn unreachable_or_non_tls_server_is_an_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || drop(listener.accept()));
        assert!(run_tls_audit("127.0.0.1", Some(port)).is_err());
        server.join().unwrap();
        assert!(run_tls_audit("127.0.0.1", Some(port)).is_err());
        assert!(run_tls_audit("", None).is_err());
        assert!(run_tls_audit("https://example.com/", None).is_err());
    }

    /// Needs internet: `cargo test -p caterm-core --lib tls_audit -- --ignored`
    #[test]
    #[ignore]
    fn real_servers() {
        for (host, want) in [
            ("cloudflare.com", None),
            ("expired.badssl.com", Some("EXPIRED")),
            ("self-signed.badssl.com", Some("UNTRUSTED")),
            ("wrong.host.badssl.com", Some("UNTRUSTED")),
        ] {
            let r = run_tls_audit(host, None).unwrap();
            println!("{r:#?}");
            match want {
                Some(status) => assert_eq!(r.status, status, "{host}"),
                None => assert!(r.trusted, "{host}"),
            }
        }
    }
}
