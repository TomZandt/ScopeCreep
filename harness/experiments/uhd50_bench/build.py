"""Build the UHD 50 fps benchmark project, the same way on every OS: scopecreep-test-bench50 in the test-project folder
(paths.project_folder), with the s19 Colour Setup (yrgb-rec709g24 in setups.py), render cache off, a "sender" timeline
holding one clip, a 30 s UHD sequence at 50 fps (1500 frames), and a "no-sender" timeline of the same clip without a
timeline node. The clip is made first if it is missing: it goes in
.testdata/media (git-ignored, inside the repo folder), so deleting the folder cleans up.

Then, once: on the Color page put ScopeCreep on the "sender" timeline's timeline node (Effects > OpenFX; a script
cannot add an OpenFX plugin), and run run.py (it plays the clip once, no loop needed). An existing bench project is opened as it is, so
the Sender added by hand stays; --rebuild makes it again."""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
from scopecreep_harness import projects, setups, testmedia  # noqa: E402
from scopecreep_harness.resolve_api import connect, set_checked  # noqa: E402


def create(pm, name):
    """A new project with the s19 Colour Setup and one empty timeline named "sender"."""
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
cur = pm.GetCurrentProject()
if cur and cur.GetName() == NAME:
    pm.CloseProject(cur)  # an open project cannot be deleted, and a deleted one stays open and blocks its own name
    projects.enter_folder(pm)
for stale in ("scopecreep-test-bench-yrgb-50-plain", "scopecreep-test-scratch", NAME):
    if stale in pm.GetProjectListInCurrentFolder():
        cur = pm.GetCurrentProject()
        if cur and cur.GetName() == stale:
            pm.CloseProject(cur)
        projects.enter_folder(pm)
        print("deleted", stale, pm.DeleteProject(stale))
projects.enter_folder(pm)
if not testmedia.is_complete("uhd50"):
    testmedia.generate(["uhd50"])
create(pm, NAME)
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
got = mp.ImportMedia([{"FilePath": os.path.join(testmedia.clip_dir("uhd50"), "uhd50.%04d.exr"), "StartIndex": 1,
                       "EndIndex": testmedia.UHD50_FRAMES}])
assert got, "UHD clip import failed"
clip = got[0]
if str(clip.GetClipProperty("FPS")).split(".")[0] != "50":  # a sequence comes in at 24: one clip frame per timeline frame needs 50
    clip.SetClipProperty("FPS", "50")
print("clip", clip.GetClipProperty("FPS"), "fps,", clip.GetClipProperty("Frames"), "frames")
added = mp.AppendToTimeline(got)
g = tl.GetNodeGraph()
print("rate", tl.GetSetting("timelineFrameRate"), "size", tl.GetSetting("timelineResolutionWidth"),
      tl.GetSetting("timelineResolutionHeight"), "clips", len(added or []),
      "frames", tl.GetEndFrame() - tl.GetStartFrame(),
      "timeline nodes", g.GetNumNodes(), [g.GetNodeLabel(i) for i in range(1, g.GetNumNodes() + 1)],
      "cache", p.GetSetting("perfRenderCacheMode"))
# The same clip, so both play alike; made at 50 fps like the Sender timeline (the project's own rate stays at 24).
plain = mp.CreateEmptyTimeline("no-sender")
assert plain, "could not create the no-sender timeline"
p.SetCurrentTimeline(plain)
plain.SetSetting("useCustomSettings", "1")
plain.SetSetting("timelineFrameRate", "50")
assert mp.AppendToTimeline([clip]), "could not add the clip to the no-sender timeline"
print("no-sender frames", plain.GetEndFrame() - plain.GetStartFrame())
p.SetCurrentTimeline(tl)
pm.SaveProject()
r.OpenPage("color")
print("Now, once: put ScopeCreep on the sender timeline's timeline node (Color page, Effects > OpenFX), then "
      "run run.py (it plays the clip once).")
