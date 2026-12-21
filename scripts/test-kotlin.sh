#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

KOTLIN_VERSION="${KOTLIN_VERSION:-2.1.10}"
JUNIT_VERSION="1.11.4"
MAVEN_CACHE="${MAVEN_CACHE:-/tmp/folio-maven}"
mkdir -p "${MAVEN_CACHE}"

fetch() {
  local url="$1"
  local out="$2"
  if [[ ! -f "${out}" ]]; then
    curl -fsSL "${url}" -o "${out}"
  fi
}

CONSOLE="${MAVEN_CACHE}/junit-platform-console-standalone-${JUNIT_VERSION}.jar"
fetch "https://repo1.maven.org/maven2/org/junit/platform/junit-platform-console-standalone/${JUNIT_VERSION}/junit-platform-console-standalone-${JUNIT_VERSION}.jar" "${CONSOLE}"

KOTLIN_LIB="/opt/kotlinc/lib"
if [[ ! -d "${KOTLIN_LIB}" ]]; then
  bash scripts/setup-cloud-env.sh
fi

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