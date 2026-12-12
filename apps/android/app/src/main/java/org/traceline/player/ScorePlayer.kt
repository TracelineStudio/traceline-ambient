package org.traceline.player

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.util.Log
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

internal enum class Transport { STOPPED, PLAYING, PAUSED, ERROR }
internal sealed interface Request
internal enum class Command : Request { PLAY, PAUSE, STOP, CLOSE }
internal data class TrackReading(val playedFrames: Int, val playState: Int)
private class ReadTrack(val received: (TrackReading) -> Unit) : Request

internal class ScorePlayer(
    private val loadScore: () -> ByteArray,
    private val changed: (Transport) -> Unit,
) {
    private val commands = LinkedBlockingQueue<Request>()
    @Volatile private var closing = false
    val worker = Thread(::run, "Attic audio").apply { start() }

    fun send(command: Command) {
        if (!closing) commands.add(command)
    }

    fun readTrack(received: (TrackReading) -> Unit) {
        if (!closing) commands.add(ReadTrack(received))
    }

    fun close() {
        closing = true
        commands.add(Command.CLOSE)
    }

    private fun run() {
        var track: AudioTrack? = null
        var handle = 0L
        var failed = false
        try {
            val score = loadScore()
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
                        if (handle == 0L) {
                            handle = ScoreNative.create(score, output.sampleRate, SEED)
                            check(handle != 0L) { "Could not open Attic" }
                        }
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
                        ScoreNative.destroy(handle)
                        handle = 0L
                        changed(state)
                    }
                    Command.CLOSE -> break
                    is ReadTrack -> command.received(TrackReading(output.playbackHeadPosition, output.playState))
                    null -> if (state == Transport.PLAYING) {
                        if (!buffer.hasRemaining()) {
                            buffer.clear()
                            check(ScoreNative.render(handle, buffer, BLOCK_FRAMES) == BLOCK_FRAMES)
                        }
                        // A blocking write could keep the worker from processing Close.
                        val written = output.write(buffer, buffer.remaining(), AudioTrack.WRITE_NON_BLOCKING)
                        check(written >= 0 && written % FRAME_BYTES == 0) { "Audio write failed: $written" }
                        waitForRoom = written == 0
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
            try {
                track?.let {
                    if (it.state == AudioTrack.STATE_INITIALIZED) {
                        if (it.playState == AudioTrack.PLAYSTATE_PLAYING) it.pause()
                        it.flush()
                    }
                }
            } catch (error: RuntimeException) {
                failed = true
                Log.e(TAG, "Could not drain the track", error)
            } finally {
                try {
                    track?.release()
                } catch (error: RuntimeException) {
                    failed = true
                    Log.e(TAG, "Could not release the track", error)
                } finally {
                    // No JNI call or write can reenter after the loop exits.
                    if (handle != 0L) ScoreNative.destroy(handle)
                }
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
        private const val TAG = "TracelinePlayer"
        const val SEED = 1L
        private const val BLOCK_FRAMES = 512
        private const val FRAME_BYTES = 2 * Float.SIZE_BYTES
    }
}
