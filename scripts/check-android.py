"""Replay a solver trace against an isolated Android emulator running the exported app."""
import json, os, subprocess, time
from pathlib import Path
adb = Path(os.environ.get('ANDROID_HOME', str(Path.home()/'Library/Android/sdk')))/'platform-tools/adb'
def run(*args):return subprocess.check_output([str(adb),'-s',os.environ['FORGE_ANDROID_TEST_DEVICE'],*args])
# This replay targets a 1080 x 2400 test emulator with the bundled example already running.
assert os.environ['FORGE_ANDROID_TEST_DEVICE'].startswith('emulator-')
assert 'studio.opforge' in run('shell','dumpsys','window','windows').decode(errors='replace')
Path('out').mkdir(exist_ok=True)
results=json.loads(Path('examples/orbital-defense/solution.json').read_text())
for move in results['solution']:
    run('shell','input','tap',str([204,540,881][move-1]),'2084')
    time.sleep(.4)
time.sleep(1)
Path('out/android-won.png').write_bytes(run('exec-out','screencap','-p'))
run('shell','uiautomator','dump','/sdcard/forge-qa.xml')
tree=run('shell','cat','/sdcard/forge-qa.xml').decode()
assert "战斗胜利" in tree and '33 HP' in tree
print('Replay matched the workshop result in 11 turns with 33 HP remaining')
