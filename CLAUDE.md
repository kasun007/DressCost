# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Business domain

Business requirements live in a separate doc; follow them when building features: @docs/requirements.md

Frontend design and layout requirements; follow them when building UI: @docs/design.md

## Stack

A Tauri 2 desktop app. Rust backend in `src-tauri/` (rusqlite with bundled SQLite, chrono, serde_json); React 19 + TypeScript frontend in `src/`, built with Vite, Tailwind v4 and shadcn/ui (Radix) components, Recharts for charts, Inter via `@fontsource-variable/inter` (no network fonts). npm is the package manager. Users sign in with a username and password (Argon2); a super admin manages users and their permissions. `tauri-plugin-dialog` picks backup files and folders.

## Commands

- Run the app with live reload: `npm run desktop:dev` (Vite on port 1420 + `cargo run`; Rust changes rebuild and relaunch the app)
- Build installers: `npm run desktop:build` (output in `src-tauri/target.noindex/release/bundle/`)
- Rust tests: `npm test` (= `cargo test --manifest-path src-tauri/Cargo.toml`); single test: `cargo test --manifest-path src-tauri/Cargo.toml <name>`
- TypeScript check: `npm run types:check`; frontend build: `npm run build`
- Homebrew: `npm run brew:publish` (`-- --dry-run` to preview) uploads both Mac DMGs to the GitHub Release `v<version>` as `DressCost-<version>-Apple-Silicon.dmg` / `-Intel.dmg` and updates `Casks/dresscost.rb` in the tap `kasun007/homebrew-dresscost`; `npm run brew:test` tests the cask template (`scripts/homebrew/`)
- Regenerate app icons from `src-tauri/icons/source.svg`: `npx tauri icon src-tauri/icons/source.svg -o src-tauri/icons` (then delete the generated `android/` and `ios/` folders)

## Architecture

- **Backend (`src-tauri/src/`)**:
  - `lib.rs`: the Tauri commands, which stay thin and call the other modules. Every command except signing in goes through `Database::as_user` (signed in + permission) or `Database::page` (which also strips profit with `auth::hide_profit` for users without the `profit` permission).
  - `auth.rs`: users, Argon2 passwords, the in-memory `Session`, `PERMISSIONS`, and `hide_profit`.
  - `db.rs`: opens the SQLite file in the app data dir (`dresscost.sqlite`), enables foreign keys and runs `MIGRATIONS` in order, tracked by `PRAGMA user_version`. To change the schema, append a new migration; never edit an old one.
  - `models.rs`: record structs plus loaders. `workspaces()` loads the whole tree with items, materials and costs.
  - `costing.rs`: the pricing rules (`per_piece`, `all_pieces`, `total`, `round2`). Items whose amounts are entered for all pieces (`Item::amounts_for_all`, `items.cost_basis = 'all'`, migration 5) convert with `to_all`/`to_piece`; use those, never `* item.quantity()`, when turning an entered amount into a total.
  - `report.rs`: the reports page data and `totals_for` (used by Compare).
  - `insights.rs`: the deeper report sections (profit and margins, months and quarters, sizes, cost per piece by type, biggest items).
  - `sales.rs`: the Sales report, week by week (Monday to Sunday) from the `sales` table (migration 4): pieces of an item sold on a day, by size. Items load their sales (`Item::sales`); `actions::save_sale`/`delete_sale` need the `sales` permission.
  - `backup.rs`: `.dresscost` backups (`VACUUM INTO`), only the latest kept (`keep_latest`), the daily automatic backup on start, backups before restore/demo/erase, and restore (SQLite backup API, then `db::migrate`). `share::airdrop` sends a file straight with AirDrop. The backup folder is kept in `backup-folder.txt` in the app data dir (default `Documents/DressCost Backups`), outside the database.
  - `sync/`: syncing with other Macs on the same Wi-Fi, no server. `clock.rs`: hybrid-logical-clock `stamp`s and the `sync_stamp()`/`sync_applying()` SQL functions; migration 3's triggers stamp every change, give rows a `uid` and record deletions in `tombstones`. `data.rs`: `Parts` (costings, users, settings: what a Mac syncs; two Macs sync what both chose), export, `digest`, `merge` (newer stamp wins per row; an item with its lines is one row), `replace` (joining). `wire.rs`: framed messages encrypted with ChaCha20-Poly1305; pairing with a 6-digit code via SPAKE2. `mod.rs`: the `Sync` service (Bonjour `_dresscost._tcp` with `mdns-sd`, a TCP listener, the sync loop) and `sync.json` (device id, group key, known Macs) in the app data dir. It emits `sync://changed`, which `src/lib/sync-events.ts` turns into `router.reload()`. New synced tables need a uid/stamp migration, triggers and an entry in `data::TABLES`.
  - `pdf.rs` / `xlsx.rs`: project and report exports; `share.rs`: the Share menu, Finder and opening files. `export_project` and `export_report` save to `Downloads/DressCost` and then send, save or open (`Delivery`).
  - `pages.rs`: props for each screen, as `serde_json::Value`.
  - `actions.rs`: create, update and delete, with validation.
  - `validation.rs`: field errors.
  - `demo.rs`: demo data.
  - `error.rs`: `AppError`, which serializes to `{kind:'validation', errors}` or `{kind:'message', message}`.
- **Deletes cascade** through SQLite foreign keys (workspace → projects → items → item lines). `item_material.material_id` is `RESTRICT`, and `delete_material` refuses with a message.
- **Frontend data flow**: `src/app-routes.ts` maps each hash route (`#/projects/3`) to a page component and the `*_page` command that loads its props. `src/lib/router.tsx` (`AppRouter`, `Link`, `Head`, `usePage`, `router.visit/reload`) renders the page inside `AppLayout`. Pages receive data only as props and never fetch it themselves.
- **Mutations**: use `api.*` in `src/lib/api.ts`. Forms use `ActionForm` (named inputs → `FormData` → command) or `useForm` from `hooks/use-form.ts` (structured data, e.g. the item form). Both go through `runAction`, which shows a toast, then redirects or calls `router.reload()`; validation errors come back keyed by field (e.g. `materials.0.quantity`).
- **Tauri argument names**: JS passes camelCase args (`projectId`) for snake_case Rust params (`project_id`).
- **URL helpers** live in `src/routes/*.ts` and return route paths without the `#`. `Link` adds it.
- **Auth**: `AuthGate` (`src/lib/auth.tsx`) shows the setup or sign-in screen until someone is signed in. Use `useCan()('items')` / `useUser()` to hide what a user may not do; the backend checks again. New permissions go in `auth::PERMISSIONS` and `types/auth.ts`.
- **Shared props**: `app_info` (`name`, `currency`, `user`) is merged into every page's `usePage().props`, and `useMoney()` reads the currency from there. The currency is stored in the `settings` table.
- **Layout**: breadcrumbs are set with `Page.layout` (an object, or a function of the props). Appearance is stored in `localStorage` (`hooks/use-appearance.tsx`).
- **React Compiler** is enabled via Babel in `vite.config.ts`, so manual `useMemo`/`useCallback` is generally unnecessary.
- `src/components/ui/` holds shadcn-generated components; don't hand-edit their style.
- **Development builds** (`debug_assertions`) load the demo data on start when the database is empty.

## Conventions

- Frontend formatting: 4-space indent, single quotes, semicolons, 80-col, Tailwind classes sorted. Path alias `@/` → `src/`.
- Rust: keep business rules in `costing.rs`/`report.rs` with unit tests; money is `f64` rounded with `round2` on output.
