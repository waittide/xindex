# xindex-web

XIndex Web 前端（Vue 3 + TypeScript + Tailwind CSS v4 + shadcn-vue / Reka UI）。

## 开发与构建

```sh
pnpm install

# 前后端分离开发（默认代理 /api -> http://127.0.0.1:6543）
pnpm run dev

# 构建内嵌到 Rust 二进制的前端（输出至 dist/）
pnpm run build

# 静态只读日历站开发与构建（读取 ../static-data，输出至 dist-static/，默认 base=/xindex/）
pnpm run dev:static
pnpm run build:static

# 类型检查、测试与格式化
pnpm run type-check
pnpm run test
pnpm run format
```
