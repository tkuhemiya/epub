#!/usr/bin/env python3
"""Generate a deterministic, resource-intensive stress-test EPUB 3 (stdlib only).

Includes:
- 25 dense chapters (~160k words, >1.1 MB XHTML) with rich inline markup, lists,
  blockquotes, tables, footnotes, and internal anchor links
- 8 high-resolution PNG artwork plates (1600x2200 / 1920x1440)
- 12 complex SVG vector diagrams (flowcharts, architecture graphs, dense charts)
- A thorough stylesheet exercising folio-doc's supported CSS subset
"""

from __future__ import annotations

import math
import os
import random
import struct
import sys
import zipfile
import zlib

DEFAULT_OUT = "corpus/stress-heavy.epub"

WORDS = (
    "algorithm architecture bandwidth baseline buffer cache calibration cascade "
    "chapter chroma contrast corpus cursor diagram typography layout pagination "
    "paragraph margin luminance latency memory metric pipeline profile render "
    "resolution retina scroll serif shader snapshot spine stream surface "
    "texture throughput timeline vector viewport weight wordmark glyph kerning "
    "hyphenation optical baseline stability reading session endurance energy "
    "thermal frame pacing cadence budget headroom responsiveness smoothness "
    "contrast dark sepia night light illustration plate footnote anchor link "
    "catalog library index folio archive manuscript binding folio edge margin "
    "measure rhythm leading indent ragged justify balance density harmonic "
    "frequency gradient spectrum polygon spline vertex lattice matrix tensor "
    "signal filter sample quantize compress decompress deflate verify assert "
    "monotonic deterministic reproducible benchmark stress torture saturation "
    "allocation retention lifetime fragment coalescing eviction pressure"
).split()

PALETTES = [
    ((22, 34, 58), (229, 138, 72), (244, 232, 206)),
    ((18, 48, 44), (92, 186, 158), (228, 244, 236)),
    ((46, 20, 40), (214, 92, 128), (246, 228, 236)),
    ((32, 30, 26), (196, 158, 92), (245, 240, 228)),
    ((16, 24, 52), (88, 148, 232), (224, 236, 250)),
    ((48, 28, 18), (224, 168, 84), (248, 238, 218)),
    ((24, 24, 34), (168, 128, 224), (236, 230, 248)),
    ((20, 42, 32), (144, 204, 108), (236, 246, 224)),
]


def png_chunk(tag: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(tag + data) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)


def make_png(width: int, height: int, palette_idx: int) -> bytes:
    """Fast procedural high-resolution PNG (RGB8) with smooth gradients & rings."""
    c0, c1, c2 = PALETTES[palette_idx % len(PALETTES)]
    # Precompute 1D radial/sinusoidal lookup tables for speed.
    cx, cy = width * (0.42 + (palette_idx % 3) * 0.08), height * (0.38 + (palette_idx % 2) * 0.14)
    inv_w = 1.0 / width
    inv_h = 1.0 / height
    sin_x = [math.sin(x * 0.018 + palette_idx) for x in range(width)]
    cos_x = [math.cos(x * 0.007 - palette_idx * 0.5) for x in range(width)]
    dx2 = [(x - cx) * (x - cx) for x in range(width)]

    raw = bytearray()
    ring_scale = 0.032 + (palette_idx % 4) * 0.007
    for y in range(height):
        raw.append(0)  # filter type None
        ty = y * inv_h
        sy = math.sin(y * 0.015 + palette_idx * 0.7)
        dy2 = (y - cy) * (y - cy)
        row = bytearray(width * 3)
        base_r = int(c0[0] + (c1[0] - c0[0]) * ty * 0.65)
        base_g = int(c0[1] + (c1[1] - c0[1]) * ty * 0.65)
        base_b = int(c0[2] + (c1[2] - c0[2]) * ty * 0.65)
        for x in range(width):
            tx = x * inv_w
            dist = math.sqrt(dx2[x] + dy2)
            wave = 0.5 + 0.5 * math.sin(dist * ring_scale + sin_x[x] * 1.4 + sy * 1.4)
            band = 0.5 + 0.5 * cos_x[x] * sy
            mix = 0.55 * wave + 0.45 * band
            # Blend base gradient with accent + highlight rings
            if mix > 0.68:
                t = (mix - 0.68) / 0.32
                r = int(base_r + (c2[0] - base_r) * t)
                g = int(base_g + (c2[1] - base_g) * t)
                b = int(base_b + (c2[2] - base_b) * t)
            else:
                t = mix / 0.68 * (0.4 + 0.6 * tx)
                r = int(base_r + (c1[0] - base_r) * t)
                g = int(base_g + (c1[1] - base_g) * t)
                b = int(base_b + (c1[2] - base_b) * t)
            off = x * 3
            row[off] = r if r < 256 else 255
            row[off + 1] = g if g < 256 else 255
            row[off + 2] = b if b < 256 else 255
        raw.extend(row)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", ihdr)
        + png_chunk(b"IDAT", zlib.compress(bytes(raw), level=6))
        + png_chunk(b"IEND", b"")
    )


def make_svg(idx: int, rng: random.Random) -> str:
    """Complex vector diagram mixing gridlines, nodes, bezier curves, and bars."""
    w, h = 900, 560
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">',
        f'<rect x="0" y="0" width="{w}" height="{h}" fill="#f7f5f0" stroke="#222" stroke-width="2"/>',
        f'<text x="28" y="38" font-family="serif" font-size="22" fill="#1a1a1a">'
        f"Diagram {idx + 1}: Subsystem Latency &amp; Pipeline Topology</text>",
    ]
    # Dense coordinate grid
    for gx in range(60, 860, 40):
        parts.append(f'<line x1="{gx}" y1="70" x2="{gx}" y2="330" stroke="#ddd" stroke-width="1"/>')
    for gy in range(70, 340, 26):
        parts.append(f'<line x1="60" y1="{gy}" x2="860" y2="{gy}" stroke="#ddd" stroke-width="1"/>')

    # Multi-series curves (dense polyline / cubic paths)
    colors = ["#1b4f72", "#b03a2e", "#1e8449"]
    for s_idx, col in enumerate(colors):
        pts = []
        for i in range(41):
            x = 60 + i * 20
            val = 190 + 75 * math.sin(i * 0.24 + idx * 0.6 + s_idx * 1.4) + rng.uniform(-22, 22)
            pts.append(f"{x:.1f},{max(80, min(320, val)):.1f}")
        parts.append(f'<polyline fill="none" stroke="{col}" stroke-width="2.5" points="{" ".join(pts)}"/>')

    # Bar histogram overlay
    for b_idx in range(18):
        bh = rng.randint(24, 150)
        bx = 72 + b_idx * 43
        parts.append(
            f'<rect x="{bx}" y="{330 - bh}" width="18" height="{bh}" '
            f'fill="#1a1a1a" fill-opacity="0.12" stroke="#1a1a1a" stroke-width="0.8"/>'
        )

    # Flowchart node graph in lower panel
    nodes = []
    for layer in range(4):
        count = 3 + ((layer + idx) % 2)
        for n in range(count):
            nx = 90 + layer * 205
            ny = 375 + n * (150 // count)
            nodes.append((layer, nx, ny))
            parts.append(
                f'<rect x="{nx}" y="{ny}" width="128" height="32" rx="6" '
                f'fill="#fff" stroke="#1a1a1a" stroke-width="1.6"/>'
                f'<text x="{nx + 64}" y="{ny + 21}" text-anchor="middle" '
                f'font-family="sans-serif" font-size="11" fill="#1a1a1a">Stage {layer}.{n}</text>'
            )
    for l0, x0, y0 in nodes:
        for l1, x1, y1 in nodes:
            if l1 == l0 + 1 and rng.random() < 0.65:
                mx = (x0 + 128 + x1) * 0.5
                parts.append(
                    f'<path d="M {x0 + 128} {y0 + 16} C {mx:.1f} {y0 + 16}, {mx:.1f} {y1 + 16}, '
                    f'{x1} {y1 + 16}" fill="none" stroke="#444" stroke-width="1.2"/>'
                )
    parts.append("</svg>")
    return "\n".join(parts)


def make_sentence(rng: random.Random, min_words: int = 10, max_words: int = 24) -> str:
    n = rng.randint(min_words, max_words)
    ws = [rng.choice(WORDS) for _ in range(n)]
    ws[0] = ws[0].capitalize()
    return " ".join(ws) + "."


def make_paragraph(rng: random.Random, chapter_idx: int, para_idx: int) -> str:
    sentences = [make_sentence(rng) for _ in range(rng.randint(4, 7))]
    # Sprinkle inline emphasis, small-caps, superscript footnote refs, internal links.
    if len(sentences) >= 2:
        words = sentences[1].split()
        if len(words) >= 5:
            words[2] = f"<em>{words[2]}</em>"
            words[4] = f"<strong>{words[4]}</strong>"
            sentences[1] = " ".join(words)
    if para_idx % 9 == 0:
        note_id = f"fn-{chapter_idx}-{para_idx}"
        sentences.append(
            f'See note <a epub:type="noteref" href="#{note_id}"><sup>[{para_idx}]</sup></a> '
            f"for measured frame headroom."
        )
    cls = ' class="drop"' if para_idx == 1 else ""
    return f'<p id="c{chapter_idx}-p{para_idx}"{cls}>{" ".join(sentences)}</p>'


def make_chapter(
    idx: int,
    rng: random.Random,
    num_paragraphs: int,
    plate_file: str | None,
    diagram_files: list[str],
) -> str:
    title = f"Chapter {idx + 1}: Rendering &amp; Resource Study {idx + 1}"
    body = [
        f'<h1 id="ch-{idx + 1}">{title}</h1>',
        f'<p class="lead"><em>{make_sentence(rng, 14, 22)}</em></p>',
    ]
    if plate_file is not None:
        body.append(
            f'<figure class="plate">'
            f'<img src="images/{plate_file}" alt="High-resolution plate for chapter {idx + 1}"/>'
            f"<figcaption>Plate {idx + 1}: Synthetic 24-bit color test artwork.</figcaption>"
            f"</figure>"
        )
    for p in range(1, num_paragraphs + 1):
        body.append(make_paragraph(rng, idx + 1, p))
        if p % 18 == 0:
            body.append(f'<h2>Section {idx + 1}.{p // 18}</h2>')
        if p % 27 == 0:
            body.append(
                f'<blockquote><p>{make_sentence(rng, 16, 28)}</p></blockquote>'
            )
        if p % 35 == 0:
            items = "".join(f"<li>{make_sentence(rng, 6, 14)}</li>" for _ in range(5))
            body.append(f"<ul>{items}</ul>")
        if p == num_paragraphs // 2 and diagram_files:
            for dfile in diagram_files:
                body.append(
                    f'<figure class="diagram">'
                    f'<img src="diagrams/{dfile}" alt="Vector diagram {dfile}"/>'
                    f"<figcaption>Figure: Complex vector topology ({dfile}).</figcaption>"
                    f"</figure>"
                )
    # Append footnote aside blocks referenced by the chapter
    notes = []
    for p in range(9, num_paragraphs + 1, 9):
        note_id = f"fn-{idx + 1}-{p}"
        notes.append(f'<aside id="{note_id}" epub:type="footnote"><p>{make_sentence(rng, 8, 16)}</p></aside>')
    body.extend(notes)

    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<html xmlns="http://www.w3.org/1999/xhtml" '
        'xmlns:epub="http://www.idpf.org/2007/ops" xml:lang="en">\n'
        f'<head><title>{title}</title>'
        '<link rel="stylesheet" type="text/css" href="style.css"/></head>\n'
        f'<body>\n{chr(10).join(body)}\n</body>\n</html>\n'
    )


CSS = """
body { font-family: serif; line-height: 1.48; margin: 0; padding: 0; }
h1 { font-size: 1.6em; margin: 1.2em 0 0.6em; text-align: center; page-break-before: always; }
h2 { font-size: 1.25em; margin: 1.1em 0 0.45em; font-weight: bold; }
p { margin: 0; text-indent: 1.25em; }
p.lead { text-indent: 0; margin: 0.6em 0 1em; text-align: center; }
p.drop { text-indent: 0; }
blockquote { margin: 0.9em 1.6em; font-style: italic; }
ul { margin: 0.7em 0 0.7em 1.5em; }
li { margin-bottom: 0.25em; }
figure { margin: 1.0em 0; text-align: center; }
figure img { max-width: 100%; height: auto; }
figcaption { font-size: 0.85em; margin-top: 0.35em; font-style: italic; }
aside { font-size: 0.88em; margin-top: 0.8em; border-top: 1px solid #ccc; padding-top: 0.4em; }
sup { font-size: 0.72em; }
a { text-decoration: none; }
"""


PROFILES = {
    "small": {
        "out": "corpus/perf-small.epub",
        "seed": 20261201,
        "chapters": 3,
        "paragraphs": 15,
        "plates": [],
        "diagrams": 1,
        "uid": "urn:folio:perf-small-v1",
        "title": "Folio Small Fixture",
    },
    "large": {
        "out": "corpus/perf-large.epub",
        "seed": 20261202,
        "chapters": 12,
        "paragraphs": 55,
        "plates": [(1200, 1600), (1440, 1080), (1200, 1600)],
        "diagrams": 4,
        "uid": "urn:folio:perf-large-v1",
        "title": "Folio Large Fixture",
    },
    "stress": {
        "out": DEFAULT_OUT,
        "seed": 20261221,
        "chapters": 25,
        "paragraphs": 85,
        "plates": [(1600, 2200) if i % 2 == 0 else (1920, 1440) for i in range(8)],
        "diagrams": 12,
        "uid": "urn:folio:stress-heavy-v1",
        "title": "Folio Stress Benchmark Anthology",
    },
}


def main() -> int:
    profile_name = "stress"
    out_override = None
    args = sys.argv[1:]
    i = 0
    while i < len(args):
        if args[i] == "--profile" and i + 1 < len(args):
            profile_name = args[i + 1]
            i += 2
        elif args[i].startswith("--profile="):
            profile_name = args[i].split("=", 1)[1]
            i += 1
        elif out_override is None and not args[i].startswith("-"):
            out_override = args[i]
            i += 1
        else:
            print(f"usage: {sys.argv[0]} [--profile small|large|stress] [out.epub]", file=sys.stderr)
            return 2

    if profile_name not in PROFILES:
        print(f"unknown profile: {profile_name} (choose small, large, or stress)", file=sys.stderr)
        return 2
    cfg = PROFILES[profile_name]
    out_path = out_override or cfg["out"]
    os.makedirs(os.path.dirname(out_path) or ".", exist_ok=True)
    rng = random.Random(cfg["seed"])

    num_chapters = cfg["chapters"]
    plate_specs = cfg["plates"]
    num_plates = len(plate_specs)
    num_diagrams = cfg["diagrams"]
    paragraphs_per_chapter = cfg["paragraphs"]

    manifest_items = [
        '<item id="style" href="style.css" media-type="text/css"/>',
        '<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>',
    ]
    spine_items = []
    nav_items = []

    with zipfile.ZipFile(out_path, "w") as zf:
        # EPUB spec: mimetype must be first and stored uncompressed.
        zf.writestr("mimetype", b"application/epub+zip", compress_type=zipfile.ZIP_STORED)
        zf.writestr(
            "META-INF/container.xml",
            '<?xml version="1.0" encoding="utf-8"?>'
            '<container version="1.0" xmlns="urn:oasis:names:ns:container">'
            '<rootfiles><rootfile full-path="OEBPS/content.opf" '
            'media-type="application/oebps-package+xml"/></rootfiles></container>',
            compress_type=zipfile.ZIP_DEFLATED,
        )
        zf.writestr("OEBPS/style.css", CSS, compress_type=zipfile.ZIP_DEFLATED)

        for i, (pw, ph) in enumerate(plate_specs):
            name = f"plate-{i + 1:02d}.png"
            zf.writestr(f"OEBPS/images/{name}", make_png(pw, ph, i), compress_type=zipfile.ZIP_STORED)
            props = ' properties="cover-image"' if i == 0 else ""
            manifest_items.append(
                f'<item id="img-{i + 1:02d}" href="images/{name}" media-type="image/png"{props}/>'
            )

        for i in range(num_diagrams):
            name = f"diagram-{i + 1:02d}.svg"
            zf.writestr(f"OEBPS/diagrams/{name}", make_svg(i, rng), compress_type=zipfile.ZIP_DEFLATED)
            manifest_items.append(
                f'<item id="svg-{i + 1:02d}" href="diagrams/{name}" media-type="image/svg+xml"/>'
            )

        for i in range(num_chapters):
            plate = f"plate-{(i // 3) + 1:02d}.png" if i % 3 == 0 and (i // 3) < num_plates else None
            diagrams = [f"diagram-{(i % num_diagrams) + 1:02d}.svg"] if i % 2 == 0 else []
            ch_file = f"chapter-{i + 1:02d}.xhtml"
            zf.writestr(
                f"OEBPS/{ch_file}",
                make_chapter(i, rng, paragraphs_per_chapter, plate, diagrams),
                compress_type=zipfile.ZIP_DEFLATED,
            )
            manifest_items.append(
                f'<item id="ch-{i + 1:02d}" href="{ch_file}" media-type="application/xhtml+xml"/>'
            )
            spine_items.append(f'<itemref idref="ch-{i + 1:02d}"/>')
            nav_items.append(f'<li><a href="{ch_file}">Chapter {i + 1}</a></li>')

        nav = (
            '<?xml version="1.0" encoding="utf-8"?>'
            '<html xmlns="http://www.w3.org/1999/xhtml" '
            'xmlns:epub="http://www.idpf.org/2007/ops" xml:lang="en">'
            '<head><title>Contents</title></head><body>'
            f'<nav epub:type="toc"><h1>Contents</h1><ol>{"".join(nav_items)}</ol></nav>'
            "</body></html>"
        )
        zf.writestr("OEBPS/nav.xhtml", nav, compress_type=zipfile.ZIP_DEFLATED)

        opf = (
            '<?xml version="1.0" encoding="utf-8"?>'
            '<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">'
            '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">'
            f'<dc:identifier id="uid">{cfg["uid"]}</dc:identifier>'
            f'<dc:title>{cfg["title"]}</dc:title>'
            '<dc:creator>Folio Perf Suite</dc:creator>'
            '<dc:language>en</dc:language>'
            '<meta property="dcterms:modified">2026-12-21T00:00:00Z</meta>'
            "</metadata>"
            f'<manifest>{"".join(manifest_items)}</manifest>'
            f'<spine>{"".join(spine_items)}</spine>'
            "</package>"
        )
        zf.writestr("OEBPS/content.opf", opf, compress_type=zipfile.ZIP_DEFLATED)

    size_mb = os.path.getsize(out_path) / (1024 * 1024)
    print(f"Generated {out_path} ({size_mb:.2f} MiB): {num_chapters} chapters, {num_plates} plates, {num_diagrams} SVG diagrams")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
