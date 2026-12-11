# SPDX-License-Identifier: AGPL-3.0-or-later
"""Generate the GA300Lab logo as SVG (text converted to paths, no font needed).

Outputs: ga300lab-logo-light-bg.svg, ga300lab-logo-dark-bg.svg, ga300lab-icon.svg
"""
import sys
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

FONTS = "/usr/share/fonts/opentype/inter/"
BLACK = TTFont(FONTS + "InterDisplay-Black.otf")
SEMI = TTFont(FONTS + "InterDisplay-SemiBold.otf")

NAVY = "#0d1b2a"
BLUE_A = "#00b4ff"
BLUE_B = "#1565ff"


def text_path(font, text, size, tracking=0.0):
    """Returns (svg path d, width) for text with baseline at y=0, x from 0."""
    gs = font.getGlyphSet()
    cmap = font.getBestCmap()
    upm = font["head"].unitsPerEm
    scale = size / upm
    x = 0.0
    parts = []
    for ch in text:
        name = cmap.get(ord(ch))
        if name is None:
            continue
        pen = SVGPathPen(gs)
        tpen = TransformPen(pen, (scale, 0, 0, -scale, x, 0))
        gs[name].draw(tpen)
        parts.append(pen.getCommands())
        x += gs[name].width * scale + tracking
    return " ".join(parts), x - tracking


def camera(cx, cy, s=1.0):
    """Generic action camera: body, front lens panel, big lens, mode button,
    red REC light. No brand marks."""
    def S(v):
        return v * s

    w, h = S(440), S(300)
    x0, y0 = cx - w / 2, cy - h / 2
    lx, ly, lr = cx + S(95), cy + S(5), S(108)
    bx, by, bs = x0 + S(40), y0 + S(48), S(82)
    px, py = bx + bs / 2, by + bs * 0.44
    pr = bs * 0.2
    return f"""
  <g>
    <rect x="{x0 + S(30):.1f}" y="{y0 - S(10):.1f}" width="{S(90):.1f}" height="{S(22):.1f}" rx="{S(6):.1f}" fill="#23272e"/>
    <rect x="{x0 + S(48):.1f}" y="{y0 - S(17):.1f}" width="{S(30):.1f}" height="{S(10):.1f}" rx="{S(3):.1f}" fill="#ff3b30"/>
    <rect x="{x0:.1f}" y="{y0:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{S(34):.1f}" fill="url(#body)"/>
    <rect x="{x0 + S(3):.1f}" y="{y0 + S(3):.1f}" width="{w - S(6):.1f}" height="{h - S(6):.1f}" rx="{S(31):.1f}" fill="none" stroke="#ffffff" stroke-opacity="0.10" stroke-width="{S(3):.1f}"/>
    <rect x="{lx - S(140):.1f}" y="{y0 + S(26):.1f}" width="{S(258):.1f}" height="{h - S(52):.1f}" rx="{S(22):.1f}" fill="#14171c" stroke="#3a3f48" stroke-width="{S(2):.1f}"/>
    <circle cx="{lx:.1f}" cy="{ly:.1f}" r="{lr:.1f}" fill="url(#ring)"/>
    <circle cx="{lx:.1f}" cy="{ly:.1f}" r="{lr * 0.80:.1f}" fill="#07090c"/>
    <circle cx="{lx:.1f}" cy="{ly:.1f}" r="{lr * 0.70:.1f}" fill="url(#glass)"/>
    <circle cx="{lx:.1f}" cy="{ly:.1f}" r="{lr * 0.30:.1f}" fill="#04101f" opacity="0.85"/>
    <circle cx="{lx:.1f}" cy="{ly:.1f}" r="{lr * 0.13:.1f}" fill="#0b2a55"/>
    <ellipse cx="{lx - lr * 0.28:.1f}" cy="{ly - lr * 0.32:.1f}" rx="{lr * 0.20:.1f}" ry="{lr * 0.11:.1f}" transform="rotate(-35 {lx - lr * 0.28:.1f} {ly - lr * 0.32:.1f})" fill="#ffffff" opacity="0.55"/>
    <circle cx="{lx + lr * 0.30:.1f}" cy="{ly + lr * 0.30:.1f}" r="{lr * 0.05:.1f}" fill="#ffffff" opacity="0.35"/>
    <rect x="{bx:.1f}" y="{by:.1f}" width="{bs:.1f}" height="{bs:.1f}" rx="{S(16):.1f}" fill="#1b1f25" stroke="#454b55" stroke-width="{S(2):.1f}"/>
    <path d="M {px - pr * 0.72:.1f} {py - pr * 0.72:.1f} A {pr:.1f} {pr:.1f} 0 1 0 {px + pr * 0.72:.1f} {py - pr * 0.72:.1f}" fill="none" stroke="#dfe3ea" stroke-width="{S(4):.1f}" stroke-linecap="round"/>
    <line x1="{px:.1f}" y1="{py - pr * 1.15:.1f}" x2="{px:.1f}" y2="{py - pr * 0.15:.1f}" stroke="#dfe3ea" stroke-width="{S(4):.1f}" stroke-linecap="round"/>
    <rect x="{bx + bs * 0.25:.1f}" y="{by + bs * 0.76:.1f}" width="{bs * 0.5:.1f}" height="{S(4):.1f}" rx="{S(2):.1f}" fill="#9aa1ab"/>
  </g>"""


def waves(cx, cy, s, ring_color):
    """Wi-Fi arcs coming out of the camera's top-right corner, plus an open
    orbit ring behind, echoing the V360Lab mark."""
    arcs = []
    for i, r in enumerate((70, 115, 160)):
        r *= s
        arcs.append(
            f'<path d="M {cx - r * 0.707:.1f} {cy - r * 0.707:.1f} A {r:.1f} {r:.1f} 0 0 1 {cx + r * 0.707:.1f} {cy + r * 0.707:.1f}" '
            f'fill="none" stroke="url(#blue)" stroke-width="{22 * s:.1f}" stroke-linecap="round" opacity="{1 - i * 0.12:.2f}"/>'
        )
    return "\n  ".join(arcs)


def orbit(cx, cy, r, color, s):
    # open ring, gap on the upper right where the Wi-Fi arcs are
    import math
    def pt(a):
        return cx + r * math.cos(math.radians(a)), cy + r * math.sin(math.radians(a))
    x1, y1 = pt(-20)
    x2, y2 = pt(-95)
    return (
        f'<path d="M {x1:.1f} {y1:.1f} A {r:.1f} {r:.1f} 0 1 1 {x2:.1f} {y2:.1f}" fill="none" '
        f'stroke="{color}" stroke-width="{26 * s:.1f}" stroke-linecap="round"/>'
    )


DEFS = f"""
  <defs>
    <linearGradient id="blue" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="{BLUE_A}"/><stop offset="1" stop-color="{BLUE_B}"/>
    </linearGradient>
    <linearGradient id="bluetext" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="{BLUE_A}"/><stop offset="1" stop-color="{BLUE_B}"/>
    </linearGradient>
    <linearGradient id="body" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#3a3f47"/><stop offset="0.5" stop-color="#22262c"/><stop offset="1" stop-color="#121418"/>
    </linearGradient>
    <linearGradient id="ring" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#5a606a"/><stop offset="0.5" stop-color="#1c1f24"/><stop offset="1" stop-color="#0c0e11"/>
    </linearGradient>
    <radialGradient id="glass" cx="0.42" cy="0.38" r="0.7">
      <stop offset="0" stop-color="#7fe0ff"/><stop offset="0.35" stop-color="#1e7bff"/><stop offset="0.75" stop-color="#0a2a7a"/><stop offset="1" stop-color="#050b24"/>
    </radialGradient>
  </defs>"""


def logo(dark):
    W, H = 1200, 1000
    ink = "#ffffff" if dark else NAVY
    sub = "#c9d3e0" if dark else NAVY
    ring = "#2a4a78" if dark else NAVY
    cx, cy = 600, 330
    word1, w1 = text_path(BLACK, "GA300", 170, tracking=-2)
    word2, w2 = text_path(BLACK, "Lab", 170, tracking=-2)
    gap = 6
    total = w1 + gap + w2
    x = (W - total) / 2
    base = 800
    tag, tw = text_path(SEMI, "OPEN TOOLS FOR WOLFANG GA300", 30, tracking=11)
    tx = (W - tw) / 2
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}">
  <title>GA300Lab</title>{DEFS}
  {orbit(cx, cy, 268, ring, 1)}
  {waves(cx + 205, cy - 135, 1, ring)}
  {camera(cx - 10, cy + 10)}
  <path transform="translate({x:.1f} {base})" d="{word1}" fill="{ink}"/>
  <path transform="translate({x + w1 + gap:.1f} {base})" d="{word2}" fill="url(#bluetext)"/>
  <path transform="translate({tx:.1f} 880)" d="{tag}" fill="{sub}"/>
  <rect x="{W / 2 - 150}" y="922" width="300" height="9" rx="4.5" fill="url(#blue)"/>
</svg>
"""


def icon():
    W = 1024
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {W}" width="{W}" height="{W}">
  <title>GA300Lab</title>{DEFS}
  <rect width="{W}" height="{W}" rx="220" fill="{NAVY}"/>
  {orbit(512, 540, 330, "#2a4a78", 1.15)}
  {waves(512 + 225, 540 - 150, 1.1, "")}
  {camera(500, 560, 1.15)}
</svg>
"""


if __name__ == "__main__":
    out = sys.argv[1]
    open(f"{out}/ga300lab-logo-light-bg.svg", "w").write(logo(False))
    open(f"{out}/ga300lab-logo-dark-bg.svg", "w").write(logo(True))
    open(f"{out}/ga300lab-icon.svg", "w").write(icon())
