import { invoke } from '@tauri-apps/api/core'
import type { AppState, Settings, PhpInstance, QueryResult } from './types'

export async function getAppState(): Promise<AppState> {
  return invoke<AppState>('get_app_state')
}

export async function setupWorkspace(basePath: string): Promise<string> {
  return invoke<string>('setup_workspace', { basePath })
}

export async function resetConfig(): Promise<string> {
  return invoke<string>('reset_config')
}

export async function switchServiceVersion(serviceId: string, newVersion: string): Promise<string> {
  return invoke<string>('switch_service_version', { serviceId, newVersion })
}

export async function startService(serviceId: string): Promise<string> {
  return invoke<string>('start_service', { serviceId })
}

export async function stopService(serviceId: string): Promise<string> {
  return invoke<string>('stop_service', { serviceId })
}

export async function getServiceStatus(serviceId: string): Promise<boolean> {
  return invoke<boolean>('get_service_status', { serviceId })
}

export async function updateSettings(settings: Settings): Promise<void> {
  return invoke('update_settings', { settings })
}

export async function downloadBinary(serviceId: string, version: string, url: string): Promise<string> {
  return invoke<string>('download_binary', { serviceId, version, url })
}

export async function importBinary(serviceId: string, zipPath: string, versionName: string): Promise<string> {
  return invoke<string>('import_binary', { serviceId, zipPath, versionName })
}

export async function startPhpFpm(version: string): Promise<PhpInstance> {
  return invoke<PhpInstance>('start_php_fpm', { version })
}

export async function stopPhpFpm(version: string): Promise<string> {
  return invoke<string>('stop_php_fpm', { version })
}

export async function getPhpInstances(): Promise<PhpInstance[]> {
  return invoke<PhpInstance[]>('get_php_instances')
}

export async function initializeMariadb(version: string, password: string): Promise<string> {
  return invoke<string>('initialize_mariadb', { version, password })
}

export async function isMariadbInitialized(version: string): Promise<boolean> {
  return invoke<boolean>('is_mariadb_initialized', { version })
}

export async function getMariadbPassword(version: string): Promise<string> {
  return invoke<string>('get_mariadb_password', { version })
}

// ─── Database Manager ─────────────────────────────────────────────

export async function dbListDatabases(): Promise<string[]> {
  return invoke<string[]>('db_list_databases')
}

export async function dbListTables(database: string): Promise<string[]> {
  return invoke<string[]>('db_list_tables', { database })
}

export async function dbDescribeTable(database: string, table: string): Promise<QueryResult> {
  return invoke<QueryResult>('db_describe_table', { database, table })
}

export async function dbRunQuery(sql: string, database?: string): Promise<QueryResult> {
  return invoke<QueryResult>('db_run_query', { sql, database: database || null })
}

// ─── Vhost Management ─────────────────────────────────────────────

import type { VhostEntry } from './types'

export async function listVhosts(): Promise<VhostEntry[]> {
  return invoke<VhostEntry[]>('list_vhosts')
}

export async function createVhost(
  domain: string,
  root: string,
  phpVersion: string | null,
  phpPort: number | null,
  ssl: boolean,
): Promise<string> {
  return invoke<string>('create_vhost', {
    domain,
    root,
    phpVersion,
    phpPort,
    ssl,
  })
}

export async function deleteVhost(domain: string): Promise<string> {
  return invoke<string>('delete_vhost', { domain })
}

export async function toggleVhost(domain: string, enabled: boolean): Promise<string> {
  return invoke<string>('toggle_vhost', { domain, enabled })
}

// ─── SSL / CA ─────────────────────────────────────────────────────

export async function generateCa(): Promise<string> {
  return invoke<string>('generate_ca')
}

export async function installCa(): Promise<string> {
  return invoke<string>('install_ca')
}

export async function checkCaInstalled(): Promise<boolean> {
  return invoke<boolean>('check_ca_installed')
}

// ─── Log Viewer ───────────────────────────────────────────────────

export async function getLogFiles(serviceId: string): Promise<{ name: string; path: string }[]> {
  return invoke<{ name: string; path: string }[]>('get_log_files', { serviceId })
}

export async function readLog(filePath: string, lines?: number): Promise<string[]> {
  return invoke<string[]>('read_log', { filePath, lines: lines || null })
}

// ─── PHP Extensions ───────────────────────────────────────────────

export interface PhpExtension {
  name: string
  enabled: boolean
}

export async function listPhpExtensions(version: string): Promise<PhpExtension[]> {
  return invoke<PhpExtension[]>('list_php_extensions', { version })
}

export async function togglePhpExtension(version: string, extName: string, enabled: boolean): Promise<string> {
  return invoke<string>('toggle_php_extension', { version, extName, enabled })
}

// ─── Database Import/Export ───────────────────────────────────────

export async function dbExport(database: string, outputPath: string): Promise<string> {
  return invoke<string>('db_export', { database, outputPath })
}

export async function dbImport(database: string, sqlPath: string): Promise<string> {
  return invoke<string>('db_import', { database, sqlPath })
}

// ─── Update Checker ───────────────────────────────────────────────

export interface UpdateInfo {
  service_id: string
  service_name: string
  available: string[]
}

export async function checkUpdates(): Promise<UpdateInfo[]> {
  return invoke<UpdateInfo[]>('check_updates')
}

// ─── Backup/Restore Config ────────────────────────────────────────

export async function backupConfig(outputPath: string): Promise<string> {
  return invoke<string>('backup_config', { outputPath })
}

export async function restoreConfig(zipPath: string): Promise<string> {
  return invoke<string>('restore_config', { zipPath })
}

// ─── Custom Download URLs ─────────────────────────────────────────

export async function addDownloadEntry(serviceId: string, version: string, url: string, label: string): Promise<string> {
  return invoke<string>('add_download_entry', { serviceId, version, url, label })
}

export async function removeDownloadEntry(serviceId: string, version: string): Promise<string> {
  return invoke<string>('remove_download_entry', { serviceId, version })
}
