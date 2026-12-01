// Copyright 2019-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT
//
// Grafium patch: uses the platform LocationManager instead of Google Play
// Services' FusedLocationProviderClient, so the plugin works on devices
// without GMS and the app contains no proprietary dependency.

package app.tauri.geolocation

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationManager
import android.os.Build
import android.os.SystemClock
import androidx.core.content.ContextCompat
import androidx.core.location.LocationListenerCompat
import androidx.core.location.LocationManagerCompat
import androidx.core.location.LocationRequestCompat
import androidx.core.os.CancellationSignal
import app.tauri.Logger

public class Geolocation(private val context: Context) {
    private val locationManager =
        context.getSystemService(Context.LOCATION_SERVICE) as LocationManager
    private val executor = ContextCompat.getMainExecutor(context)
    private var locationListener: LocationListenerCompat? = null

    fun isLocationServicesEnabled(): Boolean =
        LocationManagerCompat.isLocationEnabled(locationManager)

    private fun hasFinePermission(): Boolean =
        ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_FINE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED

    private fun isEnabled(provider: String): Boolean =
        try {
            locationManager.allProviders.contains(provider) &&
                locationManager.isProviderEnabled(provider)
        } catch (_: Exception) {
            Logger.error("isProviderEnabled failed for $provider")
            false
        }

    private fun provider(enableHighAccuracy: Boolean): String? {
        val gps = if (hasFinePermission()) listOf(LocationManager.GPS_PROVIDER) else emptyList()
        val fused = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            listOf(LocationManager.FUSED_PROVIDER)
        } else {
            emptyList()
        }
        val network = listOf(LocationManager.NETWORK_PROVIDER)
        val order = if (enableHighAccuracy) gps + fused + network else network + fused + gps
        return (order + LocationManager.PASSIVE_PROVIDER).firstOrNull(::isEnabled)
    }

    @SuppressLint("MissingPermission")
    fun sendLocation(enableHighAccuracy: Boolean, successCallback: (location: Location) -> Unit, errorCallback: (error: String) -> Unit) {
        if (!isLocationServicesEnabled()) {
            errorCallback("Location disabled.")
            return
        }
        val provider = provider(enableHighAccuracy)
        if (provider == null) {
            errorCallback("No location provider is available.")
            return
        }
        try {
            LocationManagerCompat.getCurrentLocation(
                locationManager, provider, CancellationSignal(), executor
            ) { location ->
                if (location == null) {
                    errorCallback("Location unavailable.")
                } else {
                    successCallback(location)
                }
            }
        } catch (e: SecurityException) {
            errorCallback("Location permission was not granted.")
        }
    }

    @SuppressLint("MissingPermission")
    fun requestLocationUpdates(enableHighAccuracy: Boolean, timeout: Long, successCallback: (location: Location) -> Unit, errorCallback: (error: String) -> Unit) {
        clearLocationUpdates()
        if (!isLocationServicesEnabled()) {
            errorCallback("Location disabled.")
            return
        }
        val provider = provider(enableHighAccuracy)
        if (provider == null) {
            errorCallback("No location provider is available.")
            return
        }
        val quality = if (enableHighAccuracy) {
            LocationRequestCompat.QUALITY_HIGH_ACCURACY
        } else {
            LocationRequestCompat.QUALITY_BALANCED_POWER_ACCURACY
        }
        val request = LocationRequestCompat.Builder(timeout)
            .setQuality(quality)
            .setMinUpdateIntervalMillis(timeout)
            .build()
        val listener = LocationListenerCompat { location -> successCallback(location) }
        try {
            LocationManagerCompat.requestLocationUpdates(
                locationManager, provider, request, executor, listener
            )
            locationListener = listener
        } catch (e: SecurityException) {
            errorCallback("Location permission was not granted.")
        }
    }

    fun clearLocationUpdates() {
        locationListener?.let { LocationManagerCompat.removeUpdates(locationManager, it) }
        locationListener = null
    }

    @SuppressLint("MissingPermission")
    fun getLastLocation(maximumAge: Long): Location? {
        var lastLoc: Location? = null
        for (provider in locationManager.allProviders) {
            val tmpLoc = try {
                locationManager.getLastKnownLocation(provider)
            } catch (_: SecurityException) {
                null
            } ?: continue
            val locationAge = SystemClock.elapsedRealtimeNanos() - tmpLoc.elapsedRealtimeNanos
            val maxAgeNano = maximumAge * 1000000L
            if (locationAge <= maxAgeNano && (lastLoc == null || lastLoc.elapsedRealtimeNanos < tmpLoc.elapsedRealtimeNanos)) {
                lastLoc = tmpLoc
            }
        }
        return lastLoc
    }
}
