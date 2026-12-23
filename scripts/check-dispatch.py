"""End-to-end scheduler checks. All workers are isolated local fixtures."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

if len(sys.argv)>1 and sys.argv[1]=="worker":
    data=json.load(sys.stdin)
    folder=Path(os.environ["OP_NOVA_HOME"])
    who=sys.argv[2]
    def mark(status):
        # Each process owns a separate journal. Windows append mode can lose
        # concurrent records written at the same offset in a shared file.
        with (folder/f"events-{os.getpid()}").open("a", encoding="utf-8") as sink:
            print(json.dumps([time.monotonic(),who,status,data["model"]]),file=sink,flush=True)
    mark("start")
    if who=="Malformed":
        print("not JSON")
        sys.exit(0)
    if who=="Busy":
        print('error')
        sys.exit(7)
    if who=="Changed":
        (folder/"project/game.md").write_text("外部新描述")
    if who=="Planner":
        assert "JSON" in data["brief"]
        tasks=[dict(name=n,kind=k,brief="制作"+n) for k,n in
               [("model","主角"),("image","背景"),("battle","技能"),("battle","首领")]]
        result=dict(title="fixture",pitch="守住车站",tasks=tasks)
    elif data["kind"]=="model":
        time.sleep(.36)
        result=dict(name="小飞船",parts=[dict(id="ship",kind="sphere")])
    elif data["kind"]=="image":
        time.sleep(.36)
        dest=Path(data["output_dir"])/"image.png"
        shutil.copyfile(Path(__file__).resolve().parents[1]/"assets/nova-mark-64.png",dest)
        result=dict(file="image.png")
    elif data["kind"]=="battle":
        assert "小飞船.op" in data["brief"] and "首领" in data["brief"] and "技能" in data["brief"]
        result=json.loads((folder/"rules.json").read_text())
        result["model"]="小飞船.op"
    else:
        result=dict(text="润色完成")
    mark("end")
    print(json.dumps(result))
    sys.exit(0)
binary=Path(sys.argv[1] if len(sys.argv)>1 else "target/release/op-nova").resolve()
with tempfile.TemporaryDirectory() as wd:
    base=Path(wd)
    env=dict(os.environ,OP_NOVA_HOME=wd)
    command=[str(binary),"--project",str(base/"project")]
    def call(name,fail=False,**args):
        p=subprocess.run([*command,name,json.dumps(args)],capture_output=True,text=True,env=env,timeout=20)
        if fail:
            assert p.returncode!=0,p.stdout
            return p.stderr
        assert p.returncode==0,p.stderr
        return json.loads(p.stdout)
    def configure(kind,priority,auto=False,**opts):
        return call("schedule",op="configure",kind=kind,rule=dict(auto=auto,priority=[
            dict(provider=n,model=m) for n,m in priority]),**opts)
    def events():
        return sorted(json.loads(row) for file in base.glob("events-*") for row in file.read_text().splitlines())
    mapping={"Planner":"text","Pencil":"model","Art":"image","Rules":"battle","Busy":"model",
             "Malformed":"model","Off":"model","Changed":"model","Polish":"text","Backup":"model"}
    tools=[dict(name=n,kind=k,command=sys.executable,args=[str(Path(__file__).resolve()),"worker",n],
                models=["first","second"]) for n,k in mapping.items()]
    tools.append(dict(name="Missing",kind="model",command=str(base/"unavailable")))
    (base/"tools.json").write_text(json.dumps(tools))
    (base/"settings.json").write_text(json.dumps(dict(provider=["Planner","Codex","Codex"],
                                                  model=["first","",""])))
    preview=call("schedule")
    assert preview["routes"]["plan"]["candidates"][0]["model"]=="first"
    assert preview["settings"]["rules"][2]["priority"]==[]
    configure("text",[("Polish","first")])
    configure("plan",[("Planner","first")])
    configure("battle",[("Rules","second")])
    configure("image",[("Art","first")])
    configure("model",[("Missing",""),("Off",""),("Malformed","first"),("Busy","first"),("Pencil","second")],
              disabled=["Off"],retry=True,workers=2)
    route=call("schedule")["routes"]["model"]
    assert route["skipped"]==[["Missing","未安装"],["Off","已停用"]]
    assert [t["provider"] for t in route["candidates"]]==["Malformed","Busy","Pencil"]
    call("game",op="save",brief="test-project-brief",dimension="3D")
    data=call("game",op="plan")
    assert data["provider"]=="Planner" and "plan" in data
    assert call("generate",kind="text",prompt="start")["provider"]=="Polish"
    (base/"rules.json").write_text(json.dumps(call("battle")["script"]))
    before=events()
    preview=call("schedule",op="queue")
    assert len(preview["jobs"])==3 and preview["jobs"][-1]["ids"]==[2,3]
    assert events()==before and not (base/"project/battle.draft.json").exists()
    result=call("schedule",op="batch")
    assert result["completed"]==3,result
    log=events()
    assert [who for _,who,status,_ in log if status=="start" and mapping[who]=="model"]==["Malformed","Busy","Pencil"]
    assert all(who not in ["Off","Missing"] for _,who,_,_ in log)
    stamps={(n,s):t for t,n,s,m in log}
    assert stamps["Pencil","start"]<stamps["Art","end"]
    assert stamps["Art","start"]<stamps["Pencil","end"]
    assert stamps["Rules","start"]>max(stamps["Pencil","end"],stamps["Art","end"])
    assert call("battle")["script"]["model"]=="小飞船.op" and not call("battle")["applied"]
    records=call("schedule",op="history")["history"]
    assert not "test-project-brief" in json.dumps(records)
    assert [t["target"]["provider"] for t in next(r for r in records if r["kind"]==2)["attempts"]]==["Malformed","Busy","Pencil"]
    print("OK: ordered failover, distinct models, batch selection, parallel workers, shared draft, privacy")
    assert len(call("schedule",op="queue",indices=[1])["jobs"])==1
    call("schedule",op="batch",indices=[],fail=True)
    call("schedule",op="configure",retry=False)
    assert len(call("schedule")["routes"]["model"]["candidates"])==1
    before=events()
    call("generate",kind="model",prompt="bad",fail=True)
    assert len(events())==len(before)+1
    configure("model",[("Off","first")],retry=True)
    before=events()
    call("generate",kind="model",prompt="no provider",fail=True)
    assert before==events()
    configure("image",[("Google Flow","")])
    assert call("generate",kind="image",prompt="manual")["manual"]
    assert not call("schedule",reference_image=True)["routes"]["image"]["candidates"]
    configure("model",[("Changed","first"),("Backup","second")])
    call("generate",kind="model",prompt="race",fail=True)
    assert not any(r[1]=="Backup" for r in events())
    assert len(list((base/"project").glob("*.op")))==1
    print("OK: no-retry, disabled-only route, no silent web calls, reference support and concurrent edit guard")
