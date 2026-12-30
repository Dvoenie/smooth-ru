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
            c.general = General {
                name: g.name,
                welcomed: g.welcomed,
                win_key: g.win_key,
                alt_tab: g.alt_tab,
                media_keys: g.media_keys,
                clips_key: g.clips_key,
                search_key: g.search_key,
                updates: g.updates,
                ..usual.general
            };
            c.games.step_aside = usual.games.step_aside;
            c.tools = usual.tools;
        }
        Page::Look => c.look = usual.look,
        Page::Wallpaper => c.live = usual.live,
        Page::Bar => {
            let (b, u) = (&mut c.bar, usual.bar);
            (b.edge, b.distance, b.backing, b.hide, b.line, b.edge_glow, b.on_alert) = (u.edge, u.distance, u.backing, u.hide, u.line, u.edge_glow, u.on_alert);
            (b.reserve_space, b.floating_panels, b.locked, b.merge, b.scrolling) = (u.reserve_space, u.floating_panels, u.locked, u.merge, u.scrolling);
            (b.all_screens, b.screens, b.apps_on) = (u.all_screens, u.screens, u.apps_on);
            b.reset_layout();
        }
        Page::Islands => {
            let (b, u) = (&mut c.bar, usual.bar);
            (b.meters, b.disk, b.drive, b.adapter, b.bits) = (u.meters, u.disk, u.drive, u.adapter, u.bits);
            (b.gpu, b.card, b.desktops, b.tray_arrow) = (u.gpu, u.card, u.desktops, u.tray_arrow);
            b.reset_layout();
            b.screens.retain(|_, s| *s != OnScreen::default());
            c.status = usual.status;
            c.pill = PillCfg { words: c.pill.words, quiet: c.pill.quiet, ..usual.pill };
        }
        Page::Apps => {
            let (b, u) = (&mut c.bar, usual.bar);
            (b.icon_size, b.magnify, b.growth, b.hop, b.round_icons, b.recycle_bin) = (u.icon_size, u.magnify, u.growth, u.hop, u.round_icons, u.recycle_bin);
            (b.middle_click_closes, b.several, b.wheel, b.marks, b.recent, b.titles) = (u.middle_click_closes, u.several, u.wheel, u.marks, u.recent, u.titles);
            (b.labels, b.jumps, b.badges, b.previews, b.peek) = (u.labels, u.jumps, u.badges, u.previews, u.peek);
            c.switcher = Switcher { same_app: c.switcher.same_app, ..usual.switcher };
        }
        Page::Quick => c.quick = usual.quick,
        Page::Scroll => c.scroll = Scroll { own: c.scroll.own, ..usual.scroll },
        Page::Home => c.home = Home { agents: c.home.agents, ..usual.home },
        Page::Search => {
            c.search = SearchCfg { own: c.search.own, hidden: c.search.hidden, ..usual.search };
            c.bar.start_button = usual.bar.start_button;
        }
        Page::Alerts => c.alerts = usual.alerts,
        Page::Keys => {
            let (g, u) = (&mut c.general, usual.general);
            (g.win_key, g.alt_tab, g.media_keys, g.clips_key, g.search_key) = (u.win_key, u.alt_tab, u.media_keys, u.clips_key, u.search_key);
            c.switcher.same_app = usual.switcher.same_app;
        }
        Page::Spaces => {
            c.reopen = Reopen { except: c.reopen.except, ..usual.reopen };
            c.tiling = Tiling { except: c.tiling.except, ..usual.tiling };
        }
        Page::Ai => {
            c.ai = Ai { sources: c.ai.sources, accounts: c.ai.accounts, ..usual.ai };
            if usual.bar.zone(Island::Ai).is_none() {
                c.bar.put(Island::Ai, None);
            }
        }
        Page::Feeds => {
            c.weather = WeatherCfg { town: c.weather.town, ..usual.weather };
            c.mail = Mail { accounts: c.mail.accounts, ..usual.mail };
        }
        Page::Phone => {
            c.phone = usual.phone;
            c.share = Share { name: c.share.name, trusted: c.share.trusted, ..usual.share };
            if usual.bar.zone(Island::Share).is_none() {
                c.bar.put(Island::Share, None);
            }
        }
        Page::Privacy => {
            c.feeds = Feeds { github: c.feeds.github, calendars: c.feeds.calendars, ..usual.feeds };
            c.home.agents = usual.home.agents;
        }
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
        c.bar.start_pins = Some(smooth_core::start::StartPins::from_bar(&["b".into()]));
        c.bar.icons.insert("a".into(), "a.png".into());
        c.bar.hidden_apps = vec!["c".into()];
        c.bar.hidden_devices.insert("d".into(), "Mouse".into());
        c.bar.always_show = vec!["h".into()];
        c.bar.toggle_tray_pin("i");
        c.bar.toggle_tray_hidden("j");
        c.bar.tray_order = vec!["i".into()];
        c.bar.by_tray = vec!["k".into()];
        c.bar.profiles.insert("a".into(), Profile { name: "Work".into(), ..Default::default() });
        c.pill.words = "Hello".into();
        c.pill.quiet = vec!["l".into()];
        c.search.own = "https://example.com/?q=%s".into();
        c.search.hidden = vec!["m".into()];
        c.weather.town = Some(Town { name: "Oslo".into(), region: "NO".into(), lat: 59.9, lon: 10.7 });
        c.feeds.calendars = vec!["https://example.com/a.ics".into()];
        c.feeds.github = "ada".into();
        c.mail.accounts = vec![smooth_core::mail::Account::new("ada@example.com", "mail.example.com").unwrap()];
        c.share = Share { on: false, name: "Desk".into(), trusted: vec![Trusted { id: "AB".into(), name: "Laptop".into() }] };
        c.ai.sources = vec!["limits.json".into()];
        c.ai.accounts.insert("x".into(), Showing::Hidden);
        c.games.exes = vec!["game.exe".into()];
        c.spaces.list = vec![Space { name: "Work".into(), key: 1, ..Default::default() }];
        c.reopen.except = vec!["f".into()];
        c.tiling.except = vec!["g".into()];
        c.scroll.own.insert("app.exe".into(), Feel { reverse: true, ..Feel::default() });
        c
    }
    fn changed() -> Config {
        let own = personal();
        Config {
            general: General {
                language: "pl".into(),
                size: 130.0,
                replace_taskbar: false,
                win_key: false,
                alt_tab: false,
                media_keys: false,
                clips_key: false,
                clock: Clock::H12,
                date: DateStyle::MonthDay,
                search_key: false,
                week: Week::Sunday,
                calendar: Calendar::Persian,
                second_calendar: Calendar::Gregorian,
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
                switcher: Switching::Cards,
                minimise: Minimise::Genie,
                pull: 0.5,
                style: MotionStyle::Calm,
                speed: 0.75,
                speeds: [(Area::Menus, 0.2)].into(),
                waits: [(Area::Bar, 0)].into(),
                marquee: false,
                album_colour: false,
                desktop_menu: true,
                pointer: Pointer::Blade,
                pointer_size: 2.0,
                shadows: 50.0,
                corners: 50.0,
                border: Border::Off,
                animations: Animations::Off,
                saving: Saving::Never,
            },
            bar: Bar {
                edge: Edge::Top,
                order: vec![Island::Ai, Island::Status, Island::Pill, Island::Apps],
                right: vec![Island::ShowDesktop],
                locked: true,
                all_screens: false,
                screens: [("a".into(), OnScreen { off: true, ..Default::default() }), ("b".into(), OnScreen { without: vec![Island::Status], ..Default::default() })].into(),
                apps_on: AppsOn::Own,
                floating_panels: true,
                hide: Hide::Covered,
                line: true,
                reserve_space: true,
                distance: 0.0,
                backing: Backing::Always,
                icon_size: 32.0,
                magnify: false,
                middle_click_closes: true,
                labels: false,
                peek: true,
                growth: 1.2,
                hop: false,
                round_icons: true,
                recycle_bin: true,
                several: Several::Apart,
                wheel: Wheel::Windows,
                marks: Marks::Lines,
                recent: 3,
                titles: true,
                jumps: false,
                badges: false,
                previews: Previews::Never,
                meters: Meters::Number,
                disk: DiskShows::Activity,
                drive: Bar::ALL_DRIVES.into(),
                adapter: "e".into(),
                bits: true,
                gpu: GpuShows::Memory,
                card: "f".into(),
                desktops: Desks::Numbers,
                scrolling: Scrolling::Desktops,
                start_button: StartButton::Hidden,
                tray_arrow: true,
                edge_glow: false,
                on_alert: true,
                merge: Merge::Hand,
                joined: vec![Island::Apps],
                ..own.bar
            },
            status: Status {
                seconds: true,
                date: DateShows::Off,
                two_lines: true,
                calendar: true,
                hidden: vec![Symbol::Sound],
                battery_percent: Percentage::Never,
                keyboard: Shows::Never,
                keyboard_pill: true,
            },
            home: Home { media: false, new_songs: true, focus_minutes: 90, agents: true, player: Player::Waves, lyrics: true, break_minutes: 5, timers: [10, 20], ring: true, ..own.home },
            pill: PillCfg { at_rest: AtRest::Words, brightness: false, changes: true, music: false, keys: false, progress: true, ..own.pill },
            switcher: Switcher { place: SwitcherAt::Bar, by_click: true, this_screen: true, same_app: true },
            tools: Tools { task_manager: "t.exe".into(), ..Default::default() },
            weather: WeatherCfg { units: Units::Fahrenheit, air: true, here: true, found: Some(Town::around(1.0, 2.0)), ..own.weather },
            search: SearchCfg {
                web: true,
                engine: Engine::Brave,
                files: false,
                everything: true,
                windows_start: true,
                start_at: StartAt::Button,
                start_size: StartSize::Large,
                pinned: false,
                recent: false,
                places: true,
                all_apps: false,
                sieve: true,
                launcher: LaunchKey::CtrlSpace,
                launcher_except: vec!["e.exe".into()],
                apps_as: AppsAs::List,
                folders: true,
                ..own.search
            },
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
                calls: true,
                call_apps: vec![],
                quiet_shared: false,
                only_ours: true,
                flashing: true,
                screen: TellOn::Main,
                over_full: true,
                copilot: Agents::All,
                opencode: Agents::Needed,
                downloads: true,
                no_flash: vec!["g".into()],
            },
            games: Games { step_aside: false, ..own.games },
            quick: QuickCfg { tiles: vec![Tile::Vpn], percent: false, all_screens: true, chime: true, drives: false },
            feeds: Feeds { clipboard: false, skip_secrets: false, forget_days: 7, remember: 50, ..own.feeds },
            phone: Phone { on: true },
            share: Share { on: true, ..own.share },
            mail: Mail { tell: true, ..own.mail },
            ai: Ai {
                t3: false,
                codex: false,
                ask_codex: true,
                orca: true,
                both: true,
                grouped: true,
                number: Number::Week,
                count: Count::Used,
                detail: Detail::Names,
                colours: false,
                warn: false,
                ..own.ai
            },
            scroll: Scroll { on: true, reach: Reach::Others, apps: vec![], except: vec!["e.exe".into()], feel: Feel { step: 3.0, ..Feel::default() }, ..own.scroll },
            spaces: own.spaces,
            reopen: Reopen { mode: Again::Always, ..own.reopen },
            live: LiveCfg { picture: "x".into(), rate: 30, on_battery: true, mouse: true, music: true },
            tiling: Tiling { key: true, auto: true, layout: Layout::Thirds, gap: 0, not_on: vec!["h".into()], ..own.tiling },
        }
    }
    fn kept(c: &Config) -> impl PartialEq + std::fmt::Debug {
        let (g, b, c) = (c.general.clone(), c.bar.clone(), c.clone());
        (
            (g.name, g.welcomed, b.pins, b.start_pins, b.icons, b.hidden_apps, b.hidden_devices, b.always_show, b.profiles),
            (b.tray_pins, b.tray_order, b.by_tray, b.tray_hidden, c.pill.words, c.pill.quiet, c.search.own, c.search.hidden),
            (c.weather.town, c.feeds.calendars, c.feeds.github, c.ai.sources, c.ai.accounts, c.scroll.own, c.games.exes),
            (c.spaces, c.reopen.except, c.tiling.except, c.mail.accounts, c.share.name, c.share.trusted),
        )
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
