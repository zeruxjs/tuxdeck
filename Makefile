.PHONY: build version install remove check check-deb services sensors

# Only an explicit command-line option may turn a build into an install.
build:
ifeq ($(origin INSTALL),command line)
ifeq ($(INSTALL),1)
	@./scripts/desktop-deb.sh sudo-install
else ifeq ($(INSTALL),0)
	@./scripts/desktop-deb.sh build
else
	$(error Use INSTALL=1 to install or INSTALL=0 to build only)
endif
else
	@./scripts/desktop-deb.sh build
endif

version:
	@./scripts/version.py

install:
	@./scripts/desktop-deb.sh install

remove:
	@pkexec /usr/bin/dpkg --purge tuxdeck

check:
	@./scripts/check.sh

check-deb: build
	@./scripts/desktop-deb.sh check

services:
	@./scripts/services.sh build read-only
	@install -Dm644 target/tuxdeck-services-read-only.deb "build/tuxdeck-services_$$(./scripts/version.py)~local1_$$(dpkg --print-architecture).deb"

sensors:
	@./scripts/package-nitro-sensors.sh
	@install -Dm644 "target/tuxdeck-nitro-sensors-$$(uname -r).deb" "build/tuxdeck-nitro-sensors-$$(uname -r)_$$(./scripts/version.py)~experimental1_amd64.deb"

# Build only. Requires the same panel enrollment as the installed host.
.PHONY: keyboard-recovery
keyboard-recovery:
	@./scripts/build-keyboard-controller.sh
	@./scripts/services.sh build-keyboard-recovery verified-panel
	@install -Dm644 target/tuxdeck-services-keyboard-verified-panel.deb "build/tuxdeck-services-keyboard-verified-panel_$$(./scripts/version.py)~local1_$$(dpkg --print-architecture).deb"
	@install -Dm644 target/nitro-controller/tuxdeck_nitro.ko "build/tuxdeck-nitro-recovery-$$(uname -r)_$$(./scripts/version.py).ko"

.PHONY: keyboard-rgb
keyboard-rgb: build
	@./scripts/build-keyboard-controller.sh rgb
	@./scripts/services.sh build-keyboard-rgb verified-panel
	@install -Dm644 target/tuxdeck-services-rgb-verified-panel.deb "build/tuxdeck-services-rgb-verified-panel_$$(./scripts/version.py)~local1_$$(dpkg --print-architecture).deb"
	@install -Dm644 target/nitro-rgb/tuxdeck_nitro.ko "build/tuxdeck-nitro-rgb-$$(uname -r)_$$(./scripts/version.py).ko"
