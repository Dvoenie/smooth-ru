use super::{length, num, percentage, secs, Money, Plan, Window};
use crate::date::DAY;
use serde_json::Value;

const MONTH: i64 = 30 * DAY;

#[derive(Clone, Debug, PartialEq)]
pub enum Report {
    Limits(Plan),
    Nothing,
}
fn report(id: &str, name: &str, windows: Vec<Window>, seen: i64) -> Report {
    match windows.is_empty() {
        true => Report::Nothing,
        false => Report::Limits(Plan { id: id.into(), name: name.into(), maker: name.into(), windows, seen, ..Default::default() }),
    }
}

pub fn codex_report(answer: &Value, seen: i64) -> Report {
    let plan = |l: &&Value| l.get("limitId").and_then(Value::as_str).is_none_or(|id| id.is_empty() || id == "codex");
    let Some(limits) = [answer.pointer("/rateLimitsByLimitId/codex"), answer.get("rateLimits")].into_iter().flatten().filter(|l| l.is_object()).find(plan) else { return Report::Nothing };
    let window = |k: &str, usual: i64| {
        let w = limits.get(k)?;
        Some(Window {
            used: percentage(w, &["usedPercent"])?.clamp(0.0, 100.0),
            resets_at: num(w, &["resetsAt"]).map_or(0, secs),
            length: num(w, &["windowDurationMins"]).filter(|m| *m > 0.0).map_or(usual, |m| length(Some(m))),
            ..Default::default()
        })
    };
    let spending = || {
        let l = limits.get("individualLimit")?;
        let most = num(l, &["limit"])?;
        let used = if most > 0.0 { num(l, &["used"])? / most * 100.0 } else { 100.0 };
        let unit = if l.get("unit").and_then(Value::as_str) == Some("usd") { "USD" } else { "credits" };
        Some(Window { used: used.clamp(0.0, 100.0) as f32, resets_at: num(l, &["resetsAt"]).map_or(0, secs), length: MONTH, worth: Money::new(most, unit), ..Default::default() })
    };
    let windows = [window("primary", 5 * 3600), window("secondary", 7 * DAY), spending()];
    report("codex", "Codex", windows.into_iter().flatten().collect(), seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(used: f32, resets_at: i64, length: i64) -> Window {
        Window { used, resets_at, length, ..Default::default() }
    }
    #[test]
    fn reads_what_codex_answers() {
        let of = |t: &str| codex_report(&serde_json::from_str(t).unwrap(), 9);
        let limits =
            r#"{"limitId":"codex","primary":{"usedPercent":19,"windowDurationMins":300,"resetsAt":700},"secondary":{"usedPercent":3,"windowDurationMins":null,"resetsAt":null},"credits":null}"#;
        let model = r#"{"limitId":"codex_other","primary":{"usedPercent":99}}"#;
        let Report::Limits(p) = of(&format!(r#"{{"rateLimits":{model},"rateLimitsByLimitId":{{"codex":{limits},"codex_other":{model}}}}}"#)) else { panic!() };
        assert_eq!((p.id.as_str(), p.seen, &p.windows[..]), ("codex", 9, &[win(19.0, 700, 18000), win(3.0, 0, 7 * DAY)][..]));
        assert_eq!(of(&format!(r#"{{"rateLimits":{limits}}}"#)), Report::Limits(p));
        for none in ["null", "{}", r#"{"rateLimits":{"primary":null,"secondary":null}}"#, &format!(r#"{{"rateLimits":{model}}}"#)] {
            assert_eq!(of(none), Report::Nothing, "{none}");
        }
    }
    #[test]
    fn codex_can_have_a_limit_on_spending() {
        let of = |l: &str| codex_report(&serde_json::from_str(&format!(r#"{{"rateLimits":{{"primary":null,"individualLimit":{l}}}}}"#)).unwrap(), 0);
        let Report::Limits(p) = of(r#"{"unit":"usd","used":"12.50","limit":"50","remainingPercent":75,"resetsAt":900}"#) else { panic!() };
        assert_eq!(p.windows, [Window { worth: Money::new(50.0, "USD"), ..win(25.0, 900, MONTH) }]);
        assert_eq!(of(r#"{"unit":"usd","used":"12.50","limit":"unlimited","remainingPercent":100}"#), Report::Nothing);
        let Report::Limits(p) = of(r#"{"used":"1","limit":"0"}"#) else { panic!() };
        assert_eq!(p.windows[0].used, 100.0, "none at all is none left");
    }
}
