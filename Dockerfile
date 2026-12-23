FROM node:22-slim AS site
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
RUN npx vite build

FROM rust:1-slim-bookworm AS server
WORKDIR /app
COPY server server
COPY --from=site /app/dist dist
RUN cargo build --release --locked --manifest-path server/Cargo.toml

FROM debian:bookworm-slim
RUN useradd --uid 1000 greenproof && install -d -o greenproof /data
COPY --from=server /app/server/target/release/greenproof /usr/local/bin/
USER greenproof
ENV DATA_DIR=/data ADDR=0.0.0.0:3001
VOLUME /data
EXPOSE 3001
CMD ["greenproof"]
