#!/usr/bin/env python3
"""Draws the layered-view concepts from one shared set of facts.

These are design mock-ups, not output from the mermarch renderer. Every concept
uses the same elements and the same highlighted trace, so they can be compared.
Usage: python3 generate.py [output folder]
"""
import math, os, subprocess, sys, tempfile
from pathlib import Path
from html import escape

HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
FONTS = HERE.parent / "internal/render/fonts"
SANS, MONO = "'Source Sans 3 ExtraLight'", "'JetBrains Mono'"  # the web build's own name
INK, MUTED, BORDER, TRACE = "#18242F", "#566472", "#C5CED6", "#C2410C"

LAYERS = [("business", "Business", "Who needs it"), ("application", "Application", "What does the work"),
          ("data", "Data", "What is known"), ("platform", "Platform", "What it runs on")]
TINT = {"business": "#FBF3E4", "application": "#E7F1EC", "data": "#E5EFF8", "platform": "#E9EAEE"}
DEEP = {"business": "#8A5A00", "application": "#1F6B4A", "data": "#0A5C8F", "platform": "#4A5160"}
DOMAINS = ["Bookings", "Fleet", "Finance"]
# id, label, layer, domain, holds personal data
ITEMS = [
    ("take", "Take bookings", "business", 0, 0), ("track", "Track deliveries", "business", 1, 0), ("bill", "Bill customers", "business", 2, 0),
    ("portal", "Customer portal", "application", 0, 1), ("api", "Booking API", "application", 0, 1),
    ("tms", "Transport system", "application", 1, 0), ("erp", "Finance ERP", "application", 2, 1), ("bi", "Power BI", "application", 2, 0),
    ("book", "Bookings", "data", 0, 1), ("cust", "Customers", "data", 0, 1), ("trips", "Trips", "data", 1, 0),
    ("inv", "Invoices", "data", 2, 1), ("rev", "Revenue", "data", 2, 0),
    ("app", "App Service", "platform", 0, 0), ("sql", "MySQL", "platform", 0, 1), ("lake", "Data lake", "platform", 1, 1),
    ("dbx", "Databricks", "platform", 2, 1), ("kv", "Key Vault", "platform", 2, 0)]
BY = {i[0]: i for i in ITEMS}
LINKS = [("take", "portal"), ("portal", "api"), ("api", "book"), ("api", "cust"), ("book", "sql"), ("cust", "sql"), ("portal", "app"),
         ("track", "tms"), ("tms", "trips"), ("trips", "lake"), ("bill", "erp"), ("erp", "inv"), ("inv", "lake"), ("rev", "dbx"), ("bi", "rev")]
PATH = ["bill", "bi", "rev", "dbx"]


class Svg:
    def __init__(s, w, h, title, sub):
        s.w, s.h, s.o = w, h, []
        s.a(f'<rect width="{w}" height="{h}" fill="#FFFFFF"/>')
        s.t(40, 46, title, 22, INK, 600)
        s.t(40, 70, sub, 14, MUTED)

    def a(s, x): s.o.append(x)

    def t(s, x, y, text, size=13, fill=INK, weight=400, anchor="start", mono=False, extra=""):
        s.a(f'<text x="{x:.1f}" y="{y:.1f}" font-family="{MONO if mono else SANS}" font-size="{size}" font-weight="{weight}" fill="{fill}" text-anchor="{anchor}" {extra}>{escape(text)}</text>')

    def halo(s, x, y, text, size=13, fill=INK, weight=600, anchor="middle", bg="#FFFFFF"):
        s.t(x, y, text, size, bg, weight, anchor, extra=f'stroke="{bg}" stroke-width="4" stroke-linejoin="round"')
        s.t(x, y, text, size, fill, weight, anchor)

    def poly(s, pts, fill, stroke="none", w=1, extra=""):
        s.a(f'<polygon points="{" ".join(f"{x:.1f},{y:.1f}" for x, y in pts)}" fill="{fill}" stroke="{stroke}" stroke-width="{w}" {extra}/>')

    def path(s, d, stroke, w=1.5, extra=""):
        s.a(f'<path d="{d}" fill="none" stroke="{stroke}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round" {extra}/>')

    def save(s, name):
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" width="{s.w}" height="{s.h}" viewBox="0 0 {s.w} {s.h}">' + "\n".join(s.o) + "</svg>"
        with tempfile.TemporaryDirectory() as d:
            c = Path(d, "f.conf")
            c.write_text(f'<?xml version="1.0"?><fontconfig><include>/etc/fonts/fonts.conf</include><dir>{FONTS}</dir><cachedir>{d}/c</cachedir></fontconfig>')
            subprocess.run(["rsvg-convert", "--zoom", "2", "-o", str(OUT / f"{name}.png")], input=svg.encode(), check=True, env={**os.environ, "FONTCONFIG_FILE": str(c)})


def section():
    """Cross-section: layers are bands, domains are columns, a trace is a borehole."""
    s = Svg(1120, 760, "Cross-section", "Layers stack like rock strata. Read down to see what holds a capability up.")
    x0, x1, y, colw, pos = 170, 1080, 128, 303, {}
    for d, n in enumerate(DOMAINS):
        s.t(x0 + colw * d + 16, 112, n, 14, MUTED, 600)
    bands = []
    for lid, name, ask in LAYERS:
        s.a(f'<rect x="40" y="{y}" width="{x1-40}" height="132" fill="{TINT[lid]}"/>')
        s.t(56, y + 30, name, 16, DEEP[lid], 600)
        s.t(56, y + 50, ask, 12, MUTED)
        for d in range(3):
            row = [i for i in ITEMS if i[2] == lid and i[3] == d]
            for k, it in enumerate(row):
                pos[it[0]] = (x0 + colw * d + 16 + k * 140, y + 42)
        bands.append(y)
        y += 136
    for d in (1, 2):
        s.path(f"M{x0+colw*d} 100V{y-4}", "#FFFFFF", 3)
    def line(a, b, col, w):
        (ax, ay), (bx, by) = pos[a], pos[b]
        ax += 64; bx += 64
        if abs(ay - by) < 1:
            s.path(f"M{ax+(64 if bx>ax else -64)} {ay+25}H{bx-(64 if bx>ax else -64)}", col, w); return
        if by - ay > 140:  # skips a layer, so go round the card between
            s.path(f"M{ax-64} {ay+25}H{ax-66}Q{ax-74} {ay+25} {ax-74} {ay+33}V{by+17}Q{ax-74} {by+25} {ax-66} {by+25}H{bx-64}", col, w); return
        my = by - 28
        r = 8 if bx > ax else -8
        s.path(f"M{ax} {ay+50}V{by-1}" if ax == bx else f"M{ax} {ay+50}V{my-8}Q{ax} {my} {ax+r} {my}H{bx-r}Q{bx} {my} {bx} {my+8}V{by-1}", col, w)
    for a, b in LINKS:
        if (a, b) not in zip(PATH, PATH[1:]): line(a, b, "#93A1AE", 1.5)
    for a, b in zip(PATH, PATH[1:]): line(a, b, TRACE, 3)
    for i in ITEMS:
        x, yy = pos[i[0]]; on = i[0] in PATH
        s.a(f'<rect x="{x}" y="{yy}" width="128" height="50" rx="6" fill="#FFFFFF" stroke="{TRACE if on else BORDER}" stroke-width="{2 if on else 1}"/>')
        s.t(x + 12, yy + 30, i[1], 13.5, INK, 600)
        if i[4]: s.a(f'<circle cx="{x+116}" cy="{yy+12}" r="4.5" fill="#8045A8"/>')
    s.path("M44 706h28", TRACE, 3); s.t(82, 710, "Trace: what billing depends on", 12.5, MUTED)
    s.a('<circle cx="296" cy="706" r="4.5" fill="#8045A8"/>'); s.t(308, 710, "Holds personal data", 12.5, MUTED)
    s.save("a-cross-section")


def stack():
    """Exploded sheets, as in a GIS diagram: same position on every sheet."""
    s = Svg(1120, 980, "Stacked sheets", "Each layer is a sheet over the same ground plan. A trace drops through all of them.")
    W, H, skew = 700, 150, 170
    pos = {}
    def pt(level, u, v): return 230 + u * W + (1 - v) * skew, 130 + level * 200 + v * H
    slots = {}
    for i in ITEMS:
        k = slots.get((i[2], i[3]), 0); slots[(i[2], i[3])] = k + 1
        lvl = [l[0] for l in LAYERS].index(i[2])
        pos[i[0]] = pt(lvl, (i[3] + (.2 if k == 0 else .78)) / 3, .32 if k == 0 else .72)
    for lvl in range(3, -1, -1):
        lid, name, ask = LAYERS[lvl]
        for a, b in LINKS + list(zip(PATH, PATH[1:])):
            la, lb = (([l[0] for l in LAYERS].index(BY[q][2])) for q in (a, b))
            if la == lvl and lb > la:
                on = (a, b) in list(zip(PATH, PATH[1:]))
                (ax, ay), (bx, by) = pos[a], pos[b]
                s.path(f"M{ax:.1f} {ay:.1f}L{bx:.1f} {by:.1f}", TRACE if on else "#93A1AE", 3 if on else 1.3, "" if on else 'stroke-dasharray="2 4"')
        c = [pt(lvl, 0, 0), pt(lvl, 1, 0), pt(lvl, 1, 1), pt(lvl, 0, 1)]
        s.poly([(x, y + 6) for x, y in c], DEEP[lid], extra='opacity="0.35"')
        s.poly(c, TINT[lid], DEEP[lid], 1.2, 'fill-opacity="0.93"')
        for d in (1, 2):
            a, b = pt(lvl, d / 3, 0), pt(lvl, d / 3, 1)
            s.path(f"M{a[0]:.1f} {a[1]:.1f}L{b[0]:.1f} {b[1]:.1f}", DEEP[lid], .8, 'opacity="0.4"')
        s.t(40, 130 + lvl * 200 + H - 22, name, 17, DEEP[lid], 600)
        s.t(40, 130 + lvl * 200 + H - 2, ask, 12.5, MUTED)
        for a, b in LINKS + list(zip(PATH, PATH[1:])):
            if BY[a][2] == BY[b][2] == lid:
                on = (a, b) in list(zip(PATH, PATH[1:]))
                s.path(f"M{pos[a][0]:.1f} {pos[a][1]:.1f}L{pos[b][0]:.1f} {pos[b][1]:.1f}", TRACE if on else DEEP[lid], 3 if on else 1.3)
        for i in ITEMS:
            if i[2] == lid:
                x, y = pos[i[0]]; on = i[0] in PATH
                s.a(f'<ellipse cx="{x:.1f}" cy="{y:.1f}" rx="9" ry="5.5" fill="{TRACE if on else DEEP[lid]}" stroke="#FFFFFF" stroke-width="1.5"/>')
    for i in ITEMS:
        x, y = pos[i[0]]
        s.halo(x + 15, y + 4.5, i[1], 13.5, INK, 600, "start", bg=TINT[i[2]])
    for d, n in enumerate(DOMAINS):
        x, y = pt(3, (d + .5) / 3, 1); s.t(x, y + 32, n, 14, MUTED, 600, "middle")
    s.save("b-stacked-sheets")


def hexmap():
    """Territories on a fixed hex grid, then the same map recoloured by theme."""
    s = Svg(1120, 860, "Territory map", "Every element keeps its place on the map. Change the theme and only the shading moves.")
    # Hand-placed axial cells: each domain is one landmass, layers run north to south.
    cell = {"take": (1, 0), "portal": (0, 1), "api": (1, 1), "cust": (0, 2), "book": (1, 2), "app": (0, 3), "sql": (1, 3),
            "track": (3, 0), "tms": (3, 1), "trips": (3, 2), "lake": (3, 3),
            "bill": (5, 0), "bi": (5, 1), "erp": (6, 1), "rev": (5, 2), "inv": (6, 2), "dbx": (5, 3), "kv": (6, 3)}
    land = ["#DCEBDD", "#F6E7C8", "#DDE6F3"]; coast = ["#4C7A55", "#9A7324", "#4B6A98"]
    def centre(c, r, ox, oy): return ox + r * math.sqrt(3) * (c[0] + .5 * (c[1] % 2)), oy + r * 1.5 * c[1]
    def corners(x, y, r): return [(x + r * math.cos(math.radians(60 * k - 90)), y + r * math.sin(math.radians(60 * k - 90))) for k in range(6)]
    def draw(ox, oy, r, fill, labels, only=None):
        edges = {}
        for i in ITEMS:
            x, y = centre(cell[i[0]], r, ox, oy); c = corners(x, y, r)
            s.poly(c, fill(i), "#FFFFFF", 1.5 if labels else .8)
            for k in range(6):
                p, q = c[k], c[(k + 1) % 6]
                key = tuple(sorted([(round(p[0]), round(p[1])), (round(q[0]), round(q[1]))]))
                edges.setdefault((i[3], key), []).append((p, q))
        for (d, _), v in edges.items():
            if len(v) == 1:
                (p, q), = v
                s.path(f"M{p[0]:.1f} {p[1]:.1f}L{q[0]:.1f} {q[1]:.1f}", coast[d] if labels else "#6B7782", 2.4 if labels else 1)
    r, ox, oy = 57, 130, 186
    s.a('<rect x="40" y="96" width="800" height="430" rx="8" fill="#EFF4F7"/>')
    draw(ox, oy, r, lambda i: land[i[3]], True)
    P = {k: centre(v, r, ox, oy) for k, v in cell.items()}
    def road(a, b, col, w):
        (x, y), (u, v) = P[a], P[b]
        n = math.hypot(u - x, v - y); f = 6 / n
        s.path(f"M{x+(u-x)*f:.1f} {y+(v-y)*f+9:.1f}L{u-(u-x)*f:.1f} {v-(v-y)*f+9:.1f}", col, w)
    trace = list(zip(PATH, PATH[1:]))
    for a, b in LINKS:
        if (a, b) not in trace and b != "lake" or (a, b) == ("trips", "lake"): road(a, b, "#7D8B98", 1.6)
    (x, y), (u, v) = P["inv"], P["lake"]
    s.path(f"M{x-4:.1f} {y+13:.1f}C{x-70:.1f} {y+62:.1f} {u+100:.1f} {v-14:.1f} {u+6:.1f} {v+9:.1f}", "#7D8B98", 1.6)
    for a, b in trace: road(a, b, TRACE, 3.5)
    for i in ITEMS:
        x, y = P[i[0]]; on = i[0] in PATH
        s.a(f'<circle cx="{x:.1f}" cy="{y+9:.1f}" r="{6 if on else 4.5}" fill="{TRACE if on else INK}" stroke="#FFFFFF" stroke-width="1.5"/>')
        s.halo(x, y - 8, i[1], 12.5, INK, 600, bg=land[i[3]])
    for d, (n, x) in enumerate(zip(DOMAINS, (P["take"][0] - 92, P["track"][0] - 84, P["bill"][0] + 100))):
        s.t(x, 122, n, 17, coast[d], 600, "middle")
    for k, (lid, name, _) in enumerate(LAYERS):
        y = oy + r * 1.5 * k; s.path(f"M840 {y}h12", DEEP[lid], 1.5); s.t(862, y + 5, name, 14, DEEP[lid], 600)
    s.t(862, oy - 42, "Latitude is the layer", 12.5, MUTED)
    s.t(862, oy - 22, "Landmass is the domain", 12.5, MUTED)
    s.path("M862 506h28", TRACE, 3.5); s.t(900, 510, "Billing trace", 12.5, MUTED)
    owner = {"portal": 0, "api": 0, "take": 0, "cust": 0, "book": 0, "app": 1, "sql": 1, "lake": 1, "dbx": 1, "kv": 1, "track": 2, "tms": 2, "trips": 2}
    cost = dict(take=0, track=0, bill=0, portal=1, api=1, tms=2, erp=3, bi=2, book=1, cust=1, trips=1, inv=1, rev=1, app=2, sql=2, lake=2, dbx=3, kv=0)
    ramp = ["#F1F4F6", "#C6DCEB", "#74AED2", "#1B6C9F"]
    oc = ["#7FB69A", "#8FA6C9", "#E3B565", "#C99BB5"]
    themes = [("Personal data", lambda i: "#8045A8" if i[4] else "#EDEFF2", [("#8045A8", "Holds it"), ("#EDEFF2", "None")]),
              ("Owning team", lambda i: oc[owner.get(i[0], 3)], [(oc[0], "Digital"), (oc[1], "Platform"), (oc[2], "Fleet"), (oc[3], "Finance")]),
              ("Monthly cost", lambda i: ramp[cost[i[0]]], [(ramp[0], "None"), (ramp[1], "Low"), (ramp[2], "Mid"), (ramp[3], "High")])]
    for k, (name, f, leg) in enumerate(themes):
        x = 40 + k * 356
        s.a(f'<rect x="{x}" y="550" width="328" height="280" rx="8" fill="#F7F9FA"/>')
        s.t(x + 16, 578, name, 15, INK, 600)
        draw(x + 46, 626, 23, f, False)
        lx = x + 16
        for c, n in leg:
            s.a(f'<rect x="{lx}" y="796" width="13" height="13" rx="2" fill="{c}" stroke="#9AA5AF" stroke-width=".7"/>'); s.t(lx + 19, 807, n, 12, MUTED); lx += 76
    s.save("c-territory-map")


def transit():
    """Transit map: a line is a data product, a station is a dataset."""
    s = Svg(1120, 580, "Transit map", "Each line is a data product. Interchanges are shared datasets, and zones are layers.")
    zones = [("Sources", 40, 280), ("Bronze", 324, 190), ("Silver", 518, 230), ("Gold", 752, 170), ("Reports", 926, 154)]
    zc = ["#F1F3F5", "#F6EBE2", "#ECEFF2", "#F8F0D8", "#F1F3F5"]
    for (n, x, w), c in zip(zones, zc):
        s.a(f'<rect x="{x}" y="100" width="{w}" height="380" fill="{c}"/>'); s.t(x + 14, 124, n, 14, MUTED, 600)
    L = {"Customer 360": "#0A6FB5", "Revenue": TRACE, "Fleet performance": "#2E8555"}
    s.path("M180 180H560Q576 180 587 191L616 219Q628 230 644 230H1003", L["Customer 360"], 7)
    s.path("M180 300H549Q565 300 576 289L617 248Q628 237 644 237H700Q716 237 727 248L765 288Q777 300 793 300H1003", L["Revenue"], 7)
    s.path("M180 420H1003", L["Fleet performance"], 7)
    def st(x, y, n, dy=-18, big=False, pii=False):
        if big: s.a(f'<rect x="{x-11}" y="{y-14}" width="22" height="28" rx="11" fill="#FFFFFF" stroke="{INK}" stroke-width="3"/>')
        else: s.a(f'<circle cx="{x}" cy="{y}" r="8" fill="#FFFFFF" stroke="{INK}" stroke-width="3"/>')
        s.t(x, y + dy, n, 13.5, INK, 600, "middle")
        if pii: s.a(f'<circle cx="{x}" cy="{y}" r="3.6" fill="#8045A8"/>')
    for n, y, pii in (("Customer portal", 180, 1), ("Finance ERP", 300, 1), ("Transport system", 420, 0)): st(180, y, n, pii=pii)
    for n, y, pii in (("Bookings", 180, 1), ("Invoices", 300, 1), ("Trips", 420, 0)): st(419, y, n, pii=pii)
    st(660, 233, "Customers", -26, True, 1)
    st(618, 420, "Trips cleaned")
    st(837, 230, "Customer"); st(837, 300, "Revenue", 28); st(837, 420, "On-time rate")
    st(1003, 230, "Service desk"); st(1003, 300, "Board pack", 28); st(1003, 420, "Depot screens")
    x = 40
    for n, c in L.items():
        s.path(f"M{x+4} 540h30", c, 7); s.t(x + 46, 545, n, 13.5, INK, 600); x += 180
    s.a('<circle cx="612" cy="540" r="4.5" fill="#8045A8"/>'); s.t(624, 545, "Personal data. It stops at the gold layer, where names are masked", 13, MUTED)
    s.save("d-transit-map")


section(); stack(); hexmap(); transit()
