//! Renders a reading scene to little-endian Float32 stereo at 48 kHz.
//! `plain` omits the cues. The `reading-sketch` feature enables the matched
//! alternate place and the music-only witness.

use std::io::{self, Write};
use traceline_score::{
    seed_from_text, Intensity, Scene, SoundEngine, SoundEvent, SoundState, Style,
};

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let scene = args.next().as_deref().and_then(Scene::named);
    let style = args.next().as_deref().and_then(Style::named);
    let (Some(scene), Some(style)) = (scene, style) else {
        return Err(io::Error::other(
            "usage: reading_sketch SCENE STYLE [plain] [--intensity 1..5] [--variant b | --no-place]",
        ));
    };
    let mut plain = false;
    let mut level = Intensity::new(3).unwrap();
    let mut alternate = false;
    let mut no_place = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "plain" => plain = true,
            "--intensity" => {
                level = args
                    .next()
                    .and_then(|n| n.parse().ok())
                    .and_then(Intensity::new)
                    .ok_or_else(|| io::Error::other("write --intensity followed by 1 through 5"))?;
            }
            "--variant" if args.next().as_deref() == Some("b") => alternate = true,
            "--no-place" => no_place = true,
            _ => return Err(io::Error::other(format!("unknown sketch option: {arg}"))),
        }
    }
    let new_place = matches!(scene, Scene::Train | Scene::Sousmarin | Scene::Laboratoire);
    if (alternate || no_place) && !new_place {
        return Err(io::Error::other(
            "this comparison is only for the three synthetic places",
        ));
    }
    let rate = 48_000u32;
    let state = SoundState {
        scene,
        style,
        seed: seed_from_text("4f2a91"),
        intensity: level,
        silence: false,
    };
    #[cfg(feature = "reading-sketch")]
    let session = SoundEngine::prepare_sketch(rate, state, alternate, no_place);
    #[cfg(not(feature = "reading-sketch"))]
    let session = {
        if alternate || no_place {
            return Err(io::Error::other(
                "enable --features reading-sketch to compare places",
            ));
        }
        SoundEngine::prepare(rate, state)
    };
    let (mut control, mut audio) = session.unwrap();
    if !plain && !no_place {
        use SoundEvent::*;
        let cues: &[SoundEvent] = if new_place {
            &[Aiguillage, Trompe, Plongeon, Bulles, Arc]
        } else {
            &[
                Battement, PluieDebut, PluieFin, Cloche, Craquement, Porte, Pas, Alarme,
            ]
        };
        for (index, cue) in cues.iter().copied().enumerate() {
            control
                .trigger_at((2 + 2 * index as u64) * u64::from(rate), cue)
                .unwrap();
        }
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut samples = [0.0; 1024];
    let mut bytes = [0; 4096];
    let mut left = if new_place { 24 } else { 20 } * rate as usize;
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
