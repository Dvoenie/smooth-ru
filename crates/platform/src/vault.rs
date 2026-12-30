use crate::util::data_dir;
use smooth_core::mail::Secret;
use smooth_core::APP;
use std::io::{self, ErrorKind};
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Credentials::*;
use windows::Win32::Security::Cryptography::*;

const MARK: &[u8] = b"Smooth sealed 1\n";

fn target(kind: &str, name: &str) -> HSTRING {
    HSTRING::from(format!("{APP}/{kind}/{name}"))
}

pub fn keep(kind: &str, name: &str, secret: &Secret) -> Result<()> {
    let (target, user) = (target(kind, name), HSTRING::from(name));
    let bytes = secret.reveal().as_bytes();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_ptr() as _),
        CredentialBlobSize: bytes.len() as u32,
        CredentialBlob: bytes.as_ptr() as _,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(user.as_ptr() as _),
        ..Default::default()
    };
    unsafe { CredWriteW(&c, 0) }
}

pub fn recall(kind: &str, name: &str) -> Option<Secret> {
    unsafe {
        let mut c = std::ptr::null_mut();
        CredReadW(&target(kind, name), CRED_TYPE_GENERIC, None, &mut c).ok()?;
        let (at, n) = ((*c).CredentialBlob, (*c).CredentialBlobSize as usize);
        let secret = if at.is_null() { None } else { Secret::read(std::slice::from_raw_parts(at, n)) };
        CredFree(c as _);
        secret
    }
}

pub fn forget_all(kind: &str) {
    unsafe {
        let (mut n, mut all) = (0, std::ptr::null_mut());
        if CredEnumerateW(&target(kind, "*"), None, &mut n, &mut all).is_err() {
            return;
        }
        for c in std::slice::from_raw_parts(all, n as usize) {
            let _ = CredDeleteW(PCWSTR((**c).TargetName.0), (**c).Type, None);
        }
        CredFree(all as _);
    }
}

pub fn forget(kind: &str, name: &str) {
    unsafe {
        let _ = CredDeleteW(&target(kind, name), CRED_TYPE_GENERIC, None);
    }
}

pub fn seal(plain: Vec<u8>) -> Vec<u8> {
    let sealed = std::env::var_os("SMOOTH_HOME").is_none().then(|| crypt(&plain, true)).flatten();
    sealed.map_or(plain, |s| [MARK, &s].concat())
}
pub fn unseal(b: Vec<u8>) -> io::Result<Vec<u8>> {
    match b.strip_prefix(MARK) {
        Some(s) => crypt(s, false).ok_or(ErrorKind::InvalidData.into()),
        None => Ok(b),
    }
}
fn crypt(b: &[u8], seal: bool) -> Option<Vec<u8>> {
    unsafe {
        let from = CRYPT_INTEGER_BLOB { cbData: b.len().try_into().ok()?, pbData: b.as_ptr() as _ };
        let mut to = CRYPT_INTEGER_BLOB::default();
        if seal { CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) } else { CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) }
            .ok()?;
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}

pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    unseal(std::fs::read(path)?)
}
pub fn ours(path: &str) -> bool {
    Path::new(path).starts_with(data_dir().join("stash"))
}
pub fn lend(path: &str) {
    if ours(path) {
        open_up(Path::new(path));
    }
}
fn open_up(path: &Path) {
    if let Some(plain) = std::fs::read(path).ok().filter(|b| b.starts_with(MARK)).and_then(|b| unseal(b).ok()) {
        let _ = smooth_core::store::write_atomic(path, &plain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_is_sealed_is_opened() {
        let sealed = seal(b"a secret".to_vec());
        assert!(sealed.starts_with(MARK) && !sealed.windows(6).any(|w| w == b"secret"));
        assert_eq!(unseal(sealed.clone()).unwrap(), b"a secret");
        assert_eq!(unseal(b"[]".to_vec()).unwrap(), b"[]");
        assert!(unseal(sealed[..sealed.len() - 4].to_vec()).is_err());
        let file = std::env::temp_dir().join(format!("smooth-vault-{}", std::process::id()));
        std::fs::write(&file, &sealed).unwrap();
        assert_eq!(read(&file).unwrap(), b"a secret");
        open_up(&file);
        assert_eq!(std::fs::read(&file).unwrap(), b"a secret");
        let _ = std::fs::remove_file(file);
    }
}
