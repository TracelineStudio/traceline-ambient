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
import java.io.ByteArrayOutputStream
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
        val firstPcm = PlaybackCapture(holdRelease = true)
        val first = launch(firstPcm)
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
        val initialPauseHead = read(player).playedFrames
        val submittedBeforeResume = firstPcm.size()
        val pausedAt = stablePauseHead(player, submittedBeforeResume / FRAME_BYTES)
        capture("attic-paused.png")
        check(read(player) == TrackReading(pausedAt, AudioTrack.PLAYSTATE_PAUSED)) {
            "Playback head moved after the paused track settled at $pausedAt"
        }
        check(firstPcm.size() == submittedBeforeResume) { "Audio was submitted during Pause" }
        tap(first.play)
        awaitState(first, R.string.playing)
        val resumedAt = read(player).playedFrames
        check(resumedAt >= pausedAt) { "Resume reset the playback head: $pausedAt -> $resumedAt" }
        await("AudioTrack to advance beyond Pause") { read(player).playedFrames >= pausedAt + 4096 }
        val continuous = firstPcm.snapshot()
        check(continuous.size > submittedBeforeResume)
        check(continuous.contentEquals(openingPcm(continuous.size, firstPcm.rate))) {
            "PCM submitted through Pause/Play did not match a continuous render"
        }
        transcript.appendLine("Pause: initial head $initialPauseHead, held $pausedAt; resumed at $resumedAt; ${continuous.size / FRAME_BYTES} submitted frames matched a continuous render")

        tap(first.stop)
        awaitState(first, R.string.stopped)
        check(read(player) == TrackReading(0, AudioTrack.PLAYSTATE_PAUSED))
        firstPcm.clear()
        tap(first.play)
        awaitState(first, R.string.playing)
        val restartedAt = read(player).playedFrames
        check(restartedAt < pausedAt) { "Stop did not reset the playback head" }
        await("AudioTrack to advance after Stop") { read(player).playedFrames >= 4096 }
        val restartedPcm = firstPcm.snapshot()
        check(restartedPcm.isNotEmpty())
        check(restartedPcm.contentEquals(openingPcm(restartedPcm.size, firstPcm.rate))) {
            "PCM submitted after Stop did not match Attic's opening"
        }
        transcript.appendLine("Stop: frame 0, restarted at $restartedAt; ${restartedPcm.size / FRAME_BYTES} submitted frames matched the opening")

        val nextPcm = PlaybackCapture()
        val oldHead = finishPlaying(first, player)
        val next = try {
            check(firstPcm.releasing.await(5, TimeUnit.SECONDS)) { "First worker did not drain" }
            launch(nextPcm).also {
                awaitState(it, R.string.stopped)
                tap(it.play)
                check(!nextPcm.wrote.await(750, TimeUnit.MILLISECONDS)) { "Replacement wrote before release" }
                awaitState(it, R.string.stopped)
            }
        } finally {
            firstPcm.allowRelease.countDown()
        }
        requireRelease(firstPcm, oldHead)
        transcript.appendLine("Relaunch: Play waited for the previous worker's track release and score destruction")
        checkPlayingThenClose(next, nextPcm)

        repeat(4) {
            val capture = PlaybackCapture()
            val screen = launch(capture)
            awaitState(screen, R.string.stopped)
            runOnMainSync { check(screen.player == null) }
            tap(screen.play)
            checkPlayingThenClose(screen, capture)
        }
    }

    private fun launch(observer: PlaybackCapture): MainActivity {
        return (startActivitySync(Intent(targetContext, MainActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }) as MainActivity).also { screen ->
            activity = screen
            runOnMainSync { screen.playbackObserver = observer }
        }
    }

    private fun checkPlayingThenClose(screen: MainActivity, capture: PlaybackCapture) {
        awaitState(screen, R.string.playing)
        val player = requirePlayer(screen)
        await("AudioTrack before teardown") { read(player).playedFrames >= 4096 }
        requireRelease(capture, finishPlaying(screen, player))
    }

    private fun finishPlaying(screen: MainActivity, player: ScorePlayer): Int {
        val head = read(player).playedFrames
        runOnMainSync { screen.finish() }
        await("activity to detach its player") {
            var detached = false
            runOnMainSync { detached = screen.player == null }
            detached
        }
        activity = null
        return head
    }

    private fun requireRelease(capture: PlaybackCapture, head: Int) {
        check(capture.closed.await(5, TimeUnit.SECONDS)) { "Active playback did not reach cleanup" }
        check(capture.trackReleased && capture.scoreDestroyed) { "Track or score remained after cleanup" }
        transcript.appendLine("Teardown: after output frame $head, Android track uninitialized and native score destroyed")
    }

    private class PlaybackCapture(holdRelease: Boolean = false) : ScorePlayer.Observer {
        private val received = ByteArrayOutputStream()
        var rate = 0
            private set
        var trackReleased = false
            private set
        var scoreDestroyed = false
            private set
        val wrote = CountDownLatch(1)
        val releasing = CountDownLatch(1)
        val allowRelease = CountDownLatch(if (holdRelease) 1 else 0)
        val closed = CountDownLatch(1)

        @Synchronized override fun submitted(pcm: ByteBuffer, rate: Int) {
            this.rate = rate
            val bytes = ByteArray(pcm.remaining())
            pcm.get(bytes)
            received.write(bytes)
            wrote.countDown()
        }

        override fun beforeRelease() {
            releasing.countDown()
            check(allowRelease.await(10, TimeUnit.SECONDS)) { "Probe did not unblock cleanup" }
        }

        override fun released(trackReleased: Boolean, scoreDestroyed: Boolean) {
            this.trackReleased = trackReleased
            this.scoreDestroyed = scoreDestroyed
            closed.countDown()
        }

        fun size(): Int = received.size()
        fun snapshot(): ByteArray = received.toByteArray()
        fun clear() = received.reset()
    }

    private fun openingPcm(length: Int, rate: Int): ByteArray {
        check(length > 0 && length % FRAME_BYTES == 0)
        val score = targetContext.assets.open("attic.txt").use { it.readBytes() }
        val handle = ScoreNative.create(score, rate, ScorePlayer.SEED)
        check(handle != 0L)
        try {
            val buffer = ByteBuffer.allocateDirect(length)
            check(ScoreNative.render(handle, buffer, length / FRAME_BYTES) == length / FRAME_BYTES)
            return ByteArray(length).also { buffer.get(it) }
        } finally {
            check(ScoreNative.destroy(handle))
        }
    }

    private fun stablePauseHead(player: ScorePlayer, submittedFrames: Int): Int {
        var previous = -1
        var unchangedSince = SystemClock.uptimeMillis()
        // A mixer update for already-submitted frames can arrive after pause() returns.
        await("paused playback head to stabilize") {
            val reading = read(player)
            check(reading.playState == AudioTrack.PLAYSTATE_PAUSED) { "Track state while paused: $reading" }
            check(reading.playedFrames in 16_384..submittedFrames) {
                "Paused head ${reading.playedFrames} outside 16384..$submittedFrames submitted frames"
            }
            val now = SystemClock.uptimeMillis()
            if (reading.playedFrames != previous) {
                previous = reading.playedFrames
                unchangedSince = now
            }
            now - unchangedSince >= 150
        }
        return previous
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
            check(ScoreNative.destroy(handle))
        }
    }

    private companion object {
        const val FRAME_BYTES = 2 * Float.SIZE_BYTES
    }
}
