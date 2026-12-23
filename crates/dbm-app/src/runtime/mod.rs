use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::{Builder, Runtime};
use tokio::sync::oneshot;

static TOKIO_RUNTIME: OnceLock<Runtime> = OnceLock::new();

fn global_runtime() -> &'static Runtime {
    TOKIO_RUNTIME.get_or_init(|| {
        Builder::new_multi_thread()
            .enable_all()
            .thread_name("dbm-tokio")
            .build()
            .expect("Failed to initialize Tokio runtime")
    })
}

/// Spawn a Tokio-dependent future (such as `mysql_async`) on the background
/// multi-threaded runtime and await its result from GPUI's UI async executor.
pub async fn spawn_tokio<F, T>(future: F) -> T
where
    F: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    let (tx, rx) = oneshot::channel();
    global_runtime().spawn(async move {
        let output = future.await;
        let _ = tx.send(output);
    });
    rx.await
        .expect("Tokio background task dropped before sending result")
}
