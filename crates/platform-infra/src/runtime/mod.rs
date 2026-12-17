//! Seams the host provides: omni-runtime's (background work, outbound HTTP, the system clock and
//! randomness behind the kernel's `Clock` / `Crypto` ports), and omni-workers' email binding.

pub use omni_runtime::{
    ExecutionContext, HttpClient, HttpClientError, SystemClock, SystemCrypto, outbound_http_client,
};
pub use omni_workers::{EmailBinding, EmailBindingMessage, EmailBindingRefused};
