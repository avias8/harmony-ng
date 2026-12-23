"""Writes wrender.py: the iPhone app's render.py with a camera for a 16:9 picture.

python wide.py ../../gpui-ios/scripts/scenes/render.py wrender.py
"""
import sys
s=open(sys.argv[1]).read()
# In a wide picture the camera steps aside: the subject stands right of the middle, high enough for text and a row below it.
a="def picture("
assert s.count(a)==1
s=s.replace(a,"""WIDE={'cinema':((-1.6,.1,2.0),(-.15,14,2.9),30,(-.17,-.045)),'living':((.75,-2.6,1.3),(0,2.6,1.2),32,(-.15,-.045)),
 'evening':((1.05,-2.6,1.38),(.05,2.6,1.15),31,(-.13,-.06)),'record':((-.42,-2.25,.86),(.12,-.35,-.05),34,(-.12,-.05)),
 'game':((-.75,-5.6,3.6),(0,.35,.62),28,(-.17,-.045)),'speaker':((-1.5,-4.4,2.0),(.05,0,1.38),32,(-.18,-.05)),
 'lamp':((.1,-2.5,1.3),(.04,1.5,1.15),32,(-.15,-.06)),'desk':((.42,-1.3,1.3),(0,.62,1.08),30,(-.16,-.03)),
 'morning':((.15,-2.6,1.35),(0,2.4,1.2),31,(-.12,-.04))}
_cam=cam
def cam(at,to,lens,focus=None,f=2.8,shift=(0,0)):
    if W>H: at,to,lens,shift=WIDE[kind]
    _cam(at,to,lens,focus,f,shift)
def picture(""")
open(sys.argv[2], 'w').write(s)

# By day, for the light look: the same rooms with pale walls, light wood and daylight from a window on the left.
# A seventh argument, "day", asks for it.
DAY = '''
if sys.argv[7:]==['day']:
    PALE={'wall':0xe8e2d8,'floor':0xc9a783,'fl':0xb89878,'velvet':0xb5442e,'arm':0x6a4a38,'table':0xe6e2dc,'shell':0xf1f1f3,'case':0xb98556,'plinth':0xd2ae80,'desk':0xd2ae80,'pl':0xd8d8da,'kb':0xd8d9dc,'key':0xf4f4f6,'ms':0xf0f0f2,'dk':0x2a2b30,'gl':0x33343a,'b':0x9a8c7e,'rec':0x93b4c4,'lead':0x7d9fb0}
    LIGHT={'cinema':(0xfff1e0,.75,.5),'living':(0xeaf1ff,.9,.45),'evening':(0xf4f1ff,.85,.45),'record':(0xfff3e4,1.0,.3),'game':(0xeef1ff,1.15,.35),'speaker':(0xf6efff,1.1,.35),'lamp':(0xeaf0ff,.9,.45),'desk':(0xeaf1ff,.9,.5),'morning':(0xfdf4ea,.95,.8)}
    _mat,_world,_area,_picture=mat,world,area,picture
    def soft(c,k):
        r,g,b=c>>16&255,c>>8&255,c&255
        return sum(int(v+(255-v)*k)<<s for v,s in ((r,16),(g,8),(b,0)))
    def mat(name,colour,rough=.35,metal=0.,coat=0.,emit=0.,**kw):
        if name[0] in 'qk' and name[1:].isdigit(): colour,emit=soft(colour,.55),1.2
        elif emit: emit*=.45
        elif name=='pl': metal=.4
        return _mat(name,PALE.get(name,colour),rough,metal,coat,emit,**kw)
    def world(c,s): _world(LIGHT[kind][0],LIGHT[kind][1]*.72)
    def area(at,to,colour,power,s,s2=None): _area(at,to,soft(colour,.6),power*LIGHT[kind][2],s,s2)
    def picture(path,w,h,at,strength,rot=(R(90),0,0)): return _picture(path,w,h,at,strength*.8,rot)
    def haze(*a,**k): pass
    _area((-5.5,-1.5,3.6),(.4,1.6,.6),0xffeeda,680,1.5,1.9)
    if kind=='living': box(16,5,.1,(0,3.22,2),mat('wall',0),.01)
'''
s = open(sys.argv[2]).read()
a = "if kind=='cinema':"
assert s.count(a) == 1
s = s.replace(a, DAY + a)
a = "S.render.filepath=out"
assert s.count(a) == 1
s = s.replace(a, "if sys.argv[7:]==['day']: S.view_settings.exposure=.32; S.view_settings.look='AgX - Medium High Contrast'\n" + a)
open(sys.argv[2], 'w').write(s)
