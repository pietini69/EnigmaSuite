#!/usr/bin/env bash
set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$PROJECT_DIR"

VERSION=$(grep '^version =' Cargo.toml | head -n1 | cut -d '"' -f 2)
DIST_DIR="$PROJECT_DIR/dist"
mkdir -p "$DIST_DIR"

export PATH="$HOME/.cargo/bin:$PATH"

package_app() {
    local bin_name="$1"
    local app_name="$2"
    local is_agent="$3" # true if menu bar agent (LSUIElement)
    local target_name="$4"
    local bin_source="$5"

    local app_dir="$DIST_DIR/${app_name}.app"
    local vol_name="${app_name} ${VERSION}"
    local dmg_root="$DIST_DIR/dmg_${bin_name}_root"
    local dmg_path="$DIST_DIR/${app_name}-${VERSION}-${target_name}.dmg"
    local zip_path="$DIST_DIR/${app_name}-${VERSION}-macos-${target_name}.zip"

    echo "==> Constructing ${app_name}.app bundle..."
    rm -rf "$app_dir" "$dmg_root"
    mkdir -p "$app_dir/Contents/MacOS"
    mkdir -p "$app_dir/Contents/Resources"

    cp "$bin_source" "$app_dir/Contents/MacOS/${bin_name}"
    chmod +x "$app_dir/Contents/MacOS/${bin_name}"
    cp "$PROJECT_DIR/assets/enigma_suite.icns" "$app_dir/Contents/Resources/enigma_suite.icns"

    local ls_ui_elem=""
    if [ "$is_agent" = "true" ]; then
        ls_ui_elem="    <key>LSUIElement</key>\n    <true/>"
    fi

    cat << EOF > "$app_dir/Contents/Info.plist"
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key>
    <string>${bin_name}</string>
    <key>CFBundleIdentifier</key>
    <string>com.pietiniart.${bin_name}</string>
    <key>CFBundleName</key>
    <string>${app_name}</string>
    <key>CFBundleDisplayName</key>
    <string>${app_name}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleIconFile</key>
    <string>enigma_suite.icns</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
$(echo -e "$ls_ui_elem")
</dict>
</plist>
EOF

    echo "==> Code signing bundle (ad-hoc)..."
    codesign --force --deep --sign - "$app_dir"

    echo "==> Packaging DMG: $dmg_path..."
    mkdir -p "$dmg_root"
    cp -R "$app_dir" "$dmg_root/${app_name}.app"
    ln -s /Applications "$dmg_root/Applications"
    rm -f "$dmg_path"
    hdiutil create -volname "$vol_name" -srcfolder "$dmg_root" -ov -format UDZO "$dmg_path"

    echo "==> Packaging ZIP: $zip_path..."
    rm -f "$zip_path"
    (cd "$DIST_DIR" && zip -r "$zip_path" "${app_name}.app")

    # Install directly to /Applications
    echo "==> Installing to /Applications/${app_name}.app..."
    rm -rf "/Applications/${app_name}.app"
    cp -R "$app_dir" "/Applications/${app_name}.app"

    rm -rf "$dmg_root" "$app_dir"
}

echo "==> Building arm64 release binaries..."
cargo build --release --bin enigma_suite --bin enigma_tray --target aarch64-apple-darwin

echo "==> Building x86_64 release binaries..."
cargo build --release --bin enigma_suite --bin enigma_tray --target x86_64-apple-darwin

# Package EnigmaSuite Desktop (Universal 2)
SUITE_UNIV="$DIST_DIR/enigma_suite_univ"
lipo -create -output "$SUITE_UNIV" \
    "$PROJECT_DIR/target/aarch64-apple-darwin/release/enigma_suite" \
    "$PROJECT_DIR/target/x86_64-apple-darwin/release/enigma_suite"
package_app "enigma_suite" "EnigmaSuite" "false" "universal" "$SUITE_UNIV"
rm -f "$SUITE_UNIV"

# Package EnigmaMenu Tray Popover (Universal 2)
TRAY_UNIV="$DIST_DIR/enigma_tray_univ"
lipo -create -output "$TRAY_UNIV" \
    "$PROJECT_DIR/target/aarch64-apple-darwin/release/enigma_tray" \
    "$PROJECT_DIR/target/x86_64-apple-darwin/release/enigma_tray"
package_app "enigma_tray" "EnigmaMenu" "true" "universal" "$TRAY_UNIV"
rm -f "$TRAY_UNIV"

echo "=========================================="
echo " EnigmaSuite & EnigmaMenu Packaging Complete!"
echo " Both apps installed to /Applications!"
echo "=========================================="
