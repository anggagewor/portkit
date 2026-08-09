<script setup lang="ts">
import { BaseEmptyState } from '@purdia/ui'
import { Globe } from '@lucide/vue'
</script>

<template>
  <div>
    <div class="mb-6">
      <h2 class="text-lg font-semibold text-gray-900 dark:text-gray-100">Vhost Management</h2>
      <p class="text-sm text-gray-500 dark:text-gray-400 mt-0.5">Configure virtual hosts for your projects</p>
    </div>

    <BaseEmptyState
      title="Coming Soon"
      description="Create domains, manage SSL, route to projects in www/"
      :icon="Globe"
      size="lg"
    />
  </div>
</template>
