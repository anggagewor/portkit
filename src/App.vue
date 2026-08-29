<script setup lang="ts">
import { onMounted } from 'vue'
import { Sun, Moon, LayoutDashboard, Globe, Settings, FileText, Plug } from '@lucide/vue'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useRoute } from 'vue-router'
import { useTheme } from './composables/useTheme'

const route = useRoute()
const { theme, toggleTheme, initTheme } = useTheme()

onMounted(() => {
  initTheme()
})

const menuItems = [
  { name: 'dashboard', label: 'Dashboard', slot: '01', icon: LayoutDashboard },
  { name: 'vhost', label: 'Vhost Management', slot: '02', icon: Globe },
  { name: 'logs', label: 'Logs', slot: '03', icon: FileText },
  { name: 'settings', label: 'Settings', slot: '04', icon: Settings },
]

function openPurdia() {
  openUrl('https://github.com/anggagewor/purdia')
}
</script>

<template>
  <div class="flex h-screen overflow-hidden font-sans">
    <!-- Sidebar: fixed "equipment fascia" — always dark, independent of the content theme -->
    <aside class="w-60 flex flex-col shrink-0 bg-slate-900 text-slate-300">
      <!-- Brand -->
      <div class="px-5 h-16 flex items-center gap-2.5 border-b border-white/10">
        <div class="w-8 h-8 rounded-md bg-slate-800 border border-white/10 flex items-center justify-center shrink-0">
          <Plug class="w-4 h-4 text-primary-400" />
        </div>
        <div class="leading-tight">
          <h1 class="font-display font-semibold text-[0.95rem] text-white tracking-tight">Portkit</h1>
          <p class="nameplate text-slate-500">local.dev</p>
        </div>
      </div>

      <!-- Nav -->
      <nav class="flex-1 py-4 px-3 space-y-0.5">
        <p class="px-3 pb-2 text-[0.65rem] font-semibold tracking-[0.14em] text-slate-500 uppercase">
          Panel
        </p>
        <router-link
          v-for="item in menuItems"
          :key="item.name"
          :to="{ name: item.name }"
          class="group relative w-full flex items-center gap-3 pl-3 pr-3 py-2.5 text-sm font-medium rounded-md transition-colors border-l-[3px]"
          :class="$route.name === item.name
            ? 'border-primary-400 bg-white/[0.06] text-white'
            : 'border-transparent text-slate-400 hover:bg-white/[0.04] hover:text-slate-100'"
        >
          <component
            :is="item.icon"
            class="w-4 h-4 shrink-0"
            :class="$route.name === item.name ? 'text-primary-400' : 'text-slate-500 group-hover:text-slate-300'"
          />
          <span class="flex-1">{{ item.label }}</span>
          <span class="nameplate text-slate-600 group-hover:text-slate-500" :class="$route.name === item.name ? 'text-primary-400/70' : ''">
            {{ item.slot }}
          </span>
        </router-link>
      </nav>

      <!-- Footer -->
      <div class="p-3 border-t border-white/10 space-y-1">
        <!-- Theme Toggle -->
        <button
          class="w-full flex items-center gap-3 px-3 py-2 text-sm text-slate-400 hover:bg-white/[0.04] hover:text-slate-100 rounded-md transition-colors cursor-pointer"
          @click="toggleTheme"
        >
          <Sun v-if="theme === 'dark'" class="w-4 h-4" />
          <Moon v-else class="w-4 h-4" />
          <span>{{ theme === 'dark' ? 'Light mode' : 'Dark mode' }}</span>
        </button>

        <!-- Powered by -->
        <div class="px-3 pt-1 text-xs text-slate-600">
          Built on
          <a
            href="#"
            class="text-slate-400 hover:text-primary-400 transition-colors"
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
