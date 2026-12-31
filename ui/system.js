// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Unser Menü auf Esc: Grafik und Cheats, dazu im Pausenmenü der Neustart. Im Einsatz steht es unter dem Pausenmenü des Spiels, sonst für sich allein.
const System = (() => {
  const { invoke } = window.__TAURI__.core;
  const box = document.getElementById('system'), game = document.getElementById('game'), quit = document.getElementById('quit'), state = document.getElementById('stock'), replay = document.getElementById('replay');
  const [store, fetch, note] = ['quicksave', 'quickload', 'quicknote'].map(id => document.getElementById(id));
  let open = false, paused = false, stock = null, tell = () => {}, resume = () => {};

  const cheat = what => tell({ cheat: what });

  function show() {
    box.hidden = !open && !paused;
    document.getElementById('again').hidden = !paused;
    box.classList.toggle('alone', !paused);
    if (box.hidden) { sure(false); again(false); }
  }
  function choose(tab) {
    for (const b of box.querySelectorAll('[role=tab]')) b.ariaSelected = b.dataset.tab === tab;
    for (const p of box.querySelectorAll('.panel')) p.hidden = p.id !== tab;
  }
  for (const b of box.querySelectorAll('[role=tab]')) b.onclick = () => choose(b.dataset.tab);

  function sure(on) {
    quit.dataset.sure = on ? 1 : '';
    quit.textContent = tr(on ? 'Ohne Speichern beenden?' : 'Spiel beenden');
  }
  quit.onclick = () => { if (quit.dataset.sure) invoke('quit'); else sure(true); };
  // Was den Einsatz betrifft, sieht man erst, wenn er weiterläuft
  for (const b of box.querySelectorAll('[data-mission]')) b.onclick = () => { cheat(b.dataset.mission); resume(); };
  function again(on) {
    replay.dataset.sure = on ? 1 : '';
    replay.textContent = tr(on ? 'Wirklich von vorn?' : 'Mission neu starten');
  }
  replay.onclick = () => { if (replay.dataset.sure) { cheat('restart'); resume(); } again(!replay.dataset.sure); };

  // Schnellspeichern: ein eigener Stand mitten im Einsatz, neben denen des Spiels
  let saved = null, fading = 0;
  const NOTES = [, 'Schnell gespeichert', 'Schnellspielstand geladen', 'Schnell speichern geht nur im laufenden Einsatz', 'Es gibt keinen passenden Schnellspielstand', 'Der Schnellspielstand ließ sich nicht schreiben', 'Im Ein-Leben-Spiel gibt es kein Schnellspeichern'];
  /** Wann zuletzt gespeichert wurde, für alle Knöpfe zum Laden. */
  async function known() {
    const time = await invoke('quick');
    saved = time && new Date(time).toLocaleString(language, { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });
    fetch.disabled = !saved;
    fetch.title = saved ?? '';
  }
  /** Gespeichert wird, sobald der Einsatz weiterläuft; geladen sofort. */
  function ask(save) { tell({ quick: save }); if (save && paused) resume(); }
  store.onclick = () => ask(true);
  fetch.onclick = () => ask(false);
  /** Was daraus wurde. */
  function quick(outcome) {
    note.textContent = tr(NOTES[outcome]);
    note.className = outcome > 2 ? 'bad on' : 'on';
    clearTimeout(fading);
    fading = setTimeout(() => { note.className = ''; }, outcome > 2 ? 3500 : 1800);
    known();
  }
  document.getElementById('resume').onclick = () => toggle(false);
  for (const b of box.querySelectorAll('[data-cheat]')) b.onclick = () => { for (let i = 0; i < +(b.dataset.times ?? 1); i++) cheat(b.dataset.cheat); };
  const switches = [...box.querySelectorAll('[data-switch]')];
  for (const s of switches) s.onchange = () => cheat({ [s.dataset.switch]: s.checked });

  /** Geld und Stand der Forschung, damit man sieht, was ein Cheat bewirkt. */
  function money(now) {
    if (!now || JSON.stringify(now) === JSON.stringify(stock)) return;
    stock = now;
    const part = v => v === null ? '–' : `${v} %`;
    const facts = [['Geld', now.credits.toLocaleString(language)], ['Forscher', now.scientists], ['Waffe', part(now.weapon)], ['Körperteil', part(now.body)]];
    state.replaceChildren(...facts.flatMap(([name, value]) => [Object.assign(document.createElement('dt'), { textContent: tr(name) }), Object.assign(document.createElement('dd'), { textContent: value })]));
    document.getElementById('idle').hidden = now.weapon !== null || now.body !== null;
  }
  function toggle(on = !open) { open = on; show(); }
  function reset(send, end) {
    known();
    note.className = '';
    if (send) { tell = send; resume = end; choose('graphics'); }
    open = paused = false;
    stock = null;
    for (const s of switches) s.checked = false;
    show();
  }
  choose('graphics');
  return { toggle, reset, money, ask, quick, get saved() { return saved; }, graphics() { choose('graphics'); toggle(true); }, pause(on) { if (on !== paused) { paused = on; if (on) open = false; show(); } }, get open() { return open; } };
})();
