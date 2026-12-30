use super::*;

pub(super) fn page(l: &mut List) {
    let st = l.ui.st;
    let c = &st.cfg.alerts;
    l.section(tr("Calls on this computer"));
    l.toggle(tr("Show calls"), tr("App, time and a button for the microphone"), c.calls, |c| c.alerts.calls ^= true);
    if !c.calls {
        return;
    }
    l.note(tr("A listed app that uses the microphone counts as a call. The button mutes the microphone in Windows, for all programs. Calls are answered in the app itself."));
    for app in &c.call_apps {
        let gone = app.clone();
        l.button(&smooth_platform::util::file_stem(app), "", tr("Remove"), Act::Set(Rc::new(move |c| c.alerts.call_apps.retain(|a| *a != gone))));
    }
    l.field(tr("Add an app"), tr("The name of its program, then Enter"), Field::CallApp, "app.exe");
}
