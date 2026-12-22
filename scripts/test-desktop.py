#!/usr/bin/env python3
"""HyprDots offline checks. No changes to the running desktop."""
import json
import re
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1] / ".config"
sys.path.insert(0, str(ROOT / "bin"))
import desktop_config as cfg
import desktop_services as services
import rofi
import startup
import desktop
from contextlib import redirect_stdout
import io


class SettingsTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.enterContext(patch.object(cfg, "PREFS", self.base / "preferences.lua"))
        cfg.PREFS.write_text(cfg.render({}))
        self.run_cmd = self.enterContext(patch.object(cfg, "run", return_value=""))

    def test_persist_reset(self):
        with patch.object(cfg, "current", side_effect=[False, 12]):
            cfg.apply({"animations:enabled": False})
            cfg.apply({"general:gaps_in": 12})
            cfg.apply({"general:gaps_in": None})
        self.assertEqual(cfg.read_preferences(), {"animations:enabled": False})

    def test_rollback(self):
        with patch.object(cfg, "current", return_value=4):
            with self.assertRaises(RuntimeError):
                cfg.apply({"general:gaps_in": 10})
        self.assertEqual(cfg.read_preferences(), {})

    def test_reject_bad_values(self):
        for key, value in [("decoration:rounding", -1), ("animations:enabled", 1),
                           ("input:sensitivity", float("inf")), ("test", True),
                           ("display:eDP-1", 'bad")'), ("general:layout", "unknown")]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                cfg.apply({key: value})
        self.assertEqual(cfg.read_preferences(), {})

    def test_do_not_overwrite_edits(self):
        cfg.PREFS.write_text("-- Custom rules\n")
        with self.assertRaises(ValueError):
            cfg.apply({"general:gaps_in": 8})
        self.assertEqual(cfg.PREFS.read_text(), "-- Custom rules\n")

    def test_display(self):
        self.run_cmd.return_value = "ok"
        cfg.preview_monitor("eDP-1", "1920x1080@144.15,556x1296,1.25")
        self.assertEqual(self.run_cmd.call_args.args[:2], ("hyprctl", "eval"))

    def test_startup(self):
        with patch.object(startup, "FILE", self.base / "startup.json"):
            startup.set_enabled("example.desktop", True)
            self.assertEqual(startup.entries(), {"example.desktop"})
            startup.set_enabled("example.desktop", False)
            self.assertFalse(startup.entries())

    def test_profile_must_be_confirmed(self):
        with patch.object(services, "power_profiles", return_value=("balanced", ["performance"])), \
             patch.object(services, "power_call"), self.assertRaises(RuntimeError):
            services.set_profile("performance")

    def test_rofi_settings(self):
        with patch.object(rofi.subprocess, "Popen") as start, patch.object(rofi.subprocess, "run") as menu:
            menu.return_value.stdout = "   Settings\n"
            rofi.menu_main()
            start.assert_called_once_with([str(ROOT / "bin/settings.py")])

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
                self.assertTrue((target / "bin/settings.py").is_file())
                self.assertTrue((target / "waybar/current-theme.css").is_symlink())
                self.assertFalse((target / "gtk-3.0/bookmarks").exists())
                self.assertEqual((target / "hypr/.hyprdots-welcome").exists(), fresh)
                (target / "hypr/monitors.lua").write_text("custom")
                desktop.restore(target, next(state.iterdir()))
            self.assertFalse((target / "hypr/.hyprdots-welcome").exists())
            self.assertFalse((target / "bin/settings.py").exists())
            self.assertEqual((target / "hypr/monitors.lua").read_text(), "custom")
            self.assertEqual(main.exists(), not fresh)
            if not fresh:
                self.assertEqual(main.read_text(), "original")

    def test_waybar_no_duplicate_modules(self):
        def unique(pairs):
            self.assertEqual(len(pairs), len(dict(pairs)))
            return dict(pairs)
        text = (ROOT / "waybar/config.jsonc").read_text()
        json.loads(re.sub(r"//.*", "", text), object_pairs_hook=unique)


if __name__ == "__main__":
    unittest.main()
