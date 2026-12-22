package com.grafium.app

import android.Manifest
import android.content.Intent
import android.graphics.Color
import android.graphics.Rect
import android.graphics.drawable.ColorDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.Settings
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.RequiresApi
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import java.io.File
import java.util.ArrayDeque

class MainActivity : TauriActivity() {
  companion object {
    // Must match `commands::theme::STARTUP_CHROME_FILE`.
    private const val STARTUP_CHROME_FILE = "startup-chrome.txt"
  }

  private lateinit var folderPickerLauncher: ActivityResultLauncher<Uri?>
  private var webViewRef: WebView? = null
  private lateinit var readerLocationLauncher: ActivityResultLauncher<Intent>
  private lateinit var readerExportLauncher: ActivityResultLauncher<Intent>
  private lateinit var readerRestoreLauncher: ActivityResultLauncher<Intent>
  private var readerLocationRequest: String? = null
  private var readerExportRequest: String? = null
  private var readerRestoreRequest: String? = null
  private var readerBridge: PrivateReaderBridge? = null
  private var startupBackground: Int? = null
  private var immersiveWritingActive = false
  private lateinit var locationPermissionLauncher: ActivityResultLauncher<Array<String>>
  private lateinit var readerNotificationPermissionLauncher: ActivityResultLauncher<String>
  private var androidLocation: AndroidLocation? = null
  private var pendingLocation: AndroidLocation.Request? = null
  private val pendingReaderNotificationActions = ArrayDeque<() -> Unit>()

  /**
   * Repaints the window with the background Grafium last resolved, written by
   * the `set_startup_chrome` command into the app's data directory.
   *
   * The XML theme can only approximate the colour because it is chosen by the
   * system's light/dark setting, which need not agree with the user's Grafium
   * theme. Reading the real value here removes the remaining mismatch, and a
   * missing or malformed file simply leaves the XML colour in place.
   */
  private fun applyStartupChrome() {
    val color = try {
      val file = File(dataDir, "config/" + STARTUP_CHROME_FILE)
      if (file.isFile) Color.parseColor(file.readText().trim()) else null
    } catch (_: Exception) {
      null
    } ?: return
    startupBackground = color
    window.setBackgroundDrawable(ColorDrawable(color))
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    // Before `super.onCreate`, which creates the webview: `onWebViewCreate`
    // runs inside that call and needs the colour to already be known.
    applyStartupChrome()
    super.onCreate(savedInstanceState)
    HandwritingModel.unpackInBackground(applicationContext)

    readerLocationLauncher = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
      val id = readerLocationRequest
      readerLocationRequest = null
      if (id != null) readerBridge?.selectedLocation(id,
        if (result.resultCode == RESULT_OK) result.data?.data else null)
    }
    readerExportLauncher = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
      val id = readerExportRequest
      readerExportRequest = null
      if (id != null) readerBridge?.selectedExport(id, if (result.resultCode == RESULT_OK) result.data?.data else null)
    }
    readerRestoreLauncher = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
      val id = readerRestoreRequest
      readerRestoreRequest = null
      if (id != null) readerBridge?.selectedRestore(id, if (result.resultCode == RESULT_OK) result.data?.data else null)
    }
    locationPermissionLauncher = registerForActivityResult(
      ActivityResultContracts.RequestMultiplePermissions()
    ) {
      val request = pendingLocation
      if (request == null) return@registerForActivityResult
      if (AndroidLocation.hasAnyPermission(this)) {
        startAndroidLocation(request)
      } else {
        completeAndroidLocation(request.id, null, "Location permission was not granted.")
      }
    }
    readerNotificationPermissionLauncher = registerForActivityResult(
      ActivityResultContracts.RequestPermission()
    ) {
      val actions = pendingReaderNotificationActions.toList()
      pendingReaderNotificationActions.clear()
      actions.forEach { action -> action() }
    }

    ViewCompat.setOnApplyWindowInsetsListener(window.decorView) { view, windowInsets ->
      val topPadding = if (immersiveWritingActive) {
        0
      } else {
        windowInsets.getInsets(WindowInsetsCompat.Type.statusBars()).top
      }
      view.setPadding(0, topPadding, 0, 0)
      windowInsets
    }

    onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        dispatchBackToGrafium()
      }
    })

    folderPickerLauncher = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri: Uri? ->
      if (uri != null) {
        val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        try {
          contentResolver.takePersistableUriPermission(uri, flags)
        } catch (_: Exception) {}

        val path = treeUriToPath(uri)
        val result = path ?: uri.toString()
        webViewRef?.post {
          webViewRef?.evaluateJavascript(
            "window.__FOLDER_PICKER_RESOLVE && window.__FOLDER_PICKER_RESOLVE(${org.json.JSONObject.quote(result)})",
            null
          )
        }
      } else {
        webViewRef?.post {
          webViewRef?.evaluateJavascript(
            "window.__FOLDER_PICKER_RESOLVE && window.__FOLDER_PICKER_RESOLVE(null)",
            null
          )
        }
      }
    }
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webViewRef = webView
    // The webview paints white until the first frame of the page. Matching it
    // to the saved background keeps launching a single colour instead of a
    // white flash on top of a dark theme.
    startupBackground?.let { webView.setBackgroundColor(it) }
    webView.addJavascriptInterface(FolderPickerBridge(), "FolderPickerBridge")
    webView.addJavascriptInterface(AndroidLocationBridge(), "GrafiumLocationBridge")
    webView.addJavascriptInterface(PrintBridge(this, webView), "GrafiumPrintBridge")
    webView.addJavascriptInterface(WindowBridge(), "GrafiumWindowBridge")
    readerBridge = PrivateReaderBridge(this, webView, { id ->
      check(readerLocationRequest == null) { "PICKER_ALREADY_OPEN" }
      readerLocationRequest = id
      readerLocationLauncher.launch(Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
        putExtra(Intent.EXTRA_LOCAL_ONLY, true)
      })
    }, { id ->
      check(readerExportRequest == null) { "EXPORT_ALREADY_OPEN" }
      readerExportRequest = id
      readerExportLauncher.launch(Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
        addCategory(Intent.CATEGORY_OPENABLE)
        type = "application/json"
        putExtra(Intent.EXTRA_TITLE, "grafium-private-reader.json")
        putExtra(Intent.EXTRA_LOCAL_ONLY, true)
      })
    }, { id ->
      check(readerRestoreRequest == null) { "RESTORE_ALREADY_OPEN" }
      readerRestoreRequest = id
      readerRestoreLauncher.launch(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
        addCategory(Intent.CATEGORY_OPENABLE)
        type = "application/json"
        putExtra(Intent.EXTRA_LOCAL_ONLY, true)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
      })
    })
  }

  override fun onDestroy() {
    androidLocation?.cancel()
    pendingLocation = null
    pendingReaderNotificationActions.clear()
    readerBridge?.destroy()
    readerBridge = null
    webViewRef = null
    super.onDestroy()
  }

  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (hasFocus && immersiveWritingActive) {
      applyImmersiveMode(true)
    }
  }

  private fun applyImmersiveMode(enabled: Boolean) {
    immersiveWritingActive = enabled
    val controller = WindowInsetsControllerCompat(window, window.decorView)
    if (enabled) {
      controller.systemBarsBehavior =
        WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
      controller.hide(WindowInsetsCompat.Type.systemBars())
    } else {
      controller.show(WindowInsetsCompat.Type.systemBars())
    }
    updateGestureExclusion(enabled)
    ViewCompat.requestApplyInsets(window.decorView)
  }

  private fun updateGestureExclusion(enabled: Boolean) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return
    val decor = window.decorView
    if (!enabled) {
      decor.systemGestureExclusionRects = emptyList()
      return
    }
    decor.post {
      if (!immersiveWritingActive) return@post
      val w = decor.width
      val h = decor.height
      if (w <= 0 || h <= 0) return@post
      // Android caps gesture exclusion at 200dp per vertical edge; reserve the
      // bottom 200dp on both left and right edges where a resting palm/forearm
      // most often triggers system Back gestures while writing.
      val maxBandPx = (200f * resources.displayMetrics.density).toInt().coerceAtMost(h)
      val edgePx = (48f * resources.displayMetrics.density).toInt().coerceAtMost(w / 4)
      val top = (h - maxBandPx).coerceAtLeast(0)
      decor.systemGestureExclusionRects = listOf(
        Rect(0, top, edgePx, h),
        Rect(w - edgePx, top, w, h)
      )
    }
  }

  private fun dispatchBackToGrafium() {
    // Ignore accidental system back gestures triggered by a resting forearm
    // while writing; the canvas has explicit Save/Cancel buttons.
    if (immersiveWritingActive) return
    val webView = webViewRef ?: return
    webView.post {
      webView.evaluateJavascript(
        "window.dispatchEvent(new CustomEvent('grafium-android-back'))",
        null
      )
    }
  }

  inner class WindowBridge {
    @JavascriptInterface
    fun setImmersiveMode(enabled: Boolean) {
      runOnUiThread {
        applyImmersiveMode(enabled)
      }
    }
  }

  inner class FolderPickerBridge {
    @JavascriptInterface
    fun pickFolder() {
      runOnUiThread {
        folderPickerLauncher.launch(null)
      }
    }

    @JavascriptInterface
    fun hasPersistentStorageAccess(): Boolean {
      return Build.VERSION.SDK_INT < Build.VERSION_CODES.R || Environment.isExternalStorageManager()
    }

    @JavascriptInterface
    fun requestPersistentStorageAccess() {
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
      runOnUiThread {
        val appSettings = Intent(
          Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
          Uri.parse("package:$packageName")
        )
        try {
          startActivity(appSettings)
        } catch (_: Exception) {
          startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
        }
      }
    }
  }

  inner class AndroidLocationBridge {
    @JavascriptInterface
    fun getCurrentPosition(
      requestId: String,
      enableHighAccuracy: Boolean,
      timeoutMillis: Long,
      maximumAgeMillis: Long
    ) {
      runOnUiThread {
        if (!AndroidLocation.validRequestId(requestId)) {
          completeAndroidLocation(requestId, null, "Invalid Android location request.")
          return@runOnUiThread
        }
        if (pendingLocation != null) {
          completeAndroidLocation(
            requestId,
            null,
            "Another Android location request is already running."
          )
          return@runOnUiThread
        }
        val request = AndroidLocation.Request(
          requestId,
          enableHighAccuracy,
          timeoutMillis.coerceIn(1_000, 30_000),
          maximumAgeMillis.coerceIn(0, 300_000)
        )
        pendingLocation = request
        if (AndroidLocation.hasAnyPermission(this@MainActivity)) {
          startAndroidLocation(request)
        } else {
          locationPermissionLauncher.launch(
            arrayOf(
              Manifest.permission.ACCESS_FINE_LOCATION,
              Manifest.permission.ACCESS_COARSE_LOCATION
            )
          )
        }
      }
    }
  }

  fun requestReaderNotificationPermission(action: () -> Unit) {
    runOnUiThread {
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
        action()
        return@runOnUiThread
      }
      val granted = ReaderPolicy.notificationPermissionGranted(this)
      if (!ReaderPolicy.needsNotificationPermission(Build.VERSION.SDK_INT, granted)) {
        action()
        return@runOnUiThread
      }
      pendingReaderNotificationActions.addLast(action)
      if (pendingReaderNotificationActions.size == 1) {
        launchReaderNotificationPermission()
      }
    }
  }

  @RequiresApi(Build.VERSION_CODES.TIRAMISU)
  private fun launchReaderNotificationPermission() {
    readerNotificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
  }

  private fun startAndroidLocation(request: AndroidLocation.Request) {
    val location = androidLocation ?: AndroidLocation(applicationContext).also {
      androidLocation = it
    }
    location.request(
      request,
      success = { position -> completeAndroidLocation(request.id, position, null) },
      failure = { error -> completeAndroidLocation(request.id, null, error) }
    )
  }

  private fun completeAndroidLocation(
    requestId: String,
    position: org.json.JSONObject?,
    error: String?
  ) {
    if (pendingLocation?.id == requestId) pendingLocation = null
    val payload = org.json.JSONObject().put("ok", position != null)
    if (position != null) {
      payload.put("position", position)
    } else {
      payload.put("error", error ?: "Android location request failed.")
    }
    val id = org.json.JSONObject.quote(requestId)
    val body = org.json.JSONObject.quote(payload.toString())
    webViewRef?.post {
      webViewRef?.evaluateJavascript(
        "window.__GRAFIUM_LOCATION_CALLBACKS && " +
          "window.__GRAFIUM_LOCATION_CALLBACKS[$id] && " +
          "window.__GRAFIUM_LOCATION_CALLBACKS[$id]($body)",
        null
      )
    }
  }

  private fun treeUriToPath(uri: Uri): String? {
    if (DocumentsContract.isTreeUri(uri)) {
      val docId = DocumentsContract.getTreeDocumentId(uri)
      val split = docId.split(":")
      if (split.size > 1 && "primary".equals(split[0], ignoreCase = true)) {
        return "${Environment.getExternalStorageDirectory()}/${split[1]}"
      }
      if (split.size == 1 && "primary".equals(split[0], ignoreCase = true)) {
        return Environment.getExternalStorageDirectory().absolutePath
      }
    }
    return null
  }
}
