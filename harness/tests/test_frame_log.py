import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from scopecreep_harness import frame_log

S = 1_000_000_000  # ns per second


def frame(seq, render_s, read_s=None):
    read_s = render_s + 0.01 if read_s is None else read_s
    return ("frame seq=%d instance=4 time=0 rate=50 render_ns=%d publish_ns=%d read_ns=%d drives=true"
            % (seq, render_s * S, render_s * S, read_s * S))


def shown(seq, at_s):
    return "shown seq=%d time=0 at_ns=%d" % (seq, at_s * S)


def every_frame(seconds, rate=50, read_every=1):
    lines = []
    for i in range(seconds * rate):
        if i % read_every == 0:
            t = i / rate
            lines += [frame(i + 1, t), shown(i + 1, t + 0.02)]
    return lines


class Summary(unittest.TestCase):
    def test_an_app_that_reads_every_frame_misses_none(self):
        s = frame_log.summarize(every_frame(10))
        self.assertEqual(s.missed, 0)
        self.assertAlmostEqual(s.sent_per_s, 50, delta=0.1)
        self.assertAlmostEqual(s.shown_per_s, 50, delta=0.1)

    def test_frames_the_app_never_read_are_missed(self):
        s = frame_log.summarize(every_frame(10, read_every=3))
        self.assertEqual(s.sent, 499)  # seq 1 to 499: every third is read, from seq 1, so the last read is 499
        self.assertEqual(s.read, 167)
        self.assertEqual(s.missed, 332)

    def test_the_warm_up_is_left_out(self):
        lines = every_frame(10, read_every=2)[:250] + every_frame(10)[500:]  # slow first 5 s, then all
        s = frame_log.summarize(lines, skip_s=5)
        self.assertEqual(s.missed, 0)

    def test_the_first_frames_are_left_out_so_the_app_can_catch_up(self):
        lines = []
        for seq in range(1, 501):  # 500 frames sent; the app reads every other one of the first 100, then all
            if seq > 100 or seq % 2:
                lines += [frame(seq, (seq - 1) / 50), shown(seq, (seq - 1) / 50 + 0.02)]
        self.assertEqual(frame_log.summarize(lines).missed, 50)
        s = frame_log.summarize(lines, skip_frames=100)
        self.assertEqual(s.missed, 0)
        self.assertEqual(s.read, 400)

    def test_the_longest_wait_between_shown_frames_is_reported(self):
        lines = [frame(1, 0), shown(1, 0), frame(2, 0.02), shown(2, 0.5), frame(3, 0.04), shown(3, 0.52)]
        self.assertAlmostEqual(frame_log.summarize(lines).max_gap_ms, 500, delta=1)

    def test_no_frames_is_an_empty_summary_not_an_error(self):
        s = frame_log.summarize(["not a frame line"])
        self.assertEqual((s.sent, s.read, s.missed), (0, 0, 0))


class Verdict(unittest.TestCase):
    def test_full_rate_and_no_missed_frames_pass(self):
        ok, why = frame_log.verdict({"on": 50.0, "app": 49.98}, frame_log.summarize(every_frame(10)))
        self.assertTrue(ok, why)

    def test_a_slower_resolve_fails(self):
        ok, why = frame_log.verdict({"on": 50.0, "app": 47.0}, frame_log.summarize(every_frame(10)))
        self.assertFalse(ok)
        self.assertIn("app", why)

    def test_an_app_that_misses_frames_fails(self):
        ok, why = frame_log.verdict({"on": 50.0, "app": 50.0}, frame_log.summarize(every_frame(10, read_every=3)))
        self.assertFalse(ok)
        self.assertIn("missed", why)

    def test_an_app_that_read_nothing_fails(self):
        ok, why = frame_log.verdict({"on": 50.0, "app": 50.0}, frame_log.summarize([]))
        self.assertFalse(ok)
        self.assertIn("no frames", why)

    def test_a_rate_that_could_not_be_measured_fails_as_n_a(self):
        ok, why = frame_log.verdict({"on": 50.0, "app": None}, frame_log.summarize(every_frame(10)))
        self.assertFalse(ok)
        self.assertIn("app n/a", why)


if __name__ == "__main__":
    unittest.main()
