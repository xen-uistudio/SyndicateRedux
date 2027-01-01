// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Die Anzeige im Einsatz: liegt über dem Bild des Spiels, gezeichnet aus den Werten von core/src/hud.rs. Knöpfe
// tragen in `data-act` ihren Befehl und gehen als solcher an das Spiel (`press`).
const Hud = (() => {
  const box = document.getElementById('hud'), tip = box.querySelector('.tip');
  const SHIELD = 23, PERSUADERS = [7, 21], MEDIKITS = [27, 28], LIST = 12; // Energieschild und Medipacks stehen nicht in der Waffenliste
  const thermal = box.querySelector('.thermal'), pause = document.getElementById('pausemenu');
  let weapons = [], asked = false, now = null, last = '', open = null, waiting = 0, over = '', calm = false, tipped = '', dragged = null;

  const make = (kind, ...children) => { const e = document.createElement('div'); e.className = kind; e.append(...children); return e; };
  const part = (value, max) => Math.min(Math.max(value / max, 0), 1) || 0;
  const bar = (e, value) => e.style.setProperty('--part', value);

  // Symbole kommen als Strichzeichnung aus dem Spiel. Zweimal verdoppelt (Scale2x) werden die Treppen glatter;
  // als Vektor lassen sie sich einfärben.
  function twice({ width: w, height: h, lines }) {
    const at = (x, y) => lines[Math.min(Math.max(y, 0), h - 1) * w + Math.min(Math.max(x, 0), w - 1)], out = new Array(w * h * 4);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const p = at(x, y), up = at(x, y - 1), left = at(x - 1, y), right = at(x + 1, y), down = at(x, y + 1), i = (y * 2 * w + x) * 2, open = up !== down && left !== right;
      out[i] = open && left === up ? up : p;
      out[i + 1] = open && up === right ? right : p;
      out[i + w * 2] = open && left === down ? left : p;
      out[i + w * 2 + 1] = open && down === right ? right : p;
    }
    return { width: w * 2, height: h * 2, lines: out };
  }
  function outline(w) {
    if (!w.width) return '';
    const { width, height, lines } = twice(twice(w));
    let path = '';
    for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) if (lines[y * width + x]) {
      const from = x;
      while (x < width && lines[y * width + x]) x++;
      path += `M${from} ${y}H${x}V${y + 1}H${from}Z`;
    }
    return path;
  }
  function icon(w) {
    const e = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), path = document.createElementNS(e.namespaceURI, 'path');
    e.setAttribute('viewBox', `0 0 ${w.width * 4} ${w.height * 4}`);
    path.setAttribute('d', w.path);
    e.append(path);
    return e;
  }
  async function ask() {
    asked = true;
    const list = await window.__TAURI__.core.invoke('weapons');
    if (!list.length) { asked = false; return; }
    weapons = list.map(w => ({ ...w, path: outline(w) }));
    last = '';
  }
  function weapon(number, church) {
    const w = weapons[number - 1];
    return w ? make('weapon', icon(w), make('name', tr(church ? w.church : w.name))) : make('weapon');
  }
  // Knöpfe: Befehl, Erklärung und ein Zeichen aus einem Pfad in 24 mal 24
  const SHAPES = {
    group: 'M8 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm8.5 0a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7ZM1 20v-2c0-3 3-5 7-5s7 2 7 5v2Zm16 0h6v-2c0-3-2.5-4.6-6.5-4.6 1 1.2 1.5 2.6.5 6.6Z',
    shield: 'M12 2 21 5v6c0 5.5-3.7 9.3-9 11-5.3-1.7-9-5.5-9-11V5Z',
    medikit: 'M9 3h6v6h6v6h-6v6H9v-6H3V9h6Z',
    drop: 'M10 2h4v9h5l-7 7-7-7h5ZM4 20h16v2H4Z',
  };
  function act(e, command, title) { e.dataset.act = JSON.stringify(command); e.dataset.tip = title ? tr(title) : ''; return e; }
  function button(shape, on, command, title) {
    const e = make(`button ${shape}`, icon({ width: 6, height: 6, path: SHAPES[shape] }));
    e.classList.toggle('on', on);
    return act(e, command, title);
  }
  const inList = n => n !== SHIELD && !MEDIKITS.includes(n);
  const drop = (a, n) => button('drop', false, { drop: [a.id, n] }, 'Waffe ablegen');
  function agent(a, hud) {
    const e = make('agent', act(make('badge', String(a.id + 1)), { select: a.id }, 'Agent wählen · mit Strg in die Gruppe'), make('bar health'), make('bar shield'), make('bar energy'), make('mood'));
    e.style.left = `${157 * a.id}em`;
    e.dataset.agent = a.id;
    e.classList.toggle('active', a.active);
    e.classList.toggle('follows', a.follows && a.alive);
    e.classList.toggle('busy', a.busy);
    e.classList.toggle('dead', !a.alive);
    e.classList.toggle('guarded', a.guarded);
    const [, health, shield, energy, mood] = e.children;
    bar(health, part(a.health, a.max_health));
    health.classList.toggle('low', a.health * 3 < a.max_health);
    bar(shield, part(a.shield, 1024));
    bar(mood, a.mood / 88);
    e.classList.add(['calm', 'alert', 'fight'][a.alive ? a.stress : 0]);
    bar(energy, part(a.energy, a.max_energy));
    if (!a.alive) return e;
    const others = hud.agents.filter(o => o.alive && o.id !== a.id), grouped = a.active ? others.some(o => o.follows) : a.follows;
    if (others.length) e.append(button('group', grouped, { group: a.id }, a.active ? grouped ? 'Gruppe auflösen' : 'Alle folgen diesem Agenten' : grouped ? 'Aus der Gruppe nehmen' : 'In die Gruppe holen'));
    e.append(button('shield', a.guarded, { shield: a.id }, a.guarded ? 'Energieschild ausschalten' : 'Energieschild einschalten: schützt, kostet Energie'));
    if (a.medikit) e.append(button('medikit', false, { medikit: a.id }, 'Medipack benutzen'));
    const held = a.weapon || a.holstered, all = a.weapons.filter(inList);
    if (held || all.length) {
      const w = held ? act(weapon(held, hud.church), { weapon: [a.id, held, false] }, grouped && 'Rechtsklick: die ganze Gruppe') : make('weapon');
      if (PERSUADERS.includes(held)) {
        w.append(make('persuaded', String(a.persuaded)));
        w.dataset.tip = tr('Überzeugungskraft: Zivilisten zählen 1, Polizisten 2, Söldner 3, Agenten 5');
      }
      w.classList.toggle('drawn', a.weapon > 0);
      w.classList.toggle('loading', a.loading);
      e.append(w);
    }
    if (open === a.id) {
      if (held) e.append(drop(a, held));
      const rest = all.filter(n => n !== held).slice(0, LIST);
      if (rest.length) e.append(make('list', ...rest.map(n => make('carried', act(weapon(n, hud.church), { weapon: [a.id, n, false] }, grouped && 'Rechtsklick: die ganze Gruppe'), drop(a, n)))));
    }
    return e;
  }

  // Überzeugte: je Art ein Feld, darin je Person ein Strich in der Farbe dessen, was sie gerade tut
  const FOLK = ['Zivilisten', 'Agenten', 'Kirche', 'Punks', 'Söldner', 'Polizei', 'Forscher'], DOING = ['Folgt', 'Unterwegs', 'Hält die Stellung', 'Greift an', 'Holt etwas'], MOST = 24;
  function crowd(list, open, church) {
    const e = box.querySelector('.crowd'), picked = list.filter(f => f.picked);
    e.hidden = !list.length;
    arms(picked, church);
    if (!list.length) return;
    const field = (kind, name, people, command) => {
      const f = act(make(kind, make('folk', name, make('count', String(people.length)))), command), some = people.filter(p => p.picked).length;
      f.classList.toggle('on', some === people.length);
      f.classList.toggle('some', some > 0);
      f.dataset.tip = DOING.map((text, i) => [people.filter(p => p.doing === i).length, text]).filter(([n]) => n).map(([n, text]) => `${tr(text)}: ${n}`).join(' · ');
      return f;
    };
    const kinds = FOLK.map((name, k) => [name, k, list.filter(f => f.kind === k)]).filter(([, , people]) => people.length);
    const every = act(make('kind every', make('folk', tr('Überzeugte'), make('count', String(list.length)))), 'crowd', open ? 'Schließt das Menü, die Maus steuert wieder die Agenten' : 'Öffnet das Menü. Nur dann lassen sie sich anklicken');
    every.classList.toggle('on', open);
    if (!open) { e.replaceChildren(every); return; }
    const rows = kinds.map(([name, k, people]) => { const f = field('kind', tr(name), people, { kind: [k, false] }); f.append(make('people', ...people.slice(0, MOST).map(p => make(`one does${p.doing}${p.picked ? ' picked' : ''}`)))); return f; });
    const order = (name, command, title) => act(make('order', tr(name)), command, title);
    e.replaceChildren(every, ...rows, ...picked.length ? [order('Folgen', 'follow', 'Kommen zurück, folgen wieder und ziehen ihre Waffe wie der Agent'), order('Halt', 'stay', 'Bleiben stehen, wo sie sind'), order('Freigeben', 'free', 'Lässt sie gehen. Gegner sind danach wieder Gegner')] : []);
  }

  /** Was die Gewählten zusammen tragen: ziehen, wegstecken oder ablegen. */
  function arms(picked, church) {
    const e = box.querySelector('.arms'), all = [...new Set(picked.flatMap(f => f.weapons))].sort((a, b) => a - b);
    e.hidden = !all.length;
    e.replaceChildren(...all.map(n => {
      const own = picked.filter(f => f.weapons.includes(n)), out = own.filter(f => f.held === n).length, w = act(weapon(n, church), { arm: n }, out === own.length ? 'Waffe wegstecken' : 'Waffe ziehen');
      if (own.length > 1) w.append(make('persuaded', String(own.length)));
      w.classList.toggle('drawn', out > 0);
      return make('carried', w, button('drop', false, { lay: n }, 'Waffe ablegen'));
    }));
  }

  // Die Waffenliste klappt auf, solange der Mauszeiger auf der Waffe oder in der Liste steht
  function hover(target) {
    if (!pause.hidden) target = box;
    const field = target.closest?.('#hud .agent :is(.weapon, .drop, .list)'), id = field ? +field.closest('.agent').dataset.agent : null;
    if (id !== null && id === open || id === null && open === null) { clearTimeout(waiting); waiting = 0; }
    else if (!waiting) waiting = setTimeout(() => { waiting = 0; open = id; if (now) draw(now); }, id === null ? 250 : 120);
    const e = target.closest?.('[data-act], [data-hold]');
    over = e?.dataset.act ?? e?.dataset.hold ?? '';
    calm = !!target.closest?.('#hud .mood');
    mark();
  }
  // Nach jedem Zeichnen sind die Elemente neu; hervorgehoben wird darum über den Befehl
  function mark() {
    let text = '';
    for (const e of box.querySelectorAll('[data-act], [data-hold]')) { const on = (e.dataset.act ?? e.dataset.hold) === over; e.classList.toggle('pointed', on); if (on) text = e.dataset.tip; }
    if (calm) text = tr('Stimmung: links ruhig, rechts angriffslustig');
    const ground = !text && now?.ground && weapons[now.ground - 1] ? now.ground : 0, key = text || `${ground}`;
    if (key === tipped) return;
    tipped = key;
    tip.hidden = !text && !ground;
    tip.classList.toggle('ground', ground > 0);
    tip.replaceChildren(...ground ? [weapon(ground, now.church)] : [text]);
  }
  /** Zieht den Regler der Stimmung, solange die Taste gedrückt ist. */
  function drag(x) {
    if (!dragged) return null;
    const part = Math.min(Math.max((x - dragged.left) / dragged.width, 0), 1);
    return { command: { mood: [dragged.id, Math.round(part * 176 - 88)] } };
  }
  function release() { dragged = null; }
  /** Gehört der Klick unserer Anzeige? Dann bekommt das Spiel ihn nicht. */
  function press(target, down, key) {
    const e = target.closest?.('[data-act], #hud .mood, #hud .agent');
    if (!e || !pause.hidden) return null; // im Pausenmenü ruht die Anzeige
    if (e.matches('.mood')) { if (key.button) return {}; const r = e.getBoundingClientRect(); dragged = { id: +e.closest('.agent').dataset.agent, left: r.left, width: r.width }; return drag(key.clientX); }
    if (!down || !e.dataset.act) return {};
    const command = JSON.parse(e.dataset.act);
    // Rechts auf eine Waffe gilt der ganzen Gruppe, wie im Original
    const all = key.ctrlKey || key.shiftKey || key.button === 2;
    if (command.weapon) command.weapon[2] = all;
    else if (command.kind) { if (key.button) return {}; command.kind[1] = all; }
    else if (key.button) return {};
    else if (all && 'select' in command) return { command: { group: command.select } };
    return key.button === 1 ? {} : { command };
  }
  /** Der Hinweis bleibt am Mauszeiger und dabei im Bild. */
  function point(x, y, width) {
    const at = (v, from, before, after) => v > from ? `calc(${v - before} * var(--u) - 100%)` : `calc(${v + after} * var(--u))`;
    tip.style.translate = `${at(x, width - 200, 6, 14)} ${at(y, 420, 6, 18)}`;
  }

  /** Malt ein Bildstück des Spiels (Farben, dann Maske) auf eine Leinwand in seiner Größe. */
  function paint(canvas, patch, palette) {
    const n = patch.width * patch.height, data = patch.data;
    if (!n) return;
    if (canvas.width !== patch.width || canvas.height !== patch.height) [canvas.width, canvas.height] = [patch.width, patch.height];
    const g = canvas.getContext('2d'), image = g.createImageData(patch.width, patch.height);
    for (let i = 0; i < n; i++) if (data[n + i]) {
      const c = data[i] * 3;
      image.data.set([palette[c], palette[c + 1], palette[c + 2], 255], i * 4);
    }
    g.putImageData(image, 0, 0);
    canvas.style.width = `${patch.width}em`;
    canvas.style.height = `${patch.height}em`;
  }

  function draw(hud) {
    Hearts.show(hud.agents);
    box.querySelector('.agents').replaceChildren(...hud.agents.map(a => agent(a, hud)));
    crowd(hud.crowd, hud.crowd_open, hud.church);
    mark();
  }

  /** Zeigt die Werte zu einem Bild; `null` blendet die Anzeige aus. */
  function show(hud, palette) {
    box.hidden = !hud;
    if (!hud) { if (now) { Hearts.show(null); Radar.show(null); } now = null; last = ''; return; }
    if (!asked) ask();
    Radar.show(hud);
    const text = JSON.stringify(hud, (k, v) => k === 'radar' ? undefined : v);
    if (text === last) return;
    last = text;
    now = hud;
    draw(hud);
    thermal.classList.toggle('on', hud.thermal);
    act(thermal, 'thermal', 'Wärmesicht');
    for (const e of box.querySelectorAll('[data-hold]')) e.dataset.tip = tr(e.matches('.left') ? 'Ansicht gegen den Uhrzeigersinn drehen: gedrückt halten' : 'Ansicht im Uhrzeigersinn drehen: gedrückt halten'); // die Kamera dreht sich dabei andersherum
    const message = box.querySelector('.message');
    message.textContent = hud.text;
    // Das Spiel wiederholt den Ausgang des Einsatzes in der laufenden Meldung
    message.hidden = !hud.text || hud.text.trim() === hud.result;
    const result = box.querySelector('.result');
    result.textContent = hud.result;
    result.hidden = !hud.result;
  }
  function reset() { box.hidden = true; Hearts.show(null); Radar.show(null); asked = false; weapons = []; last = ''; now = open = null; tipped = ''; tip.hidden = true; }
  return { show, reset, paint, twice, outline, icon, hover, press, drag, release, point };
})();
