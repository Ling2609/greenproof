#[test_only]
module greenproof_sui::record_tests;

use greenproof_sui::record::{Self, Record, RecordCap};
use sui::clock;
use sui::test_scenario::{Self as ts, Scenario};

const OWNER: address = @0xA;
const READER: address = @0xB;

fun hash(b: u8): vector<u8> { vector::tabulate!(32, |_| b) }

fun start(): Scenario {
    let mut s = ts::begin(OWNER);
    record::create_and_keep(b"Kelab Hijau".to_string(), s.ctx());
    s.next_tx(OWNER);
    s
}

fun add(s: &mut Scenario, seq: u64, h: vector<u8>, at: u64) {
    let mut r = s.take_shared<Record>();
    let cap = s.take_from_sender<RecordCap>();
    let mut c = clock::create_for_testing(s.ctx());
    c.set_for_testing(at);
    r.checkpoint(&cap, seq, h, &c);
    c.destroy_for_testing();
    s.return_to_sender(cap);
    ts::return_shared(r);
    s.next_tx(OWNER);
}

#[test]
fun anyone_can_read_checkpoints() {
    let mut s = start();
    add(&mut s, 3, hash(1), 1000);
    add(&mut s, 9, hash(2), 2000);
    s.next_tx(READER);
    let r = s.take_shared<Record>();
    assert!(r.name() == b"Kelab Hijau".to_string());
    assert!(r.last() == 9);
    assert!(r.hash_at(3) == hash(1) && r.time_at(3) == 1000);
    assert!(r.hash_at(9) == hash(2) && r.time_at(9) == 2000);
    ts::return_shared(r);
    s.end();
}

#[test, expected_failure(abort_code = record::ENotNewer)]
fun a_checkpoint_cannot_be_replaced() {
    let mut s = start();
    add(&mut s, 3, hash(1), 1000);
    add(&mut s, 3, hash(2), 2000);
    abort
}

#[test, expected_failure(abort_code = record::ENotNewer)]
fun history_cannot_be_filled_in_later() {
    let mut s = start();
    add(&mut s, 3, hash(1), 1000);
    add(&mut s, 2, hash(2), 2000);
    abort
}

#[test, expected_failure(abort_code = record::EBadHash)]
fun hashes_are_32_bytes() {
    let mut s = start();
    add(&mut s, 1, b"short", 1000);
    abort
}

#[test, expected_failure(abort_code = record::ENotYourRecord)]
fun another_records_key_does_not_work() {
    let mut s = start();
    let other = record::create(b"Other".to_string(), s.ctx());
    let mut r = s.take_shared<Record>();
    let c = clock::create_for_testing(s.ctx());
    r.checkpoint(&other, 1, hash(1), &c);
    abort
}
