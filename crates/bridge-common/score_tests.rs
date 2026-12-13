use super::*;

// TRA-155 native ABI: compare the same authored score on the same target
// and count alloc, realloc and free on the first and all later calls.
#[test]
fn score_render_matches_rust_without_heap_activity() {
    const TEXT: &str = include_str!("../ambient/fixtures/pieces/morning.txt");
    const NAME: &str = "shared.txt";
    const COMPANION: &str = include_str!("../ambient/fixtures/pieces/shared.txt");
    const RATE: u32 = 48_000;
    const SEED: u64 = 0xfe87_6543_2109_abcd;
    let piece = Piece::parse_document(TEXT, |_| Ok(COMPANION)).unwrap();
    let mut reference =
        AmbientEngine::prepare_piece((RATE, SEED, Spatial::Binaural), piece, None).unwrap();
    let mut score = ptr::null_mut();
    let mut renderer = ptr::null_mut();
    unsafe {
        assert_eq!(
            ta_score_v1_parse(
                TEXT.as_ptr(),
                TEXT.len(),
                NAME.as_ptr(),
                NAME.len(),
                COMPANION.as_ptr(),
                COMPANION.len(),
                &mut score,
                ptr::null_mut(),
                ptr::null_mut(),
                0
            ),
            OK,
        );
        assert_eq!(
            ta_score_v1_prepare(
                score,
                RATE,
                SEED,
                1,
                &mut renderer,
                ptr::null_mut(),
                ptr::null_mut(),
                0
            ),
            OK,
        );
        ta_score_v1_destroy(score);
        let mut expected = vec![0.0; 32_768 * 2];
        for chunk in expected.chunks_mut(256 * 2) {
            reference.render(chunk);
        }
        let mut actual = vec![MaybeUninit::new(f32::NAN); 32_768 * 2];
        let mut heap = [0; 3];
        for chunk in actual.chunks_mut(127 * 2) {
            let frames = (chunk.len() / 2) as u32;
            let (status, counts) = crate::test_heap::measure(|| {
                ta_score_v1_render(renderer, chunk.as_mut_ptr().cast(), frames, frames)
            });
            assert_eq!(status, OK);
            assert_eq!(counts, [0; 3]);
            for (total, count) in heap.iter_mut().zip(counts) {
                *total += count;
            }
        }
        assert!(expected.iter().any(|sample| *sample != 0.0));
        for (index, (got, want)) in actual.into_iter().zip(expected).enumerate() {
            assert_eq!(
                got.assume_init().to_bits(),
                want.to_bits(),
                "sample {index}"
            );
        }
        assert_eq!(ta_score_v1_frames(renderer), 32_768);
        assert_eq!(ta_score_v1_over(renderer), 0);
        ta_score_v1_renderer_destroy(renderer);
        println!("Morning window: 32768 stereo frames bit-identical (127 vs 256); alloc/realloc/free {heap:?}");
    }
}

// TRA-155 native ABI: exercise the same size check with a 32-bit slice limit
// even when the host probe itself is not a 32-bit executable.
#[test]
fn score_capacity_rejects_ranges_above_32_bit_slice_limit() {
    let max_bytes = i32::MAX as usize;
    assert_eq!(
        stereo_samples(268_435_455, 268_435_455, max_bytes),
        Some(536_870_910)
    );
    assert_eq!(stereo_samples(0, 268_435_456, max_bytes), None);
}
