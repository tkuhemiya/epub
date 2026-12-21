#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
OUT_DIR="target/android-fixtures"
mkdir -p "${OUT_DIR}"
python3 - "${OUT_DIR}" <<'PY'
import zipfile
import sys
from pathlib import Path

out_dir = Path(sys.argv[1])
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

def write_epub(path: Path, title: str, body: str) -> None:
    opf_doc = opf.replace("Fixture Book", title)
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
        for name, content in [
            ("META-INF/container.xml", container),
            ("OEBPS/content.opf", opf_doc),
            ("OEBPS/text/ch1.xhtml", body),
        ]:
            z.writestr(name, content)
    print(f"Wrote {path}")

write_epub(out_dir / "test.epub", "Fixture Book", ch1)
write_epub(
    out_dir / "second.epub",
    "Second Fixture",
    ch1.replace("Emulator fixture", "Second book warm-open fixture"),
)
PY