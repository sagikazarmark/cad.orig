"""Verify the exact recorded private exchange on disk, without a build or extraction."""
from hashlib import sha256
from io import BytesIO
import os
from pathlib import Path
from zipfile import ZipFile

if not __debug__:
    raise SystemExit("Require assertions")
root = Path("docs/m5-followups/evidence")
digest, name = (root / "handoff.sha256").read_text().split()
path = Path(os.environ.get("BUNDLE", name))
data = path.read_bytes()
assert sha256(data).hexdigest() == digest, "Different archive"
manifest = (root / "members.sha256").read_bytes()
entries = {name: h for h, name in (line.split() for line in manifest.decode().splitlines())}
with ZipFile(BytesIO(data)) as archive:
    assert not archive.comment and archive.namelist() == sorted([*entries, "SHA256SUMS"])
    assert archive.read("SHA256SUMS") == manifest
    for member, expected in entries.items():
        payload = archive.read(member)
        assert sha256(payload).hexdigest() == expected, member
        if member.endswith(".3mf"):
            with ZipFile(BytesIO(payload)) as core:
                assert sorted(core.namelist()) == ["3D/3dmodel.model", "[Content_Types].xml", "_rels/.rels"]
                assert not core.comment and core.testzip() is None
        elif member.endswith(".zip"):
            with ZipFile(BytesIO(payload)) as plates:
                assert plates.namelist() == ["plate-001.3mf", "plate-002.3mf"]
                for plate in plates.namelist():
                    assert plates.read(plate) == archive.read("geometry/small/" + plate)
print(f"{path.name}: {len(entries)} checked members plus manifest, {len(data)} bytes, SHA-256 {digest}")
