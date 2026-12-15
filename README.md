# Eva

Rust building blocks: data types, service interfaces, handlers, and application startup.

```toml
[dependencies]
eva = { git = "https://github.com/nerodono/eva" }
```

```rust
use eva::{endpoint, service};

#[service]
pub trait Greetings {
    fn greet(name: String) -> Struct! { message: String };
}

#[endpoint(Greetings::greet)]
pub async fn Greet(_: (), args: this::Args) -> this::Output {
    Ok(this::Ok { message: format!("Hello, {}!", args.name) })
}
```

Use `eva` for the umbrella API, or depend on individual crates:

| Crate | Provides |
| --- | --- |
| [`eva-core`](core/) | Time, collections, hashing, utilities, and data reexports. |
| [`eva-data`](data/) | `#[data]`, `#[int]`, `#[str]`, their types, serialization, and schemas. |
| [`eva-handlers`](handlers/) | Endpoints, middleware, and service macros. |
| [`eva-rt`](rt/) | `Runtime`, `Components`, configuration, and executor setup. |

`eva` includes core and handlers by default. Enable `rt` for `eva::rt` and `cli` for
`Runtime` with command-line parsing and synchronous `Runtime::run_sync`. Enable `tokio`
for async `Runtime::run`, `Components`, and Tokio executor setup. Use `logforth` for logging,
`figment` for JSON/TOML and env configuration, `yaml` for YAML, and `otel` for OpenTelemetry logging.

The `cli` feature also provides `#[main]`. It accepts an optional application `clap::Args`
parameter followed by an optional `ComponentConfigs` parameter. With no parameters, arguments
are `NoArgs`. A missing or unit return type becomes `Ok(())`; otherwise return `eyre::Result<()>`:

```rust
use eva::{main, rt::cfg};

#[derive(clap::Args)]
struct Args {
    #[arg(long, default_value_t = 12)]
    count: u32,
}

#[main(configure(config))]
fn main(args: Args, configs: cfg::ComponentConfigs) -> eyre::Result<()> {
    assert_eq!(args.count, 12);
    assert_eq!(configs.get::<Settings>().count, 7);
    Ok(())
}

#[eva::data]
struct Settings {
    count: u32,
}

fn config(cfg: cfg::Builder) -> cfg::Builder {
    cfg.set("worker", Settings { count: 7 })
}
```

Make the function `async` and enable `tokio` to use the asynchronous runtime. Attribute arguments
are forwarded as `Runtime` builder calls in order: `#[main(any(thing), test(123))]` produces
`Runtime::new().any(thing).test(123)`. The same macro is available as `#[eva_rt::main]` when using
the standalone runtime crate.

`eva-data/rand` adds random sampling for `#[int]` enums. `eva-core` enables it automatically.

Standalone `eva-handlers` has no dependencies by default; enable `macros` for
`#[service]`, `#[endpoint]`, `#[export]`, and `#[implement]`. Endpoints add tracing automatically;
`not(trace)` opts out, and `enable-tracing` enables span collection.

API docs: `cargo doc --open`.

## Nix

`eva.lib.mkServiceFlake` provides a pinned Rust toolchain, a crane build, a dev shell,
and a NixOS service module:

```nix
{
  inputs.eva.url = "github:nerodono/eva";

  outputs = { self, eva, ... }: eva.lib.mkServiceFlake {
    inherit self;
    pname = "my-service";
    mainProgram = "my-service-server"; # defaults to pname
    description = "My service";
    settingsDefaults = { http.listen = "127.0.0.1:8080"; };
    secretFields = [ "db.password" ];
  };
}
```

Import `nixosModules.default` and configure `services.my-service`: `enable`, `settings`,
`extraConfigFiles`, `user`, `group`, and `environment`. `secrets."db.password"` accepts
a secret file path delivered through systemd credentials. Config files use TOML by default;
`format = "yaml"` requires the Rust `yaml` feature.

Customize builds with `env`, `srcFilter`, and `devShell`; customize the unit with
`extraServiceConfig`. The individual helpers are also available in [`eva.lib`](nix/lib.nix).
