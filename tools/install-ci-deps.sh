#!/usr/bin/env bash
# GitHub Ubuntu runner images occasionally have incomplete package indexes or
# hang on a mirror. Keep signature checks enabled, bound every apt call, retry,
# and use Ubuntu's official signed archive only when the configured sources
# cannot resolve packages.
set -euo pipefail
if [ "$#" -eq 0 ]; then
  echo "usage: $0 PACKAGE..." >&2
  exit 2
fi

export DEBIAN_FRONTEND=noninteractive
APT_TIMEOUT="${NCAST_APT_TIMEOUT:-180}"

run_apt() {
  timeout "$APT_TIMEOUT" sudo -E apt-get \
    -o Acquire::Retries=2 \
    -o Acquire::http::Timeout=20 \
    -o Acquire::https::Timeout=20 \
    -o Dpkg::Options::=--force-confdef \
    -o Dpkg::Options::=--force-confold \
    "$@"
}

for attempt in 1 2 3; do
  echo "apt attempt ${attempt}/3 for: $*"
  if run_apt update && run_apt install -y "$@"; then
    exit 0
  fi
  if [ "$attempt" -eq 2 ]; then
    . /etc/os-release
    if [ "$ID" = ubuntu ] && [[ "$VERSION_CODENAME" =~ ^[a-z]+$ ]] &&
       [ -r /usr/share/keyrings/ubuntu-archive-keyring.gpg ]; then
      case "$(dpkg --print-architecture)" in
        amd64|amd64v3|i386)
          uri=https://archive.ubuntu.com/ubuntu ;;
        arm64|armhf|ppc64el|s390x|riscv64)
          uri=https://ports.ubuntu.com/ubuntu-ports ;;
        *) echo "Unsupported fallback architecture" >&2; exit 1 ;;
      esac
      printf 'Types: deb\nURIs: %s\nSuites: %s %s-updates %s-security\nComponents: main restricted universe multiverse\nSigned-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\n' \
        "$uri" "$VERSION_CODENAME" "$VERSION_CODENAME" "$VERSION_CODENAME" |
        sudo tee /etc/apt/sources.list.d/ncast-ci-fallback.sources >/dev/null
      echo "Added signed Ubuntu archive fallback: $uri" >&2
    fi
  fi
  if [ "$attempt" -lt 3 ]; then sleep "$((attempt * 10))"; fi
done
echo "CI dependency installation failed after three bounded attempts" >&2
exit 1
