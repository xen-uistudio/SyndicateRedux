// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Tonausgabe: nimmt 44100 Hz stereo vom Spiel und gibt sie in der Rate des Geräts aus.

use cpal::{traits::{DeviceTrait, HostTrait, StreamTrait}, FromSample, SampleFormat, SizedSample};
use std::{collections::VecDeque, sync::{atomic::{AtomicU32, Ordering::Relaxed}, mpsc, Arc, Mutex}};
use swcore::ail::RATE;

/// Vorrat vor dem ersten Ton und größter Vorrat, in Werten (zwei je Zeitpunkt).
const READY: usize = RATE as usize * 2 * 50 / 1000;
const MOST: usize = RATE as usize * 2 * 150 / 1000;

#[derive(Default)]
struct Queue { values: VecDeque<i16>, running: bool }

pub struct Sound {
    queue: Arc<Mutex<Queue>>,
    /// Hält das Gerät offen; endet der Kanal, schließt es sein Thread.
    _open: mpsc::Sender<()>,
}

impl Sound {
    /// Ohne Gerät läuft das Spiel stumm.
    pub fn open(volume: Arc<AtomicU32>) -> Sound {
        let queue = Arc::new(Mutex::new(Queue::default()));
        let (open, closed) = mpsc::channel::<()>();
        let q = queue.clone();
        // Die Ausgabe von cpal darf ihren Thread nicht wechseln
        std::thread::spawn(move || {
            let Some(device) = cpal::default_host().default_output_device() else { return };
            let Ok(config) = device.default_output_config() else { return };
            let stream = match config.sample_format() {
                SampleFormat::F32 => start::<f32>(&device, &config.into(), q, volume),
                SampleFormat::I16 => start::<i16>(&device, &config.into(), q, volume),
                SampleFormat::I32 => start::<i32>(&device, &config.into(), q, volume),
                _ => return,
            };
            if stream.as_ref().is_some_and(|s| s.play().is_ok()) { let _ = closed.recv(); }
        });
        Sound { queue, _open: open }
    }
    pub fn push(&self, samples: &[i16]) {
        let mut q = self.queue.lock().unwrap();
        q.values.extend(samples);
        // Läuft das Spiel dem Gerät davon, fällt das Älteste weg, damit der Ton nicht nachhängt
        let over = q.values.len().saturating_sub(MOST) & !1;
        q.values.drain(..over);
    }
}

fn start<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: &cpal::StreamConfig, queue: Arc<Mutex<Queue>>, volume: Arc<AtomicU32>) -> Option<cpal::Stream> {
    let (channels, step) = (config.channels as usize, RATE as f32 / config.sample_rate.0 as f32);
    let (mut at, mut now, mut next) = (1.0f32, [0f32; 2], [0f32; 2]);
    device.build_output_stream(config, move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
        let mut q = queue.lock().unwrap();
        let gain = volume.load(Relaxed) as f32 / 100.0 / 32768.0;
        for f in out.chunks_mut(channels) {
            at += step;
            while at >= 1.0 {
                at -= 1.0;
                now = next;
                if !q.running && q.values.len() >= READY { q.running = true }
                next = match q.running.then(|| q.values.pop_front()).flatten() {
                    Some(l) => [l as f32, q.values.pop_front().unwrap_or(l) as f32],
                    None => { q.running = false; [0.0; 2] }
                };
            }
            let v = [0, 1].map(|i| (now[i] + (next[i] - now[i]) * at) * gain);
            for (i, o) in f.iter_mut().enumerate() {
                *o = T::from_sample(match (channels, i) { (1, _) => (v[0] + v[1]) / 2.0, (_, 0 | 1) => v[i], _ => 0.0 });
            }
        }
    }, |_| {}, None).ok()
}
