PREFIX ?= /usr/local
BINDIR ?= $(PREFIX)/bin
SESSION_DIR ?= /usr/share/wayland-sessions

.PHONY: all build build-all build-xwayland dev dev-startup check install uninstall clean

all: build

build:
	cargo build --release --no-default-features --features tty

build-all:
	cargo build --release

build-xwayland:
	cargo build --release --no-default-features --features tty,xwayland

dev:
	cargo run --no-default-features --features winit

dev-startup:
	cargo run --no-default-features --features winit -- --startup

check:
	cargo check --offline
	cargo check --offline --no-default-features --features winit
	cargo check --offline --no-default-features --features tty

install: build
	install -Dm755 target/release/owm $(DESTDIR)$(BINDIR)/owm
	install -Dm644 owm.desktop $(DESTDIR)$(SESSION_DIR)/owm.desktop

uninstall:
	rm -f $(DESTDIR)$(BINDIR)/owm
	rm -f $(DESTDIR)$(SESSION_DIR)/owm.desktop

clean:
	cargo clean
