# DressCost

A desktop app for working out what it costs to make a dress (or any garment) and what to sell it for.

DressCost organises costing as **workspaces → projects → items**. Each item lists the materials it uses and any other costs (labour, overhead, embroidery…), the number of pieces to make in each size, and a profit margin. The app works out the cost, selling price and profit per piece and for the whole run, and rolls them up into project totals and reports.

## Features

- **Workspaces, projects and items**, e.g. _2026 Fashion › Summer collection › Resort maxi dress_.
- **Item costing**: materials with quantities, other costs by costing type (Stitching, Marketing, Transport…), pieces per size (Small, Medium, Large, XL) and a live cost estimate. Amounts can be entered **for one piece** or **for all pieces** together, straight from a budget sheet, so totals match it to the cent.
- **Pricing** by a profit margin or at a **fixed selling price**; profit and margin are worked out per piece and for the whole run.
- **Sales**: record pieces sold by day and size, see what is made, sold and left, and follow sales **week by week**.
- **Reports**: where the money goes (with each item's share of its project), what it is spent on, profit and margins, materials (with a price-change what-if), costs over time, production by size, and sales. Filters by workspace, project, costing type and date, with presets.
- **Compare** two workspaces, projects or items side by side.
- **Exports**: costing, stock & sales and reports as **PDF** or **Excel**; send them with the macOS Share menu (WhatsApp, Mail, AirDrop…), save or print.
- **Users & permissions**: a super admin and users with sign-in, each allowed only what they need (e.g. record sales but not see profit).
- **Backups**: automatic daily backup, back up now, AirDrop or send a backup, restore from any backup file.
- **Sync between Macs** on the same Wi-Fi, with no server: pair once with a 6-digit code; changes on either Mac reach the other within seconds (encrypted).
- **Private and offline**: everything is stored in a local SQLite file; nothing is sent over the internet.

Business rules are documented in [`docs/requirements.md`](docs/requirements.md) and the UI in [`docs/design.md`](docs/design.md).

## Install on a Mac

With [Homebrew](https://brew.sh) (Apple Silicon and Intel):

```bash
brew tap kasun007/dresscost
brew trust kasun007/dresscost
brew install --cask dresscost
```

Update with `brew upgrade --cask dresscost`. Or download the DMG for your Mac from [Releases](https://github.com/kasun007/DressCost/releases).

DressCost isn't signed with an Apple Developer ID yet, so the first time you open it macOS refuses: open **System Settings › Privacy & Security**, click **Open Anyway** next to DressCost, then open it again.

## Requirements

- [Rust](https://rustup.rs) 1.90+
- Node 20.19+ and npm
- The [Tauri system prerequisites](https://tauri.app/start/prerequisites/) for your OS (on macOS: Xcode Command Line Tools)

## Run

```bash
npm install
npm run desktop:dev     # opens the app with live reloading
```

Development builds start with demo data when the database is empty. Release builds start empty; use **Settings → Load demo data** to try it out.

## Build an installer

```bash
npm run desktop:build   # .app and .dmg on macOS, .msi/.exe on Windows, .deb/.AppImage on Linux
```

Installers are written to `src-tauri/target.noindex/release/bundle/`.

### Publish to Homebrew

After building both Mac DMGs (`npx tauri build --bundles dmg` and `npx tauri build --target x86_64-apple-darwin --bundles dmg`) and creating the GitHub Release `vX.Y.Z` for the version in `src-tauri/tauri.conf.json`:

```bash
npm run brew:publish -- --dry-run   # show the cask; change nothing
npm run brew:publish                # upload the DMGs and update the tap kasun007/homebrew-dresscost
```

## Where the data lives

`dresscost.sqlite` in the app's data folder, e.g. `~/Library/Application Support/com.dresscost.desktop/` on macOS, `%APPDATA%\com.dresscost.desktop\` on Windows and `~/.local/share/com.dresscost.desktop/` on Linux. Use **Settings → Backup** to back it up (or copy that file while the app is closed).

## Development

```bash
npm test             # Rust tests: pricing rules, reports, validation, demo data
npm run types:check  # TypeScript
npm run build        # type check and build the frontend into dist/
```

## Tech stack

Tauri 2 · Rust · SQLite (rusqlite) · React 19 · TypeScript · Vite · Tailwind CSS 4 · shadcn/ui (Radix) · Recharts.

## License

DressCost is dual-licensed under your choice of:

- the **MIT License** ([`LICENSE-MIT`](LICENSE-MIT)), or
- the **GNU General Public License v3.0 or later** ([`LICENSE-GPL`](LICENSE-GPL)).

Use, change and share it under whichever of the two suits you.

SPDX-License-Identifier: `MIT OR GPL-3.0-or-later`
