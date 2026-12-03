//! 翻译插件：以 stdio JSON 协议向宿主声明并执行 MyMemory / Google2 / DeepL provider。
//!
//! 宿主以 `--stdio` 启动本可执行文件（其余参数一律忽略）；日志走 stderr，stdout 只放协议消息。

mod deepl;
mod errors;
mod google2;
mod http;
mod lang;
mod mymemory;
mod providers;
mod signature;

use std::{process::ExitCode, sync::Arc};

use xindex_plugin_protocol::{Handler, Outcome, Request, serve};

#[tokio::main]
async fn main() -> ExitCode {
    init_tracing();
    match serve(signature::descriptors(), handler()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("翻译插件退出：{error}");
            ExitCode::FAILURE
        }
    }
}

/// 初始化 stderr 日志（stdout 只用于协议消息）；级别可用 `RUST_LOG` 控制。
fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_target(false)
        .compact()
        .init();
}

fn handler() -> Handler {
    Arc::new(|request| {
        Box::pin(async move {
            match request {
                Request::Translate(ctx) => providers::translate(&ctx).await.map(Outcome::text),
                Request::Search(_) => Err(errors::scoped("translate", "kind", "翻译插件不支持元数据搜索")),
            }
        })
    })
}
