APP_NAME := URIBridge
BUILD_APP := build/$(APP_NAME).app
INSTALL_APP := /Applications/$(APP_NAME).app

.PHONY: test build install clean uninstall

test:
	cargo test

build: clean
	cargo build --release
	mkdir -p $(BUILD_APP)/Contents/MacOS $(BUILD_APP)/Contents/Resources
	cp target/release/uribridge $(BUILD_APP)/Contents/MacOS/$(APP_NAME)
	cp Resources/Info.plist $(BUILD_APP)/Contents/Info.plist
	cp Resources/AppIcon.icns Resources/Assets.car $(BUILD_APP)/Contents/Resources/

install:
	./scripts/install.sh

clean:
	rm -rf build

uninstall:
	@if [ -d "$(INSTALL_APP)" ]; then rm -rf "$(INSTALL_APP)"; fi
	@if [ -L "$(HOME)/.local/bin/uribridge" ] && [ "$$(readlink "$(HOME)/.local/bin/uribridge")" = "$(INSTALL_APP)/Contents/MacOS/$(APP_NAME)" ]; then rm "$(HOME)/.local/bin/uribridge"; fi
	/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -u "$(INSTALL_APP)" || true
