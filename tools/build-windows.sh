
#!/usr/bin/env bash
set -Eeuo pipefail

PROJECT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
FFMPEG_DIR="/home/samuel/sdk/ffmpeg-6.1.1-full_build-shared"
TARGET="x86_64-pc-windows-gnu"
REL="$PROJECT_DIR/target/$TARGET/release"
OUT="$PROJECT_DIR/target/dist-windows"
ZIP="$PROJECT_DIR/target/app-panda-windows-x86_64.zip"

cd "$PROJECT_DIR"

for cmd in cargo x86_64-w64-mingw32-gcc x86_64-w64-mingw32-objdump zip find; do
    command -v "$cmd" >/dev/null 2>&1 || {
        echo "ERROR: Falta $cmd"
        exit 1
    }
done

export FFMPEG_DIR
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc

[[ -d "$FFMPEG_DIR/bin" ]] || {
    echo "ERROR: No existe $FFMPEG_DIR/bin"
    exit 1
}

for d in avcodec-60 avformat-60 avutil-58 swresample-4 swscale-7; do
    [[ -f "$FFMPEG_DIR/bin/$d.dll" ]] || {
        echo "ERROR: Falta $d.dll"
        exit 1
    }
done

cargo build --release --locked --target "$TARGET" -p hb-app

[[ -f "$REL/panda-hb.exe" ]] || {
    echo "ERROR: No se encontró panda-hb.exe"
    exit 1
}

WEBVIEW_DLL="$(find "$REL/build" -path '*x64/WebView2Loader.dll' -type f -print -quit)"

[[ -n "$WEBVIEW_DLL" ]] || {
    echo "ERROR: No se encontró WebView2Loader.dll"
    exit 1
}

rm -rf "$OUT"
rm -f "$ZIP"
mkdir -p "$OUT"

cp "$REL/panda-hb.exe" "$PROJECT_DIR/version.txt" "$OUT/"

for d in avcodec-60 avformat-60 avutil-58 swresample-4 swscale-7; do
    cp "$FFMPEG_DIR/bin/$d.dll" "$OUT/"
done

cp "$WEBVIEW_DLL" "$OUT/"

(cd "$OUT" && zip -r "$ZIP" .)

x86_64-w64-mingw32-objdump -p "$OUT/panda-hb.exe" | grep "DLL Name" || true

echo "ZIP generado: $ZIP"
ls -lh "$ZIP"
