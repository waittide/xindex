//! provider 签名：宿主用它生成注册表与设置界面。

use xindex_plugin_protocol::{ConfigField, ConfigFieldKind, ProviderDescriptor, ProviderKind};

/// 插件声明的全部翻译 provider。
pub fn descriptors() -> Vec<ProviderDescriptor> {
    vec![
        descriptor("mymemory", "MyMemory", vec![endpoint(None), key(false)]),
        descriptor("google2", "Google2", vec![endpoint(None)]),
        descriptor(
            "deepl",
            "DeepL",
            vec![endpoint(Some("https://api-free.deepl.com")), key(true)],
        ),
    ]
}

fn descriptor(id: &str, name: &str, config: Vec<ConfigField>) -> ProviderDescriptor {
    ProviderDescriptor {
        id: id.to_owned(),
        name: name.to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        kind: ProviderKind::Translate,
        categories: Vec::new(),
        config,
    }
}

/// 接口地址字段：留空表示使用官方地址。
fn endpoint(default: Option<&str>) -> ConfigField {
    ConfigField {
        key:      "endpoint".to_owned(),
        label:    "接口地址".to_owned(),
        kind:     ConfigFieldKind::Text,
        default:  default.map(str::to_owned),
        required: false,
    }
}

fn key(required: bool) -> ConfigField {
    ConfigField {
        key: "key".to_owned(),
        label: "API Key".to_owned(),
        kind: ConfigFieldKind::Password,
        default: None,
        required,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declares_three_translate_providers() {
        let descriptors = descriptors();
        let ids = descriptors
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(ids, ["mymemory", "google2", "deepl"]);
        assert!(
            descriptors
                .iter()
                .all(|item| item.kind == ProviderKind::Translate)
        );
        assert!(descriptors.iter().all(|item| item.categories.is_empty()));
        assert!(
            descriptors
                .iter()
                .all(|item| item.version == env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn config_fields_match_contract() {
        let descriptors = descriptors();

        let mymemory = &descriptors[0];
        assert_eq!(mymemory.config.len(), 2);
        assert_eq!(mymemory.config[0].key, "endpoint");
        assert_eq!(mymemory.config[0].kind, ConfigFieldKind::Text);
        assert_eq!(mymemory.config[0].default, None);
        assert!(!mymemory.config[0].required);
        assert_eq!(mymemory.config[1].key, "key");
        assert_eq!(mymemory.config[1].kind, ConfigFieldKind::Password);
        assert!(!mymemory.config[1].required);

        let google2 = &descriptors[1];
        assert_eq!(google2.config.len(), 1);
        assert_eq!(google2.config[0].key, "endpoint");
        assert_eq!(google2.config[0].default, None);

        let deepl = &descriptors[2];
        assert_eq!(deepl.config.len(), 2);
        assert_eq!(deepl.config[0].default.as_deref(), Some("https://api-free.deepl.com"));
        assert!(deepl.config[1].required);
    }
}
