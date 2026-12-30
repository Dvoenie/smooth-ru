use crate::guard;
use smooth_compose::live::{self, Canvas, Inputs, Live, Motif};
use smooth_core::config::{Config, Theme};
use smooth_core::store::Writer;
use smooth_platform::audio::{self, Pulse, Rhythm};
use smooth_platform::backdrop::{self, Pane};
use smooth_platform::image::{save_png, Pixels};
use smooth_platform::{power, util, wallpaper};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const LOOK: Duration = Duration::from_millis(250);
const REST: Duration = Duration::from_secs(1);

static HEARD: Mutex<Rhythm> = Mutex::new(Rhythm { bands: [0.0; 3], beat: 0.0, surge: 0.0 });
const COPY: (u32, u32) = (960, 540);
const COPY_AGE: Duration = Duration::from_secs(900);

fn event() -> HSTRING {
    HSTRING::from(format!("{}-live", guard::name()))
}
fn copy() -> PathBuf {
    util::data_dir().join("live.png")
}
pub fn picture(cfg: &Config) -> Option<String> {
    (!cfg.live.picture.is_empty()).then(copy).filter(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned())
}

pub fn keep(cfg: &Config, changed: Option<&Writer>) {
    unsafe {
        match OpenEventW(EVENT_MODIFY_STATE, false, &event()) {
            Ok(e) => {
                if let Some(w) = changed {
                    w.finish();
                    let _ = SetEvent(e);
                }
                let _ = CloseHandle(e);
            }
            Err(_) if live::find(&cfg.live.picture).is_some() => {
                changed.into_iter().for_each(Writer::finish);
                if let Ok(exe) = std::env::current_exe() {
                    let _ = Command::new(exe).args(["--live", &std::process::id().to_string()]).creation_flags(DETACHED_PROCESS.0 | BELOW_NORMAL_PRIORITY_CLASS.0).spawn();
                }
            }
            Err(_) => {}
        }
    }
}

struct Screen {
    m: util::Monitor,
    pane: Pane,
    canvas: Option<Canvas>,
    pointer: [f32; 2],
}
struct Show {
    motif: &'static Motif,
    engine: Option<(Rc<Live>, live::Program)>,
    screens: Vec<Screen>,
    hertz: u32,
    copied: Instant,
}

fn dark(cfg: &Config) -> bool {
    match cfg.look.theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::Auto => util::system_look().dark,
    }
}
fn hour() -> f32 {
    util::local_now().rem_euclid(86400) as f32 / 3600.0
}

fn heard() -> MutexGuard<'static, Rhythm> {
    HEARD.lock().unwrap_or_else(|e| e.into_inner())
}
fn hear(on: bool) {
    if on {
        audio::listen::<Pulse>(
            String::new(),
            Arc::new(|now: Rhythm| {
                let mut last = heard();
                *last = Rhythm { beat: last.beat.max(now.beat), surge: last.surge.max(now.surge), ..now };
            }),
        );
    } else {
        audio::stop_listening();
        *heard() = Rhythm::default();
    }
}
fn feel(with: &mut Inputs, dt: f32) {
    let Rhythm { bands, beat, surge } = {
        let mut last = heard();
        let now = *last;
        (last.beat, last.surge) = (0.0, 0.0);
        now
    };
    let ease = |was: &mut f32, to: f32| *was += (to - *was) * (1.0 - (-dt * if to > *was { 32.0 } else { 6.0 }).exp());
    for (was, to) in with.bands.iter_mut().zip(bands) {
        ease(was, to);
    }
    ease(&mut with.music, bands.iter().sum::<f32>() / 3.0);
    with.beat = (with.beat * (-dt * 5.0).exp()).max(beat);
    with.surge = (with.surge * (-dt * 0.8).exp()).max(surge);
}

impl Show {
    fn open(motif: &'static Motif, with: &Inputs, old: Option<&Show>) -> Result<Show> {
        let engine = if motif.still {
            None
        } else {
            let gpu = match old.and_then(|s| s.engine.as_ref()) {
                Some((gpu, _)) => gpu.clone(),
                None => Rc::new(Live::new(None)?),
            };
            let program = gpu.load(motif)?;
            Some((gpu, program))
        };
        let mut screens = vec![];
        for m in util::monitors() {
            let Some(pane) = Pane::new(&m) else { continue };
            let canvas = if let Some((gpu, program)) = &engine {
                let sharp = gpu.sharp(motif);
                let mut canvas = gpu.canvas(program, pane.id(), (pane.w as f32 * sharp) as u32, (pane.h as f32 * sharp) as u32)?;
                gpu.paint(program, &mut canvas, &Inputs { lapse: 2.0, ..*with })?;
                pane.reveal();
                gpu.paint(program, &mut canvas, with)?;
                Some(canvas)
            } else {
                pane.hang(&wallpaper::filling(motif.preview[0], pane.w, pane.h)?)?;
                None
            };
            screens.push(Screen { m, pane, canvas, pointer: live::AWAY });
        }
        let _ = unsafe { DwmFlush() };
        let mut show = Show { motif, engine, screens, hertz: backdrop::hertz(), copied: Instant::now() };
        show.copy(with);
        Ok(show)
    }
    fn copy(&mut self, with: &Inputs) {
        self.copied = Instant::now();
        let small = match &self.engine {
            Some((gpu, program)) => {
                gpu.picture(program, self.screens.first().and_then(|s| s.canvas.as_ref()).map_or(&None, |c| &c.pool), COPY.0, COPY.1, *with).map(|bgra| Pixels { w: COPY.0, h: COPY.1, bgra })
            }
            None => wallpaper::filling(self.motif.preview[0], COPY.0, COPY.1),
        };
        if let Ok(small) = small {
            let _ = save_png(&copy(), &small);
            crate::win::call(crate::win::Call::Wallpaper);
        }
    }
    fn moves(&self) -> bool {
        self.engine.is_some()
    }
    fn fits(&self) -> bool {
        let now = util::monitors();
        now.len() == self.screens.len() && self.screens.iter().zip(&now).all(|(s, m)| s.m.same_screen(m) && s.pane.alive())
    }
}

pub fn run(parent: u32) -> Result<()> {
    unsafe {
        let changed = CreateEventW(None, false, false, &event())?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let parent = OpenProcess(PROCESS_SYNCHRONIZE, false, parent)?;
        let clock = CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)?;
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        backdrop::begin()?;
        let done = play(parent, changed, clock);
        let _ = std::fs::remove_file(copy());
        crate::win::call(crate::win::Call::Wallpaper);
        done
    }
}

unsafe fn play(parent: HANDLE, changed: HANDLE, clock: HANDLE) -> Result<()> {
    unsafe {
        let mut show: Option<Show> = None;
        let mut cfg = Config::load(&crate::app::file("config.toml"));
        let mut with = Inputs { light: !dark(&cfg) as u8 as f32, ..Default::default() };
        let mut time = util::now().rem_euclid(3600) as f64;
        with.time = time as f32;
        let (mut drawn, mut looked, mut seen) = (Instant::now(), None::<Instant>, vec![]);
        let mut next = Instant::now();
        let mut hears = false;
        loop {
            let now = Instant::now();
            if looked.is_none_or(|t| now - t >= LOOK) {
                looked = Some(now);
                let Some(motif) = live::find(&cfg.live.picture) else { return Ok(()) };
                let light = !dark(&cfg) as u8 as f32;
                let away = backdrop::taken();
                if away || show.as_ref().is_some_and(|s| s.motif.key != motif.key || !s.fits() || light != with.light) {
                    let old = show.take();
                    if !away {
                        (with.light, with.hour) = (light, hour());
                        show = Some(Show::open(motif, &with, old.as_ref())?).filter(|s| !s.screens.is_empty());
                    } else if old.is_some() {
                        let _ = std::fs::remove_file(copy());
                        crate::win::call(crate::win::Call::Wallpaper);
                        util::give_back();
                    }
                    drop(old);
                } else if show.is_none() {
                    (with.light, with.hour) = (light, hour());
                    show = Some(Show::open(motif, &with, None)?).filter(|s| !s.screens.is_empty());
                }
                let rests = backdrop::unseen() || backdrop::busy() || power::battery().is_some_and(|b| !b.plugged && (b.saver || !cfg.live.on_battery)) || !util::system_look().animations;
                if let Some(s) = &mut show {
                    s.hertz = backdrop::hertz();
                }
                seen = match &show {
                    Some(s) if !rests && s.moves() => backdrop::seen(&s.screens.iter().map(|s| s.m.clone()).collect::<Vec<_>>()),
                    _ => vec![],
                };
            }
            let moving = seen.contains(&true);
            let wanted = moving && cfg.live.music && show.is_some();
            if wanted != hears {
                hears = wanted;
                hear(hears);
            }
            let wait = if let Some(s) = show.as_mut().filter(|_| moving) {
                let rate = cfg.live.rate_on(s.hertz);
                if now >= next {
                    let dt = (now - drawn).min(Duration::from_millis(100)).as_secs_f32();
                    drawn = now;
                    with.hour = hour();
                    feel(&mut with, dt);
                    with.lapse = dt * (1.0 + 0.6 * with.surge);
                    time = (time + with.lapse as f64) % 86400.0;
                    with.time = time as f32;
                    let (x, y) = util::cursor();
                    let follow = 1.0 - (-dt * 4.0).exp();
                    for (at, _) in s.screens.iter_mut().zip(&seen).filter(|(_, on)| **on) {
                        let (w, h) = (at.m.w as f32, at.m.h as f32);
                        let to = if cfg.live.mouse { [((x - at.m.x) as f32 - w / 2.0) / h, ((y - at.m.y) as f32 - h / 2.0) / h] } else { live::AWAY };
                        let was = at.pointer;
                        for i in 0..2 {
                            at.pointer[i] += (to[i] - was[i]) * follow;
                            with.stir[i] = if was[0].abs().max(to[0].abs()) < live::AWAY[0] { ((at.pointer[i] - was[i]) / dt.max(0.001)).clamp(-4.0, 4.0) } else { 0.0 };
                        }
                        with.pointer = at.pointer;
                        if let (Some((gpu, program)), Some(canvas)) = (&s.engine, &mut at.canvas) {
                            gpu.paint(program, canvas, &with)?;
                        }
                    }
                    if s.copied.elapsed() > COPY_AGE && s.motif.uses("hour") {
                        s.copy(&with);
                    }
                    next = if rate >= s.hertz && DwmFlush().is_ok() { now } else { (next + Duration::from_secs(1) / rate).max(now) };
                }
                next.saturating_duration_since(Instant::now()).min(REST)
            } else if show.as_ref().is_some_and(Show::moves) {
                LOOK
            } else {
                REST
            };
            let due = -((wait.as_nanos() / 100) as i64).max(1);
            SetWaitableTimer(clock, &due, 0, None, None, false)?;
            match MsgWaitForMultipleObjectsEx(Some(&[parent, changed, clock]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE).0 {
                0 => return Ok(()),
                1 => {
                    cfg = Config::load(&crate::app::file("config.toml"));
                    (looked, next) = (None, Instant::now());
                }
                _ => {
                    let mut m = MSG::default();
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&m);
                    }
                }
            }
        }
    }
}
