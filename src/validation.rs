use std::collections::HashSet;

use serde::Serialize;

use crate::models::{
    Episode, Images, Item, MediaDownload, MetadataSource, Movie, NovelDownload, NumberedMembers, Platform, Show, Title,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ValidationIssue {
    pub id:      Option<u64>,
    pub code:    String,
    pub message: String,
}

impl ValidationIssue {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            id:      None,
            code:    code.into(),
            message: message.into(),
        }
    }

    pub fn at(mut self, id: u64) -> Self {
        self.id = Some(id);
        self
    }
}

pub fn validate_item(item: &Item) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    if item.id() == 0 {
        issues.push(ValidationIssue::new("invalid_id", "ID 必须为正整数"));
    }
    if item.year().is_some_and(|year| !(1..=9999).contains(&year)) {
        issues.push(ValidationIssue::new(
            "invalid_year",
            format!("年份必须在 1 至 9999 之间，实际为 {:?}", item.year()),
        ));
    }

    match item {
        Item::Novel(novel) => {
            validate_title(&novel.title, &mut issues);
            validate_optional_text(novel.date.as_deref(), "date", &mut issues);
            validate_summary(novel.summary.as_ref(), &mut issues);
            if novel.authors.is_empty() {
                issues.push(ValidationIssue::new("empty_authors", "authors 必须至少包含一位作者"));
            }
            for author in &novel.authors {
                validate_non_empty(author, "作者", &mut issues);
            }
            for platform in &novel.platforms {
                validate_platform(platform, &mut issues);
            }
            validate_novel_downloads(&novel.downloads, &mut issues);
        }
        Item::Movie(movie) => validate_movie(movie, &mut issues),
        Item::Show(show) => validate_show(show, &mut issues),
        Item::Episode(episode) => validate_episode(episode, &mut issues),
        Item::NovelCollection(collection) => {
            validate_title(&collection.title, &mut issues);
            validate_summary(collection.summary.as_ref(), &mut issues);
            validate_numbered_members(&collection.volumes, "volumes", &mut issues);
        }
        Item::MovieCollection(collection) => {
            validate_title(&collection.title, &mut issues);
            validate_summary(collection.summary.as_ref(), &mut issues);
            validate_numbered_members(&collection.installments, "installments", &mut issues);
        }
        Item::ShowCollection(collection) => {
            validate_title(&collection.title, &mut issues);
            validate_summary(collection.summary.as_ref(), &mut issues);
            validate_numbered_members(&collection.seasons, "seasons", &mut issues);
        }
    }

    issues
}

fn validate_movie(movie: &Movie, issues: &mut Vec<ValidationIssue>) {
    validate_title(&movie.title, issues);
    validate_languages(&movie.languages, "languages", issues);
    validate_optional_text(movie.platform.as_deref(), "platform", issues);
    validate_optional_text(movie.date.as_deref(), "date", issues);
    validate_summary(movie.summary.as_ref(), issues);
    validate_images(movie.images.as_ref(), issues);
    validate_tags(&movie.tags, issues);
    validate_metadata_sources(&movie.metadata_sources, issues);
    validate_media_downloads(&movie.downloads, issues);
}

fn validate_show(show: &Show, issues: &mut Vec<ValidationIssue>) {
    validate_title(&show.title, issues);
    validate_languages(&show.languages, "languages", issues);
    validate_optional_text(show.platform.as_deref(), "platform", issues);
    validate_optional_text(show.date.as_deref(), "date", issues);
    validate_summary(show.summary.as_ref(), issues);
    validate_images(show.images.as_ref(), issues);
    validate_tags(&show.tags, issues);
    validate_metadata_sources(&show.metadata_sources, issues);
    validate_media_downloads(&show.downloads, issues);
}

fn validate_episode(episode: &Episode, issues: &mut Vec<ValidationIssue>) {
    if episode.show_id == 0 {
        issues.push(ValidationIssue::new("invalid_show_id", "show_id 必须为正整数"));
    }
    if !episode.sort.is_finite() || episode.sort < 0.0 {
        issues.push(ValidationIssue::new(
            "invalid_sort",
            format!("sort 必须为非负数字，实际为 {}", episode.sort),
        ));
    }
    validate_title(&episode.title, issues);
    validate_summary(episode.summary.as_ref(), issues);
    validate_media_downloads(&episode.downloads, issues);
}

pub fn is_valid_language(value: &str) -> bool {
    let mut parts = value.split('-');
    let Some(primary) = parts.next() else {
        return false;
    };
    (2..=8).contains(&primary.len())
        && primary.bytes().all(|byte| byte.is_ascii_alphabetic())
        && parts.all(|part| (1..=8).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric()))
}

fn validate_non_empty(value: &str, field: &str, issues: &mut Vec<ValidationIssue>) {
    if value.trim().is_empty() {
        issues.push(ValidationIssue::new("empty_string", format!("{field} 不能为空")));
    }
}

fn validate_optional_text(value: Option<&str>, field: &str, issues: &mut Vec<ValidationIssue>) {
    if let Some(value) = value {
        validate_non_empty(value, field, issues);
    }
}

fn validate_language(value: &str, field: &str, issues: &mut Vec<ValidationIssue>) {
    if !is_valid_language(value) {
        issues.push(ValidationIssue::new(
            "invalid_language",
            format!("{field} 包含无效的 BCP 47 语言标签 {value:?}"),
        ));
    }
}

fn validate_languages(values: &[String], field: &str, issues: &mut Vec<ValidationIssue>) {
    for value in values {
        validate_language(value, field, issues);
    }
}

fn validate_url(value: &str, field: &str, issues: &mut Vec<ValidationIssue>) {
    let Some((scheme, remainder)) = value.split_once(':') else {
        issues.push(ValidationIssue::new(
            "invalid_url",
            format!("{field} 必须包含 URL 协议"),
        ));
        return;
    };
    if remainder.is_empty() || !matches!(scheme, "http" | "https" | "magnet" | "tg") {
        issues.push(ValidationIssue::new(
            "invalid_url_scheme",
            format!("{field} 使用了不支持或不安全的 URL 协议 {scheme:?}"),
        ));
    }
}

fn validate_image_url(value: Option<&String>, field: &str, issues: &mut Vec<ValidationIssue>) {
    if let Some(url) = value {
        let Some((scheme, remainder)) = url.split_once(':') else {
            issues.push(ValidationIssue::new(
                "invalid_image_url",
                format!("{field} 必须包含 URL 协议"),
            ));
            return;
        };
        if remainder.is_empty() || !matches!(scheme, "http" | "https") {
            issues.push(ValidationIssue::new(
                "invalid_image_url",
                format!("{field} 必须是 http 或 https 图片地址"),
            ));
        }
    }
}

fn validate_images(images: Option<&Images>, issues: &mut Vec<ValidationIssue>) {
    let Some(images) = images else {
        return;
    };
    validate_image_url(images.large.as_ref(), "images.large", issues);
    validate_image_url(images.common.as_ref(), "images.common", issues);
    validate_image_url(images.medium.as_ref(), "images.medium", issues);
    validate_image_url(images.small.as_ref(), "images.small", issues);
    validate_image_url(images.grid.as_ref(), "images.grid", issues);
}

fn validate_tags(tags: &[String], issues: &mut Vec<ValidationIssue>) {
    for tag in tags {
        validate_non_empty(tag, "tags[]", issues);
    }
}

fn validate_platform(platform: &Platform, issues: &mut Vec<ValidationIssue>) {
    validate_non_empty(&platform.name, "platform.name", issues);
    if let Some(url) = &platform.url {
        validate_url(url, "platform.url", issues);
    }
}

fn validate_title(title: &Title, issues: &mut Vec<ValidationIssue>) {
    validate_non_empty(&title.original.text, "title.original.text", issues);
    validate_language(&title.original.language, "title.original.language", issues);
    for translation in &title.translations {
        validate_non_empty(&translation.text, "title.translations[].text", issues);
        validate_language(&translation.language, "title.translations[].language", issues);
    }
}

fn validate_summary(summary: Option<&Title>, issues: &mut Vec<ValidationIssue>) {
    if let Some(summary) = summary {
        validate_non_empty(&summary.original.text, "summary.original.text", issues);
        validate_language(&summary.original.language, "summary.original.language", issues);
        for translation in &summary.translations {
            validate_non_empty(&translation.text, "summary.translations[].text", issues);
            validate_language(&translation.language, "summary.translations[].language", issues);
        }
    }
}

fn validate_metadata_sources(sources: &[MetadataSource], issues: &mut Vec<ValidationIssue>) {
    for source in sources {
        validate_non_empty(&source.provider, "metadata_sources[].provider", issues);
        validate_non_empty(&source.id, "metadata_sources[].id", issues);
        if let Some(url) = &source.url {
            validate_url(url, "metadata_sources[].url", issues);
        }
    }
}

fn validate_novel_downloads(downloads: &[NovelDownload], issues: &mut Vec<ValidationIssue>) {
    let mut urls = HashSet::new();
    for download in downloads {
        validate_non_empty(&download.download_type, "downloads[].type", issues);
        validate_url(&download.url, "downloads[].url", issues);
        if !urls.insert(download.url.as_str()) {
            issues.push(ValidationIssue::new(
                "duplicate_download_url",
                format!("下载地址 {:?} 重复出现", download.url),
            ));
        }
    }
}

fn validate_media_downloads(downloads: &[MediaDownload], issues: &mut Vec<ValidationIssue>) {
    let mut urls = HashSet::new();
    for download in downloads {
        validate_non_empty(&download.download_type, "downloads[].type", issues);
        validate_url(&download.url, "downloads[].url", issues);
        validate_languages(&download.audio_languages, "downloads[].audio_languages", issues);
        validate_languages(&download.subtitle_languages, "downloads[].subtitle_languages", issues);
        if !urls.insert(download.url.as_str()) {
            issues.push(ValidationIssue::new(
                "duplicate_download_url",
                format!("下载地址 {:?} 重复出现", download.url),
            ));
        }
    }
}

fn validate_numbered_members(members: &NumberedMembers, field: &str, issues: &mut Vec<ValidationIssue>) {
    let mut all_ids = HashSet::new();
    for (number, ids) in members.iter() {
        if ids.is_empty() {
            issues.push(ValidationIssue::new(
                "empty_collection_group",
                format!("{field}[{number:?}] 必须至少包含一个 ID"),
            ));
        }
        for id in ids {
            if *id == 0 {
                issues.push(ValidationIssue::new(
                    "invalid_id",
                    format!("{field}[{number:?}] 包含无效的 ID {id}"),
                ));
            }
            if !all_ids.insert(id) {
                issues.push(ValidationIssue::new(
                    "duplicate_collection_member",
                    format!("ID {id} 在 {field} 中重复出现"),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Episode, EpisodeType, Images, NumberedMembers, OriginalTitle, Title};

    #[test]
    fn validates_languages_case_sensitively() {
        assert!(is_valid_language("zh-Hans"));
        assert!(is_valid_language("und"));
        assert!(!is_valid_language("zh_Hans"));
    }

    #[test]
    fn numbered_members_reject_leading_zeroes_and_sort_numerically() {
        assert!(serde_json::from_str::<NumberedMembers>(r#"{"01":[1]}"#).is_err());
        let members: NumberedMembers = serde_json::from_str(r#"{"10":[10,11],"2":[3]}"#).unwrap();
        assert_eq!(serde_json::to_string(&members).unwrap(), r#"{"2":[3],"10":[10,11]}"#);
    }

    #[test]
    fn numbered_members_require_numeric_ids() {
        assert!(serde_json::from_str::<NumberedMembers>(r#"{"1":["abc"]}"#).is_err());
    }

    #[test]
    fn episode_rejects_missing_show_and_negative_sort() {
        let episode = Episode {
            id:           1,
            show_id:      0,
            title:        Title {
                original:     OriginalTitle {
                    text:     "Example".to_owned(),
                    language: "ja".to_owned(),
                },
                translations: vec![],
            },
            nsfw:         false,
            episode_type: EpisodeType::Main,
            sort:         -1.0,
            ep:           0,
            airdate:      None,
            duration:     None,
            summary:      None,
            downloads:    vec![],
        };
        let issues = validate_item(&Item::Episode(episode));
        assert!(issues.iter().any(|issue| issue.code == "invalid_show_id"));
        assert!(issues.iter().any(|issue| issue.code == "invalid_sort"));
    }

    #[test]
    fn images_require_http_urls() {
        let images = Images {
            large:  Some("ftp://example.com/cover.jpg".to_owned()),
            common: None,
            medium: None,
            small:  None,
            grid:   None,
        };
        let mut issues = Vec::new();
        validate_images(Some(&images), &mut issues);
        assert!(issues.iter().any(|issue| issue.code == "invalid_image_url"));
    }
}
