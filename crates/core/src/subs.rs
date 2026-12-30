use crate::alarm::Remind;
use crate::date::Date;
use crate::store::next;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MINUTES: i64 = 24 * 60;
const MORNING: i64 = 9 * 60;
const SIGNS: [(&str, &str); 9] = [("€", "EUR"), ("$", "USD"), ("£", "GBP"), ("₺", "TRY"), ("zł", "PLN"), ("¥", "JPY"), ("₽", "RUB"), ("₩", "KRW"), ("Kč", "CZK")];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sub {
    #[serde(skip, default = "next")]
    pub id: u64,
    pub name: String,
    pub cents: i64,
    pub currency: String,
    pub yearly: bool,
    pub since: Date,
    pub remind: Option<i64>,
}
impl Default for Sub {
    fn default() -> Self {
        Self { id: next(), name: String::new(), cents: 0, currency: String::new(), yearly: false, since: Date::default(), remind: None }
    }
}

impl Sub {
    pub fn renews(&self, today: Date) -> Date {
        let step = if self.yearly { 12 } else { 1 };
        let gap = (today.y - self.since.y) * 12 + today.m as i32 - self.since.m as i32;
        let mut n = gap.div_euclid(step).max(0) * step;
        while self.since.add_months(n) < today {
            n += step;
        }
        self.since.add_months(n)
    }
    pub fn reminder(&self) -> Remind {
        self.remind.map_or(Remind::Never, |days| Remind::Before(days * MINUTES - MORNING))
    }
}

pub fn per_month(all: &[Sub]) -> BTreeMap<&str, i64> {
    let mut sums = BTreeMap::new();
    for s in all {
        *sums.entry(s.currency.as_str()).or_insert(0) += s.cents * if s.yearly { 1 } else { 12 };
    }
    sums.values_mut().for_each(|v| *v = (*v + 6) / 12);
    sums
}

pub fn price(text: &str) -> Option<i64> {
    const MOST: i64 = 1_000_000_000;
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let (whole, part) = match t.rfind(['.', ',']).filter(|i| t.len() - i <= 3) {
        Some(i) => (&t[..i], &t[i + 1..]),
        None => (t.as_str(), ""),
    };
    let whole = whole.replace(['.', ','], "");
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    if whole.is_empty() || !digits(&whole) || !digits(part) {
        return None;
    }
    let cents = whole.parse::<i64>().ok()?.checked_mul(100)? + format!("{part:0<2}").parse::<i64>().ok()?;
    (cents <= MOST).then_some(cents)
}
pub fn show(cents: i64, comma: bool) -> String {
    format!("{}{}{:02}", cents / 100, if comma { ',' } else { '.' }, cents % 100)
}
pub fn currency(text: &str) -> Option<String> {
    let t = text.trim();
    if let Some((_, code)) = SIGNS.iter().find(|s| s.0 == t) {
        return Some(code.to_string());
    }
    (t.len() == 3 && t.chars().all(|c| c.is_ascii_alphabetic())).then(|| t.to_uppercase())
}

pub fn parse(text: &str, usual: &str) -> Option<(String, i64, String)> {
    let mut words: Vec<String> = vec![];
    for w in text.split_whitespace() {
        let split = w.char_indices().find(|(i, c)| *i > 0 && c.is_ascii_digit() != w.starts_with(|c: char| c.is_ascii_digit()) && !matches!(c, '.' | ',')).map(|x| x.0);
        match split.map(|i| w.split_at(i)) {
            Some((a, b)) if price(a).is_some() && currency(b).is_some() => words.extend([a.into(), b.into()]),
            Some((a, b)) if SIGNS.iter().any(|s| s.0 == a) && price(b).is_some() => words.extend([b.into(), currency(a)?]),
            _ => words.push(w.into()),
        }
    }
    let at = words.iter().rposition(|w| price(w).is_some())?;
    let cents = price(&words[at])?;
    words.remove(at);
    let found = words.get(at).and_then(|w| currency(w)).inspect(|_| {
        words.remove(at);
    });
    let name = words.join(" ");
    (!name.is_empty()).then(|| (name, cents, found.unwrap_or_else(|| usual.into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renewals() {
        let d = Date::new;
        let s = |since, yearly| Sub { since, yearly, ..Default::default() };
        let month = s(d(2026, 10, 31), false);
        assert_eq!(month.renews(d(2026, 10, 1)), d(2026, 10, 31));
        assert_eq!(month.renews(d(2026, 11, 1)), d(2026, 11, 30));
        assert_eq!(month.renews(d(2026, 12, 1)), d(2026, 12, 31), "a short month does not move it for good");
        assert_eq!(month.renews(d(2027, 2, 28)), d(2027, 2, 28));
        assert_eq!(month.renews(d(2027, 3, 1)), d(2027, 3, 31));
        let year = s(d(2024, 2, 29), true);
        assert_eq!(year.renews(d(2026, 3, 1)), d(2027, 2, 28));
        assert_eq!(year.renews(d(2028, 1, 1)), d(2028, 2, 29));
        assert_eq!(s(d(2030, 5, 5), true).renews(d(2026, 1, 1)), d(2030, 5, 5));
    }
    #[test]
    fn reminded_in_the_morning() {
        let day = Date::new(2027, 1, 10);
        let at = |remind| Sub { remind, ..Default::default() }.reminder().at(day.at(0), 10);
        assert_eq!((at(None), at(Some(0)), at(Some(3))), (None, Some(day.at(540)), Some(day.add(-3).at(540))));
    }
    #[test]
    fn sums() {
        let s = |cents, currency: &str, yearly| Sub { cents, currency: currency.into(), yearly, ..Default::default() };
        let all = [s(999, "EUR", false), s(1000, "EUR", true), s(1000, "EUR", true), s(500, "TRY", false)];
        assert_eq!(per_month(&all).into_iter().collect::<Vec<_>>(), [("EUR", 1166), ("TRY", 500)]);
    }
    #[test]
    fn prices_as_people_write_them() {
        assert_eq!(
            ["9.99", "9,9", "1.299", "1,299.50", "12", "1 299,00", "x", "9.", ""].map(price),
            [Some(999), Some(990), Some(129_900), Some(129_950), Some(1200), Some(129_900), None, Some(900), None]
        );
        assert_eq!((show(1205, false), show(5, true)), ("12.05".into(), "0,05".into()));
        let p = |s: &str| parse(s, "TRY");
        let is = |n: &str, c: i64, x: &str| Some((n.to_string(), c, x.to_string()));
        assert_eq!(p("Music 9.99"), is("Music", 999, "TRY"));
        assert_eq!(p("HBO Max 9,99 eur"), is("HBO Max", 999, "EUR"));
        assert_eq!(p("Channel 5 €4.50"), is("Channel 5", 450, "EUR"));
        assert_eq!(p("Cloud 20zł"), is("Cloud", 2000, "PLN"));
        assert_eq!((p("Music"), p("9.99"), p("")), (None, None, None));
    }
}
