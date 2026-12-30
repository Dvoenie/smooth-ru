use crate::spaces::Stand;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "session.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub sign_in: i64,
    pub windows: Vec<Stand>,
}

#[derive(Debug, Default)]
pub struct Keeper {
    kept: Kept,
    sign_in: i64,
    held: bool,
}
impl Keeper {
    pub fn new(kept: Kept, sign_in: i64) -> Self {
        let held = sign_in != 0 && kept.sign_in != sign_in && !kept.windows.is_empty();
        Self { kept, sign_in, held }
    }
    pub fn held(&self) -> bool {
        self.held
    }
    pub fn kept(&self) -> &Kept {
        &self.kept
    }
    pub fn wanted(&self, except: &[String]) -> Vec<Stand> {
        self.kept.windows.iter().filter(|s| !except.contains(&s.app)).cloned().collect()
    }
    pub fn settle(&mut self) {
        self.held = false;
        self.kept.sign_in = self.sign_in;
    }
    pub fn learn(&mut self, windows: Vec<Stand>) -> bool {
        let now = Kept { sign_in: self.sign_in, windows };
        if self.held || self.sign_in == 0 || now == self.kept {
            return false;
        }
        self.kept = now;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stands(apps: &[&str]) -> Vec<Stand> {
        apps.iter().map(|a| Stand { app: a.to_string(), ..Default::default() }).collect()
    }
    fn kept(sign_in: i64, apps: &[&str]) -> Kept {
        Kept { sign_in, windows: stands(apps) }
    }
    #[test]
    fn only_a_new_sign_in_asks() {
        assert!(Keeper::new(kept(1, &["a"]), 2).held());
        assert!(!Keeper::new(kept(1, &["a"]), 1).held());
        assert!(!Keeper::new(kept(1, &[]), 2).held());
        assert!(!Keeper::new(kept(1, &["a"]), 0).held());
        assert!(!Keeper::new(Kept::default(), 2).held());
    }
    #[test]
    fn the_old_windows_stay_until_it_is_settled() {
        let mut k = Keeper::new(kept(1, &["a", "b"]), 2);
        assert!(!k.learn(vec![]));
        assert_eq!(k.wanted(&["b".into()]), stands(&["a"]));
        k.settle();
        assert_eq!(k.kept(), &kept(2, &["a", "b"]));
        assert!(k.learn(stands(&["c"])));
        assert_eq!(k.kept(), &kept(2, &["c"]));
        assert!(!k.learn(stands(&["c"])));
    }
    #[test]
    fn nothing_is_written_without_a_sign_in() {
        assert!(!Keeper::new(kept(1, &["a"]), 0).learn(vec![]));
    }
    #[test]
    fn the_file_survives_the_disk_and_older_versions() {
        let dir = std::env::temp_dir().join(format!("smooth-session-{}", std::process::id()));
        let path = dir.join(FILE);
        crate::store::save(&path, &kept(7, &["a"])).unwrap();
        assert_eq!(crate::store::load::<Kept>(&path), kept(7, &["a"]));
        std::fs::write(&path, r#"{"windows":[{"app":"a"}],"later":1}"#).unwrap();
        assert_eq!(crate::store::load::<Kept>(&path), kept(0, &["a"]));
        std::fs::write(&path, "{").unwrap();
        assert_eq!(crate::store::load::<Kept>(&path), Kept::default());
        let _ = std::fs::remove_dir_all(dir);
    }
}
