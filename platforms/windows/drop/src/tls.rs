//! Who we are, and encryption between devices. Nobody vouches for a certificate in a home network:
//! a device is its certificate, and its SHA-256 is what others know it by.
use ring::digest::{digest, SHA256};
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{ring::default_provider, verify_tls12_signature, verify_tls13_signature, CryptoProvider},
    pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer, ServerName, UnixTime},
    server::danger::{ClientCertVerified, ClientCertVerifier},
    CertificateError, ClientConfig, ClientConnection, DigitallySignedStruct, DistinguishedName, Error, ServerConfig, ServerConnection, SignatureScheme, StreamOwned,
};
use std::{io, net::TcpStream, path::Path, sync::Arc};

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02X}")).collect()
}
pub fn fingerprint(cert: &[u8]) -> String {
    hex(digest(&SHA256, cert).as_ref())
}
/// A name nobody can guess.
pub fn secret() -> String {
    hex(&random::<16>())
}
pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut b).expect("random numbers");
    b
}

pub struct Me {
    cert: CertificateDer<'static>,
    key: PrivateKeyDer<'static>,
    pub fingerprint: String,
    provider: Arc<CryptoProvider>,
}
impl Me {
    /// Kept in a file, so that others know this computer again.
    pub fn load(path: &Path) -> Result<Me, String> {
        let pem = std::fs::read(path).unwrap_or_default();
        if let Ok(me) = Me::from_pem(&pem) {
            return Ok(me);
        }
        let text = |e: rcgen::Error| e.to_string();
        let key = rcgen::KeyPair::generate().map_err(text)?;
        let mut p = rcgen::CertificateParams::default();
        p.distinguished_name.push(rcgen::DnType::CommonName, "Ultra Drop");
        let pem = p.self_signed(&key).map_err(text)?.pem() + &key.serialize_pem();
        let _ = std::fs::write(path, &pem);
        Me::from_pem(pem.as_bytes())
    }
    fn from_pem(pem: &[u8]) -> Result<Me, String> {
        let cert = CertificateDer::from_pem_slice(pem).map_err(|e| e.to_string())?;
        let key = PrivateKeyDer::from_pem_slice(pem).map_err(|e| e.to_string())?;
        let me = Me { fingerprint: fingerprint(&cert), cert, key, provider: Arc::new(default_provider()) };
        // A damaged file must not stop us later.
        me.server().map(|_| me)
    }
    pub fn server(&self) -> Result<Arc<ServerConfig>, String> {
        let c = ServerConfig::builder_with_provider(self.provider.clone())
            .with_safe_default_protocol_versions()
            .and_then(|c| c.with_client_cert_verifier(Arc::new(Peer { want: None, p: self.provider.clone() })).with_single_cert(vec![self.cert.clone()], self.key.clone_key()));
        c.map(Arc::new).map_err(|e| e.to_string())
    }
    /// `want` is whom we mean to reach; anybody else is refused before a word is said.
    pub fn connect(&self, tcp: TcpStream, want: Option<&str>) -> io::Result<(StreamOwned<ClientConnection, TcpStream>, String)> {
        let c = ClientConfig::builder_with_provider(self.provider.clone())
            .with_safe_default_protocol_versions()
            .map_err(io::Error::other)?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Peer { want: want.map(|w| w.to_uppercase()), p: self.provider.clone() }))
            .with_client_auth_cert(vec![self.cert.clone()], self.key.clone_key())
            .map_err(io::Error::other)?;
        let name = ServerName::from(tcp.peer_addr()?.ip());
        let mut s = StreamOwned::new(ClientConnection::new(Arc::new(c), name).map_err(io::Error::other)?, tcp);
        s.conn.complete_io(&mut s.sock)?;
        let f = s.conn.peer_certificates().and_then(|c| c.first()).map(|c| fingerprint(c)).ok_or(io::ErrorKind::InvalidData)?;
        Ok((s, f))
    }
}
/// The stream and the certificate of who called, if it showed one.
pub fn accept(c: Arc<ServerConfig>, tcp: TcpStream) -> io::Result<(StreamOwned<ServerConnection, TcpStream>, Option<String>)> {
    let mut s = StreamOwned::new(ServerConnection::new(c).map_err(io::Error::other)?, tcp);
    s.conn.complete_io(&mut s.sock)?;
    let f = s.conn.peer_certificates().and_then(|c| c.first()).map(|c| fingerprint(c));
    Ok((s, f))
}

/// Checks that the other side holds the key of its certificate, and if it is the one we want.
#[derive(Debug)]
struct Peer {
    want: Option<String>,
    p: Arc<CryptoProvider>,
}
impl Peer {
    fn schemes(&self) -> Vec<SignatureScheme> {
        self.p.signature_verification_algorithms.supported_schemes()
    }
}
impl ServerCertVerifier for Peer {
    fn verify_server_cert(&self, cert: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, Error> {
        match &self.want {
            Some(w) if *w != fingerprint(cert) => Err(Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure)),
            _ => Ok(ServerCertVerified::assertion()),
        }
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(m, c, d, &self.p.signature_verification_algorithms)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(m, c, d, &self.p.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}
impl ClientCertVerifier for Peer {
    fn client_auth_mandatory(&self) -> bool {
        false
    }
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }
    fn verify_client_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: UnixTime) -> Result<ClientCertVerified, Error> {
        Ok(ClientCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(m, c, d, &self.p.signature_verification_algorithms)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(m, c, d, &self.p.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}
