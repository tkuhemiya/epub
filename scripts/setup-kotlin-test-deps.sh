#!/usr/bin/env bash
# Downloads pinned JUnit jars for scripts/test-kotlin.sh (setup only; needs network).
set -euo pipefail
cd "$(dirname "$0")/.."

JUNIT_VERSION="1.11.4"
JUNIT_SHA256="b016ef6b1c3454d6d7c2c88ce081dabf289699686af6622d6e4e2e1b54b4a2fc"
JUNIT_URL="https://repo1.maven.org/maven2/org/junit/platform/junit-platform-console-standalone/${JUNIT_VERSION}/junit-platform-console-standalone-${JUNIT_VERSION}.jar"

DEST_DIR="target/kotlin-test-deps"
mkdir -p "${DEST_DIR}"
JAR="${DEST_DIR}/junit-platform-console-standalone-${JUNIT_VERSION}.jar"

if [[ -f "${JAR}" ]]; then
  if sha256sum -c <<<"${JUNIT_SHA256}  ${JAR}" >/dev/null 2>&1; then
    echo "setup-kotlin-test-deps: ${JAR} already present"
    exit 0
  fi
  rm -f "${JAR}"
fi

tmp="$(mktemp)"
curl -fsSL "${JUNIT_URL}" -o "${tmp}"
echo "${JUNIT_SHA256}  ${tmp}" | sha256sum -c -
mv "${tmp}" "${JAR}"
echo "setup-kotlin-test-deps: OK (${JAR})"