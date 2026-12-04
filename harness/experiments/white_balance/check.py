"""#313 (run from the repo root after `cargo build --release -p scopecreep --example white_balance_probe`, with Resolve on a
project whose timeline holds the chart clip and the Sender): the White Balance chip's reading (the app's own `white_balance::read` on the
Medium box, 32 px a side) on the chart's grey patches, through the real Feed and Output Conversion,
follows a known grade and goes to zero when the grade balances the patch. Moves only the chart clip's node 1 CDL
(restored to identity at the end) and the playhead."""
import subprocess, sys, time
sys.path.insert(0, "harness")
from scopecreep_harness import viewer
from scopecreep_harness.resolve_api import connect

PROBE = "./target/release/examples/white_balance_probe"
PATCHES = {"grey05": (0.25, 0.75), "grey18": (0.4167, 0.75), "grey50": (0.5833, 0.75), "grey75": (0.75, 0.75)}
r = connect()
tl = r.GetProjectManager().GetCurrentProject().GetCurrentTimeline()
item = [i for i in tl.GetItemListInTrack("video", 1) if i.GetName().startswith("chart")][0]
viewer.goto(r, "01:00:01:03"); time.sleep(1.0)

def cdl(slope):
    return item.SetCDL({"NodeIndex": "1", "Slope": "%f %f %f" % tuple(slope), "Offset": "0 0 0", "Power": "1 1 1", "Saturation": "1"})

def reading(patch, slope=None, half=16):
    x, y = PATCHES[patch]
    p = subprocess.Popen([PROBE, "--box", "%f,%f" % (x, y), "--half", str(half), "--seconds", "4"], stdout=subprocess.PIPE, text=True)
    time.sleep(1.2)
    if slope is not None:
        cdl(slope)
    viewer.goto(r, "01:00:01:05"); time.sleep(0.6); viewer.goto(r, "01:00:01:03"); time.sleep(0.6)
    lines = [l.split() for l in p.communicate()[0].strip().splitlines() if "none" not in l]
    return [float(v) for v in lines[-1][2:8]] if lines else None

results = []
def check(name, ok, detail):
    results.append(ok); print(("PASS " if ok else "FAIL ") + name + ": " + detail, flush=True)

try:
    cdl([1, 1, 1]); time.sleep(0.5)
    for name in PATCHES:
        v = reading(name)
        ok = v is not None and max(abs(o) for o in v[:3]) < 0.5
        check("neutral patch %s reads zero through the Output Conversion" % name, ok, "offsets %s" % (v[:3] if v else None))
    base = reading("grey50")
    warm = reading("grey50", [1.05, 1.0, 1.0])
    check("red gain +5 % on grey50 reads red up, blue down", warm and warm[0] > base[0] + 1 and warm[2] < base[2] - 1,
          "offsets %s -> %s" % (base[:3], warm[:3] if warm else None))
    cdl([1.08, 1.0, 0.92]); cur = reading("grey50", [1.08, 1.0, 0.92]); trail = [max(abs(o) for o in cur[:3])]
    slope = [1.08, 1.0, 0.92]
    for _ in range(3):
        grey = sum(cur[3:]) / 3
        slope = [slope[i] * grey / cur[3 + i] for i in range(3)]
        cur = reading("grey50", slope); trail.append(max(abs(o) for o in cur[:3]))
    print("largest offset by step (codes): " + ", ".join("%.2f" % t for t in trail))
    check("balancing the cast brings every offset inside 1 code", trail[-1] < 1.0, "%.2f codes, gains %s" % (trail[-1], ["%.4f" % s for s in slope]))
finally:
    cdl([1, 1, 1])
print("RESULT: " + ("PASS" if all(results) else "FAIL"))
