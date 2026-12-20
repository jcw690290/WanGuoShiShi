use super::*;
use crate::market::{Order, clear};

struct Auction {
    bids: Vec<Order>,
    asks: Vec<Order>,
}

fn needs(residents: u64, good: usize) -> u64 {
    match good {
        GRAIN => residents.div_ceil(10),
        CLOTH => residents.div_ceil(50),
        _ => 0,
    }
}

impl State {
    pub fn settle(&mut self, o: &Opening, recipes: &Recipes) -> Result<(), &'static str> {
        if self.day >= 1_000_000 {
            return Err("end_of_scenario");
        }
        self.day += 1;
        self.last = Day::default();
        let before = self.stocks();
        let mut books: [Auction; 5] = core::array::from_fn(|_| Auction {
            bids: Vec::new(),
            asks: Vec::new(),
        });
        self.plan(o, recipes, &mut books);
        let mut shortage = [[false; 5]; 2];
        for (g, book) in books.iter().enumerate() {
            self.auction(o, g, book, &mut shortage);
            // Thin trading gets proportionately less influence. An unfilled quote
            // cannot move the reference, and baseline GDP remains comparable.
            let sold = self.last.sold[g];
            if sold > 0 {
                let normal: u64 = o
                    .plants
                    .iter()
                    .filter(|p| p.good == g)
                    .map(|p| p.capacity)
                    .sum();
                let weight = normal.max(sold);
                let weighted = self.reference_cents[g] * (weight - sold) + self.last.value[g] * 100;
                self.reference_cents[g] = (weighted + weight / 2) / weight;
            }
        }
        // Explicit orders were funded at submission. Release unfilled units and price improvement.
        for c in 0..2 {
            if let Some(p) = self.orders[c].take() {
                self.accounts[GOV + c].cash += p.escrow() - self.last.spent[c];
            } else {
                let delivered = self.last.procurement[c][ARMS];
                self.accounts[GOV + c].stock[ARMS] -= delivered;
                self.last.used[ARMS] += delivered;
            }
        }
        self.produce(o, recipes, shortage);
        self.consume(o);
        self.close(o);

        let after = self.stocks();
        for g in 0..5 {
            let losses = if g == GRAIN { self.last.loss } else { 0 };
            if before[g] + self.last.produced[g] != after[g] + self.last.used[g] + losses {
                return Err("unbalanced_goods");
            }
        }
        if !self.valid(o) {
            return Err("invalid_close");
        }
        Ok(())
    }

    fn plan(&mut self, o: &Opening, recipes: &Recipes, books: &mut [Auction; 5]) {
        for (id, a) in self.accounts.iter().enumerate() {
            let country = o.country(id);
            let mut available = a.cash;
            let mut demand = [0; 5];
            match id {
                0..GOV => {
                    for g in [GRAIN, CLOTH] {
                        demand[g] = needs(o.residents[id], g).saturating_sub(a.stock[g]);
                    }
                }
                GOV..FIRM => {
                    if let Some(p) = self.orders[country] {
                        books[p.good].bids.push(Order {
                            id,
                            country,
                            units: p.units,
                            price: p.limit,
                        });
                        continue;
                    }
                    available = available.saturating_sub(o.reserve);
                    demand[ARMS] = 1;
                }
                _ => {
                    let i = id - FIRM;
                    let site = &o.plants[i];
                    let g = site.good;
                    let f = &self.firms[i];
                    let recipe = &recipes[g];
                    books[g].asks.push(Order {
                        id,
                        country,
                        units: a.stock[g],
                        price: f.ask,
                    });
                    if f.suspended {
                        continue;
                    }
                    // Bids use opening cash only. Reserve wages before purchasing inputs.
                    available = available.saturating_sub(f.target * recipe.wage);
                    for (k, n) in recipe.input.iter().enumerate() {
                        demand[k] = (2 * f.target * n).saturating_sub(a.stock[k]);
                    }
                    if !f.public
                        && g != STEEL
                        && f.shortage_days >= 5
                        && f.earnings > 0
                        && f.capacity < site.capacity * 3
                        && a.stock[STEEL] == 0
                        && available >= o.working_capital + EXPANSION_COST + recipes[STEEL].price
                    {
                        demand[STEEL] = demand[STEEL].max(1);
                    }
                }
            }
            // Stable priority: food before cloth, and input goods in catalogue order.
            for (g, wanted) in demand.into_iter().enumerate() {
                let price = recipes[g].price;
                let units = wanted.min(available / price);
                if id < GOV && g == GRAIN {
                    self.last.unfunded_food[id] = wanted - units;
                }
                if units > 0 {
                    books[g].bids.push(Order {
                        id,
                        country,
                        units,
                        price,
                    });
                    available -= units * price;
                }
            }
        }
    }

    fn auction(&mut self, o: &Opening, g: usize, book: &Auction, shortage: &mut [[bool; 5]; 2]) {
        let mut pending = [0; 2];
        for b in &book.bids {
            pending[b.country] += b.units
        }
        for t in clear(&book.bids, &book.asks, self.trade_open) {
            let (b, s) = (t.buyer, t.seller);
            let (to, from) = (o.country(b), o.country(s));
            let amount = t.price * t.units;
            pending[to] -= t.units;
            self.accounts[b].stock[g] += t.units;
            self.accounts[s].stock[g] -= t.units;
            if !(GOV..FIRM).contains(&b) || self.orders[to].is_none() {
                self.accounts[b].cash -= amount;
            }
            if (GOV..FIRM).contains(&b) {
                self.last.procurement[to][g] += t.units;
                self.last.spent[to] += amount;
            } else if b >= FIRM {
                self.firms[b - FIRM].earnings -= amount as i64;
            }
            let seller = &mut self.firms[s - FIRM];
            let base = amount * self.tax[from] + seller.tax_carry;
            let tax = base / 100;
            seller.tax_carry = base % 100;
            self.accounts[s].cash += amount - tax;
            seller.earnings += (amount - tax) as i64;
            self.accounts[GOV + from].cash += tax;
            self.last.tax[from] += tax;
            self.last.sold[g] += t.units;
            self.last.value[g] += amount;
            if to != from {
                self.last.imports[to][g] += t.units
            }
        }
        for c in 0..2 {
            shortage[c][g] = pending[c] > 0 || (self.trade_open && pending[1 - c] > 0);
        }
    }

    fn produce(&mut self, o: &Opening, recipes: &Recipes, shortage: [[bool; 5]; 2]) {
        for (i, site) in o.plants.iter().enumerate() {
            let (r, g) = (site.region, site.good);
            let c = r / 3;
            let recipe = &recipes[g];
            let f = &mut self.firms[i];
            let a = &mut self.accounts[FIRM + i];
            let jobs = (self.workers[r] - self.last.employed[r]) / recipe.jobs;
            let funds = a.cash / recipe.wage;
            let mut raw = u64::MAX;
            let mut cost = 0;
            for (k, &n) in recipe.input.iter().enumerate() {
                if n > 0 {
                    raw = raw.min(a.stock[k] / n);
                    cost += n * recipes[k].price;
                }
            }
            let made = if f.suspended {
                0
            } else {
                f.target.min(jobs).min(funds).min(raw)
            };
            f.output = made;
            f.constrained = if f.suspended {
                4
            } else if made == f.target {
                0
            } else if made == raw {
                1
            } else if made == jobs {
                2
            } else {
                3
            };
            for (k, &n) in recipe.input.iter().enumerate() {
                a.stock[k] -= n * made;
                self.last.used[k] += n * made;
            }
            a.stock[g] += made;
            self.last.produced[g] += made;
            self.last.gdp[c] += (recipe.price as i64 - cost as i64) * made as i64;
            let wages = made * recipe.wage;
            a.cash -= wages;
            f.earnings -= wages as i64;
            self.last.employed[r] += made * recipe.jobs;
            self.last.wages[c] += wages;
            f.shortage_days = if shortage[c][g] && made == f.capacity {
                (f.shortage_days + 1).min(7)
            } else {
                0
            };
            // Do not let unsold output grow without limit. Resume when stocks fall.
            if self.day.is_multiple_of(7) {
                f.target = (2 * f.capacity).saturating_sub(a.stock[g]).min(f.capacity);
            }
            self.accounts[r].cash += wages;
        }
        for (i, site) in o.plants.iter().enumerate() {
            let f = self.firms[i];
            if !f.public
                && site.good != STEEL
                && f.shortage_days >= 7
                && f.earnings > 0
                && self.expand(o, i, FIRM + i, o.working_capital).is_ok()
            {
                self.last.used[STEEL] += 1;
                self.firms[i].shortage_days = 0;
            }
        }
    }

    fn consume(&mut self, o: &Opening) {
        for r in 0..REGIONS {
            for g in [GRAIN, CLOTH] {
                let need = needs(o.residents[r], g);
                let stock = &mut self.accounts[r].stock[g];
                let used = need.min(*stock);
                *stock -= used;
                self.last.used[g] += used;
                if g == GRAIN {
                    self.last.food_gap[r] = need - used
                } else {
                    self.last.cloth_gap[r] = need - used
                }
            }
        }
    }

    fn close(&mut self, o: &Opening) {
        for c in 0..2 {
            self.current.gdp[c] += self.last.gdp[c];
            self.current.tax[c] += self.last.tax[c];
            self.current.food_gap[c] += self.last.food_gap[3 * c..3 * c + 3].iter().sum::<u64>();
        }
        if !self.day.is_multiple_of(30) {
            return;
        }
        // Only cash earned through operations is distributable. Grants are not revenue.
        for (i, p) in o.plants.iter().enumerate() {
            let c = p.region / 3;
            let a = &mut self.accounts[FIRM + i];
            let payout = a
                .cash
                .saturating_sub(o.working_capital)
                .min(self.firms[i].earnings.max(0) as u64);
            a.cash -= payout;
            self.firms[i].earnings = 0;
            if self.firms[i].public {
                self.accounts[GOV + c].cash += payout;
                self.last.remitted[c] += payout;
            } else {
                self.distribute(c, payout);
                self.last.dividends[c] += payout;
            }
        }
        for a in &mut self.accounts {
            let n = a.stock[GRAIN] + a.decay;
            a.stock[GRAIN] -= n / 100;
            self.last.loss += n / 100;
            a.decay = n % 100;
        }
        if self.history.len() == 12 {
            self.history.remove(0);
        }
        self.history.push(core::mem::take(&mut self.current));
    }
}
