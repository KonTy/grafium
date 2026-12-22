package com.grafium.app

import android.content.Context
import android.util.Log
import java.io.File

/**
 * Unpacks the bundled handwriting model from the APK's assets into the shared on-machine models folder,
 * where the Rust engine can memory-map it. Done once per model version; the
 * folder only becomes visible (renamed into place) after every file is copied.
 */
object HandwritingModel {
  private const val TAG = "GrafiumHandwriting"
  private const val ASSET_DIR = "handwriting-model"
  private const val MANIFEST = "model.json"

  fun unpackInBackground(context: Context) {
    Thread({ runCatching { unpack(context) }.onFailure { Log.e(TAG, "model unpack failed", it) } }, "handwriting-model").start()
  }

  @Synchronized
  private fun unpack(context: Context) {
    val assets = context.assets
    val names = assets.list(ASSET_DIR) ?: return
    if (!names.contains(MANIFEST)) return // built without a model

    val target = File(File(context.dataDir, "models"), ASSET_DIR)
    val bundled = assets.open("$ASSET_DIR/$MANIFEST").use { it.readBytes() }
    val installed = File(target, MANIFEST)
    if (installed.isFile && installed.readBytes().contentEquals(bundled) && target.resolve(".complete").isFile) {
      removeLegacyCopy(context)
      return
    }

    target.parentFile?.mkdirs()
    val staging = File(target.parentFile, ".$ASSET_DIR.tmp")
    staging.deleteRecursively()
    staging.mkdirs()
    for (name in names) {
      assets.open("$ASSET_DIR/$name").use { input ->
        File(staging, name).outputStream().use { out -> input.copyTo(out, 1 shl 20) }
      }
    }
    File(staging, ".complete").writeText("ok")
    target.deleteRecursively()
    check(staging.renameTo(target)) { "could not move the handwriting model into place" }
    removeLegacyCopy(context)
    Log.i(TAG, "handwriting model ready at $target")
  }

  /** Earlier versions unpacked into filesDir; the unused copy wastes hundreds of megabytes. */
  private fun removeLegacyCopy(context: Context) {
    File(context.filesDir, ASSET_DIR).deleteRecursively()
    File(context.filesDir, "$ASSET_DIR.tmp").deleteRecursively()
  }
}
