//! Renders the reading cues over a scene to little-endian Float32 stereo
//! at 48 kHz on stdout. Pass `plain` as the last argument for the same
//! music without the cues.

use std::io::{self, Write};
use traceline_ambient::{
    seed_from_text, Intensity, Scene, SoundEngine, SoundEvent, SoundState, Style,
};

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let scene = args.next().as_deref().and_then(Scene::named);
    let style = args.next().as_deref().and_then(Style::named);
    let plain = match args.next().as_deref() {
        None => false,
        Some("plain") => true,
        Some(_) => return Err(io::Error::other("expected 'plain' or no third argument")),
    };
    let (Some(scene), Some(style), None) = (scene, style, args.next()) else {
        return Err(io::Error::other(
            "usage: reading_sketch SCENE STYLE [plain]",
        ));
    };
    let rate = 48_000u32;
    let (mut control, mut audio) = SoundEngine::prepare(
        rate,
        SoundState {
            scene,
            style,
            seed: seed_from_text("4f2a91"),
            intensity: Intensity::new(3).unwrap(),
            silence: false,
        },
    )
    .unwrap();
    if !plain {
        use SoundEvent::*;
        for (index, cue) in [
            Battement, PluieDebut, PluieFin, Cloche, Craquement, Porte, Pas, Alarme,
        ]
        .into_iter()
        .enumerate()
        {
            control
                .trigger_at((2 + 2 * index as u64) * u64::from(rate), cue)
                .unwrap();
        }
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut samples = [0.0; 1024];
    let mut bytes = [0; 4096];
    let mut left = 20 * rate as usize;
    while left != 0 {
        let count = left.min(samples.len() / 2);
        audio.render(&mut samples[..count * 2]);
        for (sample, bytes) in samples
            .iter()
            .zip(bytes.as_chunks_mut::<4>().0)
            .take(count * 2)
        {
            bytes.copy_from_slice(&sample.to_le_bytes());
        }
        out.write_all(&bytes[..count * 8])?;
        left -= count;
    }
    out.flush()
}
