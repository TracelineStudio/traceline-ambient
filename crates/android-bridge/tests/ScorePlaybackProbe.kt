package org.traceline.ambient

import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.StandardOpenOption

// TRA-155 native adapter: call JNI on control/worker and C on a native callback.
object ScorePlaybackProbe {
    init { System.loadLibrary("score_callback_probe") }

    @JvmStatic private external fun stopAndDrain(renderer: Long, output: ByteBuffer, frames: Int): Int

    @JvmStatic fun main(args: Array<String>) {
        val text = File(args[0]).readBytes()
        val shared = File(args[1]).readBytes()
        check(ScorePlayback.abiVersion() == 1)
        try {
            ScorePlayback.parse(text, null, null)
            error("Missing companion was accepted")
        } catch (error: ScorePlayback.ScoreException) {
            check(error.status == ScorePlayback.TEXT_ERROR && error.line == 5)
            check(error.message.orEmpty().contains("shared.txt"))
        }
        val score = ScorePlayback.parse(text, "shared.txt".encodeToByteArray(), shared)
        val seed = 0xfe87_6543_2109_abcduL.toLong()
        val worker = ScorePlayback.prepare(score, 48000, seed, ScorePlayback.Placement.STEREO)
        val callback = ScorePlayback.prepare(score, 48000, seed, ScorePlayback.Placement.STEREO)
        ScorePlayback.destroyScore(score)
        try {
            val frames = 2048
            val workerPcm = ByteBuffer.allocateDirect(frames * 8).order(ByteOrder.nativeOrder())
            val nativePcm = ByteBuffer.allocateDirect(frames * 8).order(ByteOrder.nativeOrder())
            workerPcm.putFloat(0, -17f)
            for (bad in listOf(ByteBuffer.allocate(frames * 8), workerPcm.asReadOnlyBuffer(),
                    ByteBuffer.allocateDirect(8))) {
                check(ScorePlayback.renderOnWorker(worker, bad, frames) == ScorePlayback.BUFFER_ERROR)
            }
            check(ScorePlayback.renderOnWorker(worker, workerPcm, -1) == ScorePlayback.BUFFER_ERROR)
            val empty = Files.createTempFile("score-worker", ".pcm")
            try {
                FileChannel.open(empty, StandardOpenOption.READ, StandardOpenOption.WRITE).use { file ->
                    val mapping = file.map(FileChannel.MapMode.READ_WRITE, 0, 0)
                    check(mapping.isDirect && !mapping.isReadOnly)
                    check(ScorePlayback.renderOnWorker(worker, mapping, frames) == ScorePlayback.BUFFER_ERROR)
                }
            } finally {
                Files.delete(empty)
            }
            check(ScorePlayback.frames(worker) == 0L && workerPcm.getFloat(0) == -17f)
            // Position and limit do not describe the direct allocation's writable capacity.
            workerPcm.position(8).limit(16)
            check(ScorePlayback.renderOnWorker(worker, workerPcm, frames) == ScorePlayback.OK)
            check(workerPcm.position() == 8 && workerPcm.limit() == 16)
            workerPcm.clear()
            check(stopAndDrain(callback, nativePcm, frames) == ScorePlayback.OK)
            check(ScorePlayback.frames(worker) == frames.toLong())
            check(ScorePlayback.frames(callback) == frames.toLong() && !ScorePlayback.over(callback))
            check(workerPcm == nativePcm)
            val floats = nativePcm.asFloatBuffer()
            check((0 until floats.capacity()).any { floats.get(it).isFinite() && floats.get(it) != 0f })
            println("Kotlin score: diagnostics and rejection checked; $frames worker frames match drained native callback bits")
        } finally {
            ScorePlayback.destroyRenderer(worker)
            ScorePlayback.destroyRenderer(callback)
        }
    }
}
