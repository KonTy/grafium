package com.grafium.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.PermissionInfo
import android.os.Build
import android.util.Log
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest

class AssistantReceiver : BroadcastReceiver() {
  companion object {
    private const val TAG = "GrafiumAssistant"
    private const val ACTION_EXECUTE_COMMAND = "com.silentpulse.action.EXECUTE_COMMAND"
    private const val ACTION_TTS_REPLY = "com.silentpulse.action.TTS_REPLY"
    private const val ACTION_REQUEST_SCHEMA = "com.silentpulse.action.REQUEST_SCHEMA"
    private const val ACTION_REPORT_SCHEMA = "com.silentpulse.action.REPORT_SCHEMA"
    private const val EXTRA_TRANSCRIPT = "EXTRA_TRANSCRIPT"
    private const val EXTRA_SESSION_ID = "EXTRA_SESSION_ID"
    private const val EXTRA_SPOKEN_TEXT = "EXTRA_SPOKEN_TEXT"
    private const val EXTRA_REQUIRE_FOLLOWUP = "EXTRA_REQUIRE_FOLLOWUP"
    private const val EXTRA_SCHEMA_JSON = "EXTRA_SCHEMA_JSON"
    private const val SILENTPULSE_PACKAGE = "com.silentpulse.messenger"

    // Defined only by SilentPulse (signature|knownSigner, with Grafium's release
    // certificate in its knownCerts). Grafium must not declare it: a second
    // definition from another signer fails installation. The manifest requires
    // it of senders, and replies require it of the receiving app.
    internal const val VOICE_COMMAND_PERMISSION = "com.silentpulse.messenger.permission.VOICE_COMMAND"

    // SHA-256 of SilentPulse's release signing certificate.
    internal const val SILENTPULSE_CERT_SHA256 =
      "edff1cd55f9351b33ead9f818022b167a5c62806f467314cbbfa525502f9ca3a"
    private const val METADATA_DIR = ".grafium"

    init {
      try {
        System.loadLibrary("grafium_lib")
      } catch (error: Throwable) {
        Log.e(TAG, "Failed to load libgrafium_lib.so", error)
      }
    }

    @JvmStatic
    external fun nativeHandleCommand(transcript: String, graphPath: String): String

    /**
     * Whether [VOICE_COMMAND_PERMISSION] is the one SilentPulse defines.
     *
     * Without SilentPulse installed, any app could define that name first with
     * a normal protection level and so pass the manifest's permission check.
     * Acting only when SilentPulse owns a signature-level definition keeps the
     * bridge closed in that case.
     */
    @JvmStatic
    internal fun voicePermissionIsTrusted(
      packageManager: PackageManager,
      silentPulseCertSha256: String = SILENTPULSE_CERT_SHA256,
    ): Boolean {
      val info = try {
        packageManager.getPermissionInfo(VOICE_COMMAND_PERMISSION, 0)
      } catch (_: PackageManager.NameNotFoundException) {
        return false
      }
      val base = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        info.protection
      } else {
        @Suppress("DEPRECATION")
        info.protectionLevel and PermissionInfo.PROTECTION_MASK_BASE
      }
      return info.packageName == SILENTPULSE_PACKAGE &&
        base == PermissionInfo.PROTECTION_SIGNATURE &&
        silentPulseIsGenuine(packageManager, silentPulseCertSha256)
    }

    /**
     * Whether the installed `com.silentpulse.messenger` carries SilentPulse's
     * release certificate, so a look-alike app using its package name on a
     * device without SilentPulse cannot define the voice permission.
     */
    @JvmStatic
    internal fun silentPulseIsGenuine(
      packageManager: PackageManager,
      certSha256: String = SILENTPULSE_CERT_SHA256,
    ): Boolean {
      val pinned = certSha256.chunked(2).map { it.toInt(16).toByte() }.toByteArray()
      fun matches(signature: android.content.pm.Signature) =
        MessageDigest.getInstance("SHA-256").digest(signature.toByteArray()).contentEquals(pinned)
      return try {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
          // Mirrors PackageManager.hasSigningCertificate: any certificate in the
          // rotation history, or any one of several signers.
          val signing = packageManager
            .getPackageInfo(SILENTPULSE_PACKAGE, PackageManager.GET_SIGNING_CERTIFICATES)
            .signingInfo ?: return false
          val certificates = if (signing.hasMultipleSigners()) {
            signing.apkContentsSigners
          } else {
            signing.signingCertificateHistory
          }
          certificates.orEmpty().any(::matches)
        } else {
          @Suppress("DEPRECATION")
          val signatures = packageManager
            .getPackageInfo(SILENTPULSE_PACKAGE, PackageManager.GET_SIGNATURES)
            .signatures
          !signatures.isNullOrEmpty() && signatures.all(::matches)
        }
      } catch (_: PackageManager.NameNotFoundException) {
        false
      } catch (error: RuntimeException) {
        Log.w(TAG, "Could not read SilentPulse's signing certificate", error)
        false
      }
    }
  }

  override fun onReceive(context: Context, intent: Intent) {
    if (!voicePermissionIsTrusted(context.packageManager)) {
      Log.w(TAG, "Ignoring voice command: $VOICE_COMMAND_PERMISSION is not defined by genuine SilentPulse")
      return
    }
    when (intent.action) {
      ACTION_EXECUTE_COMMAND -> {
        val transcript = intent.getStringExtra(EXTRA_TRANSCRIPT) ?: return
        val sessionId = intent.getStringExtra(EXTRA_SESSION_ID) ?: ""
        dispatch(context, transcript, sessionId)
      }
      ACTION_REQUEST_SCHEMA -> sendSchema(context)
    }
  }

  private fun dispatch(context: Context, transcript: String, sessionId: String) {
    val graphDir = getGraphDir(context)
    if (graphDir == null) {
      reply(
        context,
        "I couldn't find a Grafium graph on this device. Open Grafium once to configure one.",
        sessionId,
        false,
      )
      return
    }

    val (speech, followup) = try {
      val response = JSONObject(nativeHandleCommand(transcript, graphDir.absolutePath))
      response.optString("speech", "Done.") to response.optBoolean("followup", false)
    } catch (error: Throwable) {
      Log.e(TAG, "nativeHandleCommand failed", error)
      "Sorry, I couldn't complete that." to false
    }
    reply(context, speech, sessionId, followup)
  }

  private fun reply(context: Context, text: String, sessionId: String, requireFollowUp: Boolean) {
    val intent = Intent(ACTION_TTS_REPLY).apply {
      setPackage(SILENTPULSE_PACKAGE)
      putExtra(EXTRA_SPOKEN_TEXT, text)
      putExtra(EXTRA_SESSION_ID, sessionId)
      putExtra(EXTRA_REQUIRE_FOLLOWUP, requireFollowUp)
    }
    sendToSilentPulse(context, intent)
  }

  private fun sendSchema(context: Context) {
    val schema = """
      {
        "app": "Grafium",
        "commands": [
          {"trigger": "add todo <text>", "description": "Add a TODO to today's journal (accepts priority + date suffixes)"},
          {"trigger": "add journal <text>", "description": "Add a note to today's journal"},
          {"trigger": "list my top <N> todos by priority", "description": "Speak the highest-priority open todos"},
          {"trigger": "list todos due today", "description": "Speak todos whose deadline is today"},
          {"trigger": "todos this week", "description": "Speak todos scheduled or due in the next 7 days"},
          {"trigger": "list my todos", "description": "Speak all open todos"},
          {"trigger": "find todo <query>", "description": "Search open todos by keyword"},
          {"trigger": "mark <query> done|doing|cancelled", "description": "Change a todo's state"},
          {"trigger": "read journal", "description": "Read today's journal entries"}
        ]
      }
    """.trimIndent()

    val intent = Intent(ACTION_REPORT_SCHEMA).apply {
      setPackage(SILENTPULSE_PACKAGE)
      putExtra(EXTRA_SCHEMA_JSON, schema)
    }
    sendToSilentPulse(context, intent)
  }

  private fun sendToSilentPulse(context: Context, intent: Intent) {
    try {
      context.sendBroadcast(intent, VOICE_COMMAND_PERMISSION)
    } catch (error: RuntimeException) {
      Log.w(TAG, "Could not send ${intent.action} to SilentPulse", error)
    }
  }

  private fun getGraphDir(context: Context): File? {
    val prefs = context.getSharedPreferences("grafium_prefs", Context.MODE_PRIVATE)
    val stored = prefs.getString("graph_path", null)
    if (stored != null) {
      val file = File(stored)
      if (file.exists() && File(file, "$METADATA_DIR/index.db").exists()) return file
    }

    val internalGraph = File(context.filesDir, "graph")
    if (File(internalGraph, "$METADATA_DIR/index.db").exists()) return internalGraph

    val externalGraph = context.getExternalFilesDir(null)?.let { File(it, "graph") }
    if (externalGraph != null && File(externalGraph, "$METADATA_DIR/index.db").exists()) {
      return externalGraph
    }

    try {
      val documents = File(
        android.os.Environment.getExternalStoragePublicDirectory(
          android.os.Environment.DIRECTORY_DOCUMENTS,
        ),
        "grafium",
      )
      documents.listFiles()?.filter { it.isDirectory }?.forEach { directory ->
        if (File(directory, "$METADATA_DIR/index.db").exists()) {
          prefs.edit().putString("graph_path", directory.absolutePath).apply()
          return directory
        }
      }
    } catch (_: Exception) {
      // The main UI offers the persistent storage grant when access is absent.
    }
    return null
  }
}
