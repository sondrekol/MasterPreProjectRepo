#!/usr/bin/env python3
"""
fetch_dataset.py - download the CustomSet binaries into ResultGeneration/CustomSet/.

The binaries (2148 ELF files in 31 ISA folders) are attached to the GitHub release
"Dataset" of this repository. The labels (one metadata.json per ISA folder) are kept in
the repository itself, so they are already in CustomSet/ after a clone; this script only
adds the binaries next to them.

    python3 fetch_dataset.py              download, check SHA-256, unpack
    python3 fetch_dataset.py --keep       keep CustomSet.tar.xz after unpacking
    python3 fetch_dataset.py --archive F  unpack a copy you already downloaded

Needs only Python 3.8+ (standard library). Existing files in CustomSet/ are left
alone, except binaries that differ from the archive, which are replaced.
"""

import argparse
import hashlib
import sys
import tarfile
import urllib.request
from pathlib import Path

URL = "https://github.com/sondrekol/MasterPreProjectRepo/releases/download/Dataset/CustomSet.tar.xz"
SHA256 = "06ae0c5d349b4e12e53fc5956c8afb755291444a75c1e68ab7306f3b63ad51ec"
EXPECTED_FILES = 2148      # 16 Debian folders x 123 + 15 Bootlin folders x 12
EXPECTED_FOLDERS = 31

HERE = Path(__file__).resolve().parent          # ResultGeneration/
TOP = "CustomSet"                               # top-level folder inside the archive


def sha256_of(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def download(url: str, dest: Path):
    tmp = dest.with_name(dest.name + ".part")
    req = urllib.request.Request(url, headers={"User-Agent": "fetch-dataset"})
    with urllib.request.urlopen(req, timeout=60) as r, open(tmp, "wb") as out:
        total = int(r.headers.get("Content-Length") or 0)
        done = 0
        while True:
            chunk = r.read(1 << 20)
            if not chunk:
                break
            out.write(chunk)
            done += len(chunk)
            if total:
                print(f"\r  {done / 1e6:6.0f} / {total / 1e6:.0f} MB", end="", flush=True)
    print()
    tmp.replace(dest)


def safe_members(tf: tarfile.TarFile):
    """Yield only plain files and folders under CustomSet/, with no absolute paths,
    no '..' and no links, so a damaged or altered archive cannot write elsewhere."""
    for m in tf:
        parts = Path(m.name).parts
        if not parts or parts[0] != TOP or m.name.startswith("/") or ".." in parts:
            print(f"  skipped unexpected entry: {m.name}")
            continue
        if not (m.isfile() or m.isdir()):
            print(f"  skipped non-file entry: {m.name}")
            continue
        if Path(m.name).name in (".DS_Store", "metadata.json") or Path(m.name).name.startswith("._"):
            continue  # labels come from the repository, not the archive
        yield m


def main():
    ap = argparse.ArgumentParser(description="Download the CustomSet binaries.")
    ap.add_argument("--archive", type=Path, help="use an already downloaded CustomSet.tar.xz")
    ap.add_argument("--keep", action="store_true", help="keep the archive after unpacking")
    args = ap.parse_args()

    archive = args.archive or HERE / "CustomSet.tar.xz"
    if args.archive is None and not (archive.exists() and sha256_of(archive) == SHA256):
        print(f"Downloading {URL}")
        download(URL, archive)

    print("Checking SHA-256 ...")
    got = sha256_of(archive)
    if got != SHA256:
        sys.exit(f"error: SHA-256 mismatch\n  expected {SHA256}\n  got      {got}\n"
                 f"The download is incomplete or the release file has changed.")

    print(f"Unpacking into {HERE / TOP}/ ...")
    n = 0
    with tarfile.open(archive, "r:xz") as tf:
        members = list(safe_members(tf))
        for m in members:
            if m.isfile():
                n += 1
        try:
            tf.extractall(HERE, members=members, filter="data")
        except TypeError:  # Python < 3.12 has no filter argument; members are already checked
            tf.extractall(HERE, members=members)

    folders = [d for d in (HERE / TOP).iterdir() if d.is_dir()]
    no_labels = sorted(d.name for d in folders if not (d / "metadata.json").is_file())
    print(f"{n} binaries in {len(folders)} folders.")
    if n != EXPECTED_FILES or len(folders) < EXPECTED_FOLDERS:
        print(f"warning: expected {EXPECTED_FILES} binaries in {EXPECTED_FOLDERS} folders")
    if no_labels:
        print(f"warning: no metadata.json in {len(no_labels)} folders ({', '.join(no_labels[:5])}"
              f"{', ...' if len(no_labels) > 5 else ''}). They should come with the repository.")

    if not args.keep and args.archive is None:
        archive.unlink()
    print("Done.")


if __name__ == "__main__":
    main()
