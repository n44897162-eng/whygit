#!/bin/sh
# Install a prebuilt whygit binary from GitHub Releases.
set -eu
umask 022

REPO="n44897162-eng/whygit"
VERSION="${WHYGIT_VERSION:-0.7.0}"
VERSION="${VERSION#v}"

fail() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

[ -n "${HOME:-}" ] || fail "HOME is not set"
[ -n "${VERSION}" ] || fail "WHYGIT_VERSION is empty"

INSTALL_DIR="${WHYGIT_INSTALL_DIR:-${HOME}/.local/bin}"
case "${INSTALL_DIR}" in
  "~") INSTALL_DIR="${HOME}" ;;
  "~/"*) INSTALL_DIR="${HOME}/${INSTALL_DIR#~/}" ;;
esac

command -v curl >/dev/null 2>&1 || fail "curl is required"
command -v tar >/dev/null 2>&1 || fail "tar is required"
command -v uname >/dev/null 2>&1 || fail "uname is required"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "${OS}" in
  Linux)
    case "${ARCH}" in
      x86_64|amd64|x64) TARGET="x86_64-unknown-linux-gnu" ;;
      aarch64|arm64) TARGET="aarch64-unknown-linux-gnu" ;;
      *) fail "unsupported Linux architecture: ${ARCH}" ;;
    esac
    ;;
  Darwin)
    case "${ARCH}" in
      x86_64|amd64|x64) TARGET="x86_64-apple-darwin" ;;
      arm64|aarch64) TARGET="aarch64-apple-darwin" ;;
      *) fail "unsupported macOS architecture: ${ARCH}" ;;
    esac
    ;;
  *)
    fail "unsupported operating system: ${OS} (supported: Linux, macOS)"
    ;;
esac

ARCHIVE="whygit-${VERSION}-${TARGET}.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/download/v${VERSION}"
WORKDIR="$(mktemp -d "${TMPDIR:-/tmp}/whygit-install.XXXXXX")"

cleanup() {
  rm -rf "${WORKDIR}"
}
trap cleanup 0
trap 'exit 1' 1 2 15

printf 'Downloading whygit %s for %s...\n' "${VERSION}" "${TARGET}"
curl -fsSL --retry 3 "${BASE_URL}/${ARCHIVE}" -o "${WORKDIR}/${ARCHIVE}"
curl -fsSL --retry 3 "${BASE_URL}/SHA256SUMS.txt" -o "${WORKDIR}/SHA256SUMS.txt"

EXPECTED="$(tr -d '\r' < "${WORKDIR}/SHA256SUMS.txt" | awk -v file="${ARCHIVE}" '$2 == file || $2 == ("*" file) { print $1; exit }')"
[ -n "${EXPECTED}" ] || fail "checksum for ${ARCHIVE} was not found in SHA256SUMS.txt"
EXPECTED="$(printf '%s' "${EXPECTED}" | tr 'A-F' 'a-f')"

if command -v sha256sum >/dev/null 2>&1; then
  ACTUAL="$(sha256sum "${WORKDIR}/${ARCHIVE}" | awk '{ print $1 }')"
elif command -v shasum >/dev/null 2>&1; then
  ACTUAL="$(shasum -a 256 "${WORKDIR}/${ARCHIVE}" | awk '{ print $1 }')"
else
  ACTUAL=""
  printf 'warning: neither sha256sum nor shasum is available; skipping checksum verification\n' >&2
fi

if [ -n "${ACTUAL}" ]; then
  ACTUAL="$(printf '%s' "${ACTUAL}" | tr 'A-F' 'a-f')"
  if [ "${ACTUAL}" != "${EXPECTED}" ]; then
    fail "checksum mismatch for ${ARCHIVE}"
  fi
  printf 'Checksum verified.\n'
fi

tar -xzf "${WORKDIR}/${ARCHIVE}" -C "${WORKDIR}"
[ -f "${WORKDIR}/whygit" ] || fail "whygit binary was not found in ${ARCHIVE}"

mkdir -p "${INSTALL_DIR}"
TMP_BIN="${INSTALL_DIR}/.whygit.tmp.$$"
cp "${WORKDIR}/whygit" "${TMP_BIN}"
chmod 0755 "${TMP_BIN}"
mv -f "${TMP_BIN}" "${INSTALL_DIR}/whygit"

printf 'Installed whygit to %s/whygit\n' "${INSTALL_DIR}"
case ":${PATH:-}:" in
  *":${INSTALL_DIR}:"*) ;;
  *) printf 'Add %s to your PATH: export PATH="%s:$PATH"\n' "${INSTALL_DIR}" "${INSTALL_DIR}" ;;
esac
"${INSTALL_DIR}/whygit" --version
