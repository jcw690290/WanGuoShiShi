use serde_json::json;
use wgss_fixture_observer::ID as O;
use wgss_kernel::Session;
use wgss_kernel_api::*;
use wgss_kernel_lab::*;

#[test]
fn snapshot_before_delivery_matches_v1_and_replays_exactly_once() {
    let mut live = create(profile(true)).unwrap();
    assert_eq!(live.dispatch(add(7)), Outcome::Applied(json!({"value":7})));
    let saved: Snapshot = serde_json::from_str(include_str!("pending-v1.json")).unwrap();
    assert_eq!(live.snapshot().unwrap(), saved);
    assert_eq!(
        serde_json::to_value(&saved).unwrap(),
        serde_json::from_str::<serde_json::Value>(include_str!("pending-v1.json")).unwrap()
    );
    let mut restored = Session::restore(saved, available()).unwrap();
    assert_eq!(read(&mut restored, O, "summary")["changes"], json!([]));
    for step in 1..=10 {
        assert_eq!(live.step().unwrap(), step);
        assert_eq!(restored.step().unwrap(), step);
        assert_eq!(live.snapshot().unwrap(), restored.snapshot().unwrap());
        let summary = read(&mut restored, O, "summary");
        assert_eq!(
            summary["changes"],
            json!([{"seq":"1","step":"1","value":7}])
        );
        assert_eq!(
            summary["confirmations"],
            if step == 1 { json!([]) } else { json!(["2"]) }
        );
    }
}
