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

export interface DependencyEntry {
  name: string
  version: string
}

export interface EnvVar {
  key: string
  value: string
}

export interface GitInfo {
  branch: string | null
  has_remote: boolean
}

export interface ComposerInfo {
  name: string | null
  description: string | null
  project_type: string | null
  license: string | null
  php_constraint: string | null
  framework: string | null
  require: DependencyEntry[]
  require_total: number
  require_dev_total: number
  scripts: string[]
}

export interface NodeInfo {
  name: string | null
  version: string | null
  description: string | null
  license: string | null
  node_engine: string | null
  package_manager: string | null
  module_type: string | null
  framework: string | null
  dependencies: DependencyEntry[]
  dependencies_total: number
  dev_dependencies_total: number
  scripts: string[]
}

export interface ProjectInfo {
  root_exists: boolean
  composer: ComposerInfo | null
  node: NodeInfo | null
  has_env_file: boolean
  env_vars: EnvVar[]
  has_git: boolean
  git: GitInfo | null
  manifest_root: string | null
}

export interface VhostDetail {
  entry: VhostEntry
  nginx_conf_path: string
  nginx_conf_exists: boolean
  hosts_entry_present: boolean
  ssl_cert_exists: boolean
  project: ProjectInfo
}
