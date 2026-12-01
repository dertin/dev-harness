"""Exercise the distributable on a checkout containing private data."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]


class PackageTest(unittest.TestCase):
    def test_native_marketplaces_install_the_same_self_contained_plugin(self):
        for host in (".agents/plugins", ".claude-plugin"):
            manifest = json.loads((ROOT / host / "marketplace.json").read_text())
            self.assertEqual(manifest["name"], "dev-harness")
            plugin = (ROOT / manifest["plugins"][0]["source"]).resolve()
            self.assertEqual(plugin, ROOT / "plugins/dev-harness")
        portable = json.loads((plugin / "plugin.json").read_text())
        claude = json.loads((plugin / ".claude-plugin/plugin.json").read_text())
        self.assertEqual(portable["version"], claude["version"])
        # Check the bundled crate even if this plugin is already installed on PATH.
        version = subprocess.check_output(
            [str(plugin / "bin/dev-harness"), "--version"], text=True,
            env={**os.environ, "DEV_HARNESS_LAUNCHING": "1"},
        ).strip()
        self.assertEqual(version, "dev-harness " + portable["version"])
        self.assertEqual(portable["name"], claude["name"])
        self.assertFalse((plugin / ".git").exists())
        self.assertEqual(len(list(plugin.glob("skills/*/SKILL.md"))), 9)
        self.assertEqual(portable["license"], "MIT")
        self.assertEqual(claude["license"], "MIT")
        self.assertEqual((plugin / "LICENSE").read_bytes(), (ROOT / "LICENSE").read_bytes())
        for directory, subdirs, files in os.walk(plugin):
            if Path(directory) == plugin and "target" in subdirs:
                subdirs.remove("target")
            self.assertFalse(any((Path(directory) / name).is_symlink() for name in [*subdirs, *files]))
        subprocess.run([str(plugin / "bin/dev-harness"), "--help"], check=True, capture_output=True)

    def test_only_public_runtime_files_are_distributed(self):
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "source"
            # Only the packager's inputs belong in this fixture. A developer checkout
            # can contain large build outputs, private evaluations and local notes.
            for relative in ("tools", ".agents", "plugins", "docs"):
                shutil.copytree(ROOT / relative, source / relative, symlinks=True,
                                ignore=shutil.ignore_patterns("target", "__pycache__"))
            for name in ("README.md", "LICENSE"):
                shutil.copyfile(ROOT / name, source / name)
            private = source / ".git/dev-harness/state.sqlite3"
            private.parent.mkdir(parents=True)
            private.write_bytes(b"private record")
            (source / "plugins/dev-harness/skills/dev-harness/notes.md").write_text("private answer")
            (source / "plugins/dev-harness/skills/internal-only").mkdir()
            (source / "plugins/dev-harness/skills/internal-only/SKILL.md").write_text("internal procedure")
            command = [sys.executable, str(source / "tools/package.py")]
            subprocess.run(command, check=True, capture_output=True)
            subprocess.run(command, check=True, capture_output=True)
            bundle = source / "dist"
            manifest = json.loads((bundle / ".agents/plugins/marketplace.json").read_text())
            plugin = bundle / manifest["plugins"][0]["source"]
            files = [p for p in bundle.rglob("*") if p.is_file()]
            self.assertEqual((plugin / "LICENSE").read_bytes(), (ROOT / "LICENSE").read_bytes())
            guide = Path("docs/assistance-modes.md")
            self.assertIn(f"]({guide.as_posix()})", (plugin / "README.md").read_text())
            self.assertEqual((plugin / guide).read_bytes(), (ROOT / guide).read_bytes())
            self.assertFalse((plugin / "skills/internal-only").exists())
            self.assertEqual(len(list(plugin.glob("skills/*/SKILL.md"))), 9)
            self.assertFalse(any(p.is_symlink() or ".git" in p.parts for p in files))
            self.assertFalse(any(b"private record" in p.read_bytes() or b"private answer" in p.read_bytes() for p in files))
            subprocess.run([str(plugin / "bin/dev-harness"), "--help"], check=True, capture_output=True)
            (plugin / "local-notes.txt").write_text("preserve")
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
            self.assertEqual((plugin / "local-notes.txt").read_text(), "preserve")
