use crate::mail::{MailField, Mailbox, Opened};
use crate::state::*;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::mail::{Account, Mail};
use smooth_platform::mail::Status;
use smooth_platform::util;

const TEXT: &str = "Hello Ada,\n\nthe prints are ready and look better than the last ones. You can pick them up at the front desk until six, or I bring them to the meeting tomorrow.\n\nTwo things are still open:\n- the size of the frame\n- who writes the text for the wall\n\nSee you\nOlek";

fn fill(st: &mut State) {
    let now = util::now();
    let mail = |uid, from: &str, subject: &str, words: &str, ago, seen| Mail {
        uid,
        from: from.into(),
        address: format!("{}@example.com", from.split(' ').next().unwrap_or("").to_lowercase()),
        subject: subject.into(),
        words: words.into(),
        at: now - ago,
        seen,
    };
    let own = |name: &str| Account::new(name, "imap.example.com").unwrap_or_default();
    st.cfg.mail.accounts = vec![own("ada@example.com"), own("studio@example.com")];
    st.mail.boxes.insert(
        "ada@example.com".into(),
        Mailbox {
            mails: vec![
                mail(3, "Olek Kowal", "The prints are ready", "Hello Ada, the prints are ready and look better than the last ones", 240, false),
                mail(2, "Library", "Two books are due on Friday", "You can extend them once more in your account", 90_000, true),
            ],
            unread: 1,
            status: Status::Here,
        },
    );
    st.mail.boxes.insert(
        "studio@example.com".into(),
        Mailbox {
            mails: vec![
                mail(9, "Zoe Marsh", "A very long subject about the plans for the exhibition in the small room next spring", "Could we move it by a week?", 4000, false),
                mail(8, "Print shop", "", "Your invoice is attached", 200_000, true),
            ],
            unread: 1,
            status: Status::Here,
        },
    );
}

pub fn pick(st: &mut State, name: &str) -> Option<What> {
    let name = name.strip_prefix("mail-")?;
    fill(st);
    Some(match name {
        "list" => What::Widget(Island::Mail),
        "none" => {
            (st.mail, st.cfg.mail) = Default::default();
            What::Widget(Island::Mail)
        }
        "trouble" => {
            for (b, s) in st.mail.boxes.values_mut().zip([Status::Refused, Status::Stranger]) {
                b.status = s;
            }
            What::Widget(Island::Mail)
        }
        "open" => {
            let key = ("ada@example.com".to_string(), 3);
            let mail = st.mail.boxes[&key.0].mails[0].clone();
            st.mail.open = Some(Opened { key, mail, text: Some(Some(TEXT.into())) });
            What::Widget(Island::Mail)
        }
        "island" => {
            st.cfg.bar.order.insert(1, Island::Mail);
            What::Island(Island::Mail)
        }
        "settings" => {
            st.mail.boxes.values_mut().take(1).for_each(|b| b.status = Status::Refused);
            for (f, t) in [(MailField::Address, "new@example.com"), (MailField::Again, "abcdefgh"), (MailField::Server, "imap.example.com")] {
                st.drafts.insert(Field::Mail(f), TextBox::new(t));
            }
            What::Settings(Page::Feeds)
        }
        _ => return None,
    })
}
