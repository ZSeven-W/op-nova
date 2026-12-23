"""Build a tiny offline fixture for the GUI startup test on a Windows runner."""
import struct
import sys
from pathlib import Path

def integers(*values):
    return struct.pack("<"+"i"*len(values),*values)

def label(s):
    data=s.encode()
    return integers(len(data))+data

source,destination = map(Path,sys.argv[1:3])
exe=source.read_bytes()
assert exe.startswith(b'MZ')
data=label("OP Forge · QA")+integers(1)+label("Explorer")+integers(100,3,1)+label("Drone")+integers(10)
for i in range(3):
    data+=label("Pulse")+integers(10,0,0,1)
data+=integers(2,100,10,2,0,1,10,0,1,1,1,100,0,3,0,1,0,1,-1,-1,-1)
data+=integers(1,1,3,0,1,2,3)
data+=label("Sky")+integers(0,1,1)+bytes([40,16,12,255])
data+=label("Hero")+integers(0,1,1)+bytes([10,110,226,255])
data+=label("Enemy")+integers(1,3,3)
for x,y in ((-1.,-1.),(1.,-1.),(0.,1.)):
    data+=struct.pack("<9f",x,y,0.,0.,0.,1.,.7,.2,.8)
data+=integers(0,1,2)
destination.write_bytes(exe+data+struct.pack("<Q",len(exe))+b"OPFORGE1")
