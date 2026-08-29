<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { Play, Square, Download, Upload } from '@lucide/vue'
import { BaseCard, BaseButton, BaseBadge, BaseSelect, BaseProgress } from '@purdia/ui'
import type { SelectOption } from '@purdia/ui'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import type { ServiceStatus } from '../types'
import { startService, stopService, switchServiceVersion, downloadBinary, importBinary } from '../api'
import PhpFpmList from './PhpFpmList.vue'
import MariadbSetupModal from './MariadbSetupModal.vue'

interface DownloadProgress {
  service_id: string
  version: string
  downloaded: number
  total: number
  percent: number
  stage: string
  message: string
}

const props = defineProps<{
  service: ServiceStatus
}>()

const emit = defineEmits<{
  refresh: []
}>()

const loading = ref(false)
const downloading = ref(false)
const error = ref('')
const successMsg = ref('')
const showMariadbSetup = ref(false)

// Progress state
const progress = ref<DownloadProgress | null>(null)
let unlisten: UnlistenFn | null = null

onMounted(async () => {
  unlisten = await listen<DownloadProgress>('download-progress', (event) => {
    if (event.payload.service_id === props.service.id) {
      progress.value = event.payload
      if (event.payload.stage === 'done') {
        setTimeout(() => {
          progress.value = null
          downloading.value = false
          emit('refresh')
        }, 1000)
      } else if (event.payload.stage === 'error') {
        error.value = event.payload.message
        progress.value = null
        downloading.value = false
      }
    }
  })
})

onUnmounted(() => {
  if (unlisten) unlisten()
})

// Service type helpers
const isRunnable = computed(() => !['node', 'php'].includes(props.service.id))
const isPhp = computed(() => props.service.id === 'php')
const isMariadb = computed(() => props.service.id === 'mariadb')

const hasVersions = computed(() => props.service.available_versions.length > 0)

const versionOptions = computed<SelectOption[]>(() =>
  props.service.available_versions.map((v) => ({ label: v, value: v }))
)

const downloadOptions = computed<SelectOption[]>(() =>
  props.service.download_options
    .filter((d) => !props.service.available_versions.includes(d.version))
    .map((d) => ({ label: d.label, value: d.version }))
)

const selectedDownload = ref<string>('')

async function handleToggle() {
  loading.value = true
  error.value = ''
  try {
    if (props.service.running) {
      await stopService(props.service.id)
    } else {
      await startService(props.service.id)
    }
    emit('refresh')
  } catch (e: any) {
    const msg = e?.toString() || 'Unknown error'
    // Parse structured error from backend
    let errorCode = ''
    try {
      const parsed = JSON.parse(msg)
      errorCode = parsed.code || ''
    } catch {
      // Legacy string error fallback
      errorCode = msg.includes('MARIADB_NOT_INITIALIZED') ? 'MARIADB_NOT_INITIALIZED' : ''
    }
    if (errorCode === 'MARIADB_NOT_INITIALIZED') {
      showMariadbSetup.value = true
    } else {
      error.value = errorCode ? (JSON.parse(msg).message || msg) : msg
    }
  } finally {
    loading.value = false
  }
}

function onMariadbSetupComplete() {
  showMariadbSetup.value = false
  // Auto-start after initialization
  handleToggle()
}

async function handleVersionChange(value: string | number | (string | number)[]) {
  const newVersion = value as string
  if (newVersion === props.service.active_version || !newVersion) return

  loading.value = true
  error.value = ''
  try {
    await switchServiceVersion(props.service.id, newVersion)
    emit('refresh')
  } catch (e: any) {
    error.value = e?.toString() || 'Unknown error'
  } finally {
    loading.value = false
  }
}

async function handleDownload() {
  if (!selectedDownload.value) return

  const entry = props.service.download_options.find((d) => d.version === selectedDownload.value)
  if (!entry) return

  downloading.value = true
  error.value = ''
  successMsg.value = ''
  try {
    await downloadBinary(props.service.id, entry.version, entry.url)
    successMsg.value = `Downloaded ${entry.label}`
    selectedDownload.value = ''
    setTimeout(() => (successMsg.value = ''), 3000)
  } catch (e: any) {
    error.value = e?.toString() || 'Download failed'
    downloading.value = false
  }
}

async function handleImport() {
  error.value = ''
  try {
    const file = await open({
      filters: [{ name: 'Zip Archive', extensions: ['zip'] }],
      multiple: false,
    })
    if (!file) return

    const filePath = file as string
    const fileName = filePath.split(/[/\\]/).pop() || ''
    const versionName = fileName.replace(/\.zip$/i, '')

    if (!versionName) {
      error.value = 'Could not determine version name from file'
      return
    }

    downloading.value = true
    await importBinary(props.service.id, filePath, versionName)
    successMsg.value = `Imported ${versionName}`
    setTimeout(() => (successMsg.value = ''), 3000)
    emit('refresh')
  } catch (e: any) {
    error.value = e?.toString() || 'Import failed'
  } finally {
    downloading.value = false
  }
}
</script>

<template>
  <BaseCard
    variant="bordered"
    class="status-rail"
    :class="service.running ? 'border-l-emerald-500' : 'border-l-gray-200 dark:border-l-gray-700'"
  >
    <div class="flex items-center justify-between">
      <div class="flex items-center gap-3 min-w-0">
        <div>
          <div class="flex items-center gap-2">
            <h3 class="font-display font-semibold text-[0.95rem] text-gray-900 dark:text-gray-100">
              {{ service.name }}
            </h3>
            <span
              v-if="isRunnable"
              class="inline-flex items-center gap-1.5 text-[0.7rem] font-medium"
              :class="service.running ? 'text-emerald-600 dark:text-emerald-400' : 'text-gray-400 dark:text-gray-500'"
            >
              <span
                class="w-1.5 h-1.5 rounded-full"
                :class="service.running ? 'bg-emerald-500 animate-pulse' : 'bg-gray-300 dark:bg-gray-600'"
              />
              {{ service.running ? 'Running' : 'Stopped' }}
            </span>
            <BaseBadge v-if="!isRunnable" variant="secondary" size="sm">
              {{ isPhp ? 'Multi-FPM' : 'Runtime' }}
            </BaseBadge>
          </div>
          <p v-if="service.port && isRunnable" class="nameplate text-gray-400 dark:text-gray-500 mt-1">
            :{{ service.port }}
          </p>
        </div>
      </div>

      <!-- Start/Stop only for runnable services (nginx, mariadb) -->
      <BaseButton
        v-if="isRunnable && hasVersions"
        :variant="service.running ? 'danger' : 'success'"
        size="sm"
        :loading="loading"
        :icon="service.running ? Square : Play"
        @click="handleToggle"
      >
        {{ service.running ? 'Stop' : 'Start' }}
      </BaseButton>
    </div>

    <!-- Version selector (CLI version for node/php, active for nginx/mariadb) -->
    <div v-if="hasVersions" class="mt-4">
      <BaseSelect
        :model-value="service.active_version"
        :options="versionOptions"
        :disabled="service.running || loading"
        :searchable="false"
        :clearable="false"
        :label="isRunnable ? 'Active Version' : 'CLI Version'"
        size="sm"
        placeholder="Select version"
        @update:model-value="handleVersionChange"
      />
    </div>

    <!-- No versions installed -->
    <div v-else class="mt-4 text-center py-3 bg-gray-50 dark:bg-gray-800/50 rounded-lg border border-dashed border-gray-200 dark:border-gray-700">
      <p class="text-sm text-gray-500 dark:text-gray-400">No versions installed</p>
    </div>

    <!-- PHP FPM instances list -->
    <PhpFpmList v-if="isPhp && hasVersions" />

    <!-- Download progress bar -->
    <div v-if="progress" class="mt-4">
      <div class="flex items-center justify-between mb-1.5">
        <span class="text-xs font-medium text-gray-600 dark:text-gray-300">
          {{ progress.stage === 'downloading' ? 'Downloading' : progress.stage === 'extracting' ? 'Extracting' : 'Done' }}
        </span>
        <span class="text-xs text-gray-500 dark:text-gray-400">{{ progress.message }}</span>
      </div>
      <BaseProgress
        :value="progress.percent"
        :variant="progress.stage === 'done' ? 'success' : 'primary'"
        size="sm"
      />
    </div>

    <!-- Download / Import section -->
    <div v-if="!progress" class="mt-4 pt-3 border-t border-gray-100 dark:border-gray-700">
      <div class="flex items-end gap-2">
        <div class="flex-1">
          <BaseSelect
            v-if="downloadOptions.length > 0"
            v-model="selectedDownload"
            :options="downloadOptions"
            :disabled="downloading"
            :searchable="false"
            :clearable="false"
            label="Download New Version"
            size="sm"
            placeholder="Select version to download..."
          />
          <p v-else class="text-xs text-gray-400 dark:text-gray-500">All available versions are installed</p>
        </div>
        <BaseButton
          v-if="downloadOptions.length > 0"
          variant="primary"
          size="sm"
          :icon="Download"
          :loading="downloading && !progress"
          :disabled="!selectedDownload || downloading"
          @click="handleDownload"
        >
          Download
        </BaseButton>
      </div>

      <div class="mt-2">
        <BaseButton
          variant="ghost"
          size="sm"
          :icon="Upload"
          :disabled="downloading"
          @click="handleImport"
        >
          Import from zip file
        </BaseButton>
      </div>
    </div>

    <!-- Error -->
    <div v-if="error" class="mt-3">
      <div class="text-xs text-red-600 bg-red-50 border border-red-200 rounded-lg px-3 py-2 dark:bg-red-900/20 dark:border-red-800 dark:text-red-400">
        {{ error }}
      </div>
    </div>

    <!-- Success -->
    <div v-if="successMsg" class="mt-3">
      <div class="text-xs text-emerald-600 bg-emerald-50 border border-emerald-200 rounded-lg px-3 py-2 dark:bg-emerald-900/20 dark:border-emerald-800 dark:text-emerald-400">
        {{ successMsg }}
      </div>
    </div>

    <!-- MariaDB Setup Modal -->
    <MariadbSetupModal
      v-if="isMariadb"
      v-model:visible="showMariadbSetup"
      :version="service.active_version"
      @complete="onMariadbSetupComplete"
    />
  </BaseCard>
</template>
