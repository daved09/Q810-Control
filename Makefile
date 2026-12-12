# Q810 Control (unofficial Linux control for the JBL Quantum 810) – build and install
#
#   make                 build everything (CLI, daemon, GUI)
#   make install         build and install for the current user
#   make install GUI=0   CLI and daemon only
#   make install-applet  install the Plasma widget (KDE Plasma 6)
#   sudo make udev       install the udev rule (once, needs root)
#   make uninstall       remove the user installation
#   make help            all targets

PREFIX   ?= $(HOME)/.local
BINDIR   ?= $(PREFIX)/bin
DATADIR  ?= $(PREFIX)/share
APPDIR   ?= $(DATADIR)/applications
ICONDIR  ?= $(DATADIR)/icons/hicolor/128x128/apps
UNITDIR  ?= $(HOME)/.config/systemd/user
UDEVDIR  ?= /etc/udev/rules.d

GUI      ?= 1
CARGO    ?= cargo
PNPM     ?= pnpm
INSTALL  ?= install

RELEASE  := target/release
UDEVRULE := 70-jbl-quantum810.rules
APPLET   := q810control.plasmoid
KPACKAGE ?= kpackagetool6

# Cargo locks the target directory anyway; parallel targets gain nothing.
.NOTPARALLEL:

.PHONY: all build build-cli build-gui test clean help \
        install install-cli install-gui install-service \
        install-applet uninstall-applet \
        uninstall udev udev-uninstall

ifeq ($(GUI),1)
all: build-cli build-gui
install: install-cli install-gui install-service udev-hint
else
all: build-cli
install: install-cli install-service udev-hint
endif

build: all

## Build ---------------------------------------------------------------------

build-cli:
	@echo "==> Rust-Programme bauen"
	$(CARGO) build --release -p quantumctl -p quantumd

build-gui:
	@echo "==> Building GUI"
	cd app && $(PNPM) install --frozen-lockfile && $(PNPM) tauri build --no-bundle

test:
	$(CARGO) test

clean:
	$(CARGO) clean
	rm -rf app/dist

## Install -------------------------------------------------------------------

install-cli: build-cli
	$(INSTALL) -d "$(BINDIR)"
	$(INSTALL) -m755 $(RELEASE)/quantumctl $(RELEASE)/quantumd "$(BINDIR)/"

install-gui: build-gui
	$(INSTALL) -d "$(BINDIR)" "$(APPDIR)" "$(ICONDIR)"
	$(INSTALL) -m755 $(RELEASE)/quantum-gui "$(BINDIR)/"
	$(INSTALL) -m644 dist/quantum-engine.desktop "$(APPDIR)/"
	$(INSTALL) -m644 app/src-tauri/icons/128x128.png "$(ICONDIR)/quantum-engine.png"

# Plasma widget. Plasma often doesn't have ~/.local/bin in its PATH, so the
# installed paths are written into the widget as defaults.
install-applet: install-cli
	rm -rf target/applet && mkdir -p target/applet
	cp -r plasmoid/$(APPLET) target/applet/
	sed -i -e 's|<default>quantumctl</default>|<default>$(BINDIR)/quantumctl</default>|' \
	       -e 's|<default>quantum-gui</default>|<default>$(BINDIR)/quantum-gui</default>|' \
	       target/applet/$(APPLET)/contents/config/main.xml
	$(KPACKAGE) -t Plasma/Applet --upgrade target/applet/$(APPLET) >/dev/null 2>&1 \
	  || $(KPACKAGE) -t Plasma/Applet --install target/applet/$(APPLET)
	@echo
	@echo "Widget installed. To add it: right-click the panel → Add Widgets → \"Q810 Control\""
	@echo "or in the system tray settings under \"Entries\". After an update: restart plasmashell"
	@echo "  (systemctl --user restart plasma-plasmashell)."

uninstall-applet:
	-$(KPACKAGE) -t Plasma/Applet --remove $(APPLET)

# ExecStart is rewritten to the actual BINDIR.
install-service: install-cli
	$(INSTALL) -d "$(UNITDIR)"
	sed 's|^ExecStart=.*|ExecStart=$(BINDIR)/quantumd|' dist/quantumd.service > "$(UNITDIR)/quantumd.service"
	chmod 644 "$(UNITDIR)/quantumd.service"
	systemctl --user daemon-reload
	systemctl --user enable --now quantumd.service
	systemctl --user restart quantumd.service
	@echo
	@echo "Fertig. Dienst: systemctl --user status quantumd"

.PHONY: udev-hint
udev-hint:
	@if [ ! -e "$(UDEVDIR)/$(UDEVRULE)" ]; then \
	  echo; \
	  echo "One more step, once, as root (access to the headset):"; \
	  echo "  sudo make udev"; \
	fi

## root ----------------------------------------------------------------------

udev:
	@if [ "$$(id -u)" -ne 0 ]; then echo "Please run as root: sudo make udev"; exit 1; fi
	$(INSTALL) -m644 dist/$(UDEVRULE) "$(UDEVDIR)/"
	rm -f "$(UDEVDIR)/99-jbl-quantum810.rules"
	udevadm control --reload-rules
	udevadm trigger

udev-uninstall:
	@if [ "$$(id -u)" -ne 0 ]; then echo "Please run as root: sudo make udev-uninstall"; exit 1; fi
	rm -f "$(UDEVDIR)/$(UDEVRULE)"
	udevadm control --reload-rules

## Uninstall -----------------------------------------------------------------

uninstall:
	-systemctl --user disable --now quantumd.service
	rm -f "$(UNITDIR)/quantumd.service"
	-systemctl --user daemon-reload
	rm -f "$(BINDIR)/quantumctl" "$(BINDIR)/quantumd" "$(BINDIR)/quantum-gui"
	rm -f "$(APPDIR)/quantum-engine.desktop" "$(ICONDIR)/quantum-engine.png"
	@echo "The udev rule stays; remove it with: sudo make udev-uninstall"

help:
	@echo "Targets:"
	@echo "  all / build       build everything (GUI=0: without GUI)"
	@echo "  install           build, install to $(PREFIX), set up the service"
	@echo "  install-cli       quantumctl and quantumd only"
	@echo "  install-gui       GUI only"
	@echo "  install-service   set up and start the systemd user service"
	@echo "  install-applet    install the Plasma widget (KDE Plasma 6)"
	@echo "  uninstall-applet  remove the Plasma widget"
	@echo "  udev              install the udev rule (sudo)"
	@echo "  uninstall         remove the user installation"
	@echo "  udev-uninstall    remove the udev rule (sudo)"
	@echo "  test / clean"
	@echo "Variables: PREFIX=$(PREFIX) GUI=$(GUI)"
