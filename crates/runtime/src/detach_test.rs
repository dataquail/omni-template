use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::sync::Notify;

use crate::detached;

#[tokio::test]
async fn detached_work_finishes_after_its_caller_is_dropped() {
    let started = Arc::new(Notify::new());
    let finished = Arc::new(AtomicBool::new(false));
    let (starting, finishing) = (Arc::clone(&started), Arc::clone(&finished));
    let caller = tokio::spawn(detached(Box::pin(async move {
        starting.notify_one();
        tokio::time::sleep(Duration::from_millis(30)).await;
        finishing.store(true, Ordering::SeqCst);
    })));
    started.notified().await;
    caller.abort();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(finished.load(Ordering::SeqCst));
}

#[tokio::test]
async fn a_panicking_detached_work_is_contained() {
    detached(Box::pin(async { panic!("reaction failed") })).await;
}
