//! The economy keeps only the last complete census and one incoming batch.
use crate::{
    Goods,
    market::{Order, clear},
};
use alloc::{string::String, vec, vec::Vec};
use serde::{Deserialize, Serialize};

const CASH: u64 = 1_000_000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Country {
    pub tax: u64,
    pub treasury: u64,
    cash: u64,
    pub stock: Goods,
    pub food_gap: u64,
    pub receipts: u64,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Columns {
    pub residents: Vec<u64>,
    pub workers: Vec<u64>,
}

impl Columns {
    fn valid(&self, n: usize) -> bool {
        self.residents.len() == n
            && self.workers.len() == n
            && self
                .residents
                .iter()
                .zip(&self.workers)
                .all(|(&r, &w)| w <= r)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    month: u64,
    next: usize,
    parts: usize,
    total: u64,
    workforce: u64,
    columns: Columns,
}

impl Batch {
    fn valid(&self, month: u64, n: usize) -> bool {
        let filled = self.columns.residents.len();
        self.month == month
            && self.parts <= n
            && self.next > 0
            && self.next < self.parts
            && self.next <= filled
            && filled + (self.parts - self.next) <= n
            && self.columns.valid(filled)
            && self.workforce <= self.total
            && self.columns.residents.iter().sum::<u64>() <= self.total
            && self.columns.workers.iter().sum::<u64>() <= self.workforce
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    map: String,
    layout: u64,
    month: u64,
    part: usize,
    parts: usize,
    offset: usize,
    total: u64,
    workforce: u64,
    residents: Vec<u64>,
    workers: Vec<u64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accounts {
    pub map: String,
    pub layout: u64,
    pub year: u64,
    pub months: u64,
    pub owners: Vec<usize>,
    pub markets: Vec<Country>,
    pub current: Columns,
    pending: Option<Batch>,
    pub production: Goods,
    pub imports: u64,
    // Subsequent transfers must not change the recorded output for the last month.
    active: Vec<u8>,
}

fn output(i: usize, workers: u64) -> Goods {
    let batches = workers / 100;
    let farms = batches * (4 + i as u64 % 5) / 10;
    let mills = (batches - farms) / 2;
    let mines = batches - farms - mills;
    let steel = mines / 2;
    [farms * 4, mills * 2, mines, steel, steel / 2]
}

impl Accounts {
    pub fn new(map: String, layout: u64, year: u64, owners: Vec<usize>, countries: usize) -> Self {
        Self {
            map,
            layout,
            year,
            months: 0,
            active: vec![0; owners.len().div_ceil(8)],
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
                countries
            ],
            current: Columns::default(),
            pending: None,
            production: [0; 5],
            imports: 0,
        }
    }

    pub fn ready(&self) -> bool {
        !self.current.workers.is_empty()
    }

    fn expected_month(&self) -> u64 {
        let elapsed = self.months + u64::from(self.ready());
        (self.year + elapsed / 12) * 100 + elapsed % 12 + 1
    }

    pub fn valid(&self, n: usize, countries: usize) -> bool {
        let cash = CASH * countries as u64;
        (1..=9999).contains(&self.year)
            && self.months < 12 * (10000 - self.year)
            && n > 0
            && countries > 0
            && self.owners.len() == n
            && self.owners.iter().all(|&owner| owner <= countries)
            && self.active.len() == n.div_ceil(8)
            && self.markets.len() == countries
            && self
                .markets
                .iter()
                .all(|c| c.tax <= 50 && c.cash <= cash && c.treasury <= cash && c.receipts <= cash)
            && self
                .markets
                .iter()
                .map(|c| c.cash + c.treasury)
                .sum::<u64>()
                == cash
            && self.imports <= cash
            && self.current.valid(if self.ready() { n } else { 0 })
            && (self.ready() || self.months == 0)
            && self
                .pending
                .as_ref()
                .is_none_or(|b| b.valid(self.expected_month(), n))
    }

    pub fn last_output(&self, i: usize) -> Goods {
        if self.ready() && self.active[i / 8] & (1 << (i % 8)) != 0 {
            output(i, self.current.workers[i])
        } else {
            [0; 5]
        }
    }

    // An incomplete batch never mutates the latest published figures. The kernel
    // delivers parts in order and snapshots both this cursor and the event queue.
    pub fn receive(&mut self, part: Part) -> bool {
        let n = self.owners.len();
        if part.map != self.map
            || part.layout != self.layout
            || part.month != self.expected_month()
            || part.parts > n
            || part.part >= part.parts
            || part.residents.is_empty()
            || part.residents.len() != part.workers.len()
            || part.residents.iter().zip(&part.workers).any(|(r, w)| w > r)
        {
            return false;
        }
        let initial = !self.ready();
        let b = self.pending.get_or_insert_with(|| Batch {
            month: part.month,
            next: 0,
            parts: part.parts,
            total: part.total,
            workforce: part.workforce,
            columns: Columns::default(),
        });
        if b.month != part.month
            || b.next != part.part
            || b.parts != part.parts
            || b.total != part.total
            || b.workforce != part.workforce
            || part.offset != b.columns.residents.len()
            || part.offset + part.residents.len() > n
        {
            return false;
        }
        b.columns.residents.extend(part.residents);
        b.columns.workers.extend(part.workers);
        b.next += 1;
        if b.next < b.parts {
            return b.valid(part.month, n);
        }
        if !b.columns.valid(n)
            || b.total != b.columns.residents.iter().sum::<u64>()
            || b.workforce != b.columns.workers.iter().sum::<u64>()
        {
            return false;
        }
        self.current = self.pending.take().unwrap().columns;
        if !initial {
            self.close();
        }
        true
    }

    fn close(&mut self) {
        self.months += 1;
        self.active.fill(0);
        self.production = [0; 5];
        self.imports = 0;
        let mut demand = vec![0; self.markets.len()];
        for (i, &owner) in self.owners.iter().enumerate() {
            if owner == 0 {
                continue;
            }
            self.active[i / 8] |= 1 << (i % 8);
            let id = owner - 1;
            demand[id] += self.current.residents[i].div_ceil(100);
            let goods = output(i, self.current.workers[i]);
            let stock = &mut self.markets[id].stock;
            for (j, n) in goods.iter().enumerate() {
                self.production[j] += n;
                stock[j] += n;
            }
            stock[2] -= 2 * goods[3];
            stock[3] -= 2 * goods[4];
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
    }
}
