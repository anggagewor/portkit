import { ref, onMounted, onUnmounted } from 'vue'
import type { AppState } from '../types'
import { getAppState } from '../api'

const POLL_INTERVAL = 5000 // 5 seconds

/**
 * Composable that polls for app state changes on a regular interval.
 * Detects when services crash or change state outside of the app.
 */
export function useServicePolling() {
  const state = ref<AppState | null>(null)
  const error = ref('')
  const loading = ref(true)
  let timer: ReturnType<typeof setInterval> | null = null

  async function refresh() {
    try {
      state.value = await getAppState()
      error.value = ''
    } catch (e: any) {
      error.value = e?.toString() || 'Failed to load state'
    }
  }

  function startPolling() {
    stopPolling()
    timer = setInterval(refresh, POLL_INTERVAL)
  }

  function stopPolling() {
    if (timer) {
      clearInterval(timer)
      timer = null
    }
  }

  onMounted(async () => {
    await refresh()
    loading.value = false
    startPolling()
  })

  onUnmounted(() => {
    stopPolling()
  })

  return {
    state,
    error,
    loading,
    refresh,
    startPolling,
    stopPolling,
  }
}
