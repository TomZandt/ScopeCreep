# The Sender keeps one staging set per GPU Resolve renders on

Date: 2026-12-04 (#303, finding 303). Follows ADR 0003.

A CUDA stream, event or buffer belongs to one GPU, and using one with another's is "invalid resource handle". The Sender used to make all of them on CUDA's default device, which on a PC with two cards is not necessarily the one Resolve renders on. Think of a courier firm with one depot in the first city: a parcel collected in the second city is turned away. The firm needs a depot in every city it collects from, all handing over to the same warehouse (the Feed).

## Decision

- The Sender keeps one staging set (stream, event, staging buffers) per GPU that frames actually come from, and the Feed's memory is shared by all of them (pinned as portable). The GPU of a frame is read from its pointer, falling back to the GPU the render thread is on.
- A GPU's set is made on a helper thread on its first frame, never on a render thread (ADR 0003). The frames from that GPU are skipped until it exists. A failure is logged and retried every 5 seconds and does not affect the other GPUs.
- No list of Resolve's GPUs is asked for or assumed: Resolve may use one card that is not device 0, several at once, or change card mid-session, and the Sender follows the frames.

## Alternatives not taken

- Copy every frame to one chosen GPU first: needs peer-to-peer access between cards, which is not guaranteed, and puts the Sender's traffic on Resolve's link between the cards.
- Make everything on the GPU of the first frame and fail on any other: breaks with Resolve's multi-GPU setting, and a card switch would need a restart.
- Rebuild the whole ring when the GPU changes: rebuilds four large slots, and thrashes if Resolve alternates cards.

## Consequences

- Each GPU that renders costs its own staging buffers (two frames, about 130 MB at UHD float), only on the cards that render.
- Up to 64 GPUs are tracked (`kMaxDevices`).
- A second card's frames are skipped for a moment the first time it renders, then flow.
- Not run on a machine with Resolve using two cards at once; one card that is not device 0 is confirmed by the report's author (finding 303).
