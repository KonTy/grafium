# Grafium patch of tauri-plugin-geolocation 2.3.3

Upstream: https://github.com/tauri-apps/plugins-workspace (crates.io
`tauri-plugin-geolocation` 2.3.3, Apache-2.0 OR MIT). Wired in through
`[patch.crates-io]` in the workspace `Cargo.toml`.

Changes from the published crate:

- `android/src/main/java/Geolocation.kt` uses the platform `LocationManager`
  (via `androidx.core.location.LocationManagerCompat`) instead of Google Play
  Services' fused location client.
- `android/build.gradle.kts` no longer depends on
  `com.google.android.gms:play-services-location`, which is proprietary and
  blocks F-Droid inclusion. It also made location fail on devices without GMS.
- Removed the `contributors/` sponsor images and stale `android/.tauri` build
  output that shipped in the crate package.

The Rust API, commands, permissions and JavaScript API are unchanged.
