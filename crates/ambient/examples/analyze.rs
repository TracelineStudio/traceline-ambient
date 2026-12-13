//! A workbench: measures WAV files and prints them side by side, to compare
//! a rendered piece with a reference recording.
//!
//! ```text
//! cargo run -p traceline-score --release --example analyze -- \
//!     target/ambient/7-neutral.wav target/ambient/refs/some-track.wav
//! ```
//!
//! To measure part of a file, add `@FROM-TO` in seconds to its name, as in
//! `track.wav@0-25`: the first 25 seconds. The same file may be given
//! several times with different excerpts, to compare them.
//!
//! It reads 16-, 24- and 32-bit PCM and 32-bit float WAV, mono or stereo.
//!
//! The spectrum is that of the two sides added together. For a render
//! placed for headphones that is not what is heard: a sound reaching the
//! two ears a fraction of a millisecond apart is hollowed out when the two
//! are added, and its bands read several decibels low where no ear hears
//! a hollow. Compare such a render one ear at a time.
//! Convert anything else first, for instance on macOS:
//! `afconvert -f WAVE -d LEI16 track.m4a track.wav`.
//!
//! What it measures is the *mix*, not the music: how loud, how the energy
//! is spread from bass to treble, how wide, how much it moves. Those are
//! the properties that make a recording sound finished, and they can be
//! compared between pieces that share no note. It cannot say whether
//! either piece is beautiful.

use std::f64::consts::PI;
use std::fs;

const WINDOW: usize = 4096;
const HOP: usize = 2048;

/// Octave bands by their centre, in hertz.
const BANDS: [f64; 10] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];

struct Sound {
    rate: f64,
    left: Vec<f32>,
    right: Vec<f32>,
}

fn read_wav(path: &str) -> Result<Sound, String> {
    let bytes = fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(format!("{path}: not a WAV file"));
    }
    let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let u32_at =
        |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let (mut format, mut channels, mut rate, mut bits) = (0u16, 0usize, 0u32, 0usize);
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32_at(at + 4) as usize;
        let body = at + 8;
        let end = (body + size).min(bytes.len());
        match &bytes[at..at + 4] {
            b"fmt " if size >= 16 => {
                format = u16_at(body);
                channels = usize::from(u16_at(body + 2));
                rate = u32_at(body + 4);
                bits = usize::from(u16_at(body + 14));
                // The extensible form names the real format further on.
                if format == 0xFFFE && size >= 26 {
                    format = u16_at(body + 24);
                }
            }
            b"data" => {
                if channels == 0 || !matches!((format, bits), (1, 16 | 24 | 32) | (3, 32)) {
                    return Err(format!("{path}: unsupported format {format}, {bits} bits"));
                }
                let width = bits / 8;
                let sample = |at: usize| -> f32 {
                    let b = &bytes[at..at + width];
                    match (format, bits) {
                        (3, _) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                        (_, 16) => f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0,
                        (_, 24) => {
                            (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0
                        }
                        _ => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
                    }
                };
                let frame = width * channels;
                let frames = (end - body) / frame;
                let mut left = Vec::with_capacity(frames);
                let mut right = Vec::with_capacity(frames);
                for index in 0..frames {
                    let start = body + index * frame;
                    left.push(sample(start));
                    right.push(sample(start + if channels > 1 { width } else { 0 }));
                }
                return Ok(Sound {
                    rate: f64::from(rate),
                    left,
                    right,
                });
            }
            _ => {}
        }
        at = body + size + (size & 1);
    }
    Err(format!("{path}: no audio data"))
}

/// In-place radix-2 Fourier transform of `WINDOW` complex values.
fn fourier(real: &mut [f64], imaginary: &mut [f64]) {
    let n = real.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            real.swap(i, j);
            imaginary.swap(i, j);
        }
    }
    let mut span = 2;
    while span <= n {
        let angle = -2.0 * PI / span as f64;
        let (step_r, step_i) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(span) {
            let (mut wr, mut wi) = (1.0, 0.0);
            for k in 0..span / 2 {
                let (a, b) = (start + k, start + k + span / 2);
                let (tr, ti) = (
                    real[b] * wr - imaginary[b] * wi,
                    real[b] * wi + imaginary[b] * wr,
                );
                real[b] = real[a] - tr;
                imaginary[b] = imaginary[a] - ti;
                real[a] += tr;
                imaginary[a] += ti;
                (wr, wi) = (wr * step_r - wi * step_i, wr * step_i + wi * step_r);
            }
        }
        span *= 2;
    }
}

fn decibels(power: f64) -> f64 {
    10.0 * power.max(1e-20).log10()
}

struct Measures {
    name: String,
    rows: Vec<(&'static str, String)>,
}

fn measure(given: &str) -> Result<Measures, String> {
    // `file.wav@from-to` measures only that excerpt, in seconds.
    let (path, excerpt) = match given.rsplit_once('@') {
        Some((path, range)) => {
            let bounds = range
                .split_once('-')
                .and_then(|(from, to)| Some((from.parse::<f64>().ok()?, to.parse::<f64>().ok()?)))
                .filter(|(from, to)| *from >= 0.0 && to > from)
                .ok_or_else(|| format!("{given}: an excerpt is written @FROM-TO, in seconds"))?;
            (path, Some(bounds))
        }
        None => (given, None),
    };
    let mut sound = read_wav(path)?;
    if let Some((from, to)) = excerpt {
        let end = ((to * sound.rate) as usize).min(sound.left.len());
        let start = ((from * sound.rate) as usize).min(end);
        sound.left = sound.left[start..end].to_vec();
        sound.right = sound.right[start..end].to_vec();
    }
    let frames = sound.left.len();
    if frames < WINDOW * 4 {
        return Err(format!("{path}: too short to measure"));
    }
    let mut rows: Vec<(&'static str, String)> = Vec::new();
    let mut row = |label: &'static str, value: String| rows.push((label, value));

    row(
        "length (min)",
        format!("{:.1}", frames as f64 / sound.rate / 60.0),
    );
    row("sample rate (kHz)", format!("{:.1}", sound.rate / 1000.0));

    // Level.
    let (mut peak, mut energy) = (0.0f64, 0.0f64);
    let (mut mid_energy, mut side_energy) = (0.0f64, 0.0f64);
    let (mut ll, mut rr, mut lr) = (0.0f64, 0.0f64, 0.0f64);
    for (l, r) in sound.left.iter().zip(&sound.right) {
        let (l, r) = (f64::from(*l), f64::from(*r));
        peak = peak.max(l.abs()).max(r.abs());
        energy += l * l + r * r;
        mid_energy += (l + r) * (l + r) / 4.0;
        side_energy += (l - r) * (l - r) / 4.0;
        ll += l * l;
        rr += r * r;
        lr += l * r;
    }
    let rms = energy / (2 * frames) as f64;
    row("peak (dBFS)", format!("{:.1}", decibels(peak * peak)));
    row("level, RMS (dBFS)", format!("{:.1}", decibels(rms)));
    row("crest (dB)", format!("{:.1}", decibels(peak * peak / rms)));

    // As a streaming service measures it: the ear's weighting with the
    // silences left out, and the peaks between the samples.
    let pairs: Vec<f32> = sound
        .left
        .iter()
        .zip(&sound.right)
        .flat_map(|(l, r)| [*l, *r])
        .collect();
    let mut meter = traceline_score::finish::Meter::new(sound.rate);
    meter.hear(&pairs);
    row("loudness (LUFS)", format!("{:.1}", meter.loudness()));
    row(
        "true peak (dB)",
        format!("{:.1}", traceline_score::finish::true_peak(&pairs)),
    );

    // How much the level breathes: the spread of three-second loudness.
    let window = (3.0 * sound.rate) as usize;
    let mut loudness: Vec<f64> = sound
        .left
        .chunks_exact(window)
        .zip(sound.right.chunks_exact(window))
        .map(|(l, r)| {
            let sum: f64 = l.iter().zip(r).map(|(l, r)| f64::from(l * l + r * r)).sum();
            decibels(sum / (2 * window) as f64)
        })
        .collect();
    loudness.sort_by(f64::total_cmp);
    // An excerpt of a few seconds has too few windows for a range.
    let range = if loudness.len() >= 4 {
        let at = |share: f64| loudness[((loudness.len() - 1) as f64 * share) as usize];
        format!("{:.1}", at(0.95) - at(0.10))
    } else {
        "-".to_string()
    };
    row("loudness range (dB)", range);

    // Width.
    row(
        "L/R correlation",
        format!("{:.2}", lr / (ll * rr).sqrt().max(1e-20)),
    );
    row(
        "side vs mid (dB)",
        format!("{:.1}", decibels(side_energy / mid_energy.max(1e-20))),
    );

    // Spectrum of the mid signal, averaged over the whole file, and how
    // much it changes from one window to the next.
    let hann: Vec<f64> = (0..WINDOW)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / WINDOW as f64).cos())
        .collect();
    let bins = WINDOW / 2;
    let mut average = vec![0.0f64; bins];
    let mut previous = vec![0.0f64; bins];
    let (mut flux, mut windows) = (0.0f64, 0usize);
    let (mut real, mut imaginary) = (vec![0.0; WINDOW], vec![0.0; WINDOW]);
    let mut start = 0;
    while start + WINDOW <= frames {
        for i in 0..WINDOW {
            let mid = 0.5 * f64::from(sound.left[start + i] + sound.right[start + i]);
            real[i] = mid * hann[i];
            imaginary[i] = 0.0;
        }
        fourier(&mut real, &mut imaginary);
        let mut magnitude: Vec<f64> = (0..bins)
            .map(|i| (real[i] * real[i] + imaginary[i] * imaginary[i]).sqrt())
            .collect();
        for (sum, m) in average.iter_mut().zip(&magnitude) {
            *sum += m * m;
        }
        let norm = magnitude.iter().map(|m| m * m).sum::<f64>().sqrt();
        if norm > 1e-9 {
            for m in &mut magnitude {
                *m /= norm;
            }
            if windows > 0 {
                flux += magnitude
                    .iter()
                    .zip(&previous)
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum::<f64>()
                    .sqrt();
            }
            previous.copy_from_slice(&magnitude);
            windows += 1;
        }
        start += HOP;
    }
    let hz_per_bin = sound.rate / WINDOW as f64;
    let total: f64 = average.iter().skip(1).sum();

    let centroid = average
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, p)| i as f64 * hz_per_bin * p)
        .sum::<f64>()
        / total;
    row("centroid (Hz)", format!("{centroid:.0}"));
    let mut running = 0.0;
    let rolloff = average
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, p)| {
            running += **p;
            running >= 0.99 * total
        })
        .map_or(0.0, |(i, _)| i as f64 * hz_per_bin);
    row("99% of energy below (Hz)", format!("{rolloff:.0}"));
    let share_above = |hz: f64| {
        let from = (hz / hz_per_bin) as usize;
        decibels(average.iter().skip(from).sum::<f64>() / total)
    };
    row(
        "energy above 2 kHz (dB)",
        format!("{:.1}", share_above(2_000.0)),
    );
    row(
        "energy above 6 kHz (dB)",
        format!("{:.1}", share_above(6_000.0)),
    );

    // Noise-like (near 1) or made of a few pure tones (near 0), between
    // 100 Hz and 10 kHz.
    let (from, to) = (
        (100.0 / hz_per_bin) as usize,
        (10_000.0 / hz_per_bin) as usize,
    );
    let span = &average[from.max(1)..to.min(bins)];
    let log_mean = span.iter().map(|p| p.max(1e-30).ln()).sum::<f64>() / span.len() as f64;
    let mean = span.iter().sum::<f64>() / span.len() as f64;
    row(
        "flatness (0 tones, 1 noise)",
        format!("{:.4}", log_mean.exp() / mean),
    );
    row(
        "spectral movement",
        format!("{:.3}", flux / windows.max(1) as f64),
    );

    // Energy per octave, against the whole.
    let mut band_levels = Vec::new();
    for centre in BANDS {
        let (low, high) = (centre / 2f64.sqrt(), centre * 2f64.sqrt());
        if low >= sound.rate / 2.0 {
            band_levels.push(f64::NAN);
            continue;
        }
        let (from, to) = ((low / hz_per_bin) as usize, (high / hz_per_bin) as usize);
        let power: f64 = average[from.max(1).min(bins)..to.min(bins)].iter().sum();
        band_levels.push(decibels(power / total));
    }
    // The slope from 63 Hz to 8 kHz. Equal energy per octave (pink noise)
    // reads 0; most finished mixes fall a little.
    let points: Vec<(f64, f64)> = band_levels[1..9]
        .iter()
        .enumerate()
        .filter(|(_, level)| level.is_finite())
        .map(|(octave, level)| (octave as f64, *level))
        .collect();
    let n = points.len() as f64;
    let (sx, sy) = points
        .iter()
        .fold((0.0, 0.0), |(sx, sy), (x, y)| (sx + x, sy + y));
    let slope = points
        .iter()
        .map(|(x, y)| (x - sx / n) * (y - sy / n))
        .sum::<f64>()
        / points
            .iter()
            .map(|(x, _)| (x - sx / n) * (x - sx / n))
            .sum::<f64>();
    row("tilt (dB/octave, pink = 0)", format!("{slope:.1}"));
    const LABELS: [&str; 10] = [
        "  31 Hz band (dB)",
        "  63 Hz",
        "  125 Hz",
        "  250 Hz",
        "  500 Hz",
        "  1 kHz",
        "  2 kHz",
        "  4 kHz",
        "  8 kHz",
        "  16 kHz",
    ];
    for (label, level) in LABELS.into_iter().zip(band_levels) {
        row(label, format!("{level:.1}"));
    }

    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.strip_suffix(".wav").unwrap_or(name);
    // An excerpt is named by its bounds, which is what tells two columns
    // of the same file apart.
    let name = match excerpt {
        Some((from, to)) => format!("{}@{from}-{to}", name.chars().take(8).collect::<String>()),
        None => name.to_string(),
    };
    Ok(Measures {
        name: name.chars().take(16).collect(),
        rows,
    })
}

fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: analyze FILE.wav[@FROM-TO] [FILE.wav[@FROM-TO] ...]");
        std::process::exit(2);
    }
    let mut columns = Vec::new();
    for path in &paths {
        match measure(path) {
            Ok(measures) => columns.push(measures),
            Err(error) => eprintln!("{error}"),
        }
    }
    let Some(first) = columns.first() else {
        std::process::exit(1);
    };
    print!("{:<28}", "");
    for column in &columns {
        print!("{:>17}", column.name);
    }
    println!();
    for (index, (label, _)) in first.rows.iter().enumerate() {
        print!("{label:<28}");
        for column in &columns {
            print!("{:>17}", column.rows[index].1);
        }
        println!();
    }
}
