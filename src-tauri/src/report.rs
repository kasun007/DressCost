//! The cost report: workspaces, projects and items split into costing categories.
//!
//! A category is either "Materials" (all material costs of an item) or the
//! costing type of a cost line, such as "Labour". Each item contributes one
//! entry per category for all of its pieces, dated by when it was saved.
//!
//! The report looks at one level at a time: with no focus it is split by
//! workspace; focused on a workspace it is split by its projects; focused on
//! a project it shows its items.

use crate::costing::{self, round2, round3};
use crate::insights;
use crate::models::{Item, Project, Workspace};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const MATERIALS: &str = "Materials";

/// Optional report filters; anything left out means "all".
#[derive(Debug, Default, Clone, Deserialize)]
pub struct Filters {
    pub workspace_id: Option<i64>,
    pub project_id: Option<i64>,
    pub cost_type: Option<String>,
    /// Inclusive dates, "YYYY-MM-DD".
    pub from: Option<String>,
    pub to: Option<String>,
}

impl Filters {
    /// Drop empty or malformed values, so they mean "all".
    pub fn cleaned(self) -> Self {
        let date = |value: Option<String>| {
            value.filter(|v| chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").is_ok())
        };
        let mut filters = Filters {
            workspace_id: self.workspace_id,
            project_id: self.project_id,
            cost_type: self.cost_type.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()),
            from: date(self.from),
            to: date(self.to),
        };
        if let (Some(from), Some(to)) = (&filters.from, &filters.to) {
            if to < from {
                filters.to = None;
            }
        }
        filters
    }
}

/// One costing category's amount for one item, for all its pieces.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub item_id: i64,
    pub project_id: i64,
    /// The item's pieces, so periods can work out a cost per piece.
    pub pieces: i64,
    pub year: String,
    /// "YYYY-MM".
    pub month: String,
    pub category: String,
    pub amount: f64,
}

/// Every costing category in a fixed order: Materials first, then costing types.
pub fn categories(cost_types: &[String]) -> Vec<String> {
    std::iter::once(MATERIALS.to_string()).chain(cost_types.iter().cloned()).collect()
}

/// The full report for the reports page (and the dashboard).
pub fn build<'a>(workspaces: &'a [Workspace], categories: &[String], filters: &Filters) -> Value {
    let projects: Vec<&Project> = workspaces.iter().flat_map(|w| w.projects.iter()).collect();
    let type_filter = filters.cost_type.as_deref().map(|t| canonical(t, categories));
    let type_filtered = type_filter.is_some();

    // A chosen project wins over a chosen workspace.
    let project = filters.project_id.and_then(|id| projects.iter().copied().find(|p| p.id == id));
    let workspace_id = project.map(|p| p.workspace_id).or(filters.workspace_id);
    let workspace = workspace_id.and_then(|id| workspaces.iter().find(|w| w.id == id));

    let project_ids: Option<Vec<i64>> = match (project, workspace) {
        (Some(p), _) => Some(vec![p.id]),
        (None, Some(w)) => Some(w.projects.iter().map(|p| p.id).collect()),
        _ => None,
    };

    let items: Vec<&Item> = projects
        .iter()
        .flat_map(|p| p.items.iter())
        .filter(|item| matches(item, filters, project_ids.as_deref()))
        .collect();

    let entries: Vec<Entry> = entries_for(&items, categories)
        .into_iter()
        .filter(|entry| type_filter.as_ref().is_none_or(|t| &entry.category == t))
        .collect();

    let nodes: Vec<Value> = match (project, workspace) {
        (Some(p), _) => vec![project_node(p, &items, &entries, type_filtered)],
        (None, Some(w)) => w.projects.iter().map(|p| project_node(p, &items, &entries, type_filtered)).collect(),
        _ => workspaces.iter().map(|w| workspace_node(w, &items, &entries, type_filtered)).collect(),
    };
    let nodes: Vec<Value> = nodes.into_iter().filter(|node| node["items_count"].as_u64() > Some(0)).collect();

    let workspace_name = |p: &Project| {
        workspaces.iter().find(|w| w.id == p.workspace_id).map(|w| w.name.as_str()).unwrap_or_default().to_string()
    };
    let full_name = |p: &Project| format!("{} › {}", workspace_name(p), p.name);

    let mut projects_with_items: Vec<i64> = items.iter().map(|i| i.project_id).collect();
    projects_with_items.sort_unstable();
    projects_with_items.dedup();

    let project_rows: Vec<Value> = projects
        .iter()
        .map(|p| {
            let project_items: Vec<&Item> = items.iter().copied().filter(|i| i.project_id == p.id).collect();
            let project_entries: Vec<Entry> = entries.iter().filter(|e| e.project_id == p.id).cloned().collect();
            project_breakdown(p.id, &full_name(p), &project_items, &project_entries, type_filtered)
        })
        .filter(|row| row["items_count"].as_u64() > Some(0))
        .collect();

    let show_materials = type_filter.as_deref().is_none_or(|t| t == MATERIALS);
    let project_names: HashMap<i64, String> = projects.iter().map(|p| (p.id, full_name(p))).collect();

    // The rows at this level, for profit, material share and sizes.
    let in_view: HashSet<i64> = items.iter().map(|i| i.id).collect();
    let pick = |list: &'a [Item]| -> Vec<&'a Item> { list.iter().filter(|i| in_view.contains(&i.id)).collect() };
    let units: Vec<insights::Unit> = match (project, workspace) {
        (Some(p), _) => pick(&p.items)
            .into_iter()
            .map(|i| insights::Unit { kind: "item", id: i.id, name: i.name.clone(), items: vec![i] })
            .collect(),
        (None, Some(w)) => w
            .projects
            .iter()
            .map(|p| insights::Unit { kind: "project", id: p.id, name: p.name.clone(), items: pick(&p.items) })
            .collect(),
        _ => workspaces
            .iter()
            .map(|w| insights::Unit {
                kind: "workspace",
                id: w.id,
                name: w.name.clone(),
                items: w.projects.iter().flat_map(|p| pick(&p.items)).collect(),
            })
            .collect(),
    };
    let units: Vec<insights::Unit> = units.into_iter().filter(|u| !u.items.is_empty()).collect();

    let mut summary = totals(&items, &entries, type_filtered);
    summary["projects_count"] = json!(projects_with_items.len());
    summary["pieces"] = json!(if type_filtered {
        distinct_pieces(&entries)
    } else {
        items.iter().map(|i| i.quantity()).sum::<i64>()
    });

    json!({
        "filters": {
            "workspace_id": filters.workspace_id,
            "project_id": filters.project_id,
            "cost_type": filters.cost_type,
            "from": filters.from,
            "to": filters.to,
        },
        "options": {
            "workspaces": workspaces.iter().map(|w| json!({ "id": w.id, "name": w.name })).collect::<Vec<_>>(),
            "projects": projects.iter().map(|p| json!({
                "id": p.id,
                "name": full_name(p),
                "short_name": p.name,
                "workspace_id": p.workspace_id,
            })).collect::<Vec<_>>(),
            "categories": categories,
        },
        "scope": scope(workspace, project),
        "summary": summary,
        "categories": totals_by_category(&entries),
        "tree": nodes,
        "projects": project_rows,
        "years": totals_by_year(&entries),
        "months": insights::months(&entries),
        "quarters": insights::quarters(&entries),
        "materials": if show_materials { material_usage(&items, &project_names) } else { json!([]) },
        "profit": insights::profit(&units, &items, &project_names),
        "production": insights::production(&units, &items, &entries, &project_names),
    })
}

/// Item count, total cost and costs by category for any set of items.
/// Used to compare workspaces, projects or items side by side.
pub fn totals_for(items: &[&Item], categories: &[String]) -> Value {
    let entries = entries_for(items, categories);

    json!({
        "items_count": items.len(),
        "total_cost": sum(&entries),
        "categories": totals_by_category(&entries),
    })
}

fn scope(workspace: Option<&Workspace>, project: Option<&Project>) -> Value {
    let Some(workspace) = workspace else {
        return Value::Null;
    };

    let mut path = vec![json!({ "kind": "workspace", "id": workspace.id, "name": workspace.name })];
    if let Some(project) = project {
        path.push(json!({ "kind": "project", "id": project.id, "name": project.name }));
    }

    json!({
        "kind": if project.is_some() { "project" } else { "workspace" },
        "name": project.map_or(&workspace.name, |p| &p.name),
        "path": path,
    })
}

fn matches(item: &Item, filters: &Filters, project_ids: Option<&[i64]>) -> bool {
    let saved_on = item.saved_on();

    project_ids.is_none_or(|ids| ids.contains(&item.project_id))
        && filters.from.as_deref().is_none_or(|from| saved_on >= from)
        && filters.to.as_deref().is_none_or(|to| saved_on <= to)
}

/// Match a costing type to its known spelling, ignoring case.
fn canonical(name: &str, categories: &[String]) -> String {
    let lower = name.to_lowercase();
    categories.iter().find(|c| c.to_lowercase() == lower).cloned().unwrap_or_else(|| name.to_string())
}

fn entries_for(items: &[&Item], categories: &[String]) -> Vec<Entry> {
    items.iter().flat_map(|item| entries(item, categories)).collect()
}

/// One entry per costing category of the item, for all of its pieces.
fn entries(item: &Item, categories: &[String]) -> Vec<Entry> {
    let entry = |category: String, amount: f64| Entry {
        item_id: item.id,
        project_id: item.project_id,
        pieces: item.quantity(),
        year: item.saved_year().to_string(),
        month: item.saved_on()[..7].to_string(),
        category,
        amount,
    };

    let mut entries = Vec::new();
    let material_cost = costing::all_pieces(item).material_cost;
    if material_cost > 0.0 {
        entries.push(entry(MATERIALS.to_string(), round2(material_cost)));
    }
    for cost in &item.costs {
        entries.push(entry(canonical(&cost.name, categories), round2(cost.amount * costing::to_all(item))));
    }

    entries
}

pub(crate) fn sum(entries: &[Entry]) -> f64 {
    round2(entries.iter().map(|e| e.amount).sum())
}

pub(crate) fn distinct_items(entries: &[Entry]) -> usize {
    let mut ids: Vec<i64> = entries.iter().map(|e| e.item_id).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.len()
}

/// The pieces of the distinct items behind some entries.
pub(crate) fn distinct_pieces(entries: &[Entry]) -> i64 {
    let mut seen = std::collections::BTreeSet::new();
    entries.iter().filter(|e| seen.insert(e.item_id)).map(|e| e.pieces).sum()
}

/// Item count, pieces, total cost and cost per piece of a group of entries.
pub(crate) fn period_totals(entries: &[Entry]) -> Value {
    let pieces = distinct_pieces(entries);
    let total = sum(entries);
    json!({
        "items_count": distinct_items(entries),
        "pieces": pieces,
        "total_cost": total,
        "cost_per_piece": if pieces > 0 { json!(round2(total / pieces as f64)) } else { Value::Null },
    })
}

/// Totals for a set of items. Selling price and profit only make sense
/// across all categories, so they are null when filtering by costing type.
fn totals(items: &[&Item], entries: &[Entry], type_filtered: bool) -> Value {
    if type_filtered {
        return json!({
            "items_count": distinct_items(entries),
            "total_cost": sum(entries),
            "selling_price": null,
            "profit": null,
        });
    }

    let breakdown = costing::total(items.iter().copied());
    json!({
        "items_count": items.len(),
        "total_cost": breakdown.total_cost,
        "selling_price": breakdown.selling_price,
        "profit": breakdown.profit,
    })
}

/// Each category's total, largest first.
pub(crate) fn totals_by_category(entries: &[Entry]) -> Value {
    let mut totals: Vec<(String, f64)> = Vec::new();
    for entry in entries {
        match totals.iter_mut().find(|(name, _)| name == &entry.category) {
            Some((_, amount)) => *amount += entry.amount,
            None => totals.push((entry.category.clone(), entry.amount)),
        }
    }
    totals.sort_by(|a, b| b.1.total_cmp(&a.1));

    Value::Array(totals.into_iter().map(|(name, amount)| json!({ "name": name, "amount": round2(amount) })).collect())
}

fn node_totals(entries: &[Entry], items: &[&Item], type_filtered: bool) -> Value {
    json!({
        "items_count": if type_filtered { distinct_items(entries) } else { items.len() },
        "total_cost": sum(entries),
        "categories": totals_by_category(entries),
    })
}

/// A workspace with its projects, costs rolled up.
fn workspace_node(workspace: &Workspace, items: &[&Item], entries: &[Entry], type_filtered: bool) -> Value {
    let ids: Vec<i64> = workspace.projects.iter().map(|p| p.id).collect();
    let ws_items: Vec<&Item> = items.iter().copied().filter(|i| ids.contains(&i.project_id)).collect();
    let ws_entries: Vec<Entry> = entries.iter().filter(|e| ids.contains(&e.project_id)).cloned().collect();

    let mut node = node_totals(&ws_entries, &ws_items, type_filtered);
    node["kind"] = json!("workspace");
    node["id"] = json!(workspace.id);
    node["name"] = json!(workspace.name);
    node["children"] = Value::Array(
        workspace
            .projects
            .iter()
            .map(|p| project_node(p, items, entries, type_filtered))
            .filter(|n| n["items_count"].as_u64() > Some(0))
            .collect(),
    );
    node["items"] = json!([]);
    node
}

/// A project with its items.
fn project_node(project: &Project, items: &[&Item], entries: &[Entry], type_filtered: bool) -> Value {
    let p_items: Vec<&Item> = items.iter().copied().filter(|i| i.project_id == project.id).collect();
    let p_entries: Vec<Entry> = entries.iter().filter(|e| e.project_id == project.id).cloned().collect();

    let mut node = node_totals(&p_entries, &p_items, type_filtered);
    node["kind"] = json!("project");
    node["id"] = json!(project.id);
    node["name"] = json!(project.name);
    node["children"] = json!([]);
    node["items"] = item_rows(&p_items, &p_entries);
    node
}

fn project_breakdown(id: i64, name: &str, items: &[&Item], entries: &[Entry], type_filtered: bool) -> Value {
    let mut row = totals(items, entries, type_filtered);
    row["id"] = json!(id);
    row["name"] = json!(name);
    row["last_saved_on"] = json!(items.iter().map(|i| i.saved_on()).max());
    row["categories"] = totals_by_category(entries);
    row["items"] = item_rows(items, entries);
    row
}

/// Items with their cost in this view (only the filtered costing type, if any), newest first.
fn item_rows(items: &[&Item], entries: &[Entry]) -> Value {
    let mut item_totals: BTreeMap<i64, f64> = BTreeMap::new();
    for entry in entries {
        *item_totals.entry(entry.item_id).or_default() += entry.amount;
    }

    let mut rows: Vec<&&Item> = items.iter().filter(|i| item_totals.contains_key(&i.id)).collect();
    rows.sort_by(|a, b| b.created_at.cmp(&a.created_at));

    Value::Array(
        rows.into_iter()
            .map(|item| {
                json!({
                    "id": item.id,
                    "name": item.name,
                    "type": item.item_type,
                    "saved_on": item.saved_on(),
                    "total_cost": round2(item_totals[&item.id]),
                })
            })
            .collect(),
    )
}

/// Item count and total cost per year the items were saved, oldest first.
fn totals_by_year(entries: &[Entry]) -> Value {
    let mut years: BTreeMap<&str, Vec<Entry>> = BTreeMap::new();
    for entry in entries {
        years.entry(&entry.year).or_default().push(entry.clone());
    }

    Value::Array(
        years
            .into_iter()
            .map(|(year, group)| {
                let mut row = period_totals(&group);
                row["year"] = json!(year);
                row
            })
            .collect(),
    )
}

/// How much of each material the items use (for all their pieces), most
/// expensive first, with each one's share of the material spend. `selling` is
/// what the material adds to the selling prices (its cost with each item's
/// margin), and `projects` splits both by project, so the page can work out
/// what a price change would do.
fn material_usage(items: &[&Item], project_names: &HashMap<i64, String>) -> Value {
    struct Usage<'a> {
        material: &'a crate::models::Material,
        quantity: f64,
        cost: f64,
        selling: f64,
        projects: Vec<(i64, f64, f64)>,
    }

    let mut usage: Vec<Usage> = Vec::new();
    for item in items {
        let pieces = costing::to_all(item);
        let markup = costing::markup(item);
        for line in &item.materials {
            let cost = line.quantity * line.material.unit_price * pieces;
            let index = match usage.iter().position(|u| u.material.id == line.material.id) {
                Some(index) => index,
                None => {
                    usage.push(Usage { material: &line.material, quantity: 0.0, cost: 0.0, selling: 0.0, projects: vec![] });
                    usage.len() - 1
                }
            };
            let entry = &mut usage[index];
            entry.quantity += line.quantity * pieces;
            entry.cost += cost;
            entry.selling += cost * markup;
            match entry.projects.iter_mut().find(|(id, _, _)| *id == item.project_id) {
                Some((_, c, s)) => {
                    *c += cost;
                    *s += cost * markup;
                }
                None => entry.projects.push((item.project_id, cost, cost * markup)),
            }
        }
    }

    let spend: f64 = usage.iter().map(|u| u.cost).sum();
    usage.sort_by(|a, b| b.cost.total_cmp(&a.cost));

    Value::Array(
        usage
            .into_iter()
            .map(|mut u| {
                u.projects.sort_by(|a, b| b.1.total_cmp(&a.1));
                json!({
                    "id": u.material.id,
                    "name": u.material.name,
                    "unit": u.material.unit,
                    "unit_price": u.material.unit_price,
                    "quantity": round3(u.quantity),
                    "cost": round2(u.cost),
                    "selling": round2(u.selling),
                    "share": if spend > 0.0 { round1(u.cost / spend * 100.0) } else { 0.0 },
                    "projects": u.projects.iter().map(|(id, cost, selling)| json!({
                        "id": id,
                        "name": project_names.get(id).cloned().unwrap_or_default(),
                        "cost": round2(*cost),
                        "selling": round2(*selling),
                    })).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// A percentage to one decimal place.
pub(crate) fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::costing::tests::item;

    fn sample() -> (Vec<Workspace>, Vec<String>) {
        let mut a = item(&[(100.0, 2.0)], &[("Labour", 300.0)], 50.0, [1, 1, 0, 0]);
        a.id = 1;
        a.project_id = 10;
        a.created_at = "2025-06-01 09:00:00".into();

        let mut b = item(&[], &[("labour", 100.0), ("Embroidery", 50.0)], 0.0, [3, 0, 0, 0]);
        b.id = 2;
        b.project_id = 20;
        b.created_at = "2026-02-10 09:00:00".into();

        let workspaces = vec![Workspace {
            id: 1,
            name: "2026 Fashion".into(),
            description: None,
            projects: vec![
                Project { id: 10, workspace_id: 1, name: "Summer".into(), description: None, items: vec![a] },
                Project { id: 20, workspace_id: 1, name: "Winter".into(), description: None, items: vec![b] },
            ],
        }];
        let categories = categories(&["Labour".into(), "Overhead".into(), "Embroidery".into()]);

        (workspaces, categories)
    }

    #[test]
    fn splits_costs_by_category_counting_every_piece() {
        let (workspaces, categories) = sample();
        let report = build(&workspaces, &categories, &Filters::default());

        // Materials 2 pieces × 200 = 400; Labour 2 × 300 + 3 × 100 = 900; Embroidery 150.
        assert_eq!(report["summary"]["total_cost"], json!(1450.0));
        assert_eq!(report["summary"]["projects_count"], json!(2));
        assert_eq!(report["categories"][0], json!({ "name": "Labour", "amount": 900.0 }));
        assert_eq!(report["categories"][1], json!({ "name": "Materials", "amount": 400.0 }));
        assert_eq!(report["tree"][0]["kind"], json!("workspace"));
        assert_eq!(report["tree"][0]["children"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn totals_by_the_year_items_were_saved() {
        let (workspaces, categories) = sample();
        let report = build(&workspaces, &categories, &Filters::default());

        assert_eq!(
            report["years"][0],
            json!({ "year": "2025", "items_count": 1, "pieces": 2, "total_cost": 1000.0, "cost_per_piece": 500.0 })
        );
        assert_eq!(
            report["years"][1],
            json!({ "year": "2026", "items_count": 1, "pieces": 3, "total_cost": 450.0, "cost_per_piece": 150.0 })
        );
    }

    #[test]
    fn filters_by_costing_type_ignoring_case_and_by_date() {
        let (workspaces, categories) = sample();

        let labour = build(&workspaces, &categories, &Filters { cost_type: Some("LABOUR".into()), ..Default::default() });
        assert_eq!(labour["summary"]["total_cost"], json!(900.0));
        assert_eq!(labour["summary"]["selling_price"], Value::Null);
        assert_eq!(labour["materials"], json!([]));

        let recent =
            build(&workspaces, &categories, &Filters { from: Some("2026-01-01".into()), ..Default::default() }.cleaned());
        assert_eq!(recent["summary"]["items_count"], json!(1));
        assert_eq!(recent["summary"]["total_cost"], json!(450.0));
    }

    #[test]
    fn focuses_on_a_project() {
        let (workspaces, categories) = sample();
        let report = build(&workspaces, &categories, &Filters { project_id: Some(10), ..Default::default() });

        assert_eq!(report["scope"]["kind"], json!("project"));
        assert_eq!(report["scope"]["path"].as_array().unwrap().len(), 2);
        assert_eq!(report["tree"][0]["items"][0]["total_cost"], json!(1000.0));
        assert_eq!(report["materials"][0]["quantity"], json!(4.0));
    }
}
