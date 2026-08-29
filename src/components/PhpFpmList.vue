<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { Play, Square } from '@lucide/vue'
import { BaseButton } from '@purdia/ui'
import type { PhpInstance } from '../types'
import { getPhpInstances, startPhpFpm, stopPhpFpm } from '../api'

const instances = ref<PhpInstance[]>([])
const loading = ref<Record<string, boolean>>({})
const error = ref('')

async function refresh() {
  try {
    instances.value = await getPhpInstances()
    error.value = ''
  } catch (e: any) {
    error.value = e?.toString() || 'Failed to load PHP instances'
  }
}

async function toggleFpm(instance: PhpInstance) {
  loading.value[instance.version] = true
  error.value = ''
  try {
    if (instance.running) {
      await stopPhpFpm(instance.version)
    } else {
      await startPhpFpm(instance.version)
    }
    await refresh()
  } catch (e: any) {
    error.value = e?.toString() || 'Failed'
  } finally {
    loading.value[instance.version] = false
  }
}

onMounted(refresh)

defineExpose({ refresh })
</script>

<template>
  <div class="mt-4 pt-3 border-t border-gray-100 dark:border-gray-700">
    <p class="text-[0.65rem] font-semibold tracking-[0.1em] uppercase text-gray-400 dark:text-gray-500 mb-2">
      PHP-CGI Instances
    </p>

    <div v-if="instances.length === 0" class="text-xs text-gray-400 dark:text-gray-500 py-2">
      No PHP versions installed yet
    </div>

    <div v-else class="space-y-1.5">
      <div
        v-for="inst in instances"
        :key="inst.version"
        class="flex items-center justify-between py-1.5 pl-2.5 pr-2 rounded-md bg-gray-50 dark:bg-gray-800/50 status-rail"
        :class="inst.running ? 'border-l-emerald-500' : 'border-l-gray-200 dark:border-l-gray-700'"
      >
        <div class="flex items-center gap-2 min-w-0">
          <span class="text-xs font-medium text-gray-700 dark:text-gray-300 truncate">
            {{ inst.version }}
          </span>
          <span v-if="inst.running" class="nameplate text-primary-500 dark:text-primary-400">
            :{{ inst.port }}
          </span>
        </div>

        <BaseButton
          :variant="inst.running ? 'danger' : 'success'"
          size="sm"
          :loading="loading[inst.version]"
          :icon="inst.running ? Square : Play"
          @click="toggleFpm(inst)"
        >
          {{ inst.running ? 'Stop' : 'Run' }}
        </BaseButton>
      </div>
    </div>

    <div v-if="error" class="mt-2 text-xs text-red-600 dark:text-red-400">
      {{ error }}
    </div>
  </div>
</template>
