//! The costing records and how they are read from the database.

use rusqlite::{params, Connection};
use std::collections::HashMap;

/// What an item can be.
pub const ITEM_TYPES: &[&str] = &["dress", "top", "skirt", "trousers", "accessory", "other"];

/// The units a material is bought in.
pub const MATERIAL_UNITS: &[&str] = &["metre", "yard", "piece", "roll", "kg"];

/// The sizes an item is made in, as (key, label). Every size costs the same per piece.
pub const SIZES: [(&str, &str); 4] = [("small", "Small"), ("medium", "Medium"), ("large", "Large"), ("xl", "XL")];

/// Costing types offered even before the user has entered any.
pub const DEFAULT_COST_TYPES: [&str; 2] = ["Labour", "Overhead"];

#[derive(Debug, Clone)]
pub struct Material {
    pub id: i64,
    pub name: String,
    pub unit: String,
    pub unit_price: f64,
}

/// A material used by an item, with the quantity for one piece.
#[derive(Debug, Clone)]
pub struct MaterialLine {
    pub material: Material,
    pub quantity: f64,
}

/// A non-material cost on an item, such as labour or embroidery.
#[derive(Debug, Clone)]
pub struct CostLine {
    pub id: i64,
    pub name: String,
    pub amount: f64,
}

/// Pieces of an item sold on a day, recorded by hand.
#[derive(Debug, Clone)]
pub struct Sale {
    pub id: i64,
    /// "YYYY-MM-DD".
    pub sold_on: String,
    /// Pieces sold per size, in the order of `SIZES`.
    pub quantities: [i64; 4],
    /// Pieces sold without a size (a sale entered as a total).
    pub no_size: i64,
    pub note: Option<String>,
    /// When it was recorded ("YYYY-MM-DD HH:MM:SS").
    pub created_at: String,
}

impl Sale {
    pub fn pieces(&self) -> i64 {
        self.quantities.iter().sum::<i64>() + self.no_size
    }
}

#[derive(Debug, Clone)]
pub struct Item {
    pub id: i64,
    pub project_id: i64,
    pub name: String,
    pub item_type: String,
    pub profit_margin: f64,
    /// Pieces to make per size, in the order of `SIZES`.
    pub quantities: [i64; 4],
    /// When the item was saved ("YYYY-MM-DD HH:MM:SS"); dates its costs.
    pub created_at: String,
    /// Sorted by material name.
    pub materials: Vec<MaterialLine>,
    /// In the order they were entered.
    pub costs: Vec<CostLine>,
    /// Newest first.
    pub sales: Vec<Sale>,
    /// Whether material quantities and cost amounts are for all the pieces
    /// together (as in a budget sheet) rather than for one piece.
    pub amounts_for_all: bool,
    /// A fixed selling price for one piece; when set, the profit margin is
    /// worked out from it instead of setting the price.
    pub fixed_price: Option<f64>,
}

impl Item {
    /// The total number of pieces to make, across all sizes.
    pub fn quantity(&self) -> i64 {
        self.quantities.iter().sum()
    }

    /// The date the item was saved, "YYYY-MM-DD".
    pub fn saved_on(&self) -> &str {
        &self.created_at[..10]
    }

    pub fn saved_year(&self) -> &str {
        &self.created_at[..4]
    }
}

#[derive(Debug, Clone)]
pub struct Project {
    pub id: i64,
    pub workspace_id: i64,
    pub name: String,
    pub description: Option<String>,
    /// Newest first.
    pub items: Vec<Item>,
}

#[derive(Debug, Clone)]
pub struct Workspace {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    /// Sorted by name.
    pub projects: Vec<Project>,
}

impl Workspace {
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.projects.iter().flat_map(|project| project.items.iter())
    }
}

/// Every material, sorted by name.
pub fn materials(db: &Connection) -> rusqlite::Result<Vec<Material>> {
    let mut statement =
        db.prepare("SELECT id, name, unit, unit_price FROM materials ORDER BY name COLLATE NOCASE")?;
    let rows = statement.query_map([], |row| {
        Ok(Material { id: row.get(0)?, name: row.get(1)?, unit: row.get(2)?, unit_price: row.get(3)? })
    })?;
    rows.collect()
}

/// Every workspace with its projects and their items, fully loaded for costing.
pub fn workspaces(db: &Connection) -> rusqlite::Result<Vec<Workspace>> {
    let items = items(db, None)?;
    let mut items_by_project: HashMap<i64, Vec<Item>> = HashMap::new();
    for item in items {
        items_by_project.entry(item.project_id).or_default().push(item);
    }

    let mut statement = db.prepare(
        "SELECT id, workspace_id, name, description FROM projects ORDER BY name COLLATE NOCASE, id",
    )?;
    let projects = statement
        .query_map([], |row| {
            Ok(Project {
                id: row.get(0)?,
                workspace_id: row.get(1)?,
                name: row.get(2)?,
                description: row.get(3)?,
                items: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut projects_by_workspace: HashMap<i64, Vec<Project>> = HashMap::new();
    for mut project in projects {
        project.items = items_by_project.remove(&project.id).unwrap_or_default();
        projects_by_workspace.entry(project.workspace_id).or_default().push(project);
    }

    let mut statement =
        db.prepare("SELECT id, name, description FROM workspaces ORDER BY name COLLATE NOCASE, id")?;
    let workspaces = statement
        .query_map([], |row| {
            Ok(Workspace { id: row.get(0)?, name: row.get(1)?, description: row.get(2)?, projects: Vec::new() })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(workspaces
        .into_iter()
        .map(|mut workspace| {
            workspace.projects = projects_by_workspace.remove(&workspace.id).unwrap_or_default();
            workspace
        })
        .collect())
}

/// One workspace with its projects and items.
pub fn workspace(db: &Connection, id: i64) -> rusqlite::Result<Workspace> {
    workspaces(db)?
        .into_iter()
        .find(|workspace| workspace.id == id)
        .ok_or(rusqlite::Error::QueryReturnedNoRows)
}

/// One project with its items, and the workspace it belongs to (without projects).
pub fn project(db: &Connection, id: i64) -> rusqlite::Result<(Workspace, Project)> {
    let (workspace_id, name, description): (i64, String, Option<String>) = db.query_row(
        "SELECT workspace_id, name, description FROM projects WHERE id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let workspace = db.query_row("SELECT id, name, description FROM workspaces WHERE id = ?1", [workspace_id], |row| {
        Ok(Workspace { id: row.get(0)?, name: row.get(1)?, description: row.get(2)?, projects: Vec::new() })
    })?;
    let items = items(db, Some(id))?;

    Ok((workspace, Project { id, workspace_id, name, description, items }))
}

/// Items with their materials and costs, newest first; optionally only one project's.
pub fn items(db: &Connection, project_id: Option<i64>) -> rusqlite::Result<Vec<Item>> {
    let mut statement = db.prepare(
        "SELECT id, project_id, name, type, profit_margin,
                quantity_small, quantity_medium, quantity_large, quantity_xl, created_at, cost_basis, selling_price
         FROM items
         WHERE ?1 IS NULL OR project_id = ?1
         ORDER BY created_at DESC, name COLLATE NOCASE, id",
    )?;
    let mut items = statement
        .query_map(params![project_id], |row| {
            Ok(Item {
                id: row.get(0)?,
                project_id: row.get(1)?,
                name: row.get(2)?,
                item_type: row.get(3)?,
                profit_margin: row.get(4)?,
                quantities: [row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?],
                created_at: row.get(9)?,
                materials: Vec::new(),
                costs: Vec::new(),
                sales: Vec::new(),
                amounts_for_all: row.get::<_, Option<String>>(10)?.as_deref() == Some("all"),
                fixed_price: row.get(11)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut lines: HashMap<i64, Vec<MaterialLine>> = HashMap::new();
    let mut statement = db.prepare(
        "SELECT im.item_id, m.id, m.name, m.unit, m.unit_price, im.quantity
         FROM item_material im JOIN materials m ON m.id = im.material_id
         ORDER BY m.name COLLATE NOCASE",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            MaterialLine {
                material: Material { id: row.get(1)?, name: row.get(2)?, unit: row.get(3)?, unit_price: row.get(4)? },
                quantity: row.get(5)?,
            },
        ))
    })?;
    for row in rows {
        let (item_id, line) = row?;
        lines.entry(item_id).or_default().push(line);
    }

    let mut costs: HashMap<i64, Vec<CostLine>> = HashMap::new();
    let mut statement = db.prepare("SELECT item_id, id, name, amount FROM item_costs ORDER BY id")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, i64>(0)?, CostLine { id: row.get(1)?, name: row.get(2)?, amount: row.get(3)? }))
    })?;
    for row in rows {
        let (item_id, line) = row?;
        costs.entry(item_id).or_default().push(line);
    }

    let mut sales: HashMap<i64, Vec<Sale>> = HashMap::new();
    let mut statement = db.prepare(
        "SELECT item_id, id, sold_on, quantity_small, quantity_medium, quantity_large, quantity_xl, note, created_at,
         COALESCE(quantity_unsized, 0) FROM sales ORDER BY sold_on DESC, id DESC",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            Sale {
                id: row.get(1)?,
                sold_on: row.get(2)?,
                quantities: [row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?],
                no_size: row.get(9)?,
                note: row.get(7)?,
                created_at: row.get(8)?,
            },
        ))
    })?;
    for row in rows {
        let (item_id, sale) = row?;
        sales.entry(item_id).or_default().push(sale);
    }

    for item in &mut items {
        item.materials = lines.remove(&item.id).unwrap_or_default();
        item.costs = costs.remove(&item.id).unwrap_or_default();
        item.sales = sales.remove(&item.id).unwrap_or_default();
    }

    Ok(items)
}

/// Labour and Overhead plus every costing type used before, without
/// duplicates that differ only in case.
pub fn cost_types(db: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut statement = db.prepare("SELECT DISTINCT name FROM item_costs ORDER BY name COLLATE NOCASE")?;
    let used = statement.query_map([], |row| row.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;

    let mut types: Vec<String> = Vec::new();
    for name in DEFAULT_COST_TYPES.iter().map(|name| name.to_string()).chain(used) {
        if !types.iter().any(|known| known.to_lowercase() == name.to_lowercase()) {
            types.push(name);
        }
    }

    Ok(types)
}

/// A setting's value, if it has been set.
pub fn setting(db: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    match db.query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| row.get(0)) {
        Ok(value) => Ok(Some(value)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(error) => Err(error),
    }
}
