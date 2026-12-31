//! Exporting this Mac's data and merging another Mac's into it.
//!
//! Rows are matched by `uid`. The newer `stamp` wins, row by row (an item
//! and its lines count as one row), and a deletion wins over older changes.
//! Applying the same data twice changes nothing, and two Macs that have
//! exchanged their data end up the same.
//!
//! Special cases:
//! - A row whose workspace or project was deleted is dropped with it.
//! - A material deleted on one Mac but used by an item on the other is kept.
//! - Two different materials (or users) with the same name: the one with the
//!   bigger uid is renamed, "Linen (2)" (or "kasun-2"), the same way on both Macs.
//!
//! Each Mac chooses which [`Parts`] it syncs; only those are sent, merged
//! and replaced when joining. Two Macs sync the parts both have chosen.

use super::clock::{self, applying};
use crate::error::{AppError, AppResult};
use rusqlite::types::{Value as Sql, ValueRef};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};

/// What a Mac syncs. Costings (workspaces, projects, items, materials and
/// sales) go together, as items need their materials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Parts {
    pub costings: bool,
    pub users: bool,
    pub settings: bool,
}

impl Default for Parts {
    fn default() -> Self {
        Parts::ALL
    }
}

impl Parts {
    pub const ALL: Parts = Parts { costings: true, users: true, settings: true };

    /// What two Macs both sync.
    pub fn both(self, other: Parts) -> Parts {
        Parts {
            costings: self.costings && other.costings,
            users: self.users && other.users,
            settings: self.settings && other.settings,
        }
    }

    pub fn any(self) -> bool {
        self.costings || self.users || self.settings
    }

    fn has_table(self, table: &str) -> bool {
        if table == "users" {
            self.users
        } else {
            self.costings
        }
    }

    /// The tables to send, in the order they are applied.
    fn tables(self) -> impl Iterator<Item = &'static Table> {
        TABLES.iter().filter(move |t| self.has_table(t.name))
    }
}

/// A synced table: its data columns, the parent it belongs to, and the
/// column that must be unique.
struct Table {
    name: &'static str,
    columns: &'static [&'static str],
    /// (foreign key column, field in the exported row, parent table)
    parent: Option<(&'static str, &'static str, &'static str)>,
    unique: Option<&'static str>,
}

/// In the order they are applied, parents first.
const TABLES: &[Table] = &[
    Table {
        name: "materials",
        columns: &["name", "unit", "unit_price", "created_at", "updated_at"],
        parent: None,
        unique: Some("name"),
    },
    Table {
        name: "users",
        columns: &[
            "username",
            "password_hash",
            "is_super_admin",
            "active",
            "permissions",
            "last_sign_in_at",
            "created_at",
            "updated_at",
        ],
        parent: None,
        unique: Some("username"),
    },
    Table {
        name: "workspaces",
        columns: &["name", "description", "created_at", "updated_at"],
        parent: None,
        unique: None,
    },
    Table {
        name: "projects",
        columns: &["name", "description", "created_at", "updated_at"],
        parent: Some(("workspace_id", "workspace", "workspaces")),
        unique: None,
    },
    Table {
        name: "items",
        columns: &[
            "name",
            "type",
            "profit_margin",
            "quantity_small",
            "quantity_medium",
            "quantity_large",
            "quantity_xl",
            "created_at",
            "updated_at",
            "cost_basis",
            "selling_price",
        ],
        parent: Some(("project_id", "project", "projects")),
        unique: None,
    },
    Table {
        name: "sales",
        columns: &[
            "sold_on",
            "quantity_small",
            "quantity_medium",
            "quantity_large",
            "quantity_xl",
            "quantity_unsized",
            "note",
            "created_at",
            "updated_at",
        ],
        parent: Some(("item_id", "item", "items")),
        unique: None,
    },
];

fn table(entity: &str) -> Option<&'static Table> {
    TABLES.iter().find(|t| t.name == entity)
}

fn invalid() -> AppError {
    AppError::Rule("The other Mac sent data DressCost can't read. Update DressCost on both Macs.".into())
}

fn to_json(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
        ValueRef::Blob(_) => Value::Null,
    }
}

fn to_sql(value: &Value) -> Sql {
    match value {
        Value::Null => Sql::Null,
        Value::Bool(b) => Sql::Integer(*b as i64),
        Value::Number(n) => n.as_i64().map_or_else(|| Sql::Real(n.as_f64().unwrap_or(0.0)), Sql::Integer),
        Value::String(s) => Sql::Text(s.clone()),
        other => Sql::Text(other.to_string()),
    }
}

/// Every row of a query, as JSON objects keyed by column name.
fn rows(c: &Connection, sql: &str, args: impl rusqlite::Params) -> AppResult<Vec<Value>> {
    let mut statement = c.prepare(sql)?;
    let names: Vec<String> = statement.column_names().map(str::to_string).collect();
    let rows = statement.query_map(args, |row| {
        let mut object = Map::new();
        for (index, name) in names.iter().enumerate() {
            object.insert(name.clone(), to_json(row.get_ref(index)?));
        }
        Ok(Value::Object(object))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn export_sql(t: &Table) -> String {
    let columns: Vec<String> = t.columns.iter().map(|c| format!("t.{c}")).collect();
    match t.parent {
        Some((fk, field, parent)) => format!(
            "SELECT t.uid, t.stamp, {}, p.uid AS {field} FROM {} t JOIN {parent} p ON p.id = t.{fk} ORDER BY t.id",
            columns.join(", "),
            t.name
        ),
        None => format!("SELECT t.uid, t.stamp, {} FROM {} t ORDER BY t.id", columns.join(", "), t.name),
    }
}

/// What this Mac has of `parts`: settings, the synced rows and deletions.
pub fn export(c: &Connection, parts: Parts) -> AppResult<Value> {
    let mut data = Map::new();
    if parts.settings {
        data.insert("settings".into(), json!(rows(c, "SELECT key, value, stamp FROM settings ORDER BY key", [])?));
    }

    for t in parts.tables() {
        let mut list = rows(c, &export_sql(t), [])?;
        if t.name == "items" {
            for item in &mut list {
                let uid = item["uid"].as_str().unwrap_or_default().to_string();
                item["materials"] = json!(rows(
                    c,
                    "SELECT m.uid AS material, im.quantity FROM item_material im
                     JOIN materials m ON m.id = im.material_id JOIN items i ON i.id = im.item_id
                     WHERE i.uid = ?1 ORDER BY im.id",
                    [&uid],
                )?);
                item["costs"] = json!(rows(
                    c,
                    "SELECT ic.name, ic.amount FROM item_costs ic JOIN items i ON i.id = ic.item_id
                     WHERE i.uid = ?1 ORDER BY ic.id",
                    [&uid],
                )?);
            }
        }
        data.insert(t.name.into(), json!(list));
    }

    let tombstones = rows(c, "SELECT entity, uid, stamp FROM tombstones ORDER BY entity, uid", [])?;
    let tombstones: Vec<Value> =
        tombstones.into_iter().filter(|t| parts.has_table(t["entity"].as_str().unwrap_or_default())).collect();
    data.insert("tombstones".into(), json!(tombstones));
    data.insert("parts".into(), json!(parts));
    Ok(Value::Object(data))
}

/// A short fingerprint of what this Mac has of `parts`. Two Macs with the
/// same digest have the same data, so there is nothing to send.
pub fn digest(c: &Connection, parts: Parts) -> AppResult<String> {
    use blake2::{Blake2b512, Digest};

    let mut lines: Vec<String> = Vec::new();
    let mut add = |sql: &str| -> AppResult<()> {
        let mut statement = c.prepare(sql)?;
        let found = statement.query_map([], |row| Ok(format!("{}|{}|{}", row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?)))?;
        for line in found {
            lines.push(line?);
        }
        Ok(())
    };
    if parts.settings {
        add("SELECT 'settings', key, stamp FROM settings")?;
    }
    for t in parts.tables() {
        add(&format!("SELECT '{}', uid, stamp FROM {}", t.name, t.name))?;
        add(&format!("SELECT 'tombstone:' || entity, uid, stamp FROM tombstones WHERE entity = '{}'", t.name))?;
    }
    lines.sort();

    let mut hasher = Blake2b512::new();
    for line in &lines {
        hasher.update(line.as_bytes());
        hasher.update(b"\n");
    }
    Ok(clock::hex(&hasher.finalize()[..16]))
}

/// The newest stamp anywhere in the database. It grows with every change on
/// this Mac, so it tells the sync loop when there is something to send.
pub fn latest_stamp(c: &Connection) -> AppResult<String> {
    let parts: Vec<String> = TABLES
        .iter()
        .map(|t| format!("SELECT MAX(stamp) AS s FROM {}", t.name))
        .chain(["SELECT MAX(stamp) FROM settings".into(), "SELECT MAX(stamp) FROM tombstones".into()])
        .collect();
    let sql = format!("SELECT COALESCE(MAX(s), '') FROM ({})", parts.join(" UNION ALL "));
    Ok(c.query_row(&sql, [], |row| row.get(0))?)
}

/// Merge another Mac's data into this one, only the `parts` this Mac syncs.
/// Returns whether anything changed.
pub fn merge(c: &mut Connection, data: &Value, parts: Parts) -> AppResult<bool> {
    let tx = c.transaction()?;
    let changed = applying(|| apply(&tx, data, parts))?;
    tx.commit()?;
    Ok(changed)
}

/// Replace the `parts` of this Mac's data with another Mac's (when joining
/// it). The rest stays as it is.
pub fn replace(c: &mut Connection, data: &Value, parts: Parts) -> AppResult<()> {
    let tx = c.transaction()?;
    applying(|| -> AppResult<()> {
        if parts.costings {
            // Workspaces take their projects, items and item lines with them.
            tx.execute_batch(
                "DELETE FROM workspaces; DELETE FROM materials;
                 DELETE FROM tombstones WHERE entity <> 'users';",
            )?;
        }
        if parts.users {
            tx.execute_batch("DELETE FROM users; DELETE FROM tombstones WHERE entity = 'users';")?;
        }
        if parts.settings {
            tx.execute_batch("DELETE FROM settings;")?;
        }
        apply(&tx, data, parts)?;
        Ok(())
    })?;
    tx.commit()?;
    Ok(())
}

/// Give every row a new stamp, so this Mac's data wins over the other Macs'
/// (after restoring a backup).
pub fn touch_all(c: &Connection) -> AppResult<()> {
    for t in TABLES {
        c.execute(&format!("UPDATE {} SET stamp = sync_stamp()", t.name), [])?;
    }
    c.execute("UPDATE settings SET stamp = sync_stamp()", [])?;
    Ok(())
}

fn list<'a>(data: &'a Value, key: &str) -> &'a [Value] {
    data[key].as_array().map_or(&[], Vec::as_slice)
}

fn text<'a>(row: &'a Value, key: &str) -> AppResult<&'a str> {
    row[key].as_str().filter(|s| !s.is_empty()).ok_or_else(invalid)
}

fn apply(c: &Connection, data: &Value, parts: Parts) -> AppResult<bool> {
    let mut changed = false;

    let settings = if parts.settings { list(data, "settings") } else { &[] };
    for row in settings {
        let (key, stamp) = (text(row, "key")?, text(row, "stamp")?);
        clock::observe(stamp);
        let local: Option<String> =
            c.query_row("SELECT stamp FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?;
        if local.is_none_or(|local| local.as_str() < stamp) {
            c.execute(
                "INSERT INTO settings (key, value, stamp) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, stamp = excluded.stamp",
                params![key, to_sql(&row["value"]), stamp],
            )?;
            changed = true;
        }
    }

    // Deletions first, so changes older than them are skipped below.
    for tomb in list(data, "tombstones") {
        let (entity, uid, stamp) = (text(tomb, "entity")?, text(tomb, "uid")?, text(tomb, "stamp")?);
        let Some(t) = table(entity).filter(|t| parts.has_table(t.name)) else { continue };
        clock::observe(stamp);
        changed |= apply_deletion(c, t, uid, stamp)?;
    }

    for t in parts.tables() {
        for row in list(data, t.name) {
            changed |= apply_row(c, t, row, data)?;
        }
    }
    Ok(changed)
}

fn tombstone(c: &Connection, entity: &str, uid: &str) -> AppResult<Option<String>> {
    Ok(c.query_row("SELECT stamp FROM tombstones WHERE entity = ?1 AND uid = ?2", [entity, uid], |r| r.get(0))
        .optional()?)
}

fn apply_deletion(c: &Connection, t: &Table, uid: &str, stamp: &str) -> AppResult<bool> {
    if tombstone(c, t.name, uid)?.is_some_and(|local| local.as_str() >= stamp) {
        return Ok(false);
    }

    let local: Option<(i64, String)> = c
        .query_row(&format!("SELECT id, stamp FROM {} WHERE uid = ?1", t.name), [uid], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;

    if let Some((id, local_stamp)) = &local {
        if local_stamp.as_str() >= stamp {
            // Changed here after it was deleted there: keep it.
            return Ok(false);
        }
        if t.name == "materials" {
            let in_use: bool =
                c.query_row("SELECT EXISTS (SELECT 1 FROM item_material WHERE material_id = ?1)", [id], |r| r.get(0))?;
            if in_use {
                // An item here still uses it, so it comes back on the other Mac too.
                c.execute("UPDATE materials SET stamp = ?1 WHERE id = ?2", params![clock::stamp(), id])?;
                return Ok(true);
            }
        }
        c.execute(&format!("DELETE FROM {} WHERE id = ?1", t.name), [id])?;
    }

    c.execute(
        "INSERT OR REPLACE INTO tombstones (entity, uid, stamp) VALUES (?1, ?2, ?3)",
        params![t.name, uid, stamp],
    )?;
    Ok(local.is_some())
}

fn apply_row(c: &Connection, t: &Table, row: &Value, data: &Value) -> AppResult<bool> {
    let uid = text(row, "uid")?;
    let mut stamp = text(row, "stamp")?.to_string();
    clock::observe(&stamp);

    if tombstone(c, t.name, uid)?.is_some_and(|deleted| deleted >= stamp) {
        return Ok(false);
    }
    let local: Option<(i64, String)> = c
        .query_row(&format!("SELECT id, stamp FROM {} WHERE uid = ?1", t.name), [uid], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    if local.as_ref().is_some_and(|(_, local)| *local >= stamp) {
        return Ok(false);
    }

    let mut values: Vec<Sql> = t.columns.iter().map(|column| to_sql(&row[*column])).collect();

    let parent_id = match t.parent {
        Some((_, field, parent)) => {
            let found: Option<i64> = c
                .query_row(&format!("SELECT id FROM {parent} WHERE uid = ?1"), [text(row, field)?], |r| r.get(0))
                .optional()?;
            match found {
                Some(id) => Some(id),
                // Its workspace or project was deleted.
                None => return Ok(false),
            }
        }
        None => None,
    };

    if let Some(column) = t.unique {
        let index = t.columns.iter().position(|c| *c == column).ok_or_else(invalid)?;
        let name = values[index].clone();
        if let Sql::Text(name) = name {
            let other: Option<(i64, String)> = c
                .query_row(
                    &format!("SELECT id, uid FROM {} WHERE {column} = ?1 AND uid <> ?2", t.name),
                    [&name, uid],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((other_id, other_uid)) = other {
                if other_uid.as_str() > uid {
                    // Rename the one here; the rename is sent back to the other Mac.
                    let free = free_name(c, t, column, &name)?;
                    c.execute(
                        &format!("UPDATE {} SET {column} = ?1, stamp = ?2 WHERE id = ?3", t.name),
                        params![free, clock::stamp(), other_id],
                    )?;
                } else {
                    values[index] = Sql::Text(free_name(c, t, column, &name)?);
                    stamp = clock::stamp();
                }
            }
        }
    }

    let id = match local {
        Some((id, _)) => {
            let mut sets: Vec<String> = t.columns.iter().enumerate().map(|(i, c)| format!("{c} = ?{}", i + 1)).collect();
            sets.push(format!("stamp = ?{}", t.columns.len() + 1));
            let mut args = values;
            args.push(Sql::Text(stamp));
            if let (Some((fk, _, _)), Some(parent_id)) = (t.parent, parent_id) {
                sets.push(format!("{fk} = ?{}", args.len() + 1));
                args.push(Sql::Integer(parent_id));
            }
            args.push(Sql::Integer(id));
            c.execute(
                &format!("UPDATE {} SET {} WHERE id = ?{}", t.name, sets.join(", "), args.len()),
                rusqlite::params_from_iter(args),
            )?;
            id
        }
        None => {
            let mut columns: Vec<&str> = vec!["uid", "stamp"];
            columns.extend(t.columns);
            let mut args = vec![Sql::Text(uid.into()), Sql::Text(stamp)];
            args.extend(values);
            if let (Some((fk, _, _)), Some(parent_id)) = (t.parent, parent_id) {
                columns.push(fk);
                args.push(Sql::Integer(parent_id));
            }
            let marks: Vec<String> = (1..=args.len()).map(|i| format!("?{i}")).collect();
            c.execute(
                &format!("INSERT INTO {} ({}) VALUES ({})", t.name, columns.join(", "), marks.join(", ")),
                rusqlite::params_from_iter(args),
            )?;
            c.last_insert_rowid()
        }
    };
    c.execute("DELETE FROM tombstones WHERE entity = ?1 AND uid = ?2", [t.name, uid])?;

    if t.name == "items" {
        apply_item_lines(c, id, row, data)?;
    }
    Ok(true)
}

fn apply_item_lines(c: &Connection, item_id: i64, row: &Value, data: &Value) -> AppResult<()> {
    c.execute("DELETE FROM item_material WHERE item_id = ?1", [item_id])?;
    c.execute("DELETE FROM item_costs WHERE item_id = ?1", [item_id])?;

    for line in list(row, "materials") {
        let material = text(line, "material")?;
        let mut found: Option<i64> =
            c.query_row("SELECT id FROM materials WHERE uid = ?1", [material], |r| r.get(0)).optional()?;
        if found.is_none() {
            // Deleted here but used by this item there: bring it back.
            if let Some(source) = list(data, "materials").iter().find(|m| m["uid"].as_str() == Some(material)) {
                let mut revived = source.clone();
                revived["stamp"] = json!(clock::stamp());
                c.execute("DELETE FROM tombstones WHERE entity = 'materials' AND uid = ?1", [material])?;
                apply_row(c, table("materials").ok_or_else(invalid)?, &revived, data)?;
                found = c.query_row("SELECT id FROM materials WHERE uid = ?1", [material], |r| r.get(0)).optional()?;
            }
        }
        if let Some(material_id) = found {
            c.execute(
                "INSERT OR IGNORE INTO item_material (item_id, material_id, quantity) VALUES (?1, ?2, ?3)",
                params![item_id, material_id, to_sql(&line["quantity"])],
            )?;
        }
    }
    for line in list(row, "costs") {
        c.execute(
            "INSERT INTO item_costs (item_id, name, amount) VALUES (?1, ?2, ?3)",
            params![item_id, text(line, "name")?, to_sql(&line["amount"])],
        )?;
    }
    Ok(())
}

/// "Linen" -> "Linen (2)" (or "kasun" -> "kasun-2" for usernames), the
/// first one not taken.
fn free_name(c: &Connection, t: &Table, column: &str, name: &str) -> AppResult<String> {
    for n in 2.. {
        let candidate = if column == "username" { format!("{name}-{n}") } else { format!("{name} ({n})") };
        let taken: bool =
            c.query_row(&format!("SELECT EXISTS (SELECT 1 FROM {} WHERE {column} = ?1)", t.name), [&candidate], |r| {
                r.get(0)
            })?;
        if !taken {
            return Ok(candidate);
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::{delete_material, delete_project, save_item, save_material, save_project, save_workspace};
    use crate::db::open_in_memory;

    /// Exchange data both ways, as the sync loop does, until the Macs agree.
    /// Usually that's one round; a rename after a name clash is itself a
    /// change, which takes one more.
    fn sync(a: &mut Connection, b: &mut Connection) {
        for _ in 0..3 {
            let from_a = export(a, Parts::ALL).unwrap();
            merge(b, &from_a, Parts::ALL).unwrap();
            let from_b = export(b, Parts::ALL).unwrap();
            merge(a, &from_b, Parts::ALL).unwrap();
            if digest(a, Parts::ALL).unwrap() == digest(b, Parts::ALL).unwrap() {
                return;
            }
        }
        panic!("the Macs didn't end up the same");
    }

    fn names(c: &Connection, table: &str) -> Vec<String> {
        let mut s = c.prepare(&format!("SELECT name FROM {table} ORDER BY name")).unwrap();
        s.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
    }

    fn id(c: &Connection, table: &str, name: &str) -> i64 {
        c.query_row(&format!("SELECT id FROM {table} WHERE name = ?1"), [name], |r| r.get(0)).unwrap()
    }

    fn item(material: i64, margin: f64) -> Value {
        json!({
            "name": "Maxi frock", "type": "dress", "profit_margin": margin,
            "quantity_small": 0, "quantity_medium": 4, "quantity_large": 8, "quantity_xl": 5,
            "materials": [{ "material_id": material, "quantity": 2.5 }],
            "costs": [{ "name": "Stitching", "amount": 1800 }],
        })
    }

    /// Mac A with a workspace, project, material and item; Mac B joined to it.
    fn joined() -> (Connection, Connection) {
        let mut a = open_in_memory();
        let workspace = save_workspace(&a, None, &json!({ "name": "Art the Vivre" })).unwrap();
        let project = save_project(&a, None, &json!({ "workspace_id": workspace, "name": "Frocks" })).unwrap();
        let linen = save_material(&a, None, &json!({ "name": "Linen", "unit": "yard", "unit_price": 575 })).unwrap();
        save_item(&mut a, project, None, &item(linen, 60.0)).unwrap();

        let mut b = open_in_memory();
        save_workspace(&b, None, &json!({ "name": "Replaced when joining" })).unwrap();
        replace(&mut b, &export(&a, Parts::ALL).unwrap(), Parts::ALL).unwrap();
        assert_eq!(digest(&a, Parts::ALL).unwrap(), digest(&b, Parts::ALL).unwrap());
        (a, b)
    }

    #[test]
    fn joining_copies_everything() {
        let (_, b) = joined();
        assert_eq!(names(&b, "workspaces"), ["Art the Vivre"]);
        let lines: i64 = b.query_row("SELECT COUNT(*) FROM item_material", [], |r| r.get(0)).unwrap();
        assert_eq!(lines, 1);
    }

    #[test]
    fn changes_on_either_mac_reach_the_other() {
        let (mut a, mut b) = joined();
        save_workspace(&a, None, &json!({ "name": "Bespoke" })).unwrap();
        let linen = id(&b, "materials", "Linen");
        save_material(&b, Some(linen), &json!({ "name": "Linen", "unit": "yard", "unit_price": 600 })).unwrap();

        sync(&mut a, &mut b);
        assert_eq!(names(&b, "workspaces"), ["Art the Vivre", "Bespoke"]);
        let price: f64 = a.query_row("SELECT unit_price FROM materials", [], |r| r.get(0)).unwrap();
        assert_eq!(price, 600.0);
    }

    #[test]
    fn the_later_edit_wins_and_item_lines_travel_with_the_item() {
        let (mut a, mut b) = joined();
        let item_a: i64 = a.query_row("SELECT id FROM items", [], |r| r.get(0)).unwrap();
        let item_b: i64 = b.query_row("SELECT id FROM items", [], |r| r.get(0)).unwrap();
        let project_a: i64 = a.query_row("SELECT id FROM projects", [], |r| r.get(0)).unwrap();
        let project_b: i64 = b.query_row("SELECT id FROM projects", [], |r| r.get(0)).unwrap();
        let linen_a = id(&a, "materials", "Linen");
        let linen_b = id(&b, "materials", "Linen");

        save_item(&mut a, project_a, Some(item_a), &item(linen_a, 40.0)).unwrap();
        let mut later = item(linen_b, 75.0);
        later["costs"] = json!([{ "name": "Stitching", "amount": 1800 }, { "name": "Pattern making", "amount": 1000 }]);
        save_item(&mut b, project_b, Some(item_b), &later).unwrap();

        sync(&mut a, &mut b);
        let margin: f64 = a.query_row("SELECT profit_margin FROM items", [], |r| r.get(0)).unwrap();
        assert_eq!(margin, 75.0);
        let costs: i64 = a.query_row("SELECT COUNT(*) FROM item_costs", [], |r| r.get(0)).unwrap();
        assert_eq!(costs, 2);
    }

    #[test]
    fn deleting_a_project_removes_it_everywhere() {
        let (mut a, mut b) = joined();
        let project: i64 = a.query_row("SELECT id FROM projects", [], |r| r.get(0)).unwrap();
        delete_project(&a, project).unwrap();

        sync(&mut a, &mut b);
        let items: i64 = b.query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0)).unwrap();
        assert_eq!(items, 0);
        assert!(names(&b, "projects").is_empty());
    }

    #[test]
    fn a_material_still_in_use_on_the_other_mac_is_kept() {
        let (mut a, mut b) = joined();
        // On A: a new material, synced, then unused and deleted there…
        let silk = save_material(&a, None, &json!({ "name": "Silk", "unit": "yard", "unit_price": 900 })).unwrap();
        sync(&mut a, &mut b);
        delete_material(&a, silk).unwrap();
        // …while B puts it on the item.
        let item_b: i64 = b.query_row("SELECT id FROM items", [], |r| r.get(0)).unwrap();
        let project_b: i64 = b.query_row("SELECT id FROM projects", [], |r| r.get(0)).unwrap();
        let silk_b = id(&b, "materials", "Silk");
        save_item(&mut b, project_b, Some(item_b), &item(silk_b, 60.0)).unwrap();

        sync(&mut a, &mut b);
        sync(&mut a, &mut b);
        assert_eq!(names(&a, "materials"), ["Linen", "Silk"]);
        let uses: i64 = a.query_row("SELECT COUNT(*) FROM item_material", [], |r| r.get(0)).unwrap();
        assert_eq!(uses, 1);
    }

    #[test]
    fn two_new_materials_with_the_same_name_are_both_kept() {
        let (mut a, mut b) = joined();
        save_material(&a, None, &json!({ "name": "Cotton", "unit": "yard", "unit_price": 400 })).unwrap();
        save_material(&b, None, &json!({ "name": "Cotton", "unit": "metre", "unit_price": 450 })).unwrap();

        sync(&mut a, &mut b);
        sync(&mut a, &mut b);
        assert_eq!(names(&a, "materials"), ["Cotton", "Cotton (2)", "Linen"]);
        assert_eq!(names(&a, "materials"), names(&b, "materials"));
    }

    #[test]
    fn parts_not_chosen_stay_separate_on_each_mac() {
        let mut a = open_in_memory();
        let users = |c: &Connection| -> Vec<String> {
            let mut s = c.prepare("SELECT username FROM users ORDER BY username").unwrap();
            s.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
        };
        let add_user = |c: &Connection, name: &str| {
            c.execute(
                "INSERT INTO users (username, password_hash, created_at, updated_at) VALUES (?1, 'x', '', '')",
                [name],
            )
            .unwrap();
        };
        add_user(&a, "kasun");
        save_workspace(&a, None, &json!({ "name": "Art the Vivre" })).unwrap();

        let mut b = open_in_memory();
        add_user(&b, "shop");
        let costings_only = Parts { costings: true, users: false, settings: false };
        replace(&mut b, &export(&a, Parts::ALL).unwrap(), costings_only).unwrap();
        assert_eq!(names(&b, "workspaces"), ["Art the Vivre"]);
        assert_eq!(users(&b), ["shop"], "the joining Mac keeps its own users");

        // A syncs everything, B only costings: they share only costings.
        add_user(&a, "nimal");
        save_workspace(&b, None, &json!({ "name": "Galle shop" })).unwrap();
        let shared = Parts::ALL.both(costings_only);
        merge(&mut b, &export(&a, shared).unwrap(), costings_only).unwrap();
        merge(&mut a, &export(&b, shared).unwrap(), Parts::ALL).unwrap();
        assert_eq!(names(&a, "workspaces"), ["Art the Vivre", "Galle shop"]);
        assert_eq!(users(&a), ["kasun", "nimal"]);
        assert_eq!(users(&b), ["shop"]);
        assert_eq!(digest(&a, shared).unwrap(), digest(&b, shared).unwrap());
    }

    #[test]
    fn sales_sync_and_go_with_their_item() {
        let (mut a, mut b) = joined();
        let item_a: i64 = a.query_row("SELECT id FROM items", [], |r| r.get(0)).unwrap();
        crate::actions::save_sale(&a, item_a, None, &json!({
            "sold_on": "2026-12-01", "quantity_small": 0, "quantity_medium": 1, "quantity_large": 2, "quantity_xl": 0,
            "note": "Galle shop",
        }))
        .unwrap();

        sync(&mut a, &mut b);
        let (pieces, note): (i64, String) = b
            .query_row("SELECT quantity_medium + quantity_large, note FROM sales", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!((pieces, note.as_str()), (3, "Galle shop"));

        // Deleting the item on B removes its sales on A too.
        let item_b: i64 = b.query_row("SELECT id FROM items", [], |r| r.get(0)).unwrap();
        let project_b: i64 = b.query_row("SELECT id FROM projects", [], |r| r.get(0)).unwrap();
        crate::actions::delete_item(&b, project_b, item_b).unwrap();
        sync(&mut a, &mut b);
        let left: i64 = a.query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn syncing_again_changes_nothing() {
        let (mut a, mut b) = joined();
        save_workspace(&a, None, &json!({ "name": "Bespoke" })).unwrap();
        sync(&mut a, &mut b);
        let before = latest_stamp(&a).unwrap();
        assert!(!merge(&mut a, &export(&b, Parts::ALL).unwrap(), Parts::ALL).unwrap());
        assert_eq!(latest_stamp(&a).unwrap(), before);
    }
}
