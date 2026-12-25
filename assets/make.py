#!/usr/bin/env python3
"""Ruztpi Typing icon: original artwork on the 32x32 Ruztpi grid.

    python3 make.py        # writes typing.svg, ruztpi-typing-{16,32,48}.png and icon-{16,32}.argb

Needs cairosvg and Pillow. The .argb files are little-endian 0xAARRGGBB words (_NET_WM_ICON).
"""
import io, os
INK, R, RL, G, GL, C, CD = '#3a1020', '#b8143c', '#ec5a80', '#3f8f3a', '#8ccb52', '#fff3dc', '#e0c8a8'
def r(x, y, w, h, f, rx=0): return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{f}"/>'
# A monitor whose screen shows a load graph, with a berry red title strip.
# A keycap with the leaf green key face and the small bump that the F and J keys carry.
BODY = (r(1, 3, 30, 28, INK, 5) + r(3, 5, 26, 24, CD, 4) + r(6, 6, 20, 19, C, 3)
        + r(12, 10, 9, 3, R) + r(12, 10, 3, 11, R) + r(12, 15, 7, 3, R)
        + r(10, 27, 12, 2, G, 1))

def render():
    import cairosvg
    from PIL import Image
    here = os.path.dirname(os.path.abspath(__file__))
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="32" height="32">{BODY}</svg>\n'
    open(f"{here}/typing.svg", "w").write(svg)
    for n in (16, 32, 48):
        png = cairosvg.svg2png(bytestring=svg.encode(), output_width=n, output_height=n)
        open(f"{here}/ruztpi-typing-{n}.png", "wb").write(png)
        if n < 48:
            rgba = Image.open(io.BytesIO(png)).convert("RGBA").tobytes()
            argb = bytearray(rgba)
            argb[0::4], argb[2::4] = rgba[2::4], rgba[0::4]
            open(f"{here}/icon-{n}.argb", "wb").write(argb)

if __name__ == "__main__":
    render()
