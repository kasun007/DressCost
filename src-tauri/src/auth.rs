//! User accounts, signing in and permissions.
//!
//! The first account is the **super admin**, created on the first launch. The
//! super admin can do everything, and adds the other users and ticks what each
//! of them may do (`PERMISSIONS`). Everyone can view the dashboard,
//! workspaces, projects, items and materials; changing them, reports, profit
//! and exporting each need a permission. Users and settings are for the super
//! admin only.
//!
//! Passwords are stored as Argon2 hashes. Who is signed in is kept in memory
//! only, so the app asks to sign in each time it opens.

use crate::db::now;
use crate::error::{AppError, AppResult};
use crate::validation::Validator;
use rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::sync::Mutex;

/// What a user may be allowed to do, as (key, label, description).
pub const PERMISSIONS: [(&str, &str, &str); 7] = [
    ("workspaces", "Manage workspaces & projects", "Add, rename, move and delete workspaces and projects."),
    ("items", "Manage items", "Add, edit and delete items in projects."),
    ("materials", "Manage materials & prices", "Add materials and change their prices, or delete them."),
    ("sales", "Record sales", "Record how many pieces of each item were sold, and when."),
    ("reports", "View reports", "Open Reports and Compare."),
    ("profit", "See selling prices & profit", "See profit margins, selling prices and profit everywhere."),
    ("export", "Export & send files", "Save, send and print PDF and Excel files."),
];

pub const MIN_PASSWORD: usize = 8;

/// The signed-in user's id, in memory only.
#[derive(Default)]
pub struct Session(pub Mutex<Option<i64>>);

impl Session {
    pub fn user_id(&self) -> Option<i64> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set(&self, id: Option<i64>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = id;
    }
}

#[derive(Debug, Clone)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub is_super_admin: bool,
    pub active: bool,
    pub permissions: Vec<String>,
    pub last_sign_in_at: Option<String>,
    pub created_at: String,
}

impl User {
    /// Whether the user may do `permission`. The super admin may do everything.
    pub fn can(&self, permission: &str) -> bool {
        self.is_super_admin || self.permissions.iter().any(|p| p == permission)
    }

    /// Fail with a message unless the user may do `permission`.
    pub fn require(&self, permission: &str) -> AppResult<()> {
        if self.can(permission) {
            return Ok(());
        }
        let label = PERMISSIONS.iter().find(|p| p.0 == permission).map_or(permission, |p| p.1);
        Err(AppError::Rule(format!("You don't have permission to do this ({label}). Ask the super admin.")))
    }

    pub fn require_super_admin(&self) -> AppResult<()> {
        if self.is_super_admin {
            Ok(())
        } else {
            Err(AppError::Rule("Only the super admin can do this.".into()))
        }
    }

    /// Every permission the user has, for the frontend.
    pub fn effective_permissions(&self) -> Vec<&'static str> {
        PERMISSIONS.iter().map(|p| p.0).filter(|p| self.can(p)).collect()
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "username": self.username,
            "is_super_admin": self.is_super_admin,
            "active": self.active,
            "permissions": self.effective_permissions(),
            "last_sign_in_at": self.last_sign_in_at,
            "created_at": self.created_at,
        })
    }
}

const COLUMNS: &str = "id, username, is_super_admin, active, permissions, last_sign_in_at, created_at";

fn from_row(row: &rusqlite::Row) -> rusqlite::Result<User> {
    let permissions: String = row.get(4)?;
    Ok(User {
        id: row.get(0)?,
        username: row.get(1)?,
        is_super_admin: row.get(2)?,
        active: row.get(3)?,
        permissions: serde_json::from_str(&permissions).unwrap_or_default(),
        last_sign_in_at: row.get(5)?,
        created_at: row.get(6)?,
    })
}

pub fn find(db: &Connection, id: i64) -> AppResult<User> {
    db.query_row(&format!("SELECT {COLUMNS} FROM users WHERE id = ?1"), [id], from_row)
        .optional()?
        .ok_or(AppError::NotFound)
}

/// Every user: the super admin first, then by name.
pub fn all(db: &Connection) -> AppResult<Vec<User>> {
    let mut statement =
        db.prepare(&format!("SELECT {COLUMNS} FROM users ORDER BY is_super_admin DESC, username COLLATE NOCASE"))?;
    let users = statement.query_map([], from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(users)
}

/// Whether no account exists yet, so the super admin must be created.
pub fn setup_required(db: &Connection) -> AppResult<bool> {
    Ok(db.query_row("SELECT NOT EXISTS (SELECT 1 FROM users)", [], |r| r.get(0))?)
}

/// The signed-in user, read fresh so permission changes apply at once.
/// Fails if nobody is signed in or the account was disabled or deleted.
pub fn current(db: &Connection, session: &Session) -> AppResult<User> {
    let signed_out = || AppError::Unauthenticated;
    let id = session.user_id().ok_or_else(signed_out)?;
    match find(db, id) {
        Ok(user) if user.active => Ok(user),
        _ => {
            session.set(None);
            Err(signed_out())
        }
    }
}

fn hash(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Rule(format!("Could not store the password: {e}")))
}

fn verify(password: &str, stored: &str) -> bool {
    PasswordHash::new(stored).is_ok_and(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
}

/// A username: 3–32 letters, digits, dots, dashes or underscores.
fn check_username(v: &mut Validator, db: &Connection, ignore_id: Option<i64>) -> String {
    let username = v.string("username", 32);
    if v.has_error("username") {
        return username;
    }
    if username.chars().count() < 3 || !username.chars().all(|c| c.is_alphanumeric() || "._-".contains(c)) {
        v.fail("username", "Use 3 to 32 letters, numbers, dots, dashes or underscores.");
        return username;
    }
    let taken: bool = db
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM users WHERE username = ?1 COLLATE NOCASE AND id IS NOT ?2)",
            params![username, ignore_id],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if taken {
        v.fail("username", "That username is already taken.");
    }
    username
}

/// A new password and its confirmation.
fn check_password(v: &mut Validator, field: &str, input: &Value) -> String {
    let password = input[field].as_str().unwrap_or_default().to_string();
    if password.chars().count() < MIN_PASSWORD {
        v.fail(field, format!("Use at least {MIN_PASSWORD} characters."));
    } else if password.len() > 200 {
        v.fail(field, "That password is too long.");
    } else if input[format!("{field}_confirmation")].as_str() != Some(password.as_str()) {
        v.fail(&format!("{field}_confirmation"), "The passwords don't match.");
    }
    password
}

fn permissions_from(input: &Value) -> Vec<String> {
    let chosen: Vec<&str> = input["permissions"].as_array().map_or(vec![], |a| a.iter().filter_map(Value::as_str).collect());
    PERMISSIONS.iter().map(|p| p.0).filter(|p| chosen.contains(p)).map(String::from).collect()
}

/// Create the super admin on the first launch, and sign them in.
pub fn setup(db: &Connection, session: &Session, input: &Value) -> AppResult<()> {
    if !setup_required(db)? {
        return Err(AppError::Rule("The super admin already exists. Please sign in.".into()));
    }
    let mut v = Validator::new(input);
    let username = check_username(&mut v, db, None);
    let password = check_password(&mut v, "password", input);
    v.finish()?;

    let time = now();
    db.execute(
        "INSERT INTO users (username, password_hash, is_super_admin, active, permissions, last_sign_in_at, created_at, updated_at)
         VALUES (?1, ?2, 1, 1, '[]', ?3, ?3, ?3)",
        params![username, hash(&password)?, time],
    )?;
    session.set(Some(db.last_insert_rowid()));
    Ok(())
}

/// Sign in with a username and password.
pub fn sign_in(db: &Connection, session: &Session, input: &Value) -> AppResult<User> {
    let username = input["username"].as_str().unwrap_or_default().trim();
    let password = input["password"].as_str().unwrap_or_default();

    let found: Option<(i64, String, bool)> = db
        .query_row(
            "SELECT id, password_hash, active FROM users WHERE username = ?1 COLLATE NOCASE",
            [username],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;

    match found {
        Some((id, stored, active)) if verify(password, &stored) => {
            if !active {
                return Err(AppError::Rule("This account is turned off. Ask the super admin.".into()));
            }
            db.execute("UPDATE users SET last_sign_in_at = ?1 WHERE id = ?2", params![now(), id])?;
            session.set(Some(id));
            find(db, id)
        }
        _ => {
            // Slow down password guessing a little.
            std::thread::sleep(std::time::Duration::from_millis(400));
            Err(AppError::Validation(
                [("username".to_string(), "The username or password is incorrect.".to_string())].into(),
            ))
        }
    }
}

pub fn sign_out(session: &Session) {
    session.set(None);
}

/// Change your own password; the current one is required.
pub fn change_password(db: &Connection, user: &User, input: &Value) -> AppResult<()> {
    let stored: String = db.query_row("SELECT password_hash FROM users WHERE id = ?1", [user.id], |r| r.get(0))?;
    let mut v = Validator::new(input);
    if !verify(input["current_password"].as_str().unwrap_or_default(), &stored) {
        v.fail("current_password", "The current password is incorrect.");
    }
    let password = check_password(&mut v, "password", input);
    v.finish()?;

    db.execute(
        "UPDATE users SET password_hash = ?1, updated_at = ?2 WHERE id = ?3",
        params![hash(&password)?, now(), user.id],
    )?;
    Ok(())
}

/// Add a user (no `id`) or change one. A new user needs a password; for an
/// existing user a password is optional and resets theirs. The super admin
/// can't be turned off and always has every permission.
pub fn save_user(db: &Connection, admin: &User, id: Option<i64>, input: &Value) -> AppResult<i64> {
    admin.require_super_admin()?;
    let existing = id.map(|id| find(db, id)).transpose()?;

    let mut v = Validator::new(input);
    let username = check_username(&mut v, db, id);
    let new_password = input["password"].as_str().is_some_and(|p| !p.is_empty());
    let password = if existing.is_none() || new_password { Some(check_password(&mut v, "password", input)) } else { None };
    v.finish()?;

    let is_super_admin = existing.as_ref().is_some_and(|u| u.is_super_admin);
    let active = is_super_admin || input["active"].as_bool().unwrap_or(true);
    let permissions = serde_json::to_string(&if is_super_admin { vec![] } else { permissions_from(input) })
        .unwrap_or_else(|_| "[]".into());
    let time = now();

    match id {
        Some(id) => {
            db.execute(
                "UPDATE users SET username = ?1, active = ?2, permissions = ?3, updated_at = ?4 WHERE id = ?5",
                params![username, active, permissions, time, id],
            )?;
            if let Some(password) = password {
                db.execute("UPDATE users SET password_hash = ?1 WHERE id = ?2", params![hash(&password)?, id])?;
            }
            Ok(id)
        }
        None => {
            db.execute(
                "INSERT INTO users (username, password_hash, is_super_admin, active, permissions, created_at, updated_at)
                 VALUES (?1, ?2, 0, ?3, ?4, ?5, ?5)",
                params![username, hash(&password.unwrap_or_default())?, active, permissions, time],
            )?;
            Ok(db.last_insert_rowid())
        }
    }
}

pub fn delete_user(db: &Connection, admin: &User, id: i64) -> AppResult<()> {
    admin.require_super_admin()?;
    if find(db, id)?.is_super_admin {
        return Err(AppError::Rule("The super admin can't be deleted.".into()));
    }
    db.execute("DELETE FROM users WHERE id = ?1", [id])?;
    Ok(())
}

/// Props for the users page.
pub fn users_page(db: &Connection, admin: &User) -> AppResult<Value> {
    admin.require_super_admin()?;
    Ok(json!({
        "users": all(db)?.iter().map(User::to_json).collect::<Vec<_>>(),
        "permissions": PERMISSIONS.iter().map(|(key, label, description)| json!({
            "key": key, "label": label, "description": description,
        })).collect::<Vec<_>>(),
        "min_password": MIN_PASSWORD,
    }))
}

/// Keys that reveal selling prices or profit.
const PROFIT_KEYS: [&str; 10] = [
    "selling_price",
    "profit",
    "margin",
    "profit_margin",
    "selling",
    "profit_per_piece",
    "selling_price_per_piece",
    "least_profitable",
    "bands",
    "sales_value",
];

/// Remove selling prices, margins and profit from page props, for users who
/// may not see them. Report sections named "profit" keep their cost figures.
pub fn hide_profit(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|key, v| !(PROFIT_KEYS.contains(&key.as_str()) && !(key == "profit" && v.is_object())));
            map.values_mut().for_each(hide_profit);
        }
        Value::Array(list) => list.iter_mut().for_each(hide_profit),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    fn setup_admin(db: &Connection, session: &Session) {
        setup(db, session, &json!({ "username": "owner", "password": "secret123", "password_confirmation": "secret123" }))
            .unwrap();
    }

    #[test]
    fn creates_the_super_admin_once_and_signs_in() {
        let db = open_in_memory();
        let session = Session::default();
        assert!(setup_required(&db).unwrap());
        setup_admin(&db, &session);

        let admin = current(&db, &session).unwrap();
        assert!(admin.is_super_admin && admin.can("profit"));
        assert!(!setup_required(&db).unwrap());
        assert!(matches!(
            setup(&db, &session, &json!({ "username": "x", "password": "y" })),
            Err(AppError::Rule(_))
        ));
    }

    #[test]
    fn signs_in_only_with_the_right_password_and_active_account() {
        let db = open_in_memory();
        let session = Session::default();
        setup_admin(&db, &session);
        let admin = current(&db, &session).unwrap();
        let input = json!({
            "username": "Nimali", "password": "stitches1", "password_confirmation": "stitches1",
            "permissions": ["items", "reports", "unknown"], "active": true,
        });
        let id = save_user(&db, &admin, None, &input).unwrap();
        sign_out(&session);

        assert!(sign_in(&db, &session, &json!({ "username": "nimali", "password": "wrong-one" })).is_err());
        let user = sign_in(&db, &session, &json!({ "username": "nimali", "password": "stitches1" })).unwrap();
        assert_eq!(user.permissions, vec!["items", "reports"]);
        assert!(user.can("items") && !user.can("profit"));
        assert!(user.require("materials").is_err());
        assert!(save_user(&db, &user, None, &input).is_err(), "only the super admin manages users");

        // Turning the account off signs the user out.
        save_user(&db, &admin, Some(id), &json!({ "username": "Nimali", "active": false })).unwrap();
        assert!(matches!(current(&db, &session), Err(AppError::Unauthenticated)));
        assert!(sign_in(&db, &session, &json!({ "username": "nimali", "password": "stitches1" })).is_err());
    }

    #[test]
    fn protects_the_super_admin_and_checks_passwords() {
        let db = open_in_memory();
        let session = Session::default();
        setup_admin(&db, &session);
        let admin = current(&db, &session).unwrap();

        assert!(delete_user(&db, &admin, admin.id).is_err());
        let short = json!({ "username": "kamal", "password": "short", "password_confirmation": "short" });
        assert!(matches!(save_user(&db, &admin, None, &short), Err(AppError::Validation(_))));

        let change = json!({ "current_password": "secret123", "password": "newsecret9", "password_confirmation": "newsecret9" });
        change_password(&db, &admin, &change).unwrap();
        assert!(sign_in(&db, &session, &json!({ "username": "OWNER", "password": "newsecret9" })).is_ok());
    }

    #[test]
    fn hides_profit_but_keeps_costs() {
        let mut props = json!({
            "item": { "total_cost": 10, "selling_price": 12, "profit_margin": 20 },
            "profit": { "rows": [{ "total_cost": 5, "profit": 1, "margin": 20 }], "bands": [] },
        });
        hide_profit(&mut props);
        assert_eq!(props, json!({ "item": { "total_cost": 10 }, "profit": { "rows": [{ "total_cost": 5 }] } }));
    }
}
