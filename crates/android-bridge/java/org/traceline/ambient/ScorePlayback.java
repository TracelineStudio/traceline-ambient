package org.traceline.ambient;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.Objects;

/** Control and worker entry points for standalone scores, callable from Kotlin. */
public final class ScorePlayback {
    static { System.loadLibrary("traceline_ambient_android"); }

    private ScorePlayback() {}

    public static final int OK = 0;
    public static final int INVALID = -1;
    public static final int TEXT_ERROR = -2;
    public static final int BUFFER_ERROR = -3;

    public enum Placement { STEREO, BINAURAL }

    public static final class ScoreException extends Exception {
        public final int status;
        public final int line;

        private ScoreException(int status, int line, String message) {
            super(message);
            this.status = status;
            this.line = line;
        }
    }

    public static native int abiVersion();

    /** Pass both companion arrays or neither; the name is the UTF-8 album reference. */
    public static long parse(byte[] text, byte[] name, byte[] companion) throws ScoreException {
        Objects.requireNonNull(text, "score text");
        if ((name == null) != (companion == null) || (name != null && name.length == 0)) {
            throw new IllegalArgumentException("Supply a nonempty companion name and its text together");
        }
        ByteBuffer diagnostic = diagnostics();
        return checked(parseNative(text, name, companion, diagnostic), diagnostic);
    }

    /** Use the negotiated rate and all 64 bits of the seed. */
    public static long prepare(long score, int rateHz, long seed, Placement placement)
            throws ScoreException {
        Objects.requireNonNull(placement, "placement");
        ByteBuffer diagnostic = diagnostics();
        return checked(prepareNative(score, rateHz, seed,
            placement == Placement.STEREO ? 0 : 1, diagnostic), diagnostic);
    }

    /**
     * Render on one worker, never on a native audio callback. Writes from
     * the start of the buffer, independent of position and limit. Read
     * samples in native byte order. The view and renderer must both be
     * exclusive to this call. Native callbacks call ta_score_v1_render instead.
     */
    public static int renderOnWorker(long renderer, ByteBuffer out, int frames) {
        if (out == null || !out.isDirect() || out.isReadOnly() || frames < 0) {
            return BUFFER_ERROR;
        }
        return renderWorkerNative(renderer, out, frames);
    }

    /** Query only when no other renderer call is in progress. */
    public static native long frames(long renderer);
    public static native boolean over(long renderer);
    public static native void destroyScore(long score);
    /** Stop and drain the native stream or worker before destroying on control. */
    public static native void destroyRenderer(long renderer);

    private static ByteBuffer diagnostics() {
        return ByteBuffer.allocateDirect(1024).order(ByteOrder.nativeOrder());
    }

    private static long checked(long handle, ByteBuffer diagnostic) throws ScoreException {
        if (handle != 0) return handle;
        int status = diagnostic.getInt();
        int line = diagnostic.getInt();
        byte[] text = new byte[diagnostic.remaining()];
        int length = 0;
        while (diagnostic.hasRemaining()) {
            byte next = diagnostic.get();
            if (next == 0) break;
            text[length++] = next;
        }
        throw new ScoreException(status, line, new String(text, 0, length, StandardCharsets.UTF_8));
    }

    private static native long parseNative(byte[] text, byte[] name, byte[] companion,
            ByteBuffer diagnostic);
    private static native long prepareNative(long score, int rateHz, long seed, int spatial,
            ByteBuffer diagnostic);
    private static native int renderWorkerNative(long renderer, ByteBuffer out, int frames);
}
