<script setup lang="ts">
/**
 * Recurring page header: a numbered eyebrow (this app's rooms are a fixed,
 * ordered panel — Dashboard / Vhost / Logs / Settings — so the index carries
 * real wayfinding information), a display-face title, and a description.
 * An optional action slot sits on the right (e.g. Refresh button).
 */
defineProps<{
  index: string
  title: string
  description: string
}>()
</script>

<template>
  <div class="flex items-start justify-between mb-6">
    <div>
      <p class="nameplate text-primary-500 dark:text-primary-400 mb-1">{{ index }}</p>
      <h2 class="font-display font-semibold text-xl text-gray-900 dark:text-gray-100 tracking-tight">
        {{ title }}
      </h2>
      <p class="text-sm text-gray-500 dark:text-gray-400 mt-0.5">{{ description }}</p>
    </div>
    <div v-if="$slots.actions" class="shrink-0 pt-1">
      <slot name="actions" />
    </div>
  </div>
</template>
