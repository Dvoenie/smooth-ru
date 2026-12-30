use crate::lan::{hex, other, random, unhex};
pub use crate::tls::Cert;
use smooth_core::phone::good_id;
use std::io;
use windows::core::*;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::System::SystemInformation::GetSystemTime;

const YEARS_BACK: u16 = 1;
const YEARS_AHEAD: u16 = 10;
const LAST_SAFE_DAY: u16 = 28;

pub struct Kind {
    name: &'static str,
    subject: &'static str,
    curve: PCWSTR,
    sign: PCSTR,
}
pub const OURS: Kind = Kind { name: "phone", subject: "O=KDE, OU=KDE Connect, CN=", curve: BCRYPT_ECDSA_P256_ALGORITHM, sign: szOID_ECDSA_SHA256 };
pub const SHARE: Kind = Kind { name: "share", subject: "CN=", ..OURS };
#[cfg(test)]
pub const PHONES: Kind = Kind { curve: BCRYPT_ECDSA_P384_ALGORITHM, sign: szOID_ECDSA_SHA512, ..OURS };

struct Handle(NCRYPT_HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = NCryptFreeObject(self.0);
        }
    }
}
fn store() -> Result<(NCRYPT_PROV_HANDLE, Handle)> {
    let mut p = NCRYPT_PROV_HANDLE::default();
    unsafe { NCryptOpenStorageProvider(&mut p, MS_KEY_STORAGE_PROVIDER, 0)? };
    Ok((p, Handle(NCRYPT_HANDLE(p.0))))
}
fn container(id: &str, kind: &Kind) -> HSTRING {
    HSTRING::from(format!("{}-{}-{id}", smooth_core::APP, kind.name))
}
pub fn own(id: &mut String, cert: &mut String, kind: &Kind) -> io::Result<(Cert, bool)> {
    if good_id(id) {
        if let Ok(c) = open(id, &unhex(cert), kind) {
            return Ok((c, false));
        }
        remove(id, kind);
    }
    *id = random()?;
    let new = make(id, kind).map_err(other)?;
    *cert = hex(&new.der());
    Ok((new, true))
}

fn with_provider<T>(name: &HSTRING, f: impl FnOnce(&CRYPT_KEY_PROV_INFO) -> T) -> T {
    f(&CRYPT_KEY_PROV_INFO { pwszContainerName: PWSTR(name.as_ptr() as _), pwszProvName: PWSTR(MS_KEY_STORAGE_PROVIDER.0 as _), ..Default::default() })
}

pub fn make(id: &str, kind: &Kind) -> Result<Cert> {
    let name = container(id, kind);
    let (provider, _open) = store()?;
    unsafe {
        let mut key = NCRYPT_KEY_HANDLE::default();
        NCryptCreatePersistedKey(provider, &mut key, kind.curve, &name, CERT_KEY_SPEC(0), NCRYPT_OVERWRITE_KEY_FLAG)?;
        let _key = Handle(NCRYPT_HANDLE(key.0));
        NCryptFinalizeKey(key, NCRYPT_SILENT_FLAG)?;

        let subject = HSTRING::from(format!("{}{id}", kind.subject));
        let mut n = 0;
        CertStrToNameW(X509_ASN_ENCODING, &subject, CERT_X500_NAME_STR, None, None, &mut n, None)?;
        let mut coded = vec![0u8; n as usize];
        CertStrToNameW(X509_ASN_ENCODING, &subject, CERT_X500_NAME_STR, None, Some(coded.as_mut_ptr()), &mut n, None)?;
        let subject = CRYPT_INTEGER_BLOB { cbData: n, pbData: coded.as_mut_ptr() };

        let now = GetSystemTime();
        let year = |y| SYSTEMTIME { wYear: y, wDay: now.wDay.min(LAST_SAFE_DAY), ..now };
        let sign = CRYPT_ALGORITHM_IDENTIFIER { pszObjId: PSTR(kind.sign.0 as _), ..Default::default() };
        with_provider(&name, |p| {
            Cert::own(CertCreateSelfSignCertificate(
                Some(HCRYPTPROV_OR_NCRYPT_KEY_HANDLE(key.0)),
                &subject,
                Default::default(),
                Some(p),
                Some(&sign),
                Some(&year(now.wYear - YEARS_BACK)),
                Some(&year(now.wYear + YEARS_AHEAD)),
                None,
            ))
        })
    }
}

fn open(id: &str, der: &[u8], kind: &Kind) -> Result<Cert> {
    let name = container(id, kind);
    let (provider, _open) = store()?;
    let cert = Cert::read(der)?;
    unsafe {
        let mut key = NCRYPT_KEY_HANDLE::default();
        NCryptOpenKey(provider, &mut key, &name, CERT_KEY_SPEC(0), NCRYPT_SILENT_FLAG)?;
        drop(Handle(NCRYPT_HANDLE(key.0)));
        with_provider(&name, |p| CertSetCertificateContextProperty(cert.0, CERT_KEY_PROV_INFO_PROP_ID, 0, Some(p as *const _ as _)))?;
    }
    Ok(cert)
}

pub fn remove(id: &str, kind: &Kind) {
    let Ok((provider, _open)) = store() else { return };
    unsafe {
        let mut key = NCRYPT_KEY_HANDLE::default();
        if NCryptOpenKey(provider, &mut key, &container(id, kind), CERT_KEY_SPEC(0), NCRYPT_SILENT_FLAG).is_ok() && NCryptDeleteKey(key, 0).is_err() {
            drop(Handle(NCRYPT_HANDLE(key.0)));
        }
    }
}
