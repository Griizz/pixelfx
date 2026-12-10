# Studio census: every effect file, instrumented

Run 2026-12-09 (Stage 1, item 9; answers Open Question 5):

```text
cargo test --release -p pixelfx-studio --test census -- --ignored --nocapture
```

For each of the 244 files: parse, instrument, build the preview crate, render all frames at the default options, and
compare every plane (composite and each listed layer) with the registry `Bake`, byte for byte.

**Result: 244/244 clean, 52,710 tunable slots** (31 s with a warm shared target dir; 110 s the first time, 4 builds in
parallel). The report is written to `target/studio/census.txt`.

## What it took

Without any rule beyond the design's, 236 of 244 files were clean. The other eight failed to compile instrumented
(`mismatched types`: the literal infers to `f32` from a `Vec<f32>` buffer; their plain copies built, so the fallback
net held) and were identical to the registry otherwise:

| File | Line | Literal |
|---|---|---|
| critters/bat | 188 | `g.a.fill(0.35)` |
| critters/bird | 194 | `g.a.fill(0.42)` |
| holy/holy-pillar | 197 | `row.fill(0.0)` |
| transitions/burn-away | 268 | `….ny[i] < -0.25` |
| weather/blizzard | 174 | `r.k[i] = 0.1` |
| weather/fog | 130 | `r.k[i] = 0.07` |
| weather/shooting-stars | 77 | `r.a[i] = 0.7` |
| weather/storm | 268 | `top[j] = -999.0` |

The buffers are declared in the category `_lib.rs` (`pub a: Vec<f32>`), not in the effect.

**The exclusion rule:** in a file whose text or whose category `_lib.rs` mentions `f32` (68 files), a float literal
that is assigned to or compared with an index or field expression (`a[i] = 0.1`, `a[i] < -0.25`, `0.5 * a[i]`, compound
assignments), or that is the argument of `.fill(..)`, is not tunable. It removes about 413 of 53,123 literals (0.8 %).
Everything else in the design's list stands (see the "Changes made during implementation" section of the design).

The design's other candidate rules (`as f32`, `f32` annotations in the enclosing function) were not needed.
