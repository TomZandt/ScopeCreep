"""Where generated data lives. Never inside the git repo."""
import os

ROOT = os.environ.get("SCOPECREEP_TESTDATA") or os.path.expanduser("~/scopecreep-testdata")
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
