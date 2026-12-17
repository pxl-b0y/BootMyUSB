NAME    := bootmyusb
VERSION := 1.2.0
DIST    := dist
TARGET  := target/release

.PHONY: all build test install clean windows package deb rpm appimage flatpak packages

all: build

build:
	cargo build --release

test:
	cargo test --release

install: build
	./install.sh

windows:
	rustup target add x86_64-pc-windows-gnu >/dev/null 2>&1 || true
	cargo build --release --target x86_64-pc-windows-gnu

deb: build
	./packaging/build-deb.sh

rpm: build
	./packaging/build-rpm.sh

appimage: build
	./packaging/build-appimage.sh

flatpak: build
	./packaging/build-flatpak.sh

packages: build deb rpm appimage flatpak

clean:
	cargo clean
	rm -rf $(DIST) build-dir packaging/.cache

package: build
	mkdir -p $(DIST) $(DIST)/linux
	cp $(TARGET)/$(NAME) $(DIST)/$(NAME)-$(VERSION)-linux-x86_64.tmp
	mv -f $(DIST)/$(NAME)-$(VERSION)-linux-x86_64.tmp $(DIST)/$(NAME)-$(VERSION)-linux-x86_64
	cp $(TARGET)/$(NAME) $(DIST)/linux/$(NAME)
	cp install.sh README.md $(DIST)/linux/
	mkdir -p $(DIST)/linux/packaging
	cp packaging/bootmyusb.svg $(DIST)/linux/packaging/
	tar -czf $(DIST)/$(NAME)-$(VERSION)-linux-x86_64.tar.gz -C $(DIST)/linux .
	rm -rf $(DIST)/linux
	@if [ -f target/x86_64-pc-windows-gnu/release/$(NAME).exe ]; then \
		mkdir -p $(DIST)/win; \
		cp target/x86_64-pc-windows-gnu/release/$(NAME).exe $(DIST)/win/BootMyUSB.exe; \
		cp packaging/LISEZMOI-windows.txt $(DIST)/win/LISEZMOI.txt 2>/dev/null || true; \
		(cd $(DIST)/win && python3 -c "import zipfile;z=zipfile.ZipFile('../BootMyUSB-$(VERSION)-windows-x64.zip','w',zipfile.ZIP_DEFLATED);[z.write(f) for f in __import__('os').listdir('.')];z.close()"); \
		rm -rf $(DIST)/win; \
	else \
		echo "Info : pas de binaire Windows. Lance « make windows »."; \
	fi
