set -eu
cd "$(dirname "$0")/.."

if [ "${1:-}" = "--deps" ]; then
    if command -v apt-get >/dev/null 2>&1; then
        sudo apt-get install -y build-essential pkg-config clang libclang-dev \
            libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev libavformat-dev \
            libavcodec-dev libavutil-dev libswresample-dev libswscale-dev
    elif command -v pacman >/dev/null 2>&1; then
        sudo pacman -S --needed base-devel clang libx11 libxi mesa alsa-lib ffmpeg
    elif command -v dnf >/dev/null 2>&1; then
        sudo dnf install -y gcc clang clang-devel pkgconf-pkg-config libX11-devel \
            libXi-devel mesa-libGL-devel alsa-lib-devel ffmpeg-free-devel
    else
        echo "Distro no reconocida: instalá clang, X11, OpenGL, ALSA y FFmpeg (dev)." >&2
        exit 1
    fi
fi

cargo build --release --locked -p hb-app

out=target/dist
mkdir -p "$out"
cp target/release/panda-hb version.txt "$out/"
echo "Listo: $out/panda-hb"
