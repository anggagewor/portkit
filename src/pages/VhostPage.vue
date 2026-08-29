<script setup lang="ts">
import { ref, onMounted, computed } from 'vue'
import { useRouter } from 'vue-router'
import {
  Globe, Plus, Trash2, ShieldCheck, ShieldOff, ExternalLink,
  ToggleLeft, ToggleRight, Lock, FolderOpen,
} from '@lucide/vue'
import { BaseCard, BaseButton, BaseInput, BaseSelect, BaseToggle, BaseBadge, BaseModal, BaseTable } from '@purdia/ui'
import type { SelectOption, TableColumn } from '@purdia/ui'
import { open } from '@tauri-apps/plugin-dialog'
import type { VhostEntry, PhpInstance } from '../types'
import PageHeader from '../components/PageHeader.vue'
import {
  listVhosts, createVhost, deleteVhost, toggleVhost,
  installCa, checkCaInstalled, getPhpInstances,
} from '../api'

const router = useRouter()

const vhosts = ref<VhostEntry[]>([])
const phpInstances = ref<PhpInstance[]>([])
const loading = ref(true)
const error = ref('')
const successMsg = ref('')

// CA state
const caInstalled = ref(false)
const caLoading = ref(false)

// Create modal
const showCreate = ref(false)
const createLoading = ref(false)
const createError = ref('')
const newDomain = ref('')
const newRoot = ref('')
const newPhpVersion = ref<string>('')
const newPhpPort = ref<number | null>(null)
const newSsl = ref(true)

// Delete confirm
const confirmDelete = ref<string | null>(null)

function openDetail(domain: string) {
  router.push({ name: 'vhost-detail', params: { domain } })
}

const columns: TableColumn[] = [
  { key: 'domain', label: 'Domain' },
  { key: 'root', label: 'Root' },
  { key: 'php', label: 'PHP', width: '10rem' },
  { key: 'status', label: 'Status', width: '7rem', align: 'center' },
  { key: 'actions', label: '', width: '8rem', align: 'right' },
]

const phpOptions = computed<SelectOption[]>(() => [
  { label: 'None (static files)', value: '' },
  ...phpInstances.value.map((p) => ({
    label: `${p.version}${p.running ? ` (:${p.port})` : ''}`,
    value: p.version,
  })),
])

async function refresh() {
  try {
    vhosts.value = await listVhosts()
    phpInstances.value = await getPhpInstances()
    caInstalled.value = await checkCaInstalled()
    error.value = ''
  } catch (e: any) {
    error.value = e?.toString() || 'Failed to load vhosts'
  } finally {
    loading.value = false
  }
}

async function handleInstallCa() {
  caLoading.value = true
  try {
    const msg = await installCa()
    successMsg.value = msg
    caInstalled.value = true
    setTimeout(() => (successMsg.value = ''), 5000)
  } catch (e: any) {
    error.value = e?.toString() || 'Failed to install CA'
  } finally {
    caLoading.value = false
  }
}

async function handleCreate() {
  createError.value = ''
  if (!newDomain.value.trim()) {
    createError.value = 'Domain is required'
    return
  }
  if (!newRoot.value.trim()) {
    createError.value = 'Document root is required'
    return
  }

  createLoading.value = true
  try {
    // Get port from running PHP instance if selected
    let port: number | null = null
    if (newPhpVersion.value) {
      const inst = phpInstances.value.find((p) => p.version === newPhpVersion.value)
      port = inst?.running ? inst.port : newPhpPort.value
    }

    await createVhost(
      newDomain.value.trim(),
      newRoot.value.trim(),
      newPhpVersion.value || null,
      port,
      newSsl.value,
    )
    showCreate.value = false
    resetForm()
    await refresh()
    successMsg.value = `Vhost ${newDomain.value} created`
    setTimeout(() => (successMsg.value = ''), 3000)
  } catch (e: any) {
    createError.value = e?.toString() || 'Failed to create vhost'
  } finally {
    createLoading.value = false
  }
}

async function handleDelete(domain: string) {
  if (confirmDelete.value !== domain) {
    confirmDelete.value = domain
    setTimeout(() => (confirmDelete.value = null), 5000)
    return
  }
  try {
    await deleteVhost(domain)
    confirmDelete.value = null
    await refresh()
    successMsg.value = `Vhost ${domain} deleted`
    setTimeout(() => (successMsg.value = ''), 3000)
  } catch (e: any) {
    error.value = e?.toString() || 'Failed to delete'
  }
}

async function handleToggle(domain: string, currentEnabled: boolean) {
  try {
    await toggleVhost(domain, !currentEnabled)
    await refresh()
  } catch (e: any) {
    error.value = e?.toString() || 'Failed to toggle vhost'
  }
}

async function browseRoot() {
  const dir = await open({ directory: true, multiple: false })
  if (dir) {
    newRoot.value = dir as string
  }
}

function resetForm() {
  newDomain.value = ''
  newRoot.value = ''
  newPhpVersion.value = ''
  newPhpPort.value = null
  newSsl.value = true
  createError.value = ''
}

function openInBrowser(domain: string, ssl: boolean) {
  const protocol = ssl ? 'https' : 'http'
  window.open(`${protocol}://${domain}`, '_blank')
}

// BaseTable's slots type rows as Record<string, unknown>; narrow back to VhostEntry.
function asVhost(row: Record<string, unknown>) {
  return row as unknown as VhostEntry
}

onMounted(refresh)
</script>

<template>
  <div>
    <PageHeader
      index="02 / Panel"
      title="Vhost Management"
      description="Local domains for your projects, with auto-generated SSL"
    >
      <template #actions>
        <BaseButton variant="primary" size="sm" :icon="Plus" @click="showCreate = true">
          Add Vhost
        </BaseButton>
      </template>
    </PageHeader>

    <!-- CA Status Banner -->
    <BaseCard variant="bordered" class="mb-4 status-rail" :class="caInstalled ? 'border-l-emerald-500' : 'border-l-amber-500'">
      <div class="flex items-center justify-between">
        <div class="flex items-center gap-3">
          <div
            class="w-8 h-8 flex items-center justify-center rounded-lg"
            :class="caInstalled
              ? 'bg-emerald-50 dark:bg-emerald-900/30'
              : 'bg-amber-50 dark:bg-amber-900/30'"
          >
            <ShieldCheck v-if="caInstalled" class="w-4 h-4 text-emerald-500" />
            <ShieldOff v-else class="w-4 h-4 text-amber-500" />
          </div>
          <div>
            <p class="text-sm font-medium text-gray-900 dark:text-gray-100">
              {{ caInstalled ? 'Local CA trusted' : 'Local CA not installed' }}
            </p>
            <p class="text-xs text-gray-500 dark:text-gray-400">
              {{ caInstalled
                ? 'HTTPS certificates are trusted by your browser'
                : 'Install the CA to enable trusted HTTPS for .test domains'
              }}
            </p>
          </div>
        </div>
        <BaseButton
          v-if="!caInstalled"
          variant="primary"
          size="sm"
          :icon="Lock"
          :loading="caLoading"
          @click="handleInstallCa"
        >
          Install CA
        </BaseButton>
        <BaseBadge v-else variant="success" size="sm" dot>Trusted</BaseBadge>
      </div>
    </BaseCard>

    <!-- Success message -->
    <div v-if="successMsg" class="mb-4 text-sm text-emerald-600 bg-emerald-50 border border-emerald-200 rounded-lg px-4 py-2.5 dark:bg-emerald-900/20 dark:border-emerald-800 dark:text-emerald-400">
      {{ successMsg }}
    </div>

    <!-- Error -->
    <div v-if="error" class="mb-4 text-sm text-red-600 bg-red-50 border border-red-200 rounded-lg px-4 py-2.5 dark:bg-red-900/20 dark:border-red-800 dark:text-red-400">
      {{ error }}
    </div>

    <!-- Loading -->
    <div v-if="loading" class="flex items-center justify-center py-12">
      <div class="w-6 h-6 border-2 border-primary-500 border-r-transparent rounded-full animate-spin" />
    </div>

    <!-- Empty state -->
    <div v-else-if="vhosts.length === 0" class="text-center py-16 border border-dashed border-gray-200 dark:border-gray-700 rounded-xl">
      <Globe class="w-9 h-9 mx-auto mb-3 text-gray-300 dark:text-gray-600" />
      <p class="text-sm text-gray-600 dark:text-gray-300 mb-1 font-medium">No virtual hosts yet</p>
      <p class="text-xs text-gray-400 dark:text-gray-500">Click "Add Vhost" to point a domain at a project folder</p>
    </div>

    <!-- Vhost table -->
    <BaseCard v-else variant="bordered" flush>
      <BaseTable
        :columns="columns"
        :data="vhosts as unknown as Record<string, unknown>[]"
        compact
        @row-click="(row: Record<string, unknown>) => openDetail(asVhost(row).domain)"
      >
        <template #cell-domain="{ row }">
          <div class="flex items-center gap-2 min-w-0">
            <span
              class="w-1.5 h-1.5 rounded-full shrink-0"
              :class="asVhost(row).enabled ? 'bg-emerald-500' : 'bg-gray-300 dark:bg-gray-600'"
            />
            <span class="font-display font-semibold text-[0.85rem] text-gray-900 dark:text-gray-100 truncate">
              {{ asVhost(row).domain }}
            </span>
            <Lock v-if="asVhost(row).ssl" class="w-3 h-3 text-primary-500 dark:text-primary-400 shrink-0" />
          </div>
        </template>

        <template #cell-root="{ row }">
          <span class="nameplate text-gray-400 dark:text-gray-500 truncate block max-w-xs">
            {{ asVhost(row).root }}
          </span>
        </template>

        <template #cell-php="{ row }">
          <span v-if="asVhost(row).php_version" class="nameplate text-primary-500 dark:text-primary-400">
            {{ asVhost(row).php_version }}
          </span>
          <span v-else class="text-xs text-gray-400 dark:text-gray-500">&mdash;</span>
        </template>

        <template #cell-status="{ row }">
          <BaseBadge :variant="asVhost(row).enabled ? 'success' : 'secondary'" size="sm">
            {{ asVhost(row).enabled ? 'Active' : 'Disabled' }}
          </BaseBadge>
        </template>

        <template #cell-actions="{ row }">
          <div class="flex items-center justify-end gap-1" @click.stop>
            <BaseButton
              variant="ghost"
              size="sm"
              :icon="ExternalLink"
              @click="openInBrowser(asVhost(row).domain, asVhost(row).ssl)"
              title="Open in browser"
            />
            <BaseButton
              variant="ghost"
              size="sm"
              :icon="asVhost(row).enabled ? ToggleRight : ToggleLeft"
              @click="handleToggle(asVhost(row).domain, asVhost(row).enabled)"
              :title="asVhost(row).enabled ? 'Disable' : 'Enable'"
            />
            <BaseButton
              variant="ghost"
              size="sm"
              :icon="Trash2"
              @click="handleDelete(asVhost(row).domain)"
              :title="confirmDelete === asVhost(row).domain ? 'Click again to confirm' : 'Delete'"
              :class="confirmDelete === asVhost(row).domain ? 'text-red-500' : ''"
            />
          </div>
        </template>
      </BaseTable>
    </BaseCard>

    <!-- Create Vhost Modal -->
    <BaseModal :model-value="showCreate" size="md" @update:model-value="showCreate = $event">
      <template #default>
        <div class="space-y-4">
          <div class="flex items-center gap-3 mb-2">
            <div class="w-10 h-10 flex items-center justify-center bg-primary-50 rounded-lg dark:bg-primary-900/30">
              <Globe class="w-5 h-5 text-primary-500" />
            </div>
            <div>
              <h3 class="font-display font-semibold text-lg text-gray-900 dark:text-gray-100">New virtual host</h3>
              <p class="text-sm text-gray-500 dark:text-gray-400">Create a local domain for your project</p>
            </div>
          </div>

          <div class="space-y-3">
            <BaseInput
              v-model="newDomain"
              label="Domain"
              placeholder="myapp.test"
              size="md"
            />

            <div>
              <label class="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">Document Root</label>
              <div class="flex gap-2">
                <BaseInput
                  v-model="newRoot"
                  placeholder="d:/servers/www/myapp/public"
                  size="md"
                  class="flex-1"
                />
                <BaseButton variant="outline" size="md" :icon="FolderOpen" @click="browseRoot" />
              </div>
            </div>

            <BaseSelect
              v-model="newPhpVersion"
              :options="phpOptions"
              label="PHP Version"
              placeholder="Select PHP version (optional)"
              size="sm"
              :searchable="false"
              :clearable="false"
            />

            <div class="flex items-center gap-3 pt-1">
              <BaseToggle v-model="newSsl" label="Enable HTTPS (auto-generate SSL certificate)" />
            </div>
          </div>

          <div v-if="createError" class="text-xs text-red-600 bg-red-50 border border-red-200 rounded-lg px-3 py-2 dark:bg-red-900/20 dark:border-red-800 dark:text-red-400">
            {{ createError }}
          </div>

          <div class="flex justify-end gap-2 pt-2">
            <BaseButton variant="ghost" size="sm" @click="showCreate = false; resetForm()">Cancel</BaseButton>
            <BaseButton variant="primary" size="sm" :loading="createLoading" @click="handleCreate">
              Create Vhost
            </BaseButton>
          </div>
        </div>
      </template>
    </BaseModal>
  </div>
</template>
