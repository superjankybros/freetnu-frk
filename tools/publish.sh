#!/bin/sh
# Push the MaXX fork, and universev2 if it is cloned in ./universev2 (run after `gh auth login`).
# Fork OTA releases are published from this repository's vX.Y.Z tags.
set -e
cd "$(dirname "$0")/.."
gh auth status >/dev/null
git push origin main
if [ -d universev2/.git ]; then
    git -C universev2 push origin main
    gh release view stable-x86_64 -R tnuproject/universev2 >/dev/null 2>&1 || \
        gh release create stable-x86_64 -R tnuproject/universev2 -t "stable (x86_64)" -n "tpkg packages for MaXX"
    [ -d universev2/out/stable-x86_64 ] && \
        gh release upload stable-x86_64 -R tnuproject/universev2 --clobber universev2/out/stable-x86_64/*.tpkg
fi
echo "published"
