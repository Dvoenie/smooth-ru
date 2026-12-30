use super::*;
use smooth_core::config::LaunchKey;

pub(super) fn section(l: &mut List) {
    let st = l.ui.st;
    let c = &st.cfg.search;
    l.section(tr("Launcher"));
    l.pick(
        tr("Opens with"),
        tr("Apps, files and commands from one field in the middle of the screen"),
        picks!(c.launcher, search.launcher; tr("Off") => LaunchKey::Off, "Alt+Space" => LaunchKey::AltSpace, "Ctrl+Space" => LaunchKey::CtrlSpace),
    );
    if c.launcher == LaunchKey::Off {
        return;
    }
    if smooth_platform::keys::taken(c.launcher == LaunchKey::AltSpace) {
        l.note(tr("Another program uses this shortcut too. While Smooth runs, it opens the launcher."));
    }
    l.button(tr("Launcher"), "", tr("Open"), Act::Open(What::Launcher));
    l.note(tr("“> ipconfig” runs a command in a terminal, with Ctrl+Enter as administrator, and ↑ brings back earlier ones. They are kept on this PC. Names and paths such as “regedit” or “%appdata%” open too. In games the shortcut is off."));
    if c.launcher != LaunchKey::CtrlSpace {
        return;
    }
    l.section(tr("Programs that keep Ctrl+Space"));
    for app in &c.launcher_except {
        let gone = app.clone();
        l.button(&smooth_platform::util::file_stem(app), app, tr("Remove"), Act::Set(Rc::new(move |c| c.search.launcher_except.retain(|a| *a != gone))));
    }
    l.field(tr("Add an app"), tr("The name of its program, then Enter"), Field::BusyApp, "app.exe");
}
