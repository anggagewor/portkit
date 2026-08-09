import { invoke } from '@tauri-apps/api/core'
import type { AppState, Settings, PhpInstance } from './types'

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

export async function initializeMariadb(password: string): Promise<string> {
  return invoke<string>('initialize_mariadb', { password })
}

export async function isMariadbInitialized(): Promise<boolean> {
  return invoke<boolean>('is_mariadb_initialized')
}

export async function getMariadbPassword(): Promise<string> {
  return invoke<string>('get_mariadb_password')
}
