<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch, nextTick } from 'vue'
import { BaseCard, BaseButton, BaseSelect } from '@purdia/ui'
import { RefreshCw, Trash2, Play, Pause } from '@lucide/vue'
import type { SelectOption } from '@purdia/ui'
import type { AppState } from '../types'
import { getAppState, getLogFiles, readLog } from '../api'
import PageHeader from '../components/PageHeader.vue'

const services = ref<SelectOption[]>([])
const logFileOptions = ref<SelectOption[]>([])
const selectedService = ref<string | number>('')
const selectedLogFile = ref<string | number>('')
const logLines = ref<string[]>([])
const loading = ref(false)
const autoRefresh = ref(false)
const logContainer = ref<HTMLElement | null>(null)

let refreshInterval: ReturnType<typeof setInterval> | null = null

onMounted(async () => {
  try {
    const state: AppState = await getAppState()
    services.value = state.services.map((s) => ({
      label: s.name,
      value: s.id,
    }))
  } catch (e: any) {
    console.error('Failed to load services:', e)
  }
})

onUnmounted(() => {
  stopAutoRefresh()
})

watch(selectedService, async (serviceId) => {
  if (!serviceId) {
    logFileOptions.value = []
    selectedLogFile.value = ''
    logLines.value = []
    return
  }
  try {
    const files = await getLogFiles(serviceId as string)
    logFileOptions.value = files.map((f) => ({
      label: f.name,
      value: f.path,
    }))
    selectedLogFile.value = files.length > 0 ? files[0].path : ''
  } catch (e: any) {
    logFileOptions.value = []
    selectedLogFile.value = ''
  }
})

watch(selectedLogFile, async (filePath) => {
  if (!filePath) {
    logLines.value = []
    return
  }
  await fetchLog()
})

async function fetchLog() {
  if (!selectedLogFile.value) return
  loading.value = true
  try {
    logLines.value = await readLog(selectedLogFile.value as string, 200)
    await nextTick()
    scrollToBottom()
  } catch (e: any) {
    logLines.value = [`Error reading log: ${e}`]
  } finally {
    loading.value = false
  }
}

function scrollToBottom() {
  if (logContainer.value) {
    logContainer.value.scrollTop = logContainer.value.scrollHeight
  }
}

function clearLog() {
  logLines.value = []
}

function toggleAutoRefresh() {
  autoRefresh.value = !autoRefresh.value
  if (autoRefresh.value) {
    startAutoRefresh()
  } else {
    stopAutoRefresh()
  }
}

function startAutoRefresh() {
  stopAutoRefresh()
  refreshInterval = setInterval(fetchLog, 2000)
}

function stopAutoRefresh() {
  if (refreshInterval) {
    clearInterval(refreshInterval)
    refreshInterval = null
  }
}

const hasLogContent = computed(() => logLines.value.length > 0)
</script>

<template>
  <div class="flex flex-col h-full">
    <PageHeader index="03 / Panel" title="Logs" description="Tail service log files in real time" />

    <!-- Controls -->
    <BaseCard variant="bordered" class="mb-4">
      <div class="flex flex-wrap items-end gap-4">
        <div class="w-48">
          <BaseSelect
            v-model="selectedService"
            :options="services"
            label="Service"
            placeholder="Select service..."
            :searchable="false"
          />
        </div>
        <div class="w-56">
          <BaseSelect
            v-model="selectedLogFile"
            :options="logFileOptions"
            label="Log File"
            placeholder="Select log file..."
            :searchable="false"
            :disabled="logFileOptions.length === 0"
          />
        </div>
        <div class="flex items-center gap-2 ml-auto">
          <BaseButton
            variant="outline"
            size="sm"
            :icon="autoRefresh ? Pause : Play"
            :disabled="!selectedLogFile"
            @click="toggleAutoRefresh"
          >
            {{ autoRefresh ? 'Stop' : 'Auto' }}
          </BaseButton>
          <BaseButton
            variant="outline"
            size="sm"
            :icon="RefreshCw"
            :loading="loading"
            :disabled="!selectedLogFile"
            @click="fetchLog"
          >
            Refresh
          </BaseButton>
          <BaseButton
            variant="outline"
            size="sm"
            :icon="Trash2"
            :disabled="!hasLogContent"
            @click="clearLog"
          >
            Clear
          </BaseButton>
        </div>
      </div>
    </BaseCard>

    <!-- Log Output -->
    <BaseCard variant="bordered" flush class="flex-1 min-h-0 overflow-hidden">
      <div class="flex items-center justify-between px-4 py-2.5 border-b border-gray-100 dark:border-gray-700 bg-gray-50 dark:bg-gray-800/60">
        <div class="flex items-center gap-2">
          <span class="w-2 h-2 rounded-full shrink-0" :class="autoRefresh ? 'bg-emerald-500 animate-pulse' : 'bg-gray-300 dark:bg-gray-600'" />
          <span class="nameplate text-gray-500 dark:text-gray-400">
            {{ selectedLogFile ? String(selectedLogFile).split(/[/\\]/).pop() : 'no file selected' }}
          </span>
        </div>
        <span class="text-[0.65rem] text-gray-400 dark:text-gray-500">{{ logLines.length }} lines</span>
      </div>
      <div
        ref="logContainer"
        class="h-[calc(100vh-370px)] overflow-y-auto font-mono text-xs leading-5 bg-gray-950 text-gray-200 p-4"
      >
        <div v-if="!selectedLogFile" class="text-gray-500 italic">
          Select a service and log file to view logs
        </div>
        <div v-else-if="loading && logLines.length === 0" class="text-gray-500 italic">
          Loading...
        </div>
        <div v-else-if="logLines.length === 0" class="text-gray-500 italic">
          Log file is empty
        </div>
        <template v-else>
          <div v-for="(line, i) in logLines" :key="i" class="whitespace-pre-wrap break-all hover:bg-gray-800/50">
            {{ line }}
          </div>
        </template>
      </div>
    </BaseCard>
  </div>
</template>
