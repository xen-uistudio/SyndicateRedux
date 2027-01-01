// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Hinweise im Einsatz: Von jedem Ziel führt ein schräger Strich zu einer kurzen Aufschrift, was damit zu tun ist. Welche es
// gibt und wo sie im Bild liegen, kommt mit jedem Bild aus core/src/hint.rs.
const Hints = (() => {
  const canvas = document.getElementById('marks'), g = canvas.getContext('2d');
  const RED = '#ff5a72', CYAN = '#5cece4', VIOLET = '#b9a8ff', GREEN = '#8cec7e', WHITE = '#f4f0ff', ORANGE = '#ffa53c';
  // Unter denselben Nummern wie `Task` in core/src/hint.rs
  const TASKS = [null, ['Ziel eliminieren', RED], ['Überzeugen', VIOLET], ['Eliminieren oder überzeugen', RED], ['Beschützen', CYAN], ['Zerstören', RED],
    ['Objekt bergen', GREEN], ['Träger eliminieren, Objekt bergen', GREEN], ['Zum Zielpunkt begleiten', CYAN], ['Zum Zielpunkt bringen', GREEN],
    ['Zum Zielpunkt fahren', CYAN], ['Benutzen', GREEN], ['Zielpunkt erreichen', WHITE], ['Hierher bringen', WHITE], ['Angreifer', ORANGE]];
  const ATTACKER = 14;
  // Alles in Punkten eines Bilds mit 480 Zeilen. Oben liegen die Agenten, unten links der Sucher
  const LENGTHS = [20, 34, 50], HEAD = 66, MAP = [132, 308], NEAR = 90, FADE = 180;
  const known = new Map();
  let list = [], before = 0, blank = true, size = 7;

  /** Liest die Hinweise aus der Nachricht ab `at`; liefert, wo es dahinter weitergeht. */
  function load(data, at) {
    const count = data.getUint8(at++);
    list = Array.from({ length: count }, (_, i) => { const p = at + i * 12; return { task: data.getUint8(p), id: data.getInt16(p + 2, true), x: data.getFloat32(p + 4, true), y: data.getFloat32(p + 8, true) }; });
    return at + count * 12;
  }
  const apart = (a, b) => a[2] < b[0] || b[2] < a[0] || a[3] < b[1] || b[3] < a[1];
  /** Wohin der Strich führt: nach rechts oder links, nach oben oder unten, verschieden lang. */
  function box(h, [side, up, length], width) {
    const x = h.x + side * length, y = h.y + up * length, far = x + side * width;
    return [Math.min(x, far) - 2, y - size - 3, Math.max(x, far) + 2, y + 2];
  }
  const free = (b, taken, broad) => b[0] > 2 && b[2] < broad - 2 && b[1] > HEAD && b[3] < 476 && (b[0] > MAP[0] || b[3] < MAP[1]) && taken.every(t => apart(b, t));
  /** Der Strich als Kette kleiner Felder, damit er keine Aufschrift kreuzt und keine auf ihm liegt. */
  const line = (h, [side, up, length]) => Array.from({ length: length / 4 | 0 }, (_, i) => { const d = (i + 1) * 4, x = h.x + side * d, y = h.y + up * d; return [x - .5, y - .5, x + .5, y + .5]; });
  const WAYS = [-1, 1].flatMap(up => LENGTHS.flatMap(length => [[1, up, length], [-1, up, length]]));

  /** Zeichnet die Hinweise über ein Bild, das `broad` Punkte breit ist. */
  function draw(on, broad) {
    if (!on || !list.length) {
      if (!blank) g.clearRect(0, 0, canvas.width, canvas.height);
      blank = true;
      known.clear();
      return;
    }
    const now = performance.now(), step = Math.min((now - before) / FADE, 1), u = canvas.height / 480;
    before = now;
    blank = false;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, canvas.width, canvas.height);
    g.scale(u, u);
    // Auch in einem kleinen Fenster bleibt es lesbar
    size = Math.max(7, 11 * devicePixelRatio / u);
    g.font = `600 ${size}px ${getComputedStyle(canvas).fontFamily}`;
    g.lineJoin = g.lineCap = 'round';
    // Wer schon eine Aufschrift hat, behält sie und ihren Platz; so springt nichts hin und her
    // Ziele des Auftrags gehen vor
    const all = list.filter(h => TASKS[h.task]).sort((a, b) => (a.task === ATTACKER) - (b.task === ATTACKER) || !!known.get(b.id)?.way - !!known.get(a.id)?.way || a.id - b.id), taken = [], named = [], marks = all.map(h => [h.x - 3, h.y - 3, h.x + 3, h.y + 3]);
    for (const h of all) {
      const k = known.get(h.id) ?? { part: 0, way: null };
      known.set(h.id, k);
      k.seen = now;
      const [text, colour] = TASKS[h.task], label = tr(text), width = g.measureText(label).width + 4;
      // Stehen gleiche Ziele beisammen, genügt eine Aufschrift; wer schon eine hat, gibt sie erst später ab
      const alone = named.every(n => n.task !== h.task || Math.hypot(n.x - h.x, n.y - h.y) > NEAR * (k.way ? .7 : 1));
      const way = alone ? [k.way, ...WAYS].find(w => w && free(box(h, w, width), [...taken, ...marks], broad) && line(h, w).slice(0, -1).every(l => taken.every(t => apart(l, t)))) : null;
      if (way !== k.way) k.part = 0;
      k.way = way ?? null;
      k.part = Math.min(k.part + step, 1);
      if (way) { named.push(h); taken.push(box(h, way, width), ...line(h, way)); }
      paint(h, k, label, colour, width);
    }
    for (const [id, k] of known) if (k.seen !== now) known.delete(id);
  }
  function paint(h, { way, part }, label, colour, width) {
    // Eine Raute am Ziel
    const mark = () => { g.beginPath(); g.moveTo(h.x, h.y - 2.6); g.lineTo(h.x + 2.6, h.y); g.lineTo(h.x, h.y + 2.6); g.lineTo(h.x - 2.6, h.y); g.closePath(); };
    g.fillStyle = colour;
    g.strokeStyle = 'rgb(9 8 24 / .75)';
    g.lineWidth = 1.6;
    mark();
    g.stroke();
    g.fill();
    if (!way) return;
    const [side, up, length] = way, reach = Math.min(part * 2, 1), x = h.x + side * length * reach, y = h.y + up * length * reach, far = x + side * width * Math.max(part * 2 - 1, 0);
    if (part > .5) { g.fillStyle = 'rgb(9 8 24 / .72)'; g.fillRect(Math.min(x, far), y - size - 2.5, Math.abs(far - x), size + 2.5); }
    g.beginPath();
    g.moveTo(h.x + side * 2.6, h.y + up * 2.6);
    g.lineTo(x, y);
    if (part > .5) g.lineTo(far, y);
    g.stroke();
    g.strokeStyle = colour;
    g.lineWidth = .8;
    g.stroke();
    if (part < 1) return;
    g.fillStyle = WHITE;
    g.textAlign = 'left';
    g.textBaseline = 'alphabetic';
    g.fillText(label, Math.min(x, far) + 2, y - 2.6);
  }
  return { load, draw, fit(width, height, style) { canvas.width = width; canvas.height = height; canvas.style.width = style.width; canvas.style.height = style.height; blank = true; } };
})();
