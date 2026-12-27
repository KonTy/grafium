package com.grafium.app

import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.ActivityInfo
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.Toast
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.PlayerView
import org.json.JSONObject

/**
 * Full-screen player for local Library videos. The WebView only decodes a few
 * web formats; ExoPlayer also opens AVI, FLV, MKV and MPEG-TS, and the bundled
 * FFmpeg renderer adds the AC-3, DTS and MP2 sound most phones cannot decode.
 */
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
class ReaderVideoActivity : Activity() {
  private lateinit var player: ExoPlayer
  private lateinit var library: ReaderLibrary
  private lateinit var source: ReaderLibrary.VideoSource
  private val handler = Handler(Looper.getMainLooper())
  private var saved = -1L
  private var warned = false
  private val checkpointTask = object : Runnable {
    override fun run() {
      persist()
      handler.postDelayed(this, 3000)
    }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    library = ReaderLibrary.get(this)
    try { source = library.videoSource(intent.getStringExtra(BOOK_ID).orEmpty()) }
    catch (_: Exception) {
      Toast.makeText(this, "This video is not available. Rescan your Library.", Toast.LENGTH_LONG).show()
      finish()
      return
    }
    // A recreated screen continues from the saved place, not the original request.
    val requested = if (savedInstanceState == null) intent.getLongExtra(OFFSET_MS, -1) else -1L
    window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    PrivateReaderService.instance?.let { if (it.isActivelyPlaying()) it.pause() }
    val renderers = DefaultRenderersFactory(this).setEnableDecoderFallback(true)
      .setExtensionRendererMode(DefaultRenderersFactory.EXTENSION_RENDERER_MODE_ON)
    player = ExoPlayer.Builder(this, renderers).build().apply {
      setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA)
        .setContentType(C.AUDIO_CONTENT_TYPE_MOVIE).build(), true)
      setHandleAudioBecomingNoisy(true)
      playbackParameters = PlaybackParameters(intent.getFloatExtra(RATE, 1f))
      addListener(listener)
      setMediaItem(MediaItem.fromUri(source.uri), if (requested >= 0) requested else source.offsetMs)
      playWhenReady = intent.getBooleanExtra(AUTOPLAY, true)
      prepare()
    }
    val view = PlayerView(this)
    view.player = player
    view.setShowSubtitleButton(true)
    view.setShowBuffering(PlayerView.SHOW_BUFFERING_WHEN_PLAYING)
    view.setShowPreviousButton(false)
    view.setShowNextButton(false)
    setContentView(view, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
    WindowCompat.setDecorFitsSystemWindows(window, false)
    WindowInsetsControllerCompat(window, view).apply {
      systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
      hide(WindowInsetsCompat.Type.systemBars())
    }
    handler.postDelayed(checkpointTask, 3000)
  }

  private val listener = object : Player.Listener {
    override fun onIsPlayingChanged(isPlaying: Boolean) {
      persist()
      publish(isPlaying)
    }
    override fun onVideoSizeChanged(size: VideoSize) {
      if (size.width == 0 || size.height == 0) return
      requestedOrientation = if (size.width * size.pixelWidthHeightRatio >= size.height)
        ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
    }
    override fun onTracksChanged(tracks: Tracks) {
      if (tracks.isEmpty) return
      if (!tracks.isTypeSupported(C.TRACK_TYPE_VIDEO, true)) unplayable("This device can't show this video's picture format.")
      else if (tracks.containsType(C.TRACK_TYPE_AUDIO) && !tracks.isTypeSupported(C.TRACK_TYPE_AUDIO, true))
        Toast.makeText(this@ReaderVideoActivity, "This device can't play this video's sound format.", Toast.LENGTH_LONG).show()
    }
    override fun onPlayerError(error: PlaybackException) {
      unplayable(if (error.errorCode in 2000..2999) "The video file could not be read. Check that its storage is connected."
        else "This device can't play this video's format.")
    }
  }

  private fun unplayable(message: String) {
    if (warned || isFinishing) return
    warned = true
    player.pause()
    AlertDialog.Builder(this).setTitle(source.title).setMessage(message)
      .setPositiveButton("Open in another app") { _, _ ->
        val view = Intent(Intent.ACTION_VIEW).setDataAndType(source.uri, "video/*")
          .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        try { startActivity(Intent.createChooser(view, source.title)) }
        catch (_: ActivityNotFoundException) { Toast.makeText(this, "No other video app is installed.", Toast.LENGTH_LONG).show() }
        finish()
      }
      .setNegativeButton("Close") { _, _ -> finish() }
      .setOnCancelListener { finish() }.show()
  }

  private fun persist() {
    // Before the file is ready, position 0 would overwrite the saved place.
    if (warned || player.playbackState !in setOf(Player.STATE_READY, Player.STATE_ENDED)) return
    val offset = player.currentPosition.coerceAtLeast(0)
    if (offset == saved) return
    val duration = player.duration.takeIf { it != C.TIME_UNSET } ?: 0
    try {
      library.saveVideoProgress(source.bookId, source.trackId, offset, duration)
      saved = offset
    } catch (_: Exception) {
      player.pause()
      Toast.makeText(this, "Your place could not be saved. Check free storage.", Toast.LENGTH_LONG).show()
    }
  }

  private fun publish(playing: Boolean, closed: Boolean = false) {
    PrivateReaderBridge.publishVideo(JSONObject().put("bookId", source.bookId).put("playing", playing)
      .put("closed", closed))
  }

  override fun onStop() {
    if (::player.isInitialized) {
      player.pause()
      persist()
      publish(false, closed = true)
    }
    super.onStop()
  }

  override fun onDestroy() {
    handler.removeCallbacksAndMessages(null)
    if (::player.isInitialized) player.release()
    super.onDestroy()
  }

  companion object {
    private const val BOOK_ID = "bookId"
    private const val OFFSET_MS = "offsetMs"
    private const val RATE = "playbackRate"
    private const val AUTOPLAY = "autoplay"
    fun intent(activity: Activity, args: JSONObject): Intent = Intent(activity, ReaderVideoActivity::class.java)
      .putExtra(BOOK_ID, args.getString("bookId"))
      .putExtra(OFFSET_MS, if (args.has("offsetMs")) args.getLong("offsetMs").coerceAtLeast(0) else -1L)
      .putExtra(AUTOPLAY, args.optBoolean("autoplay", true))
      .putExtra(RATE, if (args.has("playbackRate")) ReaderPolicy.playbackRate(args.get("playbackRate")) else 1f)
  }
}
