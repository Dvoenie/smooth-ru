use std::collections::HashMap;
use std::sync::mpsc::{channel, sync_channel, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

const BAR: &str = "OmniboxViewViews";
const MOST_PARTS: usize = 500;
const SLOW: u32 = 200;
const PATIENCE: Duration = Duration::from_millis(20);
const FRESH: Duration = Duration::from_millis(150);
const LOOK_AGAIN: Duration = Duration::from_secs(20);

type Known = Arc<Mutex<HashMap<isize, (Option<String>, Instant)>>>;

pub struct Reader {
    ask: Sender<(isize, SyncSender<Option<String>>)>,
    known: Known,
}
impl Reader {
    pub fn start() -> Reader {
        let (ask, asked) = channel::<(isize, SyncSender<Option<String>>)>();
        let known = Known::default();
        let k = known.clone();
        crate::util::thread("address", move || {
            let mut bars = Bars::new();
            for (h, answer) in asked {
                let there = bars.as_mut().and_then(|b| b.read(h));
                let mut k = lock(&k);
                k.retain(|h, _| exists(*h));
                k.insert(h, (there.clone(), Instant::now()));
                drop(k);
                let _ = answer.try_send(there);
            }
        });
        Reader { ask, known }
    }
    pub fn ask(&self, h: isize) -> Option<String> {
        let before = lock(&self.known).get(&h).cloned();
        if let Some((there, _)) = before.as_ref().filter(|b| b.1.elapsed() < FRESH) {
            return there.clone();
        }
        let (answer, said) = sync_channel(1);
        let _ = self.ask.send((h, answer));
        said.recv_timeout(PATIENCE).unwrap_or_else(|_| {
            let there = before.and_then(|b| b.0);
            lock(&self.known).insert(h, (there.clone(), Instant::now()));
            there
        })
    }
}

fn lock(k: &Known) -> MutexGuard<'_, HashMap<isize, (Option<String>, Instant)>> {
    k.lock().unwrap_or_else(PoisonError::into_inner)
}

fn exists(h: isize) -> bool {
    unsafe { IsWindow(Some(HWND(h as _))) }.as_bool()
}

struct Bars {
    ui: IUIAutomation,
    walker: IUIAutomationTreeWalker,
    found: HashMap<isize, Result<IUIAutomationElement, Instant>>,
}
impl Bars {
    fn new() -> Option<Bars> {
        unsafe {
            let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
            let _ = ui.SetConnectionTimeout(SLOW);
            let _ = ui.SetTransactionTimeout(SLOW);
            Some(Bars { walker: ui.RawViewWalker().ok()?, ui: ui.into(), found: HashMap::new() })
        }
    }
    fn read(&mut self, h: isize) -> Option<String> {
        if let Some(Ok(bar)) = self.found.get(&h) {
            if let Ok(text) = value(bar) {
                return Some(text);
            }
            self.found.remove(&h);
        }
        if matches!(self.found.get(&h), Some(Err(at)) if at.elapsed() < LOOK_AGAIN) {
            return None;
        }
        self.found.retain(|h, _| exists(*h));
        let bar = unsafe { self.ui.ElementFromHandle(HWND(h as _)) }.ok().and_then(|top| self.find(&top));
        let text = bar.as_ref().and_then(|b| value(b).ok());
        self.found.insert(h, bar.ok_or_else(Instant::now));
        text
    }
    fn find(&self, top: &IUIAutomationElement) -> Option<IUIAutomationElement> {
        let mut open = vec![top.clone()];
        for _ in 0..MOST_PARTS {
            let e = open.pop()?;
            unsafe {
                if e.CurrentClassName().is_ok_and(|c| c == BAR) {
                    return Some(e);
                }
                let mut next = self.walker.GetFirstChildElement(&e).ok();
                let from = open.len();
                while let Some(c) = next {
                    next = self.walker.GetNextSiblingElement(&c).ok();
                    if c.CurrentControlType().is_ok_and(|t| t != UIA_DocumentControlTypeId) && c.CurrentNativeWindowHandle().is_ok_and(|h| h.is_invalid()) {
                        open.push(c);
                    }
                }
                open[from..].reverse();
            }
        }
        None
    }
}

fn value(bar: &IUIAutomationElement) -> windows::core::Result<String> {
    unsafe { bar.GetCurrentPropertyValue(UIA_ValueValuePropertyId) }.map(|v| v.to_string())
}
