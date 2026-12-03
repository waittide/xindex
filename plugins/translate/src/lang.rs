//! 语言代码映射到各翻译服务所用格式（`zh-Hans` → `zh-CN` 等）。

/// MyMemory 的语言代码映射：简繁中文归一，其余原样返回。
pub fn map_lang(code: &str) -> String {
    match code.trim() {
        "zh-Hans" => "zh-CN".to_owned(),
        "zh-Hant" => "zh-TW".to_owned(),
        "zh" => "zh-CN".to_owned(),
        other => other.to_owned(),
    }
}

/// Google2 的目标语言映射：只处理简繁，其余原样（不做大小写转换）。
pub fn google_target(code: &str) -> &str {
    match code {
        "zh-Hans" => "zh-CN",
        "zh-Hant" => "zh-TW",
        other => other,
    }
}

/// DeepL 的目标语言映射：简繁用其专用代码，其余转大写。
pub fn deepl_target(code: &str) -> String {
    match code {
        "zh-Hans" => "ZH-HANS".to_owned(),
        "zh-Hant" => "ZH-HANT".to_owned(),
        other => other.to_uppercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_lang_normalizes_chinese_and_trims() {
        assert_eq!(map_lang("zh-Hans"), "zh-CN");
        assert_eq!(map_lang("zh-Hant"), "zh-TW");
        assert_eq!(map_lang("zh"), "zh-CN");
        assert_eq!(map_lang("  en "), "en");
        assert_eq!(map_lang("ja"), "ja");
        assert_eq!(map_lang("pt-BR"), "pt-BR");
    }

    #[test]
    fn google_target_only_maps_chinese() {
        assert_eq!(google_target("zh-Hans"), "zh-CN");
        assert_eq!(google_target("zh-Hant"), "zh-TW");
        // 与现状一致：不 trim、不改大小写
        assert_eq!(google_target(" en "), " en ");
        assert_eq!(google_target("EN"), "EN");
    }

    #[test]
    fn deepl_target_uppercases_non_chinese() {
        assert_eq!(deepl_target("zh-Hans"), "ZH-HANS");
        assert_eq!(deepl_target("zh-Hant"), "ZH-HANT");
        assert_eq!(deepl_target("en"), "EN");
        assert_eq!(deepl_target("pt-br"), "PT-BR");
    }
}
