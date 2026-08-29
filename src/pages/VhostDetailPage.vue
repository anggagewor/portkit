<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import {
  ArrowLeft, Code2, SquareTerminal, FolderSearch, ExternalLink,
  CheckCircle2, XCircle, Lock, GitBranch, FileCode, Boxes,
  Layers, Server, Package, Cpu, ShieldCheck, ShieldOff, Eye, EyeOff, CornerLeftUp,
} from '@lucide/vue'
import { BaseCard, BaseButton, BaseBadge } from '@purdia/ui'
import type { VhostDetail } from '../types'
import {
  getVhostDetail, openVhostInVscode, openVhostInTerminal,
} from '../api'

const route = useRoute()
const router = useRouter()

const domain = computed(() => route.params.domain as string)

const detail = ref<VhostDetail | null>(null)
const loading = ref(true)
const error = ref('')
const actionMsg = ref('')
const actionError = ref('')
const showEnvValues = ref(false)

async function load() {
  loading.value = true
  error.value = ''
  try {
    detail.value = await getVhostDetail(domain.value)
  } catch (e: any) {
    error.value = e?.toString() || 'Failed to load vhost'
  } finally {
    loading.value = false
  }
}

async function runAction(fn: () => Promise<string>) {
  actionError.value = ''
  try {
    actionMsg.value = await fn()
    setTimeout(() => (actionMsg.value = ''), 3000)
  } catch (e: any) {
    actionError.value = e?.toString() || 'Action failed'
    setTimeout(() => (actionError.value = ''), 4000)
  }
}

function openVsCode() {
  runAction(() => openVhostInVscode(domain.value))
}

function openTerminal() {
  runAction(() => openVhostInTerminal(domain.value))
}

function openExplorer() {
  if (!detail.value) return
  runAction(async () => {
    await revealItemInDir(detail.value!.entry.root)
    return 'Opened in File Explorer'
  })
}

function openInBrowser() {
  if (!detail.value) return
  const protocol = detail.value.entry.ssl ? 'https' : 'http'
  window.open(`${protocol}://${detail.value.entry.domain}`, '_blank')
}

const language = computed(() => {
  if (detail.value?.project.node) return 'TypeScript/JavaScript'
  if (detail.value?.project.composer) return 'PHP'
  return 'Static'
})

const frameworkLabel = computed(
  () => detail.value?.project.node?.framework || detail.value?.project.composer?.framework || null,
)

const versionLabel = computed(() => detail.value?.project.node?.version || null)

const dependencyCount = computed(() => {
  const p = detail.value?.project
  if (!p) return 0
  return (p.node?.dependencies_total || 0) + (p.composer?.require_total || 0)
})

const allScripts = computed(() => {
  const p = detail.value?.project
  if (!p) return []
  const fromNode = p.node?.scripts ?? []
  const fromComposer = p.composer?.scripts ?? []
  return [...fromNode, ...fromComposer]
})

onMounted(load)
</script>

<template>
  <div>
    <!-- Loading -->
    <div v-if="loading" class="flex items-center justify-center py-24">
      <div class="w-6 h-6 border-2 border-primary-500 border-r-transparent rounded-full animate-spin" />
    </div>

    <!-- Error -->
    <div v-else-if="error" class="text-center py-24">
      <p class="text-red-500 mb-4">{{ error }}</p>
      <BaseButton variant="outline" size="sm" @click="router.push({ name: 'vhost' })">Back to Vhost Management</BaseButton>
    </div>

    <template v-else-if="detail">
      <!-- Header -->
      <div class="flex items-start justify-between mb-6 gap-4">
        <div class="flex items-start gap-3 min-w-0">
          <button
            class="w-8 h-8 mt-0.5 flex items-center justify-center rounded-md text-gray-400 hover:bg-gray-100 hover:text-gray-700 dark:hover:bg-gray-800 dark:hover:text-gray-200 transition-colors cursor-pointer shrink-0"
            aria-label="Back to Vhost Management"
            @click="router.push({ name: 'vhost' })"
          >
            <ArrowLeft class="w-4 h-4" />
          </button>
          <div class="min-w-0">
            <div class="flex items-center gap-2 flex-wrap">
              <h2 class="font-display font-semibold text-xl text-gray-900 dark:text-gray-100 tracking-tight truncate">
                {{ detail.entry.domain }}
              </h2>
              <BaseBadge v-if="frameworkLabel" variant="info" size="sm">{{ frameworkLabel }}</BaseBadge>
              <BaseBadge v-if="detail.entry.ssl" variant="primary" size="sm"><Lock class="w-3 h-3 mr-0.5 inline" />SSL</BaseBadge>
              <BaseBadge :variant="detail.entry.enabled ? 'success' : 'secondary'" size="sm" dot>
                {{ detail.entry.enabled ? 'Active' : 'Disabled' }}
              </BaseBadge>
              <span v-if="versionLabel" class="nameplate text-gray-400 dark:text-gray-500">{{ versionLabel }}</span>
            </div>
            <div class="flex items-center gap-2 mt-1 text-xs text-gray-400 dark:text-gray-500 min-w-0">
              <span class="nameplate truncate">{{ detail.entry.root }}</span>
              <template v-if="detail.project.git?.branch">
                <span class="text-gray-300 dark:text-gray-600">&middot;</span>
                <span class="flex items-center gap-1 shrink-0"><GitBranch class="w-3 h-3" />{{ detail.project.git.branch }}</span>
              </template>
              <template v-if="detail.entry.php_version">
                <span class="text-gray-300 dark:text-gray-600">&middot;</span>
                <span class="shrink-0">{{ detail.entry.php_version }}</span>
              </template>
            </div>
          </div>
        </div>

        <!-- Actions -->
        <div class="flex items-center gap-2 shrink-0">
          <BaseButton variant="outline" size="sm" :icon="Code2" @click="openVsCode">VS Code</BaseButton>
          <BaseButton variant="outline" size="sm" :icon="SquareTerminal" @click="openTerminal">Terminal</BaseButton>
          <BaseButton variant="outline" size="sm" :icon="FolderSearch" @click="openExplorer">Explorer</BaseButton>
          <BaseButton variant="primary" size="sm" :icon="ExternalLink" @click="openInBrowser">Visit</BaseButton>
        </div>
      </div>

      <!-- Action feedback -->
      <div v-if="actionMsg" class="mb-4 text-sm text-emerald-600 bg-emerald-50 border border-emerald-200 rounded-lg px-4 py-2.5 dark:bg-emerald-900/20 dark:border-emerald-800 dark:text-emerald-400">
        {{ actionMsg }}
      </div>
      <div v-if="actionError" class="mb-4 text-sm text-red-600 bg-red-50 border border-red-200 rounded-lg px-4 py-2.5 dark:bg-red-900/20 dark:border-red-800 dark:text-red-400">
        {{ actionError }}
      </div>

      <!-- Summary tiles -->
      <div class="grid grid-cols-1 sm:grid-cols-3 gap-3 mb-5">
        <BaseCard variant="bordered">
          <div class="flex items-center gap-3">
            <div class="w-9 h-9 flex items-center justify-center rounded-lg bg-primary-50 dark:bg-primary-900/30 shrink-0">
              <Layers class="w-4 h-4 text-primary-500 dark:text-primary-400" />
            </div>
            <div class="min-w-0">
              <p class="text-[0.65rem] font-semibold tracking-[0.1em] uppercase text-gray-400 dark:text-gray-500">Framework</p>
              <p class="text-sm font-medium text-gray-900 dark:text-gray-100 truncate">{{ frameworkLabel || 'Not detected' }}</p>
            </div>
          </div>
        </BaseCard>
        <BaseCard variant="bordered">
          <div class="flex items-center gap-3">
            <div class="w-9 h-9 flex items-center justify-center rounded-lg bg-primary-50 dark:bg-primary-900/30 shrink-0">
              <Cpu class="w-4 h-4 text-primary-500 dark:text-primary-400" />
            </div>
            <div class="min-w-0">
              <p class="text-[0.65rem] font-semibold tracking-[0.1em] uppercase text-gray-400 dark:text-gray-500">Language</p>
              <p class="text-sm font-medium text-gray-900 dark:text-gray-100 truncate">{{ language }}</p>
            </div>
          </div>
        </BaseCard>
        <BaseCard variant="bordered">
          <div class="flex items-center gap-3">
            <div class="w-9 h-9 flex items-center justify-center rounded-lg bg-primary-50 dark:bg-primary-900/30 shrink-0">
              <Package class="w-4 h-4 text-primary-500 dark:text-primary-400" />
            </div>
            <div class="min-w-0">
              <p class="text-[0.65rem] font-semibold tracking-[0.1em] uppercase text-gray-400 dark:text-gray-500">Dependencies</p>
              <p class="text-sm font-medium text-gray-900 dark:text-gray-100 truncate">
                {{ dependencyCount > 0 ? `${dependencyCount} packages` : 'None found' }}
              </p>
            </div>
          </div>
        </BaseCard>
      </div>

      <!-- Manifest resolved from a parent directory (docroot is public/dist/etc.) -->
      <div
        v-if="detail.project.manifest_root"
        class="flex items-center gap-2 mb-5 text-xs text-gray-500 dark:text-gray-400 bg-gray-50 dark:bg-gray-800/50 rounded-lg px-3 py-2"
      >
        <CornerLeftUp class="w-3.5 h-3.5 text-gray-400 dark:text-gray-500 shrink-0" />
        <span>
          Document root has no manifest — showing project info from
          <span class="nameplate text-gray-600 dark:text-gray-300">{{ detail.project.manifest_root }}</span>
        </span>
      </div>

      <div class="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <!-- Scripts -->
        <BaseCard variant="bordered" flush>
          <div class="px-4 py-3 border-b border-gray-100 dark:border-gray-700 flex items-center justify-between">
            <p class="text-[0.7rem] font-semibold tracking-[0.1em] uppercase text-gray-500 dark:text-gray-400">Scripts</p>
          </div>
          <div v-if="allScripts.length === 0" class="px-4 py-6 text-sm text-gray-400 dark:text-gray-500 text-center">
            No scripts declared in composer.json or package.json
          </div>
          <div v-else class="divide-y divide-gray-100 dark:divide-gray-700">
            <div
              v-for="s in allScripts"
              :key="s"
              class="flex items-center justify-between px-4 py-2.5 hover:bg-gray-50 dark:hover:bg-gray-800/50"
            >
              <span class="nameplate text-primary-500 dark:text-primary-400">{{ s }}</span>
            </div>
          </div>
        </BaseCard>

        <!-- Vhost configuration status -->
        <BaseCard variant="bordered" flush>
          <div class="px-4 py-3 border-b border-gray-100 dark:border-gray-700">
            <p class="text-[0.7rem] font-semibold tracking-[0.1em] uppercase text-gray-500 dark:text-gray-400">Vhost configuration</p>
          </div>
          <ul class="divide-y divide-gray-100 dark:divide-gray-700">
            <li class="flex items-center gap-2.5 px-4 py-2.5">
              <Server class="w-3.5 h-3.5 text-gray-400 dark:text-gray-500 shrink-0" />
              <span class="text-sm text-gray-600 dark:text-gray-300 flex-1">Nginx server block</span>
              <CheckCircle2 v-if="detail.nginx_conf_exists" class="w-4 h-4 text-emerald-500 shrink-0" />
              <XCircle v-else class="w-4 h-4 text-gray-300 dark:text-gray-600 shrink-0" />
            </li>
            <li class="flex items-center gap-2.5 px-4 py-2.5">
              <FileCode class="w-3.5 h-3.5 text-gray-400 dark:text-gray-500 shrink-0" />
              <span class="text-sm text-gray-600 dark:text-gray-300 flex-1">Registered in hosts file</span>
              <CheckCircle2 v-if="detail.hosts_entry_present" class="w-4 h-4 text-emerald-500 shrink-0" />
              <XCircle v-else class="w-4 h-4 text-amber-500 shrink-0" />
            </li>
            <li class="flex items-center gap-2.5 px-4 py-2.5">
              <ShieldCheck v-if="detail.ssl_cert_exists" class="w-3.5 h-3.5 text-gray-400 dark:text-gray-500 shrink-0" />
              <ShieldOff v-else class="w-3.5 h-3.5 text-gray-400 dark:text-gray-500 shrink-0" />
              <span class="text-sm text-gray-600 dark:text-gray-300 flex-1">SSL certificate issued</span>
              <CheckCircle2 v-if="detail.ssl_cert_exists" class="w-4 h-4 text-emerald-500 shrink-0" />
              <XCircle v-else class="w-4 h-4 text-gray-300 dark:text-gray-600 shrink-0" />
            </li>
            <li class="flex items-center gap-2.5 px-4 py-2.5">
              <Boxes class="w-3.5 h-3.5 text-gray-400 dark:text-gray-500 shrink-0" />
              <span class="text-sm text-gray-600 dark:text-gray-300 flex-1">Document root exists</span>
              <CheckCircle2 v-if="detail.project.root_exists" class="w-4 h-4 text-emerald-500 shrink-0" />
              <XCircle v-else class="w-4 h-4 text-amber-500 shrink-0" />
            </li>
          </ul>
        </BaseCard>

        <!-- Composer.json summary -->
        <BaseCard v-if="detail.project.composer" variant="bordered">
          <div class="flex items-center gap-2 mb-2">
            <Package class="w-4 h-4 text-primary-500 dark:text-primary-400 shrink-0" />
            <span class="text-sm font-semibold text-gray-900 dark:text-gray-100">
              {{ detail.project.composer.name || 'composer.json' }}
            </span>
          </div>
          <p v-if="detail.project.composer.description" class="text-xs text-gray-500 dark:text-gray-400 mb-2">
            {{ detail.project.composer.description }}
          </p>
          <div class="flex flex-wrap items-center gap-3 text-xs text-gray-400 dark:text-gray-500 mb-3">
            <span v-if="detail.project.composer.php_constraint" class="nameplate text-gray-500 dark:text-gray-400">
              php {{ detail.project.composer.php_constraint }}
            </span>
            <span v-if="detail.project.composer.license">{{ detail.project.composer.license }}</span>
            <span>{{ detail.project.composer.require_total }} require &middot; {{ detail.project.composer.require_dev_total }} dev</span>
          </div>
          <div v-if="detail.project.composer.require.length" class="flex flex-wrap gap-1.5">
            <span
              v-for="dep in detail.project.composer.require"
              :key="dep.name"
              class="nameplate text-gray-500 dark:text-gray-400 bg-gray-50 dark:bg-gray-800/60 rounded px-1.5 py-0.5"
            >
              {{ dep.name }}
            </span>
          </div>
        </BaseCard>

        <!-- package.json summary -->
        <BaseCard v-if="detail.project.node" variant="bordered">
          <div class="flex items-center gap-2 mb-2">
            <Package class="w-4 h-4 text-primary-500 dark:text-primary-400 shrink-0" />
            <span class="text-sm font-semibold text-gray-900 dark:text-gray-100">
              {{ detail.project.node.name || 'package.json' }}
            </span>
            <span v-if="detail.project.node.version" class="nameplate text-gray-400 dark:text-gray-500">
              {{ detail.project.node.version }}
            </span>
          </div>
          <p v-if="detail.project.node.description" class="text-xs text-gray-500 dark:text-gray-400 mb-2">
            {{ detail.project.node.description }}
          </p>
          <div class="flex flex-wrap items-center gap-3 text-xs text-gray-400 dark:text-gray-500 mb-3">
            <span v-if="detail.project.node.package_manager" class="nameplate text-gray-500 dark:text-gray-400">
              {{ detail.project.node.package_manager }}
            </span>
            <span v-if="detail.project.node.node_engine" class="nameplate text-gray-500 dark:text-gray-400">
              node {{ detail.project.node.node_engine }}
            </span>
            <span v-if="detail.project.node.license">{{ detail.project.node.license }}</span>
            <span>{{ detail.project.node.dependencies_total }} deps &middot; {{ detail.project.node.dev_dependencies_total }} dev</span>
          </div>
          <div v-if="detail.project.node.dependencies.length" class="flex flex-wrap gap-1.5">
            <span
              v-for="dep in detail.project.node.dependencies"
              :key="dep.name"
              class="nameplate text-gray-500 dark:text-gray-400 bg-gray-50 dark:bg-gray-800/60 rounded px-1.5 py-0.5"
            >
              {{ dep.name }}
            </span>
          </div>
        </BaseCard>

        <!-- No manifest found -->
        <BaseCard
          v-if="!detail.project.composer && !detail.project.node"
          variant="bordered"
          class="lg:col-span-2 text-center py-6"
        >
          <p class="text-sm text-gray-400 dark:text-gray-500">
            {{ detail.project.root_exists
              ? 'No composer.json or package.json found at the document root'
              : 'Document root does not exist on disk yet' }}
          </p>
        </BaseCard>

        <!-- Env variables -->
        <BaseCard v-if="detail.project.has_env_file" variant="bordered" flush class="lg:col-span-2">
          <div class="px-4 py-3 border-b border-gray-100 dark:border-gray-700 flex items-center justify-between">
            <p class="text-[0.7rem] font-semibold tracking-[0.1em] uppercase text-gray-500 dark:text-gray-400">
              Environment &middot; .env
            </p>
            <button
              class="flex items-center gap-1.5 text-xs text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 cursor-pointer"
              @click="showEnvValues = !showEnvValues"
            >
              <Eye v-if="!showEnvValues" class="w-3.5 h-3.5" />
              <EyeOff v-else class="w-3.5 h-3.5" />
              {{ showEnvValues ? 'Hide values' : 'Show values' }}
            </button>
          </div>
          <div v-if="detail.project.env_vars.length === 0" class="px-4 py-4 text-sm text-gray-400 dark:text-gray-500">
            .env file is empty
          </div>
          <div v-else class="divide-y divide-gray-100 dark:divide-gray-700 max-h-72 overflow-y-auto">
            <div
              v-for="env in detail.project.env_vars"
              :key="env.key"
              class="flex items-center justify-between px-4 py-2 text-sm"
            >
              <span class="nameplate text-amber-600 dark:text-amber-400">{{ env.key }}</span>
              <span class="nameplate text-gray-500 dark:text-gray-400 truncate max-w-xs" :class="{ 'blur-sm select-none': !showEnvValues }">
                {{ env.value || '(empty)' }}
              </span>
            </div>
          </div>
        </BaseCard>
      </div>
    </template>
  </div>
</template>
