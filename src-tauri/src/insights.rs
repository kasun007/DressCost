//! The deeper report sections: profit and margins, costs over time, and
//! production (sizes, cost per piece by item type, the biggest items).
//!
//! Profit always counts an item's full costing, so it ignores the costing type
//! filter; everything else here follows all the report's filters.

use crate::costing::{self, round2, CostBreakdown};
use crate::models::{Item, ITEM_TYPES, SIZES};
use crate::report::{period_totals, round1, totals_by_category, Entry};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

/// One row at the report's current level: a workspace, a project or an item.
pub struct Unit<'a> {
    pub kind: &'static str,
    pub id: i64,
    pub name: String,
    pub items: Vec<&'a Item>,
}

/// Margin bands for the margin spread, by the margin entered on each item.
pub const MARGIN_BANDS: [(&str, &str); 3] =
    [("low", "Under 15%"), ("medium", "15–30%"), ("high", "Over 30%")];

fn band(margin: f64) -> &'static str {
    if margin < 15.0 {
        "low"
    } else if margin <= 30.0 {
        "medium"
    } else {
        "high"
    }
}

fn pieces(items: &[&Item]) -> i64 {
    items.iter().map(|i| i.quantity()).sum()
}

/// Profit as a percentage of cost (how margins are entered on items).
fn margin(breakdown: &CostBreakdown) -> Value {
    if breakdown.total_cost > 0.0 {
        json!(round1(breakdown.profit / breakdown.total_cost * 100.0))
    } else {
        Value::Null
    }
}

fn share(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        round1(part / whole * 100.0)
    } else {
        0.0
    }
}

fn name_of(names: &HashMap<i64, String>, project_id: i64) -> String {
    names.get(&project_id).cloned().unwrap_or_default()
}

/// One item with its full costing, for the item lists.
fn item_row(item: &Item, names: &HashMap<i64, String>) -> Value {
    let one = costing::per_piece(item);
    let all = costing::all_pieces(item);
    json!({
        "id": item.id,
        "name": item.name,
        "type": item.item_type,
        "project_id": item.project_id,
        "project_name": name_of(names, item.project_id),
        "saved_on": item.saved_on(),
        "pieces": item.quantity(),
        "margin": costing::margin(item),
        "cost_per_piece": one.total_cost,
        "profit_per_piece": one.profit,
        "selling_price_per_piece": one.selling_price,
        "material_cost": all.material_cost,
        "other_cost": all.other_cost,
        "total_cost": all.total_cost,
        "selling_price": all.selling_price,
        "profit": all.profit,
        "material_share": share(all.material_cost, all.total_cost),
    })
}

/// Expected profit and margins: in total, for each row at this level, the
/// least profitable items, the margin spread, and how much each row and item
/// depends on materials rather than other costs.
pub fn profit(units: &[Unit], items: &[&Item], names: &HashMap<i64, String>) -> Value {
    let total = costing::total(items.iter().copied());

    let rows: Vec<Value> = units
        .iter()
        .map(|unit| {
            let sum = costing::total(unit.items.iter().copied());
            json!({
                "kind": unit.kind,
                "id": unit.id,
                "name": unit.name,
                "items_count": unit.items.len(),
                "pieces": pieces(&unit.items),
                "material_cost": sum.material_cost,
                "other_cost": sum.other_cost,
                "total_cost": sum.total_cost,
                "selling_price": sum.selling_price,
                "profit": sum.profit,
                "margin": margin(&sum),
                "material_share": share(sum.material_cost, sum.total_cost),
            })
        })
        .collect();

    // Lowest margin first; among equal margins, the smallest profit.
    let mut by_margin: Vec<&&Item> = items.iter().collect();
    by_margin.sort_by(|a, b| {
        costing::margin(a)
            .total_cmp(&costing::margin(b))
            .then(costing::all_pieces(a).profit.total_cmp(&costing::all_pieces(b).profit))
    });

    let bands: Vec<Value> = MARGIN_BANDS
        .iter()
        .map(|(key, label)| {
            let group: Vec<&Item> = items.iter().copied().filter(|i| band(costing::margin(i)) == *key).collect();
            let sum = costing::total(group.iter().copied());
            json!({
                "key": key,
                "label": label,
                "items_count": group.len(),
                "pieces": pieces(&group),
                "total_cost": sum.total_cost,
                "profit": sum.profit,
            })
        })
        .collect();

    // Items by how much of their cost is materials, highest first.
    let mut by_material: Vec<&&Item> = items.iter().filter(|i| costing::per_piece(i).total_cost > 0.0).collect();
    by_material.sort_by(|a, b| {
        let share_of = |i: &Item| {
            let c = costing::per_piece(i);
            c.material_cost / c.total_cost
        };
        share_of(b).total_cmp(&share_of(a))
    });

    json!({
        "total": {
            "items_count": items.len(),
            "pieces": pieces(items),
            "material_cost": total.material_cost,
            "other_cost": total.other_cost,
            "total_cost": total.total_cost,
            "selling_price": total.selling_price,
            "profit": total.profit,
            "margin": margin(&total),
        },
        "rows": rows,
        "least_profitable": by_margin.iter().take(5).map(|i| item_row(i, names)).collect::<Vec<_>>(),
        "bands": bands,
        "material_heavy": by_material.iter().map(|i| item_row(i, names)).collect::<Vec<_>>(),
    })
}

/// Months between the first and last month with costs, inclusive, as "YYYY-MM".
fn month_range(entries: &[Entry]) -> Vec<String> {
    let parse = |m: &str| -> Option<(i32, u32)> { Some((m[..4].parse().ok()?, m[5..7].parse().ok()?)) };
    let (Some(first), Some(last)) =
        (entries.iter().map(|e| &e.month).min().and_then(|m| parse(m)), entries.iter().map(|e| &e.month).max().and_then(|m| parse(m)))
    else {
        return vec![];
    };

    let mut months = Vec::new();
    let (mut year, mut month) = first;
    while (year, month) <= last {
        months.push(format!("{year:04}-{month:02}"));
        (year, month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    }
    months
}

fn quarter_of(month: &str) -> String {
    let number: u32 = month[5..7].parse().unwrap_or(1);
    format!("{}-Q{}", &month[..4], (number - 1) / 3 + 1)
}

fn period_row(key_name: &str, key: &str, label: String, group: &[Entry]) -> Value {
    let mut row = period_totals(group);
    row[key_name] = json!(key);
    row["label"] = json!(label);
    row["categories"] = totals_by_category(group);
    row
}

/// Costs per month the items were saved, with every month between the first
/// and the last (empty months show as zero), split by costing type.
pub fn months(entries: &[Entry]) -> Value {
    let mut groups: BTreeMap<&str, Vec<Entry>> = BTreeMap::new();
    for entry in entries {
        groups.entry(&entry.month).or_default().push(entry.clone());
    }

    Value::Array(
        month_range(entries)
            .iter()
            .map(|month| {
                let label = chrono::NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d")
                    .map_or_else(|_| month.clone(), |d| d.format("%b %Y").to_string());
                period_row("month", month, label, groups.get(month.as_str()).map_or(&[], |g| g.as_slice()))
            })
            .collect(),
    )
}

/// Costs per quarter, every quarter from the first to the last, split by costing type.
pub fn quarters(entries: &[Entry]) -> Value {
    let mut groups: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
    for entry in entries {
        groups.entry(quarter_of(&entry.month)).or_default().push(entry.clone());
    }

    let mut quarters: Vec<String> = month_range(entries).iter().map(|m| quarter_of(m)).collect();
    quarters.dedup();

    Value::Array(
        quarters
            .iter()
            .map(|quarter| {
                let label = format!("{} {}", &quarter[5..], &quarter[..4]);
                period_row("quarter", quarter, label, groups.get(quarter).map_or(&[], |g| g.as_slice()))
            })
            .collect(),
    )
}

/// Sizes, cost per piece by item type, and the biggest items. Costs follow
/// the costing type filter (only the entries in view count).
pub fn production(units: &[Unit], items: &[&Item], entries: &[Entry], names: &HashMap<i64, String>) -> Value {
    let mut item_costs: HashMap<i64, f64> = HashMap::new();
    for entry in entries {
        *item_costs.entry(entry.item_id).or_default() += entry.amount;
    }
    let costed: Vec<&Item> = items.iter().copied().filter(|i| item_costs.contains_key(&i.id)).collect();
    let cost_of = |item: &Item| round2(item_costs.get(&item.id).copied().unwrap_or_default());
    let per_piece = |item: &Item| round2(cost_of(item) / item.quantity().max(1) as f64);

    // Pieces per size.
    let size_totals = |list: &[&Item]| -> [i64; 4] {
        let mut totals = [0; 4];
        for item in list {
            for (total, q) in totals.iter_mut().zip(item.quantities) {
                *total += q;
            }
        }
        totals
    };
    let all_sizes = size_totals(items);
    let all_pieces: i64 = all_sizes.iter().sum();
    let sizes: Vec<Value> = SIZES
        .iter()
        .zip(all_sizes)
        .map(|((key, label), count)| {
            json!({ "key": key, "label": label, "pieces": count, "share": share(count as f64, all_pieces as f64) })
        })
        .collect();

    let size_rows = |name: String, kind: &str, id: Option<i64>, list: &[&Item]| {
        let totals = size_totals(list);
        json!({ "kind": kind, "id": id, "name": name, "quantities": totals, "pieces": totals.iter().sum::<i64>() })
    };
    let by_unit: Vec<Value> = units.iter().map(|u| size_rows(u.name.clone(), u.kind, Some(u.id), &u.items)).collect();

    // Item types, in their fixed order.
    let mut by_type = Vec::new();
    let mut cost_by_type = Vec::new();
    for item_type in ITEM_TYPES {
        let group: Vec<&Item> = items.iter().copied().filter(|i| i.item_type == *item_type).collect();
        if group.is_empty() {
            continue;
        }
        by_type.push(size_rows(crate::pdf::label(item_type), "type", None, &group));

        let group: Vec<&Item> = group.into_iter().filter(|i| item_costs.contains_key(&i.id)).collect();
        if group.is_empty() {
            continue;
        }
        let group_pieces = pieces(&group);
        let group_cost: f64 = group.iter().map(|i| cost_of(i)).sum();
        let lowest = group.iter().min_by(|a, b| per_piece(a).total_cmp(&per_piece(b))).unwrap();
        let highest = group.iter().max_by(|a, b| per_piece(a).total_cmp(&per_piece(b))).unwrap();
        cost_by_type.push(json!({
            "type": item_type,
            "label": crate::pdf::label(item_type),
            "items_count": group.len(),
            "pieces": group_pieces,
            "total_cost": round2(group_cost),
            "average": round2(group_cost / group_pieces.max(1) as f64),
            "lowest": { "id": lowest.id, "name": lowest.name, "project_id": lowest.project_id, "amount": per_piece(lowest) },
            "highest": { "id": highest.id, "name": highest.name, "project_id": highest.project_id, "amount": per_piece(highest) },
        }));
    }

    // The biggest items, by cost in view and by pieces.
    let biggest_row = |item: &Item| {
        json!({
            "id": item.id,
            "name": item.name,
            "type": item.item_type,
            "project_id": item.project_id,
            "project_name": name_of(names, item.project_id),
            "pieces": item.quantity(),
            "total_cost": cost_of(item),
            "cost_per_piece": per_piece(item),
        })
    };
    let mut by_cost = costed.clone();
    by_cost.sort_by(|a, b| cost_of(b).total_cmp(&cost_of(a)));
    let mut by_pieces = costed;
    by_pieces.sort_by(|a, b| b.quantity().cmp(&a.quantity()).then(cost_of(b).total_cmp(&cost_of(a))));

    json!({
        "sizes": sizes,
        "sizes_by_unit": by_unit,
        "sizes_by_type": by_type,
        "cost_by_type": cost_by_type,
        "biggest_by_cost": by_cost.iter().take(10).map(|i| biggest_row(i)).collect::<Vec<_>>(),
        "biggest_by_pieces": by_pieces.iter().take(10).map(|i| biggest_row(i)).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use crate::costing::tests::item;
    use crate::models::{Project, Workspace};
    use crate::report::{build, categories, Filters};
    use serde_json::json;

    fn sample() -> Vec<Workspace> {
        // 1 piece cost 200 at 10% → band low; 4 pieces cost 100 at 50% → high.
        let mut cheap = item(&[(100.0, 1.0)], &[("Labour", 100.0)], 10.0, [1, 0, 0, 0]);
        cheap.id = 1;
        cheap.created_at = "2026-01-15 09:00:00".into();
        let mut top = item(&[], &[("Labour", 100.0)], 50.0, [1, 1, 0, 2]);
        top.id = 2;
        top.name = "Silk top".into();
        top.item_type = "top".into();
        top.created_at = "2026-04-02 09:00:00".into();

        vec![Workspace {
            id: 1,
            name: "2026".into(),
            description: None,
            projects: vec![Project { id: 1, workspace_id: 1, name: "Spring".into(), description: None, items: vec![cheap, top] }],
        }]
    }

    #[test]
    fn works_out_profit_margins_and_bands() {
        let report = build(&sample(), &categories(&["Labour".into()]), &Filters::default());
        let profit = &report["profit"];

        // Cost 200 + 400 = 600; profit 20 + 200 = 220.
        assert_eq!(profit["total"]["total_cost"], json!(600.0));
        assert_eq!(profit["total"]["profit"], json!(220.0));
        assert_eq!(profit["total"]["margin"], json!(36.7));
        assert_eq!(profit["least_profitable"][0]["id"], json!(1));
        assert_eq!(profit["bands"][0]["items_count"], json!(1));
        assert_eq!(profit["bands"][2]["items_count"], json!(1));
        assert_eq!(profit["material_heavy"][0]["material_share"], json!(50.0));
    }

    #[test]
    fn fills_every_month_and_quarter_between_the_first_and_last() {
        let report = build(&sample(), &categories(&["Labour".into()]), &Filters::default());

        let months = report["months"].as_array().unwrap();
        assert_eq!(months.len(), 4);
        assert_eq!(months[0]["label"], json!("Jan 2026"));
        assert_eq!(months[1]["total_cost"], json!(0.0));
        assert_eq!(months[3]["cost_per_piece"], json!(100.0));
        assert_eq!(report["quarters"].as_array().unwrap().len(), 2);
        assert_eq!(report["quarters"][1]["label"], json!("Q2 2026"));
    }

    #[test]
    fn counts_sizes_and_cost_per_piece_by_type() {
        let report = build(&sample(), &categories(&["Labour".into()]), &Filters::default());
        let production = &report["production"];

        assert_eq!(production["sizes"][0]["pieces"], json!(2));
        assert_eq!(production["sizes"][3]["pieces"], json!(2));
        assert_eq!(production["cost_by_type"][1]["label"], json!("Top"));
        assert_eq!(production["cost_by_type"][1]["average"], json!(100.0));
        assert_eq!(production["biggest_by_cost"][0]["id"], json!(2));
        assert_eq!(production["biggest_by_pieces"][0]["pieces"], json!(4));
    }
}
