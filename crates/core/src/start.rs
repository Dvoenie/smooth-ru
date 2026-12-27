//! Start tiles. The first member determines the position of a folder.
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
pub enum Pin {
    App(String),
    Folder(String, Vec<String>),
}

pub fn grouped(pins: Vec<String>, folders: &BTreeMap<String, String>, inside: Option<&str>, picking: bool) -> Vec<Pin> {
    let mut list = Vec::new();
    let mut positions = std::collections::HashMap::<&str, usize>::new();
    for id in pins {
        let name = folders.get(&id).map(String::as_str);
        if !picking && name == inside {
            list.push(Pin::App(id));
        } else if let Some(name) = name.filter(|_| picking || inside.is_none()) {
            let pos = *positions.entry(name).or_insert_with(|| {
                list.push(Pin::Folder(name.into(), Vec::new()));
                list.len() - 1
            });
            if let Pin::Folder(_, ids) = &mut list[pos] {
                ids.push(id);
            }
        }
    }
    list
}

/// Reorder the visible tiles without changing the order of other pins, including
/// interleaved members of a different folder. A cancelled or stale drop changes nothing.
pub fn move_folder(mut pins: Vec<String>, folders: &BTreeMap<String, String>, name: &str, to: usize) -> Option<Vec<String>> {
    let mut list = grouped(pins.clone(), folders, None, false);
    let from = list.iter().position(|p| matches!(p, Pin::Folder(n, _) if n == name))?;
    if from == to || to >= list.len() {
        return None;
    }
    let Pin::Folder(_, members) = list.remove(from) else { return None };
    pins.retain(|id| folders.get(id).is_none_or(|f| f != name));
    let at = match list.get(to) {
        Some(Pin::App(id)) => pins.iter().position(|p| p == id)?,
        Some(Pin::Folder(_, ids)) => pins.iter().position(|p| p == &ids[0])?,
        None => pins.len(),
    };
    pins.splice(at..at, members);
    Some(pins)
}

#[cfg(test)]
mod folder_tests {
    use super::*;
    #[test]
    fn folders_keep_pin_order_and_ignore_stale_entries() {
        let pins = || ["a", "b", "c"].map(String::from).to_vec();
        let folders = ["a", "c", "missing"].map(|id| (id.to_string(), "Игры".to_string())).into();
        let folder = || Pin::Folder("Игры".into(), vec!["a".into(), "c".into()]);
        assert_eq!(grouped(pins(), &folders, None, false), vec![folder(), Pin::App("b".into())]);
        assert_eq!(grouped(pins(), &folders, Some("Игры"), false), vec![Pin::App("a".into()), Pin::App("c".into())]);
        assert_eq!(grouped(pins(), &folders, None, true), vec![folder()]);
    }

    #[test]
    fn drag_preserves_members_and_interleaved_pins_across_multiple_folders() {
        let folders: BTreeMap<_, _> = [("a", "A"), ("b", "B"), ("c", "A"), ("d", "B")].map(|(id, n)| (id.into(), n.into())).into();
        let pins = || ["a", "b", "c", "x", "d", "y"].map(String::from).to_vec();
        let moved = |n, i| move_folder(pins(), &folders, n, i);
        assert_eq!(moved("A", 0), None);
        assert_eq!(moved("gone", 0), None);
        assert_eq!(moved("B", 4), None);
        assert_eq!(moved("B", 0).unwrap(), ["b", "d", "a", "c", "x", "y"]);
        assert_eq!(moved("A", 1).unwrap(), ["b", "a", "c", "x", "d", "y"]);
        assert_eq!(moved("A", 3).unwrap(), ["b", "x", "d", "y", "a", "c"]);
    }
}
