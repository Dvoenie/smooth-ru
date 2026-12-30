use crate::scroll::{file_name, is};

pub const APPS: [&str; 11] =
    ["ms-teams.exe", "Teams.exe", "Discord.exe", "WhatsApp.exe", "WhatsApp.Root.exe", "Zoom.exe", "Slack.exe", "Signal.exe", "Telegram.exe", "Viber.exe", "CiscoCollabHost.exe"];
const SHORTEST: usize = 4;

fn stem(app: &str) -> String {
    let name = file_name(app).to_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).into()
}
fn packed(app: &str, package: &str) -> bool {
    let stem = stem(app);
    let name = package.split('_').next().unwrap_or("").to_lowercase();
    stem.len() >= SHORTEST && name.split('.').any(|part| part.starts_with(&stem))
}

pub fn calling(apps: &[String], programs: &[String], packages: &[String]) -> Option<String> {
    let listed = |fits: fn(&str, &str) -> bool, used: &[String]| used.iter().find(|u| apps.iter().any(|a| fits(a, u))).cloned();
    listed(is, programs).or_else(|| listed(packed, packages))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_apps_are_in_a_call() {
        let apps = APPS.map(String::from);
        let of = |programs: &[&str], packages: &[&str]| calling(&apps, &programs.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &packages.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&[r"C:\Apps\obs64.exe", r"C:\Apps\discord.EXE"], &[]).as_deref(), Some(r"C:\Apps\discord.EXE"));
        assert_eq!(of(&[r"C:\Edge\msedgewebview2.exe"], &["5319275A.WhatsAppDesktop_cv1g1gvanyjgm"]).as_deref(), Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm"));
        assert_eq!(of(&[r"C:\Apps\obs64.exe", r"C:\Discord.exe\recorder.exe"], &["Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe"]), None);
        assert_eq!(calling(&[], &["Discord.exe".into()], &[]), None);
        assert_eq!(calling(&[String::new()], &["Discord.exe".into()], &["Any.App_x".into()]), None);
    }
}
