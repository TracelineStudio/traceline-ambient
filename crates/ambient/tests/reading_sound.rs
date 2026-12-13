//! The Contes de Silicium contract is exercised through the public transport.

use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
use traceline_score::{
    intensity_from_level, seed_from_text, Intensity, ReadingScore, ReadingState, Scene,
    SoundControl, SoundEngine, SoundError, SoundEvent, SoundSource, SoundState, Style, Transition,
};

struct Counted;
thread_local! { static COUNTS: Cell<Option<[u64; 3]>> = const { Cell::new(None) }; }
#[global_allocator]
static ALLOC: Counted = Counted;

fn charged(index: usize) {
    let _ = COUNTS.try_with(|counts| {
        if let Some(mut n) = counts.get() {
            n[index] += 1;
            counts.set(Some(n));
        }
    });
}

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        charged(0);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        charged(1);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        charged(2);
        System.dealloc(ptr, layout)
    }
}

fn state() -> SoundState {
    SoundState {
        scene: Scene::SciFi,
        style: Style::Ambient,
        intensity: Intensity::new(3).unwrap(),
        seed: seed_from_text("4f2a91"),
        silence: false,
    }
}

fn session(rate: u32) -> (SoundControl, SoundEngine) {
    SoundEngine::prepare(rate, state()).unwrap()
}

fn bits(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits())
}

struct Track {
    audio: SoundEngine,
    pcm: Vec<f32>,
    blocks: &'static [usize],
    block: usize,
    heap: [u64; 3],
}

impl Track {
    fn to(&mut self, frame: u64) {
        let end = frame as usize * 2;
        let mut start = self.pcm.len();
        self.pcm.resize(end, 0.0);
        while start < end {
            let stop = (start + 2 * self.blocks[self.block % self.blocks.len()]).min(end);
            self.block += 1;
            COUNTS.set(Some([0; 3]));
            self.audio.render(&mut self.pcm[start..stop]);
            let n = COUNTS.replace(None).unwrap();
            for (total, got) in self.heap.iter_mut().zip(n) {
                *total += got;
            }
            start = stop;
        }
    }
}

fn timeline(rate: u32, blocks: &'static [usize]) -> (Vec<f32>, [u64; 3], u64) {
    use SoundEvent::*;
    use Transition::*;
    let (mut control, audio) = session(rate);
    let mut track = Track {
        audio,
        pcm: Vec::new(),
        blocks,
        block: 0,
        heap: [0; 3],
    };
    let r = u64::from(rate);
    let pulse = SoundState {
        style: Style::Pulse,
        seed: seed_from_text("chapitre deux"),
        ..state()
    };
    let folk = SoundState {
        style: Style::Folk,
        scene: Scene::Foret,
        ..pulse
    };
    let fire = SoundState {
        scene: Scene::Feucamp,
        intensity: Intensity::new(5).unwrap(),
        ..folk
    };
    let mute = SoundState {
        silence: true,
        ..fire
    };
    assert_eq!(control.apply_state_at(2 * r, &pulse, Phrase), Ok(2 * r));
    assert_eq!(
        control.apply_state_at(3 * r, &folk, Immediate),
        Err(SoundError::Busy)
    );
    for (i, event) in [
        Battement, PluieDebut, PluieFin, Cloche, Craquement, Porte, Pas, Alarme,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            control.trigger_at(r * (i as u64 + 1), event),
            Ok(r * (i as u64 + 1))
        );
    }
    track.to(13 * r);
    assert_eq!(control.trigger_at(1, Pas), Err(SoundError::Late));
    assert_eq!(
        control.apply_state_at(13 * r + 21, &folk, Lente),
        Ok(13 * r + 21)
    );
    track.to(24 * r);
    assert_eq!(
        control.apply_state_at(24 * r + 7, &fire, Immediate),
        Ok(24 * r + 7)
    );
    assert_eq!(
        control.apply_state_at(24 * r + 9, &mute, Immediate),
        Ok(24 * r + 9)
    );
    assert_eq!(control.trigger_at(24 * r + 24, Alarme), Ok(24 * r + 24));
    assert_eq!(control.apply_state_at(25 * r, &fire, Phrase), Ok(25 * r));
    assert_eq!(
        control.apply_state_at(25 * r + 7, &fire, Immediate),
        Ok(25 * r + 7)
    );
    track.to(26 * r);
    (track.pcm, track.heap, control.missed_cues())
}

#[test]
fn reading_timeline_is_bit_exact_without_callback_heap_activity() {
    for rate in [44_100, 48_000] {
        let (fixed, heap, missed) = timeline(rate, &[256]);
        let (mixed, heap_mixed, missed_mixed) = timeline(rate, &[7, 509, 64, 1024, 17]);
        assert!(bits(&fixed, &mixed), "{rate} Hz");
        assert_eq!(heap, [0; 3]);
        assert_eq!(heap_mixed, [0; 3]);
        assert_eq!((missed, missed_mixed), (1, 1));
        assert!(mixed.as_chunks::<2>().0.iter().any(|s| s[0] != s[1]));
        assert!(mixed
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() <= 1.0));
        println!("{rate} Hz: {} stereo frames equal bitwise, alloc/realloc/free {heap:?}/{heap_mixed:?}, {missed} suppressed cue", mixed.len() / 2);
    }
}

fn render(engine: &mut SoundEngine, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0; frames * 2];
    engine.render(&mut out);
    out
}

fn replacement_witness(rate: u32, target: SoundState, frames: usize) -> Vec<f32> {
    let (mut control, mut audio) = session(rate);
    control
        .apply_state_at(0, &target, Transition::Immediate)
        .unwrap();
    render(&mut audio, frames)
}

#[test]
fn immediate_continuity_rejects_an_abrupt_cut_in_the_same_music() {
    let r = 48_000;
    let switch = 4 * r as usize + 52_157;
    let fade = 2_400;
    let tail = 1_024;
    let (mut c, mut live) = session(r);
    let (_, mut old) = session(r);
    let next = SoundState {
        style: Style::Lofi,
        seed: seed_from_text("Le quai de nuit"),
        ..state()
    };
    c.apply_state_at(switch as u64, &next, Transition::Immediate)
        .unwrap();
    let actual = render(&mut live, switch + fade + tail);
    let before = render(&mut old, switch + fade + tail);
    let after = replacement_witness(r, next, fade + tail);
    assert!(bits(
        &actual[..2 * (switch + 1)],
        &before[..2 * (switch + 1)]
    ));
    assert!(bits(&actual[2 * (switch + fade)..], &after[2 * fade..]));
    let jump = |pcm: &[f32], at: usize| {
        (0..2)
            .map(|side| (pcm[2 * at + side] - pcm[2 * (at - 1) + side]).abs())
            .fold(0.0, f32::max)
    };
    let worst =
        |pcm: &[f32], lo: usize, hi: usize| (lo..hi).map(|at| jump(pcm, at)).fold(0.0, f32::max);
    let mut cut = before[..switch * 2].to_vec();
    cut.extend_from_slice(&after);
    let opening_reference = worst(&before, switch - 64, switch + 64).max(worst(&after, 1, 64));
    let opening = worst(&actual, switch - 64, switch + 64);
    let broken = worst(&cut, switch - 64, switch + 64);
    let opening_limit = opening_reference * 1.15 + 0.0001;
    let end = switch + fade;
    let ending_reference =
        worst(&before, end - 64, end + 64).max(worst(&after, fade - 64, fade + 64));
    let ending = worst(&actual, end - 64, end + 64);
    println!("50 ms: opening {opening:.6}, injected cut {broken:.6}, limit {opening_limit:.6}; ending {ending:.6}, witness {ending_reference:.6}");
    assert!(opening <= opening_limit && broken > opening_limit);
    assert!(ending <= ending_reference * 1.15 + 0.0001);
}

#[test]
fn silence_freezes_dsp_and_reverses_from_current_gain() {
    let r = 48_000;
    let n = 1_440;
    let at = 16_013;
    let unmute = 37_423;
    let mute = SoundState {
        silence: true,
        ..state()
    };
    let (mut c, mut live) = session(r);
    let (_, mut ref_audio) = session(r);
    c.apply_state_at(at as u64, &mute, Transition::Lente)
        .unwrap();
    c.apply_state_at(unmute as u64, &state(), Transition::Phrase)
        .unwrap();
    let actual = render(&mut live, unmute + n + 64);
    let reference = render(&mut ref_audio, at + n + n + 64);
    assert!(bits(&actual[..2 * (at + 1)], &reference[..2 * (at + 1)]));
    assert!(actual[2 * (at + n)..2 * unmute]
        .iter()
        .all(|sample| *sample == 0.0));
    assert!(bits(
        &actual[2 * (unmute + n)..],
        &reference[2 * (at + 2 * n)..]
    ));
    let (mut c, mut live) = session(r);
    let flip = at + n / 2;
    c.apply_state_at(at as u64, &mute, Transition::Immediate)
        .unwrap();
    c.apply_state_at(flip as u64, &state(), Transition::Immediate)
        .unwrap();
    let pcm = render(&mut live, flip + n + 1);
    assert!(bits(
        &pcm[2 * flip..2 * flip + 2],
        &[0.5 * reference[2 * flip], 0.5 * reference[2 * flip + 1]]
    ));
    assert!(bits(
        &pcm[2 * (flip + n)..],
        &reference[2 * (flip + n)..2 * (flip + n + 1)]
    ));
    println!("30 ms @ 48 kHz: {n} rendered frames to zero; exact resumed PCM; reversal starts at gain 0.5");
}

#[test]
fn cue_saturation_preserves_silence_capacity_and_weather() {
    let (mut c, mut audio) = session(48_000);
    let (_, mut witness) = session(48_000);
    for _ in 0..31 {
        assert_eq!(c.trigger_at(100, SoundEvent::PluieDebut), Ok(100));
    }
    assert_eq!(
        c.trigger_at(100, SoundEvent::PluieFin),
        Err(SoundError::Full)
    );
    assert_eq!(
        c.apply_state_at(
            48_000,
            &SoundState {
                silence: true,
                ..state()
            },
            Transition::Immediate
        ),
        Ok(48_000)
    );
    let pcm = render(&mut audio, 48_000);
    let no_cue = render(&mut witness, 48_000);
    assert_eq!(c.missed_cues(), 27);
    assert!(!bits(&pcm[202..60_000], &no_cue[202..60_000]));
    assert!(bits(&pcm[80_000..], &no_cue[80_000..]));
    assert!(render(&mut audio, 1500)[2880..].iter().all(|x| *x == 0.0));
    println!("31 queued cues, 4 sounding, 27 suppressed, silence accepted with a full cue lane; weather PCM unchanged after cues");
}

#[test]
fn exact_contract_values_and_names() {
    for (level, expected) in [(1, 0.0), (2, 0.25), (3, 0.5), (4, 0.75), (5, 1.0)] {
        assert_eq!(intensity_from_level(level), Some(expected));
    }
    for level in [i32::MIN, 0, 6, i32::MAX] {
        assert_eq!(intensity_from_level(level), None);
    }
    for (text, seed) in [
        ("", 0xcbf2_9ce4_8422_2325),
        ("4f2a91", 0x97e1_2fc4_17cf_2010),
        ("été", 0x009a_8f0e_88b5_1857),
        ("e\u{301}te\u{301}", 0x1223_82be_3643_dbc3),
        ("A\0🔔", 0xf028_0e50_9d24_c019),
    ] {
        assert_eq!(seed_from_text(text), seed);
    }
    use SoundEvent::*;
    for (name, expected) in [
        ("battement", Battement),
        ("pluie_debut", PluieDebut),
        ("pluie_fin", PluieFin),
        ("cloche", Cloche),
        ("craquement", Craquement),
        ("porte", Porte),
        ("pas", Pas),
        ("alarme", Alarme),
    ] {
        assert_eq!(SoundEvent::named(name), Some(expected));
    }
    assert_eq!(SoundEvent::named("pluie_début"), None);
    assert_eq!(Transition::named("Phrase"), None);
}

#[test]
fn ambient_phrase_and_four_bar_fades_end_at_the_declared_frames() {
    let r = 48_000usize;
    let change = 52_157usize;
    let next = SoundState {
        style: Style::Pulse,
        seed: seed_from_text("Le quai de nuit"),
        ..state()
    };
    for (transition, start, duration) in [
        (Transition::Phrase, 12 * r, r / 4),
        (Transition::Lente, change, 12 * r),
    ] {
        let (mut c, mut live) = session(r as u32);
        let (_, mut old) = session(r as u32);
        assert_eq!(
            c.apply_state_at(change as u64, &next, transition),
            Ok(change as u64)
        );
        let end = start + duration;
        let keep = 513;
        let actual = render(&mut live, end + keep);
        let outgoing = render(&mut old, end + keep);
        let incoming = replacement_witness(r as u32, next, duration + keep);
        assert!(bits(
            &actual[..2 * (start + 1)],
            &outgoing[..2 * (start + 1)]
        ));
        assert!(!bits(
            &actual[2 * (start + 1)..2 * (start + keep)],
            &outgoing[2 * (start + 1)..2 * (start + keep)]
        ));
        assert!(!bits(
            &actual[2 * (end - keep)..2 * end],
            &incoming[2 * (duration - keep)..2 * duration]
        ));
        assert!(bits(&actual[2 * end..], &incoming[2 * duration..]));
        println!(
            "{transition:?}: first crossfade frame {start}, incoming-only frame {end} at {r} Hz"
        );
    }
}

#[test]
fn latest_muted_state_takes_over_only_when_resuming() {
    let r = 48_000;
    let (mut c, mut audio) = session(r);
    let next = SoundState {
        style: Style::Pulse,
        ..state()
    };
    let quiet = SoundState {
        silence: true,
        ..next
    };
    let discarded = SoundState {
        silence: true,
        style: Style::Folk,
        scene: Scene::Action,
        seed: seed_from_text("suite"),
        ..next
    };
    let newest = SoundState {
        silence: true,
        style: Style::Folk,
        scene: Scene::Foret,
        intensity: Intensity::new(5).unwrap(),
        seed: seed_from_text("suite"),
        ..next
    };
    c.apply_state_at(13, &next, Transition::Lente).unwrap();
    c.apply_state_at(37, &quiet, Transition::Immediate).unwrap();
    render(&mut audio, 1500);
    c.apply_state(&discarded, Transition::Immediate).unwrap();
    assert!(render(&mut audio, 64).iter().all(|sample| *sample == 0.0));
    c.apply_state(&newest, Transition::Immediate).unwrap();
    assert!(render(&mut audio, 64).iter().all(|sample| *sample == 0.0));
    c.apply_state(
        &SoundState {
            silence: false,
            ..newest
        },
        Transition::Immediate,
    )
    .unwrap();
    let pcm = render(&mut audio, 4096);
    let expected = replacement_witness(
        r,
        SoundState {
            silence: false,
            ..newest
        },
        4096,
    );
    assert!(bits(&pcm[4800..], &expected[4800..]));
    println!("frozen overlap superseded at zero gain; latest target exact after 50 ms");
}

#[test]
fn lofi_waits_for_a_band_phrase_and_uses_a_250_ms_mix() {
    let r = 44_100usize;
    let lofi = SoundState {
        style: Style::Lofi,
        ..state()
    };
    let next = SoundState {
        style: Style::Pulse,
        ..state()
    };
    let (mut c, mut live) = SoundEngine::prepare(r as u32, lofi).unwrap();
    let (_, mut old) = SoundEngine::prepare(r as u32, lofi).unwrap();
    c.apply_state_at(13, &next, Transition::Phrase).unwrap();
    let limit = 72 * r;
    let actual = render(&mut live, limit);
    let witness = render(&mut old, limit);
    let first_different = actual
        .as_chunks::<2>()
        .0
        .iter()
        .zip(witness.as_chunks::<2>().0)
        .position(|(a, b)| !bits(a, b))
        .unwrap();
    let start = first_different - 1;
    let fits_band = (64..=84).any(|bpm| {
        (16..=19).any(|bars| {
            let at = (bars as f64 * 240.0 * r as f64 / bpm as f64).ceil() as usize;
            at.abs_diff(start) <= 1
        })
    });
    assert!(fits_band, "unexpected phrase at frame {start}");
    let duration = r / 4;
    let incoming = replacement_witness(r as u32, next, duration + 256);
    assert!(bits(
        &actual[2 * (start + duration)..2 * (start + duration + 256)],
        &incoming[2 * duration..]
    ));
    println!(
        "Lofi at 44.1 kHz: phrase at frame {start}, incoming-only frame {}",
        start + duration
    );
}

#[test]
fn all_eight_cues_start_at_zero_and_return_to_the_same_music() {
    let r = 48_000usize;
    let (mut c, mut audio) = session(r as u32);
    let (_, mut ref_audio) = session(r as u32);
    use SoundEvent::*;
    let cues = [
        Battement, PluieDebut, PluieFin, Cloche, Craquement, Porte, Pas, Alarme,
    ];
    for (i, event) in cues.into_iter().enumerate() {
        c.trigger_at(((i + 1) * r) as u64, event).unwrap();
    }
    let pcm = render(&mut audio, 10 * r);
    let witness = render(&mut ref_audio, 10 * r);
    for (i, event) in cues.into_iter().enumerate() {
        let at = (i + 1) * r;
        let end = at + r;
        assert!(bits(
            &pcm[2 * (at - 1)..2 * (at + 1)],
            &witness[2 * (at - 1)..2 * (at + 1)]
        ));
        let extra = (at..end)
            .map(|f| {
                (0..2)
                    .map(|c| {
                        ((pcm[2 * f + c] - witness[2 * f + c])
                            - (pcm[2 * (f - 1) + c] - witness[2 * (f - 1) + c]))
                            .abs()
                    })
                    .fold(0.0, f32::max)
            })
            .fold(0.0, f32::max);
        assert!(extra > 0.00001 && extra < 0.025, "{event:?}: {extra}");
        assert!(bits(
            &pcm[2 * end - 32..2 * end + 2],
            &witness[2 * end - 32..2 * end + 2]
        ));
        println!("{event:?}: maximum cue-only step {extra:.6}; zero at onset and back to the same PCM within 1 s");
    }
}

#[test]
fn a_prepared_replacement_uses_only_the_transport_fade() {
    let r = 48_000u32;
    let n = 2_400;
    let at = 5 * r as usize;
    let target = SoundState {
        style: Style::Pulse,
        scene: Scene::Action,
        ..state()
    };
    let (mut control, mut audio) = session(r);
    let (_, mut cold) = SoundEngine::prepare(r, target).unwrap();
    control
        .apply_state_at(at as u64, &target, Transition::Immediate)
        .unwrap();
    let pcm = render(&mut audio, at + n + 512);
    let initial = render(&mut cold, n + 512);
    // Undo the documented quadratic opening after reversing the soft
    // output curve. This witness has no overlap, cue, or limiting peak.
    let unveiled = initial.as_chunks::<2>().0[n..]
        .iter()
        .enumerate()
        .flat_map(|(i, pair)| {
            let t = (n + i) as f32 / (4 * r) as f32;
            pair.map(|sample| (sample.atanh() / (t * t)).tanh())
        })
        .collect::<Vec<_>>();
    let rms = |pcm: &[f32]| {
        (pcm.iter()
            .map(|sample| f64::from(*sample).powi(2))
            .sum::<f64>()
            / pcm.len() as f64)
            .sqrt()
    };
    let live_level = rms(&pcm[2 * (at + n)..]);
    let expected = rms(&unveiled);
    assert!(rms(&pcm[2 * (at - n)..2 * at]) > 0.001);
    assert!(
        expected > 0.01 && (0.95..=1.05).contains(&(live_level / expected)),
        "live {live_level}, expected {expected}"
    );
    println!("First 512 frames after 50 ms: RMS {live_level:.6}, full-level witness {expected:.6}");
}

#[test]
fn concurrent_publication_replays_the_accepted_frames_without_callback_heap() {
    check_concurrent_publication(ReadingState::from(SoundState {
        style: Style::Lofi,
        seed: seed_from_text("Chapitre huit"),
        ..state()
    }));
}

#[test]
#[ignore = "requires the verified score pack"]
fn catalog_concurrent_score_publication_replays_the_accepted_frames_without_callback_heap() {
    check_concurrent_publication(written(&shapes(), 7));
}

fn check_concurrent_publication(next: ReadingState) {
    use std::{sync::Barrier, thread};
    let r = 48_000u32;
    let limit = 1_500_000;
    let (mut control, mut audio) = session(r);

    let start = Barrier::new(2);
    let (pcm, heap, state_at, cue_at, mute_at) = thread::scope(|scope| {
        let render = scope.spawn(|| {
            let mut pcm = vec![0.0; limit * 2];
            start.wait();
            COUNTS.set(Some([0; 3]));
            audio.render(&mut pcm);
            let heap = COUNTS.replace(None).unwrap();
            (pcm, heap)
        });
        start.wait();
        while control.next_frame() == 0 {
            thread::yield_now();
        }
        let publish =
            |control: &mut SoundControl,
             after: u64,
             send: &mut dyn FnMut(&mut SoundControl, u64) -> Result<u64, SoundError>| {
                for _ in 0..32 {
                    let frame = (control.next_frame() + 16_384).max(after);
                    assert!(
                        frame < limit as u64,
                        "publication missed the running callback"
                    );
                    match send(control, frame) {
                        Ok(accepted) => {
                            assert_eq!(accepted, frame);
                            return frame;
                        }
                        Err(SoundError::Busy | SoundError::Late) => thread::yield_now(),
                        Err(other) => panic!("unexpected publication error: {other:?}"),
                    }
                }
                panic!("publication did not succeed within the test's contention bound");
            };
        let state_at = publish(&mut control, 0, &mut |c, at| {
            c.apply_reading_state_at(at, &next, Transition::Immediate)
        });
        let cue_at = publish(&mut control, state_at + 70_000, &mut |c, at| {
            c.trigger_at(at, SoundEvent::Cloche)
        });
        let quiet = ReadingState {
            silence: true,
            ..next.clone()
        };
        let mute_at = publish(&mut control, cue_at + 20_000, &mut |c, at| {
            c.apply_reading_state_at(at, &quiet, Transition::Immediate)
        });
        assert!(
            control.next_frame() < limit as u64,
            "producer did not publish during render"
        );
        let (pcm, heap) = render.join().unwrap();
        (pcm, heap, state_at, cue_at, mute_at)
    });
    assert!(state_at > 0 && mute_at < limit as u64);
    assert_eq!(heap, [0; 3]);
    let (mut replay, mut audio) = session(r);
    replay
        .apply_reading_state_at(state_at, &next, Transition::Immediate)
        .unwrap();
    replay.trigger_at(cue_at, SoundEvent::Cloche).unwrap();
    replay
        .apply_reading_state_at(
            mute_at,
            &ReadingState {
                silence: true,
                ..next.clone()
            },
            Transition::Immediate,
        )
        .unwrap();
    let mut reference = vec![0.0; 2 * limit];
    for block in reference.chunks_mut(254) {
        audio.render(block);
    }
    assert!(bits(&pcm, &reference));
    println!("Published during one callback at state {state_at}, cue {cue_at}, silence {mute_at}; {limit} exact replay frames; heap {heap:?}");
}

#[test]
fn a_muted_scene_overlap_cannot_cut_the_next_audible_scene_change() {
    let r = 48_000u32;
    let at = 5 * u64::from(r);
    let polar = SoundState {
        scene: Scene::Polar,
        ..state()
    };
    let thriller = SoundState {
        scene: Scene::Thriller,
        ..polar
    };
    let quiet = SoundState {
        silence: true,
        ..thriller
    };
    let latest = SoundState {
        intensity: Intensity::new(4).unwrap(),
        ..quiet
    };
    let resumed = SoundState {
        silence: false,
        ..latest
    };
    let exercise = |change_scene| {
        let (mut control, mut audio) = SoundEngine::prepare(r, polar).unwrap();
        control
            .apply_state_at(at, &thriller, Transition::Lente)
            .unwrap();
        control
            .apply_state_at(at + 1296, &quiet, Transition::Immediate)
            .unwrap();
        render(&mut audio, (at + 5000) as usize);
        assert_eq!(
            control.apply_state(&latest, Transition::Immediate),
            Ok(at + 5000)
        );
        assert!(render(&mut audio, 1400).iter().all(|sample| *sample == 0.0));
        control
            .apply_state(&resumed, Transition::Immediate)
            .unwrap();
        render(&mut audio, 2200);
        if change_scene {
            let fire = SoundState {
                scene: Scene::Feucamp,
                ..resumed
            };
            assert_eq!(
                control.apply_state(&fire, Transition::Immediate),
                Ok(at + 8600)
            );
        }
        render(&mut audio, 1)
    };
    let no_change = exercise(false);
    let next_scene = exercise(true);
    let jump = no_change
        .iter()
        .zip(next_scene)
        .map(|(before, after)| (before - after).abs())
        .fold(0.0, f32::max);
    println!("First sample of scene change after superseding a muted overlap: deviation {jump:.8}");
    assert!(
        jump < 0.0001,
        "first frame cut the previous place by {jump}"
    );
}

fn catalog_score(file: &str) -> String {
    let root = std::env::var_os("AMBIENT_SCORE_PACK")
        .expect("set AMBIENT_SCORE_PACK to the verified pack from tools/score-pack.py");
    std::fs::read_to_string(std::path::Path::new(&root).join("pieces").join(file)).unwrap()
}

fn shapes() -> String {
    catalog_score("shapes.txt")
}
fn drift() -> String {
    catalog_score("drift.txt")
}

fn written(text: &str, seed: u64) -> ReadingState {
    ReadingState {
        source: SoundSource::Score(ReadingScore::parse(text, seed).unwrap()),
        silence: false,
    }
}

#[test]
#[ignore = "requires the verified score pack"]
fn catalog_score_transitions_use_the_outgoing_clock_and_only_one_fade() {
    let rate = 8_000;
    let scene = ReadingState::from(state());
    let shapes = written(&shapes(), 7);
    let drift = written(&drift(), 7);
    for (from, to, phrase, four_bars) in [
        (&scene, &shapes, 96_000, 96_000),
        (&shapes, &drift, 80_000, 80_000),
        (&shapes, &scene, 80_000, 80_000),
    ] {
        let at = 2_000usize;
        for (transition, start, duration) in [
            (Transition::Immediate, at, 400),
            (Transition::Phrase, phrase, 2_000),
            (Transition::Lente, at, four_bars),
        ] {
            let (mut control, audio) = SoundEngine::prepare_reading(rate, from.clone()).unwrap();
            let (_, mut old) = SoundEngine::prepare_reading(rate, from.clone()).unwrap();
            let (mut other, mut incoming) =
                SoundEngine::prepare_reading(rate, from.clone()).unwrap();
            other
                .apply_reading_state_at(0, to, Transition::Immediate)
                .unwrap();
            assert_eq!(
                control.apply_reading_state_at(at as u64, to, transition),
                Ok(at as u64)
            );
            assert_eq!(
                control.apply_reading_state_at(199_000, to, Transition::Immediate),
                Ok(199_000)
            );
            let end = start + duration;
            let keep = 200;
            let mut observed = Track {
                audio,
                pcm: Vec::new(),
                blocks: &[117, 17, 256, 91],
                block: 0,
                heap: [0; 3],
            };
            observed.to((end - 1) as u64);
            let mut changed = to.clone();
            changed.source = match &to.source {
                SoundSource::Scene { .. } => drift.source.clone(),
                SoundSource::Score(_) => scene.source.clone(),
            };
            assert_eq!(
                control.apply_reading_state_at(end as u64 + 2, &changed, Transition::Immediate),
                Err(SoundError::Busy)
            );
            observed.to(end as u64);
            assert_eq!(
                control.apply_reading_state_at(
                    (end + keep) as u64,
                    &changed,
                    Transition::Immediate
                ),
                Ok((end + keep) as u64)
            );
            observed.to((end + keep) as u64);
            assert_eq!(observed.heap, [0; 3]);
            let old = render(&mut old, end + keep);
            let incoming = render(&mut incoming, duration + keep);
            let actual = observed.pcm;
            assert!(bits(&actual[..2 * (start + 1)], &old[..2 * (start + 1)]));
            assert!(!bits(
                &actual[2 * (start + 1)..2 * (start + keep)],
                &old[2 * (start + 1)..2 * (start + keep)]
            ));
            assert!(!bits(
                &actual[2 * (end - keep)..2 * end],
                &incoming[2 * (duration - keep)..2 * duration]
            ));
            assert!(bits(&actual[2 * end..], &incoming[2 * duration..]));
            println!("{transition:?}: fade from output frame {start} through {}, then only incoming; no render heap activity", end - 1);
        }
    }
}

#[test]
#[ignore = "requires the verified score pack"]
fn catalog_score_identity_uses_exact_text_and_fixed_seed() {
    let start = written(&shapes(), 7);
    let equivalent = written(&shapes(), 7);
    let changed_seed = written(&shapes(), 8);
    let changed_text = written(&format!("{}\n# Revised by the author", shapes()), 7);
    let (mut control, mut live) = SoundEngine::prepare_reading(8_000, start.clone()).unwrap();
    let (_, mut reference) = SoundEngine::prepare_reading(8_000, start).unwrap();
    render(&mut live, 2_000);
    render(&mut reference, 2_000);
    assert_eq!(
        control.apply_reading_state_at(16_000, &equivalent, Transition::Phrase),
        Ok(16_000)
    );
    assert!(bits(
        &render(&mut live, 2_000),
        &render(&mut reference, 2_000)
    ));
    assert_eq!(
        control.apply_reading_state_at(4_000, &changed_seed, Transition::Immediate),
        Ok(4_000)
    );
    assert_eq!(
        control.apply_reading_state_at(4_000, &changed_text, Transition::Immediate),
        Err(SoundError::Busy)
    );
    render(&mut live, 400);
    assert_eq!(
        control.apply_reading_state_at(4_400, &changed_text, Transition::Immediate),
        Ok(4_400)
    );
}

#[test]
#[ignore = "requires the verified score pack"]
fn catalog_written_music_and_overlap_resume_at_the_same_position_with_cues_separate() {
    let rate = 8_000;
    let shapes = written(&shapes(), 7);
    let drift = written(&drift(), 9);
    for overlap in [false, true] {
        let (mut control, audio) = SoundEngine::prepare_reading(rate, shapes.clone()).unwrap();
        let (mut witness, mut reference) =
            SoundEngine::prepare_reading(rate, shapes.clone()).unwrap();
        if overlap {
            for ctrl in [&mut control, &mut witness] {
                ctrl.apply_reading_state_at(1_000, &drift, Transition::Lente)
                    .unwrap();
            }
        }
        let source = if overlap { &drift } else { &shapes };
        let at = 2_000;
        let resume = 9_000;
        let ramp = 240;
        control
            .apply_reading_state_at(
                at,
                &ReadingState {
                    silence: true,
                    ..source.clone()
                },
                Transition::Immediate,
            )
            .unwrap();
        control
            .apply_reading_state_at(resume, source, Transition::Immediate)
            .unwrap();
        control
            .trigger_at(at + ramp + 1, SoundEvent::Cloche)
            .unwrap();
        for _ in 0..5 {
            control
                .trigger_at(resume + ramp + 400, SoundEvent::Cloche)
                .unwrap();
        }
        let mut track = Track {
            audio,
            pcm: Vec::new(),
            blocks: &[7, 509, 64],
            block: 0,
            heap: [0; 3],
        };
        track.to(resume + ramp + 1_000);
        let heard = track.pcm;
        let plain = render(&mut reference, (at + 2 * ramp + 1_000) as usize);
        let slice = |start: u64, end: u64| 2 * start as usize..2 * end as usize;
        assert!(bits(&heard[slice(0, at + 1)], &plain[slice(0, at + 1)]));
        assert!(heard[slice(at + ramp, resume)]
            .iter()
            .all(|sample| *sample == 0.0));
        assert!(bits(
            &heard[slice(resume + ramp, resume + ramp + 400)],
            &plain[slice(at + 2 * ramp, at + 2 * ramp + 400)]
        ));
        assert!(!bits(
            &heard[slice(resume + ramp + 401, resume + ramp + 1_000)],
            &plain[slice(at + 2 * ramp + 401, at + 2 * ramp + 1_000)]
        ));
        assert_eq!(control.missed_cues(), 2);
        assert_eq!(track.heap, [0; 3]);
        println!("Score suspended between output frames {} and {resume}; overlap {overlap}; PCM resumed exactly, one silent and one excess cue suppressed", at + ramp);
    }
}

#[test]
fn loop_enters_the_authored_section_without_replaying_the_intro() {
    // The opening notes and A-minor motif are from Shapes; shorten each
    // section to one bar so the reference runs through several loop passes.
    let short = "format 1\ntitle Shapes excerpt\nkey a minor\ntempo 96\nplay square both\nloop both\n[square]\nbars 1\nsequence: a3:4 e4:4 a4:4 c5:4\n[both]\nbars 1\nbass: a2:8 e3:8\n";
    let unrolled = short.replace("play square both", "play square both*8");
    let repeat_intro = short.replace("loop both", "loop square");
    let make = |text| {
        let (_, audio) = SoundEngine::prepare_reading(8_000, written(text, 7)).unwrap();
        Track {
            audio,
            pcm: Vec::new(),
            blocks: &[17, 256, 67],
            block: 0,
            heap: [0; 3],
        }
    };
    let (mut actual, mut expected, mut wrong) = (make(short), make(&unrolled), make(&repeat_intro));
    let bars = 6 * 20_000;
    actual.to(bars);
    expected.to(bars);
    wrong.to(bars);
    assert!(bits(&actual.pcm, &expected.pcm));
    assert!(!bits(&actual.pcm, &wrong.pcm));
    assert_eq!(actual.heap, [0; 3]);
    println!("Six bars: one introduction and five loop passes, exact against the same sequence written out, heap {:?}", actual.heap);
}

#[test]
fn reading_profile_refuses_sources_and_limits_with_source_lines() {
    let verse = "[verse]\nbars 1\nsequence: a3:4 e4:4 a4:4 c5:4\n";
    let confirm = |text: &str, line, why: &str| {
        let err = ReadingScore::parse(text, 7).unwrap_err();
        assert_eq!(err.line, line, "{err}");
        assert!(err.message.contains(why), "{err}");
        println!("{err}");
    };
    for (header, why) in [
        ("album beside", "cannot use an album"),
        ("repeat no", "repeat no ends"),
        ("format 12", "format"),
        ("[lofi]", "lofi band"),
        ("[part body]", "generated parts"),
        ("[drone]", "free drones"),
        (
            "walls 1",
            "remove walls or shimmer to use the standard room",
        ),
        (
            "shimmer 0.6",
            "remove walls or shimmer to use the standard room",
        ),
    ] {
        confirm(&format!("format 1\n{header}\n{verse}"), 2, why);
    }
    for (setting, why) in [
        (
            "[line hook]\ninstrument sampled cello or ensemble",
            "sound bank",
        ),
        ("[sound lead2]\ninstrument recording hook", "recordings"),
        ("[sound sequence]\ninstrument keys", "recordings"),
        ("[sound strings]\ninstrument piano", "additive piano"),
        ("[sound lead]\nspoken recording hook", "recordings"),
        ("[sound kick]\nkit sampled power hard", "sound bank"),
        ("[sound drums]\nkit recorded", "recordings"),
        ("[sound lead]\ncloud 1", "grain clouds"),
        ("[sound lead]\nwave table", "choose saw"),
        ("[sound lead]\nvoices 3", "two oscillators"),
        ("[sound lead]\ndrive 0.3", "effect exceeds"),
    ] {
        confirm(&format!("format 1\n{setting}\n{verse}"), 3, why);
    }
    for (setting, line, why) in [
        ("tempo: 96 > 120", 5, "tempo curve"),
        ("again: x:4", 5, "cannot replay audio"),
        ("lead.cloud: 0 > 1", 5, "grain clouds"),
        ("lead.cutoff: 1000 > 3000", 5, "only rate and depth"),
        ("or: a3\nor: a3\nor: a3\nor: a3", 8, "four versions"),
    ] {
        confirm(&format!("format 1\n{verse}{setting}\n"), line, why);
    }
    confirm(
        &format!("format 1\n{}", verse.replace("bars 1", "bars 65")),
        3,
        "64 bars",
    );
    confirm(
        &format!("format 1\nplay verse*64 verse*64 verse\n{verse}"),
        2,
        "128 positions",
    );
    confirm(
        &format!("format 1\nplay verse|verse|verse|verse|verse\n{verse}"),
        2,
        "four choices",
    );
    confirm(
        &format!("format 1\n{verse}{}", "# comment\n".repeat(7_000)),
        0,
        "64 KiB",
    );
    let sections = (1..=33)
        .map(|i| format!("[verse{i}]\nbars 1\n"))
        .collect::<String>();
    confirm(&format!("format 1\n{sections}"), 66, "32 sections");
    let nine = "bass: a2\nlead: a4\nlead2: a5\nsequence2: a3\nkick: x\nsnare: x\nhat: x\nclap: x\n";
    confirm(&format!("format 1\n{verse}{nine}"), 12, "eight tracks");
    let dense = "format 1\n[backing cluster]\nstrings: [c3 e3 g3 b3 d4 a4]\npad: [c3 e3 g3 b3 d4 a4]\n[line hook]\n[line answer]\n[verse]\nlike cluster\nbars 1\nhook: [c3 e3 g3 b3 d4 a4]\nanswer: [c3 e3 g3 b3 d4 a4]\n";
    confirm(dense, 7, "20 notes or hits");
    let long = format!(
        "format 1\n[verse]\nbars 18\nsequence: {}\n",
        "a3 ".repeat(257)
    );
    confirm(&long, 2, "256 marks");
    let complex = format!(
        "format 1\n[verse]\nbars 16\nsequence: {}\n",
        "a3 ".repeat(8_300)
    );
    confirm(&complex, 4, "too complex");
}

#[test]
#[ignore = "PCM transcript for comparing two independently built revisions"]
fn scene_pcm_transcript() {
    use std::io::{BufWriter, Write};
    let path = std::env::var_os("READING_PCM").expect("set READING_PCM to the output file");
    let mut out = BufWriter::new(std::fs::File::create(path).unwrap());
    for (rate, blocks) in [(44_100, &[256][..]), (48_000, &[7, 509, 64, 1024, 17][..])] {
        let (pcm, heap, missed) = timeline(rate, blocks);
        assert_eq!((heap, missed), ([0; 3], 1));
        println!("{rate} Hz, {} stereo frames", pcm.len() / 2);
        for sample in pcm {
            out.write_all(&sample.to_le_bytes()).unwrap();
        }
    }
    out.flush().unwrap();
}

#[test]
#[ignore = "requires the verified score pack"]
fn catalog_score_phrase_uses_section_entry_and_lente_keeps_starting_tempo() {
    let source = written(
        "format 1\ntitle Shapes at two tempos\nkey a minor\nplay square both\nloop both\n[square]\nbars 1\ntempo 120\nsequence: a3:4 e4:4 a4:4 c5:4\n[both]\nbars 2\ntempo 60\nbass: a2:8 e3:8\n",
        7,
    );
    let to = written(&drift(), 7);
    let next = ReadingState::from(state());
    for (mode, request, start, end) in [
        (Transition::Phrase, 8_000, 16_000, 18_000),
        (Transition::Lente, 8_000, 8_000, 72_000),
        // The audible score is still at 120 BPM; its prepared frames reach 60 BPM.
        (Transition::Lente, 15_800, 15_800, 79_800),
    ] {
        let (mut control, mut audio) = SoundEngine::prepare_reading(8_000, source.clone()).unwrap();
        let (_, mut unchanged) = SoundEngine::prepare_reading(8_000, source.clone()).unwrap();
        control.apply_reading_state_at(request, &to, mode).unwrap();
        let prefix = render(&mut audio, start + 128);
        let baseline = render(&mut unchanged, start + 128);
        assert!(bits(
            &prefix[..2 * (start + 1)],
            &baseline[..2 * (start + 1)]
        ));
        assert!(!bits(&prefix[2 * start..], &baseline[2 * start..]));
        render(&mut audio, end - start - 129);
        assert_eq!(
            control.apply_reading_state_at(end as u64, &next, Transition::Immediate),
            Err(SoundError::Busy)
        );
        render(&mut audio, 1);
        assert_eq!(
            control.apply_reading_state_at(end as u64, &next, Transition::Immediate),
            Ok(end as u64)
        );
        println!("{mode:?} starts at {start} and releases the outgoing deck at {end}");
    }
}

#[test]
#[ignore = "requires the verified score pack"]
fn catalog_muted_score_cancellation_and_busy_rejection_leave_the_transport_intact() {
    let shapes = written(&shapes(), 7);
    let drift = written(&drift(), 7);
    for fading in [false, true] {
        let (mut candidate, mut audio) =
            SoundEngine::prepare_reading(8_000, shapes.clone()).unwrap();
        let (mut witness, mut unchanged) =
            SoundEngine::prepare_reading(8_000, shapes.clone()).unwrap();
        let current = if fading { &drift } else { &shapes };
        let cancelled = if fading { &shapes } else { &drift };
        for control in [&mut candidate, &mut witness] {
            if fading {
                control
                    .apply_reading_state_at(1_000, current, Transition::Immediate)
                    .unwrap();
            }
            control
                .apply_reading_state_at(
                    1_100,
                    &ReadingState {
                        silence: true,
                        ..current.clone()
                    },
                    Transition::Immediate,
                )
                .unwrap();
        }
        assert!(bits(
            &render(&mut audio, 3_000),
            &render(&mut unchanged, 3_000)
        ));
        let request = ReadingState {
            silence: true,
            ..cancelled.clone()
        };
        let first = candidate.apply_reading_state_at(3_000, &request, Transition::Phrase);
        if fading {
            assert_eq!(first, Err(SoundError::Busy));
            // A rejected musical request does not reserve a timestamp or
            // change what the next silence-only request resumes.
            let scene = ReadingState::from(state());
            assert_eq!(
                candidate.apply_reading_state_at(6_000, &scene, Transition::Immediate),
                Err(SoundError::Busy)
            );
        } else {
            assert_eq!(first, Ok(3_000));
        }
        assert!(bits(
            &render(&mut audio, 2_000),
            &render(&mut unchanged, 2_000)
        ));
        // Separately parsed handles still identify the currently playing deck.
        let resume = written(
            &if fading {
                catalog_score("drift.txt")
            } else {
                catalog_score("shapes.txt")
            },
            7,
        );
        for control in [&mut candidate, &mut witness] {
            control
                .apply_reading_state_at(5_000, &resume, Transition::Immediate)
                .unwrap();
        }
        assert!(
            bits(&render(&mut audio, 2_000), &render(&mut unchanged, 2_000)),
            "fading={fading}"
        );
        if fading {
            assert_eq!(
                candidate.apply_reading_state_at(7_000, &request, Transition::Immediate),
                Ok(7_000)
            );
        }
    }
}

#[test]
fn reading_diagnostics_follow_copied_duration_and_varied_tracks() {
    let varied = "format 1\nkey a minor\n[motif call]\n1:4 5:4 3:4 1:4\n[backing opening]\nsequence: call varied 0.3\n[verse]\nlike opening\nbars 1\n";
    let error = ReadingScore::parse(varied, 7).unwrap_err();
    assert_eq!(error.line, 6, "{error}");
    assert!(error.message.contains("remove varied"), "{error}");
    ReadingScore::parse(&varied.replace("call varied 0.3", "call"), 7).unwrap();

    let copied = "format 1\n[backing opening]\nbars 65\nsequence: a3:4\n[verse]\nlike opening\n";
    let error = ReadingScore::parse(copied, 7).unwrap_err();
    assert_eq!(error.line, 3, "{error}");
    assert!(error.message.contains("64 bars"), "{error}");

    let chord = "format 1\n[verse]\nbars 1\nsequence: [a3 c4 e4]\n";
    let error = ReadingScore::parse(chord, 7).unwrap_err();
    assert_eq!(error.line, 4, "{error}");
    assert!(
        error.message.contains("write the chord on strings") && !error.message.contains("sampled"),
        "{error}"
    );
    ReadingScore::parse(&chord.replace("sequence:", "strings:"), 7).unwrap();
}

#[test]
fn string_chord_starts_do_not_multiply_pedal_scans() {
    // Use Shapes' A-minor harmony over the same pedalling pattern for the
    // entire phrase; none of those six string notes read the pedal.
    let pedal = "ped:1 -:1 ".repeat(43);
    let text = format!("format 1\ntitle Shapes with a pedal track\n[verse]\nbars 6\nstrings: [a2 e3 a3 c4 e4 g4]:16\npedal: {pedal}\n");
    let source = written(&text, 7);
    let (_, mut audio) = SoundEngine::prepare_reading(8_000, source).unwrap();
    assert!(render(&mut audio, 8_000)
        .into_iter()
        .any(|sample| sample != 0.0));
}

#[test]
fn reading_budget_binds_the_texture_across_section_tails() {
    let bed = "format 1\nkey a minor\n[backing bed]\nstrings: [a2 e3 a3 c4 e4 g4]:16\n[verse]\nlike bed\nbars 1\n";
    ReadingScore::parse(bed, 7).unwrap();
    let contrast = format!("{bed}[answer]\nbars 1\nlead: e4:16\n");
    let error = ReadingScore::parse(&contrast, 7).unwrap_err();
    assert_eq!(error.line, 8);
    assert!(
        error.message.contains("cannot share a reading score"),
        "{error}"
    );
    assert!(traceline_score::Piece::parse(&contrast).is_ok());

    let only_mono =
        "format 1\n[verse]\nbars 1\nlead: e4:16\nbass: a2:16\nsequence: a3:4 e4:4 a4:4 c5:4\n";
    ReadingScore::parse(only_mono, 7).unwrap();
    let too_many = format!("{only_mono}[final]\nbars 1\nlead2: a5:16\n");
    assert!(ReadingScore::parse(&too_many, 7)
        .unwrap_err()
        .message
        .contains("three monophonic tracks"));
    assert!(ReadingScore::parse(&bed.replace("strings:", "pad:"), 7)
        .unwrap_err()
        .message
        .contains("write chords on strings"));
}

#[test]
fn reading_budget_counts_only_tracks_that_can_start_voices() {
    let strings_rest = "format 1\n[verse]\nbars 1\nstrings: -:16\nlead: e4:16\n";
    ReadingScore::parse(strings_rest, 7).unwrap();

    let trio = "format 1\n[verse]\nbars 1\nbass: a2:16\nlead: e4:16\nlead2: c5:16\n";
    let arpeggio = format!("{trio}[answer]\nbars 1\nchords: [a2 c3 e3]:16\narp: -:16\n");
    ReadingScore::parse(&arpeggio, 7).unwrap();
    let live_take = format!("{arpeggio}or: 1:4 2:4 3:4 2:4\n");
    let error = ReadingScore::parse(&live_take, 7).unwrap_err();
    assert_eq!(error.line, 7, "{error}");
    assert!(
        error.message.contains("combine lines or split the score"),
        "{error}"
    );
}

#[test]
fn new_reading_place_names_and_cues_are_exact_and_share_four_voices() {
    // The new reading vocabulary accepts literal markers, not score keywords.
    for (name, scene) in [
        ("train", Scene::Train),
        ("sousmarin", Scene::Sousmarin),
        ("laboratoire", Scene::Laboratoire),
    ] {
        assert_eq!(Scene::named(name), Some(scene));
        assert_eq!(Scene::named(&name.to_uppercase()), None);
        assert_eq!(traceline_score::Atmosphere::named(name), None);
    }
    let events = [
        ("aiguillage", SoundEvent::Aiguillage),
        ("trompe", SoundEvent::Trompe),
        ("plongeon", SoundEvent::Plongeon),
        ("bulles", SoundEvent::Bulles),
        ("arc", SoundEvent::Arc),
    ];
    let rate = 8_000;
    let place = SoundState {
        scene: Scene::Train,
        ..state()
    };
    let (mut control, audio) = SoundEngine::prepare(rate, place).unwrap();
    let (_, mut no_events) = SoundEngine::prepare(rate, place).unwrap();
    let (mut four, mut four_events) = SoundEngine::prepare(rate, place).unwrap();
    let r = u64::from(rate);
    for (i, (name, cue)) in events.into_iter().enumerate() {
        assert_eq!(SoundEvent::named(name), Some(cue));
        assert_eq!(SoundEvent::named(&name.to_uppercase()), None);
        let at = r * (1 + 2 * i as u64);
        assert_eq!(control.trigger_at(at, cue), Ok(at));
        assert_eq!(four.trigger_at(at, cue), Ok(at));
    }
    for (i, (_, cue)) in events.into_iter().enumerate() {
        assert_eq!(control.trigger_at(r * 11, cue), Ok(r * 11));
        if i < 4 {
            assert_eq!(four.trigger_at(r * 11, cue), Ok(r * 11));
        }
    }
    let mut track = Track {
        audio,
        pcm: Vec::new(),
        blocks: &[128, 13, 256, 91],
        block: 0,
        heap: [0; 3],
    };
    track.to(13 * r);
    let no_events = render(&mut no_events, 13 * rate as usize);
    let four_events = render(&mut four_events, 13 * rate as usize);
    assert_eq!(control.missed_cues(), 1);
    assert_eq!(track.heap, [0; 3]);
    assert!(bits(&track.pcm, &four_events));
    for (i, (name, _)) in events.into_iter().enumerate() {
        let start = 2 * (1 + 2 * i) * rate as usize;
        let end = start + 3 * rate as usize;
        let actual = &track.pcm[start..end];
        let witness = &no_events[start..end];
        assert!(bits(&actual[..2], &witness[..2]));
        let peak = actual
            .iter()
            .zip(witness)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(peak > 0.001 && peak < 0.060, "{name}: {peak}");
        assert!(bits(
            &actual[end - start - 64..],
            &witness[end - start - 64..]
        ));
        println!("{name}: cue-only peak {peak:.6}; starts and ends on the same music");
    }
}

#[test]
fn new_reading_places_keep_phase_across_blocks_and_a_silent_overlap() {
    // The approved plan keeps the place on the renderer's clock, including
    // same-deck fades and changes to intensity while it is sounding.
    let rate = 8_000;
    let (end, at, mute, unmute, ramp) = (18_000u64, 1_731, 2_005, 3_087, 240);
    for (place, next) in [
        (Scene::Train, Scene::Sousmarin),
        (Scene::Sousmarin, Scene::Laboratoire),
        (Scene::Laboratoire, Scene::Train),
        (Scene::Train, Scene::Taverne),
        (Scene::Taverne, Scene::Train),
    ] {
        for (_, style) in Style::NAMED {
            let play = |blocks, pause: bool| {
                let a = SoundState {
                    scene: place,
                    style,
                    intensity: Intensity::new(1).unwrap(),
                    ..state()
                };
                let b = SoundState {
                    scene: next,
                    intensity: Intensity::new(3).unwrap(),
                    ..a
                };
                let (mut control, audio) = SoundEngine::prepare(rate, a).unwrap();
                let mut track = Track {
                    audio,
                    pcm: Vec::new(),
                    blocks,
                    block: 0,
                    heap: [0; 3],
                };
                assert_eq!(control.apply_state_at(at, &b, Transition::Lente), Ok(at));
                if pause {
                    assert_eq!(
                        control.apply_state_at(
                            mute,
                            &SoundState { silence: true, ..b },
                            Transition::Immediate
                        ),
                        Ok(mute)
                    );
                    assert_eq!(control.trigger_at(mute + 1, SoundEvent::Arc), Ok(mute + 1));
                    assert_eq!(
                        control.apply_state_at(unmute, &b, Transition::Immediate),
                        Ok(unmute)
                    );
                }
                let frozen = if pause { unmute - mute - ramp } else { 0 };
                track.to(end + frozen);
                assert_eq!(track.heap, [0; 3]);
                assert_eq!(control.missed_cues(), u64::from(pause));
                track.pcm
            };
            let a = play(&[256], false);
            let b = play(&[17, 7, 509, 64], true);
            let frame = |n: u64| 2 * n as usize;
            assert!(
                bits(&a[..frame(mute + 1)], &b[..frame(mute + 1)]),
                "{place:?} {style:?}"
            );
            assert!(b[frame(mute + ramp)..frame(unmute)]
                .iter()
                .all(|sample| *sample == 0.0));
            assert!(
                bits(&a[frame(mute + 2 * ramp)..], &b[frame(unmute + ramp)..]),
                "{place:?} {style:?}"
            );
        }
    }
    println!("five place pairs, four style grids: same PCM before silence and after resuming the in-deck fade; zero heap operations");
}

#[test]
#[ignore = "requires the verified score pack"]
fn catalog_places_use_the_declared_fades_both_ways_without_callback_heap() {
    // The approved plan keeps all three transition clocks when switching
    // between a place and either pinned catalog score.
    let rate = 8_000;
    let at = 2_000usize;
    let shapes = written(&shapes(), 7);
    let drift = written(&drift(), 7);
    let frames = |bars: usize, bpm: i32| 240.0 * bars as f64 * f64::from(rate) / f64::from(bpm);
    for (scene, style, scene_bpm, score, score_bpm, successor) in [
        (Scene::Train, Style::Ambient, Some(80), &shapes, 96, &drift),
        (Scene::Sousmarin, Style::Folk, Some(72), &drift, 88, &shapes),
        (
            Scene::Laboratoire,
            Style::Pulse,
            Some(96),
            &shapes,
            96,
            &drift,
        ),
        (Scene::Train, Style::Lofi, None, &drift, 88, &shapes),
    ] {
        let place = SoundState {
            scene,
            style,
            intensity: Intensity::new(5).unwrap(),
            ..state()
        }
        .into();
        for (from, to, bpm) in [(&place, score, scene_bpm), (score, &place, Some(score_bpm))] {
            for mode in [Transition::Immediate, Transition::Phrase, Transition::Lente] {
                // The Lofi rules draw integer tempi from 64–84 and allow the
                // last chord to take a 16-bar phrase through bar 19.
                let (latest_start, longest_fade) = match mode {
                    Transition::Immediate => (at, 400),
                    Transition::Phrase => (
                        bpm.map_or_else(|| frames(19, 64), |n| frames(4, n)).ceil() as usize + 1,
                        2_000,
                    ),
                    Transition::Lente => (at, frames(4, bpm.unwrap_or(64)).round() as usize),
                };
                let limit = latest_start + longest_fade + 200;
                let (mut control, audio) =
                    SoundEngine::prepare_reading(rate, from.clone()).unwrap();
                let (_, mut old) = SoundEngine::prepare_reading(rate, from.clone()).unwrap();
                let (mut other, mut incoming) =
                    SoundEngine::prepare_reading(rate, from.clone()).unwrap();
                other
                    .apply_reading_state_at(0, to, Transition::Immediate)
                    .unwrap();
                assert_eq!(
                    control.apply_reading_state_at(at as u64, to, mode),
                    Ok(at as u64)
                );
                let mut track = Track {
                    audio,
                    pcm: Vec::new(),
                    blocks: &[117, 17, 256, 91],
                    block: 0,
                    heap: [0; 3],
                };
                track.to(limit as u64);
                assert_eq!(track.heap, [0; 3]);
                let old = render(&mut old, limit);
                let actual = &track.pcm;
                let first = actual
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .zip(old.as_chunks::<2>().0)
                    .position(|(a, b)| !bits(a, b))
                    .expect("the fade must start")
                    - 1;
                let on_bar = |n, b| (frames(b, n).ceil() as usize).abs_diff(first) <= 1;
                assert!(
                    match (mode, bpm) {
                        (Transition::Phrase, Some(n)) => on_bar(n, 4),
                        (Transition::Phrase, None) =>
                            (64..=84).any(|n| (16..=19).any(|b| on_bar(n, b))),
                        _ => first == at,
                    },
                    "{scene:?} {style:?} {mode:?}: first={first}"
                );
                let incoming = render(&mut incoming, limit - first);
                let last = actual[2 * first..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .zip(incoming.as_chunks::<2>().0)
                    .rposition(|(a, b)| !bits(a, b))
                    .expect("the outgoing deck must contribute");
                let fade = last + 1;
                assert!(
                    match (mode, bpm) {
                        (Transition::Immediate, _) => fade == 400,
                        (Transition::Phrase, _) => fade == 2_000,
                        (Transition::Lente, Some(n)) => fade == frames(4, n).round() as usize,
                        (Transition::Lente, None) =>
                            (64..=84).any(|n| fade == frames(4, n).round() as usize),
                    },
                    "{scene:?} {style:?} {mode:?}: fade={fade}"
                );
                assert!(limit - first - fade >= 199);
                assert_eq!(
                    control.apply_reading_state_at(limit as u64, successor, Transition::Immediate),
                    Ok(limit as u64)
                );
                track.to(limit as u64 + 600);
                assert_eq!(track.heap, [0; 3]);
                println!("{scene:?} {style:?} {mode:?}: {first}..{}; incoming-only after fade; replacement rendered", first + fade);
            }
        }
    }
}

#[cfg(feature = "reading-sketch")]
#[test]
fn train_rail_joints_follow_the_ambient_grid_at_all_five_levels() {
    // The approved profiles put a joint every two Ambient beats at 1–2,
    // every beat at 3–4, and twice a beat at 5. Pair A and B changes only
    // joint gain; the roll and music cancel from this comparison.
    let rate = 48_000u32;
    let end = rate as usize * 7;
    for level in 1..=5 {
        let train = SoundState {
            scene: Scene::Train,
            intensity: Intensity::new(level).unwrap(),
            ..state()
        };
        let (_, mut a) = SoundEngine::prepare_sketch(rate, train, false, false).unwrap();
        let (_, mut b) = SoundEngine::prepare_sketch(rate, train, true, false).unwrap();
        let a = render(&mut a, end);
        let b = render(&mut b, end);
        let rise = |seconds: f64| {
            let start = (seconds * f64::from(rate)) as usize;
            let n = rate as usize / 50;
            let rms = |frame: usize| {
                let span = 2 * frame..2 * (frame + n);
                (a[span.clone()]
                    .iter()
                    .zip(&b[span])
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f32>()
                    / (2 * n) as f32)
                    .sqrt()
            };
            rms(start + n) - rms(start - 2 * n)
        };
        let every_two = rise(4.5);
        let quarter = rise(5.25);
        let eighth = rise(5.625);
        assert!(every_two > 0.0007, "level {level}: {every_two}");
        assert_eq!(quarter > 0.0007, level >= 3, "level {level}: {quarter}");
        assert_eq!(eighth > 0.0007, level == 5, "level {level}: {eighth}");
        println!("level {level}: rail-pair RMS rises on two beats {every_two:.6}, beat {quarter:.6}, half-beat {eighth:.6}");
    }
}

#[test]
fn a_reading_place_changes_intensity_without_restart_and_finishes_its_lofi_fade() {
    // The approved place fade is a same-reader change, even for Lofi.
    let rate = 8_000u32;
    let r = u64::from(rate);
    for (from, to) in [
        (Scene::Taverne, Scene::Train),
        (Scene::Train, Scene::Taverne),
    ] {
        let before = SoundState {
            scene: from,
            style: Style::Lofi,
            intensity: Intensity::new(1).unwrap(),
            ..state()
        };
        let after = SoundState {
            scene: to,
            ..before
        };
        let raised = SoundState {
            intensity: Intensity::new(5).unwrap(),
            ..after
        };
        let at = 4 * r + 37;
        let change = at + 16 * r;
        let end = change + 2 * r;
        let play = |raise| {
            let (mut control, audio) = SoundEngine::prepare(rate, before).unwrap();
            assert_eq!(
                control.apply_state_at(at, &after, Transition::Lente),
                Ok(at)
            );
            let mut track = Track {
                audio,
                pcm: Vec::new(),
                blocks: &[71, 256, 7],
                block: 0,
                heap: [0; 3],
            };
            track.to(at + 10 * r);
            assert_eq!(
                control.apply_state_at(change, &raised, Transition::Immediate),
                Err(SoundError::Busy)
            );
            track.to(change);
            if raise {
                assert_eq!(
                    control.apply_state_at(change, &raised, Transition::Immediate),
                    Ok(change)
                );
            }
            track.to(end);
            assert_eq!(track.heap, [0; 3]);
            track.pcm
        };
        let unchanged = play(false);
        let changed = play(true);
        let changed_at = 2 * change as usize;
        assert!(bits(&changed[..changed_at], &unchanged[..changed_at]));
        assert!(!bits(&changed[changed_at..], &unchanged[changed_at..]));
        let restarted = replacement_witness(rate, raised, 2 * rate as usize);
        let fade_end = 2 * rate as usize / 20;
        assert!(!bits(
            &changed[changed_at + fade_end..],
            &restarted[fade_end..]
        ));
        println!("{from:?} to {to:?}: completed Lofi place fade; a level request then changed the continuing PCM");
    }
}

#[test]
fn new_reading_place_keeps_four_cues_bounded_in_a_musical_trough() {
    // The approved listening plan asks about four simultaneous cues, not
    // just the peak of each cue sounding separately in an excerpt.
    let rate = 48_000u32;
    let r = rate as usize;
    let frames = 14 * r;
    let window = r / 4;
    for scene in [Scene::Train, Scene::Sousmarin, Scene::Laboratoire] {
        let place = SoundState {
            scene,
            intensity: Intensity::new(3).unwrap(),
            ..state()
        };
        let (_, mut reference) = SoundEngine::prepare(rate, place).unwrap();
        let pcm = render(&mut reference, frames);
        let energy = |at: usize| {
            pcm[2 * at..2 * (at + window)]
                .iter()
                .map(|x| x * x)
                .sum::<f32>()
        };
        let at = (4 * r..12 * r)
            .step_by(window)
            .min_by(|&a, &b| energy(a).total_cmp(&energy(b)))
            .unwrap();
        let (mut control, mut audio) = SoundEngine::prepare(rate, place).unwrap();
        for cue in [
            SoundEvent::Aiguillage,
            SoundEvent::Trompe,
            SoundEvent::Plongeon,
            SoundEvent::Bulles,
        ] {
            assert_eq!(control.trigger_at(at as u64, cue), Ok(at as u64));
        }
        let mixed = render(&mut audio, frames);
        assert_eq!(control.missed_cues(), 0);
        assert!(bits(&pcm[..2 * (at + 1)], &mixed[..2 * (at + 1)]));
        assert!(bits(&pcm[2 * (at + 2 * r)..], &mixed[2 * (at + 2 * r)..]));
        let (mut stereo, mut mono) = (0.0_f32, 0.0_f32);
        for index in at..at + 2 * r {
            let left = mixed[2 * index] - pcm[2 * index];
            let right = mixed[2 * index + 1] - pcm[2 * index + 1];
            stereo = stereo.max(left.abs()).max(right.abs());
            mono = mono.max((0.5 * (left + right)).abs());
        }
        assert!((0.01..0.10).contains(&stereo) && (0.01..0.10).contains(&mono));
        println!("{scene:?}: quiet window at {at}/{rate}s, RMS {:.6}; four-cue peak stereo {stereo:.6}, mono {mono:.6}", (energy(at) / (2 * window) as f32).sqrt());
    }
}
