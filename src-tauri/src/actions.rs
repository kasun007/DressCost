//! Creating, changing and deleting records, with validation.

use crate::db::now;
use crate::error::{AppError, AppResult};
use crate::models::{ITEM_TYPES, MATERIAL_UNITS, SIZES};
use crate::validation::Validator;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

fn exists(db: &Connection, table: &str, id: i64) -> AppResult<bool> {
    Ok(db.query_row(&format!("SELECT 1 FROM {table} WHERE id = ?1"), [id], |_| Ok(())).optional()?.is_some())
}

fn ensure_exists(db: &Connection, table: &str, id: i64) -> AppResult<()> {
    if exists(db, table, id)? {
        Ok(())
    } else {
        Err(AppError::NotFound)
    }
}

// Workspaces ---------------------------------------------------------------

/// Create a workspace (no `id`) or update one. Returns its id.
pub fn save_workspace(db: &Connection, id: Option<i64>, input: &Value) -> AppResult<i64> {
    let mut v = Validator::new(input);
    let name = v.string("name", 255);
    let description = v.optional_string("description", 2000);
    v.finish()?;

    let time = now();
    match id {
        Some(id) => {
            ensure_exists(db, "workspaces", id)?;
            db.execute(
                "UPDATE workspaces SET name = ?1, description = ?2, updated_at = ?3 WHERE id = ?4",
                params![name, description, time, id],
            )?;
            Ok(id)
        }
        None => {
            db.execute(
                "INSERT INTO workspaces (name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
                params![name, description, time],
            )?;
            Ok(db.last_insert_rowid())
        }
    }
}

/// Delete a workspace with its projects and their items.
pub fn delete_workspace(db: &Connection, id: i64) -> AppResult<()> {
    ensure_exists(db, "workspaces", id)?;
    db.execute("DELETE FROM workspaces WHERE id = ?1", [id])?;
    Ok(())
}

// Projects -----------------------------------------------------------------

/// Create a project or update one, including moving it to another workspace.
pub fn save_project(db: &Connection, id: Option<i64>, input: &Value) -> AppResult<i64> {
    let mut v = Validator::new(input);
    let workspace_id = v.integer("workspace_id", 1, i64::MAX);
    let name = v.string("name", 255);
    let description = v.optional_string("description", 2000);
    if !v.has_error("workspace_id") && !exists(db, "workspaces", workspace_id)? {
        v.fail("workspace_id", "The selected workspace is invalid.");
    }
    v.finish()?;

    let time = now();
    match id {
        Some(id) => {
            ensure_exists(db, "projects", id)?;
            db.execute(
                "UPDATE projects SET workspace_id = ?1, name = ?2, description = ?3, updated_at = ?4 WHERE id = ?5",
                params![workspace_id, name, description, time, id],
            )?;
            Ok(id)
        }
        None => {
            db.execute(
                "INSERT INTO projects (workspace_id, name, description, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?4)",
                params![workspace_id, name, description, time],
            )?;
            Ok(db.last_insert_rowid())
        }
    }
}

/// Delete a project and its items.
pub fn delete_project(db: &Connection, id: i64) -> AppResult<()> {
    ensure_exists(db, "projects", id)?;
    db.execute("DELETE FROM projects WHERE id = ?1", [id])?;
    Ok(())
}

// Materials ----------------------------------------------------------------

pub fn save_material(db: &Connection, id: Option<i64>, input: &Value) -> AppResult<i64> {
    let mut v = Validator::new(input);
    let name = v.string("name", 255);
    let unit = v.one_of("unit", MATERIAL_UNITS);
    let unit_price = v.number("unit_price", 0.0, 99_999_999.99);

    let taken: Option<i64> = db
        .query_row("SELECT id FROM materials WHERE name = ?1 COLLATE NOCASE", [&name], |row| row.get(0))
        .optional()?;
    if taken.is_some() && taken != id {
        v.fail("name", "The name has already been taken.");
    }
    v.finish()?;

    let time = now();
    match id {
        Some(id) => {
            ensure_exists(db, "materials", id)?;
            db.execute(
                "UPDATE materials SET name = ?1, unit = ?2, unit_price = ?3, updated_at = ?4 WHERE id = ?5",
                params![name, unit, unit_price, time, id],
            )?;
            Ok(id)
        }
        None => {
            db.execute(
                "INSERT INTO materials (name, unit, unit_price, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
                params![name, unit, unit_price, time],
            )?;
            Ok(db.last_insert_rowid())
        }
    }
}

/// Delete a material that no item uses.
pub fn delete_material(db: &Connection, id: i64) -> AppResult<()> {
    ensure_exists(db, "materials", id)?;
    let used: i64 = db.query_row("SELECT COUNT(*) FROM item_material WHERE material_id = ?1", [id], |row| row.get(0))?;
    if used > 0 {
        return Err(AppError::Rule("This material is used by an item. Remove it from those items first.".into()));
    }
    db.execute("DELETE FROM materials WHERE id = ?1", [id])?;
    Ok(())
}

// Items --------------------------------------------------------------------

/// A validated item, ready to save.
struct ItemInput {
    name: String,
    item_type: String,
    profit_margin: f64,
    quantities: [i64; 4],
    materials: Vec<(i64, f64)>,
    costs: Vec<(String, f64)>,
    /// "piece" or "all": what the amounts are for.
    cost_basis: &'static str,
    /// A fixed selling price for one piece, instead of the margin.
    selling_price: Option<f64>,
}

fn validate_item(db: &Connection, input: &Value) -> AppResult<ItemInput> {
    let mut v = Validator::new(input);
    let name = v.string("name", 255);
    let item_type = v.one_of("type", ITEM_TYPES);
    // Priced by a margin, or at a fixed selling price for one piece.
    let fixed = input["pricing"].as_str() == Some("fixed");
    let selling_price = fixed.then(|| v.number("selling_price", 0.01, 99_999_999.99));
    let mut profit_margin = if fixed { 0.0 } else { v.number("profit_margin", 0.0, 999.99) };

    let mut quantities = [0; 4];
    for (slot, (size, _)) in quantities.iter_mut().zip(SIZES) {
        *slot = v.integer(&format!("quantity_{size}"), 0, 100_000);
    }
    if quantities.iter().sum::<i64>() < 1 {
        v.fail("quantity", "Enter how many pieces to make in at least one size.");
    }

    // Each material at most once, and only materials that exist.
    let mut materials: Vec<(i64, f64)> = Vec::new();
    for index in 0..v.len("materials") {
        let field = format!("materials.{index}.material_id");
        let material_id = v.integer(&field, 1, i64::MAX);
        let quantity = v.number(&format!("materials.{index}.quantity"), 0.0, 9_999_999.999);
        if !v.has_error(&format!("materials.{index}.quantity")) && quantity <= 0.0 {
            v.fail(&format!("materials.{index}.quantity"), "The quantity field must be greater than 0.");
        }
        if v.has_error(&field) {
            continue;
        }
        if !exists(db, "materials", material_id)? {
            v.fail(&field, "The selected material is invalid.");
        } else if materials.iter().any(|(id, _)| *id == material_id) {
            v.fail(&field, "The material field has a duplicate value.");
        }
        materials.push((material_id, quantity));
    }

    // Each costing type at most once, ignoring case.
    let mut costs: Vec<(String, f64)> = Vec::new();
    for index in 0..v.len("costs") {
        let field = format!("costs.{index}.name");
        let name = v.string(&field, 100);
        let amount = v.number(&format!("costs.{index}.amount"), 0.0, 99_999_999.99);
        if !name.is_empty() && costs.iter().any(|(known, _)| known.to_lowercase() == name.to_lowercase()) {
            v.fail(&field, "The costing type field has a duplicate value.");
        }
        costs.push((name, amount));
    }

    v.finish()?;
    // Amounts per piece unless the form says they are for all pieces.
    let cost_basis = if input["cost_basis"].as_str() == Some("all") { "all" } else { "piece" };

    // With a fixed price, keep the margin it gives too, for anything that
    // reads the margin (and DressCost on a Mac not yet updated).
    if let Some(price) = selling_price {
        let mut entered = 0.0;
        for (material_id, quantity) in &materials {
            let unit_price: f64 =
                db.query_row("SELECT unit_price FROM materials WHERE id = ?1", [material_id], |r| r.get(0)).unwrap_or(0.0);
            entered += quantity * unit_price;
        }
        entered += costs.iter().map(|(_, amount)| amount).sum::<f64>();
        let pieces = quantities.iter().sum::<i64>().max(1) as f64;
        let cost = crate::costing::round2(if cost_basis == "all" { entered / pieces } else { entered });
        if cost > 0.0 {
            profit_margin = crate::costing::round2((price / cost - 1.0) * 100.0).clamp(0.0, 999.99);
        }
    }

    Ok(ItemInput { name, item_type, profit_margin, quantities, materials, costs, cost_basis, selling_price })
}

/// Add an item to a project (no `item_id`) or update one, replacing its
/// materials and cost lines. An item keeps the date it was first saved.
pub fn save_item(db: &mut Connection, project_id: i64, item_id: Option<i64>, input: &Value) -> AppResult<i64> {
    ensure_exists(db, "projects", project_id)?;
    if let Some(id) = item_id {
        let belongs: Option<i64> = db
            .query_row("SELECT id FROM items WHERE id = ?1 AND project_id = ?2", [id, project_id], |row| row.get(0))
            .optional()?;
        belongs.ok_or(AppError::NotFound)?;
    }

    let item = validate_item(db, input)?;
    let [small, medium, large, xl] = item.quantities;
    let time = now();
    let tx = db.transaction()?;

    let id = match item_id {
        Some(id) => {
            tx.execute(
                "UPDATE items SET name = ?1, type = ?2, profit_margin = ?3, quantity_small = ?4, quantity_medium = ?5,
                 quantity_large = ?6, quantity_xl = ?7, updated_at = ?8, cost_basis = ?10, selling_price = ?11 WHERE id = ?9",
                params![item.name, item.item_type, item.profit_margin, small, medium, large, xl, time, id, item.cost_basis, item.selling_price],
            )?;
            tx.execute("DELETE FROM item_material WHERE item_id = ?1", [id])?;
            tx.execute("DELETE FROM item_costs WHERE item_id = ?1", [id])?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO items (project_id, name, type, profit_margin, quantity_small, quantity_medium,
                 quantity_large, quantity_xl, created_at, updated_at, cost_basis, selling_price)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, ?10, ?11)",
                params![project_id, item.name, item.item_type, item.profit_margin, small, medium, large, xl, time, item.cost_basis, item.selling_price],
            )?;
            tx.last_insert_rowid()
        }
    };

    for (material_id, quantity) in &item.materials {
        tx.execute(
            "INSERT INTO item_material (item_id, material_id, quantity) VALUES (?1, ?2, ?3)",
            params![id, material_id, quantity],
        )?;
    }
    for (name, amount) in &item.costs {
        tx.execute("INSERT INTO item_costs (item_id, name, amount) VALUES (?1, ?2, ?3)", params![id, name, amount])?;
    }
    tx.execute("UPDATE projects SET updated_at = ?1 WHERE id = ?2", params![time, project_id])?;
    tx.commit()?;

    Ok(id)
}

/// The margin to keep when someone who can't see margins saves an item: the
/// item's own margin when editing, otherwise that of the latest item with the
/// same name, otherwise 0.
/// The pricing an item keeps when someone who can't see prices saves it:
/// its own margin and fixed price, or for a new item those of the latest
/// item with the same name (or a 0% margin). Returned as (margin, price).
pub fn kept_pricing(db: &Connection, item_id: Option<i64>, name: &str) -> AppResult<(f64, Option<f64>)> {
    let row = |r: &rusqlite::Row| -> rusqlite::Result<(f64, Option<f64>)> { Ok((r.get(0)?, r.get(1)?)) };
    let kept = match item_id {
        Some(id) => {
            db.query_row("SELECT profit_margin, selling_price FROM items WHERE id = ?1", [id], row).optional()?
        }
        None => db
            .query_row(
                "SELECT profit_margin, selling_price FROM items WHERE name = ?1 COLLATE NOCASE
                 ORDER BY created_at DESC, id DESC LIMIT 1",
                [name.trim()],
                row,
            )
            .optional()?,
    };
    Ok(kept.unwrap_or((0.0, None)))
}

pub fn delete_item(db: &Connection, project_id: i64, item_id: i64) -> AppResult<()> {
    let deleted = db.execute("DELETE FROM items WHERE id = ?1 AND project_id = ?2", [item_id, project_id])?;
    if deleted == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

// Sales --------------------------------------------------------------------

/// Record pieces of an item sold on a day, by size (or change a recorded
/// sale). Returns the sale's id.
pub fn save_sale(db: &Connection, item_id: i64, sale_id: Option<i64>, input: &Value) -> AppResult<i64> {
    ensure_exists(db, "items", item_id)?;

    let mut v = Validator::new(input);
    let sold_on = v.string("sold_on", 10);
    if !v.has_error("sold_on") {
        match chrono::NaiveDate::parse_from_str(&sold_on, "%Y-%m-%d") {
            Err(_) => v.fail("sold_on", "Enter the date the pieces were sold."),
            Ok(date) if date > chrono::Local::now().date_naive() => v.fail("sold_on", "The date can't be in the future."),
            Ok(_) => {}
        }
    }
    // Either a total (`quantity_unsized`, no sizes) or pieces per size.
    let no_size = match &input["quantity_unsized"] {
        Value::Null => 0,
        Value::String(text) if text.trim().is_empty() => 0,
        _ => v.integer("quantity_unsized", 0, 100_000),
    };
    let mut quantities = [0; 4];
    for (slot, (size, _)) in quantities.iter_mut().zip(SIZES) {
        *slot = match &input[format!("quantity_{size}").as_str()] {
            Value::Null if no_size > 0 => 0,
            _ => v.integer(&format!("quantity_{size}"), 0, 100_000),
        };
    }
    if quantities.iter().sum::<i64>() + no_size < 1 {
        v.fail("quantity", "Enter how many pieces were sold.");
    }
    let note = v.optional_string("note", 255);
    v.finish()?;

    let [small, medium, large, xl] = quantities;
    let time = now();
    match sale_id {
        Some(id) => {
            let updated = db.execute(
                "UPDATE sales SET sold_on = ?1, quantity_small = ?2, quantity_medium = ?3, quantity_large = ?4,
                 quantity_xl = ?5, note = ?6, updated_at = ?7, quantity_unsized = ?10 WHERE id = ?8 AND item_id = ?9",
                params![sold_on, small, medium, large, xl, note, time, id, item_id, no_size],
            )?;
            if updated == 0 {
                return Err(AppError::NotFound);
            }
            Ok(id)
        }
        None => {
            db.execute(
                "INSERT INTO sales (item_id, sold_on, quantity_small, quantity_medium, quantity_large, quantity_xl,
                 note, created_at, updated_at, quantity_unsized) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
                params![item_id, sold_on, small, medium, large, xl, note, time, no_size],
            )?;
            Ok(db.last_insert_rowid())
        }
    }
}

pub fn delete_sale(db: &Connection, item_id: i64, sale_id: i64) -> AppResult<()> {
    let deleted = db.execute("DELETE FROM sales WHERE id = ?1 AND item_id = ?2", [sale_id, item_id])?;
    if deleted == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

// Settings -----------------------------------------------------------------

/// Change the currency all money is shown in (an ISO 4217 code such as LKR).
pub fn save_settings(db: &Connection, input: &Value) -> AppResult<()> {
    let mut v = Validator::new(input);
    let currency = v.string("currency", 3).to_uppercase();
    if !v.has_error("currency") && (currency.len() != 3 || !currency.chars().all(|c| c.is_ascii_alphabetic())) {
        v.fail("currency", "Enter a 3-letter currency code, such as LKR or USD.");
    }
    v.finish()?;

    db.execute(
        "INSERT INTO settings (key, value) VALUES ('currency', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [currency],
    )?;
    Ok(())
}

/// Delete every workspace, project, item and material (settings are kept).
pub fn erase_all(db: &mut Connection) -> AppResult<()> {
    let tx = db.transaction()?;
    tx.execute_batch("DELETE FROM workspaces; DELETE FROM materials;")?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use serde_json::json;

    fn setup() -> (Connection, i64, i64) {
        let db = open_in_memory();
        let workspace = save_workspace(&db, None, &json!({ "name": "2026 Fashion" })).unwrap();
        let project = save_project(&db, None, &json!({ "workspace_id": workspace, "name": "Summer" })).unwrap();
        let material =
            save_material(&db, None, &json!({ "name": "Linen", "unit": "metre", "unit_price": "1450" })).unwrap();
        (db, project, material)
    }

    fn dress(material: i64) -> Value {
        json!({
            "name": "Linen dress", "type": "dress", "profit_margin": 30,
            "quantity_small": 2, "quantity_medium": 0, "quantity_large": "", "quantity_xl": 1,
            "materials": [{ "material_id": material, "quantity": 2.5 }],
            "costs": [{ "name": "Labour", "amount": 1500 }],
        })
    }

    #[test]
    fn saves_and_replaces_an_items_lines() {
        let (mut db, project, material) = setup();
        let mut input = dress(material);
        input["quantity_large"] = json!(0);
        let id = save_item(&mut db, project, None, &input).unwrap();

        input["costs"] = json!([{ "name": "Overhead", "amount": 200 }, { "name": "Embroidery", "amount": 900 }]);
        save_item(&mut db, project, Some(id), &input).unwrap();

        let costs: i64 = db.query_row("SELECT COUNT(*) FROM item_costs WHERE item_id = ?1", [id], |r| r.get(0)).unwrap();
        assert_eq!(costs, 2);
    }

    #[test]
    fn rejects_an_item_with_no_pieces_or_duplicate_lines() {
        let (mut db, project, material) = setup();
        let mut input = dress(material);
        input["quantity_small"] = json!(0);
        input["quantity_large"] = json!(0);
        input["quantity_xl"] = json!(0);
        input["materials"] = json!([{ "material_id": material, "quantity": 1 }, { "material_id": material, "quantity": 2 }]);
        input["costs"] = json!([{ "name": "Labour", "amount": 1 }, { "name": "LABOUR", "amount": 2 }]);

        let Err(AppError::Validation(errors)) = save_item(&mut db, project, None, &input) else { panic!() };
        assert!(errors.contains_key("quantity"));
        assert!(errors.contains_key("materials.1.material_id"));
        assert!(errors.contains_key("costs.1.name"));
    }

    #[test]
    fn a_used_material_cannot_be_deleted() {
        let (mut db, project, material) = setup();
        let mut input = dress(material);
        input["quantity_large"] = json!(0);
        save_item(&mut db, project, None, &input).unwrap();

        assert!(matches!(delete_material(&db, material), Err(AppError::Rule(_))));
    }

    #[test]
    fn material_names_are_unique_ignoring_case() {
        let (db, _, _) = setup();
        let result = save_material(&db, None, &json!({ "name": "LINEN", "unit": "metre", "unit_price": 1 }));
        assert!(matches!(result, Err(AppError::Validation(e)) if e.contains_key("name")));
    }

    #[test]
    fn deleting_a_workspace_deletes_its_projects_and_items() {
        let (mut db, project, material) = setup();
        let mut input = dress(material);
        input["quantity_large"] = json!(0);
        save_item(&mut db, project, None, &input).unwrap();

        let workspace: i64 = db.query_row("SELECT workspace_id FROM projects", [], |r| r.get(0)).unwrap();
        delete_workspace(&db, workspace).unwrap();

        for table in ["projects", "items", "item_material", "item_costs"] {
            let count: i64 = db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap();
            assert_eq!(count, 0, "{table} should be empty");
        }
    }

    #[test]
    fn records_and_changes_sales() {
        let (mut db, project, material) = setup();
        let item = save_item(&mut db, project, None, &json!({
            "name": "Maxi frock", "type": "dress", "profit_margin": 60,
            "quantity_small": 0, "quantity_medium": 4, "quantity_large": 8, "quantity_xl": 5,
            "materials": [{ "material_id": material, "quantity": 2.5 }], "costs": [],
        }))
        .unwrap();

        let sale = save_sale(&db, item, None, &json!({
            "sold_on": "2026-11-30", "quantity_small": 0, "quantity_medium": 1, "quantity_large": 2, "quantity_xl": 0,
            "note": "Galle shop",
        }))
        .unwrap();
        save_sale(&db, item, Some(sale), &json!({
            "sold_on": "2026-12-01", "quantity_small": 0, "quantity_medium": 1, "quantity_large": 3, "quantity_xl": 0,
        }))
        .unwrap();
        let (date, large, note): (String, i64, Option<String>) = db
            .query_row("SELECT sold_on, quantity_large, note FROM sales WHERE id = ?1", [sale], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap();
        assert_eq!((date.as_str(), large, note), ("2026-12-01", 3, None));

        delete_sale(&db, item, sale).unwrap();
        assert!(matches!(delete_sale(&db, item, sale), Err(AppError::NotFound)));
    }

    #[test]
    fn a_sale_needs_a_past_date_and_some_pieces() {
        let (mut db, project, material) = setup();
        let item = save_item(&mut db, project, None, &json!({
            "name": "Maxi frock", "type": "dress", "profit_margin": 60,
            "quantity_small": 1, "quantity_medium": 0, "quantity_large": 0, "quantity_xl": 0,
            "materials": [{ "material_id": material, "quantity": 2.5 }], "costs": [],
        }))
        .unwrap();
        let tomorrow = (chrono::Local::now().date_naive() + chrono::Days::new(1)).format("%Y-%m-%d").to_string();

        let Err(AppError::Validation(errors)) = save_sale(&db, item, None, &json!({
            "sold_on": tomorrow, "quantity_small": 0, "quantity_medium": 0, "quantity_large": 0, "quantity_xl": 0,
        })) else {
            panic!("expected validation errors");
        };
        assert!(errors.contains_key("sold_on"));
        assert!(errors.contains_key("quantity"));
    }

    #[test]
    fn a_sale_can_be_a_total_without_sizes() {
        let (mut db, project, material) = setup();
        let item = save_item(&mut db, project, None, &json!({
            "name": "Crop top", "type": "top", "profit_margin": 60,
            "quantity_small": 15, "quantity_medium": 16, "quantity_large": 14, "quantity_xl": 0,
            "materials": [{ "material_id": material, "quantity": 1 }], "costs": [],
        }))
        .unwrap();
        let sale = save_sale(&db, item, None, &json!({ "sold_on": "2026-12-20", "quantity_unsized": 7 })).unwrap();
        let (sizes, no_size): (i64, i64) = db
            .query_row(
                "SELECT quantity_small + quantity_medium + quantity_large + quantity_xl, quantity_unsized FROM sales WHERE id = ?1",
                [sale],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((sizes, no_size), (0, 7));

        let item = &crate::models::workspaces(&db).unwrap()[0].projects[0].items[0];
        assert_eq!(crate::sales::Stock::of(item).left_total(), 38);
    }
}
