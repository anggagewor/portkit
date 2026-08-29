import { createRouter, createWebHistory } from 'vue-router'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    {
      path: '/',
      name: 'dashboard',
      component: () => import('./pages/DashboardPage.vue'),
    },
    {
      path: '/vhost',
      name: 'vhost',
      component: () => import('./pages/VhostPage.vue'),
    },
    {
      path: '/vhost/:domain',
      name: 'vhost-detail',
      component: () => import('./pages/VhostDetailPage.vue'),
      props: true,
    },
    {
      path: '/settings',
      name: 'settings',
      component: () => import('./pages/SettingsPage.vue'),
    },
    {
      path: '/logs',
      name: 'logs',
      component: () => import('./pages/LogsPage.vue'),
    },
  ],
})

export default router
