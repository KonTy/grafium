package com.grafium.app

import android.annotation.SuppressLint
import android.Manifest
import android.content.Context
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.core.content.ContextCompat
import org.json.JSONObject

@Suppress("DEPRECATION")
class AndroidLocation(private val context: Context) {
  data class Request(
    val id: String,
    val enableHighAccuracy: Boolean,
    val timeoutMillis: Long,
    val maximumAgeMillis: Long
  )

  private val manager = context.getSystemService(Context.LOCATION_SERVICE) as LocationManager
  private val handler = Handler(Looper.getMainLooper())
  private var listener: LocationListener? = null
  private var timeout: Runnable? = null

  companion object {
    fun hasAnyPermission(context: Context): Boolean =
      hasPermission(context, Manifest.permission.ACCESS_FINE_LOCATION) ||
        hasPermission(context, Manifest.permission.ACCESS_COARSE_LOCATION)

    private fun hasPermission(context: Context, permission: String): Boolean =
      ContextCompat.checkSelfPermission(context, permission) ==
        android.content.pm.PackageManager.PERMISSION_GRANTED

    internal fun validRequestId(requestId: String): Boolean =
      requestId.length in 1..64 &&
        requestId.all { it.isLetterOrDigit() || it == '-' || it == '_' }

    internal fun position(location: Location): JSONObject {
      val coordinates = JSONObject()
        .put("latitude", location.latitude)
        .put("longitude", location.longitude)
        .put(
          "accuracy",
          if (location.hasAccuracy()) location.accuracy else JSONObject.NULL
        )
        .put(
          "altitude",
          if (location.hasAltitude()) location.altitude else JSONObject.NULL
        )
        .put("speed", if (location.hasSpeed()) location.speed else JSONObject.NULL)
        .put("heading", if (location.hasBearing()) location.bearing else JSONObject.NULL)

      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
        coordinates.put(
          "altitudeAccuracy",
          if (location.hasVerticalAccuracy()) location.verticalAccuracyMeters else JSONObject.NULL
        )
      } else {
        coordinates.put("altitudeAccuracy", JSONObject.NULL)
      }
      return JSONObject().put("timestamp", location.time).put("coords", coordinates)
    }
  }

  @SuppressLint("MissingPermission")
  fun request(
    request: Request,
    success: (JSONObject) -> Unit,
    failure: (String) -> Unit
  ) {
    cancel()
    recentLocation(request.maximumAgeMillis)?.let {
      success(position(it))
      return
    }

    val provider = provider(request.enableHighAccuracy)
    if (provider == null) {
      failure("No enabled Android location provider is available.")
      return
    }

    var completed = false
    fun finish(result: () -> Unit) {
      if (completed) return
      completed = true
      cancel()
      result()
    }

    val nextListener = object : LocationListener {
      override fun onLocationChanged(location: Location) {
        finish { success(position(location)) }
      }

      override fun onProviderDisabled(provider: String) {
        finish { failure("Android location provider became unavailable.") }
      }

      @Deprecated("Deprecated in Android")
      override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) = Unit
      override fun onProviderEnabled(provider: String) = Unit
    }
    listener = nextListener
    timeout = Runnable {
      finish { failure("Android location request timed out.") }
    }.also { handler.postDelayed(it, request.timeoutMillis.coerceAtLeast(1)) }

    try {
      manager.requestSingleUpdate(provider, nextListener, Looper.getMainLooper())
    } catch (error: SecurityException) {
      finish { failure("Location permission was not granted.") }
    } catch (error: IllegalArgumentException) {
      finish { failure("Android location provider rejected the request.") }
    }
  }

  @SuppressLint("MissingPermission")
  fun cancel() {
    timeout?.let(handler::removeCallbacks)
    timeout = null
    listener?.let {
      try {
        manager.removeUpdates(it)
      } catch (_: SecurityException) {
      }
    }
    listener = null
  }

  @SuppressLint("MissingPermission")
  private fun recentLocation(maximumAgeMillis: Long): Location? {
    if (maximumAgeMillis <= 0) return null
    val nowElapsed = SystemClock.elapsedRealtimeNanos()
    val nowWall = System.currentTimeMillis()
    return manager.allProviders.mapNotNull { provider ->
      try {
        manager.getLastKnownLocation(provider)
      } catch (_: SecurityException) {
        null
      }
    }.filter { location ->
      if (location.elapsedRealtimeNanos > 0) {
        nowElapsed - location.elapsedRealtimeNanos <= maximumAgeMillis * 1_000_000
      } else {
        nowWall - location.time <= maximumAgeMillis
      }
    }.maxByOrNull(Location::getTime)
  }

  private fun provider(enableHighAccuracy: Boolean): String? {
    val finePermission = hasPermission(context, Manifest.permission.ACCESS_FINE_LOCATION)
    return buildList {
      if (enableHighAccuracy && finePermission) add(LocationManager.GPS_PROVIDER)
      add(
        LocationManager.NETWORK_PROVIDER,
      )
      add(
        LocationManager.PASSIVE_PROVIDER
      )
    }.firstOrNull { provider ->
      try {
        manager.isProviderEnabled(provider)
      } catch (_: IllegalArgumentException) {
        false
      }
    }
  }
}
