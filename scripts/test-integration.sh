#!/usr/bin/env bash
set -euo pipefail

container=$(docker run --rm -d \
    -p 127.0.0.1::8081 gcr.io/google.com/cloudsdktool/google-cloud-cli:594.0.0-emulators \
    gcloud beta emulators firestore start --host-port=0.0.0.0:8081 --project=demo-rust-gcp-bootstrap)
trap 'docker stop "$container" >/dev/null 2>&1 || true' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

endpoint=$(docker port "$container" 8081/tcp)
if [[ ! "$endpoint" =~ ^127\.0\.0\.1:([0-9]+)$ ]]; then
    echo "Expected a loopback-only test database port" >&2
    exit 1
fi
attempt=0
until curl --noproxy "*" --fail --silent --max-time 1 "http://$endpoint/" >/dev/null 2>&1; do
    attempt=$((attempt + 1))
    if (( attempt >= 60 )); then
        docker logs "$container" >&2
        exit 1
    fi
    sleep 1
done

FIRESTORE_EMULATOR_HOST="$endpoint" cargo test --locked -p api --features integration-tests --test graphql
