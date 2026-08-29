<script setup lang="ts">
import { ref } from 'vue'
import { Database } from '@lucide/vue'
import { BaseModal, BaseButton, BaseInput } from '@purdia/ui'
import { initializeMariadb } from '../api'

const props = defineProps<{
  visible: boolean
  version: string
}>()

const emit = defineEmits<{
  'update:visible': [value: boolean]
  complete: []
}>()

const password = ref('')
const confirmPassword = ref('')
const showPassword = ref(false)
const loading = ref(false)
const error = ref('')

async function handleSetup() {
  error.value = ''

  if (!password.value) {
    error.value = 'Password is required'
    return
  }

  if (password.value.length < 4) {
    error.value = 'Password must be at least 4 characters'
    return
  }

  if (password.value !== confirmPassword.value) {
    error.value = 'Passwords do not match'
    return
  }

  loading.value = true
  try {
    await initializeMariadb(props.version, password.value)
    emit('update:visible', false)
    emit('complete')
  } catch (e: any) {
    error.value = e?.toString() || 'Initialization failed'
  } finally {
    loading.value = false
  }
}

function close() {
  emit('update:visible', false)
}
</script>

<template>
  <BaseModal :model-value="visible" size="md" @update:model-value="emit('update:visible', $event)">
    <template #default>
      <div class="space-y-4">
        <div class="flex items-center gap-3 mb-2">
          <div class="w-10 h-10 flex items-center justify-center bg-primary-50 rounded-lg dark:bg-primary-900/30">
            <Database class="w-5 h-5 text-primary-500" />
          </div>
          <div>
            <h3 class="font-display font-semibold text-lg text-gray-900 dark:text-gray-100">Setup MariaDB</h3>
            <p class="nameplate text-gray-500 dark:text-gray-400">{{ version }}</p>
          </div>
        </div>

        <p class="text-sm text-gray-600 dark:text-gray-300">
          Set a root password for MariaDB. This will initialize the database and create the data directory.
          The password is stored encrypted in your local config.
        </p>

        <div class="space-y-3">
          <BaseInput
            v-model="password"
            :type="showPassword ? 'text' : 'password'"
            label="Root Password"
            placeholder="Enter root password"
            size="md"
          />

          <BaseInput
            v-model="confirmPassword"
            :type="showPassword ? 'text' : 'password'"
            label="Confirm Password"
            placeholder="Re-enter password"
            size="md"
          />

          <label class="flex items-center gap-2 text-sm text-gray-600 dark:text-gray-400 cursor-pointer">
            <input type="checkbox" v-model="showPassword" class="accent-primary-500" />
            Show password
          </label>
        </div>

        <div v-if="error" class="text-xs text-red-600 bg-red-50 border border-red-200 rounded-lg px-3 py-2 dark:bg-red-900/20 dark:border-red-800 dark:text-red-400">
          {{ error }}
        </div>

        <div class="flex justify-end gap-2 pt-2">
          <BaseButton variant="ghost" size="sm" @click="close">Cancel</BaseButton>
          <BaseButton variant="primary" size="sm" :loading="loading" @click="handleSetup">
            Initialize MariaDB
          </BaseButton>
        </div>
      </div>
    </template>
  </BaseModal>
</template>
