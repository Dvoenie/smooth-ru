use smooth_platform::charge::{start, Cmd, Need};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(8);

fn main() {
    let (tx, rx) = channel();
    let started = Instant::now();
    let charge = start(Arc::new(move |list| {
        let _ = tx.send((started.elapsed(), list));
    }));
    let _ = charge.send(Cmd::Need(Need::OnScreen));
    match rx.recv_timeout(PATIENCE) {
        Ok((time, list)) => {
            println!("{} devices after {time:?}", list.len());
            for c in list {
                let level = c.percent.map_or("no level".into(), |p| format!("{p}%"));
                println!("{:?} {} {level} charging={} [{}]", c.kind, c.name, c.charging, c.id);
            }
        }
        Err(_) => println!("no device tells its charge"),
    }
    let _ = charge.send(Cmd::Need(Need::Nothing));
}
