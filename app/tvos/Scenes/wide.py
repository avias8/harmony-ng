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
