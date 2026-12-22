"""Draws the Riff sigil sword (logo.svg, PNGs, logo.ico). Small icon sizes use fewer, thicker strokes."""
from PIL import Image, ImageDraw

BLADE = [(0,-440),(15,-330),(23,-120),(30,60),(17,128),(12,150),(9,300),(17,322),(0,450)]
# Right-hand strokes, mirrored: four bezier points, thickness, kept at small sizes
STROKES = [
    ((0,120),(130,170),(250,90),(335,-90),36,True),
    ((0,150),(130,225),(270,220),(395,60),26,False),
    ((10,150),(150,200),(190,290),(105,400),26,True),
    ((0,205),(75,225),(95,290),(35,372),15,False),
    ((18,112),(150,50),(105,-60),(62,-165),22,False),
    ((222,78),(262,-10),(215,-90),(205,-205),17,False),
    ((138,236),(215,232),(262,290),(258,385),17,False),
    ((14,-205),(62,-215),(80,-275),(70,-365),15,False),
    ((112,128),(168,70),(160,0),(128,-75),15,False),
]

def stroke(p0, p1, p2, p3, w, n=48):
    left, right = [], []
    for i in range(n + 1):
        t = i / n; u = 1 - t
        x, y = (u**3*a + 3*u*u*t*b + 3*u*t*t*c + t**3*d for a, b, c, d in zip(p0, p1, p2, p3))
        dx, dy = (3*u*u*(b-a) + 6*u*t*(c-b) + 3*t*t*(d-c) for a, b, c, d in zip(p0, p1, p2, p3))
        k = (dx*dx + dy*dy) ** .5 or 1
        h = w * (t**.6 * u**1.1) / .47 / 2
        left.append((x - dy/k*h, y + dx/k*h)); right.append((x + dy/k*h, y - dx/k*h))
    return left + right[::-1]

def shapes(small):
    fat = 2.3 if small else 1
    polys = [[(x*fat, y) for x, y in BLADE] + [(-x*fat, y) for x, y in BLADE[::-1]]]
    for *p, w, keep in STROKES:
        if small and not keep: continue
        s = stroke(*p, w * (2.4 if small else 1))
        polys += [s, [(-x, y) for x, y in s]]
    return polys

FULLER = [(0,-300),(5,-120),(6,40),(0,85),(-6,40),(-5,-120)]

def render(size, small):
    S = 2048; k = S / 1024
    im = Image.new('RGBA', (S, S)); d = ImageDraw.Draw(im)
    d.rounded_rectangle((0, 0, S-1, S-1), 228*k, fill='#000')
    at = lambda poly: [((512 + x)*k, (512 + y)*k) for x, y in poly]
    for p in shapes(small): d.polygon(at(p), fill='#fff')
    if not small: d.polygon(at(FULLER), fill='#000')
    return im.resize((size, size), Image.LANCZOS)

def svg():
    path = lambda p: 'M' + ' L'.join(f'{512+x:.1f} {512+y:.1f}' for x, y in p) + 'Z'
    body = '\n'.join(f'<path fill="#fff" d="{path(p)}"/>' for p in shapes(False))
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">\n<rect width="1024" height="1024" rx="228"/>\n'
            f'{body}\n<path d="{path(FULLER)}"/>\n</svg>\n')

if __name__ == '__main__':
    import sys
    open('logo.svg', 'w').write(svg())
    render(1024, False).save('logo_1024.png'); render(256, False).save('logo_256.png')
    ico = {n: render(n, n <= 48) for n in (256, 128, 64, 48, 32, 24, 16)}
    ico[256].save('logo.ico', sizes=[(n, n) for n in ico], append_images=[ico[n] for n in ico if n != 256])
    if len(sys.argv) > 1:
        s = Image.new('RGB', (1060, 720), '#777'); x = 10
        big = render(700, False); s.paste(big, (10, 10), big)
        y = 10
        for n in (128, 64, 48, 32, 16):
            s.paste(ico[n], (720, y), ico[n]); y += n + 8
        for j, n in enumerate((32, 16)):
            i = ico[n].resize((192, 192), 0); s.paste(i, (860, 10 + j*200), i)
        s.save(sys.argv[1])
