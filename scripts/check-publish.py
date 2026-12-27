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
CREATORS = ["youtube", "playground", "unity-spark", "roblox", "meta-horizon"]
APP_ID = "wx1234567890abcdef"


def cli_stub(channel, args):
    root = Path.cwd()
    with Path(os.environ["TEST_CALLS"]).open("a") as log:
        log.write(json.dumps([channel, *args]) + "\n")
    assert "--yes" not in args or channel in ("xiaohongshu", "taptap")
    assert not {"submit", "publish", "review"}.intersection(args)
    if channel == "roblox":
        assert not os.environ.get("OP_NOVA_ROBLOX_API_KEY")
        assert not any("sensitive" in arg for arg in args)
        assert args[0]=="--disable" and "--location" not in args
        assert args[args.index("--header")+1]=="@-"
        assert sys.stdin.read().strip()=="x-api-key: sensitive"
        endpoint="https://apis.roblox.com/assets/v1/"
        case=os.environ.get("TEST_PLACE")
        if "--request" in args:
            assert args[args.index("--request")+1]=="PATCH"
            assert endpoint+"assets/123" in args
            assert json.loads(args[args.index("--form-string")+1].removeprefix("request="))=={
                "assetId":123,"assetType":"Place","published":False}
            fmt=args[args.index("--form")+1]
            if case=="binary":
                assert fmt=="fileContent=@Place.rbxl;type=application/octet-stream"
                assert Path("Place.rbxl").read_bytes().startswith(b"<roblox!")
            else:
                assert fmt=="fileContent=@Place.rbxlx;type=application/xml"
                assert Path("Place.rbxlx").read_text()=='<roblox version="4"></roblox>'
            return {"path":"operations/../escape" if case=="bad-op" else "operations/O_123"}
        assert endpoint+"operations/O_123" in args
        if case=="pending" and not Path("marker").exists():
            Path("marker").touch()
            return {"path":"operations/O_123","done":False}
        status={"path":"operations/O_123","done":True,"secret":"sensitive",
            "response":{"path":"assets/124" if case=="wrong-place" else "assets/123",
                        "revisionId":"43","isPublished":case=="published"}}
        if case=="error":
            status["error"]={"message":"sensitive"}
        return status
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
    for name in CHANNELS+["roblox"]:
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
    assert [c["target"] for c in call("list")]==CHANNELS + CREATORS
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
    (lib/"ignored.glb").write_text("sensitive")
    for target in CREATORS:
        info=call("prepare",target=target)
        assert info["state"]=="prepared" and info["upload"]=="manual" and "receipt" not in info
        assert info["handoff"]["mode"]==info["mode"] and info["portrait"]
        assert (Path(info["kit"])/"Prompt.txt").read_text(encoding="utf-8")==info["prompt"]
        assert "Test" in info["prompt"] and "score" in info["prompt"] and "tap" in info["prompt"]
        assert "private" not in info["prompt"] and not str(root) in info["prompt"]
        assert not info["handoff"]["assets"]
        assert not info["cli"] and not info["installed"]
        assert (Path(info["kit"])/info["handoff"]["entry"]).resolve()==(Path(info["folder"])/"index.html").resolve()
        assert "private idea" not in (Path(info["kit"])/"Handoff.json").read_text(encoding="utf-8")
        call("upload",False,target=target,build=info["build"],confirm=True)
        with zipfile.ZipFile(info["path"]) as z:
            assert not z.testzip()
            assert len(z.namelist())==info["entries"]
            assert sum(i.file_size for i in z.infolist())==info["unpacked_bytes"]
            names=set(z.namelist())
            assert {"index.html","runtime.js","game.js","game.css"}<=names
            if target=="youtube":
                assert "youtube.js" in names and "Creator/Prompt.txt" not in names
                assert z.read("index.html").index(b"youtube.com/game_api/v1") < z.read("index.html").index(b"game.js")
            elif target=="meta-horizon":
                assert {"sw.js","manifest.webmanifest","icon-192.png","icon-512.png","quest.js"}<=names
                manifest=json.loads(z.read("manifest.webmanifest"))
                assert manifest["orientation"]=="portrait" and manifest["start_url"]=="./index.html"
                assert manifest["name"]=="Test" and manifest["scope"]=="./"
                for px in [192,512]:
                    png=z.read(f"icon-{px}.png")
                    assert int.from_bytes(png[16:20],"big")==int.from_bytes(png[20:24],"big")==px
            else:
                assert "Creator/Handoff.json" in names and "Creator/Prompt.txt" in names
            for file in names:
                assert not any(s in z.read(file) for s in [b"private idea",b"private brief",b"sensitive"])
        subprocess.run(["node",Path(__file__).with_name("check-mini.cjs"),info["folder"]],check=True)
    assert not logs.exists()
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

    print("All five creator bundles, manual handoffs, host files and privacy checks passed.")
    xml='An existing Place.rbxlx'
    (lib/xml).write_text('<roblox version="4"></roblox>')
    (lib/"old.rbxl").write_bytes(b"<roblox!\x89\xff\r\n\x1a\n"+bytes(32))
    (lib/"bad.rbxlx").write_text("sensitive")
    for args in [dict(place="bad.rbxlx"),dict(place="../bad.rbxlx"),dict(place=xml,appid="1x"),
                 dict(place="private.pem"),dict(place=xml,appid="0")]:
        call("prepare",False,target="roblox",**args)
    call("prepare",False,target="youtube",place=xml)
    env.pop("OP_NOVA_ROBLOX_API_KEY",None)
    first=call("prepare",target="roblox",place=xml,appid="123")
    assert not first["configured"]
    call("upload",False,target="roblox",build=first["build"],confirm=True)
    if os.name!="nt":
        env["OP_NOVA_ROBLOX_API_KEY"]="sensitive"
        for case in ["pending","binary","published","wrong-place","error","bad-op","tamper"]:
            env["TEST_PLACE"]=case
            before=logs.read_bytes()
            info=call("prepare",target="roblox",place="old.rbxl" if case=="binary" else xml,appid="123")
            assert info["mode"]=="place-save-only" and info["configured"]
            with zipfile.ZipFile(info["path"]) as z:
                assert z.namelist()==[info["name"]]
            (Path(info["folder"])/info["name"]).write_text("sensitive")
            assert logs.read_bytes()==before
            args=dict(target="roblox",build=info["build"])
            call("upload",False,**args)
            assert logs.read_bytes()==before
            if case=="tamper":
                path=Path(info["path"])
                path.write_bytes(b"t"+path.read_bytes()[1:])
            expected=case in ("pending","binary")
            reply=call("upload",expected,confirm=True,**args)
            if expected:
                assert reply["state"]=="saved" and reply["receipt"]=={
                    "placeId":"123","operationId":"O_123","revisionId":43,"isPublished":False}
            calls=logs.read_bytes()
            assert (calls==before)==(case=="tamper")
            call("upload",False,confirm=True,**args)
            assert logs.read_bytes()==calls and b"sensitive" not in calls
        print("Roblox XML/binary, unpublished revisions, polling, key handling and strict receipts passed.")
