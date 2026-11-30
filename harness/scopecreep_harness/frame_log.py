"""Read the app's frame log (SCOPECREEP_FRAME_LOG) and judge a UHD 50 run.

The app writes one `frame seq=... render_ns=... read_ns=...` line per Feed frame it read and one `shown seq=...
at_ns=...` line per frame it drew. Frames the Sender published but the app never read show as gaps in `seq`.
"""
import re
from dataclasses import dataclass

_FIELD = re.compile(r"(\w+)=(\S+)")
# The UHD 50 bar (ADR 0003, docs/findings/20-performance-benchmark.md): the Sender passes every frame, so Resolve
# played at full rate, and the app reads every one of them.
FULL_RATE = 49.5


@dataclass
class Summary:
    seconds: float = 0.0
    sent: int = 0
    read: int = 0
    shown: int = 0
    max_gap_ms: float = 0.0

    @property
    def missed(self):
        return self.sent - self.read

    @property
    def sent_per_s(self):
        # `seconds` runs from the first frame to the last, so it spans one interval fewer than frames
        return (self.sent - 1) / self.seconds if self.seconds else 0.0

    @property
    def read_per_s(self):
        return self.sent_per_s * self.read / self.sent if self.sent else 0.0

    @property
    def shown_per_s(self):
        return self.sent_per_s * self.shown / self.sent if self.sent else 0.0

    def text(self):
        return ("app read %d of %d frames the Sender sent over %.0f s (missed %d, %.0f%%); %.2f read/s, "
                "%.2f shown/s, longest wait between shown frames %.0f ms"
                % (self.read, self.sent, self.seconds, self.missed,
                   100.0 * self.missed / self.sent if self.sent else 0.0,
                   self.read_per_s, self.shown_per_s, self.max_gap_ms))


def summarize(lines, skip_s=0.0, skip_frames=0):
    """The frames sent, read and shown, leaving out the warm-up: the first `skip_s` seconds of renders, and the first
    `skip_frames` frames the app was sent (so the app can catch up before it is judged)."""
    reads, shown = [], []
    for line in lines:
        kv = dict(_FIELD.findall(line))
        try:
            if line.startswith("frame"):
                reads.append((int(kv["seq"]), int(kv["render_ns"])))
            elif line.startswith("shown"):
                shown.append(int(kv["at_ns"]))
        except (KeyError, ValueError):
            continue
    if not reads:
        return Summary()
    first_seq = reads[0][0]
    start = reads[0][1] + int(skip_s * 1e9)
    reads = [r for r in reads if r[1] >= start and r[0] >= first_seq + skip_frames]
    shown = sorted(t for t in shown if t >= start)
    if not reads:
        return Summary()
    gaps = [(b - a) / 1e6 for a, b in zip(shown, shown[1:])]
    seconds = (reads[-1][1] - reads[0][1]) / 1e9
    return Summary(seconds=seconds, sent=reads[-1][0] - reads[0][0] + 1, read=len(reads), shown=len(shown),
                   max_gap_ms=max(gaps, default=0.0))


def verdict(sender_rates, app):
    """(passed, why) for a run: `sender_rates` maps the configs with the Sender on to its renders per second,
    `app` is the with-app Summary. Resolve's own fps readout is in the screenshots, not judged here."""
    slow = ["%s %s" % (k, "n/a" if v is None else "%.2f/s" % v) for k, v in sender_rates.items() if v is None or v < FULL_RATE]
    if slow:
        return False, "the Sender passed fewer than %.1f frames/s (%s): Resolve slowed" % (FULL_RATE, ", ".join(slow))
    if app is not None and not app.read:
        return False, "the app read no frames (it wrote no frame log: crashed, bad SCOPECREEP_BENCH_APP or no adapter?)"
    if app is not None and app.missed:
        return False, "the app missed %d of %d frames" % (app.missed, app.sent)
    return True, "the Sender passed every frame and the app read them all"
