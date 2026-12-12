package org.traceline.player

import java.nio.ByteBuffer

internal object ScoreNative {
    init {
        System.loadLibrary("traceline_ambient_android")
    }

    @JvmStatic external fun create(score: ByteArray, rate: Int, seed: Long): Long
    @JvmStatic external fun render(handle: Long, buffer: ByteBuffer, frames: Int): Int
    @JvmStatic external fun destroy(handle: Long): Boolean
}
