//! DressCost desktop: a single-owner garment costing app.
//!
//! The frontend calls these commands: `*_page` commands return the props for
//! one screen; the others create, change or delete records. All data lives in
//! a SQLite file in the app's data folder.

mod actions;
mod auth;
mod backup;
mod costing;
mod db;
mod demo;
mod error;
mod insights;
mod models;
mod pages;
mod pdf;
mod report;
mod sales;
mod share;
mod sync;
mod validation;
mod xlsx;

use auth::{Session, User};
use error::{AppError, AppResult};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

struct Database(Mutex<Connection>);

impl Database {
    /// Run `task` with the database connection.
    fn with<T>(&self, task: impl FnOnce(&mut Connection) -> AppResult<T>) -> AppResult<T> {
        let mut connection: MutexGuard<'_, Connection> =
            self.0.lock().map_err(|_| AppError::Database("the database is unavailable".into()))?;
        task(&mut connection)
    }

    /// Run `task` as the signed-in user, once they have `permission` (if any).
    fn as_user<T>(
        &self,
        session: &Session,
        permission: Option<&str>,
        task: impl FnOnce(&mut Connection, &User) -> AppResult<T>,
    ) -> AppResult<T> {
        self.with(|c| {
            let user = auth::current(c, session)?;
            if let Some(permission) = permission {
                user.require(permission)?;
            }
            task(c, &user)
        })
    }

    /// A page's props for the signed-in user, without selling prices and
    /// profit unless they may see them.
    fn page(
        &self,
        session: &Session,
        permission: Option<&str>,
        task: impl FnOnce(&mut Connection) -> AppResult<Value>,
    ) -> AppResult<Value> {
        self.as_user(session, permission, |c, user| {
            let mut props = task(c)?;
            if !user.can("profit") {
                auth::hide_profit(&mut props);
            }
            Ok(props)
        })
    }
}

type Db<'a> = State<'a, Arc<Database>>;
type Auth<'a> = State<'a, Session>;

// Signing in -------------------------------------------------------------------

/// Whether the super admin still has to be created, and who is signed in.
#[tauri::command]
fn auth_state(db: Db, session: Auth) -> AppResult<Value> {
    db.with(|c| {
        let user = auth::current(c, &session).ok();
        Ok(json!({ "setup_required": auth::setup_required(c)?, "user": user.map(|u| u.to_json()) }))
    })
}

#[tauri::command]
fn setup_super_admin(db: Db, session: Auth, input: Value) -> AppResult<()> {
    db.with(|c| auth::setup(c, &session, &input))
}

#[tauri::command]
fn sign_in(db: Db, session: Auth, input: Value) -> AppResult<()> {
    db.with(|c| auth::sign_in(c, &session, &input).map(|_| ()))
}

#[tauri::command]
fn sign_out(session: Auth) {
    auth::sign_out(&session);
}

#[tauri::command]
fn change_password(db: Db, session: Auth, input: Value) -> AppResult<()> {
    db.as_user(&session, None, |c, user| auth::change_password(c, user, &input))
}

#[tauri::command]
fn users_page(db: Db, session: Auth) -> AppResult<Value> {
    db.as_user(&session, None, |c, user| auth::users_page(c, user))
}

#[tauri::command]
fn save_user(db: Db, session: Auth, id: Option<i64>, input: Value) -> AppResult<i64> {
    db.as_user(&session, None, |c, user| auth::save_user(c, user, id, &input))
}

#[tauri::command]
fn delete_user(db: Db, session: Auth, id: i64) -> AppResult<()> {
    db.as_user(&session, None, |c, user| auth::delete_user(c, user, id))
}

// Pages ----------------------------------------------------------------------

/// The app name, currency and signed-in user, merged into every page's props.
#[tauri::command]
fn app_info(db: Db, session: Auth) -> AppResult<Value> {
    db.with(|c| {
        let mut info = pages::app_info(c)?;
        info["user"] = auth::current(c, &session).ok().map_or(Value::Null, |u| u.to_json());
        Ok(info)
    })
}

#[tauri::command]
fn dashboard_page(db: Db, session: Auth) -> AppResult<Value> {
    db.page(&session, None, |c| pages::dashboard(c))
}

#[tauri::command]
fn workspaces_page(db: Db, session: Auth) -> AppResult<Value> {
    db.page(&session, None, |c| pages::workspaces_index(c))
}

#[tauri::command]
fn workspace_page(db: Db, session: Auth, id: i64) -> AppResult<Value> {
    db.page(&session, None, |c| pages::workspace_show(c, id))
}

#[tauri::command]
fn project_page(db: Db, session: Auth, id: i64) -> AppResult<Value> {
    db.page(&session, None, |c| pages::project_show(c, id))
}

#[tauri::command]
fn item_create_page(db: Db, session: Auth, project_id: i64) -> AppResult<Value> {
    db.page(&session, Some("items"), |c| pages::item_create(c, project_id))
}

#[tauri::command]
fn item_edit_page(db: Db, session: Auth, project_id: i64, item_id: i64) -> AppResult<Value> {
    db.page(&session, Some("items"), |c| pages::item_edit(c, project_id, item_id))
}

#[tauri::command]
fn materials_page(db: Db, session: Auth) -> AppResult<Value> {
    db.page(&session, None, |c| pages::materials_index(c))
}

#[tauri::command]
fn reports_page(db: Db, session: Auth, filters: report::Filters) -> AppResult<Value> {
    db.page(&session, Some("reports"), |c| pages::reports(c, filters))
}

#[tauri::command]
fn compare_page(db: Db, session: Auth, kind: Option<String>, a: Option<i64>, b: Option<i64>) -> AppResult<Value> {
    db.page(&session, Some("reports"), |c| pages::compare(c, kind, a, b))
}

#[tauri::command]
fn settings_page(app: AppHandle, db: Db, session: Auth, sync: State<'_, Arc<sync::Sync>>) -> AppResult<Value> {
    db.as_user(&session, None, |c, user| {
        user.require_super_admin()?;
        let folder = backup_folder(&app)?;
        let mut props = pages::settings(c)?;
        props["backups"] = json!({
            "folder": folder.to_string_lossy(),
            "latest": backup::latest(&folder),
        });
        props["sync"] = sync.status();
        Ok(props)
    })
}

// Actions --------------------------------------------------------------------

#[tauri::command]
fn save_workspace(db: Db, session: Auth, id: Option<i64>, input: Value) -> AppResult<i64> {
    db.as_user(&session, Some("workspaces"), |c, _| actions::save_workspace(c, id, &input))
}

#[tauri::command]
fn delete_workspace(db: Db, session: Auth, id: i64) -> AppResult<()> {
    db.as_user(&session, Some("workspaces"), |c, _| actions::delete_workspace(c, id))
}

#[tauri::command]
fn save_project(db: Db, session: Auth, id: Option<i64>, input: Value) -> AppResult<i64> {
    db.as_user(&session, Some("workspaces"), |c, _| actions::save_project(c, id, &input))
}

#[tauri::command]
fn delete_project(db: Db, session: Auth, id: i64) -> AppResult<()> {
    db.as_user(&session, Some("workspaces"), |c, _| actions::delete_project(c, id))
}

#[tauri::command]
fn save_material(db: Db, session: Auth, id: Option<i64>, input: Value) -> AppResult<i64> {
    db.as_user(&session, Some("materials"), |c, _| actions::save_material(c, id, &input))
}

#[tauri::command]
fn delete_material(db: Db, session: Auth, id: i64) -> AppResult<()> {
    db.as_user(&session, Some("materials"), |c, _| actions::delete_material(c, id))
}

#[tauri::command]
fn save_item(db: Db, session: Auth, project_id: i64, item_id: Option<i64>, mut input: Value) -> AppResult<i64> {
    db.as_user(&session, Some("items"), |c, user| {
        // Someone who can't see margins keeps the item's margin as it was.
        if !user.can("profit") {
            let name = input["name"].as_str().unwrap_or_default().to_string();
            let (margin, price) = actions::kept_pricing(c, item_id, &name)?;
            input["profit_margin"] = json!(margin);
            input["pricing"] = json!(if price.is_some() { "fixed" } else { "margin" });
            input["selling_price"] = json!(price);
        }
        actions::save_item(c, project_id, item_id, &input)
    })
}

/// Record pieces of an item sold (or change a recorded sale).
#[tauri::command]
fn save_sale(db: Db, session: Auth, item_id: i64, sale_id: Option<i64>, input: Value) -> AppResult<i64> {
    db.as_user(&session, Some("sales"), |c, _| actions::save_sale(c, item_id, sale_id, &input))
}

#[tauri::command]
fn delete_sale(db: Db, session: Auth, item_id: i64, sale_id: i64) -> AppResult<()> {
    db.as_user(&session, Some("sales"), |c, _| actions::delete_sale(c, item_id, sale_id))
}

#[tauri::command]
fn delete_item(db: Db, session: Auth, project_id: i64, item_id: i64) -> AppResult<()> {
    db.as_user(&session, Some("items"), |c, _| actions::delete_item(c, project_id, item_id))
}

#[tauri::command]
fn save_settings(db: Db, session: Auth, input: Value) -> AppResult<()> {
    db.as_user(&session, None, |c, user| {
        user.require_super_admin()?;
        actions::save_settings(c, &input)
    })
}

#[tauri::command]
fn load_demo_data(app: AppHandle, db: Db, session: Auth) -> AppResult<()> {
    db.as_user(&session, None, |c, user| {
        user.require_super_admin()?;
        safety_backup(&app, c)?;
        demo::load(c)
    })
}

#[tauri::command]
fn erase_all_data(app: AppHandle, db: Db, session: Auth) -> AppResult<()> {
    db.as_user(&session, None, |c, user| {
        user.require_super_admin()?;
        safety_backup(&app, c)?;
        actions::erase_all(c)
    })
}

// Backups ----------------------------------------------------------------------

/// Where the chosen backup folder is remembered. It is kept outside the
/// database so restoring a backup doesn't change it.
fn backup_folder_setting(app: &AppHandle) -> AppResult<std::path::PathBuf> {
    let data = app.path().app_data_dir().map_err(|e| AppError::Rule(format!("Could not find the app's data folder: {e}")))?;
    Ok(data.join("backup-folder.txt"))
}

/// The folder backups are saved in: the one chosen in Settings, or
/// Documents/DressCost Backups.
fn backup_folder(app: &AppHandle) -> AppResult<std::path::PathBuf> {
    if let Ok(saved) = std::fs::read_to_string(backup_folder_setting(app)?) {
        if !saved.trim().is_empty() {
            return Ok(saved.trim().into());
        }
    }
    let documents = app
        .path()
        .document_dir()
        .map_err(|e| AppError::Rule(format!("Could not find your Documents folder: {e}")))?;
    Ok(documents.join("DressCost Backups"))
}

/// Back up the current data before replacing all of it.
fn safety_backup(app: &AppHandle, c: &Connection) -> AppResult<()> {
    if backup::has_data(c)? {
        backup::create(c, &backup_folder(app)?).map_err(|e| {
            AppError::Rule(format!("Nothing was changed, because a backup couldn't be saved first. {e}"))
        })?;
    }
    Ok(())
}

fn super_admin<T>(db: &Database, session: &Session, task: impl FnOnce(&mut Connection) -> AppResult<T>) -> AppResult<T> {
    db.as_user(session, None, |c, user| {
        user.require_super_admin()?;
        task(c)
    })
}

/// Back up everything now, replacing the previous backup; returns the new
/// file's path.
#[tauri::command]
fn create_backup(app: AppHandle, db: Db, session: Auth) -> AppResult<String> {
    super_admin(&db, &session, |c| {
        let file = backup::create(c, &backup_folder(&app)?)?;
        Ok(file.to_string_lossy().into_owned())
    })
}

/// Replace all data with a backup: one in the backup folder (`name`) or any
/// file (`path`). Everyone is signed out, as the accounts may have changed.
#[tauri::command]
fn restore_backup(
    app: AppHandle,
    db: Db,
    session: Auth,
    name: Option<String>,
    path: Option<String>,
) -> AppResult<()> {
    super_admin(&db, &session, |c| {
        let folder = backup_folder(&app)?;
        let file = match (name, path) {
            (Some(name), _) => backup::find(&folder, &name)?,
            (None, Some(path)) => path.into(),
            (None, None) => return Err(AppError::Rule("Choose a backup to restore.".into())),
        };
        backup::restore(c, &file, &folder)?;
        // With sync on, the restored data is sent to the other Macs and wins
        // over what they have; anything only they have is kept.
        sync::data::touch_all(c)
    })?;
    auth::sign_out(&session);
    Ok(())
}

/// What a backup file holds, before restoring it.
#[tauri::command]
fn inspect_backup(db: Db, session: Auth, path: String) -> AppResult<Value> {
    super_admin(&db, &session, |_| backup::inspect(std::path::Path::new(&path)))
}

/// Send a backup with AirDrop or the Share menu, or show it in Finder. Async,
/// so it runs off the main thread while AirDrop is opened there.
#[tauri::command]
async fn share_backup(
    app: AppHandle,
    window: WebviewWindow,
    db: Db<'_>,
    session: Auth<'_>,
    name: String,
    delivery: share::Delivery,
    anchor: Option<share::Anchor>,
) -> AppResult<()> {
    let file = super_admin(&db, &session, |_| backup::find(&backup_folder(&app)?, &name))?;
    let shown = match (delivery, anchor) {
        (share::Delivery::Airdrop, _) => share::airdrop(&window, &file),
        (share::Delivery::Send, Some(anchor)) => share::show(&window, &file, anchor),
        _ => share::reveal(&file),
    };
    shown.map_err(|e| AppError::Rule(format!("Could not send the backup: {e}")))
}

/// Save backups in another folder, e.g. a USB drive or a synced cloud folder.
#[tauri::command]
fn set_backup_folder(app: AppHandle, db: Db, session: Auth, path: String) -> AppResult<()> {
    super_admin(&db, &session, |_| {
        let folder = std::path::PathBuf::from(&path);
        backup::check_folder(&folder)?;
        std::fs::write(backup_folder_setting(&app)?, path)
            .map_err(|e| AppError::Rule(format!("Could not save the backup folder: {e}")))
    })
}

#[tauri::command]
fn open_backup_folder(app: AppHandle, db: Db, session: Auth) -> AppResult<()> {
    super_admin(&db, &session, |_| {
        let folder = backup_folder(&app)?;
        std::fs::create_dir_all(&folder).map_err(|e| AppError::Rule(format!("Could not open the backup folder: {e}")))?;
        share::open(&folder).map_err(|e| AppError::Rule(format!("Could not open the backup folder: {e}")))
    })
}

// Exporting -------------------------------------------------------------------

/// The currency and today's date, for exported files.
fn export_context(c: &Connection) -> AppResult<(String, String)> {
    let currency = pages::app_info(c)?["currency"].as_str().unwrap_or(pages::DEFAULT_CURRENCY).to_string();
    Ok((currency, chrono::Local::now().format("%-d %b %Y").to_string()))
}

/// Save an exported file in Downloads/DressCost (replacing an older copy),
/// then send, show or open it. Returns where it was saved.
fn deliver(
    app: &AppHandle,
    window: &WebviewWindow,
    name: String,
    bytes: Vec<u8>,
    delivery: share::Delivery,
    anchor: Option<share::Anchor>,
) -> AppResult<String> {
    let folder = app
        .path()
        .download_dir()
        .map_err(|e| AppError::Rule(format!("Could not find your Downloads folder: {e}")))?
        .join("DressCost");
    let failed = |e: std::io::Error| AppError::Rule(format!("Could not save the file: {e}"));
    std::fs::create_dir_all(&folder).map_err(failed)?;
    let file = folder.join(name);
    std::fs::write(&file, bytes).map_err(failed)?;

    let shown = match (delivery, anchor) {
        (share::Delivery::Send, Some(anchor)) => share::show(window, &file, anchor),
        (share::Delivery::Open, _) => share::open(&file),
        _ => share::reveal(&file),
    };
    shown.map_err(|e| AppError::Rule(format!("The file was saved, but could not be opened: {e}")))?;

    Ok(file.to_string_lossy().into_owned())
}

fn check_format(format: &str) -> AppResult<()> {
    match format {
        "pdf" | "xlsx" => Ok(()),
        _ => Err(AppError::Rule(format!("Unknown file format: {format}"))),
    }
}

/// Export a project's costing as a PDF or Excel file (`format` "pdf" or "xlsx").
#[tauri::command]
fn export_project(
    app: AppHandle,
    window: WebviewWindow,
    db: Db,
    session: Auth,
    id: i64,
    format: String,
    delivery: share::Delivery,
    anchor: Option<share::Anchor>,
) -> AppResult<String> {
    check_format(&format)?;
    let (bytes, name) = db.as_user(&session, Some("export"), |c, user| {
        let (workspace, project) = models::project(c, id)?;
        let (currency, today) = export_context(c)?;
        let profit = user.can("profit");
        let bytes = if format == "pdf" {
            pdf::render_project(&workspace, &project, &currency, &today, profit)?
        } else {
            xlsx::render_project(&workspace, &project, &currency, &today, profit)?
        };
        Ok((bytes, pdf::file_name(&project, &format)))
    })?;
    deliver(&app, &window, name, bytes, delivery, anchor)
}

/// Export a project's stock and sales (made, sold and left per item and
/// size, and every sale) as a PDF or Excel file.
#[tauri::command]
fn export_stock(
    app: AppHandle,
    window: WebviewWindow,
    db: Db,
    session: Auth,
    id: i64,
    format: String,
    delivery: share::Delivery,
    anchor: Option<share::Anchor>,
) -> AppResult<String> {
    check_format(&format)?;
    let (bytes, name) = db.as_user(&session, Some("export"), |c, user| {
        let (workspace, project) = models::project(c, id)?;
        let (currency, today) = export_context(c)?;
        let profit = user.can("profit");
        let bytes = if format == "pdf" {
            pdf::render_stock(&workspace, &project, &currency, &today, profit)?
        } else {
            xlsx::render_stock(&workspace, &project, &currency, &today, profit)?
        };
        Ok((bytes, pdf::stock_file_name(&project, &format)))
    })?;
    deliver(&app, &window, name, bytes, delivery, anchor)
}

/// Export the reports page, with its filters, as a PDF or Excel file.
#[tauri::command]
fn export_report(
    app: AppHandle,
    window: WebviewWindow,
    db: Db,
    session: Auth,
    filters: report::Filters,
    format: String,
    delivery: share::Delivery,
    anchor: Option<share::Anchor>,
) -> AppResult<String> {
    check_format(&format)?;
    let (bytes, name) = db.as_user(&session, Some("export"), |c, user| {
        user.require("reports")?;
        let mut report = pages::reports(c, filters)?;
        let (currency, today) = export_context(c)?;
        let profit = user.can("profit");
        if !profit {
            auth::hide_profit(&mut report);
        }
        let bytes = if format == "pdf" {
            pdf::render_report(&report, &currency, &today, profit)?
        } else {
            xlsx::render_report(&report, &currency, &today, profit)?
        };
        Ok((bytes, pdf::report_file_name(&report, &format)))
    })?;
    deliver(&app, &window, name, bytes, delivery, anchor)
}

/// Shrink the window to fit a small screen (e.g. a 13" MacBook Air), leaving
/// a margin, and centre it. On a big enough screen it keeps its usual size.
fn fit_to_screen(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.current_monitor()?.or(window.primary_monitor()?) else {
        return Ok(());
    };
    let scale = monitor.scale_factor();
    // The screen without the menu bar and the Dock.
    let area = monitor.work_area().size.to_logical::<f64>(scale);
    let outer = window.outer_size()?.to_logical::<f64>(scale);
    let inner = window.inner_size()?.to_logical::<f64>(scale);

    if outer.width <= area.width && outer.height <= area.height {
        return Ok(());
    }

    // The title bar's height, to keep the whole window on screen.
    let title_bar = (outer.height - inner.height).max(0.0);
    let width = inner.width.min(area.width * 0.96);
    let height = inner.height.min(area.height * 0.96 - title_bar);
    window.set_size(tauri::LogicalSize::new(width, height))?;
    window.center()
}

// Syncing with other Macs --------------------------------------------------------

type SyncService<'a> = State<'a, Arc<sync::Sync>>;

/// Whether this Mac syncs, with which Macs, and the pairing code if shown.
#[tauri::command]
fn sync_status(db: Db, session: Auth, sync: SyncService) -> AppResult<Value> {
    super_admin(&db, &session, |_| Ok(sync.status()))
}

/// Show a 6-digit code so another Mac can join this one.
#[tauri::command]
fn sync_start_pairing(db: Db, session: Auth, sync: SyncService) -> AppResult<String> {
    super_admin(&db, &session, |_| sync.start_pairing())
}

#[tauri::command]
fn sync_stop_pairing(db: Db, session: Auth, sync: SyncService) -> AppResult<()> {
    super_admin(&db, &session, |_| {
        sync.stop_pairing();
        Ok(())
    })
}

/// Macs on this Wi-Fi showing a pairing code.
#[tauri::command]
fn sync_discover(db: Db, session: Auth, sync: SyncService) -> AppResult<Vec<Value>> {
    super_admin(&db, &session, |_| sync.discover())
}

/// Join another Mac with its code. The `parts` this Mac will sync are
/// backed up and then replaced with the other Mac's. Everyone is signed out
/// if the users were replaced. Async, as it waits on the network.
#[tauri::command]
async fn sync_join(
    app: AppHandle,
    db: Db<'_>,
    session: Auth<'_>,
    sync: SyncService<'_>,
    id: String,
    code: String,
    parts: sync::data::Parts,
) -> AppResult<Value> {
    super_admin(&db, &session, |_| Ok(()))?;
    if !parts.any() {
        return Err(AppError::Rule("Choose at least one thing to sync.".into()));
    }
    let joining = sync.join(&id, &code)?;
    db.with(|c| {
        safety_backup(&app, c)?;
        sync::data::replace(c, &joining.data, parts)
    })?;
    sync.joined(&joining, parts)?;
    if parts.users {
        auth::sign_out(&session);
    }
    Ok(json!({ "name": joining.peer_name, "signed_out": parts.users }))
}

/// Choose what this Mac syncs.
#[tauri::command]
fn sync_set_parts(db: Db, session: Auth, sync: SyncService, parts: sync::data::Parts) -> AppResult<()> {
    super_admin(&db, &session, |_| sync.set_parts(parts))
}

#[tauri::command]
fn sync_now(db: Db, session: Auth, sync: SyncService) -> AppResult<()> {
    super_admin(&db, &session, |_| {
        sync.sync_now();
        Ok(())
    })
}

/// Stop syncing on this Mac; its data stays.
#[tauri::command]
fn sync_leave(db: Db, session: Auth, sync: SyncService) -> AppResult<()> {
    super_admin(&db, &session, |_| sync.leave())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let folder = app.path().app_data_dir()?;
            std::fs::create_dir_all(&folder)?;
            #[allow(unused_mut)]
            let mut connection = db::open(&folder.join("dresscost.sqlite"))?;

            // Development builds start with the demo studio so there is
            // something to look at. Release builds start empty; the demo data
            // can be loaded from Settings.
            #[cfg(debug_assertions)]
            {
                let empty: bool = connection.query_row(
                    "SELECT NOT EXISTS (SELECT 1 FROM workspaces) AND NOT EXISTS (SELECT 1 FROM materials)",
                    [],
                    |row| row.get(0),
                )?;
                if empty {
                    demo::load(&mut connection)?;
                }
            }

            // The daily automatic backup. A missing folder (e.g. an unplugged
            // drive) mustn't stop the app from opening.
            match backup_folder(app.handle()).and_then(|folder| backup::automatic(&connection, &folder)) {
                Ok(_) => {}
                Err(error) => eprintln!("Automatic backup skipped: {error}"),
            }

            let database = Arc::new(Database(Mutex::new(connection)));
            app.manage(Arc::clone(&database));
            app.manage(Session::default());

            let handle = app.handle().clone();
            let emit = Box::new(move |event: &str, payload: Value| {
                let _ = handle.emit(event, payload);
            });
            let sync = sync::Sync::new(database, emit, &folder);
            sync.start_if_enabled();
            app.manage(sync);

            // The window starts hidden, so it can be fitted to the screen first.
            if let Some(window) = app.get_webview_window("main") {
                if let Err(error) = fit_to_screen(&window) {
                    eprintln!("Could not fit the window to the screen: {error}");
                }
                window.show()?;
            }
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            auth_state,
            setup_super_admin,
            sign_in,
            sign_out,
            change_password,
            users_page,
            save_user,
            delete_user,
            app_info,
            dashboard_page,
            workspaces_page,
            workspace_page,
            project_page,
            item_create_page,
            item_edit_page,
            materials_page,
            reports_page,
            compare_page,
            settings_page,
            save_workspace,
            delete_workspace,
            save_project,
            delete_project,
            save_material,
            delete_material,
            save_item,
            delete_item,
            save_sale,
            delete_sale,
            save_settings,
            load_demo_data,
            erase_all_data,
            create_backup,
            restore_backup,
            inspect_backup,
            share_backup,
            set_backup_folder,
            open_backup_folder,
            sync_status,
            sync_start_pairing,
            sync_stop_pairing,
            sync_discover,
            sync_join,
            sync_now,
            sync_set_parts,
            sync_leave,
            export_project,
            export_stock,
            export_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DressCost");
}
