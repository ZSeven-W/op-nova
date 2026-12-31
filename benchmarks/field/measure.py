"""Local macOS runner. Uses real Metal readback with isolated homes and fixed inputs."""
import argparse
import csv
import ctypes as ct
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

HERE = Path(__file__).resolve().parent
TEST = "ui::program_ui::field_bench::moving_field"

class Usage(ct.Structure):
    _fields_ = [("uuid", ct.c_ubyte * 16)] + [
        (name, ct.c_uint64) for name in "user system wakeups idle pageins wired rss footprint birth death".split()
    ]

assert ct.sizeof(Usage) == 96  # macOS struct rusage_info_v0, including both time fields
lib = ct.CDLL("/usr/lib/libproc.dylib")
def sample(pid):
    x = Usage()
    if lib.proc_pid_rusage(pid, 0, ct.byref(x)):
        return None
    return (time.time_ns() // 1000, int(x.user+x.system), x.rss, x.footprint)

def clock_rate():
    a = sample(os.getpid())
    start = time.process_time()
    while time.process_time()-start < .1:
        pass
    b = sample(os.getpid())
    rate = (b[1]-a[1])/(time.process_time()-start)
    unit = min((1e9,24e6),key=lambda v:abs(rate/v-1))
    assert abs(rate/unit-1)<.03, rate
    return unit

def rgb(file):
    return subprocess.check_output(["ffmpeg","-nostdin","-v","error","-i",file,"-pix_fmt","rgb24","-f","rawvideo","-"])

def run(args, name, exe, n, hz):
    base = args.output / f"{name}-{n}"
    env = dict(os.environ, NOVA_BENCH_FRAMES=str(args.frames), NOVA_BENCH_OUT=str(base),
               HOME=str(args.output/"home"),OP_NOVA_HOME=str(args.output/"home"))
    if name=="godot":
        cmd = [exe, "--path",args.output/"godot","--rendering-driver","metal","--fixed-fps","60",
               "--disable-vsync","--audio-driver","Dummy","--position","64,88","--resolution","640x360",
               "--script","res://field.gd"]
    else:
        cmd = [exe,"--ignored","--exact",TEST,"--nocapture"]
    stats=[]
    with base.with_suffix(".log").open("wb") as log:
        with subprocess.Popen(cmd,env=env,stdout=log,stderr=subprocess.STDOUT) as proc:
            deadline=time.monotonic()+120
            while proc.poll() is None:
                if time.monotonic()>deadline:
                    proc.kill()
                    raise RuntimeError(f"timeout: {base}")
                x=sample(proc.pid)
                if x: stats.append(x)
                time.sleep(.01)
            assert proc.returncode==0,base
    log=base.with_suffix(".log").read_text()
    assert not any(word in log.lower() for word in ["error:", "validation error","shader error","uncaptured wgpu"]),log[-800:]
    if name == "godot":
        assert "Metal test MSAA=2" in log and "Metal " in log.splitlines()[1], log
    else:
        assert "backend=Some(Metal) MSAA=4" in log, log
    rows=list(csv.DictReader(base.with_suffix(".csv").read_text().splitlines()))
    assert [int(r["frame"]) for r in rows]==list(range(args.frames))
    assert all(int(r["total_us"])>0 and int(r["draw_us"])>0 for r in rows)
    start,end=map(int,base.with_suffix(".clock").read_text().split(","))
    stats=[x for x in stats if start<=x[0]<end]
    assert len(stats)>5,base
    seconds=(stats[-1][0]-stats[0][0])/1e6
    cpu=(stats[-1][1]-stats[0][1])/hz
    report=dict(frames=len(rows),seconds_sampled=seconds,cpu=100*cpu/seconds,interval_ms=10,
                rss=max(x[2] for x in stats)/1048576,footprint=max(x[3] for x in stats)/1048576,
                samples=len(stats),cpu_ms_per_frame=cpu*1000/seconds*sum(int(r["total_us"]) for r in rows)/1e6/args.frames,
                binary=hashlib.sha256(exe.read_bytes()).hexdigest())
    for key in ["update_us","draw_us","total_us"]:
        report[key]=sum(int(r[key]) for r in rows)/len(rows)
    base.with_suffix(".json").write_text(json.dumps(report,indent=2))
    with base.with_suffix(".samples").open("w") as f:
        writer=csv.writer(f)
        writer.writerow(["elapsed_us","cpu_s","rss_mib","footprint_mib"])
        writer.writerows([(x[0]-start,(x[1]-stats[0][1])/hz,x[2]/1048576,x[3]/1048576) for x in stats])
    print(base.name,round(1e6/report["total_us"],1),"fps",round(report["update_us"]),"update us",
          round(report["draw_us"]),"draw us",round(report["footprint"],2),"MiB",flush=True)

def main():
    parser=argparse.ArgumentParser()
    for k in ["base","nova","godot","output"]:
        parser.add_argument("--"+k,required=k in ("nova","output"),type=lambda p:Path(p).resolve())
    parser.add_argument("--frames",type=int,default=600)
    parser.add_argument("--rounds",type=int,default=3)
    args=parser.parse_args()
    if not (args.base or args.godot):
        parser.error("Supply --base for another Nova build, --godot, or both")
    if args.base and args.base.samefile(args.nova):
        parser.error("Use two different Nova test executables")
    assert args.rounds>=1 and args.frames>=60
    args.output.mkdir(parents=True,exist_ok=False)
    (args.output/"home").mkdir()
    engines=[("nova",args.nova)]
    if args.godot:
        shutil.copytree(HERE/"godot",args.output/"godot",ignore=shutil.ignore_patterns(".godot","*.uid"))
        engines.append(("godot",args.godot))
    if args.base:engines.insert(0,("base",args.base))
    hz=clock_rate()
    for i in range(args.rounds):
        for name,exe in engines[i%len(engines):]+engines[:i%len(engines)]:
            run(args,name,exe,i+1,hz)
    frames=[0,args.frames//2,args.frames-1]
    hashes={}
    for frame in frames:
        names=[args.output/f"{name}-{i+1}.{frame}.png" for name,_ in engines for i in range(args.rounds)]
        images=[rgb(file) for file in names]
        assert len(images[0])==1280*720*3 and len(set(images[0]))>4
        assert all(im==images[0] for im in images),f"RGB mismatch at {frame}"
        hashes[frame]=hashlib.sha256(images[0]).hexdigest()
    assert len(set(hashes.values()))==3
    (args.output/"rgb.json").write_text(json.dumps(hashes,indent=2))
    print("Matching RGB sample frames:",frames)

if __name__=="__main__":
    main()
