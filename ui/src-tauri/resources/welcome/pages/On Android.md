Grafium also has an Android app, with platform-specific storage permissions and setup. Desktop instructions that rely on keyboard shortcuts, desktop command-line tools, or local model backends should not be assumed to work identically on a phone.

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
location until you hold the button. Location comes from Android's own location
service (GPS or network), so it also works on phones without Google Play
Services; turn Location on in Android's quick settings if Grafium reports it is
disabled.

Grafium for Android is published on GitHub releases and, once accepted, on
F-Droid. Both are the same reproducible build signed with Grafium's own release
key, so you can update one from the other without uninstalling. An APK signed by
a different key (for example an older test build) must be exported and
reinstalled instead: back up your graph folder first; see [[Your Files]].

Grafium accepts spoken commands such as "add todo …", "list my todos" and
"read journal" only from the SilentPulse app, and only from a SilentPulse build
that trusts Grafium's release key. Grafium also checks that SilentPulse carries
SilentPulse's own release signature. If SilentPulse is not installed, is signed
by another key (for example a test build), or another app claims its voice
permission, Grafium ignores those commands and nothing is written to your graph.

This Welcome Graph is shared learning material, not a promise of desktop/mobile feature parity or automatic synchronization between devices.
