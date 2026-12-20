//! One commodity, one auction. The caller reserves cash and stock and submits
//! at most one order per account (max 32 per side, 10^8 units per order).
//! The two sides have disjoint IDs. Settlement and releasing holds belong to
//! the ledger, never to this matching routine.
use alloc::vec::Vec;
use core::cmp::Reverse;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Order {
    pub id: usize,
    pub country: usize,
    pub units: u64,
    pub price: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Trade {
    pub buyer: usize,
    pub seller: usize,
    pub units: u64,
    pub price: u64,
}

fn units(orders: &[Order]) -> u64 {
    orders.iter().map(|o| o.units).sum()
}

fn same_price(a: &Order, b: &Order) -> bool {
    a.price == b.price
}

// Hamilton apportionment. Even the largest product is <= 32 * 10^8 * 10^8.
// The leftover count is less than the number of positive fractional parts.
fn shares(orders: &[Order], amount: u64, total: u64) -> Vec<u64> {
    if amount == total {
        return orders.iter().map(|o| o.units).collect();
    }
    let mut result = Vec::with_capacity(orders.len());
    let mut rank = Vec::with_capacity(orders.len());
    let mut rest = amount;
    for (i, o) in orders.iter().enumerate() {
        let product = o.units * amount;
        result.push(product / total);
        rest -= product / total;
        rank.push((Reverse(product % total), o.id, i));
    }
    rank.sort_unstable();
    for (_, _, i) in rank.into_iter().take(rest as usize) {
        result[i] += 1;
    }
    result
}

// Ration the marginal price level once per auction. Rounding independently
// for every counterparty would reward splitting orders and bias small IDs.
fn allocate(book: &mut Vec<Order>, mut volume: u64) {
    let mut end = 0;
    for level in book.chunk_by_mut(same_price) {
        if volume == 0 {
            break;
        }
        end += level.len();
        let total = units(level);
        if volume < total {
            let fills = shares(level, volume, total);
            for (order, fill) in level.iter_mut().zip(fills) {
                order.units = fill;
            }
            break;
        }
        volume -= total;
    }
    book.truncate(end);
    book.retain(|o| o.units > 0);
}

pub(crate) fn clear(bids: &[Order], asks: &[Order], open: bool) -> Vec<Trade> {
    let mut trades = Vec::new();
    let markets = if open { 1 } else { 2 };
    for country in 0..markets {
        let active = |o: &Order| o.units > 0 && (open || o.country == country);
        let mut buyers: Vec<_> = bids.iter().copied().filter(active).collect();
        let mut sellers: Vec<_> = asks.iter().copied().filter(active).collect();
        buyers.sort_unstable_by_key(|o| (Reverse(o.price), o.id));
        sellers.sort_unstable_by_key(|o| (o.price, o.id));

        // Higher bids have already claimed the cheapest supply. Once the
        // next ask exceeds the current bid no lower bid can take it either.
        let mut volume = 0;
        for bid in &buyers {
            let eligible = sellers.partition_point(|s| s.price <= bid.price);
            let available = units(&sellers[..eligible]).saturating_sub(volume);
            volume += bid.units.min(available);
        }
        allocate(&mut buyers, volume);
        allocate(&mut sellers, volume);

        // Matched quantities are fixed. Share cheaper price levels among
        // equally ranked buyers before proceeding to higher asking prices.
        for group in buyers.chunk_by_mut(same_price) {
            let mut demand = units(group);
            for offers in sellers.chunk_by_mut(same_price) {
                if demand == 0 {
                    break;
                }
                let sold = demand.min(units(offers));
                if sold == 0 {
                    continue;
                }
                let fills = shares(group, sold, demand);
                let mut i = 0;
                for (buyer, mut take) in group.iter_mut().zip(fills) {
                    buyer.units -= take;
                    while take > 0 {
                        while offers[i].units == 0 {
                            i += 1;
                        }
                        let seller = &mut offers[i];
                        debug_assert!(buyer.price >= seller.price);
                        let units = take.min(seller.units);
                        trades.push(Trade {
                            buyer: buyer.id,
                            seller: seller.id,
                            units,
                            price: seller.price,
                        });
                        seller.units -= units;
                        take -= units;
                    }
                }
                demand -= sold;
            }
            debug_assert_eq!(demand, 0);
        }
    }
    trades
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(id: usize, country: usize, units: u64, price: u64) -> Order {
        Order {
            id,
            country,
            units,
            price,
        }
    }

    fn trade(buyer: usize, seller: usize, units: u64, price: u64) -> Trade {
        Trade {
            buyer,
            seller,
            units,
            price,
        }
    }

    #[test]
    fn prices_cross_in_priority_order_and_settle_at_ask() {
        let bids = [order(1, 0, 4, 5), order(2, 0, 2, 7)];
        let asks = [order(4, 0, 1, 6), order(3, 0, 3, 4)];
        assert_eq!(
            clear(&bids, &asks, true),
            [trade(2, 3, 2, 4), trade(1, 3, 1, 4)]
        );
        assert!(clear(&bids, &[], true).is_empty());
        assert!(clear(&[], &asks, true).is_empty());
        assert!(clear(&[order(1, 0, 0, 9)], &asks, true).is_empty());
    }

    #[test]
    fn border_closure_clears_each_domestic_market_separately() {
        let bids = [order(1, 0, 3, 4), order(2, 1, 3, 6)];
        let asks = [order(4, 1, 1, 5), order(3, 0, 3, 4)];
        assert_eq!(clear(&bids, &asks, true), [trade(2, 3, 3, 4)]);
        assert_eq!(
            clear(&bids, &asks, false),
            [trade(1, 3, 3, 4), trade(2, 4, 1, 5)]
        );
    }

    #[test]
    fn ration_both_sides_by_largest_remainder_then_id() {
        // 4 * [1, 2, 3] / 6 = [2/3, 1 + 1/3, 2].
        let orders = [order(2, 0, 3, 5), order(1, 1, 2, 5), order(3, 0, 1, 5)];
        let single = [order(4, 0, 4, 5)];
        assert_eq!(
            clear(&orders, &single, true),
            [trade(1, 4, 1, 5), trade(2, 4, 2, 5), trade(3, 4, 1, 5)]
        );
        assert_eq!(
            clear(&single, &orders, true),
            [trade(4, 1, 1, 5), trade(4, 2, 2, 5), trade(4, 3, 1, 5)]
        );
        let tied = [order(2, 0, 2, 5), order(1, 1, 2, 5)];
        let last = [order(5, 1, 1, 5)];
        assert_eq!(clear(&tied, &last, true), [trade(1, 5, 1, 5)]);
    }

    #[test]
    fn split_offers_do_not_repeatedly_award_cheap_units_to_the_lowest_id() {
        let mut bids = [order(2, 1, 6, 7), order(1, 0, 6, 7)];
        let mut asks = [order(5, 0, 1, 2), order(4, 0, 2, 6), order(3, 0, 1, 2)];
        let trades = clear(&bids, &asks, true);
        assert_eq!(
            trades,
            [
                trade(1, 3, 1, 2),
                trade(2, 5, 1, 2),
                trade(1, 4, 1, 6),
                trade(2, 4, 1, 6)
            ]
        );
        bids.reverse();
        asks.reverse();
        assert_eq!(clear(&bids, &asks, true), trades);
    }

    #[test]
    fn small_books_agree_with_crossing_one_unit_at_a_time() {
        fn prices(book: &[Order]) -> Vec<u64> {
            let mut prices: Vec<_> = book
                .iter()
                .flat_map(|o| core::iter::repeat_n(o.price, o.units as usize))
                .collect();
            prices.sort_unstable();
            prices
        }
        // Enumerate quantities 1..=2 and limits 1..=3 for each of four accounts.
        for mut code in 0..6_u64.pow(4) {
            let mut next = |id| {
                let o = order(id, 0, code % 2 + 1, code / 2 % 3 + 1);
                code /= 6;
                o
            };
            let bids = [next(0), next(1)];
            let asks = [next(2), next(3)];
            let expected = prices(&bids)
                .into_iter()
                .rev()
                .zip(prices(&asks))
                .take_while(|(bid, ask)| bid >= ask)
                .count();
            let trades = clear(&bids, &asks, true);
            let mut fills = [0; 4];
            for t in &trades {
                assert!(t.units > 0 && t.price <= bids[t.buyer].price);
                assert_eq!(t.price, asks[t.seller - 2].price);
                fills[t.buyer] += t.units;
                fills[t.seller] += t.units;
            }
            assert_eq!(fills[0] + fills[1], expected as u64);
            for o in bids.iter().chain(&asks) {
                assert!(fills[o.id] <= o.units);
            }
        }
    }

    #[test]
    fn maximum_book_is_conservative() {
        let bids: Vec<_> = (0..32)
            .map(|i| order(i, i % 2, 100_000_000, 100_000_000))
            .collect();
        let asks: Vec<_> = (32..64)
            .map(|i| order(i, i % 2, 99_999_999, 100_000_000))
            .collect();
        let trades = clear(&bids, &asks, true);
        assert_eq!(trades.len(), 32);
        for (i, &t) in trades.iter().enumerate() {
            assert_eq!(t, trade(i, i + 32, 99_999_999, 100_000_000));
        }
    }
}
