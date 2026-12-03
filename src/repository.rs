use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;

use crate::{
    models::{
        Episode, EpisodeType, Images, Item, ItemKind, Movie, MovieCollection, Novel, NovelCollection, NumberedMembers,
        OriginalTitle, Show, ShowCollection, Title, Translation,
    },
    validation::{ValidationIssue, validate_item},
};

pub const DEFAULT_DATABASE_FILE: &str = "index.db";

/// 单条列表项：title 为结构化标题（original + translations），供前端按语言本地化显示。
#[derive(Debug, Clone, Serialize)]
pub struct ItemSummary {
    pub id:      u64,
    pub year:    Option<u16>,
    pub show_id: Option<u64>,
    pub title:   Title,
    /// 单集的集数（仅 episode 有值）
    pub ep:      Option<u32>,
    /// 单集的排序值（仅 episode 有值）
    pub sort:    Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemPage {
    pub items:     Vec<ItemSummary>,
    pub page:      usize,
    pub page_size: usize,
    pub total:     usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Stats {
    pub total:   usize,
    pub by_type: BTreeMap<String, usize>,
    pub by_year: BTreeMap<String, usize>,
}

#[derive(Debug)]
pub enum RepositoryError {
    Sql(String),
    InvalidPayload(String),
    InvalidMutation(Vec<ValidationIssue>),
    NotFound(u64),
    Conflict(String),
}

impl std::fmt::Display for RepositoryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sql(error) => write!(formatter, "数据库错误：{error}"),
            Self::InvalidPayload(error) => write!(formatter, "条目请求数据无效：{error}"),
            Self::InvalidMutation(_) => write!(formatter, "本次操作会破坏资料库约束"),
            Self::NotFound(id) => write!(formatter, "未找到 ID 为 {id} 的条目"),
            Self::Conflict(message) => write!(formatter, "{}", message),
        }
    }
}

impl std::error::Error for RepositoryError {}

impl From<rusqlite::Error> for RepositoryError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sql(error.to_string())
    }
}
impl From<std::io::Error> for RepositoryError {
    fn from(error: std::io::Error) -> Self {
        Self::Sql(error.to_string())
    }
}

/// 表名（单数）：novel / novel_collection / movie / movie_collection / show / show_collection / episode
fn table_name(kind: ItemKind) -> &'static str {
    kind.as_str()
}

fn parse_value(kind: ItemKind, value: serde_json::Value) -> Result<Item, RepositoryError> {
    let item = match kind {
        ItemKind::Novel => Item::Novel(
            serde_json::from_value::<Novel>(value).map_err(|e| RepositoryError::InvalidPayload(e.to_string()))?,
        ),
        ItemKind::NovelCollection => Item::NovelCollection(
            serde_json::from_value::<NovelCollection>(value)
                .map_err(|e| RepositoryError::InvalidPayload(e.to_string()))?,
        ),
        ItemKind::Movie => Item::Movie(
            serde_json::from_value::<Movie>(value).map_err(|e| RepositoryError::InvalidPayload(e.to_string()))?,
        ),
        ItemKind::MovieCollection => Item::MovieCollection(
            serde_json::from_value::<MovieCollection>(value)
                .map_err(|e| RepositoryError::InvalidPayload(e.to_string()))?,
        ),
        ItemKind::Show => Item::Show(
            serde_json::from_value::<Show>(value).map_err(|e| RepositoryError::InvalidPayload(e.to_string()))?,
        ),
        ItemKind::ShowCollection => Item::ShowCollection(
            serde_json::from_value::<ShowCollection>(value)
                .map_err(|e| RepositoryError::InvalidPayload(e.to_string()))?,
        ),
        ItemKind::Episode => Item::Episode(
            serde_json::from_value::<Episode>(value).map_err(|e| RepositoryError::InvalidPayload(e.to_string()))?,
        ),
    };
    Ok(item)
}

#[derive(Debug, Clone)]
pub struct LibraryRepository {
    path: PathBuf,
}

impl LibraryRepository {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn open(&self) -> Result<Connection, RepositoryError> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(&self.path)?;
        connection.execute_batch(
            "PRAGMA busy_timeout = 5000;
             PRAGMA foreign_keys = ON;

             CREATE TABLE IF NOT EXISTS novel (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 title_original_text TEXT NOT NULL,
                 title_original_language TEXT NOT NULL,
                 title_translations TEXT NOT NULL DEFAULT '[]',
                 nsfw INTEGER NOT NULL DEFAULT 0,
                 year INTEGER,
                 date TEXT,
                 authors TEXT NOT NULL DEFAULT '[]',
                 platforms TEXT NOT NULL DEFAULT '[]',
                 summary_original_text TEXT,
                 summary_original_language TEXT,
                 summary_translations TEXT NOT NULL DEFAULT '[]',
                 downloads TEXT NOT NULL DEFAULT '[]'
             );
             CREATE INDEX IF NOT EXISTS idx_novel_year ON novel (year);
             CREATE INDEX IF NOT EXISTS idx_novel_title ON novel (title_original_text COLLATE NOCASE);

             CREATE TABLE IF NOT EXISTS novel_collection (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 title_original_text TEXT NOT NULL,
                 title_original_language TEXT NOT NULL,
                 title_translations TEXT NOT NULL DEFAULT '[]',
                 nsfw INTEGER NOT NULL DEFAULT 0,
                 summary_original_text TEXT,
                 summary_original_language TEXT,
                 summary_translations TEXT NOT NULL DEFAULT '[]',
                 volumes TEXT NOT NULL DEFAULT '{}'
             );
             CREATE INDEX IF NOT EXISTS idx_novel_collection_title ON novel_collection (title_original_text COLLATE NOCASE);

             CREATE TABLE IF NOT EXISTS movie (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 title_original_text TEXT NOT NULL,
                 title_original_language TEXT NOT NULL,
                 title_translations TEXT NOT NULL DEFAULT '[]',
                 nsfw INTEGER NOT NULL DEFAULT 0,
                 year INTEGER,
                 languages TEXT NOT NULL DEFAULT '[]',
                 platform TEXT,
                 date TEXT,
                 summary_original_text TEXT,
                 summary_original_language TEXT,
                 summary_translations TEXT NOT NULL DEFAULT '[]',
                 images TEXT,
                 tags TEXT NOT NULL DEFAULT '[]',
                 metadata_sources TEXT NOT NULL DEFAULT '[]',
                 downloads TEXT NOT NULL DEFAULT '[]'
             );
             CREATE INDEX IF NOT EXISTS idx_movie_year ON movie (year);
             CREATE INDEX IF NOT EXISTS idx_movie_title ON movie (title_original_text COLLATE NOCASE);

             CREATE TABLE IF NOT EXISTS movie_collection (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 title_original_text TEXT NOT NULL,
                 title_original_language TEXT NOT NULL,
                 title_translations TEXT NOT NULL DEFAULT '[]',
                 nsfw INTEGER NOT NULL DEFAULT 0,
                 summary_original_text TEXT,
                 summary_original_language TEXT,
                 summary_translations TEXT NOT NULL DEFAULT '[]',
                 installments TEXT NOT NULL DEFAULT '{}'
             );
             CREATE INDEX IF NOT EXISTS idx_movie_collection_title ON movie_collection (title_original_text COLLATE NOCASE);

             CREATE TABLE IF NOT EXISTS show (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 title_original_text TEXT NOT NULL,
                 title_original_language TEXT NOT NULL,
                 title_translations TEXT NOT NULL DEFAULT '[]',
                 nsfw INTEGER NOT NULL DEFAULT 0,
                 year INTEGER,
                 languages TEXT NOT NULL DEFAULT '[]',
                 platform TEXT,
                 date TEXT,
                 summary_original_text TEXT,
                 summary_original_language TEXT,
                 summary_translations TEXT NOT NULL DEFAULT '[]',
                 images TEXT,
                 tags TEXT NOT NULL DEFAULT '[]',
                 metadata_sources TEXT NOT NULL DEFAULT '[]',
                 downloads TEXT NOT NULL DEFAULT '[]'
             );
             CREATE INDEX IF NOT EXISTS idx_show_year ON show (year);
             CREATE INDEX IF NOT EXISTS idx_show_title ON show (title_original_text COLLATE NOCASE);

             CREATE TABLE IF NOT EXISTS show_collection (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 title_original_text TEXT NOT NULL,
                 title_original_language TEXT NOT NULL,
                 title_translations TEXT NOT NULL DEFAULT '[]',
                 nsfw INTEGER NOT NULL DEFAULT 0,
                 summary_original_text TEXT,
                 summary_original_language TEXT,
                 summary_translations TEXT NOT NULL DEFAULT '[]',
                 seasons TEXT NOT NULL DEFAULT '{}'
             );
             CREATE INDEX IF NOT EXISTS idx_show_collection_title ON show_collection (title_original_text COLLATE NOCASE);

             CREATE TABLE IF NOT EXISTS episode (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 show_id INTEGER NOT NULL,
                 title_original_text TEXT NOT NULL,
                 title_original_language TEXT NOT NULL,
                 title_translations TEXT NOT NULL DEFAULT '[]',
                 nsfw INTEGER NOT NULL DEFAULT 0,
                 type TEXT NOT NULL DEFAULT 'main',
                 sort REAL NOT NULL DEFAULT 0,
                 ep INTEGER NOT NULL DEFAULT 0,
                 airdate TEXT,
                 duration INTEGER,
                 summary_original_text TEXT,
                 summary_original_language TEXT,
                 summary_translations TEXT NOT NULL DEFAULT '[]',
                 downloads TEXT NOT NULL DEFAULT '[]',
                 FOREIGN KEY (show_id) REFERENCES show(id) ON DELETE RESTRICT
             );
             CREATE INDEX IF NOT EXISTS idx_episode_show ON episode (show_id);
             CREATE INDEX IF NOT EXISTS idx_episode_title ON episode (title_original_text COLLATE NOCASE);",
        )?;
        ensure_novel_date_column(&connection)?;
        connection.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_novel_date ON novel (date);
             CREATE INDEX IF NOT EXISTS idx_movie_date ON movie (date);
             CREATE INDEX IF NOT EXISTS idx_show_date ON show (date);",
        )?;
        Ok(connection)
    }

    /// 校验单条条目（不含跨表引用）并解析为 Item。
    /// create 场景下 ID 由数据库分配，payload 不含 id：先注入占位 0 再校验，
    /// 并忽略 invalid_id 检查（该检查只对既有条目有意义）。
    fn validate_payload(
        &self,
        kind: ItemKind,
        mut value: serde_json::Value,
        skip_id_check: bool,
    ) -> Result<Item, RepositoryError> {
        if skip_id_check {
            value
                .as_object_mut()
                .ok_or_else(|| RepositoryError::InvalidPayload("请求数据必须是 JSON 对象".to_owned()))?
                .insert("id".to_owned(), serde_json::Value::from(0));
        }
        let item = parse_value(kind, value)?;
        let issues = validate_item(&item);
        let mut issues: Vec<ValidationIssue> = issues
            .into_iter()
            .map(|issue| issue.at(item.id()))
            .collect();
        if skip_id_check {
            issues.retain(|issue| issue.code != "invalid_id");
        }
        if !issues.is_empty() {
            return Err(RepositoryError::InvalidMutation(issues));
        }
        Ok(item)
    }

    /// 校验跨表引用：episode.show_id 必须存在；集合成员必须存在。
    fn validate_references(&self, connection: &Connection, kind: ItemKind, item: &Item) -> Result<(), RepositoryError> {
        let mut issues = Vec::new();
        if let Some(show_id) = item.show_id() {
            let exists: bool = connection.query_row(
                "SELECT EXISTS(SELECT 1 FROM show WHERE id = ?1)",
                params![show_id as i64],
                |row| row.get(0),
            )?;
            if !exists {
                issues.push(
                    ValidationIssue::new(
                        "missing_show_reference",
                        format!("剧集引用了不存在的 Show ID {show_id}"),
                    )
                    .at(item.id()),
                );
            }
        }
        if let Some(members) = item.members() {
            let (member_table, label) = match kind {
                ItemKind::NovelCollection => ("novel", "volumes"),
                ItemKind::MovieCollection => ("movie", "installments"),
                ItemKind::ShowCollection => ("show", "seasons"),
                _ => unreachable!(),
            };
            for (number, ids) in members.iter() {
                for id in ids {
                    let exists: bool = connection.query_row(
                        &format!("SELECT EXISTS(SELECT 1 FROM {member_table} WHERE id = ?1)"),
                        params![*id as i64],
                        |row| row.get(0),
                    )?;
                    if !exists {
                        issues.push(
                            ValidationIssue::new(
                                "missing_reference",
                                format!("{label}[{number:?}] 引用了不存在的 ID {id}"),
                            )
                            .at(item.id()),
                        );
                    }
                }
            }
        }
        if issues.is_empty() {
            Ok(())
        } else {
            Err(RepositoryError::InvalidMutation(issues))
        }
    }

    /// 删除前校验：被单集或集合引用的条目不可删除。
    fn validate_deletable(&self, connection: &Connection, kind: ItemKind, id: u64) -> Result<(), RepositoryError> {
        let mut issues = Vec::new();
        if kind == ItemKind::Show {
            let count: i64 = connection.query_row(
                "SELECT COUNT(*) FROM episode WHERE show_id = ?1",
                params![id as i64],
                |row| row.get(0),
            )?;
            if count > 0 {
                issues.push(
                    ValidationIssue::new(
                        "referenced_by_episode",
                        format!("剧集 ID {id} 仍被 {count} 条单集引用，请先删除单集"),
                    )
                    .at(id),
                );
            }
        }
        let collection_table = match kind {
            ItemKind::Novel => Some(("novel_collection", "volumes", "小说集合")),
            ItemKind::Movie => Some(("movie_collection", "installments", "电影系列")),
            ItemKind::Show => Some(("show_collection", "seasons", "剧集系列")),
            _ => None,
        };
        if let Some((ctable, ccolumn, clabel)) = collection_table {
            let count: i64 = connection.query_row(
                &format!("SELECT COUNT(*) FROM {ctable} WHERE instr({ccolumn}, ?1) > 0"),
                params![format!("\"{id}\"")],
                |row| row.get(0),
            )?;
            if count > 0 {
                issues.push(
                    ValidationIssue::new(
                        "referenced_by_collection",
                        format!("条目 ID {id} 仍被 {count} 个{clabel}引用，请先移除引用"),
                    )
                    .at(id),
                );
            }
        }
        if issues.is_empty() {
            Ok(())
        } else {
            Err(RepositoryError::InvalidMutation(issues))
        }
    }

    pub fn get(&self, kind: ItemKind, id: u64) -> Result<Item, RepositoryError> {
        let connection = self.open()?;
        let (_, item) = load_item(&connection, kind, id)?;
        Ok(item)
    }

    pub fn create(&self, kind: ItemKind, payload: serde_json::Value) -> Result<Item, RepositoryError> {
        let mut connection = self.open()?;
        if payload.get("id").is_some() {
            return Err(RepositoryError::Conflict(
                "新建条目不能指定 ID，ID 由数据库自动分配".to_owned(),
            ));
        }
        let item = self.validate_payload(kind, payload, true)?;
        self.validate_references(&connection, kind, &item)?;
        let id = insert_item(&mut connection, kind, &item)?;
        let (_, stored) = load_item(&connection, kind, id)?;
        Ok(stored)
    }

    pub fn update(&self, kind: ItemKind, id: u64, mut payload: serde_json::Value) -> Result<Item, RepositoryError> {
        let mut connection = self.open()?;
        match payload.get("id") {
            Some(serde_json::Value::Number(value)) if value.as_u64() == Some(id) => {}
            Some(_) => {
                return Err(RepositoryError::Conflict(
                    "请求数据中的 ID 必须与 URL 中的 ID 完全一致".to_owned(),
                ));
            }
            None => {
                payload
                    .as_object_mut()
                    .ok_or_else(|| RepositoryError::InvalidPayload("请求数据必须是 JSON 对象".to_owned()))?
                    .insert("id".to_owned(), serde_json::Value::from(id));
            }
        }
        let exists: bool = connection.query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {0} WHERE id = ?1)", table_name(kind)),
            params![id as i64],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(RepositoryError::NotFound(id));
        }
        let item = self.validate_payload(kind, payload, false)?;
        self.validate_references(&connection, kind, &item)?;
        update_item(&mut connection, kind, &item)?;
        let (_, stored) = load_item(&connection, kind, id)?;
        Ok(stored)
    }

    pub fn delete(&self, kind: ItemKind, id: u64) -> Result<u64, RepositoryError> {
        let mut connection = self.open()?;
        let exists: bool = connection.query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {0} WHERE id = ?1)", table_name(kind)),
            params![id as i64],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(RepositoryError::NotFound(id));
        }
        self.validate_deletable(&connection, kind, id)?;
        let transaction = connection.transaction()?;
        transaction.execute(
            &format!("DELETE FROM {0} WHERE id = ?1", table_name(kind)),
            params![id as i64],
        )?;
        transaction.commit()?;
        Ok(id)
    }

    pub fn list(
        &self,
        kind: ItemKind,
        show_id: Option<u64>,
        year: Option<&str>,
        search: Option<&str>,
        page: usize,
        page_size: usize,
    ) -> Result<ItemPage, RepositoryError> {
        let connection = self.open()?;
        let table = table_name(kind);

        let mut where_clauses: Vec<String> = Vec::new();
        let mut bindings: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if kind == ItemKind::Episode
            && let Some(sid) = show_id
        {
            where_clauses.push("show_id = ?1".to_owned());
            bindings.push(Box::new(sid as i64));
        }
        if let Some(year) = year {
            match kind {
                ItemKind::Novel | ItemKind::Movie | ItemKind::Show => {
                    if year == "unknown" {
                        where_clauses.push("year IS NULL".to_owned());
                    } else if year.parse::<i64>().is_ok() {
                        where_clauses.push("year = ?1".to_owned());
                        bindings.push(Box::new(year.to_owned()));
                    }
                }
                _ => {}
            }
        }
        if let Some(term) = search
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            where_clauses.push(
                "instr(lower(title_original_text), ?1) > 0 OR instr(lower(title_translations), ?1) > 0".to_owned(),
            );
            bindings.push(Box::new(term.to_lowercase()));
        }

        let where_sql = if where_clauses.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", where_clauses.join(" AND "))
        };
        let total: i64 = connection.query_row(
            &format!("SELECT COUNT(*) FROM {table}{where_sql}"),
            rusqlite::params_from_iter(bindings.iter().map(|b| b.as_ref())),
            |row| row.get(0),
        )?;
        let total = total as usize;
        let page = page.min(total.div_ceil(page_size).max(1));

        let select_columns = match kind {
            ItemKind::Episode => {
                "id, title_original_text, title_original_language, title_translations, show_id, ep, sort"
            }
            ItemKind::Novel | ItemKind::Movie | ItemKind::Show => {
                "id, title_original_text, title_original_language, title_translations, year"
            }
            _ => "id, title_original_text, title_original_language, title_translations",
        };

        // 单集按 sort/ep 排序：标题是任意文本，按标题排会把「第10集」排到「第1集」前；
        // 其余类型的标题是作品名，按标题（不区分大小写）排序。
        let order_clause = match kind {
            ItemKind::Episode => "sort, ep, id",
            _ => "title_original_text COLLATE NOCASE, id",
        };

        let sql = format!(
            "SELECT {select_columns} FROM {table}{where_sql}
             ORDER BY {order_clause} LIMIT ?{p} OFFSET ?{o}",
            p = bindings.len() + 1,
            o = bindings.len() + 2,
        );
        let mut statement = connection.prepare(&sql)?;
        let limit = page_size as i64;
        let offset = page.saturating_sub(1).saturating_mul(page_size) as i64;
        let mut all_params: Vec<Box<dyn rusqlite::ToSql>> = bindings;
        all_params.push(Box::new(limit));
        all_params.push(Box::new(offset));

        let items = statement
            .query_map(
                rusqlite::params_from_iter(all_params.iter().map(|b| b.as_ref())),
                |row| Ok(summary_from_row(kind, row)),
            )?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(ItemPage {
            items,
            page,
            page_size,
            total,
        })
    }

    pub fn stats(&self) -> Result<Stats, RepositoryError> {
        let connection = self.open()?;
        let mut by_type = BTreeMap::new();
        let mut total = 0usize;
        for kind in ItemKind::ALL {
            let count: i64 =
                connection.query_row(&format!("SELECT COUNT(*) FROM {0}", table_name(kind)), [], |row| {
                    row.get(0)
                })?;
            by_type.insert(kind.as_str().to_owned(), count as usize);
            total += count as usize;
        }
        let mut by_year = BTreeMap::new();
        for table in ["novel", "movie", "show"] {
            let mut statement = connection.prepare(&format!(
                "SELECT year, COUNT(*) FROM {table} WHERE year IS NOT NULL GROUP BY year"
            ))?;
            let rows = statement
                .query_map([], |row| Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, i64>(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            for (year, count) in rows {
                if let Some(year) = year {
                    *by_year.entry(year.to_string()).or_insert(0usize) += count as usize;
                }
            }
        }
        let unknown: i64 = connection.query_row(
            "SELECT (SELECT COUNT(*) FROM novel WHERE year IS NULL)
                  + (SELECT COUNT(*) FROM movie WHERE year IS NULL)
                  + (SELECT COUNT(*) FROM show WHERE year IS NULL)",
            [],
            |row| row.get(0),
        )?;
        if unknown > 0 {
            by_year.insert("unknown".to_owned(), unknown as usize);
        }
        Ok(Stats {
            total,
            by_type,
            by_year,
        })
    }
}

fn summary_from_row(kind: ItemKind, row: &rusqlite::Row<'_>) -> ItemSummary {
    let id = row.get::<_, i64>(0).unwrap_or(0) as u64;
    let title_text = row.get::<_, String>(1).unwrap_or_default();
    let title_language = row.get::<_, String>(2).unwrap_or_else(|_| "und".to_owned());
    let title_translations = row
        .get::<_, Option<String>>(3)
        .ok()
        .flatten()
        .and_then(|value| serde_json::from_str::<Vec<Translation>>(&value).ok())
        .unwrap_or_default();
    let title = Title {
        original:     OriginalTitle {
            text:     title_text,
            language: title_language,
        },
        translations: title_translations,
    };
    let (year, show_id, ep, sort) = match kind {
        ItemKind::Episode => (
            None,
            row.get::<_, i64>(4).ok().map(|v| v as u64),
            row.get::<_, Option<i64>>(5)
                .ok()
                .flatten()
                .map(|v| v as u32),
            row.get::<_, Option<f64>>(6).ok().flatten(),
        ),
        ItemKind::Novel | ItemKind::Movie | ItemKind::Show => (
            row.get::<_, Option<i64>>(4)
                .ok()
                .flatten()
                .map(|v| v as u16),
            None,
            None,
            None,
        ),
        _ => (None, None, None, None),
    };
    ItemSummary {
        id,
        year,
        show_id,
        title,
        ep,
        sort,
    }
}

fn load_item(connection: &Connection, kind: ItemKind, id: u64) -> Result<(ItemKind, Item), RepositoryError> {
    let sql = match kind {
        ItemKind::Novel => {
            "SELECT id, title_original_text, title_original_language, title_translations, nsfw, year,
                    date, authors, platforms, summary_original_text, summary_original_language,
                    summary_translations, downloads FROM novel WHERE id = ?1"
        }
        ItemKind::NovelCollection => {
            "SELECT id, title_original_text, title_original_language, title_translations, nsfw,
                    summary_original_text, summary_original_language, summary_translations,
                    volumes FROM novel_collection WHERE id = ?1"
        }
        ItemKind::Movie => {
            "SELECT id, title_original_text, title_original_language, title_translations, nsfw, year,
                    languages, platform, date, summary_original_text, summary_original_language,
                    summary_translations, images, tags, metadata_sources, downloads
             FROM movie WHERE id = ?1"
        }
        ItemKind::MovieCollection => {
            "SELECT id, title_original_text, title_original_language, title_translations, nsfw,
                    summary_original_text, summary_original_language, summary_translations,
                    installments FROM movie_collection WHERE id = ?1"
        }
        ItemKind::Show => {
            "SELECT id, title_original_text, title_original_language, title_translations, nsfw, year,
                    languages, platform, date, summary_original_text, summary_original_language,
                    summary_translations, images, tags, metadata_sources, downloads
             FROM show WHERE id = ?1"
        }
        ItemKind::ShowCollection => {
            "SELECT id, title_original_text, title_original_language, title_translations, nsfw,
                    summary_original_text, summary_original_language, summary_translations,
                    seasons FROM show_collection WHERE id = ?1"
        }
        ItemKind::Episode => {
            "SELECT id, show_id, title_original_text, title_original_language, title_translations, nsfw,
                    type, sort, ep, airdate, duration, summary_original_text, summary_original_language,
                    summary_translations, downloads FROM episode WHERE id = ?1"
        }
    };
    let item = connection
        .query_row(sql, params![id as i64], |row| Ok(item_from_row(kind, row)))
        .optional()?
        .ok_or(RepositoryError::NotFound(id))?;
    Ok((kind, item))
}

fn item_from_row(kind: ItemKind, row: &rusqlite::Row<'_>) -> Item {
    fn title_from_row(row: &rusqlite::Row<'_>, base: usize) -> Title {
        let text = row.get::<_, String>(base).unwrap_or_default();
        let language = row
            .get::<_, String>(base + 1)
            .unwrap_or_else(|_| "und".to_owned());
        let translations = row
            .get::<_, Option<String>>(base + 2)
            .ok()
            .flatten()
            .and_then(|value| serde_json::from_str::<Vec<Translation>>(&value).ok())
            .unwrap_or_default();
        Title {
            original: OriginalTitle { text, language },
            translations,
        }
    }
    fn summary_from_row(row: &rusqlite::Row<'_>, base: usize) -> Option<Title> {
        let text: Option<String> = row.get(base).ok().flatten();
        text.map(|text| {
            let language = row
                .get::<_, String>(base + 1)
                .unwrap_or_else(|_| "und".to_owned());
            let translations = row
                .get::<_, Option<String>>(base + 2)
                .ok()
                .flatten()
                .and_then(|value| serde_json::from_str::<Vec<Translation>>(&value).ok())
                .unwrap_or_default();
            Title {
                original: OriginalTitle { text, language },
                translations,
            }
        })
    }
    fn json_vec<T: serde::de::DeserializeOwned>(row: &rusqlite::Row<'_>, index: usize) -> Vec<T> {
        row.get::<_, Option<String>>(index)
            .ok()
            .flatten()
            .and_then(|value| serde_json::from_str::<Vec<T>>(&value).ok())
            .unwrap_or_default()
    }
    fn members_from_row(row: &rusqlite::Row<'_>, index: usize) -> NumberedMembers {
        row.get::<_, Option<String>>(index)
            .ok()
            .flatten()
            .and_then(|value| serde_json::from_str::<NumberedMembers>(&value).ok())
            .unwrap_or_default()
    }

    match kind {
        ItemKind::Novel => {
            let id = row.get::<_, i64>(0).unwrap_or(0) as u64;
            Item::Novel(Novel {
                id,
                title: title_from_row(row, 1),
                nsfw: row.get::<_, i64>(4).unwrap_or(0) != 0,
                year: row
                    .get::<_, Option<i64>>(5)
                    .ok()
                    .flatten()
                    .map(|v| v as u16),
                date: row.get::<_, Option<String>>(6).ok().flatten(),
                authors: json_vec(row, 7),
                platforms: json_vec(row, 8),
                summary: summary_from_row(row, 9),
                downloads: json_vec(row, 12),
            })
        }
        ItemKind::NovelCollection => {
            let id = row.get::<_, i64>(0).unwrap_or(0) as u64;
            Item::NovelCollection(NovelCollection {
                id,
                title: title_from_row(row, 1),
                nsfw: row.get::<_, i64>(4).unwrap_or(0) != 0,
                summary: summary_from_row(row, 5),
                volumes: members_from_row(row, 8),
            })
        }
        ItemKind::Movie => {
            let id = row.get::<_, i64>(0).unwrap_or(0) as u64;
            Item::Movie(Movie {
                id,
                title: title_from_row(row, 1),
                nsfw: row.get::<_, i64>(4).unwrap_or(0) != 0,
                year: row
                    .get::<_, Option<i64>>(5)
                    .ok()
                    .flatten()
                    .map(|v| v as u16),
                languages: json_vec(row, 6),
                platform: row.get::<_, Option<String>>(7).ok().flatten(),
                date: row.get::<_, Option<String>>(8).ok().flatten(),
                summary: summary_from_row(row, 9),
                images: row
                    .get::<_, Option<String>>(12)
                    .ok()
                    .flatten()
                    .and_then(|value| serde_json::from_str::<Images>(&value).ok()),
                tags: json_vec(row, 13),
                metadata_sources: json_vec(row, 14),
                downloads: json_vec(row, 15),
            })
        }
        ItemKind::MovieCollection => {
            let id = row.get::<_, i64>(0).unwrap_or(0) as u64;
            Item::MovieCollection(MovieCollection {
                id,
                title: title_from_row(row, 1),
                nsfw: row.get::<_, i64>(4).unwrap_or(0) != 0,
                summary: summary_from_row(row, 5),
                installments: members_from_row(row, 8),
            })
        }
        ItemKind::Show => {
            let id = row.get::<_, i64>(0).unwrap_or(0) as u64;
            Item::Show(Show {
                id,
                title: title_from_row(row, 1),
                nsfw: row.get::<_, i64>(4).unwrap_or(0) != 0,
                year: row
                    .get::<_, Option<i64>>(5)
                    .ok()
                    .flatten()
                    .map(|v| v as u16),
                languages: json_vec(row, 6),
                platform: row.get::<_, Option<String>>(7).ok().flatten(),
                date: row.get::<_, Option<String>>(8).ok().flatten(),
                summary: summary_from_row(row, 9),
                images: row
                    .get::<_, Option<String>>(12)
                    .ok()
                    .flatten()
                    .and_then(|value| serde_json::from_str::<Images>(&value).ok()),
                tags: json_vec(row, 13),
                metadata_sources: json_vec(row, 14),
                downloads: json_vec(row, 15),
            })
        }
        ItemKind::ShowCollection => {
            let id = row.get::<_, i64>(0).unwrap_or(0) as u64;
            Item::ShowCollection(ShowCollection {
                id,
                title: title_from_row(row, 1),
                nsfw: row.get::<_, i64>(4).unwrap_or(0) != 0,
                summary: summary_from_row(row, 5),
                seasons: members_from_row(row, 8),
            })
        }
        ItemKind::Episode => {
            let id = row.get::<_, i64>(0).unwrap_or(0) as u64;
            let episode_type = row
                .get::<_, String>(6)
                .ok()
                .and_then(|value| episode_type_from_str(&value))
                .unwrap_or_default();
            Item::Episode(Episode {
                id,
                show_id: row.get::<_, i64>(1).unwrap_or(0) as u64,
                title: title_from_row(row, 2),
                nsfw: row.get::<_, i64>(5).unwrap_or(0) != 0,
                episode_type,
                sort: row.get::<_, f64>(7).unwrap_or(0.0),
                ep: row.get::<_, i64>(8).unwrap_or(0) as u32,
                airdate: row.get::<_, Option<String>>(9).ok().flatten(),
                duration: row
                    .get::<_, Option<i64>>(10)
                    .ok()
                    .flatten()
                    .map(|v| v as u32),
                summary: summary_from_row(row, 11),
                downloads: json_vec(row, 14),
            })
        }
    }
}

fn episode_type_from_str(value: &str) -> Option<EpisodeType> {
    match value {
        "main" => Some(EpisodeType::Main),
        "special" => Some(EpisodeType::Special),
        "op" => Some(EpisodeType::Op),
        "ed" => Some(EpisodeType::Ed),
        "pv" => Some(EpisodeType::Pv),
        "mad" => Some(EpisodeType::Mad),
        "other" => Some(EpisodeType::Other),
        _ => None,
    }
}

fn episode_type_str(value: &EpisodeType) -> &'static str {
    match value {
        EpisodeType::Main => "main",
        EpisodeType::Special => "special",
        EpisodeType::Op => "op",
        EpisodeType::Ed => "ed",
        EpisodeType::Pv => "pv",
        EpisodeType::Mad => "mad",
        EpisodeType::Other => "other",
    }
}

fn json_string<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "[]".to_owned())
}

fn insert_item(connection: &mut Connection, kind: ItemKind, item: &Item) -> Result<u64, RepositoryError> {
    let transaction = connection.transaction()?;
    let id = insert_item_tx(&transaction, kind, item)?;
    transaction.commit()?;
    Ok(id)
}

fn insert_item_tx(transaction: &Transaction<'_>, _kind: ItemKind, item: &Item) -> Result<u64, RepositoryError> {
    match item {
        Item::Novel(novel) => {
            transaction.execute(
                "INSERT INTO novel (title_original_text, title_original_language, title_translations, nsfw, year, date, authors, platforms, summary_original_text, summary_original_language, summary_translations, downloads)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    novel.title.original.text,
                    novel.title.original.language,
                    json_string(&novel.title.translations),
                    novel.nsfw as i64,
                    novel.year.map(|y| y as i64),
                    novel.date,
                    json_string(&novel.authors),
                    json_string(&novel.platforms),
                    novel.summary.as_ref().map(|s| s.original.text.as_str()),
                    novel.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&novel.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    json_string(&novel.downloads),
                ],
            )?;
        }
        Item::NovelCollection(collection) => {
            transaction.execute(
                "INSERT INTO novel_collection (title_original_text, title_original_language, title_translations, nsfw, summary_original_text, summary_original_language, summary_translations, volumes)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    collection.title.original.text,
                    collection.title.original.language,
                    json_string(&collection.title.translations),
                    collection.nsfw as i64,
                    collection.summary.as_ref().map(|s| s.original.text.as_str()),
                    collection.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&collection.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    json_string(&collection.volumes),
                ],
            )?;
        }
        Item::Movie(movie) => {
            transaction.execute(
                "INSERT INTO movie (title_original_text, title_original_language, title_translations, nsfw, year, languages, platform, date, summary_original_text, summary_original_language, summary_translations, images, tags, metadata_sources, downloads)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    movie.title.original.text,
                    movie.title.original.language,
                    json_string(&movie.title.translations),
                    movie.nsfw as i64,
                    movie.year.map(|y| y as i64),
                    json_string(&movie.languages),
                    movie.platform,
                    movie.date,
                    movie.summary.as_ref().map(|s| s.original.text.as_str()),
                    movie.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&movie.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    movie.images.as_ref().map(json_string),
                    json_string(&movie.tags),
                    json_string(&movie.metadata_sources),
                    json_string(&movie.downloads),
                ],
            )?;
        }
        Item::MovieCollection(collection) => {
            transaction.execute(
                "INSERT INTO movie_collection (title_original_text, title_original_language, title_translations, nsfw, summary_original_text, summary_original_language, summary_translations, installments)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    collection.title.original.text,
                    collection.title.original.language,
                    json_string(&collection.title.translations),
                    collection.nsfw as i64,
                    collection.summary.as_ref().map(|s| s.original.text.as_str()),
                    collection.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&collection.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    json_string(&collection.installments),
                ],
            )?;
        }
        Item::Show(show) => {
            transaction.execute(
                "INSERT INTO show (title_original_text, title_original_language, title_translations, nsfw, year, languages, platform, date, summary_original_text, summary_original_language, summary_translations, images, tags, metadata_sources, downloads)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    show.title.original.text,
                    show.title.original.language,
                    json_string(&show.title.translations),
                    show.nsfw as i64,
                    show.year.map(|y| y as i64),
                    json_string(&show.languages),
                    show.platform,
                    show.date,
                    show.summary.as_ref().map(|s| s.original.text.as_str()),
                    show.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&show.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    show.images.as_ref().map(json_string),
                    json_string(&show.tags),
                    json_string(&show.metadata_sources),
                    json_string(&show.downloads),
                ],
            )?;
        }
        Item::ShowCollection(collection) => {
            transaction.execute(
                "INSERT INTO show_collection (title_original_text, title_original_language, title_translations, nsfw, summary_original_text, summary_original_language, summary_translations, seasons)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    collection.title.original.text,
                    collection.title.original.language,
                    json_string(&collection.title.translations),
                    collection.nsfw as i64,
                    collection.summary.as_ref().map(|s| s.original.text.as_str()),
                    collection.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&collection.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    json_string(&collection.seasons),
                ],
            )?;
        }
        Item::Episode(episode) => {
            transaction.execute(
                "INSERT INTO episode (show_id, title_original_text, title_original_language, title_translations, nsfw, type, sort, ep, airdate, duration, summary_original_text, summary_original_language, summary_translations, downloads)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    episode.show_id as i64,
                    episode.title.original.text,
                    episode.title.original.language,
                    json_string(&episode.title.translations),
                    episode.nsfw as i64,
                    episode_type_str(&episode.episode_type),
                    episode.sort,
                    episode.ep as i64,
                    episode.airdate,
                    episode.duration.map(|d| d as i64),
                    episode.summary.as_ref().map(|s| s.original.text.as_str()),
                    episode.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&episode.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    json_string(&episode.downloads),
                ],
            )?;
        }
    }
    Ok(transaction.last_insert_rowid() as u64)
}

fn update_item(connection: &mut Connection, _kind: ItemKind, item: &Item) -> Result<(), RepositoryError> {
    let transaction = connection.transaction()?;
    match item {
        Item::Novel(novel) => {
            transaction.execute(
                "UPDATE novel SET title_original_text = ?1, title_original_language = ?2, title_translations = ?3,
                    nsfw = ?4, year = ?5, date = ?6, authors = ?7, platforms = ?8,
                    summary_original_text = ?9, summary_original_language = ?10, summary_translations = ?11, downloads = ?12
                 WHERE id = ?13",
                params![
                    novel.title.original.text,
                    novel.title.original.language,
                    json_string(&novel.title.translations),
                    novel.nsfw as i64,
                    novel.year.map(|y| y as i64),
                    novel.date,
                    json_string(&novel.authors),
                    json_string(&novel.platforms),
                    novel.summary.as_ref().map(|s| s.original.text.as_str()),
                    novel.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&novel.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    json_string(&novel.downloads),
                    novel.id as i64,
                ],
            )?;
        }
        Item::NovelCollection(collection) => {
            transaction.execute(
                "UPDATE novel_collection SET title_original_text = ?1, title_original_language = ?2, title_translations = ?3,
                    nsfw = ?4, summary_original_text = ?5, summary_original_language = ?6, summary_translations = ?7, volumes = ?8
                 WHERE id = ?9",
                params![
                    collection.title.original.text,
                    collection.title.original.language,
                    json_string(&collection.title.translations),
                    collection.nsfw as i64,
                    collection.summary.as_ref().map(|s| s.original.text.as_str()),
                    collection.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&collection.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    json_string(&collection.volumes),
                    collection.id as i64,
                ],
            )?;
        }
        Item::Movie(movie) => {
            transaction.execute(
                "UPDATE movie SET title_original_text = ?1, title_original_language = ?2, title_translations = ?3,
                    nsfw = ?4, year = ?5, languages = ?6, platform = ?7, date = ?8,
                    summary_original_text = ?9, summary_original_language = ?10, summary_translations = ?11,
                    images = ?12, tags = ?13, metadata_sources = ?14, downloads = ?15
                 WHERE id = ?16",
                params![
                    movie.title.original.text,
                    movie.title.original.language,
                    json_string(&movie.title.translations),
                    movie.nsfw as i64,
                    movie.year.map(|y| y as i64),
                    json_string(&movie.languages),
                    movie.platform,
                    movie.date,
                    movie.summary.as_ref().map(|s| s.original.text.as_str()),
                    movie.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(
                        &movie
                            .summary
                            .as_ref()
                            .map(|s| &s.translations)
                            .unwrap_or(&Vec::new())
                    ),
                    movie.images.as_ref().map(json_string),
                    json_string(&movie.tags),
                    json_string(&movie.metadata_sources),
                    json_string(&movie.downloads),
                    movie.id as i64,
                ],
            )?;
        }
        Item::MovieCollection(collection) => {
            transaction.execute(
                "UPDATE movie_collection SET title_original_text = ?1, title_original_language = ?2, title_translations = ?3,
                    nsfw = ?4, summary_original_text = ?5, summary_original_language = ?6, summary_translations = ?7, installments = ?8
                 WHERE id = ?9",
                params![
                    collection.title.original.text,
                    collection.title.original.language,
                    json_string(&collection.title.translations),
                    collection.nsfw as i64,
                    collection.summary.as_ref().map(|s| s.original.text.as_str()),
                    collection.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&collection.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    json_string(&collection.installments),
                    collection.id as i64,
                ],
            )?;
        }
        Item::Show(show) => {
            transaction.execute(
                "UPDATE show SET title_original_text = ?1, title_original_language = ?2, title_translations = ?3,
                    nsfw = ?4, year = ?5, languages = ?6, platform = ?7, date = ?8,
                    summary_original_text = ?9, summary_original_language = ?10, summary_translations = ?11,
                    images = ?12, tags = ?13, metadata_sources = ?14, downloads = ?15
                 WHERE id = ?16",
                params![
                    show.title.original.text,
                    show.title.original.language,
                    json_string(&show.title.translations),
                    show.nsfw as i64,
                    show.year.map(|y| y as i64),
                    json_string(&show.languages),
                    show.platform,
                    show.date,
                    show.summary.as_ref().map(|s| s.original.text.as_str()),
                    show.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(
                        &show
                            .summary
                            .as_ref()
                            .map(|s| &s.translations)
                            .unwrap_or(&Vec::new())
                    ),
                    show.images.as_ref().map(json_string),
                    json_string(&show.tags),
                    json_string(&show.metadata_sources),
                    json_string(&show.downloads),
                    show.id as i64,
                ],
            )?;
        }
        Item::ShowCollection(collection) => {
            transaction.execute(
                "UPDATE show_collection SET title_original_text = ?1, title_original_language = ?2, title_translations = ?3,
                    nsfw = ?4, summary_original_text = ?5, summary_original_language = ?6, summary_translations = ?7, seasons = ?8
                 WHERE id = ?9",
                params![
                    collection.title.original.text,
                    collection.title.original.language,
                    json_string(&collection.title.translations),
                    collection.nsfw as i64,
                    collection.summary.as_ref().map(|s| s.original.text.as_str()),
                    collection.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&collection.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    json_string(&collection.seasons),
                    collection.id as i64,
                ],
            )?;
        }
        Item::Episode(episode) => {
            transaction.execute(
                "UPDATE episode SET show_id = ?1, title_original_text = ?2, title_original_language = ?3, title_translations = ?4,
                    nsfw = ?5, type = ?6, sort = ?7, ep = ?8, airdate = ?9, duration = ?10,
                    summary_original_text = ?11, summary_original_language = ?12, summary_translations = ?13, downloads = ?14
                 WHERE id = ?15",
                params![
                    episode.show_id as i64,
                    episode.title.original.text,
                    episode.title.original.language,
                    json_string(&episode.title.translations),
                    episode.nsfw as i64,
                    episode_type_str(&episode.episode_type),
                    episode.sort,
                    episode.ep as i64,
                    episode.airdate,
                    episode.duration.map(|d| d as i64),
                    episode.summary.as_ref().map(|s| s.original.text.as_str()),
                    episode.summary.as_ref().map(|s| s.original.language.as_str()),
                    json_string(&episode.summary.as_ref().map(|s| &s.translations).unwrap_or(&Vec::new())),
                    json_string(&episode.downloads),
                    episode.id as i64,
                ],
            )?;
        }
    }
    transaction.commit()?;
    Ok(())
}

fn ensure_novel_date_column(connection: &Connection) -> Result<(), RepositoryError> {
    let mut statement = connection.prepare("PRAGMA table_info(novel)")?;
    let has_date = statement
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .any(|column| column == "date");
    if !has_date {
        connection.execute("ALTER TABLE novel ADD COLUMN date TEXT", [])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn temporary_database() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("系统时间应晚于 UNIX 纪元")
            .as_nanos();
        std::env::temp_dir().join(format!("xindex-test-{}-{nanos}.db", std::process::id()))
    }

    /// 单集列表必须按 `sort`、`ep` 排序：标题是任意文本，按标题排会把「第10集」排到
    /// 「第1集」前面（10, 11, …, 16, 1, 2, …）。
    #[test]
    fn episode_list_orders_by_sort_and_ep_not_title() {
        let path = temporary_database();
        let repository = LibraryRepository::new(path.clone());
        repository.open().expect("应能初始化测试数据库");

        let show = repository
            .create(
                ItemKind::Show,
                json!({
                    "title": { "original": { "text": "排序测试", "language": "zh-Hans" }, "translations": [] },
                    "year": 2024,
                }),
            )
            .expect("应能创建 Show");
        let show_id = show.id();

        for ep in 1..=12u32 {
            repository
                .create(
                    ItemKind::Episode,
                    json!({
                        "show_id": show_id,
                        "title": {
                            "original": { "text": format!("第{ep}集"), "language": "zh-Hans" },
                            "translations": [],
                        },
                        "sort": f64::from(ep),
                        "ep": ep,
                    }),
                )
                .expect("应能创建 Episode");
        }

        let page = repository
            .list(ItemKind::Episode, Some(show_id), None, None, 1, 100)
            .expect("应能列出单集");
        let episodes: Vec<u32> = page.items.iter().filter_map(|item| item.ep).collect();
        assert_eq!(episodes, (1..=12).collect::<Vec<u32>>(), "单集应按集数升序返回");

        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(PathBuf::from(format!("{}{suffix}", path.display())));
        }
    }

    #[test]
    fn novel_date_migrates_existing_schema_and_roundtrips() {
        let path = temporary_database();
        // 先建立不含 date 列的旧版 novel 表，验证自动迁移
        {
            let conn = Connection::open(&path).expect("应能打开旧库");
            conn.execute_batch(
                "CREATE TABLE novel (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    title_original_text TEXT NOT NULL,
                    title_original_language TEXT NOT NULL,
                    title_translations TEXT NOT NULL DEFAULT '[]',
                    nsfw INTEGER NOT NULL DEFAULT 0,
                    year INTEGER,
                    authors TEXT NOT NULL DEFAULT '[]',
                    platforms TEXT NOT NULL DEFAULT '[]',
                    summary_original_text TEXT,
                    summary_original_language TEXT,
                    summary_translations TEXT NOT NULL DEFAULT '[]',
                    downloads TEXT NOT NULL DEFAULT '[]'
                );",
            )
            .unwrap();
        }

        let repository = LibraryRepository::new(path.clone());
        repository
            .open()
            .expect("应能迁移旧库 novel 表并补上 date 列");

        let created = repository
            .create(
                ItemKind::Novel,
                json!({
                    "title": { "original": { "text": "带日期小说", "language": "zh-Hans" }, "translations": [] },
                    "year": 2026,
                    "date": "2026-04-12",
                    "authors": ["作者甲"],
                }),
            )
            .expect("应能创建带 date 的 Novel");
        let loaded = repository.get(ItemKind::Novel, created.id()).unwrap();
        match loaded {
            Item::Novel(novel) => assert_eq!(novel.date.as_deref(), Some("2026-04-12")),
            other => panic!("预期 Novel，实际为 {other:?}"),
        }

        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(PathBuf::from(format!("{}{suffix}", path.display())));
        }
    }
}
