use super::*;
use crate::phone::Do;
use crate::share;
use smooth_platform::phone::Phone;

pub(super) fn devices(l: &mut List) {
    sharing(l);
    l.section(tr("Phone"));
    phones(l);
}

fn phones(l: &mut List) {
    let st = l.ui.st;
    let on = st.cfg.phone.on;
    l.toggle(tr("Connect a phone"), tr("With the free app KDE Connect on an Android phone in the same network"), on, |c| c.phone.on ^= true);
    if !on {
        return;
    }
    if st.phone.failed {
        return l.note(tr("The connection could not start. Switch it off and on again."));
    }
    let (own, near): (Vec<_>, Vec<_>) = st.phone.all.iter().partition(|p| p.paired);
    for p in own {
        paired(l, p);
    }
    l.section(tr("Nearby"));
    if near.is_empty() {
        l.row(tr("Looking for phones…"), tr("Open KDE Connect on the phone"), 0.0);
    }
    for p in near {
        stranger(l, p);
    }
    l.note(tr("If Windows asks, allow Smooth on private networks, or it will not find the phone."));
    l.note(tr("KDE Connect on the phone asks for what it needs: notifications, and for calls also the phone and the call list. Sound always stays on the phone."));
}

fn sharing(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Send files"));
    l.toggle(tr("Send and receive files"), tr("With PCs that have Smooth, and all devices with the free app LocalSend in the same network"), cfg.share.on, Config::switch_share);
    if !cfg.share.on {
        return;
    }
    if st.share.failed {
        return l.note(tr("The connection could not start. Switch it off and on again."));
    }
    let on = cfg.bar.zone(Island::Share).is_some();
    l.switch(tr("Show on the bar"), "", on, Act::Set(Rc::new(move |c| c.bar.put(Island::Share, (!on).then_some(Zone::Middle)))));
    l.field(tr("Name of this PC"), tr("Other devices see it"), Field::Share(share::ShareField::Name), &share::own_name());
    for t in &cfg.share.trusted {
        l.button(&t.name, tr("Its files arrive without a question"), tr("Remove"), Act::Share(share::Do::Trust(t.id.clone(), false)));
    }
    l.note(tr("If Windows asks, allow Smooth on private networks, or it will not find other devices."));
}

fn paired(l: &mut List, p: &Phone) {
    let act = |f: fn(String) -> Do| Act::Phone(f(p.id.clone()));
    l.section(&p.name);
    l.button(if p.here { tr("Connected") } else { tr("Not connected") }, "", tr("Forget"), act(Do::Forget));
    if p.here {
        l.button(tr("Send a file"), tr("Files from the phone go to Downloads"), tr("Choose"), act(Do::File));
        l.button(tr("Send what was copied"), tr("Text only, ready to paste on the phone"), tr("Send"), act(Do::Clip));
        l.button(tr("Find the phone"), tr("It rings until you stop it on the phone"), tr("Ring"), act(Do::Ring));
    }
}

fn stranger(l: &mut List, p: &Phone) {
    let act = |f: fn(String) -> Do| Act::Phone(f(p.id.clone()));
    let Some(key) = &p.key else { return l.button(&p.name, "", tr("Pair"), act(Do::Pair)) };
    let sub = tr("The phone must show the same key: {}").replace("{}", key);
    if !p.wanted {
        return l.button(&p.name, &sub, tr("Cancel"), act(Do::Refuse));
    }
    let buttons = [(tr("Pair"), Kind::Primary, Do::Accept as fn(String) -> Do), (tr("Decline"), Kind::Normal, Do::Refuse)];
    let widths = buttons.map(|b| l.ui.p.measure(b.0, 13.0, 600) + 32.0);
    let Some(mut q) = l.row(&p.name, &sub, widths.iter().sum::<f32>() + 8.0) else { return };
    for ((label, kind, f), w) in buttons.into_iter().zip(widths) {
        l.ui.button(q.cut_right(w).center(w, 32.0), None, label, kind, act(f)).detail = p.name.clone();
        q.cut_right(8.0);
    }
}
