use crate::date::DAY;
use crate::edit::TextBox;
use crate::store::next;
use serde::{Deserialize, Serialize};

pub const OPEN: char = '☐';
pub const DONE: char = '☑';
pub const KEPT_DAYS: i64 = 30;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    #[serde(skip, default = "next")]
    pub id: u64,
    pub text: String,
    pub book: String,
    pub edited: i64,
    pub remind: Option<i64>,
    pub deleted: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Shelf {
    #[default]
    All,
    Book(String),
    Deleted,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes {
    pub books: Vec<String>,
    pub list: Vec<Note>,
}

pub fn laid_out(text: &str) -> String {
    text.replace(DONE, OPEN.encode_utf8(&mut [0; 4]))
}
fn boxed(line: &str) -> Option<&str> {
    line.strip_prefix([OPEN, DONE]).map(|l| l.strip_prefix(' ').unwrap_or(l))
}
fn plain(line: &str) -> &str {
    boxed(line).unwrap_or(line).trim()
}

impl Note {
    pub fn title(&self) -> &str {
        self.text.lines().map(plain).find(|l| !l.is_empty()).unwrap_or("")
    }
    pub fn second(&self) -> &str {
        self.text.lines().map(plain).filter(|l| !l.is_empty()).nth(1).unwrap_or("")
    }
    pub fn boxes(&self) -> Option<(usize, usize)> {
        let count = |c: char| self.text.lines().filter(|l| l.starts_with(c)).count();
        let (open, done) = (count(OPEN), count(DONE));
        (open + done > 0).then_some((done, open + done))
    }
}

impl Notes {
    pub fn add(&mut self, book: &str, now: i64) -> u64 {
        let id = next();
        self.list.push(Note { id, book: book.into(), edited: now, ..Default::default() });
        id
    }
    pub fn get(&self, id: u64) -> Option<&Note> {
        self.list.iter().find(|n| n.id == id)
    }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Note> {
        self.list.iter_mut().find(|n| n.id == id)
    }
    pub fn found(&self, shelf: &Shelf, query: &str) -> Vec<&Note> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let on = |n: &&Note| match shelf {
            Shelf::All => n.deleted.is_none(),
            Shelf::Book(b) => n.deleted.is_none() && n.book == *b,
            Shelf::Deleted => n.deleted.is_some(),
        };
        let mut v: Vec<&Note> = self.list.iter().filter(on).filter(|n| words.is_empty() || words.iter().all(|w| n.text.to_lowercase().contains(w))).collect();
        v.sort_by_key(|n| std::cmp::Reverse((n.deleted.unwrap_or(n.edited), n.id)));
        v
    }
    pub fn any_deleted(&self) -> bool {
        self.list.iter().any(|n| n.deleted.is_some())
    }
    pub fn tidy(&mut self, now: i64) -> bool {
        let before = self.list.len();
        self.list.retain(|n| !n.text.trim().is_empty() && n.deleted.is_none_or(|d| now - d < KEPT_DAYS * DAY));
        before != self.list.len()
    }
    pub fn add_book(&mut self, name: &str) -> bool {
        let new = !name.is_empty() && !self.books.iter().any(|b| b == name);
        if new {
            self.books.push(name.into());
        }
        new
    }
    pub fn rename_book(&mut self, old: &str, name: &str) -> bool {
        if name.is_empty() || self.books.iter().any(|b| b == name) {
            return false;
        }
        self.books.iter_mut().filter(|b| *b == old).for_each(|b| *b = name.into());
        self.move_all(old, name);
        true
    }
    pub fn remove_book(&mut self, name: &str) {
        self.books.retain(|b| b != name);
        self.move_all(name, "");
    }
    fn move_all(&mut self, from: &str, to: &str) {
        self.list.iter_mut().filter(|n| n.book == from).for_each(|n| n.book = to.into());
    }
    pub fn next_book(&mut self, id: u64) {
        let books = &self.books;
        let Some(n) = self.list.iter_mut().find(|n| n.id == id) else { return };
        n.book = match books.iter().position(|b| *b == n.book) {
            Some(i) => books.get(i + 1).cloned().unwrap_or_default(),
            None => books.first().cloned().unwrap_or_default(),
        };
    }
}

fn line(text: &str, at: usize) -> (usize, usize) {
    let c: Vec<char> = text.chars().collect();
    let at = at.min(c.len());
    let start = c[..at].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
    let end = c[at..].iter().position(|c| *c == '\n').map_or(c.len(), |i| at + i);
    (start, end)
}
fn part(text: &str, from: usize, to: usize) -> String {
    text.chars().skip(from).take(to - from).collect()
}

pub fn tick(t: &mut TextBox, at: usize) -> bool {
    let (start, _) = line(&t.text, at);
    let other = match t.text.chars().nth(at) {
        Some(OPEN) if at == start => DONE,
        Some(DONE) if at == start => OPEN,
        _ => return false,
    };
    let caret = t.caret;
    t.place(at, false);
    t.place(at + 1, true);
    t.insert(other.encode_utf8(&mut [0; 4]));
    t.place(caret, false);
    true
}

pub fn enter(t: &mut TextBox) {
    let (start, end) = line(&t.text, t.caret);
    let now = part(&t.text, start, end);
    let single = t.selection().0 == t.selection().1;
    match boxed(&now) {
        Some("") if single => {
            t.place(start, false);
            t.place(end, true);
            t.insert("");
        }
        Some(_) if t.caret > start => t.insert(&format!("\n{OPEN} ")),
        _ => t.insert("\n"),
    }
}

pub fn checklist(t: &mut TextBox) {
    let (a, b) = t.selection();
    let (start, end) = (line(&t.text, a).0, line(&t.text, b).1);
    let old = part(&t.text, start, end);
    let all = old.split('\n').all(|l| boxed(l).is_some());
    let new: Vec<String> = old
        .split('\n')
        .map(|l| match boxed(l) {
            Some(l) if all => l.into(),
            Some(_) => l.into(),
            None => format!("{OPEN} {l}"),
        })
        .collect();
    t.place(start, false);
    t.place(end, true);
    t.insert(&new.join("\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_comes_back_as_it_was() {
        let p = std::env::temp_dir().join(format!("smooth-notes-{}.json", std::process::id()));
        let mut n = Notes::default();
        assert!(n.add_book("Work") && !n.add_book("Work") && !n.add_book(""));
        let id = n.add("Work", 5);
        let text = "Żółw \"1\"\n\n☐ milk\r\\ 明天\n";
        n.get_mut(id).unwrap().text = text.into();
        n.get_mut(id).unwrap().remind = Some(900);
        crate::store::save(&p, &n).unwrap();
        let again: Notes = crate::store::load(&p);
        let x = &again.list[0];
        assert_eq!((x.text.as_str(), x.book.as_str(), x.remind, x.edited), (text, "Work", Some(900), 5));
        std::fs::write(&p, r#"{"list":[{"text":"old"}],"later":1}"#).unwrap();
        let old: Notes = crate::store::load(&p);
        assert_eq!(old.list[0].text, "old");
        std::fs::remove_file(&p).unwrap();
    }
    #[test]
    fn nothing_written_goes_by_itself() {
        let mut n = Notes::default();
        n.add_book("Home");
        let (a, b) = (n.add("Home", 0), n.add("", 0));
        n.get_mut(a).unwrap().text = "Buy Milk\nand bread".into();
        n.remove_book("Home");
        assert_eq!(n.found(&Shelf::All, "milk BREAD").len(), 1);
        assert_eq!(n.get(a).unwrap().book, "");
        assert!(n.tidy(DAY) && n.get(b).is_none(), "an empty one is no note");
        n.get_mut(a).unwrap().deleted = Some(0);
        assert!(!n.tidy((KEPT_DAYS - 1) * DAY));
        assert_eq!((n.found(&Shelf::All, "").len(), n.found(&Shelf::Deleted, "").len()), (0, 1));
        assert!(n.tidy(KEPT_DAYS * DAY));
    }
    #[test]
    fn lists_to_tick() {
        let mut t = TextBox::lines("milk\nbread");
        t.select_all();
        checklist(&mut t);
        assert_eq!(t.text, "☐ milk\n☐ bread");
        enter(&mut t);
        t.insert("tea");
        assert_eq!(t.text, "☐ milk\n☐ bread\n☐ tea");
        assert!(tick(&mut t, 7) && !tick(&mut t, 2));
        assert_eq!(t.text, "☐ milk\n☑ bread\n☐ tea");
        enter(&mut t);
        enter(&mut t);
        assert_eq!(t.text, "☐ milk\n☑ bread\n☐ tea\n");
        t.select_all();
        checklist(&mut t);
        assert_eq!(t.text, "☐ milk\n☑ bread\n☐ tea\n☐ ");
        t.select_all();
        checklist(&mut t);
        assert_eq!(t.text, "milk\nbread\ntea\n");
    }
}
