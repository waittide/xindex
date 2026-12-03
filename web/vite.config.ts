import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath, URL } from 'node:url'

import tailwindcss from '@tailwindcss/vite'
import vue from '@vitejs/plugin-vue'
import { defineConfig, type Plugin } from 'vite'
import vueDevTools from 'vite-plugin-vue-devtools'

const rootDir = dirname(fileURLToPath(import.meta.url))
const staticDataDir = resolve(rootDir, '../static-data')

function staticCalendarPlugin(basePath: string, outDir: string): Plugin {
  const normalizedBase = basePath.endsWith('/') ? basePath : `${basePath}/`
  return {
    name: 'xindex-static-calendar',
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const url = req.url?.split('?')[0] ?? ''
        let rel: string | null = null
        if (url.startsWith(`${normalizedBase}data/`)) {
          rel = url.slice(`${normalizedBase}data/`.length)
        } else if (url.startsWith('/data/')) {
          rel = url.slice('/data/'.length)
        }
        if (!rel || rel.includes('..')) return next()
        const target = resolve(staticDataDir, rel)
        if (!target.startsWith(staticDataDir) || !existsSync(target)) {
          res.statusCode = 404
          res.end('Not found')
          return
        }
        res.setHeader('Content-Type', 'application/json; charset=utf-8')
        res.end(readFileSync(target))
      })
    },
    closeBundle() {
      const resolvedOut = resolve(rootDir, outDir)
      if (!existsSync(resolvedOut)) return
      if (existsSync(staticDataDir)) {
        const targetDataDir = resolve(resolvedOut, 'data')
        mkdirSync(targetDataDir, { recursive: true })
        cpSync(staticDataDir, targetDataDir, { recursive: true })
      }
      const indexHtml = resolve(resolvedOut, 'index.html')
      if (existsSync(indexHtml)) {
        cpSync(indexHtml, resolve(resolvedOut, '404.html'))
      }
      writeFileSync(resolve(resolvedOut, '.nojekyll'), '')
    },
  }
}

export default defineConfig(({ command }) => {
  const isStatic = process.env.VITE_APP_MODE === 'static'
  const base = isStatic ? (process.env.VITE_BASE_PATH ?? '/xindex/') : '/'
  const outDir = isStatic ? 'dist-static' : 'dist'

  const plugins = [
    vue(),
    tailwindcss(),
    ...(command === 'serve' ? [vueDevTools()] : []),
    ...(isStatic ? [staticCalendarPlugin(base, outDir)] : []),
  ]

  return {
    base,
    plugins,
    resolve: {
      alias: {
        '@': fileURLToPath(new URL('./src', import.meta.url)),
      },
    },
    build: {
      outDir,
      emptyOutDir: true,
    },
    server: {
      host: '127.0.0.1',
      proxy: isStatic
        ? undefined
        : {
            '/api': 'http://127.0.0.1:6543',
          },
    },
  }
})
