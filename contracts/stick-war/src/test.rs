use super::*;
use soroban_sdk::testutils::Address as _;

fn setup() -> (Env, StickWarClient<'static>, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register(StickWar, ());
    let client = StickWarClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let settler = Address::generate(&env);
    client.initialize(&admin, &settler);
    (env, client, admin, settler)
}

#[test]
fn initialize_and_double_init_rejected() {
    let (_env, client, admin, settler) = setup();
    let res = client.try_initialize(&admin, &settler);
    assert_eq!(res, Err(Ok(Error::AlreadyInitialized)));
}

#[test]
fn settle_bull_bear_draw_and_getters() {
    let (_env, client, _admin, _settler) = setup();
    let r1 = client.settle_epoch(&1, &20_000_000, &10_000_000, &1_145_000, &Winner::Bull, &1_800_000_000);
    assert_eq!(r1.winner, Winner::Bull);
    client.settle_epoch(&2, &5_000_000, &9_000_000, &1_140_000, &Winner::Bear, &1_800_000_300);
    client.settle_epoch(&3, &7_000_000, &7_000_000, &1_141_000, &Winner::Draw, &1_800_000_600);

    assert_eq!(client.get_epoch(&1).buy_vol_units, 20_000_000);
    assert_eq!(client.get_latest_epoch().epoch_id, 3);
    let recent = client.get_recent_epochs(&2);
    assert_eq!(recent.len(), 2);
    assert_eq!(recent.get(0).unwrap().epoch_id, 3);
    assert_eq!(recent.get(1).unwrap().epoch_id, 2);
    // limit is clamped, scan is bounded
    assert_eq!(client.get_recent_epochs(&100).len(), 3);
}

#[test]
fn duplicate_epoch_rejected() {
    let (_env, client, _admin, _settler) = setup();
    client.settle_epoch(&1, &2, &1, &1_145_000, &Winner::Bull, &1_800_000_000);
    let res = client.try_settle_epoch(&1, &2, &1, &1_145_000, &Winner::Bull, &1_800_000_000);
    assert_eq!(res, Err(Ok(Error::EpochAlreadySettled)));
}

#[test]
fn winner_mismatch_and_invalid_input_rejected() {
    let (_env, client, _admin, _settler) = setup();
    let res = client.try_settle_epoch(&1, &1, &2, &1_145_000, &Winner::Bull, &1_800_000_000);
    assert_eq!(res, Err(Ok(Error::WinnerMismatch)));
    let res = client.try_settle_epoch(&1, &-1, &2, &1_145_000, &Winner::Bear, &1_800_000_000);
    assert_eq!(res, Err(Ok(Error::InvalidInput)));
}

#[test]
fn unauthorized_settle_rejected() {
    let (env, client, _admin, _settler) = setup();
    env.mock_auths(&[]); // nobody authorizes now
    let res = client.try_settle_epoch(&1, &2, &1, &1_145_000, &Winner::Bull, &1_800_000_000);
    assert!(res.is_err());
}

#[test]
fn join_side_counts_and_duplicate_pick_rejected() {
    let (env, client, _admin, _settler) = setup();
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    client.join_side(&alice, &1, &Side::Bull);
    client.join_side(&bob, &1, &Side::Bear);
    assert_eq!(client.get_user_pick(&alice, &1), Some(Side::Bull));
    let counts = client.get_side_counts(&1);
    assert_eq!((counts.bull, counts.bear), (1, 1));

    let res = client.try_join_side(&alice, &1, &Side::Bear);
    assert_eq!(res, Err(Ok(Error::AlreadyPicked)));

    // after settlement the epoch is closed for picks
    client.settle_epoch(&1, &2, &1, &1_145_000, &Winner::Bull, &1_800_000_000);
    let carol = Address::generate(&env);
    let res = client.try_join_side(&carol, &1, &Side::Bull);
    assert_eq!(res, Err(Ok(Error::EpochClosed)));
}

#[test]
fn missing_epoch_getter_errors() {
    let (_env, client, _admin, _settler) = setup();
    assert_eq!(client.try_get_epoch(&99), Err(Ok(Error::EpochNotFound)));
    assert_eq!(client.try_get_latest_epoch(), Err(Ok(Error::EpochNotFound)));
    assert_eq!(client.get_recent_epochs(&5).len(), 0);
    assert_eq!(client.get_side_counts(&99).bull, 0);
}
