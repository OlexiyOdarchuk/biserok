#!/usr/bin/env bash
# Run locally from the repository root. This command never publishes a release.
set -euo pipefail
repo=OlexiyOdarchuk/biserok
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
key="${HOME}/.config/biserok/release.pem"
openssl pkey -in "$key" -pubout -outform DER | tail -c 32 | cmp - packaging/windows/release.pub
mkdir -p target
out=$(mktemp -d "target/release-$version.XXXXXXXX")
if [[ ${1:-} == local ]]; then
    cargo build --locked --release --target x86_64-pc-windows-gnu
    cp target/x86_64-pc-windows-gnu/release/biser_ok.exe "$out/BiserOK.exe"
else
    run=${1:?Provide the main CI run ID or local}
    [[ $run =~ ^[0-9]+$ ]] || exit 1
    [[ -z $(git status --porcelain) ]] || { echo 'Clean checkout required' >&2; exit 1; }
    state=$(gh run view "$run" -R "$repo" --json headSha,headBranch,workflowName,event,conclusion --jq '[.headSha,.headBranch,.workflowName,.event,.conclusion]|join(" ")')
    [[ $state == "$(git rev-parse HEAD) main Rust push success" ]] || { echo 'Expected successful main CI at HEAD' >&2; exit 1; }
    gh run download "$run" -R "$repo" -n BiserOK-Windows-x64 -D "$out/ci"
    cp "$out/ci/target/release/biser_ok.exe" "$out/BiserOK.exe"
fi
printf '%s\n' "$version" > "$out/BiserOK.version"
digest=$(sha256sum "$out/BiserOK.exe" | cut -d' ' -f1)
printf 'BiserOK-windows-x64 %s %s\n' "$version" "$digest" > "$out/message"
openssl pkeyutl -sign -rawin -inkey "$key" -in "$out/message" -out "$out/BiserOK.sig"
openssl pkeyutl -verify -rawin -inkey "$key" -in "$out/message" -sigfile "$out/BiserOK.sig"
echo "$out"
