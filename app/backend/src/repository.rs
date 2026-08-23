use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;

use crate::{
    models::{Episode, Item, ItemKind, Movie, MovieCollection, Novel, NovelCollection, Show, ShowCollection},
    validation::{ValidationIssue, validate_item},
};

pub const DEFAULT_DATABASE_FILE: &str = "library.sqlite3";
const NEXT_ID_KEY: &str = "next_id";

#[derive(Debug, Clone, Serialize)]
pub struct ItemRecord {
    pub kind: ItemKind,
    pub data: Item,
}

impl ItemRecord {
    pub fn id(&self) -> u64 {
        self.data.id()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidationReport {
    pub valid:      bool,
    pub item_count: usize,
    pub errors:     Vec<ValidationIssue>,
}

#[derive(Debug, Clone)]
pub struct LibrarySnapshot {
    pub records: Vec<ItemRecord>,
    pub report:  ValidationReport,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemSummary {
    pub id:           u64,
    pub year:         Option<u16>,
    pub show_id:      Option<u64>,
    pub display_name: String,
    /// 单集的集数（从 payload 提取，仅 episode 有值）
    pub ep:           Option<u32>,
    /// 单集的排序值（从 payload 提取，仅 episode 有值）
    pub sort:         Option<f64>,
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
    InvalidRepository(Vec<ValidationIssue>),
    InvalidMutation(Vec<ValidationIssue>),
    NotFound(u64),
    Conflict(String),
}

impl std::fmt::Display for RepositoryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sql(error) => write!(formatter, "数据库错误：{error}"),
            Self::InvalidPayload(error) => write!(formatter, "条目请求数据无效：{error}"),
            Self::InvalidRepository(_) => formatter.write_str("资料库必须通过校验后才能修改"),
            Self::InvalidMutation(_) => formatter.write_str("本次操作会破坏资料库约束"),
            Self::NotFound(id) => write!(formatter, "未找到 ID 为 {id} 的条目"),
            Self::Conflict(message) => formatter.write_str(message),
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
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let connection = Connection::open(&self.path)?;
        connection.execute_batch(
            "PRAGMA busy_timeout = 5000;
             CREATE TABLE IF NOT EXISTS items (
                 id INTEGER PRIMARY KEY,
                 kind TEXT NOT NULL,
                 year INTEGER,
                 show_id INTEGER,
                 display_name TEXT NOT NULL,
                 search_text TEXT NOT NULL,
                 payload TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS meta (
                 key TEXT PRIMARY KEY,
                 value INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS items_kind ON items (kind);
             CREATE INDEX IF NOT EXISTS items_kind_year ON items (kind, year);
             CREATE INDEX IF NOT EXISTS items_display_name ON items (display_name COLLATE NOCASE);",
        )?;
        ensure_show_id_column(&connection)?;
        Ok(connection)
    }

    pub fn snapshot(&self) -> Result<LibrarySnapshot, RepositoryError> {
        let mut connection = self.open()?;
        self.snapshot_with(&mut connection)
    }

    fn snapshot_with(&self, connection: &mut Connection) -> Result<LibrarySnapshot, RepositoryError> {
        let (mut records, mut issues) = self.load_records(connection)?;
        validate_references(&records, &mut issues);
        issues.sort_by(|left, right| {
            left.id
                .cmp(&right.id)
                .then_with(|| left.code.cmp(&right.code))
                .then_with(|| left.message.cmp(&right.message))
        });
        records.sort_by(|left, right| {
            left.kind
                .as_str()
                .cmp(right.kind.as_str())
                .then_with(|| left.data.display_name().cmp(right.data.display_name()))
                .then_with(|| left.id().cmp(&right.id()))
        });
        Ok(LibrarySnapshot {
            report: ValidationReport {
                valid:      issues.is_empty(),
                item_count: records.len(),
                errors:     issues,
            },
            records,
        })
    }

    fn load_records(&self, connection: &mut Connection) -> Result<(Vec<ItemRecord>, Vec<ValidationIssue>), RepositoryError> {
        let mut records = Vec::new();
        let mut issues = Vec::new();
        let mut statement = connection.prepare("SELECT id, kind, payload FROM items")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?))
        })?;
        for row in rows {
            let (id, kind_name, payload) = row?;
            let id = id as u64;
            let kind = match kind_from_str(&kind_name) {
                Some(kind) => kind,
                None => {
                    issues.push(ValidationIssue::new("invalid_kind", format!("未知的条目类型 {kind_name:?}")).at(id));
                    continue;
                }
            };
            match parse_item(kind, payload.as_bytes()) {
                Ok(item) => {
                    issues.extend(validate_item(&item).into_iter().map(|issue| issue.at(id)));
                    records.push(ItemRecord { kind, data: item });
                }
                Err(error) => issues.push(
                    ValidationIssue::new("invalid_metadata", format!("条目数据无法解析：{error}")).at(id),
                ),
            }
        }
        Ok((records, issues))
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
        const FILTER: &str = "\"kind\" = ?1
            AND (?2 IS NULL OR (?2 = 'unknown' AND year IS NULL) OR (?2 <> 'unknown' AND year = CAST(?2 AS INTEGER)))
            AND (?3 IS NULL OR instr(lower(search_text), lower(?3)) > 0)
            AND (?4 IS NULL OR show_id = ?4)";
        let total = connection.query_row(
            &format!("SELECT COUNT(*) FROM items WHERE {FILTER}"),
            params![kind.as_str(), year, search, show_id.map(|id| id as i64)],
            |row| row.get::<_, i64>(0),
        )? as usize;
        let page = page.min(total.div_ceil(page_size).max(1));
        let mut statement = connection.prepare(&format!(
            "SELECT id, year, show_id, display_name,
                    json_extract(payload, '$.ep'), json_extract(payload, '$.sort')
             FROM items WHERE {FILTER}
             ORDER BY display_name COLLATE NOCASE, id LIMIT ?5 OFFSET ?6"
        ))?;
        let items = statement
            .query_map(
                params![
                    kind.as_str(),
                    year,
                    search,
                    show_id.map(|id| id as i64),
                    page_size as i64,
                    page.saturating_sub(1).saturating_mul(page_size) as i64,
                ],
                |row| {
                    Ok(ItemSummary {
                        id:           row.get::<_, i64>(0)? as u64,
                        year:         row.get::<_, Option<i64>>(1)?.map(|value| value as u16),
                        show_id:      row.get::<_, Option<i64>>(2)?.map(|value| value as u64),
                        display_name: row.get(3)?,
                        ep:           row.get::<_, Option<i64>>(4)?.map(|value| value as u32),
                        sort:         row.get::<_, Option<f64>>(5)?,
                    })
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ItemPage {
            items,
            page,
            page_size,
            total,
        })
    }

    pub fn get(&self, kind: ItemKind, id: u64) -> Result<Item, RepositoryError> {
        let connection = self.open()?;
        let payload = connection
            .query_row(
                "SELECT payload FROM items WHERE kind = ?1 AND id = ?2",
                params![kind.as_str(), id as i64],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .ok_or_else(|| RepositoryError::NotFound(id))?;
        parse_item(kind, payload.as_bytes())
            .map_err(|error| RepositoryError::InvalidPayload(error.to_string()))
    }

    pub fn create(&self, kind: ItemKind, mut payload: serde_json::Value) -> Result<Item, RepositoryError> {
        let mut connection = self.open()?;
        let snapshot = self.snapshot_with(&mut connection)?;
        if !snapshot.report.valid {
            return Err(RepositoryError::InvalidRepository(snapshot.report.errors));
        }
        let object = payload
            .as_object_mut()
            .ok_or_else(|| RepositoryError::InvalidPayload("请求数据必须是 JSON 对象".to_owned()))?;
        if object.contains_key("id") {
            return Err(RepositoryError::Conflict(
                "新建条目不能指定 ID，ID 由数据库自动分配".to_owned(),
            ));
        }
        let mut next_id = self.read_next_id(&connection)?;
        while snapshot.records.iter().any(|record| record.id() == next_id) {
            next_id += 1;
        }
        object.insert("id".to_owned(), serde_json::Value::from(next_id));

        let item = parse_value(kind, payload)?;
        let mut records = snapshot.records.clone();
        records.push(ItemRecord { kind, data: item.clone() });
        validate_mutation(&records)?;

        let transaction = connection.transaction()?;
        rewrite_items(&transaction, &records)?;
        write_next_id(&transaction, next_id + 1)?;
        transaction.commit()?;
        Ok(item)
    }

    pub fn update(&self, kind: ItemKind, id: u64, mut payload: serde_json::Value) -> Result<Item, RepositoryError> {
        let mut connection = self.open()?;
        let snapshot = self.snapshot_with(&mut connection)?;
        if !snapshot.report.valid {
            return Err(RepositoryError::InvalidRepository(snapshot.report.errors));
        }
        let position = snapshot
            .records
            .iter()
            .position(|record| record.kind == kind && record.id() == id)
            .ok_or_else(|| RepositoryError::NotFound(id))?;
        let object = payload
            .as_object_mut()
            .ok_or_else(|| RepositoryError::InvalidPayload("请求数据必须是 JSON 对象".to_owned()))?;
        match object.get("id") {
            Some(serde_json::Value::Number(value)) if value.as_u64() == Some(id) => {}
            Some(_) => {
                return Err(RepositoryError::Conflict(
                    "请求数据中的 ID 必须与 URL 中的 ID 完全一致".to_owned(),
                ));
            }
            None => {
                object.insert("id".to_owned(), serde_json::Value::from(id));
            }
        }

        let item = parse_value(kind, payload)?;
        let mut records = snapshot.records.clone();
        records[position] = ItemRecord { kind, data: item.clone() };
        validate_mutation(&records)?;

        let transaction = connection.transaction()?;
        rewrite_items(&transaction, &records)?;
        transaction.commit()?;
        Ok(item)
    }

    pub fn delete(&self, kind: ItemKind, id: u64) -> Result<u64, RepositoryError> {
        let mut connection = self.open()?;
        let snapshot = self.snapshot_with(&mut connection)?;
        if !snapshot.report.valid {
            return Err(RepositoryError::InvalidRepository(snapshot.report.errors));
        }
        let position = snapshot
            .records
            .iter()
            .position(|record| record.kind == kind && record.id() == id)
            .ok_or_else(|| RepositoryError::NotFound(id))?;
        let mut records = snapshot.records.clone();
        records.remove(position);
        validate_mutation(&records)?;

        let transaction = connection.transaction()?;
        rewrite_items(&transaction, &records)?;
        transaction.commit()?;
        Ok(id)
    }

    pub fn stats(&self) -> Result<Stats, RepositoryError> {
        let connection = self.open()?;
        let total = connection.query_row("SELECT COUNT(*) FROM items", [], |row| {
            row.get::<_, i64>(0)
        })? as usize;
        let mut by_type = ItemKind::ALL
            .into_iter()
            .map(|item_type| (item_type.as_str().to_owned(), 0))
            .collect::<BTreeMap<_, _>>();
        {
            let mut statement = connection.prepare("SELECT kind, COUNT(*) FROM items GROUP BY kind")?;
            let rows = statement.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })?;
            for row in rows {
                let (kind, count) = row?;
                *by_type.entry(kind).or_default() += count as usize;
            }
        }
        let mut by_year = BTreeMap::new();
        {
            let mut statement = connection.prepare(
                "SELECT year, COUNT(*) FROM items
                 WHERE kind NOT IN ('novel_collection', 'movie_collection', 'show_collection', 'episode')
                 GROUP BY year",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, i64>(1)?))
            })?;
            for row in rows {
                let (year, count) = row?;
                let key = year.map_or_else(|| "unknown".to_owned(), |year| year.to_string());
                *by_year.entry(key).or_default() += count as usize;
            }
        }
        Ok(Stats {
            total,
            by_type,
            by_year,
        })
    }

    fn read_next_id(&self, connection: &Connection) -> Result<u64, RepositoryError> {
        let stored = connection
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                params![NEXT_ID_KEY],
                |row| row.get::<_, i64>(0),
            )
            .optional()?
            .unwrap_or(0) as u64;
        Ok(stored.max(1))
    }
}

fn ensure_show_id_column(connection: &Connection) -> Result<(), RepositoryError> {
    let columns = connection
        .prepare("PRAGMA table_info(items)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    if !columns.iter().any(|name| name == "show_id") {
        connection.execute("ALTER TABLE items ADD COLUMN show_id INTEGER", [])?;
    }
    connection.execute(
        "CREATE INDEX IF NOT EXISTS items_show_id ON items (show_id)",
        [],
    )?;
    Ok(())
}

fn kind_from_str(value: &str) -> Option<ItemKind> {
    match value {
        "novel" => Some(ItemKind::Novel),
        "novel_collection" => Some(ItemKind::NovelCollection),
        "movie" => Some(ItemKind::Movie),
        "movie_collection" => Some(ItemKind::MovieCollection),
        "show" => Some(ItemKind::Show),
        "show_collection" => Some(ItemKind::ShowCollection),
        "episode" => Some(ItemKind::Episode),
        _ => None,
    }
}

macro_rules! deserialize_item {
    ($kind:expr, $input:expr, $function:ident) => {
        match $kind {
            ItemKind::Novel => serde_json::$function::<Novel>($input).map(Item::Novel),
            ItemKind::NovelCollection => serde_json::$function::<NovelCollection>($input).map(Item::NovelCollection),
            ItemKind::Movie => serde_json::$function::<Movie>($input).map(Item::Movie),
            ItemKind::MovieCollection => serde_json::$function::<MovieCollection>($input).map(Item::MovieCollection),
            ItemKind::Show => serde_json::$function::<Show>($input).map(Item::Show),
            ItemKind::ShowCollection => serde_json::$function::<ShowCollection>($input).map(Item::ShowCollection),
            ItemKind::Episode => serde_json::$function::<Episode>($input).map(Item::Episode),
        }
    };
}

fn parse_item(kind: ItemKind, bytes: &[u8]) -> Result<Item, String> {
    deserialize_item!(kind, bytes, from_slice).map_err(|error| error.to_string())
}

fn parse_value(kind: ItemKind, value: serde_json::Value) -> Result<Item, RepositoryError> {
    deserialize_item!(kind, value, from_value).map_err(|error| RepositoryError::InvalidPayload(error.to_string()))
}

fn validate_mutation(records: &[ItemRecord]) -> Result<(), RepositoryError> {
    let mut issues = Vec::new();
    for record in records {
        issues.extend(validate_item(&record.data).into_iter().map(|issue| issue.at(record.id())));
    }
    validate_references(records, &mut issues);
    if issues.is_empty() {
        Ok(())
    } else {
        Err(RepositoryError::InvalidMutation(issues))
    }
}
fn validate_references(records: &[ItemRecord], issues: &mut Vec<ValidationIssue>) {
    let mut kind_by_id = HashMap::new();
    for record in records {
        kind_by_id.entry(record.id()).or_insert(record.kind);
    }

    for record in records {
        if let Some(show_id) = record.data.show_id() {
            match kind_by_id.get(&show_id) {
                None => issues.push(
                    ValidationIssue::new("missing_show_reference", format!("剧集引用了不存在的 Show ID {show_id}"))
                        .at(record.id()),
                ),
                Some(ItemKind::Show) => {}
                Some(actual_kind) => issues.push(
                    ValidationIssue::new(
                        "wrong_show_reference_type",
                        format!("剧集要求所属条目类型为 show，但 ID {show_id} 的类型为 {actual_kind}"),
                    )
                    .at(record.id()),
                ),
            }
        }
    }

    let mut membership: HashMap<(ItemKind, u64), u64> = HashMap::new();
    for collection in records
        .iter()
        .filter(|record| record.data.members().is_some())
    {
        let expected_kind = match collection.kind {
            ItemKind::NovelCollection => ItemKind::Novel,
            ItemKind::MovieCollection => ItemKind::Movie,
            ItemKind::ShowCollection => ItemKind::Show,
            _ => unreachable!("members() 仅应由集合类型返回"),
        };
        let members = collection.data.members().expect("上方已确认该条目为集合");
        for (_, ids) in members.iter() {
            for id in ids {
                match kind_by_id.get(id) {
                    None => issues.push(
                        ValidationIssue::new("missing_reference", format!("集合引用了不存在的 ID {id}"))
                            .at(collection.id()),
                    ),
                    Some(actual_kind) if *actual_kind != expected_kind => issues.push(
                        ValidationIssue::new(
                            "wrong_reference_type",
                            format!("集合要求条目类型为 {expected_kind}，但 ID {id} 的类型为 {actual_kind}"),
                        )
                        .at(collection.id()),
                    ),
                    Some(_) => {}
                }

                let key = (expected_kind, *id);
                if let Some(other_collection_id) = membership.get(&key) {
                    if *other_collection_id != collection.id() {
                        issues.push(
                            ValidationIssue::new(
                                "multiple_collection_membership",
                                format!("ID {id} 还属于集合 {other_collection_id}"),
                            )
                            .at(collection.id()),
                        );
                    }
                } else {
                    membership.insert(key, collection.id());
                }
            }
        }
    }
}

fn rewrite_items(transaction: &Transaction<'_>, records: &[ItemRecord]) -> Result<(), RepositoryError> {
    transaction.execute("DELETE FROM items", [])?;
    {
        let mut insert = transaction.prepare_cached(
            "INSERT INTO items (id, kind, year, show_id, display_name, search_text, payload)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for record in records {
            let serialized = serde_json::to_string(&record.data).map_err(|error| {
                RepositoryError::Sql(format!("无法序列化条目 {}：{error}", record.id()))
            })?;
            let search_text = format!("{} {serialized}", record.data.display_name());
            insert.execute(params![
                record.id() as i64,
                record.kind.as_str(),
                record.data.year().map(|year| year as i64),
                record.data.show_id().map(|show_id| show_id as i64),
                record.data.display_name(),
                search_text,
                serialized,
            ])?;
        }
    }
    Ok(())
}

fn write_next_id(transaction: &Transaction<'_>, next_id: u64) -> Result<(), RepositoryError> {
    transaction.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![NEXT_ID_KEY, next_id as i64],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_repository() -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("source-library-{nonce}.sqlite3"))
    }

    #[test]
    fn creates_assign_ids_incrementally_and_never_reuses_them() {
        let path = temporary_repository();
        let repository = LibraryRepository::new(path.clone());

        let first = repository
            .create(
                ItemKind::Novel,
                serde_json::json!({
                    "title": {"original": {"text": "First", "language": "zh-Hans"}, "translations": []},
                    "year": 2024,
                    "authors": ["Author"],
                    "platforms": [],
                    "downloads": []
                }),
            )
            .unwrap();
        assert_eq!(first.id(), 1);

        let second = repository
            .create(
                ItemKind::Novel,
                serde_json::json!({
                    "title": {"original": {"text": "Second", "language": "zh-Hans"}, "translations": []},
                    "year": null,
                    "authors": ["Author"]
                }),
            )
            .unwrap();
        assert_eq!(second.id(), 2);

        repository.delete(ItemKind::Novel, 2).unwrap();
        let third = repository
            .create(
                ItemKind::Novel,
                serde_json::json!({
                    "title": {"original": {"text": "Third", "language": "zh-Hans"}, "translations": []},
                    "authors": ["Author"]
                }),
            )
            .unwrap();
        assert_eq!(third.id(), 3, "已删除的 ID 不得被复用");

        assert!(matches!(
            repository.create(
                ItemKind::Novel,
                serde_json::json!({
                    "id": 99,
                    "title": {"original": {"text": "Forbidden", "language": "zh-Hans"}, "translations": []},
                    "authors": ["Author"]
                }),
            ),
            Err(RepositoryError::Conflict(_))
        ));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn updates_keep_the_same_id_and_validate_references() {
        let path = temporary_repository();
        let repository = LibraryRepository::new(path.clone());

        let novel = repository
            .create(
                ItemKind::Novel,
                serde_json::json!({"title": {"original": {"text": "Example", "language": "zh-Hans"}, "translations": []}, "authors": ["Author"]}),
            )
            .unwrap();
        let updated = repository
            .update(
                ItemKind::Novel,
                novel.id(),
                serde_json::json!({"id": novel.id(), "title": {"original": {"text": "Renamed", "language": "zh-Hans"}, "translations": []}, "authors": ["Author"]}),
            )
            .unwrap();
        assert_eq!(updated.id(), novel.id());
        assert_eq!(updated.display_name(), "Renamed");

        let collection = repository
            .create(
                ItemKind::NovelCollection,
                serde_json::json!({"title": {"original": {"text": "Examples", "language": "zh-Hans"}, "translations": []}, "volumes": {"1": [novel.id()]}}),
            )
            .unwrap();
        assert!(matches!(
            repository.delete(ItemKind::Novel, novel.id()),
            Err(RepositoryError::InvalidMutation(_))
        ));
        assert!(matches!(
            repository.create(
                ItemKind::NovelCollection,
                serde_json::json!({"title": {"original": {"text": "Broken", "language": "zh-Hans"}, "translations": []}, "volumes": {"1": [404]}}),
            ),
            Err(RepositoryError::InvalidMutation(_))
        ));
        repository.delete(ItemKind::NovelCollection, collection.id()).unwrap();
        repository.delete(ItemKind::Novel, novel.id()).unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn lists_filter_by_year_and_search_and_paginate() {
        let path = temporary_repository();
        let repository = LibraryRepository::new(path.clone());
        repository
            .create(
                ItemKind::Movie,
                serde_json::json!({
                    "title": {"original": {"text": "Spirited Away", "language": "ja"}, "translations": []},
                    "year": 2001,
                    "languages": ["ja"]
                }),
            )
            .unwrap();
        repository
            .create(
                ItemKind::Movie,
                serde_json::json!({
                    "title": {"original": {"text": "My Neighbor Totoro", "language": "ja"}, "translations": []},
                    "year": 1988,
                    "languages": ["ja"]
                }),
            )
            .unwrap();

        let page = repository.list(ItemKind::Movie, None, Some("2001"), None, 1, 20).unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.items[0].display_name, "Spirited Away");

        let page = repository.list(ItemKind::Movie, None, None, Some("totoro"), 1, 20).unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.items[0].id, 2);

        let page = repository.list(ItemKind::Movie, None, None, None, 1, 1).unwrap();
        assert_eq!(page.page, 1);
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.total, 2);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn stats_count_by_type_and_year() {
        let path = temporary_repository();
        let repository = LibraryRepository::new(path.clone());
        repository
            .create(
                ItemKind::Novel,
                serde_json::json!({"title": {"original": {"text": "A", "language": "zh-Hans"}, "translations": []}, "year": 2020, "authors": ["X"]}),
            )
            .unwrap();
        repository
            .create(
                ItemKind::Novel,
                serde_json::json!({"title": {"original": {"text": "B", "language": "zh-Hans"}, "translations": []}, "year": null, "authors": ["X"]}),
            )
            .unwrap();

        let stats = repository.stats().unwrap();
        assert_eq!(stats.total, 2);
        assert_eq!(stats.by_type["novel"], 2);
        assert_eq!(stats.by_year["2020"], 1);
        assert_eq!(stats.by_year["unknown"], 1);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn snapshot_records_are_sorted_and_reports_issues() {
        let path = temporary_repository();
        let repository = LibraryRepository::new(path.clone());
        repository
            .create(
                ItemKind::Show,
                serde_json::json!({
                    "title": {"original": {"text": "Beta", "language": "en"}, "translations": []},
                    "year": 2010,
                    "languages": ["en"]
                }),
            )
            .unwrap();
        repository
            .create(
                ItemKind::Show,
                serde_json::json!({
                    "title": {"original": {"text": "Alpha", "language": "en"}, "translations": []},
                    "year": 2010,
                    "languages": ["en"]
                }),
            )
            .unwrap();

        let snapshot = repository.snapshot().unwrap();
        assert!(snapshot.report.valid);
        assert_eq!(snapshot.records.len(), 2);
        assert_eq!(snapshot.records[0].data.display_name(), "Alpha");
        assert_eq!(snapshot.records[1].data.display_name(), "Beta");

        assert!(matches!(
            repository.create(
                ItemKind::ShowCollection,
                serde_json::json!({"title": {"original": {"text": "Broken", "language": "zh-Hans"}, "translations": []}, "seasons": {"1": [999]}}),
            ),
            Err(RepositoryError::InvalidMutation(_))
        ));

        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute(
                "INSERT INTO items (id, kind, year, display_name, search_text, payload)
                 VALUES (?1, ?2, NULL, ?3, ?3, ?4)",
                params![
                    5i64,
                    "show_collection",
                    "Broken",
                    r#"{"id":5,"title": {"original": {"text": "Broken", "language": "zh-Hans"}, "translations": []},"seasons":{"1":[999]}}"#
                ],
            )
            .unwrap();
        drop(connection);

        let snapshot = repository.snapshot().unwrap();
        assert!(!snapshot.report.valid);
        assert!(snapshot
            .report
            .errors
            .iter()
            .any(|issue| issue.code == "missing_reference"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn episodes_require_an_existing_show_and_protect_it_from_deletion() {
        let path = temporary_repository();
        let repository = LibraryRepository::new(path.clone());

        let show = repository
            .create(
                ItemKind::Show,
                serde_json::json!({
                    "title": {"original": {"text": "Example Show", "language": "en"}, "translations": []},
                    "year": 2011,
                    "languages": ["en"]
                }),
            )
            .unwrap();
        let episode = repository
            .create(
                ItemKind::Episode,
                serde_json::json!({
                    "show_id": show.id(),
                    "title": {"original": {"text": "Episode One", "language": "en"}, "translations": []},
                    "type": "main",
                    "sort": 1,
                    "ep": 1,
                    "duration": 1440
                }),
            )
            .unwrap();
        assert_eq!(episode.id(), 2);
        assert_eq!(episode.display_name(), "Episode One");

        assert!(matches!(
            repository.create(
                ItemKind::Episode,
                serde_json::json!({
                    "show_id": 404,
                    "title": {"original": {"text": "Broken", "language": "en"}, "translations": []}
                }),
            ),
            Err(RepositoryError::InvalidMutation(_))
        ));

        let movie = repository
            .create(
                ItemKind::Movie,
                serde_json::json!({
                    "title": {"original": {"text": "Some Movie", "language": "en"}, "translations": []},
                    "year": 2000,
                    "languages": ["en"]
                }),
            )
            .unwrap();
        assert!(matches!(
            repository.create(
                ItemKind::Episode,
                serde_json::json!({
                    "show_id": movie.id(),
                    "title": {"original": {"text": "Wrong Parent", "language": "en"}, "translations": []}
                }),
            ),
            Err(RepositoryError::InvalidMutation(_))
        ));

        assert!(matches!(
            repository.delete(ItemKind::Show, show.id()),
            Err(RepositoryError::InvalidMutation(_))
        ));

        let page = repository.list(ItemKind::Episode, Some(show.id()), None, None, 1, 20).unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.items[0].show_id, Some(show.id()));

        let page = repository.list(ItemKind::Episode, None, None, None, 1, 20).unwrap();
        assert_eq!(page.total, 1);

        repository.delete(ItemKind::Episode, episode.id()).unwrap();
        repository.delete(ItemKind::Show, show.id()).unwrap();
        std::fs::remove_file(path).unwrap();
    }
}
