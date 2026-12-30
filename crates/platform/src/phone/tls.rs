use crate::tls::{self, AnyCert, Cert};
pub use crate::tls::{keep_alive, Role, PATIENCE};
use std::io;
use std::net::TcpStream;

pub type Reader = tls::Reader<AnyCert>;
pub type Writer = tls::Writer<AnyCert>;

pub fn open(sock: TcpStream, role: Role, cert: &Cert) -> io::Result<(Reader, Writer, Vec<u8>)> {
    tls::open_unchecked(sock, role, cert)
}
