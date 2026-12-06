//! Cart pricing. All money is integer minor units (cents); tax rates are basis
//! points (825 = 8.25%). This is the single source of truth for totals — the UI
//! asks the server for a quote instead of re-implementing the maths.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Discount {
    None,
    /// Basis points, 1000 = 10%.
    Percent(i64),
    /// Minor units.
    Amount(i64),
}

impl Discount {
    fn apply(self, base: i64) -> i64 {
        let d = match self {
            Discount::None => 0,
            Discount::Percent(bp) => {
                div_round(base as i128 * bp.clamp(0, 10_000) as i128, 10_000) as i64
            }
            Discount::Amount(a) => a,
        };
        d.clamp(0, base.max(0))
    }
}

/// Integer division rounding half away from zero.
pub fn div_round(n: i128, d: i128) -> i128 {
    if d == 0 {
        return 0;
    }
    let q = n / d;
    let r = n % d;
    if r.abs() * 2 >= d.abs() {
        q + if (n < 0) ^ (d < 0) { -1 } else { 1 }
    } else {
        q
    }
}

pub struct LineIn {
    pub unit_price: i64,
    pub qty: f64,
    pub discount: Discount,
    pub tax_rate: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LineOut {
    /// unit price × qty
    pub gross: i64,
    /// line discount plus this line's share of the order discount
    pub discount: i64,
    pub tax: i64,
    /// what the customer pays for this line
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Totals {
    pub subtotal: i64,
    pub discount: i64,
    pub tax: i64,
    pub total: i64,
    pub lines: Vec<LineOut>,
}

pub fn compute(lines: &[LineIn], order: Discount, tax_inclusive: bool) -> Totals {
    let gross: Vec<i64> = lines
        .iter()
        .map(|l| (l.unit_price as f64 * l.qty).round() as i64)
        .collect();
    let line_disc: Vec<i64> = lines
        .iter()
        .zip(&gross)
        .map(|(l, &g)| l.discount.apply(g))
        .collect();
    let net: Vec<i64> = gross.iter().zip(&line_disc).map(|(g, d)| g - d).collect();
    let net_sum: i64 = net.iter().sum();

    // Spread the order-level discount across lines in proportion to their value
    // so tax is computed on what was actually charged.
    let order_disc = order.apply(net_sum);
    let mut alloc = vec![0i64; lines.len()];
    if order_disc > 0 && net_sum > 0 {
        let mut given = 0;
        for (i, &n) in net.iter().enumerate() {
            alloc[i] = (order_disc as i128 * n as i128 / net_sum as i128) as i64;
            given += alloc[i];
        }
        let mut order_idx: Vec<usize> = (0..lines.len()).collect();
        order_idx.sort_by_key(|&i| std::cmp::Reverse(net[i]));
        let mut rem = order_disc - given;
        let mut k = 0;
        while rem > 0 && k < order_idx.len() * 4 {
            let i = order_idx[k % order_idx.len()];
            if alloc[i] < net[i] {
                alloc[i] += 1;
                rem -= 1;
            }
            k += 1;
        }
    }

    let mut out = Vec::with_capacity(lines.len());
    for (i, l) in lines.iter().enumerate() {
        let after = net[i] - alloc[i];
        let rate = l.tax_rate.max(0) as i128;
        let (tax, total) = if tax_inclusive {
            let ex = div_round(after as i128 * 10_000, 10_000 + rate) as i64;
            (after - ex, after)
        } else {
            let t = div_round(after as i128 * rate, 10_000) as i64;
            (t, after + t)
        };
        out.push(LineOut {
            gross: gross[i],
            discount: line_disc[i] + alloc[i],
            tax,
            total,
        });
    }

    Totals {
        subtotal: out.iter().map(|l| l.gross).sum(),
        discount: out.iter().map(|l| l.discount).sum(),
        tax: out.iter().map(|l| l.tax).sum(),
        total: out.iter().map(|l| l.total).sum(),
        lines: out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(price: i64, qty: f64, rate: i64) -> LineIn {
        LineIn {
            unit_price: price,
            qty,
            discount: Discount::None,
            tax_rate: rate,
        }
    }

    #[test]
    fn exclusive_tax() {
        let t = compute(
            &[line(450, 2.0, 825), line(350, 1.0, 0)],
            Discount::None,
            false,
        );
        assert_eq!(t.subtotal, 1250);
        assert_eq!(t.tax, 74); // 900 * 8.25% = 74.25
        assert_eq!(t.total, 1324);
    }

    #[test]
    fn inclusive_tax() {
        let t = compute(&[line(1100, 1.0, 1000)], Discount::None, true);
        assert_eq!(t.total, 1100);
        assert_eq!(t.tax, 100);
    }

    #[test]
    fn order_discount_is_allocated_exactly() {
        let t = compute(
            &[line(333, 1.0, 0), line(333, 1.0, 0), line(334, 1.0, 0)],
            Discount::Amount(100),
            false,
        );
        assert_eq!(t.discount, 100);
        assert_eq!(t.total, 900);
        assert_eq!(t.lines.iter().map(|l| l.discount).sum::<i64>(), 100);
    }

    #[test]
    fn percent_discounts_and_clamping() {
        let mut l = line(1000, 1.0, 0);
        l.discount = Discount::Percent(2500);
        let t = compute(&[l], Discount::Percent(1000), false);
        assert_eq!(t.total, 675); // 1000 -25% = 750, -10% = 675
        let t = compute(&[line(500, 1.0, 0)], Discount::Amount(9999), false);
        assert_eq!(t.total, 0);
    }

    #[test]
    fn weighed_items_round_to_cents() {
        let t = compute(&[line(189, 1.234, 0)], Discount::None, false);
        assert_eq!(t.total, 233); // 233.226
    }

    #[test]
    fn rounding_helper() {
        assert_eq!(div_round(5, 2), 3);
        assert_eq!(div_round(-5, 2), -3);
        assert_eq!(div_round(4, 3), 1);
    }
}
