#!/usr/bin/env bash
# Starts the image twice with the same volume: the identity must not change.
set -euo pipefail

image=$1
name=pontway-image-check
volume=pontway-image-check-data

cleanup() {
  docker rm -f "$name" > /dev/null 2>&1 || true
  docker volume rm "$volume" > /dev/null 2>&1 || true
}
trap cleanup EXIT

endpoint_id() {
  docker run -d --name "$name" --read-only --cap-drop ALL -v "$volume:/data" "$image" > /dev/null || return 1
  local id
  for _ in $(seq 20); do
    id=$(docker logs "$name" 2>&1 | sed -n 's/^Endpoint ID: //p')
    if [ -n "$id" ]; then
      docker rm -f "$name" > /dev/null
      echo "$id"
      return 0
    fi
    sleep 1
  done
  docker logs "$name" >&2
  return 1
}

first=$(endpoint_id)
second=$(endpoint_id)
if [ "$first" != "$second" ]; then
  echo "The identity changed after a restart" >&2
  exit 1
fi
echo "Same identity after a restart: $first"
