use pixelfx_baker::{AdaptiveBudget, BudgetConfig};

const KIB: usize = 1024;
const MIB: usize = 1024 * 1024;

/// Feeds `n` batches of `bytes` at `ms_per_mib`.
fn feed(b: &mut AdaptiveBudget, n: usize, ms_per_mib: f64, bytes: usize) {
    for _ in 0..n {
        b.observe(ms_per_mib * bytes as f64 / MIB as f64, bytes);
    }
}

/// A budget settled at 0.2 ms/MiB: 8 seeding batches plus 30 counted ones.
fn settled() -> AdaptiveBudget {
    let mut b = AdaptiveBudget::new(BudgetConfig::RD);
    feed(&mut b, 8 + 30, 0.2, 4 * MIB);
    b
}

#[test]
fn settles_near_target_over_rate() {
    let cap = settled().cap() as f64;
    let want = 5.0 * MIB as f64;
    assert!((cap - want).abs() < 0.1 * want, "cap {cap} vs {want}");
}

#[test]
fn one_outlier_moves_the_cap_by_less_than_a_quarter() {
    let mut b = settled();
    let before = b.cap() as f64;
    feed(&mut b, 1, 20.0 * 0.2, 4 * MIB);
    let after = b.cap() as f64;
    assert!((after - before).abs() < 0.25 * before, "{before} -> {after}");
}

#[test]
fn small_batches_are_ignored() {
    let mut b = settled();
    let before = b.cap();
    b.observe(50.0, 64 * KIB - 1);
    assert_eq!(b.cap(), before);
    assert_eq!(b.last_batch_ms(), Some(50.0));
    // Ignored batches do not count towards seeding either.
    let mut fresh = AdaptiveBudget::new(BudgetConfig::RD);
    for _ in 0..20 {
        fresh.observe(50.0, 32 * KIB);
    }
    feed(&mut fresh, 8, 0.2, 4 * MIB);
    assert_eq!(fresh.cap(), BudgetConfig::RD.start);
}

#[test]
fn the_first_eight_batches_only_seed() {
    let mut b = AdaptiveBudget::new(BudgetConfig::RD);
    feed(&mut b, 8, 1.0, 4 * MIB);
    assert_eq!(b.cap(), BudgetConfig::RD.start);
    feed(&mut b, 1, 1.0, 4 * MIB);
    assert!(b.cap() < BudgetConfig::RD.start);
}

#[test]
fn the_cap_stays_within_floor_and_ceiling() {
    for c in [BudgetConfig::RD, BudgetConfig::RS] {
        let mut fast = AdaptiveBudget::new(c);
        feed(&mut fast, 200, 0.001, 4 * MIB);
        assert_eq!(fast.cap(), c.ceiling);
        let mut slow = AdaptiveBudget::new(c);
        feed(&mut slow, 200, 100.0, 4 * MIB);
        assert_eq!(slow.cap(), c.floor);
        for ms_per_mib in [0.01, 0.05, 0.2, 1.0, 5.0] {
            let mut b = AdaptiveBudget::new(c);
            for _ in 0..50 {
                feed(&mut b, 1, ms_per_mib, 4 * MIB);
                assert!((c.floor..=c.ceiling).contains(&b.cap()));
            }
        }
    }
}

#[test]
fn an_op_larger_than_the_cap_goes_only_when_nothing_else_went() {
    let mut b = AdaptiveBudget::new(BudgetConfig::RD);
    let cap = b.cap();

    b.begin_frame();
    assert!(b.admit(cap + 1, false));
    // The cap is used up: even a small op waits.
    assert!(!b.admit(1, true));

    b.begin_frame();
    assert!(b.admit(MIB, false));
    assert!(!b.admit(cap + 1, true));
    assert!(b.admit(cap - MIB, true));
    assert!(!b.admit(1, true));
}

#[test]
fn a_config_out_of_order_is_normalised() {
    let c = BudgetConfig { start: 64 * MIB, floor: 8 * MIB, ceiling: MIB, target_ms: 0.0 }.normalized();
    assert_eq!(c, BudgetConfig { start: 8 * MIB, floor: MIB, ceiling: 8 * MIB, target_ms: 1.0 });
    let zero = BudgetConfig { start: 0, floor: 0, ceiling: 0, target_ms: f64::NAN }.normalized();
    assert_eq!(zero, BudgetConfig { start: 1, floor: 1, ceiling: 1, target_ms: 1.0 });
    // the cap starts inside the bounds and stays finite as batches come in
    let mut b = AdaptiveBudget::new(BudgetConfig { start: 0, floor: 2 * MIB, ceiling: MIB, target_ms: -1.0 });
    assert_eq!(b.cap(), MIB);
    feed(&mut b, 40, 0.2, 4 * MIB);
    assert!((MIB..=2 * MIB).contains(&b.cap()), "cap {}", b.cap());
}
