#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

JUNIT_VERSION="1.11.4"
DEPS_DIR="target/kotlin-test-deps"
CONSOLE="${DEPS_DIR}/junit-platform-console-standalone-${JUNIT_VERSION}.jar"

kotlinc_lib_dir() {
  local kc
  kc="$(command -v kotlinc)" || {
    echo "test-kotlin.sh: kotlinc not on PATH. Install Kotlin (e.g. brew install kotlin on macOS, or scripts/setup-cloud-env.sh on Ubuntu), then run: bash scripts/setup-kotlin-test-deps.sh" >&2
    return 1
  }
  local bindir
  bindir="$(cd "$(dirname "${kc}")" && pwd)"
  local lib="${bindir}/../lib"
  if [[ ! -d "${lib}" ]]; then
    lib="$(cd "${bindir}/.." && pwd)/lib"
  fi
  if [[ ! -f "${lib}/kotlin-stdlib.jar" && -f /opt/kotlinc/lib/kotlin-stdlib.jar ]]; then
    lib="/opt/kotlinc/lib"
  fi
  if [[ ! -f "${lib}/kotlin-stdlib.jar" ]]; then
    echo "test-kotlin.sh: kotlin-stdlib.jar not found under ${lib}. Check your Kotlin install." >&2
    return 1
  fi
  (cd "${lib}" && pwd)
}

if [[ ! -f "${CONSOLE}" ]]; then
  echo "test-kotlin.sh: missing ${CONSOLE}. Run: bash scripts/setup-kotlin-test-deps.sh" >&2
  exit 1
fi

KOTLIN_LIB="$(kotlinc_lib_dir)"
OUT="${TMPDIR:-/tmp}/folio-kotlin-test"
rm -rf "${OUT}"
mkdir -p "${OUT}/classes" "${OUT}/test-classes"

LOGIC_ROOT="apps/folio/android/kotlin/app/folio/logic"
TEST_ROOT="apps/folio/android/kotlin-jvm-test/app/folio/logic"
SOURCES=("${LOGIC_ROOT}/"*.kt)
TESTS=("${TEST_ROOT}/"*Test.kt)

kotlinc -classpath "${KOTLIN_LIB}/kotlin-stdlib.jar" \
  "${SOURCES[@]}" -d "${OUT}/classes"

kotlinc -classpath "${OUT}/classes:${CONSOLE}:${KOTLIN_LIB}/kotlin-stdlib.jar" \
  "${TESTS[@]}" -d "${OUT}/test-classes"

java -jar "${CONSOLE}" execute \
  --classpath "${OUT}/classes:${OUT}/test-classes:${CONSOLE}:${KOTLIN_LIB}/kotlin-stdlib.jar" \
  --scan-class-path "${OUT}/test-classes"

echo "test-kotlin.sh: OK"