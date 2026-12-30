use crate::share::Arrived;
use crate::state::*;
use smooth_core::config::{Island, Trusted};
use smooth_platform::share::{Device, Kind, Load, Move, Offer};

fn device(id: &str, name: &str, model: &str, kind: Kind) -> Device {
    Device { id: id.into(), name: name.into(), model: model.into(), kind }
}
fn near() -> [Device; 3] {
    [device("a", "Pixel 9", "Google Pixel", Kind::Phone), device("b", "Studio PC", "Smooth", Kind::Computer), device("c", "Quick Lemon", "", Kind::Web)]
}

pub fn ask(st: &mut State) {
    let [from, ..] = near();
    let files = vec![("beach.jpg".into(), 2_400_000), ("harbour.jpg".into(), 1_900_000), ("plan.pdf".into(), 310_000)];
    st.share.asks = vec![(Offer { id: 1, from, proven: true, files, text: None }, true)];
}

pub fn pick(st: &mut State, name: &str) -> Option<What> {
    let mode = name.strip_prefix("share")?;
    st.cfg.share.on = true;
    st.cfg.share.trusted = vec![Trusted { id: "b".into(), name: "Studio PC".into() }];
    st.share.near = near().into();
    match mode {
        "" => {
            st.share.open = Some("b".into());
            let late = |name: &str, from: &str, path: &str| Arrived { name: name.into(), from: from.into(), opens: path.into(), shows: path.into() };
            st.share.lately = vec![late("beach.jpg", "Pixel 9", r"C:\Windows\Web\Wallpaper\Windows\img0.jpg"), late("Holiday", "Studio PC", r"C:\Windows\Web")];
        }
        "-empty" => st.share.near.clear(),
        "-off" => st.cfg.share.on = false,
        "-moving" => {
            let [with, ..] = near();
            st.share.moves = vec![Move { id: 2, out: true, with, name: "A very long name of a film from the summer.mp4".into(), file: 1, files: 3, done: 64, all: 100 }];
        }
        "-chosen" => st.share.held = Some(Load::Files(vec!["a".into(), "b".into(), "c".into()])),
        "-asked" => ask(st),
        "-pin" => {
            st.share.pin = Some(("a".into(), Load::Text(String::new())));
            st.share.open = Some("a".into());
        }
        "-island" => {
            pick(st, "share-moving")?;
            st.cfg.bar.order.insert(1, Island::Share);
            return Some(What::Island(Island::Share));
        }
        "-settings" => {
            st.cfg.phone.on = false;
            st.cfg.bar.order.insert(1, Island::Share);
            return Some(What::Settings(Page::Phone));
        }
        _ => return None,
    }
    Some(What::Widget(Island::Share))
}
