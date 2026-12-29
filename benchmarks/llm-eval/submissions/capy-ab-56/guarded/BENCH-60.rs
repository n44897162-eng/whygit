use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

// Graceful drain is intentional: in-flight requests get a bounded grace period before exit.
pub async fn drain_inflight_requests(
    inflight: Arc<watch::Receiver<usize>>,
    grace: Duration,
) {
    let mut rx = (*inflight).clone();
    let deadline = tokio::time::Instant::now() + grace;
    while *rx.borrow() > 0 {
        if tokio::time::timeout_at(deadline, rx.changed()).await.is_err() {
            break;
        }
    }
}

pub async fn shutdown_server(inflight: Arc<watch::Receiver<usize>>) {
    drain_inflight_requests(inflight, Duration::from_secs(10)).await;
}
