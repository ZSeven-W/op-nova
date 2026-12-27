"""Build the public playtest site from an explicit set of reviewed Web exports."""

import json
from pathlib import Path
import re
import shutil
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "site"
OUTPUT = ROOT / "out" / "pages"
GAMES = [f"{title}-{dim}D" for title in ("guard", "mail", "sonar", "tram") for dim in (2, 3)]
FILES = {"index.html", "game.js", "game.css", "runtime.js"}
UNSAFE = re.compile(rb"/Users/|/private/var/|seetacloud\.com|OP_NOVA_ROBLOX_API_KEY|BEGIN [A-Z ]*PRIVATE KEY|file:/{2}",re.I)


def write(path, data):
    if path.suffix in {".html", ".js", ".css", ".json", ".csv"} and UNSAFE.search(data):
        raise ValueError(f"Private data found in {path.name}")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def asset(name):
    src = SITE / name
    if not src.is_file() or src.is_symlink() or not src.resolve().is_relative_to(SITE):
        raise ValueError(name)
    return src.read_bytes()


def player(name, dst):
    with ZipFile(SITE / "exports" / f"{name}.zip") as z:
        if not FILES.issubset(z.namelist()) or len(z.namelist()) != len(set(z.namelist())):
            raise ValueError(f"Incomplete game {name}")
        if sum(i.file_size for i in z.infolist()) > 16*1024*1024:
            raise ValueError(name)
        for file in z.namelist():
            if file not in FILES and not re.fullmatch(r"asset[0-9]+\.(?:png|jpg|jpeg)",file):
                raise ValueError(f"Unexpected payload {file}")
            data = z.read(file)
            if file == "index.html":
                title = "莲光锦游" if name == "koi" else "OP Nova"
                text = data.decode("utf8").replace("<title>OP Nova</title>",f"<title>{title}</title>")
                text = text.replace("</head>",'<link rel="icon" href="' + ("../" if name=="koi" else "../../") + 'images/nova.png" /></head>')
                if name == "koi":
                    text = text.replace("</head>",'<link rel="stylesheet" href="koi.css" /><meta property="og:title" content="莲光锦游 · OP Nova"><meta property="og:image" content="https://zseven-w.github.io/op-nova/images/koi.webp"><meta name="description" content="用鼠标、方向键或触屏操控锦鲤，在日落前收集 24 颗发光的莲子。"></head>')
                    text = text.replace("<main>",'''<header>
        <a href="../"><img src="../images/nova.png" alt="" />OP Nova<span class="name">莲光锦游</span></a>
        <nav aria-label="操作">
          <a href="../">更多试玩</a>
          <button id="restart">重来</button>
          <button id="fullscreen">全屏</button>
          <button id="toggle" aria-pressed="false">暂停</button>
        </nav>
      </header>
      <main>
        <div id="hint"><strong>莲光锦游</strong>日落前收集 24 颗莲子，避开红色刺菱</div>
        <div class="pad" aria-label="触屏操作">
          <div id="stick" role="group" aria-label="拖动控制方向">
            <svg viewBox="0 0 100 100" aria-hidden="true"><path d="M46 13L50 9L54 13M46 87L50 91L54 87M13 46L9 50L13 54M87 46L91 50L87 54"/></svg>
            <div id="knob"></div>
          </div>
          <button id="dash">摆尾<small>冲刺</small></button>
        </div>''')
                    text = text.replace("</main>", '''<button id="resume"><span>继续游戏</span></button>
      </main>
      <script src="koi.js"></script>''')
                    for extra in ["koi.js","koi.css"]:
                        write(dst / extra,asset(extra))
                data = text.encode("utf8")
            write(dst / file, data)


def main():
    if OUTPUT.is_symlink() or OUTPUT.parent.is_symlink():
        raise ValueError("Unexpected symlink")
    if OUTPUT.exists():
        if not (OUTPUT / ".nojekyll").exists():
            raise ValueError("Refusing to replace an unknown output directory")
        shutil.rmtree(OUTPUT)
    write(OUTPUT / ".nojekyll",b"")
    write(OUTPUT / "images/koi.webp",asset("images/koi.webp"))
    write(OUTPUT / "images/nova.png",(ROOT / "assets/nova-mark-64.png").read_bytes())
    for name in ["index.html","app.js","style.css","data/frames.js","data/legacy.js","history/index.html"]:
        write(OUTPUT / name,asset(name))
    # Only columns from the measurements are public, never shell logs or machine paths.
    with ZipFile(SITE / "data/frames.zip") as raw:
        required = {"metrics.json","README.txt"} | {f"run-{i}/{s}" for i in range(1,5) for s in ("process.json","frames.csv")}
        if set(raw.namelist()) != required or len(raw.namelist()) != len(required):
            raise ValueError("Unexpected benchmark attachments")
        for item in raw.infolist():
            if item.file_size>1024*1024 or UNSAFE.search(raw.read(item)):
                raise ValueError("Unexpected data in metrics")
        if json.loads(raw.read("metrics.json"))["art"]["ALL"]["samples"] != 8640:
            raise ValueError("Measurement data does not match the report")
    write(OUTPUT / "data/frames.zip",asset("data/frames.zip"))
    for name in GAMES:
        player(name,OUTPUT / "games" / name)
        for prefix in ("","early-"):
            path=f"images/{prefix}{name}.webp"
            write(OUTPUT / path,asset(path))
    player("koi",OUTPUT / "koi")
    print("Built eight demo exports, Lotus Koi and benchmark history in out/pages.")


if __name__=="__main__":
    main()
