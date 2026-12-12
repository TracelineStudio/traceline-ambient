//! The Contes de Silicium contract is exercised through the public transport.

use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
use traceline_ambient::{
    intensity_from_level, seed_from_text, Intensity, Scene, SoundControl, SoundEngine, SoundError,
    SoundEvent, SoundState, Style, Transition,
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
    use std::{sync::Barrier, thread};
    let r = 48_000u32;
    let limit = 1_500_000;
    let (mut control, mut audio) = session(r);
    let next = SoundState {
        style: Style::Lofi,
        seed: seed_from_text("Chapitre huit"),
        ..state()
    };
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
            c.apply_state_at(at, &next, Transition::Immediate)
        });
        let cue_at = publish(&mut control, state_at + 70_000, &mut |c, at| {
            c.trigger_at(at, SoundEvent::Cloche)
        });
        let quiet = SoundState {
            silence: true,
            ..next
        };
        let mute_at = publish(&mut control, cue_at + 20_000, &mut |c, at| {
            c.apply_state_at(at, &quiet, Transition::Immediate)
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
        .apply_state_at(state_at, &next, Transition::Immediate)
        .unwrap();
    replay.trigger_at(cue_at, SoundEvent::Cloche).unwrap();
    replay
        .apply_state_at(
            mute_at,
            &SoundState {
                silence: true,
                ..next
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
