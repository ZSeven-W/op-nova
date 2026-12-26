"""Exercise packaged games and CLI boundaries with isolated, local stand-ins.

No vendor tools, platform accounts, network, or real project directories.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

CHANNELS = ["douyin", "xiaohongshu", "wxgame", "btoy", "taptap"]
APP_ID = "wx1234567890abcdef"


def cli_stub(channel, args):
    root = Path.cwd()
    with Path(os.environ["TEST_CALLS"]).open("a") as log:
        log.write(json.dumps([channel, *args]) + "\n")
    assert "--yes" not in args or channel in ("xiaohongshu", "taptap")
    assert not {"submit", "publish", "review"}.intersection(args)
    if os.getenv("TEST_BROKEN"):
        return {"ok": False, "token": "sensitive", "data": {"fileId": "false-positive"}}
    if channel in ("wxgame", "douyin"):
        assert not (root/"game/private.pem").exists()
        assert (root/"game/game.js").exists() or (root/"game/core.js").exists()
    if channel == "wxgame":
        assert args[:5] == ["upload", "--project", "game", "--version", "1.2.3"]
        assert json.loads((root/"game/project.config.json").read_text())["appid"] == APP_ID
        Path(args[args.index("--info-output")+1]).write_text('{"size": 321}')
        return {}
    if channel == "douyin":
        if args[0] == "template":
            (root/"template").mkdir()
            (root/"template/douyin-interact-bridge-sdk.js").write_text("// offline SDK fixture")
        else:
            assert args[0] in ("check", "upload") and args[1]=="game"
            assert (root/"game/openplay.json").exists()
            for file in ["runtime.js", "core.js", "main.js", "scenes/feed.js", "scenes/detail.js"]:
                subprocess.run(["node", "--input-type=module", "--check"],
                               input=(root/"game"/file).read_bytes(), check=True)
        return {"ok": True, "task_id": "fixture", "token": "sensitive"}
    assert hashlib.sha256((root/(channel+".zip")).read_bytes()).hexdigest() == os.environ["TEST_DIGEST"]
    if channel == "btoy":
        assert args[:2]==["create","btoy.zip"] and "--json" in args
        return {"preview_url": "https://www.bilibili.com/toy/fixture/", "token":"sensitive"}
    assert ("--dry-run" in args) != ("--yes" in args)
    if channel == "taptap":
        assert args[:8]==["upload-h5-package","taptap.zip","--dev-id","2","--app-id","1","--screen-orientation","1"]
        if "--dry-run" in args:
            return {"ok": True, "dry_run": True}
        return {"ok": True, "data": {"versionId": 9001}}
    assert args[:5]==["upload","--file","xiaohongshu.zip","--type","pkg"]
    if "--dry-run" in args:
        return {"ok": True, "data": {"dryRun": True}}
    return {"ok": True, "data": {"fileId": "fixture","token":"sensitive"}}


if sys.argv[1] == "--stub":
    print(json.dumps(cli_stub(sys.argv[2], sys.argv[3:])))
    sys.exit(0)

binary=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as temp:
    root=Path(temp)
    lib=root/"game with spaces"
    lib.mkdir()
    logs=root/"cli-calls.jsonl"
    env=dict(os.environ, OP_NOVA_HOME=str(root/"settings"), TEST_CALLS=str(logs))
    for name in CHANNELS:
        # Override discovery even on a machine with a logged-in CLI.
        tool=root/name
        if os.name != "nt":
            import shlex
            tool.write_text("#!/bin/sh\nexec "+shlex.join([sys.executable,str(Path(__file__).resolve()),"--stub",name])+' "$@"\n')
            tool.chmod(0o700)
        env["OP_NOVA_"+name.upper()+"_CLI"]=str(tool)
    def call(op, success=True, **params):
        proc=subprocess.run([binary,"--project",lib,"publish",json.dumps(dict(op=op,**params))],
                            capture_output=True,timeout=30,env=env)
        assert (proc.returncode==0)==success, (op,proc.stdout,proc.stderr)
        assert b"sensitive" not in proc.stdout+proc.stderr
        return json.loads(proc.stdout) if success else None
    assert [c["target"] for c in call("list")]==CHANNELS
    call("prepare",False,target="../other")
    call("prepare",False,target="wxgame",appid="invalid")
    call("upload",False,target="btoy",confirm=True,build="btoy-../escape")
    call("prepare",False,target="btoy")
    game=dict(kind="script",portrait=True,goal="test",controls="tap",systems=["score"],
              code="function frame(dt,i,g){g.rect(0,0,720,1280,'#101520');g.text('ready',360,500);if(i.click)g.finish(true,'clicked')}")
    plan=dict(game=game,title="Test",pitch="",tasks=[dict(kind="image",name="hero",role="hero",brief="private brief")])
    (lib/"game.md").write_text("private idea")
    (lib/"plan.json").write_text(json.dumps(dict(source="private idea",dimension="2D",plan=plan)))
    (lib/"private.pem").write_text("sensitive")
    for target in CHANNELS:
        opts={"taptap":dict(appid="1",dev_id="2"),"wxgame":dict(appid=APP_ID,version="1.2.3")}.get(target,{})
        info=call("prepare",target=target,**opts)
        assert info["state"]=="prepared" and info["portrait"]
        with zipfile.ZipFile(info["path"]) as z:
            assert not z.testzip()
            names=set(z.namelist())
            if target=="wxgame":
                assert names=={"project.config.json","game.js","runtime.js","game.json"}
                assert json.loads(z.read("project.config.json"))["compileType"]=="game"
            else:
                prefix="game/" if target=="taptap" else ""
                assert names=={prefix+f for f in ("index.html","game.css","game.js","runtime.js")}
            for file in names:
                assert not any(s in z.read(file) for s in [b"private idea",b"private brief",b"sensitive"])
        subprocess.run(["node",Path(__file__).with_name("check-mini.cjs"),info["folder"]],check=True)
        if os.name=="nt":
            continue
        args=dict(target=target,build=info["build"])
        before=logs.read_bytes() if logs.exists() else b""
        call("upload",False,**args)
        call("upload",False,**args,confirm="true")
        assert not logs.exists() or logs.read_bytes()==before
        (Path(info["folder"])/"private.pem").write_text("sensitive")
        env["TEST_DIGEST"]=info["sha256"]
        done=call("upload",confirm=True,**args)
        assert done["state"]==("preview" if target=="btoy" else "uploaded")
        assert done["receipt"]
        call("upload",False,confirm=True,**args)
        for broken in [True,False]:
            fresh=call("prepare",target=target,**opts)
            if broken:
                env["TEST_BROKEN"]="1"
            else:
                env.pop("TEST_BROKEN",None)
                p=Path(fresh["path"])
                p.write_bytes(b"X"+p.read_bytes()[1:])
            before=logs.read_bytes()
            call("upload",False,confirm=True,target=target,build=fresh["build"])
            assert (logs.read_bytes()!=before)==broken
    print("Five package formats, offline tap/restart, inventory and validation passed.")
    if os.name!="nt":
        assert len(logs.read_text().splitlines())==14
        print("Five mock uploads, preflights, confirmation, error handling and tamper checks passed.")
