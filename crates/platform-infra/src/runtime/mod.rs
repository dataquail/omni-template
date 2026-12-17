//! Seams the host provides: the runtime crate's (background work, outbound HTTP, the system clock
//! and randomness behind the kernel's `Clock` / `Crypto` ports), and the Cloudflare email binding.

mod email_binding;

pub use email_binding::{EmailBinding, EmailBindingMessage, EmailBindingRefused};
pub use runtime::{
    ExecutionContext, HttpClient, HttpClientError, SystemClock, SystemCrypto, outbound_http_client,
};
