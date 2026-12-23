"""Run the packaged Linux editor, then launch offline Linux exports under a display."""
from pathlib import Path
import json
import os
import subprocess
import tempfile
import zipfile

with tempfile.TemporaryDirectory() as tmp:
    base = Path(tmp)
    os.environ["OP_NOVA_HOME"] = str(base / "settings")
    stage = Path("out/linux")
    subprocess.run(["tar","-xzf", next(stage.glob("OP-Nova-*.tar.gz")), "-C", base], check=True)
    exe = base / "op-nova/op-nova"
    for script in ["integration.py", "check-dispatch.py"]:
        subprocess.run(["python3", "scripts/" + script, exe], check=True, timeout=150)
    for mode in ["2D","3D","Gallery"]:
        project = base / ("轨道防线 " + mode)
        def call(*args):
            return subprocess.check_output([exe, "--project", project, *args],timeout=120)
        if mode == "Gallery":
            call("init")
        else:
            project=Path(json.loads(call("demo",mode))["project"])
            call("gui", "--smoke-test")
            call("capture", stage / f"editor-{mode}.png", "3", "small")
        if mode == "3D":
            call("survival", "--auto", "--smoke-test")
            game=json.loads(call("survival-export"))["path"]
            subprocess.run(["unzip","-qo",game,"-d",base / "standalone"],check=True)
            subprocess.run([base / "standalone/NovaSurvivor","--smoke-test"],check=True,timeout=90)
        build = json.loads(call("package",'{"target":"linux"}'))
        assert build["target"] == "linux" and build["battle"] == (mode != "Gallery")
        with zipfile.ZipFile(build["path"]) as z:
            assert z.namelist() == ["Game"] and z.getinfo("Game").external_attr >> 16 & 0o111
        subprocess.run(["unzip","-qo",build["path"],"-d",project],check=True)
        subprocess.run([project / "Game","--self-test"],check=True,timeout=30)
        print("Linux player OK",mode,flush=True)
