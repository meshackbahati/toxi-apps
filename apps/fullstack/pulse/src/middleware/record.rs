//! Metrics middleware: records every request into the global registry.

use toxi::prelude::*;
use toxi_core::service::{into_error, normalize, BoxError, IntoServiceResponse};
use toxi_core::{Error, ToxiRequest};
use toxi_utils::metrics::GLOBAL_METRICS;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Instant;
use tower::Service;

/// Records path, duration, and outcome per request.
#[derive(Clone)]
pub struct Recorder<S> {
    inner: S,
}

impl<S> Recorder<S> {
    /// Wrap the inner service.
    pub fn new(inner: S) -> Self {
        Self { inner }
    }
}

impl<S> Service<ToxiRequest> for Recorder<S>
where
    S: Service<ToxiRequest> + Clone + Send + 'static,
    S::Future: Send + 'static,
    S::Response: IntoServiceResponse,
    S::Error: Into<BoxError> + 'static,
{
    type Response = HttpResponse;
    type Error = Error;
    type Future = Pin<Box<dyn Future<Output = std::result::Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<std::result::Result<(), Self::Error>> {
        self.inner.poll_ready(cx).map_err(into_error)
    }

    fn call(&mut self, req: ToxiRequest) -> Self::Future {
        let path = req.uri().path().to_string();
        let start = Instant::now();
        let fut = normalize(self.inner.call(req));
        Box::pin(async move {
            let res = fut.await;
            GLOBAL_METRICS.record_request(&path, start.elapsed().as_millis() as u64, res.is_ok());
            res.map(|r| r.into_inner())
        })
    }
}
