use futures::future::BoxFuture;

/// Runs `work` where the caller going away cannot cancel it: a task of its own in a process.
#[cfg(not(target_arch = "wasm32"))]
pub async fn detached(work: BoxFuture<'static, ()>) {
    if let Err(error) = tokio::spawn(work).await {
        tracing::error!(%error, "detached work failed");
    }
}

/// workerd never cancels an invocation's future when its caller hangs up, and there is no
/// runtime to spawn on, so the work runs inline.
#[cfg(target_arch = "wasm32")]
pub async fn detached(work: BoxFuture<'static, ()>) {
    work.await;
}
