//! Sound effects and ambient music, synthesised in code: no audio files, a few hundred bytes of
//! state, and a handful of oscillators per sample at a low sample rate.
//!
//! The synth is shared by both outputs: on the web a tiny WebAudio plugin (`web/lb_audio.js`)
//! pulls samples from `lb_audio_fill`; natively `tinyaudio` runs it on its own thread.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx {
    Tap,
    Page,
    Hit,
    Hurt,
    Block,
    Whoosh,
    Coin,
    Eat,
    Pickup,
    Door,
    Steps,
    Spore,
    Anvil,
    Victory,
    Death,
    Bell,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Title,
    Village,
    Crypt,
    Grotto,
    Vault,
    Combat,
    Frost,
    Forge,
    Temple,
}

/// 0 = music and effects, 1 = effects only, 2 = muted.
pub const SOUND_KEY: &str = "lineage_below_sound";

#[derive(Clone, Copy, PartialEq)]
enum Wave {
    Sine,
    #[allow(dead_code)]
    Tri,
    Square,
    Saw,
    Noise,
    /// Sine with a few decaying harmonics: harp / lute.
    Pluck,
    /// Inharmonic partials: bells and struck metal.
    Bell,
    /// Two slightly detuned saws with delayed vibrato, low-passed: a bowed string section.
    Bowed,
}

#[derive(Clone, Copy)]
struct Voice {
    wave: Wave,
    freq: f32,
    /// Frequency multiplier per second (glides).
    glide: f32,
    phase: f32,
    phase2: f32,
    phase3: f32,
    /// Samples to wait before starting.
    wait: u32,
    t: u32,
    len: u32,
    attack: u32,
    /// Envelope shape after the attack: (1 - x)^curve.
    curve: f32,
    vol: f32,
    /// One-pole low-pass coefficient (1 = open).
    lp: f32,
    lp_state: f32,
    music: bool,
}

struct Music {
    mood: Mood,
    next: Mood,
    gain: f32,
    timer: f32,
    degree: i32,
    beat_n: u32,
    drone_phase: [f32; 4],
    drone_lp: f32,
    lfo: f32,
}

struct Synth {
    sr: f32,
    voices: Vec<Voice>,
    music: Music,
    seed: u32,
    echo: Vec<f32>,
    echo_pos: usize,
    mode: u8,
}

struct MoodDef {
    root: f32,
    scale: &'static [i32],
    beat: f32,
    density: f32,
    wave: Wave,
    octave: i32,
    note_len: f32,
    drone: Wave,
    drone_vol: f32,
    drone_cut: f32,
    kick: bool,
    /// Chance that a beat also gets a plucked note (pizzicato / harp) under the bowed line.
    pluck: f32,
}

const DORIAN: &[i32] = &[0, 2, 3, 5, 7, 9, 10];
const MIXO: &[i32] = &[0, 2, 4, 5, 7, 9, 10];
const PHRYG: &[i32] = &[0, 1, 3, 5, 7, 8, 10];
const LYDIAN: &[i32] = &[0, 2, 4, 6, 7, 9, 11];
const AEOL: &[i32] = &[0, 2, 3, 5, 7, 8, 10];
const HARM: &[i32] = &[0, 2, 3, 5, 7, 8, 11];

fn mood_def(m: Mood) -> MoodDef {
    use Wave::*;
    // Slow, ambient string writing: long bowed notes over a string-section pad, with the odd
    // plucked note. Only combat keeps a pulse (short spiccato strokes and a low drum).
    match m {
        Mood::Title => MoodDef { root: 146.8, scale: DORIAN, beat: 1.6, density: 0.5, wave: Bowed, octave: 1, note_len: 4.5, drone: Saw, drone_vol: 0.09, drone_cut: 0.025, kick: false, pluck: 0.15 },
        Mood::Village => MoodDef { root: 196.0, scale: MIXO, beat: 0.9, density: 0.55, wave: Bowed, octave: 1, note_len: 2.4, drone: Saw, drone_vol: 0.06, drone_cut: 0.03, kick: false, pluck: 0.5 },
        Mood::Crypt => MoodDef { root: 82.4, scale: PHRYG, beat: 2.0, density: 0.45, wave: Bowed, octave: 2, note_len: 5.0, drone: Saw, drone_vol: 0.10, drone_cut: 0.018, kick: false, pluck: 0.08 },
        Mood::Grotto => MoodDef { root: 174.6, scale: LYDIAN, beat: 1.5, density: 0.45, wave: Bowed, octave: 1, note_len: 4.0, drone: Saw, drone_vol: 0.08, drone_cut: 0.03, kick: false, pluck: 0.35 },
        Mood::Vault => MoodDef { root: 65.4, scale: AEOL, beat: 2.2, density: 0.4, wave: Bowed, octave: 2, note_len: 5.5, drone: Saw, drone_vol: 0.11, drone_cut: 0.015, kick: false, pluck: 0.05 },
        Mood::Frost => MoodDef { root: 220.0, scale: LYDIAN, beat: 1.8, density: 0.4, wave: Bowed, octave: 1, note_len: 5.0, drone: Saw, drone_vol: 0.07, drone_cut: 0.03, kick: false, pluck: 0.2 },
        Mood::Forge => MoodDef { root: 55.0, scale: PHRYG, beat: 1.2, density: 0.5, wave: Bowed, octave: 2, note_len: 2.8, drone: Saw, drone_vol: 0.11, drone_cut: 0.02, kick: true, pluck: 0.1 },
        Mood::Temple => MoodDef { root: 130.8, scale: DORIAN, beat: 1.1, density: 0.5, wave: Bowed, octave: 1, note_len: 3.2, drone: Saw, drone_vol: 0.08, drone_cut: 0.025, kick: false, pluck: 0.45 },
        Mood::Combat => MoodDef { root: 110.0, scale: HARM, beat: 0.24, density: 0.8, wave: Bowed, octave: 1, note_len: 0.3, drone: Saw, drone_vol: 0.08, drone_cut: 0.03, kick: true, pluck: 0.0 },
    }
}

impl Synth {
    fn new(sr: f32) -> Self {
        Synth {
            sr,
            voices: Vec::with_capacity(32),
            music: Music { mood: Mood::Title, next: Mood::Title, gain: 0.0, timer: 0.5, degree: 0, beat_n: 0, drone_phase: [0.0; 4], drone_lp: 0.0, lfo: 0.0 },
            seed: 0x9E37_79B9,
            echo: vec![0.0; (sr * 0.29) as usize],
            echo_pos: 0,
            mode: mode(),
        }
    }

    fn rand(&mut self) -> f32 {
        // xorshift32
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x >> 8) as f32 / 16_777_216.0
    }

    #[allow(clippy::too_many_arguments)]
    fn voice(&mut self, wave: Wave, freq: f32, glide: f32, delay: f32, len: f32, attack: f32, curve: f32, vol: f32, lp: f32, music: bool) {
        if self.voices.len() >= 32 {
            // drop the quietest-by-age voice
            if let Some(i) = (0..self.voices.len()).max_by_key(|&i| self.voices[i].t * 1000 / self.voices[i].len.max(1)) {
                self.voices.swap_remove(i);
            }
        }
        let sr = self.sr;
        self.voices.push(Voice {
            wave,
            freq,
            glide,
            phase: 0.0,
            phase2: 0.0,
            phase3: 0.0,
            wait: (delay * sr) as u32,
            t: 0,
            len: ((len * sr) as u32).max(1),
            attack: ((attack * sr) as u32).max(1),
            curve,
            vol,
            lp,
            lp_state: 0.0,
            music,
        });
    }

    fn play(&mut self, s: Sfx) {
        if self.mode >= 2 {
            return;
        }
        use Wave::*;
        match s {
            Sfx::Tap => self.voice(Square, 900.0, 0.5, 0.0, 0.04, 0.002, 2.0, 0.06, 0.35, false),
            Sfx::Page => {
                self.voice(Noise, 0.0, 1.0, 0.0, 0.16, 0.05, 1.5, 0.35, 0.25, false);
            }
            Sfx::Hit => {
                self.voice(Noise, 0.0, 1.0, 0.0, 0.12, 0.002, 2.0, 0.45, 0.6, false);
                self.voice(Sine, 140.0, 0.2, 0.0, 0.18, 0.002, 2.0, 0.5, 1.0, false);
            }
            Sfx::Hurt => {
                self.voice(Sine, 110.0, 0.3, 0.0, 0.3, 0.002, 1.5, 0.6, 1.0, false);
                self.voice(Noise, 0.0, 1.0, 0.0, 0.2, 0.002, 2.0, 0.35, 0.15, false);
                self.voice(Saw, 220.0, 0.25, 0.02, 0.25, 0.01, 2.0, 0.12, 0.2, false);
            }
            Sfx::Block => {
                self.voice(Bell, 620.0, 1.0, 0.0, 0.5, 0.001, 3.0, 0.28, 1.0, false);
                self.voice(Noise, 0.0, 1.0, 0.0, 0.05, 0.001, 2.0, 0.3, 0.8, false);
            }
            Sfx::Whoosh => self.voice(Noise, 0.0, 1.0, 0.0, 0.3, 0.12, 1.2, 0.6, 0.12, false),
            Sfx::Coin => {
                self.voice(Square, 1318.5, 1.0, 0.0, 0.08, 0.002, 1.5, 0.16, 0.5, false);
                self.voice(Square, 1975.5, 1.0, 0.07, 0.22, 0.002, 2.0, 0.16, 0.5, false);
            }
            Sfx::Eat => {
                for k in 0..3 {
                    let d = k as f32 * 0.11 + self.rand() * 0.03;
                    self.voice(Noise, 0.0, 1.0, d, 0.06, 0.003, 2.0, 0.25, 0.35, false);
                }
            }
            Sfx::Pickup => {
                self.voice(Pluck, 523.3, 1.0, 0.0, 0.25, 0.002, 2.0, 0.18, 1.0, false);
                self.voice(Pluck, 784.0, 1.0, 0.08, 0.35, 0.002, 2.0, 0.16, 1.0, false);
            }
            Sfx::Door => {
                self.voice(Saw, 95.0, 1.25, 0.0, 0.7, 0.1, 0.7, 0.12, 0.08, false);
                self.voice(Sine, 60.0, 0.5, 0.55, 0.3, 0.003, 2.0, 0.45, 1.0, false);
            }
            Sfx::Steps => {
                for k in 0..4 {
                    self.voice(Sine, 90.0 - k as f32 * 8.0, 0.4, k as f32 * 0.22, 0.12, 0.002, 2.0, 0.35, 1.0, false);
                    self.voice(Noise, 0.0, 1.0, k as f32 * 0.22, 0.05, 0.002, 2.0, 0.12, 0.2, false);
                }
            }
            Sfx::Spore => {
                for k in 0..5 {
                    let f = 300.0 + self.rand() * 500.0;
                    self.voice(Sine, f, 2.5, k as f32 * 0.07, 0.09, 0.005, 1.0, 0.12, 1.0, false);
                }
            }
            Sfx::Anvil => {
                for k in 0..2 {
                    self.voice(Bell, 880.0, 1.0, k as f32 * 0.28, 0.7, 0.001, 3.0, 0.25, 1.0, false);
                    self.voice(Noise, 0.0, 1.0, k as f32 * 0.28, 0.04, 0.001, 2.0, 0.3, 0.9, false);
                }
            }
            Sfx::Victory => {
                for (k, f) in [392.0, 493.9, 587.3, 784.0].iter().enumerate() {
                    self.voice(Pluck, *f, 1.0, k as f32 * 0.11, if k == 3 { 1.2 } else { 0.4 }, 0.002, 2.0, 0.2, 1.0, false);
                }
            }
            Sfx::Death => {
                self.voice(Bell, 98.0, 1.0, 0.0, 3.5, 0.002, 1.5, 0.35, 0.6, false);
                self.voice(Saw, 196.0, 0.7, 0.0, 2.5, 0.3, 1.0, 0.08, 0.05, false);
            }
            Sfx::Bell => {
                for k in 0..3 {
                    self.voice(Bell, 196.0, 1.0, k as f32 * 1.1, 2.5, 0.002, 2.0, 0.28, 0.7, false);
                }
            }
        }
    }

    fn music_step(&mut self, dt: f32) {
        if self.music.next != self.music.mood {
            self.music.gain -= dt / 1.2;
            if self.music.gain <= 0.0 {
                self.music.gain = 0.0;
                self.music.mood = self.music.next;
                self.music.degree = 0;
                self.music.timer = 0.3;
            }
        } else {
            self.music.gain = (self.music.gain + dt / 2.5).min(1.0);
        }
        self.music.timer -= dt;
        if self.music.timer > 0.0 {
            return;
        }
        let d = mood_def(self.music.mood);
        self.music.beat_n = self.music.beat_n.wrapping_add(1);
        let beat = self.music.beat_n;
        // rhythm: mostly the beat, sometimes held, sometimes doubled
        let r = self.rand();
        self.music.timer = d.beat * if r < 0.15 { 2.0 } else if r < 0.25 && d.kick { 0.5 } else { 1.0 };
        if d.kick && beat % 2 == 0 {
            self.voice(Wave::Sine, 70.0, 0.15, 0.0, 0.25, 0.002, 2.0, 0.5, 1.0, true);
        }
        if self.mode != 0 || self.rand() > d.density {
            return;
        }
        // a wandering melody that leans back to the root
        let step = [-2, -1, -1, 1, 1, 2, 0][(self.rand() * 7.0) as usize % 7];
        let mut deg = self.music.degree + step;
        if deg.abs() > 7 {
            deg = deg.signum() * 4;
        }
        self.music.degree = deg;
        let n = d.scale.len() as i32;
        let oct = deg.div_euclid(n);
        let semis = d.scale[deg.rem_euclid(n) as usize] + 12 * (oct + d.octave);
        let f = d.root * 2f32.powf(semis as f32 / 12.0);
        let combat = self.music.mood == Mood::Combat;
        // bowed line: a slow swell, held, then let go; in combat short spiccato strokes
        let attack = if combat { 0.015 } else { (d.note_len * 0.3).min(0.9) };
        let curve = if combat { 1.5 } else { 0.6 };
        let lp = (900.0 / f).clamp(0.08, 0.35) * if combat { 1.4 } else { 1.0 };
        let vol = if combat { 0.09 } else { 0.17 };
        self.voice(d.wave, f, 1.0, 0.0, d.note_len, attack, curve, vol, lp.min(0.5), true);
        // now and then a second voice a third or sixth below
        if !combat && self.rand() < 0.25 {
            let below = if self.rand() < 0.5 { 0.8409 } else { 0.5946 };
            self.voice(Wave::Bowed, f * below, 1.0, 0.15, d.note_len, attack, curve, vol * 0.6, lp, true);
        }
        // pizzicato / harp
        if self.rand() < d.pluck {
            let up = [1.0, 1.4983, 2.0][(self.rand() * 3.0) as usize % 3];
            let delay = d.beat * 0.5;
            self.voice(Wave::Pluck, f * up, 1.0, delay, 1.0, 0.003, 3.0, 0.09, 0.6, true);
        }
        // every few beats a soft chord swells under everything
        if !combat && beat % 6 == 0 {
            let chord_root = [0, 3, 4, 5][(self.rand() * 4.0) as usize % 4];
            for (i, k) in [0, 2, 4].iter().enumerate() {
                let dg: i32 = chord_root + k;
                let semis = d.scale[dg.rem_euclid(n) as usize] + 12 * (dg.div_euclid(n) + d.octave - 1);
                let cf = d.root * 2f32.powf(semis as f32 / 12.0);
                self.voice(Wave::Bowed, cf, 1.0, i as f32 * 0.2, d.note_len * 1.8, 1.6, 0.7, 0.07, (600.0 / cf).clamp(0.06, 0.25), true);
            }
        }
        // water drips in the Vault, distant chimes in the Grotto
        if self.music.mood == Mood::Vault && self.rand() < 0.3 {
            let f = 1200.0 + self.rand() * 900.0;
            let d = self.rand() * 0.5;
            self.voice(Wave::Sine, f, 0.05, d, 0.08, 0.001, 1.5, 0.07, 1.0, true);
        }
    }

    fn fill(&mut self, out: &mut [f32]) {
        let sr = self.sr;
        let inv = 1.0 / sr;
        // advance the music in small blocks
        let mut i = 0;
        while i < out.len() {
            let block = (out.len() - i).min(64);
            self.music_step(block as f32 * inv);
            let d = mood_def(self.music.mood);
            let drone_vol = if self.mode == 0 { d.drone_vol * self.music.gain } else { 0.0 };
            for o in out[i..i + block].iter_mut() {
                let mut mix = 0.0;
                let mut send = 0.0;
                // drone: root and fifth, slowly breathing
                if drone_vol > 0.0 {
                    self.music.lfo = (self.music.lfo + 0.07 * inv) % 1.0;
                    let breathe = 0.75 + 0.25 * (self.music.lfo * std::f32::consts::TAU).sin();
                    let mut s = 0.0;
                    // a low string section: root and fifth, each two slightly detuned bows
                    for (k, mul, g) in [(0, 0.5f32, 1.0f32), (1, 0.5022, 0.8), (2, 0.7492, 0.55), (3, 0.7515, 0.45)].iter() {
                        let p = &mut self.music.drone_phase[*k];
                        *p = (*p + d.root * mul * inv) % 1.0;
                        s += osc(d.drone, *p, 0.0) * g * 0.85;
                    }
                    let cut = d.drone_cut * (0.6 + 0.8 * breathe);
                    self.music.drone_lp += (s - self.music.drone_lp) * cut;
                    let v = self.music.drone_lp * drone_vol * breathe;
                    mix += v;
                    send += v * 0.5;
                }
                let mut k = 0;
                while k < self.voices.len() {
                    let v = &mut self.voices[k];
                    if v.wait > 0 {
                        v.wait -= 1;
                        k += 1;
                        continue;
                    }
                    let env = if v.t < v.attack {
                        v.t as f32 / v.attack as f32
                    } else {
                        let x = (v.t - v.attack) as f32 / (v.len - v.attack).max(1) as f32;
                        (1.0 - x).max(0.0).powf(v.curve)
                    };
                    let raw = match v.wave {
                        Wave::Noise => {
                            self.seed ^= self.seed << 13;
                            self.seed ^= self.seed >> 17;
                            self.seed ^= self.seed << 5;
                            (self.seed >> 8) as f32 / 8_388_608.0 - 1.0
                        }
                        Wave::Pluck => {
                            v.phase2 = (v.phase2 + v.freq * 2.0 * inv) % 1.0;
                            v.phase3 = (v.phase3 + v.freq * 3.0 * inv) % 1.0;
                            let x = v.t as f32 * inv;
                            sin1(v.phase) + 0.5 * sin1(v.phase2) * (-x * 6.0).exp() + 0.3 * sin1(v.phase3) * (-x * 12.0).exp()
                        }
                        Wave::Bell => {
                            v.phase2 = (v.phase2 + v.freq * 2.76 * inv) % 1.0;
                            v.phase3 = (v.phase3 + v.freq * 5.40 * inv) % 1.0;
                            let x = v.t as f32 * inv;
                            sin1(v.phase) + 0.5 * sin1(v.phase2) * (-x * 3.0).exp() + 0.3 * sin1(v.phase3) * (-x * 8.0).exp()
                        }
                        Wave::Bowed => {
                            // vibrato fades in after the bow settles
                            let x = v.t as f32 * inv;
                            v.phase3 = (v.phase3 + 5.2 * inv) % 1.0;
                            let vib = 0.006 * sin1(v.phase3) * (x * 2.0).min(1.0);
                            v.phase = (v.phase + v.freq * vib * inv).rem_euclid(1.0);
                            v.phase2 = (v.phase2 + v.freq * (1.0045 + vib) * inv) % 1.0;
                            (v.phase * 2.0 - 1.0) * 0.45 + (v.phase2 * 2.0 - 1.0) * 0.45 + 0.35 * sin1(v.phase)
                        }
                        w => osc(w, v.phase, 0.0),
                    };
                    v.phase = (v.phase + v.freq * inv) % 1.0;
                    if v.glide != 1.0 {
                        v.freq *= v.glide.powf(inv);
                    }
                    v.lp_state += (raw - v.lp_state) * v.lp;
                    let s = v.lp_state * env * v.vol;
                    let music = v.music;
                    v.t += 1;
                    let done = v.t >= v.len;
                    if music {
                        let g = self.music.gain;
                        mix += s * g;
                        send += s * g;
                    } else {
                        mix += s;
                        send += s * 0.35;
                    }
                    if done {
                        self.voices.swap_remove(k);
                    } else {
                        k += 1;
                    }
                }
                // one echo line gives the halls some depth
                let e = self.echo[self.echo_pos];
                self.echo[self.echo_pos] = send * 0.5 + e * 0.45;
                self.echo_pos = (self.echo_pos + 1) % self.echo.len();
                let y = (mix + e * 0.55) * 0.8;
                // soft clip
                *o = if y.abs() < 1.0 { y * (1.5 - 0.5 * y * y) } else { y.signum() };
            }
            i += block;
        }
    }
}

#[inline]
fn sin1(p: f32) -> f32 {
    // parabolic sine approximation, plenty for 22 kHz chiptune-ish audio
    let x = p * 2.0 - 1.0;
    -4.0 * x * (1.0 - x.abs())
}

#[inline]
fn osc(w: Wave, p: f32, _x: f32) -> f32 {
    match w {
        Wave::Sine | Wave::Pluck | Wave::Bell | Wave::Bowed => sin1(p),
        Wave::Tri => 1.0 - 4.0 * (p - 0.5).abs(),
        Wave::Square => {
            if p < 0.5 {
                0.7
            } else {
                -0.7
            }
        }
        Wave::Saw => p * 2.0 - 1.0,
        Wave::Noise => 0.0,
    }
}

static SYNTH: Mutex<Option<Synth>> = Mutex::new(None);
/// What the game asked for before the audio device existed.
static PENDING_MOOD: Mutex<Option<Mood>> = Mutex::new(None);

fn load_mode() -> u8 {
    crate::storage::get(SOUND_KEY).and_then(|s| s.parse().ok()).unwrap_or(0).min(2)
}

fn with<F: FnOnce(&mut Synth)>(f: F) {
    if let Ok(mut g) = SYNTH.lock() {
        if let Some(s) = g.as_mut() {
            f(s);
        }
    }
}

pub fn play(s: Sfx) {
    with(|syn| syn.play(s));
}

pub fn set_mood(m: Mood) {
    if let Ok(mut p) = PENDING_MOOD.lock() {
        *p = Some(m);
    }
    with(|syn| syn.music.next = m);
}

/// Sound mode, cached so the UI can ask every frame; 255 = not read from storage yet.
static MODE: AtomicU8 = AtomicU8::new(255);

/// Current sound mode (0 all, 1 effects only, 2 muted).
pub fn mode() -> u8 {
    let m = MODE.load(Ordering::Relaxed);
    if m != 255 {
        return m;
    }
    let m = load_mode();
    MODE.store(m, Ordering::Relaxed);
    m
}

pub fn cycle_mode() -> u8 {
    let m = (mode() + 1) % 3;
    MODE.store(m, Ordering::Relaxed);
    crate::storage::set(SOUND_KEY, &m.to_string());
    with(|syn| {
        syn.mode = m;
        if m != 0 {
            syn.voices.retain(|v| !v.music);
        }
    });
    m
}

fn make(sr: f32) -> Synth {
    let mut s = Synth::new(sr);
    if let Ok(p) = PENDING_MOOD.lock() {
        if let Some(m) = *p {
            s.music.mood = m;
            s.music.next = m;
        }
    }
    s
}

// ---- web output -------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
static mut WEB_BUF: Vec<f32> = Vec::new();

/// Called by `web/lb_audio.js` from the WebAudio callback; returns a pointer to `n` samples.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn lb_audio_fill(n: u32, sr: f32) -> *const f32 {
    #[allow(static_mut_refs)]
    unsafe {
        let buf = &mut WEB_BUF;
        buf.resize(n as usize, 0.0);
        if let Ok(mut g) = SYNTH.lock() {
            let syn = g.get_or_insert_with(|| make(sr));
            syn.fill(buf);
        }
        buf.as_ptr()
    }
}

#[cfg(target_arch = "wasm32")]
pub fn init() {}

// ---- native output ----------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
pub fn init() {
    const SR: usize = 44100;
    if let Ok(mut g) = SYNTH.lock() {
        *g = Some(make(SR as f32));
    }
    let params = tinyaudio::OutputDeviceParameters { channels_count: 2, sample_rate: SR, channel_sample_count: 1024 };
    let mut mono = vec![0.0f32; 1024];
    let dev = tinyaudio::run_output_device(params, move |data| {
        let n = data.len() / 2;
        if mono.len() < n {
            mono.resize(n, 0.0);
        }
        if let Ok(mut g) = SYNTH.lock() {
            if let Some(s) = g.as_mut() {
                s.fill(&mut mono[..n]);
            }
        }
        for (i, f) in data.chunks_mut(2).enumerate() {
            f[0] = mono[i];
            f[1] = mono[i];
        }
    });
    // keep the device alive for the whole run; no audio device simply means silence
    if let Ok(d) = dev {
        std::mem::forget(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synth_runs_and_stays_bounded() {
        let mut s = Synth::new(22050.0);
        s.mode = 0;
        let all = [Sfx::Tap, Sfx::Page, Sfx::Hit, Sfx::Hurt, Sfx::Block, Sfx::Whoosh, Sfx::Coin, Sfx::Eat, Sfx::Pickup, Sfx::Door, Sfx::Steps, Sfx::Spore, Sfx::Anvil, Sfx::Victory, Sfx::Death, Sfx::Bell];
        let mut buf = vec![0.0; 1024];
        for (k, m) in [Mood::Title, Mood::Village, Mood::Crypt, Mood::Grotto, Mood::Vault, Mood::Combat, Mood::Frost, Mood::Forge, Mood::Temple].iter().enumerate() {
            s.music.next = *m;
            for sfx in all {
                s.play(sfx);
            }
            for _ in 0..200 {
                s.fill(&mut buf);
                assert!(buf.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "mood {k}");
            }
        }
        assert!(s.voices.len() <= 32);
    }
}

#[cfg(test)]
mod preview {
    use super::*;

    /// `cargo test --release preview -- --ignored` writes a WAV of every mood and effect to
    /// the system temp folder, to listen to while tuning.
    #[test]
    #[ignore]
    fn write_preview() {
        let sr = 22050.0;
        let mut s = Synth::new(sr);
        s.mode = 0;
        let mut out = Vec::new();
        let mut buf = vec![0.0; 1024];
        for m in [Mood::Title, Mood::Village, Mood::Crypt, Mood::Grotto, Mood::Vault, Mood::Combat, Mood::Frost, Mood::Forge, Mood::Temple] {
            s.music.next = m;
            for _ in 0..(sr as usize * 16 / 1024) {
                s.fill(&mut buf);
                out.extend_from_slice(&buf);
            }
        }
        s.music.next = Mood::Title;
        s.mode = 1;
        let all = [Sfx::Tap, Sfx::Page, Sfx::Hit, Sfx::Hurt, Sfx::Block, Sfx::Whoosh, Sfx::Coin, Sfx::Eat, Sfx::Pickup, Sfx::Door, Sfx::Steps, Sfx::Spore, Sfx::Anvil, Sfx::Victory, Sfx::Death, Sfx::Bell];
        for sfx in all {
            s.play(sfx);
            for _ in 0..(sr as usize * 3 / 2 / 1024) {
                s.fill(&mut buf);
                out.extend_from_slice(&buf);
            }
        }
        let mut w = Vec::new();
        let n = out.len() as u32 * 2;
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&(36 + n).to_le_bytes());
        w.extend_from_slice(b"WAVEfmt ");
        w.extend_from_slice(&16u32.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&(sr as u32).to_le_bytes());
        w.extend_from_slice(&(sr as u32 * 2).to_le_bytes());
        w.extend_from_slice(&2u16.to_le_bytes());
        w.extend_from_slice(&16u16.to_le_bytes());
        w.extend_from_slice(b"data");
        w.extend_from_slice(&n.to_le_bytes());
        for x in out {
            w.extend_from_slice(&((x * 32767.0) as i16).to_le_bytes());
        }
        std::fs::write(std::env::temp_dir().join("lineage_below_preview.wav"), w).unwrap();
    }
}
