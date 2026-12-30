use super::*;
use smooth_core::config::Pointer;
use smooth_core::pointer::{Kind, GRID};

const GAP: f32 = 10.0;
const SHOWN: f32 = 56.0;

pub(super) fn rows(l: &mut List) {
    let st = l.ui.st;
    let look = &st.cfg.look;
    l.section(tr("Desktop"));
    l.toggle(tr("Own menu on the desktop"), tr("Right click on an empty spot. With Shift Windows shows its own"), look.desktop_menu, |c| c.look.desktop_menu ^= true);
    l.pick(tr("Mouse pointer"), "", picks!(look.pointer, look.pointer; "Windows" => Pointer::Windows, tr("Rounded") => Pointer::Round, tr("Blade") => Pointer::Blade, tr("Halo") => Pointer::Ring));
    if look.pointer == Pointer::Windows {
        return;
    }
    l.slider(tr("Size of the pointer"), "", (look.pointer_size - 1.0) / (Look::POINTER_MOST - 1.0), Slide::Pointer);
    let r = l.a.cut_top(SHOWN + GAP);
    if !l.dry {
        l.ui.plate(rect(r.x, r.y, r.w, SHOWN), ROW_RADIUS, l.ui.c.card);
        for (kind, cell) in Kind::ALL.into_iter().zip(rect(r.x, r.y, r.w, SHOWN).columns(Kind::ALL.len(), 0.0)) {
            crate::cursors::show(l.ui.p, look.pointer, kind, (cell.cx() - GRID / 2.0, cell.cy() - GRID / 2.0), GRID, &st.pal);
        }
    }
}
