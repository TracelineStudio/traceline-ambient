package org.traceline.ambient;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.Objects;

/** Control entry points for an app-owned stream. Serialize all handle calls. */
public final class ReadingSoundV1 {
    static { System.loadLibrary("traceline_ambient_android"); }

    private ReadingSoundV1() {}

    public static final long NEXT = -1;
    public static final long INVALID = -1;
    public static final long BUSY = -2;
    public static final long FULL = -3;
    public static final long LATE = -4;
    public static final long OUT_OF_ORDER = -5;
    private static final long SCORE_ERROR = -2;

    // Zero indicates invalid input. A live handle is not an integer ID.
    public static native long create(int rate, String scene, String style,
            int intensity, long seed, boolean silence);
    public static native long applyState(long handle, String scene, String style,
            int intensity, long seed, boolean silence, String transition, long frame);
    public static native long trigger(long handle, String event, long frame);
    public static native long nextFrame(long handle);
    public static native long missedCues(long handle);
    public static native long seedFromUtf8(byte[] utf8);
    public static native float intensityFromLevel(int level);

    public static final class ScoreException extends Exception {
        public final int line;

        private ScoreException(int line, String message) {
            super(message);
            this.line = line;
        }
    }

    /** Prepare UTF-8 text without file access. Release the handle with destroyScore. */
    public static long parseScore(byte[] utf8, long seed) throws ScoreException {
        Objects.requireNonNull(utf8, "score text");
        ByteBuffer diagnostic = ByteBuffer.allocateDirect(1024).order(ByteOrder.nativeOrder());
        long result = parseScoreNative(utf8, seed, diagnostic);
        if (result == SCORE_ERROR) {
            int line = diagnostic.getInt();
            byte[] message = new byte[diagnostic.remaining()];
            int len = 0;
            while (diagnostic.hasRemaining()) {
                byte b = diagnostic.get();
                if (b == 0) break;
                message[len++] = b;
            }
            throw new ScoreException(line, new String(message, 0, len, StandardCharsets.UTF_8));
        }
        if (result == 0 || result == INVALID) throw new IllegalStateException("Score preparation failed");
        return result;
    }

    private static native long parseScoreNative(byte[] utf8, long seed, ByteBuffer diagnostic);
    public static native long createScore(int rate, long score, boolean silence);
    public static native long applyScore(long handle, long score, boolean silence,
            String transition, long frame);
    // The session keeps accepted music after the score handle is released.
    public static native void destroyScore(long score);

    // Stop and drain the native callback before freeing the handle.
    public static native void destroy(long handle);
}
