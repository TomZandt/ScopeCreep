import unittest

from scopecreep_harness import paths, projects

F = paths.PROJECT_FOLDER  # the test-project folder, whatever this machine names it


class FakeProject:
    def __init__(self, name):
        self.name = name

    def GetName(self):
        return self.name


class FakePM:
    """A Project Manager with a root and one level of folders."""

    def __init__(self, root=(), folders=None, current=None):
        self.tree = {"": list(root)}
        for f, names in (folders or {}).items():
            self.tree[f] = list(names)
        self.folder = ""
        self.current = FakeProject(current) if current else None

    def GotoRootFolder(self):
        self.folder = ""
        return True

    def GetFolderListInCurrentFolder(self):
        return [f for f in self.tree if f] if self.folder == "" else []

    def CreateFolder(self, name):
        self.tree[name] = []
        return True

    def OpenFolder(self, name):
        if name not in self.tree:
            return False
        self.folder = name
        return True

    def GetProjectListInCurrentFolder(self):
        return list(self.tree[self.folder])

    def LoadProject(self, name):
        if name not in self.tree[self.folder]:
            return None
        self.current = FakeProject(name)
        return self.current

    def GetCurrentProject(self):
        return self.current

    def CreateProject(self, name):
        self.tree[self.folder].append(name)
        self.current = FakeProject(name)
        return self.current

    def DeleteProject(self, name):
        if name not in self.tree[self.folder]:
            return False
        self.tree[self.folder].remove(name)
        return True

    def SaveProject(self):
        return True

    database = "Local Database"

    def GetCurrentDatabase(self):
        return {"DbType": "Disk", "DbName": self.database}


class ProjectFolderTest(unittest.TestCase):
    def test_test_projects_open_from_their_folder(self):
        pm = FakePM(root=["mine"], folders={F: ["scopecreep-test-dwg-rec709"]})
        self.assertIsNotNone(projects.load(pm, "scopecreep-test-dwg-rec709"))
        self.assertEqual(pm.folder, F)

    def test_the_users_project_reopens_from_the_root(self):
        pm = FakePM(root=["mine"], folders={F: []}, current="scopecreep-test-x")
        pm.folder = F
        self.assertIsNotNone(projects.load(pm, "mine"))
        self.assertEqual(pm.folder, "")

    def test_the_folder_is_created_when_missing(self):
        pm = FakePM(root=["mine"])
        projects.enter_folder(pm)
        self.assertEqual(pm.folder, F)

    def test_new_test_projects_are_made_in_the_folder_not_beside_the_users(self):
        pm = FakePM(root=["mine"], current="mine")
        projects._ensure_scratch(pm)
        self.assertEqual(pm.tree[""], ["mine"])
        self.assertEqual(pm.tree[F], [projects.SCRATCH])

    def test_clean_deletes_only_the_folders_test_projects_and_reopens_the_users(self):
        pm = FakePM(root=["mine", "scopecreep-test-stray-at-root"],
                    folders={F: ["scopecreep-test-a", projects.SCRATCH]}, current="mine")
        gone = projects.clean(pm, "mine")
        self.assertEqual(sorted(gone), sorted(["scopecreep-test-a", projects.SCRATCH]))
        self.assertEqual(pm.tree[F], [])
        self.assertEqual(pm.tree[""], ["mine", "scopecreep-test-stray-at-root"])
        self.assertEqual(pm.current.GetName(), "mine")


class WhereTestProjectsLiveTest(unittest.TestCase):
    def test_the_folder_is_scopecreeptesting_unless_the_environment_names_another(self):
        self.assertEqual(paths.project_folder({}), "ScopeCreepTesting")
        self.assertEqual(paths.project_folder({"SCOPECREEP_PROJECT_FOLDER": "scopecreep"}), "scopecreep")

    def test_a_folder_under_the_old_name_is_not_replaced_but_asked_to_be_renamed(self):
        pm = FakePM(root=["mine"], folders={"scopecreep": ["scopecreep-test-bench50"]})
        with self.assertRaises(RuntimeError) as raised:
            projects.enter_folder(pm, {"SCOPECREEP_PROJECT_FOLDER": "ScopeCreepTesting"})
        self.assertIn("rename", str(raised.exception).lower())
        self.assertNotIn("ScopeCreepTesting", pm.tree, "no empty folder made beside the old one")

    def test_the_old_name_is_fine_when_it_is_the_one_asked_for(self):
        pm = FakePM(root=["mine"], folders={"scopecreep": []})
        projects.enter_folder(pm, {"SCOPECREEP_PROJECT_FOLDER": "scopecreep"})
        self.assertEqual(pm.folder, "scopecreep")

    def test_nothing_is_touched_in_another_database_than_the_one_named(self):
        pm = FakePM(root=["mine"])
        pm.database = "Client Work"
        with self.assertRaises(RuntimeError):
            projects.enter_folder(pm, {"SCOPECREEP_RESOLVE_DATABASE": "Local Database"})
        self.assertEqual(list(pm.tree), [""], "no folder made in the wrong database")

    def test_without_a_setting_only_resolves_built_in_local_database_is_used(self):
        pm = FakePM(root=["mine"])
        pm.database = "Client Work"
        with self.assertRaises(RuntimeError):
            projects.enter_folder(pm, {})
        pm.database = "Client Work"
        projects.enter_folder(pm, {"SCOPECREEP_RESOLVE_DATABASE": "Client Work"})  # a tester who chose it
        self.assertEqual(pm.folder, paths.PROJECT_FOLDER)

    def test_the_named_database_or_none_lets_the_folder_open(self):
        pm = FakePM(root=["mine"])
        projects.enter_folder(pm, {"SCOPECREEP_RESOLVE_DATABASE": "Local Database"})
        projects.enter_folder(pm, {})
        self.assertEqual(pm.folder, paths.PROJECT_FOLDER)


if __name__ == "__main__":
    unittest.main()
