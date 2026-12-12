#!/bin/sh
# One zip per country (entries `france/flat/...`) written into the directory given as argument
# (default: Trunk's staging dir when run as a Trunk hook).
set -eu
dest="$(cd "${1:-${TRUNK_STAGING_DIR:?no destination}}" && pwd)"
cd "$(dirname "$0")/../prices"
for dir in */; do
  country="${dir%/}"
  rm -f "$dest/$country.zip"
  find "$country" -type f | LC_ALL=C sort | zip -X -9 -q "$dest/$country.zip" -@
done
