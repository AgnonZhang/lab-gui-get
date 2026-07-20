import os
import shutil
import stat
import sys
from pathlib import Path
from platform import system
from subprocess import CalledProcessError, run

project_dir = Path(".")
assets_dir = project_dir / "assets"
main_py = project_dir / "main.py"
icon_file = assets_dir / ("duck.ico" if system() == "Windows" else "duck.png")

def _remove_readonly(func, path, _):
    """onerror handler: clear read-only flag then retry."""
    os.chmod(path, stat.S_IWRITE)
    func(path)

for dir_to_remove in ["dist", "build"]:
    dir_path = project_dir / dir_to_remove
    if dir_path.exists():
        try:
            shutil.rmtree(dir_path, onerror=_remove_readonly)
        except PermissionError as e:
            print(f"Warning: could not fully remove '{dir_path}' ({e}).")
            print("Please close any running DuckTrack process and try again.")
            sys.exit(1)

pyinstaller_cmd = [
    "pyinstaller", "--onefile", "--windowed",
    f"--add-data={assets_dir}{';' if system() == 'Windows' else ':'}{assets_dir}",
    "--collect-submodules=ducktrack",
    "--hidden-import=ducktrack.recorder",
    "--hidden-import=ducktrack.playback",
    "--hidden-import=ducktrack.capture_client",
    "--hidden-import=ducktrack.metadata",
    "--hidden-import=ducktrack.keycomb",
    "--hidden-import=ducktrack.util",
    f"--name=DuckTrack", f"--icon={icon_file}", str(main_py)
]

try:
    run(pyinstaller_cmd, check=True)
except CalledProcessError as e:
    print("An error occurred while running PyInstaller:", e)
    sys.exit(1)
