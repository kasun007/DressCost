//! Realistic sample data for a small dressmaking studio, spread over a year.
//! Loading it replaces all existing workspaces, projects, items and materials.

use crate::error::AppResult;
use rusqlite::{params, Connection};
use std::collections::HashMap;

/// Name, unit, price per unit (LKR).
const MATERIALS: &[(&str, &str, f64)] = &[
    ("Cotton poplin", "metre", 650.0),
    ("Linen blend", "metre", 1450.0),
    ("Silk satin", "metre", 3200.0),
    ("Chiffon", "metre", 980.0),
    ("Batik cotton", "metre", 1100.0),
    ("Satin lining", "metre", 520.0),
    ("Lace trim", "metre", 420.0),
    ("Fusible interfacing", "metre", 300.0),
    ("Invisible zip", "piece", 120.0),
    ("Pearl buttons", "piece", 35.0),
    ("Sequin pack", "piece", 450.0),
    ("Thread spool", "roll", 180.0),
    ("Elastic", "roll", 250.0),
];

/// Name, type, margin %, materials (name, qty), costs (type, amount), pieces [S, M, L, XL].
type DemoItem = (&'static str, &'static str, f64, &'static [(&'static str, f64)], &'static [(&'static str, f64)], [i64; 4]);

struct DemoProject {
    name: &'static str,
    description: &'static str,
    items: &'static [DemoItem],
}

struct DemoWorkspace {
    name: &'static str,
    description: &'static str,
    projects: &'static [DemoProject],
}

const WORKSPACES: &[DemoWorkspace] = &[
    DemoWorkspace {
        name: "2025 Fashion",
        description: "Ready-to-wear collections for the 2025 season.",
        projects: &[DemoProject {
            name: "Summer linen line",
            description: "Breathable linen pieces for the hot season, sold through the studio and two boutiques.",
            items: &[
                ("Linen shirt dress", "dress", 35.0, &[("Linen blend", 2.8), ("Pearl buttons", 10.0), ("Fusible interfacing", 0.5), ("Thread spool", 1.0)], &[("Labour", 3200.0), ("Overhead", 600.0), ("Pattern making", 1500.0)], [8, 15, 12, 5]),
                ("Wide-leg linen trousers", "trousers", 30.0, &[("Linen blend", 2.2), ("Invisible zip", 1.0), ("Elastic", 1.0), ("Thread spool", 1.0)], &[("Labour", 2400.0), ("Overhead", 450.0)], [6, 12, 10, 4]),
                ("Linen wrap top", "top", 30.0, &[("Linen blend", 1.6), ("Thread spool", 1.0)], &[("Labour", 1800.0), ("Overhead", 350.0), ("Transport", 300.0)], [10, 18, 12, 6]),
                ("Linen midi skirt", "skirt", 32.0, &[("Linen blend", 2.0), ("Satin lining", 1.2), ("Invisible zip", 1.0)], &[("Labour", 2000.0), ("Overhead", 400.0)], [6, 12, 10, 4]),
            ],
        }],
    },
    DemoWorkspace {
        name: "2026 Fashion",
        description: "Ready-to-wear collections for the 2026 season.",
        projects: &[
            DemoProject {
                name: "Avurudu festive collection",
                description: "Batik and embroidered outfits for the Sinhala and Tamil New Year.",
                items: &[
                    ("Batik A-line frock", "dress", 40.0, &[("Batik cotton", 3.0), ("Lace trim", 2.0), ("Invisible zip", 1.0), ("Thread spool", 1.0)], &[("Labour", 2600.0), ("Overhead", 450.0), ("Dyeing", 1200.0)], [10, 20, 15, 5]),
                    ("Kids' batik frock", "dress", 40.0, &[("Batik cotton", 1.5), ("Lace trim", 1.5), ("Pearl buttons", 4.0)], &[("Labour", 1500.0), ("Overhead", 300.0), ("Dyeing", 700.0)], [15, 15, 0, 0]),
                    ("Batik sarong skirt", "skirt", 35.0, &[("Batik cotton", 2.2), ("Elastic", 1.0)], &[("Labour", 1200.0), ("Overhead", 250.0), ("Dyeing", 900.0)], [8, 14, 10, 4]),
                    ("Embroidered kurta top", "top", 38.0, &[("Cotton poplin", 2.0), ("Thread spool", 2.0)], &[("Labour", 2200.0), ("Overhead", 400.0), ("Embroidery", 2500.0)], [6, 12, 10, 4]),
                    ("Festive chiffon maxi dress", "dress", 40.0, &[("Chiffon", 4.0), ("Satin lining", 3.0), ("Invisible zip", 1.0)], &[("Labour", 3500.0), ("Overhead", 600.0), ("Embroidery", 1800.0), ("Transport", 400.0)], [4, 8, 6, 2]),
                ],
            },
            DemoProject {
                name: "Vesak charity kids' wear",
                description: "White outfits for a children's home, priced close to cost.",
                items: &[
                    ("Girls' white frock (age 4)", "dress", 5.0, &[("Cotton poplin", 1.4), ("Lace trim", 1.0), ("Pearl buttons", 3.0)], &[("Labour", 900.0), ("Overhead", 200.0)], [20, 0, 0, 0]),
                    ("Girls' white frock (age 8)", "dress", 5.0, &[("Cotton poplin", 1.9), ("Lace trim", 1.2), ("Pearl buttons", 4.0)], &[("Labour", 1100.0), ("Overhead", 220.0)], [0, 20, 0, 0]),
                    ("Boys' white shirt", "top", 5.0, &[("Cotton poplin", 1.3), ("Pearl buttons", 6.0), ("Fusible interfacing", 0.3)], &[("Labour", 950.0), ("Overhead", 200.0), ("Transport", 500.0)], [10, 10, 0, 0]),
                ],
            },
            DemoProject {
                name: "Office wear capsule",
                description: "Mix-and-match workwear made to order for corporate clients.",
                items: &[
                    ("Tailored sheath dress", "dress", 35.0, &[("Linen blend", 2.4), ("Satin lining", 1.8), ("Invisible zip", 1.0), ("Fusible interfacing", 0.6)], &[("Labour", 3800.0), ("Overhead", 650.0), ("Pattern making", 1800.0)], [5, 10, 8, 3]),
                    ("Pleated midi skirt", "skirt", 32.0, &[("Cotton poplin", 2.5), ("Invisible zip", 1.0), ("Fusible interfacing", 0.3)], &[("Labour", 2400.0), ("Overhead", 450.0)], [5, 10, 8, 3]),
                    ("Silk button-down blouse", "top", 38.0, &[("Silk satin", 1.8), ("Pearl buttons", 8.0)], &[("Labour", 2800.0), ("Overhead", 500.0)], [4, 8, 6, 2]),
                    ("Cigarette trousers", "trousers", 32.0, &[("Linen blend", 2.1), ("Invisible zip", 1.0), ("Fusible interfacing", 0.4)], &[("Labour", 2600.0), ("Overhead", 450.0), ("Pattern making", 1200.0)], [4, 8, 6, 2]),
                ],
            },
            DemoProject {
                name: "Summer collection",
                description: "Light resort wear for December holidays.",
                items: &[
                    ("Resort maxi dress", "dress", 38.0, &[("Batik cotton", 3.5), ("Elastic", 1.0), ("Thread spool", 1.0)], &[("Labour", 2800.0), ("Overhead", 450.0), ("Dyeing", 1100.0)], [6, 12, 10, 4]),
                    ("Linen co-ord set", "top", 35.0, &[("Linen blend", 3.2), ("Invisible zip", 1.0), ("Fusible interfacing", 0.4)], &[("Labour", 3400.0), ("Overhead", 550.0), ("Pattern making", 1500.0)], [5, 10, 8, 3]),
                    ("Cotton kaftan", "dress", 35.0, &[("Cotton poplin", 2.8), ("Lace trim", 1.5)], &[("Labour", 1600.0), ("Overhead", 300.0), ("Embroidery", 900.0)], [6, 12, 10, 6]),
                ],
            },
            DemoProject {
                name: "Christmas party edit",
                description: "Evening and party wear for the December season.",
                items: &[
                    ("Sequinned slip dress", "dress", 45.0, &[("Silk satin", 2.8), ("Satin lining", 2.0), ("Sequin pack", 2.0), ("Invisible zip", 1.0)], &[("Labour", 4200.0), ("Overhead", 700.0), ("Beading", 3500.0)], [3, 6, 5, 2]),
                    ("Chiffon party dress", "dress", 40.0, &[("Chiffon", 3.5), ("Satin lining", 2.5), ("Lace trim", 3.0)], &[("Labour", 3600.0), ("Overhead", 600.0), ("Embroidery", 2000.0)], [4, 8, 6, 2]),
                    ("Kids' party frock", "dress", 38.0, &[("Silk satin", 1.3), ("Lace trim", 1.5), ("Pearl buttons", 4.0)], &[("Labour", 1800.0), ("Overhead", 300.0), ("Transport", 350.0)], [8, 8, 0, 0]),
                ],
            },
        ],
    },
    DemoWorkspace {
        name: "Bespoke orders",
        description: "One-off orders made for individual customers.",
        projects: &[DemoProject {
            name: "Perera wedding party",
            description: "Bridal gown, bridesmaids and family outfits for a July wedding in Kandy.",
            items: &[
                ("Bridal gown", "dress", 45.0, &[("Silk satin", 6.0), ("Satin lining", 4.0), ("Lace trim", 8.0), ("Sequin pack", 3.0), ("Invisible zip", 1.0), ("Fusible interfacing", 1.5)], &[("Labour", 18000.0), ("Overhead", 2500.0), ("Pattern making", 4000.0), ("Embroidery", 9500.0), ("Beading", 12000.0)], [0, 1, 0, 0]),
                ("Bridesmaid dress (Nadeesha)", "dress", 35.0, &[("Chiffon", 4.5), ("Satin lining", 2.5), ("Invisible zip", 1.0)], &[("Labour", 4800.0), ("Overhead", 700.0), ("Beading", 2200.0)], [0, 1, 0, 0]),
                ("Bridesmaid dress (Ishara)", "dress", 35.0, &[("Chiffon", 4.2), ("Satin lining", 2.4), ("Invisible zip", 1.0)], &[("Labour", 4800.0), ("Overhead", 700.0), ("Beading", 2200.0)], [1, 0, 0, 0]),
                ("Flower girl dress", "dress", 35.0, &[("Silk satin", 1.5), ("Lace trim", 2.0), ("Pearl buttons", 6.0)], &[("Labour", 2500.0), ("Overhead", 400.0), ("Embroidery", 1200.0)], [1, 0, 0, 0]),
                ("Saree blouse (mother of the bride)", "top", 40.0, &[("Silk satin", 1.2), ("Satin lining", 1.0), ("Sequin pack", 1.0)], &[("Labour", 3500.0), ("Overhead", 500.0), ("Beading", 3000.0), ("Transport", 600.0)], [0, 0, 1, 0]),
            ],
        }],
    },
];

/// Replace all costing data with the demo data. Items are dated about two
/// weeks apart over the past year, oldest first. Each item has sales every
/// few days from a week after it was saved, until about three quarters of
/// its pieces are sold.
pub fn load(db: &mut Connection) -> AppResult<()> {
    let total: i64 = WORKSPACES.iter().flat_map(|w| w.projects).map(|p| p.items.len() as i64).sum();
    let today = chrono::Local::now().naive_local();
    let mut index = 0;

    let tx = db.transaction()?;
    tx.execute_batch("DELETE FROM workspaces; DELETE FROM materials;")?;

    let stamp = |offset_days: i64| (today - chrono::Duration::days(offset_days)).format("%Y-%m-%d %H:%M:%S").to_string();
    let created = stamp(total * 13);

    let mut materials: HashMap<&str, i64> = HashMap::new();
    for (name, unit, price) in MATERIALS {
        tx.execute(
            "INSERT INTO materials (name, unit, unit_price, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![name, unit, price, created],
        )?;
        materials.insert(name, tx.last_insert_rowid());
    }

    for workspace in WORKSPACES {
        tx.execute(
            "INSERT INTO workspaces (name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
            params![workspace.name, workspace.description, created],
        )?;
        let workspace_id = tx.last_insert_rowid();

        for project in workspace.projects {
            tx.execute(
                "INSERT INTO projects (workspace_id, name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
                params![workspace_id, project.name, project.description, created],
            )?;
            let project_id = tx.last_insert_rowid();

            for (name, item_type, margin, item_materials, costs, [s, m, l, xl]) in project.items {
                let saved = stamp((total - 1 - index) * 13);
                index += 1;
                tx.execute(
                    "INSERT INTO items (project_id, name, type, profit_margin, quantity_small, quantity_medium,
                     quantity_large, quantity_xl, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
                    params![project_id, name, item_type, margin, s, m, l, xl, saved],
                )?;
                let item_id = tx.last_insert_rowid();

                for (material, quantity) in *item_materials {
                    tx.execute(
                        "INSERT INTO item_material (item_id, material_id, quantity) VALUES (?1, ?2, ?3)",
                        params![item_id, materials[material], quantity],
                    )?;
                }
                for (cost_type, amount) in *costs {
                    tx.execute(
                        "INSERT INTO item_costs (item_id, name, amount) VALUES (?1, ?2, ?3)",
                        params![item_id, cost_type, amount],
                    )?;
                }

                let saved_days_ago = (total - index) * 13;
                for (days_ago, quantities) in demo_sales(index as u64, saved_days_ago, [*s, *m, *l, *xl]) {
                    let day = (today - chrono::Duration::days(days_ago)).format("%Y-%m-%d").to_string();
                    let [qs, qm, ql, qxl] = quantities;
                    tx.execute(
                        "INSERT INTO sales (item_id, sold_on, quantity_small, quantity_medium, quantity_large, quantity_xl,
                         created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                        params![item_id, day, qs, qm, ql, qxl, format!("{day} 17:30:00")],
                    )?;
                }
            }
        }
    }

    tx.commit()?;
    Ok(())
}

/// Sales for a demo item saved `saved_days_ago`: (days ago, pieces per
/// size), every 2 to 6 days from a week after it was saved, until about
/// three quarters of its pieces are sold. The same every time for an item.
fn demo_sales(seed: u64, saved_days_ago: i64, made: [i64; 4]) -> Vec<(i64, [i64; 4])> {
    let mut state = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut next = |below: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) % below
    };

    let total: i64 = made.iter().sum();
    let mut left = made;
    let mut sold = 0;
    let mut sales = Vec::new();
    let mut days_ago = saved_days_ago - 7;
    while days_ago >= 0 && sold * 4 < total * 3 {
        let mut quantities = [0; 4];
        for _ in 0..1 + next(3) {
            // A size with pieces left, picked at random.
            let sizes: Vec<usize> = (0..4).filter(|&s| left[s] > 0).collect();
            if sizes.is_empty() {
                break;
            }
            let size = sizes[next(sizes.len() as u64) as usize];
            quantities[size] += 1;
            left[size] -= 1;
            sold += 1;
        }
        if quantities.iter().sum::<i64>() > 0 {
            sales.push((days_ago, quantities));
        }
        days_ago -= 2 + next(5) as i64;
    }
    sales
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn loads_the_demo_studio() {
        let mut db = open_in_memory();
        load(&mut db).unwrap();
        load(&mut db).unwrap(); // loading again replaces, not duplicates

        let count = |table: &str| -> i64 {
            db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap()
        };
        assert_eq!(count("materials"), 13);
        assert_eq!(count("workspaces"), 3);
        assert_eq!(count("projects"), 7);
        assert_eq!(count("items"), 27);
        assert!(count("sales") > 50, "items have sales");

        // Never more sold than made, in any size.
        let oversold: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM items i WHERE
                   (SELECT COALESCE(SUM(quantity_small), 0) FROM sales WHERE item_id = i.id) > i.quantity_small
                OR (SELECT COALESCE(SUM(quantity_medium), 0) FROM sales WHERE item_id = i.id) > i.quantity_medium
                OR (SELECT COALESCE(SUM(quantity_large), 0) FROM sales WHERE item_id = i.id) > i.quantity_large
                OR (SELECT COALESCE(SUM(quantity_xl), 0) FROM sales WHERE item_id = i.id) > i.quantity_xl",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(oversold, 0);
    }
}
