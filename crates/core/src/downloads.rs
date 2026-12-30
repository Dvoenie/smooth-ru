const UNFINISHED: [&str; 7] = [".crdownload", ".part", ".partial", ".opdownload", ".download", ".!ut", ".!qb"];

fn unfinished(name: &str) -> bool {
    let name = name.to_lowercase();
    UNFINISHED.iter().any(|e| name.ends_with(e)) || name.ends_with(".tmp")
}
pub fn starts_something(name: &str) -> bool {
    const PROGRAMS: &str = "exe com scr pif cpl msc msi msp msix msixbundle appx appxbundle appinstaller application \
        bat cmd ps1 psm1 vbs vbe js jse wsf wsh ws wsc sct hta chm jar jnlp py pyw ahk xll reg inf diagcab rdp iso img vhd vhdx";
    ends_with(name, PROGRAMS) || points_elsewhere(name)
}
pub fn points_elsewhere(name: &str) -> bool {
    ends_with(name, "lnk url website scf library-ms search-ms searchconnector-ms appref-ms settingcontent-ms")
}
fn ends_with(name: &str, any: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, end)| any.split_whitespace().any(|p| p == end.trim_end().to_lowercase()))
}
pub fn complete(from: &str, to: &str) -> bool {
    unfinished(from) && !unfinished(to) && !from.starts_with(crate::share::PART)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn programs_are_not_opened_by_a_click() {
        assert!(["setup.exe", "photo.jpg.SCR", "tool.PS1", "game.url", "disk.iso"].iter().all(|n| starts_something(n)));
        assert!(["report.pdf", "exe", "notes.exe.txt", "archive.zip"].iter().all(|n| !starts_something(n)));
    }
    #[test]
    fn shortcuts_bring_an_icon_from_anywhere() {
        assert!(["game.url", "Photos.LNK", "share.scf ", "files.searchConnector-ms"].iter().all(|n| points_elsewhere(n) && starts_something(n)));
        assert!(["setup.exe", "photo.jpg", "lnk", "a.lnk.txt"].iter().all(|n| !points_elsewhere(n)));
    }
    #[test]
    fn complete_when_it_gets_its_name() {
        assert!(complete("Unconfirmed 482913.crdownload", "report.pdf"));
        assert!(complete("setup.x7Kd.exe.part", "setup.exe"));
        assert!(!complete("Unconfirmed 482913.crdownload", "report.pdf.crdownload"), "still on its way");
        assert!(!complete("report.pdf", "report (old).pdf"), "somebody tidies up");
        assert!(!complete("~WRL0001.tmp", "~WRL0002.tmp"));
        assert!(!complete(&crate::share::part("0123456789abcdef", 1), "photo.jpg"), "told by the one who received it");
    }
}
