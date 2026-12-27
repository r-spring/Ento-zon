//! Unbounded Verus specifications for Ento-zon ledger conservation and Bus v2
//! protocol state transitions. Compiled only under `cfg(verus_keep_ghost)`.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
verus! {

pub open spec fn usage_balanced(
    input: int,
    cache_read: int,
    output: int,
    reasoning: int,
    fresh: int,
    total: int,
    non_reasoning_output: int,
) -> bool {
    input >= 0
        && cache_read >= 0
        && input >= cache_read
        && output >= 0
        && reasoning >= 0
        && output >= reasoning
        && total == input + output
        && fresh == input - cache_read + output
        && fresh + cache_read == total
        && non_reasoning_output == output - reasoning
        && non_reasoning_output + reasoning == output
}

pub proof fn lemma_combine_usage_balanced(
    i1: int, cr1: int, o1: int, r1: int, f1: int, t1: int, nr1: int,
    i2: int, cr2: int, o2: int, r2: int, f2: int, t2: int, nr2: int,
)
    requires
        usage_balanced(i1, cr1, o1, r1, f1, t1, nr1),
        usage_balanced(i2, cr2, o2, r2, f2, t2, nr2),
    ensures
        usage_balanced(
            i1 + i2,
            cr1 + cr2,
            o1 + o2,
            r1 + r2,
            f1 + f2,
            t1 + t2,
            nr1 + nr2,
        ),
{
}

pub proof fn lemma_replace_usage_balanced(
    sum_i: int, sum_cr: int, sum_o: int, sum_r: int, sum_f: int, sum_t: int, sum_nr: int,
    old_i: int, old_cr: int, old_o: int, old_r: int, old_f: int, old_t: int, old_nr: int,
    new_i: int, new_cr: int, new_o: int, new_r: int, new_f: int, new_t: int, new_nr: int,
)
    requires
        usage_balanced(sum_i, sum_cr, sum_o, sum_r, sum_f, sum_t, sum_nr),
        usage_balanced(old_i, old_cr, old_o, old_r, old_f, old_t, old_nr),
        usage_balanced(new_i, new_cr, new_o, new_r, new_f, new_t, new_nr),
        sum_i >= old_i,
        sum_cr >= old_cr,
        sum_i - old_i >= sum_cr - old_cr,
        sum_o >= old_o,
        sum_r >= old_r,
        sum_o - old_o >= sum_r - old_r,
    ensures
        usage_balanced(
            sum_i - old_i + new_i,
            sum_cr - old_cr + new_cr,
            sum_o - old_o + new_o,
            sum_r - old_r + new_r,
            sum_f - old_f + new_f,
            sum_t - old_t + new_t,
            sum_nr - old_nr + new_nr,
        ),
{
}

pub enum ProtoState {
    Init,
    HelloSent,
    Active,
    Revoked,
}

pub open spec fn can_mutate(state: ProtoState) -> bool {
    matches!(state, ProtoState::Active)
}

pub open spec fn step_hello_send(state: ProtoState) -> ProtoState {
    match state {
        ProtoState::Revoked => ProtoState::Revoked,
        _ => ProtoState::HelloSent,
    }
}

pub open spec fn step_hello_ack(state: ProtoState, protocol: nat) -> ProtoState {
    if matches!(state, ProtoState::HelloSent) && protocol == 2 {
        ProtoState::Active
    } else {
        state
    }
}

pub open spec fn step_revoke(_state: ProtoState) -> ProtoState {
    ProtoState::Revoked
}

pub proof fn lemma_no_mutation_before_hello_or_after_revoke(protocol: nat)
    ensures
        !can_mutate(ProtoState::Init),
        !can_mutate(ProtoState::HelloSent),
        !can_mutate(step_hello_ack(ProtoState::Init, protocol)),
        !can_mutate(step_revoke(ProtoState::Active)),
        !can_mutate(step_hello_send(ProtoState::Revoked)),
        !can_mutate(step_hello_ack(ProtoState::Revoked, protocol)),
{
}

} // verus!
