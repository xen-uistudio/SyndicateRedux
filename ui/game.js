// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Das laufende Spiel: holt Bilder ab, zeichnet sie mit WebGL und schickt Tasten und Maus zurück.
const Game = (() => {
  const { invoke } = window.__TAURI__.core;
  const box = document.getElementById('game'), canvas = box.querySelector('canvas');
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false });
  let playing = false, engine = null, look = { gamma: 1 }, events = [], place = null, picture = null, pausing = true, wide = true, broad = 640;

  // Tastencodes der PC-Tastatur (Satz 1); erweiterte Tasten mit 0x100
  const KEYS = { Escape: 0x01, Minus: 0x0c, Equal: 0x0d, Backspace: 0x0e, Tab: 0x0f, BracketLeft: 0x1a, BracketRight: 0x1b, Enter: 0x1c, ControlLeft: 0x1d, Semicolon: 0x27, Quote: 0x28, Backquote: 0x29, ShiftLeft: 0x2a, Backslash: 0x2b,
    Comma: 0x33, Period: 0x34, Slash: 0x35, ShiftRight: 0x36, NumpadMultiply: 0x37, AltLeft: 0x38, Space: 0x39, CapsLock: 0x3a, NumLock: 0x45, ScrollLock: 0x46, Numpad7: 0x47, Numpad8: 0x48, Numpad9: 0x49, NumpadSubtract: 0x4a,
    Numpad4: 0x4b, Numpad5: 0x4c, Numpad6: 0x4d, NumpadAdd: 0x4e, Numpad1: 0x4f, Numpad2: 0x50, Numpad3: 0x51, Numpad0: 0x52, NumpadDecimal: 0x53, IntlBackslash: 0x56, F12: 0x58,
    NumpadEnter: 0x11c, ControlRight: 0x11d, NumpadDivide: 0x135, AltRight: 0x138, Home: 0x147, ArrowUp: 0x148, PageUp: 0x149, ArrowLeft: 0x14b, ArrowRight: 0x14d, End: 0x14f, ArrowDown: 0x150, PageDown: 0x151, Insert: 0x152, Delete: 0x153 };
  '1234567890'.split('').forEach((c, i) => { KEYS[`Digit${c}`] = 0x02 + i; });
  [['QWERTYUIOP', 0x10], ['ASDFGHJKL', 0x1e], ['ZXCVBNM', 0x2c]].forEach(([row, first]) => row.split('').forEach((c, i) => { KEYS[`Key${c}`] = first + i; }));
  for (let i = 1; i <= 10; i++) KEYS[`F${i}`] = 0x3a + i;
  const BUTTONS = [0, 2, 1]; // links, Mitte, rechts, wie der Maustreiber von DOS sie zählt

  // Buchstaben gelten, wie sie auf der Taste stehen, der Rest nach seiner Lage
  const nameOf = e => /^[a-z]$/i.test(e.key) ? `Key${e.key.toUpperCase()}` : e.code;
  // Was sich belegen lässt: Aktion, Taste und, wenn das Spiel eine andere erwartet, diese
  const ACTIONS = { menu: ['Escape', 'KeyP'], agent1: ['Digit1'], agent2: ['Digit2'], agent3: ['Digit3'], agent4: ['Digit4'], next: ['Tab'],
    weapon1: ['Digit5'], weapon2: ['Digit6'], weapon3: ['Digit7'], weapon4: ['Digit8'], weapon5: ['Digit9'], weapon6: ['Digit0'], drop: ['KeyZ'], destruct: ['KeyD'],
    left: ['ArrowLeft'], right: ['ArrowRight'], up: ['ArrowUp'], down: ['ArrowDown'], turnLeft: ['PageUp', 'Delete'], turnRight: ['PageDown'], tiltUp: ['Insert'], tiltDown: ['Delete', 'PageUp'], near: ['End'], far: ['Home'],
    through: ['KeyB'], scan: ['KeyS'], restart: ['KeyR'], crowd: ['KeyE'], quicksave: ['F5'], quickload: ['F9'] };
  // Was es im Original nicht gibt, geht als Befehl an unsere Anzeige
  const OWN = { crowd: 'crowd' };
  const QUICK = { quicksave: true, quickload: false };
  let keys = {}, mission = false, decided = false, menus = false;
  const keyFor = action => keys[action] ?? ACTIONS[action][0];
  /** Tastencode fürs Spiel. In den Menüs gilt die Tastatur, wie sie ist: Dort wird auch getippt. */
  function codeOf(e) {
    const name = nameOf(e);
    if (!mission || decided) return KEYS[name];
    for (const action in ACTIONS) if (keyFor(action) === name) return KEYS[ACTIONS[action].at(-1)];
    // Wer eine Taste abgewählt hat, will sie auch nicht mehr auslösen
    return Object.values(ACTIONS).some(a => a[0] === name) ? undefined : KEYS[name];
  }
  const held = new Set(), pressed = new Map();
  function key(code, down) {
    if (down === held.has(code)) return;
    if (down) held.add(code); else held.delete(code);
    events.push({ key: [code, down] });
  }
  function letGo() {
    hold(null);
    for (const code of [...held]) key(code, false);
    for (const b of BUTTONS) events.push({ button: [b, false] });
  }

  // --- Bild ---
  const shader = (kind, text) => {
    const s = gl.createShader(kind);
    gl.shaderSource(s, `#version 300 es\nprecision highp float; precision highp usampler2D;\n${text}`);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
    return s;
  };
  const program = gl.createProgram();
  gl.attachShader(program, shader(gl.VERTEX_SHADER, 'out vec2 at; void main() { vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1); at = vec2(p.x, 1. - p.y); gl_Position = vec4(p * 2. - 1., 0, 1); }'));
  // Weich heißt: nur die Kanten der Bildpunkte werden gemischt, die Flächen bleiben scharf
  gl.attachShader(program, shader(gl.FRAGMENT_SHADER, `
    in vec2 at; out vec4 color; uniform usampler2D pixels; uniform sampler2D palette; uniform vec2 size, scale; uniform bool smoothly; uniform float gamma;
    vec3 pick(ivec2 p) { return texelFetch(palette, ivec2(int(texelFetch(pixels, clamp(p, ivec2(0), ivec2(size) - 1), 0).r), 0), 0).rgb; }
    vec4 lit(vec3 c) { return vec4(pow(c, vec3(gamma)), 1); }
    void main() {
      vec2 p = at * size;
      if (!smoothly) { color = lit(pick(ivec2(p))); return; }
      p -= .5;
      vec2 f = clamp((fract(p) - .5) * max(scale * .6, 1.) + .5, 0., 1.);
      ivec2 i = ivec2(floor(p));
      color = lit(mix(mix(pick(i), pick(i + ivec2(1, 0)), f.x), mix(pick(i + ivec2(0, 1)), pick(i + 1), f.x), f.y));
    }`));
  gl.linkProgram(program);
  gl.useProgram(program);
  const uniform = name => gl.getUniformLocation(program, name);
  const [uSize, uScale, uSmooth, uGamma] = ['size', 'scale', 'smoothly', 'gamma'].map(uniform);
  gl.uniform1i(uniform('palette'), 1);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  for (const unit of [0, 1]) {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.NEAREST], [gl.TEXTURE_MAG_FILTER, gl.NEAREST], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  }

  function draw() {
    if (!picture) return;
    const { width, height } = picture;
    Hints.draw(look.hints && mission && !decided, broad);
    if (!height) { engine.draw(canvas.width, canvas.height, look); return; }
    gl.useProgram(program);
    gl.uniform2f(uSize, width, height);
    gl.uniform2f(uScale, canvas.width / width, canvas.height / height);
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }
  /** So breit könnte ein Bild mit 480 Zeilen im Fenster sein. */
  const room = () => wide ? Math.max(Math.floor(480 * innerWidth / innerHeight / 2) * 2, 640) : 640;
  // Menüs und Filme bleiben 4:3, wie auf den Bildschirmen von damals; im Einsatz gibt das Bild des Spiels die Breite vor
  function fit() {
    broad = picture && !picture.height ? picture.width : 640;
    const u = Math.min(innerWidth / broad, innerHeight / 480), h = 480 * u, full = Math.abs(broad * u - innerWidth) < 3 * u, w = full ? innerWidth : broad * u;
    canvas.style.width = `${w}px`;
    canvas.style.height = `${h}px`;
    box.style.setProperty('--u', `${u}px`);
    box.style.setProperty('--broad', broad);
    canvas.width = Math.round(w * devicePixelRatio);
    canvas.height = Math.round(h * devicePixelRatio);
    Hints.fit(canvas.width, canvas.height, canvas.style);
    draw();
    View.fit(Math.round(640 * u * devicePixelRatio), canvas.height, u);
  }
  addEventListener('resize', () => { if (playing) fit(); });

  /** Ist auf dem Bild etwas zu sehen? Beim Laden kommen schwarze. */
  const lit = (colors, pixels) => pixels.some(i => colors[i * 3] + colors[i * 3 + 1] + colors[i * 3 + 2] > 60);
  async function pictures() {
    let last = 0;
    while (playing) {
      const data = await invoke('frame', { after: last, width: room() });
      if (!playing || !data.byteLength) continue;
      const head = new DataView(data), width = head.getUint16(4, true), height = head.getUint16(6, true);
      last = head.getUint32(0, true);
      picture = { width, height };
      let next = 776 + width * height;
      // Ohne Höhe kommt statt der Bildpunkte eine Zeichnung für die Engine
      if (!height) next = (engine ??= Engine(gl)).load(data, next, look.through);
      else {
        gl.activeTexture(gl.TEXTURE1);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB8, 256, 1, 0, gl.RGB, gl.UNSIGNED_BYTE, new Uint8Array(data, 8, 768));
        gl.activeTexture(gl.TEXTURE0);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8UI, width, height, 0, gl.RED_INTEGER, gl.UNSIGNED_BYTE, new Uint8Array(data, 776, width * height));
      }
      next = Hints.load(head, next);
      const flags = head.getUint8(next);
      [mission, decided, menus] = [!!(flags & 2), !!(flags & 4), !!(flags & 8)];
      if (broad !== (height ? 640 : width)) fit(); else draw();
      if (!menus && System.open) System.toggle(false);
      // Der Klick auf VIDEO endet erst über unserem Menü; das Spiel soll keine Taste gedrückt sehen
      if (flags >> 5) System.quick(flags >> 5);
      if (flags & 16) { letGo(); System.graphics(); }
      View.show(new Uint8Array(data, next + 1), new Uint8Array(data, 8, 768), flags & 1);
      if (Desk.loading) Desk.picture(mission, () => lit(new Uint8Array(data, 8, 768), new Uint8Array(data, 776, width * height)));
      // Unter unseren Menüs soll der Zeiger des Spiels auf keinem seiner Knöpfe stehen
      if (Desk.open && !parked) { letGo(); parked = place ?? [.5, .5]; events.push({ place: [0, 0] }); place = null; }
      // Vor dem Einsatz muss er zurück, sonst läuft am Bildrand die Ansicht davon
      if ((!Desk.open || Desk.loading) && parked) { place = parked; parked = null; }
      box.classList.add('shown');
      if (mission) frames++;
    }
  }
  // Bilder je Sekunde im Einsatz
  const meter = document.getElementById('meter');
  let frames = 0, counted = 0;
  function measure(now) {
    if (now - counted < 500) return;
    meter.hidden = !look.counter || !frames;
    meter.textContent = `${Math.round(frames * 1000 / (now - counted))} FPS`;
    [frames, counted] = [0, now];
  }

  // --- Eingaben ---
  function send(now = performance.now()) {
    if (!playing) return;
    measure(now);
    if (place) { events.push({ place }); place = null; }
    if (mood) { events.push(mood); mood = null; }
    if (zoom !== 1) { if (mission && !decided) events.push({ zoom }); zoom = 1; }
    if (events.length) { invoke('input', { events }); events = []; }
    requestAnimationFrame(send);
  }
  function move(e) {
    // Anteile der 640 mal 480 Punkte in der Mitte; im breiten Bild geht es links und rechts davon weiter
    const r = canvas.getBoundingClientRect(), part = (v, from, size) => Math.min(Math.max((v - from) / size, 0), 1);
    place = [(part(e.clientX, r.left, r.width) - .5) * broad / 640 + .5, part(e.clientY, r.top, r.height)];
    View.point(place, broad);
  }
  let parked = null; // wo die Maus über unseren Menüs wirklich steht; null: Das Spiel führt seinen Zeiger
  box.addEventListener('pointermove', e => { move(e); if (parked) { parked = place; place = null; return; } Hud.hover(e.target); mood = Hud.drag(e.clientX); });
  let mood = null;
  const ours = new Set(); // Knöpfe der Maus, deren Druck unserer Anzeige galt
  for (const [kind, down] of [['mousedown', true], ['mouseup', false]]) addEventListener(kind, e => {
    if (!playing || e.target.closest?.('#system, #again, #desk')) return;
    // Im Pausenmenü bekommt das Spiel nur die Klicks auf seine Knöpfe; Sounds und Musik regeln wir
    if (down && e.target.closest?.('#pausemenu') && !e.target.closest('.button')) { ours.add(e.button); return; }
    if (!down && ours.has(e.button) && e.target.closest?.('#pausemenu')) { ours.delete(e.button); return; }
    e.preventDefault();
    // erst hinfahren, dann drücken
    move(e);
    events.push({ place });
    place = null;
    // Ein Klick gehört dem, bei dem er begonnen hat
    const turn = down && document.getElementById('pausemenu').hidden && e.target.closest?.('#hud [data-hold]');
    if (turn) { ours.add(e.button); if (!e.button) hold(turn); return; }
    if (!down && !e.button) hold(null);
    const answer = down ? Hud.press(e.target, true, e) : null;
    if (answer) { ours.add(e.button); if (answer.command) events.push({ command: answer.command }); return; }
    if (!down) Hud.release();
    if (!down && ours.delete(e.button)) return;
    if (e.button < 3) events.push({ button: [BUTTONS[e.button], down] });
  });
  /** Hält die Taste zu einem Knopf gedrückt, bis er losgelassen wird. */
  let holding = null;
  function hold(e) {
    if (holding) { key(holding.code, false); holding.e.classList.remove('on'); }
    holding = e && { e, code: KEYS[ACTIONS[e.dataset.hold].at(-1)] };
    if (holding) { key(holding.code, true); e.classList.add('on'); }
  }
  addEventListener('contextmenu', e => e.preventDefault());
  // Eine Raste am Mausrad sind meist 100 Punkte, manche Geräte melden Zeilen
  let zoom = 1;
  box.addEventListener('wheel', e => { zoom *= Math.exp(-e.deltaY * (e.deltaMode ? 33 : 1) * .0015); }, { passive: true });
  for (const [kind, down] of [['keydown', true], ['keyup', false]]) addEventListener(kind, e => {
    if (e.code === 'F11') { e.preventDefault(); if (down && !e.repeat) invoke('fullscreen', {}); return; }
    if (!playing) return;
    // Laden geht auch aus Menüs und Filmen; dort gelten dafür nur Tasten, mit denen man nichts schreibt
    const quick = Object.keys(QUICK).find(a => keyFor(a) === nameOf(e));
    if (quick && !pressed.has(e.code) && (mission || /^F\d+$/.test(e.code))) { e.preventDefault(); if (down && !e.repeat) System.ask(QUICK[quick]); return; }
    // Unsere Menüs bedient der Browser; das Spiel sieht davon nichts
    if (Desk.open && !System.open && !pressed.has(e.code) && (e.code !== 'Escape' || Desk.giving)) { if (!down || !Desk.key(e)) e.preventDefault(); return; }
    e.preventDefault();
    if (e.repeat) return;
    // In den Menüs gehört Esc uns; Filme bricht es weiterhin ab
    if (down && e.code === 'Escape' && menus) { letGo(); System.toggle(); return; }
    if (System.open && down) return;
    const own = mission && !decided && Object.keys(OWN).find(a => keyFor(a) === nameOf(e));
    if (own && !pressed.has(e.code)) { if (down) events.push({ command: OWN[own] }); return; }
    if (down) pressed.set(e.code, codeOf(e));
    const code = pressed.get(e.code);
    if (!down) pressed.delete(e.code);
    if (code) key(code, down);
  });
  addEventListener('blur', () => { if (playing) { letGo(); if (pausing) invoke('pause', { on: true }); } });
  addEventListener('focus', () => { if (playing) invoke('pause', { on: false }); });

  /** Übernimmt Einstellungen, auch im laufenden Spiel. */
  function tune(settings) {
    keys = settings.keys;
    pausing = settings.pause;
    look = { gamma: 100 / settings.brightness, shadows: settings.shadows, fog: settings.weather, wet: settings.wet, strong: settings.strong_light, calm: settings.calm, through: settings.through, quality: settings.quality, samples: settings.antialias, resolution: settings.resolution, counter: settings.counter, hints: settings.hints };
    meter.hidden = true;
    wide = settings.wide;
    gl.useProgram(program);
    gl.uniform1i(uSmooth, settings.smooth);
    gl.uniform1f(uGamma, look.gamma);
    if (playing) draw();
  }
  /** Spielt, bis das Spiel endet; liefert die neue Ansicht des Launchers. */
  async function play(settings) {
    playing = true;
    mission = decided = menus = false;
    System.reset(event => events.push(event), () => { const code = KEYS[ACTIONS.menu.at(-1)]; key(code, true); setTimeout(() => key(code, false), 120); });
    picture = parked = null;
    events = [];
    held.clear();
    View.reset();
    Desk.reset(desk => events.push({ desk }));
    tune(settings);
    box.classList.remove('shown');
    box.hidden = false;
    // Im Spiel sind die Grafikeinstellungen über das Menü erreichbar
    const graphics = document.getElementById('graphics'), home = graphics.nextElementSibling, page = graphics.parentElement;
    document.getElementById('cheats').before(graphics);
    System.toggle(false);
    document.body.classList.add('playing');
    document.activeElement?.blur();
    if (settings.fullscreen) await invoke('fullscreen', { on: true });
    fit();
    const end = invoke('play');
    pictures();
    send();
    try { return await end; } finally {
      playing = false;
      box.hidden = true;
      System.reset();
      Desk.reset();
      graphics.hidden = false;
      page.insertBefore(graphics, home);
      document.body.classList.remove('playing');
      if (settings.fullscreen) invoke('fullscreen', { on: false });
    }
  }
  return { play, tune, nameOf, ACTIONS, KEYS };
})();
