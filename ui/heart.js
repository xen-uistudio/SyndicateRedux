// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Der Herzmonitor je Agent: Ein Leuchtpunkt schreibt den Puls von links nach rechts und überschreibt dabei die alte
// Spur. Je höher die Anspannung aus core/src/hud.rs, desto schneller und höher schlägt er aus.
const Hearts = (() => {
  const canvas = document.querySelector('#hud .hearts'), hud = canvas.parentElement, after = canvas.nextSibling, g = canvas.getContext('2d');
  // Lage des Feldes in jeder Karte, in Bildpunkten des Spiels
  const PITCH = 157, LEFT = 27, TOP = 2, WIDTH = 92, HEIGHT = 20, FINE = 3, SPEED = 44, COUNT = WIDTH * FINE;
  // In der Liste der Agenten steht er kleiner und endet bei RIGHT
  const SMALL = .41, RIGHT = 134;
  const LEVELS = [{ pulse: 66, size: .42, colour: [53, 224, 216] }, { pulse: 118, size: .7, colour: [255, 190, 84] }, { pulse: 174, size: 1, colour: [255, 72, 98] }];
  const DEAD = { pulse: 0, size: 0, colour: [140, 130, 165] };
  let hearts = [], scale = 1, broad = 640, pitch = 0, running = false, before = 0;

  // Ein Schlag über die Phase 0 bis 1: Vorhof, Zacke, Nachschwingen
  const bump = (p, at, width, height) => height * Math.exp(-(((p - at) / width) ** 2));
  const beat = p => bump(p, .14, .035, .13) - bump(p, .255, .018, .16) + bump(p, .3, .022, 1) - bump(p, .35, .022, .34) + bump(p, .56, .055, .24);

  const levelOf = a => a.alive ? LEVELS[a.stress] ?? LEVELS[0] : DEAD;
  function advance(h, seconds) {
    const level = levelOf(h.agent), aim = level.pulse && level.pulse + h.agent.mood * .12 + Math.sin(h.time * .7 + h.agent.id) * 3 + h.agent.id * 2;
    // Der Puls steigt schnell und beruhigt sich langsam
    h.time += seconds;
    h.pulse = level.pulse ? h.pulse + (aim - h.pulse) * Math.min(seconds * (aim > h.pulse ? 4 : .9), 1) : 0;
    h.size += (level.size - h.size) * Math.min(seconds * 5, 1);
    h.rest += seconds * SPEED * FINE;
    for (; h.rest >= 1; h.rest--) {
      h.phase = (h.phase + h.pulse / 60 / SPEED / FINE) % 1;
      h.at = (h.at + 1) % COUNT;
      h.trace[h.at] = level === DEAD ? 0 : beat(h.phase) * h.size + (Math.random() - .5) * .05 * h.size;
      h.colours[h.at] = level.colour;
    }
  }
  function draw(h) {
    // Untereinander rückt jede Karte nach unten statt zur Seite
    if (pitch) g.setTransform(scale * SMALL, 0, 0, scale * SMALL, (RIGHT - (LEFT + WIDTH + 33) * SMALL) * scale, (h.agent.id * pitch + 2.6) * scale);
    else g.setTransform(scale, 0, 0, scale, 0, 0);
    const x0 = (pitch ? 0 : h.agent.id * PITCH) + LEFT, base = TOP + HEIGHT * .7, { colour, pulse } = levelOf(h.agent), rgb = c => c.join(' ');
    const glow = pulse ? Math.max(0, 1 - ((h.phase - .3 + 1) % 1) * 3) : 0;
    g.fillStyle = `rgb(${rgb(colour)} / ${.05 + (h.agent.stress === 2 ? glow * .22 : 0)})`;
    g.fillRect(x0, TOP, WIDTH, HEIGHT);
    g.strokeStyle = `rgb(${rgb(colour)} / .13)`;
    g.lineWidth = .4;
    g.beginPath();
    for (let x = 0; x <= WIDTH; x += WIDTH / 16) { g.moveTo(x0 + x, TOP); g.lineTo(x0 + x, TOP + HEIGHT); }
    for (let y = 0; y <= HEIGHT; y += HEIGHT / 4) { g.moveTo(x0, TOP + y); g.lineTo(x0 + WIDTH, TOP + y); }
    g.stroke();
    // Die Spur verblasst mit dem Alter; vor dem Leuchtpunkt bleibt eine Lücke
    g.lineCap = g.lineJoin = 'round';
    g.lineWidth = 1.1;
    const point = i => [x0 + i / FINE, base - h.trace[i] * HEIGHT * .62], step = 6;
    for (let age = COUNT - 24; age > 0; age -= step) {
      const from = (h.at - age + COUNT) % COUNT;
      g.beginPath();
      let last = -1;
      for (let k = 0; k <= Math.min(step, age); k++) {
        const i = (from + k) % COUNT;
        if (i < last || last < 0) g.moveTo(...point(i)); else g.lineTo(...point(i));
        last = i;
      }
      g.strokeStyle = `rgb(${rgb(h.colours[from])} / ${.2 + .8 * (1 - age / COUNT) ** 1.5})`;
      g.stroke();
    }
    const [x, y] = point(h.at);
    g.save();
    g.shadowColor = `rgb(${rgb(colour)})`;
    g.shadowBlur = 4 * scale;
    g.fillStyle = '#fff';
    g.beginPath(); g.arc(x, y, 1.1, 0, 7); g.fill();
    // Zahl und Herz schlagen mit
    g.fillStyle = `rgb(${rgb(colour)})`;
    g.shadowBlur = (2 + 5 * glow) * scale;
    g.textAlign = 'right';
    g.font = '600 13px "Bahnschrift", "DIN Alternate", "Segoe UI", sans-serif';
    g.fillText(pulse ? Math.round(h.pulse) : '--', x0 + WIDTH + 32, TOP + 11);
    g.restore();
    g.textAlign = 'right';
    g.fillStyle = `rgb(${rgb(colour)} / .75)`;
    g.font = '400 5.5px "Bahnschrift", "DIN Alternate", "Segoe UI", sans-serif';
    if (!pitch) g.fillText('BPM', x0 + WIDTH + 32, TOP + 19);
    const s = 1 + glow * .35;
    g.save();
    g.translate(x0 + WIDTH + 12, TOP + 16.8);
    g.scale(s, s);
    g.beginPath(); g.moveTo(0, 2.6); g.bezierCurveTo(-5, -1, -2.4, -4, 0, -1.6); g.bezierCurveTo(2.4, -4, 5, -1, 0, 2.6); g.fill();
    g.restore();
  }
  function frame(now) {
    if (!running) return;
    const seconds = Math.min((now - before) / 1000, .1);
    before = now;
    if (document.getElementById('pausemenu').hidden && document.hasFocus()) for (const h of hearts) advance(h, seconds);
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, canvas.width, canvas.height);
    hearts.forEach(draw);
    requestAnimationFrame(frame);
  }
  /** Neue Werte der Agenten; ohne Agenten steht der Monitor still. */
  function show(agents) {
    if (!agents) { running = false; hearts = []; return; }
    hearts = agents.map(agent => {
      const h = hearts.find(h => h.agent.id === agent.id) ?? { trace: new Float32Array(COUNT), colours: new Array(COUNT).fill(LEVELS[0].colour), at: 0, phase: agent.id * .23, pulse: LEVELS[0].pulse, size: LEVELS[0].size, rest: 0, time: agent.id * 9 };
      h.agent = agent;
      return h;
    });
    if (!running) { running = true; before = performance.now(); requestAnimationFrame(frame); }
  }
function fit(width = broad) {
    broad = width; scale = width / 640;
    canvas.width = pitch ? PITCH * scale : width;
    canvas.height = Math.ceil((3 * pitch + 24) * scale);
  }
  /** Stehen die Karten untereinander? `rows`: Abstand der Karten, 0 heißt nebeneinander. */
  function stack(rows) { if (rows !== pitch) { pitch = rows; fit(); } }
  /** Zurück ins HUD; unsere Menüs leihen sich den Monitor für ihre Karten. */
  function home() { if (canvas.parentElement !== hud) { show(null); stack(0); hud.insertBefore(canvas, after); } }
  return { show, fit, stack, home, canvas };
})();
