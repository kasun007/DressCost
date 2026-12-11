//! The pricing rules from docs/requirements.md, in one place.

use crate::models::Item;
use serde::Serialize;

/// Round money to 2 decimal places, halves away from zero.
///
/// The value is first rounded to 9 places so that float noise such as
/// 1.00499999 (for 1.005) still rounds up, as people expect.
pub fn round2(value: f64) -> f64 {
    let cents = ((value * 100.0) * 1e6).round() / 1e6;
    let rounded = cents.round() / 100.0;
    if rounded == 0.0 {
        0.0 // never -0.0
    } else {
        rounded
    }
}

/// Round a quantity to 3 decimal places.
pub fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// An immutable cost breakdown for one piece, all pieces, or many items.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CostBreakdown {
    pub material_cost: f64,
    /// Labour, overhead and any other non-material costs.
    pub other_cost: f64,
    pub total_cost: f64,
    pub selling_price: f64,
    pub profit: f64,
}

impl CostBreakdown {
    pub fn new(material_cost: f64, other_cost: f64, selling_price: f64) -> Self {
        let material_cost = round2(material_cost);
        let other_cost = round2(other_cost);
        let total_cost = round2(material_cost + other_cost);
        let selling_price = round2(selling_price);

        CostBreakdown { material_cost, other_cost, total_cost, selling_price, profit: round2(selling_price - total_cost) }
    }

    pub fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }

    pub fn plus(&self, other: &Self) -> Self {
        Self::new(
            self.material_cost + other.material_cost,
            self.other_cost + other.other_cost,
            self.selling_price + other.selling_price,
        )
    }

    /// The same breakdown for a number of pieces.
    pub fn times(&self, pieces: i64) -> Self {
        let pieces = pieces as f64;
        Self::new(self.material_cost * pieces, self.other_cost * pieces, self.selling_price * pieces)
    }
}

/// What an amount entered on an item (a material quantity or a cost line)
/// is multiplied by for all of its pieces: the number of pieces when amounts
/// are per piece, or 1 when they are already for all pieces.
pub fn to_all(item: &Item) -> f64 {
    if item.amounts_for_all { 1.0 } else { item.quantity() as f64 }
}

/// What an amount entered on an item is multiplied by for one piece: 1 when
/// amounts are per piece, or 1 / pieces when they are for all pieces.
pub fn to_piece(item: &Item) -> f64 {
    if item.amounts_for_all { 1.0 / item.quantity().max(1) as f64 } else { 1.0 }
}

/// The entered material and other costs, before converting to one piece or
/// all pieces.
fn entered(item: &Item) -> (f64, f64) {
    (
        item.materials.iter().map(|line| line.quantity * line.material.unit_price).sum(),
        item.costs.iter().map(|cost| cost.amount).sum(),
    )
}

/// The selling price for a cost: the fixed price when the item has one
/// (for `pieces` pieces), otherwise the cost plus the margin.
fn selling(item: &Item, cost: f64, pieces: f64) -> f64 {
    match item.fixed_price {
        Some(price) => price * pieces,
        None => cost * (1.0 + item.profit_margin / 100.0),
    }
}

/// The cost of one piece of an item. Every size costs the same.
///
/// The total is rounded once, from the exact amounts (as a spreadsheet does:
/// 115,359 / 42 = 2,746.64), and other costs are the total less materials,
/// so the parts always add up to it.
pub fn per_piece(item: &Item) -> CostBreakdown {
    let (materials, others) = entered(item);
    let total_cost = round2((materials + others) * to_piece(item));
    let material_cost = round2(materials * to_piece(item));
    let other_cost = round2(total_cost - material_cost);

    CostBreakdown::new(material_cost, other_cost, selling(item, total_cost, 1.0))
}

/// The profit margin (% on top of cost): as set, or, for an item with a
/// fixed selling price, worked out from that price.
pub fn margin(item: &Item) -> f64 {
    match item.fixed_price {
        Some(price) => {
            let cost = per_piece(item).total_cost;
            if cost > 0.0 { round2((price / cost - 1.0) * 100.0) } else { 0.0 }
        }
        None => item.profit_margin,
    }
}

/// What a cost is multiplied by to give its selling value (1 + margin, exact
/// for a fixed price).
pub fn markup(item: &Item) -> f64 {
    let one = per_piece(item);
    if one.total_cost > 0.0 { one.selling_price / one.total_cost } else { 1.0 + item.profit_margin / 100.0 }
}

/// The cost of all the pieces of an item, across every size. When amounts
/// are entered for all pieces, these are exactly the amounts entered (so
/// they match the budget they came from); otherwise one piece × pieces.
pub fn all_pieces(item: &Item) -> CostBreakdown {
    if !item.amounts_for_all {
        return per_piece(item).times(item.quantity());
    }
    let (materials, others) = entered(item);
    let material_cost = round2(materials);
    let other_cost = round2(others);
    CostBreakdown::new(material_cost, other_cost, selling(item, material_cost + other_cost, item.quantity() as f64))
}

/// The combined cost of several items, counting every piece.
pub fn total<'a>(items: impl IntoIterator<Item = &'a Item>) -> CostBreakdown {
    items.into_iter().fold(CostBreakdown::zero(), |sum, item| sum.plus(&all_pieces(item)))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::models::{CostLine, Material, MaterialLine};

    /// An item with materials as (unit price, quantity) and costs as amounts.
    pub fn item(materials: &[(f64, f64)], costs: &[(&str, f64)], margin: f64, quantities: [i64; 4]) -> Item {
        Item {
            id: 1,
            project_id: 1,
            name: "Test dress".into(),
            item_type: "dress".into(),
            profit_margin: margin,
            quantities,
            created_at: "2026-03-01 10:00:00".into(),
            materials: materials
                .iter()
                .enumerate()
                .map(|(i, (price, quantity))| MaterialLine {
                    material: Material { id: i as i64 + 1, name: format!("Material {i}"), unit: "metre".into(), unit_price: *price },
                    quantity: *quantity,
                })
                .collect(),
            costs: costs
                .iter()
                .enumerate()
                .map(|(i, (name, amount))| CostLine { id: i as i64 + 1, name: name.to_string(), amount: *amount })
                .collect(),
            sales: Vec::new(),
            amounts_for_all: false,
            fixed_price: None,
        }
    }

    #[test]
    fn amounts_entered_for_all_pieces_give_those_totals_exactly() {
        // A budget sheet: 35 yards at 575 for 45 tops, stitching 31,500, marketing 5,000.
        let mut top = item(&[(575.0, 35.0)], &[("Stitching", 31500.0), ("Marketing", 5000.0)], 0.0, [0, 15, 16, 14]);
        top.amounts_for_all = true;

        let all = all_pieces(&top);
        assert_eq!((all.material_cost, all.other_cost, all.total_cost), (20125.0, 36500.0, 56625.0));
        let one = per_piece(&top);
        assert_eq!((one.material_cost, one.other_cost, one.total_cost), (447.22, 811.11, 1258.33));
        assert_eq!((to_all(&top), to_piece(&top)), (1.0, 1.0 / 45.0));

        // The same amounts entered per piece multiply by the pieces instead.
        top.amounts_for_all = false;
        assert_eq!(all_pieces(&top).other_cost, 36500.0 * 45.0);
    }

    #[test]
    fn matches_the_budget_sheet_to_the_cent() {
        // Pant: materials 42,159 and other costs 73,200 for 42 pieces, sold at 6,000.
        let mut pant = item(&[(1.0, 42159.0)], &[("Stitching", 73200.0)], 0.0, [0, 14, 14, 14]);
        pant.amounts_for_all = true;
        pant.fixed_price = Some(6000.0);

        let one = per_piece(&pant);
        assert_eq!(one.total_cost, 2746.64, "115,359 / 42, rounded once");
        assert_eq!(one.material_cost + one.other_cost, one.total_cost);
        assert_eq!((one.selling_price, one.profit), (6000.0, 3253.36));

        let all = all_pieces(&pant);
        assert_eq!((all.total_cost, all.selling_price, all.profit), (115359.0, 252000.0, 136641.0));
        assert_eq!(margin(&pant), 118.45);
    }

    #[test]
    fn a_fixed_price_per_piece_sets_the_selling_value() {
        let mut dress = item(&[(1000.0, 1.0)], &[("Labour", 500.0)], 20.0, [1, 1, 0, 0]);
        dress.fixed_price = Some(2400.0);
        assert_eq!((per_piece(&dress).selling_price, per_piece(&dress).profit), (2400.0, 900.0));
        assert_eq!(all_pieces(&dress).selling_price, 4800.0);
        assert_eq!(margin(&dress), 60.0, "worked out from the price, not the 20% set before");
    }

    #[test]
    fn calculates_the_cost_of_one_piece() {
        // 2.5 m × 800 + 1 zip × 150 = 2150; labour 1500 + overhead 350 = 1850.
        let dress = item(&[(800.0, 2.5), (150.0, 1.0)], &[("Labour", 1500.0), ("Overhead", 350.0)], 25.0, [1, 0, 0, 0]);
        let cost = per_piece(&dress);

        assert_eq!(cost.material_cost, 2150.0);
        assert_eq!(cost.other_cost, 1850.0);
        assert_eq!(cost.total_cost, 4000.0);
        assert_eq!(cost.selling_price, 5000.0);
        assert_eq!(cost.profit, 1000.0);
    }

    #[test]
    fn every_piece_costs_the_same_across_sizes() {
        let dress = item(&[(100.0, 2.0)], &[("Labour", 300.0)], 50.0, [2, 3, 4, 1]);
        let cost = all_pieces(&dress);

        assert_eq!(dress.quantity(), 10);
        assert_eq!(cost.total_cost, 5000.0);
        assert_eq!(cost.selling_price, 7500.0);
        assert_eq!(cost.profit, 2500.0);
    }

    #[test]
    fn totals_several_items_counting_every_piece() {
        let a = item(&[(100.0, 1.0)], &[], 0.0, [2, 0, 0, 0]);
        let b = item(&[], &[("Labour", 50.0)], 100.0, [0, 0, 0, 3]);

        let sum = total([&a, &b]);
        assert_eq!(sum.total_cost, 350.0);
        assert_eq!(sum.selling_price, 500.0);
    }

    #[test]
    fn rounds_money_to_two_places() {
        assert_eq!(round2(1.005), 1.01);
        assert_eq!(round2(2.675), 2.68);
        assert_eq!(round2(-0.001), 0.0);

        let odd = item(&[(33.333, 1.0)], &[], 12.5, [1, 0, 0, 0]);
        let cost = per_piece(&odd);
        assert_eq!(cost.material_cost, 33.33);
        assert_eq!(cost.selling_price, 37.5);
    }
}
