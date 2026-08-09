export interface DownloadEntry {
  version: string
  url: string
  label: string
}

export interface PhpInstance {
  version: string
  port: number
  running: boolean
}

export interface ServiceStatus {
  id: string
  name: string
  active_version: string
  running: boolean
  port: number | null
  available_versions: string[]
  download_options: DownloadEntry[]
}

export interface Settings {
  start_minimized: boolean
  start_with_windows: boolean
  auto_start_services: boolean
  php_port_min: number
  php_port_max: number
}

export interface AppState {
  is_configured: boolean
  base_path: string
  services: ServiceStatus[]
  www_path: string
  settings: Settings
}

export interface VhostEntry {
  domain: string
  root: string
  php_version: string | null
  php_port: number | null
  ssl: boolean
  enabled: boolean
}

export interface QueryResult {
  columns: string[]
  rows: string[][]
  affected_rows: string | null
  error: string | null
}
