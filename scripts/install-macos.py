"""将已构建的 pet 应用验证后替换到 /Applications，保留旧版并在替换失败时回滚。"""
from pathlib import Path
import datetime
import os
import plistlib
import shutil
import signal
import subprocess
import tempfile
import time

project = Path(__file__).resolve().parent.parent
source = project / "src-tauri/target/release/bundle/macos/pet.app"
destination = Path("/Applications/pet.app")
if not source.is_dir():
    raise SystemExit("找不到 pet.app，请先完成 Tauri 构建。")

def bundle_id(path):
    with (path / "Contents/Info.plist").open("rb") as file:
        return plistlib.load(file).get("CFBundleIdentifier")

if bundle_id(source) != "com.pet.rust":
    raise SystemExit("待安装应用标识不正确，停止安装。")
if destination.exists() and bundle_id(destination) != "com.pet.rust":
    raise SystemExit("/Applications/pet.app 是其他应用，停止替换以避免覆盖。")

with tempfile.TemporaryDirectory(prefix=".pet-install-", dir="/Applications") as directory:
    staged = Path(directory) / "pet.app"
    previous = Path(directory) / "previous.app"
    subprocess.run(["ditto", str(source), str(staged)], check=True)
    subprocess.run(["codesign", "--force", "--deep", "--sign", "-", str(staged)], check=True)
    subprocess.run(["codesign", "--verify", "--deep", "--strict", str(staged)], check=True)
    # 仅停止此安装路径的 pet 进程，不影响其他应用。
    listing = subprocess.check_output(["ps", "-axo", "pid=,comm="], text=True)
    stopped = []
    for line in listing.splitlines():
        parts = line.strip().split(None, 1)
        if len(parts) == 2 and parts[1] == str(destination / "Contents/MacOS/pet"):
            pid = int(parts[0])
            os.kill(pid, signal.SIGTERM)
            stopped.append(pid)
    for _ in range(50):
        alive = []
        for pid in stopped:
            try:
                os.kill(pid, 0)
                alive.append(pid)
            except ProcessLookupError:
                pass
        if not alive:
            break
        time.sleep(0.1)
    else:
        raise SystemExit("旧 pet 进程未退出，已保留旧应用。请退出后重新运行安装。")
    had_previous = destination.exists()
    if had_previous:
        destination.rename(previous)
    try:
        staged.rename(destination)
    except BaseException:
        if had_previous:
            previous.rename(destination)
            subprocess.run(["open", str(destination)], check=False)
        raise
    if had_previous:
        backups = project / ".installed-backups"
        backups.mkdir(exist_ok=True)
        stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S-%f")
        try:
            shutil.move(str(previous), str(backups / f"pet-{stamp}.app"))
        except BaseException:
            # 备份失败也恢复旧版，避免临时目录清理时删除唯一旧版本。
            shutil.rmtree(destination)
            previous.rename(destination)
            subprocess.run(["open", str(destination)], check=False)
            raise
subprocess.run(["open", str(destination)], check=True)
print(f"已安装并启动：{destination}")
