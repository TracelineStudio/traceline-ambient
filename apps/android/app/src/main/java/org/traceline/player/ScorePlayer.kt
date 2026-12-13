package org.traceline.player

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.util.Log
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit
import org.traceline.ambient.ScorePlayback

internal enum class Transport { STOPPED, PLAYING, PAUSED, ERROR }
internal sealed interface Request
internal enum class Command : Request { PLAY, PAUSE, STOP, CLOSE }
internal data class TrackReading(val playedFrames: Int, val playState: Int)
private class ReadTrack(val received: (TrackReading) -> Unit) : Request

internal class ScorePlayer(
    private val loadScore: () -> ByteArray,
    private val observer: Observer?,
    private val changed: (Transport) -> Unit,
) {
    private val commands = LinkedBlockingQueue<Request>()
    @Volatile private var closing = false
    internal interface Observer {
        fun submitted(pcm: ByteBuffer, rate: Int)
        fun beforeRelease()
        fun released(trackReleased: Boolean, scoreDestroyed: Boolean)
    }

    init {
        workers.execute(::run)
    }

    fun send(command: Command) {
        if (!closing) commands.add(command)
    }

    fun readTrack(received: (TrackReading) -> Unit) {
        if (!closing) commands.add(ReadTrack(received))
    }

    fun close() {
        closing = true
        commands.clear()
        commands.add(Command.CLOSE)
    }

    private fun run() {
        var track: AudioTrack? = null
        var renderer: ScorePlayback.Renderer? = null
        var failed = false
        try {
            if (closing) return
            val score = loadScore()
            if (closing) return
            val output = openTrack().also { track = it }
            val buffer = ByteBuffer.allocateDirect(BLOCK_FRAMES * FRAME_BYTES)
                .order(ByteOrder.nativeOrder())
            buffer.limit(0)
            var state = Transport.STOPPED
            var waitForRoom = false
            while (!closing) {
                val command = when {
                    state != Transport.PLAYING -> commands.take()
                    waitForRoom -> commands.poll(4, TimeUnit.MILLISECONDS)
                    else -> commands.poll()
                }
                if (closing || command == Command.CLOSE) break
                when (command) {
                    Command.PLAY -> if (state != Transport.PLAYING) {
                        if (renderer == null) {
                            renderer = ScorePlayback.parse(score, null, null).use {
                                it.prepare(output.sampleRate, SEED, ScorePlayback.Placement.STEREO)
                            }
                        }
                        if (closing) break
                        output.play()
                        state = Transport.PLAYING
                        changed(state)
                    }
                    Command.PAUSE -> if (state == Transport.PLAYING) {
                        // Preserve both the queued AudioTrack frames and any short-write remainder.
                        output.pause()
                        state = Transport.PAUSED
                        changed(state)
                    }
                    Command.STOP -> if (state != Transport.STOPPED) {
                        output.pause()
                        output.flush()
                        buffer.limit(0)
                        state = Transport.STOPPED
                        checkNotNull(renderer).close()
                        renderer = null
                        changed(state)
                    }
                    Command.CLOSE -> break
                    is ReadTrack -> command.received(TrackReading(output.playbackHeadPosition, output.playState))
                    null -> if (state == Transport.PLAYING) {
                        if (!buffer.hasRemaining()) {
                            buffer.clear()
                            val status = checkNotNull(renderer).renderOnWorker(buffer, BLOCK_FRAMES)
                            check(status == ScorePlayback.OK) { "Score render failed: $status" }
                        }
                        if (closing) break
                        val start = buffer.position()
                        // A blocking write could keep the worker from processing Close.
                        val written = output.write(buffer, buffer.remaining(), AudioTrack.WRITE_NON_BLOCKING)
                        check(written >= 0 && written % FRAME_BYTES == 0) { "Audio write failed: $written" }
                        waitForRoom = written == 0
                        if (written > 0) observer?.submitted(buffer.asReadOnlyBuffer().apply {
                            limit(start + written)
                            position(start)
                        }, output.sampleRate)
                    }
                }
            }
        } catch (error: Exception) {
            failed = true
            Log.e(TAG, "Attic playback failed", error)
        } catch (error: LinkageError) {
            failed = true
            Log.e(TAG, "The score library could not load", error)
        } finally {
            var trackReleased = false
            try {
                try {
                    track?.let {
                        if (it.state == AudioTrack.STATE_INITIALIZED) {
                            if (it.playState == AudioTrack.PLAYSTATE_PLAYING) it.pause()
                            it.flush()
                        }
                    }
                    observer?.beforeRelease()
                } finally {
                    track?.let {
                        it.release()
                        trackReleased = it.state == AudioTrack.STATE_UNINITIALIZED
                    }
                }
            } catch (error: RuntimeException) {
                failed = true
                Log.e(TAG, "Could not release the track", error)
            } finally {
                // Returning to the executor is the handoff: no replacement can use audio before this cleanup.
                renderer?.close()
                observer?.released(trackReleased, renderer != null)
            }
        }
        if (failed && !closing) changed(Transport.ERROR)
    }

    private fun openTrack(): AudioTrack {
        val rate = AudioTrack.getNativeOutputSampleRate(android.media.AudioManager.STREAM_MUSIC)
        val format = AudioFormat.Builder()
            .setSampleRate(rate)
            .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
            .setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
            .build()
        val minimum = AudioTrack.getMinBufferSize(rate, format.channelMask, format.encoding)
        check(minimum > 0) { "Stereo Float32 is not available" }
        return AudioTrack.Builder()
            .setAudioAttributes(AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                .build())
            .setAudioFormat(format)
            .setTransferMode(AudioTrack.MODE_STREAM)
            .setBufferSizeInBytes(maxOf(minimum, 2 * BLOCK_FRAMES * FRAME_BYTES))
            .build()
            .also {
                if (it.state != AudioTrack.STATE_INITIALIZED ||
                    it.audioFormat != AudioFormat.ENCODING_PCM_FLOAT || it.channelCount != 2) {
                    it.release()
                    error("Could not open stereo Float32 audio")
                }
            }
    }

    companion object {
        private val workers = ThreadPoolExecutor(0, 1, 1L, TimeUnit.SECONDS, LinkedBlockingQueue()) {
            Thread(it, "Attic audio")
        }
        private const val TAG = "TracelinePlayer"
        const val SEED = 1L
        private const val BLOCK_FRAMES = 512
        private const val FRAME_BYTES = 2 * Float.SIZE_BYTES
    }
}
