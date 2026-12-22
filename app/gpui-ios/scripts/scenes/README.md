# Scenes of the activities

The pictures in `assets/scenes`, drawn in Blender for this app. The furniture and the landscapes
on the screens come from [Poly Haven](https://polyhaven.com) under CC0. The controller, speaker,
record player, cinema and screens are modelled in `render.py`. No logos and no real films.

```sh
pip install bpy numpy scipy pillow    # bpy 5.3 needs Python 3.13
python fetch.py work
for s in cinema living evening record game speaker lamp desk morning; do
  python render.py $s work renders/$s.png    # about 3 minutes each on 4 cores
done
python finish.py renders ../../assets/scenes
```
