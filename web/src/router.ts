import { createRouter, createWebHistory } from 'vue-router'

import App from './App.vue'
import { IS_STATIC_MODE } from './calendarData'

/** 前端路由使用 history 模式：
 *  - 服务端模式：默认展示发布日历（/），可切换至资料库（/:resource）与设置（/settings）。
 *  - 静态站点模式：仅保留发布日历视图，适配 GitHub Pages 子路径（BASE_URL）。
 */
const routes = IS_STATIC_MODE
  ? [
      { path: '/', name: 'calendar', component: App },
      { path: '/calendar', name: 'calendar-alias', component: App },
      { path: '/:pathMatch(.*)*', redirect: '/' },
    ]
  : [
      { path: '/', name: 'calendar', component: App },
      { path: '/calendar', name: 'calendar-alias', component: App },
      { path: '/settings', name: 'settings', component: App },
      { path: '/:resource', name: 'library', component: App },
      { path: '/:resource/:id(\\d+)', name: 'library-detail', component: App },
      { path: '/:pathMatch(.*)*', redirect: '/' },
    ]

const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes,
})

export default router
