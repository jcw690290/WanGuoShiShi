//! Monthly national cooperatives for the 1913 scenario.
use crate::{
    Goods,
    market::{Order, clear},
};
use alloc::{vec, vec::Vec};
use serde::{Deserialize, Serialize};

const COUNTRIES: usize = 47;
const REGIONS: usize = 660;
const CASH: u64 = 1_000_000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Country {
    pub tax: u64,
    pub treasury: u64,
    pub cash: u64,
    pub stock: Goods,
    pub food_gap: u64,
    pub receipts: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Atlas {
    pub months: u64,
    pub owners: Vec<u8>,
    pub markets: Vec<Country>,
    pub workers: u64,
    pub production: Goods,
    pub imports: u64,
    // One bit per province. Later transfers don't rewrite last month's production.
    active: Vec<u8>,
}

// Pinned to 3.1.0. Reject divergent census totals before posting the month.
pub fn population(base: u64, months: u64) -> (u64, u64) {
    let residents = base + base * months / 2000;
    (residents, residents * 40 / 100)
}

// One batch per hundred workers. Profiles are synthetic, stable in layout 1.
fn output(i: usize, workers: u64) -> Goods {
    let batches = workers / 100;
    let farms = batches * (4 + i as u64 % 5) / 10;
    let mills = (batches - farms) / 2;
    let mines = batches - farms - mills;
    let steel = mines / 2;
    [farms * 4, mills * 2, mines, steel, steel / 2]
}

impl Atlas {
    pub fn new(owners: Vec<u8>, base: &[u64]) -> Option<Self> {
        if base.len() != REGIONS || !base.iter().all(|n| (1..=100_000).contains(n)) {
            return None;
        }
        let world = Self {
            months: 0,
            owners,
            markets: vec![
                Country {
                    tax: 10,
                    treasury: 0,
                    cash: CASH,
                    stock: [0; 5],
                    food_gap: 0,
                    receipts: 0
                };
                COUNTRIES
            ],
            workers: base.iter().map(|&n| population(n, 0).1).sum(),
            production: [0; 5],
            imports: 0,
            active: vec![0; REGIONS.div_ceil(8)],
        };
        world.valid().then_some(world)
    }
    pub fn valid(&self) -> bool {
        self.months < 100_000
            && self.owners.len() == REGIONS
            && self.owners.iter().all(|&o| o as usize <= COUNTRIES)
            && self.active.len() == REGIONS.div_ceil(8)
            && self.markets.len() == COUNTRIES
            && self.markets.iter().all(|c| {
                c.tax <= 50
                    && c.cash <= CASH * 47
                    && c.treasury <= CASH * 47
                    && c.stock.iter().all(|&n| n <= 10_000_000_000_000)
                    && c.food_gap <= 100_000_000
                    && c.receipts <= CASH * 47
            })
            && self
                .markets
                .iter()
                .map(|c| c.cash + c.treasury)
                .sum::<u64>()
                == CASH * 47
            && self.workers <= 2_000_000_000
            && self.production.iter().all(|&n| n <= 100_000_000)
            && self.imports <= CASH * 47
    }
    pub fn last_output(&self, i: usize, workers: u64) -> Goods {
        if self.active[i / 8] & (1 << (i % 8)) != 0 {
            output(i, workers)
        } else {
            [0; 5]
        }
    }
    pub fn close(&mut self, base: &[u64], census: (u64, u64)) -> bool {
        if base.len() != REGIONS || self.months >= 99_999 {
            return false;
        }
        self.months += 1;
        self.workers = 0;
        self.active.fill(0);
        self.production = [0; 5];
        self.imports = 0;
        let mut total = 0;
        let mut demand = [0; COUNTRIES];
        for (i, (&n, &owner)) in base.iter().zip(&self.owners).enumerate() {
            let (residents, workers) = population(n, self.months);
            total += residents;
            self.workers += workers;
            if owner == 0 {
                continue;
            }
            self.active[i / 8] |= 1 << (i % 8);
            let id = owner as usize - 1;
            demand[id] += residents.div_ceil(100);
            let goods = output(i, workers);
            let stock = &mut self.markets[id].stock;
            for (j, n) in goods.iter().enumerate() {
                self.production[j] += n;
                stock[j] += n;
            }
            stock[2] -= 2 * goods[3];
            stock[3] -= 2 * goods[4];
        }
        if (total, self.workers) != census {
            return false;
        }
        let mut bids = Vec::new();
        let mut asks = Vec::new();
        for (id, c) in self.markets.iter().enumerate() {
            let need = demand[id];
            let order = |units: u64| Order {
                id,
                country: id,
                price: 2,
                units: units.min(100_000_000),
            };
            if c.stock[0] < need {
                bids.push(order((need - c.stock[0]).min(c.cash / 2)));
            } else if need > 0 {
                asks.push(order(c.stock[0] - need));
            }
        }
        for t in clear(&bids, &asks, true) {
            let cost = t.units * t.price;
            self.markets[t.buyer].cash -= cost;
            self.markets[t.seller].cash += cost;
            self.markets[t.buyer].stock[0] += t.units;
            self.markets[t.seller].stock[0] -= t.units;
            self.imports += t.units;
        }
        for (c, need) in self.markets.iter_mut().zip(demand) {
            let eaten = need.min(c.stock[0]);
            c.food_gap = need - eaten;
            c.stock[0] -= eaten;
            c.stock[1] = c.stock[1].saturating_sub(need / 5);
            c.receipts = (eaten * 2 * c.tax / 100).min(c.cash);
            c.cash -= c.receipts;
            c.treasury += c.receipts;
            let purchased = c.stock[4].min(c.treasury / 10).min(need / 50);
            c.stock[4] -= purchased;
            c.treasury -= purchased * 10;
            c.cash += purchased * 10;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ledger_and_materials_balance_for_a_century() {
        let base = vec![25_000; REGIONS];
        let mut world =
            Atlas::new((0..REGIONS).map(|i| 1 + (i % 5) as u8).collect(), &base).unwrap();
        for m in 1..=1200 {
            let (n, w) = population(base[0], m);
            let before = world.markets.clone();
            assert!(world.close(&base, (n * 660, w * 660)));
            assert!(world.valid());
            let mut delta = [0i64; 5];
            for (c, b) in world.markets.iter().zip(before) {
                for (j, x) in delta.iter_mut().enumerate() {
                    *x += c.stock[j] as i64 - b.stock[j] as i64;
                }
                delta[4] += (b.treasury + c.receipts - c.treasury) as i64 / 10;
            }
            let [g, cloth, ore, steel, arms] = world.production.map(|n| n as i64);
            let gap = world.markets.iter().map(|c| c.food_gap).sum::<u64>();
            assert_eq!(delta[0], g - (660 * n.div_ceil(100) - gap) as i64);
            assert!(delta[1] <= cloth);
            assert_eq!(delta[2..], [ore - 2 * steel, steel - 2 * arms, arms]);
            if m == 1 {
                assert!(world.imports > 0)
            }
        }
    }
}
