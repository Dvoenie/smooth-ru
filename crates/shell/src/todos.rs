use crate::app::App;
use crate::overlay::Slot;
use crate::state::*;
use crate::surface::Place;
use smooth_core::edit::TextBox;

impl App {
    pub fn todo_told(&mut self, c: &smooth_core::mcp::Change) {
        let today = self.st.today();
        if self.st.cfg.home.agents && c.apply(&mut self.st.todos, today) {
            self.todos_changed();
            self.save();
        }
    }
    pub fn rename(&mut self, i: usize) {
        let Some(t) = self.st.todos.get(i) else { return };
        let (f, mut draft) = (Field::Rename(t.id), TextBox::new(&t.text));
        if self.st.field == Some(f) {
            return;
        }
        draft.select_all();
        self.set_field(None);
        self.st.drafts.insert(f, draft);
        self.set_field(Some(f));
        self.renamed_from = self.focus;
        self.show_focus(None);
    }
    pub fn renamed(&mut self) {
        self.set_field(None);
        let from = self.renamed_from.take();
        self.show_focus(from);
    }
    pub fn pointed_todo(&self) -> Option<usize> {
        let at = |(w, slot, p): (isize, Slot, Place)| match self.screens[self.index(w)?].spot(slot, p)?.0.act {
            Act::TodoDone(i) | Act::TodoRename(i) | Act::TodoDelete(i) => Some(i),
            _ => None,
        };
        self.focus.and_then(at).or_else(|| at(self.hover.and_then(|(w, s, p)| Some((w, s, p?)))?))
    }
}
