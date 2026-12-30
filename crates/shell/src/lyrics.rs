use crate::app::{file, App, Tick};
use crate::jobs::{Link, Msg};
use crate::state::What;
use crate::views::{player, topic};
use smooth_core::lyrics::{self, passed, Line, Song, TRIES};
use smooth_core::store;
use smooth_platform::media::Track;
use smooth_platform::util::{now, sha256, thread};
use smooth_platform::web;
use std::path::Path;

const SETTLED: u64 = 900;
const AFTER_FAILURE: u64 = 60_000;
const JUST_AFTER: u64 = 5;

#[derive(Default)]
pub struct Lyrics {
    pub song: Option<Song>,
    pub lines: Option<Vec<Line>>,
    pub tries: u8,
    pub failed: bool,
}
fn song(t: &Track) -> Option<Song> {
    Song::of(&t.title, &t.artist, &t.album, t.duration)
}
impl Lyrics {
    pub fn lines_of(&self, t: &Track) -> Option<&[Line]> {
        self.lines.as_deref().filter(|_| self.song == song(t))
    }
    fn due(&self, wanted: &Song, played: u64) -> Option<u64> {
        let known = self.song.as_ref().filter(|s| s.same_name(wanted));
        match known {
            None => Some(SETTLED.saturating_sub(played)),
            Some(s) if s == wanted && !self.failed || self.tries >= TRIES => None,
            Some(_) => Some(AFTER_FAILURE),
        }
    }
}

impl App {
    pub fn lyrics_look(&mut self) {
        self.cancel(Tick::Line);
        let home = &self.st.cfg.home;
        let here = match self.panel() {
            Some(What::Home) => home.media && !self.st.music_alone(),
            Some(What::Widget(smooth_core::config::Island::Music)) => true,
            _ => false,
        };
        let on = home.lyrics && here;
        let track = self.st.track.as_ref().filter(|_| on);
        let due = track.and_then(|t| self.st.lyrics.due(&song(t)?, (t.now() * 1000.0) as u64));
        let next = player::verse(&self.st).zip(track).filter(|(_, t)| t.playing).and_then(|(lines, t)| {
            let at = t.now() + player::AHEAD;
            Some(((lines.get(passed(lines, at))?.at - at) * 1000.0) as u64 + JUST_AFTER)
        });
        match due {
            Some(ms) => self.after(Tick::Lyrics, ms),
            None => self.cancel(Tick::Lyrics),
        }
        if let Some(ms) = next {
            self.after(Tick::Line, ms);
        }
    }
    pub fn lyrics_ask(&mut self) {
        let Some(song) = self.st.track.as_ref().and_then(song) else { return };
        let l = &mut self.st.lyrics;
        let again = l.song.as_ref().is_some_and(|s| s.same_name(&song));
        *l = Lyrics { song: Some(song.clone()), tries: if again { l.tries + 1 } else { 1 }, ..Default::default() };
        look_up(&self.link, song);
        self.dirty |= topic::MEDIA;
    }
    pub fn lyrics_came(&mut self, song: Song, lines: Option<Vec<Line>>) {
        let l = &mut self.st.lyrics;
        if l.song.as_ref() == Some(&song) {
            l.failed = lines.is_none();
            l.lines = lines;
            self.dirty |= topic::MEDIA;
        }
    }
}

fn look_up(link: &Link, song: Song) {
    let link = link.clone();
    thread("lyrics", move || {
        let dir = file(lyrics::FOLDER);
        let name = sha256(song.key().as_bytes());
        let kept = dir.join(format!("{name}.lrc"));
        let text = known(&kept).or_else(|| {
            let found = fetch(&song)?;
            if !name.is_empty() && store::write_atomic(&kept, found.as_bytes()).is_ok() {
                thin_out(&dir, lyrics::KEPT);
            }
            Some(found)
        });
        link.send(Msg::Lyrics(song, text.map(|t| lyrics::read(&t))));
    });
}
fn known(kept: &Path) -> Option<String> {
    let text = store::peek(kept).ok()?;
    let written = std::fs::metadata(kept).and_then(|m| m.modified()).ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    (!text.is_empty() || now() - written < lyrics::ASK_AGAIN).then_some(text)
}
fn fetch(song: &Song) -> Option<String> {
    match web::get(&song.exact()) {
        Ok(j) => {
            if let Some(l) = lyrics::exact(&j) {
                return Some(l);
            }
        }
        Err(e) if web::missing(&e) => {}
        Err(_) => return None,
    }
    let j = web::get(&song.search()).ok()?;
    Some(lyrics::closest(&j, song.length).or_else(|| lyrics::untimed(&j, song.length)).unwrap_or_default())
}
fn thin_out(dir: &Path, most: usize) {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut all: Vec<_> = all.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path()))).collect();
    all.sort();
    let extra = all.len().saturating_sub(most);
    all.iter().take(extra).for_each(|f| drop(std::fs::remove_file(&f.1)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_is_not_asked_for_again_and_again() {
        let s = |album: &str| Song::of("Title", "Artist", album, 200.0).unwrap();
        let mut l = Lyrics::default();
        assert_eq!((l.due(&s(""), 0), l.due(&s(""), 60_000)), (Some(SETTLED), Some(0)));
        l = Lyrics { song: Some(s("")), tries: 1, ..Default::default() };
        assert_eq!(l.due(&s(""), 0), None);
        assert_eq!(l.due(&s("Late"), 0), Some(AFTER_FAILURE));
        l.failed = true;
        assert_eq!(l.due(&s(""), 0), Some(AFTER_FAILURE));
        l.tries = TRIES;
        assert_eq!((l.due(&s(""), 0), l.due(&s("Late"), 0)), (None, None));
        assert_eq!(l.due(&Song { title: "Next".into(), ..s("") }, 0), Some(SETTLED));
    }
    #[test]
    fn the_folder_keeps_the_newest_and_an_empty_file_means_nobody_has_them() {
        let dir = std::env::temp_dir().join(format!("smooth-lyrics-{}", std::process::id()));
        for i in 0..5 {
            store::write_atomic(&dir.join(format!("{i}.lrc")), if i == 4 { b"" } else { b"[00:01.00]a" }).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        thin_out(&dir, 2);
        assert_eq!([0, 2, 3, 4].map(|i| known(&dir.join(format!("{i}.lrc"))).map(|t| t.len())), [None, None, Some(11), Some(0)]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
