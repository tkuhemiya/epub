#!/usr/bin/env bash
# Idempotent Cloud Agent / CI setup for Folio Android (Rune) development.
set -euo pipefail

RUNE_CLI_REV="53027b66d2b168f86a5920c42edc1fa17fbe0cc4"
KOTLIN_VERSION="2.5.0"
ANDROID_CMDLINE_TOOLS_BUILD="11076708"
ANDROID_PLATFORM="android-35"
ANDROID_BUILD_TOOLS="35.0.0"
ANDROID_NDK_VERSION="29.0.14206865"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

APT_PACKAGES=(
  build-essential
  pkg-config
  curl
  unzip
  git
  openjdk-17-jdk-headless
  libxkbcommon0
  libwayland-client0
  libvulkan1
  mesa-vulkan-drivers
  libfontconfig1
  fonts-dejavu-core
)

install_apt() {
  local missing=()
  for pkg in "${APT_PACKAGES[@]}"; do
    if ! dpkg -s "$pkg" >/dev/null 2>&1; then
      missing+=("$pkg")
    fi
  done
  if ((${#missing[@]} > 0)); then
    sudo DEBIAN_FRONTEND=noninteractive apt-get update -qq
    sudo DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${missing[@]}"
  fi
}

install_rustup() {
  if ! command -v rustup >/dev/null 2>&1; then
  curl -fsSL https://sh.rustup.rs | sh -s -- -y --default-toolchain none
  fi
  # shellcheck source=/dev/null
  source "${HOME}/.cargo/env" 2>/dev/null || true
  if [[ -x /usr/local/cargo/env ]]; then
    # shellcheck source=/dev/null
    source /usr/local/cargo/env
  fi
  (cd "${REPO_ROOT}" && rustup show)
  rustup target add aarch64-linux-android x86_64-linux-android
}

install_kotlin() {
  local install_root="/opt/kotlinc"
  if [[ -x "${install_root}/bin/kotlinc" ]]; then
    local current
    current="$("${install_root}/bin/kotlinc" -version 2>&1 | head -1 || true)"
    if [[ "$current" == *"${KOTLIN_VERSION}"* ]]; then
      return 0
    fi
  fi
  local zip_url="https://github.com/JetBrains/kotlin/releases/download/v${KOTLIN_VERSION}/kotlin-compiler-${KOTLIN_VERSION}.zip"
  local tmp
  tmp="$(mktemp -d)"
  curl -fsSL -o "${tmp}/kotlin.zip" "${zip_url}"
  unzip -q "${tmp}/kotlin.zip" -d "${tmp}"
  rm -f "${tmp}/kotlin.zip"
  sudo rm -rf "${install_root}"
  sudo mv "${tmp}/kotlinc" "${install_root}"
  rm -rf "${tmp}"
  sudo ln -sf "${install_root}/bin/kotlinc" /usr/local/bin/kotlinc
}

install_android_sdk() {
  local sdk_root="${HOME}/android-sdk"
  local cmdline="${sdk_root}/cmdline-tools/latest/bin/sdkmanager"
  if [[ ! -x "${cmdline}" ]]; then
    mkdir -p "${sdk_root}/cmdline-tools"
    local zip_url="https://dl.google.com/android/repository/commandlinetools-linux-${ANDROID_CMDLINE_TOOLS_BUILD}_latest.zip"
    local tmp
    tmp="$(mktemp -d)"
    curl -fsSL -o "${tmp}/cmdline-tools.zip" "${zip_url}"
    unzip -q "${tmp}/cmdline-tools.zip" -d "${tmp}/unpack"
    rm -rf "${sdk_root}/cmdline-tools/latest"
    mv "${tmp}/unpack/cmdline-tools" "${sdk_root}/cmdline-tools/latest"
    rm -rf "${tmp}"
  fi

  export ANDROID_HOME="${sdk_root}"
  export ANDROID_SDK_ROOT="${sdk_root}"
  # `yes` gets SIGPIPE (141) when sdkmanager stops reading; not a failure under pipefail.
  set +o pipefail
  yes | "${cmdline}" --licenses >/dev/null
  set -o pipefail
  "${cmdline}" \
    "platform-tools" \
    "platforms;${ANDROID_PLATFORM}" \
    "build-tools;${ANDROID_BUILD_TOOLS}" \
    "ndk;${ANDROID_NDK_VERSION}"

  local ndk_home="${sdk_root}/ndk/${ANDROID_NDK_VERSION}"
  if [[ ! -d "${ndk_home}" ]]; then
    echo "expected NDK at ${ndk_home}" >&2
    exit 1
  fi

  sudo tee /etc/profile.d/folio-android-sdk.sh >/dev/null <<EOF
# Folio / Rune Android SDK (scripts/setup-cloud-env.sh)
export ANDROID_HOME="${sdk_root}"
export ANDROID_SDK_ROOT="${sdk_root}"
export ANDROID_NDK_HOME="${ndk_home}"
export ANDROID_NDK_LATEST_HOME="${ndk_home}"
export PATH="\${ANDROID_HOME}/emulator:\${ANDROID_HOME}/cmdline-tools/latest/bin:\${ANDROID_HOME}/platform-tools:\${ANDROID_HOME}/build-tools/${ANDROID_BUILD_TOOLS}:\${PATH}"
EOF
}

install_rune_cli() {
  # shellcheck source=/dev/null
  source "${HOME}/.cargo/env" 2>/dev/null || true
  if [[ -x /usr/local/cargo/env ]]; then
    # shellcheck source=/dev/null
    source /usr/local/cargo/env
  fi
  if command -v rune >/dev/null 2>&1; then
    local built_rev
    built_rev="$(rune --version 2>/dev/null | grep -oE '[0-9a-f]{40}' | head -1 || true)"
    if [[ "${built_rev}" == "${RUNE_CLI_REV}" ]]; then
      return 0
    fi
  fi
  cargo install --locked \
    --git https://github.com/anomalyco/rune \
    --rev "${RUNE_CLI_REV}" \
    rune-cli
}

configure_git_hooks() {
  git -C "${REPO_ROOT}" config core.hooksPath .githooks
}

main() {
  cd "${REPO_ROOT}"
  install_apt
  install_rustup
  install_kotlin
  bash "${SCRIPT_DIR}/setup-kotlin-test-deps.sh"
  install_android_sdk
  install_rune_cli
  configure_git_hooks
  # shellcheck source=/dev/null
  source /etc/profile.d/folio-android-sdk.sh
  echo "setup-cloud-env: OK (rune=$(command -v rune), kotlinc=$(command -v kotlinc), ndk=${ANDROID_NDK_VERSION})"
}

main "$@"