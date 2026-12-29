"""Exercise the CLI, MCP server and planner dispatch using an offline worker."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile


def worker():
    data = json.load(sys.stdin)
    root = Path(os.environ["OP_NOVA_HOME"])
    assert data["kind"] == "text" and data["model"] == "tiny"
    assert data["reference"] is None and data["references"] == []
    assert not list(Path(data["output_dir"]).glob("visual-*"))
    payload = json.loads(data["brief"].splitlines()[-1])
    assert set(payload) == {"program", "instruction", "bound_roles", "language"}
    assert payload["instruction"] == data["prompt"]
    assert "hero" in payload["bound_roles"] and payload["language"] == "English"
    for text in ["private-brief", "private-frame", ".glb", ".png"]:
        assert text not in data["brief"]
    assert "timer = 6," in payload["program"]["code"]
    with (root / "invocations").open("a", encoding="utf-8") as log:
        print(data["prompt"], file=log)
    if data["prompt"] == "race":
        # A second client saves a newer edit while the first is waiting for AI.
        args = json.loads((root / "concurrent.json").read_text())
        subprocess.run(args, check=True, stdout=subprocess.DEVNULL, timeout=15)
    edit = "timer = 8," if data["prompt"] != "broken" else "timer = ,"
    print(json.dumps({
        "summary": "private-review",
        "values": {"goal": 4},
        "edits": [
            {"before": "timer = 6,", "after": edit},
            {"before": "timer = 6;", "after": "timer = 8;"},
            {"before": "(tau * timer) / 6", "after": "(tau * timer) / 8"},
        ],
    }))


def check(binary, root):
    env = dict(os.environ, OP_NOVA_HOME=str(root), OP_NOVA_LANG="en")
    command = [str(binary), "--project", str(root / "studio")]

    def call(tool, **kw):
        raw = subprocess.check_output([*command, tool, json.dumps(kw)], env=env, timeout=30)
        return json.loads(raw)

    def mcp(fail=False, **args):
        messages = [
            {"id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}},
            {"method": "notifications/initialized"},
            {"id": 2, "method": "tools/call", "params": {
                "name": "game", "arguments": {"op": "draft", **args},
            }},
        ]
        lines = "".join(json.dumps({"jsonrpc": "2.0", **m}) + "\n" for m in messages)
        reply = subprocess.check_output([*command, "mcp"], env=env, input=lines.encode(), timeout=30)
        result = json.loads(reply.splitlines()[-1])["result"]
        assert bool(result.get("isError")) == fail, result
        return result.get("structuredContent", result["content"][0]["text"])

    project = Path(call("game", op="starter", idea=2, dimension="3D")["project"])
    command[-1] = str(project)
    # References should stay private in an edit even when the planner supports them.
    plan = project / "plan.json"
    doc = json.loads(plan.read_bytes())
    doc.update(source="private-brief", references=["123"])
    plan.write_text(json.dumps(doc))
    (project / "game.md").write_text(doc["source"])
    refs = project / ".forge" / "references"
    (refs / "123").mkdir(parents=True)
    (refs / "list.json").write_text(json.dumps([
        {"name": "private-frame", "id": "123", "video": False, "frames": 1}
    ]))
    (refs / "123" / "0.jpg").write_bytes((project / doc["art"]["background"]).read_bytes())
    original = plan.read_bytes()
    (root / "tools.json").write_text(json.dumps([{
        "name": "Editor", "kind": "text", "command": sys.executable,
        "args": [str(Path(__file__).resolve()), "worker"], "models": ["tiny"],
    }]))
    call("schedule", op="configure", kind="plan", retry=False,
         rule={"auto": False, "priority": [{"provider": "Editor", "model": "tiny"}]})
    start = call("game", op="draft", action="start")
    assert start == mcp(action="status") and not (root / "invocations").exists()
    revision = start["revision"]
    mcp(True, action="revise", revision=revision, prompt="broken")
    assert start == mcp(action="status")
    edit = {"op": "draft", "action": "edit", "revision": revision, "values": {"speed": 9}}
    (root / "concurrent.json").write_text(json.dumps([*command, "game", json.dumps(edit)]))
    mcp(True, action="revise", revision=revision, prompt="race")
    current = mcp(action="status")
    assert current["program"]["parameters"][0]["value"] == 9
    assert current["program"]["code"] == start["program"]["code"]
    mcp(True, action="revise", revision=revision, prompt="stale")
    revised = mcp(action="revise", revision=current["revision"], prompt="private-request")
    assert revised["provider"] == "Editor" and revised["model"] == "tiny"
    assert revised["program"]["parameters"][0]["value"] == 9
    assert revised["program"]["parameters"][1]["value"] == 4
    assert revised["program"]["code"].count("timer = 8") == 2
    assert (root / "invocations").read_text().splitlines() == ["broken", "race", "private-request"]
    assert "private-" not in json.dumps(call("schedule", op="history"))
    build = mcp(action="export", revision=revised["revision"])
    assert build["edition"] == "draft"
    with zipfile.ZipFile(build["path"]) as archive:
        assert archive.testzip() is None
        assert set(archive.namelist()) == {"index.html", "game.css", "runtime.js", "game.js", "asset0.jpg"}
        data = archive.read("game.js")
        assert b"private-" not in data and b"timer = 8" in data
    assert plan.read_bytes() == original
    mcp(True, action="discard", revision=revision)
    assert mcp(action="accept", revision=revised["revision"])["state"] == "accepted"
    assert mcp(action="status") == {"state": "none"}
    assert json.loads(plan.read_bytes())["plan"]["game"]["code"] == revised["program"]["code"]
    print("Draft CLI, MCP, local planner, concurrent saves, privacy, Web export and acceptance OK")


if __name__ == "__main__":
    if sys.argv[1:2] == ["worker"]:
        worker()
    else:
        with tempfile.TemporaryDirectory() as work:
            check(Path(sys.argv[1] if len(sys.argv) > 1 else "target/release/op-nova").resolve(), Path(work))
