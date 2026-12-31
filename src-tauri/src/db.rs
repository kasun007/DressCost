//! The local SQLite database and its schema.

use rusqlite::Connection;
use std::path::Path;

/// Schema versions, applied in order. `PRAGMA user_version` records how many
/// have run, so only new ones are applied on start.
const MIGRATIONS: &[&str] = &[
    // 1: the costing schema.
    "
    CREATE TABLE settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );

    CREATE TABLE materials (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL UNIQUE COLLATE NOCASE,
        unit TEXT NOT NULL,
        unit_price REAL NOT NULL,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );

    CREATE TABLE workspaces (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        description TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );

    CREATE TABLE projects (
        id INTEGER PRIMARY KEY,
        workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        description TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );
    CREATE INDEX projects_workspace_id ON projects(workspace_id);

    CREATE TABLE items (
        id INTEGER PRIMARY KEY,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        type TEXT NOT NULL,
        profit_margin REAL NOT NULL DEFAULT 0,
        quantity_small INTEGER NOT NULL DEFAULT 0,
        quantity_medium INTEGER NOT NULL DEFAULT 0,
        quantity_large INTEGER NOT NULL DEFAULT 0,
        quantity_xl INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );
    CREATE INDEX items_project_id ON items(project_id);

    CREATE TABLE item_material (
        id INTEGER PRIMARY KEY,
        item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
        material_id INTEGER NOT NULL REFERENCES materials(id) ON DELETE RESTRICT,
        quantity REAL NOT NULL,
        UNIQUE (item_id, material_id)
    );
    CREATE INDEX item_material_material_id ON item_material(material_id);

    CREATE TABLE item_costs (
        id INTEGER PRIMARY KEY,
        item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        amount REAL NOT NULL
    );
    CREATE INDEX item_costs_item_id ON item_costs(item_id);
    ",
    // 2: user accounts. `permissions` is a JSON array of permission keys;
    // the super admin has every permission whatever it holds.
    "
    CREATE TABLE users (
        id INTEGER PRIMARY KEY,
        username TEXT NOT NULL UNIQUE COLLATE NOCASE,
        password_hash TEXT NOT NULL,
        is_super_admin INTEGER NOT NULL DEFAULT 0,
        active INTEGER NOT NULL DEFAULT 1,
        permissions TEXT NOT NULL DEFAULT '[]',
        last_sign_in_at TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );
    ",
    // 3: syncing between Macs. Synced rows get a permanent `uid` and a
    // change `stamp` (see `sync::clock`); deletions are kept in `tombstones`.
    // The triggers stamp every local change; an item's lines stamp the item.
    "
    ALTER TABLE materials ADD COLUMN uid TEXT;
    ALTER TABLE materials ADD COLUMN stamp TEXT NOT NULL DEFAULT '';
    UPDATE materials SET uid = lower(hex(randomblob(16))), stamp = sync_stamp();
    CREATE UNIQUE INDEX materials_uid ON materials(uid);
    ALTER TABLE users ADD COLUMN uid TEXT;
    ALTER TABLE users ADD COLUMN stamp TEXT NOT NULL DEFAULT '';
    UPDATE users SET uid = lower(hex(randomblob(16))), stamp = sync_stamp();
    CREATE UNIQUE INDEX users_uid ON users(uid);
    ALTER TABLE workspaces ADD COLUMN uid TEXT;
    ALTER TABLE workspaces ADD COLUMN stamp TEXT NOT NULL DEFAULT '';
    UPDATE workspaces SET uid = lower(hex(randomblob(16))), stamp = sync_stamp();
    CREATE UNIQUE INDEX workspaces_uid ON workspaces(uid);
    ALTER TABLE projects ADD COLUMN uid TEXT;
    ALTER TABLE projects ADD COLUMN stamp TEXT NOT NULL DEFAULT '';
    UPDATE projects SET uid = lower(hex(randomblob(16))), stamp = sync_stamp();
    CREATE UNIQUE INDEX projects_uid ON projects(uid);
    ALTER TABLE items ADD COLUMN uid TEXT;
    ALTER TABLE items ADD COLUMN stamp TEXT NOT NULL DEFAULT '';
    UPDATE items SET uid = lower(hex(randomblob(16))), stamp = sync_stamp();
    CREATE UNIQUE INDEX items_uid ON items(uid);
    ALTER TABLE settings ADD COLUMN stamp TEXT NOT NULL DEFAULT '';
    UPDATE settings SET stamp = sync_stamp();

    CREATE TABLE tombstones (
        entity TEXT NOT NULL,
        uid TEXT NOT NULL,
        stamp TEXT NOT NULL,
        PRIMARY KEY (entity, uid)
    );

    CREATE TRIGGER materials_sync_insert AFTER INSERT ON materials WHEN NOT sync_applying() BEGIN
        UPDATE materials SET uid = COALESCE(NEW.uid, lower(hex(randomblob(16)))), stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER materials_sync_update AFTER UPDATE ON materials WHEN NOT sync_applying() AND NEW.stamp IS OLD.stamp BEGIN
        UPDATE materials SET stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER materials_sync_delete AFTER DELETE ON materials WHEN NOT sync_applying() BEGIN
        INSERT OR REPLACE INTO tombstones (entity, uid, stamp) VALUES ('materials', OLD.uid, sync_stamp());
    END;
    CREATE TRIGGER users_sync_insert AFTER INSERT ON users WHEN NOT sync_applying() BEGIN
        UPDATE users SET uid = COALESCE(NEW.uid, lower(hex(randomblob(16)))), stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER users_sync_update AFTER UPDATE ON users WHEN NOT sync_applying() AND NEW.stamp IS OLD.stamp BEGIN
        UPDATE users SET stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER users_sync_delete AFTER DELETE ON users WHEN NOT sync_applying() BEGIN
        INSERT OR REPLACE INTO tombstones (entity, uid, stamp) VALUES ('users', OLD.uid, sync_stamp());
    END;
    CREATE TRIGGER workspaces_sync_insert AFTER INSERT ON workspaces WHEN NOT sync_applying() BEGIN
        UPDATE workspaces SET uid = COALESCE(NEW.uid, lower(hex(randomblob(16)))), stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER workspaces_sync_update AFTER UPDATE ON workspaces WHEN NOT sync_applying() AND NEW.stamp IS OLD.stamp BEGIN
        UPDATE workspaces SET stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER workspaces_sync_delete AFTER DELETE ON workspaces WHEN NOT sync_applying() BEGIN
        INSERT OR REPLACE INTO tombstones (entity, uid, stamp) VALUES ('workspaces', OLD.uid, sync_stamp());
    END;
    CREATE TRIGGER projects_sync_insert AFTER INSERT ON projects WHEN NOT sync_applying() BEGIN
        UPDATE projects SET uid = COALESCE(NEW.uid, lower(hex(randomblob(16)))), stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER projects_sync_update AFTER UPDATE ON projects WHEN NOT sync_applying() AND NEW.stamp IS OLD.stamp BEGIN
        UPDATE projects SET stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER projects_sync_delete AFTER DELETE ON projects WHEN NOT sync_applying() BEGIN
        INSERT OR REPLACE INTO tombstones (entity, uid, stamp) VALUES ('projects', OLD.uid, sync_stamp());
    END;
    CREATE TRIGGER items_sync_insert AFTER INSERT ON items WHEN NOT sync_applying() BEGIN
        UPDATE items SET uid = COALESCE(NEW.uid, lower(hex(randomblob(16)))), stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER items_sync_update AFTER UPDATE ON items WHEN NOT sync_applying() AND NEW.stamp IS OLD.stamp BEGIN
        UPDATE items SET stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER items_sync_delete AFTER DELETE ON items WHEN NOT sync_applying() BEGIN
        INSERT OR REPLACE INTO tombstones (entity, uid, stamp) VALUES ('items', OLD.uid, sync_stamp());
    END;
    CREATE TRIGGER settings_sync_insert AFTER INSERT ON settings WHEN NOT sync_applying() BEGIN
        UPDATE settings SET stamp = sync_stamp() WHERE key = NEW.key;
    END;
    CREATE TRIGGER settings_sync_update AFTER UPDATE ON settings WHEN NOT sync_applying() AND NEW.stamp IS OLD.stamp BEGIN
        UPDATE settings SET stamp = sync_stamp() WHERE key = NEW.key;
    END;
    CREATE TRIGGER item_material_sync_insert AFTER INSERT ON item_material WHEN NOT sync_applying() BEGIN
        UPDATE items SET stamp = sync_stamp() WHERE id = NEW.item_id;
    END;
    CREATE TRIGGER item_material_sync_update AFTER UPDATE ON item_material WHEN NOT sync_applying() BEGIN
        UPDATE items SET stamp = sync_stamp() WHERE id = NEW.item_id;
    END;
    CREATE TRIGGER item_material_sync_delete AFTER DELETE ON item_material WHEN NOT sync_applying() BEGIN
        UPDATE items SET stamp = sync_stamp() WHERE id = OLD.item_id;
    END;
    CREATE TRIGGER item_costs_sync_insert AFTER INSERT ON item_costs WHEN NOT sync_applying() BEGIN
        UPDATE items SET stamp = sync_stamp() WHERE id = NEW.item_id;
    END;
    CREATE TRIGGER item_costs_sync_update AFTER UPDATE ON item_costs WHEN NOT sync_applying() BEGIN
        UPDATE items SET stamp = sync_stamp() WHERE id = NEW.item_id;
    END;
    CREATE TRIGGER item_costs_sync_delete AFTER DELETE ON item_costs WHEN NOT sync_applying() BEGIN
        UPDATE items SET stamp = sync_stamp() WHERE id = OLD.item_id;
    END;
    ",
    // 4: sales recorded by hand: pieces of an item sold on a day, by size.
    // Synced like the costings (uid, stamp, triggers).
    "
    CREATE TABLE sales (
        id INTEGER PRIMARY KEY,
        item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
        sold_on TEXT NOT NULL,
        quantity_small INTEGER NOT NULL DEFAULT 0,
        quantity_medium INTEGER NOT NULL DEFAULT 0,
        quantity_large INTEGER NOT NULL DEFAULT 0,
        quantity_xl INTEGER NOT NULL DEFAULT 0,
        note TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        uid TEXT,
        stamp TEXT NOT NULL DEFAULT ''
    );
    CREATE INDEX sales_item_id ON sales(item_id);
    CREATE INDEX sales_sold_on ON sales(sold_on);
    CREATE UNIQUE INDEX sales_uid ON sales(uid);
    CREATE TRIGGER sales_sync_insert AFTER INSERT ON sales WHEN NOT sync_applying() BEGIN
        UPDATE sales SET uid = COALESCE(NEW.uid, lower(hex(randomblob(16)))), stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER sales_sync_update AFTER UPDATE ON sales WHEN NOT sync_applying() AND NEW.stamp IS OLD.stamp BEGIN
        UPDATE sales SET stamp = sync_stamp() WHERE id = NEW.id;
    END;
    CREATE TRIGGER sales_sync_delete AFTER DELETE ON sales WHEN NOT sync_applying() BEGIN
        INSERT OR REPLACE INTO tombstones (entity, uid, stamp) VALUES ('sales', OLD.uid, sync_stamp());
    END;
    ",
    // 5: what an item's material quantities and cost amounts are for: one
    // piece ('piece', or empty) or all its pieces ('all').
    "ALTER TABLE items ADD COLUMN cost_basis TEXT;",
    // 6: a fixed selling price for one piece, instead of a profit margin
    // (null: priced by `profit_margin`).
    "ALTER TABLE items ADD COLUMN selling_price REAL;",
    // 7: pieces sold without saying which size (null or 0: none), for
    // sales entered as a total.
    "ALTER TABLE sales ADD COLUMN quantity_unsized INTEGER;",
];

/// The schema version this build of DressCost writes.
pub(crate) const VERSION: i64 = MIGRATIONS.len() as i64;

/// Open (or create) the database file and bring its schema up to date.
pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let mut connection = Connection::open(path)?;
    prepare(&mut connection)?;
    Ok(connection)
}

/// An empty in-memory database, for tests.
#[cfg(test)]
pub fn open_in_memory() -> Connection {
    let mut connection = Connection::open_in_memory().expect("in-memory database");
    prepare(&mut connection).expect("schema");
    connection
}

fn prepare(connection: &mut Connection) -> rusqlite::Result<()> {
    // Deleting a workspace removes its projects, their items and item lines.
    connection.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
    // The sync triggers call these.
    crate::sync::clock::register(connection)?;
    migrate(connection)
}

pub(crate) fn migrate(connection: &mut Connection) -> rusqlite::Result<()> {
    let applied: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;

    for (index, sql) in MIGRATIONS.iter().enumerate().skip(applied as usize) {
        let tx = connection.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", index as i64 + 1)?;
        tx.commit()?;
    }

    Ok(())
}

/// The current local time, as stored in `created_at` / `updated_at`.
pub fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

#[cfg(test)]
mod upgrade_check {
    /// Upgrades a copy of a real database: `DRESSCOST_DB_COPY=path cargo test upgrade -- --ignored`.
    #[test]
    #[ignore]
    fn upgrades_a_copy_of_a_real_database() {
        let path = std::env::var("DRESSCOST_DB_COPY").expect("DRESSCOST_DB_COPY");
        let db = super::open(std::path::Path::new(&path)).unwrap();
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        let missing: i64 = db
            .query_row(
                "SELECT (SELECT COUNT(*) FROM items WHERE uid IS NULL OR stamp = '')
                      + (SELECT COUNT(*) FROM materials WHERE uid IS NULL OR stamp = '')
                      + (SELECT COUNT(*) FROM users WHERE uid IS NULL OR stamp = '')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let items: i64 = db.query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0)).unwrap();
        println!("version {version}, items {items}, rows without uid/stamp {missing}");
        assert_eq!(version, super::VERSION);
        assert_eq!(missing, 0);
        let exported = crate::sync::data::export(&db, crate::sync::data::Parts::ALL).unwrap();
        println!("export: {} items, {} materials, {} users", exported["items"].as_array().unwrap().len(), exported["materials"].as_array().unwrap().len(), exported["users"].as_array().unwrap().len());
    }
}
