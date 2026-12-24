#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")/.."
root=$PWD

for tool in cargo curl zip nfpm flatpak flatpak-builder convert; do
    command -v "$tool" >/dev/null || { echo "Falta instalar: $tool" >&2; exit 1; }
done

version=$(tr -d '[:space:]' < version.txt)
id=io.github.SoyNeo12.AppPanda
runtime=25.08
work=$root/target/packaging
out=$root/target/packages
appdir=$work/AppDir
tools=$HOME/.cache/app-panda-tools
linuxdeploy=$tools/linuxdeploy-x86_64.AppImage

rm -rf "$work" "$out"
mkdir -p "$work" "$out" "$tools"

./tools/build-linux.sh
(cd target/dist && zip -q "$out/app-panda-linux-x86_64.zip" panda-hb version.txt)

if [ ! -x "$linuxdeploy" ]; then
    curl -fL -o "$linuxdeploy.part" https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
    chmod +x "$linuxdeploy.part"
    mv "$linuxdeploy.part" "$linuxdeploy"
fi

convert crates/hb-app/images/emoji-panda.png -resize 256x256 -background none -gravity center -extent 256x256 "$work/app-panda.png"

cat > "$work/app-panda.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=App Panda
Exec=panda-hb
Icon=app-panda
Categories=Game;
Terminal=false
EOF

export APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1
"$linuxdeploy" --appdir "$appdir" --executable target/release/panda-hb \
    --desktop-file "$work/app-panda.desktop" --icon-file "$work/app-panda.png"
cp version.txt "$appdir/usr/bin/"
LDAI_OUTPUT="$out/app-panda-$version-x86_64.AppImage" OUTPUT="$out/app-panda-$version-x86_64.AppImage" \
    "$linuxdeploy" --appdir "$appdir" --output appimage

cat > "$work/nfpm.yaml" <<EOF
name: app-panda
arch: amd64
version: "$version"
maintainer: SoyNeo12 <SoyNeo12@users.noreply.github.com>
description: Cliente nativo de HaxBall escrito en Rust
license: MIT
contents:
  - src: $appdir/usr/bin
    dst: /opt/app-panda/bin
    type: tree
  - src: $appdir/usr/lib
    dst: /opt/app-panda/lib
    type: tree
  - src: /opt/app-panda/bin/panda-hb
    dst: /usr/bin/panda-hb
    type: symlink
  - src: $work/app-panda.desktop
    dst: /usr/share/applications/app-panda.desktop
  - src: $work/app-panda.png
    dst: /usr/share/icons/hicolor/256x256/apps/app-panda.png
overrides:
  deb:
    depends: [libgl1, libx11-6, libxi6, "libasound2t64 | libasound2"]
    recommends: [zenity]
  rpm:
    depends: [libglvnd-glx, libX11, libXi, alsa-lib]
  archlinux:
    depends: [libglvnd, libx11, libxi, alsa-lib]
EOF

for format in deb rpm archlinux; do
    nfpm package --config "$work/nfpm.yaml" --packager "$format" --target "$out/"
done

sed "s/^Icon=.*/Icon=$id/" "$work/app-panda.desktop" > "$work/$id.desktop"
cp "$work/app-panda.png" "$work/$id.png"

cat > "$work/$id.yml" <<EOF
app-id: $id
runtime: org.freedesktop.Platform
runtime-version: '$runtime'
sdk: org.freedesktop.Sdk
command: panda-hb
finish-args:
  - --share=ipc
  - --share=network
  - --socket=x11
  - --socket=pulseaudio
  - --device=dri
  - --persist=.panda-hb
  - --filesystem=xdg-download
  - --filesystem=xdg-videos
  - --filesystem=xdg-run/discord-ipc-0
build-options:
  no-debuginfo: true
  strip: false
modules:
  - name: app-panda
    buildsystem: simple
    build-commands:
      - mkdir -p /app/bin /app/lib
      - cp -a bin/. /app/bin/
      - cp -a lib/. /app/lib/
      - install -Dm644 $id.desktop /app/share/applications/$id.desktop
      - install -Dm644 $id.png /app/share/icons/hicolor/256x256/apps/$id.png
    sources:
      - type: dir
        path: AppDir/usr
      - type: file
        path: $id.desktop
      - type: file
        path: $id.png
EOF

flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
(
    cd "$work"
    flatpak-builder --user --force-clean --install-deps-from=flathub --repo=repo build "$id.yml"
    flatpak build-bundle --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo \
        repo "$out/app-panda-$version-x86_64.flatpak" "$id"
)

echo
ls -lh "$out"
