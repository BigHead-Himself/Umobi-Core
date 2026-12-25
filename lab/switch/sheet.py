"""python lab/switch/sheet.py <recording> <out.png> [n] [from ms] [to ms]: n pictures of a recording side by side, with their times"""
import sys, av, numpy as np
from PIL import Image, ImageDraw
f, out = sys.argv[1:3]; n = int(sys.argv[3]) if len(sys.argv) > 3 else 8; t0 = float(sys.argv[4]) if len(sys.argv) > 4 else 0; t1 = float(sys.argv[5]) if len(sys.argv) > 5 else 1e9
ps = [(float(p.pts * p.time_base) * 1000, p.to_ndarray(format='rgb24')) for p in av.open(f).decode(video=0)]; ps = [x for x in ps if t0 <= x[0] <= t1]
k = sorted(set(np.linspace(0, len(ps) - 1, n).astype(int))); h = 420; ims = [Image.fromarray(ps[i][1]) for i in k]; w = int(h * ims[0].width / ims[0].height); s = Image.new('RGB', ((w + 6) * len(ims), h + 16), 'white'); d = ImageDraw.Draw(s)
for j, (i, im) in enumerate(zip(k, ims)): s.paste(im.resize((w, h)), (j * (w + 6), 16)); d.text((j * (w + 6) + 2, 2), f'{ps[i][0]:.0f} ms', fill='black')
s.save(out); print(len(ps), 'pictures', [round(ps[i][0]) for i in k])
