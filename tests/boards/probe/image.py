"""The image the ROM of the ESP32-S3 loads, from an ELF file: image.py <elf> <image>."""
import struct,sys,hashlib
e=open(sys.argv[1],'rb').read()
entry,=struct.unpack_from('<I',e,24); ph,=struct.unpack_from('<I',e,28); n,=struct.unpack_from('<H',e,44)
s=[]
for i in range(n):
    t,o,va,pa,fs,ms,fl,al=struct.unpack_from('<8I',e,ph+32*i)
    if t==1 and fs: s.append((va,e[o:o+fs]+b'\0'*(-fs%4)))
b=bytearray(struct.pack('<BBBBI',0xE9,len(s),2,0x10,entry)+bytes([0xEE,0,0,0])+struct.pack('<H',9)+bytes([0])+struct.pack('<HH',0,0xffff)+bytes(4)+bytes([1]))
c=0xEF
for va,d in s:
    b+=struct.pack('<II',va,len(d))+d
    for x in d:c^=x
b+=b'\0'*(15-len(b)%16)+bytes([c]); b+=hashlib.sha256(b).digest()
open(sys.argv[2],'wb').write(b+b'\xff'*(4*1024*1024-len(b))); print(len(b),'bytes', [hex(v) for v,_ in s])
