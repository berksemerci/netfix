//! Runs blocking work (system commands, scans) on a thread and awaits it from
//! a Dioxus task, without an async runtime.

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};
use std::time::Duration;

struct Slot<T> {
    value: Option<T>,
    waker: Option<Waker>,
}

/// Runs `f` on a new thread; the future resolves with its result. A panic in
/// `f` resolves to `Err` with the panic message.
pub fn blocking<T, F>(f: F) -> impl Future<Output = Result<T, String>>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let slot = Arc::new(Mutex::new(Slot { value: None, waker: None }));
    let theirs = slot.clone();
    std::thread::spawn(move || {
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|p| {
            p.downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "internal error".to_string())
        });
        let mut s = theirs.lock().unwrap_or_else(|e| e.into_inner());
        s.value = Some(out);
        if let Some(w) = s.waker.take() {
            w.wake();
        }
    });
    std::future::poll_fn(move |cx| {
        let mut s = slot.lock().unwrap_or_else(|e| e.into_inner());
        match s.value.take() {
            Some(v) => Poll::Ready(v),
            None => {
                s.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    })
}

/// Waits without blocking the UI.
pub async fn sleep(d: Duration) {
    let _ = blocking(move || std::thread::sleep(d)).await;
}
