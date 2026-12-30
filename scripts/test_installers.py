# Copyright (C) 2026 The Suhina contributors
# SPDX-License-Identifier: GPL-3.0-or-later

"""The installers (docs/releasing.md › Installers, docs/decisions/0042-installers.md) keep their
names, their app id and their files in step across the workflow, the scripts and the updater."""

import fnmatch
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP_ID = "io.github.renanrmsantos14.renanDAW"
PLATFORMS = ("linux-x86_64", "windows-x86_64", "macos-universal")


def read(path: str) -> str:
    return (ROOT / path).read_text(encoding="utf-8")


class InstallerNames(unittest.TestCase):
    def test_the_updater_asks_for_the_files_a_release_would_hold(self):
        source = read("crates/update/src/github.rs")
        self.assertIn('"renanDAW-nightly-x86_64.AppImage".to_string()', source)
        self.assertIn('format!("renandaw-nightly-{platform}.zip")', source)
        self.assertIn('format!("renandaw-nightly-{platform}.tar.gz")', source)

    def test_the_script_names_linux_installers_as_the_updater_expects(self):
        linux = read("scripts/linux_packages.sh")
        self.assertIn('"$out/renandaw_${name}_amd64.deb"', linux)
        self.assertIn('"$out/renanDAW-$name-x86_64.AppImage"', linux)
        self.assertIn('"$out/renanDAW-$name-x86_64.flatpak"', linux)


class AppId(unittest.TestCase):
    def test_one_app_id_names_the_desktop_entry_the_metadata_the_type_and_the_flatpak(self):
        linux = ROOT / "packaging/linux"
        for suffix in (".desktop", ".metainfo.xml", ".xml"):
            self.assertTrue((linux / f"{APP_ID}{suffix}").is_file(), suffix)
        self.assertIn(f"id: {APP_ID}\n", read(f"packaging/flatpak/{APP_ID}.yml"))
        desktop = read(f"packaging/linux/{APP_ID}.desktop")
        self.assertIn(f"Icon={APP_ID}\n", desktop)
        self.assertIn(f"StartupWMClass={APP_ID}\n", desktop)
        self.assertIn("MimeType=application/x-renandaw-project;\n", desktop)
        self.assertIn(f"<id>{APP_ID}</id>", read(f"packaging/linux/{APP_ID}.metainfo.xml"))
        self.assertIn(f'<icon name="{APP_ID}"/>', read(f"packaging/linux/{APP_ID}.xml"))
        self.assertIn(f'const LINUX_APP_ID: &str = "{APP_ID}";', read("apps/renandaw/src/main.rs"))
        self.assertIn(f"id={APP_ID}\n", read("scripts/linux_packages.sh"))


class Icons(unittest.TestCase):
    def test_every_size_the_linux_packages_install_is_made(self):
        linux = read("scripts/linux_packages.sh")
        sizes = re.search(r"for size in ([0-9 ]+); do", linux).group(1).split()
        for size in sizes:
            self.assertTrue((ROOT / f"assets/brand/icons/renandaw-{size}.png").is_file(), size)

    def test_windows_has_its_icon(self):
        icon = (ROOT / "assets/brand/renandaw.ico").read_bytes()
        # An icon file: reserved 0, type 1, and the seven sizes make_icons.py writes.
        self.assertEqual(icon[:4], b"\x00\x00\x01\x00")
        self.assertEqual(int.from_bytes(icon[4:6], "little"), 7)
        self.assertIn("assets/brand/renandaw.ico", read("apps/renandaw/build.rs").replace("../../", ""))


class WindowsInstaller(unittest.TestCase):
    def test_it_installs_where_the_mode_puts_programs_and_names_no_version(self):
        script = read("packaging/windows/renandaw.iss")
        self.assertIn("DefaultDirName={autopf}\\renanDAW\n", script)
        # No version in the uninstall entry: an update from inside renanDAW would leave it stale.
        self.assertNotRegex(script, r"(?m)^AppVersion=")

    def test_it_removes_what_the_updater_leaves(self):
        script = read("packaging/windows/renandaw.iss")
        staging = re.search(r'pub const STAGING: &str = "([^"]+)";', read("crates/update/src/install.rs")).group(1)
        self.assertIn(f'Name: "{{app}}\\{staging}"', script)
        patterns = re.findall(r'(?m)^Type: files; Name: "\{app\}\\([^"]+)"', script)

        def removed(name):
            return any(fnmatch.fnmatchcase(name.lower(), p.lower()) for p in patterns)

        # Every file a Windows package holds, and the copies the updater moves aside.
        names = windows_package_files()
        self.assertIn("renandaw.exe", names)
        self.assertIn("LICENSE-signalsmith.txt", names)
        for name in names:
            self.assertTrue(removed(name), name)
            self.assertTrue(removed(name + ".old"), name + ".old")
            self.assertTrue(removed(name + ".old2"), name + ".old2")
        # A file of the person's own in the install folder stays.
        for name in ("notes.txt", "my plug-in.exe", "Todo.md", "backup.old"):
            self.assertFalse(removed(name), name)

    def test_it_asks_who_to_install_for_and_defaults_to_the_current_user(self):
        script = read("packaging/windows/renandaw.iss")
        self.assertIn("PrivilegesRequired=lowest\n", script)
        self.assertIn("PrivilegesRequiredOverridesAllowed=dialog\n", script)
        # The file type and the uninstall entry follow the mode: never a fixed root.
        self.assertNotRegex(script, r"(?m)^Root: HK(CU|LM);")

    def test_the_updater_runs_the_setup_with_switches_the_setup_knows(self):
        script = read("packaging/windows/renandaw.iss")
        source = read("crates/update/src/setup.rs")
        switches = re.search(r"pub const SWITCHES: \[&str; \d+\] = \[([^\]]+)\];", source).group(1)
        switches = re.findall(r'"([^"]+)"', switches)
        self.assertEqual(switches, ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/ALLUSERS", "/RELAUNCH=1"])
        # The setup starts renanDAW again for the parameter the updater passes, as the person.
        self.assertIn("ExpandConstant('{param:RELAUNCH|0}') = '1'", script)
        self.assertRegex(script, r'(?m)^Filename: "\{app\}\\renandaw\.exe"; Flags: nowait runasoriginaluser; Check: RelaunchAsked$')
        # The uninstaller's name is how the updater knows an installed renanDAW.
        self.assertIn('pub const UNINSTALLER: &str = "unins000.exe";', source)
        # The nightly's setup has the name the updater asks for.
        self.assertIn('format!("renandaw-nightly-{platform}-setup.exe")', read("crates/update/src/github.rs"))

    def test_the_file_type_opens_renandaw_with_the_file(self):
        script = read("packaging/windows/renandaw.iss")
        self.assertIn('ValueData: """{app}\\renandaw.exe"" ""%1"""', script)
        self.assertIn('ValueData: """{app}\\renandaw.exe"",0"', script)


def windows_package_files():
    """The files scripts/package.sh puts in a Windows package, read from the script, so a file added
    there is checked against the uninstaller without editing this list."""
    script = read("scripts/package.sh")
    programs = re.search(r"(?m)^for program in ([^;]+); do", script).group(1).split()
    copied = re.search(r"(?ms)^cp (LICENSE .*?) \"\$package/\"", script).group(1).replace("\\\n", " ")
    return sorted([p + ".exe" for p in programs] + [f.rsplit("/", 1)[-1] for f in copied.split()])


class SystemPackages(unittest.TestCase):
    def test_the_deb_and_the_flatpak_say_who_updates_them_and_the_appimage_does_not(self):
        linux = read("scripts/linux_packages.sh")
        marker = re.search(r'pub const PACKAGE_MANAGER: &str = "([^"]+)";', read("crates/update/src/install.rs")).group(1)
        self.assertIn(f'echo deb > "$deb/usr/lib/renandaw/{marker}"', linux)
        self.assertIn(f'echo Flatpak > "$flat/files/usr/lib/renandaw/{marker}"', linux)
        self.assertEqual(linux.count(f"/{marker}\""), 2)


if __name__ == "__main__":
    unittest.main()
