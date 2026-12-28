"""Draws the program icon: python3 tools/icon.py"""
from PIL import Image, ImageDraw
import math
S=2048
def pt(v): return [(x*S/256,y*S/256) for x,y in v]
def bez(p0,p1,p2,p3,n=60): return [tuple((1-t)**3*a+3*(1-t)**2*t*b+3*(1-t)*t*t*c+t**3*d for a,b,c,d in zip(p0,p1,p2,p3)) for t in [i/n for i in range(n+1)]]
def path(start,*segs):
    out=[start]; c=start
    for s in segs:
        if len(s)==1: out.append(s[0]); c=s[0]
        else: out+=bez(c,*s)[1:]; c=s[2]
    return out
im=Image.new('RGBA',(S,S),(0,0,0,0)); d=ImageDraw.Draw(im)
d.rounded_rectangle(pt([(8,8),(248,248)])[0]+pt([(8,8),(248,248)])[1],radius=54*S//256,fill=(23,28,32,255))
# profile looking right: neck and face
face=path((104,214),((104,190),(100,176),(94,160)),((70,120),(84,62),(134,58)),((168,56),(186,80),(184,108)),((184,114),(186,118),(190,126)),((195,134),(197,138),(192,141)),((188,143),(185,143),(185,146)),((185,151),(188,153),(185,157)),((183,160),(186,163),(183,167)),((180,172),(184,178),(176,184)),((168,190),(156,186),(148,186)),((146,196),(148,206),(152,214)))
d.polygon(pt(face),fill=(232,240,244,255))
hair=path((150,44),((186,44),(200,70),(190,92)),((176,92),(158,90),(146,98)),((140,104),(142,116),(136,124)),((128,118),(118,124),(120,136)),((122,146),(130,146),(130,154)),((130,180),(112,206),(74,214)),((84,200),(82,190),(74,178)),((52,140),(56,44),(150,44)))
d.polygon(pt(hair),fill=(143,196,224,255))
im=im.resize((256,256),Image.LANCZOS); im.save('assets/icon.png')
im.save('assets/icon.ico',sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
im.resize((64,64),Image.LANCZOS); open('assets/icon.rgba','wb').write(im.resize((64,64),Image.LANCZOS).tobytes())  # the window's own icon
