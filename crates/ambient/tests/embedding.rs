//! Public Rust consumer checks for the approved library integration contract.

#[path = "support/heap.rs"]
mod heap;

use std::{
    fs,
    mem::MaybeUninit,
    path::{Path, PathBuf},
};
use traceline_score::{
    AmbientConfig, AmbientEngine, Piece, PieceError, Playlist, PlaylistRun, RenderSpec, SoundBank,
    Spatial,
};

const SEED: u64 = 7;

struct Fixture {
    root: PathBuf,
    title: &'static str,
    album: &'static str,
    album_line: usize,
    format_line: usize,
    playlist: &'static str,
    references: &'static [&'static str],
    last_entry: &'static str,
}

impl Fixture {
    fn local() -> Self {
        Self {
            root: Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures"),
            title: "Morning window",
            album: "shared.txt",
            album_line: 5,
            format_line: 1,
            playlist: "morning.txt",
            references: &["../pieces/morning.txt", "../pieces/courtyard.txt"],
            last_entry: "answer",
        }
    }

    fn playlist_path(&self) -> PathBuf {
        self.root.join("playlists").join(self.playlist)
    }

    fn score_path(&self, index: usize) -> PathBuf {
        self.root.join("playlists").join(self.references[index])
    }

    fn score(&self, index: usize) -> String {
        fs::read_to_string(self.score_path(index)).unwrap()
    }

    fn companion(&self) -> String {
        fs::read_to_string(self.root.join("pieces").join(self.album)).unwrap()
    }

    fn document(&self, text: &str, companion: &str) -> Result<Piece, PieceError> {
        Piece::parse_document(text, |name| {
            if name == self.album {
                Ok(companion)
            } else {
                Err(format!("supply the companion score « {name} »"))
            }
        })
    }
}

fn padded_document(text: &str, bytes: usize) -> String {
    let mut padded = format!("{text}\n# ");
    padded.push_str(&"é".repeat((bytes - padded.len()) / 2));
    if padded.len() < bytes {
        padded.push(' ');
    }
    padded
}

#[test]
fn host_document_reports_companion_and_byte_limits() {
    check_document(&Fixture::local());
}

fn check_document(fixture: &Fixture) {
    // The library contract keeps the score's line for resolver failures.
    let score = &fixture.score(0);
    let companion = &fixture.companion();
    let missing = Piece::parse_document(score, |name| {
        assert_eq!(name, fixture.album);
        Err(format!("supply the companion score « {name} »"))
    })
    .unwrap_err();
    assert_eq!(missing.line, fixture.album_line);
    assert_eq!(
        missing.message,
        format!("supply the companion score « {} »", fixture.album)
    );

    let malformed = companion.replacen("format 1", "format 0", 1);
    let inner = Piece::parse_document(score, |_| Ok(&malformed)).unwrap_err();
    assert_eq!(inner.line, fixture.album_line);
    assert!(
        inner
            .message
            .contains(&format!("line {}:", fixture.format_line)),
        "{inner}"
    );

    for lane in ["lead2", "sequence2"] {
        let companion = companion.trim_end();
        let setting_line = companion.lines().count() + 3;
        let invalid = format!("{companion}\n\n[sound {lane}]\ninstrument recording\n");
        let deferred = Piece::parse_document(score, |_| Ok(&invalid)).unwrap_err();
        assert_eq!(deferred.line, fixture.album_line);
        assert!(
            deferred.message.contains(&format!("line {setting_line}:"))
                && deferred.message.contains("as in « recording break »"),
            "{lane}: {deferred}"
        );
        println!("document: deferred {lane} setting: {deferred}");
    }

    let limit = 1_048_576;
    let boundary = padded_document(score, limit);
    let companion_boundary = padded_document(companion, limit);
    let piece = Piece::parse_document(&boundary, |name| {
        assert_eq!(name, fixture.album);
        Ok(&companion_boundary)
    })
    .expect("a valid score and companion at the per-document limit");
    assert_eq!(piece.title(), fixture.title);

    let too_large_score = padded_document(score, limit + 1);
    let oversized = Piece::parse_document(&too_large_score, |_| {
        panic!("a score over the byte limit must fail before companion lookup")
    })
    .unwrap_err();
    assert_eq!(oversized.line, 0);
    assert!(oversized.message.contains("shorten it or split"));

    let too_large_album = padded_document(companion, limit + 1);
    let oversized_album = Piece::parse_document(score, |_| Ok(&too_large_album)).unwrap_err();
    assert_eq!(oversized_album.line, fixture.album_line);
    assert!(oversized_album.message.contains("shorten the companion"));
    let legacy =
        Piece::parse_document_with_expansion_limit(&too_large_score, |_| Ok(&too_large_album))
            .expect("existing player imports have no byte cap below the expansion limit");
    assert_eq!(legacy.title(), fixture.title);
    println!("document: {limit} bytes accepted per input; missing: {missing}; invalid: {inner}; oversized score (line {}): {oversized}; oversized companion: {oversized_album}; legacy route accepts both at one byte over the embedding cap", oversized.line);
}

fn same_pcm(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    if let Some((sample, (&actual, &expected))) = actual
        .iter()
        .zip(expected)
        .enumerate()
        .find(|(_, (a, b))| a.to_bits() != b.to_bits())
    {
        panic!("PCM mismatch at sample {sample}: {actual:?} != {expected:?}");
    }
}

#[test]
fn prepared_score_matches_legacy_float_bits_in_both_buffer_forms() {
    check_pcm(&Fixture::local());
}

fn check_pcm(fixture: &Fixture) {
    // The embedding contract keeps the same target's PCM and counts only
    // whole stereo frames, even when the caller provides an odd tail.
    const RATE: u32 = 48_000;
    const FRAMES: usize = 32_768;
    // A nonzero high word catches accidental seed narrowing.
    const WIDE_SEED: u64 = (1 << 60) | SEED;
    let score = fixture.score(0);
    let companion = fixture.companion();
    let parse = || fixture.document(&score, &companion).unwrap();
    assert!(RenderSpec::new(8_000, SEED, Spatial::Stereo).is_ok());
    assert!(RenderSpec::new(384_000, SEED, Spatial::Stereo).is_ok());
    for rate in [7_999, 384_001] {
        let error = AmbientEngine::prepare_piece((rate, SEED, Spatial::Stereo), parse(), None)
            .err()
            .expect("preparation rejects unsupported host rates");
        assert_eq!(error.sample_rate, rate);
        println!("rate rejected: {error}");
    }

    for (seed, spatial) in [(SEED, Spatial::Stereo), (WIDE_SEED, Spatial::Binaural)] {
        let spec = RenderSpec::new(RATE, seed, spatial).unwrap();
        assert_eq!(
            (spec.sample_rate(), spec.seed(), spec.spatial()),
            (RATE, seed, spatial)
        );
        let file = Piece::open(fixture.score_path(0)).unwrap();
        let mut legacy = AmbientEngine::with_piece(
            AmbientConfig {
                seed,
                sample_rate: RATE,
                spatial,
                ..AmbientConfig::default()
            },
            file,
        );
        let mut expected = vec![0.0; 2 * FRAMES];
        for chunk in expected.chunks_mut(2 * 256) {
            legacy.render(chunk);
        }
        let nonzero = expected.iter().filter(|sample| **sample != 0.0).count();
        assert!(nonzero > 0);

        let mut initialized = AmbientEngine::prepare_piece(spec, parse(), None).unwrap();
        let mut actual = vec![f32::NAN; 2 * FRAMES + 1];
        let initialized_heap = heap::observe(|| {
            for chunk in actual.chunks_mut(2 * 127) {
                initialized.render(chunk);
            }
        });
        same_pcm(&actual[..2 * FRAMES], &expected);
        assert_eq!(actual[2 * FRAMES].to_bits(), 0);
        assert_eq!(initialized.frames_rendered(), FRAMES as u64);

        let mut uninitialized = AmbientEngine::prepare_piece(spec, parse(), None).unwrap();
        let mut output = vec![MaybeUninit::new(f32::NAN); 2 * FRAMES + 1];
        uninitialized.render_uninit(&mut []);
        assert_eq!(uninitialized.frames_rendered(), 0);
        let uninitialized_heap = heap::observe(|| {
            for chunk in output.chunks_mut(2 * 193) {
                uninitialized.render_uninit(chunk);
            }
        });
        let actual: Vec<_> = output
            .into_iter()
            // Every slot started as a valid NaN, even if a write is skipped.
            .map(|sample| unsafe { sample.assume_init() })
            .collect();
        same_pcm(&actual[..2 * FRAMES], &expected);
        assert_eq!(actual[2 * FRAMES].to_bits(), 0);
        assert_eq!(uninitialized.frames_rendered(), FRAMES as u64);
        assert_eq!([initialized_heap, uninitialized_heap], [[0; 3]; 2]);
        println!("PCM: {FRAMES} stereo frames at {RATE} Hz, seed {seed}, {spatial:?}; {nonzero} nonzero samples; both buffer forms match legacy bits, odd tails zeroed");
        println!("heap calls (allocations, reallocations, frees): initialized {initialized_heap:?}, MaybeUninit {uninitialized_heap:?}");
    }
}

#[test]
fn prepared_score_keeps_the_hosts_recording_after_the_bank_is_dropped() {
    // The embedding contract takes a preloaded bank but returns an owned
    // renderer. Use the recording sketch and a shipped four-second sample.
    let score = Piece::parse_document(
        include_str!("../examples/scores/recording-break.txt"),
        |name| Err(format!("this recording sketch has no companion: {name}")),
    )
    .unwrap();
    let config = AmbientConfig {
        seed: SEED,
        ..AmbientConfig::default()
    };
    let spec = RenderSpec::new(config.sample_rate, SEED, config.spatial).unwrap();
    let (mut prepared, mut legacy) = {
        let bank = SoundBank::recording(
            "break",
            include_bytes!("../assets/lofi/rhodes_059_medium.wav"),
        )
        .unwrap();
        (
            AmbientEngine::prepare_piece(spec, score.clone(), Some(&bank)).unwrap(),
            AmbientEngine::with_bank(config, Some(score.clone()), &bank),
        )
    };
    let mut actual = vec![0.0; 2 * config.sample_rate as usize];
    let mut expected = actual.clone();
    let mut fallback = actual.clone();
    prepared.render(&mut actual);
    legacy.render(&mut expected);
    AmbientEngine::with_piece(config, score).render(&mut fallback);
    same_pcm(&actual, &expected);
    assert_ne!(
        actual, fallback,
        "the supplied recording changes the output"
    );
}

#[test]
fn resolved_playlist_checks_every_score_before_offline_rendering() {
    check_playlist(&Fixture::local());
}

fn check_playlist(fixture: &Fixture) {
    // The embedding contract refuses a missing later file before starting,
    // rather than falling back to generated music mid-playlist.
    let reference_texts: Vec<_> = (0..fixture.references.len())
        .map(|index| fixture.score(index))
        .collect();
    let companion = fixture.companion();
    let lookup = |reference: &str| {
        let index = fixture
            .references
            .iter()
            .position(|&name| name == reference)
            .expect("a known playlist reference");
        fixture.document(&reference_texts[index], &companion)
    };
    let playlist = Playlist::parse(&fs::read_to_string(fixture.playlist_path()).unwrap()).unwrap();
    let last = fixture.references.len() - 1;
    let mut requested = Vec::new();
    let missing = playlist
        .clone()
        .resolve(|reference| {
            requested.push(reference.to_owned());
            if reference == fixture.references[last] {
                Err(PieceError {
                    line: 0,
                    message: "supply the missing score".into(),
                })
            } else {
                lookup(reference)
            }
        })
        .unwrap_err();
    assert_eq!(requested, fixture.references);
    assert_eq!(
        (
            missing.index,
            missing.entry.as_str(),
            missing.reference.as_str()
        ),
        (last, fixture.last_entry, fixture.references[last]),
    );
    assert_eq!(missing.source.message, "supply the missing score");
    println!("missing before start: {missing}");

    requested.clear();
    let resolved = playlist
        .resolve(|reference| {
            requested.push(reference.to_owned());
            lookup(reference)
        })
        .unwrap();
    assert_eq!(requested, fixture.references);

    const RATE: u32 = 8_000;
    let file = Playlist::open(fixture.playlist_path()).unwrap();
    let mut expected = PlaylistRun::new(
        &file,
        AmbientConfig {
            seed: SEED,
            sample_rate: RATE,
            ..AmbientConfig::default()
        },
        None,
    );
    let mut actual =
        resolved.start_offline(RenderSpec::new(RATE, SEED, Spatial::Stereo).unwrap(), None);
    let frames = file.transition_frame(0, RATE) as usize + RATE as usize;
    let mut expected_output = vec![0.0; 2 * frames];
    let mut actual_output = vec![0.0; 2 * frames];
    for chunk in expected_output.chunks_mut(2 * 1024) {
        expected.render(chunk);
    }
    for chunk in actual_output.chunks_mut(2 * 193) {
        actual.render(chunk);
    }
    assert_eq!(actual.index(), 1);
    same_pcm(&actual_output, &expected_output);
    println!("playlist: resolved {requested:?}; {frames} frames at {RATE} Hz match the file-loaded run through entry {}", actual.index());
}

#[test]
fn offline_playlist_renders_with_a_transition_beyond_u32() {
    check_wide_playlist();
}

fn check_wide_playlist() {
    // At 192 kHz this length is 2^32 frames, which truncates to zero
    // if converted to a 32-bit index before bounding the render block.
    const RATE: u32 = 192_000;
    let fixture = Fixture::local();
    let playlist = fs::read_to_string(fixture.playlist_path())
        .unwrap()
        .replacen("passes 1", "minutes 372.82702223", 1);
    let playlist = Playlist::parse(&playlist).unwrap();
    let references: Vec<_> = (0..fixture.references.len())
        .map(|index| fixture.score(index))
        .collect();
    let companion = fixture.companion();
    assert_eq!(playlist.transition_frame(0, RATE), 1 << 32);
    let resolved = playlist
        .resolve(|reference| {
            let index = fixture
                .references
                .iter()
                .position(|&name| name == reference)
                .unwrap();
            fixture.document(&references[index], &companion)
        })
        .unwrap();
    let spec = RenderSpec::new(RATE, SEED, Spatial::Stereo).unwrap();
    let mut run = resolved.start_offline(spec, None);
    let first = fixture.document(&references[0], &companion).unwrap();
    let mut engine = AmbientEngine::prepare_piece(spec, first, None).unwrap();
    let mut actual = [0.0; 512];
    let mut expected = [0.0; 512];
    run.render(&mut actual);
    engine.render(&mut expected);
    assert!(expected.iter().any(|sample| *sample != 0.0));
    same_pcm(&actual, &expected);
    assert_eq!(run.index(), 0);
    println!("playlist: 256 frames match direct playback with a transition at 2^32 frames");
}

#[test]
#[ignore = "requires the verified music catalog staged by tools/score-pack.py"]
fn catalog_embedding_blazing_rides() {
    let fixture = Fixture {
        root: std::env::var_os("AMBIENT_SCORE_PACK")
            .expect("set AMBIENT_SCORE_PACK to the verified pack from tools/score-pack.py")
            .into(),
        title: "Blazing Rides I: the oath",
        album: "blazing-rides-album.txt",
        album_line: 34,
        format_line: 41,
        playlist: "blazing-rides.txt",
        references: &[
            "../pieces/blazing-rides-1.txt",
            "../pieces/blazing-rides-2.txt",
            "../pieces/blazing-rides-3.txt",
            "../pieces/blazing-rides-4.txt",
        ],
        last_entry: "ascent",
    };
    check_document(&fixture);
    check_pcm(&fixture);
    check_playlist(&fixture);
    check_wide_playlist();
}
