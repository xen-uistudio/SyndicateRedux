// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Zwischenbilder im Einsatz: Mehrere Zeichner malen gleichzeitig, ein weiterer Thread zeigt ihre Bilder zur rechten Zeit.
//! Das Spieltempo hängt daran nicht: Kommt ein Rechner nicht mit, fehlen Bilder und nicht Spielschritte.

use crate::game::{Drawing, Shared, Shot};
use std::{collections::BTreeMap, sync::{atomic::{AtomicU32, AtomicBool, Ordering::Relaxed}, mpsc::{channel, Receiver, Sender}, Arc, Condvar, Mutex}, time::{Duration, Instant}};
use swcore::{paint::{Painter, Scene}, record::Store};

/// Wie ein Bild entsteht: vom Spiel gemalt, einfach oder doppelt so groß, oder aufgeschrieben für die Grafikkarte.
#[derive(Clone, Copy, PartialEq)]
pub enum Style { Usual, Double, Engine }

/// Ein Spielschritt und welche Bilder daraus werden.
struct Job { scene: Scene, shot: Shot, frames: Vec<Order>, epoch: u32, delay: Duration }
struct Order { due: Instant, part: f32, painter: usize, style: Style }

struct Queue { frames: Mutex<BTreeMap<Instant, Shot>>, filled: Condvar, epoch: AtomicU32, over: AtomicBool, delay: AtomicU32 }

/// Länger als so viele Mikrosekunden warten wir nicht auf ein Bild.
const LONGEST: u32 = 60_000;
impl Queue {
    /// Ein Bild war so lange nach seiner Zeit fertig. Alle Bilder gehen um so viel später auf den Schirm, dass sie gleichmäßig kommen.
    fn late(&self, by: Duration) { self.delay.fetch_max(by.as_micros().min(LONGEST as u128) as u32, Relaxed); }
    /// Die Verzögerung für den nächsten Spielschritt; mit der Zeit geht sie wieder zurück.
    fn wait(&self) -> Duration {
        let now = self.delay.load(Relaxed);
        self.delay.fetch_sub(now / 64, Relaxed);
        Duration::from_micros(now as u64)
    }
}

pub struct Stage { painters: Vec<Sender<Arc<Job>>>, queue: Arc<Queue>, next: Instant, turn: usize, busy: bool }

impl Stage {
    pub fn new(shared: Arc<Shared>) -> Stage {
        let queue = Arc::new(Queue { frames: Mutex::default(), filled: Condvar::new(), epoch: AtomicU32::new(0), over: AtomicBool::new(false), delay: AtomicU32::new(0) });
        let count = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(2).clamp(1, 4);
        let store = Arc::new(Store::default());
        let painters = (0..count).filter_map(|i| {
            let (send, jobs) = channel();
            let (queue, store) = (queue.clone(), store.clone());
            std::thread::Builder::new().name(format!("Zeichner {i}")).stack_size(8 << 20).spawn(move || paint(i, jobs, &queue, store)).ok().map(|_| send)
        }).collect();
        let q = queue.clone();
        let _ = std::thread::Builder::new().name("Bilder".into()).spawn(move || show(&q, &shared));
        Stage { painters, queue, next: Instant::now(), turn: 0, busy: false }
    }

    /// Verteilt einen Spielschritt, der ab `from` zu sehen ist. `false`: Das Bild des Spiels soll selbst gezeigt werden; Hinweise gibt es darauf nicht.
    pub fn play(&mut self, scene: Scene, shot: Shot, from: Instant, rate: u32, style: Style, hints: bool) -> bool {
        let step = Duration::from_secs_f64(scene.step / 1000.0);
        // „Original“ zeigt je Schritt genau ein Bild
        let period = if rate == 0 { step } else { Duration::from_secs(1) / rate };
        let wanted = (rate > 0 || style != Style::Usual || hints) && !self.painters.is_empty();
        let mut frames = vec![];
        if wanted {
            if rate == 0 || self.next + step < from || self.next > from + step * 2 { self.next = from; }
            while self.next < from + step {
                let part = self.next.saturating_duration_since(from).as_secs_f32() / step.as_secs_f32();
                frames.push(Order { due: self.next.max(from), part, painter: self.turn % self.painters.len(), style });
                self.turn += 1;
                self.next += period;
            }
        }
        if wanted != std::mem::replace(&mut self.busy, wanted) { self.clear(); }
        self.busy = wanted;
        let job = Arc::new(Job { scene, shot, frames, epoch: self.queue.epoch.load(Relaxed), delay: self.queue.wait() });
        // Auch ohne Auftrag muss jeder Zeichner jeden Schritt kennen
        for p in &self.painters { let _ = p.send(job.clone()); }
        wanted
    }
    /// Das Spiel zeigt wieder selbst etwas: Pause, Menü oder Ende.
    pub fn clear(&mut self) {
        self.busy = false;
        self.queue.epoch.fetch_add(1, Relaxed);
        self.queue.frames.lock().unwrap().clear();
    }
}
impl Drop for Stage {
    fn drop(&mut self) { self.queue.over.store(true, Relaxed); self.queue.filled.notify_all(); }
}

fn paint(me: usize, jobs: Receiver<Arc<Job>>, queue: &Queue, store: Arc<Store>) {
    let mut painter = Painter::new();
    let mut waiting = jobs.recv().ok();
    while let Some(job) = waiting.take() {
        painter.follow(&job.scene);
        waiting = jobs.try_recv().ok();
        if waiting.is_none() {
            for (i, order) in job.frames.iter().filter(|o| o.painter == me).enumerate() {
                if queue.epoch.load(Relaxed) != job.epoch { break; }
                // Zu spät für dieses Bild; eines je Schritt gibt es trotzdem
                if i > 0 && order.due + job.delay < Instant::now() { continue; }
                let large = order.style == Style::Double;
                let shot = if order.style == Style::Engine {
                    // Das Bild des Spiels wäre leer; lieber bleibt das letzte stehen
                    let Some((vertices, space)) = painter.record(&job.scene, order.part, &store) else { continue };
                    let hints = painter.hints(job.scene.width);
                    Shot { width: job.scene.width as u16, pixels: vec![], hints, drawing: Some(Arc::new(Drawing { vertices, space, glowing: job.scene.glowing.clone(), store: store.clone() })), ..job.shot.clone() }
                } else {
                    painter.paint(&job.scene, order.part, large).map(|pixels| Shot { width: if large { 1280 } else { 640 }, height: if large { 960 } else { 480 }, pixels, hints: painter.hints(640), ..job.shot.clone() }).unwrap_or_else(|| job.shot.clone())
                };
                queue.late(Instant::now().saturating_duration_since(order.due));
                let mut frames = queue.frames.lock().unwrap();
                if queue.epoch.load(Relaxed) == job.epoch { frames.insert(order.due + job.delay, shot); queue.filled.notify_all(); }
            }
            waiting = jobs.recv().ok();
        }
    }
}

fn show(queue: &Queue, shared: &Shared) {
    let mut last = Instant::now();
    while !queue.over.load(Relaxed) {
        let mut frames = queue.frames.lock().unwrap();
        let now = Instant::now();
        match frames.keys().next().copied() {
            None => { drop(queue.filled.wait_timeout(frames, Duration::from_millis(200)).unwrap()); }
            // Warten auf eine Bedingung ist unter Windows zu grob, Schlafen nicht
            Some(due) if due > now => { drop(frames); std::thread::sleep((due - now).min(Duration::from_millis(2))); }
            Some(_) => {
                // Von mehreren fälligen nur das jüngste, und nie ein älteres nach einem neueren
                let due = *frames.range(..=now).next_back().unwrap().0;
                let shot = frames.remove(&due).unwrap();
                *frames = frames.split_off(&due);
                if due >= last { last = due; shared.show(shot); }
            }
        }
    }
}
