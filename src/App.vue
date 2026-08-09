<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { Sun, Moon, LayoutDashboard, Database, Globe, Settings } from '@lucide/vue'
import { openUrl } from '@tauri-apps/plugin-opener'
import DashboardPage from './pages/DashboardPage.vue'
import DatabasePage from './pages/DatabasePage.vue'
import VhostPage from './pages/VhostPage.vue'
import SettingsPage from './pages/SettingsPage.vue'
import { useTheme } from './composables/useTheme'

type Page = 'dashboard' | 'database' | 'vhost' | 'settings'

const activePage = ref<Page>('dashboard')
const { theme, toggleTheme, initTheme } = useTheme()

onMounted(() => {
  initTheme()
})

const menuItems = [
  { id: 'dashboard' as Page, label: 'Dashboard', icon: LayoutDashboard },
  { id: 'database' as Page, label: 'Database Manager', icon: Database },
  { id: 'vhost' as Page, label: 'Vhost Management', icon: Globe },
  { id: 'settings' as Page, label: 'Settings', icon: Settings },
]

function openPurdia() {
  openUrl('https://github.com/anggagewor/purdia')
}
</script>

<template>
  <div class="flex h-screen overflow-hidden">
    <!-- Sidebar -->
    <aside class="w-56 flex flex-col shrink-0 border-r border-gray-200 bg-white dark:bg-gray-900 dark:border-gray-700">
      <!-- Brand -->
      <div class="px-5 py-4 border-b border-gray-200 dark:border-gray-700">
        <h1 class="text-xl font-bold text-gray-900 dark:text-gray-100 tracking-tight">Portkit</h1>
      </div>

      <!-- Nav -->
      <nav class="flex-1 p-3 space-y-1">
        <button
          v-for="item in menuItems"
          :key="item.id"
          class="w-full flex items-center gap-3 px-3 py-2 text-sm font-medium rounded-lg transition-colors cursor-pointer"
          :class="activePage === item.id
            ? 'bg-primary-50 text-primary-700 dark:bg-primary-900/30 dark:text-primary-300'
            : 'text-gray-600 hover:bg-gray-100 dark:text-gray-400 dark:hover:bg-gray-800'"
          @click="activePage = item.id"
        >
          <component :is="item.icon" class="w-4 h-4 shrink-0" />
          <span>{{ item.label }}</span>
        </button>
      </nav>

      <!-- Footer -->
      <div class="p-3 border-t border-gray-200 dark:border-gray-700 space-y-3">
        <!-- Theme Toggle -->
        <button
          class="w-full flex items-center gap-3 px-3 py-2 text-sm text-gray-600 hover:bg-gray-100 rounded-lg transition-colors cursor-pointer dark:text-gray-400 dark:hover:bg-gray-800"
          @click="toggleTheme"
        >
          <Sun v-if="theme === 'dark'" class="w-4 h-4" />
          <Moon v-else class="w-4 h-4" />
          <span>{{ theme === 'dark' ? 'Light Mode' : 'Dark Mode' }}</span>
        </button>

        <!-- Powered by -->
        <div class="px-3 text-xs text-gray-400 dark:text-gray-500">
          Powered by
          <a
            href="#"
            class="text-primary-500 hover:text-primary-600 dark:text-primary-400 dark:hover:text-primary-300"
            @click.prevent="openPurdia"
          >purdia</a>
        </div>
      </div>
    </aside>

    <!-- Main Content -->
    <main class="flex-1 overflow-y-auto p-6">
      <DashboardPage v-if="activePage === 'dashboard'" />
      <DatabasePage v-else-if="activePage === 'database'" />
      <VhostPage v-else-if="activePage === 'vhost'" />
      <SettingsPage v-else-if="activePage === 'settings'" />
    </main>
  </div>
</template>
