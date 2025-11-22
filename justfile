set shell := ["bash", "-uc"]

APP_BUNDLE := "dist/mac/WakFocus.app"
ENTITLEMENTS := "dist/mac/WakFocus.app/Contents/Resources/entitlements.plist"
APPLE_IDENTITY := "Developer ID Application: Havesomecode (B7Q8NZ5YZZ)"

# Build and run the desktop app in dev mode
run:
	set -euo pipefail
	cargo run -p wakfocus-desktop

# Build and run the desktop app in release mode (for faster OCR/compute paths)
run-release:
	set -euo pipefail
	pnpm --dir apps/desktop build
	cargo run -p wakfocus-desktop --release

# Launch the Tauri dev environment (frontend + backend hot reload)
tauri-dev:
	set -euo pipefail; cd apps/desktop; pnpm tauri dev

# Build the release binary and create the macOS .app bundle
bundle-macos:
	set -euo pipefail
	cargo build -p wakfocus-desktop --release
	./bundle/macos/create_app.sh
	echo "App bundle created at {{APP_BUNDLE}}"

# Build, bundle, and open the macOS app
bundle-macos-open:
	set -euo pipefail
	just bundle-macos
	open "{{APP_BUNDLE}}"

# Build with capture-debug feature, bundle, and open the macOS app
bundle-macos-debug:
	set -euo pipefail
	cargo build -p wakfocus-desktop --release --features wakfocus-core/dump-captures
	./bundle/macos/create_app.sh
	echo "Debug app bundle (with dump-captures) created at {{APP_BUNDLE}}"
	open "{{APP_BUNDLE}}"

# Build, sign with Developer ID, and open the macOS app
bundle-macos-signed:
	set -euo pipefail
	just bundle-macos
	rm -rf /Applications/WakFocus.app
	cp -R "{{APP_BUNDLE}}" /Applications/
	codesign --deep --force --options runtime \
		--entitlements "/Applications/WakFocus.app/Contents/Resources/entitlements.plist" \
		-s "{{APPLE_IDENTITY}}" \
		"/Applications/WakFocus.app"
	echo "Signed app bundle at /Applications/WakFocus.app"
	open "/Applications/WakFocus.app"

# Export the current PASS template from config to a PGM file (use Preview to view).
export-pass-template dest="/tmp/wakfocus-pass-template.pgm":
	set -euo pipefail
	tools/export_pass_template.sh "{{dest}}"
