"""Where generated data lives. Never inside the git repo."""
import os

ROOT = os.environ.get("SCOPECREEP_TESTDATA") or os.path.expanduser("~/scopecreep-testdata")
MEDIA = os.path.join(ROOT, "media")
RENDERS = os.path.join(ROOT, "renders")
DUMPS = os.path.join(ROOT, "dumps")
SHOTS = os.path.join(ROOT, "screenshots")

PROJECT_PREFIX = "scopecreep-test-"


def project_folder(environ):
    """The Project Manager folder (at the root) holding every test project: SCOPECREEP_PROJECT_FOLDER, else
    scopecreep."""
    return environ.get("SCOPECREEP_PROJECT_FOLDER") or "scopecreep"


PROJECT_FOLDER = project_folder(os.environ)
