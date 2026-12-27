use std::future::Future;
use std::sync::Arc;
use tokio::runtime::{Builder, Runtime};

#[derive(Clone)]
pub struct TokioBridge {
    rt: Arc<Runtime>,
}

impl TokioBridge {
    pub fn new() -> Result<Self, String> {
        let rt = Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .thread_name("fery-io")
            .build()
            .map_err(|e| format!("failed to start tokio runtime: {e}"))?;
        Ok(Self { rt: Arc::new(rt) })
    }

    pub fn spawn<F>(&self, fut: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.rt.spawn(fut);
    }
}
