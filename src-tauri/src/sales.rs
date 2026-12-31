//! The Sales report: how many pieces of each item were sold, week by week.
//!
//! Sales are recorded by hand on items, each with the day the pieces were
//! sold. Weeks run Monday to Sunday. The report follows the workspace and
//! project filters, and the date range applies to the day sold (not the day
//! an item was saved). Every week between the first and last week is listed,
//! including weeks with no sales, so gaps show in the pattern.

use crate::costing;
use crate::models::{Item, Workspace, SIZES};
use crate::report::Filters;
use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{json, Value};
use std::collections::HashMap;

/// At most this many weeks are listed (the latest ones).
const MAX_WEEKS: i64 = 104;

/// The Monday that starts the week of `date`.
pub fn week_start(date: NaiveDate) -> NaiveDate {
    date - Duration::days(date.weekday().num_days_from_monday() as i64)
}

/// "30 Nov – 6 Dec 2026", or "29 Dec 2025 – 4 Jan 2026" across years.
pub fn week_label(start: NaiveDate) -> String {
    let end = start + Duration::days(6);
    if start.year() == end.year() {
        format!("{} – {}", start.format("%-d %b"), end.format("%-d %b %Y"))
    } else {
        format!("{} – {}", start.format("%-d %b %Y"), end.format("%-d %b %Y"))
    }
}

fn date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

fn percent(part: f64, whole: f64) -> Option<f64> {
    (whole > 0.0).then(|| (part / whole * 1000.0).round() / 10.0)
}

/// The items in the report's scope (its workspace and project filters),
/// with their project's name.
fn items_in_scope<'a>(workspaces: &'a [Workspace], filters: &Filters) -> Vec<(&'a Item, &'a str)> {
    let mut items = Vec::new();
    for workspace in workspaces {
        if filters.workspace_id.is_some_and(|id| id != workspace.id) {
            continue;
        }
        for project in &workspace.projects {
            if filters.project_id.is_some_and(|id| id != project.id) {
                continue;
            }
            items.extend(project.items.iter().map(|item| (item, project.name.as_str())));
        }
    }
    items
}

pub fn report(workspaces: &[Workspace], filters: &Filters, today: NaiveDate) -> Value {
    let from = filters.from.as_deref().and_then(date);
    let to = filters.to.as_deref().and_then(date);
    let in_range = |day: NaiveDate| from.is_none_or(|f| day >= f) && to.is_none_or(|t| day <= t);
    let items = items_in_scope(workspaces, filters);

    // Every sale in range: (item index, day, pieces per size, pieces
    // without a size).
    let mut sales: Vec<(usize, NaiveDate, [i64; 4], i64)> = Vec::new();
    for (index, (item, _)) in items.iter().enumerate() {
        for sale in &item.sales {
            if let Some(day) = date(&sale.sold_on).filter(|d| in_range(*d)) {
                sales.push((index, day, sale.quantities, sale.no_size));
            }
        }
    }

    // The weeks to list.
    let first = sales.iter().map(|s| s.1).min();
    let last = sales.iter().map(|s| s.1).max();
    let start = from.or(first).map(week_start);
    let end = to.map(|t| t.min(today)).or(last).map(week_start);
    let mut weeks: Vec<NaiveDate> = Vec::new();
    if let (Some(mut start), Some(end), Some(_)) = (start, end, first) {
        if (end - start).num_weeks() >= MAX_WEEKS {
            start = end - Duration::weeks(MAX_WEEKS - 1);
        }
        let mut week = start;
        while week <= end {
            weeks.push(week);
            week += Duration::weeks(1);
        }
    }
    let week_index: HashMap<NaiveDate, usize> = weeks.iter().enumerate().map(|(i, w)| (*w, i)).collect();

    // Pieces per item per week, and per item per size.
    let mut weekly = vec![vec![0i64; weeks.len()]; items.len()];
    let mut sold_sizes = vec![[0i64; 4]; items.len()];
    let mut sold_no_size = vec![0i64; items.len()];
    let mut first_sold: Vec<Option<NaiveDate>> = vec![None; items.len()];
    let mut last_sold: Vec<Option<NaiveDate>> = vec![None; items.len()];
    for (index, day, quantities, no_size) in &sales {
        let pieces: i64 = quantities.iter().sum::<i64>() + no_size;
        sold_no_size[*index] += no_size;
        if let Some(w) = week_index.get(&week_start(*day)) {
            weekly[*index][*w] += pieces;
        }
        for (total, q) in sold_sizes[*index].iter_mut().zip(quantities) {
            *total += q;
        }
        first_sold[*index] = Some(first_sold[*index].map_or(*day, |d: NaiveDate| d.min(*day)));
        last_sold[*index] = Some(last_sold[*index].map_or(*day, |d: NaiveDate| d.max(*day)));
    }

    let price = |item: &Item| costing::per_piece(item).selling_price;
    let sold: Vec<i64> = sold_sizes.iter().zip(&sold_no_size).map(|(s, n)| s.iter().sum::<i64>() + n).collect();

    // Items, best sellers first (unsold items last, by name).
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|a, b| sold[*b].cmp(&sold[*a]).then_with(|| items[*a].0.name.to_lowercase().cmp(&items[*b].0.name.to_lowercase())));

    let item_rows: Vec<Value> = order
        .iter()
        .map(|&i| {
            let (item, project) = items[i];
            // Stock left counts every sale ever, whatever the dates chosen.
            let sold_ever: [i64; 4] = item.sales.iter().fold([0; 4], |mut total, sale| {
                for (t, q) in total.iter_mut().zip(sale.quantities) {
                    *t += q;
                }
                total
            });
            let sold_ever_total: i64 = item.sales.iter().map(|sale| sale.pieces()).sum();
            let made = item.quantity();
            json!({
                "id": item.id,
                "name": item.name,
                "project_id": item.project_id,
                "project_name": project,
                "made": made,
                "sold": sold[i],
                "sold_ever": sold_ever_total,
                "left": made - sold_ever_total,
                "sell_through": percent(sold_ever_total as f64, made as f64),
                "sales_value": costing::round2(price(item) * sold[i] as f64),
                "first_sold_on": first_sold[i].map(|d| d.to_string()),
                "last_sold_on": last_sold[i].map(|d| d.to_string()),
                "per_week": if weeks.is_empty() { 0.0 } else { (sold[i] as f64 / weeks.len() as f64 * 10.0).round() / 10.0 },
                "weekly": weekly[i],
                "sizes": SIZES.iter().enumerate().map(|(s, (key, label))| json!({
                    "key": key,
                    "label": label,
                    "made": item.quantities[s],
                    "sold": sold_sizes[i][s],
                    "left": item.quantities[s] - sold_ever[s],
                })).collect::<Vec<_>>(),
                "sold_no_size": sold_no_size[i],
            })
        })
        .collect();

    let mut previous: Option<i64> = None;
    let week_rows: Vec<Value> = weeks
        .iter()
        .enumerate()
        .map(|(w, start)| {
            let pieces: i64 = (0..items.len()).map(|i| weekly[i][w]).sum();
            let value: f64 = (0..items.len()).map(|i| price(items[i].0) * weekly[i][w] as f64).sum();
            let row = json!({
                "week": start.to_string(),
                "label": week_label(*start),
                "short": start.format("%-d %b").to_string(),
                "pieces": pieces,
                "sales_value": costing::round2(value),
                "change": previous.map(|p| pieces - p),
            });
            previous = Some(pieces);
            row
        })
        .collect();

    let total: i64 = sold.iter().sum();
    let value: f64 = (0..items.len()).map(|i| price(items[i].0) * sold[i] as f64).sum();
    let best_week = week_rows
        .iter()
        .filter(|w| w["pieces"].as_i64() > Some(0))
        .max_by_key(|w| w["pieces"].as_i64())
        .map(|w| json!({ "week": w["week"], "label": w["label"], "pieces": w["pieces"] }));
    let best_item = order
        .first()
        .filter(|&&i| sold[i] > 0)
        .map(|&i| json!({ "id": items[i].0.id, "name": items[i].0.name, "pieces": sold[i] }));
    let mut size_totals: Vec<Value> = SIZES
        .iter()
        .enumerate()
        .map(|(s, (key, label))| {
            let pieces: i64 = sold_sizes.iter().map(|sizes| sizes[s]).sum();
            json!({ "key": key, "label": label, "pieces": pieces, "share": percent(pieces as f64, total as f64) })
        })
        .collect();
    // Sales entered as a total, without sizes.
    let no_size: i64 = sold_no_size.iter().sum();
    if no_size > 0 {
        size_totals.push(json!({ "key": "none", "label": "No size given", "pieces": no_size, "share": percent(no_size as f64, total as f64) }));
    }

    json!({
        "summary": {
            "pieces": total,
            "sales_value": costing::round2(value),
            "sales_count": sales.len(),
            "items_sold": sold.iter().filter(|s| **s > 0).count(),
            "weeks": weeks.len(),
            "average_per_week": if weeks.is_empty() { 0.0 } else { (total as f64 / weeks.len() as f64 * 10.0).round() / 10.0 },
            "best_week": best_week,
            "best_item": best_item,
        },
        "weeks": week_rows,
        "items": item_rows,
        "sizes": size_totals,
    })
}

/// What is made, sold and left of an item, in total and per size, with
/// the value of what is sold at its selling price.
pub struct Stock {
    pub made: [i64; 4],
    pub sold: [i64; 4],
    /// Pieces sold without a size: they count in the totals but not in any
    /// size, so what is left of each size can't say which they were.
    pub sold_no_size: i64,
    pub sales_value: f64,
}

impl Stock {
    pub fn of(item: &Item) -> Stock {
        let mut sold = [0i64; 4];
        for sale in &item.sales {
            for (total, q) in sold.iter_mut().zip(sale.quantities) {
                *total += q;
            }
        }
        let sold_no_size: i64 = item.sales.iter().map(|sale| sale.no_size).sum();
        let pieces: i64 = sold.iter().sum::<i64>() + sold_no_size;
        Stock { made: item.quantities, sold, sold_no_size, sales_value: costing::round2(costing::per_piece(item).selling_price * pieces as f64) }
    }

    pub fn made_total(&self) -> i64 {
        self.made.iter().sum()
    }

    pub fn sold_total(&self) -> i64 {
        self.sold.iter().sum::<i64>() + self.sold_no_size
    }

    pub fn left(&self, size: usize) -> i64 {
        self.made[size] - self.sold[size]
    }

    pub fn left_total(&self) -> i64 {
        self.made_total() - self.sold_total()
    }

    /// Sold as a share of made, e.g. 62.5; none when nothing is made.
    pub fn sold_percent(&self) -> Option<f64> {
        percent(self.sold_total() as f64, self.made_total() as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::costing::tests::item;
    use crate::models::{Project, Sale};

    fn sale(day: &str, quantities: [i64; 4]) -> Sale {
        Sale { id: 0, sold_on: day.into(), quantities, no_size: 0, note: None, created_at: format!("{day} 10:00:00") }
    }

    #[test]
    fn a_sale_without_sizes_counts_in_the_totals_only() {
        let mut total = sale("2026-12-08", [0, 0, 0, 0]);
        total.no_size = 3;
        let workspaces = studio(vec![sale("2026-12-07", [0, 1, 0, 0]), total], vec![]);
        let stock = Stock::of(&workspaces[0].projects[0].items[0]);
        assert_eq!((stock.sold_total(), stock.left_total(), stock.sold_no_size), (4, 6, 3));
        assert_eq!((stock.left(1), stock.left(2)), (4, 5));

        let report = report(&workspaces, &Filters::default(), today());
        assert_eq!(report["summary"]["pieces"], json!(4));
        assert_eq!(report["items"][0]["left"], json!(6));
        assert_eq!(report["sizes"][4]["label"], json!("No size given"));
        assert_eq!(report["sizes"][4]["pieces"], json!(3));
    }

    fn studio(sales_a: Vec<Sale>, sales_b: Vec<Sale>) -> Vec<Workspace> {
        // Cost 1,000 per piece at a 50% margin: sells at 1,500.
        let mut a = item(&[(1000.0, 1.0)], &[], 50.0, [0, 5, 5, 0]);
        a.name = "Maxi frock".into();
        a.sales = sales_a;
        let mut b = item(&[(1000.0, 1.0)], &[], 50.0, [2, 2, 2, 2]);
        b.id = 2;
        b.name = "Linen top".into();
        b.sales = sales_b;
        vec![Workspace {
            id: 1,
            name: "Art the Vivre".into(),
            description: None,
            projects: vec![Project { id: 1, workspace_id: 1, name: "Frocks".into(), description: None, items: vec![a, b] }],
        }]
    }

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 9).unwrap()
    }

    #[test]
    fn counts_what_is_made_sold_and_left() {
        let workspaces = studio(vec![sale("2026-11-16", [0, 1, 2, 0]), sale("2026-12-07", [0, 2, 0, 0])], vec![]);
        let stock = Stock::of(&workspaces[0].projects[0].items[0]);
        assert_eq!((stock.made_total(), stock.sold_total(), stock.left_total()), (10, 5, 5));
        assert_eq!((stock.left(1), stock.left(2)), (2, 3));
        assert_eq!(stock.sold_percent(), Some(50.0));
        assert_eq!(stock.sales_value, 7500.0);
    }

    #[test]
    fn weeks_start_on_monday() {
        let wednesday = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        assert_eq!(week_start(wednesday).to_string(), "2026-12-07");
        assert_eq!(week_label(week_start(wednesday)), "7 Dec – 13 Dec 2026");
        assert_eq!(week_label(NaiveDate::from_ymd_opt(2025, 12, 29).unwrap()), "29 Dec 2025 – 4 Jan 2026");
    }

    #[test]
    fn counts_pieces_week_by_week_with_empty_weeks_between() {
        let workspaces = studio(
            vec![sale("2026-11-16", [0, 1, 1, 0]), sale("2026-11-18", [0, 0, 1, 0]), sale("2026-12-07", [0, 2, 0, 0])],
            vec![sale("2026-11-17", [1, 0, 0, 0])],
        );
        let report = report(&workspaces, &Filters::default().cleaned(), today());

        let weeks = report["weeks"].as_array().unwrap();
        let pieces: Vec<i64> = weeks.iter().map(|w| w["pieces"].as_i64().unwrap()).collect();
        assert_eq!(pieces, [4, 0, 0, 2], "16 Nov, 23 Nov (none), 30 Nov (none), 7 Dec");
        assert_eq!(report["items"][0]["weekly"], json!([3, 0, 0, 2]));
        assert_eq!(report["items"][1]["weekly"], json!([1, 0, 0, 0]));
        assert_eq!(weeks[3]["change"], 2);

        let summary = &report["summary"];
        assert_eq!(summary["pieces"], 6);
        assert_eq!(summary["sales_value"], 9000.0);
        assert_eq!(summary["average_per_week"], 1.5);
        assert_eq!(summary["best_week"]["label"], "16 Nov – 22 Nov 2026");
        assert_eq!(summary["best_item"]["name"], "Maxi frock");

        let frock = &report["items"][0];
        assert_eq!(frock["name"], "Maxi frock");
        assert_eq!((frock["made"].as_i64(), frock["sold"].as_i64(), frock["left"].as_i64()), (Some(10), Some(5), Some(5)));
        assert_eq!(frock["sell_through"], 50.0);
        assert_eq!(frock["sizes"][2]["left"], 3);
    }

    #[test]
    fn dates_filter_by_the_day_sold_but_stock_left_counts_every_sale() {
        let workspaces = studio(vec![sale("2026-11-16", [0, 2, 0, 0]), sale("2026-12-07", [0, 1, 0, 0])], vec![]);
        let filters = Filters { from: Some("2026-12-01".into()), to: Some("2026-12-31".into()), ..Filters::default() }.cleaned();
        let report = report(&workspaces, &filters, today());

        assert_eq!(report["summary"]["pieces"], 1);
        // Weeks run from the chosen start up to this week, not into the future.
        assert_eq!(report["weeks"].as_array().unwrap().len(), 2);
        assert_eq!(report["items"][0]["left"], 7);
    }

    #[test]
    fn nothing_sold_gives_no_weeks() {
        let report = report(&studio(vec![], vec![]), &Filters::default().cleaned(), today());
        assert!(report["weeks"].as_array().unwrap().is_empty());
        assert!(report["summary"]["best_item"].is_null());
        assert_eq!(report["items"].as_array().unwrap().len(), 2);
    }
}
