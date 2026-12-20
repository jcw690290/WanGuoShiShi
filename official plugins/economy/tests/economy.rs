use official_economy::{Opening, Recipes, State};
use serde_json::{Value, json};

fn setup(which: &str) -> (Opening, Recipes, State) {
    let o: Opening = serde_json::from_str(include_str!("../data/opening.json")).unwrap();
    let mut sets: Value = serde_json::from_str(include_str!("../data/recipes.json")).unwrap();
    let recipes: Recipes = serde_json::from_value(sets[which].take()).unwrap();
    assert!(o.valid(&recipes));
    let s = State::new(&o, &recipes);
    (o, recipes, s)
}

#[test]
fn a_grant_restarts_a_cashless_plant_without_fabricating_goods() {
    let (o, r, mut s) = setup("basic");
    let initial = s.money();
    s.accounts[6].cash += s.accounts[11].cash;
    s.accounts[11].cash = 0;
    s.accounts[11].stock[3] = 0;
    s.settle(&o, &r).unwrap();
    assert_eq!(s.firms[3].constrained, 3);
    assert_eq!(s.firms[3].output, 0);
    let goods = s.stocks();
    s.command(&o, "grant", &json!({"plant":3,"amount":120}))
        .unwrap();
    assert_eq!(goods, s.stocks());
    s.settle(&o, &r).unwrap();
    assert_eq!(s.firms[3].output, 1);
    assert_eq!(initial, s.money());
}

#[test]
fn private_expansion_pays_for_steel_and_construction_labor() {
    let (o, r, mut s) = setup("basic");
    s.command(&o, "trade", &json!({"open":false})).unwrap();
    let money = s.money();
    s.command(&o, "grant", &json!({"plant":0,"amount":1000}))
        .unwrap();
    s.command(&o, "operate", &json!({"plant":4,"running":false}))
        .unwrap();
    for _ in 0..7 {
        s.settle(&o, &r).unwrap();
    }
    assert_eq!(s.firms[0].capacity, 21);
    assert_eq!(s.last.used[3], 1);
    assert_eq!(s.money(), money);
}

#[test]
fn policy_sequence_replays_after_a_mid_month_save() {
    let (o, r, mut live) = setup("basic");
    let mut resumed = live.clone();
    let money = live.money();
    for day in 0..365 {
        for s in [&mut live, &mut resumed] {
            if day % 13 == 0 {
                s.command(&o, "trade", &json!({"open":day%26==0})).unwrap();
            }
            if day % 17 == 0 {
                s.command(&o, "tax", &json!({"country":day%2,"rate":day%51}))
                    .unwrap();
            }
            if day % 11 == 0 {
                let _ = s.command(
                    &o,
                    "purchase",
                    &json!({"country":day%2,"good":day%5,"units":day%21+1,"limit":day%91+1}),
                );
            }
            if day % 31 == 0 {
                s.workers[0] = if day % 62 == 0 { 0 } else { 50 };
            }
            if day % 7 == 0 {
                let _ = s.command(&o, "relief", &json!({"country":day%2,"amount":1}));
            }
        }
        if day % 11 == 0 {
            resumed = serde_json::from_slice(&serde_json::to_vec(&resumed).unwrap()).unwrap();
            assert!(resumed.valid(&o));
        }
        live.settle(&o, &r).unwrap();
        resumed.settle(&o, &r).unwrap();
        assert_eq!(live.money(), money);
        assert_eq!(
            serde_json::to_vec(&live).unwrap(),
            serde_json::to_vec(&resumed).unwrap()
        );
    }
}

#[test]
fn quotes_only_change_the_reference_on_delivery() {
    let (o, r, mut s) = setup("basic");
    assert_eq!(
        s.command(&o, "quote", &json!({"plant":0,"price":1})),
        Err("private_property")
    );
    for plant in [3, 8] {
        s.command(&o, "quote", &json!({"plant":plant,"price":500}))
            .unwrap();
    }
    s.settle(&o, &r).unwrap();
    assert_eq!(s.last.sold[3], 0);
    assert_eq!(s.reference_cents[3], 6000);
    s.command(
        &o,
        "purchase",
        &json!({"country":0,"good":3,"units":1,"limit":500}),
    )
    .unwrap();
    s.settle(&o, &r).unwrap();
    assert_eq!(s.last.value[3], 500);
    assert_eq!(s.reference_cents[3], 28000);
}

#[test]
fn lack_of_purchasing_power_is_distinct_from_supply_shortage() {
    let (o, r, mut s) = setup("basic");
    s.accounts[6].cash += s.accounts[0].cash;
    s.accounts[0].cash = 0;
    s.settle(&o, &r).unwrap();
    assert_eq!(s.last.food_gap[0], 10);
    assert_eq!(s.last.unfunded_food[0], 10);
    assert_eq!(s.last.sold[0], 50);
}

#[test]
fn first_day_balances_wages_inputs_trade_and_consumption() {
    let (o, r, mut s) = setup("basic");
    let cash = s.money();
    let stocks = s.stocks();
    s.settle(&o, &r).unwrap();
    assert_eq!(s.money(), cash);
    assert_eq!(s.stocks(), stocks);
    assert_eq!(s.last.sold, [60, 12, 4, 2, 2]);
    assert_eq!(s.last.used, s.last.produced);
    assert_eq!(s.last.tax, [85; 2]);
    assert_eq!(s.last.wages, [144; 2]);
    assert_eq!(s.last.employed, [48; 6]);
    assert_eq!(s.last.gdp, [325; 2]);
    assert_eq!(s.last.imports[0][0], 10);
    assert_eq!(s.last.imports[1][2], 2);
    assert_eq!(s.last.food_gap, [0; 6]);
    assert_eq!(s.accounts[0].cash, 1568);
    assert_eq!(s.accounts[6].cash, 5000);
    for _ in 1..30 {
        s.settle(&o, &r).unwrap();
    }
    assert_eq!(s.last.dividends, [2880; 2]);
    assert_eq!(s.accounts[0].cash, 1600);
    assert_eq!(s.history[0].gdp, [9750; 2]);
}

#[test]
fn ten_years_and_recovery_are_bounded() {
    let (o, r, mut s) = setup("basic");
    let start = s.money();
    let mut losses = 0;
    let mut gaps = 0;
    let mut peak = 0;
    let mut after_year_one = 0;
    for day in 1..=3600 {
        s.settle(&o, &r).unwrap();
        assert_eq!(s.money(), start);
        losses += s.last.loss;
        gaps += s.last.food_gap.iter().sum::<u64>();
        if day % 30 == 0 {
            let bytes = serde_json::to_vec(&s).unwrap();
            if day == 360 {
                after_year_one = bytes.len()
            }
            peak = peak.max(bytes.len());
            let copy: State = serde_json::from_slice(&bytes).unwrap();
            assert!(copy.valid(&o));
            assert_eq!(serde_json::to_vec(&copy).unwrap(), bytes);
        }
    }
    println!(
        "3600 days: loss={losses} food_gap={gaps} bytes_360={after_year_one} peak={peak} final={:?}",
        s.last
    );
    assert!(losses > 0);
    assert!(gaps < 3600, "basic opening should meet >98% of food demand");
    assert_eq!(s.history.len(), 12);
    assert!(peak < after_year_one + 1024);
    assert!(s.last.produced.iter().all(|n| *n > 0));
}

#[test]
fn bids_lock_funds_refund_change_and_do_not_replace_each_other() {
    let (o, r, mut s) = setup("basic");
    let bid = json!({"country":0,"good":0,"units":100,"limit":10});
    let cash = s.money();
    s.command(&o, "purchase", &bid).unwrap();
    assert_eq!(s.accounts[6].cash, 4000);
    assert_eq!(s.money(), cash);
    let held = serde_json::to_value(&s).unwrap();
    assert_eq!(s.command(&o, "purchase", &bid), Err("already_reserved"));
    assert_eq!(
        s.command(&o, "grant", &json!({"plant":0,"amount":3501})),
        Err("insufficient_budget")
    );
    assert_eq!(serde_json::to_value(&s).unwrap(), held);
    let mut restored: State = serde_json::from_value(held).unwrap();
    s.settle(&o, &r).unwrap();
    restored.settle(&o, &r).unwrap();
    assert_eq!(
        serde_json::to_value(&s).unwrap(),
        serde_json::to_value(restored).unwrap()
    );
    assert_eq!(s.last.spent[0], 240);
    assert_eq!(s.accounts[6].cash, 5000 - 240 + s.last.tax[0]);
    assert_eq!(s.accounts[6].stock[0], 90);
    assert_eq!(s.last.food_gap, [10; 6]);
    assert!(s.orders[0].is_none());
    assert_eq!(s.money(), cash);
}

#[test]
fn rejected_commands_and_malformed_saves_are_safe() {
    let (o, _, mut s) = setup("basic");
    let original = serde_json::to_value(&s).unwrap();
    for (cmd, p) in [
        ("trade", json!([false])),
        ("tax", json!({"rate":51,"country":1})),
        (
            "purchase",
            json!({"country":0,"good":5,"units":1,"limit":1}),
        ),
        (
            "purchase",
            json!({"country":0,"good":0,"units":1000,"limit":5}),
        ),
        ("relief", json!({"amount":-1})),
        ("relief", json!({"country":2,"amount":1})),
        ("grant", json!({"plant":0,"amount":u64::MAX})),
        ("expand", json!({"plant":0})),
        ("expand", json!({"plant":3})),
        ("acquire", json!({"plant":4})),
        ("operate", json!({"plant":0,"running":false})),
        ("operate", json!({"plant":9,"running":false,"extra":1})),
    ] {
        assert!(s.command(&o, cmd, &p).is_err(), "{cmd} {p}");
        assert_eq!(serde_json::to_value(&s).unwrap(), original);
    }
    s.accounts[0].cash = u64::MAX;
    assert!(!s.valid(&o));
    s.accounts[0].cash = 1600;
    s.current.gdp[1] = i64::MIN;
    assert!(!s.valid(&o));
}

#[test]
fn closing_border_causes_separate_shortages_and_relief_works() {
    let (o, r, mut s) = setup("basic");
    s.command(&o, "trade", &json!({"open":false})).unwrap();
    s.settle(&o, &r).unwrap();
    assert_eq!(s.last.imports, [[0; 5]; 2]);
    assert_eq!(s.last.food_gap[..3].iter().sum::<u64>(), 10);
    assert_eq!(s.firms[8].output, 1); // initial input buffer
    s.command(&o, "relief", &json!({"amount":10})).unwrap();
    s.settle(&o, &r).unwrap();
    assert_eq!(s.last.food_gap, [0; 6]);
    assert_eq!(s.firms[8].output, 0);
    assert_eq!(s.firms[8].constrained, 1);
    s.command(&o, "trade", &json!({"open":true})).unwrap();
    for _ in 0..5 {
        s.settle(&o, &r).unwrap();
    }
    assert_eq!(s.firms[8].output, 1);
}

#[test]
fn switching_recipe_changes_output_without_changing_the_engine() {
    let (o, r, mut s) = setup("scarce");
    for _ in 0..3 {
        s.settle(&o, &r).unwrap();
        assert_eq!(s.last.produced[3], 2);
    }
    s.settle(&o, &r).unwrap();
    assert!(s.last.produced[3] < 2);
}

#[test]
fn state_purchase_and_expansion_preserve_assets_and_require_payment() {
    let (o, r, mut s) = setup("basic");
    let money = s.money();
    let stocks = s.stocks();
    s.command(&o, "acquire", &json!({"plant":0})).unwrap();
    assert!(s.firms[0].public);
    assert_eq!(s.money(), money);
    assert_eq!(s.stocks(), stocks);
    assert_eq!(s.accounts[6].cash, 2600);
    s.command(&o, "operate", &json!({"plant":0,"running":false}))
        .unwrap();
    s.command(
        &o,
        "purchase",
        &json!({"country":0,"good":3,"limit":70,"units":1}),
    )
    .unwrap();
    s.settle(&o, &r).unwrap();
    assert_eq!(s.firms[0].output, 0);
    assert_eq!(s.accounts[6].stock[3], 1);
    let funds = s.accounts[6].cash;
    s.command(&o, "expand", &json!({"plant":0})).unwrap();
    assert_eq!(s.accounts[6].stock[3], 0);
    assert_eq!(s.accounts[6].cash, funds - 60);
    assert_eq!(s.firms[0].capacity, 21);
    assert_eq!(s.money(), money);
}

#[test]
fn unemployed_people_still_consume_and_tax_is_not_free_money() {
    let (o, r, mut s) = setup("basic");
    let money = s.money();
    s.workers[2] = 0;
    s.command(&o, "tax", &json!({"country":0,"rate":0}))
        .unwrap();
    s.settle(&o, &r).unwrap();
    assert_eq!(s.last.employed[2], 0);
    assert_eq!(s.firms[2].constrained, 2);
    assert_eq!(s.accounts[2].cash, 1520);
    assert_eq!(s.last.tax[0], 0);
    assert_eq!(s.money(), money);
}
