const NAME_MOST: usize = 180;
const END_MOST: usize = 32;

pub fn hidden(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}
fn reserved(stem: &str) -> bool {
    let s = stem.trim_end().to_uppercase();
    let numbered = |p: &str| s.strip_prefix(p).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c)));
    matches!(s.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || numbered("COM") || numbered("LPT")
}
fn split(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    }
}

pub fn file_name(s: &str) -> String {
    let last = s.rsplit(['/', '\\']).next().unwrap_or("");
    let clean: String = last.chars().filter(|c| !hidden(*c)).map(|c| if "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    let clean = clean.trim().trim_end_matches(['.', ' ']);
    let (stem, end) = split(clean);
    let end: String = if end.chars().count() > END_MOST { String::new() } else { end.into() };
    let stem: String = stem.chars().take(NAME_MOST - end.chars().count()).collect();
    let mark = if stem.is_empty() || reserved(stem.split('.').next().unwrap_or("")) { "_" } else { "" };
    format!("{mark}{stem}{end}").trim_end_matches(['.', ' ']).to_string()
}

pub fn numbered(name: &str, n: usize) -> String {
    let (stem, end) = split(name);
    if n == 0 {
        name.into()
    } else {
        format!("{stem} ({n}){end}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_files_stay_in_their_folder() {
        for (from, to) in [
            ("photo.jpg", "photo.jpg"),
            ("../../a.txt", "a.txt"),
            ("C:\\Windows\\b.exe", "b.exe"),
            ("a.txt:hidden", "a.txt_hidden"),
            ("..", "_"),
            ("", "_"),
            ("con", "_con"),
            ("NUL.tar.gz", "_NUL.tar.gz"),
            ("com¹.txt", "_com¹.txt"),
            ("a. . .", "a"),
            ("gpj\u{202e}.exe", "gpj.exe"),
            (".env", ".env"),
            ("a\0b\n.txt", "ab.txt"),
        ] {
            assert_eq!(file_name(from), to, "{from:?}");
        }
        assert!(file_name(&format!("{}.txt", "ż".repeat(5000))).ends_with("ż.txt"));
        assert!(file_name(&"a.b".repeat(5000)).chars().count() <= NAME_MOST + 1);
        assert_eq!([numbered("a.tar.gz", 0), numbered("a.txt", 2), numbered(".env", 1)], ["a.tar.gz", "a (2).txt", ".env (1)"]);
    }
}
