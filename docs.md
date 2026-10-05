# Source Library 设计

## 1. 目标

本仓库用于以 SQLite 数据库保存小说、电影和剧集资料及下载链接。

设计原则：

- `library.db` 是唯一事实源；不保存任何 JSON 文件或条目目录。
- ID 为全局自增正整数，删除后不复用；集合通过 ID 引用成员。
- 服务默认只监听 `127.0.0.1`，按本机单用户模式运行。

## 2. 仓库目录

```text
source-library/
├── Cargo.toml
├── build.rs                           # 构建时用 bun 构建前端并嵌入
├── rust-toolchain.toml
├── rustfmt.toml
├── src/                               # Rust 后端
│   ├── main.rs                        # CLI 与服务器启动
│   ├── api.rs                         # axum 路由与静态资源托管
│   ├── models.rs                      # 七种数据模型
│   ├── proxy.rs                       # 翻译与元数据搜索代理
│   ├── repository.rs                  # SQLite CRUD 与校验
│   └── validation.rs                  # 单条目与引用约束
├── web/                               # Vue 3 静态前端
│   └── src/
├── static/out/                        # 前端构建产物（编译期内嵌，不提交 Git）
├── scripts/
│   └── build-release.sh
├── bin/
│   └── source-library                 # release 二进制（由 scripts/build-release.sh 构建）
└── docs.md
```

运行时只需要 `bin/source-library` 和数据库文件；不需要 Node.js、Python 或外部 CDN。Node.js（bun）只在构建前端时使用。

## 3. 数据模型

七种数据类型，不保存 `kind` 字段，类型由 API 资源路径确定：

| 类型 | API 路径 | 说明 |
|---|---|---|
| Novel | `/api/novels` | 小说 |
| NovelCollection | `/api/novel-collections` | 小说集合（卷） |
| Movie | `/api/movies` | 电影 |
| MovieCollection | `/api/movie-collections` | 电影系列（部） |
| Show | `/api/shows` | 剧集条目 |
| ShowCollection | `/api/show-collections` | 剧集系列（季） |
| Episode | `/api/episodes` | 单集（属于 Show） |

不存在独立的 Season 数据类型。需要独立维护标题、年份、来源和下载信息的剧集内容都是普通 Show 条目；季关系仅由 ShowCollection 保存；单集内容使用 Episode 保存，通过 `show_id` 归属 Show。

## 4. ID

- 七种类型各有独立的 ID 空间：每类一张表，ID 由 SQLite `AUTOINCREMENT` 分配。
- 从 1 开始递增；删除后该类型内的 ID 不复用。
- 不同类型之间 ID 可能相同（例如 Movie 与 Show 都可能存在 ID 1），引用校验只在对应类型的表内进行。
- 新建条目不能指定 ID，由数据库自动分配；新建请求携带 `id` 会被拒绝（409 Conflict）。
- URL 路由与引用校验均按数值处理。

## 5. 通用数据约定

- JSON 使用 UTF-8，2 空格缩进；API 请求与响应均为 JSON。
- `Option<T>` 字段缺失或为 `null` 含义相同；后端统一将 `None` 序列化为 `null`。
- 所有条目类型都有 `nsfw` 布尔字段：`false` 表示非成人内容，`true` 表示成人内容（R18/NSFW）；缺省为 `false`。
- `year` 缺失或为 `null` 都表示年份未知。
- 数组即使为空也保留，避免字段形态不稳定。
- 语言使用 BCP 47，例如 `zh-Hans`、`zh-Hant`、`ja`、`en`；未知语言使用 `und`。
- 下载状态为 `unknown`、`active` 或 `dead`。
- 失效链接原则上标记为 `dead`，不直接删除历史信息。

## 6. Novel

```json
{
  "id": 1,
  "title": {
    "original": { "text": "示例小说", "language": "zh-Hans" },
    "translations": [ { "text": "Example Novel", "language": "en" } ]
  },
  "nsfw": false,
  "year": 2024,
  "authors": ["作者甲", "作者乙"],
  "platforms": [
    { "name": "起点中文网", "url": "https://example.com/book/123" },
    { "name": "实体出版", "url": null }
  ],
  "summary": null,
  "downloads": [
    {
      "type": "tg",
      "url": "https://t.me/example",
      "label": "EPUB",
      "format": "epub",
      "status": "active",
      "note": null
    }
  ]
}
```

约束：

- `title` 结构与视听作品一致；`summary` 与 `title` 同构，`null` 表示无简介。
- `authors` 至少包含一个非空作者。
- `platforms` 和 `downloads` 可以为空数组。
- 平台的 `name` 必填，`url` 可为字符串或 `null`。
- 下载的 `type`、`url`、`status` 必填；`label`、`format`、`note` 可为字符串或 `null`。

## 7. NovelCollection

支持同一卷拆成上、下册，使用卷号到有序 ID 数组的映射：

```json
{
  "id": 2,
  "title": {
    "original": { "text": "示例小说系列", "language": "zh-Hans" },
    "translations": []
  },
  "nsfw": false,
  "summary": null,
  "volumes": {
    "1": [1],
    "2": [5],
    "3": [8, 12]
  }
}
```

语义：

- 外层键是卷号。
- 数组是同一卷下的一个或多个 Novel ID（数字）。
- 数组顺序有意义，例如第三卷上册、第三卷下册。
- 第一部作品由最小卷号数组中的第一个 ID 推导，不重复保存 `first_work_id`。

### 8.4 作品元数据

Movie 和 Show 各自维护以下元数据字段（结构相同，代码独立）：

```json
{
  "platform": "TV",
  "date": "2011-04-17",
  "summary": {
    "original": { "text": "简介", "language": "zh-Hans" },
    "translations": []
  },
  "images": {
    "large": "https://example.com/cover-large.jpg",
    "common": null,
    "medium": null,
    "small": null,
    "grid": null
  },
  "tags": ["奇幻", "冒险"]
}
```

- `platform`：放送/上映平台，可扩展字符串（`TV`、`Web`、`OVA`、`剧场版`…），可为 `null`。
- `date`：精确播出日期，建议 `YYYY-MM-DD`，可为 `null`。
- `summary`：与 `title` 同构（`original` + `translations`），`null` 表示无简介。
- `images`：封面图片 URL 引用，五个尺寸（`large`/`common`/`medium`/`small`/`grid`）均可空，非空值必须是 http/https 地址；整个对象可为 `null`。
- `tags`：标签数组，可为空。

## 9. Movie

```json
{
  "id": 3,
  "title": {
    "original": { "text": "千と千尋の神隠し", "language": "ja" },
    "translations": [
      { "text": "千与千寻", "language": "zh-Hans" },
      { "text": "Spirited Away", "language": "en" }
    ]
  },
  "nsfw": false,
  "year": 2001,
  "languages": ["ja"],
  "platform": "剧场版",
  "date": "2001-07-20",
  "summary": null,
  "images": null,
  "tags": ["奇幻", "宫崎骏"],
  "metadata_sources": [
    { "provider": "imdb", "id": "tt0245429", "url": "https://www.imdb.com/title/tt0245429/" },
    { "provider": "bangumi", "id": "311", "url": "https://bgm.tv/subject/311" }
  ],
  "downloads": []
}
```

Movie 不保存集合 ID。是否属于系列由 MovieCollection 反向查询，避免双向关系不一致。Movie 与 Show 结构相同但独立维护。

## 10. MovieCollection

电影可能出现"第三部上篇、第三部下篇"，因此使用作品编号到有序 ID 数组的映射：

```json
{
  "id": 4,
  "title": {
    "original": { "text": "示例电影系列", "language": "zh-Hans" },
    "translations": []
  },
  "nsfw": false,
  "summary": null,
  "installments": {
    "1": [3],
    "2": [7],
    "3": [9, 14]
  }
}
```

语义：

- `installments["3"][0]` 是第三部上篇，`installments["3"][1]` 是第三部下篇。
- 第一部作品由最小编号数组中的第一个 ID 推导。
- 不保存 `first_work_id`、`order` 或成员包装对象。

## 11. Show

不存在 Season 条目。每个需要独立维护信息和下载链接的剧集内容都是普通 Show：

```json
{
  "id": 5,
  "title": {
    "original": { "text": "Game of Thrones: Season 1 Part 1", "language": "en" },
    "translations": [{ "text": "权力的游戏 第一季 上半部分", "language": "zh-Hans" }]
  },
  "nsfw": false,
  "year": 2011,
  "languages": ["en"],
  "platform": "TV",
  "date": "2011-04-17",
  "summary": null,
  "images": null,
  "tags": ["奇幻", "冒险"],
  "metadata_sources": [],
  "downloads": []
}
```

Show 不保存 `show_id`、`season_number` 或 `collection_id`。所属集合、季编号和季内顺序全部由 ShowCollection 维护；其下的单集由 Episode 保存。

## 11.1 Episode

Show 下的单集，通过 `show_id` 归属 Show：

```json
{
  "id": 7,
  "show_id": 5,
  "title": {
    "original": { "text": "蒼と白の境界線", "language": "ja" },
    "translations": [{ "text": "苍与白的境界线", "language": "zh-Hans" }]
  },
  "nsfw": false,
  "type": "main",
  "sort": 6,
  "ep": 6,
  "airdate": "2009-04-03",
  "duration": 1440,
  "summary": null,
  "downloads": []
}
```

字段约束：

- `show_id` 必填，必须引用存在的 Show，否则拒绝（422）。
- `type` 枚举：`main`（本篇）/ `special`（特别篇）/ `op`（片头曲）/ `ed`（片尾曲）/ `pv`（预告/宣传）/ `mad` / `other`，缺省 `main`。
- `sort` 非负数字，可小数（如 `6.5` 插在正片之间），缺省 `0`。
- `ep` 非负整数，允许 `0`（第 0 集/特别篇编号），缺省 `0`。
- `airdate` 播出日期，可空。
- `duration` 时长，单位秒，整数，`null` 表示未知。
- `summary` 与 `title` 同构，`null` 表示无简介。
- `downloads` 复用媒体下载结构（MediaDownload）：

```json
{
  "type": "tg",
  "url": "https://t.me/...",
  "label": null,
  "status": "active",
  "audio_languages": ["ja"],
  "subtitle_languages": ["zh-Hans"],
  "note": null
}
```

  - `type`、`url`、`status` 必填；`label`、`note` 可空。
  - `audio_languages`、`subtitle_languages` 缺省为空数组，元素须为 BCP 47 语言标签。
  - 与 NovelDownload 的区别：媒体下载**没有** `format` 字段，但含音轨/字幕语言数组；NovelDownload 有 `format`、无语言数组。

Episode 不参与集合；删除 Show 前必须先删除其全部 Episode（否则 422）。

## 12. ShowCollection

```json
{
  "id": 6,
  "title": {
    "original": { "text": "Game of Thrones", "language": "en" },
    "translations": []
  },
  "nsfw": false,
  "summary": null,
  "seasons": {
    "1": [5, 11],
    "2": [13],
    "3": [16, 17]
  }
}
```

- 外层键是季编号，数组是该季下的有序 Show ID。
- 一季只有一个条目时仍使用数组。
- 不保存独立的 `first_work_id`、`members`、`order` 或 `season_number`。

## 13. 集合编号规则

NovelCollection 的 `volumes`、MovieCollection 的 `installments` 和 ShowCollection 的 `seasons` 使用相同约束：

- 键必须是无前导零的非负整数字符串，例如 `"0"`、`"1"`、`"2"`、`"10"`。
- `"0"` 可以表示特别篇、前传、特别卷或特别季。
- 不接受 `"01"`、`"S1"`、`"Season 1"` 或负数。
- 每个键对应一个非空 ID 数组。
- 数组顺序有意义。
- 编号按数值排序，不能按字符串排序，否则 `"10"` 会错误地排在 `"2"` 前面。

## 14. 数据关系

```mermaid
flowchart TD
    NC[NovelCollection]
    N1[Novel 1]
    N2[Novel 2]

    MC[MovieCollection]
    M1[Movie 1]
    M2[Movie 2 上篇]
    M3[Movie 2 下篇]

    SC[ShowCollection]
    S1[Show 第一季条目 1]
    S2[Show 第一季条目 2]
    S3[Show 第二季条目]
    E1[Episode 1]
    E2[Episode 2]

    NC -->|volumes 中的 ID| N1
    NC -->|volumes 中的 ID| N2

    MC -->|installments 同一编号| M1
    MC -->|installments 同一编号| M2
    MC -->|installments 同一编号| M3

    SC -->|seasons 1| S1
    SC -->|seasons 1| S2
    SC -->|seasons 2| S3
    S1 -->|show_id| E1
    S1 -->|show_id| E2
```

关系约束：

- NovelCollection 只能引用 Novel。
- MovieCollection 只能引用 Movie。
- ShowCollection 只能引用 Show。
- 集合不能引用其他集合。
- 所有引用 ID 必须存在。
- 同一个条目在同一个集合内不能重复。
- 同一个条目最多属于一个同类型集合（后端当前不校验该约束，由调用方维护）。
- 删除被引用条目前，必须先从集合中移除引用。
- Episode 的 `show_id` 必须引用存在的 Show；删除 Show 前必须先删除其全部 Episode。

## 15. 数据库 Schema

每类数据一张表（表名为单数：`novel` / `novel_collection` / `movie` / `movie_collection` / `show` / `show_collection` / `episode`），条目 JSON 展开为列存储：

```sql
-- 通用结构：标题三列 + 业务列 + JSON 列
CREATE TABLE novel (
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
);
CREATE INDEX IF NOT EXISTS idx_novel_year ON novel (year);
CREATE INDEX IF NOT EXISTS idx_novel_title ON novel (title_original_text COLLATE NOCASE);

-- novel_collection / movie_collection / show_collection 同构：
--   id, title_original_text, title_original_language, title_translations, nsfw,
--   summary_original_text, summary_original_language, summary_translations,
--   volumes / installments / seasons TEXT NOT NULL DEFAULT '{}'

-- movie / show 同构，额外业务列：
--   year, languages, platform, date, images, tags, metadata_sources, downloads

CREATE TABLE episode (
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
```

- `title_original_text`（配合 `COLLATE NOCASE`）用于标题索引与列表排序；`title_translations` 为译名 JSON 数组，`q` 搜索对两者做不区分大小写的包含匹配（`instr(lower(...))`）。
- `year` 是筛选列（仅 novel / movie / show 有）；`show_id` 是 episode 的归属列。
- 每次写入在单个事务内完成：校验单条数据与跨表引用 → INSERT / UPDATE / DELETE。
- 数据库文件默认位于当前目录 `library.db`，可用 `-d/--database` 指定。
- 数据库文件不提交 Git（见 `.gitignore`）。

## 16. 写入约束

新增、编辑和删除操作都会在提交前检查以下约束，违反数据约束返回 HTTP 422，`details.errors` 携带具体问题：

1. 所有条目 JSON 能按其类型对应的模型解析（解析失败返回 400）。
2. ID 为正整数，且在该类型表内唯一（数据库主键保证）。
3. 年份在 1 至 9999 之间，`null` 表示未知。
4. 集合引用存在且类型正确。
5. 集合编号键为无前导零的非负整数字符串；每个编号对应非空 ID 数组；组内 ID 无重复、无 0。
6. Episode 的 `show_id` 引用存在且类型为 Show。
7. 下载 URL 协议合法，仅支持 `http`、`https`、`magnet`、`tg`。
8. 同一条目中不存在完全重复的下载 URL。
9. 语言代码满足 BCP 47 约定格式（主语言 2–8 位字母，子标签 1–8 位字母数字，如 `zh-Hans`、`und`；`zh_Hans` 无效）。
10. `nsfw` 为布尔值，缺省 `false`；`true` 表示该条目为成人内容。
11. 图片 URL 必须是 `http`/`https`；`authors`、`tags[]`、`platform.name`、`metadata_sources[].provider/id` 等文本字段非空。
12. `sort` 必须为非负有限数字；`ep` 为非负整数。

其余非校验型错误：

- 新建请求携带 `id`、更新请求的 `id` 与 URL 不一致 → 409 Conflict。
- 请求 JSON 字段缺失、类型错误或含未知字段 → 400 Bad Request。
- 删除仍被 Episode 或集合引用的条目 → 422。
- 对不存在的 ID 执行 GET / PUT / DELETE → 404。

注：约定"同一个条目最多属于一个同类型集合"，后端当前不校验，由调用方（前端 / 脚本）维护。

## 18. 写入流程

1. 调用方（前端或脚本）提交条目 JSON。
2. Rust 后端根据 API 路径选择数据模型。
3. 校验单条数据（模型解析 + 字段约束）与跨表引用（集合成员、Episode 的 `show_id`）。
4. 新建条目时由 SQLite `AUTOINCREMENT` 分配 ID；新建请求携带 `id` 会被拒绝（409）。
5. 在同一 SQLite 事务内完成单表 INSERT / UPDATE / DELETE，返回完整条目。

## 19. Rust API 与 Vue 前端

API 按数据模型划分为七组独立资源；资源类型由路径确定，条目 JSON 不含 `kind` 字段（Episode 的 `type` 是集类型，保留）：
> 后端同时注册单数路径别名（`/api/novel`、`/api/show`、`/api/episode` 等），与下列复数路径行为一致。

```text
GET    /api/novels
POST   /api/novels
GET    /api/novels/{id}
PUT    /api/novels/{id}
DELETE /api/novels/{id}

GET    /api/novel-collections
POST   /api/novel-collections
GET    /api/novel-collections/{id}
PUT    /api/novel-collections/{id}
DELETE /api/novel-collections/{id}

GET    /api/movies
POST   /api/movies
GET    /api/movies/{id}
PUT    /api/movies/{id}
DELETE /api/movies/{id}

GET    /api/movie-collections
POST   /api/movie-collections
GET    /api/movie-collections/{id}
PUT    /api/movie-collections/{id}
DELETE /api/movie-collections/{id}

GET    /api/shows
POST   /api/shows
GET    /api/shows/{id}
PUT    /api/shows/{id}
DELETE /api/shows/{id}

GET    /api/show-collections
POST   /api/show-collections
GET    /api/show-collections/{id}
PUT    /api/show-collections/{id}
DELETE /api/show-collections/{id}

GET    /api/episodes
POST   /api/episodes
GET    /api/episodes/{id}
PUT    /api/episodes/{id}
DELETE /api/episodes/{id}

GET    /api/stats
GET    /api/health
```

创建和更新接口直接接收对应的 Novel、NovelCollection、Movie、MovieCollection、Show、ShowCollection 或 Episode JSON。新建条目不能指定 `id`（携带会返回 409）；更新时 `id` 必须与 URL 一致。列表接口支持 `q`、`year`、`page` 和 `page_size` 参数（Episode 列表额外支持 `show_id` 精确筛选），并返回 `{ items, page, page_size, total }`；最大页大小为 100。`year=unknown` 筛选年份未知的条目。`items` 是列表摘要（仅含 `id`、`title`、`year`、`show_id`、`ep`、`sort`），完整条目通过 `GET /api/{type}/{id}` 获取；`q` 对原题与译名做不区分大小写的包含匹配；`year` 筛选仅对 Novel、Movie、Show 生效。列表按标题不区分大小写排序，标题相同按 ID 排序；`page` 超过总页数时收敛到最后一页。

错误响应统一为：

```json
{
  "error": {
    "status": 422,
    "message": "本次操作会破坏资料库约束",
    "details": { "errors": [{ "id": 1, "code": "missing_reference", "message": "…" }] }
  }
}
```

Vue 前端负责：

- 列表、搜索、类型和年份筛选由服务端分页；每类资料每页显示 20 个条目，使用统一的数字分页组件。
- 侧边栏仅提供小说、电影、剧集三类入口；剧集组内通过滑块切换器在条目、系列、单集之间查看。
- 新增、编辑和删除七种数据类型。
- 动态增删作者、平台、译名、来源和媒体下载链接。
- 编辑集合编号及编号下的有序 ID 数组，支持增删和排序。
- 展示条目 ID 和引用关系。
- 使用官方 `@catppuccin/palette` CSS 包提供 Latte、Frappé、Macchiato 和 Mocha 四种主题，支持十四种强调色并持久化。

Vue 构建结果为纯静态文件，由 Rust 后端嵌入静态文件进行托管。

## 20. 外部服务代理

### POST /api/translate

请求体：

```json
{
  "provider": "google2",
  "text": "こんにちは",
  "target": "zh-Hans",
  "source": "ja",
  "endpoint": null,
  "key": null,
  "model": null
}
```

响应：`{ "text": "译文" }`。

- `provider`：`google2`（免密钥，源语言固定 auto）/ `mymemory`（免密钥，必须提供 `source`）/ `openai`（需 `key`，`endpoint` 默认 `https://api.openai.com/v1`，`model` 默认 `gpt-4o-mini`）/ `deepl`（需 `key`，`endpoint` 默认 `https://api-free.deepl.com`）。
- 目标语言映射：`zh-Hans` → `zh-CN` / `ZH-HANS`，`zh-Hant` → `zh-TW` / `ZH-HANT`。

### GET /api/metadata/search

查询参数：`source` 必填（`bangumi` | `tmdb`）；`keyword` 搜索关键词；`id` 按条目 ID 直接拉取详情（`keyword` 与 `id` 至少提供一个）；`endpoint` 覆盖默认 API 地址；`key` API Key（TMDB 必需，Bangumi 可选）。

响应：`{ "items": [MetadataCandidate] }`，候选字段：

| 字段 | 说明 |
|---|---|
| `source_id` | 外部条目 ID |
| `title` | 主标题（Bangumi 原名；TMDB 本地化标题） |
| `title_cn` | Bangumi `name_cn`；TMDB `original_title` / `original_name`（原题） |
| `date` | Bangumi `date`；TMDB `release_date` / `first_air_date` |
| `summary` | 简介 |
| `image` | 封面（TMDB 为 w185 海报 URL） |
| `url` | 详情页 URL |

- Bangumi 默认 endpoint `https://api.bgm.tv`，搜索取前 8 条；按 `id` 拉取详情。
- TMDB 默认 endpoint `https://api.themoviedb.org/3`，搜索走 `/search/multi`（含电影与剧集，`include_adult=true`，`language=zh-CN`）；按 `id` 拉详情时先试 movie，404 再试 tv。

## 21. 使用

```sh
# 在仓库根目录启动（默认监听 127.0.0.1:6543，默认数据库 library.db）
./bin/source-library

# 自定义地址或数据库文件
./bin/source-library -a 127.0.0.1:8000 -d /path/to/library.db
```

浏览器打开 `http://127.0.0.1:6543` 使用前端界面。数据库文件删除后即清空资料库（没有可恢复的 JSON 备份）；备份请直接复制 `library.db`。
