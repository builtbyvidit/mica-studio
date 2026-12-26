//! A small stereo score generator. Work is bounded by active voices and delay lines,
//! not song length. Timing and random variations are reproducible for each seed.
use super::*;
use std::f32::consts::TAU;

const RATE: u32 = 32_000;
const SR: f32 = RATE as f32;
const BANK: [(&str, &str, &str, f64); 6] = [
    (
        "horizon",
        "Horizon",
        "Open guitar arpeggios, warm strings and a driving travel beat",
        104.,
    ),
    (
        "lofi",
        "Late Train",
        "Swung drums, brushed hats and soft electric keys",
        78.,
    ),
    (
        "pulse",
        "Night Shift",
        "Four on the floor with a pulsing synth bass",
        122.,
    ),
    (
        "noir",
        "Low Light",
        "Cinematic minor chords, deep hits and a sparse bell",
        72.,
    ),
    (
        "glass",
        "Daybreak",
        "Bright mallets and light syncopated percussion",
        114.,
    ),
    (
        "drift",
        "Still Water",
        "Slow evolving pads and distant, unmetered chimes",
        62.,
    ),
];
const FX: [(&str, &str, &str, f64); 8] = [
    ("whoosh", "Air sweep", "Short, wide transition", 0.74),
    (
        "impact",
        "Low impact",
        "Sub drop with a metallic tail",
        1.55,
    ),
    ("chime", "Glass chime", "Two ringing notes", 1.7),
    ("click", "Soft click", "Short mechanical tick", 0.10),
    ("riser", "Lift", "Rising noise and tuned overtones", 2.90),
    ("pop", "Bubble pop", "Quick upward pitch bend", 0.25),
    ("tape", "Tape stop", "A motor slowing to a halt", 0.88),
    (
        "shutter",
        "Camera shutter",
        "Two close mechanical snaps",
        0.39,
    ),
];
pub fn moods() -> Vec<Mood> {
    BANK.iter()
        .map(|&(id, name, about, bpm)| Mood {
            id: id.into(),
            name: name.into(),
            about: about.into(),
            bpm,
        })
        .collect()
}
pub fn effects() -> Vec<Effect> {
    FX.iter()
        .map(|&(id, name, about, _)| Effect {
            id: id.into(),
            name: name.into(),
            about: about.into(),
        })
        .collect()
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self((seed ^ 0x9e3779b97f4a7c15).max(1))
    }
    fn next(&mut self) -> u32 {
        let mut v = self.0;
        v ^= v << 13;
        v ^= v >> 7;
        v ^= v << 17;
        self.0 = v;
        (v >> 32) as u32
    }
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16777216.
    }
    fn noise(&mut self) -> f32 {
        self.unit() * 2. - 1.
    }
}
fn write_wave(
    out: &Path,
    seconds: f64,
    mut sample: impl FnMut(u32) -> [f32; 2],
) -> Result<(), String> {
    let frames = (seconds * RATE as f64).round() as u32;
    let bytes = frames * 4;
    let mut save = || -> io::Result<()> {
        let mut f = io::BufWriter::with_capacity(65536, fs::File::create(out)?);
        f.write_all(b"RIFF")?;
        f.write_all(&(bytes + 36).to_le_bytes())?;
        f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
        f.write_all(&RATE.to_le_bytes())?;
        f.write_all(&(RATE * 4).to_le_bytes())?;
        f.write_all(b"\x04\0\x10\0data")?;
        f.write_all(&bytes.to_le_bytes())?;
        for frame in 0..frames {
            let fade = 1f32
                .min(frame as f32 / 72.)
                .min((frames - 1 - frame) as f32 / 180.);
            for x in sample(frame) {
                // Smooth saturation with headroom for the downstream audio mix.
                let gain = if x.abs() < 0.72 {
                    x
                } else {
                    x.signum() * (0.72 + 0.22 * (1. - 1. / (1. + (x.abs() - 0.72) / 0.22)))
                };
                f.write_all(&((gain * fade * 32767.) as i16).to_le_bytes())?;
            }
        }
        f.flush()
    };
    save().map_err(|_| "Could not write the WAV. Check the output directory and free space.".into())
}

struct Delay {
    samples: Vec<f32>,
    pos: usize,
    low: f32,
}
impl Delay {
    fn new(seconds: f32) -> Self {
        Self {
            samples: vec![0.; (seconds * SR) as usize],
            pos: 0,
            low: 0.,
        }
    }
    fn tick(&mut self, x: f32, feedback: f32) -> f32 {
        let delayed = self.samples[self.pos];
        self.low += 0.24 * (delayed - self.low);
        self.samples[self.pos] = x + self.low * feedback;
        self.pos += 1;
        if self.pos == self.samples.len() {
            self.pos = 0;
        }
        self.low
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Voice {
    Pad,
    Bass,
    Pluck,
    Keys,
    Bell,
    Kick,
    Snare,
    Hat,
}
struct Note {
    start: u32,
    end: u32,
    voice: Voice,
    hz: f32,
    left: f32,
    right: f32,
    env: f32,
    decay: f32,
    click: f32,
    attack: f32,
    release: f32,
}
impl Note {
    fn new(voice: Voice, start: f32, secs: f32, midi: i32, amp: f32, pan: f32) -> Self {
        let hz = 440. * 2f32.powf((midi - 69) as f32 / 12.);
        let (tau, attack, release): (f32, f32, f32) = match voice {
            Voice::Pad => (12., 0.42, 0.53),
            Voice::Bass => (1.5, 0.012, 0.07),
            Voice::Pluck => (0.20, 0.003, 0.08),
            Voice::Keys => (0.72, 0.009, 0.15),
            Voice::Bell => (0.46, 0.002, 0.24),
            Voice::Kick => (0.11, 0.001, 0.05),
            Voice::Snare => (0.08, 0.001, 0.03),
            Voice::Hat => (0.033, 0.001, 0.02),
        };
        Self {
            start: (start * SR) as u32,
            end: ((start + secs) * SR) as u32,
            voice,
            hz,
            left: amp * (1. - pan).sqrt(),
            right: amp * (1. + pan).sqrt(),
            env: 1.,
            decay: (-1. / (tau * SR)).exp(),
            click: 1.,
            attack: 1. / (attack * SR),
            release: 1. / (release * SR),
        }
    }
    fn tick(&mut self, n: u32, sine: &[f32], noise: f32, high: f32) -> f32 {
        let age = (n - self.start) as f32;
        let time = age / SR;
        let p = time * self.hz;
        let sin = |x: f32| sine[((x * 8192.) as usize) & 8191];
        let amp = self.env
            * (age * self.attack)
                .min(1.)
                .min((self.end - n) as f32 * self.release);
        let x = match self.voice {
            Voice::Pad => {
                0.49 * sin(p)
                    + 0.34 * sin(p * 1.0032 + 0.16)
                    + 0.22 * sin(p * 0.997)
                    + 0.10 * sin(p * 2.001)
            }
            Voice::Bass => sin(p) + 0.22 * sin(p * 2.) + 0.07 * sin(p * 3.),
            Voice::Pluck => {
                0.75 * sin(p)
                    + 0.31 * sin(2. * p)
                    + 0.19 * self.env * sin(3.006 * p)
                    + 0.12 * self.click * high
            }
            Voice::Keys => {
                sin(p + 0.2 + self.env * 0.10 * sin(p * 2.))
                    + 0.18 * sin(2.01 * p)
                    + 0.09 * sin(p * 0.998)
            }
            Voice::Bell => {
                0.77 * sin(p) + 0.25 * self.env * sin(2.003 * p) + 0.18 * self.env * sin(3.991 * p)
            }
            Voice::Kick => sin(47. * time + 2.12 * (1. - self.click)) + 0.09 * self.click * noise,
            Voice::Snare => {
                0.47 * sin(185. * time + 0.9 * (1. - self.click)) + 0.67 * noise + 0.16 * high
            }
            Voice::Hat => high * 0.88,
        };
        self.click *= 0.99835;
        self.env *= self.decay;
        amp * x
    }
}

fn arrange(bar: usize, style: usize, beat: f32, key: i32, rng: &mut Rng, notes: &mut Vec<Note>) {
    use Voice::*;
    // Diatonic, open voicings. Bass is arranged separately to keep the midrange clear.
    const CHORDS: [[i32; 5]; 7] = [
        [0, 4, 7, 12, 14],
        [2, 5, 9, 12, 16],
        [4, 7, 11, 14, 19],
        [5, 9, 12, 16, 19],
        [7, 11, 14, 17, 21],
        [9, 12, 16, 19, 23],
        [11, 14, 17, 21, 24],
    ];
    const PROGRESSIONS: [[usize; 8]; 6] = [
        [0, 4, 5, 3, 0, 4, 3, 3],
        [1, 4, 0, 5, 1, 4, 2, 5],
        [5, 3, 0, 4, 5, 3, 0, 4],
        [5, 5, 3, 1, 5, 2, 3, 4],
        [3, 0, 1, 4, 3, 0, 5, 4],
        [0, 3, 5, 4, 1, 3, 0, 0],
    ];
    let chord = CHORDS[PROGRESSIONS[style][bar % 8]];
    let offset = bar as f32 * 4.;
    let mut add = |v: Voice, b: f32, d: f32, midi: i32, a: f32, p: f32| {
        let start = (offset + b) * beat;
        notes.push(Note::new(v, start, d * beat, midi, a, p));
    };
    let root = key + chord[0];
    let bass = if root > 65 { root - 36 } else { root - 24 };
    if style != 2 {
        for (i, interval) in chord[..4].iter().enumerate() {
            let start = i as f32 * 0.017;
            let pad = if style == 1 { Keys } else { Pad };
            let amp = match style {
                1 => 0.065,
                5 => 0.104,
                3 => 0.092,
                _ => 0.058,
            };
            add(
                pad,
                start,
                4.6,
                key + interval - if i < 2 { 12 } else { 0 },
                amp,
                [-0.65, 0.72, 0.36, -0.31][i],
            );
        }
    }
    if style == 3 || style == 5 {
        add(
            Bass,
            0.,
            3.95,
            bass,
            if style == 5 { 0.10 } else { 0.19 },
            0.,
        );
        if style == 3 {
            add(Kick, 0., 1., 0, 0.4, 0.);
            if bar % 2 == 1 {
                add(Kick, 3.5, 0.5, 0, 0.2, 0.);
            }
        }
        for i in 0..3 {
            let pitch = key + chord[1 + rng.next() as usize % 4] + if i == 2 { 12 } else { 0 };
            add(
                Bell,
                i as f32 * 1.35 + rng.unit() * 0.32,
                2.8,
                pitch,
                if i == 0 { 0.11 } else { 0.065 },
                rng.noise() * 0.65,
            );
        }
        return;
    }
    let pulse = style == 2;
    let swing = if style == 1 { 0.066 } else { 0. };
    for i in 0..8 {
        let b = i as f32 * 0.5 + if i % 2 == 1 { swing } else { 0. };
        if pulse {
            if i % 2 == 0 {
                add(Kick, b, 0.92, 0, 0.41, 0.);
            } else {
                add(Bass, b, 0.47, bass, 0.23, 0.);
            }
        } else {
            if i == 0 || i == 4 {
                add(
                    Bass,
                    b,
                    1.90,
                    bass + if i == 4 && bar % 2 == 1 { 7 } else { 0 },
                    0.18,
                    0.,
                );
            }
            if i == 0 || i == 5 || (style != 1 && i == 4) || (bar % 4 == 3 && i == 7) {
                add(Kick, b, 0.8, 0, if i == 0 { 0.40 } else { 0.32 }, 0.);
            }
        }
        if i == 2 || i == 6 {
            add(
                Snare,
                b + 0.012,
                0.54,
                0,
                if style == 1 { 0.14 } else { 0.18 },
                0.09,
            );
        }
        if style == 4 && i == 3 {
            add(Snare, b + 0.23, 0.23, 0, 0.08, -0.2);
        }
        if i % 2 == 1 || !pulse {
            let amp = if i % 2 == 1 { 0.081 } else { 0.046 };
            add(Hat, b, 0.37, 0, amp * (0.8 + rng.unit() * 0.3), -0.38);
        }
        if style == 1 {
            if i == 3 || i == 6 {
                for j in 1..4 {
                    add(
                        Keys,
                        b + 0.018 * j as f32,
                        1.1,
                        key + chord[j],
                        0.059,
                        (j as f32 - 2.) * 0.44,
                    );
                }
            }
        } else {
            let pattern = if bar % 2 == 0 {
                [0, 2, 1, 3, 2, 1, 3, 2]
            } else {
                [0, 1, 2, 3, 1, 2, 4, 3]
            };
            let note = key + chord[pattern[i]];
            let voice = if style == 4 { Bell } else { Pluck };
            let strength = if i == 0 || i == 3 { 0.133 } else { 0.084 };
            add(
                voice,
                b,
                1.15,
                note,
                strength * (0.88 + rng.unit() * 0.21),
                if i % 2 == 0 { -0.38 } else { 0.38 },
            );
            if pulse && i % 2 == 1 {
                for j in 0..3 {
                    add(Keys, b, 0.36, key + chord[j], 0.05, (j as f32 - 1.) * 0.39);
                }
            }
        }
    }
    if bar % 4 != 3 {
        let voice = if style == 4 {
            Pluck
        } else if style == 1 {
            Keys
        } else {
            Bell
        };
        for (i, idx) in [2, 3, 1].into_iter().enumerate() {
            let at = [0., 1.5, 2.75][i];
            let midi = key + chord[if bar % 2 == 1 { 4 - idx } else { idx }] + 12;
            add(
                voice,
                at,
                1.6,
                midi,
                if i == 0 { 0.093 } else { 0.063 },
                rng.noise() * 0.41,
            );
        }
    }
}

pub fn compose(s: &Score, out: &Path) -> Result<(), String> {
    if !(0.25..=1800.).contains(&s.seconds) {
        return Err("Choose a music length between 0.25 seconds and 30 minutes.".into());
    }
    let style = BANK
        .iter()
        .position(|b| b.0 == s.mood)
        .ok_or("Select one of the listed music moods.")?;
    let bpm = if s.bpm == 0. { BANK[style].3 } else { s.bpm };
    if !(40.0..=200.).contains(&bpm) {
        return Err("Choose 40 to 200 BPM, or 0 for the mood default.".into());
    }
    let beat = 60. / bpm as f32;
    let mut rng = Rng::new(s.seed);
    let key = [60, 62, 58, 63, 59, 65][rng.next() as usize % 6];
    let mut noise = Rng::new(s.seed.wrapping_add(37));
    let sine = (0..8192)
        .map(|i| (TAU * i as f32 / 8192.).sin())
        .collect::<Vec<_>>();
    let mut left = Delay::new(beat * 0.75);
    let mut right = Delay::new(beat * 0.5);
    let mut room_l = Delay::new(0.0813);
    let mut room_r = Delay::new(0.0934);
    let mut notes = Vec::with_capacity(70);
    let mut bar = 0;
    let mut last = 0.;
    let seconds = s.seconds as f32;
    write_wave(out, s.seconds, |frame| {
        if frame >= (bar as f32 * 4. * beat * SR) as u32 {
            notes.retain(|v: &Note| v.end > frame);
            arrange(bar, style, beat, key, &mut rng, &mut notes);
            bar += 1;
        }
        let raw = noise.noise();
        let high = raw - last;
        last = raw;
        let (mut l, mut r, mut send_l, mut send_r) = (0., 0., 0., 0.);
        for note in &mut notes {
            if frame < note.start || frame >= note.end {
                continue;
            }
            let x = note.tick(frame, &sine, raw, high);
            l += x * note.left;
            r += x * note.right;
            if !matches!(note.voice, Voice::Kick | Voice::Bass | Voice::Hat) {
                send_l += x * note.left;
                send_r += x * note.right;
            }
        }
        let wet = if style == 3 || style == 5 { 0.43 } else { 0.21 };
        l += left.tick(send_r, 0.35) * wet + room_l.tick(send_l, 0.6) * 0.16;
        r += right.tick(send_l, 0.35) * wet + room_r.tick(send_r, 0.6) * 0.16;
        if style == 1 {
            l += raw * 0.004;
            r += raw * 0.004;
        }
        let t = frame as f32 / SR;
        let fade = ((seconds - t) / (seconds * 0.19).min(1.4)).clamp(0., 1.);
        let gain = fade * (2. - fade) * if style >= 3 { 1.26 } else { 1.07 };
        [l * gain, r * gain]
    })
}

pub fn effect(id: &str, seed: u64, out: &Path) -> Result<(), String> {
    let seconds = FX
        .iter()
        .find(|fx| fx.0 == id)
        .ok_or("Select an available sound effect.")?
        .3;
    let mut rng = Rng::new(seed);
    let detune = 1. + rng.noise() * 0.045;
    let mut filter = 0.;
    let mut slow = 0.;
    let mut delay = Delay::new(0.012);
    write_wave(out, seconds, |frame| {
        let time = frame as f32 / SR;
        let t = time * detune;
        let p = time / seconds as f32;
        let sin = |x: f32| (TAU * x).sin();
        let noise = rng.noise();
        filter += (noise - filter)
            * match id {
                "whoosh" => 0.04 + 0.39 * (1. - p),
                "riser" => 0.02 + 0.65 * p * p,
                _ => 0.46,
            };
        slow += (filter - slow) * 0.06;
        let air = filter - slow;
        let x = match id {
            "whoosh" => air * 1.13 * (-((p - 0.46) * 5.5).powi(2)).exp(),
            "impact" => {
                0.72 * sin(38. * t + 4.7 * (1. - (-22. * t).exp())) * (-4.6 * t).exp()
                    + air * (-13. * t).exp()
                    + 0.1 * sin(221. * t) * (-3. * t).exp()
            }
            "chime" => {
                let tone = |age: f32, f: f32| {
                    if age < 0. {
                        0.
                    } else {
                        (sin(age * f) + 0.19 * sin(age * f * 2.006) + 0.07 * sin(age * f * 4.03))
                            * 0.40
                            * (-3.9 * age).exp()
                            * (age * 250.).min(1.)
                    }
                };
                tone(t, 830.6) + tone(t - 0.13, 1244.5)
            }
            "click" => (0.72 * sin(1210. * t) + 0.69 * air) * (-93. * t).exp(),
            "riser" => {
                (air + 0.18 * sin(90. * t + 24. * t * t * t)
                    + 0.06 * sin(181. * t + 48. * t * t * t))
                    * p
                    * p
                    * ((1. - p) * 28.).min(1.)
            }
            "pop" => sin(245. * t + 2500. * t * t) * (-24. * t).exp() * 0.73,
            "tape" => {
                (0.36 * sin(492. * t - 268. * t * t)
                    + 0.21 * sin(739. * t - 402. * t * t)
                    + 0.12 * air)
                    * (1. - p).sqrt()
            }
            "shutter" => [0., 0.024, 0.153, 0.183]
                .iter()
                .map(|&on| {
                    let age = t - on;
                    if age < 0. {
                        0.
                    } else {
                        (air * 0.89 + sin(342. * age) * 0.27 + sin(940. * age) * 0.11)
                            * (-61. * age).exp()
                    }
                })
                .sum(),
            _ => 0.,
        };
        let pan = if id == "whoosh" { (p - 0.48) * 1.3 } else { 0. };
        [x * (1. - pan), x * (0.94 + pan) + 0.17 * delay.tick(x, 0.1)]
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_bank() {
        let path = env::temp_dir().join(format!("mica-synth-{}.wav", std::process::id()));
        let check = |file: &Path| {
            let bytes = fs::read(file).unwrap();
            assert_eq!(&bytes[..4], b"RIFF");
            assert_eq!(
                u32::from_le_bytes(bytes[40..44].try_into().unwrap()) as usize,
                bytes.len() - 44
            );
            let mut rms = 0.;
            let mut peak = 0f64;
            for b in bytes[44..].chunks_exact(2) {
                let x = i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.;
                rms += x * x;
                peak = peak.max(x.abs());
            }
            rms = (rms / ((bytes.len() - 44) / 2) as f64).sqrt();
            eprintln!(
                "RMS {:.1} dB, peak {:.1} dB",
                20. * rms.log10(),
                20. * peak.log10()
            );
            assert!((0.01..0.4).contains(&rms));
            assert!(peak < 0.96);
            bytes
        };
        for m in moods() {
            let score = Score {
                mood: m.id,
                seconds: 5.,
                bpm: 0.,
                seed: 3,
            };
            compose(&score, &path).unwrap();
            let bytes = check(&path);
            if score.mood == "horizon" {
                compose(&score, &path).unwrap();
                assert_eq!(fs::read(&path).unwrap(), bytes);
            }
        }
        for e in effects() {
            effect(&e.id, 2, &path).unwrap();
            check(&path);
        }
        fs::remove_file(path).unwrap();
    }
}
