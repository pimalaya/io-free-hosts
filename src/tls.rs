//! # TLS
//!
//! The provider-agnostic TLS options a consumer fills in, and the builders
//! turning them into a session of the provider they pick.
//!
//! A client names how its sessions are secured in [`Tls`], a server the
//! certificate it presents in [`TlsAccept`]: the backend types (`rustls`,
//! `native-tls`) never escape this crate. [`Stream`] and [`NetHost`] read
//! them.
//!
//! ALPN lives on [`Rustls`] because only [`Stream`] reads it, under rustls
//! alone. [`NetHost`] never does: each of its handshakes offers the
//! identifiers its request names, under rustls and native-tls alike.
//!
//! [`Stream`]: crate::stream::Stream
//! [`NetHost`]: crate::net::NetHost

#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
mod pinned;

use std::{error::Error, fmt, io, path::PathBuf};

/// Why a TLS session could not be set up.
#[derive(Debug)]
pub enum TlsError {
    /// The provider asked for is not compiled in; names the cargo
    /// features that would bring it.
    MissingFeature(&'static str),
    /// A certificate or key file could not be read.
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// A certificate file holds no certificate.
    CertEmpty(PathBuf),
    /// A certificate or key file is not valid PEM.
    #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
    Pem {
        /// The file.
        path: PathBuf,
        /// Why.
        source: rustls::pki_types::pem::Error,
    },
    /// The name to verify is not a valid server name.
    #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
    ServerName(rustls::pki_types::InvalidDnsNameError),
    /// Rustls refused the configuration or the session.
    #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
    Rustls(rustls::Error),
    /// Native TLS refused the configuration or the handshake.
    #[cfg(feature = "native-tls")]
    NativeTls(native_tls::Error),
    /// The handshake stopped on a socket that was not ready.
    #[cfg(feature = "native-tls")]
    HandshakeWouldBlock,
}

impl fmt::Display for TlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingFeature(features) => write!(f, "missing cargo feature: {features}"),
            Self::Read { path, .. } => write!(f, "read TLS file {}", path.display()),
            Self::CertEmpty(path) => write!(f, "empty TLS certificate at {}", path.display()),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            Self::Pem { path, .. } => write!(f, "parse PEM at {}", path.display()),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            Self::ServerName(_) => f.write_str("invalid TLS server name"),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            Self::Rustls(_) => f.write_str("rustls failed"),
            #[cfg(feature = "native-tls")]
            Self::NativeTls(_) => f.write_str("native TLS failed"),
            #[cfg(feature = "native-tls")]
            Self::HandshakeWouldBlock => f.write_str("TLS handshake stopped on a socket not ready"),
        }
    }
}

impl Error for TlsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            Self::Pem { source, .. } => Some(source),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            Self::ServerName(err) => Some(err),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            Self::Rustls(err) => Some(err),
            #[cfg(feature = "native-tls")]
            Self::NativeTls(err) => Some(err),
            _ => None,
        }
    }
}

#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
impl From<rustls::Error> for TlsError {
    fn from(err: rustls::Error) -> Self {
        Self::Rustls(err)
    }
}

#[cfg(feature = "native-tls")]
impl From<native_tls::Error> for TlsError {
    fn from(err: native_tls::Error) -> Self {
        Self::NativeTls(err)
    }
}

/// TLS settings of a client, shared by both backends.
#[derive(Clone, Debug, Default)]
pub struct Tls {
    /// TLS backend selector. `None` falls back to the first enabled feature
    /// in this order: `rustls-ring`, `rustls-aws`, `native-tls`.
    pub provider: Option<TlsProvider>,
    /// Rustls-specific options. Ignored when the resolved provider is
    /// [`TlsProvider::NativeTls`].
    pub rustls: Rustls,
    /// Certificate to trust in the server, beside the platform store.
    pub server: Option<TlsServer>,
    /// Certificate presented when the server asks for one (mutual TLS).
    pub client: Option<TlsClient>,
}

/// What the client trusts in the server, beyond the platform store.
#[derive(Clone, Debug)]
pub struct TlsServer {
    /// Path to the PEM certificate.
    ///
    /// Under rustls it is pinned to the server's leaf, else used as an
    /// extra trust anchor; under native-tls, a root certificate.
    pub cert: PathBuf,
}

/// The certificate the client presents, with its private key.
#[derive(Clone, Debug)]
pub struct TlsClient {
    /// Path to the PEM certificate, optionally followed by intermediates.
    pub cert: PathBuf,
    /// Path to the PEM private key.
    ///
    /// PKCS#8 under native-tls, rustls also reads PKCS#1 and SEC1.
    pub key: PathBuf,
}

/// TLS settings of a server: the certificate it presents to the clients
/// whose streams it accepts TLS on, with its private key.
#[derive(Clone, Debug)]
pub struct TlsAccept {
    /// TLS backend selector, falling back as [`Tls::provider`] does.
    pub provider: Option<TlsProvider>,
    /// Rustls crypto provider, falling back as [`Rustls::crypto`] does.
    pub crypto: Option<RustlsCrypto>,
    /// Path to the PEM certificate, optionally followed by intermediates.
    pub cert: PathBuf,
    /// Path to the PEM private key.
    ///
    /// PKCS#8 under native-tls, rustls also reads PKCS#1 and SEC1.
    pub key: PathBuf,
}

/// TLS backend selector.
#[derive(Clone, Debug)]
pub enum TlsProvider {
    /// The rustls backend.
    Rustls,
    /// The platform-backed native-tls backend.
    NativeTls,
}

/// Rustls-specific TLS options.
#[derive(Clone, Debug, Default)]
pub struct Rustls {
    /// Crypto provider. `None` falls back to `ring` if enabled, otherwise
    /// `aws-lc-rs`.
    pub crypto: Option<RustlsCrypto>,
    /// ALPN protocol identifiers offered during the handshake (e.g.
    /// `vec!["imap".into()]`). An empty vec skips ALPN negotiation. Read by
    /// `Stream` under rustls only, never by `native-tls` nor by `NetHost`.
    pub alpn: Vec<String>,
}

/// Rustls crypto provider selector.
#[derive(Clone, Debug)]
pub enum RustlsCrypto {
    /// The aws-lc-rs crypto provider.
    Aws,
    /// The ring crypto provider.
    Ring,
}

/// Picks the TLS provider `provider` names, else the one compiled in,
/// Rustls first.
#[cfg(any(
    feature = "rustls-aws",
    feature = "rustls-ring",
    feature = "native-tls"
))]
pub(crate) fn tls_provider(provider: Option<&TlsProvider>) -> Result<TlsProvider, TlsError> {
    let provider = match provider {
        #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
        Some(TlsProvider::Rustls) => TlsProvider::Rustls,
        #[cfg(not(feature = "rustls-aws"))]
        #[cfg(not(feature = "rustls-ring"))]
        Some(TlsProvider::Rustls) => {
            return Err(TlsError::MissingFeature("`rustls-aws` or `rustls-ring`"));
        }
        #[cfg(feature = "native-tls")]
        Some(TlsProvider::NativeTls) => TlsProvider::NativeTls,
        #[cfg(not(feature = "native-tls"))]
        Some(TlsProvider::NativeTls) => return Err(TlsError::MissingFeature("`native-tls`")),
        #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
        None => TlsProvider::Rustls,
        #[cfg(not(feature = "rustls-aws"))]
        #[cfg(not(feature = "rustls-ring"))]
        #[cfg(feature = "native-tls")]
        None => TlsProvider::NativeTls,
    };

    Ok(provider)
}

/// The bytes of the TLS file at `path`.
#[cfg(any(
    feature = "rustls-aws",
    feature = "rustls-ring",
    feature = "native-tls"
))]
fn read(path: &PathBuf) -> Result<Vec<u8>, TlsError> {
    std::fs::read(path).map_err(|source| TlsError::Read {
        path: path.clone(),
        source,
    })
}

/// The rustls crypto provider `crypto` names, else the one compiled in,
/// ring first, installed as the process default when none is.
#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
fn rustls_crypto(
    crypto: Option<&RustlsCrypto>,
) -> Result<std::sync::Arc<rustls::crypto::CryptoProvider>, TlsError> {
    use rustls::crypto::{self, CryptoProvider};

    let provider = match crypto {
        #[cfg(feature = "rustls-aws")]
        Some(RustlsCrypto::Aws) => crypto::aws_lc_rs::default_provider(),
        #[cfg(not(feature = "rustls-aws"))]
        Some(RustlsCrypto::Aws) => return Err(TlsError::MissingFeature("`rustls-aws`")),
        #[cfg(feature = "rustls-ring")]
        Some(RustlsCrypto::Ring) => crypto::ring::default_provider(),
        #[cfg(not(feature = "rustls-ring"))]
        Some(RustlsCrypto::Ring) => return Err(TlsError::MissingFeature("`rustls-ring`")),
        #[cfg(feature = "rustls-ring")]
        None => crypto::ring::default_provider(),
        #[cfg(not(feature = "rustls-ring"))]
        #[cfg(feature = "rustls-aws")]
        None => crypto::aws_lc_rs::default_provider(),
    };

    let provider = match provider.install_default() {
        Ok(()) => CryptoProvider::get_default().unwrap().clone(),
        Err(provider) => provider,
    };

    Ok(provider)
}

/// The certificate chain of the PEM file at `path`, leaf first.
#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
fn rustls_chain(
    path: &PathBuf,
) -> Result<Vec<rustls::pki_types::CertificateDer<'static>>, TlsError> {
    use rustls::pki_types::{CertificateDer, pem::PemObject};

    let pem = read(path)?;
    let chain = CertificateDer::pem_slice_iter(&pem).collect::<Result<Vec<_>, _>>();
    let chain = chain.map_err(|source| TlsError::Pem {
        path: path.clone(),
        source,
    })?;

    if chain.is_empty() {
        return Err(TlsError::CertEmpty(path.clone()));
    }

    Ok(chain)
}

/// The private key of the PEM file at `path`.
#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
fn rustls_key(path: &PathBuf) -> Result<rustls::pki_types::PrivateKeyDer<'static>, TlsError> {
    use rustls::pki_types::{PrivateKeyDer, pem::PemObject};

    let pem = read(path)?;

    PrivateKeyDer::from_pem_slice(&pem).map_err(|source| TlsError::Pem {
        path: path.clone(),
        source,
    })
}

/// Builds the rustls client configuration of `tls`: crypto provider,
/// pinned or platform trust, client certificate and ALPN.
#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
pub(crate) fn rustls_config(tls: &Tls) -> Result<rustls::ClientConfig, TlsError> {
    use std::sync::Arc;

    use log::trace;
    use rustls::{
        ClientConfig,
        pki_types::{CertificateDer, pem::PemObject},
    };
    use rustls_platform_verifier::{BuilderVerifierExt, Verifier};

    use crate::tls::pinned::PinnedServerCertVerifier;

    let crypto_provider = rustls_crypto(tls.rustls.crypto.as_ref())?;

    let builder = if let Some(server) = &tls.server {
        trace!("using TLS server cert at {}", server.cert.display());

        let pem = read(&server.cert)?;
        let Some(cert) = CertificateDer::pem_slice_iter(&pem).next() else {
            return Err(TlsError::CertEmpty(server.cert.clone()));
        };
        let cert = cert.map_err(|source| TlsError::Pem {
            path: server.cert.clone(),
            source,
        })?;

        let roots = vec![cert.clone()];
        let fallback = Verifier::new_with_extra_roots(roots, crypto_provider.clone())?;
        let verifier = PinnedServerCertVerifier::new(cert, Arc::new(fallback), crypto_provider);

        ClientConfig::builder()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
    } else {
        trace!("using platform TLS certs");
        ClientConfig::builder().with_platform_verifier()?
    };

    let mut config = if let Some(client) = &tls.client {
        trace!(
            "using TLS client cert at {} with key at {}",
            client.cert.display(),
            client.key.display()
        );

        let chain = rustls_chain(&client.cert)?;
        let key = rustls_key(&client.key)?;
        builder.with_client_auth_cert(chain, key)?
    } else {
        builder.with_no_client_auth()
    };

    config.alpn_protocols = tls
        .rustls
        .alpn
        .iter()
        .map(|p| p.as_bytes().to_vec())
        .collect();

    Ok(config)
}

/// Builds the rustls server configuration of `accept`, accepting `alpn`.
#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
pub(crate) fn rustls_server_config(
    accept: &TlsAccept,
    alpn: &[String],
) -> Result<rustls::ServerConfig, TlsError> {
    use log::trace;
    use rustls::ServerConfig;

    trace!(
        "using TLS server cert at {} with key at {}",
        accept.cert.display(),
        accept.key.display()
    );

    let crypto_provider = rustls_crypto(accept.crypto.as_ref())?;
    let chain = rustls_chain(&accept.cert)?;
    let key = rustls_key(&accept.key)?;

    let mut config = ServerConfig::builder_with_provider(crypto_provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(chain, key)?;

    config.alpn_protocols = alpn.iter().map(|p| p.as_bytes().to_vec()).collect();

    Ok(config)
}

/// Starts the Native TLS connector of `tls`: pinned or platform trust and
/// client certificate.
#[cfg(feature = "native-tls")]
pub(crate) fn native_tls_builder(tls: &Tls) -> Result<native_tls::TlsConnectorBuilder, TlsError> {
    use log::trace;
    use native_tls::{Certificate, Identity, TlsConnector};

    let mut builder = TlsConnector::builder();

    if let Some(server) = &tls.server {
        trace!("using TLS server cert at {}", server.cert.display());
        let cert = Certificate::from_pem(&read(&server.cert)?)?;
        builder.add_root_certificate(cert);
    } else {
        trace!("using platform TLS certs");
    }

    if let Some(client) = &tls.client {
        trace!(
            "using TLS client cert at {} with key at {}",
            client.cert.display(),
            client.key.display()
        );
        let cert = read(&client.cert)?;
        let key = read(&client.key)?;
        builder.identity(Identity::from_pkcs8(&cert, &key)?);
    }

    Ok(builder)
}

/// Builds the Native TLS acceptor of `accept`, accepting `alpn`.
#[cfg(feature = "native-tls")]
pub(crate) fn native_tls_acceptor(
    accept: &TlsAccept,
    alpn: &[String],
) -> Result<native_tls::TlsAcceptor, TlsError> {
    use log::trace;
    use native_tls::{Identity, TlsAcceptor};

    trace!(
        "using TLS server cert at {} with key at {}",
        accept.cert.display(),
        accept.key.display()
    );

    let cert = read(&accept.cert)?;
    let key = read(&accept.key)?;
    let identity = Identity::from_pkcs8(&cert, &key)?;

    Ok(TlsAcceptor::builder(identity).accept_alpn(alpn).build()?)
}
