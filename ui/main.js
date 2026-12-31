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
  $('headline').textContent = tr(ok ? 'Bereit zum Einsatz' : 'Spieldaten fehlen noch');
  $('status').textContent = v.problem ?? v.hint ?? tr('Der Originalcode von 1996 läuft direkt in diesem Fenster.');
  $('path').textContent = v.folder ?? tr('Noch kein Ordner gewählt');
  $('play').disabled = !ok;
  $('game_language').replaceChildren(new Option(tr('Wie die Oberfläche'), ''), ...v.languages.map(l => new Option(LANGUAGES[l], l)));
  $('game_language').value = settings.game_language;
  // Im Pausenmenü steckt die Karte Grafik nicht in den Einstellungen
  for (const e of document.querySelectorAll('#settings input, #graphics input')) {
    if (e.type === 'checkbox') e.checked = settings[e.id]; else { e.value = settings[e.id]; label(e); }
  }
  for (const id of ['frames', 'quality']) for (const b of $(id).children) b.ariaChecked = +b.dataset.value === settings[id];
  $('cards').hidden = !v.cards.length;
  $('saving').replaceChildren(...v.cards.map((name, i) => new Option(i ? `${name} (${tr('sparsam')})` : name, i)));
  $('saving').value = +settings.saving;
  $('restart').hidden = !v.restart;
  // Die Engine zeichnet immer in der Auflösung des Fensters
  $('double').disabled = settings.engine;
  for (const e of [$('shadows'), $('wide'), $('weather'), $('through'), ...$('quality').children]) e.disabled = !settings.engine;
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
  e.previousElementSibling.textContent = ['volume', 'brightness'].includes(e.id) ? `${e.value} %` : e.value;
  e.style.setProperty('--part', `${(e.value - e.min) * 100 / (e.max - e.min)}%`);
}

for (const e of document.querySelectorAll('#settings input, #settings select')) {
  if (e.type === 'range') e.oninput = () => label(e);
  if (e.id === 'saving') e.onchange = () => change({ saving: e.value === '1' });
  else e.onchange = () => change({ [e.id]: e.type === 'checkbox' ? e.checked : e.type === 'range' ? +e.value : e.value });
}
for (const b of $('language').children) b.onclick = () => change({ language: b.dataset.code });
for (const id of ['frames', 'quality']) for (const b of $(id).children) b.onclick = () => change({ [id]: +b.dataset.value });
$('restart').onclick = () => invoke('restart');
for (const tab of document.querySelectorAll('nav button')) tab.onclick = () => {
  document.body.dataset.page = tab.dataset.page;
  for (const t of document.querySelectorAll('nav button')) t.ariaSelected = t === tab;
  for (const s of document.querySelectorAll('main section')) s.hidden = s.id !== tab.dataset.page;
};
$('choose').onclick = () => call('choose');
$('play').onclick = async () => {
  $('error').textContent = '';
  try { show(await Game.play(settings)); } catch (e) { fail(e); }
};
call('load');
