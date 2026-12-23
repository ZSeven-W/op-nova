"""Render a fresh OP Nova demo with the editor's own frame renderer and FFmpeg."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--binary", type=Path, default=Path("target/release/op-nova" + (".exe" if sys.platform == "win32" else "")))
parser.add_argument("--output", type=Path, default=Path("OP-Nova.mp4"))
parser.add_argument("--dimension", choices=("2D", "3D"), default="3D")
parser.add_argument("--demo", choices=("survival","orbital"),default="survival")
args = parser.parse_args()
binary = args.binary.resolve(strict=True)
ffmpeg = shutil.which("ffmpeg")
if not ffmpeg:
    parser.error("Install FFmpeg first")
if args.output.exists():
    parser.error("Choose a new output file")
args.output.parent.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(dir=args.output.parent) as tmp:
    command=[binary,"--project",tmp,"survival-frames"]
    if args.demo == "orbital":
        info = json.loads(subprocess.check_output([binary,"--project",tmp,"demo",args.dimension]))
        command=[binary,"--project",info["project"],"demo-frames"]
    movie = Path(tmp) / "demo.mp4"
    with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=sys.stderr) as editor:
        try:
            subprocess.run([ffmpeg,"-hide_banner","-loglevel","error","-f","rawvideo","-pixel_format","rgba",
                            "-video_size","1920x1080","-framerate","30","-i","pipe:0","-an","-c:v","libx264",
                            "-pix_fmt","yuv420p","-preset","fast","-crf","15","-movflags","+faststart",movie],
                           stdin=editor.stdout, check=True)
        finally:
            editor.stdout.close()
        if editor.wait():
            sys.exit("The editor stopped before completing the replay")
    with movie.open("rb") as data, args.output.open("xb") as output:
        shutil.copyfileobj(data,output)
print(args.output.resolve())
