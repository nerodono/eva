use clap::Parser as _;
#[cfg(any(feature = "logforth", feature = "tokio"))]
use eyre::Context as _;

#[cfg(feature = "tokio")]
use crate::executor;
use crate::{
    cfg::{self, ComponentConfigs},
    cli,
};

/// Configures and starts a command-line application.
pub struct Runtime {
    cfg: cfg::Builder,
}

impl Default for Runtime {
    fn default() -> Self {
        let cfg = cfg::Builder::default();
        #[cfg(feature = "tokio")]
        let cfg = cfg.optional::<executor::Config>("system.rt");
        #[cfg(feature = "logforth")]
        let cfg = cfg.optional::<crate::logging::logforth::Config>("system.logging");
        Self { cfg }
    }
}

impl Runtime {
    pub fn new() -> Self {
        Self::default()
    }

    /// Customize configuration sources and registrations before startup.
    pub fn configure(mut self, configure: impl FnOnce(cfg::Builder) -> cfg::Builder) -> Self {
        self.cfg = configure(self.cfg);
        self
    }

    /// Parse CLI arguments, initialize configuration and logging, then run the synchronous `app`.
    pub fn run_sync<A: clap::Args>(
        self,
        app: impl FnOnce(A, ComponentConfigs) -> eyre::Result<()>,
    ) -> eyre::Result<()> {
        self.run_sync_with(cli::Args::<A>::parse(), app)
    }

    /// Parse CLI arguments, initialize configuration, logging, and Tokio, then run `app`.
    #[cfg(feature = "tokio")]
    pub fn run<A: clap::Args>(
        self,
        app: impl AsyncFnOnce(A, ComponentConfigs) -> eyre::Result<()>,
    ) -> eyre::Result<()> {
        self.run_with(cli::Args::<A>::parse(), app)
    }

    fn run_sync_with<A: clap::Args>(
        self,
        args: cli::Args<A>,
        app: impl FnOnce(A, ComponentConfigs) -> eyre::Result<()>,
    ) -> eyre::Result<()> {
        let (args, configs) = self.prepare(args)?;
        app(args, configs)
    }

    #[cfg(feature = "tokio")]
    fn run_with<A: clap::Args>(
        self,
        args: cli::Args<A>,
        app: impl AsyncFnOnce(A, ComponentConfigs) -> eyre::Result<()>,
    ) -> eyre::Result<()> {
        let (args, configs) = self.prepare(args)?;
        let executor = configs
            .get::<executor::Config>()
            .build()
            .wrap_err("failed to create Tokio runtime")?;
        executor.block_on(app(args, configs))
    }

    fn prepare<A: clap::Args>(self, args: cli::Args<A>) -> eyre::Result<(A, ComponentConfigs)> {
        let (cfg, args) = args.apply(self.cfg)?;
        let configs = cfg.build()?;
        #[cfg(feature = "logforth")]
        crate::logging::logforth::setup(configs.get()).wrap_err("failed to initialize logging")?;
        Ok((args, configs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data;

    #[data(crate = crate)]
    struct Settings {
        message: String,
    }

    #[derive(Debug, clap::Args)]
    struct TestArgs {
        #[arg(long)]
        count: u32,
    }

    fn args() -> cli::Args<TestArgs> {
        cli::Args::try_from_iter(["app", "--count", "12"]).unwrap()
    }

    fn runtime() -> Runtime {
        Runtime::new().configure(|cfg| {
            cfg.set(
                "worker",
                Settings {
                    message: "configured".into(),
                },
            )
        })
    }

    #[cfg(any(not(feature = "tokio"), not(feature = "logforth")))]
    #[test]
    fn runs_synchronous_app() -> eyre::Result<()> {
        runtime().run_sync_with(args(), |args, configs| {
            assert_eq!(args.count, 12);
            assert_eq!(configs.get::<Settings>().message, "configured");
            Ok(())
        })
    }

    #[cfg(feature = "tokio")]
    #[test]
    fn runs_asynchronous_app() -> eyre::Result<()> {
        runtime().run_with(args(), async move |args, configs| {
            assert_eq!(args.count, 12);
            assert_eq!(configs.get::<Settings>().message, "configured");
            tokio::task::yield_now().await;
            Ok(())
        })
    }
}
