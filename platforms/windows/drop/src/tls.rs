//! Who we are, and encryption between devices. Nobody vouches for a certificate in a home network:
//! a device is its certificate, and its SHA-256 is what others know it by.
use crate::device::{Proof, PROOF};
use ring::{
    digest::{digest, SHA256},
    signature::{EcdsaKeyPair, ECDSA_P256_SHA256_ASN1_SIGNING},
};
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{verify_tls13_signature, CryptoProvider},
    pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer, ServerName, UnixTime},
    server::danger::{ClientCertVerified, ClientCertVerifier},
    version::TLS13,
    CertificateError, ClientConfig, ClientConnection, DigitallySignedStruct, DistinguishedName, Error, ServerConfig, ServerConnection, SignatureScheme, StreamOwned,
};
use std::{io, net::TcpStream, sync::Arc};

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02X}")).collect()
}
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let digit = |c: &u8| (*c as char).to_digit(16);
    s.as_bytes().chunks(2).map(|p| if let [a, b] = p { Some((digit(a)? * 16 + digit(b)?) as u8) } else { None }).collect()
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

/// With `url` as addresses need it, without `=` at the end.
pub fn base64(b: &[u8], url: bool) -> String {
    let signs: &[u8; 64] = if url { b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_" } else { b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/" };
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for t in b.chunks(3) {
        let v = t.iter().fold(0u32, |v, b| v << 8 | *b as u32) << (8 * (3 - t.len()));
        s.extend((0..=t.len()).map(|k| signs[(v >> (18 - 6 * k)) as usize & 63] as char));
        if !url {
            s.extend(std::iter::repeat_n('=', 3 - t.len()));
        }
    }
    s
}
/// Either alphabet, with or without `=` at the end.
pub fn unbase64(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut v, mut n) = (vec![], 0u32, 0);
    for c in s.trim_end_matches('=').bytes() {
        let c = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        (v, n) = (v << 6 | c as u32, n + 6);
        if n >= 8 {
            n -= 8;
            out.push((v >> n) as u8);
        }
    }
    Some(out)
}

pub struct Me {
    cert: CertificateDer<'static>,
    key: PrivateKeyDer<'static>,
    pub fingerprint: String,
    provider: Arc<CryptoProvider>,
}
impl Me {
    /// A new key with its certificate, as text.
    pub fn create() -> Result<String, String> {
        let text = |e: rcgen::Error| e.to_string();
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).map_err(text)?;
        let mut p = rcgen::CertificateParams::default();
        p.distinguished_name.push(rcgen::DnType::CommonName, "Ultra Accessories");
        Ok(p.self_signed(&key).map_err(text)?.pem() + &key.serialize_pem())
    }
    pub fn from_pem(pem: &[u8]) -> Result<Me, String> {
        let cert = CertificateDer::from_pem_slice(pem).map_err(|e| e.to_string())?;
        let key = PrivateKeyDer::from_pem_slice(pem).map_err(|e| e.to_string())?;
        // Deprecated for want of an exchange that withstands quantum computers. The other provider needs a
        // C compiler and CMake for each target, and what is sent here is not worth recording for decades.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let me = Me { fingerprint: fingerprint(&cert), cert, key, provider };
        // A damaged file must not stop us later.
        me.server().map(|_| me)
    }
    /// Signs a server's challenge.
    pub fn prove(&self, challenge: &[u8]) -> Result<Proof, String> {
        let rng = ring::rand::SystemRandom::new();
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, self.key.secret_der(), &rng).map_err(|e| e.to_string())?;
        let s = key.sign(&rng, &[PROOF.as_bytes(), challenge].concat()).map_err(|e| e.to_string())?;
        Ok(Proof { certificate: base64(&self.cert, false), signature: hex(s.as_ref()) })
    }
    pub fn server(&self) -> Result<Arc<ServerConfig>, String> {
        let c = ServerConfig::builder_with_provider(self.provider.clone())
            .with_protocol_versions(&[&TLS13])
            .and_then(|c| c.with_client_cert_verifier(Arc::new(Peer { want: None, p: self.provider.clone() })).with_single_cert(vec![self.cert.clone()], self.key.clone_key()));
        c.map(Arc::new).map_err(|e| e.to_string())
    }
    /// `want` is whom we mean to reach; anybody else is refused before a word is said.
    pub fn connect(&self, tcp: TcpStream, want: Option<&str>) -> io::Result<(StreamOwned<ClientConnection, TcpStream>, String)> {
        let c = ClientConfig::builder_with_provider(self.provider.clone())
            .with_protocol_versions(&[&TLS13])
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
/// The stream and who called.
pub fn accept(c: Arc<ServerConfig>, tcp: TcpStream) -> io::Result<(StreamOwned<ServerConnection, TcpStream>, String)> {
    let mut s = StreamOwned::new(ServerConnection::new(c).map_err(io::Error::other)?, tcp);
    s.conn.complete_io(&mut s.sock)?;
    let f = s.conn.peer_certificates().and_then(|c| c.first()).map(|c| fingerprint(c)).ok_or(io::ErrorKind::InvalidData)?;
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
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        Err(Error::General("only TLS 1.3".into()))
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(m, c, d, &self.p.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}
impl ClientCertVerifier for Peer {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }
    fn verify_client_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: UnixTime) -> Result<ClientCertVerified, Error> {
        Ok(ClientCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        Err(Error::General("only TLS 1.3".into()))
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(m, c, d, &self.p.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_without_a_certificate() {
        let me = Me::from_pem(Me::create().unwrap().as_bytes()).unwrap();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let to = l.local_addr().unwrap();
        let conf = ClientConfig::builder_with_provider(me.provider.clone()).with_protocol_versions(&[&TLS13]).unwrap().dangerous().with_custom_certificate_verifier(Arc::new(Peer { want: None, p: me.provider.clone() })).with_no_client_auth();
        std::thread::scope(|t| {
            t.spawn(|| {
                let mut tcp = TcpStream::connect(to).unwrap();
                let mut c = ClientConnection::new(Arc::new(conf), ServerName::from(to.ip())).unwrap();
                while c.complete_io(&mut tcp).is_ok_and(|n| n != (0, 0)) {}
            });
            assert!(accept(me.server().unwrap(), l.accept().unwrap().0).is_err());
            t.spawn(|| me.connect(TcpStream::connect(to).unwrap(), Some(&me.fingerprint)).unwrap());
            assert_eq!(accept(me.server().unwrap(), l.accept().unwrap().0).unwrap().1, me.fingerprint);
        });
    }
}
