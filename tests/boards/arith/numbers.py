"""Writes data.h: numbers, and the hash of every operation on them as Python calculates it.

arith.c does the same operations on the chip, with the helpers of
libbuiltins.a, and prints its hashes beside these (tests/boards/check.py)."""
import random,struct
random.seed(7)
def s(x,b): return x-(1<<b) if x>>(b-1) else x
E32=[0,1,2,0xff,0x100,0xffff,0x10000,0x7fffffff,0x80000000,0x80000001,0xffffffff,0xfffffffe]
E64=[0,1,3,0xffffffff,0x100000000,2**63-1,2**63,2**63+1,2**64-1]
v32=E32+[random.getrandbits(random.randint(1,32)) for _ in range(28)]
v64=E64+[random.getrandbits(random.randint(1,64)) for _ in range(11)]
h=0x811c9dc5
def mix(x,n):
    global h
    for i in range(n): h=((h^((x>>(8*i))&255))*0x01000193)&0xffffffff
def tdiv(a,b): q=abs(a)//abs(b); return -q if (a<0)!=(b<0) else q
exp=[]
def run(v,b):
    m=(1<<b)-1;n=b//8
    for x in v:
        for y in v:
            mix(x*y&m,n)
            if y:
                mix(x//y,n);mix(x%y,n)
                sx,sy=s(x,b),s(y,b)
                if not(sx==-(1<<(b-1)) and sy==-1):
                    q=tdiv(sx,sy);mix(q&m,n);mix((sx-q*sy)&m,n)
            mix((x<<(y%b))&m,n);mix(x>>(y%b),n)
    exp.append(h)
run(v32,32);run(v64,64)
f=[0.0,1.0,-1.5,3.25,1e10,-7e-5,123456.789,0.1]
for x in f:
    for y in f:
        d=lambda z:struct.unpack('<Q',struct.pack('<d',z))[0]
        mix(d(x+y),8);mix(d(x-y),8);mix(d(x*y),8)
        if y:mix(d(x/y),8)
        mix(int(x<y),1);mix(int(x)&0xffffffffffffffff,8)
exp.append(h)
print('static const unsigned long A[]={'+','.join(f'{x}ul' for x in v32)+'};static const unsigned long long B[]={'+','.join(f'{x}ull' for x in v64)+'};static const double F[]={'+','.join(map(repr,f))+'};static const unsigned long X[]={'+','.join(f'{x}ul' for x in exp)+'};')
