# Portkit

<p align="center">
  <img src="src-tauri/icons/icon.svg" width="128" height="128" alt="Portkit">
</p>

<p align="center">
  Local development server manager for Windows. Built with Vue 3 + Tauri.
</p>

![Portkit Screenshot](assets/ss0.png)

Manage multiple versions of PHP, Nginx, MariaDB, and Node.js from a single dashboard. Switch versions instantly, start/stop services, download new binaries, and manage virtual hosts with auto-SSL — all without touching the command line.

## Features

### Service Management
- **Multi-version management** — Install and switch between multiple versions of PHP, Nginx, MariaDB, and Node.js
- **Junction-based switching** — Active versions are symlinked via Windows directory junctions for instant switching
- **Auto PATH management** — Switching versions automatically updates your User PATH (persists after app close)
- **Multi-PHP FPM** — Run multiple PHP-CGI instances simultaneously on different ports (for per-site PHP versions)
- **PHP Extensions Manager** — Toggle PHP extensions on/off directly from the UI (edits php.ini)
- **Configurable PHP port range** — Set custom port range for PHP-CGI instances in settings
- **Auto-refresh dashboard** — Service status polls every 5 seconds; detects crashes without manual refresh
- **Graceful shutdown** — All running services are stopped cleanly when the app closes
- **Auto-start on boot** — Optionally start Portkit with Windows via registry Run key

### Virtual Hosts & SSL
- **Virtual Host Management** — Create local domains (e.g. `myapp.test`) with auto-generated nginx configs
- **Auto-SSL** — Self-signed certificates generated via built-in local CA (pure Rust, no external tools)
- **One-click CA Trust** — UAC-elevated CA installation to Windows trust store; HTTPS works without browser warnings
- **Hosts file management** — Automatic `127.0.0.1` entries in Windows hosts file (UAC-elevated, no manual editing)

### Database
- **Database Manager** — Browse databases, tables, run SQL queries with server-side pagination
- **Database Import/Export** — Import `.sql` files and export databases via mariadb-dump
- **MariaDB initialization** — First-run setup wizard with encrypted root password storage (per-version)
- **Per-version data isolation** — Each MariaDB version gets its own data directory, preventing cross-version corruption

### Downloads & Updates
- **Download manager** — Download binaries directly from official sources with progress tracking
- **Import support** — Import your own zip archives for any service
- **Update checker** — Detects new versions available in the download registry that aren't installed yet
- **Custom download URLs** — Add your own download entries for custom/beta versions

### Logs & Monitoring
- **Log viewer** — Tail service logs (nginx error/access, MariaDB error, PHP error) in real-time
- **Auto-refresh logs** — Poll log files every 2 seconds with auto-scroll

### Settings & Data
- **Backup/Restore** — Backup your entire config + vhosts to a zip file; restore anytime
- **Dark/Light mode** — Toggle between themes
- **Portable workspace** — Choose any folder as your workspace; Portkit scaffolds the directory structure for you
- **Encrypted credentials** — Sensitive data stored with AES-256-GCM encryption using machine-derived keys
- **Config caching** — In-memory config with RwLock; no disk I/O on every command
- **Structured error handling** — Machine-readable error codes from backend for reliable frontend error handling

## Tech Stack

- **Frontend:** Vue 3, TypeScript, Tailwind CSS v4, Vue Router, @purdia/ui
- **Backend:** Rust, Tauri 2
- **SSL:** rcgen (pure-Rust X.509 certificate generation)
- **UI Library:** [@purdia/ui](https://github.com/anggagewor/purdia)

## Getting Started

### Prerequisites

- [Rust](https://rustup.rs/) (stable, 1.77.2+)
- [Node.js](https://nodejs.org/) 22+
- Windows 10/11

### Development

```bash
# Install dependencies
npm install

# Run in development mode
npm run tauri dev

# Build for production
npm run tauri build
```

### First Run

1. Launch Portkit
2. Setup wizard asks you to pick a workspace folder (e.g. `D:\servers`)
3. Portkit creates the folder structure:
   ```
   your-folder/
   ├── bin/           ← active version junctions (auto-added to PATH)
   ├── config/
   │   ├── vhosts/   ← nginx vhost configs (auto-generated)
   │   ├── ssl/      ← local CA + domain certificates
   │   └── my.ini    ← MariaDB config
   ├── data/
   │   └── mariadb/
   │       ├── mariadb-12.3.2-winx64/   ← isolated data per version
   │       └── mariadb-11.4.6-winx64/
   ├── php/           ← PHP versions
   ├── nginx/         ← Nginx versions
   ├── mariadb/       ← MariaDB versions
   ├── nodejs/        ← Node.js versions
   └── www/           ← web projects
   ```
4. Download or import binaries from the dashboard
5. Start services — PATH is updated automatically

### Virtual Hosts & SSL

1. Navigate to **Vhost Management**
2. Click **Install CA** (one-time) — UAC popup asks for permission, installs local CA to Windows trust store
3. Click **Add Vhost**:
   - Domain: `myapp.test`
   - Root: `D:\servers\www\myapp\public`
   - PHP Version: select from installed versions
   - SSL: enabled by default
4. Portkit automatically:
   - Generates SSL certificate signed by local CA
   - Writes nginx server block config
   - Adds `127.0.0.1 myapp.test` to Windows hosts file (UAC prompt)
   - Reloads nginx
5. Open `https://myapp.test` in your browser — no warnings

### Database Import/Export

- **Export:** From Database Manager, select a database and export to `.sql` file via mariadb-dump
- **Import:** Select a `.sql` file to import into any database

### Logs

Navigate to **Logs** page:
- Select a service (Nginx, MariaDB, PHP)
- Choose from available log files (error.log, access.log, etc.)
- Enable auto-refresh for real-time tailing
- Monospace output with auto-scroll

## Configuration

Config is stored at `~/.config/portkit/settings.json`.

Includes:
- Service definitions (paths, active versions, ports)
- Download registry (official URLs + custom entries)
- Virtual host entries (domain, root, PHP version, SSL)
- Per-version encrypted credentials
- App settings (PHP port range, auto-start, minimize to tray)

## Data Safety

- MariaDB data directories are isolated per version — switching won't corrupt your data
- Each version maintains its own root password
- Credentials are encrypted with AES-256-GCM using a machine-derived key
- Backup/restore lets you snapshot and recover your full config at any time

## Architecture

```
src/                    ← Vue 3 frontend
├── components/         ← ServiceCard, PhpFpmList, SetupWizard, MariadbSetupModal
├── composables/        ← useTheme, useServicePolling
├── pages/              ← Dashboard, Database, Vhost, Logs, Settings
├── router.ts           ← Vue Router configuration
├── api.ts              ← Tauri IPC calls
└── types.ts            ← TypeScript interfaces

src-tauri/src/          ← Rust backend
├── autostart.rs        ← Windows startup registry management
├── commands.rs         ← Tauri command handlers
├── config.rs           ← Config read/write, scaffold, ConfigCache (RwLock)
├── crypto.rs           ← AES-256-GCM encrypt/decrypt
├── db.rs               ← Database queries, import/export
├── downloader.rs       ← HTTP download with progress events
├── error.rs            ← Structured AppError enum with error codes
├── junction.rs         ← Windows junction management
├── logs.rs             ← Log file tailing (efficient reverse-read)
├── mariadb.rs          ← MariaDB init + password management (per-version)
├── path.rs             ← User PATH management (add/remove, broadcast env change)
├── phpext.rs           ← PHP extension toggle (php.ini parser)
├── services.rs         ← Process lifecycle (start/stop/shutdown)
├── ssl.rs              ← Local CA generation + domain cert signing (rcgen)
└── vhost.rs            ← Nginx vhost config generation, hosts file, reload

packages/               ← Shared libraries
├── ui/                 ← @purdia/ui components
└── tailwind/           ← Theme tokens & color presets
```

## Security

- **SQL Injection Prevention** — All database/table names validated with strict identifier rules before use in queries
- **Encrypted Credentials** — AES-256-GCM with machine-specific key derivation (COMPUTERNAME + USERNAME + salt)
- **Content Security Policy** — Restrictive CSP enabled in production (script-src 'self', whitelisted connect-src)
- **UAC Elevation** — Privileged operations (CA install, hosts file) use `Start-Process -Verb RunAs` for least-privilege
- **No admin required** — App runs as normal user; elevation only requested when needed via Windows UAC prompt

## License

MIT
