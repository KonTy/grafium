Grafium also has an Android app, with platform-specific storage permissions and setup. Desktop instructions that rely on keyboard shortcuts, desktop command-line tools, or local model backends should not be assumed to work identically on a phone.
This build declares the standard Android phone/tablet launcher, not Android TV
Leanback compatibility.

Choose a graph location the app can access and keep a verified backup before moving an existing graph. Copying only Markdown may leave out assets and review state; see [[Your Files]]. Android 11 and newer also require **Allow access to manage all files** so Grafium can keep opening and saving the selected graph after the app restarts. Grafium links directly to that system setting when access is missing.

Use the controls available in your installed Android build. Optional desktop import, OCR, transcription, and model workflows can have different availability or requirements.

The bar along the bottom shows Journal, Tasks, Library, Studies and Pages, in
the same order as the desktop sidebar. Tap **⋯ More**, the last button, for the
rest of that list — Graph View, Flashcards, Chat, Jobs and Settings — plus New
Page, Knowledge Panel, Import Media, Import Books, Open Graph, New Graph and
Re-index Graph (Manual). The ⋯ button stays highlighted while one of those
screens is open.

In Journal, the calendar and link icons are in the top toolbar immediately
before Search, leaving more vertical space for notes. In Zen mode they remain
available above the journal while the top toolbar is hidden.

Swipe inward from either screen edge to go back through pages you opened in
Grafium. An open dialog or menu closes first. At the beginning of Grafium's
navigation history, the gesture leaves the current page open instead of exiting
the app.

The editor bar includes **Time**. Tap it to insert the current local time, just
like Alt+T on a keyboard. Hold it to request Android location permission and
insert the time with your current location. Choose OpenStreetMap link, plain
coordinates, or a device `geo:` map link in **Settings → General → Mobile
location format**. OpenStreetMap is the default. Grafium does not request
location until you hold the button. The request uses Android's own location
providers; Google Play Services is not required.

SilentPulse voice commands are accepted only when the installed Grafium and
SilentPulse packages have the same Android signing certificates **and** Android
14 or newer can verify that the broadcast came from SilentPulse's installed UID
and package. Independently signed builds remain separate products and cannot
silently authorize each other; the bridge stays unavailable until the platform's
signing policy explicitly provides the matching identity. Grafium never installs
or changes a signing key from the app.

Android's automatic app backup and device-transfer copy are disabled for
Grafium's private application state. Android 12+ data-extraction rules explicitly
exclude app files, databases, shared preferences, and external-domain state from
cloud backup and device transfer. Keep graph folders, assets and application
state in an independently verified backup; use the Library's explicit export
and restore controls for its private local state. Grafium never deletes existing
data or changes a graph to disable Android backup.

This Welcome Graph is shared learning material, not a promise of desktop/mobile feature parity or automatic synchronization between devices.
