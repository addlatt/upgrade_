#!/bin/sh
# Build cabextract, static, so the same file runs on every Linux (like
# settle-in and wimlib-imagex). "Go back to Windows" reads Microsoft's own
# catalog of Windows files (products.cab, the file its Media Creation Tool
# reads), and that cabinet is LZX-compressed (seen 2026-09-29, RISKS R33).
#
# cabextract (with its bundled libmspack) is GPL-3.0-or-later, the same
# licence as this project. The source tarball is pinned by SHA-256; the same
# hash is in Debian's cabextract_1.11-2.dsc (read 2026-09-29).
#
#   settle-in/tools/build-cabextract.sh OUTDIR     -> OUTDIR/cabextract
set -eu
VER=1.11
SHA=b5546db1155e4c718ff3d4b278573604f30dd64c3c5bfd4657cd089b823a3ac6
OUT=${1:?usage: build-cabextract.sh OUTDIR}
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
# Two sources for the same bytes: the author's site, then Debian's copy of the
# upstream tarball (its SHA-256 matched on 2026-12-16). The author's site was
# unreachable from GitHub that day and the kit could not be built. The hash
# check below guards whichever one answers.
got=
for URL in \
    "https://www.cabextract.org.uk/cabextract-$VER.tar.gz" \
    "https://deb.debian.org/debian/pool/main/c/cabextract/cabextract_$VER.orig.tar.gz"
do
    if curl -fsSL --connect-timeout 20 --retry 2 -o "$WORK/cabextract.tar.gz" "$URL"; then got=1; break; fi
    echo "build-cabextract: could not fetch $URL" >&2
done
[ -n "$got" ] || { echo "build-cabextract: no source for the tarball answered; not building" >&2; exit 1; }
echo "$SHA  $WORK/cabextract.tar.gz" | sha256sum -c - >/dev/null || { echo "build-cabextract: the tarball's SHA-256 is wrong; not building" >&2; exit 1; }
tar -xzf "$WORK/cabextract.tar.gz" -C "$WORK"
cd "$WORK/cabextract-$VER"
./configure LDFLAGS=-static >/dev/null
make -j"$(nproc)" >/dev/null
strip cabextract
file cabextract | grep -q 'statically linked' || { echo "build-cabextract: the result is not static" >&2; exit 1; }
cp cabextract "$OUT/cabextract"
"$OUT/cabextract" --version | head -1
