<script setup lang="ts">
import { BaseEmptyState } from '@purdia/ui'
import { Database } from '@lucide/vue'
</script>

<template>
  <div>
    <div class="mb-6">
      <h2 class="text-lg font-semibold text-gray-900 dark:text-gray-100">Database Manager</h2>
      <p class="text-sm text-gray-500 dark:text-gray-400 mt-0.5">Browse and manage your MariaDB databases</p>
    </div>

    <BaseEmptyState
      title="Coming Soon"
      description="Browse tables, run queries, import and export data"
      :icon="Database"
      size="lg"
    />
  </div>
</template>
