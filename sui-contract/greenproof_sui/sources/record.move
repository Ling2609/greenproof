/// Timestamps for a GreenProof record.
///
/// Each GreenProof server keeps an append-only record in which every hash covers
/// all entries before it. Writing one of those hashes here pins the whole record
/// up to that entry: anyone can compare their copy with it, and nobody can change
/// or remove it afterwards.
module greenproof_sui::record;

use std::string::String;
use sui::clock::Clock;
use sui::event;
use sui::table::{Self, Table};

#[error]
const ENotYourRecord: vector<u8> = b"This key belongs to a different record";
#[error]
const ENotNewer: vector<u8> = b"The entry number must be higher than the last one";
#[error]
const EBadHash: vector<u8> = b"The hash must be 32 bytes";

/// A public list of checkpoints. Shared, so anyone can read it.
public struct Record has key {
    id: UID,
    name: String,
    last: u64,
    checkpoints: Table<u64, Checkpoint>,
}

/// Lets its holder add checkpoints to one record.
public struct RecordCap has key, store {
    id: UID,
    record: ID,
}

public struct Checkpoint has copy, drop, store {
    hash: vector<u8>,
    at_ms: u64,
}

public struct Checkpointed has copy, drop {
    record: ID,
    seq: u64,
    hash: vector<u8>,
    at_ms: u64,
}

/// Starts a record and hands its key to the caller.
public fun create(name: String, ctx: &mut TxContext): RecordCap {
    let record = Record { id: object::new(ctx), name, last: 0, checkpoints: table::new(ctx) };
    let cap = RecordCap { id: object::new(ctx), record: object::id(&record) };
    transfer::share_object(record);
    cap
}

/// Same as `create`, for calling straight from a wallet or the command line.
entry fun create_and_keep(name: String, ctx: &mut TxContext) {
    transfer::transfer(create(name, ctx), ctx.sender())
}

/// Pins every entry up to and including `seq`.
public fun checkpoint(
    self: &mut Record,
    cap: &RecordCap,
    seq: u64,
    hash: vector<u8>,
    clock: &Clock,
) {
    assert!(cap.record == object::id(self), ENotYourRecord);
    assert!(seq > self.last, ENotNewer);
    assert!(hash.length() == 32, EBadHash);
    let at_ms = clock.timestamp_ms();
    self.checkpoints.add(seq, Checkpoint { hash, at_ms });
    self.last = seq;
    event::emit(Checkpointed { record: object::id(self), seq, hash, at_ms });
}

public fun name(self: &Record): String { self.name }

public fun last(self: &Record): u64 { self.last }

public fun hash_at(self: &Record, seq: u64): vector<u8> { self.checkpoints[seq].hash }

public fun time_at(self: &Record, seq: u64): u64 { self.checkpoints[seq].at_ms }
