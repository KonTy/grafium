package com.grafium.app

import android.content.pm.PackageInfo
import android.content.pm.PermissionInfo
import android.content.pm.Signature
import android.content.pm.SigningInfo
import android.os.Build
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.security.MessageDigest

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [28], manifest = Config.NONE)
class AssistantReceiverTrustTest {
  // PermissionInfo.PROTECTION_FLAG_KNOWN_SIGNER is a hidden system API.
  private val PROTECTION_FLAG_KNOWN_SIGNER = 0x8000000
  private val packageManager = RuntimeEnvironment.getApplication().packageManager
  private val releaseCert = Signature(byteArrayOf(1, 2, 3, 4))
  private val otherCert = Signature(byteArrayOf(9, 9, 9, 9))
  private val releaseDigest = MessageDigest.getInstance("SHA-256")
    .digest(releaseCert.toByteArray())
    .joinToString("") { "%02x".format(it) }

  private fun define(owner: String, protectionLevel: Int) {
    shadowOf(packageManager).addPermissionInfo(PermissionInfo().apply {
      name = AssistantReceiver.VOICE_COMMAND_PERMISSION
      packageName = owner
      this.protectionLevel = protectionLevel
    })
  }

  private fun installSilentPulse(cert: Signature) {
    shadowOf(packageManager).installPackage(PackageInfo().apply {
      packageName = "com.silentpulse.messenger"
      @Suppress("DEPRECATION")
      signatures = arrayOf(cert)
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        signingInfo = SigningInfo().also { shadowOf(it).setSignatures(arrayOf(cert)) }
      }
    })
  }

  private fun defineGenuineKnownSigner() = define(
    "com.silentpulse.messenger",
    PermissionInfo.PROTECTION_SIGNATURE or PROTECTION_FLAG_KNOWN_SIGNER,
  )

  @Test fun failsClosedWhenSilentPulseIsNotInstalled() {
    assertFalse(AssistantReceiver.voicePermissionIsTrusted(packageManager, releaseDigest))
  }

  @Test fun rejectsAPermissionSquattedByAnotherApp() {
    installSilentPulse(releaseCert)
    define("com.example.squatter", PermissionInfo.PROTECTION_SIGNATURE)
    assertFalse(AssistantReceiver.voicePermissionIsTrusted(packageManager, releaseDigest))
  }

  @Test fun rejectsANonSignatureDefinition() {
    installSilentPulse(releaseCert)
    define("com.silentpulse.messenger", PermissionInfo.PROTECTION_NORMAL)
    assertFalse(AssistantReceiver.voicePermissionIsTrusted(packageManager, releaseDigest))
  }

  @Test fun trustsSilentPulsesKnownSignerDefinition() {
    installSilentPulse(releaseCert)
    defineGenuineKnownSigner()
    assertTrue(AssistantReceiver.voicePermissionIsTrusted(packageManager, releaseDigest))
  }

  @Test fun rejectsALookAlikeSignedByAnotherKey() {
    installSilentPulse(otherCert)
    defineGenuineKnownSigner()
    assertFalse(AssistantReceiver.voicePermissionIsTrusted(packageManager, releaseDigest))
  }

  @Test fun pinsSilentPulsesRealReleaseCertificate() {
    installSilentPulse(releaseCert)
    defineGenuineKnownSigner()
    assertFalse(AssistantReceiver.voicePermissionIsTrusted(packageManager))
  }

  @Test @Config(sdk = [27]) fun checksSignaturesBeforeAndroidP() {
    installSilentPulse(otherCert)
    assertFalse(AssistantReceiver.silentPulseIsGenuine(packageManager, releaseDigest))
  }

  @Test @Config(sdk = [27]) fun acceptsTheReleaseCertificateBeforeAndroidP() {
    installSilentPulse(releaseCert)
    assertTrue(AssistantReceiver.silentPulseIsGenuine(packageManager, releaseDigest))
  }
}
