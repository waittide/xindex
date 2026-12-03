//! 按 `ctx.source` 分发元数据搜索请求。

use xindex_plugin_protocol::{Candidate, PluginError, SearchContext};

use crate::{bangumi, errors, tmdb};

/// 把一次元数据搜索分发到对应 provider 实现。
pub async fn search(ctx: &SearchContext) -> Result<Vec<Candidate>, PluginError> {
    match ctx.source.as_str() {
        "bangumi" => bangumi::search(ctx).await,
        "tmdb" => tmdb::search(ctx).await,
        other => Err(errors::scoped(
            "metadata",
            "source",
            format!("不支持的元数据源：{other}"),
        )),
    }
}
