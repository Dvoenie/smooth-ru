use crate::state::Page;
use smooth_core::config::*;

pub fn reset(page: Option<Page>, cfg: &Config) -> Config {
    let mut c = cfg.clone();
    let usual = Config::default();
    let Some(page) = page else {
        return Page::ALL.into_iter().fold(c, |c, p| reset(Some(p), &c));
    };
    match page {
        Page::General => {
            let g = c.general;
            c.general = General { name: g.name, welcomed: g.welcomed, win_key: g.win_key, alt_tab: g.alt_tab, media_keys: g.media_keys, clips_key: g.clips_key, updates: g.updates, ..usual.general };
            c.games.step_aside = usual.games.step_aside;
        }
        Page::Look => c.look = usual.look,
        Page::Bar => {
            let b = c.bar;
            c.bar = Bar { pins: b.pins, hidden_apps: b.hidden_apps, icons: b.icons, start_pins: b.start_pins, start_folders: b.start_folders, zapret_files: b.zapret_files, ..usual.bar };
        }
        Page::Scroll => c.scroll = Scroll { own: c.scroll.own, ..usual.scroll },
        Page::Home => c.home = Home { agents: c.home.agents, ..usual.home },
        Page::Search => c.search = usual.search,
        Page::Alerts => c.alerts = usual.alerts,
        Page::Keys => {
            let (g, u) = (&mut c.general, usual.general);
            (g.win_key, g.alt_tab, g.media_keys, g.clips_key) = (u.win_key, u.alt_tab, u.media_keys, u.clips_key);
        }
        Page::Ai => {
            c.ai = Ai { sources: c.ai.sources, accounts: c.ai.accounts, ..usual.ai };
            if !usual.bar.order.contains(&Island::Ai) {
                c.bar.show(Island::Ai, false);
            }
        }
        Page::Feeds => c.weather = WeatherCfg { town: c.weather.town, ..usual.weather },
        Page::Privacy => (c.feeds.clipboard, c.home.agents) = (usual.feeds.clipboard, usual.home.agents),
        Page::About => c.general.updates = usual.general.updates,
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::feeds::Town;

    fn personal() -> Config {
        let mut c = Config::default();
        c.general.name = "Ada".into();
        c.general.welcomed = true;
        c.bar.pins = Some(vec!["a".into()]);
        c.bar.start_pins = Some(vec!["b".into()]);
        c.bar.icons.insert("a".into(), "a.png".into());
        c.bar.hidden_apps = vec!["c".into()];
        c.weather.town = Some(Town { name: "Oslo".into(), region: "NO".into(), lat: 59.9, lon: 10.7 });
        c.feeds.calendars = vec!["https://example.com/a.ics".into()];
        c.feeds.github = "ada".into();
        c.ai.sources = vec!["limits.json".into()];
        c.ai.accounts.insert("x".into(), Seat::Hidden);
        c.games.exes = vec!["game.exe".into()];
        c.scroll.own.insert("app.exe".into(), Feel { reverse: true, ..Feel::default() });
        c
    }
    fn changed() -> Config {
        let own = personal();
        Config {
            general: General {
                language: "pl".into(),
                size: Size::Larger,
                replace_taskbar: false,
                win_key: false,
                alt_tab: false,
                media_keys: false,
                clips_key: false,
                clock: Clock::H12,
                date: DateStyle::MonthDay,
                week_starts_monday: false,
                updates: false,
                ..own.general
            },
            look: Look {
                theme: Theme::Dark,
                glass: Glass::Liquid,
                tint: 0.4,
                blur: 0.0,
                bend: 2.0,
                fringe: 0.5,
                flex: 1.5,
                accent: "#ffffff".into(),
                font: "Arial".into(),
                style: MotionStyle::Calm,
                speed: MotionSpeed::Snappy,
                marquee: false,
                album_colour: false,
            },
            bar: Bar {
                edge: Edge::Top,
                order: vec![Island::Ai, Island::Status, Island::Pill, Island::Apps],
                all_screens: false,
                hide: Hide::Always,
                reserve_space: true,
                magnify: false,
                labels: false,
                ..own.bar
            },
            home: Home { media: false, focus_minutes: 90, agents: true, ..own.home },
            weather: WeatherCfg { units: Units::Fahrenheit, here: true, found: Some(Town::around(1.0, 2.0)), ..own.weather },
            search: SearchCfg { web: true, engine: Engine::Brave, files: false, recent: false, all_apps: false },
            alerts: Alerts {
                do_not_disturb: true,
                in_pill: false,
                position: Position::TopRight,
                codes: false,
                seconds: 20,
                agents: Agents::All,
                shots: false,
                remind: -1,
                low_charge: false,
                muted: vec!["d".into()],
            },
            games: Games { step_aside: false, ..own.games },
            feeds: Feeds { clipboard: false, ..own.feeds },
            ai: Ai { t3: false, codex: false, number: Number::Week, count: Count::Used, detail: Detail::Names, colours: false, warn: false, ..own.ai },
            scroll: Scroll { on: true, reach: Reach::Others, apps: vec![], except: vec!["e.exe".into()], feel: Feel { step: 3.0, ..Feel::default() }, ..own.scroll },
        }
    }
    fn kept(c: &Config) -> impl PartialEq + std::fmt::Debug {
        let (g, b, c) = (c.general.clone(), c.bar.clone(), c.clone());
        ((g.name, g.welcomed, b.pins, b.start_pins, b.icons, b.hidden_apps), (c.weather.town, c.feeds.calendars, c.feeds.github, c.ai.sources, c.ai.accounts, c.scroll.own, c.games.exes))
    }

    #[test]
    fn every_page_goes_back_and_leaves_what_is_personal() {
        for p in Page::ALL {
            let c = reset(Some(p), &changed());
            assert_ne!(c, changed(), "{p:?}");
            assert_eq!(kept(&c), kept(&changed()), "{p:?}");
            assert_eq!(reset(Some(p), &c), c, "{p:?}");
            assert_eq!(reset(Some(p), &personal()), personal(), "{p:?}");
            let mut repaired = c.clone();
            repaired.repair();
            assert_eq!(repaired, c, "{p:?}");
        }
    }
    #[test]
    fn agents_belong_to_the_page_that_shows_them() {
        assert!(reset(Some(Page::Home), &changed()).home.agents);
        assert!(!reset(Some(Page::Privacy), &changed()).home.agents);
    }
    #[test]
    fn all_pages_together_are_everything() {
        let all = reset(None, &changed());
        assert_eq!(all, personal());
        assert_eq!(reset(None, &all), all);
        for pages in [Page::ALL.to_vec(), Page::ALL.into_iter().rev().collect()] {
            assert_eq!(pages.into_iter().fold(changed(), |c, p| reset(Some(p), &c)), all);
        }
    }
}
