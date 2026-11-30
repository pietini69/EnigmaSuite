#!/usr/bin/env bash
set -euo pipefail

# EnigmaSuite All-Platforms Packaging Script (macOS, Windows, Linux)
PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$PROJECT_DIR"

VERSION=$(grep '^version =' Cargo.toml | head -n1 | cut -d '"' -f 2)
DIST_DIR="$PROJECT_DIR/dist"
mkdir -p "$DIST_DIR"

echo "=========================================="
echo " Building EnigmaSuite & EnigmaMenu v${VERSION}"
echo " Platforms: macOS Universal, Windows x64, Linux x64"
echo "=========================================="

# 1. macOS Universal
echo "==> 1/3 Building macOS Universal Apps & DMGs..."
chmod +x ./scripts/build_dmg.sh
./scripts/build_dmg.sh

# 2. Windows x86_64
echo "==> 2/3 Building Windows x86_64..."
if command -v cargo-xwin &>/dev/null; then
    echo "    Compiling Windows binaries with cargo-xwin..."
    cargo xwin build --release --bin enigma_suite --bin enigma_tray --target x86_64-pc-windows-msvc
    
    mkdir -p "$DIST_DIR/win_tmp"
    cp "$PROJECT_DIR/target/x86_64-pc-windows-msvc/release/enigma_suite.exe" "$DIST_DIR/win_tmp/EnigmaSuite.exe"
    cp "$PROJECT_DIR/target/x86_64-pc-windows-msvc/release/enigma_tray.exe" "$DIST_DIR/win_tmp/EnigmaTray.exe"
    
    cat << EOF > "$DIST_DIR/win_tmp/README_WINDOWS.txt"
EnigmaSuite & EnigmaTray v${VERSION} (Windows x64)
==================================================
- EnigmaSuite.exe: Full desktop receiver manager, channel editor & streamer.
- EnigmaTray.exe: Lightweight System Tray menu & EPG popover app. Lives in the taskbar notification area!
EOF
    
    (cd "$DIST_DIR/win_tmp" && zip -r "../EnigmaSuite-${VERSION}-windows-x64.zip" EnigmaSuite.exe EnigmaTray.exe README_WINDOWS.txt)
    rm -rf "$DIST_DIR/win_tmp"
    echo "    ✅ Windows package built: $DIST_DIR/EnigmaSuite-${VERSION}-windows-x64.zip"

    # Microsoft Store MSIX Package
    if [ -f "$PROJECT_DIR/scripts/bin/makemsix" ] && [ -d "$PROJECT_DIR/msix_template" ]; then
        echo "    Packaging Microsoft Store MSIX package (EnigmaSuite + EnigmaMenu)..."
        # Ensure AppxManifest.xml has matching Version (e.g. 2.0.2.0)
        sed -i '' "s/Version=\"[0-9]*\.[0-9]*\.[0-9]*\.[0-9]*\"/Version=\"${VERSION}.0\"/g" "$PROJECT_DIR/msix_template/AppxManifest.xml"
        cp "$PROJECT_DIR/target/x86_64-pc-windows-msvc/release/enigma_suite.exe" "$PROJECT_DIR/msix_template/EnigmaSuite.exe"
        cp "$PROJECT_DIR/target/x86_64-pc-windows-msvc/release/enigma_tray.exe" "$PROJECT_DIR/msix_template/EnigmaTray.exe"
        rm -f "$PROJECT_DIR/msix_template/AppxBlockMap.xml" "$PROJECT_DIR/msix_template/[Content_Types].xml"
        
        "$PROJECT_DIR/scripts/bin/makemsix" pack -d "$PROJECT_DIR/msix_template" -p "$DIST_DIR/EnigmaSuite-${VERSION}.msix"
        echo "    ✅ Microsoft Store MSIX package built: $DIST_DIR/EnigmaSuite-${VERSION}.msix"
    fi
else
    echo "    (cargo-xwin not installed, skipping Windows cross-build)"
fi

# 3. Linux x86_64
echo "==> 3/3 Building Linux x86_64..."
if [ "${BUILD_LINUX:-false}" = "true" ] && command -v cargo-zigbuild &>/dev/null; then
    echo "    Compiling Linux binaries with cargo-zigbuild..."
    if cargo zigbuild --release --bin enigma_suite --bin enigma_tray --target x86_64-unknown-linux-gnu.2.17; then
        mkdir -p "$DIST_DIR/linux_tmp"
        cp "$PROJECT_DIR/target/x86_64-unknown-linux-gnu/release/enigma_suite" "$DIST_DIR/linux_tmp/enigma_suite"
        cp "$PROJECT_DIR/target/x86_64-unknown-linux-gnu/release/enigma_tray" "$DIST_DIR/linux_tmp/enigma_tray"
        chmod +x "$DIST_DIR/linux_tmp/enigma_suite" "$DIST_DIR/linux_tmp/enigma_tray"
        
        cat << 'EOF' > "$DIST_DIR/linux_tmp/README_LINUX.txt"
EnigmaSuite & EnigmaTray v2.0.1 (Linux x86_64)
==============================================
- ./enigma_suite: Full desktop receiver manager & streamer.
- ./enigma_tray: Lightweight AppIndicator / System Tray & EPG popover app.
Compatible with glibc 2.17+ (Ubuntu, Debian, Fedora, Arch, Manjaro).
EOF
        
        (cd "$DIST_DIR/linux_tmp" && tar -czvf "../EnigmaSuite-${VERSION}-linux-x64.tar.gz" enigma_suite enigma_tray README_LINUX.txt)
        rm -rf "$DIST_DIR/linux_tmp"
        echo "    ✅ Linux package built: $DIST_DIR/EnigmaSuite-${VERSION}-linux-x64.tar.gz"
    else
        echo "    (Linux cross-compilation requires Linux sysroot for pkg-config, skipping)"
    fi
else
    echo "    (Linux build skipped: set BUILD_LINUX=true to enable)"
fi

echo "=========================================="
echo " All-Platforms Build Completed!"
echo " Outputs in: $DIST_DIR"
ls -lh "$DIST_DIR"
echo "=========================================="
