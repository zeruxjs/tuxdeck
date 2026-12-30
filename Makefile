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
