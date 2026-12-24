import sys
from PIL import Image
out=sys.argv[1]; ims=[Image.open(p).convert("RGBA") for p in sys.argv[2:]]
W=max(i.width for i in ims); H=sum(i.height for i in ims)+8*len(ims)
c=Image.new("RGBA",(W,H),(60,50,70,255)); y=0
for i in ims:
    c.alpha_composite(i,(0,y)); y+=i.height+8
c.save(out)
