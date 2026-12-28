#!/usr/bin/env bash
set -euo pipefail
revision=${1:?expected core revision}
[[ "$revision" == 846f1ffdfe423686b5726a65beda39443a9f673c ]]
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
archive=thehole-v0.4.0-linux-x86_64.tar.gz
curl -fsSL --retry 3 "https://github.com/theholecore/thehole/releases/download/v0.4.0/$archive" -o "$archive"
curl -fsSL --retry 3 "https://raw.githubusercontent.com/theholecore/thehole/$revision/packaging/stack.sh" -o stack
echo "200a5877243906bff2405d812f429dc582ddf1a908b5edf2bf8a3c95b7a5ae12  $archive" | sha256sum --strict -c -
echo "1b78143819b71f0560679c1089489b307128c7c02938e28fb426bfb9d69f91ab  stack" | sha256sum --strict -c -
tar -xzf "$archive" --strip-components=1
sha256sum --strict -c SHA256SUMS
[[ $(cat REVISION) == "$revision" ]]
docker build --builder default --label "org.opencontainers.image.revision=$revision" --tag "paired-core:$revision" -f - . <<'DOCKER'
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* && install -d -o 10001 -g 10001 -m 700 /data
COPY thehole /usr/local/bin/zurvan
COPY thehole-reality /usr/local/bin/thehole-reality
COPY REALITY-NOTICES /usr/share/doc/thehole/
COPY --chmod=755 stack /usr/local/bin/stack
WORKDIR /data
USER 10001:10001
CMD ["/usr/local/bin/stack"]
DOCKER
