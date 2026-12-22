#!/usr/bin/env python3
"""HyprDots offline checks. No changes to the running desktop."""
import json
import os
import re
import subprocess
import tempfile
import unittest
from contextlib import redirect_stdout
import io
from pathlib import Path

import desktop

ROOT = Path(__file__).resolve().parents[1] / ".config"


class DesktopTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)

    def test_native_components(self):
        subprocess.run(["cargo", "test", "--locked"], cwd=ROOT / "hyprdots", check=True)
        for directory in ["hypr", "waybar", "bin"]:
            for path in (ROOT / directory).iterdir():
                if path.suffix in (".lua", ".jsonc", ".sh"):
                    self.assertNotIn("python3", path.read_text())
                    self.assertNotIn(".py", path.read_text())

    def test_deploy_and_restore(self):
        for fresh in (True, False):
            target = self.base / str(fresh) / ".config"
            state = target.parent / "state"
            main = target / "hypr/hyprland.lua"
            main.parent.mkdir(parents=True)
            if not fresh:
                main.write_text("original")
            with redirect_stdout(io.StringIO()):
                desktop.install(target, state)
                self.assertTrue((target / "bin/hyprdots").stat().st_mode & 0o111)
                self.assertTrue((target / "waybar/current-theme.css").is_symlink())
                self.assertFalse((target / "gtk-3.0/bookmarks").exists())
                self.assertEqual((target / "hypr/.hyprdots-welcome").exists(), fresh)
                (target / "hypr/monitors.lua").write_text("custom")
                desktop.restore(target, next(state.iterdir()))
            self.assertFalse((target / "hypr/.hyprdots-welcome").exists())
            self.assertFalse((target / "bin/hyprdots").exists())
            self.assertEqual((target / "hypr/monitors.lua").read_text(), "custom")
            self.assertEqual(main.exists(), not fresh)
            if not fresh:
                self.assertEqual(main.read_text(), "original")

    def test_rofi_theme_selection(self):
        launcher = subprocess.check_output(
            [ROOT.parent / "scripts/build-desktop.sh", "--build-only"], text=True).strip()
        tools = self.base / ".config/bin"
        tools.mkdir(parents=True)
        rofi = tools / "rofi"
        rofi.write_text("""#!/bin/sh
options=$(cat)
case "$options" in
  *"Switch Theme"*) echo 5 ;;
  *"Catppuccin Mocha"*) echo 4 ;;
  *) exit 1 ;;
esac
""")
        switch = tools / "switch-theme-mode.sh"
        switch.write_text('#!/bin/sh\necho "$1" > "$HOME/selected"\n')
        for script in (rofi, switch):
            script.chmod(0o700)
        env = dict(os.environ, HOME=str(self.base), PATH=str(tools) + os.pathsep + os.environ["PATH"])
        subprocess.run([launcher, "menu"], env=env, timeout=5, check=True)
        self.assertEqual((self.base / "selected").read_text().strip(), "mocha")

    def test_display_guard(self):
        launcher = subprocess.check_output(
            [ROOT.parent / "scripts/build-desktop.sh", "--build-only"], text=True).strip()
        tool = self.base / "hyprctl"
        tool.write_text('#!/bin/sh\necho "$1" > "$HOME/action"\n')
        tool.chmod(0o700)
        env = dict(os.environ, HOME=str(self.base), PATH=str(self.base))
        for answer in (b"\x01", b""):
            subprocess.run([launcher, "display-guard"], env=env, input=answer, timeout=5, check=True)
            self.assertEqual((self.base / "action").exists(), not answer)
        self.assertEqual((self.base / "action").read_text().strip(), "reload")

    def test_waybar_no_duplicate_modules(self):
        def unique(pairs):
            self.assertEqual(len(pairs), len(dict(pairs)))
            return dict(pairs)
        text = (ROOT / "waybar/config.jsonc").read_text()
        json.loads(re.sub(r"//.*", "", text), object_pairs_hook=unique)


if __name__ == "__main__":
    unittest.main()
