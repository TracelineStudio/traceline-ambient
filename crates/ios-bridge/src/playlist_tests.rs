use super::*;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use traceline_score::PlaylistRun;

const SEED: u64 = 1;
const BLOCKS: [usize; 6] = [256, 511, 127, 1024, 4096, 73];
const WORKS: [(&str, usize, u32); 3] = [
    ("nebula", 8, 2),
    ("solstice", 3, 1),
    ("blazing-rides", 4, 1),
];

pub(super) fn catalog() -> PathBuf {
    std::env::var_os("AMBIENT_SCORE_PACK")
        .expect("set AMBIENT_SCORE_PACK to the verified pack from tools/score-pack.py")
        .into()
}

pub(super) fn authored() -> PathBuf {
    std::env::var_os("AMBIENT_IOS_BUNDLE")
        .expect("set AMBIENT_IOS_BUNDLE to an unsigned app or the staged iOS catalog")
        .into()
}

fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = dir
        .read_dir()
        .unwrap()
        .map(|entry| entry.unwrap())
        .filter(|entry| entry.file_type().unwrap().is_file())
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

pub(super) fn check_score_inventory(root: &Path) {
    let source = catalog().join("pieces");
    let shipped = root.join("pieces");
    assert_matches_catalog_tree(&source, &shipped);
    assert!(
        !shipped.join("sketches").exists(),
        "sketches are not shipped"
    );
}

fn assert_matches_catalog_tree(source: &Path, shipped: &Path) {
    assert_eq!(file_names(source), file_names(shipped));
    for entry in source.read_dir().unwrap() {
        let entry = entry.unwrap();
        let destination = shipped.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            assert_matches_catalog_tree(&entry.path(), &destination);
        } else {
            assert_eq!(
                std::fs::read(entry.path()).unwrap(),
                std::fs::read(&destination).unwrap(),
                "catalog bytes in {}",
                destination.display()
            );
        }
    }
}

struct Metadata(*mut TAPlaylistV1);

impl Metadata {
    fn open(path: &Path) -> Self {
        let c_path = CString::new(path.to_str().unwrap()).unwrap();
        let handle = unsafe { ta_player_v1_playlist_open(c_path.as_ptr()) };
        assert!(!handle.is_null(), "could not open {}", path.display());
        Self(handle)
    }
}

impl Drop for Metadata {
    fn drop(&mut self) {
        unsafe { ta_player_v1_playlist_destroy(self.0) }
    }
}

struct Playing(*mut TAPlayerV1);
impl Drop for Playing {
    fn drop(&mut self) {
        unsafe { ta_player_v1_destroy(self.0) }
    }
}

#[test]
#[ignore = "requires the verified score pack and staged iOS resources"]
fn catalog_reads_the_authored_membership_through_the_bridge() {
    // The iOS release plan groups 8/3/4 score IDs without treating shared
    // notation or the separately released Nebula, the run as parts.
    let root = authored();
    {
        let mut playlists: Vec<_> = WORKS
            .iter()
            .map(|(name, _, _)| format!("{name}.txt"))
            .collect();
        playlists.sort();
        assert_eq!(
            file_names(&root.join("playlists")),
            playlists,
            "shipped playlist inventory"
        );
    }
    for name in ["CREDITS.md", "LICENSE"] {
        assert_eq!(
            std::fs::read(root.join("MusicCredits").join(name)).unwrap(),
            std::fs::read(catalog().join(name)).unwrap()
        );
    }
    for (name, count, _) in WORKS {
        let path = root.join("playlists").join(format!("{name}.txt"));
        assert_eq!(
            std::fs::read(&path).unwrap(),
            std::fs::read(catalog().join("playlists").join(format!("{name}.txt"))).unwrap()
        );
        let playlist = Metadata::open(&path);
        assert_eq!(unsafe { ta_player_v1_playlist_count(playlist.0) }, count);
        for index in 0..count {
            let part = unsafe { ta_player_v1_playlist_part_path(playlist.0, index) };
            assert!(!part.is_null());
            let part = unsafe { CStr::from_ptr(part) }.to_str().unwrap();
            let score = format!("../pieces/{name}-{}.txt", index + 1);
            assert_eq!(part, score);
            assert!(path.parent().unwrap().join(part).is_file());
        }
        assert!(unsafe { ta_player_v1_playlist_part_path(playlist.0, count) }.is_null());
        println!("{name}: {count} ordered authored score paths resolved");
    }
}

#[test]
#[ignore = "renders all three authored works twice for PCM equivalence"]
fn authored_works_match_offline_pcm_and_finish_at_the_authored_frame() {
    // The iOS release plan requires the authored passes, 12-second fades,
    // finite end, and the same output as an offline run before transport.
    for (name, count, passes) in WORKS {
        // Measure the shortest whole work at the app rate. The longer
        // works also compare every frame, at a lower rate to bound runtime.
        let rate = if name == "blazing-rides" {
            48_000
        } else {
            8_000
        };
        let root = authored();
        let path = root.join("playlists").join(format!("{name}.txt"));
        let playlist = Playlist::open(&path).unwrap();
        let metadata = Metadata::open(&path);
        let player = Playing(unsafe { ta_player_v1_open_playlist(metadata.0, rate, SEED, 0) });
        assert!(!player.0.is_null());
        drop(metadata);
        let base = AmbientConfig {
            sample_rate: rate,
            seed: SEED,
            ..AmbientConfig::default()
        };
        let mut offline = PlaylistRun::new(&playlist, base, None);
        let mut through = 0;
        let boundaries: Vec<_> = (0..count)
            .map(|i| {
                let score = root.join("pieces").join(format!("{name}-{}.txt", i + 1));
                let duration = Piece::open(score).unwrap().pass_seconds(passes).unwrap();
                // Authored overlap is 12 seconds; the runner's written-score
                // warming policy subtracts three seconds from a pass.
                let overlap = if i + 1 == count { 0.0 } else { 12.0 };
                through += ((duration - 3.0 - overlap) * f64::from(rate)) as u64;
                through
            })
            .collect();
        let end = through;
        let mut left = vec![0.0; 4096];
        let mut right = vec![0.0; 4096];
        let mut reference = vec![0.0; 8192];
        let mut position = 0;
        let budget = Duration::from_secs_f64(256.0 / f64::from(rate));
        let mut worst_overlap = Duration::ZERO;
        let mut over_budget = 0;
        let mut overlap_blocks = 0;
        let mut current = 0;
        unsafe { ta_player_v1_set_running(player.0, true) };
        for block in BLOCKS.into_iter().cycle() {
            let index = boundaries.partition_point(|frame| *frame <= position);
            if index == boundaries.len() {
                break;
            }
            // Alternate an exact boundary and a block straddling a handoff
            // to check both paths, including blocks longer than scratch.
            let in_overlap =
                index > 0 && position - boundaries[index - 1] + 256 <= u64::from(rate) * 12;
            let count = if in_overlap && position != boundaries[index - 1] {
                256
            } else if index != current {
                1
            } else if index + 1 == boundaries.len() {
                block.min((end - position) as usize + 5)
            } else if index % 2 == 0 {
                block.min((boundaries[index] - position) as usize)
            } else {
                block
            };
            let ((rendered, elapsed), moves) = test_heap::measure(|| {
                let start = Instant::now();
                let rendered = unsafe {
                    ta_player_v1_render(
                        player.0,
                        left.as_mut_ptr(),
                        right.as_mut_ptr(),
                        count as u32,
                        4096,
                    )
                };
                (rendered, start.elapsed())
            });
            assert!(rendered);
            assert_eq!(
                moves, [0; 3],
                "{name}, callback at {position} touched the heap"
            );
            if in_overlap && count == 256 {
                overlap_blocks += 1;
                worst_overlap = worst_overlap.max(elapsed);
                over_budget += usize::from(elapsed > budget);
            }
            offline.render(&mut reference[..count * 2]);
            let stop = position + count as u64;
            let played = boundaries
                .partition_point(|frame| *frame < stop)
                .min(boundaries.len() - 1);
            let state = unsafe { ta_player_v1_sequence_state(player.0) };
            assert_eq!(
                state.status,
                u32::from(stop >= end),
                "{name} readiness at {position}..{stop}"
            );
            assert_eq!(state.part, played as u32, "{name} at {position}..{stop}");
            let part_start = if played == 0 {
                0
            } else {
                boundaries[played - 1]
            };
            assert_eq!(
                state.part_frames,
                stop.min(end) - part_start,
                "{name} part clock at {stop}"
            );
            assert_eq!(
                offline.index(),
                played,
                "offline {name} at {position}..{stop}"
            );
            if played != current {
                println!(
                    "{name}: handoff to part {} at frame {} ({rate} Hz)",
                    played + 1,
                    boundaries[played - 1]
                );
                current = played;
            }
            for i in 0..count {
                if position + i as u64 >= end {
                    assert_eq!([left[i], right[i]], [0.0, 0.0]);
                    continue;
                }
                assert_eq!(
                    [left[i].to_bits(), right[i].to_bits()],
                    [reference[2 * i].to_bits(), reference[2 * i + 1].to_bits()],
                    "{name} stereo PCM mismatch at frame {}",
                    position + i as u64
                );
            }
            position += count as u64;
        }
        assert!(offline.is_over());
        assert_eq!(unsafe { ta_player_v1_frames(player.0) }, end);
        assert_eq!(unsafe { ta_player_v1_sequence_state(player.0) }.status, 1);
        assert!(unsafe {
            ta_player_v1_render(player.0, left.as_mut_ptr(), right.as_mut_ptr(), 511, 4096)
        });
        assert!(left[..511].iter().chain(&right[..511]).all(|s| *s == 0.0));
        assert_eq!(unsafe { ta_player_v1_frames(player.0) }, end);
        assert!(overlap_blocks > 0);
        let boundary = if rate == 48_000 {
            "app rate"
        } else {
            "comparison rate"
        };
        let budget_ms = budget.as_secs_f64() * 1_000.0;
        println!("{name}: {end} stereo frames bit-identical at {rate} Hz ({boundary}), seed {SEED}; zero heap operations in render; silent after end; {overlap_blocks} 256-frame overlap blocks, longest {worst_overlap:?}, {over_budget} over the {budget_ms:.2} ms budget (host, not device)");
    }
}

#[test]
fn a_missing_preparation_stops_at_the_fixture_handoff_without_skipping() {
    // TRA-56: when preparation misses a deadline, report it rather than
    // starting the wrong part or advancing the clock through missing music.
    let root = super::tests::fixture_root();
    let playlist = Playlist::open(root.join("playlists/morning.txt")).unwrap();
    let base = AmbientConfig {
        sample_rate: 8_000,
        seed: SEED,
        ..AmbientConfig::default()
    };
    // The fixture plays twelve bars at 80 BPM, less the warm-in and fade.
    let due = 31 * u64::from(base.sample_rate);
    let sequence = Sequence::prepare(&playlist, base, None).unwrap();
    let player = Playing(TAPlayerV1::new(
        Source::Playlist(Box::new(sequence)),
        0,
        None,
        false,
    ));
    let mut left = [0.0; 257];
    let mut right = [0.0; 257];
    unsafe { ta_player_v1_set_running(player.0, true) };
    while unsafe { ta_player_v1_frames(player.0) } + 257 <= due {
        assert!(unsafe {
            ta_player_v1_render(player.0, left.as_mut_ptr(), right.as_mut_ptr(), 257, 257)
        });
        assert_eq!(unsafe { ta_player_v1_sequence_state(player.0) }.status, 0);
    }
    assert!(unsafe { ta_player_v1_frames(player.0) } <= due);
    assert!(unsafe {
        ta_player_v1_render(player.0, left.as_mut_ptr(), right.as_mut_ptr(), 257, 257)
    });
    assert_eq!(unsafe { ta_player_v1_sequence_state(player.0) }.status, 2);
    assert_eq!(unsafe { ta_player_v1_frames(player.0) }, due);
    assert!(unsafe {
        ta_player_v1_render(player.0, left.as_mut_ptr(), right.as_mut_ptr(), 257, 257)
    });
    assert_eq!(left, [0.0; 257]);
    assert_eq!(right, [0.0; 257]);
    println!("Morning set: no ready engine, stopped on part one at frame {due} without advancing or substituting audio");
}
