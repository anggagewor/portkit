# Portkit

Local development server manager for Windows. Built with Vue 3 + Tauri.

Manage multiple versions of PHP, Nginx, MariaDB, and Node.js from a single dashboard. Switch versions instantly, start/stop services, and download new binaries — all without touching the command line.

## Features

- **Multi-version management** — Install and switch between multiple versions of PHP, Nginx, MariaDB, and Node.js
- **Junction-based switching** — Active versions are symlinked via Windows directory junctions for instant switching
- **Multi-PHP FPM** — Run multiple PHP-CGI instances simultaneously on different ports (for per-site PHP versions)
- **Download manager** — Download binaries directly from official sources with progress tracking
- **Import support** — Import your own zip archives for any service
- **MariaDB initialization** — First-run setup wizard with encrypted root password storage
- **Dark/Light mode** — Toggle between themes
- **Portable workspace** — Choose any folder as your workspace; Portkit scaffolds the directory structure for you
- **Encrypted credentials** — Sensitive data stored with AES-256-GCM encryption

## Tech Stack

- **Frontend:** Vue 3, TypeScript, Tailwind CSS v4, @purdia/ui
- **Backend:** Rust, Tauri 2
- **UI Library:** [@purdia/ui](https://github.com/anggagewor/purdia)

## Getting Started

### Prerequisites

- [Rust](https://rustup.rs/) (stable)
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
   ├── bin/        ← active version junctions
   ├── config/     ← service configs (my.ini, nginx.conf, etc.)
   ├── php/        ← PHP versions
   ├── nginx/      ← Nginx versions
   ├── mariadb/    ← MariaDB versions
   ├── nodejs/     ← Node.js versions
   ├── www/        ← web projects
   └── data/       ← database data
   ```
4. Download or import binaries from the dashboard
5. Start services

## Configuration

Config is stored at `~/.config/portkit/settings.json`.

Includes:
- Service definitions (paths, active versions, ports)
- Download registry (official URLs per version)
- Encrypted credentials
- App settings

## Architecture

```
src/                    ← Vue 3 frontend
├── components/         ← ServiceCard, PhpFpmList, SetupWizard, etc.
├── composables/        ← useTheme
├── pages/              ← Dashboard, Database, Vhost, Settings
├── api.ts              ← Tauri IPC calls
└── types.ts            ← TypeScript interfaces

src-tauri/src/          ← Rust backend
├── commands.rs         ← Tauri command handlers
├── config.rs           ← Config read/write, scaffold
├── crypto.rs           ← AES-256-GCM encrypt/decrypt
├── downloader.rs       ← HTTP download with progress events
├── junction.rs         ← Windows junction management
├── mariadb.rs          ← MariaDB init + password management
└── services.rs         ← Process lifecycle (start/stop/status)

packages/               ← Shared libraries
├── ui/                 ← @purdia/ui components
└── tailwind/           ← Theme tokens & color presets
```

## License

MIT
