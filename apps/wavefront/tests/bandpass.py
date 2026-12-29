"""An independent look at a thin film coating, for tests/multilayer.rs: python3 -I bandpass.py

Not the characteristic matrix that the program uses: the amplitudes at each boundary (Fresnel) are carried up through the layers one by one,
r = (r_j + r e) / (1 + r_j r e) and t = t_j t sqrt(e) / (1 + r_j r e) with e = exp(-2 i delta), as in Born and Wolf. Normal incidence, no absorption.
Only the standard library.
"""
import cmath
import math

INDEX = {"H": 2.35, "L": 1.46}
AIR, GLASS = 1.0, 1.52


def transmittance(layers, w):
    n = [AIR] + [INDEX[m] for m, _ in layers] + [GLASS]
    thick = [d for _, d in layers]
    a, b = n[-2], n[-1]
    r, t = (a - b) / (a + b), 2 * a / (a + b)
    for j in range(len(layers) - 1, -1, -1):
        delta = 2 * math.pi * n[j + 1] * thick[j] / w
        turn = cmath.exp(-1j * delta)
        rj, tj = (n[j] - n[j + 1]) / (n[j] + n[j + 1]), 2 * n[j] / (n[j] + n[j + 1])
        under = 1 + rj * r * turn * turn
        r, t = (rj + r * turn * turn) / under, tj * t * turn / under
    assert abs(abs(r) ** 2 + GLASS / AIR * abs(t) ** 2 - 1) < 1e-12
    return GLASS / AIR * abs(t) ** 2


def half(layers, center):
    """The top near the center, and the wavelengths at half of it, in steps of 0.001 nm and then by halving."""
    top_w = max((center - 1 + 0.001 * i for i in range(2001)), key=lambda w: transmittance(layers, w))
    top = transmittance(layers, top_w)
    ends = []
    for sign in (-1, 1):
        k = 0
        while transmittance(layers, top_w + sign * 0.001 * (k + 1)) >= top / 2:
            k += 1
        a, b = 0.001 * k, 0.001 * (k + 1)
        for _ in range(50):
            m = (a + b) / 2
            a, b = (m, b) if transmittance(layers, top_w + sign * m) >= top / 2 else (a, m)
        ends.append(top_w + sign * a)
    return top, ends[0], ends[1]


# The filter of the test, as wave multilayer new found it (a port of the search in Python), to 0.001 nm.
DESIGN = [("H", 52.912), ("L", 73.203), ("H", 50.502), ("L", 90.467), ("H", 59.186), ("L", 96.359), ("H", 118.155),
          ("L", 96.098), ("H", 59.224), ("L", 94.308), ("H", 58.501), ("L", 94.189), ("H", 58.517)]

if __name__ == "__main__":
    h, l = 550 / 4 / 2.35, 550 / 4 / 1.46
    start = [("H", h), ("L", l)] * 3 + [("H", 2 * h)] + [("L", l), ("H", h)] * 3
    for name, layers in (("quarter wave stacks", start), ("refined", DESIGN)):
        top, a, b = half(layers, 550)
        print(f"{name}: top {100 * top:.3f} %, half height {a:.3f} to {b:.3f} nm, center {(a + b) / 2:.3f}, width {b - a:.3f}")
        for w in (500, 540, 545, 550, 552, 555, 560, 620):
            print(f"  {w} nm: {100 * transmittance(layers, w):.3f} %")
        for lo, hi in ((480, 515), (590, 640)):
            print(f"  {lo} to {hi} nm: {100 * max(transmittance(layers, lo + (hi - lo) * i / 5000) for i in range(5001)):.3f} % at most")
