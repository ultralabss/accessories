//! Calls that wait for another program, one after the other on a thread of their own.
//!
//! Explorer can take many seconds to answer, above all right after the start of Windows. The dock
//! must not stand still that long.
use std::{
    sync::{
        mpsc::{channel, Sender},
        Mutex, OnceLock,
    },
    time::Duration,
};

type Job = Box<dyn FnOnce() + Send>;

pub fn run(job: impl FnOnce() + Send + 'static) {
    static LINE: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    let line = LINE.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || {
            use windows::Win32::System::Com::*;
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            rx.into_iter().for_each(|j| j());
        });
        Mutex::new(tx)
    });
    let _ = line.lock().unwrap().send(Box::new(job));
}
/// Waits until everything so far is done; false if that takes too long.
pub fn finish(most: Duration) -> bool {
    let (tx, rx) = channel();
    run(move || _ = tx.send(()));
    rx.recv_timeout(most).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_order_and_does_not_wait() {
        let (tx, rx) = channel();
        let start = std::time::Instant::now();
        for n in 0..5 {
            let tx = tx.clone();
            run(move || {
                std::thread::sleep(Duration::from_millis(40));
                tx.send(n).unwrap();
            });
        }
        assert!(start.elapsed() < Duration::from_millis(40));
        assert!(!finish(Duration::from_millis(20)) && finish(Duration::from_secs(5)));
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    }
}
