<script setup lang="ts">
import { onMounted } from 'vue'
import { Sun, Moon, LayoutDashboard, Database, Globe, Settings, FileText } from '@lucide/vue'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useRouter } from 'vue-router'
import { useTheme } from './composables/useTheme'

const router = useRouter()
const { theme, toggleTheme, initTheme } = useTheme()

onMounted(() => {
  initTheme()
})

const menuItems = [
  { name: 'dashboard', label: 'Dashboard', icon: LayoutDashboard },
  { name: 'database', label: 'Database Manager', icon: Database },
  { name: 'vhost', label: 'Vhost Management', icon: Globe },
  { name: 'settings', label: 'Settings', icon: Settings },
  { name: 'logs', label: 'Logs', icon: FileText },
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
        <router-link
          v-for="item in menuItems"
          :key="item.name"
          :to="{ name: item.name }"
          class="w-full flex items-center gap-3 px-3 py-2 text-sm font-medium rounded-lg transition-colors"
          active-class="bg-primary-50 text-primary-700 dark:bg-primary-900/30 dark:text-primary-300"
          :class="$route.name !== item.name ? 'text-gray-600 hover:bg-gray-100 dark:text-gray-400 dark:hover:bg-gray-800' : ''"
        >
          <component :is="item.icon" class="w-4 h-4 shrink-0" />
          <span>{{ item.label }}</span>
        </router-link>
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
      <router-view />
    </main>
  </div>
</template>
