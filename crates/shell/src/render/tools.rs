use crate::state::*;
use smooth_core::config::Island;
use smooth_core::date::DAY;
use smooth_core::edit::TextBox;
use smooth_core::habits::Habit;
use smooth_core::notes::{Note, Shelf};
use smooth_core::stopwatch::Stopwatch;
use smooth_core::subs::Sub;

fn fill(st: &mut State) {
    let (now, today) = (st.now, st.today());
    let t = &mut st.tools;
    t.watch = Stopwatch { since: None, before: 754_320, laps: vec![61_200, 125_900, 754_320] };
    t.sums = vec![("12.5*4+(3-1)".into(), "52".into()), ("15% of 80".into(), "12".into())];
    t.notes.books = vec!["Work".into(), "Home".into()];
    let long = "Trip to the lake\n\n☑ tent\n☑ sleeping bags\n☐ a very long line about the food that somebody has to buy before we leave on Friday\n☐ map\n\nThe key is under the flower pot.";
    for (i, (text, book)) in [(long, "Home"), ("Meeting\nAsk about the new office", "Work"), ("One line", ""), ("Old idea", "")].into_iter().enumerate() {
        let id = t.notes.add(book, now - i as i64 * DAY);
        let n: &mut Note = t.notes.get_mut(id).unwrap();
        n.text = text.into();
        n.remind = (i == 1).then_some(now + DAY);
        n.deleted = (i == 3).then_some(now - DAY);
    }
    t.habits = [("Read", 0b1111111, 9), ("Gym", 0b10101, 4), ("Call home", 0b1000000, 0)]
        .map(|(name, days, n)| {
            let mut h = Habit { name: name.into(), days, ..Default::default() };
            (1..=n).map(|b| today.add(-b)).filter(|d| days >> d.weekday() & 1 == 1).for_each(|d| h.toggle(d));
            h
        })
        .into();
    let sub = |name: &str, cents, currency: &str, yearly, days| Sub {
        name: name.into(),
        cents,
        currency: currency.into(),
        yearly,
        since: today.add(days),
        remind: (days == 1).then_some(3),
        ..Default::default()
    };
    t.subs = vec![sub("Music", 999, "EUR", false, 1), sub("Cloud storage", 12000, "EUR", true, 40), sub("Films", 14999, "TRY", false, 0)];
}

pub fn pick(st: &mut State, name: &str) -> Option<Option<What>> {
    let name = name.strip_prefix("tool-")?;
    fill(st);
    let draft = |st: &mut State, f: ToolField, t: TextBox| {
        st.drafts.insert(Field::Tool(f), t);
        st.field = Some(Field::Tool(f));
    };
    Some(Some(What::Widget(match name {
        "bar" => {
            st.cfg.bar.order = [Island::Pill, Island::Apps].into_iter().chain(Island::TOOLS).collect();
            return Some(None);
        }
        "home" => {
            st.cfg.home.tools = Island::TOOLS.to_vec();
            return Some(Some(What::Home));
        }
        "watch" => Island::Stopwatch,
        "sum" => {
            draft(st, ToolField::Sum, TextBox::new("12.5*4+(3-1)"));
            Island::Calculator
        }
        "notes" => Island::Notes,
        "book" => {
            st.tools.shelf = Shelf::Book("Work".into());
            Island::Notes
        }
        "deleted" => {
            st.tools.shelf = Shelf::Deleted;
            Island::Notes
        }
        "note" => {
            let n = st.tools.notes.list[0].clone();
            st.tools.note = Some(n.id);
            let mut t = TextBox::lines(&n.text);
            t.place(60, false);
            t.place(20, true);
            draft(st, ToolField::Note, t);
            Island::Notes
        }
        "habits" => {
            st.tools.habit = Some(st.tools.habits[1].id);
            draft(st, ToolField::HabitName, TextBox::new("Gym"));
            Island::Habits
        }
        "subs" => {
            st.tools.sub = Some(st.tools.subs[0].id);
            for (f, t) in [(ToolField::SubPrice, "9.99"), (ToolField::SubCurrency, "EUR"), (ToolField::SubDay, "15/05/26"), (ToolField::SubName, "Music")] {
                draft(st, f, TextBox::new(t));
            }
            Island::Subscriptions
        }
        "empty" => {
            st.tools = Tools::default();
            Island::Subscriptions
        }
        _ => return None,
    })))
}

const CELL: (f32, f32) = (74.0, 84.0);

pub(super) fn cursors(gfx: &smooth_compose::Gfx, st: &State, out: &str, scale: f32) -> windows::core::Result<()> {
    use crate::ui::{Ctx, Ui};
    use smooth_core::config::Pointer;
    use smooth_core::pointer::{Kind, GRID};
    use smooth_core::rect;
    let sets = &Pointer::ALL[1..];
    let (w, h) = (Kind::ALL.len() as f32 * CELL.0, sets.len() as f32 * CELL.1);
    let (px, py) = ((w * scale) as u32, (h * scale) as u32);
    let bgra = gfx.offscreen(px, py, scale, |p| {
        p.fill(p.area(), 0.0, st.pal.tint.0.alpha(1.0));
        for (y, set) in sets.iter().enumerate() {
            for (x, kind) in Kind::ALL.into_iter().enumerate() {
                let at = (x as f32 * CELL.0, y as f32 * CELL.1);
                crate::cursors::show(p, *set, kind, (at.0 + (CELL.0 - GRID) / 2.0, at.1 + 14.0), GRID, &st.pal);
                Ui::new(p, st, &st.pal, Ctx { apps: 0, monitor: 1, w, h, flat: true }).center(&format!("{kind:?}"), rect(at.0, at.1 + 54.0, CELL.0, 20.0), 12.0, 400, st.pal.text);
            }
        }
    })?;
    smooth_platform::image::save_png(std::path::Path::new(out), &smooth_platform::image::Pixels { w: px, h: py, bgra })
}
