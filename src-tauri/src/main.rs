// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Syndicate Redux: Syndicate Wars (1996) auf heutigen Rechnern: ein Launcher (Tauri), der das originale Programm im
//! nachgebildeten PC aus `swcore` ausführt und sein Bild im selben Fenster zeigt.
#![windows_subsystem = "windows"]

mod find;
mod game;
mod graphics;
mod lang;
mod place;
mod settings;
mod sound;
mod stage;

use game::{Event, Shared};
use lang::tr;
use place::Places;
use serde::Serialize;
use settings::Settings;
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex}};
use swcore::files::{Disc, Drives};
use tauri::{ipc::Response, AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};

/// `saving`: Mit welcher Grafikkarte das Fenster läuft; `cards`: was der Rechner hat.
struct App { settings: Mutex<Settings>, game: Arc<Shared>, saving: bool, cards: Vec<String>, places: Places }

#[derive(Serialize)]
struct View {
    settings: Settings,
    /// Der Ordner mit MAIN.EXE oder was fehlt.
    folder: Option<String>,
    problem: Option<String>,
    /// Hinweis, der das Spielen nicht verhindert.
    hint: Option<String>,
    languages: Vec<&'static str>,
    /// Schnelle und sparsame Grafikkarte; leer, wenn es nichts zu wählen gibt.
    cards: Vec<String>,
    /// Die Spieldaten liegen bei uns oder sollen bleiben, wo sie sind: Es kann losgehen.
    ready: bool,
    /// Unsere Daten liegen neben dem Programm, und in welchem Ordner.
    beside: bool,
    place: String,
    /// Die gewählte Grafikkarte gilt erst nach einem Neustart.
    restart: bool,
}

fn places(app: &AppHandle) -> Places {
    // zum Prüfen, ohne die echten Daten anzufassen
    if let Some(p) = std::env::var_os("SW_DATA") { return Places::new(p.into(), true); }
    let user = app.path().app_local_data_dir().unwrap_or_else(|_| PathBuf::from("."));
    move_in(&user);
    let places = Places::new(user, false);
    places.adopt();
    places
}
/// Der Ordner mit unseren Daten.
fn data(app: &AppHandle) -> PathBuf { app.state::<App>().places.home() }

/// Bis zum 30.12.2026 hieß das Projekt SyndicateWars: Spielstände und Einstellungen aus dessen Ordner ziehen um, wenn sie hier fehlen.
fn move_in(new: &Path) {
    let old = new.with_file_name("syndicatewars.launcher");
    if !old.is_dir() || std::fs::create_dir_all(new).is_err() { return; }
    for name in ["spielstand", settings::FILE] {
        if !old.join(name).exists() || new.join(name).exists() { continue; }
        // etwa weil die alte Fassung noch läuft; der nächste Start versucht es wieder
        if std::fs::rename(old.join(name), new.join(name)).is_err() { return; }
    }
}

fn view(app: &AppHandle) -> View {
    let settings = app.state::<App>().settings.lock().unwrap().clone();
    let (cards, saving) = { let a = app.state::<App>(); (a.cards.clone(), a.saving) };
    let restart = !cards.is_empty() && settings.saving != saving;
    let (home, beside) = (data(app), app.state::<App>().places.beside());
    let ready = settings.external || Path::new(&settings.folder) == home.join(place::GAME);
    let mut v = View { ready, beside, place: home.display().to_string(), folder: None, problem: None, hint: None, languages: vec![], settings, cards, restart };
    let folder = Path::new(&v.settings.folder);
    if v.settings.folder.is_empty() {
        v.problem = Some(tr("Wähle den Ordner, in dem Syndicate Wars von GOG installiert ist.").into());
    } else if !find::is_game(folder) {
        v.problem = Some(tr("Hier liegt keine passende Fassung von Syndicate Wars.").into());
        v.folder = Some(v.settings.folder.clone());
    } else {
        v.folder = Some(v.settings.folder.clone());
        let disc = find::disc(folder).and_then(|p| Disc::open(&p).ok());
        if disc.is_none() { v.hint = Some(tr("Das CD-Abbild game.gog fehlt: Das Spiel läuft, aber ohne Musik.").into()) }
        v.languages = Drives::new(folder, folder, disc).languages();
    }
    v
}

fn keep(app: &AppHandle) {
    app.state::<App>().settings.lock().unwrap().save(&data(app));
}

#[tauri::command]
async fn load(app: AppHandle) -> View { view(&app) }

/// Übernimmt die Einstellungen aus der Oberfläche; Ordner und Fenstergröße bleiben unsere Sache.
#[tauri::command]
async fn set(app: AppHandle, settings: Settings) -> View {
    {
        let state = app.state::<App>();
        let mut s = state.settings.lock().unwrap();
        *s = Settings { folder: s.folder.clone(), external: s.external, width: s.width, height: s.height, ..settings }.checked();
        lang::choose(&s.language);
        state.game.volume(s.volume);
        state.game.quality(&s);
    }
    keep(&app);
    view(&app)
}

#[tauri::command]
async fn choose(app: AppHandle, window: WebviewWindow) -> Result<View, String> {
    let picked = rfd::AsyncFileDialog::new().set_parent(&window).set_title(tr("Ordner von Syndicate Wars wählen")).pick_folder().await;
    if let Some(p) = picked {
        let folder = find::inside(p.path()).ok_or(tr("In diesem Ordner liegt keine passende Fassung von Syndicate Wars."))?;
        {
            let state = app.state::<App>();
            let mut s = state.settings.lock().unwrap();
            (s.folder, s.external) = (folder.display().to_string(), false);
        }
        keep(&app);
    }
    Ok(view(&app))
}

/// Kopieren oder Umzug, nie beides zugleich und nicht, solange gespielt wird.
static BUSY: Mutex<()> = Mutex::new(());

/// Arbeitet im Hintergrund an unseren Daten und meldet der Oberfläche den Fortschritt in Prozent.
async fn work(app: AppHandle, job: impl FnOnce(&App, place::Tell) -> Result<(), String> + Send + 'static) -> Result<View, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _only = BUSY.try_lock().map_err(|_| tr("Bitte warte, bis das Kopieren fertig ist.").to_string())?;
        let state = app.state::<App>();
        if state.game.playing() { return Err(tr("Bitte beende zuerst das Spiel.").into()); }
        let mut last = u64::MAX;
        job(&state, &mut |done, total| {
            let now = done * 100 / total.max(1);
            if now != last { let _ = app.emit("progress", now); }
            last = now;
        })?;
        keep(&app);
        Ok(view(&app))
    }).await.map_err(|e| e.to_string())?
}

/// Kopiert die gefundenen Spieldaten zu uns.
#[tauri::command]
async fn import(app: AppHandle) -> Result<View, String> {
    work(app, |state, tell| {
        let folder = state.settings.lock().unwrap().folder.clone();
        let to = place::import(Path::new(&folder), &state.places.home(), tell)?;
        let mut s = state.settings.lock().unwrap();
        (s.folder, s.external) = (to.display().to_string(), false);
        Ok(())
    }).await
}

/// Benutzt die Spieldaten dort, wo sie liegen.
#[tauri::command]
async fn leave(app: AppHandle) -> View {
    app.state::<App>().settings.lock().unwrap().external = true;
    keep(&app);
    view(&app)
}

/// Wählt den Ort für unsere Daten; was schon da ist, zieht mit um.
#[tauri::command]
async fn set_place(app: AppHandle, beside: bool) -> Result<View, String> {
    work(app, move |state, tell| {
        let old = state.places.home().join(place::GAME);
        let end = state.places.choose(beside, tell);
        // auch nach einem halben Umzug: dort weiterlesen, wo die Spieldaten jetzt sind
        let new = state.places.home().join(place::GAME);
        let mut s = state.settings.lock().unwrap();
        if Path::new(&s.folder) == old && find::is_game(&new) { s.folder = new.display().to_string(); }
        end
    }).await
}

/// Spielt, bis das Spiel endet.
#[tauri::command]
async fn play(app: AppHandle) -> Result<View, String> {
    drop(BUSY.try_lock().map_err(|_| tr("Bitte warte, bis das Kopieren fertig ist."))?);
    let (settings, shared) = { let s = app.state::<App>(); let c = s.settings.lock().unwrap().clone(); (c, s.game.clone()) };
    let folder = data(&app);
    tauri::async_runtime::spawn_blocking(move || game::play(&settings, &folder, shared)).await.map_err(|e| e.to_string())??;
    Ok(view(&app))
}

/// Wartet auf ein neueres Bild als `after`; siehe `Shared::frame`.
#[tauri::command]
async fn frame(state: State<'_, App>, after: u32, width: u32) -> Result<Response, String> {
    let game = state.game.clone();
    tauri::async_runtime::spawn_blocking(move || game.frame(after, width)).await.map(Response::new).map_err(|e| e.to_string())
}

/// Namen und Symbole der Waffen für die Anzeige.
#[tauri::command]
fn weapons(state: State<App>) -> Vec<swcore::hud::Weapon> { state.game.weapons() }
#[tauri::command]
fn catalog(state: State<App>) -> swcore::desk::Catalog { state.game.catalog() }

/// Eine Datei aus den Filmen der Ausrüstung; `file` sucht nur in deren Ordnern, ein Pfad als Name findet nichts.
#[tauri::command]
fn film(state: State<App>, name: String) -> Result<Response, String> {
    let folder = state.settings.lock().unwrap().folder.clone();
    find::film(Path::new(&folder), &name).map(Response::new).ok_or(name)
}

#[tauri::command]
fn input(state: State<App>, events: Vec<Event>) { state.game.input(events) }

/// Wann schnell gespeichert wurde, in Millisekunden seit 1970; `None`: noch nie.
#[tauri::command]
fn quick(app: AppHandle) -> Option<u64> {
    let time = std::fs::metadata(data(&app).join(game::QUICK)).and_then(|m| m.modified()).ok()?;
    time.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_millis() as u64)
}

#[tauri::command]
fn pause(state: State<App>, on: bool) { state.game.pause(on) }

/// Beendet das laufende Spiel; der Launcher bleibt offen.
#[tauri::command]
fn quit(state: State<App>) { state.game.stop() }

#[tauri::command]
fn fullscreen(window: WebviewWindow, on: Option<bool>) {
    let now = window.is_fullscreen().unwrap_or(false);
    let _ = window.set_fullscreen(on.unwrap_or(!now));
}

/// Startet den Launcher neu, damit er die gewählte Grafikkarte nimmt.
#[tauri::command]
fn restart(app: AppHandle) {
    app.state::<App>().game.stop();
    keep(&app);
    app.restart();
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle();
            let places = places(handle);
            let home = places.home();
            let mut s = Settings::load(&home);
            lang::choose(&s.language);
            s.language = lang::code().into();
            let own = home.join(place::GAME);
            let known = find::is_game(Path::new(&s.folder));
            if find::is_game(&own) && !(known && s.external) { (s.folder, s.external) = (own.display().to_string(), false); }
            else if !known { s.external = false; if let Some(p) = find::installed() { s.folder = p.display().to_string() } }
            let window = graphics::window(handle, s.saving)?;
            if s.width >= 720 && s.height >= 540 { let _ = window.set_size(tauri::PhysicalSize::new(s.width, s.height)); }
            app.manage(App { places, game: Arc::new(Shared::new(s.volume)), saving: s.saving, cards: graphics::cards(), settings: Mutex::new(s) });
            window.show()?;
            Ok(())
        })
        .on_window_event(|window, event| if let WindowEvent::CloseRequested { .. } = event {
            let app = window.app_handle();
            let usual = !window.is_fullscreen().unwrap_or(false) && !window.is_maximized().unwrap_or(false);
            if let (true, Ok(size)) = (usual, window.inner_size()) {
                let state = app.state::<App>();
                let mut s = state.settings.lock().unwrap();
                (s.width, s.height) = (size.width, size.height);
            }
            keep(app);
            app.state::<App>().game.stop();
        })
        .invoke_handler(tauri::generate_handler![load, set, choose, import, leave, set_place, play, frame, weapons, catalog, film, input, quick, pause, fullscreen, quit, restart])
        .run(tauri::generate_context!())
        .expect("Der Launcher lässt sich nicht öffnen");
}
