"""Offline design compiler. Produces data, never called during playback.
Run with Python, NumPy, SciPy and the Iconify fluent-emoji-flat.json source.
Every score is stored. Numbers identify immutable designs, never random seeds.
"""

import json, zlib, sys, re
from pathlib import Path
import numpy as np
from scipy.spatial.distance import cdist

out = Path(__file__).resolve().parents[1] / "crates/draw/art"
rng = np.random.default_rng(319371)
u = rng.uniform
integer = rng.integers
tau = np.pi * 2


def pack(name, entries):
    chunks = [zlib.compress(entry, 9) for entry in entries]
    assert len(entries) == len(set(entries)) == 768
    positions = np.cumsum([769 * 4] + list(map(len, chunks)), dtype="<u4")
    (out / (name + ".bin")).write_bytes(positions.tobytes() + b"".join(chunks))


def save(name, obj):
    (out / (name + ".json")).write_text(
        json.dumps(obj, separators=(",", ":")), encoding="utf8"
    )


def spaced(pool, n, label):
    # Maximise the distance to the closest already selected design. Only the
    # geometry or the response to a standard input can influence selection.
    X = np.stack([x[0].flatten() for x in pool]).astype("d")
    distance = np.full(len(pool), np.inf)
    result = []
    for _ in range(n):
        i = np.argmax(distance)
        if result:
            assert distance[i] > 0.00001
        result.append(pool[i][1:])
        np.minimum(distance, cdist(X, X[i : i + 1], "sqeuclidean")[:, 0], out=distance)
        distance[i] = -1
    nearest = np.sqrt(
        np.partition(cdist(X[distance < 0], X[distance < 0], "sqeuclidean"), 1, axis=1)[
            :, 1
        ]
        / X.shape[1]
    )
    report[label] = dict(
        count=n,
        minimum=round(float(nearest.min()), 5),
        median=round(float(np.median(nearest)), 5),
    )
    print(label, report[label], flush=True)
    return result


report = {}


def flow():
    y, x = np.mgrid[-1:1:48j, -1:1:80j]
    pools = []
    # The orientation, emitters, and each ridge are individually drawn in
    # continuous space. No easing or duration value participates in this step.
    for i in range(3400):
        a = u(-np.pi, np.pi)
        X = x * np.cos(a) - y * np.sin(a)
        Y = y * np.cos(a) + x * np.sin(a)
        b, c = u(-0.65, 0.65, 2)
        r = np.hypot(X - b, Y - c)
        h = np.arctan2(Y - c, X - b)
        z = np.zeros_like(x)
        mode = integer(0, 18)
        f = u(1.3, 7.3)
        wave = u(1.5, 5.5)
        if mode == 0:
            label = "Soundwave"
            z = X
            for _ in range(integer(1, 5)):
                z = z + u(0.13, 0.6) * np.sin(u(2, 16) * Y + u(-3, 3))
        elif mode == 1:
            label = "Interference"
            for _ in range(integer(2, 6)):
                z += np.sin(u(4, 18) * np.hypot(X - u(-1, 1), Y - u(-1, 1)))
        elif mode == 2:
            label = "Vortex"
            z = (
                np.mod(h / tau * integer(1, 6) + f * r * 0.37 + u(), 1)
                + u(-0.45, 0.45) * r
            )
        elif mode == 3:
            label = "Glacier"
            z = np.min(
                [
                    np.abs(X - u(-1, 1)) + u(0.3, 1.4) * np.abs(Y - u(-1, 1))
                    for _ in range(integer(2, 10))
                ],
                axis=0,
            )
        elif mode == 4:
            label = "Plasma"
            for _ in range(integer(3, 8)):
                z += np.cos(X * u(-9, 9) + Y * u(-9, 9) + u(-5, 5))
        elif mode == 5:
            label = "Iris"
            z = r + np.cos(integer(2, 10) * h + u(-4, 4) * r) * u(0.16, 0.46)
        elif mode == 6:
            label = "Venetian"
            z = np.mod((Y + b * X * X) * f + u(), 1) + X * u(-0.5, 0.5)
        elif mode == 7:
            label = "Shards"
            for _ in range(integer(3, 11)):
                z += np.abs(X * u(-1, 1) + Y * u(-1, 1) + u(-0.8, 0.8)) * u(-1, 1)
        elif mode == 8:
            label = "Lens"
            z = np.cos((X * X + Y * Y) * wave + X * f) + np.sin(Y * u(-10, 10))
        elif mode == 9:
            label = "Ink"
            z = np.minimum.reduce(
                [
                    np.hypot(x - u(-1, 1), y - u(-1, 1)) * u(0.55, 2)
                    for _ in range(integer(2, 15))
                ]
            )
        elif mode == 10:
            label = "Prism"
            z = np.cos((h + r * b) * integer(2, 12)) + np.sin(r * f + c) * u(0.1, 1.3)
        elif mode == 11:
            label = "Ribbon"
            z = np.abs(X + u(0.12, 0.68) * np.sin(f * Y + b * 4)) + c * Y
        elif mode == 12:
            label = "Circuit"
            z = (
                np.mod(np.floor(X * f + u()) * u() + np.floor(Y * wave + u()) * u(), 1)
                + X * 0.16
            )
        elif mode == 13:
            label = "Cascade"
            z = np.sin((X + np.sin(Y * f + c * 4) * b) * wave * 2) + np.cos(Y * f)
        elif mode == 14:
            label = "Radar"
            z = np.mod(h / tau + r * b + u(), 1) + r * c
        elif mode == 15:
            label = "Orbit"
            z = np.abs(np.mod(r * f * 0.6 + u(), 1) - 0.5) + b * Y * 0.4
        elif mode == 16:
            label = "Polyfold"
            z = np.minimum.reduce(
                [
                    np.abs(X * u(-2, 2) + Y * u(-2, 2) + u(-1, 1))
                    for _ in range(integer(3, 8))
                ]
            )
        else:
            label = "Mosaic"
            z = (
                np.sin(f * X) * np.cos(wave * Y)
                + np.sin(f * Y) * np.cos(X * wave)
                + b * X
            )
        if u() < 0.5:
            z = -z
        # Equal area per unit time, including the edges of asymmetric fields.
        rank = z.ravel().argsort().argsort().reshape(z.shape) / z.size
        field = (rank * 255 + 0.5).astype("u1")
        pools.append((rank.reshape(12, 4, 20, 4).mean((1, 3)), label, field.tobytes()))
    picks = spaced(pools, 768, "transitions")
    pack("wipes", [x[1] for x in picks])
    save("wipes", [x[0] for x in picks])


def grade():
    # 9x9x9 RGB colour transforms. Curves are constrained on the neutral
    # axis, with separate continuous hue response and split tone anchors.
    r, g, b = np.mgrid[0:1:9j, 0:1:9j, 0:1:9j]
    layer = np.stack([r, g, b], axis=-1)
    l = layer @ np.array([0.25, 0.65, 0.1])
    c = layer - l[..., None]
    h = np.arctan2(g - b, r - (g + b) / 2)
    pool = []
    for i in range(1750):
        lift = u(-0.145, 0.12)
        gamma = u(0.64, 1.65)
        toe = u(0.02, 0.24, 3)
        white = u(0.77, 1.07, 3)
        contrast = u(0.7, 1.45)
        if u() < 0.24:
            # A duotone through an independent third or fourth pigment.
            n = integer(3, 6)
            knots = np.linspace(0, 1, n)
            pigments = u(0, 1, (n, 3)) * 0.71 + 0.29 * knots[:, None]
            pigments[0] *= 0.38
            pigments[-1] = 0.65 + 0.35 * pigments[-1]
            X = np.stack(
                [np.interp(l**gamma, knots, pigments[:, k]) for k in range(3)], -1
            )
            label = "Tritone" if n == 3 else "Poster ink"
        else:
            curve = (l**gamma - 0.5) * contrast + 0.5 + lift
            v = np.clip(curve, 0, 1)[..., None]
            tint = toe + (white - toe) * v + u(-0.12, 0.12, 3) * 4 * v * (1 - v)
            sat = u(0.25, 1.75)
            turn = u(-0.36, 0.36)
            H = turn + u(-0.38, 0.38) * np.sin(h * integer(1, 4) + u(0, tau))
            power = sat + u(-0.48, 0.48) * np.cos(h * integer(1, 4) + u(0, tau))
            rotation = (
                c * np.cos(H)[..., None]
                + (np.roll(c, 1, -1) - np.roll(c, -1, -1))
                * (np.sin(H) / np.sqrt(3))[..., None]
            )
            X = tint + rotation * power[..., None]
            label = (
                "Noir"
                if sat < 0.44
                else "Chroma"
                if sat > 1.39
                else "Twilight"
                if gamma > 1.31
                else "Pastel"
                if gamma < 0.84
                else "Amber"
                if toe[0] > toe[2]
                else "Marine"
            )
        X = np.clip(X, 0, 1)
        pool.append((X[::2, ::2, ::2], label, (X * 255 + 0.5).astype("u1").tobytes()))
    grades = spaced(pool, 384, "colour")
    # Spatial lenses. Store vector displacements rather than a cosmetic filter.
    y, x = np.mgrid[-1:1:26j, -1:1:40j]
    pool = []
    for i in range(1900):
        k = integer(0, 10)
        a, b = u(-0.64, 0.64, 2)
        r = np.hypot(x - a, y - b)
        h = np.arctan2(y - b, x - a)
        n = u(2, 10)
        if k == 0:
            name = "Gravity"
            H = h + u(-3, 3) * np.exp(-r * r * u(0.9, 4))
            X, Y = (np.cos(H) - np.cos(h)) * r, (np.sin(H) - np.sin(h)) * r
        elif k == 1:
            name = "Liquid"
            X = np.cos(n * x + b * 3 + np.sin(y * n)) * u(0.06, 0.36)
            Y = np.sin(n * y + a * 3 + np.cos(x * n)) * u(0.06, 0.36)
        elif k == 2:
            name = "Fracture"
            i = np.floor((y + u(-0.6, 0.6) * x + 1.7) * n).astype(int)
            X = u(-0.46, 0.46, 42)[i]
            Y = u(-0.21, 0.21, 42)[i]
        elif k == 3:
            name = "Kaleido"
            H = np.abs(np.mod(h * n + 2 * a, tau) - np.pi) / n + b * 5
            X, Y = np.cos(H) * r * 0.7 - x, np.sin(H) * r * 0.7 - y
        elif k == 4:
            name = "Echo"
            X = np.sin(r * n * 1.6) * np.cos(h) * u(0.1, 0.42)
            Y = np.sin(r * n * 1.6) * np.sin(h) * u(0.1, 0.42)
        elif k == 5:
            name = "Folds"
            X, Y = np.abs(x - a) + b - x, np.abs(y - b) + a - y
        elif k == 6:
            name = "Refraction"
            X = np.sin(n * 2 * (x + a * y)) * u(0.08, 0.36)
            Y = np.cos(n * 2 * (y + b * x)) * u(0.08, 0.36)
        elif k == 7:
            name = "Ripple"
            X = np.cos(y * n + 3 * b) * u(0.09, 0.45)
            Y = np.sin(x * n + 4 * a) * u(0.09, 0.45)
        elif k == 8:
            name = "Vapor"
            X, Y = np.sin(r * n + h * 2) * 0.27, np.cos(r * n - h * 3) * 0.25
        else:
            name = "Tectonic"
            X, Y = np.zeros_like(x), np.zeros_like(y)
            for _ in range(integer(2, 6)):
                l = np.where(x * u(-2, 2) + y * u(-2, 2) > u(-1, 1), 1, -1)
                X += l * u(-0.22, 0.22)
                Y += l * u(-0.22, 0.22)
        V = np.clip(np.stack([X, Y], -1), -1, 1)
        pool.append((V[::2, ::2], name, (V * 126 + 128).round().astype("u1").tobytes()))
    lenses = spaced(pool, 384, "lenses")
    picks = [x for pair in zip(grades, lenses) for x in pair]
    pack("optics", [x[1] for x in picks])
    save("optics", [x[0] for x in picks])


def typeset(caption):
    # Explore gesture space and keep the farthest paths, measuring positions,
    # baselines, rotation and occupied area. No fonts, art, palette, name or
    # duration enter this selection. Each caption path restarts on word onset.
    pool = []
    for _ in range(4500):
        nodes = integer(3, 7)
        t = np.linspace(0, 1, nodes)
        a = u(0, tau)
        angle = a + np.cumsum(u(-1.8, 1.8, nodes))
        radial = u(0.35, 1.35, nodes) * (1 - t) ** 1.2
        x = radial * np.cos(angle)
        y = radial * np.sin(angle)
        roll = u(-1, 1, nodes) * (1 - t)
        size = u(-1, 0.8, nodes) * (1 - t)
        # Integrated cubic trajectories, straight through the final point.
        s = np.linspace(0, 1, 9)[:, None]
        from math import comb

        W = (
            np.array([comb(nodes - 1, i) for i in range(nodes)])
            * s ** np.arange(nodes)
            * (1 - s) ** np.arange(nodes)[::-1]
        )
        path = W @ np.stack([x, y, roll, size], -1)
        # A freehand contour is generated around a safe area for the type.
        # Dense points support flares and torn edges without touching glyphs.
        n = int(integer(5, 15))
        upper, lower = u(0, 1, (2, n))
        left, right = u(-1, 1, 2)
        points = [[float(v), float(w)] for v, w in zip(np.linspace(0, 1, n), upper)]
        points += [[1.055 + right * 0.09, 0.5]]
        points += [
            [float(v), 1 + float(w)] for v, w in zip(np.linspace(1, 0, n), lower)
        ]
        points += [[-0.055 + left * 0.09, 0.5]]
        pool.append(
            (
                path,
                dict(
                    path=np.round(path, 4).tolist(),
                    outline=np.round(points, 4).tolist(),
                ),
            )
        )
    key = "captions" if caption else "templates"
    picks = spaced(pool, 768, key)
    save(key, [x[0] for x in picks])


def artwork(file):
    j = json.loads(Path(file).read_text(encoding="utf8"))
    choice = []
    for group in [
        "Activities",
        "Food & Drink",
        "Animals & Nature",
        "Travel & Places",
        "Objects",
        "Smileys & Emotion",
    ]:
        for name in j["categories"][group]:
            if re.search(
                "^(1st-|2nd-|3rd-|middle-finger|pile-of-poo|flag-|face-|cigarette|bomb|gun|pistol|blood|coffin|headstone|smiling-face|angry-face|man-|woman-|troll|kiss-|couple-)|-heart$|skin-tone|ninja|skull",
                name,
            ):
                continue
            if name in j["icons"]:
                choice.append((name, group))
    rng.shuffle(choice)
    # Place a range of film, music, food, nature and sport topics at the front.
    first = "rocket sparkles butterfly headphones film-frames high-voltage fire mountain camera-with-flash rainbow planet-with-rings crescent-moon clapper-board penguin wrapped-gift memo artist-palette baseball sun-with-face hot-beverage cherry-blossom crown ice-cream microphone globe-showing-europe-africa".split()
    choice.sort(key=lambda v: first.index(v[0]) if v[0] in first else 999)
    distinct = {}
    for name, group in choice:
        distinct.setdefault(j["icons"][name]["body"], (name, group))
    chosen = list(distinct.values())[:768]
    assert len(chosen) == 768
    save("artwork", [[n.replace("-", " ").title(), g] for n, g in chosen])
    blobs = []
    for n, g in chosen:
        body = j["icons"][n]["body"]
        assert not re.search("href=.[^#]", body) and "<script" not in body
        blobs.append(
            (
                '<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">'
                + body
                + "</svg>"
            ).encode()
        )
    pack("stickers", blobs)


if __name__ == "__main__":
    artwork(sys.argv[1])
    flow()
    grade()
    typeset(True)
    typeset(False)
    save("distances", report)
