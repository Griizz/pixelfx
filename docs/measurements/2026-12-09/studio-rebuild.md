# Studio preview pipeline: rebuild latency and render speed

Measured 2026-12-09 on the reference machine (AMD Ryzen 7 7800X3D, 16 threads, CachyOS, Rust 1.100.0), nothing else
running. Stage 1 of `docs/designs/pixelfx-studio.md` (item 8); answers Open Question 4 and Decision 3's open numbers.

Script: the ignored test `crates/pixelfx-studio/tests/measure.rs` (it generates the preview crates, edits a copy of the
effect file under `target/studio-tests/`, never the repository's effect). Run, in release so the registry side is the
optimised one:

```text
cargo test --release -p pixelfx-studio --test measure -- --ignored --nocapture
```

Preview profile: `dev` with `opt-level = 2`, dependencies `opt-level = 3`, `incremental`, no debug info, no overflow
checks, no debug assertions. Shared target directory. Effect: `explosions/big-explosion` (497 lines) with its
category `_lib.rs`, instrumented (478 tunable slots).

## Build times

| Case | Time |
|---|---|
| Cold first build, empty target dir (`pixelfx`, `serde_json`, the effect) | 2.4 s |
| Chain first build: `moves/arrow-shot` on a target dir that has `pixelfx` (compiles `pixelfx-effects`, 244 effects) | 11.1 s |
| Chain rebuild after an edit, `pixelfx-effects` cached | 0.40 s |
| **Instrumented `big-explosion`, rebuild after a literal edit** (edit written to build finished, includes parse, instrument, regenerate) | **min 0.55 s, median 0.56 s, max 0.58 s** (n = 7) |
| Plain (uninstrumented) copy, same edit | min 0.50 s, median 0.51 s, max 0.52 s (n = 7) |

The 1.0 s budget for `big-explosion` holds with 0.44 s to spare. (The first-build row of the test, "pixelfx cached",
prints 0.01 s when the preview crate was already built; it is not a measurement.)

## Render time (all frames, no planes sent)

| Build | Time |
|---|---|
| Registry `Bake`, in the test process (release, opt-level 3) | min 289 ms, median 290 ms, max 293 ms (n = 7) |
| Plain preview copy in the runner (opt-level 2) | min 288 ms, median 292 ms, max 298 ms (n = 7) |
| Instrumented preview copy in the runner (opt-level 2) | min 288 ms, median 289 ms, max 290 ms (n = 7) |

Instrumented / registry = **1.00×** (median); instrumented / plain = 0.99×. Target (Question 4): at most 1.5×. Met.

The six slowest registry bakes of the catalogue (one run each to rank), medians of 5 runs:

| Effect | Registry | Plain preview | Instrumented | Instrumented / registry |
|---|---|---|---|---|
| weather/fog | 723 ms | 738 ms | 769 ms | 1.06× |
| weather/aurora | 669 ms | 740 ms | 875 ms | **1.31×** |
| weather/storm | 650 ms | 720 ms | 741 ms | 1.14× |
| weather/blizzard | 560 ms | 564 ms | 592 ms | 1.06× |
| weather/falling-leaves | 574 ms | 618 ms | 563 ms | 0.98× |
| weather/god-rays | 548 ms | 545 ms | 560 ms | 1.02× |

The worst case is `weather/aurora` at 1.31×, under the 1.5× target, so neither fallback (tuning limited to literals
outside loops, per-frame slot caching) is needed. Most of the plain-to-registry difference is opt-level 2 against 3.

## Notes

* Cargo 1.100 keeps intermediates under `build/` in the target dir; nothing in the pipeline depends on the layout, the
  runner path comes from Cargo's `compiler-artifact` message.
* Two runs of the same test differ by a few percent; one run overlapped a leftover process and read 0.71 s for the
  instrumented rebuild. The table is from a clean run.
