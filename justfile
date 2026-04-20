set shell := ["bash", "-uc"]

# Supported cross-compile targets.
#   armhf   — Raspberry Pi Zero/1/2 (ARMv6 hard-float). Pin to the `:main`
#             cross image (see Cross.toml) for a modern-enough glibc.
#   x86_64  — generic 64-bit Linux desktop/server.
#   i686    — legacy 32-bit x86 Linux.
armhf_target  := "arm-unknown-linux-gnueabihf"
x86_64_target := "x86_64-unknown-linux-gnu"
i686_target   := "i686-unknown-linux-gnu"

# List available recipes.
default:
    @just --list

# Install the `cross` tool (once).
install-cross:
    cargo install cross --git https://github.com/cross-rs/cross

# Add all rustup targets (once).
add-targets:
    rustup target add {{armhf_target}}
    rustup target add {{x86_64_target}}
    rustup target add {{i686_target}}

# `cross` only publishes linux/amd64 images — on Apple Silicon we force
# Docker to pull the amd64 variant and run it under emulation.
export DOCKER_DEFAULT_PLATFORM := "linux/amd64"

# pkg-config plumbing for the cross containers. Variables are suffixed by target
# triple so only the matching build sees them; unrelated targets ignore them.
export PKG_CONFIG_ALLOW_CROSS := "1"

# armhf (Pi Zero/1/2): multiarch armhf libdbus/libsystemd installed via pre-build.
export PKG_CONFIG_PATH_arm_unknown_linux_gnueabihf        := "/usr/lib/arm-linux-gnueabihf/pkgconfig"
export PKG_CONFIG_LIBDIR_arm_unknown_linux_gnueabihf      := "/usr/lib/arm-linux-gnueabihf/pkgconfig:/usr/share/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR_arm_unknown_linux_gnueabihf := "/"
export CARGO_TARGET_ARM_UNKNOWN_LINUX_GNUEABIHF_RUSTFLAGS := "-C link-arg=-Wl,-rpath-link=/usr/lib/arm-linux-gnueabihf -C link-arg=-Wl,-rpath-link=/lib/arm-linux-gnueabihf"

# i686: multiarch i386 libdbus/libsystemd installed via pre-build.
export PKG_CONFIG_PATH_i686_unknown_linux_gnu        := "/usr/lib/i386-linux-gnu/pkgconfig"
export PKG_CONFIG_LIBDIR_i686_unknown_linux_gnu      := "/usr/lib/i386-linux-gnu/pkgconfig:/usr/share/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR_i686_unknown_linux_gnu := "/"
export CARGO_TARGET_I686_UNKNOWN_LINUX_GNU_RUSTFLAGS  := "-C link-arg=-Wl,-rpath-link=/usr/lib/i386-linux-gnu -C link-arg=-Wl,-rpath-link=/lib/i386-linux-gnu"

# Build the SvelteKit frontend static bundle into frontend/build/.
build-frontend:
    cd frontend && npm install --silent && npm run build

# Cross-compile the backend release binary for the given Rust target.
# Backend-only — no embedded frontend.
_build-backend target:
    cd backend && cross build --release --target {{target}}
    @echo ""
    @echo "Built: backend/target/{{target}}/release/meshboard"
    @file backend/target/{{target}}/release/meshboard || true

# Full release bundle: build frontend, embed it, then cross-compile the backend
# with the `frontend` feature so a single binary serves /api and the UI.
_bundle-backend target: build-frontend
    rm -rf backend/frontend-build
    cp -R frontend/build backend/frontend-build
    cd backend && cross build --release --target {{target}} --features frontend
    @echo ""
    @echo "Bundled: backend/target/{{target}}/release/meshboard"
    @file backend/target/{{target}}/release/meshboard || true

# Build release binary for Raspberry Pi Zero/1/2 (armhf).
build-armhf: (_build-backend armhf_target)
# Bundle (frontend-embedded) release binary for armhf.
bundle-armhf: (_bundle-backend armhf_target)
# Clean armhf build artifacts.
clean-armhf:
    cd backend && cargo clean --target {{armhf_target}}

# Build release binary for x86_64 Linux.
build-x86_64: (_build-backend x86_64_target)
# Bundle (frontend-embedded) release binary for x86_64 Linux.
bundle-x86_64: (_bundle-backend x86_64_target)
# Clean x86_64 build artifacts.
clean-x86_64:
    cd backend && cargo clean --target {{x86_64_target}}

# Build release binary for i686 Linux (legacy 32-bit x86).
build-i686: (_build-backend i686_target)
# Bundle (frontend-embedded) release binary for i686 Linux.
bundle-i686: (_bundle-backend i686_target)
# Clean i686 build artifacts.
clean-i686:
    cd backend && cargo clean --target {{i686_target}}

# Build release binaries for every supported target.
build-all: build-armhf build-x86_64 build-i686

# Bundle (frontend-embedded) release binaries for every supported target.
bundle-all: bundle-armhf bundle-x86_64 bundle-i686

# Build combined single-file HTML documentation from docs/ into
# dist/meshboard-docs.html. Self-contained: embedded CSS, TOC, no external assets.
# Requires pandoc (`brew install pandoc`).
docs-html:
    #!/usr/bin/env bash
    set -euo pipefail
    command -v pandoc >/dev/null || { echo "pandoc not installed — install with: brew install pandoc" >&2; exit 1; }
    mkdir -p dist
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    cp docs/*.md "$tmp/"
    # Rewrite inter-doc links to in-page anchors. Fragment form first so the
    # bare filename fallback only matches links without a fragment.
    for f in "$tmp"/*.md; do
        sed -i.bak \
            -e 's|\.\./README\.md|#meshboard-documentation|g' \
            -e 's|README\.md#|#|g' \
            -e 's|features\.md#|#|g' \
            -e 's|running\.md#|#|g' \
            -e 's|linux-setup\.md#|#|g' \
            -e 's|troubleshooting\.md#|#|g' \
            -e 's|README\.md|#meshboard-documentation|g' \
            -e 's|features\.md|#features|g' \
            -e 's|running\.md|#running-meshboard|g' \
            -e 's|linux-setup\.md|#linux-setup-bluez-bluetooth|g' \
            -e 's|troubleshooting\.md|#troubleshooting|g' \
            "$f"
        rm "$f.bak"
    done
    pandoc \
        --standalone \
        --embed-resources \
        --toc --toc-depth=2 \
        --metadata title="meshboard documentation" \
        "$tmp/README.md" "$tmp/features.md" "$tmp/running.md" "$tmp/linux-setup.md" "$tmp/troubleshooting.md" \
        -o dist/meshboard-docs.html
    # Prefix in-page anchor hrefs with the filename so links resolve when the
    # doc is referenced as meshboard-docs.html#section from other pages.
    sed -i.bak 's|href="#|href="meshboard-docs.html#|g' dist/meshboard-docs.html
    rm dist/meshboard-docs.html.bak
    echo ""
    echo "Built: dist/meshboard-docs.html"

# Package the bundled binaries for all three targets into a single zip at
# dist/meshboard-<version>.zip. Version is read from backend/Cargo.toml.
release: bundle-all docs-html
    #!/usr/bin/env bash
    set -euo pipefail
    version=$(awk -F'"' '/^version *=/ {print $2; exit}' backend/Cargo.toml)
    stage="dist/meshboard-${version}"
    rm -rf "$stage" "${stage}.zip"
    mkdir -p "$stage"
    cp backend/target/{{armhf_target}}/release/meshboard  "$stage/meshboard-armhf"
    cp backend/target/{{x86_64_target}}/release/meshboard "$stage/meshboard-x86_64"
    cp backend/target/{{i686_target}}/release/meshboard   "$stage/meshboard-i686"
    cp dist/meshboard-docs.html "$stage/meshboard-docs.html"
    (cd dist && zip -r "meshboard-${version}.zip" "meshboard-${version}")
    rm -rf "$stage"
    echo ""
    echo "Packaged: dist/meshboard-${version}.zip"
    unzip -l "dist/meshboard-${version}.zip"

# Force the `cross` custom images to rebuild (picks up Cross.toml pre-build changes).
rebuild-cross-images:
    -docker images --format '{{{{.Repository}}}}:{{{{.Tag}}}}' | grep '^cross-custom-backend:' | xargs -r docker image rm || true

# Spin up a tmux dev session: backend (cargo run) + frontend (npm run dev)
# side-by-side. Re-attaches to an existing `meshboard-dev` session if present.
# When run inside tmux, splits the current window instead of creating a session.
dev:
    #!/usr/bin/env bash
    set -euo pipefail
    session=meshboard-dev
    root='{{justfile_directory()}}'

    command -v tmux >/dev/null || { echo "tmux not installed" >&2; exit 1; }

    if [ -n "${TMUX:-}" ]; then
        tmux rename-window 'meshboard' 2>/dev/null || true
        current=$(tmux display -p '#{pane_id}')
        tmux send-keys -t "$current" "cd \"$root/backend\" && cargo run" C-m
        tmux split-window -v -c "$root/frontend" 'npm run dev'
        tmux select-pane -U
        exit 0
    fi

    if tmux has-session -t "$session" 2>/dev/null; then
        exec tmux attach-session -t "$session"
    fi

    tmux new-session -d -s "$session" -n meshboard -c "$root/backend" 'cargo run'
    tmux split-window -v -t "${session}:0" -c "$root/frontend" 'npm run dev'
    tmux select-pane -t "${session}:0.0"
    exec tmux attach-session -t "$session"

# Kill the `meshboard-dev` tmux session (stops backend + frontend).
dev-kill:
    #!/usr/bin/env bash
    session=meshboard-dev
    if tmux has-session -t "$session" 2>/dev/null; then
        tmux kill-session -t "$session"
        echo "Killed tmux session: $session"
    else
        echo "No session named $session"
    fi
