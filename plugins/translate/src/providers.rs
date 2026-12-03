//! 按 `ctx.provider` 分发翻译请求。

use xindex_plugin_protocol::{PluginError, TranslateContext};

use crate::{deepl, errors, google2, mymemory};

/// 把一次翻译调用分发到对应 provider 实现。
pub async fn translate(ctx: &TranslateContext) -> Result<String, PluginError> {
    match ctx.provider.as_str() {
        "mymemory" => mymemory::translate(ctx).await,
        "google2" => google2::translate(ctx).await,
        "deepl" => deepl::translate(ctx).await,
        other => Err(errors::scoped(
            "translate",
            "provider",
            format!("不支持的翻译接口：{other}"),
        )),
    }
}
