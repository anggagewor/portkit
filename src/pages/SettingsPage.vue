<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { BaseCard, BaseToggle, BaseButton } from '@purdia/ui'
import { Save, RotateCcw } from '@lucide/vue'
import type { AppState, Settings } from '../types'
import { getAppState, updateSettings, resetConfig } from '../api'
import PageHeader from '../components/PageHeader.vue'

const emit = defineEmits<{
  configReset: []
}>()

const settings = ref<Settings>({
  start_minimized: false,
  start_with_windows: false,
  php_port_min: 9000,
  php_port_max: 9099,
})
const basePath = ref('')
const loading = ref(true)
const saving = ref(false)
const resetting = ref(false)
const message = ref('')
const confirmReset = ref(false)

onMounted(async () => {
  try {
    const state: AppState = await getAppState()
    settings.value = { ...state.settings }
    basePath.value = state.base_path
  } catch (e: any) {
    message.value = 'Failed to load settings'
  } finally {
    loading.value = false
  }
})

async function save() {
  saving.value = true
  message.value = ''
  try {
    await updateSettings(settings.value)
    message.value = 'Settings saved'
    setTimeout(() => (message.value = ''), 2000)
  } catch (e: any) {
    message.value = e?.toString() || 'Failed to save'
  } finally {
    saving.value = false
  }
}

async function handleReset() {
  if (!confirmReset.value) {
    confirmReset.value = true
    setTimeout(() => (confirmReset.value = false), 5000)
    return
  }

  resetting.value = true
  try {
    await resetConfig()
    // Reload the page to trigger wizard
    window.location.reload()
  } catch (e: any) {
    message.value = e?.toString() || 'Failed to reset'
  } finally {
    resetting.value = false
    confirmReset.value = false
  }
}
</script>

<template>
  <div>
    <PageHeader index="04 / Panel" title="Settings" description="Configure how Portkit behaves" />

    <div v-if="loading" class="flex items-center justify-center py-24">
      <div class="w-6 h-6 border-2 border-primary-500 border-r-transparent rounded-full animate-spin" />
    </div>

    <div v-else class="space-y-6 max-w-lg">
      <!-- General settings -->
      <BaseCard variant="bordered">
        <template #header>
          <h3 class="text-[0.7rem] font-semibold tracking-[0.1em] uppercase text-gray-500 dark:text-gray-400">General</h3>
        </template>

        <div class="flex flex-col gap-4">
          <div class="block"><BaseToggle v-model="settings.start_minimized" label="Start minimized to tray" /></div>
          <div class="block"><BaseToggle v-model="settings.start_with_windows" label="Start with Windows" /></div>
        </div>

        <template #footer>
          <div class="flex items-center gap-3">
            <BaseButton variant="primary" size="sm" :loading="saving" :icon="Save" @click="save">
              Save Settings
            </BaseButton>
            <span v-if="message" class="text-xs text-emerald-600 dark:text-emerald-400">{{ message }}</span>
          </div>
        </template>
      </BaseCard>

      <!-- PHP Port Range -->
      <BaseCard variant="bordered">
        <template #header>
          <h3 class="text-[0.7rem] font-semibold tracking-[0.1em] uppercase text-gray-500 dark:text-gray-400">PHP-CGI Ports</h3>
        </template>

        <div class="flex items-center gap-4">
          <div class="flex-1">
            <label class="block text-xs font-medium text-gray-600 dark:text-gray-400 mb-1">Min Port</label>
            <input
              v-model.number="settings.php_port_min"
              type="number"
              min="1024"
              max="65535"
              class="w-full px-3 py-1.5 text-sm border border-gray-200 dark:border-gray-700 rounded-lg bg-white dark:bg-gray-800 text-gray-900 dark:text-gray-100 focus:ring-2 focus:ring-primary-500 focus:border-transparent"
            />
          </div>
          <div class="flex-1">
            <label class="block text-xs font-medium text-gray-600 dark:text-gray-400 mb-1">Max Port</label>
            <input
              v-model.number="settings.php_port_max"
              type="number"
              min="1024"
              max="65535"
              class="w-full px-3 py-1.5 text-sm border border-gray-200 dark:border-gray-700 rounded-lg bg-white dark:bg-gray-800 text-gray-900 dark:text-gray-100 focus:ring-2 focus:ring-primary-500 focus:border-transparent"
            />
          </div>
        </div>
        <p class="text-xs text-gray-400 dark:text-gray-500 mt-2">
          Port range used when starting PHP-CGI instances (default: 9000–9099)
        </p>
      </BaseCard>

      <!-- Workspace info -->
      <BaseCard variant="bordered">
        <template #header>
          <h3 class="text-[0.7rem] font-semibold tracking-[0.1em] uppercase text-gray-500 dark:text-gray-400">Workspace</h3>
        </template>

        <div class="space-y-3">
          <div class="flex items-center gap-2 text-sm">
            <span class="text-gray-500 dark:text-gray-400">Base path</span>
            <span class="nameplate text-gray-700 dark:text-gray-300">
              {{ basePath || 'Not configured' }}
            </span>
          </div>
        </div>
      </BaseCard>

      <!-- Danger zone -->
      <BaseCard variant="bordered" class="status-rail border-l-red-400 dark:border-l-red-600">
        <template #header>
          <h3 class="text-[0.7rem] font-semibold tracking-[0.1em] uppercase text-red-600 dark:text-red-400">Danger Zone</h3>
        </template>

        <div>
          <p class="text-sm text-gray-600 dark:text-gray-400 mb-3">
            Reset config to default. Your current config will be backed up. This will not delete any downloaded binaries or data.
          </p>
          <BaseButton
            variant="danger"
            size="sm"
            :icon="RotateCcw"
            :loading="resetting"
            @click="handleReset"
          >
            {{ confirmReset ? 'Click again to confirm' : 'Reset Config' }}
          </BaseButton>
        </div>
      </BaseCard>
    </div>
  </div>
</template>
