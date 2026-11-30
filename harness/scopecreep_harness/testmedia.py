"""The fixed set of test clips and how to (re)generate them into the test-data directory."""
import os
import sys
from concurrent.futures import ProcessPoolExecutor

from . import exr, media, paths

HD = (1920, 1080)
UHD = (3840, 2160)
FPS = 24
HD_FRAMES = 24      # one second
UHD_UNIQUE = 24     # unique UHD frames, looped by symlink up to UHD_FRAMES
UHD_FRAMES = 120    # five seconds
UHD50_FRAMES = 1500  # the UHD 50 bench's one clip: 30 seconds at 50 fps, looped by playback

# The clips written as ZIP-compressed EXR, as a colourist's footage is: the UHD 50 bench's Resolve does real decoding.
ZIP_CLIPS = {"uhd50"}
MAX_WORKERS = 8  # a UHD frame takes about 0.3 GB while it is made, so more processes than this is a lot of memory
UHD50_UNIQUE = 50  # one second of real frames at 50 fps, looped by link up to UHD50_FRAMES: about 0.5 GB on disk

# name -> (width, height, frames, unique, pixel_type, frame factory)
CLIPS = {
    "ramp": (*HD, HD_FRAMES, 1, "float", lambda w, h: (lambda f: media.ramp(w, h))),
    "chart": (*HD, HD_FRAMES, 1, "float", lambda w, h: (lambda f: media.chart(w, h))),
    "outofrange": (*HD, HD_FRAMES, 1, "float", lambda w, h: (lambda f: media.out_of_range(w, h))),
    "natural": (*HD, HD_FRAMES, HD_FRAMES, "float", lambda w, h: (lambda f: media.natural(w, h, f))),
    "uhd": (*UHD, UHD_FRAMES, UHD_UNIQUE, "half", lambda w, h: (lambda f: media.natural(w, h, f))),
    "uhd50": (*UHD, UHD50_FRAMES, UHD50_UNIQUE, "half", lambda w, h: (lambda f: media.natural(w, h, f))),
}


def clip_dir(name):
    return os.path.join(paths.MEDIA, name)


def first_frame(name):
    return os.path.join(clip_dir(name), "%s.0001.exr" % name)


def is_complete(name):
    w, h, frames, *_ = CLIPS[name]
    d = clip_dir(name)
    return all(os.path.lexists(os.path.join(d, "%s.%04d.exr" % (name, i + 1))) for i in range(frames))


def _write_one(job):
    """Write one unique frame of a clip. Runs in a worker process, so it takes only plain values."""
    name, i = job
    w, h, _frames, _unique, ptype, factory = CLIPS[name]
    path = media.frame_path(clip_dir(name), name, i)
    if os.path.lexists(path):
        os.unlink(path)
    exr.write_exr(path, factory(w, h)(i), pixel_type=ptype, compression="zip" if name in ZIP_CLIPS else "none")
    return path


def generate(names=None, force=False):
    for name in names or CLIPS:
        w, h, frames, unique, ptype, factory = CLIPS[name]
        if is_complete(name) and not force:
            print("media: %s already present (use --force to regenerate)" % name)
            continue
        workers = max(1, min(os.cpu_count() or 1, MAX_WORKERS, unique))
        print("media: generating %s (%dx%d, %d frames, %d written, %s, %d at a time)" % (name, w, h, frames, unique, ptype, workers))
        sys.stdout.flush()
        os.makedirs(clip_dir(name), exist_ok=True)
        # The frames do not depend on each other, so they are written in parallel (one process each: the work is
        # Python, which one process runs one thread at a time).
        if workers > 1:
            with ProcessPoolExecutor(max_workers=workers) as pool:
                paths = list(pool.map(_write_one, [(name, i) for i in range(unique)]))
        else:
            paths = [_write_one((name, i)) for i in range(unique)]
        media.link_rest(clip_dir(name), name, paths, frames)
