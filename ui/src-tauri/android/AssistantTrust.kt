package com.grafium.app

import android.content.Context
import android.content.pm.PackageManager
import android.content.pm.Signature
import android.os.Build
import java.security.MessageDigest

object AssistantTrust {
  fun fromTrustedSender(
    context: Context,
    ownPackage: String,
    peerPackage: String,
    senderPackage: String?,
    senderUid: Int,
    sdk: Int = Build.VERSION.SDK_INT
  ): Boolean {
    if (sdk < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) return false
    val peerUid = try {
      context.packageManager.getApplicationInfo(peerPackage, 0).uid
    } catch (_: PackageManager.NameNotFoundException) {
      return false
    }
    return senderIdentityMatches(
      senderPackage,
      senderUid,
      peerPackage,
      peerUid
    ) && sameSigningIdentity(context, ownPackage, peerPackage)
  }

  internal fun senderIdentityMatches(
    senderPackage: String?,
    senderUid: Int,
    peerPackage: String,
    peerUid: Int
  ): Boolean = senderPackage == peerPackage && senderUid >= 0 && senderUid == peerUid

  fun sameSigningIdentity(
    context: Context,
    ownPackage: String,
    peerPackage: String
  ): Boolean {
    return try {
      identitiesMatch(
        signingIdentities(context, ownPackage),
        signingIdentities(context, peerPackage)
      )
    } catch (_: PackageManager.NameNotFoundException) {
      false
    }
  }

  internal fun identitiesMatch(
    ownSigners: Set<String>,
    peerSigners: Set<String>
  ): Boolean = ownSigners.isNotEmpty() && ownSigners == peerSigners

  private fun signingIdentities(context: Context, packageName: String): Set<String> {
    val manager = context.packageManager
    val signatures = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
      val info = manager.getPackageInfo(
        packageName,
        PackageManager.GET_SIGNING_CERTIFICATES
      )
      val signingInfo = info.signingInfo ?: return emptySet()
      signingInfo.apkContentsSigners
    } else {
      @Suppress("DEPRECATION")
      val info = manager.getPackageInfo(packageName, PackageManager.GET_SIGNATURES)
      @Suppress("DEPRECATION")
      info.signatures
    } ?: return emptySet()
    return signatures.map(::certificateDigest).toSet()
  }

  private fun certificateDigest(signature: Signature): String =
    MessageDigest.getInstance("SHA-256")
      .digest(signature.toByteArray())
      .joinToString("") { "%02x".format(it.toInt() and 0xff) }
}
