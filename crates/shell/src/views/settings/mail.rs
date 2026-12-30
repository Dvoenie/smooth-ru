use super::*;
use crate::mail::{Do, MailField};
use crate::views::mail::status;
use smooth_core::mail::{provider_of, Wrong};
use smooth_platform::mail::Status;

pub(super) fn mailboxes(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Mail"));
    for a in &cfg.mail.accounts {
        let s = st.mail.boxes.get(&a.address).map_or(Status::Connecting, |b| b.status);
        l.button(&a.address, status(s), tr("Remove"), Act::Mail(Do::Remove(a.address.clone())));
        if st.mail.refused() == Some(&a.address) {
            l.field(tr("New app password"), &a.address, Field::Mail(MailField::Again), "");
            help(l, &a.address);
        }
    }
    if !cfg.mail.accounts.is_empty() {
        let on = cfg.bar.zone(Island::Mail).is_some();
        l.switch(tr("Show on the bar"), "", on, Act::Set(Rc::new(move |c| c.bar.put(Island::Mail, (!on).then_some(Zone::Middle)))));
        l.toggle(tr("Tell about new mail"), tr("Like a notification, with the sender and the subject"), cfg.mail.tell, |c| c.mail.tell ^= true);
    }
    let address = st.draft(Field::Mail(MailField::Address));
    l.field(tr("Add a mailbox"), tr("Read only, several in one list"), Field::Mail(MailField::Address), "name@example.com");
    let draft = st.mail_draft();
    if matches!(draft, Ok(_) | Err(Wrong::Server)) {
        if provider_of(address).is_none() {
            l.field(tr("Mail server"), "", Field::Mail(MailField::Server), "imap.example.com");
        }
        l.field(tr("App password"), "", Field::Mail(MailField::Password), "");
        l.note(tr("Mail programs need an app password: you make it for one program on the page of your provider, and it is not your usual password."));
        help(l, address);
        l.button(tr("Add the mailbox"), "", tr("Add"), Act::Mail(Do::Add));
    }
    l.note(tr("Outlook.com and Microsoft 365 do not work: Microsoft only lets in programs that are registered with it."));
    l.note(tr(super::MAIL_PRIVACY));
}
fn help(l: &mut List, address: &str) {
    if let Some(p) = provider_of(address) {
        l.button(p.name, tr("Make an app password there"), tr("Open"), Act::Url(p.help.into()));
    }
}
