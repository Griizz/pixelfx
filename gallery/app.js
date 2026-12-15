// The gallery: every effect playing live from its own code. Tiles start when they scroll into view; a click
// opens one effect with its options, a sprite sheet and the commands to export it. The effects run in the Rust
// engine, compiled to WebAssembly by `pixelfx build-gallery` (which points this import at ./pkg/ in dist/).

import init, { catalog, Live, layer_frames, sheet_frames } from "../dist/gallery/pkg/pixelfx.js";

const { memory } = await init();
const { effects, categories, pal: PAL, backdrops: BACKDROPS } = JSON.parse(catalog());
const REPO = "https://github.com/patch-gg/pixelfx";
const FX = effects.map((fx) => ({ ...fx, name: fx.meta.name }));
const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
// full-screen effects (transitions, weather, impact frames) fill a 16:9 stage edge to edge instead of floating in it
const isScreen = (fx) => fx.meta.screen;
const $ = (s) => document.querySelector(s);
function el(tag, props = {}, kids = []) {
  const e = Object.assign(document.createElement(tag), props);
  for (const k of [].concat(kids)) e.append(k);
  return e;
}

// ---- a live effect on a canvas, at an integer scale that fits the stage
class Player {
  constructor(canvas, fx, aspect, pad) {
    Object.assign(this, { canvas, fx, ctx: canvas.getContext("2d"), opts: {}, flip: false, actor: true, speed: 1, playing: true, view: "layered" });
    this.bg = fx.meta.bg;
    this.layout(aspect, pad);
  }
  // the art-pixel stage: the effect's canvas plus some room, stretched to the tile's aspect; CSS scales it up
  layout(aspect, pad) {
    Object.assign(this, { aspect, pad });
    // an act needs room for the whole performance, not just the effect's canvas
    const acted = this.acted, b = acted ? { ...this.fx.act.bounds } : null;
    // an act happens above the floor: don't spend the tile on bricks
    if (b) b.y1 = Math.min(b.y1, 22);
    const [w, h] = acted ? [b.x1 - b.x0, b.y1 - b.y0] : this.fx.meta.size, [ox, oy] = acted ? [-b.x0, -b.y0] : this.fx.meta.origin;
    this.W = Math.ceil(Math.max(w * (acted ? Math.min(pad, 1.1) : pad), h * (acted ? Math.min(pad, 1.1) : pad) * aspect));
    this.H = Math.ceil(this.W / aspect);
    this.x = Math.floor((this.W - w) / 2) + ox;
    // an act stands near the bottom of its tile, with the room above it
    this.y = acted ? Math.max(oy + 2, this.H - b.y1 - 2) : Math.floor((this.H - h) / 2) + oy;
    this.canvas.width = this.W;
    this.canvas.height = this.H;
    // shrinking pixel art nearest-neighbour drops whole 1 px lines; smooth it only when it has to shrink
    const shown = this.canvas.getBoundingClientRect().width * devicePixelRatio;
    this.canvas.style.imageRendering = shown && shown < this.W ? "auto" : "";
    this.live?.free();
    this.live = new Live(this.fx.id, this.W, this.H);
    this.live.view(this.view);
    this.img = this.ctx.createImageData(this.W, this.H);
    this.setBg(this.bg);
    this.restart();
  }
  setBg(kind) {
    this.bg = kind;
    this.live.backdrop(kind, this.y);
    this.dirty = true;
  }
  // "sheet" (the one sheet), "layered" or a layer's name
  setView(v) {
    this.view = v;
    if (this.fx.act) this.layout(this.aspect, this.pad);
    else {
      this.live.view(v);
      this.dirty = true;
    }
  }
  // an effect with an act plays it, unless the character is switched off or a single layer shows the plain effect
  get acted() {
    return !!this.fx.act && this.actor && (this.view === "sheet" || this.view === "layered");
  }
  restart() {
    this.live.start(this.acted, JSON.stringify({ x: this.x, y: this.y, flip: this.flip, ...this.opts }));
    this.acc = 0;
    this.wait = 0;
    this.dirty = true;
  }
  tick(dt) {
    const m = this.fx.meta, step = 1 / m.fps;
    if (this.playing) this.acc = Math.min(this.acc + dt * this.speed, 0.25);
    let moved = false;
    while (this.acc >= step) {
      this.acc -= step;
      if (!m.loop && (this.acted ? this.live.done() : this.live.t() >= m.duration)) {
        this.wait += step;
        if (this.wait > 0.45) this.restart();
      } else this.live.update(step);
      moved = true;
    }
    if (moved || this.dirty) this.render();
  }
  seek(t) {
    this.restart();
    this.live.update(t);
    this.render();
  }
  render() {
    // the stand-in character goes between the effect's back and front layers; an act draws its own
    this.live.render(this.actor);
    this.img.data.set(new Uint8ClampedArray(memory.buffer, this.live.pixels_ptr(), this.W * this.H * 4));
    const sx = this.live.shake_x(), sy = this.live.shake_y();
    if (sx || sy) this.ctx.clearRect(0, 0, this.W, this.H);
    this.ctx.putImageData(this.img, sx, sy);
    this.dirty = false;
  }
  free() {
    this.live.free();
  }
}

// ---- tiles
const tiles = [];
const sections = [];
function build() {
  $("#count").textContent = FX.length;
  const main = $("#grid");
  for (const c of categories) {
    const list = FX.filter((f) => f.cat === c.id);
    if (!list.length) continue;
    const grid = el("div", { className: "grid" });
    const sec = el("section", { id: c.id }, [el("div", { className: "section-head" }, [el("h2", { textContent: c.name + "." }), el("p", { textContent: c.blurb })]), grid]);
    sections.push({ c, sec, list });
    for (const fx of list) {
      const cv = el("canvas", { ariaLabel: fx.name });
      const b = fx.act ? fx.act.bounds : null, [fw, fh] = b ? [b.x1 - b.x0, b.y1 - b.y0] : fx.meta.size;
      const fig = el("figure", { className: isScreen(fx) ? "tile big screen" : fw > 200 || fh > 170 || (b && (fw > 130 || fx.act.target)) ? "tile big" : "tile", tabIndex: 0 }, [
        el("div", { className: "stage" }, cv),
        el("figcaption", {}, [el("b", { textContent: fx.name }), el("small", { textContent: fx.meta.loop ? "loop" : `${+fx.meta.duration.toFixed(2)}s` })]),
      ]);
      const t = { fx, fig, cv, player: null, visible: false, hover: false };
      fig.addEventListener("click", () => openDetail(fx));
      fig.addEventListener("keydown", (e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), openDetail(fx)));
      fig.addEventListener("pointerenter", () => (t.hover = true));
      fig.addEventListener("pointerleave", () => (t.hover = false));
      grid.append(fig);
      tiles.push(t);
    }
    main.append(sec);
  }
  const io = new IntersectionObserver((entries) => {
    for (const e of entries) {
      const t = tiles.find((x) => x.fig === e.target);
      t.visible = e.isIntersecting;
      if (t.visible && !t.player) {
        t.player = isScreen(t.fx) ? new Player(t.cv, t.fx, 16 / 9, 1) : new Player(t.cv, t.fx, 6 / 5, 1.25);
        if (reduced) t.player.seek(t.fx.meta.duration * 0.4);
      }
    }
  }, { rootMargin: "200px" });
  tiles.forEach((t) => io.observe(t.fig));
}

// ---- filters
const state = { cat: "all", q: "" };
function chips() {
  const box = $("#chips");
  const mk = (id, label, n) => {
    const b = el("button", { className: "chip", type: "button" }, [label, el("span", { textContent: n })]);
    b.dataset.cat = id;
    b.addEventListener("click", () => setCat(id));
    box.append(b);
  };
  mk("all", "all", FX.length);
  for (const s of sections) mk(s.c.id, s.c.name, s.list.length);
}
function setCat(id, fromHash = false) {
  state.cat = sections.some((s) => s.c.id === id) ? id : "all";
  document.querySelectorAll(".chip").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.cat === state.cat)));
  if (!fromHash) history.replaceState(null, "", state.cat === "all" ? location.pathname : "#" + state.cat);
  filter();
  if (!fromHash) window.scrollTo({ top: 0 });
}
function filter() {
  const q = state.q.trim().toLowerCase();
  let shown = 0;
  for (const s of sections) {
    let any = false;
    for (const fx of s.list) {
      const t = tiles.find((x) => x.fx === fx);
      const hit = (state.cat === "all" || state.cat === s.c.id) && (!q || [fx.id, fx.name, fx.meta.desc, ...fx.meta.tags].join(" ").toLowerCase().includes(q));
      t.fig.hidden = !hit;
      any ||= hit;
      shown += hit;
    }
    s.sec.hidden = !any;
  }
  $("#none").hidden = shown > 0;
}

// ---- detail
let detail = null;
function openDetail(fx) {
  const d = $("#detail");
  const big = $("#big"), screen = isScreen(fx);
  big.parentElement.classList.toggle("screen", screen);
  detail = screen ? new Player(big, fx, 16 / 9, 1) : new Player(big, fx, 16 / 10, 1.6);
  const m = fx.meta;
  $("#d-name").textContent = m.name;
  $("#d-id").textContent = fx.id;
  $("#d-desc").textContent = m.desc;
  const frames = Math.round(m.duration * m.fps) + (m.loop ? 0 : 1);
  $("#d-facts").replaceChildren(
    ...[["kind", m.loop ? "loop" : "one-shot"], ["length", `${+m.duration.toFixed(2)} s, ${frames} frames at ${m.fps} fps`], ...(fx.act ? [["acted", actFacts(fx)]] : []), ["canvas", `${m.size[0]} × ${m.size[1]} px`], ["layers", ""], ["tags", m.tags.join(", ")]].flatMap(([k, v]) => [el("dt", { textContent: k }), el("dd", { textContent: v, id: k === "layers" ? "d-layers" : "" })]),
  );
  // controls
  $("#d-bg").replaceChildren(...BACKDROPS.concat("none").map((b) => btn(b, () => detail.setBg(b), b === m.bg, "bg")));
  $("#d-speed").replaceChildren(...[0.25, 0.5, 1].map((s) => btn(`${s}×`, () => (detail.speed = s), s === 1, "speed")));
  showLayers();
  const pal = $("#d-pal");
  pal.replaceChildren(el("option", { value: "", textContent: "its own" }), ...Object.keys(PAL).map((k) => el("option", { value: k, textContent: k })));
  pal.value = "";
  $("#d-actor").hidden = !m.actor;
  $("#d-actor").setAttribute("aria-pressed", "true");
  $("#d-flip").setAttribute("aria-pressed", "false");
  $("#d-play").setAttribute("aria-pressed", "true");
  $("#d-play").textContent = "pause";
  $("#d-sheet").replaceChildren();
  code(fx);
  d.showModal();
  d.scrollTop = 0;
}
// what the body does around the effect, in a line: the wind-up, the freeze, the recovery
function actFacts(fx) {
  const [first, last] = fx.act.poses ?? [0, 0], lead = Math.max(0, -first), end = last - fx.meta.duration, hits = fx.act.freezes;
  const parts = [];
  if (lead > 0) parts.push(`${lead.toFixed(2)} s wind-up`);
  if (hits.length) parts.push(`${hits.length === 1 ? `${Math.round(hits[0].stop * 1000)} ms freeze` : `${hits.length} freezes`} at ${hits[0].t.toFixed(2)} s`);
  if (!fx.meta.loop && end > 0.02) parts.push(`${end.toFixed(2)} s recovery`);
  return parts.join(", ") || "the body moves with it";
}
function btn(label, fn, on, group) {
  const b = el("button", { className: "btn", type: "button", textContent: label });
  b.setAttribute("aria-pressed", String(!!on));
  b.addEventListener("click", () => {
    if (group) b.parentElement.querySelectorAll(".btn").forEach((x) => x.setAttribute("aria-pressed", String(x === b)));
    fn();
  });
  return b;
}
function code(fx) {
  const opts = { ...(detail.opts.palette ? { palette: "[…]" } : {}), ...(detail.flip ? { flip: true } : {}) };
  const flag = Object.keys(opts).length ? ` --opts '${JSON.stringify(opts).replace(/"\[…\]"/, "[…]")}'` : "";
  $("#d-code").textContent = [
    `# a sprite sheet per layer, .png each, a grey .emit.png for each layer that emits light + .json`,
    `pixelfx render ${fx.id} --sheet${flag}`,
    ``,
    `# or everything in one sheet`,
    `pixelfx render ${fx.id} --sheet --flat${flag}`,
    ...(fx.act ? [``, `# the act, character and all`, `pixelfx act ${fx.id} --sheet`] : []),
    ``,
    `# every effect, into sheets/`,
    `pixelfx sheets`,
  ].join("\n");
  $("#d-src").href = `${REPO}/blob/main/crates/pixelfx-effects/src/fx/${fx.id}.rs`;
}
// the options a bake of the detail player's look takes
function bakeOpts() {
  const m = detail.fx.meta;
  return JSON.stringify({ x: m.origin[0], y: m.origin[1], ...detail.opts, flip: detail.flip });
}
// the layers the effect draws on with the options as set, from a bake: the layers row and the view buttons
function showLayers() {
  const baked = layer_frames(detail.fx.id, bakeOpts());
  const layers = baked.layers;
  baked.free();
  $("#d-layers").textContent = layers.join(", ") || "none";
  if (detail.view !== "layered" && detail.view !== "sheet" && !layers.includes(detail.view)) detail.setView("layered");
  $("#d-view").replaceChildren(...["layered", ...layers, "sheet"].map((v) => btn(v === "sheet" ? "one sheet" : v, () => detail.setView(v), v === detail.view, "view")));
}
function sheet() {
  const fx = detail.fx, m = fx.meta, n = Math.max(1, Math.round(m.duration * m.fps) + (m.loop ? 0 : 1));
  const opts = bakeOpts();
  // the one-sheet view exports one sheet; every other view a sheet per layer it drew on. Cells are cropped to the
  // drawn pixels: w, h and the pivot come back with them.
  const flat = detail.view === "sheet";
  const baked = flat ? sheet_frames(fx.id, opts) : layer_frames(fx.id, opts);
  const sheets = flat ? [null] : baked.layers, px = baked.take_pixels();
  // the emission of the layers that emit light, a byte per pixel, n frames of w × h per layer
  const emitters = flat ? [] : baked.emit_layers, emission = flat ? null : baked.take_emission();
  const [w, h, px0, py0] = [baked.w, baked.h, baked.pivot_x, baked.pivot_y];
  baked.free();
  const cols = Math.min(n, Math.max(1, Math.ceil(Math.sqrt((n * h) / w)))), rows = Math.ceil(n / cols);
  const k = Math.max(1, Math.min(4, Math.floor(1100 / (cols * w))));
  const pics = sheets.map((layer, j) => {
    const cv = el("canvas", { width: cols * w, height: rows * h }), ctx = cv.getContext("2d"), img = ctx.createImageData(w, h);
    for (let i = 0; i < n; i++) {
      const at = (j * n + i) * w * h * 4;
      img.data.set(px.subarray(at, at + w * h * 4));
      ctx.putImageData(img, (i % cols) * w, Math.floor(i / cols) * h);
    }
    const pic = el("img", { src: cv.toDataURL("image/png"), alt: `${m.name} sprite sheet${layer ? `, ${layer} layer` : ""}`, width: cols * w * k, height: rows * h * k });
    return layer ? [el("p", { textContent: `${layer}${layer === "light" ? " (draw additive)" : ""}` }), pic] : [pic];
  });
  const greys = emitters.map((layer, j) => {
    const cv = el("canvas", { width: cols * w, height: rows * h }), ctx = cv.getContext("2d"), img = ctx.createImageData(w, h);
    for (let i = 0; i < n; i++) {
      const at = (j * n + i) * w * h;
      for (let p = 0; p < w * h; p++) img.data.set([emission[at + p], emission[at + p], emission[at + p], 255], p * 4);
      ctx.putImageData(img, (i % cols) * w, Math.floor(i / cols) * h);
    }
    const pic = el("img", { src: cv.toDataURL("image/png"), alt: `${m.name} sprite sheet, ${layer} layer emission`, width: cols * w * k, height: rows * h * k });
    return [el("p", { textContent: `${layer} emission (grey, ${layer}.emit.png: how strongly each pixel emits light, for the game's bloom)` }), pic];
  });
  const how = flat ? `pixelfx render ${fx.id} --sheet --flat` : `pixelfx render ${fx.id} --sheet`;
  $("#d-sheet").replaceChildren(...pics.flat(), ...greys.flat(), el("p", { textContent: `${n} frames of ${w} × ${h} px, pivot ${px0}, ${py0}, ${cols} across, ${m.fps} fps, ${m.loop ? "loops" : "plays once"}. Save the images, or run: ${how}` }));
}
function wireDetail() {
  const d = $("#detail");
  $("#d-close").addEventListener("click", () => d.close());
  d.addEventListener("close", () => {
    detail.free();
    detail = null;
  });
  d.addEventListener("click", (e) => e.target === d && d.close());
  $("#d-play").addEventListener("click", (e) => {
    detail.playing = !detail.playing;
    e.target.setAttribute("aria-pressed", String(detail.playing));
    e.target.textContent = detail.playing ? "pause" : "play";
  });
  $("#d-again").addEventListener("click", () => detail.restart());
  $("#d-flip").addEventListener("click", (e) => {
    detail.flip = !detail.flip;
    e.target.setAttribute("aria-pressed", String(detail.flip));
    detail.restart();
    code(detail.fx);
  });
  $("#d-actor").addEventListener("click", (e) => {
    detail.actor = !detail.actor;
    e.target.setAttribute("aria-pressed", String(detail.actor));
    // with an act, the character is the performance: off shows the effect alone, as a sprite sheet has it
    if (detail.fx.act) detail.layout(detail.aspect, detail.pad);
    detail.dirty = true;
  });
  $("#d-seed").addEventListener("click", () => {
    detail.opts.seed = 1 + Math.floor(Math.random() * 9999);
    detail.restart();
    showLayers();
  });
  $("#d-pal").addEventListener("change", (e) => {
    if (e.target.value) detail.opts.palette = PAL[e.target.value];
    else delete detail.opts.palette;
    detail.restart();
    showLayers();
    code(detail.fx);
  });
  $("#d-make").addEventListener("click", sheet);
  $("#d-copy").addEventListener("click", async (e) => {
    const text = $("#d-code").textContent;
    try {
      await navigator.clipboard.writeText(text);
      e.target.textContent = "copied";
    } catch {
      getSelection().selectAllChildren($("#d-code"));
      e.target.textContent = "selected";
    }
    setTimeout(() => (e.target.textContent = "copy"), 1400);
  });
}

// ---- the clock
let last = performance.now();
function frameLoop(now) {
  const dt = Math.min(0.1, (now - last) / 1000);
  last = now;
  if (detail) detail.tick(dt);
  else for (const t of tiles) if (t.visible && t.player && !t.fig.hidden && (!reduced || t.hover)) t.player.tick(dt);
  requestAnimationFrame(frameLoop);
}

build();
chips();
wireDetail();
$("#q").addEventListener("input", (e) => {
  state.q = e.target.value;
  filter();
});
setCat(location.hash.slice(1) || "all", true);
addEventListener("hashchange", () => setCat(location.hash.slice(1) || "all", true));
requestAnimationFrame(frameLoop);
