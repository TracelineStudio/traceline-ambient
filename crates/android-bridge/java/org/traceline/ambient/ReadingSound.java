package org.traceline.ambient;

/** Control entry points for an app-owned stream. Serialize all handle calls. */
public final class ReadingSound {
    static { System.loadLibrary("traceline_ambient_android"); }

    private ReadingSound() {}

    public static final long NEXT = -1;
    public static final long INVALID = -1;
    public static final long BUSY = -2;
    public static final long FULL = -3;
    public static final long LATE = -4;
    public static final long OUT_OF_ORDER = -5;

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

    // Stop and drain the native callback before freeing the handle.
    public static native void destroy(long handle);
}
