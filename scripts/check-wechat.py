"""Offline WXML / WXSS compilation only. Does not launch the IDE or require a WeChat account."""
import os
from pathlib import Path
import subprocess
import sys
root=Path(sys.argv[1] if len(sys.argv)>1 else "out/platforms/expanded").resolve()
tools=Path(os.environ.get("WECHAT_COMPILERS",
    "/Applications/wechatwebdevtools.app/Contents/Resources/app.asar.unpacked/node_modules/wcc-exec"))
for dim in ("2D","3D","Gallery"):
    project=root/f"Orbital-Defense-{dim}-WeChat"
    for compiler,ext in (("wcc","wxml"),("wcsc","wxss")):
        result=subprocess.run([tools/compiler,f"./pages/play/play.{ext}"],cwd=project,
                              check=True,capture_output=True,timeout=45)
        assert result.stdout, f"{compiler} produced no output"
        print(dim,compiler,"OK")
