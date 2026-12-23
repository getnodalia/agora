// SPDX-License-Identifier: MIT OR Apache-2.0
//! Voice messages: recording one, and playing the ones in a conversation.
//!
//! A voice message is an ordinary encrypted file, a WAV with the call's 16 kHz µ-law voice, so
//! anything that opens sound files plays it once saved, and an Ágora from before voice messages
//! shows it as a file. What the message adds is the length and the shape of the sound, which are
//! drawn before the file is fetched. Both come from the sender and are never trusted for playing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use agora_core::content::{Voice, WAVEFORM_MAX};
use agora_core::{ChannelId, MessageId};

use crate::call::codec::{mulaw_decode, mulaw_encode, FRAME, RATE};
use crate::call::devices::{self, Problem, Report, Worker};

/// The longest voice message, in samples: ten minutes.
pub const MAX_SAMPLES: usize = RATE as usize * 600;
/// Shorter than this is a slip of the finger, not a message.
pub const MIN_SAMPLES: usize = RATE as usize / 2;
/// Bars in the drawn shape of a voice message.
pub const BARS: usize = 56;
/// The speeds a voice message plays at, in the order the button goes through them.
pub const SPEEDS: [f32; 3] = [1.0, 1.5, 2.0];

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Stop a device thread without making the window wait for it.
fn retire(worker: Worker) {
    let _ = std::thread::Builder::new()
        .name("agora-voice-stop".into())
        .spawn(move || drop(worker));
}

fn milliseconds(samples: usize) -> u64 {
    samples as u64 * 1000 / u64::from(RATE)
}

// --- Recording -----------------------------------------------------------------------------------

#[derive(Default)]
struct Take {
    samples: Vec<i16>,
    /// The loudest sample of each 100 ms, for the meter.
    levels: Vec<u8>,
    loudest: u16,
    in_level: usize,
    problem: Option<Problem>,
}

/// Samples behind one bar of the meter: 100 ms.
const LEVEL: usize = RATE as usize / 10;

impl Take {
    fn push(&mut self, pcm: &[i16]) {
        let room = MAX_SAMPLES.saturating_sub(self.samples.len());
        for s in pcm.iter().take(room) {
            self.samples.push(*s);
            self.loudest = self.loudest.max(s.unsigned_abs());
            self.in_level += 1;
            if self.in_level == LEVEL {
                self.levels.push(loudness(self.loudest));
                self.loudest = 0;
                self.in_level = 0;
            }
        }
    }
}

/// How tall a bar is for a peak: the ear hears loudness as a curve, so quiet speech still shows.
fn loudness(peak: u16) -> u8 {
    let level = (f32::from(peak) / 32768.0).clamp(0.0, 1.0).sqrt();
    (level * 255.0) as u8
}

/// A voice message being recorded.
pub struct Recorder {
    pub channel: ChannelId,
    pub thread: Option<MessageId>,
    live: Arc<AtomicBool>,
    take: Arc<Mutex<Take>>,
    microphone: Option<Worker>,
}

impl Recorder {
    /// Open the microphone and start. `ctx` is woken as sound arrives, to move the meter.
    pub fn start(channel: ChannelId, thread: Option<MessageId>, ctx: &egui::Context) -> Recorder {
        let live = Arc::new(AtomicBool::new(true));
        let take = Arc::new(Mutex::new(Take::default()));
        let report: Report = {
            let (take, ctx) = (take.clone(), ctx.clone());
            Arc::new(move |why| {
                lock(&take).problem = Some(why);
                ctx.request_repaint();
            })
        };
        let microphone = {
            let (take, ctx) = (take.clone(), ctx.clone());
            devices::microphone(live.clone(), report, move |pcm| {
                lock(&take).push(pcm);
                ctx.request_repaint();
            })
        };
        Recorder {
            channel,
            thread,
            live,
            take,
            microphone: Some(microphone),
        }
    }

    pub fn paused(&self) -> bool {
        !self.live.load(Ordering::Relaxed)
    }

    pub fn set_paused(&self, paused: bool) {
        self.live.store(!paused, Ordering::Relaxed);
    }

    pub fn duration_ms(&self) -> u64 {
        milliseconds(lock(&self.take).samples.len())
    }

    /// The newest `count` loudness values, oldest first.
    pub fn levels(&self, count: usize) -> Vec<u8> {
        let take = lock(&self.take);
        let from = take.levels.len().saturating_sub(count);
        take.levels.get(from..).unwrap_or_default().to_vec()
    }

    /// What went wrong with the microphone, once.
    pub fn take_problem(&self) -> Option<Problem> {
        lock(&self.take).problem.take()
    }

    pub fn full(&self) -> bool {
        lock(&self.take).samples.len() >= MAX_SAMPLES
    }

    /// Stop, and give what was said.
    pub fn finish(mut self) -> Result<Recording, Empty> {
        self.set_paused(true);
        if let Some(worker) = self.microphone.take() {
            retire(worker);
        }
        let samples = std::mem::take(&mut lock(&self.take).samples);
        Recording::new(&samples)
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        if let Some(worker) = self.microphone.take() {
            retire(worker);
        }
    }
}

/// Why there is nothing to send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Empty {
    TooShort,
    /// The microphone delivered only silence.
    Silent,
}

/// A finished voice message, ready to encrypt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recording {
    pub wav: Arc<Vec<u8>>,
    pub voice: Voice,
}

impl Recording {
    pub fn new(samples: &[i16]) -> Result<Recording, Empty> {
        if samples.len() < MIN_SAMPLES {
            return Err(Empty::TooShort);
        }
        if samples.iter().all(|s| *s == 0) {
            return Err(Empty::Silent);
        }
        Ok(Recording {
            wav: Arc::new(encode_wav(samples)),
            voice: Voice {
                duration_ms: milliseconds(samples.len()),
                waveform: waveform(samples, BARS),
            },
        })
    }
}

/// The shape of a sound in `bars` values, the loudest of them 255.
pub fn waveform(samples: &[i16], bars: usize) -> Vec<u8> {
    let bars = bars.clamp(1, WAVEFORM_MAX);
    let peaks: Vec<u8> = (0..bars)
        .map(|i| {
            let from = samples.len() * i / bars;
            let to = (samples.len() * (i + 1) / bars).max(from);
            let slice = samples.get(from..to).unwrap_or_default();
            loudness(slice.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0))
        })
        .collect();
    let top = peaks.iter().copied().max().unwrap_or(0).max(1);
    peaks
        .iter()
        .map(|p| (u16::from(*p) * 255 / u16::from(top)) as u8)
        .collect()
}

// --- WAV -----------------------------------------------------------------------------------------

/// The format tag of G.711 µ-law in a WAV.
const WAVE_MULAW: u16 = 7;

/// A mono 16 kHz µ-law WAV.
pub fn encode_wav(samples: &[i16]) -> Vec<u8> {
    let count = samples.len().min(MAX_SAMPLES) as u32;
    // The data chunk is padded to an even length.
    let padding = count % 2;
    let mut out = Vec::with_capacity(count as usize + 60);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(50 + count + padding).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&18u32.to_le_bytes());
    out.extend_from_slice(&WAVE_MULAW.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&8u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(b"fact");
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&count.to_le_bytes());
    out.extend(samples.iter().take(MAX_SAMPLES).copied().map(mulaw_encode));
    if padding == 1 {
        out.push(0xff);
    }
    out
}

/// The samples of a voice message. The bytes are the sender's: anything but the one shape Ágora
/// records is refused, and no more than [`MAX_SAMPLES`] are read.
pub fn decode_wav(bytes: &[u8]) -> Result<Vec<i16>, String> {
    let bad = || "not a voice message".to_string();
    let u16_at = |b: &[u8], at: usize| -> Option<u16> {
        Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
    };
    let u32_at = |b: &[u8], at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
    };
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err(bad());
    }
    let mut rest = bytes.get(12..).unwrap_or_default();
    let mut known = false;
    while let Some(size) = u32_at(rest, 4) {
        let size = size as usize;
        let body = rest.get(8..).unwrap_or_default();
        match rest.get(..4) {
            Some(b"fmt ") => {
                known = u16_at(body, 0) == Some(WAVE_MULAW)
                    && u16_at(body, 2) == Some(1)
                    && u32_at(body, 4) == Some(RATE)
                    && u16_at(body, 14) == Some(8);
            }
            Some(b"data") if known => {
                let data = body.get(..size.min(body.len())).unwrap_or_default();
                if data.is_empty() {
                    return Err(bad());
                }
                return Ok(data
                    .iter()
                    .take(MAX_SAMPLES)
                    .map(|b| mulaw_decode(*b))
                    .collect());
            }
            _ => {}
        }
        let next = size.saturating_add(size % 2);
        rest = body.get(next..).unwrap_or_default();
    }
    Err(bad())
}

// --- Playing -------------------------------------------------------------------------------------

/// Plays samples faster without raising the voice: it steps through the sound more quickly but
/// lays down pieces at their own pitch, each joined to the last where the two waves agree best
/// (WSOLA).
struct Tape {
    samples: Arc<Vec<i16>>,
    /// Where the listener is, in samples.
    at: f64,
    /// Where the last piece would have gone on.
    follow: usize,
    speed: f32,
    playing: bool,
    /// Ready to play at 16 kHz, read from `read` on.
    ready: Vec<f32>,
    read: f64,
}

/// How far around the target a joint is looked for: 10 ms.
const SEEK: usize = FRAME / 2;

impl Tape {
    fn sample(&self, at: usize) -> f32 {
        self.samples
            .get(at)
            .map_or(0.0, |s| f32::from(*s) / 32768.0)
    }

    /// Lay down the next 20 ms. False at the end.
    fn step(&mut self) -> bool {
        let target = self.at as usize;
        if target >= self.samples.len() {
            return false;
        }
        self.ready.clear();
        if (self.speed - 1.0).abs() < 0.01 {
            for i in 0..FRAME {
                let value = self.sample(target + i);
                self.ready.push(value);
            }
            self.follow = target + FRAME;
            self.at += FRAME as f64;
            return true;
        }
        let first = target.saturating_sub(SEEK);
        // Every other sample and every other offset is enough to line two voices up.
        let likeness = |from: usize| -> f32 {
            (0..FRAME)
                .step_by(2)
                .map(|i| self.sample(from + i) * self.sample(self.follow + i))
                .sum()
        };
        let mut best = (target, f32::MIN);
        for from in (first..=target + SEEK).step_by(2) {
            let score = likeness(from);
            if score > best.1 {
                best = (from, score);
            }
        }
        for i in 0..FRAME {
            let fade = i as f32 / FRAME as f32;
            let old = self.sample(self.follow + i) * (1.0 - fade);
            self.ready.push(old + self.sample(best.0 + i) * fade);
        }
        self.follow = best.0 + FRAME;
        self.at += FRAME as f64 * f64::from(self.speed);
        true
    }

    fn pull(&mut self, out: &mut [f32], channels: usize, rate: u32) {
        let step = f64::from(RATE) / f64::from(rate.max(1));
        for frame in out.chunks_mut(channels.max(1)) {
            let mut value = 0.0;
            if self.playing {
                while self.read >= self.ready.len() as f64 {
                    self.read -= self.ready.len() as f64;
                    if !self.step() {
                        self.playing = false;
                        self.ready.clear();
                        self.read = 0.0;
                        break;
                    }
                }
                let i = self.read as usize;
                let a = self.ready.get(i).copied().unwrap_or(0.0);
                let b = self.ready.get(i + 1).copied().unwrap_or(a);
                value = a + (b - a) * (self.read - i as f64) as f32;
                self.read += step;
            }
            frame.fill(value);
        }
    }

    fn seek(&mut self, at: f64) {
        self.at = at.clamp(0.0, self.samples.len() as f64);
        self.follow = self.at as usize;
        self.ready.clear();
        self.read = 0.0;
    }
}

/// The voice message being listened to.
pub struct Player {
    /// The attachment it plays.
    pub file: i64,
    tape: Arc<Mutex<Tape>>,
    problem: Arc<Mutex<Option<Problem>>>,
    speaker: Option<Worker>,
}

impl Player {
    pub fn start(
        file: i64,
        samples: Vec<i16>,
        speed: f32,
        from: f32,
        ctx: &egui::Context,
    ) -> Player {
        let mut tape = Tape {
            samples: Arc::new(samples),
            at: 0.0,
            follow: 0,
            speed,
            playing: true,
            ready: Vec::with_capacity(FRAME),
            read: 0.0,
        };
        tape.seek(f64::from(from.clamp(0.0, 1.0)) * tape.samples.len() as f64);
        let mut player = Player {
            file,
            tape: Arc::new(Mutex::new(tape)),
            problem: Arc::default(),
            speaker: None,
        };
        player.open(ctx);
        player
    }

    fn open(&mut self, ctx: &egui::Context) {
        let report: Report = {
            let (problem, tape, ctx) = (self.problem.clone(), self.tape.clone(), ctx.clone());
            Arc::new(move |why| {
                lock(&tape).playing = false;
                *lock(&problem) = Some(why);
                ctx.request_repaint();
            })
        };
        let tape = self.tape.clone();
        self.speaker = Some(devices::play(
            move |out, channels, rate| lock(&tape).pull(out, channels, rate),
            report,
        ));
    }

    pub fn playing(&self) -> bool {
        lock(&self.tape).playing
    }

    /// How far along it is, 0 to 1.
    pub fn progress(&self) -> f32 {
        let tape = lock(&self.tape);
        (tape.at / tape.samples.len().max(1) as f64).clamp(0.0, 1.0) as f32
    }

    pub fn position_ms(&self) -> u64 {
        let tape = lock(&self.tape);
        milliseconds((tape.at as usize).min(tape.samples.len()))
    }

    /// Pause, or go on; from the start when it had finished.
    pub fn toggle(&mut self, ctx: &egui::Context) {
        let reopen = {
            let mut tape = lock(&self.tape);
            tape.playing = !tape.playing;
            if tape.playing && tape.at >= tape.samples.len() as f64 {
                tape.seek(0.0);
            }
            tape.playing && self.speaker.is_none()
        };
        if reopen {
            self.open(ctx);
        }
    }

    pub fn seek(&self, to: f32) {
        let mut tape = lock(&self.tape);
        let at = f64::from(to) * tape.samples.len() as f64;
        tape.seek(at);
    }

    pub fn set_speed(&self, speed: f32) {
        lock(&self.tape).speed = speed;
    }

    /// Let the speaker go while nothing is playing.
    pub fn rest(&mut self) {
        if !self.playing() {
            if let Some(worker) = self.speaker.take() {
                retire(worker);
            }
        }
    }

    pub fn take_problem(&self) -> Option<Problem> {
        lock(&self.problem).take()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        if let Some(worker) = self.speaker.take() {
            retire(worker);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    fn tone(hz: f32, samples: usize) -> Vec<i16> {
        (0..samples)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                ((t * hz * std::f32::consts::TAU).sin() * 12_000.0) as i16
            })
            .collect()
    }

    fn tape(samples: Vec<i16>, speed: f32) -> Tape {
        Tape {
            samples: Arc::new(samples),
            at: 0.0,
            follow: 0,
            speed,
            playing: true,
            ready: Vec::new(),
            read: 0.0,
        }
    }

    /// Everything the tape plays, at 16 kHz mono.
    fn play(mut t: Tape) -> Vec<f32> {
        let mut out = Vec::new();
        while t.playing {
            let mut block = [0.0f32; 160];
            t.pull(&mut block, 1, RATE);
            out.extend_from_slice(&block);
        }
        out
    }

    fn crossings(samples: &[f32]) -> usize {
        samples
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count()
    }

    #[test]
    fn a_recording_survives_its_wav() {
        for len in [16_000usize, 16_001] {
            let samples = tone(220.0, len);
            let wav = encode_wav(&samples);
            assert_eq!(wav.len() % 2, 0);
            let riff = u32::from_le_bytes(wav[4..8].try_into().unwrap());
            assert_eq!(riff as usize + 8, wav.len());
            let back = decode_wav(&wav).unwrap();
            assert_eq!(back.len(), len);
            for (a, b) in samples.iter().zip(&back) {
                assert!(
                    (i32::from(*a) - i32::from(*b)).abs() < 600,
                    "{a} came back as {b}"
                );
            }
        }
    }

    #[test]
    fn what_is_not_a_voice_message_is_refused_without_a_panic() {
        let wav = encode_wav(&tone(220.0, 8000));
        assert!(decode_wav(&[]).is_err());
        assert!(decode_wav(b"RIFF").is_err());
        assert!(decode_wav(b"an mp3, say, with a wav name on it").is_err());
        for cut in 0..60 {
            let _ = decode_wav(&wav[..cut]);
        }
        for at in 0..60 {
            let mut broken = wav.clone();
            broken[at] = 0xff;
            let _ = decode_wav(&broken);
        }
        // A data chunk that claims more than there is gives what there is.
        let mut long = wav.clone();
        long[54..58].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(decode_wav(&long).unwrap().len(), 8000);
    }

    #[test]
    fn a_slip_and_a_dead_microphone_are_not_sent() {
        assert_eq!(Recording::new(&tone(220.0, 100)), Err(Empty::TooShort));
        assert_eq!(Recording::new(&vec![0; 16_000]), Err(Empty::Silent));
        let ok = Recording::new(&tone(220.0, 32_000)).unwrap();
        assert_eq!(ok.voice.duration_ms, 2000);
        assert_eq!(ok.voice.waveform.len(), BARS);
    }

    #[test]
    fn the_shape_follows_the_sound_and_its_loudest_part_is_full_height() {
        let mut samples = vec![0i16; 8000];
        samples.extend(tone(220.0, 8000));
        let bars = waveform(&samples, 10);
        assert!(bars[..5].iter().all(|b| *b == 0));
        assert!(bars[5..].iter().all(|b| *b > 200));
        assert_eq!(bars.iter().max(), Some(&255));
        assert_eq!(waveform(&[], 10), vec![0; 10]);
        assert_eq!(waveform(&samples, 10_000).len(), WAVEFORM_MAX);
    }

    #[test]
    fn a_take_meters_every_tenth_of_a_second_and_stops_at_the_limit() {
        let mut take = Take::default();
        take.push(&tone(220.0, LEVEL * 3 + 10));
        assert_eq!(take.levels.len(), 3);
        assert!(take.levels.iter().all(|l| *l > 100));
        take.push(&vec![1; MAX_SAMPLES]);
        assert_eq!(take.samples.len(), MAX_SAMPLES);
    }

    #[test]
    fn playing_twice_as_fast_takes_half_the_time_at_the_same_pitch() {
        let samples = tone(200.0, 32_000);
        let normal = play(tape(samples.clone(), 1.0));
        assert!(
            (normal.len() as i64 - 32_000).abs() <= 320,
            "{}",
            normal.len()
        );
        for speed in [1.5f32, 2.0] {
            let fast = play(tape(samples.clone(), speed));
            let expected = 32_000.0 / speed;
            assert!(
                (fast.len() as f32 - expected).abs() < 700.0,
                "{speed}x took {} samples",
                fast.len()
            );
            // 200 cycles a second, whatever the speed: chipmunks would give 300 or 400.
            let hz = crossings(&fast) as f32 / (fast.len() as f32 / RATE as f32);
            assert!((hz - 200.0).abs() < 8.0, "{speed}x sounds at {hz} Hz");
        }
    }

    #[test]
    fn a_faster_device_and_two_channels_get_the_same_sound() {
        let mut t = tape(tone(200.0, 16_000), 1.0);
        let mut out = vec![0.0f32; 48_000];
        t.pull(&mut out, 2, 48_000);
        assert!(out.chunks(2).all(|f| f[0] == f[1]));
        let left: Vec<f32> = out.iter().step_by(2).copied().collect();
        // Half a second at 48 kHz holds a hundred cycles.
        assert!((crossings(&left) as i64 - 100).abs() <= 1);
    }

    #[test]
    fn seeking_moves_the_listener_and_the_end_stops_the_tape() {
        let mut t = tape(tone(200.0, 16_000), 1.0);
        t.seek(15_900.0);
        let mut out = [0.0f32; 1000];
        t.pull(&mut out, 1, RATE);
        assert!(!t.playing);
        t.seek(1e12);
        assert_eq!(t.at, 16_000.0);
        t.seek(-5.0);
        assert_eq!(t.at, 0.0);
    }
}
