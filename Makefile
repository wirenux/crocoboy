NAME  := CrocoBoy
ARM   := aarch64-apple-darwin
INTEL := x86_64-apple-darwin

.PHONY: arm64 intel windows all

arm64:
	$(call package,$(ARM),arm64)

intel:
	$(call package,$(INTEL),x86_64)

windows:
	cargo xwin build --release --bin crocoboy --target x86_64-pc-windows-msvc
	cp target/x86_64-pc-windows-msvc/release/crocoboy.exe dist/windows/CrocoBoy.exe

all: arm64 intel windows

define package
	cargo build --release --bin crocoboy --target $(1)
	cargo packager --release --target $(1) --formats app --out-dir dist/$(2)
	APP=$$(ls -d dist/$(2)/*.app | head -n 1); \
	PLIST="$$APP/Contents/Info.plist"; \
	/usr/libexec/PlistBuddy -c "Add :NSLocalNetworkUsageDescription string CrocoBoy needs local network access for the link cable" "$$PLIST" 2>/dev/null || \
	/usr/libexec/PlistBuddy -c "Set :NSLocalNetworkUsageDescription CrocoBoy needs local network access for the link cable" "$$PLIST"; \
	codesign --force --deep -s - "$$APP"; \
	STAGE=dist/$(2)/dmg-staging; \
	rm -rf "$$STAGE"; mkdir -p "$$STAGE"; \
	cp -R "$$APP" "$$STAGE/"; \
	ln -s /Applications "$$STAGE/Applications"; \
	rm -f "dist/$(NAME)-$(2).dmg"; \
	hdiutil create -volname "$(NAME)" -srcfolder "$$STAGE" -ov -format UDZO "dist/$(NAME)-$(2).dmg"; \
	rm -rf "$$STAGE"
endef