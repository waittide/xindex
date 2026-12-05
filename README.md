# XIndex

个人资料源管理库：以 SQLite 数据库保存小说、电影和剧集资料及下载链接，自带 Web 前端，单二进制即可运行。

- **单一事实源**：`index.db` 保存全部数据，不依赖任何 JSON 文件或条目目录。
- **单二进制部署**：Rust 后端内嵌 Vue 3 前端静态文件，运行时不需要 Node.js、Python 或外部 CDN。
- **本机单用户**：默认只监听 `127.0.0.1`。

完整设计文档见 [docs.md](docs.md)。

## 功能

- **发布日历视图（默认首页）**：覆盖库内全部带发布日期的小说、电影与剧集，默认展示今年，支持按剩余空间自适应全年/单月布局、NSFW 三态筛选（全部 / 过滤 / 仅）及黑白 → 原色整理进度可视化；在本地前后端模式下可直接于日历内增删改资源与管理单集，亦可编译为只读静态网页部署至 GitHub Pages。
- 七种数据类型（小说、小说集合、电影、电影系列、剧集、剧集系列、单集）的增删改查（小说支持 `date` 发布日期字段）。
- 列表搜索（`q`）、年份筛选、服务端分页。
- 外部服务代理，由后端发起请求以避免浏览器 CORS 限制：
  - 翻译：内嵌 LLM（OpenAI 兼容接口）+ 插件（MyMemory / Google2 / DeepL）；
  - 元数据搜索：插件（Bangumi / TMDB）；
  - provider 由插件二进制自描述，设置界面按 `GET /api/providers` 渲染（见 [docs.md](docs.md) §22）。
- Catppuccin 四种主题（Latte / Frappé / Macchiato / Mocha）× 十四种强调色，持久化保存。

## 技术栈

| 层 | 技术 |
|---|---|
| 后端 | Rust（edition 2024，nightly）、axum、rusqlite（bundled）、rust-embed、reqwest |
| 前端 | Vue 3、Vite、TypeScript、Tailwind CSS v4、shadcn-vue（Reka UI）、`@catppuccin/palette`、vue-router、vue-sonner |
| 构建 | `cargo`（workspace：宿主 + 插件二进制）+ `pnpm`（`build.rs` 自动构建前端并嵌入宿主） |

## 快速开始

```sh
# 在仓库根目录构建并启动（默认监听 127.0.0.1:6543，默认数据库 ./index.db）
cargo run --release
```

浏览器打开 <http://127.0.0.1:6543> 使用前端界面。

### 命令行参数

```
xindex [选项] [子命令]

选项：
  -a, --addr <主机:端口>  后端监听地址（默认：127.0.0.1:6543）
  -d, --database <文件>   SQLite 资料库文件路径（默认：当前目录下的 index.db）
  -P, --plugin <路径>     插件可执行文件或插件目录（可重复；默认扫描宿主所在目录）
  -h, --help              显示帮助信息
  -V, --version           显示版本信息

子命令：
  serve                   启动后端 HTTP 服务（省略子命令时的默认行为）
  export-static           导出静态日历站点所需的按年 JSON 数据（默认输出至 ./static-data）
```

示例：

```sh
./target/release/xindex serve -a 127.0.0.1:8000 -d /path/to/index.db
./target/release/xindex export-static -d /path/to/index.db -o static-data
```

## 从源码构建

构建依赖：Rust nightly（见 `rust-toolchain.toml`）与 [pnpm](https://pnpm.io)（构建时用于编译前端）。

```sh
# 前端由 build.rs 自动构建并嵌入宿主二进制
cargo build --release            # 产物：target/release/xindex
                                 #      target/release/xindex-plugin-translate
                                 #      target/release/xindex-plugin-metadata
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

GET             /api/calendar/meta           日历全局年份跨度与汇总
GET             /api/calendar/{year}         指定年份的日历资源与整理进度
GET             /api/stats                   /api/health
GET             /api/providers               provider 注册表（内嵌 + 插件，供设置界面渲染）
POST            /api/translate               翻译代理（provider 见注册表：openai | mymemory | google2 | deepl）
GET             /api/metadata/search         元数据搜索（source 见注册表：bangumi | tmdb，支持 keyword 搜索与 id 详情）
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

- 数据库文件默认位于当前目录 `index.db`，可用 `-d/--database` 指定。
- 数据库文件是唯一事实源，删除后即清空资料库（没有可恢复的 JSON 备份）。
- 备份请直接复制 `index.db`（建议先停止服务）。

## 目录结构

```text
xindex/
├── Cargo.toml                  # cargo workspace（宿主 + 插件）
├── build.rs                    # 构建时用 pnpm 构建前端并嵌入宿主
├── rust-toolchain.toml
├── rustfmt.toml
├── src/                        # Rust 后端（宿主）
│   ├── main.rs                 # CLI 与服务器启动
│   ├── api.rs                  # axum 路由与静态文件托管
│   ├── calendar.rs             # 日历整理进度聚合与静态 JSON 导出
│   ├── plugins.rs              # 插件运行时：发现/握手/签名/调用/回收
│   ├── proxy.rs                # 内嵌 LLM 翻译 + provider 路由
│   ├── models.rs               # 七种数据模型
│   ├── repository.rs           # SQLite CRUD 与校验
│   └── validation.rs           # 单条目与引用约束
├── plugins/                    # 插件（独立可执行文件）
│   ├── protocol/               # 插件协议 crate（宿主与插件共用）
│   ├── translate/              # MyMemory / Google2 / DeepL
│   └── metadata/               # Bangumi / TMDB
├── web/                        # Vue 3 前端
│   ├── src/
│   └── dist/                   # 构建产物（编译期内嵌，不提交 Git）
├── docs.md                     # 设计文档（插件协议见 §22）
└── index.db                    # 数据库（不提交 Git）
```

## 开发

```sh
# 后端（build.rs 会自动构建前端并嵌入，直接运行即可）
cargo run

# 前端（开发服务器，/api 代理到 http://127.0.0.1:6543）
cd web && pnpm run dev

# 静态日历站（导出数据 + 静态预览 / 构建）
cargo run -- export-static -d /path/to/index.db -o static-data
cd web && pnpm run dev:static
cd web && pnpm run build:static

# 测试与格式化
cd web && pnpm run test       # vitest
cd web && pnpm run format     # oxfmt

# 插件（workspace 成员，随宿主一起构建到 target/{debug,release}/）
cargo test                     # 宿主 + 插件协议 + 两个插件二进制
./target/debug/xindex-plugin-translate --stdio   # 手工调试插件（粘贴协议消息）
```
