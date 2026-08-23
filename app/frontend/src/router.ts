import { createRouter, createWebHistory } from 'vue-router'

import App from './App.vue'

/** 前端路由使用 history 模式：后端 serve_frontend 对未知路径回退到 index.html，刷新/直链均可用。 */
const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', redirect: '/shows' },
    { path: '/settings', component: App },
    { path: '/:resource', component: App },
    { path: '/:resource/:id(\\d+)', component: App },
    { path: '/:pathMatch(.*)*', redirect: '/shows' },
  ],
})

export default router
