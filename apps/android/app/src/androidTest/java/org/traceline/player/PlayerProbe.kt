package org.traceline.player

import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.graphics.Bitmap
import android.media.AudioTrack
import android.os.Bundle
import android.os.SystemClock
import android.view.Choreographer
import android.widget.Button
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

/** Emulator check for the approved offline Attic APK: transport, PCM and teardown. */
class PlayerProbe : Instrumentation() {
    private val transcript = StringBuilder()
    private var activity: MainActivity? = null

    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        start()
    }

    override fun onStart() {
        val result = Bundle()
        var exit = Activity.RESULT_CANCELED
        try {
            transport()
            pcm()
            transcript.appendLine("Player probe passed")
            exit = Activity.RESULT_OK
        } catch (failure: Throwable) {
            transcript.appendLine(failure.stackTraceToString())
        } finally {
            activity?.let { runOnMainSync { it.finish() } }
            result.putString("stream", "\n$transcript")
            finish(exit, result)
        }
    }

    private fun transport() {
        val first = launch()
        awaitState(first, R.string.stopped)
        runOnMainSync { check(first.player == null && !first.pause.isEnabled && !first.stop.isEnabled) }
        capture("attic-stopped.png")
        tap(first.credits)
        capture("attic-credits.png")
        sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK)
        waitForIdleSync()
        transcript.appendLine("Launch: Stopped, no worker; credits opened and closed")

        tap(first.play)
        awaitState(first, R.string.playing)
        val player = requirePlayer(first)
        await("AudioTrack to advance") { read(player).playedFrames >= 16_384 }
        capture("attic-playing.png")
        tap(first.pause)
        awaitState(first, R.string.paused)
        val paused = read(player)
        check(paused.playState == AudioTrack.PLAYSTATE_PAUSED)
        val pausedAt = paused.playedFrames
        capture("attic-paused.png")
        check(pausedAt >= 16_384 && read(player) == paused)
        tap(first.play)
        awaitState(first, R.string.playing)
        val resumedAt = read(player).playedFrames
        check(resumedAt >= pausedAt) { "Resume reset the playback head: $pausedAt -> $resumedAt" }
        await("AudioTrack to advance beyond Pause") { read(player).playedFrames >= pausedAt + 4096 }
        transcript.appendLine("Pause: held frame $pausedAt; resumed at $resumedAt, then advanced to ${read(player).playedFrames}")

        tap(first.stop)
        awaitState(first, R.string.stopped)
        check(read(player) == TrackReading(0, AudioTrack.PLAYSTATE_PAUSED))
        tap(first.play)
        awaitState(first, R.string.playing)
        val restartedAt = read(player).playedFrames
        check(restartedAt < pausedAt) { "Stop did not reset the playback head" }
        await("AudioTrack to advance after Stop") { read(player).playedFrames >= 4096 }
        transcript.appendLine("Stop: frame 0, restarted at $restartedAt, then advanced to ${read(player).playedFrames}")
        close(first, player)

        repeat(5) { index ->
            val next = launch()
            awaitState(next, R.string.stopped)
            runOnMainSync { check(next.player == null) }
            tap(next.play)
            awaitState(next, R.string.playing)
            val restarted = requirePlayer(next)
            await("AudioTrack to advance before teardown ${index + 2}") { read(restarted).playedFrames >= 4096 }
            close(next, restarted)
        }
    }

    private fun launch(): MainActivity {
        return (startActivitySync(Intent(targetContext, MainActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }) as MainActivity).also { activity = it }
    }

    private fun close(screen: MainActivity, player: ScorePlayer) {
        val head = read(player).playedFrames
        runOnMainSync { screen.finish() }
        await("active audio worker to exit") { !player.worker.isAlive }
        runOnMainSync { check(screen.player == null) }
        activity = null
        transcript.appendLine("Teardown: requested after output frame $head; worker exited")
    }

    private fun read(player: ScorePlayer): TrackReading {
        val readings = LinkedBlockingQueue<TrackReading>()
        player.readTrack { readings.add(it) }
        return checkNotNull(readings.poll(5, TimeUnit.SECONDS)) { "Audio worker did not report its track" }
    }

    private fun requirePlayer(screen: MainActivity): ScorePlayer {
        var player: ScorePlayer? = null
        runOnMainSync { player = screen.player }
        return checkNotNull(player)
    }

    private fun awaitState(screen: MainActivity, label: Int) {
        await(targetContext.getString(label)) {
            var actual = ""
            runOnMainSync { actual = screen.status.text.toString() }
            actual == targetContext.getString(label)
        }
    }

    private fun tap(button: Button) {
        runOnMainSync { check(button.isEnabled && button.performClick()) }
    }

    private fun capture(name: String) {
        waitForIdleSync()
        val drawn = CountDownLatch(1)
        runOnMainSync {
            val choreographer = Choreographer.getInstance()
            // Choreographer callbacks precede traversal; allow a traversal before capturing.
            choreographer.postFrameCallback { choreographer.postFrameCallback { drawn.countDown() } }
        }
        check(drawn.await(5, TimeUnit.SECONDS)) { "Screen did not draw" }
        val directory = targetContext.filesDir
        val snapshot = checkNotNull(uiAutomation.takeScreenshot())
        try {
            directory.resolve(name).outputStream().use { check(snapshot.compress(Bitmap.CompressFormat.PNG, 100, it)) }
        } finally {
            snapshot.recycle()
        }
    }

    private fun await(description: String, condition: () -> Boolean) {
        val limit = SystemClock.uptimeMillis() + 5000
        while (!condition()) {
            check(SystemClock.uptimeMillis() < limit) { "Timed out waiting for $description" }
            SystemClock.sleep(10)
        }
    }

    private fun pcm() {
        val attic = targetContext.assets.open("attic.txt").use { it.readBytes() }
        val rate = 48_000
        val seed = ScorePlayer.SEED
        val handle = ScoreNative.create(attic, rate, seed)
        check(handle != 0L)
        try {
            val buffer = ByteBuffer.allocateDirect(512 * 8).order(ByteOrder.nativeOrder())
            buffer.putInt(0, 0x12345678)
            check(ScoreNative.render(handle, buffer, -1) == -1)
            check(ScoreNative.render(handle, buffer, 513) == -1)
            check(ScoreNative.render(handle, ByteBuffer.allocate(4096), 512) == -1)
            val unaligned = buffer.duplicate().apply { position(1) }.slice()
            check(ScoreNative.render(handle, unaligned, 2) == -1)
            check(buffer.getInt(0) == 0x12345678)
            val bytes = ByteArray(buffer.capacity())
            targetContext.filesDir.resolve("attic-jni.f32le").outputStream().use { file ->
                // The independent Rust program uses a different block length.
                var remaining = rate * 2
                while (remaining > 0) {
                    val frames = minOf(remaining, 509)
                    val length = frames * 8
                    buffer.clear()
                    buffer.putInt(length, 0x12345678)
                    check(ScoreNative.render(handle, buffer, frames) == frames)
                    check(buffer.getInt(length) == 0x12345678)
                    buffer.get(bytes, 0, length)
                    file.write(bytes, 0, length)
                    remaining -= frames
                }
            }
            transcript.appendLine("JNI: 96000 frames at $rate Hz, seed $seed; negative, oversized, heap and unaligned buffers rejected; unwritten tail unchanged")
        } finally {
            ScoreNative.destroy(handle)
        }
    }
}
