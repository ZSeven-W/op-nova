"""Build a pair of projects via the actual CLI and verify the solver, ZIPs and target manifests."""
import argparse
import json
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path

parser=argparse.ArgumentParser()
parser.add_argument("--binary",type=Path,default=Path("target/release/op-nova"))
parser.add_argument("--output",type=Path,default=Path("out/dist"))
parser.add_argument("--gallery",action="store_true")
args=parser.parse_args()
dest=args.output.resolve()
dest.mkdir(exist_ok=True,parents=True)
binary=args.binary.resolve()
source=Path(__file__).resolve().parents[1]/"examples/orbital-defense"
with tempfile.TemporaryDirectory() as tmp:
    for mode in ["3D","2D"]+(["Gallery"] if args.gallery else []):
        project=Path(tmp)/mode
        def call(operation,params):
            result=subprocess.check_output([binary,"--project",project,operation,json.dumps(params)],timeout=240)
            return json.loads(result)
        if mode=="Gallery":
            call("init",{})
        else:
            reply=json.loads(subprocess.check_output([binary,"--project",project,"demo",mode],timeout=60))
            project=Path(reply["project"])
            moves=json.loads((source/"solution.json").read_text())["solution"]
            final=call("battle",dict(op="simulate",actions=moves))
            assert final["outcome"]==1 and final["state"]["hp"]==33,final
        for platform,extension in [("web","Web.zip"),("wechat","WeChat.zip"),("windows","Windows-x64.exe")]:
            info=call("package",dict(target=platform,name="轨道防线" if mode!="Gallery" else "素材浏览"))
            artifact=dest/f"Orbital-Defense-{mode}-{extension}"
            shutil.copyfile(info["path"],artifact)
            assert info["battle"]==(mode!="Gallery")
            if platform=="windows":
                with artifact.open("rb") as f:
                    assert f.read(2)==b"MZ"
                    f.seek(-8,2)
                    assert f.read()==b"OPFORGE1"
            else:
                with zipfile.ZipFile(artifact) as z:
                    assert not z.testzip()
                    assert {"project.js","runtime.js"}.issubset(z.namelist())
                    if platform=="wechat":
                        assert json.loads(z.read("project.config.json"))["compileType"]=="miniprogram"
                        assert "pages/play/play.wxml" in z.namelist()
                        assert sum(f.file_size for f in z.infolist())<2*1024*1024
                    else:
                        assert "index.html" in z.namelist()
            print(artifact.name,artifact.stat().st_size,flush=True)
