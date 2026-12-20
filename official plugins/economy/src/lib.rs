#![no_std]
//! Deterministic two-country experiment. The host and the guest use this same engine.
extern crate alloc;

pub mod atlas;
mod commands;
mod market;
mod settlement;

use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

pub type Goods = [u64; 5];
pub type Workforce = [u64; 6];
const GRAIN: usize = 0;
const CLOTH: usize = 1;
const STEEL: usize = 3;
const ARMS: usize = 4;
const COUNTRIES: usize = 2;
const REGIONS: usize = 6;
const PLANTS: usize = 10;
const GOV: usize = REGIONS;
const FIRM: usize = GOV + COUNTRIES;
const OWNERS: usize = FIRM + PLANTS;
const MAX_STOCK: u64 = 100_000_000;
const EXPANSION_COST: u64 = 60;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    pub residents: Workforce,
    workers: Workforce,
    household_cash: u64,
    treasury_cash: u64,
    reserve: u64,
    working_capital: u64,
    tax: u64,
    grain_reserve: u64,
    pub plants: [Site; PLANTS],
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub region: usize,
    pub good: usize,
    capacity: u64,
    public: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    price: u64,
    jobs: u64,
    wage: u64,
    input: Goods,
}

pub type Recipes = [Recipe; 5];

impl Opening {
    pub fn valid(&self, recipes: &Recipes) -> bool {
        self.residents
            .iter()
            .zip(self.workers)
            .all(|(&r, w)| (1..=100).contains(&r) && w <= r)
            && [
                self.household_cash,
                self.treasury_cash,
                self.working_capital,
            ]
            .iter()
            .all(|v| (1..=1_000_000).contains(v))
            && self.reserve <= self.treasury_cash
            && self.tax <= 50
            && self.grain_reserve <= 10000
            && self
                .plants
                .iter()
                .all(|p| p.region < REGIONS && p.good < 5 && (1..=100).contains(&p.capacity))
            && recipes.iter().enumerate().all(|(output, r)| {
                (1..=1000).contains(&r.price)
                    && (1..=100).contains(&r.jobs)
                    && (1..=1000).contains(&r.wage)
                    && r.input[output] == 0
                    && r.input.iter().all(|n| *n <= 100)
            })
    }

    fn money(&self) -> u64 {
        self.household_cash * REGIONS as u64
            + self.treasury_cash * 2
            + self.working_capital * PLANTS as u64
    }

    fn country(&self, owner: usize) -> usize {
        match owner {
            0..GOV => owner / 3,
            GOV..FIRM => owner - GOV,
            _ => self.plants[owner - FIRM].region / 3,
        }
    }
}

#[derive(Default, Copy, Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub cash: u64,
    pub stock: Goods,
    // Hundredths of a unit of grain, carried across month boundaries.
    decay: u64,
}

#[derive(Default, Copy, Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Firm {
    pub ask: u64,
    pub capacity: u64,
    pub target: u64,
    pub output: u64,
    pub tax_carry: u64,
    pub public: bool,
    pub suspended: bool,
    pub constrained: u64,
    pub shortage_days: u64,
    pub earnings: i64,
}

#[derive(Copy, Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Purchase {
    pub good: usize,
    pub units: u64,
    pub limit: u64,
}

impl Purchase {
    fn valid(self) -> bool {
        self.good < 5 && (1..=1000).contains(&self.units) && (1..=1000).contains(&self.limit)
    }
    pub fn escrow(self) -> u64 {
        self.units * self.limit
    }
}

#[derive(Default, Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Day {
    pub produced: Goods,
    pub used: Goods,
    pub sold: Goods,
    pub value: Goods,
    pub imports: [Goods; 2],
    pub food_gap: Workforce,
    pub unfunded_food: Workforce,
    pub cloth_gap: Workforce,
    pub employed: Workforce,
    pub tax: [u64; 2],
    pub wages: [u64; 2],
    pub procurement: [Goods; 2],
    pub spent: [u64; 2],
    pub dividends: [u64; 2],
    pub remitted: [u64; 2],
    pub loss: u64,
    pub gdp: [i64; 2],
}

#[derive(Default, Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Month {
    pub gdp: [i64; 2],
    pub food_gap: [u64; 2],
    pub tax: [u64; 2],
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub day: u64,
    pub accounts: [Account; OWNERS],
    pub firms: [Firm; PLANTS],
    pub workers: Workforce,
    pub tax: [u64; 2],
    pub orders: [Option<Purchase>; 2],
    pub trade_open: bool,
    pub reference_cents: Goods,
    pub last: Day,
    pub current: Month,
    pub history: Vec<Month>,
}

impl State {
    pub fn new(o: &Opening, recipes: &Recipes) -> Self {
        let mut accounts = [Account::default(); OWNERS];
        for a in &mut accounts[..GOV] {
            a.cash = o.household_cash;
        }
        for a in &mut accounts[GOV..FIRM] {
            a.cash = o.treasury_cash;
            a.stock[GRAIN] = o.grain_reserve;
        }
        let firms = core::array::from_fn(|i| {
            let site = &o.plants[i];
            let a = &mut accounts[FIRM + i];
            a.cash = o.working_capital;
            // A day's output for the first auction and a day's inputs as a buffer.
            a.stock = recipes[site.good].input.map(|n| n * site.capacity);
            a.stock[site.good] = site.capacity;
            Firm {
                ask: recipes[site.good].price,
                capacity: site.capacity,
                target: site.capacity,
                public: site.public,
                ..Firm::default()
            }
        });
        Self {
            day: 0,
            accounts,
            firms,
            workers: o.workers,
            tax: [o.tax; 2],
            orders: [None; 2],
            trade_open: true,
            reference_cents: core::array::from_fn(|g| recipes[g].price * 100),
            last: Day::default(),
            current: Month::default(),
            history: Vec::new(),
        }
    }

    pub fn money(&self) -> u64 {
        self.accounts.iter().map(|a| a.cash).sum::<u64>()
            + self
                .orders
                .iter()
                .flatten()
                .map(|v| v.escrow())
                .sum::<u64>()
    }

    pub fn stocks(&self) -> Goods {
        core::array::from_fn(|g| self.accounts.iter().map(|a| a.stock[g]).sum())
    }

    pub fn valid(&self, o: &Opening) -> bool {
        self.day <= 1_000_000
            && self.history.len() as u64 == (self.day / 30).min(12)
            && self.workers.iter().zip(o.residents).all(|(&w, r)| w <= r)
            && self.tax.iter().all(|&v| v <= 50)
            && self
                .reference_cents
                .iter()
                .all(|p| (100..=100_000).contains(p))
            && self
                .last
                .unfunded_food
                .iter()
                .zip(self.last.food_gap)
                .all(|(&u, gap)| u <= gap)
            && self.orders.iter().flatten().all(|p| p.valid())
            && self.accounts.iter().all(|a| {
                a.cash <= o.money() && a.decay < 100 && a.stock.iter().all(|&v| v <= MAX_STOCK)
            })
            && self.money() == o.money()
            && self.firms.iter().zip(&o.plants).all(|(f, p)| {
                (p.capacity..=p.capacity * 3).contains(&f.capacity)
                    && (1..=1000).contains(&f.ask)
                    && (!p.public || f.public)
                    && (f.public || !f.suspended)
                    && f.target <= f.capacity
                    && f.output <= f.capacity
                    && f.tax_carry < 100
                    && f.constrained <= 4
                    && f.shortage_days <= 7
                    && f.earnings.unsigned_abs() <= 1_000_000_000
            })
            && self.current.valid()
            && self.history.iter().all(Month::valid)
            && self.last.valid()
    }
}

impl Month {
    fn valid(&self) -> bool {
        self.gdp.iter().all(|v| v.unsigned_abs() <= 100_000_000_000)
            && self.tax.iter().all(|&v| v <= 10_000_000_000)
            && self.food_gap.iter().all(|&v| v <= 900)
    }
}

impl Day {
    fn valid(&self) -> bool {
        self.food_gap.iter().all(|&v| v <= 10)
            && self.cloth_gap.iter().all(|&v| v <= 2)
            && self.employed.iter().all(|&v| v <= 100)
            && self.gdp.iter().all(|v| v.unsigned_abs() <= 10_000_000_000)
            && self.produced.iter().all(|&v| v <= 1000)
            && self
                .sold
                .iter()
                .chain(&self.used)
                .chain(self.imports.iter().flatten())
                .all(|&v| v <= 1_000_000)
            && self
                .value
                .iter()
                .chain(&self.tax)
                .chain(&self.wages)
                .chain(&self.spent)
                .chain(&self.dividends)
                .chain(&self.remitted)
                .all(|&v| v <= 1_000_000_000)
            && self.procurement.iter().flatten().all(|&v| v <= 1000)
            && self.loss <= 18_000_000
    }
}
