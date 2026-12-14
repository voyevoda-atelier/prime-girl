#!/bin/sh
# Builds the Android app (arm64-v8a, debug signature) of the PRIME GIRL engine.
#
#   android/compiler.sh [--banque FICHIER.sf2] [--police-japonaise FICHIER.ttc]
#                       [--sans-gradle] [--hors-ligne]
#
# Steps:
#   1. SDL 3 (libSDL3.so) from the official source archive, with the NDK's
#      CMake toolchain; its Java glue (org.libsdl.app) is compiled by Gradle.
#   2. The engine (libmain.so, crate android/rust) with cargo-ndk.
#   3. The sound bank GeneralUser GS (assets/banques/, with its licence);
#      font licences (assets/licences/: Arimo is built into libmain.so);
#      fallback Japanese font for phones without Noto Sans CJK
#      (assets/polices/: Noto Sans CJK JP reduced to code page 932 by
#      hb-subset, from the file given by --police-japonaise).
#   4. The APK with Gradle (--hors-ligne: Gradle offline, when its cache
#      already has every dependency).
#
# Needs: NDK (ANDROID_NDK_HOME), Android SDK (ANDROID_HOME), JDK 17, ninja,
# rustup target aarch64-linux-android, cargo-ndk (see docs/building.md).
#
# Third-party sources go to android/sources-tierces/ (ignored by git):
#   SDL3-3.4.22.tar.gz  https://github.com/libsdl-org/SDL/releases/download/release-3.4.22/SDL3-3.4.22.tar.gz
#   SHA-256 60311d7eb782ba4db8dcf29c01c25e04071973a464a31dd96016dcdbe3ec9427
# The sound bank is not downloaded here: give its path with --banque or
# PG_BANQUE (GeneralUser GS 2.0.3, licence file next to it, same name with
# -LICENSE.txt).
set -eu

ici=$(cd "$(dirname "$0")" && pwd)
SDL_VERSION=3.4.22
SDL_SHA256=60311d7eb782ba4db8dcf29c01c25e04071973a464a31dd96016dcdbe3ec9427
API=29
ABI=arm64-v8a

banque=${PG_BANQUE:-}
police_jp=${PG_POLICE_JAPONAISE:-}
gradle=1
hors_ligne=
while [ $# -gt 0 ]; do
    case $1 in
        --banque) banque=$2; shift 2 ;;
        --police-japonaise) police_jp=$2; shift 2 ;;
        --sans-gradle) gradle=0; shift ;;
        --hors-ligne) hors_ligne=--offline; shift ;;
        *) echo "option inconnue : $1" >&2; exit 2 ;;
    esac
done

: "${ANDROID_NDK_HOME:?ANDROID_NDK_HOME is not set (see docs/building.md)}"
# The Android target is installed in rustup's toolchain, not in Homebrew's
# rustc: rustup's proxies (and cargo-ndk) come first.
for d in /opt/homebrew/opt/rustup/bin "$HOME/.cargo/bin"; do
    [ -d "$d" ] && PATH=$d:$PATH
done
export PATH
: "${ANDROID_HOME:?ANDROID_HOME is not set}"

# 1. SDL 3 -------------------------------------------------------------------
tiers=$ici/sources-tierces
archive=$tiers/SDL3-$SDL_VERSION.tar.gz
sdl=$tiers/SDL3-$SDL_VERSION
mkdir -p "$tiers"
if [ ! -f "$archive" ]; then
    echo "SDL : archive absente ($archive) ; la télécharger depuis la release officielle :" >&2
    echo "  https://github.com/libsdl-org/SDL/releases/download/release-$SDL_VERSION/SDL3-$SDL_VERSION.tar.gz" >&2
    exit 1
fi
somme=$(shasum -a 256 "$archive" | cut -d' ' -f1)
if [ "$somme" != "$SDL_SHA256" ]; then
    echo "SDL : empreinte inattendue ($somme)" >&2
    exit 1
fi
[ -d "$sdl" ] || tar xzf "$archive" -C "$tiers"
ln -sfn "$sdl" "$tiers/SDL3"

jni=$ici/app/src/main/jniLibs/$ABI
mkdir -p "$jni"
# No path of the build machine in the libraries (file names of asserts and
# panics, line tables): the user's home, the project and the source trees
# are replaced by neutral names. For clang the last matching map wins, for
# rustc too: general first, specific last.
racine=$(cd "$ici/.." && pwd -P)
maison=$(cd "$HOME" && pwd -P)
cargo_maison=${CARGO_HOME:-$HOME/.cargo}
carte_c="-ffile-prefix-map=$maison=/home/user -ffile-prefix-map=$sdl=SDL3-$SDL_VERSION -ffile-prefix-map=$(cd "$sdl" && pwd -P)=SDL3-$SDL_VERSION"
carte_rust="--remap-path-prefix=$maison=/home/user --remap-path-prefix=$racine=/prime-girl --remap-path-prefix=$cargo_maison/registry/src=/cargo/registry/src"
construction_sdl=$ici/build/sdl3-$ABI-neutre
if [ ! -f "$construction_sdl/libSDL3.so" ]; then
    cmake -S "$sdl" -B "$construction_sdl" -G Ninja \
        -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" \
        -DANDROID_ABI=$ABI -DANDROID_PLATFORM=android-$API \
        -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_C_FLAGS="$carte_c" -DCMAKE_CXX_FLAGS="$carte_c" \
        -DSDL_SHARED=ON -DSDL_STATIC=OFF -DSDL_TESTS=OFF -DSDL_EXAMPLES=OFF \
        -DSDL_INSTALL=OFF
    cmake --build "$construction_sdl"
fi
cp "$construction_sdl/libSDL3.so" "$jni/libSDL3.so"

# 2. Engine (libmain.so) -----------------------------------------------------
# sdl3-sys finds no pkg-config file when cross-compiling and links -lSDL3:
# the search path is the folder of the libSDL3.so built above.
(
    cd "$ici/rust"
    RUSTFLAGS="-L native=$construction_sdl $carte_rust ${RUSTFLAGS:-}" \
        cargo ndk -t $ABI -P $API -o "$ici/app/src/main/jniLibs" build --release
)
[ -f "$jni/libmain.so" ] || { echo "libmain.so absente" >&2; exit 1; }

# 3. Sound bank --------------------------------------------------------------
assets=$ici/app/src/main/assets/banques
mkdir -p "$assets"
if [ -n "$banque" ]; then
    [ -f "$banque" ] || { echo "banque introuvable : $banque" >&2; exit 1; }
    licence="${banque%.sf2}-LICENSE.txt"
    [ -f "$licence" ] || { echo "licence de la banque introuvable : $licence" >&2; exit 1; }
    cp "$banque" "$assets/GeneralUser-GS.sf2"
    cp "$licence" "$assets/GeneralUser-GS-LICENSE.txt"
elif [ ! -f "$assets/GeneralUser-GS.sf2" ]; then
    echo "attention : aucune banque de sons (--banque) : l'app jouera sans musique" >&2
fi

# Fonts: Arimo (Latin text) is inside libmain.so, its licence goes with it.
licences=$ici/app/src/main/assets/licences
mkdir -p "$licences"
cp "$ici/../moteur/polices/OFL.txt" "$licences/Arimo-OFL.txt"
polices=$ici/app/src/main/assets/polices
if [ -n "$police_jp" ]; then
    [ -f "$police_jp" ] || { echo "police japonaise introuvable : $police_jp" >&2; exit 1; }
    command -v hb-subset >/dev/null || { echo "hb-subset (HarfBuzz) manquant" >&2; exit 1; }
    mkdir -p "$polices"
    # Every character code page 932 can encode (the engine reads Shift-JIS).
    liste=$ici/build/cp932.txt
    mkdir -p "$ici/build"
    python3 -I -c '
cps = set(range(0x20, 0x7f)) | set(range(0xff61, 0xffa0))
for a in list(range(0x81, 0xa0)) + list(range(0xe0, 0xfd)):
    for b in list(range(0x40, 0x7f)) + list(range(0x80, 0xfd)):
        try:
            cps.add(ord(bytes([a, b]).decode("cp932")))
        except UnicodeDecodeError:
            pass
print(",".join("%X" % c for c in sorted(cps)))' > "$liste"
    hb-subset --face-index=0 --unicodes-file="$liste" -o "$polices/NotoSansCJKjp-cp932.otf" "$police_jp"
    cp "$ici/licences/NotoSansCJK-OFL.txt" "$licences/NotoSansCJK-OFL.txt"
elif [ ! -f "$polices/NotoSansCJKjp-cp932.otf" ]; then
    echo "attention : pas de police japonaise de repli (--police-japonaise) : l'app comptera sur celle du téléphone" >&2
fi

# 4. APK ---------------------------------------------------------------------
if [ $gradle = 1 ]; then
    "$ici/gradlew" -p "$ici" --console=plain $hors_ligne assembleDebug
    ls -l "$ici/app/build/outputs/apk/debug/"*.apk
fi

# 5. No path of the build machine left ---------------------------------------
utilisateur=$(basename "$maison")
for f in "$jni/libmain.so" "$jni/libSDL3.so"; do
    if strings -a "$f" | grep -q -e "$maison" -e "$utilisateur"; then
        echo "chemin de la machine resté dans $f :" >&2
        strings -a "$f" | grep -e "$maison" -e "$utilisateur" | head -5 >&2
        exit 1
    fi
done
if [ $gradle = 1 ]; then
    for apk in "$ici/app/build/outputs/apk/debug/"*.apk; do
        # Every entry, decompressed.
        if unzip -p "$apk" | strings -a | grep -q -e "$maison" -e "$utilisateur"; then
            echo "chemin de la machine resté dans $apk" >&2
            exit 1
        fi
    done
fi
echo "aucun chemin de la machine dans les bibliothèques ni dans l'APK"

