"""scripts/check-identity.sh: commits are made only with a GitHub noreply identity, never a personal or work email."""
import os
import shutil
import subprocess
import tempfile
import unittest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
SCRIPT = os.path.join(ROOT, "scripts", "check-identity.sh")
BASH = shutil.which("bash")
GOOD = "22413477+TomZandt@users.noreply.github.com"


@unittest.skipUnless(BASH, "needs bash")
class CheckIdentity(unittest.TestCase):
    def setUp(self):
        self.repo = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.repo, ignore_errors=True)
        self.git("init", "-q")

    def git(self, *args, email=GOOD, committer=None):
        env = dict(os.environ, GIT_AUTHOR_NAME="T", GIT_AUTHOR_EMAIL=email, GIT_COMMITTER_NAME="T",
                   GIT_COMMITTER_EMAIL=committer or email, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
        return subprocess.run(["git", *args], cwd=self.repo, env=env, capture_output=True, text=True, check=True)

    def commit(self, email=GOOD, committer=None):
        self.git("commit", "-q", "--allow-empty", "-m", "chore: x", email=email, committer=committer)

    def check(self, *args, email=GOOD):
        env = dict(os.environ, GIT_AUTHOR_NAME="T", GIT_AUTHOR_EMAIL=email, GIT_COMMITTER_NAME="T",
                   GIT_COMMITTER_EMAIL=email, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
        return subprocess.run([BASH, SCRIPT, *args], cwd=self.repo, env=env, capture_output=True, text=True)

    def test_the_noreply_identity_may_commit(self):
        self.assertEqual(self.check("--current").returncode, 0)

    def test_a_work_or_personal_email_may_not_commit_and_is_told_how_to_fix_it(self):
        r = self.check("--current", email="someone@example.com")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("someone@example.com", r.stderr)
        self.assertIn("git config --local user.email", r.stderr)

    def test_a_range_of_noreply_commits_passes_including_githubs_own_merges(self):
        self.commit()
        self.commit(committer="noreply@github.com")  # a merge made on github.com
        self.assertEqual(self.check("HEAD~1..HEAD").returncode, 0)
        self.assertEqual(self.check("--root").returncode, 0)

    def test_a_commit_by_another_email_in_the_range_fails_and_is_named(self):
        self.commit()
        self.commit(email="someone@example.com")
        r = self.check("HEAD~1..HEAD")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("someone@example.com", r.stderr)

    def test_githubs_committer_address_is_not_allowed_as_an_author(self):
        self.commit(email="noreply@github.com")
        self.assertNotEqual(self.check("--root").returncode, 0)


if __name__ == "__main__":
    unittest.main()
