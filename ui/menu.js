// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Die Menüs des Spiels, scharf neu gezeichnet aus der Liste von core/src/menu.rs: Kästen, Texte, Symbole und die
// Laser, die alles aufbauen. Alles sitzt, wo das Spiel es hätte, denn die Klicks wertet weiterhin das Spiel aus.
const Menu = (() => {
  const canvas = document.getElementById('menu'), g = canvas.getContext('2d');
  const FONT = '"Bahnschrift", "DIN Alternate", "Segoe UI", sans-serif', FADED = 4, OUTLINE = 16;
  let sprites = new Map(), pictures = new Map(), last = null, scale = 1;

  const css = (palette, c, alpha = 1) => `rgb(${palette[c * 3]} ${palette[c * 3 + 1]} ${palette[c * 3 + 2]} / ${alpha})`;

  // Die Schriften des Spiels kennen Umlaute nur groß, darum stehen sie auch mitten im Wort so in seinen Texten
  const SMALL = /(?<=\p{Ll})[À-Þ]|(?<=\p{L})[À-Þ](?=\p{Ll})|(?<!\p{L})[ÄÖÜ](?=ber(all|haupt|wacht|wachen|nehmen|nimmt|mittelt)?(?!\p{L})|usser|brig|blich|hnlich|ffentliche)/gu;
  const proper = t => t.replace(SMALL, c => c.toLowerCase());

  // Größe und Breite der Schrift hängen nur von der Schrift des Spiels ab und nie vom Text. Sonst sprängen die
  // Zeilen, während der Laser sie schreibt: Die letzten Zeichen leuchten dabei einzeln in eigenen Farben.
  const fonts = new Map(), ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ', CENTER = 0x100, RIGHT = 0x80;
  function fontOf({ height, alphabet }, prose) {
    // Fließtext in der kleinsten Schrift: Kleine Buchstaben sind schmaler als die großen des Spiels, da ist Platz für mehr
    const large = prose && height < 7, key = (height * 4096 + alphabet) * 2 + large;
    let f = fonts.get(key);
    if (!f) {
      const capital = height * (large ? 1.32 : height < 8 ? 1.08 : height < 12 ? .88 : .8);
      f = { css: `${height < 12 && !large ? 400 : 500} ${capital / .7}px ${FONT}`, capital, spacing: capital * .06 };
      g.font = f.css;
      f.narrow = large ? 1 : Math.min(1, alphabet / (g.measureText(ALPHABET).width + 26 * f.spacing));
      // Überschriften und Knöpfe stehen in Großbuchstaben; gesperrt füllen sie den Platz, den das Spiel ihnen gibt
      f.wide = height < 8 ? f.spacing : Math.max((alphabet - g.measureText(ALPHABET).width) / 26, f.spacing);
      fonts.set(key, f);
    }
    return f;
  }
  // Eine Zeile kommt in Stücken: je Farbe eines, und Lücken in der Breite eines Leerzeichens gehören dazu
  function linesOf(runs, prose) {
    const out = [];
    for (const r of runs) {
      const l = out.at(-1), gap = l && r.x - l.end;
      if (!l || Math.abs(l.y - r.y) > 1 || l.height !== r.height || gap < -2 || gap > r.height * 1.3) { out.push({ x: r.x, y: r.y, height: r.height, end: r.x + r.width, text: r.text, font: fontOf(r, prose), colours: [[0, r.colour]] }); continue; }
      if (gap > 1 && !l.text.endsWith(' ')) l.text += ' ';
      l.colours.push([l.text.length, r.colour]);
      l.text += r.text;
      l.end = r.x + r.width;
    }
    return out;
  }

  // Was das Spiel blass zeichnet, steht gerade nicht unter dem Mauszeiger; es bleibt lesbar, nur ruhiger
  function text({ runs, flags, prose }, palette, alpha, plate) {
    g.textBaseline = 'alphabetic';
    g.fontKerning = 'none';
    for (const l of linesOf(runs, prose)) {
      const { css: font, capital, spacing, wide, narrow } = l.font, all = proper(l.text), word = all.trimEnd();
      if (!word) continue;
      g.font = font;
      g.letterSpacing = '0px';
      // Zahlen behalten die Breite des Spiels, denn sie stehen in Spalten und schließen oft aneinander an
      const digits = !plate && !(flags & RIGHT) && /^[\d\s.,:%+-]+$/.test(all), full = l.end - l.x;
      const space = digits ? Math.max((full / narrow - g.measureText(all).width) / all.length, 0) : /\p{Ll}/u.test(all) ? spacing : wide;
      const width = t => (g.measureText(t).width + space * t.length) * narrow;
      const free = full * word.length / all.length - width(word);
      // Auf einem Schild wie „REF:“ unten rechts steht jede Zeile in dessen Mitte
      const x = plate ? plate.x + (plate.width - width(word) + space * narrow) / 2 : l.x + (digits ? space * narrow / 2 : flags & CENTER ? free / 2 : flags & RIGHT ? free : 0);
      g.letterSpacing = `${space}px`;
      l.colours.forEach(([from, colour], i) => {
        const part = word.slice(from, l.colours[i + 1]?.[0]);
        if (!part.trim()) return;
        g.letterSpacing = '0px';
        const before = width(word.slice(0, from));
        g.letterSpacing = `${space}px`;
        g.save();
        g.translate(x + before, l.y - (l.height - capital) / 2);
        g.scale(narrow, 1);
        g.fillStyle = css(palette, colour, alpha);
        g.fillText(part, 0, 0);
        g.restore();
      });
    }
  }

  // Symbole: zweimal verdoppelt wie die Waffen im HUD, einfarbig oder in den Farben des Spiels
  function symbol(id, palette, colour) {
    const s = sprites.get(id);
    if (!s) return null;
    const key = `${colour ?? ''} ${palette.key}`;
    if (s.key === key) return s.canvas;
    const { width, height, lines } = s.big, image = new ImageData(width, height);
    lines.forEach((c, i) => { if (c >= 0) { const p = (colour ?? c) * 3; image.data.set([palette[p], palette[p + 1], palette[p + 2], 255], i * 4); } });
    s.canvas ??= new OffscreenCanvas(width, height);
    s.canvas.getContext('2d').putImageData(image, 0, 0);
    s.key = key;
    return s.canvas;
  }
  /** Neue Symbole vom Anfang der Nachricht; liefert, wo es danach weitergeht. */
  function learn(data) {
    const head = new DataView(data.buffer, data.byteOffset, data.byteLength), count = head.getUint32(0, true);
    let at = 4;
    for (let i = 0; i < count; i++) {
      const [id, width, height] = [0, 4, 8].map(o => head.getUint32(at + o, true)), n = width * height;
      at += 12;
      if (id === 0xffffffff) { Radar.learn(data.subarray(at, at + n), data.subarray(at + n, at + n * 2)); at += n * 2; continue; } // die Karte
      const lines = Array.from({ length: n }, (_, k) => data[at + n + k] ? data[at + k] : -1);
      at += n * 2;
      if (n) sprites.set(id, { big: Hud.twice(Hud.twice({ width, height, lines })) });
    }
    return at;
  }

  function item(i, menu, palette, plate) {
    const line = (x1, y1, x2, y2) => { g.beginPath(); g.moveTo(x1 + .5, y1 + .5); g.lineTo(x2 + .5, y2 + .5); g.stroke(); };
    const alpha = i.flags & FADED ? .5 : 1;
    if (i.kind === 'box') {
      if (i.flags & OUTLINE) { g.strokeStyle = css(palette, i.colour, i.flags & FADED ? .6 : 1); g.lineWidth = .8; g.strokeRect(i.x + .5, i.y + .5, i.width - 1, i.height - 1); }
      else {
        // Hinter großen Tafeln tritt das Hintergrundbild zurück, damit der Text darauf lesbar ist
        if (alpha < 1 && i.width > 80 && i.height > 100) { g.fillStyle = 'rgb(6 4 18 / .6)'; g.fillRect(i.x, i.y, i.width, i.height); }
        g.fillStyle = css(palette, i.colour, alpha); g.fillRect(i.x, i.y, i.width, i.height); }
    } else if (i.kind === 'text') text(i, palette, i.flags & FADED ? i.prose ? .9 : .72 : 1, plate);
    else if (i.kind === 'sprite') {
      const s = symbol(i.id, palette, i.flags & 0x40 ? i.colour : undefined);
      if (!s) return;
      g.globalAlpha = alpha;
      g.drawImage(s, i.x, i.y, i.width, i.height);
      g.globalAlpha = 1;
    } else if (i.kind === 'ray') {
      const [x, y] = menu.origin, glow = g.createLinearGradient(x, y, (i.x1 + i.x2) / 2 + .01, (i.y1 + i.y2) / 2);
      glow.addColorStop(0, css(palette, i.colour, .05));
      glow.addColorStop(1, css(palette, i.colour, .55));
      g.globalCompositeOperation = 'lighter';
      g.fillStyle = g.strokeStyle = glow;
      g.lineWidth = .5;
      g.beginPath(); g.moveTo(x, y); g.lineTo(i.x1 + .5, i.y1 + .5); g.lineTo(i.x2 + .5, i.y2 + .5); g.closePath(); g.fill(); g.stroke();
      g.globalCompositeOperation = 'source-over';
    } else if (i.kind === 'line') { g.strokeStyle = css(palette, i.colour, alpha); g.lineWidth = .9; g.lineCap = 'square'; line(i.x1, i.y1, i.x2, i.y2); }
    else if (i.kind === 'triangle') {
      const p = i.points;
      g.fillStyle = css(palette, i.colour, alpha);
      g.beginPath(); g.moveTo(p[0], p[1]); g.lineTo(p[2], p[3]); g.lineTo(p[4], p[5]); g.fill();
      // schließt die Naht zum Nachbarn
      if (alpha === 1) { g.closePath(); g.strokeStyle = g.fillStyle; g.lineWidth = .4; g.stroke(); }
    } else if (i.kind === 'noise') {
      for (let n = i.width * i.height / 12; n > 0; n--) { g.fillStyle = `rgb(255 255 255 / ${Math.random() * .35})`; g.fillRect(i.x + Math.random() * (i.width - 2), i.y + Math.random() * i.height, 2, 1); }
    } else if (i.kind === 'picture') {
      const p = menu.pictures[i.picture];
      let s = pictures.get(i.picture);
      if (!s) pictures.set(i.picture, s = document.createElement('canvas'));
      s.width = 0;
      Hud.paint(s, p, palette);
      if (s.width) g.drawImage(s, p.x, p.y);
    }
  }

  /** Zeichnet ein Menü; `null` räumt es weg. */
  function show(menu, palette) {
    canvas.hidden = !menu;
    last = menu && { menu, palette };
    if (!menu) return;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, canvas.width, canvas.height);
    g.setTransform(scale, 0, 0, scale, 0, 0);
    let plate = null; // das letzte Schild; Texte, die ganz darauf liegen, gehören dazu
    for (const i of menu.items) {
      if (i.kind === 'sprite') plate = i;
      const on = i.kind === 'text' && plate && i.runs.every(r => r.x >= plate.x && r.x + r.width <= plate.x + plate.width + 1 && r.y - r.height >= plate.y && r.y <= plate.y + plate.height);
      if (i.clip) { const [x1, y1, x2, y2] = i.clip; g.save(); g.beginPath(); g.rect(x1, y1, x2 - x1, y2 - y1); g.clip(); }
      item(i, menu, palette, on ? plate : null);
      if (i.clip) g.restore();
    }
  }
  function fit(width, height) {
    [canvas.width, canvas.height] = [width, height];
    scale = width / 640;
    if (last) show(last.menu, last.palette);
  }
  function reset() { sprites = new Map(); pictures = new Map(); show(null); }
  /** Beschriftungen des Spiels stehen in Großbuchstaben; so lesen sie sich leichter. */
  const SMALL_WORDS = /(?<=\p{L}.*)(?<!\p{L})(der|die|das|des|den|von|und|zu|im|überzeugt|getötet|verloren|angeworben|erreicht|abgeschlossen|erledigt|of|the|and)(?!\p{L})/giu;
  const title = t => /\p{Ll}/u.test(t) ? proper(t) : t.toLowerCase().replace(/(?<!\p{L})\p{L}/gu, l => l.toUpperCase()).replace(SMALL_WORDS, w => w.toLowerCase());
  return { learn, show, fit, reset, proper, title };
})();

// Das Pausenmenü im Einsatz
const Pause = (() => {
  const box = document.getElementById('pausemenu');
  let last = '', buttons = [], place = [0, 0];
  const make = (kind, style = {}, ...children) => { const e = document.createElement('div'); e.className = kind; Object.assign(e.style, style); e.append(...children); return e; };
  const span = t => { const e = document.createElement('span'); e.textContent = t; return e; };
  // Knöpfe leuchten unter dem Mauszeiger, ohne auf das Spiel zu warten
  function light() {
    const [x, y] = [place[0] * 640, place[1] * 480];
    for (const [e, l, t, w, h] of buttons) e.classList.toggle('pointed', x >= l && x < l + w && y >= t && y < t + h);
  }
  function show(p) {
    const text = p ? JSON.stringify({ ...p, volumes: 0 }) : '', levels = p?.volumes.map(v => v[1]);
    if (text === last) { if (p) Desk.level(box, levels); return; }
    const opened = !last;
    last = text;
    box.hidden = !p;
    if (!p) return;
    const title = document.createElement('b');
    title.textContent = p.title;
    buttons = p.buttons.map(b => [make(`button${b.on ? ' on' : ''}`, { left: `${b.x}em`, top: `${b.y}em`, width: `${b.width}em`, height: `${b.height}em` }, span(b.text)), b.x, b.y, b.width, b.height]);
    const back = make('back');
    if (!opened) back.style.animation = 'none';
    box.replaceChildren(back, make('title', {}, title), make('label center', { top: '8.2em' }, p.mission), Desk.sliders(levels), ...buttons.map(b => b[0]));
    light();
  }
  return { show, point(at) { place = at; if (last) light(); }, reset() { show(null); } };
})();

// Der Mauszeiger des Spiels als Zeiger des Systems: Der folgt der Maus auch dann sofort, wenn die Bilder stocken
const Cursor = (() => {
  // Größere Zeiger tauscht der Browser am Rand des Fensters gegen den gewöhnlichen aus
  const LARGEST = 32;
  const box = document.getElementById('game'), sprite = document.createElement('canvas'), large = document.createElement('canvas'), known = new Map();
  let unit = 1, last = null, now = '';
  function set(css) { if (css !== now) box.style.setProperty('--cursor', now = css); }
  /** Übernimmt das Bild des Spiels; `null` versteckt den Zeiger. */
  function show(patch, palette) {
    last = patch && [patch, palette];
    if (!patch || !patch.width || !patch.height) { set('none'); return; }
    const { x, y, width, height, data } = patch, scale = Math.min(unit, LARGEST / width, LARGEST / height), dense = devicePixelRatio;
    let key = Math.imul(palette.key, 31) + Math.round(scale * dense * 1000) | 0;
    for (const b of data) key = Math.imul(key, 31) + b | 0;
    let css = known.get(key);
    if (!css) {
      Hud.paint(sprite, patch, palette);
      [large.width, large.height] = [width, height].map(n => Math.max(Math.floor(n * scale * dense), 1));
      const g = large.getContext('2d');
      g.imageSmoothingEnabled = false;
      g.drawImage(sprite, 0, 0, large.width, large.height);
      const spot = (at, size) => Math.round(Math.min(Math.max(-at, 0), size - 1) * scale);
      css = `-webkit-image-set(url(${large.toDataURL()}) ${dense}x) ${spot(x, width)} ${spot(y, height)}, default`;
      if (known.size > 200) known.clear();
      known.set(key, css);
    }
    set(css);
  }
  return { show, fit(u) { unit = u; if (last) show(...last); } };
})();

// Verteilt eine Nachricht des Spiels auf HUD, Menü, Pause und Mauszeiger
const View = (() => {
  function show(data, bytes, fresh) {
    const palette = bytes.slice();
    let key = 0;
    for (const b of palette) key = Math.imul(key, 31) + b | 0;
    palette.key = key;
    data = data.subarray(Menu.learn(data));
    if (!fresh) return; // ein Zwischenbild: die Anzeige bleibt
    let view = {};
    if (data.length) {
      const length = new DataView(data.buffer, data.byteOffset).getUint32(0, true);
      view = JSON.parse(new TextDecoder().decode(data.subarray(4, 4 + length)));
      let at = 4 + length;
      for (const p of [...view.menu?.pictures ?? [], view.pointer]) if (p) { const n = p.width * p.height * 2; p.data = data.subarray(at, at + n); at += n; }
    }
    Cursor.show(view.pointer ?? null, palette);
    Hud.show(view.hud, palette);
    Menu.show(view.menu ?? null, palette);
    if (view.desk) Film.palette(palette);
    Desk.show(view.desk ?? null, !!view.hud || !!view.menu);
    Pause.show(view.pause);
    System.pause(!!view.pause);
    System.money(view.stock);
  }
  /** Die Anzeige folgt der Maus sofort und nicht erst mit dem nächsten Bild des Spiels. */
  function point([x, y], width) {
    const at = x * 640 + (width - 640) / 2;
    Pause.point([x, y]);
    Hud.point(at, y * 480, width);
  }
  function reset() { Cursor.show(null); Hud.reset(); Menu.reset(); Pause.reset(); }
  return { show, point, reset, fit(width, height, unit) { Cursor.fit(unit); Menu.fit(width, height); Hearts.fit(width); Radar.fit(width); } };
})();
