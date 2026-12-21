#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
import zipfile
from pathlib import Path

out = Path("fixtures/android/test.epub")
out.parent.mkdir(parents=True, exist_ok=True)
container = """<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"""
opf = """<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="id">urn:uuid:fixture</dc:identifier>
    <dc:title>Fixture Book</dc:title>
    <dc:language>en</dc:language>
  </metadata>
  <manifest>
    <item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine><itemref idref="c1"/></spine>
</package>"""
ch1 = """<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><body>
  <p>Emulator fixture paragraph visible in the reader.</p>
  <p>Second paragraph for pagination checks.</p>
</body></html>"""

with zipfile.ZipFile(out, "w") as z:
    z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    for name, body in [
        ("META-INF/container.xml", container),
        ("OEBPS/content.opf", opf),
        ("OEBPS/text/ch1.xhtml", ch1),
    ]:
        z.writestr(name, body)
print(f"Wrote {out}")

second = Path("fixtures/android/second.epub")
opf2 = opf.replace("Fixture Book", "Second Fixture")
ch2 = ch1.replace("Emulator fixture", "Second book warm-open fixture")
with zipfile.ZipFile(second, "w") as z:
    z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    for name, body in [
        ("META-INF/container.xml", container),
        ("OEBPS/content.opf", opf2),
        ("OEBPS/text/ch1.xhtml", ch2),
    ]:
        z.writestr(name, body)
print(f"Wrote {second}")
PY