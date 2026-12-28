.PHONY: arm64 intel all

arm64:
	cargo build --release --bin crocoboy --target aarch64-apple-darwin
	cargo packager --release --target aarch64-apple-darwin --formats app,dmg --out-dir dist/arm64

intel:
	cargo build --release --bin crocoboy --target x86_64-apple-darwin
	cargo packager --release --target x86_64-apple-darwin --formats app,dmg --out-dir dist/x86_64

windows:
	cargo xwin build --release --bin crocoboy --target x86_64-pc-windows-msvc
	cp target/x86_64-pc-windows-msvc/release/crocoboy.exe dist/windows/CrocoBoy.exe

all: arm64 intel windows