# pixelfx core

## Overview
Shared runtime every effect imports: math/RNG, colors and ramps, the `Painter` over two-buffer frames, particle simulations, effect instances (`createFx`), compositing, the stock actor/rig, acts (effect + character + target), chained moves, fonts and backdrops. Exposed as package `.` (via `index.js`) and per module as `./core/*`.

## Interface
- `index.js` (package `.`): `export *` of `math.js`, `color.js`, `particles.js`, `shapes.js`, plus named re-exports below [index.js]. `Particles` from `index.js` is the `sim.js` class; the explicit export shadows the star export of `particles.js` [index.js; particles.js:Particles; sim.js:Particles].
- `math.js`: `TAU, clamp, lerp, invLerp, remap, fract, wrap, seg, smooth, bump, pingpong, dist, angleTo, ease, hash, rand, Rng, rng, noise, noise2, fbm, tileNoise, tileFbm, loopNoise`; `Rng` methods `next, range, int, chance, sign, pick, gauss` [math.js; math.js:Rng].
- `color.js`: `rgb, red, green, blue, hex, toHex, mix, scale, luma, ramp, fit, at, blend, PAL, RAMP, WHITE, BLACK, INK, PATCH` [color.js].
- `particles.js`: `fly, flyV, burst, cycle, stream, Particles` [particles.js].
- `shapes.js`: `bolt, forks, star, ngon, trail` [shapes.js].
- `sim.js`: `Particles, Bits, Lights, Blazes, P, PF, B, GRAVITY, FIRE_RAMP, SMOKE_RAMP, sparkle, flare, band, crystal` [sim.js].
- `painter.js`: `Painter` with placement (`reset`, `place`, `toX/toY/fromX/fromY`, `cellX/cellY`), raw writes (`put`, `add`, `blendPx`, `blend`, `get`), drawing (`px, dot, light, each, shade, line, polyline, beam, circle, ellipse, ring, arc, rect, poly, tri, disc, glow, glowLine, glowRing, sprite, text, measure, mask, outline`) and public fields `fade`, `lightK`, `layer` that `createFx` sets per draw [painter.js:Painter].
- `fx.js`: `createFrame, clearFrame, painterFor, resolveOptions, createFx, composite`; a `createFx` instance is `{ meta, options, t (getter), update, draw, stop, done }` [fx.js; fx.js:createFx].
- `font.js`: `FONTS, textWidth`; `rasterText` only via `./core/font.js` [font.js].
- `actor.js`: `stockActor, drawActor, actorAlphaOf, HERO, HERO2, HERO_PAL, DUMMY_PAL` [actor.js].
- `scene.js`: `backdrop, BACKDROPS` [scene.js].
- `act.js`: `createAct, actBounds, actSpan, actTiming, poseAt, lerpPose, Target, STAND, SKINS, posed` [act.js].
- `rig.js`: `skeleton, posedParts`; `STAND, WEAPONS, shortfall, posed` via `./core/rig.js` [rig.js].
- `poses.js`: `READY` [poses.js:READY].
- `chain.js`: `chain, shiftKeys, shiftHits` [chain.js].

## Invariants
- Colors are 32-bit ABGR ints: `r` in the low byte, alpha in the top byte (`rgb` sets alpha 255) [color.js:rgb].
- A frame is `{ w, h, ox, oy, color: Uint32Array, light: Uint32Array }`; `color` holds opaque/translucent pixels, `light` additive glow [fx.js:createFrame].
- Randomness is deterministic: `hash`/`rand`/`Rng` (mulberry32) are seed-driven; `rng(seed, i)` yields the same stream every frame. No `Math.random` in core [math.js:hash; math.js:Rng; math.js:rng].
- `createFx` steps `impl.update` in sub-steps of ≤1/120 s regardless of caller `dt` [fx.js:createFx].
- Effect module shape consumed by `createFx`: `meta` (`duration` default 1, `loop`, `options`, `actor`), optional `create(opts)`, `update(dt, opts)`, `drawBack(p, t, opts)`, `draw(p, t, opts)`; draw time is `t % duration` for loops, else clamped to `duration` [fx.js:createFx].
- `draw(frame, layer)`: `"back"` draws only `drawBack`, `"front"` only `draw`, any other value both [fx.js:createFx].
- `stop()` fades out over 0.3 s; `done()` is true after that fade or when a one-shot reaches `duration` [fx.js:createFx].
- `resolveOptions` resamples a caller ramp to the default ramp's length (as hex strings), and fills `actor` with `stockActor` when `meta.actor` is set [fx.js:resolveOptions].
- `painterFor` returns one cached `Painter` per frame, reset on every call [fx.js:painterFor].
- `chain` sub-effects get seed `(o.seed ?? 1) + index`; after drawing, `chain` restores the painter's `tx, ty, fx, cs, sn, fade, lightK` (not `layer`) [chain.js:chain].

## Side Effects
- `createFx().draw`, `Painter` drawing and `chain` mutate the passed frame's buffers and the cached painter's state [fx.js:createFx; painter.js:Painter; chain.js:chain].
- `clearFrame` zero-fills both buffers; `composite` writes RGBA bytes into the caller's `out` [fx.js:clearFrame; fx.js:composite].
- `chain` mutates each sub-instance's `options.x/y/flip` per draw [chain.js:chain].
- Module-level caches and scratch state: `WeakMap`s keyed by frame (`painters`) and sprite (`sprites`) [fx.js:painterFor; painter.js]; `DUMMY`, `REST_MASK`, `REST_PX`, `NEAREST` [act.js]; shared scratch buffers, mutable draw flags (`clipBody`, `clipWeapon`, `curFrameIndex`, `curDim`, `onlyPart`), lazy `REST_FRAMES` and the `CACHE` Map [rig.js].
- No I/O or network.

## Verification
- Run: `npm run check`
