use super::*;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bid {
    country: usize,
    good: usize,
    units: u64,
    limit: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    country: usize,
    rate: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    plant: usize,
    amount: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plant {
    plant: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Switch {
    plant: usize,
    running: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Quote {
    plant: usize,
    price: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trade {
    open: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Relief {
    #[serde(default)]
    country: usize,
    amount: u64,
}

type Result<T = ()> = core::result::Result<T, &'static str>;
fn parse<'a, T: Deserialize<'a>>(p: &'a Value) -> Result<T> {
    if !p.is_object() {
        return Err("invalid_payload");
    }
    T::deserialize(p).map_err(|_| "invalid_payload")
}

impl State {
    // Reject before the first mutation, even when called without a host transaction.
    pub fn command(&mut self, o: &Opening, name: &str, p: &Value) -> Result {
        match name {
            "tax" => {
                let Policy { country, rate } = parse(p)?;
                if country >= 2 || rate > 50 {
                    return Err("invalid_tax");
                }
                self.tax[country] = rate;
            }
            "trade" => self.trade_open = parse::<Trade>(p)?.open,
            "purchase" => {
                let Bid {
                    country,
                    good,
                    units,
                    limit,
                } = parse(p)?;
                let bid = Purchase { good, units, limit };
                if country >= 2 || !bid.valid() {
                    return Err("invalid_order");
                }
                if self.orders[country].is_some() {
                    return Err("already_reserved");
                }
                if self.accounts[GOV + country].stock[good] + units > MAX_STOCK {
                    return Err("storage_limit");
                }
                self.spend(o, country, bid.escrow())?;
                self.orders[country] = Some(bid);
            }
            "relief" => {
                let Relief { country, amount } = parse(p)?;
                if country >= COUNTRIES || amount == 0 || amount > 30 {
                    return Err("invalid_relief");
                }
                if self.accounts[GOV + country].stock[GRAIN] < amount {
                    return Err("insufficient_grain");
                }
                // Fill the least supplied local household first, stable region order on ties.
                let base = country * 3;
                if self.accounts[base..base + 3]
                    .iter()
                    .map(|a| MAX_STOCK - a.stock[GRAIN])
                    .sum::<u64>()
                    < amount
                {
                    return Err("storage_limit");
                }
                self.accounts[GOV + country].stock[GRAIN] -= amount;
                for _ in 0..amount {
                    let r = (base..base + 3)
                        .min_by_key(|&r| self.accounts[r].stock[GRAIN])
                        .unwrap();
                    self.accounts[r].stock[GRAIN] += 1;
                }
            }
            "grant" => {
                let Grant { plant, amount } = parse(p)?;
                let site = o.plants.get(plant).ok_or("invalid_plant")?;
                self.spend(o, site.region / 3, amount)?;
                self.accounts[FIRM + plant].cash += amount;
            }
            "quote" => {
                let Quote { plant, price } = parse(p)?;
                let f = self.firms.get_mut(plant).ok_or("invalid_plant")?;
                if !f.public {
                    return Err("private_property");
                }
                if !(1..=1000).contains(&price) {
                    return Err("invalid_price");
                }
                f.ask = price;
            }
            "operate" => {
                let Switch { plant, running } = parse(p)?;
                let f = self.firms.get_mut(plant).ok_or("invalid_plant")?;
                if !f.public {
                    return Err("private_property");
                }
                f.suspended = !running;
            }
            "acquire" => {
                let Plant { plant } = parse(p)?;
                let site = o.plants.get(plant).ok_or("invalid_plant")?;
                if self.firms[plant].public {
                    return Err("already_public");
                }
                let price =
                    self.accounts[FIRM + plant].cash + self.firms[plant].capacity * EXPANSION_COST;
                self.spend(o, site.region / 3, price)?;
                self.distribute(site.region / 3, price);
                self.firms[plant].public = true;
            }
            "expand" => {
                let Plant { plant } = parse(p)?;
                let f = self.firms.get(plant).ok_or("invalid_plant")?;
                if !f.public {
                    return Err("private_property");
                }
                let site = &o.plants[plant];
                self.expand(o, plant, GOV + site.region / 3, o.reserve)?;
            }
            _ => return Err("unknown_command"),
        }
        Ok(())
    }

    fn spend(&mut self, o: &Opening, c: usize, amount: u64) -> Result {
        let a = &mut self.accounts[GOV + c];
        if amount == 0 || amount > a.cash.saturating_sub(o.reserve) {
            return Err("insufficient_budget");
        }
        a.cash -= amount;
        Ok(())
    }

    pub(super) fn distribute(&mut self, c: usize, amount: u64) {
        for j in 0..3 {
            self.accounts[3 * c + j].cash += amount / 3 + u64::from((j as u64) < amount % 3);
        }
    }

    pub(super) fn expand(&mut self, o: &Opening, i: usize, payer: usize, floor: u64) -> Result {
        let site = &o.plants[i];
        let f = &mut self.firms[i];
        if f.capacity >= site.capacity * 3 {
            return Err("capacity_limit");
        }
        let a = &mut self.accounts[payer];
        if a.cash < floor + EXPANSION_COST {
            return Err("insufficient_budget");
        }
        if a.stock[STEEL] == 0 {
            return Err("insufficient_steel");
        }
        a.cash -= EXPANSION_COST;
        a.stock[STEEL] -= 1;
        self.accounts[site.region].cash += EXPANSION_COST;
        f.capacity += 1;
        f.target = f.capacity;
        Ok(())
    }
}
