package com.grafium.app

import android.location.Location
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [28], manifest = Config.NONE)
class AndroidLocationTest {
  @Test fun acceptsOnlyBoundedLocalCallbackIds() {
    assertTrue(AndroidLocation.validRequestId("m1-abcdef_123"))
    assertFalse(AndroidLocation.validRequestId(""))
    assertFalse(AndroidLocation.validRequestId("contains space"))
    assertFalse(AndroidLocation.validRequestId("a".repeat(65)))
  }

  @Test fun serializesAvailablePositionFieldsAndNullableUnknowns() {
    val location = Location("test").apply {
      latitude = 50.1
      longitude = 14.2
      time = 1234
      accuracy = 12f
    }
    val position = AndroidLocation.position(location)
    val coordinates = position.getJSONObject("coords")
    assertEquals(1234, position.getLong("timestamp"))
    assertEquals(50.1, coordinates.getDouble("latitude"), 0.0)
    assertEquals(14.2, coordinates.getDouble("longitude"), 0.0)
    assertEquals(12.0, coordinates.getDouble("accuracy"), 0.0)
    assertSame(JSONObject.NULL, coordinates["altitude"])
    assertSame(JSONObject.NULL, coordinates["altitudeAccuracy"])
  }
}
