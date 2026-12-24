#!/bin/bash
# Installs GreenProof on an Ubuntu server, or updates it. Run as root:
#   curl -fsSL https://raw.githubusercontent.com/Ling2609/greenproof/main/deploy/setup.sh | bash -s -- your.domain
# Nothing is compiled here, so a server with 1 GB of memory is enough.
set -euo pipefail

main() {
  local files=${FILES:-https://raw.githubusercontent.com/Ling2609/greenproof/main}
  local image=${IMAGE:-https://github.com/Ling2609/greenproof/releases/download/latest/greenproof.tar.gz}
  local dir=${DIR:-/opt/greenproof} domain=${1:-}

  [ "$(id -u)" = 0 ] || { echo "Run this as root (put sudo before bash)."; exit 1; }
  mkdir -p "$dir"
  cd "$dir"
  if [ ! -f .env ]; then
    [[ $domain =~ ^[A-Za-z0-9.-]+$ ]] || { echo "Add your domain at the end, such as: bash -s -- green.example.org"; exit 1; }
    printf 'DOMAIN=%s\nSIGNUPS=invited\n' "${domain,,}" > .env
    chmod 600 .env
  elif [ -n "$domain" ]; then
    sed -i "s/^DOMAIN=.*/DOMAIN=${domain,,}/" .env
  fi

  if ! docker compose version > /dev/null 2>&1; then
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq docker.io docker-compose-v2 > /dev/null
  fi

  # Download everything before touching a site that is already running.
  curl -fsSL --retry 3 "$files/compose.yaml" -o compose.new
  curl -fsSL --retry 3 "$image" -o image.new
  gzip -t image.new

  if [ -n "$(docker compose ps -q greenproof 2> /dev/null)" ]; then
    echo "Making a backup first."
    docker compose exec -T greenproof greenproof backup /data/backup
  fi
  mv compose.new compose.yaml
  docker load -q -i image.new
  rm image.new
  docker compose up -d --no-build --remove-orphans
  docker image prune -f > /dev/null

  for _ in $(seq 30); do
    if docker compose exec -T caddy wget -qO- http://greenproof:3001/healthz > /dev/null 2>&1; then
      echo "GreenProof is running. Open https://$(sed -n 's/^DOMAIN=//p' .env) (the first visit can take a minute)."
      return
    fi
    sleep 1
  done
  echo "GreenProof did not start. Its last messages:"
  docker compose logs --tail 20 greenproof
  exit 1
}

# In a function, so a download that stops halfway runs nothing.
main "$@"
