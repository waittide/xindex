//! XIndex 插件协议（形态对齐 Nu 插件协议：可执行文件 + stdio JSON）。
//!
//! 插件是**独立可执行文件**，宿主以 `--stdio` 启动它，双方按行交换 JSON 消息：
//!
//! 1. 双方各发一次 `hello` 握手（`protocol` + `version` + `features`）；宿主按
//!    semver caret 规则判断兼容性，不兼容则拒绝加载（与 Nu 一致）。
//! 2. 宿主发 `call`/`signature` 取插件自描述：它实现了哪些 provider、每个 provider
//!    的类型/分类/配置字段。宿主用这份签名驱动注册表与设置界面，**插件不需要磁盘清单**。
//! 3. 宿主发 `call`/`run`（`kind` + `ctx`）调用某个 provider，插件回 `response`
//!    （`ok` 或 `error`）。
//!
//! 输出一行一个 JSON 对象且以换行结尾；输入容忍任意空白与空行（Nu 的 JSON 编码约定）。

use std::{fmt, future::Future, io, pin::Pin, sync::Arc};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};

/// 协议标识：出现在双方的 `hello.protocol` 中。
pub const PROTOCOL: &str = "xindex-plugin";

/// 本 crate 实现的协议版本（宿主与插件共用同一份常量）。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// semver caret 兼容判定（与 Nu 相同）：`0.x.y` 只兼容同 minor，`x.y.z`（x>0）只兼容同 major。
/// 预发布后缀（如 `1.0.0-nightly.1`）忽略。
pub fn compatible(plugin_version: &str, host_version: &str) -> bool {
    let (Some(plugin), Some(host)) = (parse_version(plugin_version), parse_version(host_version)) else {
        return false;
    };
    match (plugin.0, host.0) {
        (0, 0) => plugin.1 == host.1,
        (0, _) | (_, 0) => false,
        (major, other) => major == other,
    }
}

fn parse_version(value: &str) -> Option<(u64, u64)> {
    let core = value.trim().split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor))
}

/// 握手消息：双方各发一次。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: String,
    pub version:  String,
    #[serde(default)]
    pub features: Vec<String>,
}

impl Hello {
    /// 本机握手内容。
    pub fn local() -> Self {
        Self {
            protocol: PROTOCOL.to_owned(),
            version:  VERSION.to_owned(),
            features: Vec::new(),
        }
    }
}

/// 宿主 → 插件 的消息。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostMessage {
    Hello(Hello),
    Call(Call),
}

/// 插件 → 宿主 的消息。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginMessage {
    Hello(Hello),
    Response(Response),
}

/// 一次调用：`id` 由宿主分配，插件的响应必须带回同一个 `id`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub id:     u64,
    pub method: Method,
    /// `run` 的调用类型：`translate` / `search`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind:   Option<String>,
    /// `run` 的上下文（形如 [`TranslateContext`] / [`SearchContext`]）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ctx:    Option<Value>,
}

/// 调用方法：取签名或执行 provider。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Signature,
    Run,
}

impl Call {
    pub fn signature(id: u64) -> Self {
        Self {
            id,
            method: Method::Signature,
            kind: None,
            ctx: None,
        }
    }

    pub fn run(id: u64, kind: &str, ctx: impl Serialize) -> Result<Self, ProtocolError> {
        Ok(Self {
            id,
            method: Method::Run,
            kind: Some(kind.to_owned()),
            ctx: Some(serde_json::to_value(ctx)?),
        })
    }
}

/// 调用响应：`ok` 与 `error` 恰有其一。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub id:    u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok:    Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<PluginError>,
}

impl Response {
    pub fn ok(id: u64, value: Value) -> Self {
        Self {
            id,
            ok: Some(value),
            error: None,
        }
    }

    pub fn error(id: u64, error: PluginError) -> Self {
        Self {
            id,
            ok: None,
            error: Some(error),
        }
    }
}

/// 插件错误：`code` 供宿主区分（如 `deepl::auth`），`message` 直接给用户看。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginError {
    pub code:    String,
    pub message: String,
}

impl PluginError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code:    code.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for PluginError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}（{}）", self.message, self.code)
    }
}

impl std::error::Error for PluginError {}

/// provider 类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Translate,
    Metadata,
}

/// provider 自描述：宿主用它生成注册表与设置界面。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderDescriptor {
    pub id:         String,
    pub name:       String,
    #[serde(default)]
    pub version:    String,
    pub kind:       ProviderKind,
    /// 元数据源支持的分类：`novels` / `movies` / `shows`。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config:     Vec<ConfigField>,
}

/// 配置字段：设置界面按此渲染，值由前端存储并按调用下发。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigField {
    pub key:      String,
    pub label:    String,
    #[serde(rename = "type", default)]
    pub kind:     ConfigFieldKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default:  Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub required: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigFieldKind {
    #[default]
    Text,
    Password,
}

/// 翻译调用上下文。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranslateContext {
    pub provider: String,
    pub text:     String,
    pub target:   String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source:   Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key:      Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model:    Option<String>,
}

/// 元数据搜索调用上下文。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchContext {
    pub source:   String,
    #[serde(default)]
    pub keyword:  String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id:       Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key:      Option<String>,
}

/// 一条元数据候选（字段与前端既有契约一致）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub source_id: String,
    pub title:     String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_cn:  Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date:      Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary:   Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image:     Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url:       Option<String>,
}

/// 插件实现者要处理的一次调用。
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Translate(TranslateContext),
    Search(SearchContext),
}

/// 插件的返回值。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Outcome {
    Translated { text: String },
    Searched { items: Vec<Candidate> },
}

impl Outcome {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Translated { text: text.into() }
    }

    pub fn items(items: Vec<Candidate>) -> Self {
        Self::Searched { items }
    }
}

/// 插件实现者的处理函数类型。
pub type Handler =
    Arc<dyn Fn(Request) -> Pin<Box<dyn Future<Output = Result<Outcome, PluginError>> + Send>> + Send + Sync>;

/// 协议层错误（IO / JSON）。
#[derive(Debug)]
pub enum ProtocolError {
    Io(io::Error),
    Json(serde_json::Error),
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "插件通信失败：{error}"),
            Self::Json(error) => write!(formatter, "插件消息解析失败：{error}"),
        }
    }
}

impl std::error::Error for ProtocolError {}

impl From<io::Error> for ProtocolError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for ProtocolError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// 读一条消息：跳过空行，读到 EOF 返回 `None`。
pub async fn read_message<T: DeserializeOwned, R: AsyncBufRead + Unpin>(
    reader: &mut R,
) -> Result<Option<T>, ProtocolError> {
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).await? == 0 {
            return Ok(None);
        }
        if line.trim().is_empty() {
            continue;
        }
        return serde_json::from_str(line.trim())
            .map(Some)
            .map_err(ProtocolError::from);
    }
}

/// 写一条消息：一行 JSON，以换行结尾并立即 flush。
pub async fn write_message<T: Serialize, W: AsyncWrite + Unpin>(
    writer: &mut W,
    message: &T,
) -> Result<(), ProtocolError> {
    let mut line = serde_json::to_string(message)?;
    line.push('\n');
    writer.write_all(line.as_bytes()).await?;
    writer.flush().await?;
    Ok(())
}

/// 插件侧主循环：握手、应答签名与调用，直到 stdin 关闭。
pub async fn serve(providers: Vec<ProviderDescriptor>, handler: Handler) -> Result<(), ProtocolError> {
    let mut input = tokio::io::BufReader::new(tokio::io::stdin());
    let mut output = tokio::io::stdout();
    while let Some(message) = read_message::<HostMessage, _>(&mut input).await? {
        match message {
            HostMessage::Hello(_) => {
                // 兼容性由宿主判定：这里只上报自身版本，宿主不兼容时会结束通信。
                write_message(&mut output, &PluginMessage::Hello(Hello::local())).await?;
            }
            HostMessage::Call(call) => {
                let response = respond(&providers, &handler, &call).await;
                write_message(&mut output, &PluginMessage::Response(response)).await?;
            }
        }
    }
    Ok(())
}

async fn respond(providers: &[ProviderDescriptor], handler: &Handler, call: &Call) -> Response {
    let id = call.id;
    let result = match call.method {
        Method::Signature => serde_json::to_value(providers)
            .map_err(|error| PluginError::new("encode_signature", format!("签名序列化失败：{error}"))),
        Method::Run => match to_request(call) {
            Err(error) => Err(error),
            Ok(request) => match (handler)(request).await {
                Err(error) => Err(error),
                Ok(outcome) => serde_json::to_value(outcome)
                    .map_err(|error| PluginError::new("encode_outcome", format!("返回值序列化失败：{error}"))),
            },
        },
    };
    match result {
        Ok(value) => Response::ok(id, value),
        Err(error) => Response::error(id, error),
    }
}

fn to_request(call: &Call) -> Result<Request, PluginError> {
    let ctx = call.ctx.clone().unwrap_or(Value::Null);
    match call.kind.as_deref() {
        Some("translate") => serde_json::from_value(ctx)
            .map(Request::Translate)
            .map_err(|error| PluginError::new("bad_context", format!("translate 上下文解析失败：{error}"))),
        Some("search") => serde_json::from_value(ctx)
            .map(Request::Search)
            .map_err(|error| PluginError::new("bad_context", format!("search 上下文解析失败：{error}"))),
        other => Err(PluginError::new(
            "bad_kind",
            format!("未知调用类型：{}", other.unwrap_or("<缺失>")),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compat_follows_nu_caret_rule() {
        // 0.x：必须同 minor
        assert!(compatible("0.116.2", "0.116.0"));
        assert!(!compatible("0.117.0", "0.116.0"));
        // 0.x 只看 minor（Nu 文档的措辞：差异在 major 才不兼容）
        assert!(compatible("0.0.1", "0.0.2"));
        // 1.x：同 major 即可
        assert!(compatible("1.3.0", "1.2.0"));
        assert!(compatible("1.2.0", "1.9.9"));
        assert!(!compatible("2.0.0", "1.9.9"));
        // 预发布后缀忽略；非法版本不兼容
        assert!(compatible("1.0.0-nightly.3", "1.0.9"));
        assert!(!compatible("hello", "1.0.0"));
    }

    #[test]
    fn messages_use_the_documented_json_shape() {
        let hello = serde_json::to_string(&HostMessage::Hello(Hello::local())).unwrap();
        assert_eq!(
            hello,
            format!("{{\"hello\":{{\"protocol\":\"xindex-plugin\",\"version\":\"{VERSION}\",\"features\":[]}}}}")
        );

        let signature = serde_json::to_value(HostMessage::Call(Call::signature(7))).unwrap();
        assert_eq!(signature["call"]["id"], 7);
        assert_eq!(signature["call"]["method"], "signature");
        assert!(signature["call"].get("ctx").is_none(), "空字段不应出现在线上格式中");

        let run = Call::run(
            8,
            "translate",
            TranslateContext {
                provider: "deepl".into(),
                text:     "你好".into(),
                target:   "en".into(),
                source:   None,
                endpoint: None,
                key:      None,
                model:    None,
            },
        )
        .unwrap();
        let value = serde_json::to_value(HostMessage::Call(run.clone())).unwrap();
        assert_eq!(value["call"]["kind"], "translate");
        assert_eq!(value["call"]["ctx"]["provider"], "deepl");
        let decoded: HostMessage = serde_json::from_value(value).unwrap();
        assert_eq!(decoded, HostMessage::Call(run));

        let ok = serde_json::to_value(PluginMessage::Response(Response::ok(
            8,
            serde_json::json!({ "text": "Hello" }),
        )))
        .unwrap();
        assert_eq!(ok["response"]["ok"]["text"], "Hello");
        assert!(ok["response"].get("error").is_none());

        let failure = serde_json::to_value(PluginMessage::Response(Response::error(
            9,
            PluginError::new("deepl::auth", "Key 无效"),
        )))
        .unwrap();
        assert_eq!(failure["response"]["error"]["code"], "deepl::auth");
        assert!(failure["response"].get("ok").is_none());
    }

    #[test]
    fn descriptors_carry_config_field_types() {
        let descriptor = ProviderDescriptor {
            id:         "deepl".into(),
            name:       "DeepL".into(),
            version:    "1.0.0".into(),
            kind:       ProviderKind::Translate,
            categories: Vec::new(),
            config:     vec![
                ConfigField {
                    key:      "endpoint".into(),
                    label:    "接口地址".into(),
                    kind:     ConfigFieldKind::Text,
                    default:  Some("https://api-free.deepl.com".into()),
                    required: false,
                },
                ConfigField {
                    key:      "key".into(),
                    label:    "API Key".into(),
                    kind:     ConfigFieldKind::Password,
                    default:  None,
                    required: true,
                },
            ],
        };
        let value = serde_json::to_value(&descriptor).unwrap();
        assert_eq!(value["kind"], "translate");
        assert_eq!(value["config"][1]["type"], "password");
        assert_eq!(value["config"][1]["required"], true);
        assert!(
            value["config"][0].get("required").is_none(),
            "false 不必出现在线上格式中"
        );
        assert_eq!(serde_json::from_value::<ProviderDescriptor>(value).unwrap(), descriptor);
    }

    #[tokio::test]
    async fn framing_round_trips_over_a_byte_stream() {
        let mut buffer: Vec<u8> = Vec::new();
        write_message(&mut buffer, &HostMessage::Hello(Hello::local()))
            .await
            .unwrap();
        write_message(&mut buffer, &HostMessage::Call(Call::signature(1)))
            .await
            .unwrap();
        assert!(buffer.ends_with(b"\n"), "消息必须以换行结尾");

        let mut reader = tokio::io::BufReader::new(buffer.as_slice());
        assert_eq!(
            read_message::<HostMessage, _>(&mut reader).await.unwrap(),
            Some(HostMessage::Hello(Hello::local()))
        );
        assert_eq!(
            read_message::<HostMessage, _>(&mut reader).await.unwrap(),
            Some(HostMessage::Call(Call::signature(1)))
        );
        assert_eq!(read_message::<HostMessage, _>(&mut reader).await.unwrap(), None);
    }

    #[tokio::test]
    async fn blank_lines_are_ignored_and_bad_json_fails() {
        let mut reader =
            tokio::io::BufReader::new("\n  \n{\"hello\":{\"protocol\":\"p\",\"version\":\"1.0.0\"}}\n".as_bytes());
        assert_eq!(
            read_message::<HostMessage, _>(&mut reader).await.unwrap(),
            Some(HostMessage::Hello(Hello {
                protocol: "p".into(),
                version:  "1.0.0".into(),
                features: Vec::new(),
            }))
        );

        let mut broken = tokio::io::BufReader::new("not json\n".as_bytes());
        assert!(matches!(
            read_message::<HostMessage, _>(&mut broken).await,
            Err(ProtocolError::Json(_))
        ));
    }

    #[tokio::test]
    async fn respond_answers_signature_and_run() {
        let providers = vec![ProviderDescriptor {
            id:         "mymemory".into(),
            name:       "MyMemory".into(),
            version:    "1.0.0".into(),
            kind:       ProviderKind::Translate,
            categories: Vec::new(),
            config:     Vec::new(),
        }];
        let handler: Handler = Arc::new(|request| {
            Box::pin(async move {
                match request {
                    Request::Translate(context) => Ok(Outcome::text(format!("译:{}", context.text))),
                    Request::Search(_) => Err(PluginError::new("unsupported", "不支持搜索")),
                }
            })
        });

        let signature = respond(&providers, &handler, &Call::signature(1)).await;
        assert_eq!(signature.ok.unwrap()[0]["id"], "mymemory");

        let run = Call::run(
            2,
            "translate",
            TranslateContext {
                provider: "mymemory".into(),
                text:     "hi".into(),
                target:   "zh-Hans".into(),
                source:   Some("en".into()),
                endpoint: None,
                key:      None,
                model:    None,
            },
        )
        .unwrap();
        let answered = respond(&providers, &handler, &run).await;
        assert_eq!(answered.ok.unwrap()["text"], "译:hi");

        let unknown = respond(
            &providers,
            &handler,
            &Call {
                id:     3,
                method: Method::Run,
                kind:   Some("nope".into()),
                ctx:    None,
            },
        )
        .await;
        assert_eq!(unknown.error.unwrap().code, "bad_kind");
    }
}
