#!/usr/bin/env bash
# GitHub Ubuntu runner images occasionally have incomplete package indexes.
# Keep signature checks enabled, retry boundedly, and use Ubuntu's official
# signed archive only when the configured sources cannot resolve packages.
set -euo pipefail
if [ "$#" -eq 0 ]; then
  echo "usage: $0 PACKAGE..." >&2
  exit 2
fi
for attempt in 1 2 3; do
  if sudo apt-get -o Acquire::Retries=3 -o APT::Update::Error-Mode=any update &&
     sudo apt-get -o Acquire::Retries=3 install -y "$@"; then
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
    fi
  fi
  if [ "$attempt" -lt 3 ]; then sleep "$((attempt * 10))"; fi
done
echo "CI dependency installation failed after three attempts" >&2
exit 1
