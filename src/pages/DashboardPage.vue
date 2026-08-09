<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { BaseButton } from '@purdia/ui'
import { RefreshCw } from '@lucide/vue'
import type { AppState } from '../types'
import { getAppState } from '../api'
import ServiceCard from '../components/ServiceCard.vue'
import SetupWizard from '../components/SetupWizard.vue'

const state = ref<AppState | null>(null)
const loading = ref(true)
const error = ref('')

async function refresh() {
  try {
    state.value = await getAppState()
    error.value = ''
  } catch (e: any) {
    error.value = e?.toString() || 'Failed to load state'
  }
}

onMounted(async () => {
  await refresh()
  loading.value = false
})

async function onSetupComplete() {
  loading.value = true
  await refresh()
  loading.value = false
}
</script>

<template>
  <div>
    <!-- Loading -->
    <div v-if="loading" class="flex items-center justify-center py-12">
      <div class="w-6 h-6 border-2 border-primary-500 border-r-transparent rounded-full animate-spin" />
    </div>

    <!-- Error -->
    <div v-else-if="error" class="text-center py-12">
      <p class="text-red-500 mb-4">{{ error }}</p>
      <BaseButton variant="outline" size="sm" @click="refresh">Retry</BaseButton>
    </div>

    <!-- Not configured: show wizard -->
    <template v-else-if="state && !state.is_configured">
      <SetupWizard @complete="onSetupComplete" />
    </template>

    <!-- Configured: show dashboard -->
    <template v-else-if="state && state.is_configured">
      <div class="flex items-center justify-between mb-6">
        <div>
          <h2 class="text-lg font-semibold text-gray-900 dark:text-gray-100">Dashboard</h2>
          <p class="text-sm text-gray-500 dark:text-gray-400 mt-0.5">Manage your local development services</p>
        </div>
        <BaseButton variant="ghost" size="sm" :icon="RefreshCw" @click="refresh">
          Refresh
        </BaseButton>
      </div>

      <div class="grid gap-4 grid-cols-1 lg:grid-cols-2">
        <ServiceCard
          v-for="service in state.services"
          :key="service.id"
          :service="service"
          @refresh="refresh"
        />
      </div>

      <div class="mt-6 flex items-center gap-2 text-sm text-gray-500 dark:text-gray-400">
        <span>Web Root:</span>
        <code class="text-xs bg-gray-100 dark:bg-gray-800 px-2 py-0.5 rounded font-mono">{{ state.www_path }}</code>
      </div>
    </template>
  </div>
</template>
