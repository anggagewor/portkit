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
}

export interface AppState {
  is_configured: boolean
  base_path: string
  services: ServiceStatus[]
  www_path: string
  settings: Settings
}

export interface QueryResult {
  columns: string[]
  rows: string[][]
  affected_rows: string | null
  error: string | null
}
