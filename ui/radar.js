// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Der Sucher: zeichnet die Karte aus core/src/radar.rs mit WebGL und darüber Figuren und Ziele. Zwischen zwei
// Spielschritten gleitet alles, damit er so flüssig läuft wie die Stadt.
const Radar = (() => {
  const ground = document.querySelector('#hud .map'), marks = document.querySelector('#hud .marks'), g = marks.getContext('2d');
  const gl = ground.getContext('webgl2', { alpha: true, premultipliedAlpha: true, antialias: false });
  const OWN = 20, SIDES = [0, 0, 106, 24]; // die Ecke rechts oben ist abgeschnitten: ab X 106, bis Y 24
  // Art des Punkts: Farbe und Größe
  const KINDS = [['#a79fd0', 1], ['#ff4862', 1.5], ['#f4f0ff', 1.5], ['#7ce36c', 1.4], ['#ff7ad1', 1.5], ['#5aa2ff', 1.4], ['#ffd75e', 1.4], ['#35e0d8', 1.2], ['#8f86bd', 1.7], ['#ffbe54', 1.4], ['#ffd75e', 1.3]];
  const AIMS = ['', '#ff4862', '#f4f0ff', '#7ce36c'];
  let scale = 1, before = null, after = null, arrived = 0, pace = 62, running = false, ready = false;

  const shader = (kind, text) => {
    const s = gl.createShader(kind);
    gl.shaderSource(s, `#version 300 es\nprecision highp float;\n${text}`);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
    return s;
  };
  let uCentre, uTurn, uMiddle, uHeight, uScale, known = null;
  function prepare() {
    const program = gl.createProgram();
    gl.attachShader(program, shader(gl.VERTEX_SHADER, 'void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4. - 1., 0, 1); }'));
    // Die Karte hat nur 256 mal 256 Kästchen. Weich gefiltert (kubisch) und an der Schwelle geschnitten werden daraus glatte Umrisse.
    gl.attachShader(program, shader(gl.FRAGMENT_SHADER, `
      uniform sampler2D map; uniform vec2 centre, turn, middle; uniform float height, scale; out vec4 color;
      vec4 smoothly(vec2 p) {
        p -= .5;
        vec2 f = fract(p), i = p - f, a = 1. - f;
        vec2 w0 = a * a * a / 6., w1 = (4. - 6. * f * f + 3. * f * f * f) / 6., w3 = f * f * f / 6., w2 = 1. - w0 - w1 - w3;
        vec2 s0 = w0 + w1, s1 = w2 + w3, p0 = (i - .5 + w1 / s0) / 256., p1 = (i + 1.5 + w3 / s1) / 256.;
        return (texture(map, p0) * s0.x + texture(map, vec2(p1.x, p0.y)) * s1.x) * s0.y + (texture(map, vec2(p0.x, p1.y)) * s0.x + texture(map, p1) * s1.x) * s1.y;
      }
      float edge(float v, float width) { return 1. - smoothstep(width - .6, width + .6, abs(v - .45) / max(length(vec2(dFdx(v), dFdy(v))), 1e-4)); }
      float inside(float v) { return smoothstep(-.7, .7, (v - .45) / max(length(vec2(dFdx(v), dFdy(v))), 1e-3)); }
      void main() {
        vec2 p = vec2(gl_FragCoord.x, height - gl_FragCoord.y) / scale - middle;
        vec2 at = centre + vec2(turn.y * p.x + turn.x * p.y, turn.x * p.x - turn.y * p.y);
        vec4 m = smoothly(at);
        float house = inside(m.r), road = inside(m.g), water = inside(m.b), line = max(scale * .42, .6);
        vec3 c = mix(vec3(.052, .044, .125), vec3(.155, .135, .31), road);
        c = mix(c, vec3(.02, .16, .25), water);
        c *= .55 + m.a * .9;
        c += vec3(.12, .3, .38) * edge(m.b, line * .7) + vec3(.09, .08, .17) * edge(m.g, line * .6) * (1. - house);
        // Raster, alle 16 Kästchen
        vec2 r = abs(fract(at / 16. + .5) - .5) * 16. / length(turn) * scale;
        c += vec3(.045, .04, .09) * (1. - smoothstep(0., 1.2, min(r.x, r.y)));
        c = mix(c, vec3(.22, .17, .47) * (.75 + m.a * .5), house);
        // Kante, dahinter ein Schein
        c += vec3(.36, .29, .85) * m.r * (1. - m.r) * .9;
        c = mix(c, vec3(.62, .56, 1.), edge(m.r, line));
        float off = max(max(-at.x, at.x - 256.), max(-at.y, at.y - 256.));
        if (off > 0.) c = vec3(.03, .026, .07) + vec3(.03, .026, .06) * step(.5, fract((gl_FragCoord.x + gl_FragCoord.y) / scale / 6.));
        c *= 1. - .3 * smoothstep(38., 80., length(p));
        color = vec4(c * .94, .94);
      }`));
    gl.linkProgram(program);
    gl.useProgram(program);
    [uCentre, uTurn, uMiddle, uHeight, uScale] = ['centre', 'turn', 'middle', 'height', 'scale'].map(n => gl.getUniformLocation(program, n));
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  }
  prepare();
  // Selten entzieht der Browser der Karte die Grafikkarte; dann holt sie sie sich zurück und fängt mit der bekannten Karte neu an
  const context = gl.getExtension('WEBGL_lose_context');
  ground.addEventListener('webglcontextlost', e => { e.preventDefault(); ready = false; setTimeout(() => { if (gl.isContextLost()) context?.restoreContext(); }, 200); });
  ground.addEventListener('webglcontextrestored', () => { prepare(); if (known) learn(...known); });

  /** Neue Karte: je Kästchen Bodenart mal 64 plus Helligkeit, dahinter, wo Gebäude stehen. */
  function learn(kinds, houses) {
    known = [kinds, houses];
    if (gl.isContextLost()) return;
    const out = new Uint8Array(kinds.length * 4);
    for (let i = 0; i < kinds.length; i++) out.set([houses[i] ? 255 : 0, kinds[i] >> 6 === 1 ? 255 : 0, kinds[i] >> 6 === 2 ? 255 : 0, (kinds[i] & 63) * 4], i * 4);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, 256, 256, 0, gl.RGBA, gl.UNSIGNED_BYTE, out);
    ready = true;
  }

  /** Agenten, die beieinander stehen, rücken auf der Karte auseinander, bis jede Nummer zu lesen ist. */
  function spread(own, room) {
    for (let n = 0; n < 12; n++) for (const a of own) for (const b of own) {
      if (a[0] >= b[0]) continue;
      const [x, y] = [b[1][0] - a[1][0], b[1][1] - a[1][1]], far = Math.hypot(x, y);
      if (far >= room) continue;
      const push = (room - far) / 2, [u, v] = far > .01 ? [x / far, y / far] : [1, 0];
      a[1] = [a[1][0] - u * push, a[1][1] - v * push];
      b[1] = [b[1][0] + u * push, b[1][1] + v * push];
    }
  }
  const between = (a, b, t) => a + (b - a) * t;
  /** Lage zwischen dem vorigen und dem letzten Spielschritt. Wer zu weit springt, gleitet nicht. */
  function now(t) {
    const a = before ?? after, b = after, far = Math.hypot(a.x - b.x, a.z - b.z) > 12;
    if (far) return b;
    const old = new Map(a.dots.map(d => [d[0], d])), turn = ((b.angle - a.angle) % 1 + 1.5) % 1 - .5;
    return { ...b, x: between(a.x, b.x, t), z: between(a.z, b.z, t), zoom: between(a.zoom, b.zoom, t), angle: a.angle + turn * t,
      dots: b.dots.map(d => { const o = old.get(d[0]); return o && Math.hypot(o[2] - d[2], o[3] - d[3]) < 4 ? [d[0], d[1], between(o[2], d[2], t), between(o[3], d[3], t), d[4]] : d; }) };
  }

  function frame(time) {
    if (!running) return;
    requestAnimationFrame(frame);
    const r = now(Math.min((performance.now() - arrived) / pace, 1)), [left, top, right, bottom] = r.place;
    const width = right - left, height = bottom - top, middle = [width >> 1, height >> 1];
    const sin = Math.sin(r.angle * 2 * Math.PI) * r.zoom, cos = Math.cos(r.angle * 2 * Math.PI) * r.zoom, square = sin * sin + cos * cos || 1;
    for (const c of [ground, marks]) {
      const [w, h] = [Math.round((width + 1) * scale), Math.round((height + 1) * scale)];
      if (c.width !== w || c.height !== h) [c.width, c.height] = [w, h];
      Object.assign(c.style, { left: `${left}em`, top: `${top}em`, width: `${width + 1}em`, height: `${height + 1}em` });
    }
    gl.viewport(0, 0, ground.width, ground.height);
    if (ready) {
      gl.uniform2f(uCentre, r.x, r.z);
      gl.uniform2f(uTurn, sin, cos);
      gl.uniform2f(uMiddle, ...middle);
      gl.uniform1f(uHeight, ground.height);
      gl.uniform1f(uScale, scale);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, marks.width, marks.height);
    g.setTransform(scale, 0, 0, scale, middle[0] * scale, middle[1] * scale);
    // Kästchen der Karte zu Bildpunkten ab der Mitte
    const at = (x, z) => { const [a, b] = [x - r.x, z - r.z]; return [(cos * a + sin * b) / square, (sin * a - cos * b) / square]; };
    const seen = ([x, y], room = 0) => x > room - middle[0] && y > room - middle[1] && x < middle[0] - room && y < middle[1] - room && x - y < SIDES[2] - room * 1.4;
    const disc = (x, y, size) => { g.beginPath(); g.arc(x, y, size, 0, 7); };
    const beat = time / 1000;
    /** Wo der Weg von der Mitte nach `p` den Rand erreicht. */
    const rim = (p, room) => {
      let [low, high] = [0, 1];
      for (let i = 0; i < 12; i++) { const half = (low + high) / 2; if (seen([p[0] * half, p[1] * half], room)) low = half; else high = half; }
      return [p[0] * low, p[1] * low];
    };
    const font = size => `700 ${size}px "Bahnschrift", "DIN Alternate", "Segoe UI", sans-serif`;
    g.textAlign = 'center'; g.textBaseline = 'middle';
    // Norden, wie der Pfeil des Originals
    g.font = font(6);
    g.fillStyle = 'rgb(185 173 255 / .8)';
    g.fillText('N', ...rim([sin / r.zoom * 200, -cos / r.zoom * 200], 5));

    g.lineWidth = .8;
    g.strokeStyle = '#35e0d8';
    g.setLineDash([3, 2]);
    g.lineDashOffset = -beat * 10;
    for (const w of r.ways) { g.beginPath(); g.moveTo(...at(w[0], w[1])); g.lineTo(...at(w[2], w[3])); g.stroke(); }
    g.setLineDash([]);

    const size = Math.min(Math.max(1.25 / Math.sqrt(r.zoom), .8), 1.5);
    const own = [], crowd = new Map(r.crowd.map(f => [f.id, f.picked]));
    for (const [id, kind, x, z, aim] of r.dots) {
      const p = at(x, z);
      if (!seen(p)) continue;
      if (kind >= OWN) { own.push([kind - OWN, p]); continue; }
      const [colour, big] = KINDS[kind] ?? KINDS[0], s = big * size;
      g.fillStyle = colour;
      if (kind === 0) g.globalAlpha = .75;
      if (kind === 8) { g.fillRect(p[0] - s, p[1] - s * .65, s * 2, s * 1.3); }
      else if (kind >= 9) { g.beginPath(); g.moveTo(p[0], p[1] - s * 1.3); g.lineTo(p[0] + s * 1.3, p[1]); g.lineTo(p[0], p[1] + s * 1.3); g.lineTo(p[0] - s * 1.3, p[1]); g.fill(); }
      else { disc(...p, s); g.fill(); }
      g.globalAlpha = 1;
      if (crowd.has(id)) { g.strokeStyle = '#35e0d8'; g.lineWidth = crowd.get(id) ? 1 : .5; disc(...p, s + 1.2); g.stroke(); }
      if (aim) { g.strokeStyle = AIMS[aim]; g.lineWidth = .6; disc(...p, s + 1.6); g.stroke(); }
    }
    for (const s of r.signals) {
      const p = at(s.x, s.z);
      g.strokeStyle = g.fillStyle = AIMS[s.aim];
      if (seen(p, 3)) {
        for (const late of [0, .5]) {
          const part = (beat / 1.6 + late) % 1;
          g.globalAlpha = 1 - part; g.lineWidth = 1;
          disc(...p, 3 + part * 13); g.stroke();
        }
        g.globalAlpha = 1; g.lineWidth = .9;
        for (let i = 0; i < 4; i++) { g.beginPath(); g.arc(...p, 4.6, i * Math.PI / 2 + .35, (i + 1) * Math.PI / 2 - .35); g.stroke(); }
        continue;
      }
      // Außerhalb: ein Pfeil am Rand zeigt die Richtung
      g.save();
      g.translate(...rim(p, 6));
      g.rotate(Math.atan2(p[1], p[0]));
      g.shadowColor = g.fillStyle; g.shadowBlur = 5 * scale;
      g.translate(1.2 * Math.sin(beat * 5), 0);
      g.beginPath(); g.moveTo(4, 0); g.lineTo(-3, 4); g.lineTo(-1, 0); g.lineTo(-3, -4); g.fill();
      g.restore();
    }
    // Eigene Agenten zuletzt; wer gerade gesteuert wird, trägt einen Ring
    spread(own, 5.4);
    g.font = font(5);
    own.sort((a, b) => (a[0] === r.active) - (b[0] === r.active));
    for (const [id, [x, y]] of own) {
      const chosen = id === r.active;
      g.fillStyle = chosen ? '#35e0d8' : '#b9adff';
      disc(x, y, chosen ? 3.1 : 2.7); g.fill();
      if (chosen) { g.strokeStyle = '#f4f0ff'; g.lineWidth = .6; disc(x, y, 3.5); g.stroke(); }
      g.fillStyle = '#0b0820';
      g.fillText(id + 1, x, y + .35);
    }
  }

  /** Neue Werte nach einem Spielschritt; `null` hält den Sucher an. */
  function show(hud) {
    if (!hud) { running = false; before = after = null; return; }
    const time = performance.now();
    before = after;
    after = { ...hud.radar, crowd: hud.crowd, active: hud.agents.find(a => a.active)?.id };
    if (before) pace = between(pace, Math.min(Math.max(time - arrived, 30), 120), .1);
    arrived = time;
    if (!running) { running = true; requestAnimationFrame(frame); }
  }
  return { show, learn, fit(width) { scale = width / 640; } };
})();
