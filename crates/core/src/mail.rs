pub mod charset;
pub mod imap;
pub mod mime;

use charset::Wide;
use imap::Fetched;
use serde::{Deserialize, Serialize};
use std::fmt;

pub const LISTED: u32 = 30;
pub const PREVIEW_MOST: usize = 16 * 1024;
pub const MAIL_MOST: usize = 1024 * 1024;
const WORDS: usize = 300;
const NAME: usize = 200;

pub struct Provider {
    pub name: &'static str,
    domains: &'static [&'static str],
    pub server: &'static str,
    pub help: &'static str,
    pub web: &'static str,
    grouped: bool,
}
const PROVIDERS: &[Provider] = &[
    Provider { name: "Gmail", domains: &["gmail.com", "googlemail.com"], server: "imap.gmail.com", help: "https://myaccount.google.com/apppasswords", web: "https://mail.google.com/", grouped: true },
    Provider {
        name: "iCloud",
        domains: &["icloud.com", "me.com", "mac.com"],
        server: "imap.mail.me.com",
        help: "https://support.apple.com/102654",
        web: "https://www.icloud.com/mail",
        grouped: false,
    },
    Provider {
        name: "Yahoo",
        domains: &["yahoo.com", "yahoo.de", "yahoo.fr", "yahoo.it", "yahoo.es", "yahoo.co.uk", "yahoo.com.br", "yahoo.com.tr", "ymail.com", "rocketmail.com"],
        server: "imap.mail.yahoo.com",
        help: "https://help.yahoo.com/kb/SLN15241.html",
        web: "https://mail.yahoo.com/",
        grouped: true,
    },
    Provider { name: "AOL", domains: &["aol.com"], server: "imap.aol.com", help: "https://help.aol.com/articles/create-and-manage-app-password", web: "https://mail.aol.com/", grouped: true },
    Provider {
        name: "GMX",
        domains: &["gmx.net", "gmx.de", "gmx.at", "gmx.ch"],
        server: "imap.gmx.net",
        help: "https://hilfe.gmx.net/sicherheit/2fa/anwendungsspezifisches-passwort.html",
        web: "https://www.gmx.net/",
        grouped: false,
    },
    Provider { name: "WEB.DE", domains: &["web.de"], server: "imap.web.de", help: "https://hilfe.web.de/sicherheit/2fa/anwendungsspezifisches-passwort.html", web: "https://web.de/", grouped: false },
    Provider {
        name: "Fastmail",
        domains: &["fastmail.com", "fastmail.fm"],
        server: "imap.fastmail.com",
        help: "https://www.fastmail.com/help/articles/360058752854/",
        web: "https://app.fastmail.com/",
        grouped: true,
    },
    Provider { name: "Zoho", domains: &["zoho.com", "zohomail.com"], server: "imap.zoho.com", help: "https://www.zoho.com/mail/help/imap-access.html", web: "https://mail.zoho.com/", grouped: false },
    Provider {
        name: "Yandex",
        domains: &["yandex.com", "yandex.ru", "ya.ru"],
        server: "imap.yandex.com",
        help: "https://yandex.com/support/id/en/authorization/app-passwords.html",
        web: "https://mail.yandex.com/",
        grouped: false,
    },
    Provider {
        name: "Mail.ru",
        domains: &["mail.ru", "bk.ru", "inbox.ru", "list.ru"],
        server: "imap.mail.ru",
        help: "https://help.mail.ru/mail/login/mailer/",
        web: "https://e.mail.ru/",
        grouped: false,
    },
];
const MICROSOFT: &[&str] = &["outlook", "hotmail", "live", "msn", "office365"];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub address: String,
    pub server: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    Address,
    Server,
    Microsoft,
}

fn host(s: &str) -> bool {
    let label = |l: &str| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    s.len() <= 253 && s.contains('.') && s.split('.').all(label)
}
fn domain(address: &str) -> Option<&str> {
    let (name, domain) = address.rsplit_once('@')?;
    let good = !name.is_empty() && address.len() <= 254 && name.bytes().all(|b| b.is_ascii_graphic() && !b"\"\\@<>()[],;:".contains(&b));
    (good && host(domain)).then_some(domain)
}
fn microsoft(host: &str) -> bool {
    host.split('.').any(|l| MICROSOFT.contains(&l))
}
pub fn provider_of(address: &str) -> Option<&'static Provider> {
    let d = domain(address)?.to_lowercase();
    PROVIDERS.iter().find(|p| p.domains.contains(&d.as_str()))
}

impl Account {
    pub fn new(address: &str, server: &str) -> Result<Account, Wrong> {
        let address = address.trim().to_lowercase();
        let domain = domain(&address).ok_or(Wrong::Address)?;
        let server = match provider_of(&address) {
            Some(p) => p.server.to_string(),
            None => server.trim().trim_end_matches('.').to_lowercase(),
        };
        if microsoft(domain) || microsoft(&server) {
            return Err(Wrong::Microsoft);
        }
        if !host(&server) {
            return Err(Wrong::Server);
        }
        Ok(Account { address, server })
    }
    pub fn provider(&self) -> Option<&'static Provider> {
        PROVIDERS.iter().find(|p| p.server == self.server)
    }
    pub fn password(&self, typed: &str) -> Secret {
        let grouped = self.provider().is_some_and(|p| p.grouped);
        Secret(typed.trim().chars().filter(|c| !c.is_control() && !(grouped && c.is_whitespace())).collect())
    }
    pub fn repair(all: &mut Vec<Account>) {
        let mut seen = std::collections::HashSet::new();
        *all = std::mem::take(all).into_iter().filter_map(|a| Account::new(&a.address, &a.server).ok()).filter(|a| seen.insert(a.address.clone())).collect();
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);
impl Secret {
    pub fn read(bytes: &[u8]) -> Option<Secret> {
        std::str::from_utf8(bytes).ok().filter(|s| !s.is_empty()).map(|s| Secret(s.into()))
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn reveal(&self) -> &str {
        &self.0
    }
}
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Secret")
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mail {
    pub uid: u32,
    pub from: String,
    pub address: String,
    pub subject: String,
    pub words: String,
    pub at: i64,
    pub seen: bool,
}

fn short(s: &str, most: usize) -> String {
    s.split_whitespace().flat_map(|w| [" ", w]).flat_map(str::chars).skip(1).take(most).collect()
}

impl Mail {
    pub fn of(f: &Fetched, wide: Wide) -> Mail {
        let head = mime::Head::parse(&f.head);
        let (from, address) = mime::sender(head.get("from"), wide);
        Mail {
            uid: f.uid,
            from: short(&from, NAME),
            address: short(&address, NAME),
            subject: short(&mime::words(head.get("subject"), wide), NAME),
            words: short(&mime::text(&head, &f.text, wide), WORDS),
            at: f.at,
            seen: f.seen,
        }
    }
    pub fn whole(raw: &[u8], wide: Wide) -> String {
        let (head, body) = mime::split(raw);
        mime::text(&mime::Head::parse(head), body, wide)
    }
    pub fn told(&self) -> String {
        format!("{}\n{}", self.subject, self.words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_finds_its_server() {
        let known = Account::new(" Ada@GMail.com ", "").unwrap();
        assert_eq!((known.address.as_str(), known.server.as_str()), ("ada@gmail.com", "imap.gmail.com"));
        assert_eq!(known.password(" abcd efgh\r\n").reveal(), "abcdefgh");
        let own = Account::new("ada@example.com", "Mail.Example.com.").unwrap();
        assert_eq!((own.server.as_str(), own.provider().is_none()), ("mail.example.com", true));
        assert_eq!(own.password("two words").reveal(), "two words");
        assert_eq!(Account::new("ada@example.com", ""), Err(Wrong::Server));
        assert_eq!(Account::new("ada@example.com", "mail.example.com:143"), Err(Wrong::Server));
        for a in ["", "ada", "@example.com", "ada@", "a b@example.com", "a\r\nb@example.com", "a\"@example.com", "ada@example"] {
            assert_eq!(Account::new(a, "mail.example.com"), Err(Wrong::Address), "{a}");
        }
        for (a, s) in [("ada@outlook.com", ""), ("ada@hotmail.de", "mail.example.com"), ("ada@example.com", "outlook.office365.com")] {
            assert_eq!(Account::new(a, s), Err(Wrong::Microsoft), "{a}");
        }
    }
    #[test]
    fn a_password_is_never_printed() {
        let s = Account::default().password("hunter2");
        assert!(!format!("{s:?} {:?}", Some(&s)).contains("hunter2"));
    }
}
