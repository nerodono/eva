#![allow(dead_code)]

use eva_rt::{
    cfg::{Builder, ComponentConfigs},
    data, main,
};

#[derive(clap::Args)]
struct Args {
    #[arg(long, default_value_t = 12)]
    count: u32,
}

#[data]
struct Settings {
    count: u32,
}

mod sync_no_args {
    use eva_rt::main;

    #[main]
    fn main() {}
}

mod sync_args {
    use eva_rt::main;

    #[main]
    fn main(args: super::Args) {
        assert_eq!(args.count, 12);
    }
}

mod sync_configs {
    use eva_rt::{cfg::ComponentConfigs, main};

    #[main]
    fn main(_: super::Args, _: ComponentConfigs) -> eyre::Result<()> {
        Ok(())
    }
}

mod sync_config {
    use eva_rt::main;

    #[main(config(super::config))]
    fn main() {}
}

mod sync_early_return {
    use eva_rt::main;

    #[main]
    fn main() {
        if std::env::var_os("EVA_TEST_EARLY_RETURN").is_some() {
            return;
        }
    }
}

#[cfg(feature = "tokio")]
mod async_no_args {
    use eva_rt::main;

    #[main]
    async fn main() {}
}

#[cfg(feature = "tokio")]
mod async_args {
    use eva_rt::main;

    #[main]
    async fn main(args: super::Args) {
        assert_eq!(args.count, 12);
    }
}

#[cfg(feature = "tokio")]
mod async_configs {
    use eva_rt::{cfg::ComponentConfigs, main};

    #[main]
    async fn main(_: super::Args, _: ComponentConfigs) -> eyre::Result<()> {
        Ok(())
    }
}

#[cfg(feature = "tokio")]
mod async_config {
    use eva_rt::main;

    #[main(config(super::config))]
    async fn main() {}
}

fn config(cfg: Builder) -> Builder {
    cfg.set("worker", Settings { count: 7 })
}

fn check(args: Args, configs: ComponentConfigs) {
    assert_eq!(args.count, 12);
    assert_eq!(configs.get::<Settings>().count, 7);
}

#[cfg(not(feature = "tokio"))]
#[main(config(config))]
fn main(args: Args, configs: ComponentConfigs) -> eyre::Result<()> {
    check(args, configs);
    Ok(())
}

#[cfg(feature = "tokio")]
#[main(config(config))]
async fn main(args: Args, configs: ComponentConfigs) -> eyre::Result<()> {
    tokio::task::yield_now().await;
    check(args, configs);
    Ok(())
}
