//! The data each screen shows, built from the database.
//!
//! Each function returns the props for one page of the frontend.

use crate::costing;
use crate::error::{AppError, AppResult};
use crate::models::{self, Item, Project, Workspace, ITEM_TYPES, MATERIAL_UNITS, SIZES};
use crate::report::{self, Filters};
use rusqlite::Connection;
use serde_json::{json, Value};

pub const DEFAULT_CURRENCY: &str = "LKR";

/// Values every page needs: the app name and the currency money is shown in.
pub fn app_info(db: &Connection) -> AppResult<Value> {
    Ok(json!({
        "name": "DressCost",
        "currency": models::setting(db, "currency")?.unwrap_or_else(|| DEFAULT_CURRENCY.to_string()),
    }))
}

fn categories(db: &Connection) -> AppResult<Vec<String>> {
    Ok(report::categories(&models::cost_types(db)?))
}

/// "2026 Fashion › Summer collection".
fn project_path(workspace: &Workspace, project: &Project) -> String {
    format!("{} › {}", workspace.name, project.name)
}

/// An item's full costing for display: materials, other costs, quantities by
/// size, and its cost per piece and for all pieces.
fn present_item(item: &Item) -> Value {
    let quantities: serde_json::Map<String, Value> =
        SIZES.iter().zip(item.quantities).map(|((key, _), quantity)| (key.to_string(), json!(quantity))).collect();

    json!({
        "id": item.id,
        "name": item.name,
        "type": item.item_type,
        "profit_margin": costing::margin(item),
        "pricing": if item.fixed_price.is_some() { "fixed" } else { "margin" },
        "saved_on": item.saved_on(),
        "quantities": quantities,
        "quantity": item.quantity(),
        "materials": item.materials.iter().map(|line| json!({
            "id": line.material.id,
            "name": line.material.name,
            "unit": line.material.unit,
            "unit_price": line.material.unit_price,
            "quantity": line.quantity,
            "cost": costing::round2(line.quantity * line.material.unit_price),
        })).collect::<Vec<_>>(),
        "costs": item.costs.iter().map(|cost| json!({ "id": cost.id, "name": cost.name, "amount": cost.amount })).collect::<Vec<_>>(),
        "cost": costing::per_piece(item),
        "all_pieces": costing::all_pieces(item),
        "cost_basis": if item.amounts_for_all { "all" } else { "piece" },
        "sales": item.sales.iter().map(|sale| json!({
            "id": sale.id,
            "sold_on": sale.sold_on,
            "quantities": SIZES.iter().zip(sale.quantities).map(|((key, _), q)| (key.to_string(), json!(q))).collect::<serde_json::Map<_, _>>(),
            "no_size": sale.no_size,
            "pieces": sale.pieces(),
            "note": sale.note,
            "recorded_at": sale.created_at,
        })).collect::<Vec<_>>(),
        "sold": SIZES.iter().enumerate().map(|(i, (key, _))| {
            (key.to_string(), json!(item.sales.iter().map(|sale| sale.quantities[i]).sum::<i64>()))
        }).collect::<serde_json::Map<_, _>>(),
        "sold_no_size": item.sales.iter().map(|sale| sale.no_size).sum::<i64>(),
        "sold_total": item.sales.iter().map(|sale| sale.pieces()).sum::<i64>(),
    })
}

/// An item's fields as the item form edits them.
fn item_form_data(item: &Item) -> Value {
    json!({
        "id": item.id,
        "name": item.name,
        "type": item.item_type,
        "profit_margin": item.profit_margin,
        "quantity_small": item.quantities[0],
        "quantity_medium": item.quantities[1],
        "quantity_large": item.quantities[2],
        "quantity_xl": item.quantities[3],
        "cost_basis": if item.amounts_for_all { "all" } else { "piece" },
        "pricing": if item.fixed_price.is_some() { "fixed" } else { "margin" },
        "selling_price": item.fixed_price,
        "materials": item.materials.iter().map(|line| json!({ "material_id": line.material.id, "quantity": line.quantity })).collect::<Vec<_>>(),
        "costs": item.costs.iter().map(|cost| json!({ "name": cost.name, "amount": cost.amount })).collect::<Vec<_>>(),
    })
}

pub fn dashboard(db: &Connection) -> AppResult<Value> {
    let workspaces = models::workspaces(db)?;
    let categories = categories(db)?;
    let data = report::build(&workspaces, &categories, &Filters::default());
    let pieces: i64 = workspaces.iter().flat_map(Workspace::items).map(Item::quantity).sum();

    let mut recent = data["projects"].as_array().cloned().unwrap_or_default();
    recent.sort_by(|a, b| b["last_saved_on"].as_str().cmp(&a["last_saved_on"].as_str()));
    recent.truncate(5);

    Ok(json!({
        "summary": {
            "workspaces_count": workspaces.len(),
            "projects_count": data["summary"]["projects_count"],
            "items_count": data["summary"]["items_count"],
            "pieces_count": pieces,
            "total_cost": data["summary"]["total_cost"],
        },
        "categories": data["categories"],
        "categoryNames": categories,
        "years": data["years"],
        "recentProjects": recent,
    }))
}

pub fn workspaces_index(db: &Connection) -> AppResult<Value> {
    let workspaces = models::workspaces(db)?;

    Ok(json!({
        "workspaces": workspaces.iter().map(|w| json!({
            "id": w.id,
            "name": w.name,
            "description": w.description,
            "projects_count": w.projects.len(),
            "items_count": w.items().count(),
        })).collect::<Vec<_>>(),
    }))
}

pub fn workspace_show(db: &Connection, id: i64) -> AppResult<Value> {
    let workspace = models::workspace(db, id)?;

    Ok(json!({
        "workspace": { "id": workspace.id, "name": workspace.name, "description": workspace.description },
        "projects": workspace.projects.iter().map(|p| json!({
            "id": p.id,
            "name": p.name,
            "description": p.description,
            "items_count": p.items.len(),
            "total_cost": costing::total(&p.items).total_cost,
            "pieces": p.items.iter().map(|item| item.quantity()).sum::<i64>(),
            "sold": p.items.iter().map(|item| crate::sales::Stock::of(item).sold_total()).sum::<i64>(),
        })).collect::<Vec<_>>(),
        "workspaceOptions": workspace_options(db)?,
    }))
}

fn workspace_options(db: &Connection) -> AppResult<Vec<Value>> {
    let mut statement = db.prepare("SELECT id, name FROM workspaces ORDER BY name COLLATE NOCASE, id")?;
    let rows = statement.query_map([], |row| Ok(json!({ "id": row.get::<_, i64>(0)?, "name": row.get::<_, String>(1)? })))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn project_show(db: &Connection, id: i64) -> AppResult<Value> {
    let (workspace, project) = models::project(db, id)?;

    Ok(json!({
        "project": { "id": project.id, "workspace_id": project.workspace_id, "name": project.name, "description": project.description },
        "workspace": { "id": workspace.id, "name": workspace.name },
        "items": project.items.iter().map(present_item).collect::<Vec<_>>(),
        "totalCost": costing::total(&project.items).total_cost,
        "workspaceOptions": workspace_options(db)?,
    }))
}

/// Props shared by the item create and edit forms.
fn item_form(db: &Connection, workspace: &Workspace, project: &Project) -> AppResult<Value> {
    Ok(json!({
        "project": { "id": project.id, "name": project.name },
        "workspace": { "id": workspace.id, "name": workspace.name },
        "materials": models::materials(db)?.iter().map(|m| json!({
            "id": m.id, "name": m.name, "unit": m.unit, "unit_price": m.unit_price,
        })).collect::<Vec<_>>(),
        "types": ITEM_TYPES,
        "costTypes": models::cost_types(db)?,
    }))
}

pub fn item_create(db: &Connection, project_id: i64) -> AppResult<Value> {
    let (workspace, project) = models::project(db, project_id)?;
    let mut props = item_form(db, &workspace, &project)?;
    props["savedItems"] = saved_items(db)?;
    Ok(props)
}

pub fn item_edit(db: &Connection, project_id: i64, item_id: i64) -> AppResult<Value> {
    let (workspace, project) = models::project(db, project_id)?;
    let item = project.items.iter().find(|item| item.id == item_id).ok_or(AppError::NotFound)?;
    let mut props = item_form(db, &workspace, &project)?;
    props["item"] = item_form_data(item);
    Ok(props)
}

/// Items saved before, one per name ignoring case (the most recently saved),
/// with their full costing so a new item can start as a copy.
fn saved_items(db: &Connection) -> AppResult<Value> {
    let workspaces = models::workspaces(db)?;
    let mut items: Vec<(&Item, String)> = workspaces
        .iter()
        .flat_map(|w| w.projects.iter().flat_map(move |p| p.items.iter().map(move |i| (i, project_path(w, p)))))
        .collect();
    items.sort_by(|(a, _), (b, _)| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));

    let mut seen = std::collections::HashSet::new();
    items.retain(|(item, _)| seen.insert(item.name.to_lowercase()));
    items.sort_by_key(|(item, _)| item.name.to_lowercase());

    Ok(Value::Array(
        items
            .into_iter()
            .map(|(item, path)| {
                let mut data = item_form_data(item);
                data["project"] = json!(path);
                data
            })
            .collect(),
    ))
}

pub fn materials_index(db: &Connection) -> AppResult<Value> {
    let mut statement = db.prepare(
        "SELECT m.id, m.name, m.unit, m.unit_price, COUNT(im.id)
         FROM materials m LEFT JOIN item_material im ON im.material_id = m.id
         GROUP BY m.id ORDER BY m.name COLLATE NOCASE",
    )?;
    let materials = statement
        .query_map([], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "name": row.get::<_, String>(1)?,
                "unit": row.get::<_, String>(2)?,
                "unit_price": row.get::<_, f64>(3)?,
                "items_count": row.get::<_, i64>(4)?,
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(json!({ "materials": materials, "units": MATERIAL_UNITS }))
}

pub fn reports(db: &Connection, filters: Filters) -> AppResult<Value> {
    let workspaces = models::workspaces(db)?;
    let filters = filters.cleaned();
    let mut report = report::build(&workspaces, &categories(db)?, &filters);
    report["sales"] = crate::sales::report(&workspaces, &filters, chrono::Local::now().date_naive());

    // Materials no item uses at all, whatever the filters.
    let used: std::collections::HashSet<i64> =
        workspaces.iter().flat_map(Workspace::items).flat_map(|i| i.materials.iter().map(|l| l.material.id)).collect();
    report["unused_materials"] = models::materials(db)?
        .into_iter()
        .filter(|m| !used.contains(&m.id))
        .map(|m| json!({ "id": m.id, "name": m.name, "unit": m.unit, "unit_price": m.unit_price }))
        .collect();
    Ok(report)
}

pub const COMPARE_KINDS: [&str; 3] = ["workspace", "project", "item"];

/// Compare two workspaces, two projects or two items side by side. With
/// nothing chosen, the first two of that kind are compared.
pub fn compare(db: &Connection, kind: Option<String>, a: Option<i64>, b: Option<i64>) -> AppResult<Value> {
    let kind = kind.filter(|k| COMPARE_KINDS.contains(&k.as_str())).unwrap_or_else(|| "project".into());
    let workspaces = models::workspaces(db)?;
    let categories = categories(db)?;

    // What can be compared: id, full name for choosing, short label, detail line, items.
    let mut choices: Vec<(i64, String, String, Option<String>, Vec<&Item>)> = Vec::new();
    for workspace in &workspaces {
        if kind == "workspace" {
            choices.push((workspace.id, workspace.name.clone(), workspace.name.clone(), None, workspace.items().collect()));
            continue;
        }
        for project in &workspace.projects {
            let path = project_path(workspace, project);
            if kind == "project" {
                choices.push((project.id, path, project.name.clone(), Some(workspace.name.clone()), project.items.iter().collect()));
                continue;
            }
            for item in &project.items {
                let saved_on = chrono::NaiveDate::parse_from_str(item.saved_on(), "%Y-%m-%d")
                    .map(|d| d.format("%-d %b %Y").to_string())
                    .unwrap_or_else(|_| item.saved_on().to_string());
                choices.push((
                    item.id,
                    format!("{} ({path}, {saved_on})", item.name),
                    item.name.clone(),
                    Some(format!("{path}, saved {saved_on}")),
                    vec![item],
                ));
            }
        }
    }

    let side = |chosen: Option<i64>, fallback: usize| -> AppResult<Value> {
        let choice = match chosen {
            Some(id) => choices.iter().find(|c| c.0 == id).ok_or_else(|| {
                AppError::Rule("Choose one of your own workspaces, projects or items.".into())
            })?,
            None => match choices.get(fallback) {
                Some(choice) => choice,
                None => return Ok(Value::Null),
            },
        };
        let mut data = report::totals_for(&choice.4, &categories);
        data["id"] = json!(choice.0);
        data["name"] = json!(choice.2);
        data["detail"] = json!(choice.3);
        Ok(data)
    };

    Ok(json!({
        "kind": kind,
        "options": choices.iter().map(|c| json!({ "id": c.0, "name": c.1 })).collect::<Vec<_>>(),
        "categories": categories,
        "a": side(a, 0)?,
        "b": side(b, 1)?,
    }))
}

pub fn settings(db: &Connection) -> AppResult<Value> {
    let count = |table: &str| -> AppResult<i64> {
        Ok(db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0))?)
    };

    Ok(json!({
        "currency": app_info(db)?["currency"],
        "counts": {
            "workspaces": count("workspaces")?,
            "projects": count("projects")?,
            "items": count("items")?,
            "materials": count("materials")?,
        },
    }))
}
