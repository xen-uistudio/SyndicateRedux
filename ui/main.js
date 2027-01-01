// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
const { invoke } = window.__TAURI__.core;
const $ = id => document.getElementById(id);
const LANGUAGES = { ENG: 'English', GER: 'Deutsch', FRE: 'Français', ITA: 'Italiano', SPA: 'Español', SWE: 'Svenska' };
const CONTROLS = {
  agents: { agent1: 'Agent 1', agent2: 'Agent 2', agent3: 'Agent 3', agent4: 'Agent 4', next: 'Nächster Agent', crowd: 'Menü der Überzeugten', weapon1: 'Waffe 1', weapon2: 'Waffe 2', weapon3: 'Waffe 3', weapon4: 'Waffe 4', weapon5: 'Waffe 5', weapon6: 'Waffe 6', drop: 'Waffe ablegen', destruct: 'Selbstzerstörung' },
  view: { menu: 'Menü und Pause', up: 'Nach oben', down: 'Nach unten', left: 'Nach links', right: 'Nach rechts', turnLeft: 'Links drehen', turnRight: 'Rechts drehen', tiltUp: 'Steiler', tiltDown: 'Flacher', near: 'Näher', far: 'Weiter weg', through: 'Gebäude durchsichtig', scan: 'Suchimpuls', quicksave: 'Schnell speichern', quickload: 'Schnell laden', restart: 'Mission neu beginnen' },
};
const FIXED_KEYS = [['Linke Maustaste', 'gehen, auswählen'], ['Rechte Maustaste', 'schießen'], ['Mausrad', 'näher und weiter'], ['F11', 'Vollbild'], ['Strg + Klick auf Nummer', 'in die Gruppe'], ['Klick auf Überzeugte', 'einzeln steuern, mit Strg mehrere'], ['Rechtsklick auf Waffe', 'die ganze Gruppe zieht sie oder steckt sie weg'], ['Ziffernblock', '7 und 1 Sounds, 9 und 3 Musik']];
const NAMES = { ArrowLeft: '←', ArrowRight: '→', ArrowUp: '↑', ArrowDown: '↓', Escape: 'Esc', Delete: 'Entf', Insert: 'Einfg', PageUp: 'Bild auf', PageDown: 'Bild ab', Home: 'Pos1', End: 'Ende', Space: 'Leertaste', Enter: 'Eingabe', Backspace: 'Rücktaste',
  ShiftLeft: 'Umschalt links', ShiftRight: 'Umschalt rechts', ControlLeft: 'Strg links', ControlRight: 'Strg rechts', AltLeft: 'Alt links', AltRight: 'Alt rechts', CapsLock: 'Feststelltaste' };
let layout = null, waiting = null;
navigator.keyboard?.getLayoutMap?.().then(m => { layout = m; if (settings) keyboard(); }).catch(() => {});
const nameOf = key => NAMES[key] ? tr(NAMES[key]) : key.replace(/^Key|^Digit/, '').replace(/^Numpad/, 'Num ').replace(/^[A-Z][a-z]+.*/, k => k.startsWith('Num ') ? k : layout?.get(key)?.toUpperCase() ?? k);
let settings = null;
// Was Niedrig, Mittel und Hoch auf einmal einstellen
const PRESETS = [
  { antialias: 0, resolution: 70, quality: 0, shadows: true, wet: false, weather: true, strong_light: false, calm: false },
  { antialias: 2, resolution: 100, quality: 1, shadows: true, wet: true, weather: true, strong_light: true, calm: true },
  { antialias: 4, resolution: 100, quality: 2, shadows: true, wet: true, weather: true, strong_light: true, calm: true },
];

function fail(e) { $('error').textContent = String(e); }
async function call(name, args) {
  $('error').textContent = '';
  try { show(await invoke(name, args)); } catch (e) { fail(e); }
}
function make(tag, props = {}, ...children) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
}

function show(v) {
  const ok = v.problem === null;
  settings = v.settings;
  speak(settings.language);
  for (const b of $('language').children) b.ariaChecked = b.dataset.code === settings.language;
  const ready = ok && v.ready;
  $('headline').textContent = tr(ready ? 'Bereit zum Einsatz' : ok ? 'Spiel gefunden' : 'Spieldaten fehlen noch');
  $('status').textContent = v.problem ?? (ready ? v.hint ?? tr('Der Originalcode von 1996 läuft direkt in diesem Fenster.') : `${tr('Der Launcher kopiert die Spieldaten einmal in seinen eigenen Ordner, knapp 1 GB. Dein Original bleibt unverändert.')} ${v.hint ?? ''}`);
  $('status').title = ok && !ready ? v.place : '';
  $('play').hidden = ok && !ready;
  $('import').hidden = $('leave').hidden = !ok || ready;
  $('place').value = +v.beside;
  $('path').textContent = v.folder ?? tr('Noch kein Ordner gewählt');
  $('play').disabled = !ready;
  $('game_language').replaceChildren(new Option(tr('Wie die Oberfläche'), ''), ...v.languages.map(l => new Option(LANGUAGES[l], l)));
  $('game_language').value = settings.game_language;
  // Im Pausenmenü steckt die Karte Grafik nicht in den Einstellungen
  for (const e of document.querySelectorAll('#settings input, #graphics input')) {
    if (e.type === 'checkbox') e.checked = settings[e.id]; else { e.value = settings[e.id]; label(e); }
  }
  for (const id of ['frames', 'quality', 'antialias']) for (const b of $(id).children) b.ariaChecked = +b.dataset.value === settings[id];
  for (const b of $('preset').children) b.ariaChecked = Object.entries(PRESETS[b.dataset.value]).every(([k, v]) => settings[k] === v);
  $('cards').hidden = !v.cards.length;
  $('saving').replaceChildren(...v.cards.map((name, i) => new Option(i ? `${name} (${tr('sparsam')})` : name, i)));
  $('saving').value = +settings.saving;
  $('restart').hidden = !v.restart;
  // Die Engine zeichnet immer in der Auflösung des Fensters
  $('double').disabled = settings.engine;
  $('hints').disabled = !settings.modern_hud;
  for (const e of [...['shadows', 'wide', 'weather', 'wet', 'strong_light', 'calm', 'through', 'resolution'].map($), ...document.querySelectorAll('#preset button, #quality button, #antialias button')]) e.disabled = !settings.engine;
  document.querySelector('#controls dl').replaceChildren(...FIXED_KEYS.flatMap(([key, text]) => [make('dt', { textContent: tr(key) }), make('dd', { textContent: tr(text) })]));
  keyboard();
  Game.tune(settings);
}
const change = part => call('set', { settings: { ...settings, ...part } });

// --- Tastenbelegung ---
const keyFor = action => settings.keys[action] ?? Game.ACTIONS[action][0];
function keyboard() {
  for (const list of document.querySelectorAll('[data-keys]')) list.replaceChildren(...Object.entries(CONTROLS[list.dataset.keys]).map(([action, text]) => {
    const own = action === waiting;
    const b = make('button', { textContent: own ? tr('Taste drücken …') : nameOf(keyFor(action)), className: own ? 'waiting' : settings.keys[action] ? 'changed' : '' });
    b.onclick = e => { e.stopPropagation(); waiting = own ? null : action; keyboard(); };
    return make('label', { className: 'row' }, make('span', { textContent: tr(text) }), b);
  }));
}
function assign(action, key) {
  const keys = { ...settings.keys }, old = keyFor(action);
  const put = (a, k) => { if (k === Game.ACTIONS[a][0]) delete keys[a]; else keys[a] = k; };
  // Gehört die Taste schon einer anderen Aktion, tauschen die beiden
  const other = Object.keys(Game.ACTIONS).find(a => a !== action && keyFor(a) === key);
  if (other) put(other, old);
  put(action, key);
  change({ keys });
}
addEventListener('keydown', e => {
  if (!waiting) return;
  e.preventDefault();
  e.stopImmediatePropagation();
  const key = Game.nameOf(e), action = waiting;
  if (!(key in Game.KEYS) || key === 'F11') return;
  waiting = null;
  // Esc bricht ab, außer für das Menü
  if (key === 'Escape' && action !== 'menu') keyboard(); else assign(action, key);
}, true);
addEventListener('click', () => { if (waiting) { waiting = null; keyboard(); } });
$('defaults').onclick = () => change({ keys: {} });

function label(e) {
  e.previousElementSibling.textContent = ['volume', 'brightness', 'resolution'].includes(e.id) ? `${e.value} %` : e.value;
  e.style.setProperty('--part', `${(e.value - e.min) * 100 / (e.max - e.min)}%`);
}

for (const e of document.querySelectorAll('#settings input, #settings select')) {
  if (e.type === 'range') e.oninput = () => label(e);
  if (e.id === 'saving') e.onchange = () => change({ saving: e.value === '1' });
  else e.onchange = () => change({ [e.id]: e.type === 'checkbox' ? e.checked : e.type === 'range' ? +e.value : e.value });
}
for (const b of $('language').children) b.onclick = () => change({ language: b.dataset.code });
for (const id of ['frames', 'quality', 'antialias']) for (const b of $(id).children) b.onclick = () => change({ [id]: +b.dataset.value });
for (const b of $('preset').children) b.onclick = () => change(PRESETS[b.dataset.value]);
$('restart').onclick = () => invoke('restart');
for (const tab of document.querySelectorAll('nav button')) tab.onclick = () => {
  document.body.dataset.page = tab.dataset.page;
  for (const t of document.querySelectorAll('nav button')) t.ariaSelected = t === tab;
  for (const s of document.querySelectorAll('main section')) s.hidden = s.id !== tab.dataset.page;
};
$('choose').onclick = () => call('choose');
/** Kopiert oder zieht um; solange ist alles andere gesperrt. */
async function work(text, name, args) {
  const all = [...document.querySelectorAll('main button, main select, main input, nav button, #language button')].filter(e => !e.disabled);
  for (const e of all) e.disabled = true;
  progress(0);
  $('progress').hidden = false;
  $('headline').textContent = tr(text);
  for (const id of ['play', 'import', 'leave']) $(id).hidden = true;
  await call(name, args);
  const error = $('error').textContent;
  $('progress').hidden = true;
  for (const e of all) e.disabled = false;
  await call('load');
  $('error').textContent ||= error;
}
function progress(part) { $('progress').ariaValueNow = part; $('progress').firstChild.style.width = `${part}%`; }
window.__TAURI__.event.listen('progress', e => progress(e.payload));
$('import').onclick = () => work('Spieldaten werden kopiert', 'import');
$('leave').onclick = () => call('leave');
$('place').onchange = () => work('Daten ziehen um', 'set_place', { beside: $('place').value === '1' });
$('play').onclick = async () => {
  $('error').textContent = '';
  try { show(await Game.play(settings)); } catch (e) { fail(e); }
};
call('load');
