use std::ffi::c_void;
use std::io::{self, Read, Write};
use std::marker::PhantomData;
use std::net::{Shutdown, TcpStream};
use std::os::windows::io::AsRawSocket;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Networking::WinSock::*;
use windows::Win32::Security::Authentication::Identity::*;
use windows::Win32::Security::Credentials::SecHandle;
use windows::Win32::Security::Cryptography::*;

const HANDSHAKE_MOST: usize = 128 * 1024;
const RECORD_MOST: usize = 64 * 1024;
const CHUNK: usize = 16 * 1024;
pub const PATIENCE: Duration = Duration::from_secs(10);

pub struct Cert(pub *const CERT_CONTEXT);
unsafe impl Send for Cert {}
unsafe impl Sync for Cert {}
impl Drop for Cert {
    fn drop(&mut self) {
        unsafe {
            let _ = CertFreeCertificateContext(Some(self.0));
        }
    }
}
impl Cert {
    pub fn own(p: *const CERT_CONTEXT) -> windows::core::Result<Cert> {
        if p.is_null() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Cert(p))
        }
    }
    pub fn read(der: &[u8]) -> windows::core::Result<Cert> {
        Cert::own(unsafe { CertCreateCertificateContext(X509_ASN_ENCODING, der) })
    }
    pub fn der(&self) -> Vec<u8> {
        unsafe { std::slice::from_raw_parts((*self.0).pbCertEncoded, (*self.0).cbCertEncoded as usize).to_vec() }
    }
    pub fn public(&self) -> windows::core::Result<Vec<u8>> {
        unsafe {
            let info = &(*(*self.0).pCertInfo).SubjectPublicKeyInfo as *const _ as _;
            let mut n = 0;
            CryptEncodeObjectEx(X509_ASN_ENCODING, X509_PUBLIC_KEY_INFO, info, Default::default(), None, None, &mut n)?;
            let mut out = vec![0u8; n as usize];
            CryptEncodeObjectEx(X509_ASN_ENCODING, X509_PUBLIC_KEY_INFO, info, Default::default(), None, Some(out.as_mut_ptr() as _), &mut n)?;
            out.truncate(n as usize);
            Ok(out)
        }
    }
}

pub struct AnyCert;
pub struct KnownHost;

pub struct Roots(Option<Engine>);
struct Engine(HCERTCHAINENGINE);
unsafe impl Send for Engine {}
unsafe impl Sync for Engine {}
impl Drop for Engine {
    fn drop(&mut self) {
        unsafe { CertFreeCertificateChainEngine(Some(self.0)) };
    }
}
impl Roots {
    pub fn windows() -> Roots {
        Roots(None)
    }
    #[cfg(test)]
    pub fn only(cert: &Cert) -> windows::core::Result<Roots> {
        unsafe {
            let store = CertOpenStore(CERT_STORE_PROV_MEMORY, Default::default(), None, Default::default(), None)?;
            CertAddCertificateContextToStore(Some(store), cert.0, CERT_STORE_ADD_ALWAYS, None)?;
            let how =
                CERT_CHAIN_ENGINE_CONFIG { cbSize: size_of::<CERT_CHAIN_ENGINE_CONFIG>() as u32, hExclusiveRoot: store, dwExclusiveFlags: CERT_CHAIN_EXCLUSIVE_ENABLE_CA_FLAG, ..Default::default() };
            let mut engine = HCERTCHAINENGINE::default();
            let made = CertCreateCertificateChainEngine(&how, &mut engine);
            CertCloseStore(Some(store), 0)?;
            made.map(|_| Roots(Some(Engine(engine))))
        }
    }
    fn vouch(&self, cert: &Cert, host: &str) -> io::Result<()> {
        struct Chain(*mut CERT_CHAIN_CONTEXT);
        impl Drop for Chain {
            fn drop(&mut self) {
                unsafe { CertFreeCertificateChain(self.0) };
            }
        }
        let refused = || io::Error::from(io::ErrorKind::PermissionDenied);
        let mut usage = [PSTR(szOID_PKIX_KP_SERVER_AUTH.0 as _)];
        let want = CERT_CHAIN_PARA {
            cbSize: size_of::<CERT_CHAIN_PARA>() as u32,
            RequestedUsage: CERT_USAGE_MATCH { dwType: USAGE_MATCH_TYPE_AND, Usage: CTL_USAGE { cUsageIdentifier: usage.len() as u32, rgpszUsageIdentifier: usage.as_mut_ptr() } },
            ..Default::default()
        };
        let name = HSTRING::from(host);
        unsafe {
            let mut chain = Chain(std::ptr::null_mut());
            CertGetCertificateChain(self.0.as_ref().map(|e| e.0), cert.0, None, Some((*cert.0).hCertStore), &want, 0, None, &mut chain.0).map_err(|_| refused())?;
            let mut extra = HTTPSPolicyCallbackData {
                Anonymous: HTTPSPolicyCallbackData_0 { cbSize: size_of::<HTTPSPolicyCallbackData>() as u32 },
                dwAuthType: AUTHTYPE_SERVER,
                fdwChecks: 0,
                pwszServerName: PWSTR(name.as_ptr() as _),
            };
            let ask = CERT_CHAIN_POLICY_PARA { cbSize: size_of::<CERT_CHAIN_POLICY_PARA>() as u32, pvExtraPolicyPara: &mut extra as *mut _ as _, ..Default::default() };
            let mut answer = CERT_CHAIN_POLICY_STATUS { cbSize: size_of::<CERT_CHAIN_POLICY_STATUS>() as u32, ..Default::default() };
            let asked = CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_SSL, chain.0, &ask, &mut answer).as_bool();
            if asked && answer.dwError == 0 {
                Ok(())
            } else {
                Err(refused())
            }
        }
    }
}

pub fn keep_alive(s: &TcpStream, idle: i32) {
    for (level, name, value) in [(SOL_SOCKET, SO_KEEPALIVE, 1), (IPPROTO_TCP.0, TCP_KEEPIDLE, idle), (IPPROTO_TCP.0, TCP_KEEPINTVL, 10), (IPPROTO_TCP.0, TCP_KEEPCNT, 3)] {
        unsafe { setsockopt(SOCKET(s.as_raw_socket() as usize), level, name, Some(&value.to_le_bytes())) };
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Role {
    Client,
    Server,
}

struct Context {
    role: Role,
    cred: SecHandle,
    ctx: Option<SecHandle>,
    host: Option<HSTRING>,
    sizes: SecPkgContext_StreamSizes,
}
unsafe impl Send for Context {}
unsafe impl Sync for Context {}
impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            if let Some(c) = &self.ctx {
                let _ = DeleteSecurityContext(c);
            }
            let _ = FreeCredentialsHandle(&self.cred);
        }
    }
}

fn bad(what: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("TLS: {what}"))
}
fn buffer(kind: u32, b: &mut [u8]) -> SecBuffer {
    SecBuffer { cbBuffer: b.len() as u32, BufferType: kind, pvBuffer: b.as_mut_ptr() as *mut c_void }
}
fn empty(kind: u32) -> SecBuffer {
    SecBuffer { cbBuffer: 0, BufferType: kind, pvBuffer: std::ptr::null_mut() }
}
fn all(b: &mut [SecBuffer]) -> SecBufferDesc {
    SecBufferDesc { ulVersion: SECBUFFER_VERSION, cBuffers: b.len() as u32, pBuffers: b.as_mut_ptr() }
}

impl Context {
    fn new(role: Role, cert: Option<&Cert>, host: Option<&str>) -> io::Result<Context> {
        let mut certs: Vec<_> = cert.iter().map(|c| c.0 as *mut CERT_CONTEXT).collect();
        let (usage, protocol, flags) = match role {
            Role::Client => (SECPKG_CRED_OUTBOUND, SP_PROT_TLS1_2_CLIENT, SCH_CRED_MANUAL_CRED_VALIDATION | SCH_CRED_NO_DEFAULT_CREDS | SCH_CRED_NO_SERVERNAME_CHECK),
            Role::Server => (SECPKG_CRED_INBOUND, SP_PROT_TLS1_2_SERVER, SCH_CRED_NO_SYSTEM_MAPPER | SCHANNEL_CRED_FLAGS(SCH_CRED_DISABLE_RECONNECTS)),
        };
        let how = SCHANNEL_CRED {
            dwVersion: SCHANNEL_CRED_VERSION,
            cCreds: certs.len() as u32,
            paCred: if certs.is_empty() { std::ptr::null_mut() } else { certs.as_mut_ptr() },
            grbitEnabledProtocols: protocol,
            dwFlags: flags | SCH_USE_STRONG_CRYPTO,
            ..Default::default()
        };
        let mut cred = SecHandle::default();
        unsafe { AcquireCredentialsHandleW(None, UNISP_NAME_W, usage, None, Some(&how as *const _ as _), None, None, &mut cred, None) }.map_err(bad)?;
        Ok(Context { role, cred, ctx: None, host: host.map(HSTRING::from), sizes: Default::default() })
    }
    fn step(&self, input: Option<&SecBufferDesc>) -> (windows::core::HRESULT, Vec<u8>, Option<SecHandle>) {
        let mut out = [empty(SECBUFFER_TOKEN)];
        let mut desc = all(&mut out);
        let (mut next, mut flags) = (SecHandle::default(), 0);
        let old = self.ctx.as_ref().map(|c| c as *const SecHandle);
        let new = if old.is_none() { Some(&mut next as *mut SecHandle) } else { None };
        let input = input.map(|i| i as *const _);
        let result = unsafe {
            match self.role {
                Role::Client => {
                    let want = ISC_REQ_SEQUENCE_DETECT
                        | ISC_REQ_REPLAY_DETECT
                        | ISC_REQ_CONFIDENTIALITY
                        | ISC_REQ_STREAM
                        | ISC_REQ_ALLOCATE_MEMORY
                        | ISC_REQ_MANUAL_CRED_VALIDATION
                        | if self.host.is_none() { ISC_REQ_USE_SUPPLIED_CREDS } else { Default::default() };
                    InitializeSecurityContextW(Some(&self.cred), old, self.host.as_ref().map(|h| h.as_ptr()), want, 0, 0, input, 0, new, Some(&mut desc), &mut flags, None)
                }
                Role::Server => {
                    let want = ASC_REQ_SEQUENCE_DETECT | ASC_REQ_REPLAY_DETECT | ASC_REQ_CONFIDENTIALITY | ASC_REQ_STREAM | ASC_REQ_ALLOCATE_MEMORY | ASC_REQ_MUTUAL_AUTH;
                    AcceptSecurityContext(Some(&self.cred), old, input, want, 0, new, Some(&mut desc), &mut flags, None)
                }
            }
        };
        let next = (next.dwLower != 0 || next.dwUpper != 0).then_some(next);
        let mut token = vec![];
        if !out[0].pvBuffer.is_null() {
            unsafe {
                token = std::slice::from_raw_parts(out[0].pvBuffer as *const u8, out[0].cbBuffer as usize).to_vec();
                let _ = FreeContextBuffer(out[0].pvBuffer);
            }
        }
        (result, token, next)
    }
    fn handshake(&mut self, sock: &mut TcpStream) -> io::Result<Vec<u8>> {
        let until = Instant::now() + PATIENCE * 2;
        let mut input: Vec<u8> = vec![];
        let mut read = self.role == Role::Server;
        let mut without = false;
        loop {
            if read {
                let mut b = [0u8; CHUNK];
                let n = sock.read(&mut b)?;
                if n == 0 || input.len() + n > HANDSHAKE_MOST || Instant::now() > until {
                    return Err(bad("no handshake"));
                }
                input.extend_from_slice(&b[..n]);
            }
            let ((result, token, next), extra) = if input.is_empty() {
                (self.step(None), 0)
            } else {
                let mut b = [buffer(SECBUFFER_TOKEN, &mut input), empty(SECBUFFER_EMPTY)];
                let desc = all(&mut b);
                (self.step(Some(&desc)), if b[1].BufferType == SECBUFFER_EXTRA { b[1].cbBuffer as usize } else { 0 })
            };
            self.ctx = self.ctx.take().or(next);
            if !token.is_empty() {
                sock.write_all(&token)?;
            }
            match result {
                SEC_E_INCOMPLETE_MESSAGE => read = true,
                SEC_I_INCOMPLETE_CREDENTIALS if !std::mem::replace(&mut without, true) => read = false,
                SEC_E_OK | SEC_I_CONTINUE_NEEDED => {
                    input.drain(..input.len().saturating_sub(extra));
                    if result == SEC_E_OK {
                        return Ok(input);
                    }
                    read = input.is_empty();
                }
                e => return Err(bad(e)),
            }
        }
    }
    fn handle(&self) -> io::Result<&SecHandle> {
        self.ctx.as_ref().ok_or_else(|| bad("no context"))
    }
    fn peer(&self) -> io::Result<Cert> {
        let mut p: *const CERT_CONTEXT = std::ptr::null();
        unsafe { QueryContextAttributesW(self.handle()?, SECPKG_ATTR_REMOTE_CERT_CONTEXT, &mut p as *mut _ as _) }.map_err(bad)?;
        if p.is_null() {
            return Err(bad("no certificate"));
        }
        Ok(Cert(p))
    }
}

pub struct Reader<T> {
    ctx: Arc<Context>,
    sock: TcpStream,
    raw: Vec<u8>,
    plain: Vec<u8>,
    at: usize,
    until: Option<Instant>,
    kind: PhantomData<T>,
}
pub struct Writer<T> {
    ctx: Arc<Context>,
    sock: TcpStream,
    kind: PhantomData<T>,
}

pub fn open_unchecked(sock: TcpStream, role: Role, cert: &Cert) -> io::Result<(Reader<AnyCert>, Writer<AnyCert>, Vec<u8>)> {
    let (ctx, sock, raw) = shake(sock, Context::new(role, Some(cert), None)?)?;
    let peer = ctx.peer()?.der();
    let (from, to) = pipe(ctx, sock, raw)?;
    Ok((from, to, peer))
}
pub fn open_checked(sock: TcpStream, host: &str, roots: &Roots) -> io::Result<(Reader<KnownHost>, Writer<KnownHost>)> {
    let (ctx, sock, raw) = shake(sock, Context::new(Role::Client, None, Some(host))?)?;
    roots.vouch(&ctx.peer()?, host)?;
    pipe(ctx, sock, raw)
}
pub type Ends = (Reader<AnyCert>, Writer<AnyCert>);
pub fn serve(sock: TcpStream, cert: &Cert) -> io::Result<(Ends, Option<Vec<u8>>)> {
    let (ctx, sock, raw) = shake(sock, Context::new(Role::Server, Some(cert), None)?)?;
    let peer = ctx.peer().ok().map(|c| c.der());
    Ok((pipe(ctx, sock, raw)?, peer))
}
pub fn readable(s: &impl AsRawSocket, within: Duration) -> bool {
    let mut p = WSAPOLLFD { fd: SOCKET(s.as_raw_socket() as usize), events: POLLRDNORM, revents: Default::default() };
    unsafe { WSAPoll(&mut p, 1, within.as_millis() as i32) == 1 }
}

fn shake(mut sock: TcpStream, mut ctx: Context) -> io::Result<(Context, TcpStream, Vec<u8>)> {
    sock.set_read_timeout(Some(PATIENCE))?;
    sock.set_write_timeout(Some(PATIENCE))?;
    let raw = ctx.handshake(&mut sock)?;
    Ok((ctx, sock, raw))
}
fn pipe<T>(mut ctx: Context, sock: TcpStream, raw: Vec<u8>) -> io::Result<(Reader<T>, Writer<T>)> {
    let mut sizes = SecPkgContext_StreamSizes::default();
    unsafe { QueryContextAttributesW(ctx.handle()?, SECPKG_ATTR_STREAM_SIZES, &mut sizes as *mut _ as _) }.map_err(bad)?;
    ctx.sizes = sizes;
    let ctx = Arc::new(ctx);
    let twin = sock.try_clone()?;
    Ok((Reader { ctx: ctx.clone(), sock: twin, raw, plain: vec![], at: 0, until: None, kind: PhantomData }, Writer { ctx, sock, kind: PhantomData }))
}

impl<T> Reader<T> {
    fn decrypt(&mut self) -> io::Result<Option<bool>> {
        let mut b = [buffer(SECBUFFER_DATA, &mut self.raw), empty(SECBUFFER_EMPTY), empty(SECBUFFER_EMPTY), empty(SECBUFFER_EMPTY)];
        let desc = all(&mut b);
        match unsafe { DecryptMessage(self.ctx.handle()?, &desc, 0, None) } {
            SEC_E_INCOMPLETE_MESSAGE => return Ok(None),
            SEC_I_CONTEXT_EXPIRED => return Ok(Some(false)),
            SEC_E_OK => {}
            e => return Err(bad(e)),
        }
        self.plain.clear();
        self.at = 0;
        let mut extra = 0;
        for x in &b {
            match x.BufferType {
                SECBUFFER_DATA if !x.pvBuffer.is_null() => self.plain.extend_from_slice(unsafe { std::slice::from_raw_parts(x.pvBuffer as *const u8, x.cbBuffer as usize) }),
                SECBUFFER_EXTRA => extra = x.cbBuffer as usize,
                _ => {}
            }
        }
        self.raw.drain(..self.raw.len().saturating_sub(extra));
        Ok(Some(true))
    }
    pub fn patience(&self, t: Option<Duration>) -> io::Result<()> {
        self.sock.set_read_timeout(t)
    }
    pub fn deadline(&mut self, until: Option<Instant>) {
        self.until = until;
    }
    pub fn quiet(&self) -> bool {
        self.at >= self.plain.len() && self.raw.is_empty() && !readable(&self.sock, Duration::ZERO)
    }
}
impl<T> Read for Reader<T> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.at < self.plain.len() {
                let n = out.len().min(self.plain.len() - self.at);
                out[..n].copy_from_slice(&self.plain[self.at..self.at + n]);
                self.at += n;
                return Ok(n);
            }
            if !self.raw.is_empty() {
                match self.decrypt()? {
                    Some(true) => continue,
                    Some(false) => return Ok(0),
                    None => {}
                }
            }
            if self.raw.len() > RECORD_MOST {
                return Err(bad("too long"));
            }
            if self.until.is_some_and(|u| Instant::now() > u) {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let mut b = [0u8; CHUNK];
            let n = self.sock.read(&mut b)?;
            if n == 0 {
                return Ok(0);
            }
            self.raw.extend_from_slice(&b[..n]);
        }
    }
}

impl<T> Write for Writer<T> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let s = &self.ctx.sizes;
        let (head, tail) = (s.cbHeader as usize, s.cbTrailer as usize);
        let n = data.len().min(s.cbMaximumMessage as usize);
        if n == 0 {
            return Ok(0);
        }
        let mut b = vec![0u8; head + n + tail];
        b[head..head + n].copy_from_slice(&data[..n]);
        let (h, rest) = b.split_at_mut(head);
        let (d, t) = rest.split_at_mut(n);
        let mut parts = [buffer(SECBUFFER_STREAM_HEADER, h), buffer(SECBUFFER_DATA, d), buffer(SECBUFFER_STREAM_TRAILER, t), empty(SECBUFFER_EMPTY)];
        let desc = all(&mut parts);
        let result = unsafe { EncryptMessage(self.ctx.handle()?, 0, &desc, 0) };
        if result != SEC_E_OK {
            return Err(bad(result));
        }
        let used = parts[..3].iter().map(|p| p.cbBuffer as usize).sum();
        self.sock.write_all(&b[..used])?;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl<T> Writer<T> {
    pub fn cut(&self) {
        let _ = self.sock.shutdown(Shutdown::Both);
    }
    pub fn finish(&mut self) {
        let mut word = SCHANNEL_SHUTDOWN.to_le_bytes();
        let mut b = [buffer(SECBUFFER_TOKEN, &mut word)];
        let desc = all(&mut b);
        let Ok(handle) = self.ctx.handle() else { return };
        if unsafe { ApplyControlToken(handle, &desc) }.is_ok() {
            let _ = self.sock.write_all(&self.ctx.step(None).1);
        }
        let _ = self.sock.shutdown(Shutdown::Write);
    }
}
