use super::*;
use std::{
    collections::HashSet,
    ffi::CString,
    path::{Path, PathBuf},
};

const RATE: u32 = 48_000;
const SEED: u64 = 17;

pub(super) fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../ambient/fixtures")
}

fn scores_dir() -> PathBuf {
    fixture_root().join("pieces")
}

fn catalog_scores() -> PathBuf {
    super::playlist_tests::authored().join("pieces")
}

fn c_path(path: &Path) -> CString {
    CString::new(path.to_str().unwrap()).unwrap()
}

struct Player(*mut TAPlayer);

impl Player {
    fn open(score: &Path, fade: u32) -> Self {
        let path = c_path(score);
        let player = unsafe { ta_player_open(path.as_ptr(), RATE, SEED, fade) };
        assert!(!player.is_null(), "could not open {}", score.display());
        Self(player)
    }

    fn running(&self, running: bool) {
        unsafe { ta_player_set_running(self.0, running) }
    }

    fn frames(&self) -> u64 {
        unsafe { ta_player_frames(self.0) }
    }

    fn quiet(&self) -> bool {
        unsafe { ta_player_is_quiet(self.0) }
    }

    fn render(&mut self, frames: usize) -> [Vec<f32>; 2] {
        let mut left = vec![f32::NAN; frames];
        let mut right = vec![f32::NAN; frames];
        let count = frames.try_into().unwrap();
        assert!(unsafe {
            ta_player_render(self.0, left.as_mut_ptr(), right.as_mut_ptr(), count, count)
        });
        [left, right]
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe { ta_player_destroy(self.0) }
    }
}

fn direct(score: &Path, count: usize) -> Vec<f32> {
    let mut engine = AmbientEngine::with_piece(
        AmbientConfig {
            sample_rate: RATE,
            seed: SEED,
            ..AmbientConfig::default()
        },
        Piece::open(score).unwrap(),
    );
    let mut output = vec![0.0; count * 2];
    engine.render(&mut output);
    output
}

fn same_samples(output: &[Vec<f32>; 2], expected: &[f32]) {
    for (index, pair) in expected.as_chunks::<2>().0.iter().enumerate() {
        for channel in 0..2 {
            assert_eq!(
                output[channel][index].to_bits(),
                pair[channel].to_bits(),
                "frame {index}, channel {channel}"
            );
        }
    }
}

#[test]
fn document_playback_uses_the_validated_score_without_reopening_its_file() {
    let mut error = std::ptr::null_mut();
    let score = {
        let text = std::fs::read(scores_dir().join("courtyard.txt")).unwrap();
        unsafe { ta_score_parse(text.as_ptr(), text.len(), &mut error) }
    };
    assert!(error.is_null());
    assert!(!score.is_null());
    assert_eq!(
        unsafe { CStr::from_ptr(ta_score_title(score)) }.to_bytes(),
        b"Courtyard"
    );
    let mut player = Player(unsafe { ta_player_from_score(score, RATE, SEED, 0) });
    unsafe { ta_score_destroy(score) };
    assert!(!player.0.is_null());
    let count = 4096;
    assert_eq!(player.render(count), [vec![0.0; count], vec![0.0; count]]);
    assert_eq!(player.frames(), 0);
    player.running(true);
    same_samples(
        &player.render(count),
        &direct(&scores_dir().join("courtyard.txt"), count),
    );
    assert_eq!(player.frames(), count as u64);
}

#[test]
fn legacy_document_import_does_not_apply_the_embedding_byte_cap() {
    // The existing C entry point keeps its expansion-only rule; the host
    // app, not this symbol, decides how many bytes to read from a picker.
    let mut text = std::fs::read_to_string(scores_dir().join("courtyard.txt")).unwrap();
    text.push_str("\n# ");
    text.push_str(&" ".repeat(Piece::MAX_DOCUMENT_BYTES + 1 - text.len()));
    let score = unsafe { ta_score_parse(text.as_ptr(), text.len(), ptr::null_mut()) };
    assert!(
        !score.is_null(),
        "the legacy symbol accepts the oversized comment"
    );
    let title = unsafe { CStr::from_ptr(ta_score_title(score)) }
        .to_bytes()
        .to_vec();
    unsafe { ta_score_destroy(score) };
    assert_eq!(title, b"Courtyard");
}

#[test]
fn document_errors_name_the_parser_line_and_the_missing_companion() {
    let malformed =
        "format 1\ntitle Evening\nkey d unknown-mode\n[a]\nbars 2\nstrings: [c3 g3 e4]:32\n";
    let with_companion = "format 1\nalbum shared.txt\n[a]\nbars 2\nstrings: [c3 g3 e4]:32\n";
    for (text, line, details) in [
        (malformed, 3, &["unknown-mode"][..]),
        (
            with_companion,
            2,
            &["shared.txt", "choose a self-contained score"][..],
        ),
    ] {
        let mut error = std::ptr::null_mut();
        let score = unsafe { ta_score_parse(text.as_ptr(), text.len(), &mut error) };
        assert!(score.is_null(), "the document should not be ready to play");
        assert!(!error.is_null());
        let diagnostic = unsafe { CStr::from_ptr(error) }
            .to_string_lossy()
            .into_owned();
        unsafe { ta_score_error_free(error) };
        assert!(
            diagnostic.starts_with(&format!("line {line}:")),
            "{diagnostic}"
        );
        for detail in details {
            assert!(diagnostic.contains(detail), "{diagnostic}");
        }
    }
}

#[test]
#[ignore = "requires the verified score pack and staged iOS resources"]
fn catalog_bundled_scores_match_direct_rust_in_both_channels() {
    // The iOS catalog takes every shipped score, but not the shared notation alone.
    let mut scores: Vec<_> = catalog_scores()
        .read_dir()
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("tlscore" | "tlambient" | "txt")
            )
        })
        .collect();
    let companions: HashSet<_> = scores
        .iter()
        .flat_map(|path| Piece::sources(path).into_iter().skip(1))
        .collect();
    scores.retain(|path| !companions.contains(path));
    scores.sort();
    let root = super::playlist_tests::authored();
    super::playlist_tests::check_score_inventory(&root);
    assert!(!scores.is_empty());
    println!(
        "{} standalone scores, excluding shared notation",
        scores.len()
    );

    compare_against_engine(scores);
}

#[test]
fn bridge_renders_the_same_pcm_as_rust_with_relative_shared_notation() {
    // TRA-156: test bridge and offline parity without a catalog checkout.
    compare_against_engine([scores_dir().join("morning.txt")]);
}

fn compare_against_engine(scores: impl IntoIterator<Item = PathBuf>) {
    let counts = [1, 64, 511, 256, 257, 2048, 41_999];
    let total: usize = counts.iter().sum();
    for score in scores {
        let name = score.file_name().unwrap().to_str().unwrap();
        let expected = direct(&score, total);
        assert!(expected.iter().all(|sample| sample.is_finite()), "{name}");
        assert!(expected.iter().any(|sample| *sample != 0.0), "{name}");
        let mut player = Player::open(&score, 0);
        player.running(true);
        let mut offset = 0;
        for count in counts {
            same_samples(
                &player.render(count),
                &expected[offset * 2..(offset + count) * 2],
            );
            offset += count;
        }
        assert_eq!(player.frames(), total as u64);
        println!("{name}: {total} frames match bit for bit in L/R at {RATE} Hz, seed {SEED}; blocks {counts:?}");
    }
}

#[test]
fn transport_ramps_freeze_and_resume_the_score() {
    let fade = RATE / 200;
    let length = fade as usize;
    let play = 4096;
    let score = scores_dir().join("courtyard.txt");
    let mut player = Player::open(&score, fade);
    let silent = [vec![0.0; length], vec![0.0; length]];
    assert_eq!(player.render(length), silent);
    assert_eq!(player.frames(), 0);
    let expected = direct(&score, play + length);
    player.running(true);
    let first = player.render(play);
    for channel in 0..2 {
        for index in 0..length {
            let gain = (index + 1) as f32 / fade as f32;
            assert_eq!(first[channel][index], expected[2 * index + channel] * gain);
        }
    }
    assert_eq!(player.frames(), play as u64);
    player.running(false);
    assert!(!player.quiet());
    let head = player.render(1);
    assert!(!player.quiet());
    let rest = player.render(length - 1);
    assert!(player.quiet());
    for channel in 0..2 {
        let last = expected[2 * (play - 1) + channel];
        assert_ne!(last, 0.0);
        assert_eq!(head[channel][0], last * ((fade - 1) as f32 / fade as f32));
        assert_eq!(rest[channel][length - 2], 0.0);
    }
    assert_eq!(player.render(length), silent);
    assert_eq!(player.frames(), play as u64);
    player.running(true);
    let resumed = player.render(length);
    for channel in 0..2 {
        assert_eq!(
            resumed[channel][length - 1],
            expected[2 * (play + length - 1) + channel]
        );
    }
    assert_eq!(player.frames(), (play + length) as u64);
    drop(player);
    let mut restarted = Player::open(&score, fade);
    assert_eq!(restarted.frames(), 0);
    restarted.running(true);
    assert_eq!(restarted.render(play), first);
    println!("Attic: {fade}-frame ramps, zero score frames consumed while paused, restart matches first {play} frames");
}

#[test]
fn render_fills_uninitialized_planes() {
    // The C header allows output planes that have no initial sample values.
    const COUNT: usize = 2 * CHUNK + 1;
    let score = scores_dir().join("courtyard.txt");
    let player = Player::open(&score, 0);
    let render = || {
        let mut planes = [[MaybeUninit::<f32>::uninit(); COUNT]; 2];
        let [left, right] = &mut planes;
        let count = COUNT as u32;
        assert!(unsafe {
            ta_player_render(
                player.0,
                left.as_mut_ptr().cast(),
                right.as_mut_ptr().cast(),
                count,
                count,
            )
        });
        // A successful call has written every requested sample in both planes.
        unsafe { planes.map(|plane| Vec::from(plane.map(|sample| sample.assume_init()))) }
    };

    let silence = render();
    assert!(silence.iter().flatten().all(|sample| sample.to_bits() == 0));
    player.running(true);
    let expected = direct(&score, COUNT);
    assert!(expected.iter().any(|sample| *sample != 0.0));
    same_samples(&render(), &expected);
}

#[test]
fn rejects_invalid_rate_and_short_planes() {
    let file = scores_dir().join("courtyard.txt");
    let score = c_path(&file);
    assert!(unsafe { ta_player_open(score.as_ptr(), 0, SEED, 0) }.is_null());
    let player = Player::open(&file, 0);
    player.running(true);
    let mut left = [f32::NAN];
    let mut right = [f32::NAN];
    assert!(!unsafe { ta_player_render(player.0, left.as_mut_ptr(), right.as_mut_ptr(), 2, 1) });
    assert!(left[0].is_nan() && right[0].is_nan());
    assert_eq!(player.frames(), 0);
}

#[test]
#[ignore = "requires the verified, published general SoundFont"]
fn optional_general_bank_changes_only_scores_using_its_programs() {
    // A package must not change scores that do not ask for its programs.
    let bank = std::env::var_os("AMBIENT_IOS_SOUNDFONT").expect("set AMBIENT_IOS_SOUNDFONT");
    let bank = c_path(Path::new(&bank));
    assert!(unsafe { ta_soundfont_readable(bank.as_ptr()) });
    for (name, uses_bank) in [("chapel", true), ("foundry", true), ("attic", false)] {
        let score = catalog_scores().join(format!("{name}.txt"));
        let path = c_path(&score);
        let with_bank =
            unsafe { ta_player_open_with_bank(path.as_ptr(), RATE, SEED, 0, bank.as_ptr()) };
        assert!(
            !with_bank.is_null(),
            "{name} should open with the released bank"
        );
        let mut with_bank = Player(with_bank);
        let mut built_in = Player::open(&score, 0);
        assert_eq!(
            unsafe { ta_player_uses_bank(with_bank.0) },
            uses_bank,
            "{name}"
        );
        assert!(!unsafe { ta_player_uses_bank(built_in.0) });
        with_bank.running(true);
        built_in.running(true);
        let count = RATE as usize * 6;
        let sampled = with_bank.render(count);
        let built_in_pcm = built_in.render(count);
        let differs = different_pcm(&sampled, &built_in_pcm);
        assert_eq!(differs, uses_bank, "{name} PCM at {RATE} Hz");
        println!(
            "{name}: {count} stereo frames {}, bank active: {uses_bank}",
            if differs {
                "differ"
            } else {
                "match bit for bit"
            }
        );
    }
}

#[test]
#[ignore = "requires the verified, published general SoundFont"]
fn optional_general_bank_applies_to_an_imported_chapel_score() {
    let score = std::fs::read(catalog_scores().join("chapel.txt")).unwrap();
    let bank = std::env::var_os("AMBIENT_IOS_SOUNDFONT").expect("set AMBIENT_IOS_SOUNDFONT");
    let bank = c_path(Path::new(&bank));
    let parsed = unsafe { ta_score_parse(score.as_ptr(), score.len(), ptr::null_mut()) };
    assert!(!parsed.is_null());
    let built_in = unsafe { ta_player_from_score(parsed, RATE, SEED, 0) };
    let sampled = unsafe { ta_player_from_score_with_bank(parsed, RATE, SEED, 0, bank.as_ptr()) };
    unsafe { ta_score_destroy(parsed) };
    assert!(!built_in.is_null() && !sampled.is_null());
    let mut built_in = Player(built_in);
    let mut sampled = Player(sampled);
    assert!(unsafe { ta_player_uses_bank(sampled.0) });
    built_in.running(true);
    sampled.running(true);
    let count = RATE as usize * 6;
    assert!(different_pcm(
        &sampled.render(count),
        &built_in.render(count)
    ));
}

#[test]
#[ignore = "requires the verified, published general SoundFont"]
fn optional_general_bank_survives_the_authored_solstice_handoff() {
    let playlist_path = catalog_scores().join("../playlists/solstice.txt");
    let path = c_path(&playlist_path);
    let bank = std::env::var_os("AMBIENT_IOS_SOUNDFONT").expect("set AMBIENT_IOS_SOUNDFONT");
    let bank = c_path(Path::new(&bank));
    let playlist = unsafe { ta_playlist_open(path.as_ptr()) };
    assert!(!playlist.is_null());
    let built_in = unsafe { ta_player_open_playlist(playlist, RATE, SEED, 0) };
    let sampled =
        unsafe { ta_player_open_playlist_with_bank(playlist, RATE, SEED, 0, bank.as_ptr()) };
    unsafe { ta_playlist_destroy(playlist) };
    assert!(!built_in.is_null() && !sampled.is_null());
    let mut built_in = Player(built_in);
    let mut sampled = Player(sampled);
    assert!(unsafe { ta_player_uses_bank(sampled.0) });
    built_in.running(true);
    sampled.running(true);
    let opening = Piece::open(catalog_scores().join("solstice-1.txt")).unwrap();
    // Playback leaves the first pass three seconds early to omit its warm-in.
    // Once that pass and the overlap are behind us, only part two contributes PCM.
    let past_fade =
        ((opening.pass_seconds(1).unwrap() - 3.0) * f64::from(RATE)).ceil() as usize + 1;
    for count in (0..past_fade)
        .step_by(4096)
        .map(|pos| (past_fade - pos).min(4096))
    {
        sampled.render(count);
        built_in.render(count);
    }
    for player in [&sampled, &built_in] {
        let state = unsafe { ta_player_sequence_state(player.0) };
        assert_eq!(
            (state.part, state.status),
            (1, 0),
            "part two must be active"
        );
        assert!(
            state.part_frames >= u64::from(RATE) * 12,
            "the authored fade must be over"
        );
    }
    let mut differs = false;
    for _ in 0..(RATE as usize * 64).div_ceil(4096) {
        differs |= different_pcm(&sampled.render(4096), &built_in.render(4096));
    }
    assert!(differs, "the worker-prepared second part must use the bank");
}

fn different_pcm(a: &[Vec<f32>; 2], b: &[Vec<f32>; 2]) -> bool {
    a.iter()
        .zip(b)
        .any(|(a, b)| a.iter().zip(b).any(|(a, b)| a.to_bits() != b.to_bits()))
}

#[test]
#[ignore = "requires the verified, published general SoundFont"]
fn optional_general_bank_plays_foundry_room_kit_without_other_sampled_parts() {
    let foundry = std::fs::read_to_string(catalog_scores().join("foundry.txt")).unwrap();
    let line = |text: &'static str| foundry.lines().find(|line| line.starts_with(text)).unwrap();
    let drums = foundry
        .split_once("[sound drums]\n")
        .unwrap()
        .1
        .split_once("\n\n")
        .unwrap()
        .0;
    struct ScratchScore(PathBuf);
    impl Drop for ScratchScore {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let score =
        ScratchScore(std::env::temp_dir().join(format!("foundry-room-{}.txt", std::process::id())));
    std::fs::write(
        &score.0,
        format!(
            "{}\n{}\nplay alone\n\n[sound drums]\n{drums}\n\n[alone]\nbars 1\n{}\n",
            line("format "),
            line("tempo "),
            line("kick:")
        ),
    )
    .unwrap();
    let bank = std::env::var_os("AMBIENT_IOS_SOUNDFONT").expect("set AMBIENT_IOS_SOUNDFONT");
    let bank = c_path(Path::new(&bank));
    let path = c_path(&score.0);
    let sampled = unsafe { ta_player_open_with_bank(path.as_ptr(), RATE, SEED, 0, bank.as_ptr()) };
    assert!(!sampled.is_null());
    let mut sampled = Player(sampled);
    let mut built_in = Player::open(&score.0, 0);
    sampled.running(true);
    built_in.running(true);
    let count = RATE as usize;
    assert!(
        different_pcm(&sampled.render(count), &built_in.render(count)),
        "Foundry's isolated room kick must not sound like its stand-in"
    );
    assert!(unsafe { ta_player_uses_bank(sampled.0) });
    println!("Foundry room kick: {count} isolated stereo frames differ from the stand-in");
}

#[test]
fn built_in_only_score_does_not_open_the_soundfont_file() {
    let score = scores_dir().join("courtyard.txt");
    let path = c_path(&score);
    // A shipped score is readable but not an SF2; parsing it would fail.
    let prepared = unsafe { ta_player_open_with_bank(path.as_ptr(), RATE, SEED, 0, path.as_ptr()) };
    assert!(!prepared.is_null());
    let player = Player(prepared);
    assert!(!unsafe { ta_player_uses_bank(player.0) });
}
