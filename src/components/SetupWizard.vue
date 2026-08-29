<script setup lang="ts">
import { ref } from 'vue'
import { FolderOpen, Rocket } from '@lucide/vue'
import { BaseCard, BaseButton, BaseInput } from '@purdia/ui'
import { open } from '@tauri-apps/plugin-dialog'
import { setupWorkspace } from '../api'

const emit = defineEmits<{
  complete: []
}>()

const basePath = ref('')
const loading = ref(false)
const error = ref('')

async function pickFolder() {
  try {
    const selected = await open({ directory: true })
    if (selected) {
      basePath.value = selected as string
    }
  } catch (e: any) {
    error.value = e?.toString() || 'Failed to open folder picker'
  }
}

async function handleSetup() {
  if (!basePath.value) {
    error.value = 'Please select a folder first'
    return
  }

  loading.value = true
  error.value = ''
  try {
    await setupWorkspace(basePath.value)
    emit('complete')
  } catch (e: any) {
    error.value = e?.toString() || 'Setup failed'
  } finally {
    loading.value = false
  }
}
</script>

<template>
  <div class="flex items-center justify-center min-h-[60vh]">
    <BaseCard variant="bordered" class="w-full max-w-lg">
      <template #header>
        <div class="flex items-center gap-3">
          <div class="w-10 h-10 flex items-center justify-center bg-primary-50 rounded-lg dark:bg-primary-900/30">
            <Rocket class="w-5 h-5 text-primary-500" />
          </div>
          <div>
            <p class="nameplate text-primary-500 dark:text-primary-400">00 / First run</p>
            <h2 class="font-display font-semibold text-lg text-gray-900 dark:text-gray-100">Welcome to Portkit</h2>
          </div>
        </div>
      </template>

      <div class="space-y-4">
        <div>
          <p class="text-sm text-gray-600 dark:text-gray-300 mb-4">
            Choose a folder where Portkit will store all your server binaries, configurations, and projects.
            The following structure will be created:
          </p>
          <div class="bg-gray-50 dark:bg-gray-800/50 rounded-lg p-3 font-mono text-xs text-gray-600 dark:text-gray-400 space-y-0.5">
            <div>your-folder/</div>
            <div class="pl-4">bin/ <span class="text-gray-400 dark:text-gray-500">&larr; active version symlinks</span></div>
            <div class="pl-4">config/ <span class="text-gray-400 dark:text-gray-500">&larr; service configs</span></div>
            <div class="pl-4">php/ <span class="text-gray-400 dark:text-gray-500">&larr; PHP versions</span></div>
            <div class="pl-4">nginx/ <span class="text-gray-400 dark:text-gray-500">&larr; Nginx versions</span></div>
            <div class="pl-4">mariadb/ <span class="text-gray-400 dark:text-gray-500">&larr; MariaDB versions</span></div>
            <div class="pl-4">nodejs/ <span class="text-gray-400 dark:text-gray-500">&larr; Node.js versions</span></div>
            <div class="pl-4">www/ <span class="text-gray-400 dark:text-gray-500">&larr; web projects</span></div>
            <div class="pl-4">data/ <span class="text-gray-400 dark:text-gray-500">&larr; database data</span></div>
          </div>
        </div>

        <div>
          <label class="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1.5">
            Workspace Folder
          </label>
          <div class="flex gap-2">
            <BaseInput
              :model-value="basePath"
              placeholder="C:\portkit or D:\servers"
              size="md"
              readonly
              @update:model-value="basePath = String($event)"
            />
            <BaseButton variant="outline" size="md" :icon="FolderOpen" @click="pickFolder">
              Browse
            </BaseButton>
          </div>
        </div>

        <div v-if="error" class="text-xs text-red-600 bg-red-50 border border-red-200 rounded-lg px-3 py-2 dark:bg-red-900/20 dark:border-red-800 dark:text-red-400">
          {{ error }}
        </div>
      </div>

      <template #footer>
        <div class="flex justify-end">
          <BaseButton
            variant="primary"
            :icon="Rocket"
            :loading="loading"
            :disabled="!basePath || loading"
            @click="handleSetup"
          >
            Setup Workspace
          </BaseButton>
        </div>
      </template>
    </BaseCard>
  </div>
</template>
