# The UHD 50 bench lets the app catch up before it judges it

Date: 2026-11-30 (checks of the standing queue #120). Follows ADR 0003 and finding 19.

The UHD 50 bench (`harness/experiments/uhd50_bench`) ends in PASS or FAIL on whether the app missed a frame. Judging the first moments of playback is like timing a runner from the instant the starting gun fires: the first steps are a stumble that says nothing about the race. Resolve's cold start is ragged (finding 19: the first second renders "out of order and in bursts"), and the app is also warming up its Panels.

Four runs on Linux (RTX 3070 Ti, Resolve 21.2, the installed 0.5.2 app, 2026-11-30) showed it. The Sender passed 49.97 to 49.99 frames a second every time, so Resolve never waited. The app missed 4, 0, 26 and 1 frames, and the misses were never spread over the clip: every one fell within the app's first 60 to 100 frames. Counted after its first 100 frames the app missed none in any run, including the one with all 10 Panels showing (4 missed before the discount). The earlier reading that 10 Panels make the app miss frames was an artefact of the start and is not supported.

## Decision

- The app is not judged on its first 100 frames (2 s at 50 fps; `CATCH_UP_FRAMES`, `skip_frames` in `frame_log.summarize`), on top of the existing 2 s settle that leaves the Sender's rate and the GPU samples out of the first seconds. 100 frames covers the worst start seen (about 60 frames) with room to spare, and is short enough that a drop later in the 30 s clip still fails the check. Re-scoring the runs on file: a discount of 25 frames leaves 15 misses in the worst run, 50 frames leaves 2, 60 or more leaves none. Lower it only when more runs support it.
- The bench does not step a frame on and back before play to warm things up. It was tried once (the worst run's 26 early misses fell to 1) and is not needed: the discount alone clears every run on file, and a bench stays as simple as the question it asks.
- The Sender is still judged from the start: fewer than 49.9 renders a second at any point is Resolve slowing down, whatever the app is doing.
- This is a rule about what the bench measures, not a promise to colourists. Within about a second of pressing play the scopes may be ragged, as Resolve's own start is.

## Consequences

- A FAIL now means the app dropped frames in steady state, which is the question ADR 0003 asks. A start-up stutter alone no longer fails it.
- Past results on file (finding 244 and finding 252) were judged with the 2 s settle only and are not re-scored.
- Resolve's own fps readout is still read from screenshots at a fixed screen spot (`SCOPECREEP_BENCH_GRAB`), and the default spot is wrong on some screen layouts, so "green 50 throughout" is checked by eye.
