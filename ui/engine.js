// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Unsere Grafik-Engine: zeichnet den Einsatz auf der Grafikkarte, aus den Flächen, Linien und Figuren, die das Spiel malen
// will (core/src/record.rs). Damit gibt es Kanten ohne Treppen in voller Auflösung, Texturen in vierfacher Größe mit Relief,
// stufenlose Helligkeit statt der 64 Zeilen der Palette und Lichter, die über ihren Rand hinaus scheinen.
function Engine(gl) {
  const PAGES = 64, SIDE = 256, STRIDE = 24, PALETTE = 2, FIRST = 3, SCENE = 6, GLOW = 7, SOFT = 8, DEPTH = 10, SUN = 11, LIGHT = 12, AIR = 14, WIDE = 16;
  const GHOST = 8, DARKEN = 32, THIN = 1, MOVING = 1, FIRE = 2, HOUSE = 4, LABEL = 5, NOWHERE = -32768, LIGHTS = 24, SUN_SIDE = 2048;
  // Wie fein Schatten und Spiegelungen sind: Proben für Ecken und Schattenrand, Schritte einer Spiegelung und wievielmal gröber als
  // das Bild das Wetter gerechnet wird
  const QUALITY = [{ corners: 6, edge: 4, steps: 12, coarse: 3 }, { corners: 9, edge: 6, steps: 20, coarse: 3 }, { corners: 10, edge: 8, steps: 24, coarse: 3 }];
  // Licht über den Wertebereich eines Bilds hinaus; fehlt das der Grafikkarte, bleibt es beim einfachen
  const floats = !!gl.getExtension('EXT_color_buffer_float');
  const RAIN = 1, THERMAL = 2;
  // look0: Nachschlagen ohne Ableitung. Mit `texture` rechnet Direct3D in Verzweigungen und Schleifen immer alles durch, auch was
  // gar nicht gebraucht wird; eine Spiegelung kostet dann auch da, wo nichts nass ist
  const HEAD = '#version 300 es\nprecision highp float; precision highp int; precision highp usampler2D; precision highp usampler2DArray; precision highp sampler2DShadow;\n#define look0(s, p) textureLod(s, p, 0.)\n';
  // Vom Bildpunkt (`wide` mal 480, im Original 640) mit Tiefe zum Ort auf der Karte und zurück; siehe core/src/space.rs
  const SPACE = `
    uniform vec3 eye; uniform vec4 turn; uniform vec4 view; uniform float broad;
    vec3 place(vec2 p, float deep) {
      vec2 q = vec2(p.x - view.x, view.y - p.y) / (view.z * (view.w > 0. ? 1. - deep / 16384. : 1.));
      float b = turn.w * deep - turn.z * q.y;
      return eye + vec3(turn.y * q.x + turn.x * b, turn.w * q.y + turn.z * deep, turn.y * b - turn.x * q.x);
    }
    // Das Umgekehrte: Stelle im Bild (0 bis 1, von unten) und Tiefe
    vec3 onto(vec3 p) {
      p -= eye;
      float a = turn.y * p.x - turn.x * p.z, b = turn.x * p.x + turn.y * p.z, deep = turn.z * p.y + turn.w * b, k = view.z * (view.w > 0. ? 1. - deep / 16384. : 1.);
      return vec3((view.x + a * k) / broad, 1. - (view.y - (turn.w * p.y - turn.z * b) * k) / 480., deep);
    }
    uniform vec3 right, up, sun; uniform vec4 around;
    vec3 seen(vec3 p) { p -= around.xyz; return vec3(dot(p, right), dot(p, up), -dot(p, sun)) / vec3(around.w, around.w, 24000.); }`;
  function link(vertex, fragment) {
    const p = gl.createProgram();
    for (const [kind, text] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]]) {
      const s = gl.createShader(kind);
      gl.shaderSource(s, HEAD + text);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
      gl.attachShader(p, s);
    }
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p));
    gl.useProgram(p);
    const at = {};
    for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) { const { name } = gl.getActiveUniform(p, i); at[name] = gl.getUniformLocation(p, name); }
    return { p, at };
  }
  const FULL = 'out vec2 at; void main() { vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1); at = p; gl_Position = vec4(p * 2. - 1., 0, 1); }';

  // Verdoppelt eine Seite: Schrägen und Rundungen bleiben glatt, wo benachbarte Farben sich gleichen (Scale2x)
  const grow = link(FULL, `
    uniform usampler2DArray from; uniform sampler2D palette; uniform int page; out uint colour;
    uint pick(ivec2 p) { return texelFetch(from, ivec3(clamp(p, ivec2(0), textureSize(from, 0).xy - 1), page), 0).r; }
    bool same(uint a, uint b) {
      if (a == b) return true;
      if (a == 0u || b == 0u) return false;
      vec3 d = texelFetch(palette, ivec2(a, 0), 0).rgb - texelFetch(palette, ivec2(b, 0), 0).rgb;
      return dot(d, d) < .004;
    }
    void main() {
      ivec2 q = ivec2(gl_FragCoord.xy), p = q >> 1, side = (q & 1) * 2 - 1;
      uint x = pick(p + ivec2(side.x, 0)), y = pick(p + ivec2(0, side.y));
      colour = same(x, y) && !same(x, pick(p + ivec2(0, -side.y))) && !same(y, pick(p + ivec2(-side.x, 0))) ? x : pick(p);
    }`);

  const scene = link(`
    layout(location=0) in vec2 corner; layout(location=1) in vec3 where; layout(location=2) in uvec4 what; layout(location=3) in uvec4 box; layout(location=4) in float deep;
    uniform float wide; out vec2 uv; out float light; flat out uvec4 kind; flat out vec4 bounds;
    void main() {
      uv = where.xy / 256.; light = where.z / 256. / 32.; kind = what; bounds = vec4(box) + vec4(0, 0, 1, 1);
      gl_Position = vec4(corner.x / (wide * 8.) - 1., 1. - corner.y / ${480 * 16 / 2}., deep > ${NOWHERE}. ? clamp(deep / 16384., -1., .99) : .9999, 1);
    }`, `
    in vec2 uv; in float light; flat in uvec4 kind; flat in vec4 bounds;
    uniform usampler2DArray one, two, four; uniform sampler2D palette;
    // Ein Haus, das jemanden verdeckt: wie weit es schon durchscheint und wie tief der Verdeckte steht
    uniform float open, behind; uniform bool solid, calm;
    // Nur was davor liegt, scheint durch
    float gone() { return open * smoothstep(0., 160., behind - (gl_FragCoord.z * 2. - 1.) * 16384.); }
    // Der Rand der Fläche als feine Linie: So bleibt das Haus als Gitter stehen
    float edge() { vec2 d = min(uv - bounds.xy, bounds.zw - uv) / max(fwidth(uv), 1e-4); return 1. - smoothstep(.6, 1.6, min(d.x, d.y)); }
    layout(location=0) out vec4 colour; layout(location=1) out vec4 glow;
    const uint TEXTURED = 1u, KEYED = 2u, SHADED = 4u, GHOST = 8u, TINTED = 16u, DARKEN = 32u, GLASS = 64u, FIGURE = 128u;
    uint pick(ivec2 p, int level) {
      ivec3 q = ivec3(p, kind.x);
      return level == 0 ? texelFetch(one, q, 0).r : level == 1 ? texelFetch(two, q, 0).r : texelFetch(four, q, 0).r;
    }
    vec4 known(uint i) { return texelFetch(palette, ivec2(i, 0), 0); }
    bool has(uint flag) { return (kind.y & flag) != 0u; }
    // Farbe mal Deckung, Leuchten mal Deckung, Deckung
    void add(ivec2 p, ivec4 box, int level, float part, inout vec4 c, inout float cover) {
      uint i = pick(clamp(p, box.xy, box.zw), level);
      if (i == 0u && has(KEYED)) return;
      if (has(DARKEN)) { cover += part * (1. - min(float(has(TINTED) ? kind.z : i) / 32., 1.)); return; }
      c += known(i) * part;
      cover += part * (has(GLASS) && i <= 12u ? .5 : 1.);
    }
    void look(vec2 at, int level, float part, inout vec4 c, inout float cover) {
      float k = float(1 << level);
      vec2 p = at * k - .5, f = fract(p);
      ivec2 i = ivec2(floor(p));
      ivec4 box = ivec4(bounds * k) - ivec4(0, 0, 1, 1);
      add(i, box, level, part * (1. - f.x) * (1. - f.y), c, cover);
      add(i + ivec2(1, 0), box, level, part * f.x * (1. - f.y), c, cover);
      add(i + ivec2(0, 1), box, level, part * (1. - f.x) * f.y, c, cover);
      add(i + 1, box, level, part * f.x * f.y, c, cover);
    }
    float bright(vec2 at, int level) { return dot(known(pick(ivec2(clamp(at, bounds.xy, bounds.zw - .01) * float(1 << level)), level)).rgb, vec3(.3, .59, .11)); }
    void main() {
      // Rundes Licht auf scharfem Sprengstoff: Lampe und Schein
      if (!has(TEXTURED) && has(TINTED)) {
        float far = length(uv * 2. - 1.), halo = pow(max(1. - far, 0.), 2.) * .6, core = smoothstep(.2, .12, far);
        vec3 own = kind.z == 1u ? vec3(1, .06, .04) : vec3(.08, .22, 1);
        colour = vec4(mix(own * halo, own * .8 + .35, core) * light, core * light);
        glow = colour;
        return;
      }
      vec2 dx = dFdx(uv), dy = dFdy(uv);
      float through = open > 0. ? gone() : 0., line = through > 0. && has(TEXTURED) && !has(KEYED) ? edge() * through : 0., whole = 1. - through * .86;
      if (solid && through > .4) discard;
      float step = max(length(dx), length(dy));
      vec4 c = vec4(0);
      float cover = 0.;
      if (!has(TEXTURED)) { c = known(kind.z); cover = 1.; }
      else if (step > 1. && calm) {
        // Verkleinert: jeden Bildpunkt der Textur mitnehmen, der hineinfällt, sonst flimmern Gitter und Pflaster
        ivec2 n = ivec2(clamp(ceil(vec2(length(dx), length(dy))) + 1., 2., 6.)), box0 = ivec2(bounds.xy), box1 = ivec2(bounds.zw) - 1;
        float part = 1. / float(n.x * n.y);
        for (int i = 0; i < n.x; i++) for (int j = 0; j < n.y; j++)
          add(ivec2(floor(uv + dx * ((float(i) + .5) / float(n.x) - .5) + dy * ((float(j) + .5) / float(n.y) - .5))), ivec4(box0, box1), 0, part, c, cover);
      }
      else if (step > 1.) for (int i = 0; i < 4; i++) look(uv + dx * (float(i & 1) * .5 - .25) + dy * (float(i >> 1) * .5 - .25), 0, .25, c, cover);
      else {
        int level = step > .6 ? 0 : step > .3 ? 1 : 2;
        look(uv, level, 1., c, cover);
        // Weiche Farben aus der Vorlage, scharfe Umrisse aus der Vergrößerung
        if (level > 0 && cover > 0. && !has(DARKEN) && !has(GLASS)) {
          vec4 plain = vec4(0);
          float covered = 0.;
          look(uv, 0, 1., plain, covered);
          if (covered > .05) c = mix(c, plain * cover / covered, has(FIGURE) ? .65 : .35);
        }
        // Rand von Figuren und Gittern so scharf, wie das Fenster es hergibt
        if (has(KEYED) && !has(DARKEN)) {
          float sharp = clamp((cover - .5) / max(fwidth(cover), .001) + .5, 0., 1.);
          c *= cover > 0. ? sharp / cover : 0.;
          cover = sharp;
        }
      }
      if (cover <= 0.) discard;
      if (has(DARKEN)) { colour = vec4(0, 0, 0, cover); glow = colour *= whole; return; }
      if (has(TINTED)) c = mix(c, known(kind.z) * cover, .5);
      // Die Palette des Spiels rundet Schatten meist nach unten
      float shade = has(SHADED) ? light * (has(FIGURE) ? 1. : .93) : 1.;
      // Relief: Helles steht vor, das Licht kommt von links oben
      if (has(TEXTURED) && !has(FIGURE) && step < .6) {
        vec2 way = normalize(dy - dx + 1e-6) * .5;
        shade *= 1. + clamp((bright(uv, 1) - bright(uv + way, 1)) * 1.1, -.3, .3) * smoothstep(.6, .3, step);
      }
      float lamp = c.a / max(cover, .001);
      float part = has(GHOST) ? .5 * whole : whole;
      c.rgb *= mix(shade, 1., lamp);
      // Auch helles Feuer scheint, bis es verglimmt
      vec3 hot = c.rgb / max(cover, .001);
      lamp = max(lamp, smoothstep(.45, .7, hot.r - hot.b) * smoothstep(.6, .8, hot.r));
      // Beleuchtete Fenster bleiben etwas deutlicher
      part = max(part, lamp * .3 * whole + part * (1. - lamp));
      colour = vec4(c.rgb, cover) * part;
      glow = vec4(c.rgb * lamp, cover) * part;
      // Die Nummern über Agenten sollen lesbar sein, aber nicht strahlen
      if (kind.w == ${LABEL}u) { colour.rgb *= .72; glow.rgb *= .12; }
      colour = mix(colour, vec4(.42, .4, .85, 1), max(line * .65, through * .04));
      glow.rgb += vec3(.1, .09, .24) * line * .3;
    }`);

  const blur = link(FULL, `
    in vec2 at; uniform sampler2D from; uniform vec2 way; out vec4 colour;
    void main() {
      colour = look0(from, at) * .204;
      colour += (look0(from, at + way * 1.41) + look0(from, at - way * 1.41)) * .304;
      colour += (look0(from, at + way * 3.29) + look0(from, at - way * 3.29)) * .094;
    }`);
  // Weiter Schein: verkleinert und wieder vergrößert, mit jedem Schritt doppelt so breit
  const spread = link(FULL, `
    in vec2 at; uniform sampler2D from; uniform vec2 way; uniform float part; out vec4 colour;
    void main() {
      colour = (look0(from, at + way) + look0(from, at - way) + look0(from, at + vec2(way.x, -way.y)) + look0(from, at + vec2(-way.x, way.y))) * .25 * part;
    }`);
  // Die Sonne sieht die Häuser aus dem Modell der Stadt und alles, was sich bewegt, so wie es im Bild steht
  const houses = link(SPACE + 'layout(location=0) in vec3 at; void main() { gl_Position = vec4(seen(at), 1); }', 'void main() {}');
  const movers = link(SPACE + `
    layout(location=0) in vec2 corner; layout(location=2) in uvec4 what; layout(location=4) in float deep;
    void main() { gl_Position = what.w == ${MOVING}u && deep > ${NOWHERE}. ? vec4(seen(place(corner / 16., deep)), 1) : vec4(2, 2, 2, 1); }`, 'void main() {}');
  // Merkt in der Deckung des Bilds, wo etwas steht, das sich bewegt: Dächer von Fahrzeugen sind kein nasser Boden
  const riders = link(`
    layout(location=0) in vec2 corner; layout(location=2) in uvec4 what; layout(location=4) in float deep; uniform float wide;
    void main() { gl_Position = what.w == ${MOVING}u && deep > ${NOWHERE}. ? vec4(corner.x / (wide * 8.) - 1., 1. - corner.y / ${480 * 16 / 2}., clamp(deep / 16384., -1., .99), 1) : vec4(2, 2, 2, 1); }`, 'out vec4 colour; void main() { colour = vec4(1); }');
  // Halb so fein wie das Bild: Licht von Lampen und Feuer (Farbe) und wie frei ein Punkt liegt (Deckung)
  const light = link(FULL, SPACE + `
    in vec2 at; uniform sampler2D depth; uniform vec4 lamps[${LIGHTS * 2}]; uniform int count, corners; out vec4 colour;
    vec3 point(vec2 q) { return place(vec2(q.x, 1. - q.y) * vec2(broad, 480), (look0(depth, q).r * 2. - 1.) * 16384.); }
    void main() {
      if (look0(depth, at).r > .999) { colour = vec4(0, 0, 0, 1); return; }
      vec2 one = 1. / vec2(textureSize(depth, 0));
      vec3 p = point(at), l = p - point(at - vec2(one.x, 0)), r = point(at + vec2(one.x, 0)) - p, d = p - point(at - vec2(0, one.y)), u = point(at + vec2(0, one.y)) - p;
      vec3 n = normalize(cross(dot(l, l) < dot(r, r) ? l : r, dot(d, d) < dot(u, u) ? d : u)), back = place(vec2(320, 240), -4000.) - place(vec2(320, 240), 0.);
      if (dot(n, back) < 0.) n = -n;
      // Figuren stehen flach in einer einzigen Tiefe: keine Ecken, und das Licht fällt von allen Seiten auf sie
      float deep = look0(depth, at).r;
      bool figure = (look0(depth, at + vec2(one.x, 0)).r == deep || look0(depth, at - vec2(one.x, 0)).r == deep) && (look0(depth, at + vec2(0, one.y)).r == deep || look0(depth, at - vec2(0, one.y)).r == deep);
      // Was ringsum über die Fläche ragt, nimmt ihr Licht
      float closed = 0., wide = clamp(150. * view.z / 480., .012, .14), first = fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(.0671, .00584)))) * 6.283;
      for (int i = 0; i < corners && !figure; i++) {
        float a = first + float(i) * 2.4, far = sqrt((float(i) + .5) / float(corners)) * wide;
        vec2 q = at + vec2(cos(a) * .75, sin(a)) * far;
        if (look0(depth, q).r > .999) continue;
        vec3 v = point(q) - p;
        float apart = length(v);
        closed += max(dot(n, v) / max(apart, 1.) - .12, 0.) * smoothstep(420., 90., apart);
      }
      vec3 sum = vec3(0);
      for (int i = 0; i < count; i++) {
        vec4 lamp = lamps[i * 2];
        vec3 v = lamp.xyz - p;
        float far = length(v), near = max(1. - far * far / (lamp.w * lamp.w), 0.);
        sum += lamps[i * 2 + 1].rgb * near * near * (figure ? .7 : max(dot(n, v) / max(far, 1.) * .8 + .2, 0.));
      }
      colour = vec4(sum * .25, clamp(1. - closed / float(corners) * 2.6, .25, 1.));
    }`);
  // Ruhiges Rauschen auf dem Boden: Pfützen, Nebelschwaden
  const NOISE = `
    float grain(vec2 p) { p = fract(p * vec2(.1031, .1137)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x * 7.13); }
    float soft2(vec2 p) { vec2 i = floor(p), f = fract(p); f *= f * (3. - 2. * f); return mix(mix(grain(i), grain(i + vec2(1, 0)), f.x), mix(grain(i + vec2(0, 1)), grain(i + 1.), f.x), f.y); }
    float cloud(vec2 p) { return soft2(p) * .55 + soft2(p * 2.1 + 7.3) * .3 + soft2(p * 4.3 + 1.7) * .15; }`;
  // Das Wetter: was sich in nassem Boden spiegelt und der Schein der Lampen im Nebel (Farbe), und wie nass es ist (Deckung)
  const air = link(FULL, SPACE + NOISE + `
    in vec2 at; uniform sampler2D depth, scene, glow; uniform vec4 lamps[${LIGHTS * 2}]; uniform int count, steps; uniform float time; uniform bool rain, fog, wetness, calm; out vec4 colour;
    float deepAt(vec2 q) { return look0(depth, q).r; }
    vec3 point(vec2 q) { return place(vec2(q.x, 1. - q.y) * vec2(broad, 480), (deepAt(q) * 2. - 1.) * 16384.); }
    // Wie weit eine Stelle hinter dem liegt, was dort im Bild steht
    float past(vec3 q) { float there = deepAt(q.xy); return there < .999 ? q.z - (there * 2. - 1.) * 16384. : -1.; }
    void main() {
      float deep = deepAt(at);
      vec2 one = 1. / vec2(textureSize(depth, 0));
      vec3 p = point(at), back = normalize(place(vec2(320, 240), -4000.) - place(vec2(320, 240), 0.)), sum = vec3(0);
      // Lampen im Dunst, wenn nichts davor steht
      for (int i = 0; i < count && fog; i++) {
        vec4 lamp = lamps[i * 2];
        vec3 v = lamp.xyz - p;
        float before = dot(v, back), apart = length(v - back * before) / (lamp.w * .34), k = max(1. - apart * apart, 0.);
        sum += min(lamps[i * 2 + 1].rgb, vec3(1.6)) * k * k * k * .13 * smoothstep(-120., 60., before);
      }
      float wet = 0.;
      if (wetness && deep < .999) {
        vec3 l = p - point(at - vec2(one.x, 0)), r = point(at + vec2(one.x, 0)) - p, d = p - point(at - vec2(0, one.y)), u = point(at + vec2(0, one.y)) - p;
        vec3 n = normalize(cross(dot(l, l) < dot(r, r) ? l : r, dot(d, d) < dot(u, u) ? d : u));
        bool figure = (deepAt(at + vec2(one.x, 0)) == deep || deepAt(at - vec2(one.x, 0)) == deep) && (deepAt(at + vec2(0, one.y)) == deep || deepAt(at - vec2(0, one.y)) == deep);
        wet = figure || look0(scene, at).a > .4 ? 0. : smoothstep(.93, .985, abs(n.y));
        if (wet > 0.) {
          // Gras und Erde schlucken das Wasser
          vec3 ground = look0(scene, at).rgb;
          wet *= 1. - .85 * smoothstep(.0, .035, ground.g - max(ground.r, ground.b));
          float puddle = smoothstep(.47, .6, cloud(p.xz / 330.));
          wet *= rain ? mix(.35, .75, puddle) : mix(.05, .4, puddle);
          vec2 rough = (vec2(soft2(p.xz / 9.), soft2(p.zx / 9. + 40.)) - .5) * mix(.16, .035, puddle);
          if (rain) rough += (vec2(soft2(p.xz / 14. + time * 5.), soft2(p.zx / 14. - time * 4.)) - .5) * .09;
          // Aus der Ferne ist das Rauschen feiner als das Bild und würde nur körnig
          if (calm) rough *= clamp(4. * view.z * gl_FragCoord.y / (480. * at.y), .12, 1.);
          vec3 way = normalize(vec3(-back.x + rough.x, back.y, -back.z + rough.y)), seen = vec3(0);
          float jitter = fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(.0671, .00584)))), old = 0., hit = 0.;
          for (int i = 0; i < steps; i++) {
            float far = 2600. * pow((float(i) + .4 + jitter) / float(steps), 1.7);
            vec3 q = onto(p + way * far);
            if (any(greaterThan(abs(q.xy - .5), vec2(.5)))) break;
            float behind = past(q);
            if (behind > 6.) {
              // Zwischen den beiden Schritten die genaue Stelle suchen. Liegt sie weit hinter dem, was im Bild steht, läuft der
              // Strahl nur dahinter vorbei: Das darf sich nicht spiegeln, sonst wandern beim Drehen Fetzen von Fahrzeugen umher
              float near = old, end = far;
              for (int k = 0; k < 5; k++) {
                float middle = (near + end) * .5;
                vec3 m = onto(p + way * middle);
                float b = past(m);
                if (b > 6.) { end = middle; q = m; behind = b; } else near = middle;
              }
              if (behind < 36.) {
                vec2 rim = smoothstep(vec2(0), vec2(.06), .5 - abs(q.xy - .5));
                hit = rim.x * rim.y * smoothstep(2600., 1500., end) * smoothstep(36., 20., behind);
                seen = look0(scene, q.xy).rgb + look0(glow, q.xy).rgb * 1.2;
                break;
              }
            }
            old = far;
          }
          // Lampen glänzen auch, wenn sie nicht im Bild sind
          for (int i = 0; i < count; i++) {
            vec3 v = lamps[i * 2].xyz - p;
            float far = length(v), fade = max(1. - far * far / (lamps[i * 2].w * lamps[i * 2].w), 0.);
            sum += min(lamps[i * 2 + 1].rgb, vec3(1.5)) * fade * pow(max(dot(v / max(far, 1.), way), 0.), 90.) * wet * .35;
          }
          sum += mix(vec3(.028, .034, .05), seen, hit) * wet * .8;
        }
      }
      colour = vec4(sum, wet);
    }`);
  const finish = link(FULL, SPACE + NOISE + `
    in vec2 at; uniform sampler2D scene, soft, glow, depth, light, air, far; uniform sampler2DShadow shadow; uniform float gamma, time; uniform bool lit, weather, fog, strong, calm; uniform int edge; out vec4 colour;
    // Anteil Sonne, mit weichem Rand
    float sunny(vec3 p) {
      vec3 q = seen(p + sun * 14.) * .5 + .5;
      if (any(greaterThan(abs(q - .5), vec3(.499)))) return 1.;
      float sum = 0., first = fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(.0671, .00584)))) * 6.283;
      for (int i = 0; i < edge; i++) {
        float a = first + float(i) * 2.4;
        sum += look0(shadow, q + vec3(vec2(cos(a), sin(a)) * sqrt((float(i) + .5) / float(edge)) * 9. / around.w, 0));
      }
      return sum / float(edge);
    }
    void main() {
      vec3 c = look0(scene, at).rgb, g = look0(soft, at).rgb;
      float deep = look0(depth, at).r;
      if (lit && deep < .999) {
        vec4 near = look0(light, at);
        vec3 lamps = near.rgb * 4.;
        float open = sunny(place(vec2(at.x, 1. - at.y) * vec2(broad, 480), (deep * 2. - 1.) * 16384.)), bright = min(max(lamps.r, max(lamps.g, lamps.b)), 1.);
        // Was selbst leuchtet, wird nicht dunkler; im Schein einer Lampe verblasst der Schatten
        // Schein und Rauch liegen davor: Ihr Anteil am Bild bleibt, wie er ist
        vec4 own = look0(glow, at);
        vec3 rest = max(c - own.rgb, 0.);
        c = own.rgb + rest * mix(mix(.64, 1.12, mix(open, 1., bright * .6)) * near.a * (1. + lamps * .6), vec3(1), own.a);
      }
      if (weather) {
        vec4 near = look0(air, at);
        c = c * (1. - near.a * .38) + near.rgb;
      }
      if (fog || calm) {
        // Ganz hinten ist nichts gemalt; Zahlen über Figuren haben auch keine Tiefe, stehen aber vor dem Nebel
        bool nothing = deep > .99999;
        if (nothing || deep < .999) {
          float far = (min(deep, .9) * 2. - 1.) * 16384.;
          vec3 p = place(vec2(at.x, 1. - at.y) * vec2(broad, 480), far);
          // Die Karte endet nicht mit einer Kante, sondern verliert sich
          vec2 rim = min(p.xz, 32768. - p.xz);
          float end = calm && !nothing ? 1. - smoothstep(0., 620., min(rim.x, rim.y)) : 0.;
          if (!fog) c *= 1. - end;
          else {
            float drift = nothing ? .45 : mix(cloud(p.xz / 1500. + vec2(time * .021, time * .013)), .45, end);
            float thick = nothing ? 1. : 1. - exp(-max(far + 900., 0.) / 5200. * (.55 + drift * .9) * exp(-max(p.y - eye.y, 0.) / 1100.));
            thick = mix(thick, 1., end);
            c = mix(c, vec3(.062, .072, .1) * (.75 + drift * .5), thick * (1. - look0(glow, at).a * .5 * (1. - end)));
          }
        }
      }
      if (!strong) { colour = vec4(pow(c + g * (1. - c * .6) * .85, vec3(gamma)), 1); return; }
      // Kräftiges Licht: Der Schein reicht weit, Dunkles hebt sich ab, und Helles läuft sanft statt hart ins Weiße
      c += g * (1. - min(c, 1.) * .35) * .8 + look0(far, at).rgb * .42;
      c *= 1. + .55 * exp(-dot(c, vec3(.3, .59, .11)) / .1);
      float most = max(c.r, max(c.g, c.b)), rolled = most < .7 ? most : .7 + .3 * (1. - exp((.7 - most) / .3));
      c = mix(c * rolled / max(most, .001), vec3(rolled), smoothstep(1., 3., most) * .6);
      // Ein Hauch Rauschen, damit dunkle Verläufe keine Stufen zeigen
      float noise = fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(.0671, .00584))));
      colour = vec4(pow(c, vec3(gamma)) + (noise - .5) / 255., 1);
    }`);

  function texture(unit, target, filter) {
    const t = gl.createTexture();
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(target, t);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, filter], [gl.TEXTURE_MAG_FILTER, filter], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(target, k, v);
    return t;
  }
  texture(PALETTE, gl.TEXTURE_2D, gl.NEAREST);
  gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, 256, 1);
  const pages = [0, 1, 2].map(i => { const t = texture(FIRST + i, gl.TEXTURE_2D_ARRAY, gl.NEAREST); gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 1, gl.R8UI, SIDE << i, SIDE << i, PAGES); return t; });
  const units = (program, names) => { gl.useProgram(program.p); for (const [name, unit] of Object.entries(names)) gl.uniform1i(program.at[name], unit); };
  units(grow, { palette: PALETTE });
  units(scene, { palette: PALETTE, one: FIRST, two: FIRST + 1, four: FIRST + 2 });
  units(finish, { scene: SCENE, soft: SOFT, glow: GLOW, depth: DEPTH, light: LIGHT, shadow: SUN });
  units(light, { depth: DEPTH });
  units(finish, { air: AIR, far: WIDE });
  units(air, { depth: DEPTH, scene: SCENE, glow: GLOW });

  const corners = gl.createVertexArray(), none = gl.createVertexArray(), buffer = gl.createBuffer(), growing = gl.createFramebuffer();
  gl.bindVertexArray(corners);
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  for (let i = 0; i < 5; i++) gl.enableVertexAttribArray(i);
  gl.vertexAttribPointer(0, 2, gl.SHORT, false, STRIDE, 0);
  gl.vertexAttribPointer(1, 3, gl.UNSIGNED_SHORT, false, STRIDE, 4);
  gl.vertexAttribIPointer(2, 4, gl.UNSIGNED_BYTE, STRIDE, 10);
  gl.vertexAttribIPointer(3, 4, gl.UNSIGNED_BYTE, STRIDE, 14);
  gl.vertexAttribPointer(4, 1, gl.SHORT, false, STRIDE, 18);
  const city = gl.createVertexArray(), walls = gl.createBuffer();
  gl.bindVertexArray(city);
  gl.bindBuffer(gl.ARRAY_BUFFER, walls);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 3, gl.SHORT, false, 6, 0);
  gl.bindVertexArray(null);

  // --- Was die Sonne sieht ---
  const shade = texture(SUN, gl.TEXTURE_2D, gl.LINEAR), shading = gl.createFramebuffer();
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE);
  gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, SUN_SIDE, SUN_SIDE);
  gl.bindFramebuffer(gl.FRAMEBUFFER, shading);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, shade, 0);
  const unit = v => { const l = Math.hypot(...v); return v.map(x => x / l); }, cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  // Sie steht fest über der Karte, damit sich beim Drehen der Kamera kein Schatten bewegt
  const sun = unit([.55, .95, .3]), right = unit(cross([0, 1, 0], sun)), up = cross(sun, right);
  let space = null, runs = [], corner = 0, broad = 640; // Breite des Bilds bei 480 Zeilen
  let shown = 0; // wann das letzte Bild kam
  const opening = new Map(); // Häuser, die jemanden verdecken: wie weit sie durchscheinen, wie tief der Verdeckte steht, bis wann sie offen bleiben
  /** Kamera und Sonne für ein Programm, das den Raum braucht. */
  function know(program) {
    gl.useProgram(program.p);
    const s = space, wide = Math.max(broad / 2, 240 / Math.max(Math.abs(s[5]), .35)) / s[9] * 1.35 + 300;
    // Ganze Punkte, sonst flimmern die Ränder beim Schwenken
    const step = wide * 2 / SUN_SIDE, along = v => Math.round((s[0] * v[0] + s[1] * v[1] + s[2] * v[2]) / step) * step, [a, b] = [along(right), along(up)], c = s[0] * sun[0] + s[1] * sun[1] + s[2] * sun[2];
    const middle = [0, 1, 2].map(i => right[i] * a + up[i] * b + sun[i] * c);
    if (program.at.broad) gl.uniform1f(program.at.broad, broad);
    for (const [name, v] of [['eye', s.subarray(0, 3)], ['right', right], ['up', up], ['sun', sun]]) if (program.at[name]) gl.uniform3fv(program.at[name], v);
    for (const [name, v] of [['turn', s.subarray(3, 7)], ['view', s.subarray(7, 11)], ['around', [...middle, wide]]]) if (program.at[name]) gl.uniform4fv(program.at[name], v);
  }

  // --- Flächen, in die wir zeichnen ---
  let targets = null, count = 0, made = null;
  function target(unit, w, h, format = gl.RGBA8) {
    const t = texture(unit, gl.TEXTURE_2D, gl.LINEAR), f = gl.createFramebuffer();
    gl.texStorage2D(gl.TEXTURE_2D, 1, format, w, h);
    gl.bindFramebuffer(gl.FRAMEBUFFER, f);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0);
    return { t, f, w, h };
  }
  function size(w, h, quality, wanted, strong) {
    const what = `${w} ${h} ${quality.coarse} ${wanted} ${strong}`;
    if (what === made) return;
    made = what;
    if (targets) {
      for (const r of targets.many) gl.deleteRenderbuffer(r);
      gl.deleteFramebuffer(targets.draw);
      gl.deleteFramebuffer(targets.mask);
      for (const t of [targets.scene, targets.glow, targets.soft, targets.other, targets.depth, targets.light, targets.spare, targets.air, targets.wind, ...targets.wide]) { gl.deleteTexture(t.t); gl.deleteFramebuffer(t.f); }
    }
    const draw = gl.createFramebuffer(), samples = Math.min(wanted, gl.getParameter(gl.MAX_SAMPLES)), deep = strong ? gl.RGBA16F : gl.RGBA8;
    gl.bindFramebuffer(gl.FRAMEBUFFER, draw);
    const many = [0, 1].map(i => {
      const r = gl.createRenderbuffer();
      gl.bindRenderbuffer(gl.RENDERBUFFER, r);
      gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, gl.RGBA8, w, h);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + i, gl.RENDERBUFFER, r);
      return r;
    });
    const far = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, far);
    gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, gl.DEPTH_COMPONENT24, w, h);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, far);
    many.push(far);
    const depth = { t: texture(DEPTH, gl.TEXTURE_2D, gl.NEAREST), f: gl.createFramebuffer() }, half = [Math.max(w >> 1, 1), Math.max(h >> 1, 1)];
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, w, h);
    gl.bindFramebuffer(gl.FRAMEBUFFER, depth.f);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, depth.t, 0);
    const mask = gl.createFramebuffer();
    const small = [Math.max(w >> 2, 1), Math.max(h >> 2, 1)], coarse = [w, h].map(n => Math.max(Math.round(n / quality.coarse), 1));
    targets = { draw, many, mask, scene: target(SCENE, w, h), glow: target(GLOW, w, h), soft: target(SOFT, ...small, deep), other: target(SOFT + 1, ...small, deep), depth, light: target(LIGHT, ...half, deep), spare: target(LIGHT + 1, ...half, deep), air: target(AIR, ...coarse, deep), wind: target(AIR + 1, ...coarse, deep),
      wide: strong ? [1, 2, 3, 4].map(i => target(WIDE + i - 1, Math.max(small[0] >> i, 1), Math.max(small[1] >> i, 1), deep)) : [] };
    gl.bindFramebuffer(gl.FRAMEBUFFER, mask);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, targets.scene.t, 0);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, depth.t, 0);
  }
  const whole = () => gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

  /** Neue Stücke der Seiten übernehmen und vergrößern. */
  function take(pieces) {
    gl.activeTexture(gl.TEXTURE0 + FIRST);
    for (const p of pieces) gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, p.x, p.y, p.page, p.width, p.height, 1, gl.RED_INTEGER, gl.UNSIGNED_BYTE, p.pixels);
    gl.useProgram(grow.p);
    gl.bindVertexArray(none);
    gl.bindFramebuffer(gl.FRAMEBUFFER, growing);
    gl.disable(gl.BLEND);
    gl.enable(gl.SCISSOR_TEST);
    for (const level of [1, 2]) {
      const k = 1 << level;
      gl.uniform1i(grow.at.from, FIRST + level - 1);
      gl.viewport(0, 0, SIDE * k, SIDE * k);
      for (const p of pieces) {
        gl.framebufferTextureLayer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, pages[level], 0, p.page);
        gl.uniform1i(grow.at.page, p.page);
        gl.scissor(p.x * k, p.y * k, p.width * k, p.height * k);
        whole();
      }
    }
    gl.disable(gl.SCISSOR_TEST);
  }

  const spot = (all, i) => [all.getInt16(i * STRIDE, true) / 16, all.getInt16(i * STRIDE + 2, true) / 16, all.getInt16(i * STRIDE + 18, true)];
  /** Sucht die Häuser, die jemanden verdecken. Sie werden als Ganzes allmählich durchscheinend und wieder dicht. */
  function hidden(all) {
    const now = performance.now(), step = Math.min(now - shown, 100) / 300, found = [];
    shown = now;
    for (let n = 0; n < space[12]; n++) {
      const [, x, y, deep, high] = space.subarray(13 + n * 5);
      found.push({ x, deep, dots: [-.4, -.2, 0, .2, .4].map(k => ({ y: y + high * k, houses: new Set() })) });
    }
    if (found.length) for (let i = 0; i < count; i += 3) {
      if (all.getUint8(i * STRIDE + 13) !== HOUSE || all.getUint8(i * STRIDE + 11) & (GHOST | DARKEN)) continue;
      const [a, b, c] = [spot(all, i), spot(all, i + 1), spot(all, i + 2)];
      if (a[2] === NOWHERE) continue;
      const area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
      if (area) for (const f of found) {
        const x = f.x - a[0];
        for (const dot of f.dots) {
          const y = dot.y - a[1], v = (x * (c[1] - a[1]) - (c[0] - a[0]) * y) / area, w = ((b[0] - a[0]) * y - x * (b[1] - a[1])) / area;
          if (v >= 0 && w >= 0 && v + w <= 1 && a[2] + (b[2] - a[2]) * v + (c[2] - a[2]) * w < f.deep - 60) dot.houses.add(all.getUint16(i * STRIDE + 20, true));
        }
      }
    }
    const deepest = new Map();
    for (const f of found) if (f.dots.filter(d => d.houses.size).length > 1) for (const d of f.dots) for (const id of d.houses) deepest.set(id, Math.max(deepest.get(id) ?? NOWHERE, f.deep));
    // Kurz offen halten, damit es nicht flackert, wenn jemand an einer Kante entlanggeht
    for (const [id, deep] of deepest) opening.set(id, { open: 0, ...opening.get(id), deep, until: now + 400 });
    for (const [id, h] of opening) {
      h.open = Math.min(Math.max(h.open + (now < h.until ? step : -step), 0), 1);
      if (!h.open && now >= h.until) opening.delete(id);
    }
  }

  /** Liest eine Zeichnung aus der Nachricht ab `at`; liefert, wo es dahinter weitergeht. `through`: Häuser scheinen durch. */
  function load(data, at, through) {
    broad = new DataView(data).getUint16(4, true) || 640;
    const head = new DataView(data), rgb = new Uint8Array(data, 8, 768), glowing = new Uint8Array(data, at, 256), palette = new Uint8Array(1024);
    for (let i = 0; i < 256; i++) palette.set([rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2], glowing[i]], i * 4);
    gl.activeTexture(gl.TEXTURE0 + PALETTE);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 256, 1, gl.RGBA, gl.UNSIGNED_BYTE, palette);
    at += 256;
    const pieces = [];
    let news = head.getUint32(at, true);
    for (at += 4; news--;) {
      const [page, x, y] = new Uint8Array(data, at, 3), width = head.getUint16(at + 4, true), height = head.getUint16(at + 6, true);
      pieces.push({ page, x, y, width, height, pixels: new Uint8Array(data, at + 8, width * height) });
      at += 8 + width * height;
    }
    if (pieces.length) take(pieces);
    const length = head.getUint32(at, true);
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.bufferData(gl.ARRAY_BUFFER, new Uint8Array(data, at + 4, length), gl.STREAM_DRAW);
    count = length / STRIDE;
    const all = new DataView(data, at + 4, length);
    at += 4 + length;
    const parts = [0, 1].map(() => {
      const size = new DataView(data).getUint32(at, true), from = at + 4;
      at = from + (size === 0xffffffff ? 0 : size);
      return size === 0xffffffff ? null : data.slice(from, at);
    });
    space = parts[0].byteLength ? new Float32Array(parts[0]) : null;
    if (space && through) hidden(all); else opening.clear();
    // Durchscheinendes lässt die Tiefe dahinter stehen: in Stücke teilen, die sich gleich verhalten. Nummern über Figuren
    // haben keine Tiefe; wo sie stehen, wird nichts beleuchtet
    runs = [];
    for (let i = 0; i < count; i += 3) {
      const flags = all.getUint8(i * STRIDE + 11), part = all.getUint8(i * STRIDE + 13), last = runs[runs.length - 1], house = part === HOUSE ? opening.get(all.getUint16(i * STRIDE + 20, true)) : undefined;
      const kind = flags & DARKEN ? DARKEN : flags & GHOST || part === FIRE ? GHOST : house ? THIN : 0;
      if (last && last.kind === kind && last.house === house) last.count += 3; else runs.push({ kind, house, from: i, count: 3 });
    }
    if (parts[1]) {
      gl.bindBuffer(gl.ARRAY_BUFFER, walls);
      gl.bufferData(gl.ARRAY_BUFFER, parts[1], gl.STATIC_DRAW);
      corner = parts[1].byteLength / 6;
    }
    return at;
  }

  /** Zeichnet, wie weit die Sonne kommt. */
  function shadows() {
    gl.bindFramebuffer(gl.FRAMEBUFFER, shading);
    gl.viewport(0, 0, SUN_SIDE, SUN_SIDE);
    gl.depthMask(true);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.enable(gl.POLYGON_OFFSET_FILL);
    gl.polygonOffset(1.5, 2);
    know(houses);
    gl.bindVertexArray(city);
    gl.drawArrays(gl.TRIANGLES, 0, corner);
    know(movers);
    gl.bindVertexArray(corners);
    gl.drawArrays(gl.TRIANGLES, 0, count);
    gl.disable(gl.POLYGON_OFFSET_FILL);
    gl.disable(gl.DEPTH_TEST);
  }

  /** Zeichnet in voller Größe `full` mal `high`; `look`: was in den Grafikeinstellungen steht. */
  function draw(full, high, look) {
    const clear = !!space && !(space[11] & THERMAL), lit = look.shadows && !!space, fog = look.fog && clear, wet = look.wet && clear, weather = fog || wet, calm = look.calm && !!space, strong = look.strong && floats;
    const deep = lit || weather || calm, quality = QUALITY[look.quality], less = look.resolution / 100, w = Math.max(Math.round(full * less), 1), h = Math.max(Math.round(high * less), 1), time = performance.now() / 1000 % 3600;
    size(w, h, quality, look.samples, strong);
    gl.disable(gl.BLEND);
    if (lit) shadows();
    const { draw, scene: flat, glow, soft, other } = targets;
    gl.bindFramebuffer(gl.FRAMEBUFFER, draw);
    gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1]);
    gl.viewport(0, 0, w, h);
    gl.clearColor(0, 0, 0, 0);
    gl.depthMask(true);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.useProgram(scene.p);
    gl.uniform1f(scene.at.wide, broad);
    gl.uniform1i(scene.at.solid, 0);
    gl.uniform1i(scene.at.calm, look.calm);
    gl.uniform1f(scene.at.open, 0);
    gl.bindVertexArray(corners);
    // Die Reihenfolge gibt das Spiel vor; die Tiefe merken wir uns nur
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.ALWAYS);
    // Die Deckung sammelt, wie viel vom Bild Schein und Rauch ist
    let house;
    if (deep || opening.size) for (const r of runs) {
      if (r.house !== house) {
        house = r.house;
        gl.uniform1f(scene.at.open, house?.open ?? 0);
        if (house) gl.uniform1f(scene.at.behind, house.deep);
      }
      gl.depthMask(!r.kind);
      gl.blendFuncSeparate(gl.ONE, gl.ONE_MINUS_SRC_ALPHA, r.kind === GHOST ? gl.ONE : gl.ZERO, r.kind === DARKEN ? gl.ONE : gl.ONE_MINUS_SRC_ALPHA);
      gl.drawArrays(gl.TRIANGLES, r.from, r.count);
      if (r.kind !== THIN) continue;
      // Wo das Haus durchscheint, bleibt auch die Tiefe dahinter stehen, damit Licht und Nebel dort stimmen
      gl.colorMask(false, false, false, false);
      gl.depthMask(true);
      gl.uniform1i(scene.at.solid, 1);
      gl.drawArrays(gl.TRIANGLES, r.from, r.count);
      gl.uniform1i(scene.at.solid, 0);
      gl.colorMask(true, true, true, true);
    }
    else gl.drawArrays(gl.TRIANGLES, 0, count);
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    gl.bindVertexArray(none);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, draw);
    [flat, glow].forEach((t, i) => {
      gl.readBuffer(gl.COLOR_ATTACHMENT0 + i);
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, t.f);
      gl.blitFramebuffer(0, 0, w, h, 0, 0, w, h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
    });
    const lamps = deep ? space.subarray(13 + space[12] * 5) : null;
    // Zweimal weich, damit das Körnige der Stichproben verschwindet
    const smooth = (a, b, unit, far) => {
      gl.useProgram(blur.p);
      for (const [from, to, x, y] of [[unit, b, far, 0], [unit + 1, a, 0, far]]) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, to.f);
        gl.uniform1i(blur.at.from, from);
        gl.uniform2f(blur.at.way, x / a.w, y / a.h);
        whole();
      }
    };
    if (deep) {
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, targets.depth.f);
      gl.blitFramebuffer(0, 0, w, h, 0, 0, w, h, gl.DEPTH_BUFFER_BIT, gl.NEAREST);
    }
    if (lit) {
      const { light: near, spare } = targets;
      gl.viewport(0, 0, near.w, near.h);
      gl.bindFramebuffer(gl.FRAMEBUFFER, near.f);
      know(light);
      if (lamps.length) gl.uniform4fv(light.at['lamps[0]'], lamps);
      gl.uniform1i(light.at.count, lamps.length / 8);
      gl.uniform1i(light.at.corners, quality.corners);
      whole();
      smooth(near, spare, LIGHT, .8);
    }
    if (weather) {
      const { air: near, wind } = targets;
      if (wet) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, targets.mask);
        gl.viewport(0, 0, w, h);
        gl.colorMask(false, false, false, true);
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.enable(gl.DEPTH_TEST);
        gl.depthFunc(gl.LEQUAL);
        gl.depthMask(false);
        gl.enable(gl.POLYGON_OFFSET_FILL);
        gl.polygonOffset(-2, -8);
        gl.useProgram(riders.p);
        gl.uniform1f(riders.at.wide, broad);
        gl.bindVertexArray(corners);
        gl.drawArrays(gl.TRIANGLES, 0, count);
        gl.bindVertexArray(none);
        gl.disable(gl.POLYGON_OFFSET_FILL);
        gl.disable(gl.DEPTH_TEST);
        gl.depthMask(true);
        gl.colorMask(true, true, true, true);
      }
      gl.viewport(0, 0, near.w, near.h);
      gl.bindFramebuffer(gl.FRAMEBUFFER, near.f);
      know(air);
      if (lamps.length) gl.uniform4fv(air.at['lamps[0]'], lamps);
      gl.uniform1i(air.at.count, lamps.length / 8);
      gl.uniform1i(air.at.steps, quality.steps);
      gl.uniform1f(air.at.time, time);
      gl.uniform1i(air.at.rain, space[11] & RAIN);
      gl.uniform1i(air.at.fog, fog);
      gl.uniform1i(air.at.wetness, wet);
      gl.uniform1i(air.at.calm, calm);
      whole();
      smooth(near, wind, AIR, calm ? .9 : .6);
    }
    gl.useProgram(blur.p);
    gl.viewport(0, 0, soft.w, soft.h);
    // Der Schein ist auf jedem Bildschirm gleich breit
    const wide = h / 960;
    for (const [from, to, x, y] of [[GLOW, soft, .7, 0], [SOFT, other, 0, .7], [SOFT + 1, soft, 1.6, 0], [SOFT, other, 0, 1.6], [SOFT + 1, soft, .3, 0]]) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, to.f);
      gl.uniform1i(blur.at.from, from);
      gl.uniform2f(blur.at.way, x * wide / soft.w, y * wide / soft.h);
      whole();
    }
    if (strong) {
      gl.useProgram(spread.p);
      const step = (unit, from, to, part) => {
        gl.bindFramebuffer(gl.FRAMEBUFFER, to.f);
        gl.viewport(0, 0, to.w, to.h);
        gl.uniform1i(spread.at.from, unit);
        gl.uniform2f(spread.at.way, 1 / from.w, 1 / from.h);
        gl.uniform1f(spread.at.part, part);
        whole();
      };
      const all = targets.wide;
      all.forEach((to, i) => step(i ? WIDE + i - 1 : SOFT, i ? all[i - 1] : soft, to, 1));
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE);
      for (let i = all.length - 1; i; i--) step(WIDE + i, all[i], all[i - 1], .8);
      gl.disable(gl.BLEND);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, full, high);
    if (deep) know(finish);
    gl.useProgram(finish.p);
    gl.uniform1i(finish.at.lit, lit);
    gl.uniform1i(finish.at.weather, weather);
    gl.uniform1i(finish.at.fog, fog);
    gl.uniform1i(finish.at.strong, strong);
    gl.uniform1i(finish.at.calm, calm);
    gl.uniform1i(finish.at.edge, quality.edge);
    gl.uniform1f(finish.at.time, time);
    gl.uniform1f(finish.at.gamma, look.gamma);
    whole();
    gl.bindVertexArray(null);
  }
  return { load, draw };
}
