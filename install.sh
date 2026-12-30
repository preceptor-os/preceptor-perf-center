#!/usr/bin/env bash
# Preceptor Performance Center installer
# System-wide install writes the Polkit helper as root:root 0755.
# --user skips privileged helpers. Never leaves the helper owned by nobody.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
USER_ONLY=0
UNINSTALL=0

HELPER_SRC="${SCRIPT_DIR}/packaging/preceptor-perf-apply"
POLICY_SRC="${SCRIPT_DIR}/packaging/org.preceptor.perf.policy"
DESKTOP_SRC="${SCRIPT_DIR}/packaging/preceptor-performance-center.desktop"
UI_SRC="${SCRIPT_DIR}/ui/preceptor-performance-center"

HELPER_DST="/usr/local/libexec/preceptor-perf-apply"
POLICY_DST="/usr/share/polkit-1/actions/org.preceptor.perf.policy"
DESKTOP_SYS="/usr/share/applications/preceptor-performance-center.desktop"
ENGINE_SYS="/usr/bin/preceptor-perf-center"
UI_SYS="/usr/local/bin/preceptor-performance-center"

usage() {
  cat << 'EOF'
Usage: ./install.sh [options]

Options:
  --user         Install to ~/.local without sudo (skips Polkit system helpers)
  --uninstall    Remove installed binaries, desktop entry, helper, and policy
  -h, --help     Show this help message
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --user)      USER_ONLY=1; shift ;;
    --uninstall) UNINSTALL=1; shift ;;
    -h|--help)   usage; exit 0 ;;
    *)           echo "ERROR: Unknown option: $1" >&2; usage >&2; exit 64 ;;
  esac
done

run_priv() {
  if [ "$(id -u)" -eq 0 ]; then
    "$@"
  else
    sudo "$@"
  fi
}

assert_helper_root_owned() {
  local path="$1"
  local owner group mode
  if [ ! -f "$path" ] || [ -L "$path" ]; then
    echo "ERROR: helper missing or symlink: ${path}" >&2
    exit 1
  fi
  owner="$(stat -c '%U' "$path")"
  group="$(stat -c '%G' "$path")"
  mode="$(stat -c '%a' "$path")"
  if [ "$owner" != "root" ] || [ "$group" != "root" ]; then
    echo "ERROR: helper ownership is ${owner}:${group}, expected root:root (refusing nobody or unprivileged owners)" >&2
    exit 1
  fi
  if [ "$mode" != "755" ]; then
    echo "ERROR: helper mode is ${mode}, expected 755" >&2
    exit 1
  fi
}

if [ "$UNINSTALL" -eq 1 ]; then
  echo "Removing Preceptor Performance Center..."
  rm -f "${HOME}/.local/bin/preceptor-perf-center" \
        "${HOME}/.local/bin/preceptor-performance-center" \
        "${HOME}/.local/share/applications/preceptor-performance-center.desktop"
  if [ "$USER_ONLY" -eq 0 ]; then
    run_priv rm -f \
      "$ENGINE_SYS" \
      "$UI_SYS" \
      "$HELPER_DST" \
      "$POLICY_DST" \
      "$DESKTOP_SYS"
  fi
  echo "[OK] Uninstall complete."
  exit 0
fi

ENGINE_BIN=""
for candidate in \
  "${SCRIPT_DIR}/bin/preceptor-perf-center" \
  "${SCRIPT_DIR}/target/release/preceptor-perf-center"; do
  if [ -x "$candidate" ]; then
    ENGINE_BIN="$candidate"
    break
  fi
done

if [ -z "$ENGINE_BIN" ]; then
  echo "No prebuilt binary found. Building hardened release binary with Cargo..."
  if ! command -v cargo >/dev/null 2>&1; then
    echo "ERROR: Cargo not found. Download a prebuilt release tarball or install Rust stable." >&2
    exit 2
  fi
  (
    cd "$SCRIPT_DIR"
    RUSTFLAGS="-C link-arg=-Wl,-z,relro,-z,now -C link-arg=-Wl,-z,noexecstack" \
      cargo build --release --locked
  )
  ENGINE_BIN="${SCRIPT_DIR}/target/release/preceptor-perf-center"
fi

if [ ! -f "$UI_SRC" ]; then
  echo "ERROR: UI launcher missing: ${UI_SRC}" >&2
  exit 2
fi
if [ ! -f "$DESKTOP_SRC" ]; then
  echo "ERROR: desktop entry missing: ${DESKTOP_SRC}" >&2
  exit 2
fi

echo "Verifying engine binary (${ENGINE_BIN})..."
"$ENGINE_BIN" --self-test

if [ "$USER_ONLY" -eq 1 ]; then
  echo "Installing in user-only mode under ${HOME}/.local ..."
  echo "Polkit helper and policy are skipped; apply/revert fail closed until a system install."
  install -Dm755 "$ENGINE_BIN" "${HOME}/.local/bin/preceptor-perf-center"
  install -Dm755 "$UI_SRC" "${HOME}/.local/bin/preceptor-performance-center"
  install -Dm644 "$DESKTOP_SRC" "${HOME}/.local/share/applications/preceptor-performance-center.desktop"
else
  echo "Installing system-wide (requires root/sudo)..."
  if [ ! -f "$HELPER_SRC" ] || [ ! -f "$POLICY_SRC" ]; then
    echo "ERROR: packaging helper or Polkit policy missing." >&2
    exit 2
  fi
  run_priv install -D -o root -g root -m 0755 "$ENGINE_BIN" "$ENGINE_SYS"
  run_priv install -D -o root -g root -m 0755 "$UI_SRC" "$UI_SYS"
  run_priv mkdir -p /usr/local/libexec
  run_priv install -D -o root -g root -m 0755 "$HELPER_SRC" "$HELPER_DST"
  run_priv chown root:root "$HELPER_DST"
  run_priv chmod 0755 "$HELPER_DST"
  run_priv install -D -o root -g root -m 0644 "$POLICY_SRC" "$POLICY_DST"
  run_priv install -D -o root -g root -m 0644 "$DESKTOP_SRC" "$DESKTOP_SYS"
  if [ "$(id -u)" -eq 0 ]; then
    assert_helper_root_owned "$HELPER_DST"
  else
    run_priv stat -c '%U:%G %a' "$HELPER_DST" | grep -qx 'root:root 755'
  fi
fi

echo "[OK] Preceptor Performance Center installed successfully."
