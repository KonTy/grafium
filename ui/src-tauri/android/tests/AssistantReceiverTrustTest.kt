package com.grafium.app

import android.content.pm.PermissionInfo
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [28], manifest = Config.NONE)
class AssistantReceiverTrustTest {
  // PermissionInfo.PROTECTION_FLAG_KNOWN_SIGNER is a hidden system API.
  private val PROTECTION_FLAG_KNOWN_SIGNER = 0x8000000
  private val packageManager = RuntimeEnvironment.getApplication().packageManager

  private fun define(owner: String, protectionLevel: Int) {
    shadowOf(packageManager).addPermissionInfo(PermissionInfo().apply {
      name = AssistantReceiver.VOICE_COMMAND_PERMISSION
      packageName = owner
      this.protectionLevel = protectionLevel
    })
  }

  @Test fun failsClosedWhenSilentPulseIsNotInstalled() {
    assertFalse(AssistantReceiver.voicePermissionIsTrusted(packageManager))
  }

  @Test fun rejectsAPermissionSquattedByAnotherApp() {
    define("com.example.squatter", PermissionInfo.PROTECTION_SIGNATURE)
    assertFalse(AssistantReceiver.voicePermissionIsTrusted(packageManager))
  }

  @Test fun rejectsANonSignatureDefinition() {
    define("com.silentpulse.messenger", PermissionInfo.PROTECTION_NORMAL)
    assertFalse(AssistantReceiver.voicePermissionIsTrusted(packageManager))
  }

  @Test fun trustsSilentPulsesKnownSignerDefinition() {
    define(
      "com.silentpulse.messenger",
      PermissionInfo.PROTECTION_SIGNATURE or PROTECTION_FLAG_KNOWN_SIGNER,
    )
    assertTrue(AssistantReceiver.voicePermissionIsTrusted(packageManager))
  }
}
