# #332: an app started with Resolve parked has no frame until Resolve renders

Cause, from reading `feed/PROTOCOL.md`, findings 11 and 14, the Sender and `app/src/monitor.rs` (no Resolve run):

- The app already finds a Feed that appears later and re-finds a replaced or retired one (it tries to open the Feed every 250 ms while it has none). Nothing to fix there.
- The gap is the picture. The Sender copies a frame only while a reader's heartbeat is fresh and Resolve calls its render; the OFX image is valid only inside that call, and the Sender keeps no last frame. A parked playhead never renders, so a late reader waits for the next render.
- Options: (a) the Sender keeping the latest frame costs a UHD copy per render while no one is listening, against rule 4 "no reader, no work", and needs a Sender rebuild; (b) an OFX redraw request from a render thread has no standard call; (c) a scripting nudge needs no Sender change and costs nothing in playback.

Chosen: (c). Once attached to a Feed that has sent no frame and Resolve has been quiet for 1 s, the app's usual project read becomes a `nudge` (the helper reads, then sets the playhead to the timecode it already has). At most twice per Feed, so Shift-D, the Fusion page or a disabled Sender node are not poked forever; a restarted Resolve (new Feed) gets its own two. During playback frames arrive, so no nudge is ever made.

Seam tests (`app/tests/colour_setup_seam.rs`) cover the app side with a fake helper. Not verified: that Resolve 21.2 re-renders on `SetCurrentTimecode` to the same timecode. If it does not, the helper's `nudge` is the one place to change (for example step one frame and back).
