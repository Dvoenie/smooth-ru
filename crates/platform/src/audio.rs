#![allow(non_snake_case)]
use crate::util::{process_path, take};
use crate::Post;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::Properties::DEVPKEY_Device_FriendlyName;
use windows::Win32::Foundation::{E_ACCESSDENIED, PROPERTYKEY};
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub headphones: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub exe: String,
    pub volume: f32,
    pub muted: bool,
    pub playing: bool,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sound {
    pub volume: f32,
    pub muted: bool,
    pub deaf: Option<bool>,
    pub device: String,
    pub devices: Vec<Device>,
    pub sessions: Vec<Session>,
}
#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    Volume(f32),
    Step(i32),
    Chime,
    ToggleMute,
    Microphones(bool),
    Device(String),
    Session(String, f32),
    SessionMute(String, bool),
    App(Turn),
    Watch(bool),
}

#[derive(Clone, Debug)]
pub struct Turn {
    pub app: String,
    pub programs: Vec<String>,
    pub by: i32,
}

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn a(&self) -> HRESULT;
    fn b(&self) -> HRESULT;
    fn c(&self) -> HRESULT;
    fn d(&self) -> HRESULT;
    fn e(&self) -> HRESULT;
    fn f(&self) -> HRESULT;
    fn g(&self) -> HRESULT;
    fn h(&self) -> HRESULT;
    fn i(&self) -> HRESULT;
    fn j(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient, IAudioSessionNotification, IAudioSessionEvents)]
struct Listener(Box<dyn Fn()>);
impl IAudioEndpointVolumeCallback_Impl for Listener_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        self.0();
        Ok(())
    }
}
impl IMMNotificationClient_Impl for Listener_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.0();
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.0();
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        self.0();
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}
impl IAudioSessionNotification_Impl for Listener_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> {
        self.0();
        Ok(())
    }
}
impl IAudioSessionEvents_Impl for Listener_Impl {
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> {
        self.0();
        Ok(())
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        self.0();
        Ok(())
    }
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}
fn devices(e: &IMMDeviceEnumerator) -> Result<Vec<Device>> {
    unsafe {
        let c = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut out = vec![];
        for i in 0..c.GetCount()? {
            let d = c.Item(i)?;
            let p = d.OpenPropertyStore(STGM_READ)?;
            let key = PROPERTYKEY { fmtid: DEVPKEY_Device_FriendlyName.fmtid, pid: DEVPKEY_Device_FriendlyName.pid };
            let form = p.GetValue(&PKEY_AudioEndpoint_FormFactor).ok().and_then(|v| u32::try_from(&v).ok()).unwrap_or(1);
            out.push(Device { id: take(d.GetId()?), name: p.GetValue(&key)?.to_string(), headphones: matches!(form as i32, 3 | 5) });
        }
        Ok(out)
    }
}

type Control = (IAudioSessionControl2, ISimpleAudioVolume, String);
fn controls(d: &IMMDevice) -> Result<Vec<Control>> {
    controls_of(&unsafe { d.Activate(CLSCTX_ALL, None)? })
}
fn controls_of(m: &IAudioSessionManager2) -> Result<Vec<Control>> {
    unsafe {
        let l = m.GetSessionEnumerator()?;
        let mut out = vec![];
        for i in 0..l.GetCount()? {
            let c: IAudioSessionControl2 = l.GetSession(i)?.cast()?;
            if c.GetState()? == AudioSessionStateExpired {
                continue;
            }
            let exe = if c.IsSystemSoundsSession().0 == 0 { String::new() } else { c.GetProcessId().ok().and_then(process_path).unwrap_or_default() };
            if exe.is_empty() && c.IsSystemSoundsSession().0 != 0 {
                continue;
            }
            let v = c.cast()?;
            out.push((c, v, exe));
        }
        Ok(out)
    }
}
fn sessions(d: &IMMDevice) -> Vec<Session> {
    let mut out: Vec<Session> = vec![];
    for (c, v, exe) in controls(d).unwrap_or_default() {
        unsafe {
            let s = Session { exe, volume: v.GetMasterVolume().unwrap_or(1.0), muted: v.GetMute().is_ok_and(|m| m.as_bool()), playing: c.GetState().is_ok_and(|s| s == AudioSessionStateActive) };
            match out.iter_mut().find(|o| o.exe == s.exe) {
                Some(o) => o.playing |= s.playing,
                None => out.push(s),
            }
        }
    }
    out.sort_by_key(|s| (s.exe.is_empty(), !s.playing, s.exe.to_lowercase()));
    out
}

fn stepped(level: f32, by: i32) -> f32 {
    (((level * 100.0).round() + by as f32) / 100.0).clamp(0.0, 1.0)
}
fn turn(d: &IMMDevice, t: &Turn) -> Option<f32> {
    let all = controls(d).ok()?;
    let exes: Vec<&str> = all.iter().map(|c| c.2.as_str()).collect();
    let programs: Vec<&str> = t.programs.iter().map(String::as_str).collect();
    let exe = exes[smooth_core::tasks::player(&t.app, &programs, &exes)?];
    let its = || all.iter().filter(|c| c.2 == exe).map(|c| &c.1);
    unsafe {
        let level = stepped(its().next()?.GetMasterVolume().ok()?, t.by);
        for s in its() {
            let _ = s.SetMasterVolume(level, std::ptr::null());
            let _ = s.SetMute(level <= SILENT, std::ptr::null());
        }
        Some(level)
    }
}
const SILENT: f32 = 0.001;

#[implement(IAudioEndpointVolumeCallback)]
struct Muted {
    last: AtomicBool,
    changed: Arc<dyn Fn()>,
}
impl IAudioEndpointVolumeCallback_Impl for Muted_Impl {
    fn OnNotify(&self, d: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(d) = unsafe { d.as_ref() } {
            let now = d.bMuted.as_bool();
            if self.last.swap(now, Relaxed) != now {
                (self.changed)();
            }
        }
        Ok(())
    }
}

fn in_use(d: &IMMDevice) -> bool {
    sessions(d).iter().any(|s| s.playing && !s.exe.is_empty())
}
fn endpoint(d: &IMMDevice) -> Result<IAudioEndpointVolume> {
    unsafe { d.Activate(CLSCTX_ALL, None) }
}
fn microphones(e: &IMMDeviceEnumerator) -> Vec<(String, IMMDevice)> {
    unsafe {
        let Ok(all) = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else { return vec![] };
        (0..all.GetCount().unwrap_or(0)).filter_map(|i| all.Item(i).ok()).filter_map(|d| Some((take(d.GetId().ok()?), d))).collect()
    }
}
pub fn mute_microphones(on: bool, kept: &Path) -> Result<()> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock();
    if !on {
        give_back(kept, true)?;
    }
    let e = enumerator()?;
    for (id, d) in microphones(&e).iter().filter(|m| in_use(&m.1)) {
        let v = endpoint(d)?;
        unsafe {
            if v.GetMute()?.as_bool() == on {
                continue;
            }
            if on {
                let mut ids = smooth_core::store::peek(kept).unwrap_or_default();
                ids.push_str(id);
                ids.push('\n');
                smooth_core::store::write_atomic(kept, ids.as_bytes())?;
            }
            v.SetMute(on, std::ptr::null())?;
        }
    }
    Ok(())
}
pub fn give_back(kept: &Path, always: bool) -> Result<()> {
    if !kept.exists() {
        return Ok(());
    }
    let e = enumerator()?;
    if !always && microphones(&e).iter().any(|m| in_use(&m.1)) {
        return Ok(());
    }
    for id in smooth_core::store::peek(kept)?.lines() {
        unsafe {
            let _ = e.GetDevice(&HSTRING::from(id)).and_then(|d| endpoint(&d)).and_then(|v| v.SetMute(false, std::ptr::null()));
        }
    }
    Ok(std::fs::remove_file(kept)?)
}

pub struct Ears {
    e: IMMDeviceEnumerator,
    listener: ComObject<Listener>,
    changed: Arc<dyn Fn()>,
    volumes: Vec<(IAudioEndpointVolume, IAudioEndpointVolumeCallback)>,
    held: Vec<(IAudioSessionManager2, Vec<Control>)>,
    refused: Vec<String>,
}
impl Ears {
    pub fn new(changed: impl Fn() + 'static) -> Result<Ears> {
        let changed: Arc<dyn Fn()> = Arc::new(changed);
        let on_change = changed.clone();
        let ears = Ears { e: enumerator()?, listener: ComObject::new(Listener(Box::new(move || on_change()))), changed, volumes: vec![], held: vec![], refused: vec![] };
        unsafe { ears.e.RegisterEndpointNotificationCallback(&ears.listener.to_interface::<IMMNotificationClient>())? };
        Ok(ears)
    }
    pub fn recording(&mut self) -> (Vec<String>, bool) {
        let (on_new, on_state): (IAudioSessionNotification, IAudioSessionEvents) = (self.listener.to_interface(), self.listener.to_interface());
        let (mut out, mut muted) = (vec![], vec![]);
        unsafe {
            for (v, on) in self.volumes.drain(..) {
                let _ = v.UnregisterControlChangeNotify(&on);
            }
            for (m, list) in self.held.drain(..) {
                let _ = m.UnregisterSessionNotification(&on_new);
                list.iter().for_each(|c| drop(c.0.UnregisterAudioSessionNotification(&on_state)));
            }
            let all = microphones(&self.e);
            self.refused.retain(|r| all.iter().any(|d| d.0 == *r));
            for (id, d) in all {
                if self.refused.contains(&id) {
                    continue;
                }
                let m = match d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) {
                    Ok(m) => m,
                    Err(e) => {
                        if e.code() == E_ACCESSDENIED {
                            self.refused.push(id);
                        }
                        continue;
                    }
                };
                let _ = m.RegisterSessionNotification(&on_new);
                let list = controls_of(&m).unwrap_or_default();
                let used = out.len();
                for (c, _, exe) in &list {
                    let _ = c.RegisterAudioSessionNotification(&on_state);
                    if !exe.is_empty() && c.GetState().is_ok_and(|s| s == AudioSessionStateActive) {
                        out.push(exe.clone());
                    }
                }
                if let Some(v) = endpoint(&d).ok().filter(|_| out.len() > used) {
                    let on: IAudioEndpointVolumeCallback = Muted { last: AtomicBool::new(v.GetMute().is_ok_and(|m| m.as_bool())), changed: self.changed.clone() }.into();
                    let _ = v.RegisterControlChangeNotify(&on);
                    muted.push(v.GetMute().is_ok_and(|m| m.as_bool()));
                    self.volumes.push((v, on));
                }
                self.held.push((m, list));
            }
        }
        out.sort();
        out.dedup();
        (out, !muted.is_empty() && muted.iter().all(|m| *m))
    }
}

fn chime() {
    let _ = unsafe { PlaySoundW(w!("SystemDefault"), None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT | SND_SYSTEM) };
}
pub fn ring(on: bool) {
    let file = HSTRING::from(crate::util::system("..\\Media\\Alarm01.wav"));
    let _ = unsafe {
        if on {
            PlaySoundW(&file, None, SND_FILENAME | SND_ASYNC)
        } else {
            PlaySoundW(None, None, SND_PURGE)
        }
    };
}

pub fn start(post: Post<Sound>, turned: Post<(String, f32)>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("sound", move || unsafe {
        let Ok(e) = enumerator() else { return };
        let refresh = || {
            let own = own.clone();
            Listener(Box::new(move || drop(own.send(Cmd::Refresh))))
        };
        let on_volume: IAudioEndpointVolumeCallback = refresh().into();
        let on_device: IMMNotificationClient = refresh().into();
        let _ = e.RegisterEndpointNotificationCallback(&on_device);
        let mut open: Option<(IMMDevice, IAudioEndpointVolume, String)> = None;
        let own_ears = own.clone();
        let on_mute: Arc<dyn Fn()> = Arc::new(move || drop(own_ears.send(Cmd::Refresh)));
        let mut ears: Vec<(IAudioEndpointVolume, IAudioEndpointVolumeCallback)> = vec![];
        let mut there: Vec<String> = vec![];
        let mut last = Sound::default();
        let mut watch = false;
        let mut next = Cmd::Refresh;
        let mut kept = None;
        loop {
            let current = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok();
            let id = current.as_ref().and_then(|d| d.GetId().ok()).map(take).unwrap_or_default();
            if open.as_ref().map_or("", |o| o.2.as_str()) != id {
                if let Some(o) = open.take() {
                    let _ = o.1.UnregisterControlChangeNotify(&on_volume);
                }
                if let Some(d) = current {
                    if let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let _ = v.RegisterControlChangeNotify(&on_volume);
                        open = Some((d, v, id.clone()));
                    }
                }
            }
            if let Some((d, v, _)) = &open {
                match &next {
                    Cmd::Volume(x) => {
                        let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null());
                        let _ = v.SetMute(*x <= SILENT, std::ptr::null());
                    }
                    Cmd::Step(n) => {
                        let now = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                        let x = stepped(now, *n);
                        let _ = v.SetMasterVolumeLevelScalar(x, std::ptr::null());
                        let _ = v.SetMute(x <= SILENT, std::ptr::null());
                    }
                    Cmd::Chime => {
                        if v.GetMute().is_ok_and(|m| !m.as_bool()) {
                            chime();
                        }
                    }
                    Cmd::ToggleMute => {
                        let m = v.GetMute().is_ok_and(|m| m.as_bool());
                        let _ = v.SetMute(!m, std::ptr::null());
                    }
                    Cmd::Session(exe, x) => {
                        for (_, s, _) in controls(d).unwrap_or_default().iter().filter(|c| c.2 == *exe) {
                            let _ = s.SetMasterVolume(x.clamp(0.0, 1.0), std::ptr::null());
                            let _ = s.SetMute(false, std::ptr::null());
                        }
                    }
                    Cmd::SessionMute(exe, m) => {
                        for (_, s, _) in controls(d).unwrap_or_default().iter().filter(|c| c.2 == *exe) {
                            let _ = s.SetMute(*m, std::ptr::null());
                        }
                    }
                    Cmd::App(t) => {
                        if let Some(level) = turn(d, t) {
                            turned((t.app.clone(), level));
                        }
                    }
                    _ => {}
                }
            }
            let present = microphones(&e);
            if !present.iter().map(|p| &p.0).eq(&there) {
                for (v, on) in ears.drain(..) {
                    let _ = v.UnregisterControlChangeNotify(&on);
                }
                for (_, d) in &present {
                    let Ok(v) = endpoint(d) else { continue };
                    let on: IAudioEndpointVolumeCallback = Muted { last: AtomicBool::new(v.GetMute().is_ok_and(|m| m.as_bool())), changed: on_mute.clone() }.into();
                    let _ = v.RegisterControlChangeNotify(&on);
                    ears.push((v, on));
                }
                there = present.into_iter().map(|p| p.0).collect();
            }
            match &next {
                Cmd::Microphones(mute) => ears.iter().for_each(|x| drop(x.0.SetMute(*mute, std::ptr::null()))),
                Cmd::Device(id) => {
                    if let Ok(p) = CoCreateInstance::<_, IPolicyConfig>(&POLICY, None, CLSCTX_ALL) {
                        let id = HSTRING::from(id);
                        for role in [eConsole, eMultimedia, eCommunications] {
                            let _ = p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), role).ok();
                        }
                    }
                }
                Cmd::Watch(w) => watch = *w,
                _ => {}
            }
            let mut now =
                Sound { device: id, devices: devices(&e).unwrap_or_default(), deaf: (!ears.is_empty()).then(|| ears.iter().all(|x| x.0.GetMute().is_ok_and(|m| m.as_bool()))), ..Default::default() };
            if let Some((d, v, _)) = &open {
                now.volume = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                now.muted = v.GetMute().is_ok_and(|m| m.as_bool());
                if watch {
                    now.sessions = sessions(d);
                }
            }
            if now != last {
                last = now.clone();
                post(now);
            }
            next = match kept.take() {
                Some(c) => c,
                None => match if watch { rx.recv_timeout(Duration::from_millis(900)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } {
                    Ok(c) => c,
                    Err(RecvTimeoutError::Timeout) => Cmd::Refresh,
                    Err(_) => break,
                },
            };
            while let Ok(c) = rx.try_recv() {
                match (&next, &c) {
                    (_, Cmd::Refresh) => {}
                    (Cmd::Refresh, _) | (Cmd::Volume(_), Cmd::Volume(_)) => next = c,
                    (Cmd::Session(a, _), Cmd::Session(b, _)) if a == b => next = c,
                    (Cmd::Step(a), Cmd::Step(b)) => next = Cmd::Step(a + b),
                    (Cmd::App(a), Cmd::App(b)) if a.app == b.app => next = Cmd::App(Turn { by: a.by + b.by, ..b.clone() }),
                    _ => {
                        kept = Some(c);
                        break;
                    }
                }
            }
        }
        let _ = e.UnregisterEndpointNotificationCallback(&on_device);
    });
    tx
}
pub const BANDS: usize = 5;
static LISTENING: AtomicU32 = AtomicU32::new(0);

pub trait Ear: Default {
    type Heard: Default + PartialEq + Clone;
    const PACE: Duration;
    fn hear(&mut self, fresh: &[f32], rate: f32) -> Option<Self::Heard>;
}

pub fn listen<E: Ear + 'static>(app: String, post: Post<E::Heard>) {
    let me = LISTENING.fetch_add(1, Relaxed) + 1;
    crate::util::thread("levels", move || {
        let mut flat = true;
        while LISTENING.load(Relaxed) == me {
            let _ = capture::<E>(me, &app, &post, &mut flat);
            if LISTENING.load(Relaxed) != me {
                break;
            }
            if !flat {
                post(E::Heard::default());
                flat = true;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}
pub fn stop_listening() {
    LISTENING.fetch_add(1, Relaxed);
}

fn output_of(e: &IMMDeviceEnumerator, app: &str) -> Result<IMMDevice> {
    unsafe {
        let usual = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        if all.GetCount()? < 2 {
            return Ok(usual);
        }
        let mut best = (rank(app, &sessions(&usual), peak(&usual), true), usual);
        for d in (0..all.GetCount()?).filter_map(|i| all.Item(i).ok()) {
            let r = rank(app, &sessions(&d), peak(&d), false);
            if r > best.0 {
                best = (r, d);
            }
        }
        Ok(best.1)
    }
}
fn peak(d: &IMMDevice) -> f32 {
    unsafe { d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).and_then(|m| m.GetPeakValue()).unwrap_or(0.0) }
}
fn rank(app: &str, playing: &[Session], peak: f32, usual: bool) -> (bool, bool, f32) {
    let app = app.to_lowercase();
    let its = |s: &Session| {
        let stem = std::path::Path::new(&s.exe).file_stem().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        s.playing && stem.len() > 2 && app.contains(&stem)
    };
    (playing.iter().any(its), usual && peak > 0.0, peak)
}

fn together(frame: &[f32]) -> f32 {
    let (sum, loud) = frame.iter().filter(|s| **s != 0.0).fold((0.0, 0), |(sum, n), s| (sum + s, n + 1));
    sum / loud.max(frame.len().min(2)) as f32
}

const N: usize = 1024;
const ELSEWHERE: Duration = Duration::from_secs(2);
fn capture<E: Ear>(me: u32, app: &str, post: &Post<E::Heard>, flat: &mut bool) -> Result<()> {
    unsafe {
        let e = enumerator()?;
        let d = output_of(&e, app)?;
        let here = take(d.GetId()?);
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let f = c.GetMixFormat()?;
        let (channels, rate, bits) = ((*f).nChannels as usize, (*f).nSamplesPerSec as f32, (*f).wBitsPerSample);
        let r = c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, f, None);
        CoTaskMemFree(Some(f as _));
        r?;
        if bits != 32 || channels == 0 {
            return Ok(());
        }
        let cap: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        let (mut ear, mut fresh, mut quiet) = (E::default(), vec![], Instant::now());
        while LISTENING.load(Relaxed) == me {
            std::thread::sleep(E::PACE);
            if LISTENING.load(Relaxed) != me {
                break;
            }
            fresh.clear();
            while cap.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                cap.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null();
                fresh.extend((0..n as usize).map(|i| if silent { 0.0 } else { together(std::slice::from_raw_parts((p as *const f32).add(i * channels), channels)) }));
                cap.ReleaseBuffer(n)?;
            }
            if let Some(heard) = ear.hear(&fresh, rate) {
                *flat = heard == E::Heard::default();
                if !*flat {
                    quiet = Instant::now();
                }
                post(heard);
            }
            if quiet.elapsed() > ELSEWHERE {
                quiet = Instant::now();
                if take(output_of(&e, app)?.GetId()?) != here {
                    break;
                }
            }
        }
        c.Stop()
    }
}

const SILENCE: f32 = -120.0;
const SPAN: f32 = 22.0;
const FAINT: f32 = -38.0;

fn latest(last: &mut Vec<f32>, fresh: &[f32]) {
    last.extend_from_slice(fresh);
    last.splice(..0, std::iter::repeat_n(0.0, N.saturating_sub(last.len())));
    last.drain(..last.len() - N);
}

#[derive(Default)]
pub struct Bars {
    last: Vec<f32>,
    dance: Dance,
}
impl Ear for Bars {
    type Heard = [f32; BANDS];
    const PACE: Duration = Duration::from_millis(33);
    fn hear(&mut self, fresh: &[f32], rate: f32) -> Option<[f32; BANDS]> {
        latest(&mut self.last, fresh);
        self.dance.step(if fresh.iter().any(|s| *s != 0.0) { bands(&self.last, rate) } else { [SILENCE; BANDS] })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rhythm {
    pub bands: [f32; 3],
    pub beat: f32,
    pub surge: f32,
}
const HOP: usize = N / 2;
const GAP: f32 = 0.2;
const LEAP: f32 = 4.0;
const USUAL: f32 = 8.0;
const THIN: f32 = 2.0;
pub struct Pulse {
    heard: Vec<f32>,
    missing: u32,
    top: [f32; 3],
    usual: [f32; 3],
    before: [Vec<f32>; 2],
    most: f32,
    kick: f32,
    since: f32,
    thin: f32,
    calm: f32,
    age: f32,
    out: Rhythm,
}
impl Default for Pulse {
    fn default() -> Pulse {
        Pulse {
            heard: vec![],
            missing: 0,
            top: [SILENCE; 3],
            usual: [SILENCE; 3],
            before: Default::default(),
            most: 0.0,
            kick: 0.0,
            since: GAP,
            thin: 0.0,
            calm: 0.0,
            age: 0.0,
            out: Rhythm::default(),
        }
    }
}
impl Ear for Pulse {
    type Heard = Rhythm;
    const PACE: Duration = Duration::from_millis(5);
    fn hear(&mut self, fresh: &[f32], rate: f32) -> Option<Rhythm> {
        self.missing = if fresh.is_empty() { self.missing + 1 } else { 0 };
        self.heard.extend_from_slice(fresh);
        if self.missing > 10 {
            if self.out == Rhythm::default() {
                return None;
            }
            self.heard.resize(self.heard.len() + HOP / 2, 0.0);
        }
        let mut new = None::<(f32, f32)>;
        while self.heard.len() >= N {
            let (beat, surge) = self.step(rate);
            let was = new.unwrap_or_default();
            new = Some((was.0.max(beat), was.1.max(surge)));
            self.heard.drain(..HOP);
        }
        (self.out.beat, self.out.surge) = new?;
        Some(self.out)
    }
}
impl Pulse {
    fn step(&mut self, rate: f32) -> (f32, f32) {
        let (all, dt) = (spectrum(&self.heard[..N]), HOP as f32 / rate);
        let bin = |hz: f32| ((hz * N as f32 / rate) as usize).clamp(1, N / 2 - 1);
        let db = |power: f32| 10.0 * power.max(1e-12).log10();
        let sides = [(30.0, 190.0), (250.0, 2500.0), (4500.0, 13000.0)].map(|(from, to)| (bin(from), bin(to).max(bin(from) + 1)));
        let loud = sides.map(|(from, to)| db(all[from..to].iter().map(|m| m * m).sum()));
        self.age += dt;
        self.calm += dt;
        self.top.iter_mut().zip(loud).for_each(|(t, db)| *t = (*t - 3.0 * dt).max(db));
        let near = ((self.top.iter().fold(SILENCE, |a, t| a.max(*t)) + 70.0) / 20.0).clamp(0.0, 1.0);
        let back = self.thin >= THIN && loud[0] >= self.usual[0];
        if loud[0] < self.usual[0] - 9.0 {
            self.thin += dt;
        } else if loud[0] >= self.usual[0] {
            self.thin = 0.0;
        }
        let gone = (1.0..45.0).contains(&self.thin);
        for (i, o) in self.out.bands.iter_mut().enumerate() {
            let now = ((loud[i] - self.usual[i] - 2.0) / 9.0).clamp(0.0, 1.0) * near;
            *o = now.max(*o * (-14.0 * dt).exp());
            if *o < 0.005 {
                *o = 0.0;
            }
            if i > 0 || !gone {
                self.usual[i] += (loud[i].max(self.top[i] - 24.0) - self.usual[i]) * (dt / self.age.min(USUAL));
            }
        }
        let surge = if back && self.calm >= USUAL {
            self.calm = 0.0;
            near
        } else {
            0.0
        };
        let deep: Vec<f32> = all[sides[0].0..sides[0].1].iter().map(|m| db(m * m).max(self.top[0] - 24.0)).collect();
        let leap = deep.iter().zip(&self.before[0]).map(|(a, b)| (a - b).max(0.0)).sum::<f32>() / deep.len() as f32;
        self.before.rotate_left(1);
        self.before[1] = deep;
        self.most = (self.most * (-dt / 4.0).exp()).max(leap);
        self.since += dt;
        let strong = leap > LEAP.max(self.most * 0.6) && loud[0] > self.top[0] - 9.0;
        if strong && self.since >= GAP {
            self.since = 0.0;
        }
        if !strong || self.since >= 0.04 {
            return (0.0, surge);
        }
        self.kick = if self.kick == 0.0 { leap } else { self.kick + (leap - self.kick) * 0.1 };
        ((0.7 * leap / self.kick).min(1.0) * near, surge)
    }
}

struct Dance {
    top: [f32; BANDS],
    out: [f32; BANDS],
    quiet: u32,
}
impl Default for Dance {
    fn default() -> Dance {
        Dance { top: [FAINT; BANDS], out: [0.0; BANDS], quiet: 0 }
    }
}
impl Dance {
    fn step(&mut self, db: [f32; BANDS]) -> Option<[f32; BANDS]> {
        for (t, db) in self.top.iter_mut().zip(db) {
            *t = (*t - 0.1).max(db).max(FAINT);
        }
        let loudest = self.top.iter().copied().fold(FAINT, f32::max);
        for ((o, db), t) in self.out.iter_mut().zip(db).zip(self.top) {
            let top = t * 0.8 + loudest * 0.2;
            let now = ((db - top) / SPAN + 1.0).clamp(0.0, 1.0);
            *o = if now > *o { *o + (now - *o) * 0.65 } else { *o * 0.7 + now * 0.3 };
        }
        if self.out.iter().all(|v| *v < 0.01) {
            self.out = [0.0; BANDS];
            self.quiet = self.quiet.saturating_add(1);
        } else {
            self.quiet = 0;
        }
        (self.quiet <= 1).then_some(self.out)
    }
}

fn spectrum(last: &[f32]) -> Vec<f32> {
    let mut re: Vec<f32> = last.iter().enumerate().map(|(i, s)| s * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())).collect();
    let mut im = vec![0f32; N];
    fft(&mut re, &mut im);
    re.iter().zip(&im).take(N / 2).map(|(a, b)| a.hypot(*b) / (N as f32 / 4.0)).collect()
}
fn bands(last: &[f32], rate: f32) -> [f32; BANDS] {
    let all = spectrum(last);
    const EDGES: [f32; BANDS + 1] = [50.0, 160.0, 400.0, 1000.0, 3000.0, 10000.0];
    std::array::from_fn(|b| {
        let i = |hz: f32| ((hz * N as f32 / rate) as usize).clamp(1, N / 2 - 1);
        let (lo, hi) = (i(EDGES[b]), i(EDGES[b + 1]).max(i(EDGES[b]) + 1));
        let peak = all[lo..hi].iter().copied().fold(0.0, f32::max);
        20.0 * (peak * (1.0 + b as f32 * 0.9)).max(1e-6).log10()
    })
}
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (ws, wc) = (-std::f32::consts::TAU / len as f32).sin_cos();
        for s in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in s..s + len / 2 {
                let m = k + len / 2;
                let (tr, ti) = (re[m] * cr - im[m] * ci, re[m] * ci + im[m] * cr);
                (re[m], im[m]) = (re[k] - tr, im[k] - ti);
                re[k] += tr;
                im[k] += ti;
                (cr, ci) = (cr * wc - ci * ws, cr * ws + ci * wc);
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tone_lights_up_its_band() {
        for (hz, band) in [(90.0, 0), (250.0, 1), (700.0, 2), (2000.0, 3), (6000.0, 4)] {
            let ring: Vec<f32> = (0..N).map(|i| (std::f32::consts::TAU * hz * i as f32 / 48000.0).sin() * 0.5).collect();
            let b = bands(&ring, 48000.0);
            let top = (0..BANDS).max_by(|x, y| b[*x].total_cmp(&b[*y])).unwrap();
            assert_eq!(top, band, "{hz} Hz: {b:?}");
        }
        assert!(bands(&vec![0.0; N], 48000.0).iter().all(|db| *db < SILENCE + 1.0));
    }
    fn song(kicks: &[f32], seconds: f32, volume: f32) -> Vec<f32> {
        use std::f32::consts::TAU;
        let (mut seed, mut hiss) = (1u32, 0.0);
        (0..(seconds * 48000.0) as usize)
            .map(|i| {
                let t = i as f32 / 48000.0;
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (seed >> 16) as f32 / 32768.0 - 1.0;
                hiss += (noise - hiss) * 0.4;
                let kick: f32 = kicks.iter().filter(|k| t >= **k && t < **k + 0.3).map(|k| t - k).map(|a| (TAU * (50.0 * a + 4.0 * (1.0 - (-a * 30.0).exp()))).sin() * (-a * 14.0).exp()).sum();
                let note = [55.0, 65.4, 73.4, 49.0][(t / 0.75) as usize % 4];
                let hat = (noise - hiss) * (-(t % 0.25) * 60.0).exp();
                let voice = (TAU * 440.0 * t + 3.0 * (TAU * 5.0 * t).sin()).sin() * (0.5 + 0.5 * (TAU * 0.4 * t).sin());
                (0.55 * kick + 0.16 * (TAU * note * t).sin() + 0.10 * hat + 0.12 * voice + 0.01 * noise) * volume
            })
            .collect()
    }
    #[test]
    fn every_kick_is_heard_at_once_and_nothing_else() {
        for (bpm, volume) in [(76.0, 0.3), (90.0, 1.0), (104.0, 0.6), (128.0, 0.15), (174.0, 0.6)] {
            let kicks: Vec<f32> = (0..).map(|i| 0.5 + i as f32 * 60.0 / bpm).take_while(|t| *t < 19.5).collect();
            let (mut ear, mut found) = (Pulse::default(), vec![]);
            for (i, part) in song(&kicks, 20.0, volume).chunks(480).enumerate() {
                if ear.hear(part, 48000.0).is_some_and(|r| r.beat > 0.45) && found.last().is_none_or(|t| i as f32 * 0.01 - t > 0.1) {
                    found.push(i as f32 * 0.01 + 0.01);
                }
            }
            let kicks: Vec<f32> = kicks.into_iter().filter(|t| *t > 2.0).collect();
            let late: Vec<f32> = kicks.iter().filter_map(|k| found.iter().map(|f| f - k).find(|d| (0.0..0.05).contains(d))).collect();
            let wrong = found.iter().filter(|f| **f > 2.0 && !kicks.iter().any(|k| (0.0..0.05).contains(&(*f - k)))).count();
            println!(
                "{bpm} bpm: {} of {} kicks, {wrong} wrong, late by {:.0} ms, at most {:.0}",
                late.len(),
                kicks.len(),
                1000.0 * late.iter().sum::<f32>() / late.len().max(1) as f32,
                1000.0 * late.iter().copied().fold(0.0, f32::max)
            );
            assert!(late.len() == kicks.len() && wrong == 0);
        }
    }
    #[test]
    fn steady_music_rests_and_the_return_of_the_bass_counts_once() {
        let mut ear = Pulse::default();
        let steady: Vec<Rhythm> = song(&[], 14.0, 0.6).chunks(480).filter_map(|p| ear.hear(p, 48000.0)).collect();
        let late = &steady[steady.len() / 2..];
        let mean = |of: fn(&Rhythm) -> f32, all: &[Rhythm]| all.iter().map(of).sum::<f32>() / all.len() as f32;
        let calm = mean(|r| r.bands[0], late);
        let kicks: Vec<f32> = (0..16).map(|i| i as f32 * 0.5).chain((0..16).map(|i| 13.0 + i as f32 * 0.5)).collect();
        let mut ear = Pulse::default();
        let mut all = song(&kicks, 21.0, 0.6);
        let hush = 8 * 48000..13 * 48000;
        let thin: Vec<f32> = all[hush.clone()].windows(2).map(|w| (w[1] - w[0]) * 4.0).collect();
        all[hush.start..hush.end - 1].copy_from_slice(&thin);
        let heard: Vec<(f32, Rhythm)> = all.chunks(480).enumerate().filter_map(|(i, p)| Some((i as f32 * 0.01, ear.hear(p, 48000.0)?))).collect();
        let surges: Vec<f32> = heard.iter().filter(|h| h.1.surge > 0.5).map(|h| h.0).collect();
        let lively = mean(|r| r.bands[0], &heard.iter().filter(|h| (3.0..8.0).contains(&h.0)).map(|h| h.1).collect::<Vec<_>>());
        println!("bass at rest {calm:.3}, with kicks {lively:.3}, surges at {surges:?}");
        assert!(calm < 0.08 && lively > calm * 3.0);
        assert!(surges.len() == 1 && (13.0..13.1).contains(&surges[0]));
    }
    #[test]
    fn music_is_as_loud_on_eight_channels_as_on_two() {
        assert_eq!(together(&[0.5, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), together(&[0.5, 0.3]));
        assert_eq!((together(&[0.5, 0.0]), together(&[0.4]), together(&[0.0; 6])), (0.25, 0.4, 0.0));
        assert!((together(&[0.4; 8]) - 0.4).abs() < 1e-6);
    }
    #[test]
    fn silence_settles_to_exact_zero_and_goes_idle() {
        let mut d = Dance { out: [0.8, 0.6, 0.9, 0.4, 0.5], ..Default::default() };
        let sent: Vec<_> = (0..40).filter_map(|_| d.step([SILENCE; BANDS])).collect();
        assert_eq!(sent.last().copied(), Some([0.0; BANDS]));
        assert_eq!(d.step([SILENCE; BANDS]), None);
    }
    #[test]
    fn the_bars_move_as_much_in_a_quiet_song_as_in_a_loud_one() {
        let swing = |level: f32| {
            let mut d = Dance { top: [0.0; BANDS], ..Default::default() };
            let heights: Vec<f32> = (0..900).filter_map(|i| d.step([level - (i % 15) as f32 * 0.8; BANDS])).skip(600).map(|v| v[0]).collect();
            heights.iter().copied().fold(0.0, f32::max) - heights.iter().copied().fold(1.0, f32::min)
        };
        let (loud, quiet) = (swing(-6.0), swing(-26.0));
        assert!(loud > 0.25 && (loud - quiet).abs() < 0.05, "{loud} {quiet}");
        let mut d = Dance::default();
        let v = (0..90).filter_map(|_| d.step([-55.0; BANDS])).last().unwrap();
        assert!(v[0] < 0.3, "{v:?}");
    }
    #[test]
    fn the_player_decides_which_output() {
        let s = |exe: &str, playing| Session { exe: exe.into(), volume: 1.0, muted: false, playing };
        let spotify = [s(r"C:\Apps\Spotify\Spotify.exe", true)];
        let game = [s(r"C:\Games\game.exe", true)];
        let app = "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify";
        assert!(rank(app, &spotify, 0.1, false) > rank(app, &game, 0.9, true));
        assert!(rank(app, &[s("Spotify.exe", false)], 0.0, false) < rank(app, &game, 0.9, true));
        assert!(rank("308046B0AF4A39CB", &spotify, 0.9, false) < rank("308046B0AF4A39CB", &game, 0.1, true));
        assert!(rank("308046B0AF4A39CB", &spotify, 0.9, false) > rank("308046B0AF4A39CB", &[], 0.0, true));
    }
}
