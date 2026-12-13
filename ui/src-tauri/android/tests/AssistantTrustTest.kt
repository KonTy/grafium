package com.grafium.app

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [28], manifest = Config.NONE)
class AssistantTrustTest {
  @Test fun senderMustBeTheInstalledSilentPulsePackageAndUid() {
    assertTrue(
      AssistantTrust.senderIdentityMatches(
        "com.silentpulse.messenger",
        10123,
        "com.silentpulse.messenger",
        10123
      )
    )
    assertFalse(
      AssistantTrust.senderIdentityMatches(
        "com.attacker",
        10123,
        "com.silentpulse.messenger",
        10123
      )
    )
    assertFalse(
      AssistantTrust.senderIdentityMatches(
        "com.silentpulse.messenger",
        10456,
        "com.silentpulse.messenger",
        10123
      )
    )
    assertFalse(
      AssistantTrust.senderIdentityMatches(
        null,
        -1,
        "com.silentpulse.messenger",
        10123
      )
    )
  }

  @Test fun acceptsOnlyAnIdenticalNonEmptySignerSet() {
    assertTrue(AssistantTrust.identitiesMatch(setOf("shared"), setOf("shared")))
    assertTrue(
      AssistantTrust.identitiesMatch(
        setOf("shared-a", "shared-b"),
        setOf("shared-b", "shared-a")
      )
    )
  }

  @Test fun rejectsMissingPartialAndDifferentSignerSets() {
    assertFalse(AssistantTrust.identitiesMatch(emptySet(), emptySet()))
    assertFalse(AssistantTrust.identitiesMatch(emptySet(), setOf("peer")))
    assertFalse(AssistantTrust.identitiesMatch(setOf("own"), emptySet()))
    assertFalse(AssistantTrust.identitiesMatch(setOf("own"), setOf("peer")))
    assertFalse(
      AssistantTrust.identitiesMatch(
        setOf("shared-a", "shared-b"),
        setOf("shared-a")
      )
    )
  }

  @Test fun aMissingCompanionPackageFailsClosed() {
    val context = RuntimeEnvironment.getApplication()
    assertFalse(
      AssistantTrust.sameSigningIdentity(
        context,
        context.packageName,
        "com.silentpulse.messenger.missing"
      )
    )
  }

  @Test fun senderIdentityFailsClosedBeforeAndroidFourteen() {
    val context = RuntimeEnvironment.getApplication()
    assertFalse(
      AssistantTrust.fromTrustedSender(
        context,
        context.packageName,
        "com.silentpulse.messenger",
        "com.silentpulse.messenger",
        123,
        33
      )
    )
  }
}
