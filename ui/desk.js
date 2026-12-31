// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Alles vor und zwischen den Einsätzen, ganz neu gebaut: Login, Aufträge, Weltkarte, Kältekammern, Waffenkammer, Forschung
// und Spielstände. Werte und Regeln kommen aus dem Spiel (core/src/desk.rs), jede Wahl geht als `Action` dorthin zurück.
// Was nur die Ansicht betrifft (welcher Agent, welche Waffe), steht in `pick`.
const Desk = (() => {
  const { invoke } = window.__TAURI__.core;
  const box = document.getElementById('desk');
  const [BRIEF, MAP, CRYO, EQUIP, MAIN, SYSTEM, RESEARCH, DEBRIEF, LOGIN, HOME] = [1, 3, 4, 5, 6, 7, 8, 9, 10, 99];
  const ALL = 4, SLOTS = 6, PACK = 4, PACKS = [5, 9, 10, 11, 12], SAVES = 40, LEGS = 0, BODY = 2, SKIN = 4;
  const AREAS = ['Beine', 'Arme', 'Körper', 'Hirn', 'Haut'], TOP_DOWN = [3, 2, 1, 0, 4];
  const TABS = [[7, BRIEF, 'Auftrag'], [3, MAP, 'Weltkarte'], [4, CRYO, 'Kältekammern'], [5, EQUIP, 'Ausrüstung'], [6, RESEARCH, 'Forschung'], [1, SYSTEM, 'System']];
  let send = () => {}, now = null, last = '', goods = null, asked = 0, pick = {}, leaving = 0, over = null, loading = 0, gone = false;

  const h = (tag, props = {}, ...children) => { const e = Object.assign(document.createElement(tag), props); e.append(...children.flat().filter(c => c || c === 0)); return e; };
  const div = (className, ...children) => h('div', { className }, ...children);
  const money = v => v.toLocaleString(language);
  const has = (mask, i) => (mask >>> i & 1) === 1;
  const choose = part => { Object.assign(pick, part); draw(); };
  /** `what`: eine Aktion fürs Spiel oder eine Funktion. */
  function button(text, what, { kind = '', on = false, off = false, title = '', key = text } = {}) {
    const e = h('button', { type: 'button', className: kind, disabled: off, title: title && tr(title) }, ...[text].flat());
    e.classList.toggle('on', on);
    e.dataset.key = [key].flat().map(k => k.textContent ?? k).join(' ');
    e.onclick = () => typeof what === 'function' ? what() : send(what);
    return e;
  }
  /** Erst beim zweiten Klick gilt es. */
  const sure = (name, text, again, what, kind = '') => pick.sure === name ? button(tr(again), () => { pick.sure = null; send(what); draw(); }, { kind: `${kind} bad`, key: name }) : button(tr(text), () => choose({ sure: name }), { kind, key: name });
  const list = (key, ...rows) => { const e = div('list', ...rows); e.dataset.scroll = key; return e; };
  const panel = (title, ...children) => h('section', { className: 'plate' }, title && h('h3', {}, title), ...children);
  const gauge = (name, value, most = 8) => { const e = div('gauge', h('span', {}, name), h('i')); e.lastChild.style.setProperty('--part', value / most); e.lastChild.style.setProperty('--steps', most); return e; };
  const facts = rows => h('dl', {}, rows.flatMap(([name, value]) => [h('dt', {}, name), h('dd', {}, value)]));
  // Texte des Spiels: \x0e und eine Ziffer wechseln die Farbe
  function prose(text) {
    let tone = '5';
    return div('prose', text.split('\n').map(line => h('p', {}, line.split(/(\x0e\d)/).map(part => { if (part[0] === '\x0e') { tone = part[1]; return null; } return part && h('span', { className: `tone${tone}` }, Menu.proper(part)); }))));
  }
  const weapon = i => goods?.weapons[i], part = i => goods?.parts[i], cityName = i => goods?.cities[i]?.facts[0][1] ?? '';
  const symbol = i => weapon(i)?.width ? Hud.icon(weapon(i)) : div('blank');
  const partId = (area, level) => area < SKIN ? area * 3 + level - 1 : 11 + level;
  const areaOf = i => i < 12 ? [Math.floor(i / 3), i % 3 + 1] : [SKIN, i - 11];

  // --- Agenten: dieselben Karten wie im HUD, mit Herzmonitor ---
  const FLASK = 'M8 2h8v2.4h-1.2V9l5.6 9.6A2.3 2.3 0 0 1 18.4 22H5.6a2.3 2.3 0 0 1-2-3.4L9.2 9V4.4H8Zm3.6 2.4v5.2L8.7 14.6h6.6L12.4 9.6V4.4Z';
  const LOCK = 'M7 10V7a5 5 0 0 1 10 0v3h2v11H5V10Zm2.4 0h5.2V7a2.6 2.6 0 0 0-5.2 0Z';
  const TICK = 'M9.5 19 3 12.5l2.6-2.6 3.9 3.9L18.4 5 21 7.6Z';
  const ROW = 33; // Abstand der Karten untereinander, wie in desk.css
  // Haut gibt es erst, wenn die erste gefunden ist; vorher verrät nichts, dass da noch etwas kommt
  const areas = () => [12, 13, 14, 15].some(i => has(now.parts, i)) || now.agents.some(a => a.parts[SKIN]) ? TOP_DOWN : TOP_DOWN.filter(area => area !== SKIN);
  const everyone = () => pick.agent === ALL && pick.reserve === null;
  /** Wen die Wahl gerade meint; `who` ist ihr Platz in der Liste aller Agenten, `buyer` ihre Nummer beim Handeln. */
  const who = () => pick.reserve ?? (pick.agent === ALL ? 0 : pick.agent), buyer = () => pick.reserve !== null ? pick.reserve + 1 : pick.agent;
  // Aktiv sind immer die ersten; der Kern rückt sie dorthin
  const squadSize = () => [0, 1, 2, 3].filter(i => has(now.team, i)).length;
  const mine = () => everyone() ? now.agents.slice(0, squadSize()) : [now.agents[who()]].filter(Boolean);
  const room = (a, i) => { const have = a.weapons.find(w => w[0] === i); return have ? PACKS.includes(i) && have[1] < PACK : a.weapons.length < SLOTS; };
  const takes = k => pick.giving && k !== who() && room(now.agents[k], pick.weapon);
  const hand = k => { const from = who(); pick.giving = false; if (k !== null) send({ give: [from, k, pick.weapon] }); draw(); };
  const select = k => choose({ ...(k < 4 ? { agent: k, reserve: null } : { reserve: k }), sure: null, giving: false });
  const segments = (a, area) => { const e = h('i'); e.style.setProperty('--part', a.parts[area] / (area === SKIN ? 4 : 3)); e.style.setProperty('--steps', area === SKIN ? 4 : 3); return e; };
  /** Umbau oder Waffen eines Agenten, je nach Raum. Jede Waffe lässt sich von hier zu einem anderen ziehen. */
  const mods = a => div('mods', areas().map(area => h('span', { title: `${tr(AREAS[area])} ${a.parts[area] || '–'}` }, tr(AREAS[area]), segments(a, area))));
  const kit = (a, k) => div('kit', a.weapons.map(([i, n]) => { const e = h('span', { title: `${weapon(i)?.name ?? ''}${n > 1 ? ` × ${n}` : ''}` }, symbol(i)); Object.assign(e.dataset, { weapon: i, from: k }); return e; }), !a.weapons.length && h('small', {}, tr('Unbewaffnet')));
  const tick = i => {
    const going = i < 4 && has(now.team, i), n = squadSize(), off = going ? n === 1 : n === 4;
    // Wer gewählt ist, bleibt es, auch wenn die Liste sich umsortiert
    return button(Hud.icon({ width: 6, height: 6, path: TICK }), () => { pick.follow = everyone() ? null : now.agents[who()]?.name; send({ team: i }); }, { kind: 'button go', on: going, off, key: `team${i}`, title: off ? going ? 'Einer muss mitgehen' : 'Es gehen schon vier mit' : going ? 'Geht mit in den Einsatz' : 'Bleibt hier' });
  };
  function crew(content, plain = false) {
    const n = squadSize(), row = (a, k) => {
      const e = div(`agent calm${k < n && everyone() || !everyone() && who() === k ? ' active' : ''}${k < n ? '' : ' stays'}${pick.giving ? k === who() ? ' giver' : takes(k) ? ' takes' : ' full' : ''}`, div('badge', k < n && String(k + 1)), div('who', a.name), content(a, k), tick(k));
      e.dataset.agent = k;
      e.style.top = `${ROW * k}em`;
      e.onclick = event => { if (event.target.closest('.go')) return; if (!pick.giving) select(k); else if (takes(k)) hand(k); };
      return e;
    };
    const cards = div('hud cards', now.agents.map(row));
    cards.style.height = `${ROW * now.agents.length - 2}em`;
    Hearts.stack(ROW);
    cards.append(Hearts.canvas);
    return div(`crew${pick.giving ? ' giving' : ''}`,
      div('bar', h('h3', {}, tr(pick.giving ? 'Wer bekommt sie?' : 'Agenten'), !pick.giving && h('small', { title: tr('So viele gehen mit in den Einsatz') }, `${n}/4`)), pick.giving ? button(tr('Abbrechen'), () => choose({ giving: false })) : !plain && button(tr('Alle aktiven'), () => choose({ agent: everyone() ? 0 : ALL, reserve: null }), { on: everyone(), title: 'Kauf und Verkauf gelten für alle, die mitgehen' })),
      list('crew', div('fit', cards)));
  }
  // Ziehen: Eine Waffe hängt am Mauszeiger, bis sie über einem Agenten losgelassen wird. Die Seite darf sich dabei neu zeichnen.
  let pull = null;
  box.addEventListener('pointerdown', e => {
    const from = e.button === 0 && !pick.giving && e.target.closest('[data-weapon]');
    pull = from ? { weapon: +from.dataset.weapon, from: +from.dataset.from, x: e.clientX, y: e.clientY, ghost: null } : null;
  });
  window.addEventListener('pointermove', e => {
    if (!pull) return;
    if (!pull.ghost) {
      if (!now || Math.hypot(e.clientX - pull.x, e.clientY - pull.y) < 8) return;
      pull.ghost = div('ghost', symbol(pull.weapon));
      select(pull.from);
      choose({ weapon: pull.weapon, giving: true });
      box.append(pull.ghost);
    }
    if (!pull.ghost.isConnected) box.append(pull.ghost);
    pull.ghost.style.translate = `${e.clientX}px ${e.clientY}px`;
  });
  const drop = e => {
    const { ghost } = pull ?? {};
    pull = null;
    if (!ghost) return;
    ghost.remove();
    const to = e.type === 'pointerup' && now ? document.elementFromPoint(e.clientX, e.clientY)?.closest('#desk [data-agent]') : null;
    // Der Klick, der auf das Loslassen folgt, wählt nichts aus
    window.addEventListener('click', e => e.stopPropagation(), { capture: true, once: true });
    setTimeout(() => window.dispatchEvent(new Event('click')));
    if (now) hand(to && takes(+to.dataset.agent) ? +to.dataset.agent : null);
  };
  window.addEventListener('pointerup', drop);
  window.addEventListener('pointercancel', drop);

  // --- Filme: Waffe und Körperteil auf ihrer Bühne ---
  const file = (kind, i) => `${kind}-${String(i).padStart(2, '0')}.FLI`, weaponFilm = i => file('WEP', i), partFilm = i => i < 12 ? file('MOD', i) : null;
  function screen(name, kind, instead) { const film = name && Film.item(name); return (film || instead) && div('screen', film || instead, kind && h('small', {}, kind)); }
  Film.onfail(() => draw());
  Film.onsound(body => send({ body }));

  // --- Waffenkammer ---
  function equip() {
    const own = mine(), all = everyone(), held = i => own.some(a => a.weapons.some(w => w[0] === i));
    const stock = (goods?.weapons ?? []).map((w, i) => i).filter(i => has(now.weapons, i));
    if (pick.weapon === null || pick.weapon === undefined) pick.weapon = stock[0] ?? null;
    const i = pick.weapon, w = weapon(i);
    if (pick.giving && (all || !held(i))) pick.giving = false;
    const row = i => button([symbol(i), h('span', {}, weapon(i).name), h('b', {}, money(weapon(i).cost))], () => choose({ weapon: i, giving: false }), { kind: `ware${held(i) ? ' held' : ''}`, on: pick.weapon === i });
    const buyers = own.filter(a => room(a, i)).length, others = now.agents.some((a, k) => k !== who() && room(a, i));
    const detail = w && panel(w.name, screen(weaponFilm(i), w.kind, symbol(i)), h('dl', { className: 'flat' }, ...facts([[tr('Preis'), money(w.cost)], [tr('Verkauf'), money(w.cost / 2)]]).children),
      gauge(tr('Wirkung'), w.power[0]), gauge(tr('Reichweite'), w.power[1]), gauge(tr('Energieverbrauch'), w.power[2]), list('about', prose(w.about)),
      div('ends', !all && button(tr('Weitergeben'), () => choose({ giving: !pick.giving }), { on: !!pick.giving, off: !held(i) || !others, title: held(i) && !others ? 'Alle anderen haben sie schon oder keinen Platz' : 'Oder die Waffe auf einen Agenten ziehen' }), button(tr('Verkaufen'), { sell: [buyer(), i] }, { off: !held(i) }), button(tr('Kaufen'), { buy: [buyer(), i] }, { kind: 'primary', off: !has(now.weapons, i) || !buyers || now.credits < w.cost, title: !buyers ? 'Kein Platz mehr' : now.credits < w.cost ? 'Zu wenig Geld' : '' })));
    // Beim ganzen Trupp zählt, wie viele Agenten die Waffe tragen
    const bag = all ? [...new Set(own.flatMap(a => a.weapons.map(w => w[0])))].map(i => [i, `${own.filter(a => a.weapons.some(w => w[0] === i)).length}/${own.length}`]) : (own[0]?.weapons ?? []).map(([i, n]) => [i, n > 1 && `× ${n}`]);
    const slots = Array.from({ length: Math.max(bag.length, all ? 0 : SLOTS) }, (_, k) => {
      if (!bag[k]) return div('ware empty', tr('Frei'));
      const [id, count] = bag[k], e = button([symbol(id), h('span', {}, weapon(id)?.name ?? ''), count && h('b', {}, count)], () => choose({ weapon: id, giving: false }), { kind: 'ware', on: i === id, key: `bag${k}` });
      if (!all) Object.assign(e.dataset, { weapon: id, from: who() });
      return e;
    });
    return [div('three rooms', crew(kit), div('store', panel(all ? tr('Alle aktiven') : own[0]?.name ?? '', div('slots', slots)), panel(tr('Waffenkammer'), list('shop', stock.map(row)))), detail)];
  }

  // --- Kältekammern ---
  const SHAPES = { 3: 'M50 6a13 15 0 0 1 9 26l-1 7H42l-1-7a13 15 0 0 1 9-26Z', 2: 'M32 43h36l5 9-6 24-1 24H34l-1-24-6-24Z', 1: 'M29 45 18 53 13 82l-3 27 7 2 6-25 6-20ZM71 45l11 8 5 29 3 27-7 2-6-25-6-20Z', 0: 'M34 103h15l-1 42-3 45H32l1-45ZM51 103h15l1 42 1 45H55l-3-45Z' };
  function figure(a) {
    const ns = 'http://www.w3.org/2000/svg', svg = document.createElementNS(ns, 'svg');
    svg.setAttribute('viewBox', '0 0 100 196');
    svg.classList.add('figure', `skin${a.parts[SKIN]}`);
    for (const area of [0, 1, 2, 3]) {
      const p = document.createElementNS(ns, 'path');
      p.setAttribute('d', SHAPES[area]);
      p.setAttribute('class', `level${a.parts[area]}${pick.part !== null && areaOf(pick.part)[0] === area ? ' on' : ''}`);
      p.onclick = () => choose({ part: partId(area, Math.min(a.parts[area] + 1, 3)) });
      svg.append(p);
    }
    return svg;
  }
  // Der Körper aus den Filmen des Originals; ein Klick auf eine Stelle wählt das nächste Teil dafür
  const ZONES = [[3, [44, 1, 51, 48]], [2, [38, 50, 63, 92]], [1, [0, 50, 37, 132]], [1, [102, 50, 37, 132]], [0, [24, 143, 91, 150]]];
  function person(a) {
    const film = Film.body(a.name, [BODY, 3, 1, LEGS].map(area => a.parts[area]), a.parts[SKIN]);
    if (!film) return figure(a);
    const zone = ([area, [x, y, w, k]]) => {
      const e = div(`zone${pick.part !== null && areaOf(pick.part)[0] === area ? ' on' : ''}`);
      e.title = tr(AREAS[area]);
      e.style.inset = `${y / 2.95}% ${(139 - x - w) / 1.39}% ${(295 - y - k) / 2.95}% ${x / 1.39}%`;
      e.onclick = () => choose({ part: upgrade(a, area) });
      return e;
    };
    return div('person', film, ZONES.map(zone));
  }
  // Gemessen am Original: Der Körper und die Haut gehen immer, der Rest braucht Körper 1 und darf ihm eine Stufe voraus sein
  const needs = level => `${tr('Braucht Körper')} ${Math.max(level - 1, 1)}`;
  const fits = (a, area, level) => a.parts[area] !== level && (area === BODY || area === SKIN || a.parts[BODY] > 0 && level - a.parts[BODY] <= 1);
  function upgrade(a, area) {
    const have = a.parts[area], next = partId(area, Math.min(have + 1, area === SKIN ? 4 : 3));
    return has(now.parts, next) || !have ? next : partId(area, have);
  }
  const partName = i => `${tr(AREAS[areaOf(i)[0]])} · ${tr('Stufe')} ${areaOf(i)[1]}`;
  const mark = path => Hud.icon({ width: 6, height: 6, path });
  function cryo() {
    const own = mine();
    if (!own.length) return [];
    // Alle zusammen haben, was jeder von ihnen hat
    const a = everyone() ? { ...own[0], name: tr('Alle aktiven'), parts: own[0].parts.map((_, k) => { const each = own.map(m => m.parts[k]); return k === SKIN && each.some(v => v !== each[0]) ? 0 : Math.min(...each); }) } : own[0];
    // Bei einem anderen Agenten steht gleich zur Wahl, was als Nächstes käme
    if (pick.shown !== a.name) { pick.shown = a.name; pick.part = upgrade(a, pick.part === undefined ? BODY : areaOf(pick.part)[0]); }
    const i = pick.part, p = part(i), [area, level] = areaOf(i), lower = area !== SKIN && own.every(m => m.parts[area] >= level), suits = !lower && own.some(m => fits(m, area, level));
    // Ausbauleiste: gefüllt ist eingebaut, ein Plus lässt sich einbauen, ein Kolben ist noch nicht erforscht, beim Schloss fehlt der Körper dafür
    const steps = area => {
      const have = a.parts[area], most = area === SKIN ? 4 : 3;
      const step = (_, k) => {
        const id = partId(area, k + 1), done = area === SKIN ? k + 1 === have : k < have, known = has(now.parts, id), open = !done && known && own.some(m => fits(m, area, k + 1));
        const [kind, sign, state] = done ? ['has', TICK, tr('Eingebaut')] : !known ? ['unknown', FLASK, tr('Noch nicht erforscht')] : open ? ['open', null, tr('Lässt sich einbauen')] : ['locked', LOCK, needs(k + 1)];
        return button(sign ? mark(sign) : '+', () => choose({ part: id }), { kind: `step ${kind}`, on: i === id, key: `part${id}`, title: state });
      };
      // Die niedrigste Stufe, die erforscht ist und nur am Körper scheitert
      const stuck = area === BODY || area === SKIN ? 0 : [1, 2, 3].find(l => l > have && has(now.parts, partId(area, l)) && !own.some(m => fits(m, area, l)));
      const level = have ? `${tr('Stufe')} ${have} ${tr('von')} ${most}` : tr('Nicht umgebaut');
      return div(`area${areaOf(i)[0] === area ? ' on' : ''}`, h('span', {}, tr(AREAS[area])), stuck ? h('small', { className: 'needs' }, stuck > 1 ? `${tr('Stufe')} ${stuck} ${tr('ab Körper')} ${stuck - 1}` : needs(stuck)) : h('small', {}, level), div('track', Array.from({ length: most }, step)));
    };
    const why = !has(now.parts, i) ? 'Noch nicht erforscht' : !suits ? own.every(m => m.parts[area] === level) ? 'Schon eingebaut' : lower ? 'Es ist schon eine höhere Stufe eingebaut' : needs(level) : p && now.credits < p.cost ? 'Zu wenig Geld' : '';
    const detail = p && panel(partName(i), screen(partFilm(i), p.kind), facts([[tr('Preis'), money(p.cost)]]), list('about', prose(p.about)), div('ends', why && h('span', { className: 'why soft' }, tr(why)), button(tr('Einbauen'), { part: [buyer(), i] }, { kind: 'primary', off: !!why })));
    return [div('three rooms', crew(mods),
      panel(a.name, div('body', person(a), div('areas', areas().map(steps))), div('legend', [['has', mark(TICK), 'Eingebaut'], ['open', '+', 'Einbaubar'], ['locked', mark(LOCK), 'Voraussetzung fehlt'], ['unknown', mark(FLASK), 'Nicht erforscht']].map(([kind, sign, text]) => h('span', { className: kind }, h('i', {}, sign), tr(text))))), detail)];
  }

  // --- Weltkarte ---
  let land = null; // Küsten und Grenzen ändern sich nie
  function world() {
    if (land?.key !== goods) {
      // Der Punkt (0, 0) trennt die Linien
      const path = (points, end) => {
        const lines = [[]];
        for (let k = 0; k + 1 < points.length; k += 2) if (points[k] || points[k + 1]) lines.at(-1).push(`${points[k]} ${points[k + 1]}`); else lines.push([]);
        return lines.filter(l => l.length > 1).map(l => `M${l.join('L')}${end}`).join('');
      };
      land = { key: goods, svg: `<path class="land" d="${goods.coasts.map(c => path(c, '')).join('')}"/><path class="border" d="${path(goods.borders, '')}"/>` };
    }
    return land.svg;
  }
  function map() {
    if (!goods?.cities.length) return [];
    if (pick.city === undefined || pick.city === null) pick.city = now.city ?? Math.max(now.cities.indexOf(1), 0);
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), i = pick.city, city = goods.cities[i], ready = now.cities[i] === 1;
    svg.setAttribute('viewBox', '0 0 520 340');
    svg.classList.add('world');
    // Städte liegen teils dicht: Beschriftet sind nur die mit Einsatz und die gewählte
    const mark = (c, k) => { const flip = c.x > 440; return `<g class="city${now.cities[k] ? ' ready' : ''}${k === i ? ' on' : ''}" data-city="${k}" transform="translate(${c.x} ${c.y})"><circle class="zone" r="7"/><circle class="ring" r="5"/><circle r="${now.cities[k] ? 2.6 : 1.7}"/>${now.cities[k] || k === i ? `<text x="${flip ? -8 : 8}" y="3" text-anchor="${flip ? 'end' : 'start'}"></text>` : ''}<title></title></g>`; };
    svg.innerHTML = world() + goods.cities.map(mark).join('');
    for (const g of svg.querySelectorAll('.city')) { const k = +g.dataset.city; for (const t of g.querySelectorAll('text, title')) t.textContent = cityName(k); g.onclick = () => choose({ city: k }); }
    const going = [0, 1, 2, 3].filter(k => has(now.team, k) && now.agents[k]);
    return [div('map', div('globe', svg), panel(cityName(i), facts(city.facts.slice(1).map(([n, v]) => [n.toLowerCase().replace(/^\p{L}/u, l => l.toUpperCase()), v])),
      h('p', { className: ready ? 'tone3' : 'soft' }, tr(ready ? 'Hier wartet ein Einsatz.' : 'Hier gibt es keinen Einsatz.')),
      ready && h('p', { className: 'soft' }, `${tr('Es gehen')}: ${going.map(k => now.agents[k].name).join(', ')}`),
      div('ends', button(tr('Einsatz starten'), () => { loading = 1; send({ start: i }); draw(); }, { kind: 'primary', off: !ready }))))];
  }

  // --- Auftrag und Post ---
  const label = l => l.id > 0 ? [tr('Auftrag'), l.city === null ? String(l.id) : cityName(l.city)] : [tr('Nachricht'), String(-l.id)];
  const letters = () => [...now.letters].sort((a, b) => (b.id > 0) - (a.id > 0) || Math.abs(b.id) - Math.abs(a.id)).map(l => button(label(l).map((t, k) => h(k ? 'span' : 'small', {}, t)), { read: l.id }, { kind: l.id > 0 ? 'letter order' : 'letter', on: now.brief?.open === l.id, key: `l${l.id}` }));
  function brief() {
    const b = now.brief, order = b?.open > 0;
    const scan = order && panel(tr('Aufklärung'), list('scans', b.scans.length ? b.scans.map(s => prose(s)) : h('p', { className: 'soft' }, tr('Noch nichts bekannt.'))), div('ends', b.cost === null ? h('span', { className: 'soft' }, tr('Mehr gibt es nicht zu erfahren.')) : button(`${tr('Info kaufen')} · ${money(b.cost)}`, 'scan', { off: now.credits < b.cost, key: 'scan' })));
    return [div(order ? 'three brief' : 'two brief', panel(tr('Eingang'), list('letters', letters())), panel(b ? `${order ? tr('Auftrag') : tr('Nachricht')}${order && b.city !== null ? ` · ${cityName(b.city)}` : ''}` : '', list(`text${b?.open}`, b ? prose(b.text) : h('p', { className: 'soft' }, tr('Keine Post.'))), order && div('ends', button(tr('Annehmen'), 'accept', { kind: 'primary' }))), scan)];
  }

  // --- Forschung ---
  function research() {
    const r = now.research, kind = pick.kind ??= 0, open = r.open[kind], names = kind ? goods?.parts : goods?.weapons, running = r.now[kind];
    const id = open.some(o => o[0] === pick.topic?.[kind]) ? pick.topic[kind] : running ?? open[0]?.[0] ?? null, good = id === null ? null : names?.[id], name = i => kind ? partName(i) : names?.[i]?.name ?? '';
    const row = ([i, done]) => { const e = button([h('span', {}, name(i)), h('b', {}, i === running ? `${done} % ◂` : `${done} %`)], () => choose({ topic: { ...pick.topic, [kind]: i } }), { kind: 'topic', on: i === id, key: `t${kind}-${i}` }); e.style.setProperty('--part', done / 100); return e; };
    const days = r.days[kind], pace = days.length > 1 ? days.at(-1) - days.at(-2) : 0, left = pace > 0 ? Math.ceil((100 - days.at(-1)) / pace) : null;
    const chart = div('chart', Array.from({ length: 10 }, (_, d) => { const e = h('i', { title: days[d] === undefined ? '' : `${days[d]} %` }); e.style.setProperty('--part', (days[d] ?? 0) / 100); return e; }));
    const fund = [-10000, -1000, 1000, 10000].map(v => button(`${v > 0 ? '+' : '−'}${money(Math.abs(v))}`, { fund: [kind, v] }, { off: v < 0 && !r.funding[kind] }));
    return [div('three', panel('', div('tabs', [tr('Waffen'), tr('Körperteile')].map((t, k) => button(t, () => choose({ kind: k }), { on: kind === k }))), list(`topics${kind}`, open.length ? open.map(row) : h('p', { className: 'soft' }, tr('Hier gibt es gerade nichts zu erforschen.')))),
      good ? panel(name(id), screen(kind ? partFilm(id) : weaponFilm(id), good.kind, !kind && symbol(id)), facts([[tr('Kosten je Tag'), money(good.funding)]]), list('about', prose(good.about)), div('ends', running !== null && button(tr('Stoppen'), { research: [kind, null] }), button(tr(running === id ? 'Läuft' : 'Starten'), { research: [kind, id] }, { kind: 'primary', off: running === id }))) : panel(''),
      panel(tr('Labor'), facts([[tr('Forscher'), String(r.scientists)], [tr('Läuft gerade'), running === null ? '–' : name(running)], [tr('Noch etwa'), left === null ? '–' : `${left} ${tr(left === 1 ? 'Tag' : 'Tage')}`], [tr('Geld je Tag'), money(r.funding[kind])]]), div('fund', fund), chart,
        h('label', { className: 'row' }, h('span', {}, tr('Automatisch weiterforschen')), h('input', { type: 'checkbox', checked: r.auto, onchange: e => send({ auto: e.target.checked }) }))))];
  }

  // --- Spielstände, Ton und Abmelden ---
  function system() {
    const free = Array.from({ length: SAVES }, (_, i) => i + 1).find(i => !now.saves.some(s => s[0] === i)), taken = now.saves.find(s => s[0] === pick.slot), can = !now.restoring && !now.mortal;
    if (!taken && pick.slot !== free) pick.slot = can ? free : null;
    const row = (i, name, number) => button([h('small', {}, number), h('span', {}, name)], () => choose({ slot: i, title: null, sure: null }), { kind: 'save', on: pick.slot === i, key: `slot${i}` });
    const input = h('input', { type: 'text', maxLength: 23, value: pick.title ?? taken?.[1] ?? `${now.name || 'Syndicate'} ${date()}`, spellcheck: false, oninput: e => { pick.title = e.target.value; } });
    input.dataset.key = 'title';
    const save = () => send({ save: [pick.slot, input.value] }), ready = pick.slot !== null && pick.slot !== undefined;
    const saves = panel(tr(now.restoring ? 'Spielstand laden' : 'Spielstände'), list('saves', System.saved && button([h('small', {}, '»'), h('span', {}, `${tr('Schnellspielstand')} · ${System.saved}`)], () => System.ask(false), { kind: 'save', key: 'quick' }), can && free && row(free, tr('Neuer Spielstand'), '+'), now.saves.map(([i, name]) => row(i, name, i ? String(i) : '♥')), !now.saves.length && !can && h('p', { className: 'soft' }, tr('Es gibt noch keine Spielstände.'))),
      can && ready && pick.slot > 0 && h('label', { className: 'field' }, h('span', {}, tr('Name')), input),
      div('ends', now.restoring && button(tr('Zurück'), 'abort'), button(tr('Laden'), { load: pick.slot }, { kind: now.restoring ? 'primary' : '', off: !taken }), can && (taken && pick.slot > 0 ? sure('save', 'Speichern', 'Überschreiben?', { save: [pick.slot, pick.title ?? taken[1]] }, 'primary') : button(tr('Speichern'), save, { kind: 'primary', off: !ready || pick.slot === 0 }))));
    if (now.restoring) return [div('narrow', saves)];
    return [div('two even', saves, panel(tr('Ton und Bild'), sliders(now.volumes), button(tr('Grafik und Cheats'), () => System.graphics()),
      h('h3', {}, tr('Spiel')), now.mortal ? h('p', { className: 'soft' }, tr('Ein-Leben-Spiel: Gespeichert wird von selbst nach jedem Einsatz.')) : sure('mortal', 'Neues Spiel mit nur einem Leben', 'Jetziges Spiel verwerfen?', 'mortal'), sure('logout', 'Abmelden', 'Ohne Speichern abmelden?', 'logout')))];
  }

  // --- Start, Login, Übersicht, Abschluss ---
  function main() {
    return [div('gate', h('h1', {}, 'Syndicate ', h('b', {}, 'Wars')), div('stack', button(tr('Neue Kampagne'), () => { pick.church = undefined; send('login'); }, { kind: 'primary' }), button(tr('Spielstand laden'), 'saves'), button(tr('Einstellungen'), () => System.graphics()), sure('quit', 'Beenden', 'Wirklich beenden?', 'quit')))];
  }
  function login() {
    const church = pick.church ??= now.church, go = () => { if (input.value.trim()) send({ enter: [input.value, church ? 1 : 0] }); else input.focus(); };
    const input = h('input', { type: 'text', maxLength: 15, value: pick.name ?? now.name, spellcheck: false, autofocus: true, oninput: e => { pick.name = e.target.value; } });
    input.dataset.key = 'name';
    const names = goods?.campaigns ?? [];
    const side = (on, i, text) => button([h('b', {}, Menu.title(names[i] ?? '')), h('small', {}, tr(text))], () => choose({ church: on }), { kind: 'side', on: church === on, key: `side${i}` });
    return [div('gate', panel(tr('Anmeldung'), h('label', { className: 'field' }, h('span', {}, tr('Dein Name')), input), div('sides', side(false, 0, 'Agenten des Konzerns halten die Ordnung aufrecht'), side(true, 1, 'Eiferer wollen die Welt vom Chip befreien')), div('ends', button(tr('Zurück'), 'abort'), button(tr('Weiter'), go, { kind: 'primary' }))))];
  }
  /** Der Weg in den Einsatz: Was als Nächstes dran ist, leuchtet, Erledigtes hat einen Haken. */
  function home() {
    const orders = now.letters.filter(l => l.id > 0).sort((a, b) => b.id - a.id), n = squadSize(), bare = now.agents.slice(0, n).filter(a => !a.weapons.length).length;
    const where = now.cities.flatMap((c, i) => c ? [cityName(i)] : []), named = names => names.length > 3 ? `${names.slice(0, 3).join(', ')} …` : names.join(', ');
    const at = now.mail || !where.length ? 0 : bare ? 1 : 2;
    const step = (i, title, text, ...ends) => { const done = i < at; return div(`way${i === at ? ' next' : done ? ' done' : ''}`, div('dot', done ? Hud.icon({ width: 6, height: 6, path: TICK }) : String(i + 1)), div('what', h('h4', {}, tr(title)), h('p', {}, text)), div('ends', ends)); };
    const go = (i, text, what, off) => button(tr(text), what, { kind: i === at ? 'primary' : '', off });
    return [div('start', crew(kit, true), panel(tr('Dein Weg in den Einsatz'),
      step(0, 'Auftrag lesen', now.mail ? `${now.mail} ${tr(now.mail === 1 ? 'neue Nachricht' : 'neue Nachrichten')}` : orders.length ? named(orders.map(l => l.city === null ? tr('Auftrag') : cityName(l.city))) : tr('Noch kein Auftrag'), now.mail ? go(0, 'Post öffnen', 'next') : go(0, 'Auftrag öffnen', orders.length ? { read: orders[0].id } : { open: 7 })),
      step(1, 'Agenten vorbereiten', [`${n} ${tr(n === 1 ? 'Agent geht mit' : 'Agenten gehen mit')}`, bare && `${bare} ${tr('ohne Waffe')}`].filter(Boolean).join(' · '), button(tr('Kältekammern'), { open: 4 }, { key: 'mend' }), button(tr('Ausrüstung'), { open: 5 }, { key: 'arm', kind: at === 1 ? 'primary' : '' })),
      step(2, 'Aufbrechen', where.length ? `${tr('Es wartet ein Einsatz in')} ${named(where)}` : tr('Noch kein Einsatz auf der Weltkarte'), go(2, 'Zur Weltkarte', { open: 3 }))))];
  }
  function debrief() {
    return [div('narrow', panel(tr('Abschlussbesprechung'), list('report', facts(now.report.map(([n, v]) => [Menu.title(n), Menu.title(v)]))), div('ends', button(tr('Weiter'), 'home', { kind: 'primary' }))))];
  }

  // --- Rahmen ---
  const date = () => { const [, , d, m, y] = now.date, two = v => String(v).padStart(2, '0'); return `${two(d)}.${two(m)}.${two(y)}`; };
  function head() {
    const tabs = TABS.filter(([n]) => n !== 6 || now.labs).map(([n, screen, text]) => button(tr(text), now.screen === screen ? 'home' : { open: n }, { on: now.screen === screen }));
    const mail = button([tr('Post'), h('b', {}, String(now.mail))], 'next', { kind: `mail${now.mail ? ' new' : ''}`, off: !now.mail, title: now.mail ? 'Nächste Nachricht öffnen' : 'Keine neue Post', key: 'mail' });
    return h('header', {}, button([h('b', {}, now.name || '–'), h('small', {}, `${Menu.title(goods?.campaigns[now.church ? 1 : 0] ?? '')}`)], 'home', { kind: 'me', key: 'me', title: 'Übersicht' }), h('nav', {}, tabs), mail, div('purse', h('b', {}, money(now.credits)), h('small', {}, `${date()} NC`)));
  }
  const PAGES = { [MAIN]: main, [LOGIN]: login, [HOME]: home, [BRIEF]: brief, [MAP]: map, [CRYO]: cryo, [EQUIP]: equip, [RESEARCH]: research, [SYSTEM]: system, [DEBRIEF]: debrief };
  function draw(fresh = false) {
    if (!now) return;
    if (pick.agent !== ALL && pick.agent >= Math.min(now.agents.length, 4)) pick.agent = 0;
    if (pick.reserve >= now.agents.length) pick.reserve = null;
    // Gerollte Listen, Tippfeld und Auswahl der Tastatur bleiben, wo sie waren
    const rolled = fresh ? [] : [...box.querySelectorAll('[data-scroll]')].map(e => [e.dataset.scroll, e.scrollTop]), active = document.activeElement, key = !fresh && box.contains(active) ? active.dataset.key : null, spot = active?.type === 'text' ? active.selectionStart : null;
    const inside = ![MAIN, LOGIN].includes(now.screen) && !now.restoring, page = (PAGES[now.screen] ?? home)();
    const alert = now.alert && div('over', panel(tr('Meldung'), h('p', {}, Menu.proper(now.alert)), div('ends', button(tr('OK'), 'ok', { kind: 'primary', key: 'ok' }))));
    box.replaceChildren(...[inside && head(), h('main', { className: `at${now.screen}` }, ...page.filter(Boolean)), fresh && div('laser'), alert, (now.busy || loading) && div('over', h('p', { className: 'wait' }, tr('Einsatz wird geladen …')))].filter(Boolean));
    for (const [name, top] of rolled) { const e = box.querySelector(`[data-scroll="${name}"]`); if (e) e.scrollTop = top; }
    const again = now.alert ? box.querySelector('.over .primary') : key ? [...box.querySelectorAll('[data-key]')].find(e => e.dataset.key === key) : fresh ? box.querySelector('[autofocus], input[type=text][data-key=name]') : null;
    again?.focus({ preventScroll: true });
    if (spot !== null && again?.type === 'text') again.setSelectionRange(spot, spot);
    Hearts.show(box.contains(Hearts.canvas) ? now.agents.slice(0, squadSize()).map((a, id) => ({ id, alive: true, stress: 0, mood: 0 })) : null);
  }

  /** Regler für Sounds und Musik, auch im Pausenmenü; `values` von 0 bis 1. */
  function sliders(values) {
    return div('sound', ['Sounds', 'Musik'].map((name, i) => {
      const e = h('input', { type: 'range', min: 0, max: 100, value: Math.round(values[i] * 100) }), out = h('output'), show = () => { out.textContent = `${e.value} %`; e.style.setProperty('--part', `${e.value}%`); };
      e.dataset.volume = i;
      e.oninput = () => { show(); send({ volume: [i, e.value / 100] }); };
      e.onchange = () => e.blur();
      e.refresh = v => { if (e !== document.activeElement && !e.matches(':active')) { e.value = Math.round(v * 100); show(); } };
      show();
      return h('label', { className: 'row' }, h('span', {}, tr(name)), out, e);
    }));
  }
  function level(root, values) { for (const e of root.querySelectorAll('[data-volume]')) e.refresh(values[+e.dataset.volume]); }

  /** Zeigt den Stand des Spiels; ohne ihn verschwinden unsere Menüs. `now_`: sofort, etwa weil der Einsatz läuft. */
  function show(desk, at_once) {
    if (!desk) {
      if (!now || leaving && !at_once) return;
      // Beim Laden kommt lange nichts oder schwarz; erst ein Film oder der Einsatz selbst löst uns ab, siehe `picture`
      if (loading && !at_once) { gone = true; return; }
      // Zwischen zwei Menüs fehlt manchmal ein Bild; dann soll nichts aufblitzen
      const hide = () => { leaving = loading = 0; gone = false; now = null; last = ''; box.hidden = true; box.replaceChildren(); Hearts.home(); };
      clearTimeout(leaving);
      if (at_once) hide(); else leaving = setTimeout(hide, 200);
      return;
    }
    clearTimeout(leaving);
    leaving = 0;
    gone = false;
    const { volumes, ...rest } = desk, text = JSON.stringify(rest);
    if (asked !== desk.catalog) { asked = desk.catalog; invoke('catalog').then(c => { goods = { ...c, weapons: c.weapons.map(w => ({ ...w, path: Hud.outline(w) })) }; draw(); }); }
    if (text !== last) {
      if (loading && (now?.screen !== desk.screen || desk.alert)) loading = 0;
      const fresh = !now || now.screen !== desk.screen;
      // Zwischen Übersicht, Kältekammern und Ausrüstung bleibt gewählt, wer gewählt war
      const rooms = [HOME, CRYO, EQUIP].includes(now?.screen) && [HOME, CRYO, EQUIP].includes(desk.screen);
      if (fresh) Object.assign(pick, { sure: null, giving: false, reserve: rooms ? pick.reserve : null, city: null, slot: null, title: null });
      last = text;
      now = desk;
      const at = pick.follow ? now.agents.findIndex(a => a.name === pick.follow) : -1;
      if (at >= 0) Object.assign(pick, at < 4 ? { agent: at, reserve: null } : { reserve: at });
      pick.follow = null;
      box.hidden = false;
      draw(fresh);
    }
    now = desk;
    level(box, volumes);
  }
  /** Ein Bild des Spiels, während wir laden: Die Anzeige kommt nur, wenn sie sich ändert, ohne modernes HUD und in Filmen also nicht mehr. */
  function picture(mission, lit) { if (gone && (mission || lit() && ++loading > 12)) show(null, true); }
  /** Enter drückt den Hauptknopf, 1 bis 4 wählen Agenten. Liefert, ob der Browser die Taste noch bekommt. */
  function key(e) {
    const typing = e.target.matches?.('input[type=text]');
    if (/^F\d+$/.test(e.code) || (e.ctrlKey || e.altKey || e.metaKey) && !(typing && /^[acvxz]$/i.test(e.key))) return false;
    if (e.key === 'Enter' && !e.repeat && !e.target.matches?.('button')) { box.querySelector(now.alert ? '.over .primary' : 'main .primary:enabled')?.click(); return false; }
    if (e.code === 'Escape' && pick.giving) { choose({ giving: false }); return false; }
    if (typing) return true;
    if (/^Digit[1-4]$/.test(e.code) && box.querySelector('.crew')) select(+e.code.at(-1) - 1);
    return /^(Tab|Enter|Space|Arrow\w+)$/.test(e.code);
  }
  box.addEventListener('pointerover', e => { const b = e.target.closest('button:enabled, .agent'), key = b && (b.dataset.key ?? b.dataset.agent ?? b.style.left); if (key && key !== over) send('hover'); over = key; });
  function reset(to) { send = to ?? (() => {}); clearTimeout(leaving); leaving = 0; now = null; last = ''; asked = 0; goods = null; loading = 0; gone = false; pick = { agent: 0, reserve: null }; box.hidden = true; box.replaceChildren(); Hearts.home(); }
  return { show, picture, reset, key, sliders, level, get open() { return !!now; }, get giving() { return !!pick.giving; }, get loading() { return loading > 0; } };
})();
