use crate::install::exe;
use crate::jobs::{Link, Msg};
use crate::{guard, win};
use smooth_core::i18n::tr;
use smooth_core::release::{self, Memory, Release, LARGEST, REPO};
use smooth_core::store;
use smooth_platform::util::{sha256, thread};
use smooth_platform::web;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS};

const FIRST_ASIDE: u32 = 2;

pub enum Answer {
    Newest(Release),
    Nothing,
    Silence,
}

pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
fn new(exe: &Path) -> PathBuf {
    exe.with_extension("new.exe")
}
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}
pub fn clean(exe: &Path) {
    let _ = std::fs::remove_file(new(exe));
    let Some(files) = exe.parent().and_then(|d| std::fs::read_dir(d).ok()) else { return };
    for f in files.flatten().map(|f| f.path()).filter(|f| is_old(exe, f)) {
        let _ = std::fs::remove_file(f);
    }
}
fn aside(exe: &Path, n: u32) -> PathBuf {
    exe.with_extension(format!("old.{n}.exe"))
}
fn is_old(exe: &Path, file: &Path) -> bool {
    let same = |a: &Path| a.file_name().zip(file.file_name()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b));
    let number = file.file_stem().and_then(|s| Path::new(s).extension()).and_then(|n| n.to_str()?.parse().ok());
    same(&old(exe)) || number.is_some_and(|n| n >= FIRST_ASIDE && same(&aside(exe, n)))
}
pub fn free(exe: &Path, file: &Path) -> std::io::Result<Option<PathBuf>> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            let to = (FIRST_ASIDE..=u32::MAX).map(|n| aside(exe, n)).find(|f| !f.exists()).ok_or(e)?;
            std::fs::rename(file, &to).map(|_| Some(to))
        }
        _ => Ok(None),
    }
}

pub fn look(link: &Link) {
    let link = link.clone();
    thread("update", move || {
        link.send(Msg::Release(match web::get(&format!("https://api.github.com/repos/{REPO}/releases/latest")) {
            Ok(t) => release::read(&t).map_or(Answer::Nothing, Answer::Newest),
            Err(e) if web::missing(&e) => Answer::Nothing,
            Err(_) => Answer::Silence,
        }));
    });
}

pub enum Trouble {
    Network(String),
    Folder(String),
    Version(String),
}

pub fn fetch(link: &Link, r: Release) {
    let link = link.clone();
    thread("update", move || {
        let done = write(&exe(), &[]).and_then(|_| bytes(&link, &r).map_err(Trouble::Network)).and_then(|b| bring(&exe(), &b, &r));
        link.send(Msg::Brought(r.version, done));
    });
}
pub fn install(link: &Link, r: Release, trial: bool) {
    let link = link.clone();
    thread("update", move || link.send(Msg::Updated(swap(&exe(), &r, trial))));
}
fn bytes(link: &Link, r: &Release) -> Result<Vec<u8>, String> {
    let mut told = 0;
    let part = |n: usize| {
        let p = (n as u64 * 100 / r.size.max(1)).min(100);
        if p >= told + 2 {
            told = p;
            link.send(Msg::Fetched(p as f32 / 100.0));
        }
    };
    let b = web::fetch(&r.url, LARGEST as usize, part).map_err(|e| e.message())?;
    if b.len() as u64 != r.size || sha256(&b) != r.sum {
        return Err(tr("What arrived is not what was published").into());
    }
    Ok(b)
}

fn write(exe: &Path, bytes: &[u8]) -> Result<(), Trouble> {
    use std::io::Write;
    let done = free(exe, &new(exe)).and_then(|_| std::fs::File::create(new(exe))).and_then(|mut f| f.write_all(bytes).and_then(|_| f.sync_all()));
    done.map_err(|e| Trouble::Folder(format!("{} {e}", tr("Smooth cannot change its own file:"))))
}
fn bring(exe: &Path, bytes: &[u8], r: &Release) -> Result<(), Trouble> {
    write(exe, bytes)?;
    let new = new(exe);
    if says(&new).as_deref() != Some(&format!("{} {}", smooth_core::APP, r.version)) {
        let _ = std::fs::remove_file(&new);
        return Err(Trouble::Version(tr("The new version does not start on this computer").into()));
    }
    Ok(())
}
fn swap(exe: &Path, r: &Release, trial: bool) -> Result<(), String> {
    let (new, old) = (new(exe), old(exe));
    if std::fs::read(&new).map_or(true, |b| sha256(&b) != r.sum) {
        let _ = std::fs::remove_file(&new);
        return Err(tr("What arrived is not what was published").into());
    }
    let _ = free(exe, &old);
    let swapped = std::fs::rename(exe, &old).and_then(|_| std::fs::rename(&new, exe).inspect_err(|_| drop(std::fs::rename(&old, exe))));
    swapped.map_err(|e| format!("{} {e}", tr("Smooth cannot change its own file:")))?;
    let mut c = Command::new(&old);
    c.args(["--handover", &std::process::id().to_string(), &r.version.to_string()]).args(trial.then_some("--try"));
    c.creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn().map(drop).map_err(|e| {
        let _ = std::fs::rename(exe, &new);
        let _ = std::fs::rename(&old, exe);
        e.to_string()
    })
}
fn says(exe: &Path) -> Option<String> {
    let mut p = Command::new(exe).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    let end = wait(&mut p, Duration::from_secs(20));
    if end.is_none() {
        let _ = p.kill();
    }
    let out = p.wait_with_output().ok()?;
    end.filter(|ok| *ok).map(|_| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
fn wait(p: &mut Child, time: Duration) -> Option<bool> {
    let since = Instant::now();
    loop {
        if let Ok(Some(s)) = p.try_wait() {
            return Some(s.success());
        }
        if since.elapsed() > time {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn hand_over(pid: u32, version: &str, args: &[String]) {
    if !guard::ended(pid, Duration::from_secs(20)) {
        smooth_platform::wins::end(pid);
    }
    let me = exe();
    let exe = me.with_extension("").with_extension("exe");
    if exe == me {
        return;
    }
    let start = || Command::new(&exe).args(args).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    let ok = start().is_ok_and(|mut p| match wait(&mut p, Duration::from_secs(20)) {
        Some(ok) => ok,
        None if win::there() => true,
        None => {
            let _ = p.kill();
            false
        }
    });
    if ok {
        return;
    }
    let _ = free(&exe, &new(&exe));
    if std::fs::rename(&exe, new(&exe)).and_then(|_| std::fs::rename(&me, &exe)).is_ok() {
        let mut m: Memory = store::load(&memory_file());
        m.failed = version.into();
        let _ = store::save(&memory_file(), &m);
    }
    let _ = start();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_the_files() {
        let exe = Path::new(r"C:\Some.folder\smooth.exe");
        assert_eq!(new(exe), Path::new(r"C:\Some.folder\smooth.new.exe"));
        assert_eq!(old(exe).with_extension("").with_extension("exe"), exe);
    }
    fn folder(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("smooth-update-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("smooth.exe");
        std::fs::write(&exe, "the old one").unwrap();
        (dir, exe)
    }
    fn release(sum: String) -> Release {
        Release { version: release::Version(9, 9, 9), notes: vec![], url: String::new(), size: 0, sum, page: String::new() }
    }
    #[test]
    fn a_wrong_file_changes_nothing() {
        let (dir, exe) = folder("wrong");
        assert!(bring(&exe, b"not a program", &release(String::new())).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "the old one");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_file_that_changed_while_it_waited_is_not_installed() {
        let (dir, exe) = folder("changed");
        assert!(swap(&exe, &release(sha256(b"new")), false).is_err());
        std::fs::write(new(&exe), "something else").unwrap();
        assert!(swap(&exe, &release(sha256(b"new")), false).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "the old one");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
    fn busy(exe: &Path) -> Child {
        std::fs::copy(Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\sort.exe"), exe).unwrap();
        Command::new(exe).stdin(Stdio::piped()).stdout(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap()
    }
    fn end(mut p: Child) {
        p.kill().unwrap();
        p.wait().unwrap();
    }
    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }
    fn soon(ok: impl Fn() -> bool) -> bool {
        (0..100).any(|_| {
            let yes = ok();
            if !yes {
                std::thread::sleep(Duration::from_millis(50));
            }
            yes
        })
    }
    #[test]
    fn a_name_in_use_is_freed_and_the_leftovers_go_later() {
        let (dir, exe) = folder("busy");
        let foreign = ["other.old.exe", "smooth.old.02.exe", "smooth.old.1.exe", "smooth.old.2.txt", "smooth.old.x.exe", "smooth.older.exe"];
        for f in foreign {
            std::fs::write(dir.join(f), "").unwrap();
        }
        let first = busy(&exe);
        assert_eq!(free(&exe, &exe).unwrap(), Some(aside(&exe, 2)));
        assert!(!exe.exists());
        let second = busy(&exe);
        assert_eq!(free(&exe, &exe).unwrap(), Some(aside(&exe, 3)));
        assert_eq!(free(&exe, &exe).unwrap(), None);
        std::fs::write(old(&exe), "").unwrap();
        clean(&exe);
        assert!(aside(&exe, 2).exists() && aside(&exe, 3).exists() && !old(&exe).exists());
        end(first);
        end(second);
        assert!(soon(|| {
            clean(&exe);
            names(&dir) == foreign
        }));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn an_update_goes_through_while_older_copies_run() {
        let (dir, exe) = folder("agents");
        let (before, now) = (busy(&old(&exe)), busy(&exe));
        std::fs::write(new(&exe), "new").unwrap();
        assert_eq!(swap(&exe, &release(sha256(b"new")), false), Ok(()));
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(names(&dir), ["smooth.exe", "smooth.old.2.exe", "smooth.old.exe"]);
        end(before);
        end(now);
        assert!(soon(|| {
            clean(&exe);
            names(&dir) == ["smooth.exe"]
        }));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn everything_goes_back_when_nobody_can_watch_over_the_start() {
        let (dir, exe) = folder("back");
        std::fs::write(new(&exe), "new").unwrap();
        assert!(swap(&exe, &release(sha256(b"new")), false).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "the old one");
        assert_eq!(std::fs::read_to_string(new(&exe)).unwrap(), "new");
        assert!(!old(&exe).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
