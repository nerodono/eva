//! Application startup, executor configuration, and component lifecycle management.
//!
//! With the `cli` feature, `Runtime` parses command-line arguments and starts an application.
//! `Runtime::run_sync` starts a synchronous application. The `tokio` feature adds async
//! `Runtime::run`, `Components`, and Tokio executor configuration. `#[main]` wraps this setup
//! in a synchronous or asynchronous `main` function.
extern crate self as eva_rt;

pub mod cfg;
#[cfg(feature = "cli")]
pub mod cli;
pub mod components;
#[cfg(feature = "tokio")]
pub mod executor;
pub mod logging;
#[cfg(feature = "cli")]
mod runtime;
pub mod signal;

#[cfg(feature = "tokio")]
pub use components::Components;
#[cfg(feature = "cli")]
pub use eva_rt_macros::main;
#[cfg(feature = "cli")]
pub use runtime::Runtime;

pub use eva_core::data;
#[doc(hidden)]
pub mod _priv {
    #[cfg(feature = "cli")]
    pub use crate::{Runtime, cfg::ComponentConfigs, cli::NoArgs};
    pub use eva_core::_priv::*;
    pub use eyre;
}
