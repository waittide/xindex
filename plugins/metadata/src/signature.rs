//! provider 签名：宿主用它生成注册表与设置界面。

use xindex_plugin_protocol::{ConfigField, ConfigFieldKind, ProviderDescriptor, ProviderKind};

/// 插件声明的全部元数据 provider。
pub fn descriptors() -> Vec<ProviderDescriptor> {
    vec![
        descriptor(
            "bangumi",
            "Bangumi",
            &["novels", "movies", "shows"],
            vec![endpoint(None), key(false)],
        ),
        descriptor("tmdb", "TMDB", &["movies", "shows"], vec![endpoint(None), key(true)]),
    ]
}

fn descriptor(id: &str, name: &str, categories: &[&str], config: Vec<ConfigField>) -> ProviderDescriptor {
    ProviderDescriptor {
        id: id.to_owned(),
        name: name.to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        kind: ProviderKind::Metadata,
        categories: categories.iter().map(|item| (*item).to_owned()).collect(),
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
    fn declares_bangumi_and_tmdb_with_categories() {
        let descriptors = descriptors();
        let ids = descriptors
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(ids, ["bangumi", "tmdb"]);
        assert!(
            descriptors
                .iter()
                .all(|item| item.kind == ProviderKind::Metadata)
        );
        assert!(
            descriptors
                .iter()
                .all(|item| item.version == env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(descriptors[0].categories, ["novels", "movies", "shows"]);
        assert_eq!(descriptors[1].categories, ["movies", "shows"]);
    }

    #[test]
    fn config_fields_match_contract() {
        let descriptors = descriptors();

        let bangumi = &descriptors[0];
        assert_eq!(bangumi.config.len(), 2);
        assert_eq!(bangumi.config[0].key, "endpoint");
        assert_eq!(bangumi.config[0].kind, ConfigFieldKind::Text);
        assert_eq!(bangumi.config[0].default, None);
        assert_eq!(bangumi.config[1].key, "key");
        assert_eq!(bangumi.config[1].kind, ConfigFieldKind::Password);
        assert!(!bangumi.config[1].required);

        let tmdb = &descriptors[1];
        assert_eq!(tmdb.config.len(), 2);
        assert_eq!(tmdb.config[0].key, "endpoint");
        assert_eq!(tmdb.config[1].key, "key");
        assert!(tmdb.config[1].required);
    }
}
