//! Independent PCM reference for the Kotlin Attic APK's emulator check.

use std::io::{self, Write};
use traceline_ambient::{AmbientConfig, AmbientEngine, Piece};

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let text = std::fs::read_to_string(args.next().expect("score file"))?;
    let sample_rate = args.next().expect("sample rate").parse().expect("Hz");
    let seed = args.next().expect("seed").parse().expect("64-bit seed");
    let seconds: usize = args
        .next()
        .expect("seconds")
        .parse()
        .expect("whole seconds");
    let piece = Piece::parse(&text).expect("valid score");
    let config = AmbientConfig {
        sample_rate,
        seed,
        ..AmbientConfig::default()
    };
    let mut engine = AmbientEngine::with_piece(config, piece);
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    let mut pcm = [0.0f32; 2 * 257];
    let mut remaining = seconds * sample_rate as usize;
    while remaining > 0 {
        let frames = remaining.min(pcm.len() / 2);
        let samples = &mut pcm[..2 * frames];
        engine.render(samples);
        for sample in samples {
            stdout.write_all(&sample.to_le_bytes())?;
        }
        remaining -= frames;
    }
    stdout.flush()
}
