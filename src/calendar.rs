use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{
    models::{
        Images, LinkStatus, MediaDownload, MetadataSource, NovelDownload, OriginalTitle, Platform, Title, Translation,
    },
    repository::{LibraryRepository, RepositoryError},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalendarKind {
    Novel,
    Movie,
    Show,
}

impl CalendarKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Novel => "novel",
            Self::Movie => "movie",
            Self::Show => "show",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarYearSummary {
    pub year:              u16,
    pub total:             usize,
    pub collected:         usize,
    pub progress_sum:      f64,
    pub safe_total:        usize,
    pub safe_collected:    usize,
    pub safe_progress_sum: f64,
    pub nsfw_total:        usize,
    pub nsfw_collected:    usize,
    pub nsfw_progress_sum: f64,
    pub by_kind:           BTreeMap<String, usize>,
}

impl CalendarYearSummary {
    fn new(year: u16) -> Self {
        Self {
            year,
            total: 0,
            collected: 0,
            progress_sum: 0.0,
            safe_total: 0,
            safe_collected: 0,
            safe_progress_sum: 0.0,
            nsfw_total: 0,
            nsfw_collected: 0,
            nsfw_progress_sum: 0.0,
            by_kind: BTreeMap::new(),
        }
    }

    fn record(&mut self, kind: CalendarKind, nsfw: bool, progress: f64) {
        let is_collected = progress > 0.0;
        self.total += 1;
        if is_collected {
            self.collected += 1;
        }
        self.progress_sum = round4(self.progress_sum + progress);

        if nsfw {
            self.nsfw_total += 1;
            if is_collected {
                self.nsfw_collected += 1;
            }
            self.nsfw_progress_sum = round4(self.nsfw_progress_sum + progress);
        } else {
            self.safe_total += 1;
            if is_collected {
                self.safe_collected += 1;
            }
            self.safe_progress_sum = round4(self.safe_progress_sum + progress);
        }

        *self.by_kind.entry(kind.as_str().to_owned()).or_insert(0) += 1;
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CalendarUndatedSummary {
    pub total:      usize,
    pub safe_total: usize,
    pub nsfw_total: usize,
}

impl CalendarUndatedSummary {
    fn record(&mut self, nsfw: bool) {
        self.total += 1;
        if nsfw {
            self.nsfw_total += 1;
        } else {
            self.safe_total += 1;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarManifest {
    pub min_date: Option<String>,
    pub max_date: Option<String>,
    pub min_year: Option<u16>,
    pub max_year: Option<u16>,
    pub years:    Vec<CalendarYearSummary>,
    pub undated:  CalendarUndatedSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarDownload {
    #[serde(rename = "type")]
    pub download_type:      String,
    pub url:                String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label:              Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format:             Option<String>,
    pub status:             LinkStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio_languages:    Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtitle_languages: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note:               Option<String>,
}

impl From<NovelDownload> for CalendarDownload {
    fn from(dl: NovelDownload) -> Self {
        Self {
            download_type:      dl.download_type,
            url:                dl.url,
            label:              dl.label,
            format:             dl.format,
            status:             dl.status,
            audio_languages:    Vec::new(),
            subtitle_languages: Vec::new(),
            note:               dl.note,
        }
    }
}

impl From<MediaDownload> for CalendarDownload {
    fn from(dl: MediaDownload) -> Self {
        Self {
            download_type:      dl.download_type,
            url:                dl.url,
            label:              dl.label,
            format:             None,
            status:             dl.status,
            audio_languages:    dl.audio_languages,
            subtitle_languages: dl.subtitle_languages,
            note:               dl.note,
        }
    }
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarItem {
    pub kind:                 CalendarKind,
    pub id:                   u64,
    pub date:                 String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year:                 Option<u16>,
    pub title:                Title,
    pub nsfw:                 bool,
    pub progress:             f64,
    pub download_count:       usize,
    pub valid_download_count: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub episode_total:        usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub episode_collected:    usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub authors:              Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub platforms:            Vec<Platform>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform:             Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages:            Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub images:               Option<Images>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags:                 Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary:              Option<Title>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metadata_sources:     Vec<MetadataSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub downloads:            Vec<CalendarDownload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarYearData {
    pub year:  u16,
    pub items: Vec<CalendarItem>,
}

#[derive(Debug, Clone)]
pub struct StaticExportReport {
    pub total_items:   usize,
    pub total_years:   usize,
    pub min_date:      Option<String>,
    pub max_date:      Option<String>,
    pub undated_total: usize,
}

#[derive(Debug, Default, Clone, Copy)]
struct ShowEpisodeProgress {
    main_total:     usize,
    main_collected: usize,
    all_total:      usize,
    all_collected:  usize,
}

impl ShowEpisodeProgress {
    fn counts(self) -> (usize, usize) {
        if self.main_total > 0 {
            (self.main_total, self.main_collected)
        } else {
            (self.all_total, self.all_collected)
        }
    }
}

pub fn parse_calendar_date(raw: &str) -> Option<(u16, u8, u8)> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: u16 = trimmed[0..4].parse().ok()?;
    let month: u8 = trimmed[5..7].parse().ok()?;
    let day: u8 = trimmed[8..10].parse().ok()?;
    if year == 0 || !(1..=12).contains(&month) {
        return None;
    }
    let max_day = days_in_month(year, month);
    if !(1..=max_day).contains(&day) {
        return None;
    }
    Some((year, month, day))
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn round4(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

fn is_valid_link(status: &LinkStatus) -> bool {
    !matches!(status, LinkStatus::Dead)
}

fn count_valid_novel_downloads(raw_json: Option<&str>) -> (usize, usize) {
    let Some(raw) = raw_json else {
        return (0, 0);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "[]" {
        return (0, 0);
    }
    let downloads = serde_json::from_str::<Vec<NovelDownload>>(trimmed).unwrap_or_default();
    let valid = downloads
        .iter()
        .filter(|d| is_valid_link(&d.status))
        .count();
    (downloads.len(), valid)
}

fn count_valid_media_downloads(raw_json: Option<&str>) -> (usize, usize) {
    let Some(raw) = raw_json else {
        return (0, 0);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "[]" {
        return (0, 0);
    }
    let downloads = serde_json::from_str::<Vec<MediaDownload>>(trimmed).unwrap_or_default();
    let valid = downloads
        .iter()
        .filter(|d| is_valid_link(&d.status))
        .count();
    (downloads.len(), valid)
}

fn show_progress(valid_show_downloads: usize, ep: ShowEpisodeProgress) -> (f64, usize, usize) {
    let (ep_total, ep_collected) = ep.counts();
    if valid_show_downloads > 0 {
        return (1.0, ep_total, ep_collected);
    }
    if ep_total == 0 {
        return (0.0, 0, 0);
    }
    let ratio = (ep_collected as f64 / ep_total as f64).clamp(0.0, 1.0);
    (round4(ratio), ep_total, ep_collected)
}

fn load_episode_progress_for_shows(
    connection: &Connection,
    show_ids: Option<&HashSet<u64>>,
) -> Result<HashMap<u64, ShowEpisodeProgress>, RepositoryError> {
    let mut map: HashMap<u64, ShowEpisodeProgress> = HashMap::new();

    if let Some(ids) = show_ids {
        if ids.is_empty() {
            return Ok(map);
        }
        // 分批 IN 查询，避免超过 SQLite 参数上限
        let id_vec: Vec<u64> = ids.iter().copied().collect();
        for chunk in id_vec.chunks(500) {
            let placeholders = (1..=chunk.len())
                .map(|i| format!("?{i}"))
                .collect::<Vec<_>>()
                .join(", ");
            let sql = format!("SELECT show_id, type, downloads FROM episode WHERE show_id IN ({placeholders})");
            let mut stmt = connection.prepare(&sql)?;
            let params_vec: Vec<i64> = chunk.iter().map(|id| *id as i64).collect();
            let rows = stmt.query_map(rusqlite::params_from_iter(params_vec.iter()), |row| {
                Ok((
                    row.get::<_, i64>(0)? as u64,
                    row.get::<_, String>(1).unwrap_or_default(),
                    row.get::<_, Option<String>>(2).ok().flatten(),
                ))
            })?;
            for row in rows {
                let (show_id, ep_type, downloads_json) = row?;
                let (_, valid) = count_valid_media_downloads(downloads_json.as_deref());
                let entry = map.entry(show_id).or_default();
                entry.all_total += 1;
                if valid > 0 {
                    entry.all_collected += 1;
                }
                if ep_type == "main" {
                    entry.main_total += 1;
                    if valid > 0 {
                        entry.main_collected += 1;
                    }
                }
            }
        }
        return Ok(map);
    }

    // 全库单次顺序扫描（用于全量导出或全局进度聚合）
    let mut stmt = connection.prepare("SELECT show_id, type, downloads FROM episode")?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)? as u64,
            row.get::<_, String>(1).unwrap_or_default(),
            row.get::<_, Option<String>>(2).ok().flatten(),
        ))
    })?;
    for row in rows {
        let (show_id, ep_type, downloads_json) = row?;
        let (_, valid) = count_valid_media_downloads(downloads_json.as_deref());
        let entry = map.entry(show_id).or_default();
        entry.all_total += 1;
        if valid > 0 {
            entry.all_collected += 1;
        }
        if ep_type == "main" {
            entry.main_total += 1;
            if valid > 0 {
                entry.main_collected += 1;
            }
        }
    }
    Ok(map)
}

/// 仅扫描存在下载链接的单集所属的剧集进度（供 /api/calendar/meta 快速汇总）。
fn load_episode_progress_sparse(connection: &Connection) -> Result<HashMap<u64, ShowEpisodeProgress>, RepositoryError> {
    let mut candidate_shows: HashSet<u64> = HashSet::new();
    let mut stmt = connection.prepare(
        "SELECT DISTINCT show_id FROM episode WHERE downloads IS NOT NULL AND downloads != '' AND downloads != '[]'",
    )?;
    let rows = stmt.query_map([], |row| Ok(row.get::<_, i64>(0)? as u64))?;
    for row in rows {
        candidate_shows.insert(row?);
    }
    if candidate_shows.is_empty() {
        return Ok(HashMap::new());
    }
    load_episode_progress_for_shows(connection, Some(&candidate_shows))
}

fn title_from_row(row: &rusqlite::Row<'_>, offset: usize) -> Title {
    let text = row.get::<_, String>(offset).unwrap_or_default();
    let language = row
        .get::<_, String>(offset + 1)
        .unwrap_or_else(|_| "und".to_owned());
    let translations = row
        .get::<_, Option<String>>(offset + 2)
        .ok()
        .flatten()
        .and_then(|value| serde_json::from_str::<Vec<Translation>>(&value).ok())
        .unwrap_or_default();
    Title {
        original: OriginalTitle { text, language },
        translations,
    }
}

fn summary_from_row(row: &rusqlite::Row<'_>, offset: usize) -> Option<Title> {
    let text = row.get::<_, Option<String>>(offset).ok().flatten()?;
    let language = row
        .get::<_, Option<String>>(offset + 1)
        .ok()
        .flatten()
        .unwrap_or_else(|| "und".to_owned());
    let translations = row
        .get::<_, Option<String>>(offset + 2)
        .ok()
        .flatten()
        .and_then(|value| serde_json::from_str::<Vec<Translation>>(&value).ok())
        .unwrap_or_default();
    Some(Title {
        original: OriginalTitle { text, language },
        translations,
    })
}

fn json_vec<T: serde::de::DeserializeOwned>(row: &rusqlite::Row<'_>, index: usize) -> Vec<T> {
    row.get::<_, Option<String>>(index)
        .ok()
        .flatten()
        .and_then(|value| serde_json::from_str::<Vec<T>>(&value).ok())
        .unwrap_or_default()
}

fn update_bounds(min_date: &mut Option<String>, max_date: &mut Option<String>, date: &str) {
    if min_date.as_deref().is_none_or(|current| date < current) {
        *min_date = Some(date.to_owned());
    }
    if max_date.as_deref().is_none_or(|current| date > current) {
        *max_date = Some(date.to_owned());
    }
}

fn load_year_items(
    connection: &Connection,
    year_filter: Option<u16>,
    all_episode_progress: Option<&HashMap<u64, ShowEpisodeProgress>>,
) -> Result<(Vec<CalendarItem>, CalendarUndatedSummary), RepositoryError> {
    let mut items = Vec::new();
    let mut undated = CalendarUndatedSummary::default();
    let range = year_filter.map(|y| (format!("{y:04}-01-01"), format!("{y:04}-12-31")));

    // 1. Novel
    {
        let (sql, bound) = match &range {
            Some((start, end)) => (
                "SELECT id, title_original_text, title_original_language, title_translations, nsfw, year, date,
                        authors, platforms, summary_original_text, summary_original_language, summary_translations, downloads
                 FROM novel WHERE date >= ?1 AND date <= ?2",
                vec![start.as_str(), end.as_str()],
            ),
            None => (
                "SELECT id, title_original_text, title_original_language, title_translations, nsfw, year, date,
                        authors, platforms, summary_original_text, summary_original_language, summary_translations, downloads
                 FROM novel",
                Vec::new(),
            ),
        };
        let mut stmt = connection.prepare(sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bound.iter()), |row| {
            let id = row.get::<_, i64>(0)? as u64;
            let title = title_from_row(row, 1);
            let nsfw = row.get::<_, i64>(4).unwrap_or(0) != 0;
            let year = row
                .get::<_, Option<i64>>(5)
                .ok()
                .flatten()
                .map(|v| v as u16);
            let date = row.get::<_, Option<String>>(6).ok().flatten();
            let authors: Vec<String> = json_vec(row, 7);
            let platforms: Vec<Platform> = json_vec(row, 8);
            let summary = summary_from_row(row, 9);
            let downloads: Vec<NovelDownload> = json_vec(row, 12);
            Ok((id, title, nsfw, year, date, authors, platforms, summary, downloads))
        })?;
        for row in rows {
            let (id, title, nsfw, year, date, authors, platforms, summary, downloads) = row?;
            let Some(date_str) = date.as_deref().map(str::trim) else {
                undated.record(nsfw);
                continue;
            };
            let Some((parsed_year, _, _)) = parse_calendar_date(date_str) else {
                undated.record(nsfw);
                continue;
            };
            if year_filter.is_some_and(|target| target != parsed_year) {
                continue;
            }
            let download_count = downloads.len();
            let valid_download_count = downloads
                .iter()
                .filter(|d| is_valid_link(&d.status))
                .count();
            let progress = if valid_download_count > 0 { 1.0 } else { 0.0 };
            items.push(CalendarItem {
                kind: CalendarKind::Novel,
                id,
                date: date_str.to_owned(),
                year,
                title,
                nsfw,
                progress,
                download_count,
                valid_download_count,
                episode_total: 0,
                episode_collected: 0,
                authors,
                platforms,
                platform: None,
                languages: Vec::new(),
                images: None,
                tags: Vec::new(),
                summary,
                metadata_sources: Vec::new(),
                downloads: downloads.into_iter().map(CalendarDownload::from).collect(),
            });
        }
    }

    // 2. Movie
    {
        let (sql, bound) = match &range {
            Some((start, end)) => (
                "SELECT id, title_original_text, title_original_language, title_translations, nsfw, year,
                        languages, platform, date, summary_original_text, summary_original_language, summary_translations,
                        images, tags, metadata_sources, downloads
                 FROM movie WHERE date >= ?1 AND date <= ?2",
                vec![start.as_str(), end.as_str()],
            ),
            None => (
                "SELECT id, title_original_text, title_original_language, title_translations, nsfw, year,
                        languages, platform, date, summary_original_text, summary_original_language, summary_translations,
                        images, tags, metadata_sources, downloads
                 FROM movie",
                Vec::new(),
            ),
        };
        let mut stmt = connection.prepare(sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bound.iter()), |row| {
            let id = row.get::<_, i64>(0)? as u64;
            let title = title_from_row(row, 1);
            let nsfw = row.get::<_, i64>(4).unwrap_or(0) != 0;
            let year = row
                .get::<_, Option<i64>>(5)
                .ok()
                .flatten()
                .map(|v| v as u16);
            let languages: Vec<String> = json_vec(row, 6);
            let platform = row.get::<_, Option<String>>(7).ok().flatten();
            let date = row.get::<_, Option<String>>(8).ok().flatten();
            let summary = summary_from_row(row, 9);
            let images = row
                .get::<_, Option<String>>(12)
                .ok()
                .flatten()
                .and_then(|v| serde_json::from_str::<Images>(&v).ok());
            let tags: Vec<String> = json_vec(row, 13);
            let metadata_sources: Vec<MetadataSource> = json_vec(row, 14);
            let downloads: Vec<MediaDownload> = json_vec(row, 15);
            Ok((
                id,
                title,
                nsfw,
                year,
                languages,
                platform,
                date,
                summary,
                images,
                tags,
                metadata_sources,
                downloads,
            ))
        })?;
        for row in rows {
            let (id, title, nsfw, year, languages, platform, date, summary, images, tags, metadata_sources, downloads) =
                row?;
            let Some(date_str) = date.as_deref().map(str::trim) else {
                undated.record(nsfw);
                continue;
            };
            let Some((parsed_year, _, _)) = parse_calendar_date(date_str) else {
                undated.record(nsfw);
                continue;
            };
            if year_filter.is_some_and(|target| target != parsed_year) {
                continue;
            }
            let download_count = downloads.len();
            let valid_download_count = downloads
                .iter()
                .filter(|d| is_valid_link(&d.status))
                .count();
            let progress = if valid_download_count > 0 { 1.0 } else { 0.0 };
            items.push(CalendarItem {
                kind: CalendarKind::Movie,
                id,
                date: date_str.to_owned(),
                year,
                title,
                nsfw,
                progress,
                download_count,
                valid_download_count,
                episode_total: 0,
                episode_collected: 0,
                authors: Vec::new(),
                platforms: Vec::new(),
                platform,
                languages,
                images,
                tags,
                summary,
                metadata_sources,
                downloads: downloads.into_iter().map(CalendarDownload::from).collect(),
            });
        }
    }

    // 3. Show
    {
        let (sql, bound) = match &range {
            Some((start, end)) => (
                "SELECT id, title_original_text, title_original_language, title_translations, nsfw, year,
                        languages, platform, date, summary_original_text, summary_original_language, summary_translations,
                        images, tags, metadata_sources, downloads
                 FROM show WHERE date >= ?1 AND date <= ?2",
                vec![start.as_str(), end.as_str()],
            ),
            None => (
                "SELECT id, title_original_text, title_original_language, title_translations, nsfw, year,
                        languages, platform, date, summary_original_text, summary_original_language, summary_translations,
                        images, tags, metadata_sources, downloads
                 FROM show",
                Vec::new(),
            ),
        };
        let mut stmt = connection.prepare(sql)?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(bound.iter()), |row| {
                let id = row.get::<_, i64>(0)? as u64;
                let title = title_from_row(row, 1);
                let nsfw = row.get::<_, i64>(4).unwrap_or(0) != 0;
                let year = row
                    .get::<_, Option<i64>>(5)
                    .ok()
                    .flatten()
                    .map(|v| v as u16);
                let languages: Vec<String> = json_vec(row, 6);
                let platform = row.get::<_, Option<String>>(7).ok().flatten();
                let date = row.get::<_, Option<String>>(8).ok().flatten();
                let summary = summary_from_row(row, 9);
                let images = row
                    .get::<_, Option<String>>(12)
                    .ok()
                    .flatten()
                    .and_then(|v| serde_json::from_str::<Images>(&v).ok());
                let tags: Vec<String> = json_vec(row, 13);
                let metadata_sources: Vec<MetadataSource> = json_vec(row, 14);
                let downloads: Vec<MediaDownload> = json_vec(row, 15);
                Ok((
                    id,
                    title,
                    nsfw,
                    year,
                    languages,
                    platform,
                    date,
                    summary,
                    images,
                    tags,
                    metadata_sources,
                    downloads,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut show_ids: HashSet<u64> = HashSet::new();
        for row in &rows {
            if let Some(date_str) = row.6.as_deref().map(str::trim)
                && let Some((parsed_year, _, _)) = parse_calendar_date(date_str)
                && year_filter.is_none_or(|target| target == parsed_year)
            {
                show_ids.insert(row.0);
            }
        }

        let owned_ep_map;
        let ep_map = match all_episode_progress {
            Some(existing) => existing,
            None => {
                owned_ep_map = load_episode_progress_for_shows(connection, Some(&show_ids))?;
                &owned_ep_map
            }
        };

        for (id, title, nsfw, year, languages, platform, date, summary, images, tags, metadata_sources, downloads) in
            rows
        {
            let Some(date_str) = date.as_deref().map(str::trim) else {
                undated.record(nsfw);
                continue;
            };
            let Some((parsed_year, _, _)) = parse_calendar_date(date_str) else {
                undated.record(nsfw);
                continue;
            };
            if year_filter.is_some_and(|target| target != parsed_year) {
                continue;
            }
            let download_count = downloads.len();
            let valid_download_count = downloads
                .iter()
                .filter(|d| is_valid_link(&d.status))
                .count();
            let ep = ep_map.get(&id).copied().unwrap_or_default();
            let (progress, episode_total, episode_collected) = show_progress(valid_download_count, ep);
            items.push(CalendarItem {
                kind: CalendarKind::Show,
                id,
                date: date_str.to_owned(),
                year,
                title,
                nsfw,
                progress,
                download_count,
                valid_download_count,
                episode_total,
                episode_collected,
                authors: Vec::new(),
                platforms: Vec::new(),
                platform,
                languages,
                images,
                tags,
                summary,
                metadata_sources,
                downloads: downloads.into_iter().map(CalendarDownload::from).collect(),
            });
        }
    }

    items.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok((items, undated))
}

impl LibraryRepository {
    /// 获取日历全局元数据：全库起止日期、各年份汇总（含安全/NSFW 进度）与无日期数量。
    pub fn calendar_manifest(&self) -> Result<CalendarManifest, RepositoryError> {
        let connection = self.open()?;
        let ep_progress = load_episode_progress_sparse(&connection)?;

        let mut years: BTreeMap<u16, CalendarYearSummary> = BTreeMap::new();
        let mut undated = CalendarUndatedSummary::default();
        let mut min_date: Option<String> = None;
        let mut max_date: Option<String> = None;

        // Novel
        {
            let mut stmt = connection.prepare("SELECT date, nsfw, downloads FROM novel")?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, Option<String>>(0).ok().flatten(),
                    row.get::<_, i64>(1).unwrap_or(0) != 0,
                    row.get::<_, Option<String>>(2).ok().flatten(),
                ))
            })?;
            for row in rows {
                let (date, nsfw, downloads) = row?;
                let Some(date_str) = date.as_deref().map(str::trim) else {
                    undated.record(nsfw);
                    continue;
                };
                let Some((year, _, _)) = parse_calendar_date(date_str) else {
                    undated.record(nsfw);
                    continue;
                };
                update_bounds(&mut min_date, &mut max_date, date_str);
                let (_, valid) = count_valid_novel_downloads(downloads.as_deref());
                let progress = if valid > 0 { 1.0 } else { 0.0 };
                years
                    .entry(year)
                    .or_insert_with(|| CalendarYearSummary::new(year))
                    .record(CalendarKind::Novel, nsfw, progress);
            }
        }

        // Movie
        {
            let mut stmt = connection.prepare("SELECT date, nsfw, downloads FROM movie")?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, Option<String>>(0).ok().flatten(),
                    row.get::<_, i64>(1).unwrap_or(0) != 0,
                    row.get::<_, Option<String>>(2).ok().flatten(),
                ))
            })?;
            for row in rows {
                let (date, nsfw, downloads) = row?;
                let Some(date_str) = date.as_deref().map(str::trim) else {
                    undated.record(nsfw);
                    continue;
                };
                let Some((year, _, _)) = parse_calendar_date(date_str) else {
                    undated.record(nsfw);
                    continue;
                };
                update_bounds(&mut min_date, &mut max_date, date_str);
                let (_, valid) = count_valid_media_downloads(downloads.as_deref());
                let progress = if valid > 0 { 1.0 } else { 0.0 };
                years
                    .entry(year)
                    .or_insert_with(|| CalendarYearSummary::new(year))
                    .record(CalendarKind::Movie, nsfw, progress);
            }
        }

        // Show
        {
            let mut stmt = connection.prepare("SELECT id, date, nsfw, downloads FROM show")?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)? as u64,
                    row.get::<_, Option<String>>(1).ok().flatten(),
                    row.get::<_, i64>(2).unwrap_or(0) != 0,
                    row.get::<_, Option<String>>(3).ok().flatten(),
                ))
            })?;
            for row in rows {
                let (id, date, nsfw, downloads) = row?;
                let Some(date_str) = date.as_deref().map(str::trim) else {
                    undated.record(nsfw);
                    continue;
                };
                let Some((year, _, _)) = parse_calendar_date(date_str) else {
                    undated.record(nsfw);
                    continue;
                };
                update_bounds(&mut min_date, &mut max_date, date_str);
                let (_, valid) = count_valid_media_downloads(downloads.as_deref());
                let ep = ep_progress.get(&id).copied().unwrap_or_default();
                let (progress, _, _) = show_progress(valid, ep);
                years
                    .entry(year)
                    .or_insert_with(|| CalendarYearSummary::new(year))
                    .record(CalendarKind::Show, nsfw, progress);
            }
        }

        let min_year = years.keys().next().copied();
        let max_year = years.keys().next_back().copied();
        Ok(CalendarManifest {
            min_date,
            max_date,
            min_year,
            max_year,
            years: years.into_values().collect(),
            undated,
        })
    }

    /// 获取指定年份的全部日历资源（novel + movie + show，不含 episode）。
    pub fn calendar_year(&self, year: u16) -> Result<CalendarYearData, RepositoryError> {
        let connection = self.open()?;
        let (items, _) = load_year_items(&connection, Some(year), None)?;
        Ok(CalendarYearData { year, items })
    }

    /// 导出静态站点所需的按年分片 JSON（`manifest.json` + `years/{year}.json`）。
    pub fn export_static(&self, output_dir: &Path) -> Result<StaticExportReport, RepositoryError> {
        let connection = self.open()?;
        let ep_progress = load_episode_progress_for_shows(&connection, None)?;
        let (items, undated) = load_year_items(&connection, None, Some(&ep_progress))?;

        let mut by_year: BTreeMap<u16, Vec<CalendarItem>> = BTreeMap::new();
        let mut summaries: BTreeMap<u16, CalendarYearSummary> = BTreeMap::new();
        let mut min_date: Option<String> = None;
        let mut max_date: Option<String> = None;

        for item in items {
            let Some((year, _, _)) = parse_calendar_date(&item.date) else {
                continue;
            };
            update_bounds(&mut min_date, &mut max_date, &item.date);
            summaries
                .entry(year)
                .or_insert_with(|| CalendarYearSummary::new(year))
                .record(item.kind, item.nsfw, item.progress);
            by_year.entry(year).or_default().push(item);
        }

        let years_dir = output_dir.join("years");
        fs::create_dir_all(&years_dir)?;

        let mut written_files: HashSet<String> = HashSet::new();
        let mut total_items = 0usize;
        for (year, year_items) in &by_year {
            total_items += year_items.len();
            let file_name = format!("{year}.json");
            written_files.insert(file_name.clone());
            let payload = CalendarYearData {
                year:  *year,
                items: year_items.clone(),
            };
            let json = serde_json::to_string(&payload)
                .map_err(|e| RepositoryError::Sql(format!("序列化年份 {year} 失败：{e}")))?;
            fs::write(years_dir.join(file_name), json)?;
        }

        // 清理已不存在的旧年份切片，避免残留陈旧数据
        for entry in fs::read_dir(&years_dir)? {
            let entry = entry?;
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if file_name.ends_with(".json") && !written_files.contains(&file_name) {
                fs::remove_file(entry.path())?;
            }
        }

        let min_year = summaries.keys().next().copied();
        let max_year = summaries.keys().next_back().copied();
        let manifest = CalendarManifest {
            min_date: min_date.clone(),
            max_date: max_date.clone(),
            min_year,
            max_year,
            years: summaries.into_values().collect(),
            undated: undated.clone(),
        };
        let manifest_json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| RepositoryError::Sql(format!("序列化 manifest 失败：{e}")))?;
        fs::write(output_dir.join("manifest.json"), manifest_json)?;

        Ok(StaticExportReport {
            total_items,
            total_years: by_year.len(),
            min_date,
            max_date,
            undated_total: undated.total,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::models::ItemKind;

    fn temp_path(prefix: &str, ext: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}-{}-{nanos}{ext}", std::process::id()))
    }

    #[test]
    fn parse_calendar_date_validates_leap_years_and_format() {
        assert_eq!(parse_calendar_date("2024-02-29"), Some((2024, 2, 29)));
        assert_eq!(parse_calendar_date("2023-02-29"), None);
        assert_eq!(parse_calendar_date("0000-00-00"), None);
        assert_eq!(parse_calendar_date("2024-2-1"), None);
        assert_eq!(parse_calendar_date("2026-12-31"), Some((2026, 12, 31)));
    }

    #[test]
    fn calendar_aggregates_novel_movie_show_and_progress_and_exports_static() {
        let db_path = temp_path("xindex-cal-db", ".db");
        let export_dir = temp_path("xindex-cal-export", "");
        let repo = LibraryRepository::new(db_path.clone());
        repo.open().unwrap();

        // Novel with date + valid download -> progress 1.0
        repo.create(
            ItemKind::Novel,
            json!({
                "title": { "original": { "text": "测试小说", "language": "zh-Hans" }, "translations": [] },
                "year": 2025,
                "date": "2025-05-01",
                "authors": ["作者A"],
                "downloads": [{ "type": "direct", "url": "https://example.com/n.epub", "status": "active" }]
            }),
        )
        .unwrap();

        // Movie with date + dead download -> progress 0.0, nsfw = true
        repo.create(
            ItemKind::Movie,
            json!({
                "title": { "original": { "text": "测试电影", "language": "ja" }, "translations": [] },
                "nsfw": true,
                "year": 2026,
                "date": "2026-03-15",
                "downloads": [{ "type": "magnet", "url": "magnet:?xt=urn:btih:1234", "status": "dead" }]
            }),
        )
        .unwrap();

        // Show with 2 main episodes, 1 episode has active download -> progress 0.5
        let show = repo
            .create(
                ItemKind::Show,
                json!({
                    "title": { "original": { "text": "半整理剧集", "language": "ja" }, "translations": [] },
                    "year": 2026,
                    "date": "2026-03-15"
                }),
            )
            .unwrap();
        repo.create(
            ItemKind::Episode,
            json!({
                "show_id": show.id(),
                "title": { "original": { "text": "第1集", "language": "ja" }, "translations": [] },
                "ep": 1,
                "sort": 1.0,
                "downloads": [{ "type": "tg", "url": "https://t.me/c/1/1", "status": "active" }]
            }),
        )
        .unwrap();
        repo.create(
            ItemKind::Episode,
            json!({
                "show_id": show.id(),
                "title": { "original": { "text": "第2集", "language": "ja" }, "translations": [] },
                "ep": 2,
                "sort": 2.0
            }),
        )
        .unwrap();

        // Undated show -> counted in undated, excluded from calendar years
        repo.create(
            ItemKind::Show,
            json!({
                "title": { "original": { "text": "无日期剧集", "language": "ja" }, "translations": [] }
            }),
        )
        .unwrap();

        let manifest = repo.calendar_manifest().unwrap();
        assert_eq!(manifest.min_date.as_deref(), Some("2025-05-01"));
        assert_eq!(manifest.max_date.as_deref(), Some("2026-03-15"));
        assert_eq!(manifest.min_year, Some(2025));
        assert_eq!(manifest.max_year, Some(2026));
        assert_eq!(manifest.undated.total, 1);
        assert_eq!(manifest.years.len(), 2);

        let y2026 = repo.calendar_year(2026).unwrap();
        assert_eq!(y2026.items.len(), 2);
        let movie_item = y2026
            .items
            .iter()
            .find(|i| i.kind == CalendarKind::Movie)
            .unwrap();
        assert_eq!(movie_item.progress, 0.0);
        assert!(movie_item.nsfw);
        let show_item = y2026
            .items
            .iter()
            .find(|i| i.kind == CalendarKind::Show)
            .unwrap();
        assert_eq!(show_item.progress, 0.5);
        assert_eq!(show_item.episode_total, 2);
        assert_eq!(show_item.episode_collected, 1);

        let report = repo.export_static(&export_dir).unwrap();
        assert_eq!(report.total_items, 3);
        assert_eq!(report.total_years, 2);
        assert!(export_dir.join("manifest.json").exists());
        assert!(export_dir.join("years/2025.json").exists());
        assert!(export_dir.join("years/2026.json").exists());

        let _ = fs::remove_dir_all(&export_dir);
        for suffix in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(PathBuf::from(format!("{}{suffix}", db_path.display())));
        }
    }
}
