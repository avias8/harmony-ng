# Scenes of the activities

The wide pictures behind the pages, drawn in Blender for this app. They are the iPhone app's
scenes from another camera: the subject stands right of the middle, so there is room for the
title on the left and the cards below. The furniture and the landscapes on the screens come from
[Poly Haven](https://polyhaven.com) under CC0. No logos and no real films.

`fetch.py` and `render.py` are the iPhone app's, in `app/gpui-ios/scripts/scenes`.

```sh
pip install bpy numpy scipy pillow    # bpy 5.3 needs Python 3.13
S=../../gpui-ios/scripts/scenes
python $S/fetch.py work
python wide.py $S/render.py wrender.py
for s in cinema living evening record game speaker lamp desk morning; do
  python wrender.py $s work renders/$s.png 1920 1080 100    # about 2 minutes each on 4 cores
done
python finish.py renders ../TV/Assets.xcassets
```
