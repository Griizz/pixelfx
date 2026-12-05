use pixelfx::core::fx::{Effect, Meta, Opts};
use pixelfx_baker::{BakeError, Cache, CacheKey, EffectId, EffectLook, SetId, State};

static FX: Effect = Effect { meta: Meta { name: "test-cache", options: r#"{ "n": 0 }"#, ..Meta::DEFAULT }, ..Effect::EMPTY };

fn key(n: f64) -> CacheKey {
    let mut o = Opts::new();
    o.set("n", n);
    CacheKey { effect: EffectId::of(&FX), look: EffectLook::new(&FX, &o, None), variant: 0 }
}

/// Resident entries of 10 bytes for keys 1..=n, used in that order.
fn resident(n: u64) -> Cache {
    let mut c = Cache::new();
    for i in 1..=n {
        let k = key(i as f64);
        c.insert(k.clone(), SetId(i));
        c.resident(&k, 10);
    }
    c
}

#[test]
fn pinned_entries_survive_eviction() {
    let mut c = resident(2);
    c.pin(&key(1.0));
    assert_eq!(c.evict_to(0), [SetId(2)]);
    assert_eq!(c.get(&key(1.0)).unwrap().state, State::Resident);
    assert_eq!((c.resident_bytes(), c.pinned_bytes()), (10, 10));
}

#[test]
fn eviction_frees_the_least_recently_used_first() {
    let mut c = resident(3);
    c.touch(&key(1.0));
    assert_eq!(c.evict_to(15), [SetId(2), SetId(3)]);
    assert!(c.get(&key(1.0)).is_some());
    assert_eq!(c.resident_bytes(), 10);
}

#[test]
fn a_release_counts_as_a_use() {
    let mut c = resident(3);
    c.pin(&key(2.0));
    c.unpin(&key(2.0));
    assert_eq!(c.evict_to(10), [SetId(1), SetId(3)]);
}

#[test]
fn tombstones_block_retries_and_survive_eviction() {
    let mut c = Cache::new();
    let k = key(1.0);
    c.insert(k.clone(), SetId(1));
    c.fail(&k, BakeError::Panicked("boom".into()));
    c.resident(&k, 10);
    assert!(c.evict_to(0).is_empty());
    assert_eq!(c.remove(&k), None);
    assert_eq!(c.get(&k).unwrap().state, State::Failed(BakeError::Panicked("boom".into())));
    assert_eq!(c.resident_bytes(), 0);
}

#[test]
fn looks_that_round_alike_are_one_entry() {
    let mut c = Cache::new();
    c.insert(key(1.2), SetId(1));
    assert_eq!(c.get(&key(0.8)).map(|e| e.set), Some(SetId(1)));
    assert_eq!(c.len(), 1);
}

#[test]
fn unpin_tells_when_a_bake_has_no_pins_left() {
    let mut c = Cache::new();
    let k = key(1.0);
    c.insert(k.clone(), SetId(1));
    c.pin(&k);
    c.pin(&k);
    assert!(!c.unpin(&k));
    assert!(c.unpin(&k));
    // a resident entry without pins is released, not cancelled
    let r = key(2.0);
    c.insert(r.clone(), SetId(2));
    c.resident(&r, 10);
    c.pin(&r);
    assert_eq!(c.pinned_bytes(), 10);
    assert!(!c.unpin(&r));
    assert_eq!(c.pinned_bytes(), 0);
}

#[test]
fn a_key_baked_again_after_eviction_is_a_rebake() {
    let mut c = resident(1);
    c.evict_to(0);
    assert!(c.insert(key(1.0), SetId(9)));
    assert!(!c.insert(key(2.0), SetId(10)));
}
