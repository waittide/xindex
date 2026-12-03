//! 插件运行时：把「翻译接口 / 元数据获取」的 provider 交给独立可执行文件实现。
//!
//! 形态对齐 Nu 插件协议（见 `plugins/protocol`）：插件是独立可执行文件，宿主以
//! `--stdio` 启动它，双方按行交换 JSON；宿主先握手取「签名」（插件自描述它实现了
//! 哪些 provider、字段如何配置），再按需 `run` 调用。插件进程按需拉起、空闲回收，
//! 签名在进程内缓存 —— 回收后仍能从注册表与设置界面看到该 provider。
//!
//! 内嵌 provider（LLM / OpenAI 兼容）不走插件，由宿主直接实现。

use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::Value;
use tokio::{
    io::BufReader,
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::{Mutex, OnceCell},
    time::timeout,
};
use tracing::{info, warn};
use xindex_plugin_protocol::{
    Call, ConfigField, ConfigFieldKind, Hello, HostMessage, Method, PluginError, PluginMessage, ProviderDescriptor,
    ProviderKind, Response, VERSION, compatible, read_message, write_message,
};

/// 插件可执行文件名前缀：宿主在自己所在目录里按该前缀发现插件。
const PLUGIN_PREFIX: &str = "xindex-plugin-";

/// 握手 + 取签名的超时（启动一个坏插件不能拖住请求）。
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// 单次 provider 调用的超时：插件内 HTTP 预算为 25s，这里留出余量。
const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// 插件进程空闲多久后回收（保留签名，下次调用再拉起）。
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);

/// 回收扫描间隔。
const REAP_INTERVAL: Duration = Duration::from_secs(30);

/// 内嵌 LLM provider 的 id（与前端既有 localStorage 配置保持一致）。
pub const LLM_PROVIDER_ID: &str = "openai";

/// 注册表里的一项：provider 自描述 + 来源。
#[derive(Debug, Clone, Serialize)]
pub struct ProviderEntry {
    #[serde(flatten)]
    pub descriptor: ProviderDescriptor,
    /// `builtin`，或提供它的插件可执行文件名。
    pub source:     String,
}

/// 插件注册表：发现插件、缓存签名、按 provider 路由调用。
#[derive(Debug)]
pub struct PluginRegistry {
    /// 命令行显式指定的插件路径（文件或目录）。
    explicit: Vec<PathBuf>,
    loaded:   OnceCell<Loaded>,
}

#[derive(Debug)]
struct Loaded {
    entries: Vec<ProviderEntry>,
    /// 每个插件进程一个槽位（签名已取到，进程可能尚未拉起或被回收）。
    slots:   Vec<Arc<Mutex<Slot>>>,
    /// provider id → 槽位下标。
    routes:  BTreeMap<String, usize>,
}

/// 单个插件的进程槽位。
#[derive(Debug)]
struct Slot {
    binary:    PathBuf,
    process:   Option<Process>,
    last_used: Instant,
}

/// 已拉起的插件进程与其 stdio 会话。
#[derive(Debug)]
struct Process {
    child:   Child,
    stdin:   ChildStdin,
    reader:  BufReader<ChildStdout>,
    next_id: u64,
}

impl PluginRegistry {
    pub fn new(explicit: Vec<PathBuf>) -> Self {
        Self {
            explicit,
            loaded: OnceCell::new(),
        }
    }

    /// 启动后台回收任务：插件进程空闲即结束，签名与注册表保持不变。
    pub fn spawn_reaper(self: &Arc<Self>) {
        let registry = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(REAP_INTERVAL).await;
                if let Some(loaded) = registry.loaded.get() {
                    for slot in &loaded.slots {
                        let mut slot = slot.lock().await;
                        if slot.process.is_some() && slot.last_used.elapsed() >= IDLE_TIMEOUT {
                            slot.stop();
                            info!(plugin = %slot.binary.display(), "插件进程空闲，已回收");
                        }
                    }
                }
            }
        });
    }

    /// 全部可用 provider：内嵌 + 已完成签名的插件（首次调用时才真正加载）。
    pub async fn providers(&self) -> Vec<ProviderEntry> {
        match self.load().await {
            Ok(loaded) => loaded.entries.clone(),
            Err(error) => {
                warn!(%error, "插件注册表加载失败");
                builtin_entries()
            }
        }
    }

    /// 调用某个 provider：内嵌 provider 返回 `Ok(None)`，由调用方自己处理。
    pub async fn run(&self, provider: &str, kind: &str, ctx: Value) -> Result<Option<Value>, PluginError> {
        if is_builtin(provider) {
            return Ok(None);
        }
        let loaded = self.load().await?;
        let Some(index) = loaded.routes.get(provider).copied() else {
            return Err(PluginError::new(
                "unknown_provider",
                format!("未注册的 provider：{provider}"),
            ));
        };
        let slot = Arc::clone(&loaded.slots[index]);
        let mut slot = slot.lock().await;
        let value = slot.call(kind, ctx).await?;
        Ok(Some(value))
    }

    /// 懒加载：发现插件、取签名，构建注册表。失败的部分只记日志，不拖垮服务。
    async fn load(&self) -> Result<&Loaded, PluginError> {
        self.loaded
            .get_or_try_init(|| async {
                let binaries = discover(&self.explicit);
                let mut entries = builtin_entries();
                let mut slots = Vec::new();
                let mut routes = BTreeMap::new();

                for binary in binaries {
                    match load_signature(&binary).await {
                        Ok((descriptors, process)) => {
                            let source = binary
                                .file_name()
                                .and_then(|name| name.to_str())
                                .unwrap_or_default()
                                .to_owned();
                            info!(plugin = %source, providers = descriptors.len(), "插件已加载");
                            for descriptor in descriptors {
                                if routes.contains_key(&descriptor.id) {
                                    warn!(
                                        id = %descriptor.id,
                                        plugin = %source,
                                        "provider id 已存在，忽略该插件的重复声明"
                                    );
                                    continue;
                                }
                                routes.insert(descriptor.id.clone(), slots.len());
                                entries.push(ProviderEntry {
                                    descriptor,
                                    source: source.clone(),
                                });
                            }
                            slots.push(Arc::new(Mutex::new(Slot {
                                binary,
                                process: Some(process),
                                last_used: Instant::now(),
                            })));
                        }
                        Err(error) => {
                            warn!(plugin = %binary.display(), %error, "插件加载失败，已跳过");
                        }
                    }
                }
                Ok(Loaded { entries, slots, routes })
            })
            .await
    }
}

impl Slot {
    /// 调用插件：需要时拉起进程，超时或协议出错则结束该进程（下次调用重新拉起）。
    async fn call(&mut self, kind: &str, ctx: Value) -> Result<Value, PluginError> {
        self.last_used = Instant::now();
        if self.process.is_none() {
            let (_, process) = load_signature(&self.binary).await?;
            self.process = Some(process);
        }
        let process = self.process.as_mut().expect("进程刚被拉起");
        let id = process.next_id;
        process.next_id += 1;
        let call = Call {
            id,
            method: Method::Run,
            kind: Some(kind.to_owned()),
            ctx: Some(ctx),
        };

        match process.request(&call, CALL_TIMEOUT).await {
            Ok(response) => match (response.ok, response.error) {
                (Some(value), _) => Ok(value),
                (None, Some(error)) => Err(error),
                (None, None) => Err(PluginError::new("empty_response", "插件既没有返回结果也没有返回错误")),
            },
            Err(error) => {
                // 超时或通信异常：进程状态不可信，直接结束，下次调用重新拉起。
                self.stop();
                Err(error)
            }
        }
    }

    /// 结束插件进程（签名与注册表不受影响）。
    fn stop(&mut self) {
        if let Some(mut process) = self.process.take() {
            let _ = process.child.start_kill();
        }
    }
}

impl Process {
    /// 发送一次调用并等待同 id 的响应。
    async fn request(&mut self, call: &Call, deadline: Duration) -> Result<Response, PluginError> {
        let Process { stdin, reader, .. } = self;
        write_message(stdin, &HostMessage::Call(call.clone()))
            .await
            .map_err(|error| PluginError::new("plugin_io", format!("向插件发送调用失败：{error}")))?;
        let response = timeout(deadline, read_response(reader, call.id))
            .await
            .map_err(|_| PluginError::new("plugin_timeout", "插件调用超时"))?
            .map_err(|error| PluginError::new("plugin_io", format!("读取插件响应失败：{error}")))?;
        response.ok_or_else(|| PluginError::new("plugin_exit", "插件在返回结果前退出了"))
    }
}

async fn read_response(
    reader: &mut BufReader<ChildStdout>,
    id: u64,
) -> Result<Option<Response>, xindex_plugin_protocol::ProtocolError> {
    while let Some(message) = read_message::<PluginMessage, _>(reader).await? {
        if let PluginMessage::Response(response) = message
            && response.id == id
        {
            return Ok(Some(response));
        }
    }
    Ok(None)
}

/// 拉起插件、完成握手并取签名。
async fn load_signature(binary: &Path) -> Result<(Vec<ProviderDescriptor>, Process), PluginError> {
    let mut process = spawn(binary).await?;
    let response = process
        .request(&Call::signature(0), HANDSHAKE_TIMEOUT)
        .await?;
    let value = response.ok.ok_or_else(|| {
        response
            .error
            .unwrap_or_else(|| PluginError::new("signature_failed", "插件未返回签名"))
    })?;
    let descriptors: Vec<ProviderDescriptor> = serde_json::from_value(value)
        .map_err(|error| PluginError::new("bad_signature", format!("插件签名解析失败：{error}")))?;
    Ok((descriptors, process))
}

/// 启动插件并完成 `hello` 握手（版本不兼容则拒绝）。
async fn spawn(binary: &Path) -> Result<Process, PluginError> {
    let mut child = Command::new(binary)
        .arg("--stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| PluginError::new("spawn_failed", format!("无法启动插件 {}：{error}", binary.display())))?;
    let mut stdin = child.stdin.take().expect("已接管 stdin");
    let stdout = child.stdout.take().expect("已接管 stdout");
    let mut reader = BufReader::new(stdout);

    write_message(&mut stdin, &HostMessage::Hello(Hello::local()))
        .await
        .map_err(|error| PluginError::new("plugin_io", format!("发送握手失败：{error}")))?;
    let hello = timeout(HANDSHAKE_TIMEOUT, read_hello(&mut reader))
        .await
        .map_err(|_| PluginError::new("handshake_timeout", "插件握手超时"))?
        .map_err(|error| PluginError::new("plugin_io", format!("读取握手失败：{error}")))?;
    let remote = hello.ok_or_else(|| PluginError::new("plugin_exit", "插件在握手前退出"))?;
    if remote.protocol != xindex_plugin_protocol::PROTOCOL {
        return Err(PluginError::new(
            "bad_protocol",
            format!("不是 XIndex 插件（protocol={}）", remote.protocol),
        ));
    }
    if !compatible(&remote.version, VERSION) {
        return Err(PluginError::new(
            "incompatible_version",
            format!("插件版本 {} 与宿主 {} 不兼容", remote.version, VERSION),
        ));
    }

    Ok(Process {
        child,
        stdin,
        reader,
        next_id: 1,
    })
}

async fn read_hello(
    reader: &mut BufReader<ChildStdout>,
) -> Result<Option<Hello>, xindex_plugin_protocol::ProtocolError> {
    while let Some(message) = read_message::<PluginMessage, _>(reader).await? {
        if let PluginMessage::Hello(hello) = message {
            return Ok(Some(hello));
        }
    }
    Ok(None)
}

/// 内嵌 provider（不走插件）。
fn builtin_entries() -> Vec<ProviderEntry> {
    vec![ProviderEntry {
        descriptor: ProviderDescriptor {
            id:         LLM_PROVIDER_ID.to_owned(),
            name:       "LLM（OpenAI 兼容）".to_owned(),
            version:    VERSION.to_owned(),
            kind:       ProviderKind::Translate,
            categories: Vec::new(),
            config:     vec![
                ConfigField {
                    key:      "endpoint".to_owned(),
                    label:    "接口地址".to_owned(),
                    kind:     ConfigFieldKind::Text,
                    default:  Some("https://api.openai.com/v1".to_owned()),
                    required: false,
                },
                ConfigField {
                    key:      "key".to_owned(),
                    label:    "API Key".to_owned(),
                    kind:     ConfigFieldKind::Password,
                    default:  None,
                    required: true,
                },
                ConfigField {
                    key:      "model".to_owned(),
                    label:    "模型".to_owned(),
                    kind:     ConfigFieldKind::Text,
                    default:  Some("gpt-4o-mini".to_owned()),
                    required: false,
                },
            ],
        },
        source:     "builtin".to_owned(),
    }]
}

/// 该 provider 是否由宿主内嵌实现。
pub fn is_builtin(provider: &str) -> bool {
    provider == LLM_PROVIDER_ID
}

/// 发现插件可执行文件：显式路径优先，其次宿主自身所在目录（`xindex-plugin-*`）。
fn discover(explicit: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for path in explicit {
        if path.is_dir() {
            for entry in std::fs::read_dir(path).into_iter().flatten().flatten() {
                let candidate = entry.path();
                if is_plugin_binary(&candidate) {
                    found.push(candidate);
                }
            }
        } else if is_plugin_binary(path) {
            found.push(path.clone());
        } else {
            warn!(path = %path.display(), "--plugin 不是插件可执行文件，已忽略");
        }
    }
    if let Some(directory) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        for entry in std::fs::read_dir(&directory)
            .into_iter()
            .flatten()
            .flatten()
        {
            let candidate = entry.path();
            if is_plugin_binary(&candidate) {
                found.push(candidate);
            }
        }
    }

    // 去重：同一文件可能既被显式指定又位于宿主目录
    let mut seen = HashSet::new();
    found.retain(|path| seen.insert(std::fs::canonicalize(path).unwrap_or_else(|_| path.clone())));
    found.sort();
    found
}

fn is_plugin_binary(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let named = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(PLUGIN_PREFIX));
    named && is_executable(path)
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(_path: &Path) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_registry_only_contains_the_embedded_llm() {
        let entries = builtin_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].descriptor.id, LLM_PROVIDER_ID);
        assert_eq!(entries[0].source, "builtin");
        assert!(is_builtin("openai"));
        assert!(!is_builtin("deepl"));
    }

    #[test]
    fn plugin_binaries_are_recognized_by_name_and_bit() {
        let directory = std::env::temp_dir().join(format!("xindex-plugin-test-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let plugin = directory.join(format!("{PLUGIN_PREFIX}translate"));
        std::fs::write(&plugin, b"#!/bin/sh\n").unwrap();
        let not_plugin = directory.join("xindex");
        std::fs::write(&not_plugin, b"#!/bin/sh\n").unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&plugin, std::fs::Permissions::from_mode(0o755)).unwrap();
            std::fs::set_permissions(&not_plugin, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        assert!(is_plugin_binary(&plugin));
        assert!(!is_plugin_binary(&not_plugin), "没有前缀的文件不算插件");

        let discovered = discover(std::slice::from_ref(&directory));
        assert_eq!(discovered, vec![plugin.clone()]);

        // 显式给一个非插件文件时忽略，不报错
        assert!(discover(&[not_plugin]).is_empty());
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[tokio::test]
    async fn call_to_unknown_provider_fails_without_spawning() {
        let registry = PluginRegistry::new(Vec::new());
        let error = registry
            .run("deepl", "translate", Value::Null)
            .await
            .expect_err("未注册的 provider 必须报错");
        assert_eq!(error.code, "unknown_provider");
        // 内嵌 provider 交给调用方处理
        assert!(
            registry
                .run(LLM_PROVIDER_ID, "translate", Value::Null)
                .await
                .unwrap()
                .is_none()
        );
    }
}
