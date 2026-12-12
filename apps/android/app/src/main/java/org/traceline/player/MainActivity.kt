package org.traceline.player

import android.app.Activity
import android.app.AlertDialog
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.TextView.BufferType

class MainActivity : Activity() {
    internal var player: ScorePlayer? = null
        private set
    internal lateinit var status: TextView
        private set
    internal lateinit var play: Button
        private set
    internal lateinit var pause: Button
        private set
    internal lateinit var stop: Button
        private set
    internal lateinit var credits: Button
        private set
    internal var playbackObserver: ScorePlayer.Observer? = null
    private var generation = 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp(20), dp(48), dp(20), dp(24))
        }
        val scroll = ScrollView(this).apply {
            setOnApplyWindowInsetsListener { view, bounds ->
                @Suppress("DEPRECATION")
                view.setPadding(bounds.systemWindowInsetLeft, bounds.systemWindowInsetTop,
                    bounds.systemWindowInsetRight, bounds.systemWindowInsetBottom)
                bounds
            }
            addView(content)
        }
        setContentView(scroll)
        content.addView(label(R.string.app_name, 16, 0xFFA9DFC0.toInt()))
        content.addView(label(R.string.attic, 40, Color.WHITE), top(24))
        content.addView(label(R.string.offline_score, 15, 0xFFBEC9C2.toInt()), top(4))
        status = label(R.string.stopped, 18, Color.WHITE).apply {
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        content.addView(status, top(32))
        val controls = LinearLayout(this).apply { gravity = Gravity.CENTER }
        play = button(R.string.play) { startPlayback() }
        pause = button(R.string.pause) { player?.send(Command.PAUSE) }
        stop = button(R.string.stop) { player?.send(Command.STOP) }
        listOf(play, pause, stop).forEach { controls.addView(it, LinearLayout.LayoutParams(0, -2, 1f)) }
        content.addView(controls, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        credits = button(R.string.credits) {
            AlertDialog.Builder(this).setTitle(R.string.credits).setMessage(R.string.credits_text)
                .setPositiveButton(android.R.string.ok, null).show()
        }
        content.addView(credits, top(24))
        show(Transport.STOPPED)
    }

    private fun startPlayback() {
        val current = player ?: run {
            val launch = ++generation
            ScorePlayer({ assets.open("attic.txt").use { it.readBytes() } }, playbackObserver) { state ->
                runOnUiThread {
                    if (generation == launch) {
                        if (state == Transport.ERROR) player = null
                        show(state)
                    }
                }
            }.also { player = it }
        }
        current.send(Command.PLAY)
    }

    override fun onPause() {
        super.onPause()
        generation++
        player?.close()
        player = null
        show(Transport.STOPPED)
    }

    private fun show(state: Transport) {
        status.setText(when (state) {
            Transport.STOPPED -> R.string.stopped
            Transport.PLAYING -> R.string.playing
            Transport.PAUSED -> R.string.paused
            Transport.ERROR -> R.string.playback_error
        }, BufferType.NORMAL)
        play.isEnabled = state != Transport.PLAYING
        pause.isEnabled = state == Transport.PLAYING
        stop.isEnabled = state == Transport.PLAYING || state == Transport.PAUSED
    }

    private fun label(id: Int, size: Int, color: Int) = TextView(this).apply {
        setText(id)
        textSize = size.toFloat()
        setTextColor(color)
        gravity = Gravity.CENTER
    }

    private fun button(id: Int, action: () -> Unit) = Button(this).apply {
        setText(id)
        isAllCaps = false
        setOnClickListener { action() }
    }

    private fun top(space: Int) = LinearLayout.LayoutParams(-2, -2).apply { topMargin = dp(space) }
    private fun dp(value: Int) = (value * resources.displayMetrics.density + 0.5f).toInt()
}
