// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Die Filme des Originals in unseren Menüs: Waffen und Körperteile entstehen als Drahtgitter und werden fest, der Körper in
// der Kältekammer wird Teil für Teil bestückt und atmet. Gelesen werden sie aus den Spieldateien des Spielers (`film`), hier
// ausgepackt, vom alten Hintergrund befreit und vergrößert. Beide Leinwände bleiben, auch wenn `Desk` die Seite neu baut.
const Film = (() => {
  const { invoke } = window.__TAURI__.core;
  const WIDTH = 139, HEIGHT = 295, BUILD = 24, BREATH = 16, HEAD = 48;
  const [BODY, BRAIN, ARMS, LEGS] = [0, 1, 2, 3];
  // Wo die Teile im Bild des Körpers liegen, und in welcher Folge sie erscheinen
  const PLACES = [[23, 0, 93, 197], [46, 0, 47, 50], [0, 49, 139, 148], [23, 98, 93, 197]], ORDER = [LEGS, BODY, ARMS, BRAIN], STAGGER = 220;
  const known = new Map();
  let colours = null, key = null, broken = false, changed = () => {};

  // --- Dateien ---
  /** Packt einen Film aus; sein Kopf ist kürzer als im üblichen FLC. Das letzte Bild führt nur zum ersten zurück und fällt weg. */
  function unpack(b) {
    const v = new DataView(b.buffer, b.byteOffset, b.byteLength), width = v.getUint16(8, true), height = v.getUint16(10, true), frames = [];
    let now = new Uint8Array(width * height);
    for (let at = 12, count = v.getUint16(6, true); count-- && at + 16 <= b.length; at += v.getUint32(at, true)) {
      now = now.slice();
      for (let p = at + 16, parts = v.getUint16(at + 6, true); parts--; p += v.getUint32(p, true)) {
        const kind = v.getUint16(p + 4, true);
        let q = p + 6;
        if (kind === 15) for (let y = 0; y < height; y++) {
          q++;
          for (let x = y * width; x < (y + 1) * width;) {
            const n = v.getInt8(q++);
            if (n >= 0) { now.fill(b[q++], x, x + n); x += n; } else { now.set(b.subarray(q, q - n), x); q -= n; x -= n; }
          }
        }
        else if (kind === 7) {
          let y = 0, lines = v.getUint16(q, true);
          for (q += 2; lines;) {
            const n = v.getInt16(q, true);
            q += 2;
            if ((n & 0xc000) === 0xc000) { y -= n; continue; }
            if (n < 0) { now[(y + 1) * width - 1] = n & 255; continue; }
            let x = y * width;
            for (let k = 0; k < n; k++) {
              x += b[q];
              const m = v.getInt8(q + 1);
              q += 2;
              if (m >= 0) { now.set(b.subarray(q, q + m * 2), x); q += m * 2; x += m * 2; }
              else { for (let e = x - m * 2; x < e; x += 2) { now[x] = b[q]; now[x + 1] = b[q + 1]; } q += 2; }
            }
            y++;
            lines--;
          }
        }
      }
      frames.push(now);
    }
    if (frames.length > 1) frames.pop();
    return { width, height, frames };
  }
  /** Ein Film oder Standbild, sobald es da ist; `null` heißt noch nicht. */
  function get(name) {
    if (!known.has(name)) {
      known.set(name, null);
      invoke('film', { name }).then(data => known.set(name, name.endsWith('.FLI') ? unpack(new Uint8Array(data)) : new Uint8Array(data)))
        .catch(() => { if (!broken) { broken = true; changed(); } });
    }
    return known.get(name);
  }

  // --- Farben und Vergrößern ---
  const pack = (r, g, b, a = 255) => (a << 24 | b << 16 | g << 8 | r) >>> 0;
  function near(a, b) {
    if (a === b) return true;
    if (!(a >>> 24) || !(b >>> 24)) return false;
    const [x, y, z] = [0, 8, 16].map(s => (a >>> s & 255) - (b >>> s & 255));
    return x * x + y * y + z * z < 500;
  }
  /** Doppelt so groß, Schrägen bleiben glatt (Scale2x). */
  function paint(canvas, from, width, height) {
    if (canvas.width !== width * 2 || canvas.height !== height * 2) [canvas.width, canvas.height] = [width * 2, height * 2];
    const g = canvas.getContext('2d'), image = g.createImageData(width * 2, height * 2), to = new Uint32Array(image.data.buffer);
    for (let y = 0, i = 0; y < height; y++) for (let x = 0; x < width; x++, i++) {
      const c = from[i], up = y ? from[i - width] : c, down = y < height - 1 ? from[i + width] : c, left = x ? from[i - 1] : c, right = x < width - 1 ? from[i + 1] : c, o = i * 2 + y * width * 2;
      if (up === down || left === right) { to[o] = to[o + 1] = to[o + width * 2] = to[o + width * 2 + 1] = c; continue; }
      const a = near(left, up), b = near(up, right), d = near(left, down), e = near(down, right);
      to[o] = a && !b && !d ? left : c;
      to[o + 1] = b && !a && !e ? right : c;
      to[o + width * 2] = d && !a && !e ? left : c;
      to[o + width * 2 + 1] = e && !b && !d ? right : c;
    }
    g.putImageData(image, 0, 0);
  }

  /** Eine Leinwand, die sich selbst weiterzeichnet, solange sie zu sehen ist. */
  function stage(className, step, leave) {
    const canvas = Object.assign(document.createElement('canvas'), { className });
    let running = false;
    const next = time => { if (!canvas.isConnected) { running = false; leave(); return; } if (colours) step(time); requestAnimationFrame(next); };
    return { canvas, run() { if (!running) { running = true; requestAnimationFrame(next); } return canvas; } };
  }

  /** Legt ein Bild an seinen Platz `[x, y, Breite, Höhe]`, ohne den Hintergrund `empty`, der so breit ist wie `out`; `clear`: Farbe 0 ist auch keiner. */
  function lay(out, across, px, [x0, y0, w, h], empty, clear = false, from = 0) {
    const free = (x, y) => clear && !px[y * w + x];
    const solid = (x, y) => x >= 0 && y >= from && x < w && y < h && !free(x, y) && px[y * w + x] !== empty[(y0 + y) * across + x0 + x];
    for (let y = from; y < h; y++) for (let x = 0; x < w; x++) {
      // Gleicht ein Punkt zufällig dem Hintergrund, füllen ihn seine Nachbarn
      if (solid(x, y) || !free(x, y) && solid(x - 1, y) + solid(x + 1, y) + solid(x, y - 1) + solid(x, y + 1) > 2) out[(y0 + y) * across + x0 + x] = colours[px[y * w + x]];
    }
  }

  /** Einzelne Filme haben ihren eigenen Hintergrund; dann dient ihr erstes Bild, das fast leer ist. */
  function backdrop(first, empty) {
    let other = 0;
    for (let i = 0; i < first.length; i++) other += first[i] !== empty[i];
    return other > first.length / 2 ? first : empty;
  }

  // --- Eine Waffe oder ein Körperteil ---
  const model = { name: '', start: 0, last: '' };
  const single = stage('film', time => {
    // Ganz am Anfang dieses Films ist nur der Hintergrund zu sehen
    const film = get(model.name), empty = get('WEP-20.FLI')?.frames[0];
    if (!film || !empty) { if (model.last) { model.last = ''; single.canvas.width = single.canvas.width; } return; }
    model.start ||= time;
    const { width, height, frames } = film, k = Math.min(Math.floor((time - model.start) / 1000 * BUILD), frames.length - 1), state = `${model.name} ${k} ${key}`;
    if (state === model.last) return;
    model.last = state;
    const out = new Uint32Array(width * height);
    lay(out, width, frames[k], [0, 0, width, height], film.empty ??= backdrop(frames[0], empty));
    paint(single.canvas, out, width, height);
  }, () => { model.name = ''; });
  single.canvas.onclick = () => { model.start = 0; };
  function item(name) {
    if (broken) return null;
    if (name !== model.name) Object.assign(model, { name, start: 0 });
    return single.run();
  }

  // --- Der ganze Körper ---
  const slots = [0, 1, 2, 3].map(() => ({ file: null, next: null, phase: 'none', start: 0 }));
  let who = null, skin = 0, still = 0, state = '', shape = null;
  // Geräusche wie im Original: Umbau, fertig, dann ein- und ausatmen; das nur, wenn der Körper vollständig ist
  const [REBUILD, DONE, BREATHE] = [0, 1, 2], PAUSE = 2900;
  let sound = () => {}, whole_since = 0, beat = null;
  /** Der Umriss des Menschen: was beide Hintergründe gemeinsam haben. */
  function outline() {
    if (shape) return shape;
    const [a, b] = [get('BGMAN.DAT'), get('BGMANZ.DAT')];
    if (!a || !b) return null;
    const light = c => { const v = colours[c]; return (v & 255) * .3 + (v >>> 8 & 255) * .59 + (v >>> 16 & 255) * .11; };
    const hard = a.map((c, i) => Math.min(Math.max((Math.min(light(c), light(b[i])) - 52) / 18, 0), 1) * 255);
    // Der Rand ist gerastert; der Mittelwert der Nachbarn glättet ihn
    return shape = hard.map((_, i) => { let sum = 0; for (const y of [-WIDTH, 0, WIDTH]) for (const x of [-1, 0, 1]) sum += hard[i + x + y] ?? 0; return sum / 9; });
  }
  const files = ([body, brain, arms, legs]) => [body && `M${body}B`, body && brain && `M${body}BB`, body && arms && `M${body}A${arms}`, body && legs && `M${body}L${legs}`];
  const whole = stage('film', time => {
    const back = outline();
    if (!back) return;
    const parts = slots.map((s, i) => {
      const since = Math.floor((time - s.start) / 1000 * BUILD);
      if (s.phase === 'out') {
        const film = get(`${s.file}O.FLI`);
        if (film && since < film.frames.length) return [film.frames[Math.max(since, 0)], `o${since}`];
        if (film) Object.assign(s, { phase: s.next ? 'in' : 'none', file: s.next, start: time });
      }
      if (s.phase === 'in') {
        const film = get(`${s.file}I.FLI`);
        get(`${s.file}.DAT`);
        if (!film) { s.start = Math.max(s.start, time); return [null, 'w']; }
        const k = Math.floor((time - s.start) / 1000 * BUILD);
        if (k < 0) return [null, 'w'];
        if (k < film.frames.length) return [film.frames[k], `i${k}`];
        s.phase = 'on';
        still = time;
      }
      const image = s.phase === 'on' && get(`${s.file}.DAT`);
      return [image || null, image ? s.file : ''];
    });
    // Sind Körper und Arme fertig, atmet beides
    const calm = slots.every(s => s.phase === 'on' || s.phase === 'none') && slots[ARMS].phase === 'on', breath = calm && get(`${slots[ARMS].file}.FLI`);
    const full = breath && slots.every(s => s.phase === 'on');
    if (!full) whole_since = 0;
    else if (!whole_since) { whole_since = time; beat = null; sound(DONE); }
    const from = full ? whole_since + PAUSE : still, k = breath && time > from ? Math.floor((time - from) / 1000 * BREATH) % breath.frames.length : 0;
    if (full && time > from) { const now = k < breath.frames.length / 2 ? 0 : 1; if (now !== beat) { beat = now; sound(BREATHE + now); } }
    const now = `${parts.map(p => p[1])} ${k} ${key} ${skin}`;
    if (now === state) return;
    state = now;
    const out = new Uint32Array(WIDTH * HEIGHT), [r, g, b] = [[149, 131, 255], [124, 170, 250], [94, 196, 240], [70, 212, 228], [53, 224, 216]][skin];
    for (let i = 0; i < out.length; i++) if (back[i]) out[i] = pack(r, g, b, back[i] * (.42 + skin * .07));
    const empty = get('BGMAN.DAT'), put = (px, place, from) => lay(out, WIDTH, px, place, empty, true, from);
    if (parts[LEGS][0]) put(parts[LEGS][0], PLACES[LEGS]);
    if (breath) {
      if (slots[BRAIN].phase === 'on') put(breath.frames[k], [0, 0, WIDTH, 197]);
      else { put(breath.frames[k], [0, 0, WIDTH, 197], HEAD); if (parts[BODY][0]) put(parts[BODY][0].subarray(0, HEAD * 93), [23, 0, 93, HEAD]); }
    }
    else for (const i of [BODY, ARMS, BRAIN]) if (parts[i][0]) put(parts[i][0], PLACES[i]);
    paint(whole.canvas, out, WIDTH, HEIGHT);
  }, () => { who = null; whole_since = 0; });
  /** `levels`: Stufe von Körper, Hirn, Armen und Beinen. Bei einem anderen Agenten baut sich alles neu auf, sonst nur, was sich ändert. */
  function body(agent, levels, layer) {
    if (broken) return null;
    const now = performance.now(), other = agent !== who;
    skin = Math.min(layer, 4);
    let built = false;
    files(levels).forEach((file, i) => {
      const s = slots[i], id = file ? `${file} ${levels[i]}` : null;
      file ||= null;
      built ||= other ? !!file : id !== s.id;
      if (other) Object.assign(s, { id, file, next: null, phase: file ? 'in' : 'none', start: now + ORDER.indexOf(i) * STAGGER });
      else if (id !== s.id) Object.assign(s, s.file && s.phase !== 'none' ? { id, next: file, phase: 'out', start: now } : { id, file, phase: file ? 'in' : 'none', start: now });
    });
    if (other) whole_since = 0;
    if (built) sound(REBUILD);
    who = agent;
    return whole.run();
  }

  /** Die Farben des laufenden Menüs; beim Überblenden ändern sie sich. */
  function palette(p) {
    if (p.key === key) return;
    let sum = 0;
    for (const v of p) sum += v;
    if (sum < 20000) return; // noch dunkel
    key = p.key;
    shape = null;
    colours = Uint32Array.from({ length: 256 }, (_, i) => pack(p[i * 3], p[i * 3 + 1], p[i * 3 + 2]));
  }
  return { item, body, palette, onfail(f) { changed = f; }, onsound(f) { sound = f; } };
})();
