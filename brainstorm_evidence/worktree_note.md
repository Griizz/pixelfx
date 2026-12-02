# Note on the game worktree, observed during round 3 (2026-12-01, about 14:00)

Observed by the brief's caller by reading files; nothing was run.

The worktree `/home/griizz/.herdr/worktrees/vsurrivor+towerdefense/feature-pixel-fx` has uncommitted changes made by another agent working for the author while round 3 ran: `rust/src/pixelfx/layer.rs`, `rust/src/pixelfx/mod.rs`, `rust/src/lib.rs` modified, `rust/src/pixelfx/sheet.rs` new. The committed state (commit 3a7b3d2) is what the concept and all earlier measurements describe.

What the uncommitted code does:

- **Sprite sheets baked at run time.** For each weapon colour, the existing CPU explosion (`explosion.rs`, seed 1) is played once at five radii (8, 12, 18, 27 and 40 effect pixels), 30 frames per second, composited, trimmed and packed into one RGBA image per colour and size (`sheet.rs`, `Sheet::bake`; baking runs on all cores through rayon in `layer.rs`, `prepare`).
- **One textured quad per live blast per frame.** A blast picks the closest baked radius, scales the quad to its own radius, and is mirrored left-right and top-bottom by a counter so that blasts of one colour and size differ (`layer.rs`, `blast` and `update`, drawn with `RenderingServer.canvas_item_add_texture_rect_region`).
- **Cap raised to 512 live blasts.** A comment in `layer.rs` states: "Each is a quad a frame: 512 cost about 0.1 ms of CPU and 0.35 ms of GPU." The method behind that figure is not in the file; treat it as that agent's claim.

What follows for the brief:

- The round 1 brief lists baked sprite sheets under "Rejected during ideation: rejected by author", with the reason that effects must take any radius, follow moving objects and change shape. The author's own game branch is now trying baked sheets for blasts, with five sizes and scaling in between. For blasts, which neither follow objects nor change shape, that rejection no longer describes what is being built. For chain lightning and trails the reason still stands.
- If the comment's figure holds, 512 live blasts cost about 0.45 ms on this route, against about 61 ms for 512 on the committed CPU port (0.12 ms each) and against the 3 ms pass line.
- What this route gives up: one seed per colour and size (plus four mirrorings), a pixel size that changes when a sheet is scaled to a radius between the baked ones, video memory per colour and size, and any effect whose shape depends on the game world.
