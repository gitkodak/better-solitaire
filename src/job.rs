//! Work done on a background thread (solver searches, decoding a picture),
//! with its answer picked up later from the UI thread.
//!
//! Dropping a `Job` asks the work to stop: the closure is handed a flag that
//! is set when the job is dropped, and the solvers check it as they go. So
//! replacing or forgetting a job never leaves a search running on for
//! nothing.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, TryRecvError};

pub struct Job<T> {
    rx: mpsc::Receiver<T>,
    cancel: Arc<AtomicBool>,
}

impl<T: Send + 'static> Job<T> {
    /// Starts `work` on its own thread. It is given the cancel flag.
    pub fn spawn(work: impl FnOnce(&AtomicBool) -> T + Send + 'static) -> Job<T> {
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let flag = cancel.clone();
        std::thread::spawn(move || {
            // The receiver may be gone by now; then nobody wants the answer.
            let _ = tx.send(work(&flag));
        });
        Job { rx, cancel }
    }
}

impl<T> Job<T> {
    /// The answer, if it is ready. `Disconnected` means the work panicked.
    pub fn try_recv(&self) -> Result<T, TryRecvError> {
        self.rx.try_recv()
    }
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait<T>(job: &Job<T>) -> Result<T, TryRecvError> {
        let start = Instant::now();
        loop {
            match job.try_recv() {
                Err(TryRecvError::Empty) if start.elapsed() < Duration::from_secs(5) => {
                    std::thread::sleep(Duration::from_millis(2))
                }
                other => return other,
            }
        }
    }

    #[test]
    fn delivers_the_answer() {
        let job = Job::spawn(|_| 6 * 7);
        assert_eq!(wait(&job), Ok(42));
    }

    #[test]
    fn dropping_the_job_cancels_the_work() {
        let (seen_tx, seen_rx) = mpsc::channel();
        let job = Job::spawn(move |cancel| {
            let start = Instant::now();
            while !cancel.load(Ordering::Relaxed) {
                if start.elapsed() > Duration::from_secs(5) {
                    let _ = seen_tx.send(false);
                    return;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            let _ = seen_tx.send(true);
        });
        drop(job);
        assert_eq!(seen_rx.recv_timeout(Duration::from_secs(10)), Ok(true), "the work never saw the cancel");
    }

    #[test]
    fn a_panic_shows_up_as_disconnected() {
        let job: Job<u8> = Job::spawn(|_| panic!("solver bug (expected in this test)"));
        assert_eq!(wait(&job), Err(TryRecvError::Disconnected));
    }
}
