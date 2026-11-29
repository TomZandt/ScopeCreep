import os
import subprocess
import unittest

from scopecreep_harness import paths


class TestDataRoot(unittest.TestCase):
    def test_default_is_inside_the_repo_folder(self):
        root = paths.testdata_root({})
        self.assertEqual(os.path.commonpath([root, paths.REPO]), paths.REPO)
        self.assertEqual(os.path.basename(root), ".testdata")

    def test_environment_overrides(self):
        self.assertEqual(paths.testdata_root({"SCOPECREEP_TESTDATA": "/elsewhere"}), "/elsewhere")

    def test_default_folder_is_git_ignored(self):
        # a generated file there can never be committed
        r = subprocess.run(["git", "check-ignore", "-q", os.path.join(paths.testdata_root({}), "bench", "x.json")],
                           cwd=paths.REPO)
        self.assertEqual(r.returncode, 0)

    def test_everything_generated_lives_under_the_root(self):
        for p in (paths.MEDIA, paths.RENDERS, paths.DUMPS, paths.SHOTS, paths.BENCH):
            self.assertEqual(os.path.commonpath([p, paths.ROOT]), paths.ROOT)


if __name__ == "__main__":
    unittest.main()
