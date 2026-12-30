use crate::search::encode;
use serde::Deserialize;

pub const FOLDER: &str = "lyrics";
pub const KEPT: usize = 300;
pub const ASK_AGAIN: i64 = 14 * 86400;
pub const TRIES: u8 = 3;
const SONG: std::ops::RangeInclusive<i64> = 30..=1200;
const NEAR: f64 = 3.0;
const SERVICE: &str = "https://lrclib.net/api";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub at: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub length: i64,
}
impl Song {
    pub fn of(title: &str, artist: &str, album: &str, length: f64) -> Option<Song> {
        let s = Song { title: title.trim().into(), artist: artist.trim().into(), album: album.trim().into(), length: length.round() as i64 };
        (!s.title.is_empty() && !s.artist.is_empty() && SONG.contains(&s.length)).then_some(s)
    }
    pub fn same_name(&self, o: &Song) -> bool {
        (&self.title, &self.artist) == (&o.title, &o.artist)
    }
    pub fn key(&self) -> String {
        [&self.title, &self.artist, &self.album, &self.length.to_string()].map(|s| s.to_lowercase()).join("\n")
    }
    fn names(&self) -> String {
        format!("track_name={}&artist_name={}", encode(&self.title), encode(&self.artist))
    }
    pub fn exact(&self) -> String {
        let album = if self.album.is_empty() { String::new() } else { format!("&album_name={}", encode(&self.album)) };
        format!("{SERVICE}/get?{}{album}&duration={}", self.names(), self.length)
    }
    pub fn search(&self) -> String {
        format!("{SERVICE}/search?{}", self.names())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    duration: Option<f64>,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}
impl Entry {
    fn timed(self) -> Option<String> {
        self.synced_lyrics.filter(|l| !parse(l).is_empty())
    }
    fn untimed(self) -> Option<String> {
        self.plain_lyrics.filter(|l| !l.trim().is_empty())
    }
}
pub fn exact(json: &str) -> Option<String> {
    serde_json::from_str::<Entry>(json).ok()?.timed()
}
fn near(json: &str, length: i64) -> Option<Vec<Entry>> {
    let off = |e: &Entry| e.duration.map_or(f64::MAX, |d| (d - length as f64).abs());
    let mut all: Vec<Entry> = serde_json::from_str(json).ok()?;
    all.retain(|e| off(e) <= NEAR);
    all.sort_by(|a, b| off(a).total_cmp(&off(b)));
    Some(all)
}
pub fn closest(json: &str, length: i64) -> Option<String> {
    near(json, length)?.into_iter().find_map(Entry::timed)
}
pub fn untimed(json: &str, length: i64) -> Option<String> {
    near(json, length)?.into_iter().find_map(Entry::untimed)
}

fn number(s: &str) -> Option<f64> {
    (!s.is_empty() && s.len() <= 6 && s.starts_with(|c: char| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_digit() || c == '.')).then(|| s.parse().ok())?
}
fn time(tag: &str) -> Option<f64> {
    let (min, rest) = tag.trim().split_once(':')?;
    Some(number(min)? * 60.0 + number(&rest.replacen(':', ".", 1))?)
}
fn offset(tag: &str) -> Option<f64> {
    let (name, v) = tag.split_once(':')?;
    let ms: i32 = v.trim().parse().ok().filter(|_| name.trim().eq_ignore_ascii_case("offset"))?;
    Some(f64::from(ms) / 1000.0)
}
fn without_words(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some((before, after)) = rest.split_once('<') {
        out.push_str(before);
        rest = match after.split_once('>') {
            Some((tag, after)) if time(tag).is_some() => after,
            _ => {
                out.push('<');
                after
            }
        };
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse(lrc: &str) -> Vec<Line> {
    let mut sooner = 0.0;
    let mut out = vec![];
    for line in lrc.trim_start_matches('\u{feff}').lines() {
        let (mut rest, mut times) = (line.trim(), vec![]);
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(t) = time(tag) {
                times.push(t);
            } else if let Some(o) = offset(tag) {
                sooner = o;
            } else {
                break;
            }
            rest = after.trim_start();
        }
        if !times.is_empty() {
            let text = without_words(rest);
            out.extend(times.into_iter().map(|at| Line { at, text: text.clone() }));
        }
    }
    out.iter_mut().for_each(|l| l.at = (l.at - sooner).max(0.0));
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

pub fn read(text: &str) -> Vec<Line> {
    let timed = parse(text);
    if timed.is_empty() {
        text.trim().lines().map(|l| Line { at: 0.0, text: l.trim().into() }).collect()
    } else {
        timed
    }
}
pub fn timed(lines: &[Line]) -> bool {
    lines.last().is_some_and(|l| l.at > 0.0)
}

pub fn passed(lines: &[Line], at: f64) -> usize {
    lines.partition_point(|l| l.at <= at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &str) -> Vec<(f64, String)> {
        parse(s).into_iter().map(|l| (l.at, l.text)).collect()
    }
    #[test]
    fn a_line_can_be_sung_more_than_once() {
        let l = read("[ar:Somebody]\n[00:20.00][00:05.50]Again\n[00:10]Once\n[01:02:25]Late");
        assert_eq!(l, [(5.5, "Again".into()), (10.0, "Once".into()), (20.0, "Again".into()), (62.25, "Late".into())]);
    }
    #[test]
    fn the_offset_moves_every_line_and_none_before_the_start() {
        assert_eq!(read("[00:01.00]a\n[offset:+1500]\n[00:03.00]b"), [(0.0, "a".into()), (1.5, "b".into())]);
        assert_eq!(read("[Offset: -500]\n[00:03.00]b"), [(3.5, "b".into())]);
        assert_eq!(read("[offset:soon]\n[00:03.00]b"), [(3.0, "b".into())]);
    }
    #[test]
    fn broken_lines_are_left_out() {
        let l = read("\u{feff}[00:01.00]good\r\n[00:0x.00]bad\n[00:02.00 bad\n[]\n[:]\n[nan:inf]bad\n[99999999999:00]bad\nplain\n[00:04.00]\n[00:05.00] <00:05.10> two <00:05.90> words < 3");
        assert_eq!(l, [(1.0, "good".into()), (4.0, String::new()), (5.0, "two words < 3".into())]);
    }
    #[test]
    fn text_without_times_has_no_lines_to_follow() {
        assert!(parse("First\nSecond\n").is_empty() && parse("").is_empty());
        assert_eq!(exact(r#"{"duration":100.0,"plainLyrics":"First","syncedLyrics":null}"#), None);
        assert_eq!(exact(r#"{"duration":100.0,"syncedLyrics":"First"}"#), None);
        assert_eq!(untimed(r#"[{"duration":100.0,"plainLyrics":" "},{"duration":101.0,"plainLyrics":"First"}]"#, 100).as_deref(), Some("First"));
        let l = super::read("First\n\nSecond\n");
        assert!(l.len() == 3 && !timed(&l) && timed(&parse("[00:02.00]a")) && super::read("").is_empty());
    }
    #[test]
    fn a_line_counts_from_its_first_moment() {
        let l = parse("[00:02.00]a\n[00:04.00]b");
        assert_eq!([0.0, 2.0, 3.9, 4.0, 99.0].map(|t| passed(&l, t)), [0, 1, 1, 2, 2]);
    }
    #[test]
    fn the_nearest_length_with_times_is_taken() {
        let j = r#"[{"duration":200.0,"syncedLyrics":"[00:01.00]far"},{"duration":181.0,"syncedLyrics":null},
            {"duration":182.0,"syncedLyrics":"[00:01.00]near"},{"syncedLyrics":"[00:01.00]unknown"}]"#;
        assert_eq!(closest(j, 180).as_deref(), Some("[00:01.00]near"));
        assert_eq!(closest(j, 300), None);
        assert_eq!(closest("not json", 180), None);
    }
    #[test]
    fn only_songs_are_asked_for_and_with_nothing_but_their_names() {
        assert!(Song::of("Clip", "", "", 200.0).is_none() && Song::of("Film", "Studio", "", 6000.0).is_none() && Song::of("Live", "Radio", "", 0.0).is_none());
        let s = Song::of("A & B", "Ż", "", 180.4).unwrap();
        assert_eq!(s.exact(), "https://lrclib.net/api/get?track_name=A%20%26%20B&artist_name=%C5%BB&duration=180");
        assert_eq!(Song { album: "C".into(), ..s }.exact(), "https://lrclib.net/api/get?track_name=A%20%26%20B&artist_name=%C5%BB&album_name=C&duration=180");
    }
}
