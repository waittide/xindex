# Source Library 设计

## 1. 目标

本仓库用于以 SQLite 数据库保存小说、电影和剧集资料及下载链接。

设计原则：

- `library.sqlite3` 是唯一事实源；不保存任何 JSON 文件或条目目录。
- ID 为全局自增正整数，删除后不复用；集合通过 ID 引用成员。
- 服务默认只监听 `127.0.0.1`，按本机单用户模式运行。

## 2. 仓库目录

```text
source-library/
├── bin/
│   └── source-library                 # release 二进制（由 scripts/build-release.sh 构建）
├── scripts/
│   └── build-release.sh
├── app/
│   ├── backend/                       # Rust 后端
│   │   ├── Cargo.toml
│   │   ├── build.rs                   # 构建时用 bun 构建前端并嵌入
│   │   └── src/
│   │       ├── main.rs                # CLI 与服务器启动
│   │       ├── api.rs                 # axum 路由
│   │       ├── models.rs              # 七种数据模型
│   │       ├── repository.rs          # SQLite CRUD 与校验
│   │       └── validation.rs          # 单条目与引用约束
│   ├── frontend/                      # Vue 3 静态前端
│   │   ├── src/
│   │   └── dist/                      # 构建产物，不提交 Git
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

- 七种类型共享同一个自增 ID 空间（单表 `items`），全局唯一。
- 从 1 开始递增；已删除的 ID 不复用。
- 新建条目不能指定 ID，由数据库自动分配。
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
- `downloads` 复用媒体下载结构。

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
- 同一个条目最多属于一个同类型集合。
- 删除被引用条目前，必须先从集合中移除引用。
- Episode 的 `show_id` 必须引用存在的 Show；删除 Show 前必须先删除其全部 Episode。

## 15. 数据库 Schema

```sql
CREATE TABLE items (
    id INTEGER PRIMARY KEY,          -- 全局自增 ID，写入时显式指定
    kind TEXT NOT NULL,              -- novel / novel_collection / movie / movie_collection / show / show_collection / episode
    year INTEGER,                    -- 提取列，用于年份筛选
    show_id INTEGER,                 -- 提取列，仅 episode 非空，用于按 Show 筛选
    display_name TEXT NOT NULL,      -- 提取列，用于列表排序
    search_text TEXT NOT NULL,       -- 提取列，用于 q 搜索
    payload TEXT NOT NULL            -- 完整条目 JSON（含 id）
);

CREATE TABLE meta (
    key TEXT PRIMARY KEY,            -- 'next_id'：下一个待分配的 ID
    value INTEGER NOT NULL
);
```

- `payload` 是唯一事实内容；`year`、`display_name`、`search_text` 是写入时同步的派生列，便于 SQL 筛选与排序。
- `next_id` 保证删除条目后 ID 不复用。
- 每次写入在单个事务内完成：校验全库 → 应用变更 → 重写 `items` 表 → 更新 `next_id`。
- 数据库文件默认位于当前目录 `library.sqlite3`，可用 `-d/--database` 指定。
- 数据库文件不提交 Git（见 `.gitignore`）。

## 16. 写入约束

每次新增、编辑和删除操作都会在提交前检查以下约束，违反任何一条都会被拒绝（HTTP 422，`details.errors` 携带具体问题）：

1. 所有 `payload` 能按其类型对应的模型解析。
2. ID 为正整数且全局唯一（数据库主键保证）。
3. 年份在 1 至 9999 之间，`null` 表示未知。
4. 集合引用存在且类型正确。
5. 同一条目不会属于多个同类型集合。
6. 集合编号和数组顺序结构合法。
7. Episode 的 `show_id` 引用存在且类型为 Show。
8. 下载 URL Scheme 合法。
9. 同一条目中不存在完全重复的下载 URL。
10. 语言代码满足约定格式。
11. `nsfw` 为布尔值，缺省 `false`；`true` 表示该条目为成人内容。

## 18. 写入流程

1. Vue 前端提交 JSON 请求。
2. Rust 后端根据 API 路径选择数据模型。
3. 校验单条数据和全库引用关系。
4. 新建条目时分配下一个自增 ID；新建不允许携带 `id`。
5. 在同一 SQLite 事务内重写 `items` 表并推进 `next_id`。

## 19. Rust API 与 Vue 前端

API 按数据模型划分为七组独立资源；请求与响应均为条目 JSON，不含 `kind` 或 `type`：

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

创建和更新接口直接接收对应的 Novel、NovelCollection、Movie、MovieCollection、Show、ShowCollection 或 Episode JSON。新建条目不能指定 `id`；更新时 `id` 必须与 URL 一致。列表接口支持 `q`、`year`、`page` 和 `page_size` 参数（Episode 列表额外支持 `show_id` 精确筛选），并返回 `{ items, page, page_size, total }`；最大页大小为 100。`year=unknown` 筛选年份未知的条目。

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

## 20. 使用

```sh
# 在仓库根目录启动（默认监听 127.0.0.1:6543，默认数据库 library.sqlite3）
./bin/source-library

# 自定义地址或数据库文件
./bin/source-library -a 127.0.0.1:8000 -d /path/to/library.sqlite3
```

浏览器打开 `http://127.0.0.1:6543` 使用前端界面。数据库文件删除后即清空资料库（没有可恢复的 JSON 备份）；备份请直接复制 `library.sqlite3`。
