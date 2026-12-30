use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Town {
    pub name: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

impl Town {
    pub fn around(lat: f64, lon: f64) -> Town {
        let round = |v: f64| (v * 100.0).round() / 100.0;
        Town { name: String::new(), region: String::new(), lat: round(lat), lon: round(lon) }
    }
}

const BIG: u64 = 10_000;
const NEAR: f64 = 0.25;

#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub town: Town,
    rank: u8,
}

fn folded(s: &str) -> String {
    s.chars().map(crate::search::fold).collect()
}
fn region(parts: &[&str], name: &str) -> String {
    let mut v: Vec<&str> = vec![];
    for p in parts {
        if !p.is_empty() && *p != name && !v.contains(p) {
            v.push(p);
        }
    }
    v.join(", ")
}

pub fn towns(json: &str, query: &str) -> Vec<Find> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let query = folded(query.trim());
    let one = |t: &Value| {
        let s = |k: &str| t.get(k).and_then(Value::as_str).unwrap_or("");
        let (name, kind) = (s("name"), s("feature_code"));
        if !kind.is_empty() && !kind.starts_with("PPL") {
            return None;
        }
        let big = matches!(kind, "PPLC" | "PPLA" | "PPLA2") || t.get("population").and_then(Value::as_u64).is_some_and(|p| p >= BIG);
        let rank = if big && folded(name).starts_with(&query) { 0 } else { 2 };
        let within = if rank == 0 { "" } else { s("admin2") };
        Some(Find { town: Town { name: name.into(), region: region(&[within, s("admin1"), s("country")], ""), lat: t["latitude"].as_f64()?, lon: t["longitude"].as_f64()? }, rank })
    };
    v["results"].as_array().into_iter().flatten().filter_map(one).collect()
}
pub fn places(json: &str) -> Vec<Find> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let one = |f: &Value| {
        let s = |k: &str| f["properties"].get(k).and_then(Value::as_str).unwrap_or("");
        let rank = match (s("type"), s("osm_value")) {
            (_, "village" | "hamlet" | "suburb" | "quarter" | "neighbourhood") => 2,
            ("city", _) | (_, "borough") => 0,
            ("county", _) => 1,
            _ => 2,
        };
        let name = Some(s("name")).filter(|n| !n.is_empty())?;
        let at = f["geometry"]["coordinates"].as_array()?;
        Some(Find { town: Town { name: name.into(), region: region(&[s("city"), s("county"), s("state"), s("country")], name), lat: at.get(1)?.as_f64()?, lon: at.first()?.as_f64()? }, rank })
    };
    v["features"].as_array().into_iter().flatten().filter_map(one).collect()
}
pub fn sure(v: &[Find]) -> bool {
    v.iter().any(|f| f.rank == 0)
}
pub fn best(mut v: Vec<Find>) -> Vec<Town> {
    v.sort_by_key(|f| f.rank);
    let mut out: Vec<Town> = vec![];
    for t in v.into_iter().map(|f| f.town) {
        let same = |o: &Town| folded(&o.name) == folded(&t.name) && (o.lat - t.lat).abs() < NEAR && (o.lon - t.lon).abs() < NEAR;
        if !out.iter().any(same) {
            out.push(t);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

pub fn sky(code: i64) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        2 => Sky::Partly,
        45 | 48 => Sky::Fog,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95.. => Sky::Storm,
        _ => Sky::Cloudy,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hour {
    pub date: Date,
    pub hour: u8,
    pub temp: f32,
    pub sky: Sky,
    pub rain: f32,
    pub light: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub date: Date,
    pub low: f32,
    pub high: f32,
    pub sky: Sky,
    pub rain: f32,
    pub uv: Option<f32>,
    pub sun: Option<(i64, i64)>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub at: (Date, i64),
    pub temp: f32,
    pub feels: f32,
    pub wind: f32,
    pub humidity: f32,
    pub sky: Sky,
    pub day: bool,
    pub air: Option<[f32; 2]>,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
}
impl Weather {
    pub fn hours(&self, day: usize) -> Vec<&Hour> {
        let now = (self.at.0, (self.at.1 / 60) as u8);
        match self.days.get(day) {
            Some(d) if d.date > now.0 => self.hours.iter().filter(|h| h.date == d.date && h.hour > 0 && h.hour % 3 == 0).collect(),
            _ => self.hours.iter().filter(|h| (h.date, h.hour) >= now && h.hour % 2 == now.1 % 2).take(7).collect(),
        }
    }
    pub fn sun(&self) -> Option<(bool, i64)> {
        let mut days = self.days.iter().skip_while(|d| d.date < self.at.0);
        let (rise, set) = days.next()?.sun?;
        match self.at.1 {
            now if now < rise => Some((true, rise)),
            now if now < set => Some((false, set)),
            _ => Some((true, days.next()?.sun?.0)),
        }
    }
}

fn moment(v: &Value) -> Option<(Date, i64)> {
    let (day, time) = v.as_str()?.split_once('T')?;
    let (h, m) = time.split_once(':')?;
    let (h, m): (i64, i64) = (h.parse().ok()?, m.get(..2)?.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some((Date::parse(day)?, h * 60 + m))
}

pub fn weather(json: &str) -> Option<Weather> {
    let v: Value = serde_json::from_str(json).ok()?;
    let c = v.get("current")?;
    let f = |x: &Value| x.as_f64().unwrap_or(0.0) as f32;
    let (h, d) = (&v["hourly"], &v["daily"]);
    let hour = |(i, t): (usize, &Value)| {
        let (date, m) = moment(t)?;
        let (sky, light) = (sky(h["weather_code"][i].as_i64()?), h["is_day"][i].as_i64() != Some(0));
        let temp = h["temperature_2m"][i].as_f64()? as f32;
        Some(Hour { date, hour: (m / 60) as u8, temp, sky, rain: f(&h["precipitation_probability"][i]), light })
    };
    let day = |(i, t): (usize, &Value)| {
        let date = Date::parse(t.as_str()?)?;
        let sun = |k: &str| moment(&d[k][i]).filter(|s| s.0 == date).map(|s| s.1);
        Some(Day {
            date,
            low: f(&d["temperature_2m_min"][i]),
            high: f(&d["temperature_2m_max"][i]),
            sky: sky(d["weather_code"][i].as_i64()?),
            rain: f(&d["precipitation_probability_max"][i]),
            uv: d["uv_index_max"][i].as_f64().map(|x| x as f32),
            sun: sun("sunrise").zip(sun("sunset")).filter(|(rise, set)| rise < set),
        })
    };
    Some(Weather {
        at: moment(&c["time"])?,
        temp: c["temperature_2m"].as_f64()? as f32,
        feels: c["apparent_temperature"].as_f64()? as f32,
        wind: c["wind_speed_10m"].as_f64()? as f32,
        humidity: c["relative_humidity_2m"].as_f64()? as f32,
        sky: sky(c["weather_code"].as_i64()?),
        day: c["is_day"].as_i64() != Some(0),
        air: None,
        hours: h["time"].as_array()?.iter().enumerate().filter_map(hour).collect(),
        days: d["time"].as_array()?.iter().enumerate().filter_map(day).collect(),
    })
}

pub fn air(json: &str) -> Option<[f32; 2]> {
    let v: Value = serde_json::from_str(json).ok()?;
    let f = |k: &str| Some(v["current"][k].as_f64()? as f32);
    Some([f("european_aqi")?, f("us_aqi")?])
}
pub fn air_level(index: f32, american: bool) -> usize {
    let steps = if american { [50.0, 100.0, 150.0] } else { [40.0, 60.0, 80.0] };
    steps.iter().filter(|s| index > **s).count()
}

pub fn calendar(typed: &str) -> Option<String> {
    let (scheme, rest) = typed.trim().split_once("://")?;
    let secure = ["https", "webcal", "webcals"].iter().any(|s| scheme.eq_ignore_ascii_case(s));
    (secure && !rest.is_empty()).then(|| format!("https://{rest}"))
}

pub fn calendar_file(typed: &str) -> Option<String> {
    let raw = typed.trim().trim_matches('"');
    let there = |path: &str| {
        let path = Path::new(path);
        let ics = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ics"));
        (ics && path.is_file()).then(|| std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).to_string_lossy().into_owned())
    };
    match raw.strip_prefix("file:///") {
        Some(path) => there(&crate::toast::decode(path)).or_else(|| there(path)),
        None => there(raw),
    }
}

pub fn github_user(text: &str) -> &str {
    let path = text.split_once(['?', '#']).map_or(text, |(path, _)| path);
    path.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("")
}

pub fn contributions(html: &str) -> Vec<(Date, u8, u32)> {
    let attr = |tag: &str, k: &str| -> Option<String> {
        let s = tag.find(&format!("{k}=\""))? + k.len() + 2;
        Some(tag[s..].split('"').next()?.to_string())
    };
    let mut counts = std::collections::HashMap::new();
    for t in html.split("<tool-tip").skip(1) {
        let (Some(id), Some(text)) = (attr(t.split('>').next().unwrap_or(""), "for"), t.split('>').nth(1)) else { continue };
        let n = text.trim_start().split(' ').next().unwrap_or("").replace(',', "").parse::<u32>().unwrap_or(0);
        counts.insert(id, n);
    }
    let mut out: Vec<_> = html
        .split("<td")
        .skip(1)
        .filter_map(|t| {
            let tag = t.split('>').next()?;
            let date = Date::parse(&attr(tag, "data-date")?)?;
            let n = attr(tag, "id").and_then(|id| counts.get(&id).copied()).unwrap_or(0);
            Some((date, attr(tag, "data-level")?.parse().ok()?, n))
        })
        .collect();
    out.sort();
    out
}

pub fn vdf(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let mut rest = l.chars();
            let mut quoted = || {
                rest.find(|c| *c == '"')?;
                let mut s = String::new();
                loop {
                    match rest.next()? {
                        '"' => return Some(s),
                        '\\' => match rest.next()? {
                            c @ ('"' | '\\') => s.push(c),
                            c => s.extend(['\\', c]),
                        },
                        c => s.push(c),
                    }
                }
            };
            let k = quoted()?;
            let v = quoted()?;
            k.eq_ignore_ascii_case(key).then_some(v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_addresses() {
        for t in ["https://a.example/B.ics?k=C", "webcal://a.example/B.ics?k=C", "webcals://a.example/B.ics?k=C", "Webcal://a.example/B.ics?k=C", " HTTPS://a.example/B.ics?k=C "] {
            assert_eq!(calendar(t).as_deref(), Some("https://a.example/B.ics?k=C"), "{t}");
        }
        assert_eq!(calendar("https://a.example/?next=webcal://b").as_deref(), Some("https://a.example/?next=webcal://b"));
        for t in ["", "http://a.example/b.ics", "a.example/b.ics", "https://", "webcal:// ", "ftp://a.example"] {
            assert_eq!(calendar(t), None, "{t}");
        }
    }
    #[test]
    fn reads_local_calendar_files() {
        let path = std::env::temp_dir().join(format!("smooth-calendar-{}.ics", std::process::id()));
        std::fs::write(&path, "BEGIN:VCALENDAR\nEND:VCALENDAR\n").unwrap();
        let text = path.to_str().unwrap();
        let absolute = std::path::absolute(&path).unwrap();
        assert_eq!(calendar_file(text).as_deref(), absolute.to_str());
        assert_eq!(calendar_file(&format!("\"{text}\"")).as_deref(), absolute.to_str());
        assert_eq!(calendar_file(&format!("file:///{}", text.replace('\\', "/"))).as_deref(), absolute.to_str());
        assert_eq!(calendar_file("https://a.example/B.ics"), None);
        assert_eq!(calendar_file("missing.ics"), None);
        let _ = std::fs::remove_file(path);
    }
    #[test]
    fn links_to_calendar_files_may_be_escaped() {
        let dir = std::env::temp_dir().join(format!("smooth-calendar-links-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let link = |name: &str| format!("file:///{}/{name}", dir.to_str().unwrap().replace('\\', "/"));
        for (name, written) in [("Đà Nẵng #100%.ics", "%C4%90%C3%A0%20N%E1%BA%B5ng%20%23100%25.ics"), ("Work #1.ics", "Work #1.ics"), ("100%.ics", "100%.ics"), ("a%20b.ics", "a%20b.ics")] {
            std::fs::write(dir.join(name), "").unwrap();
            assert_eq!(calendar_file(&link(written)).map(std::path::PathBuf::from), Some(dir.join(name)), "{written}");
        }
        std::fs::write(dir.join("a b.ics"), "").unwrap();
        assert_eq!(calendar_file(&link("a%20b.ics")).map(std::path::PathBuf::from), Some(dir.join("a b.ics")));
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn picks_a_london() {
        let t = towns(
            r#"{"results":[{"name":"London","admin1":"England","country":"United Kingdom","latitude":51.5,"longitude":-0.1,"feature_code":"PPLC","population":8961989},{"name":"London","admin1":"Ontario","country":"Canada","latitude":42.9,"longitude":-81.2,"feature_code":"PPL","population":346765},{"name":"London Bridge","latitude":51.5,"longitude":-0.1,"feature_code":"BDG"}]}"#,
            "lond",
        );
        assert!(sure(&t));
        let t = best(t);
        assert_eq!((t.len(), t[1].region.as_str()), (2, "Ontario, Canada"));
        assert!(towns("{}", "x").is_empty() && towns("x", "").is_empty() && places("{}").is_empty() && places("x").is_empty());
    }
    #[test]
    fn a_district_comes_before_villages_of_that_name() {
        let small = towns(r#"{"results":[{"name":"Yunusemre","admin1":"Giresun","admin2":"Piraziz","country":"Türkiye","latitude":40.9,"longitude":38.1,"feature_code":"PPL"}]}"#, "yunusemre");
        assert!(!sure(&small));
        let more = places(
            r#"{"features":[
            {"properties":{"type":"district","osm_value":"village","name":"Yunusemre","city":"Mihalıççık","state":"Eskişehir","country":"Türkiye"},"geometry":{"coordinates":[31.48,39.70]}},
            {"properties":{"type":"county","osm_value":"county","name":"Yunusemre","state":"Manisa","country":"Türkiye"},"geometry":{"coordinates":[27.30,38.70]}},
            {"properties":{"type":"city","osm_value":"town","name":"Yunusemre","state":"Manisa","country":"Türkiye"},"geometry":{"coordinates":[27.40,38.62]}},
            {"properties":{"type":"city","osm_value":"town","name":""},"geometry":{"coordinates":[]}}]}"#,
        );
        let t = best(small.into_iter().chain(more).collect());
        assert_eq!(t.iter().map(|t| (t.region.as_str(), t.lat)).collect::<Vec<_>>(), [("Manisa, Türkiye", 38.62), ("Piraziz, Giresun, Türkiye", 40.9), ("Mihalıççık, Eskişehir, Türkiye", 39.7)]);
        assert!(sure(&towns(r#"{"results":[{"name":"Şehzadeler","latitude":1,"longitude":1,"feature_code":"PPLA2"}]}"#, "SEHZA")));
    }
    #[test]
    fn a_position_is_only_known_roughly() {
        let t = Town::around(38.614_024, 27.430_305);
        assert_eq!((t.lat, t.lon), (38.61, 27.43));
    }
    #[test]
    fn reads_weather() {
        let w = weather(
            r#"{"current":{"time":"2026-12-24T11:15","temperature_2m":5.1,"apparent_temperature":2.0,"wind_speed_10m":9,"relative_humidity_2m":80,"weather_code":61,"is_day":1},
          "hourly":{"time":["2026-12-24T10:00","2026-12-24T11:00","2026-12-24T12:00"],"temperature_2m":[4,5,6],"weather_code":[3,61,0],"precipitation_probability":[1,2,3]},
          "daily":{"time":["2026-12-24"],"temperature_2m_min":[1],"temperature_2m_max":[7],"weather_code":[95]}}"#,
        )
        .unwrap();
        assert_eq!((w.sky, w.hours(0)[0].hour, w.days[0].sky, w.sun()), (Sky::Rain, 11, Sky::Storm, None));
        assert!(weather("{}").is_none());
    }
    #[test]
    fn an_hour_without_a_temperature_is_left_out() {
        let data = r#"{"current":{"time":"2026-12-24T10:00","temperature_2m":0,"apparent_temperature":0,"wind_speed_10m":9,"relative_humidity_2m":80,"weather_code":61,"is_day":1},
          "hourly":{"time":["2026-12-24T10:00","2026-12-24T11:00","2026-12-24T12:00","2026-12-24T13:00"],"temperature_2m":[0,null,6],"weather_code":[3,61,0,3],"precipitation_probability":[1,2,3,4]},
          "daily":{"time":["2026-12-24"],"temperature_2m_min":[0],"temperature_2m_max":[7],"weather_code":[95]}}"#;
        let w = weather(data).unwrap();
        assert_eq!(w.hours.iter().map(|h| (h.hour, h.temp, h.rain)).collect::<Vec<_>>(), [(10, 0.0, 1.0), (12, 6.0, 3.0)]);
        assert_eq!(w.hours(0).iter().map(|h| h.hour).collect::<Vec<_>>(), [10, 12]);
    }
    fn week() -> Weather {
        let days: Vec<Date> = (24..31).map(|d| Date::new(2026, 12, d)).collect();
        let hours: Vec<String> = days.iter().flat_map(|d| (0..24).map(move |h| format!("{}T{h:02}:00", d.key()))).collect();
        let sun = |t: &str| days.iter().map(|d| format!("{}T{t}", d.key())).collect::<Vec<_>>();
        let data = serde_json::json!({
            "current": {"time": "2026-12-24T11:15", "weather_code": 0, "temperature_2m": 0, "apparent_temperature": 0, "wind_speed_10m": 0, "relative_humidity_2m": 80},
            "hourly": {"time": hours, "temperature_2m": vec![0; hours.len()], "weather_code": vec![0; hours.len()], "is_day": (0..hours.len()).map(|h| (8..16).contains(&(h % 24)) as u8).collect::<Vec<_>>()},
            "daily": {"time": days.iter().map(|d| d.key()).collect::<Vec<_>>(), "weather_code": vec![0; 7], "sunrise": sun("07:40"), "sunset": sun("15:29"), "uv_index_max": vec![0.4; 7]}
        });
        weather(&data.to_string()).unwrap()
    }
    #[test]
    fn every_day_has_its_hours() {
        let w = week();
        let of = |n| w.hours(n).iter().map(|h| (h.date.d, h.hour)).collect::<Vec<_>>();
        assert_eq!(of(0), [(24, 11), (24, 13), (24, 15), (24, 17), (24, 19), (24, 21), (24, 23)]);
        assert_eq!(of(6), [(30, 3), (30, 6), (30, 9), (30, 12), (30, 15), (30, 18), (30, 21)]);
        assert!(w.hours(0)[0].light && !w.hours(0)[3].light);
    }
    #[test]
    fn the_sun_rises_and_sets() {
        let mut w = week();
        assert_eq!(w.sun(), Some((false, 15 * 60 + 29)));
        w.at.1 = 60;
        assert_eq!(w.sun(), Some((true, 7 * 60 + 40)));
        w.at.1 = 23 * 60;
        assert_eq!(w.sun(), Some((true, 7 * 60 + 40)));
        w.days[1].sun = None;
        assert_eq!(w.sun(), None, "a night without an end");
    }
    #[test]
    fn air_by_two_indexes() {
        assert_eq!(air(r#"{"current":{"european_aqi":44,"us_aqi":63}}"#), Some([44.0, 63.0]));
        assert_eq!(air(r#"{"current":{"european_aqi":null,"us_aqi":63}}"#), None);
        assert_eq!([12.0, 44.0, 77.0, 130.0].map(|v| air_level(v, false)), [0, 1, 2, 3]);
        assert_eq!([12.0, 44.0, 77.0, 130.0].map(|v| air_level(v, true)), [0, 0, 1, 2]);
    }
    #[test]
    fn a_missing_observation_is_not_a_zero_reading() {
        let mut data = serde_json::json!({
            "current": {"time": "2026-12-24T11:15", "weather_code": 0, "temperature_2m": 0, "apparent_temperature": 0, "wind_speed_10m": 0, "relative_humidity_2m": 80},
            "hourly": {"time": []},
            "daily": {"time": []}
        });
        assert_eq!(weather(&data.to_string()).unwrap().temp, 0.0);
        for field in ["temperature_2m", "apparent_temperature", "wind_speed_10m", "relative_humidity_2m"] {
            let old = data["current"][field].take();
            assert!(weather(&data.to_string()).is_none(), "{field}");
            data["current"][field] = old;
        }
    }
    #[test]
    fn reads_github_user() {
        for input in ["ada", "@ada", "https://github.com/ada/", "https://github.com/ada?tab=repositories", "https://github.com/ada/#readme", "https://github.com/ada?tab=repositories&q=org/repo"] {
            assert_eq!(github_user(input), "ada", "{input}");
        }
    }
    #[test]
    fn reads_contributions() {
        let h = r#"<td data-date="2026-12-24" id="d-0-1" data-level="3" role="x"></td><td data-date="2026-12-23" id="d-0-0" data-level="0"></td>
          <tool-tip id="t1" for="d-0-1" x>13 contributions on December 24th.</tool-tip><tool-tip for="d-0-0">No contributions on December 23rd.</tool-tip>"#;
        assert_eq!(contributions(h), [(Date::new(2026, 12, 23), 0, 0), (Date::new(2026, 12, 24), 3, 13)]);
    }
    #[test]
    fn steam_names_may_have_quotes() {
        assert_eq!(vdf(r#""name" "The \"Best\" Game""#, "name"), [r#"The "Best" Game"#]);
        assert_eq!(vdf(r#""path" "D:\\Games""#, "path"), [r"D:\Games"]);
    }
    #[test]
    fn reads_steam() {
        assert_eq!(vdf("\"AppState\"\n{\n\t\"appid\"\t\t\"322170\"\n\t\"name\"\t\t\"Geometry Dash\"\n}", "name"), ["Geometry Dash"]);
    }
}
