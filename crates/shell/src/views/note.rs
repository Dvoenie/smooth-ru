use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::color::Color;
use smooth_core::i18n::{pair, tr};
use smooth_core::Rect;

pub fn whole(t: &Toast) -> (String, Act) {
    let act = match &t.to {
        To::Sender | To::Flash | To::Timer(_) | To::Event(_) => Act::NoteOpen(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::File(p) => opens(p),
        To::Update => Act::Open(What::Update),
        To::Day(d) => Act::ShowDay(*d),
        To::Note(id) => Act::Tool(ToolAct::NoteOpen(*id)),
        To::Widget(i) => Act::Open(What::Widget(*i)),
        To::Mail(key) => Act::Mail(crate::mail::Do::Open(key.clone())),
    };
    (pair(t.note.whole_sender(), format!("{}. {}", t.note.title, t.note.body)), act)
}
pub fn opens(p: &str) -> Act {
    if smooth_core::downloads::starts_something(p) {
        Act::Reveal(p.into())
    } else {
        Act::Url(p.into())
    }
}
pub fn icon(p: &str) -> IconRef {
    if smooth_core::downloads::points_elsewhere(p) {
        IconRef::Glyph(g::FILE)
    } else {
        IconRef::File(p.into())
    }
}
pub fn about(st: &State, n: &smooth_platform::notify::Note, flash: bool) -> Option<Act> {
    (!n.aumid.is_empty()).then(|| Act::Open(What::Menu(Menu::Sender(st.sender(n), flash))))
}
pub fn extra(sh: &Shared, t: &Toast) -> Option<(String, &'static str, Act, f32)> {
    let (label, name, act) = match &t.to {
        To::Timer(_) => (format!("+5 {}", tr("min")), tr("Five more minutes"), Act::Snooze),
        To::Event(Some(link)) => (tr("Join").into(), tr("Join"), Act::Join(link.clone())),
        _ => return None,
    };
    let w = sh.measure(&label, 13.0, 600, None).0.ceil() + 24.0;
    Some((label, name, act, w))
}
pub fn face(ui: &mut Ui, t: &Toast, r: Rect) {
    let n = &t.note;
    if let To::File(p) = &t.to {
        return ui.picture(&icon(p), r.center(32.0, 32.0));
    }
    match Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
        Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
        None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
        None => ui.p.icon(g::BELL, r, 20.0, ui.c.dim),
    }
}
