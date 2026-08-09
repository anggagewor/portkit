<script setup lang="ts">
import { ref, computed, watch } from 'vue'
import { Database, Table, Play, RefreshCw } from '@lucide/vue'
import { BaseButton, BaseCard, BaseTextarea, BaseTable, BasePagination } from '@purdia/ui'
import type { TableColumn } from '@purdia/ui'
import type { QueryResult } from '../types'
import { dbListDatabases, dbListTables, dbRunQuery } from '../api'

/** Escape backticks in SQL identifiers to prevent injection */
function escapeIdentifier(name: string): string {
  return name.replace(/`/g, '``')
}

const databases = ref<string[]>([])
const tables = ref<string[]>([])
const selectedDb = ref('')
const selectedTable = ref('')
const loading = ref(false)
const dbError = ref('')

// Query editor
const sql = ref('')
const queryResult = ref<QueryResult | null>(null)
const queryLoading = ref(false)

// Pagination (server-side via LIMIT/OFFSET)
const currentPage = ref(1)
const perPage = 10
const totalRows = ref(0)
const totalPages = computed(() => Math.max(1, Math.ceil(totalRows.value / perPage)))

// Computed table columns/data for BaseTable
const tableColumns = computed<TableColumn[]>(() => {
  if (!queryResult.value || queryResult.value.columns.length === 0) return []
  return queryResult.value.columns.map((col) => ({
    key: col,
    label: col,
    sortable: true,
  }))
})

const tableData = computed<Record<string, unknown>[]>(() => {
  if (!queryResult.value || queryResult.value.rows.length === 0) return []
  return queryResult.value.rows.map((row) => {
    const obj: Record<string, unknown> = {}
    queryResult.value!.columns.forEach((col, idx) => {
      obj[col] = row[idx] ?? ''
    })
    return obj
  })
})

// Load databases
async function loadDatabases() {
  loading.value = true
  dbError.value = ''
  try {
    databases.value = await dbListDatabases()
  } catch (e: any) {
    dbError.value = e?.toString() || 'Failed to connect. Is MariaDB running?'
  } finally {
    loading.value = false
  }
}

// Load tables when database is selected
async function selectDatabase(db: string) {
  selectedDb.value = db
  selectedTable.value = ''
  queryResult.value = null
  totalRows.value = 0
  try {
    tables.value = await dbListTables(db)
  } catch (e: any) {
    dbError.value = e?.toString() || 'Failed to list tables'
    tables.value = []
  }
}

// Select table — load data with pagination
async function selectTable(table: string) {
  selectedTable.value = table
  currentPage.value = 1
  await loadTableData()
}

// Load table data with LIMIT/OFFSET
async function loadTableData() {
  if (!selectedTable.value || !selectedDb.value) return

  queryLoading.value = true
  const offset = (currentPage.value - 1) * perPage
  const safeTable = escapeIdentifier(selectedTable.value)
  sql.value = `SELECT * FROM \`${safeTable}\` LIMIT ${perPage} OFFSET ${offset}`

  try {
    // Get total count first
    const countResult = await dbRunQuery(
      `SELECT COUNT(*) as cnt FROM \`${safeTable}\``,
      selectedDb.value
    )
    if (countResult.rows.length > 0 && countResult.rows[0].length > 0) {
      totalRows.value = parseInt(countResult.rows[0][0], 10) || 0
    }

    // Get actual data
    queryResult.value = await dbRunQuery(sql.value, selectedDb.value)
  } catch (e: any) {
    queryResult.value = { columns: [], rows: [], affected_rows: null, error: e?.toString() || 'Failed' }
  } finally {
    queryLoading.value = false
  }
}

// Page change — reload from DB
function onPageChange(page: number) {
  currentPage.value = page
  if (selectedTable.value) {
    loadTableData()
  }
}

// Run custom query (no pagination — raw)
async function runQuery() {
  if (!sql.value.trim()) return
  queryLoading.value = true
  currentPage.value = 1
  totalRows.value = 0
  try {
    queryResult.value = await dbRunQuery(sql.value, selectedDb.value || undefined)
    // For custom queries, total = rows returned
    if (queryResult.value && !queryResult.value.error) {
      totalRows.value = queryResult.value.rows.length
    }
  } catch (e: any) {
    queryResult.value = { columns: [], rows: [], affected_rows: null, error: e?.toString() || 'Query failed' }
  } finally {
    queryLoading.value = false
  }
}

// Quick select
function quickSelect() {
  if (selectedTable.value) {
    currentPage.value = 1
    loadTableData()
  }
}

// Init
loadDatabases()
</script>

<template>
  <div class="flex h-full gap-4">
    <!-- Sidebar: databases + tables tree -->
    <div class="w-56 shrink-0 flex flex-col">
      <div class="flex items-center justify-between mb-3">
        <h2 class="text-sm font-semibold text-gray-900 dark:text-gray-100">Databases</h2>
        <BaseButton variant="ghost" size="sm" :icon="RefreshCw" @click="loadDatabases" />
      </div>

      <div v-if="loading" class="flex items-center justify-center py-8">
        <div class="w-4 h-4 border-2 border-primary-500 border-r-transparent rounded-full animate-spin" />
      </div>

      <div v-else-if="dbError" class="text-xs text-red-500 py-4">
        {{ dbError }}
      </div>

      <div v-else class="flex-1 overflow-y-auto space-y-0.5">
        <div v-for="db in databases" :key="db">
          <button
            class="w-full flex items-center gap-1.5 px-2 py-1.5 text-xs rounded-md transition-colors cursor-pointer text-left"
            :class="selectedDb === db
              ? 'bg-primary-50 text-primary-700 dark:bg-primary-900/30 dark:text-primary-300'
              : 'text-gray-600 hover:bg-gray-100 dark:text-gray-400 dark:hover:bg-gray-800'"
            @click="selectDatabase(db)"
          >
            <Database class="w-3.5 h-3.5 shrink-0" />
            <span class="truncate">{{ db }}</span>
          </button>

          <!-- Tables under selected db -->
          <div v-if="selectedDb === db && tables.length > 0" class="ml-4 mt-0.5 space-y-0.5">
            <button
              v-for="table in tables"
              :key="table"
              class="w-full flex items-center gap-1.5 px-2 py-1 text-xs rounded-md transition-colors cursor-pointer text-left"
              :class="selectedTable === table
                ? 'bg-gray-200 text-gray-900 dark:bg-gray-700 dark:text-gray-100'
                : 'text-gray-500 hover:bg-gray-100 dark:text-gray-500 dark:hover:bg-gray-800'"
              @click="selectTable(table)"
            >
              <Table class="w-3 h-3 shrink-0" />
              <span class="truncate">{{ table }}</span>
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Main area: query + results -->
    <div class="flex-1 flex flex-col min-w-0">
      <!-- Query editor -->
      <BaseCard variant="bordered" class="mb-4 shrink-0">
        <div class="space-y-3">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2">
              <span class="text-xs font-medium text-gray-500 dark:text-gray-400">Query</span>
              <span v-if="selectedDb" class="text-xs text-primary-500 font-mono">{{ selectedDb }}</span>
            </div>
            <div class="flex items-center gap-2">
              <BaseButton
                v-if="selectedTable"
                variant="ghost"
                size="sm"
                @click="quickSelect"
              >
                SELECT * FROM {{ selectedTable }}
              </BaseButton>
              <BaseButton
                variant="primary"
                size="sm"
                :icon="Play"
                :loading="queryLoading"
                :disabled="!sql.trim()"
                @click="runQuery"
              >
                Run
              </BaseButton>
            </div>
          </div>
          <BaseTextarea
            v-model="sql"
            placeholder="SELECT * FROM users LIMIT 10;"
            :rows="3"
            size="sm"
            @keydown.ctrl.enter="runQuery"
          />
        </div>
      </BaseCard>

      <!-- Results -->
      <div class="flex-1 flex flex-col min-h-0">
        <div v-if="queryLoading" class="flex-1 flex items-center justify-center">
          <div class="w-5 h-5 border-2 border-primary-500 border-r-transparent rounded-full animate-spin" />
        </div>

        <div v-else-if="queryResult?.error" class="bg-red-50 dark:bg-red-900/20 border border-red-200 dark:border-red-800 rounded-lg p-4">
          <p class="text-sm text-red-600 dark:text-red-400 font-mono whitespace-pre-wrap">{{ queryResult.error }}</p>
        </div>

        <div v-else-if="queryResult && queryResult.columns.length > 0" class="flex-1 overflow-auto border border-gray-200 dark:border-gray-700 rounded-t-lg bg-white dark:bg-gray-800">
          <BaseTable
            :columns="tableColumns"
            :data="tableData"
            variant="striped"
            :compact="true"
            :sticky-header="true"
          />
        </div>

        <div v-else-if="queryResult && queryResult.columns.length === 0 && !queryResult.error" class="text-center py-8">
          <p class="text-sm text-gray-500 dark:text-gray-400">Query executed successfully</p>
          <p v-if="queryResult.affected_rows" class="text-xs text-gray-400 mt-1">{{ queryResult.affected_rows }} rows affected</p>
        </div>

        <div v-else class="text-center py-12 text-gray-400 dark:text-gray-500">
          <Database class="w-8 h-8 mx-auto mb-2 opacity-50" />
          <p class="text-sm">Select a database or run a query</p>
          <p class="text-xs mt-1">Ctrl+Enter to execute</p>
        </div>

        <!-- Pagination (always visible when there's data) -->
        <div
          v-if="totalRows > 0"
          class="shrink-0 px-4 py-3 border border-t-0 border-gray-200 dark:border-gray-700 rounded-b-lg bg-white dark:bg-gray-800"
        >
          <BasePagination
            :current-page="currentPage"
            :total-pages="totalPages"
            :total-items="totalRows"
            :per-page="perPage"
            size="sm"
            @update:current-page="onPageChange"
          />
        </div>
      </div>
    </div>
  </div>
</template>
