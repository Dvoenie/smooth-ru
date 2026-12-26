//! "Dentist tomorrow 3pm" / "Dentysta jutro 15:30" → a title, a day and maybe a time.
use crate::date::Date;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub day: Date,
    /// Minutes after midnight. `None` means a thing to do, not an appointment.
    pub minutes: Option<i64>,
}

const DAYS: [&[&str]; 7] = [
    &["monday", "mon", "пн", "понедельник", "poniedziałek", "poniedzialek", "pon"],
    &["tuesday", "tue", "вт", "вторник", "wtorek", "wt"],
    &["wednesday", "wed", "ср", "среда", "среду", "środa", "środę", "sroda", "srode", "śr"],
    &["thursday", "thu", "чт", "четверг", "czwartek", "czw"],
    &["friday", "fri", "пт", "пятница", "пятницу", "piątek", "piatek", "pt"],
    &["saturday", "sat", "сб", "суббота", "субботу", "sobota", "sobotę", "sobote", "sob"],
    &["sunday", "sun", "вс", "воскресенье", "niedziela", "niedzielę", "niedziele", "nd"],
];

fn time(tok: &str) -> Option<i64> {
    let t = tok.to_lowercase();
    let (body, pm) = if let Some(b) = t.strip_suffix("pm") {
        (b.to_string(), Some(true))
    } else if let Some(b) = t.strip_suffix("am") {
        (b.to_string(), Some(false))
    } else {
        (t, None)
    };
    let (h, m) = match body.split_once([':', '.']) {
        Some((h, m)) if m.len() == 2 => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?),
        Some(_) => return None,
        None if pm.is_some() => (body.parse().ok()?, 0),
        None => return None,
    };
    let h = match pm {
        Some(p) if (1..=12).contains(&h) => h % 12 + if p { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

pub fn parse(text: &str, today: Date) -> Option<Entry> {
    let mut day = today;
    let mut minutes = None;
    let mut words: Vec<&str> = Vec::new();
    let toks: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    while i < toks.len() {
        let raw = toks[i];
        let low = raw.trim_matches([',', ';']).to_lowercase();
        i += 1;
        if minutes.is_none() {
            // "3 pm"
            if let Some(next) = toks.get(i).map(|t| t.to_lowercase()).filter(|t| t == "pm" || t == "am") {
                if let Some(m) = time(&format!("{low}{next}")) {
                    minutes = Some(m);
                    i += 1;
                    drop_joiner(&mut words);
                    continue;
                }
            }
            if let Some(m) = time(&low) {
                minutes = Some(m);
                drop_joiner(&mut words);
                continue;
            }
        }
        if day == today {
            let hit = match low.as_str() {
                "сегодня" | "today" | "dzisiaj" | "dziś" | "dzis" => Some(today),
                "завтра" | "tomorrow" | "jutro" => Some(today.add(1)),
                "послезавтра" | "pojutrze" => Some(today.add(2)),
                _ => DAYS.iter().position(|n| n.contains(&low.as_str())).map(|wd| {
                    let ahead = (wd as i64 - today.weekday() as i64).rem_euclid(7);
                    today.add(if ahead == 0 { 7 } else { ahead })
                }),
            };
            if let Some(d) = hit {
                day = d;
                drop_joiner(&mut words);
                continue;
            }
        }
        words.push(raw);
    }
    let title = words.join(" ").trim_matches([',', ' ']).to_string();
    (!title.is_empty()).then_some(Entry { title, day, minutes })
}

fn drop_joiner(words: &mut Vec<&str>) {
    if words.last().is_some_and(|w| ["at", "on", "o", "w", "we", "na", "в", "во", "на", "по", "@"].contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
}

pub fn alarm(text: &str) -> Option<(i64, u8, String)> {
    use crate::alarm::{WEEK, WEEKEND, WORKDAYS};
    let toks: Vec<&str> = text.split_whitespace().collect();
    let (mut at, mut days, mut words) = (None, 0u8, Vec::<&str>::new());
    let mut i = 0;
    while i < toks.len() {
        let low = toks[i].trim_matches([',', ';']).to_lowercase();
        let next = toks.get(i + 1).map(|t| t.trim_matches([',', ';']).to_lowercase()).unwrap_or_default();
        i += 1;
        if at.is_none() {
            let half = ["am", "pm"].contains(&next.as_str()).then(|| time(&format!("{low}{next}"))).flatten();
            let bare = || low.parse::<i64>().ok().filter(|h| i == 1 && (0..24).contains(h)).map(|h| h * 60);
            if let Some(m) = half.or_else(|| time(&low)).or_else(bare) {
                i += half.is_some() as usize;
                at = Some(m);
                drop_joiner(&mut words);
                continue;
            }
        }
        let several = match low.as_str() {
            "ежедневно" | "daily" | "everyday" | "codziennie" => Some(WEEK),
            "каждый" if next == "день" => {
                i += 1;
                Some(WEEK)
            }
            "every" if next == "day" => {
                i += 1;
                Some(WEEK)
            }
            "будни" | "будням" | "weekdays" | "workdays" | "robocze" => Some(WORKDAYS),
            "выходные" | "выходным" | "weekends" | "weekend" | "weekendy" => Some(WEEKEND),
            "every" | "dni" => Some(0),
            _ => DAYS.iter().position(|n| n.contains(&low.as_str()) || low.strip_suffix('s').is_some_and(|l| n.contains(&l))).map(|d| 1 << d),
        };
        match several {
            Some(d) => {
                days |= d;
                drop_joiner(&mut words);
            }
            None => words.push(toks[i - 1]),
        }
    }
    Some((at?, days, words.join(" ").trim_matches([',', ' ']).to_string()))
}

pub fn until(text: &str, now: i64) -> Option<i64> {
    let low = text.trim().to_lowercase();
    let body = ["в ", "через ", "at ", "in ", "o ", "za "].iter().find_map(|j| low.strip_prefix(j)).unwrap_or(&low).trim();
    match time(&body.replace(' ', "")) {
        Some(m) => {
            let at = Date::of(now).at(m);
            Some(if at > now { at - now } else { at + DAY_MAX - now })
        }
        None => duration(body),
    }
}

/// `25`, `10m`, `1h 30m`, `90s`, `1:30` → seconds.
pub fn duration(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase();
    if let Ok(m) = t.parse::<i64>() {
        return (1..=1440).contains(&m).then(|| m * 60);
    }
    if let Some((m, s)) = t.split_once(':') {
        let v = m.trim().parse::<i64>().ok()?.checked_mul(60)?.checked_add(s.trim().parse().ok()?)?;
        return (v > 0 && v <= DAY_MAX).then_some(v);
    }
    let (mut total, mut num) = (0i64, String::new());
    let mut unit = String::new();
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() && unit.is_empty() {
            return Some(());
        }
        let k = match unit.as_str() {
            "ч" | "час" | "часа" | "часов" | "h" | "hr" | "hour" | "hours" | "godz" | "g" => 3600,
            "м" | "мин" | "минута" | "минуты" | "минут" | "m" | "min" | "mins" | "minutes" | "minut" => 60,
            "с" | "сек" | "секунда" | "секунды" | "секунд" | "s" | "sec" | "secs" | "sek" => 1,
            _ => return None,
        };
        let secs = (num.replace(',', ".").parse::<f64>().ok()? * k as f64).round();
        if !(0.0..=DAY_MAX as f64).contains(&secs) {
            return None;
        }
        total = total.checked_add(secs as i64)?;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in t.chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if matches!(c, '.' | ',') && !num.is_empty() && unit.is_empty() {
            // "1.5h", or "2,5 min" the way it is written in Polish.
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        }
    }
    flush(&mut num, &mut unit)?;
    (total > 0 && total <= DAY_MAX).then_some(total)
}
const DAY_MAX: i64 = 86_400;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn russian_examples() {
        let d = Date::new(2026, 12, 24);
        assert_eq!(parse("Встреча завтра в 12:30", d), Some(Entry { title: "Встреча".into(), day: d.add(1), minutes: Some(750) }));
        assert_eq!(duration("1 ч 30 мин"), Some(5400));
        assert_eq!(alarm("7:30 по будням спортзал"), Some((450, crate::alarm::WORKDAYS, "спортзал".into())));
    }
    #[test]
    fn understands() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("Dentist 3pm"), Some(("Dentist".into(), t, Some(900))));
        assert_eq!(p("Dentist at 3 pm tomorrow"), Some(("Dentist".into(), t.add(1), Some(900))));
        assert_eq!(p("Dentysta jutro o 15:30"), Some(("Dentysta".into(), t.add(1), Some(930))));
        assert_eq!(p("Call Sam on Friday"), Some(("Call Sam".into(), t.add(1), None)));
        assert_eq!(p("Obiad w czwartek 12.00"), Some(("Obiad".into(), t.add(7), Some(720))));
        assert_eq!(p("Buy 2 tickets"), Some(("Buy 2 tickets".into(), t, None)));
        assert_eq!(p("15:00"), None);
        assert_eq!(p("  "), None);
    }
    #[test]
    fn alarms() {
        use crate::alarm::{WEEK, WEEKEND, WORKDAYS};
        let a = |s: &str| alarm(s);
        let yes = |m: i64, d: u8, l: &str| Some((m, d, l.to_string()));
        assert_eq!(a("7:30"), yes(450, 0, ""));
        assert_eq!(a("7"), yes(420, 0, ""));
        assert_eq!(a("7 pm take pills"), yes(1140, 0, "take pills"));
        assert_eq!(a("Gym at 6:15 weekdays"), yes(375, WORKDAYS, "Gym"));
        assert_eq!(a("9:00 every day vitamins"), yes(540, WEEK, "vitamins"));
        assert_eq!(a("10:00 on weekends"), yes(600, WEEKEND, ""));
        assert_eq!(a("8:00 mon, wed and"), yes(480, 0b101, "and"));
        assert_eq!(a("8:00 every Friday"), yes(480, 1 << 4, ""));
        assert_eq!(a("7:00 w dni robocze"), yes(420, WORKDAYS, ""));
        assert_eq!((a("gym"), a(""), a("25:00")), (None, None, None));
    }
    #[test]
    fn a_moment_or_a_while() {
        let now = Date::new(2026, 12, 24).at(23 * 60);
        assert_eq!(until("23:30", now), Some(1800));
        assert_eq!(until("at 1:00", now), Some(7200));
        assert_eq!(until("11:30 pm", now), Some(1800));
        assert_eq!(until("in 45 min", now), Some(2700));
        assert_eq!(until("45", now), Some(2700));
        assert_eq!(until("1h 30m", now), Some(5400));
        assert_eq!(until("23:00", now), Some(86_400));
        assert_eq!((until("later", now), until("", now)), (None, None));
    }
    #[test]
    fn durations() {
        for (s, v) in [
            ("25", 1500),
            ("10m", 600),
            ("1h 30m", 5400),
            ("1h30", 0),
            ("90s", 90),
            ("1:30", 90),
            ("5 min", 300),
            ("0", 0),
            ("abc", 0),
            ("99999999999999999999h", 0),
            ("1.5h", 5400),
            ("2,5 min", 150),
            ("0.5 h 10m", 2400),
            ("1..5h", 0),
            ("1.5", 0),
        ] {
            assert_eq!(duration(s).unwrap_or(0), v, "{s}");
        }
    }
}
