use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{format_ident, quote};
use syn::{
    FnArg, ItemFn, ReturnType, Token, Type,
    ext::IdentExt as _,
    parenthesized,
    parse::{Parse, ParseStream},
    parse_quote,
    spanned::Spanned as _,
};

/// Starts an Eva application from a synchronous or asynchronous `main` function.
///
/// The attribute parses command-line arguments, builds component configuration, initializes
/// logging, and starts a Tokio executor for an async function. Synchronous functions do not
/// require the `tokio` feature. The generated `main` returns `eyre::Result<()>`.
///
/// The first parameter, when present, is the application's `clap::Args` type. Without parameters
/// it is `eva::rt::cli::NoArgs`. The optional second parameter receives
/// `eva::rt::cfg::ComponentConfigs`. An omitted or `()` return type is converted to `Ok(())`;
/// otherwise the function returns `eyre::Result<()>`.
///
/// ```rust
/// use eva::main;
///
/// #[main(crate = ::eva)]
/// fn main() {}
/// ```
///
/// ```rust
/// use eva::main;
///
/// #[main]
/// async fn main() {}
/// ```
///
/// Custom arguments and component configuration work in both forms:
///
/// ```rust
/// use eva::{main, rt::cfg};
///
/// #[derive(clap::Args)]
/// struct Args {
///     #[arg(long, default_value_t = 12)]
///     count: u32,
/// }
///
/// #[main]
/// fn main(args: Args, configs: cfg::ComponentConfigs) -> eyre::Result<()> {
///     assert_eq!(args.count, 12);
///     drop(configs);
///     Ok(())
/// }
/// ```
///
/// Use `config(path)` to customize the runtime's configuration builder:
///
/// ```rust
/// use eva::{data, main, rt::cfg};
///
/// #[data]
/// struct Settings {
///     count: u32,
/// }
///
/// #[main(config(config))]
/// async fn main(args: eva::rt::cli::NoArgs, configs: cfg::ComponentConfigs) {
///     assert_eq!(configs.get::<Settings>().count, 7);
/// }
///
/// fn config(cfg: cfg::Builder) -> cfg::Builder {
///     cfg.set("worker", Settings { count: 7 })
/// }
/// ```
///
/// The runtime path is discovered through `eva-rt` or `eva`, respecting dependency renames.
/// `crate = path` overrides it, for example `#[main(crate = ::eva)]`.
#[proc_macro_attribute]
pub fn main(args: TokenStream, item: TokenStream) -> TokenStream {
    eva_macros_common::run(args.into(), item.into(), expand, |item| item).into()
}

struct Opts {
    config: Option<syn::Path>,
    runtime: Option<syn::Path>,
}

impl Parse for Opts {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut opts = Self {
            config: None,
            runtime: None,
        };
        while !input.is_empty() {
            let key = syn::Ident::parse_any(input)?;
            match key.to_string().as_str() {
                "config" => {
                    if opts.config.is_some() {
                        return Err(syn::Error::new(key.span(), "duplicate option `config`"));
                    }
                    let content;
                    parenthesized!(content in input);
                    opts.config = Some(content.parse()?);
                    if !content.is_empty() {
                        return Err(content.error("expected a single configuration function path"));
                    }
                }
                "crate" => {
                    if opts.runtime.is_some() {
                        return Err(syn::Error::new(key.span(), "duplicate option `crate`"));
                    }
                    input.parse::<Token![=]>()?;
                    opts.runtime = Some(input.parse()?);
                }
                _ => {
                    return Err(syn::Error::new(
                        key.span(),
                        "unknown option; expected `config(...)` or `crate = ...`",
                    ));
                }
            }
            if input.is_empty() {
                break;
            }
            input.parse::<Token![,]>()?;
        }
        Ok(opts)
    }
}

fn expand(args: TokenStream2, item: TokenStream2) -> syn::Result<TokenStream2> {
    let opts = syn::parse2::<Opts>(args)?;
    let function = syn::parse2::<ItemFn>(item)?;
    validate(&function)?;

    let runtime = opts.runtime.unwrap_or_else(runtime);
    let ItemFn {
        attrs,
        vis,
        sig,
        block,
    } = function;
    let is_async = sig.asyncness.is_some();
    let inputs = sig.inputs;
    let args_ty = inputs
        .first()
        .map(|arg| match arg {
            FnArg::Typed(arg) => (*arg.ty).clone(),
            FnArg::Receiver(_) => unreachable!(),
        })
        .unwrap_or_else(|| parse_quote!(#runtime::_priv::NoArgs));
    let args_ident = format_ident!("__eva_args", span = Span::mixed_site());
    let configs_ident = format_ident!("__eva_configs", span = Span::mixed_site());
    let call_args = inputs.iter().enumerate().map(|(index, _)| {
        if index == 0 {
            args_ident.clone()
        } else {
            configs_ident.clone()
        }
    });
    let returns_result = !is_unit(&sig.output);
    let output = if returns_result {
        sig.output
    } else {
        parse_quote!(-> ())
    };
    let app = if is_async {
        quote!(async move |#inputs| #output #block)
    } else {
        quote!(move |#inputs| #output #block)
    };
    let call = quote!((#app)(#(#call_args),*));
    let result = match (is_async, returns_result) {
        (true, true) => quote!(#call.await),
        (false, true) => call,
        (true, false) => quote!({
            #call.await;
            ::core::result::Result::Ok(())
        }),
        (false, false) => quote!({
            #call;
            ::core::result::Result::Ok(())
        }),
    };
    let configure = opts.config.map(|config| quote!(.configure(#config)));
    let run = if is_async {
        quote!(run)
    } else {
        quote!(run_sync)
    };
    let outer = if is_async {
        quote!(async move |#args_ident: #args_ty, #configs_ident: #runtime::_priv::ComponentConfigs| {
            #result
        })
    } else {
        quote!(move |#args_ident: #args_ty, #configs_ident: #runtime::_priv::ComponentConfigs| {
            #result
        })
    };

    Ok(quote! {
        #(#attrs)*
        #vis fn main() -> #runtime::_priv::eyre::Result<()> {
            #runtime::_priv::Runtime::new()
                #configure
                .#run(#outer)
        }
    })
}

fn validate(function: &ItemFn) -> syn::Result<()> {
    let sig = &function.sig;
    if sig.ident != "main" {
        return Err(syn::Error::new(
            sig.ident.span(),
            "#[main] must be used on a function named `main`",
        ));
    }
    if sig.constness.is_some() || sig.unsafety.is_some() || sig.abi.is_some() {
        return Err(syn::Error::new(
            sig.ident.span(),
            "#[main] supports only safe Rust functions, optionally async",
        ));
    }
    if !sig.generics.params.is_empty() || sig.generics.where_clause.is_some() {
        return Err(syn::Error::new(
            sig.generics.span(),
            "#[main] does not support generic functions",
        ));
    }
    if let Some(variadic) = &sig.variadic {
        return Err(syn::Error::new(
            variadic.span(),
            "#[main] does not support variadic functions",
        ));
    }
    if sig.inputs.len() > 2 {
        return Err(syn::Error::new(
            sig.inputs.span(),
            "#[main] accepts at most Args and ComponentConfigs parameters",
        ));
    }
    if let Some(receiver) = sig.inputs.iter().find_map(|arg| match arg {
        FnArg::Receiver(receiver) => Some(receiver),
        FnArg::Typed(_) => None,
    }) {
        return Err(syn::Error::new(
            receiver.span(),
            "#[main] does not support a self parameter",
        ));
    }
    Ok(())
}

fn is_unit(output: &ReturnType) -> bool {
    match output {
        ReturnType::Default => true,
        ReturnType::Type(_, ty) => {
            matches!(ty.as_ref(), Type::Tuple(tuple) if tuple.elems.is_empty())
        }
    }
}

fn runtime() -> syn::Path {
    eva_macros_common::resolve_crates(&["eva-rt", "eva"])
        .next()
        .map(|(_, path)| path)
        .unwrap_or_else(|| parse_quote!(::eva_rt))
}
