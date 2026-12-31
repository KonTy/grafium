# Library

**Library** is your app-private media shelf, separate from your graph and from
**Studies**, your learning plan. Open it from the main navigation or use `g l`
in navigation mode. Tasks remains a separate workspace.
Use **Ctrl/Cmd+F** to focus Library's wide search field and filter your shelf.
When you type, titles still filter immediately and **Inside your Library** also
searches indexed book text and local media transcripts. Results show a plain-text
snippet plus a chapter or timestamp; opening one jumps to that EPUB passage or
media time and waits for you to press Play.
The media-type filter (for example, Audio) is remembered on this device when
you return from a book and after restarting Grafium.

## Your active pile

Resume reading, listening, or watching from the saved position. Actual use moves
an item toward the top of the recent pile; browsing its details, rescanning,
or favoriting it does not count as reading. Favorite items for easy access.
Progress reflects a playback or reading position, not mastery of the material.
Unknown media duration must not be mistaken for completion.

Visual books open with their controls hidden. A single tap, **F8**, or the small
corner button reveals the reading bar, including bookmarks and **Fullscreen**
(**F11**, **Escape** to leave). Swipe to turn pages. Text-based books follow the
Grafium theme; illustrations retain their original colors. See
[[Help - Private Reader]] for text sizing, gestures, and read-aloud options.

Press **Add location…** at the top of Library to choose a folder with EPUBs,
audiobooks, downloaded podcast audio, or videos. A Library can use
several locations at once: a folder on this computer or phone, an external
drive, an SD card, or a file-server share mounted as a folder. Files stay where
they are: Library does not import them into the graph or modify the originals.
**Locations** opens your Library locations, where you can change or remove them.
Use **Rescan** after adding files. Missing or replaced sources retain their
history and require reconnecting or explicitly relinking.

## Videos

Library lists MP4, M4V, MKV, WebM, MOV, AVI, DivX, FLV, F4V, WMV, ASF, MPG,
MPEG, VOB, TS, MTS, M2TS, 3GP, OGV, and OGM files. Small `.ts` files are
skipped because they are usually program source code.

Grafium saves your place while a video plays, and when you pause or leave it.
**Resume** continues from there, even after a restart. A video you watched to
the end starts over. FLV files without a seek index may resume from an
earlier point or from the start.

On Linux, formats are decoded by GStreamer. If a file does not play, install
your distribution's `gst-libav` and `gst-plugins` packages. On Android, videos
open in a full-screen player with subtitle, sound-track, and speed controls.
WMV, ASF, DVD-style MPEG, and some camcorder files usually cannot be decoded
there; the player says so and offers **Open in another app**. Your place is not
saved for videos watched in another app.

## Drives that are not plugged in

When a location's drive is unplugged, its SD card is out, or its share is not
mounted, its items stay in Library marked **Disconnected**. Their progress,
bookmarks, and search index are kept, and **Inside your Library** still finds
their indexed text. A notice at the top of Library names the location.
Opening such an item first checks the location again. If it is still missing,
Grafium asks you to plug in the drive or connect to the file server; open the
item's page to see its history and use **Check again** once it is connected.
Indexing skips disconnected items and counts them as waiting instead of
failed; it continues when the location is back.

Plugging a drive back in needs no relinking, even when the system gives it a
new device name. Items are matched again by their path, size, and modification
time. If the drive is now mounted at a different path, use **Change folder…**
for that location (desktop only): its items keep their history. An empty folder where a drive
used to be mounted is treated as disconnected, not as a Library whose files
were all deleted.

**Remove…** forgets a location together with its items' progress, bookmarks,
and search index, after you confirm. It never touches the files in the folder.
To keep that history, leave the location in the list while it is disconnected.

You can also add supported YouTube links and direct HTTP(S) audio/video links.
These are bookmarks to online media, not downloads. Playback contacts the
provider and requires a working connection; codec and embedding restrictions
can prevent playback. Listing saved links does not fetch their media.
Podcast-feed subscriptions are not part of this feature.

## Bookmarks and journal notes

Bookmark during playback without naming it or interrupting the media. Review
the saved position later, replay it, or add a private bookmark comment.
In a visual EPUB, **Ctrl/Cmd+Alt+M** saves selected text or, without a selection,
the visible page. Compact bookmark rows use a short label; click to return and
highlight the passage. The row's **…** offers **Go to**, **Edit**, confirmed
**Delete…**, and **Journal note…**. Outside a visual book, the shortcut bookmarks
active playback. Reading controls show their keyboard hints on hover.
**Write to journal** deliberately inserts a link and any selected bookmark
comment into today's journal for further writing. That note is ordinary graph
content and follows the graph's sharing and sync rules.

Journal links use stable Library item and bookmark IDs, not private filesystem
paths or automatic `[[Book title]]` pages. Another device needs the matching
private Library history and access to the source to follow them. A missing
item or bookmark is reported rather than opening a different source.

Private audio/read-aloud playback can continue while you use other workspaces.
Audiobooks have visible **Play/Resume**, **Pause**, **Stop**, and current-chapter
seek controls in their page as well as the persistent app player. Stop retains
the position. Direct audio/video players also expose explicit transport controls;
opening a source does not automatically start playback. Seek is enabled only
when duration and actual seek capability are known; otherwise its disabled
state explains why. Read-aloud is passage-based, and YouTube uses its embedded
timeline rather than an invented seek range.
**Speed** supports **0.5×–4×** for audiobooks and direct audio/video. It is
remembered on this device and can change during playback without resetting the
position. Read-aloud has its own speed in the player and **Settings > Library**.
YouTube uses its embedded player's supported speed controls; Grafium does not
promise 4× or apply the direct-media preference to an unsupported provider.
Video and embedded-player behavior depends on the available player/platform;
do not assume a hidden or unsupported player is still playing.

**Normalize to -16 LUFS** evens out loudness between files without scanning your
whole collection: each file is measured on its own (EBU R128) and brought to
-16 LUFS. Press **Analyze loudness** to measure it; this runs in the background
and playback never waits for it. Only a small result is saved (next to the file
as `<name>.loudness.json` for graph media, in app data for Library sources), and
the checkbox applies it during playback with a limiter so boosts cannot clip.
**Apply to file…** (graph audio/video, desktop, needs ffmpeg) instead re-encodes
the file itself to -16 LUFS after you confirm. That is lossy and cannot be
undone. Analysis of Library sources is not yet available on Android.
Online audio/video
on Android plays only while its Library player is open in the foreground;
it does not use the native background audiobook service.
For offline speech, backup/restore, and opt-in Android volume-key bookmarking,
see [[Help - Private Reader]]. **Settings > Library > Get offline voices > ?**
provides download sources, package preparation, and separate Linux/Android import
steps; there is no silent or one-click engine installation. Phone hardware behavior still requires physical
device testing; this change does not establish screen-off compatibility.

## Add to a learning plan

Use **Add to Studies** and choose a topic, then confirm **Add study**. This
action is in the visual reader's first-row **…** menu, alongside Favorite,
Relink source, and read-aloud options. You do not need to scroll past bookmarks.
The plan
stores a reference to the Library item, not another copy of its media, position,
or bookmarks. Opening that plan entry uses the same Library reader.
Removing the study entry removes its plan/time history, not the Library item.
See [[Help - Studies]] for active-time tracking.

Library files and automatic history stay outside graph search, graph sync, and graph AI. You can explicitly choose the **Library** context in Chat when the chat model runs on this computer; those Library chats are kept in memory and are not written into graphs. Back up both your original media and private Library records; a graph
backup alone is not a backup of your Library.


## Inside search and indexing

Library indexing is app-private. Its database lives in Grafium app data, not in
a graph folder, graph sync, graph search, or graph AI context. Delta indexing
updates new, changed, and removed sources; **Rebuild index** starts over and
re-transcribes local audio/video, so it can take a long time.

Local EPUB text is indexed. Local audio/video can be transcribed with local
Whisper when **Transcribe audio and video** is enabled. YouTube and direct
network links are indexed by title only; Grafium does not fetch them for the
index. Semantic Library search uses only Grafium's on-device embedding model.
If a cloud embedding provider is configured, Library semantic search explains
why it is unavailable while keyword search still works.

When both a Whisper and a Cohere model are installed and the speech model is
left on automatic, Library indexing identifies each file's language and uses
the faster Cohere model where it can, and Whisper for other languages.

Indexing runs as one **Indexing Library** job, one item at a time. It starts
shortly after Grafium opens, when you open Library or **Rescan** it, and from
**Index changes now** in **Settings > Library**. Open **Jobs** to follow it:
the job names the item being worked on and its place in the run, such as
"3 of 12", how many minutes of a recording have been transcribed, and how
many items are done and left. Transcription waits while Chat or search is
using the model, and an item that was stopped part way continues where it
left off the next time.

Chat receives Library excerpts only when you choose the **Library** context for
that question and the chat model runs on this computer. Citation chips open the cited source back in Library at the
chapter or timestamp.
