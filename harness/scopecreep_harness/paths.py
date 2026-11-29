"""Where generated data lives: .testdata/ in the repo folder, git-ignored, so deleting the repo folder cleans up."""
import os

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))


def testdata_root(environ):
    """SCOPECREEP_TESTDATA, else .testdata/ inside the repo (the Rust side, accuracy/src/data.rs, picks the same)."""
    return environ.get("SCOPECREEP_TESTDATA") or os.path.join(REPO, ".testdata")


ROOT = testdata_root(os.environ)
BENCH = os.path.join(ROOT, "bench")
# Resolve renders only into its Media Storage locations ("Render Path Inaccessible" elsewhere), so render staging
# cannot live in .testdata/: it defaults to ~/Videos, the Linux reference machine's location, and the render step
# empties it afterwards. SCOPECREEP_RENDER_STAGING overrides it for a machine whose Media Storage differs.
STAGING = os.environ.get("SCOPECREEP_RENDER_STAGING") or os.path.join(os.path.expanduser("~"), "Videos", "scopecreep-test-render-tmp")
MEDIA = os.path.join(ROOT, "media")
RENDERS = os.path.join(ROOT, "renders")
DUMPS = os.path.join(ROOT, "dumps")
SHOTS = os.path.join(ROOT, "screenshots")

PROJECT_PREFIX = "scopecreep-test-"


def project_folder(environ):
    """The Project Manager folder (at the root) holding every test project, the same on every machine:
    SCOPECREEP_PROJECT_FOLDER, else ScopeCreepTesting."""
    return environ.get("SCOPECREEP_PROJECT_FOLDER") or "ScopeCreepTesting"


# Names the folder had before; a machine that still has one is asked to rename it (projects.enter_folder).
OLD_PROJECT_FOLDERS = ("scopecreep",)


PROJECT_FOLDER = project_folder(os.environ)
