package org.traceline.ambient;

import java.nio.charset.StandardCharsets;

import static org.traceline.ambient.ReadingSoundV1.*;

public final class ReadingHost {
    static { System.loadLibrary("reading_host"); }

    private static native void checkRender(long session);
    private static native byte[] writtenText();
    private static native void checkWrittenRender(long session, long seed);
    private static native void checkScoreChange(long session, long seed);

    private static void writtenMusic() throws ReadingSoundV1.ScoreException {
        long seed = 7;
        byte[] source = writtenText();
        long score = parseScore(source, seed);
        long same = parseScore(source, seed);
        long session = createScore(48000, score, false);
        if (session == 0) throw new AssertionError("Written session did not open");
        try {
            equal(applyScore(session, score, false, "phrase", 8000), 8000);
            equal(applyScore(session, same, false, "immediate", 0), 0);
        } finally {
            destroyScore(score);
            destroyScore(same);
        }
        try {
            try {
                parseScore("format 1\nrepeat no\n".getBytes(StandardCharsets.UTF_8), seed);
                throw new AssertionError("Finite score was accepted");
            } catch (ReadingSoundV1.ScoreException error) {
                equal(error.line, 2);
                if (!error.getMessage().contains("repeat yes")) throw new AssertionError(error);
            }
            checkWrittenRender(session, seed);
        } finally {
            destroy(session);
        }

        long incoming = parseScore(source, seed);
        long scene = create(48000, "scifi", "ambient", 3, seed, false);
        if (scene == 0) throw new AssertionError("Scene session did not open");
        try {
            try {
                equal(applyScore(scene, incoming, false, "immediate", 1000), 1000);
            } finally {
                destroyScore(incoming);
            }
            checkScoreChange(scene, seed);
        } finally {
            destroy(scene);
        }
    }
    private static native void checkTransition(long session, int mode, int frame);

    private static void musicalTransitions() {
        String[] transitions = {"immediate", "phrase", "lente"};
        long initial = seedFromUtf8("4f2a91".getBytes(StandardCharsets.UTF_8));
        long incoming = seedFromUtf8("Le quai de nuit".getBytes(StandardCharsets.UTF_8));
        int frame = 244157;
        for (int i = 0; i < transitions.length; i++) {
            long session = create(48000, "scifi", "ambient", 3, initial, false);
            if (session == 0) throw new AssertionError("Valid session did not open");
            try {
                equal(applyState(session, "scifi", "lofi", 3, incoming, false, transitions[i], frame), frame);
                checkTransition(session, i, frame);
            } finally {
                destroy(session);
            }
        }
    }

    private static void equal(long actual, long expected) {
        if (actual != expected) throw new AssertionError(actual + " != " + expected);
    }

    private static void rejectUtf8(byte[] bytes) {
        try {
            seedFromUtf8(bytes);
        } catch (IllegalArgumentException expected) {
            return;
        }
        throw new AssertionError("Invalid UTF-8 was accepted");
    }

    public static void main(String[] args) throws ReadingSoundV1.ScoreException {
        long seed = seedFromUtf8("A\u0000🔔".getBytes(StandardCharsets.UTF_8));
        equal(seed, 0xf0280e509d24c019L);
        equal(seedFromUtf8(new byte[0]), 0xcbf29ce484222325L);
        rejectUtf8(new byte[] {(byte)0xc0, (byte)0x80});
        rejectUtf8(null);
        for (int level = 1; level <= 5; level++) {
            equal(Float.floatToIntBits(intensityFromLevel(level)),
                    Float.floatToIntBits((level - 1) * 0.25f));
        }
        equal(Float.floatToIntBits(intensityFromLevel(6)), Float.floatToIntBits(-1.0f));
        equal(create(-1, "scifi", "ambient", 3, seed, false), 0);
        equal(create(48000, "scifi\u0000", "ambient", 3, seed, false), 0);
        equal(create(48000, "scifi", null, 3, seed, false), 0);
        equal(create(48000, "scifi", "ambient", 6, seed, false), 0);
        long session = create(48000, "scifi", "ambient", 3, seed, false);
        if (session == 0) throw new AssertionError("Valid session did not open");
        try {
            equal(nextFrame(session), 0);
            equal(trigger(session, null, 0), INVALID);
            equal(trigger(session, "pas", -2), INVALID);
            equal(trigger(session, "PAS", 0), INVALID);
            equal(applyState(session, "taverne", "lofi", 4, seed + 1, false, "cut", 0), INVALID);
            equal(applyState(session, "taverne", "lofi", 4, seed + 1, false, "immediate", 2391), 2391);
            equal(applyState(session, "foret", "folk", 4, seed, false, "lente", 2400), BUSY);
            equal(trigger(session, "cloche", 2391), 2391);
            equal(trigger(session, "pas", 2390), OUT_OF_ORDER);
            equal(applyState(session, "taverne", "lofi", 4, seed + 1, true, "lente", 5631), 5631);
            equal(trigger(session, "alarme", 7200), 7200);
            equal(applyState(session, "taverne", "lofi", 4, seed + 1, false, "phrase", 8000), 8000);
            checkRender(session);
            equal(nextFrame(session), 10000);
            equal(missedCues(session), 1);
            equal(trigger(session, "pas", 0), LATE);
            equal(trigger(session, "pas", NEXT), 10000);
            for (int i = 1; i < 31; i++) equal(trigger(session, "pas", NEXT), 10000);
            equal(trigger(session, "pas", NEXT), FULL);
        } finally {
            destroy(session);
        }
        destroy(0);
        musicalTransitions();
        writtenMusic();
        System.out.println("JNI: exact UTF-8 hash, intensity, accepted frames, errors and lifetime calls");
    }
}
