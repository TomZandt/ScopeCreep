"""Build the UHD 50 fps benchmark project in the scopecreep folder: one timeline with the Sender on its timeline
node (from the s19 .drp; needs the Sender on that node, see README "Test projects") and a matching
timeline "no-sender" without it. Then turn on loop playback in Resolve and run run.py. An existing bench project is
opened as it is; --rebuild makes it again.

Without the .drp (a machine that never built the s19 projects, such as a new Windows machine) the project is made
by script with the same Colour Setup (yrgb-rec709g24 in setups.py) and an empty "sender" timeline: add ScopeCreep
to that timeline's timeline node by hand once (a script cannot add an OpenFX plugin), then run run.py."""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
from scopecreep_harness import paths, projects, setups  # noqa: E402
from scopecreep_harness.resolve_api import connect, set_checked  # noqa: E402

DRP = os.path.join(paths.ROOT, "drp", "s19-yrgb-rec709g24.drp")


def create_without_drp(pm, name):
    """The s19 project's Colour Setup on a new project with one empty timeline named "sender"."""
    project = pm.CreateProject(name)
    assert project, "Resolve would not create project %s" % name
    setup = next(s for s in setups.SETUPS if s.key == "yrgb-rec709g24")
    for k, v in setup.settings:
        set_checked(project, k, v)
    assert project.GetMediaPool().CreateEmptyTimeline("sender"), "could not create the sender timeline"
    pm.SaveProject()


NAME = "scopecreep-test-bench50"
r = connect()
pm = r.GetProjectManager()
projects.enter_folder(pm)
# An existing bench project is kept: it holds the Sender added by hand. --rebuild starts it again from scratch.
if NAME in (pm.GetProjectListInCurrentFolder() or []) and "--rebuild" not in sys.argv:
    projects.load(pm, NAME)
    r.OpenPage("color")
    sys.exit("%s exists in %s: opened it as it is (run with --rebuild to make it again)" % (NAME, projects.FOLDER))
for stale in ("scopecreep-test-bench-yrgb-50-plain", "scopecreep-test-scratch", NAME):
    if stale in pm.GetProjectListInCurrentFolder():
        cur = pm.GetCurrentProject()
        if cur and cur.GetName() == stale:
            pm.CloseProject(cur)
        projects.enter_folder(pm)
        print("deleted", stale, pm.DeleteProject(stale))
projects.enter_folder(pm)
if os.path.exists(DRP):
    assert pm.ImportProject(DRP, NAME)
else:
    print("no", DRP, "- making the project by script; add ScopeCreep to the sender timeline's node after")
    create_without_drp(pm, NAME)
p = projects.load(pm, NAME)
tls = {p.GetTimelineByIndex(i).GetName(): p.GetTimelineByIndex(i) for i in range(1, p.GetTimelineCount() + 1)}
print("timelines", list(tls))
tl = tls.get("sender") or p.GetTimelineByIndex(1)
p.SetCurrentTimeline(tl)
items = tl.GetItemListInTrack("video", 1)
if items:
    tl.DeleteClips(items, False)
for k, v in [("timelineFrameRate", "50"), ("timelinePlaybackFrameRate", "50"),
             ("timelineResolutionWidth", "3840"), ("timelineResolutionHeight", "2160"),
             ("timelineOutputResolutionWidth", "3840"), ("timelineOutputResolutionHeight", "2160"),
             ("perfRenderCacheMode", "none")]:
    p.SetSetting(k, v)
tl.SetSetting("useCustomSettings", "0")
if str(tl.GetSetting("timelineFrameRate")).split(".")[0] != "50":
    tl.SetSetting("useCustomSettings", "1")
    tl.SetSetting("timelineFrameRate", "50")
mp = p.GetMediaPool()
got = mp.ImportMedia([{"FilePath": os.path.join(paths.MEDIA, "uhd", "uhd.%04d.exr"), "StartIndex": 1, "EndIndex": 120}])
assert got, "UHD clip import failed"
added = mp.AppendToTimeline(got * 6)  # 6 x 120 frames = 14.4 s at 50 fps
g = tl.GetNodeGraph()
print("rate", tl.GetSetting("timelineFrameRate"), "size", tl.GetSetting("timelineResolutionWidth"),
      tl.GetSetting("timelineResolutionHeight"), "clips", len(added or []),
      "frames", tl.GetEndFrame() - tl.GetStartFrame(),
      "timeline nodes", g.GetNumNodes(), [g.GetNodeLabel(i) for i in range(1, g.GetNumNodes() + 1)],
      "cache", p.GetSetting("perfRenderCacheMode"))
plain = mp.CreateTimelineFromClips("no-sender", [got[0]])
p.SetCurrentTimeline(plain)
while plain.GetEndFrame() - plain.GetStartFrame() < tl.GetEndFrame() - tl.GetStartFrame():
    mp.AppendToTimeline([got[0]])  # same length as the Sender timeline, so both loop alike
print("no-sender frames", plain.GetEndFrame() - plain.GetStartFrame())
p.SetCurrentTimeline(tl)
pm.SaveProject()
r.OpenPage("color")
