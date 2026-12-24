//! The key and certificate Macus may trust with workloads. Created once, when
//! the owner first asks to connect, and shared by every state directory. A
//! stored identity that is unsafe is refused and left as it is.
use crate::discovery::{Error, component, private_dir, private_file, read_limited, state_dir};
use base64::{Engine, engine::general_purpose::STANDARD};
use rcgen::{
    CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, KeyPair,
    KeyUsagePurpose, PKCS_ECDSA_P256_SHA256,
};
use rustix::{
    fs::{AtFlags, Mode, OFlags, RenameFlags, mkdirat, openat, renameat_with, unlinkat},
    io::Errno,
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Write,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use time::OffsetDateTime;
use tokio_rustls::rustls::{
    crypto::aws_lc_rs,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, pem::PemObject},
    sign::CertifiedKey,
};
use x509_parser::prelude::{FromDer, X509Certificate};

const NAME: &str = "Macus.app";
/// Below the owner's home. The last one holds the identity.
const PARENTS: [&str; 3] = ["Library", "Application Support", "Macus"];
const DIRECTORY: &str = "app-identity";
const KEY: &str = "client.key";
const CERTIFICATE: &str = "client.crt";
const MAX_FILE: usize = 16 * 1024;
const YEARS: i64 = 10;
const DAY: i64 = 24 * 60 * 60;
/// Token files are removed at once. One this old was left by a crash, and its
/// token expired after five minutes.
const LEFTOVER: Duration = Duration::from_secs(10 * 60);

/// Why there is no identity to present.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// None was created yet.
    Missing,
    /// One is stored but must not be used.
    Unsafe,
}

pub struct Identity {
    pub certificate: CertificateDer<'static>,
    pub key: PrivateKeyDer<'static>,
}

impl Identity {
    /// SHA-256 of the certificate, which names it to Macus.
    pub fn fingerprint(&self) -> String {
        hex::encode(Sha256::digest(&self.certificate))
    }
}

/// Where the identity is kept for one account.
#[derive(Clone)]
pub struct Store {
    home: PathBuf,
}

impl Store {
    pub fn new(home: PathBuf) -> Self {
        Self { home }
    }

    /// Read what is stored. Creates and changes nothing.
    pub fn load(&self) -> Result<Identity, Refusal> {
        read(&self.directory()?)
    }

    /// The stored identity, or a new one if there is none.
    pub fn load_or_create(&self) -> Result<Identity, Refusal> {
        match self.load() {
            Err(Refusal::Missing) => {}
            stored => return stored,
        }
        let parent = self.parent(true)?;
        create(&parent).map_err(|_| Refusal::Unsafe)?;
        // Another copy of the app may have been first. Use what is there.
        self.load()
    }

    /// A new file name for a token, beside the identity. The helper creates
    /// the file. Its name is unknown until then.
    pub fn token_file(&self) -> Result<TokenFile, Refusal> {
        let directory = self.directory()?;
        remove_leftovers(&self.path());
        let name = format!("{TOKEN_PREFIX}{}{TOKEN_SUFFIX}", random()?);
        Ok(TokenFile {
            path: self.path().join(&name),
            directory,
            name,
        })
    }

    fn path(&self) -> PathBuf {
        let home = crate::discovery::system_alias(&self.home);
        PARENTS
            .iter()
            .fold(home, |path, name| path.join(name))
            .join(DIRECTORY)
    }

    fn directory(&self) -> Result<File, Refusal> {
        private_dir(&self.parent(false)?, DIRECTORY).map_err(refusal)
    }

    /// Open every folder down to the identity's parent from checked
    /// descriptors, so that no link can redirect it.
    fn parent(&self, create: bool) -> Result<File, Refusal> {
        let mut folder = state_dir(&self.home).map_err(|_| Refusal::Unsafe)?;
        for name in PARENTS {
            folder = match component(&folder, name, true) {
                Err(Error::Missing) if create => {
                    match mkdirat(&folder, name, Mode::RWXU) {
                        Ok(()) | Err(Errno::EXIST) => {}
                        Err(_) => return Err(Refusal::Unsafe),
                    }
                    component(&folder, name, true)
                }
                opened => opened,
            }
            .map_err(refusal)?;
            let meta = folder.metadata().map_err(|_| Refusal::Unsafe)?;
            if meta.uid() != rustix::process::getuid().as_raw() || meta.mode() & 0o022 != 0 {
                return Err(Refusal::Unsafe);
            }
        }
        Ok(folder)
    }
}

fn refusal(error: Error) -> Refusal {
    match error {
        Error::Missing => Refusal::Missing,
        _ => Refusal::Unsafe,
    }
}

/// Half an identity is refused, not completed.
fn read(directory: &File) -> Result<Identity, Refusal> {
    let load = |name| {
        let file = private_file(directory, name).map_err(|_| Refusal::Unsafe)?;
        read_limited(&file, MAX_FILE).map_err(|_| Refusal::Unsafe)
    };
    parse(&load(CERTIFICATE)?, &load(KEY)?).ok_or(Refusal::Unsafe)
}

fn parse(certificate: &[u8], key: &[u8]) -> Option<Identity> {
    let certificate = CertificateDer::from_pem_slice(certificate).ok()?;
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from_pem_slice(key).ok()?);
    if !ours(&certificate) {
        return None;
    }
    // Also compares the key with the certificate's.
    CertifiedKey::from_der(
        vec![certificate.clone()],
        key.clone_key(),
        &aws_lc_rs::default_provider(),
    )
    .ok()?;
    Some(Identity { certificate, key })
}

/// Named for this app and not expired.
fn ours(certificate: &[u8]) -> bool {
    let Ok((rest, parsed)) = X509Certificate::from_der(certificate) else {
        return false;
    };
    let names = parsed.subject().iter_common_name();
    let names = names.map(|name| name.as_str().ok()).collect::<Vec<_>>();
    rest.is_empty() && names == [Some(NAME)] && parsed.validity().is_valid()
}

/// Fill a private folder beside the final one, then move it into place without
/// replacing anything. A crash leaves the final name untouched.
fn create(parent: &File) -> Result<(), Errno> {
    let (certificate, key) = generate().ok_or(Errno::IO)?;
    let temporary = format!(".{DIRECTORY}-{}", random().map_err(|_| Errno::IO)?);
    mkdirat(parent, &temporary, Mode::RWXU)?;
    let result = (|| {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let folder = File::from(openat(parent, &temporary, flags, Mode::empty())?);
        write(&folder, KEY, &pem("PRIVATE KEY", &key))?;
        write(&folder, CERTIFICATE, &pem("CERTIFICATE", &certificate))?;
        rustix::fs::fsync(&folder)?;
        match renameat_with(
            parent,
            &temporary,
            parent,
            DIRECTORY,
            RenameFlags::NOREPLACE,
        ) {
            Ok(()) => rustix::fs::fsync(parent).map(|()| true),
            Err(Errno::EXIST) => Ok(false),
            Err(error) => Err(error),
        }
    })();
    if !matches!(result, Ok(true)) {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        if let Ok(folder) = openat(parent, &temporary, flags, Mode::empty()) {
            for name in [KEY, CERTIFICATE] {
                let _ = unlinkat(&folder, name, AtFlags::empty());
            }
            let _ = unlinkat(parent, &temporary, AtFlags::REMOVEDIR);
        }
    }
    result.map(|_| ())
}

fn write(folder: &File, name: &str, text: &str) -> Result<(), Errno> {
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut file = File::from(openat(folder, name, flags, Mode::RUSR | Mode::WUSR)?);
    // The umask may have removed more than it should.
    file.set_permissions(std::fs::Permissions::from_mode(0o600))
        .and_then(|()| file.write_all(text.as_bytes()))
        .and_then(|()| file.sync_all())
        .map_err(|_| Errno::IO)
}

fn generate() -> Option<(Vec<u8>, Vec<u8>)> {
    let now = OffsetDateTime::now_utc();
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).ok()?;
    let mut params = CertificateParams::default();
    params.distinguished_name = DistinguishedName::new();
    params.distinguished_name.push(DnType::CommonName, NAME);
    // Tolerate a clock that is set back a little later.
    params.not_before = now - time::Duration::seconds(DAY);
    params.not_after = now + time::Duration::seconds(YEARS * 365 * DAY);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
    let certificate = params.self_signed(&key).ok()?;
    Some((certificate.der().to_vec(), key.serialize_der()))
}

fn pem(label: &str, der: &[u8]) -> String {
    let body = STANDARD.encode(der);
    let lines = body
        .as_bytes()
        .chunks(64)
        .map(|line| std::str::from_utf8(line).expect("base64"))
        .collect::<Vec<_>>()
        .join("\n");
    format!("-----BEGIN {label}-----\n{lines}\n-----END {label}-----\n")
}

fn random() -> Result<String, Refusal> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(|_| Refusal::Unsafe)?;
    Ok(hex::encode(bytes))
}

const TOKEN_PREFIX: &str = "enrollment-";
const TOKEN_SUFFIX: &str = ".token";
const MAX_TOKEN: usize = 8_192;

/// A token for the helper to write. The file is gone once it was read, and
/// when this is dropped.
pub struct TokenFile {
    pub path: PathBuf,
    directory: File,
    name: String,
}

impl TokenFile {
    /// Take the token out of the file. It is base64, so it needs no escaping.
    pub fn take(self) -> Option<String> {
        let file = private_file(&self.directory, &self.name).ok()?;
        let bytes = read_limited(&file, MAX_TOKEN + 1).ok()?;
        let token = std::str::from_utf8(&bytes).ok()?.trim_end_matches('\n');
        (token.len() <= MAX_TOKEN && STANDARD.decode(token).is_ok_and(|bytes| !bytes.is_empty()))
            .then(|| token.to_owned())
    }
}

impl Drop for TokenFile {
    fn drop(&mut self) {
        let _ = unlinkat(&self.directory, &self.name, AtFlags::empty());
    }
}

fn remove_leftovers(directory: &Path) {
    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let ours = name
            .to_str()
            .is_some_and(|name| name.starts_with(TOKEN_PREFIX) && name.ends_with(TOKEN_SUFFIX));
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|then| {
                SystemTime::now()
                    .duration_since(then)
                    .is_ok_and(|age| age > LEFTOVER)
            });
        if ours && old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
#[path = "identity_tests.rs"]
pub(crate) mod tests;
