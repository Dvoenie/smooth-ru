use crate::util::data_dir;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Cursor {
    pub id: u32,
    pub data: Vec<u8>,
}

static TURN: Mutex<()> = Mutex::new(());

fn note() -> PathBuf {
    data_dir().join("cursors.txt")
}
fn reload() -> bool {
    unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, None, Default::default()).is_ok() }
}
fn load(c: &Cursor) -> Option<HCURSOR> {
    unsafe { CreateIconFromResourceEx(&c.data, false, 0x0003_0000, 0, 0, LR_DEFAULTCOLOR) }.ok().map(|i| HCURSOR(i.0))
}

fn take<T>(note: &Path, all: Vec<T>, set: impl Fn(T) -> bool, reload: impl Fn() -> bool) -> bool {
    if !note.exists() && smooth_core::store::write_atomic(note, b"").is_err() {
        return false;
    }
    let done = all.into_iter().all(set);
    if !done {
        back(note, reload);
    }
    done
}
fn back(note: &Path, reload: impl Fn() -> bool) {
    if note.exists() && reload() {
        let _ = std::fs::remove_file(note);
    }
}

pub fn show(all: &[Cursor]) -> bool {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let made: Vec<_> = all.iter().map(|c| (c.id, load(c))).collect();
    if made.iter().any(|m| m.1.is_none()) {
        for c in made.into_iter().filter_map(|m| m.1) {
            let _ = unsafe { DestroyCursor(c) };
        }
        return false;
    }
    take(&note(), made, |(id, c)| c.is_some_and(|c| unsafe { SetSystemCursor(c, SYSTEM_CURSOR_ID(id)) }.is_ok()), reload)
}
pub fn restore() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    back(&note(), reload);
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::pointer::{still, turning, Frame};
    use std::cell::Cell;

    fn place(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("smooth-{name}-{}.txt", std::process::id()))
    }
    #[test]
    fn the_note_is_there_before_the_first_cursor_and_until_all_are_back() {
        let n = place("cursors");
        let back_again = Cell::new(0);
        let ok = || back_again.replace(back_again.get() + 1) < 9;
        back(&n, ok);
        assert_eq!(back_again.get(), 0);
        assert!(take(&n, vec![1, 2], |_| n.exists(), ok));
        assert!(n.exists());
        back(&n, || false);
        assert!(n.exists());
        back(&n, ok);
        assert!(!n.exists());
        assert_eq!(back_again.get(), 1);
    }
    #[test]
    fn a_set_that_fails_half_way_is_taken_back() {
        let n = place("half");
        let back_again = Cell::new(false);
        assert!(!take(&n, vec![1, 2, 3], |i| i < 2, || !back_again.replace(true)));
        assert!(back_again.get() && !n.exists());
    }
    #[test]
    fn without_a_note_nothing_is_changed() {
        let n = std::env::temp_dir().join("smooth-no-such-folder").join("\0").join("x");
        assert!(!take(&n, vec![1], |_| panic!(), || panic!()));
    }
    #[test]
    fn windows_can_read_what_we_draw() {
        for px in [24usize, 32, 77, 192] {
            let f = || Frame { size: px as u32, hot: (3, 4), bgra: vec![128; px * px * 4] };
            for data in [still(&f()), turning(&[f(), f(), f()], 3)] {
                let c = load(&Cursor { id: 0, data }).unwrap();
                let mut i = ICONINFO::default();
                unsafe { GetIconInfo(HICON(c.0), &mut i) }.unwrap();
                assert_eq!((i.fIcon.as_bool(), i.xHotspot, i.yHotspot), (false, 3, 4));
                let _ = unsafe { DestroyCursor(c) };
            }
        }
    }
}
