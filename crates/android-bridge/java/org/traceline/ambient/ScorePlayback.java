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

    /** Returns an untrusted album name or null. Resolve it only in the authorized document context. */
    public static String companionName(byte[] text) {
        byte[] name = companionNameNative(Objects.requireNonNull(text, "score text"));
        return name == null ? null : new String(name, StandardCharsets.UTF_8);
    }

    /** Pass both companion arrays or neither; the name is the UTF-8 album reference. */
    public static Score parse(byte[] text, byte[] name, byte[] companion) throws ScoreException {
        Objects.requireNonNull(text, "score text");
        if ((name == null) != (companion == null) || (name != null && name.length == 0)) {
            throw new IllegalArgumentException("Supply a nonempty companion name and its text together");
        }
        ByteBuffer diagnostic = diagnostics();
        return new Score(checked(parseNative(text, name, companion, diagnostic), diagnostic));
    }

    public static final class Score implements AutoCloseable {
        private long handle;

        private Score(long handle) { this.handle = handle; }

        /** Use the negotiated rate and all 64 bits of the seed. */
        public synchronized Renderer prepare(int rateHz, long seed, Placement placement)
                throws ScoreException {
            long score = requireOpen(handle);
            Objects.requireNonNull(placement, "placement");
            ByteBuffer diagnostic = diagnostics();
            return new Renderer(checked(prepareNative(score, rateHz, seed,
                placement == Placement.STEREO ? 0 : 1, diagnostic), diagnostic));
        }

        @Override public synchronized void close() {
            if (handle == 0) return;
            destroyScoreNative(handle);
            handle = 0;
        }
    }

    @FunctionalInterface
    public interface NativeBorrow<T> {
        T run(long handle);
    }

    public static final class Renderer implements AutoCloseable {
        private long handle;
        private boolean borrowed;

        private Renderer(long handle) { this.handle = handle; }

        /**
         * Lend a live handle to native control. Use C directly from the callback.
         * Stop and drain all native calls before returning, including on errors.
         * Do not retain the handle. Other renderer operations reject while the
         * native borrow is active, including attempts to close this owner.
         */
        public <T> T withUnsafeNativeHandle(NativeBorrow<T> borrow) {
            long current;
            synchronized (this) {
                current = available();
                borrowed = true;
            }
            try {
                return borrow.run(current);
            } finally {
                synchronized (this) {
                    borrowed = false;
                }
            }
        }

        /**
         * Render on a worker, never on a native callback. Writes from the start
         * of the direct buffer, ignoring position and limit. Read samples in
         * native byte order and don't access the buffer during render.
         */
        public synchronized int renderOnWorker(ByteBuffer out, int frames) {
            long current = available();
            if (out == null || !out.isDirect() || out.isReadOnly() || frames < 0) {
                return BUFFER_ERROR;
            }
            return renderWorkerNative(current, out, frames);
        }

        public synchronized long frames() { return framesNative(available()); }
        public synchronized boolean over() { return overNative(available()); }

        /** Stop and drain your stream or worker before closing on control. */
        @Override public synchronized void close() {
            if (handle == 0) return;
            destroyRendererNative(available());
            handle = 0;
        }

        private long available() {
            if (borrowed) throw new IllegalStateException("The renderer is borrowed by native code");
            return requireOpen(handle);
        }
    }

    private static long requireOpen(long handle) {
        if (handle == 0) throw new IllegalStateException("The score or renderer is closed");
        return handle;
    }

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

    private static native byte[] companionNameNative(byte[] text);
    private static native long framesNative(long renderer);
    private static native boolean overNative(long renderer);
    private static native void destroyScoreNative(long score);
    private static native void destroyRendererNative(long renderer);
    private static native long parseNative(byte[] text, byte[] name, byte[] companion,
            ByteBuffer diagnostic);
    private static native long prepareNative(long score, int rateHz, long seed, int spatial,
            ByteBuffer diagnostic);
    private static native int renderWorkerNative(long renderer, ByteBuffer out, int frames);
}
