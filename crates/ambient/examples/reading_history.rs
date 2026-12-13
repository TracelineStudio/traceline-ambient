//! Historical reading PCM on stdout. Build this same source against each
//! revision under comparison, on the same target, then compare the bytes.

use std::io::{self, Write};
use traceline_score::{
    seed_from_text, Intensity, Scene, SoundEngine, SoundEvent, SoundState, Style, Transition,
};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let scenes = [
        "polar", "thriller", "scifi", "grotte", "taverne", "feucamp", "foret", "action",
    ];
    let cues = [
        "battement",
        "pluie_debut",
        "pluie_fin",
        "cloche",
        "craquement",
        "porte",
        "pas",
        "alarme",
    ];
    let mut pcm = [0.0_f32; 2 * 509];
    let mut bytes = [0; 8 * 509];
    for rate in [44_100, 48_000] {
        let second = u64::from(rate);
        for blocks in [&[256][..], &[7, 509, 64, 17][..]] {
            for i in 0..scenes.len() {
                for style in [Style::Ambient, Style::Folk, Style::Pulse, Style::Lofi] {
                    let state = SoundState {
                        scene: Scene::named(scenes[i]).unwrap(),
                        style,
                        seed: seed_from_text("Les quatre saisons"),
                        intensity: Intensity::new(3).unwrap(),
                        silence: false,
                    };
                    let next = SoundState {
                        scene: Scene::named(scenes[(i + 1) % scenes.len()]).unwrap(),
                        intensity: Intensity::new(5).unwrap(),
                        ..state
                    };
                    let (mut control, mut audio) = SoundEngine::prepare(rate, state).unwrap();
                    let change_at = second * 3 / 2 + 17;
                    assert_eq!(
                        control.apply_state_at(change_at, &next, Transition::Immediate),
                        Ok(change_at)
                    );
                    for (n, cue) in cues.into_iter().enumerate() {
                        let at = second / 4 + second * n as u64 / 3;
                        assert_eq!(
                            control.trigger_at(at, SoundEvent::named(cue).unwrap()),
                            Ok(at)
                        );
                    }
                    let mut left = 4 * rate as usize;
                    for block in blocks.iter().cycle() {
                        if left == 0 {
                            break;
                        }
                        let take = left.min(*block);
                        audio.render(&mut pcm[..2 * take]);
                        for (sample, bytes) in
                            pcm.iter().zip(bytes.as_chunks_mut::<4>().0).take(2 * take)
                        {
                            bytes.copy_from_slice(&sample.to_le_bytes());
                        }
                        out.write_all(&bytes[..8 * take])?;
                        left -= take;
                    }
                    assert_eq!(control.missed_cues(), 0);
                }
            }
        }
    }
    out.flush()
}
