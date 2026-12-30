use crate::app::{App, Tick, Unsaved};
use crate::state::*;
use crate::views::topic;
use smooth_core::alarm::Remind;
use smooth_core::config::{DateStyle, Island};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::habits::Habit;
use smooth_core::notes::{self, Notes, Shelf};
use smooth_core::stopwatch::Stopwatch;
use smooth_core::store;
use smooth_core::subs::{self, Sub};
use smooth_core::{calc, quickadd};
use smooth_platform::util;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const SAVE: u64 = 2000;
const TENTH: u64 = 100;
const SECOND: i64 = 1000;
const SUMS: usize = 20;
const USUAL_CURRENCY: &str = "EUR";
const FILES: [&str; 4] = ["notes.json", "habits.json", "subscriptions.json", "stopwatch.json"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ToolField {
    Sum,
    Find,
    Note,
    Remind,
    Book,
    Habit,
    HabitName,
    Sub,
    SubName,
    SubPrice,
    SubCurrency,
    SubDay,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ToolAct {
    WatchToggle,
    WatchLap,
    WatchReset,
    Key(char),
    KeyBack,
    KeyClear,
    KeyEquals,
    UseSum(usize),
    NoteNew,
    NoteOpen(u64),
    NoteBack,
    NoteList,
    NoteBook,
    NoteForget,
    NoteDelete(u64),
    NoteRestore(u64),
    Shelf(Shelf),
    BookNew,
    BookRename,
    BookDelete,
    HabitOpen(u64),
    HabitTick(u64, Date),
    HabitDay(u64, u8),
    HabitDelete(u64),
    SubOpen(u64),
    SubYearly(u64, bool),
    SubRemind(u64, Option<i64>),
    SubDelete(u64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Naming {
    New,
    Old,
}

#[derive(Default)]
pub struct Tools {
    pub watch: Stopwatch,
    pub sums: Vec<(String, String)>,
    answer: String,
    pub notes: Notes,
    pub shelf: Shelf,
    pub note: Option<u64>,
    pub naming: Option<Naming>,
    pub habits: Vec<Habit>,
    pub habit: Option<u64>,
    pub subs: Vec<Sub>,
    pub sub: Option<u64>,
}

pub fn millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl Tools {
    pub fn load(&mut self, file: fn(&str) -> PathBuf) {
        let [notes, habits, subs, watch] = FILES.map(file);
        self.notes = store::load(&notes);
        self.habits = store::load(&habits);
        self.subs = store::load(&subs);
        self.watch = store::load(&watch);
    }
    pub fn save(&self, u: &Unsaved, file: fn(&str) -> PathBuf) -> bool {
        let [notes, habits, subs, watch] = FILES.map(file);
        (!u.notes || store::save(&notes, &self.notes).is_ok())
            & (!u.habits || store::save(&habits, &self.habits).is_ok())
            & (!u.subs || store::save(&subs, &self.subs).is_ok())
            & (!u.watch || store::save(&watch, &self.watch).is_ok())
    }
    pub fn field(&self, i: Island) -> Option<ToolField> {
        match i {
            Island::Calculator => Some(ToolField::Sum),
            Island::Notes => Some(if self.note.is_some() { ToolField::Note } else { ToolField::Find }),
            _ => None,
        }
    }
    pub fn open_sub(&self) -> Option<&Sub> {
        self.subs.iter().find(|s| Some(s.id) == self.sub)
    }
}

impl State {
    pub fn tool_draft(&self, f: ToolField) -> &str {
        self.draft(Field::Tool(f))
    }
    fn month_first(&self) -> bool {
        self.cfg.general.date == DateStyle::MonthDay
    }
    pub fn day_text(&self, d: Date) -> String {
        if self.month_first() {
            d.month_first()
        } else {
            d.day_first()
        }
    }
    pub fn tool_reminders(&self) -> Vec<(i64, &str, Remind, Option<To>)> {
        let mut v = vec![];
        if self.tool_on(Island::Notes) {
            let due = self.tools.notes.list.iter().filter(|n| n.deleted.is_none()).filter_map(|n| Some((n.remind?, n)));
            v.extend(due.map(|(at, n)| (at, n.title(), Remind::Before(0), Some(To::Note(n.id)))));
        }
        if self.tool_on(Island::Subscriptions) {
            v.extend(self.tools.subs.iter().map(|s| (s.renews(self.today()).at(0), s.name.as_str(), s.reminder(), Some(To::Widget(Island::Subscriptions)))));
        }
        v
    }
}

pub fn sum(text: &str) -> Option<String> {
    let comma = util::decimal_comma();
    calc::eval(text, comma, util::thousand_points()).map(|v| calc::show(v, comma))
}

impl App {
    pub fn watch(&mut self, panel: bool, bar: bool) {
        let watch = &self.st.tools.watch;
        let seen = panel || bar && self.st.cfg.bar.zone(Island::Stopwatch).is_some();
        if watch.since.is_none() || !seen {
            return self.cancel(Tick::Watch);
        }
        let next = if panel { TENTH } else { (SECOND - watch.total(millis()) % SECOND) as u64 };
        self.after(Tick::Watch, next);
    }
    pub fn prepare_tool(&mut self, i: Island) {
        let now = util::local_now();
        let t = &mut self.st.tools;
        match i {
            Island::Notes => {
                (t.note, t.naming, t.shelf) = (None, None, Shelf::All);
                if t.notes.tidy(now) {
                    self.notes_changed();
                }
                self.st.drafts.remove(&Field::Tool(ToolField::Find));
            }
            Island::Habits => t.habit = None,
            Island::Mail => self.st.mail.open = None,
            Island::Share => self.st.share.open = self.st.share.pin.as_ref().map(|p| p.0.clone()),
            Island::Subscriptions => t.sub = None,
            Island::Calculator => self.set_field(Some(Field::Tool(ToolField::Sum))),
            _ => {}
        }
        self.dirty |= topic::TOOLS;
    }
    fn set_draft(&mut self, f: ToolField, t: TextBox) {
        self.st.drafts.insert(Field::Tool(f), t);
        self.dirty |= topic::EDIT;
    }
    fn keep_tool(&mut self) {
        self.after(Tick::Save, SAVE);
        self.dirty |= topic::TOOLS;
    }
    fn notes_changed(&mut self) {
        self.unsaved.notes = true;
        self.keep_tool();
    }
    fn habit_changed(&mut self, id: u64, f: impl FnOnce(&mut Habit)) {
        if let Some(h) = self.st.tools.habits.iter_mut().find(|h| h.id == id) {
            f(h);
            self.unsaved.habits = true;
            self.keep_tool();
        }
    }
    fn sub_changed(&mut self, id: u64, f: impl FnOnce(&mut Sub)) {
        if let Some(s) = self.st.tools.subs.iter_mut().find(|s| s.id == id) {
            f(s);
            self.unsaved.subs = true;
            self.keep_tool();
        }
    }

    pub fn tool(&mut self, a: ToolAct, monitor: isize) {
        self.dirty |= topic::TOOLS | topic::TURN;
        match a {
            ToolAct::WatchToggle => self.watch_changed(|w, now| w.toggle(now)),
            ToolAct::WatchLap => self.watch_changed(Stopwatch::lap),
            ToolAct::WatchReset => self.watch_changed(|w, _| *w = Stopwatch::default()),
            ToolAct::Key(c) => self.sum_key(|t| t.insert(c.encode_utf8(&mut [0; 4]))),
            ToolAct::KeyBack => self.sum_key(|t| t.delete(smooth_core::edit::Move::Left)),
            ToolAct::KeyClear => self.sum_key(|t| t.set("")),
            ToolAct::KeyEquals => self.submit(Field::Tool(ToolField::Sum)),
            ToolAct::UseSum(i) => {
                if let Some((_, v)) = self.st.tools.sums.get(i).cloned() {
                    self.sum_key(|t| t.insert(&v));
                }
            }
            ToolAct::NoteNew => {
                let t = &mut self.st.tools;
                let book = if let Shelf::Book(b) = &t.shelf { b.clone() } else { String::new() };
                let id = t.notes.add(&book, util::local_now());
                self.open_note(id);
            }
            ToolAct::NoteOpen(id) => {
                if self.panel() != Some(&What::Widget(Island::Notes)) {
                    self.dismiss(0);
                    self.open(What::Widget(Island::Notes), Some(monitor), None);
                }
                self.open_note(id);
            }
            ToolAct::NoteBack => self.close_note(),
            ToolAct::NoteList => {
                let f = Field::Tool(ToolField::Note);
                if let Some(t) = self.st.drafts.get_mut(&f) {
                    notes::checklist(t);
                }
                self.edited(f);
                self.set_field(Some(f));
            }
            ToolAct::NoteBook => {
                if let Some(id) = self.st.tools.note {
                    self.st.tools.notes.next_book(id);
                    self.notes_changed();
                }
            }
            ToolAct::NoteForget => self.note_changed(|n| n.remind = None),
            ToolAct::NoteDelete(id) => {
                let now = util::local_now();
                if let Some(n) = self.st.tools.notes.get_mut(id) {
                    n.deleted = Some(now);
                }
                self.notes_changed();
                self.close_note();
            }
            ToolAct::NoteRestore(id) => {
                if let Some(n) = self.st.tools.notes.get_mut(id) {
                    n.deleted = None;
                }
                if !self.st.tools.notes.any_deleted() {
                    self.st.tools.shelf = Shelf::All;
                }
                self.notes_changed();
            }
            ToolAct::Shelf(s) => (self.st.tools.shelf, self.st.tools.naming) = (s, None),
            ToolAct::BookNew => self.name_book(Naming::New, ""),
            ToolAct::BookRename => {
                if let Shelf::Book(b) = self.st.tools.shelf.clone() {
                    self.name_book(Naming::Old, &b);
                }
            }
            ToolAct::BookDelete => {
                if let Shelf::Book(b) = std::mem::take(&mut self.st.tools.shelf) {
                    self.st.tools.notes.remove_book(&b);
                    self.notes_changed();
                }
            }
            ToolAct::HabitOpen(id) => {
                let t = &mut self.st.tools;
                t.habit = (t.habit != Some(id)).then_some(id);
                let name = t.habits.iter().find(|h| h.id == id).map_or(String::new(), |h| h.name.clone());
                self.set_field(None);
                self.set_draft(ToolField::HabitName, TextBox::new(&name));
            }
            ToolAct::HabitTick(id, day) => self.habit_changed(id, |h| h.toggle(day)),
            ToolAct::HabitDay(id, d) => self.habit_changed(id, |h| h.toggle_day(d)),
            ToolAct::HabitDelete(id) => {
                self.set_field(None);
                self.st.tools.habits.retain(|h| h.id != id);
                self.unsaved.habits = true;
                self.keep_tool();
            }
            ToolAct::SubOpen(id) => {
                let t = &mut self.st.tools;
                t.sub = (t.sub != Some(id)).then_some(id);
                self.show_sub();
            }
            ToolAct::SubYearly(id, yearly) => self.sub_changed(id, |s| s.yearly = yearly),
            ToolAct::SubRemind(id, days) => self.sub_changed(id, |s| s.remind = days),
            ToolAct::SubDelete(id) => {
                self.set_field(None);
                self.st.tools.subs.retain(|s| s.id != id);
                self.unsaved.subs = true;
                self.keep_tool();
            }
        }
    }

    fn watch_changed(&mut self, f: impl FnOnce(&mut Stopwatch, i64)) {
        f(&mut self.st.tools.watch, millis());
        self.unsaved.watch = true;
        self.keep_tool();
    }
    fn sum_key(&mut self, f: impl FnOnce(&mut TextBox)) {
        let field = Field::Tool(ToolField::Sum);
        self.set_field(Some(field));
        f(self.st.drafts.entry(field).or_default());
        self.dirty |= topic::EDIT;
        self.edited(field);
    }

    fn open_note(&mut self, id: u64) {
        let Some(n) = self.st.tools.notes.get(id) else { return };
        let text = TextBox::lines(&n.text);
        self.set_field(None);
        self.st.tools.note = Some(id);
        self.set_draft(ToolField::Note, text);
        self.set_draft(ToolField::Remind, TextBox::default());
        self.set_field(Some(Field::Tool(ToolField::Note)));
        self.dirty |= topic::TOOLS | topic::TURN;
    }
    fn close_note(&mut self) {
        self.set_field(None);
        self.st.tools.note = None;
        if self.st.tools.notes.tidy(util::local_now()) {
            self.notes_changed();
        }
    }
    fn note_changed(&mut self, f: impl FnOnce(&mut notes::Note)) {
        if let Some(n) = self.st.tools.note.and_then(|id| self.st.tools.notes.get_mut(id)) {
            f(n);
            self.notes_changed();
        }
    }
    fn name_book(&mut self, n: Naming, old: &str) {
        let mut t = TextBox::new(old);
        t.select_all();
        self.set_field(None);
        self.st.tools.naming = Some(n);
        self.set_draft(ToolField::Book, t);
        self.set_field(Some(Field::Tool(ToolField::Book)));
    }
    fn show_sub(&mut self) {
        self.set_field(None);
        let Some(s) = self.st.tools.open_sub().cloned() else { return };
        let day = self.st.day_text(s.renews(self.st.today()));
        let price = subs::show(s.cents, util::decimal_comma());
        for (f, t) in [(ToolField::SubName, s.name), (ToolField::SubPrice, price), (ToolField::SubCurrency, s.currency), (ToolField::SubDay, day)] {
            self.set_draft(f, TextBox::new(&t));
        }
    }

    pub fn tick_line(&mut self, f: Field, under: Option<usize>) {
        let (Field::Tool(ToolField::Note), Some(at)) = (f, under) else { return };
        if self.st.drafts.get_mut(&f).is_some_and(|t| notes::tick(t, at)) {
            self.edited(f);
        }
    }
    pub fn enter_line(&mut self) -> bool {
        let Some(f) = self.st.field else { return false };
        let Some(t) = self.st.drafts.get_mut(&f).filter(|t| t.lines) else { return false };
        notes::enter(t);
        self.dirty |= topic::EDIT;
        self.edited(f);
        true
    }
    pub fn edited_tool(&mut self, f: ToolField) {
        let text = self.st.tool_draft(f).to_string();
        let name = text.trim().to_string();
        self.dirty |= topic::TOOLS;
        match f {
            ToolField::Sum => {
                let answer = std::mem::take(&mut self.st.tools.answer);
                let more = text.strip_prefix(&answer).filter(|m| !answer.is_empty() && m.chars().count() == 1 && m.chars().all(|c| c.is_ascii_digit()));
                if let Some(m) = more {
                    self.set_draft(f, TextBox::new(m));
                }
            }
            ToolField::Note => {
                self.reveal = true;
                let now = util::local_now();
                if self.st.tools.note.and_then(|id| self.st.tools.notes.get(id)).is_some_and(|n| n.text != text) {
                    self.note_changed(|n| (n.text, n.edited) = (text, now));
                }
            }
            ToolField::HabitName => {
                if let Some(id) = self.st.tools.habit.filter(|_| !name.is_empty()) {
                    self.habit_changed(id, |h| h.name = name);
                }
            }
            ToolField::SubName | ToolField::SubPrice | ToolField::SubCurrency | ToolField::SubDay => self.edit_sub(f, name),
            _ => {}
        }
    }
    fn edit_sub(&mut self, f: ToolField, text: String) {
        let Some(old) = self.st.tools.open_sub().cloned() else { return };
        let today = self.st.today();
        let mut s = old.clone();
        match f {
            ToolField::SubName if !text.is_empty() => s.name = text,
            ToolField::SubPrice => s.cents = subs::price(&text).unwrap_or(s.cents),
            ToolField::SubCurrency => s.currency = subs::currency(&text).unwrap_or(s.currency),
            ToolField::SubDay => {
                let day = Date::typed(&text, self.st.month_first(), today).or_else(|| quickadd::day(&text, today));
                s.since = day.filter(|d| *d != s.renews(today)).unwrap_or(s.since);
            }
            _ => {}
        }
        if s != old {
            self.sub_changed(old.id, |x| *x = s);
        }
    }
    pub fn submit_tool(&mut self, f: ToolField, text: &str) {
        match f {
            ToolField::Sum => {
                let Some(v) = sum(text) else { return };
                let t = &mut self.st.tools;
                t.sums.insert(0, (text.into(), v.clone()));
                t.sums.truncate(SUMS);
                t.answer = v.clone();
                self.set_draft(f, TextBox::new(&v));
                self.dirty |= topic::TOOLS | topic::TURN;
            }
            ToolField::Remind => {
                if let Some(at) = quickadd::moment(text, util::local_now()) {
                    self.note_changed(|n| n.remind = Some(at));
                    self.set_draft(f, TextBox::default());
                    self.set_field(Some(Field::Tool(ToolField::Note)));
                }
            }
            ToolField::Book => {
                let t = &mut self.st.tools;
                let done = match (t.naming.take(), t.shelf.clone()) {
                    (Some(Naming::Old), Shelf::Book(old)) => t.notes.rename_book(&old, text),
                    _ => t.notes.add_book(text),
                };
                if done {
                    t.shelf = Shelf::Book(text.into());
                    self.notes_changed();
                }
                self.set_field(None);
                self.dirty |= topic::TOOLS | topic::TURN;
            }
            ToolField::Habit if !text.is_empty() => {
                self.st.tools.habits.push(Habit { name: text.into(), ..Default::default() });
                self.unsaved.habits = true;
                self.set_draft(f, TextBox::default());
                self.keep_tool();
                self.dirty |= topic::TURN;
            }
            ToolField::Sub => {
                let list = &self.st.tools.subs;
                let sign = || subs::currency(&util::currency_sign()).unwrap_or(USUAL_CURRENCY.into());
                let usual = list.last().map_or_else(sign, |s| s.currency.clone());
                let Some((name, cents, currency)) = subs::parse(text, &usual) else { return };
                let s = Sub { name, cents, currency, since: self.st.today().add_months(1), ..Default::default() };
                self.st.tools.sub = Some(s.id);
                self.st.tools.subs.push(s);
                self.unsaved.subs = true;
                self.set_draft(f, TextBox::default());
                self.keep_tool();
                self.show_sub();
                self.dirty |= topic::TURN;
            }
            ToolField::HabitName | ToolField::SubName | ToolField::SubPrice | ToolField::SubCurrency | ToolField::SubDay => self.set_field(None),
            _ => {}
        }
    }
}
