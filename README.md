# NexGuard

NexGuard is a Windows parental-control application built with Tauri 2, Rust, React and SQLite. Enforcement runs in a Windows service that manages the system hosts file, firewall rules, process control and DPAPI-protected secrets.

## Layout

- `frontend/` — React + TypeScript + Tailwind UI
- `src-tauri/` — Rust core (models, database, security, services, commands)
- `src-tauri/src/windows/` — Win32 integration (hosts, firewall, process, DPAPI, SCM, USB)
- `src-tauri/src/bin/nexguard_service.rs` — Windows service binary

## Build (Windows)

Prerequisites: Rust (stable), Node.js 20+, MSVC toolchain, WebView2.

```bash
cd frontend && npm install && npm run build
cd ../src-tauri
cargo build --release --features desktop,service
```

The installer is produced by `cargo tauri build` from `src-tauri/`.

## Development

```bash
cd frontend && npm run dev
```

The browser preview uses an in-memory demo backend (login `parent` / `demo1234`).

## Core checks (Linux)

```bash
cd src-tauri
cargo test --lib --no-default-features --features remote
cargo check --lib --no-default-features --features remote
```

## Security notes

- Passwords are Argon2id (OWASP baseline in release builds).
- Secrets use AES-256-GCM with a DPAPI-wrapped key on Windows.
- The service runs as SYSTEM; the data directory is ACL-hardened.
- Domain filtering is performed via the hosts file; it cannot observe individual HTTPS requests.

## License

See LICENSE.