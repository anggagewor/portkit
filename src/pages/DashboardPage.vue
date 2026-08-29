<script setup lang="ts">
import { computed } from 'vue'
import { BaseButton } from '@purdia/ui'
import { RefreshCw, FolderTree } from '@lucide/vue'
import ServiceCard from '../components/ServiceCard.vue'
import SetupWizard from '../components/SetupWizard.vue'
import PageHeader from '../components/PageHeader.vue'
import { useServicePolling } from '../composables/useServicePolling'

const { state, error, loading, refresh } = useServicePolling()

const runningCount = computed(
  () => state.value?.services.filter((s) => s.running).length ?? 0
)

async function onSetupComplete() {
  await refresh()
}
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
      <BaseButton variant="outline" size="sm" @click="refresh">Retry</BaseButton>
    </div>

    <!-- Not configured: show wizard -->
    <template v-else-if="state && !state.is_configured">
      <SetupWizard @complete="onSetupComplete" />
    </template>

    <!-- Configured: show dashboard -->
    <template v-else-if="state && state.is_configured">
      <PageHeader
        index="01 / Panel"
        title="Dashboard"
        :description="`${runningCount} of ${state.services.length} services running`"
      >
        <template #actions>
          <BaseButton variant="ghost" size="sm" :icon="RefreshCw" @click="refresh">
            Refresh
          </BaseButton>
        </template>
      </PageHeader>

      <div class="grid gap-4 grid-cols-1 lg:grid-cols-2">
        <ServiceCard
          v-for="service in state.services"
          :key="service.id"
          :service="service"
          @refresh="refresh"
        />
      </div>

      <div class="mt-6 flex items-center gap-2 text-sm text-gray-500 dark:text-gray-400">
        <FolderTree class="w-4 h-4 text-gray-400 dark:text-gray-500" />
        <span>Web root</span>
        <span class="nameplate text-gray-600 dark:text-gray-300">{{ state.www_path }}</span>
      </div>
    </template>
  </div>
</template>
