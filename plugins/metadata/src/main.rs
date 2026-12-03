//! 元数据插件：以 stdio JSON 协议向宿主声明并执行 Bangumi / TMDB provider。
//!
//! 宿主以 `--stdio` 启动本可执行文件（其余参数一律忽略）；日志走 stderr，stdout 只放协议消息。

mod bangumi;
mod errors;
mod http;
mod providers;
mod signature;
mod tmdb;

use std::{process::ExitCode, sync::Arc};

use xindex_plugin_protocol::{Handler, Outcome, Request, serve};

#[tokio::main]
async fn main() -> ExitCode {
    init_tracing();
    match serve(signature::descriptors(), handler()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("元数据插件退出：{error}");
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
                Request::Search(ctx) => providers::search(&ctx).await.map(Outcome::items),
                Request::Translate(_) => Err(errors::scoped("metadata", "kind", "元数据插件不支持翻译调用")),
            }
        })
    })
}
