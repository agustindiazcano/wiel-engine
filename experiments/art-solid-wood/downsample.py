"""Offline 2× box filter; colors average in linear light. Height and roughness
are scalar maps, not a complete subpixel BRDF prefilter."""
from pathlib import Path
import sys
import numpy as np
from PIL import Image


def filter_map(array, *, color):
    a=np.asarray(array,dtype=np.float64)/255.
    h,w=a.shape[:2]
    if h%2 or w%2:raise ValueError("even map dimensions required")
    if color:a=np.where(a<=.04045,a/12.92,((a+.055)/1.055)**2.4)
    dims=(h//2,2,w//2,2)+a.shape[2:]
    a=a.reshape(dims).mean(axis=(1,3))
    if color:a=np.where(a<=.0031308,12.92*a,1.055*np.maximum(0,a)**(1/2.4)-.055)
    return np.uint8(np.clip(a*255+.5,0,255))


def main():
    src,out=Path(sys.argv[1]),Path(sys.argv[2]);out.mkdir(parents=True,exist_ok=True)
    for f in src.glob('anatomy-*.png'):
        Image.fromarray(filter_map(Image.open(f),color=f.name.endswith('-color.png'))).save(out/f.name)


if __name__=='__main__':main()
