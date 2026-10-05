# Source Library

个人资料源管理库：以 SQLite 数据库保存小说、电影和剧集资料及下载链接，自带 Web 前端，单二进制即可运行。

- **单一事实源**：`library.db` 保存全部数据，不依赖任何 JSON 文件或条目目录。
- **单二进制部署**：Rust 后端内嵌 Vue 3 前端静态文件，运行时不需要 Node.js、Python 或外部 CDN。
- **本机单用户**：默认只监听 `127.0.0.1`。

完整设计文档见 [docs.md](docs.md)。

## 功能

- 七种数据类型（小说、小说集合、电影、电影系列、剧集、剧集系列、单集）的增删改查。
- 列表搜索（`q`）、年份筛选、服务端分页。
- 外部服务代理，由后端发起请求以避免浏览器 CORS 限制：
  - 翻译：MyMemory / Google2 / OpenAI 兼容接口 / DeepL；
  - 元数据搜索：Bangumi / TMDB。
- Catppuccin 四种主题（Latte / Frappé / Macchiato / Mocha）× 十四种强调色，持久化保存。

## 技术栈

| 层 | 技术 |
|---|---|
| 后端 | Rust（edition 2024，nightly）、axum、rusqlite（bundled）、rust-embed、reqwest |
| 前端 | Vue 3、Vite、TypeScript、`@catppuccin/palette`、vue-router、vue-sonner |
| 构建 | `cargo` + `bun`（`build.rs` 自动构建前端并嵌入二进制） |

## 快速开始

```sh
# 在仓库根目录启动（默认监听 127.0.0.1:6543，默认数据库 ./library.db）
./bin/source-library
```

浏览器打开 <http://127.0.0.1:6543> 使用前端界面。

### 命令行参数

```
source-library [选项]

选项：
  -a, --addr <主机:端口>  后端监听地址（默认：127.0.0.1:6543）
  -d, --database <文件>   SQLite 资料库文件路径（默认：当前目录下的 library.db）
  -h, --help              显示帮助信息
  -V, --version           显示版本信息
```

示例：

```sh
./bin/source-library -a 127.0.0.1:8000 -d /path/to/library.db
```

## 从源码构建

构建依赖：Rust nightly（见 `rust-toolchain.toml`）与 [bun](https://bun.sh)（构建时用于编译前端）。

```sh
scripts/build-release.sh            # 构建 release 并复制到 bin/source-library
scripts/build-release.sh --no-copy  # 仅构建，产物保留在 target/release/
```

## API 概览

API 按数据模型划分为七组独立资源，请求与响应均为条目 JSON（不含 `kind` 字段，类型由路径确定）：

```text
GET/POST        /api/novels                  /api/novel-collections
GET/PUT/DELETE  /api/novels/{id}             /api/novel-collections/{id}

GET/POST        /api/movies                  /api/movie-collections
GET/PUT/DELETE  /api/movies/{id}             /api/movie-collections/{id}

GET/POST        /api/shows                   /api/show-collections
GET/PUT/DELETE  /api/shows/{id}              /api/show-collections/{id}

GET/POST        /api/episodes
GET/PUT/DELETE  /api/episodes/{id}

GET             /api/stats                   /api/health
POST            /api/translate               翻译代理（provider: mymemory | google2 | openai | deepl）
GET             /api/metadata/search         元数据搜索（source: bangumi | tmdb，支持 keyword 搜索与 id 详情）
```

- 新建条目不能指定 `id`（携带返回 409）；更新时 `id` 必须与 URL 一致（不一致返回 409）。
- 列表接口支持 `q`、`year`、`page`、`page_size`（最大 100）参数，Episode 额外支持 `show_id` 精确筛选；`year=unknown` 筛选年份未知条目。响应为 `{ items, page, page_size, total }`，`items` 为列表摘要（完整条目走 `GET /api/{type}/{id}`），`q` 匹配原题与译名，`year` 筛选仅对 Novel/Movie/Show 生效。
- 违反数据约束时返回 HTTP 422，`details.errors` 携带具体问题；请求 JSON 格式错误返回 400。

## 数据模型

七种数据类型，各类型独立 ID 空间（每类一张表，删除后该类型内 ID 不复用；不同类型间 ID 可能相同）：

| 类型 | 说明 |
|---|---|
| Novel | 小说 |
| NovelCollection | 小说集合（卷），`volumes` 为卷号 → 有序 Novel ID 数组 |
| Movie | 电影 |
| MovieCollection | 电影系列（部），`installments` 为编号 → 有序 Movie ID 数组 |
| Show | 剧集条目（不存在独立的 Season 类型，需要独立维护信息的剧集内容都是普通 Show） |
| ShowCollection | 剧集系列（季），`seasons` 为季号 → 有序 Show ID 数组 |
| Episode | 单集，通过 `show_id` 归属 Show |

关键约定：

- 集合引用单向保存（作品不保存集合 ID），集合只能引用对应类型的作品。
- 约定一个条目最多属于一个同类型集合（后端当前不校验，由调用方维护）；删除被引用条目前必须先移除引用。
- 删除 Show 前必须先删除其全部 Episode（否则 422）。
- 所有条目含 `nsfw` 布尔字段；下载状态为 `unknown` / `active` / `dead`，失效链接标记 `dead` 而非删除。
- 语言使用 BCP 47（如 `zh-Hans`、`und`）。
- 媒体类下载（电影/剧集/单集）含 `audio_languages` 与 `subtitle_languages`、无 `format`；小说下载含 `format`、无语言数组。

## 数据库与备份

- 数据库文件默认位于当前目录 `library.db`，可用 `-d/--database` 指定。
- 数据库文件是唯一事实源，删除后即清空资料库（没有可恢复的 JSON 备份）。
- 备份请直接复制 `library.db`（建议先停止服务）。

## 目录结构

```text
source-library/
├── Cargo.toml                  # Rust 包（单一 crate，二进制名为 source-library）
├── build.rs                    # 构建时用 bun 构建前端并嵌入
├── rust-toolchain.toml
├── rustfmt.toml
├── src/                        # Rust 后端
│   ├── main.rs                 # CLI 与服务器启动
│   ├── api.rs                  # axum 路由与静态文件托管
│   ├── proxy.rs                # 翻译与元数据搜索代理
│   ├── models.rs               # 七种数据模型
│   ├── repository.rs           # SQLite CRUD 与校验
│   └── validation.rs           # 单条目与引用约束
├── web/                        # Vue 3 前端
│   └── src/
├── static/out/                 # 前端构建产物（编译期内嵌，不提交 Git）
├── scripts/
│   └── build-release.sh
├── bin/
│   └── source-library          # release 二进制（由 scripts/build-release.sh 构建）
├── docs.md                     # 设计文档
└── library.db                  # 数据库（不提交 Git）
```

## 开发

```sh
# 后端（build.rs 会自动构建前端并嵌入，直接运行即可）
cargo run

# 前端（开发服务器，/api 代理到 http://127.0.0.1:6543）
cd web && bun run dev

# 测试与格式化
cd web && bun run test        # vitest
cd web && bun run format      # oxfmt
```
