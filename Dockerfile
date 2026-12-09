# Pacuare3 app image. The notebook space image is ./notebook/Dockerfile --
# those are the two images, on purpose.

FROM node:24-bookworm-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
RUN npm run build

FROM rust:1-bookworm AS build
WORKDIR /app
COPY . .
COPY --from=assets /app/public/build ./public/build
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/target/release/pacuare3 ./
COPY --from=build /app/public ./public
COPY --from=build /app/resources ./resources
COPY --from=build /app/database ./database
RUN mkdir -p storage/app
ENV APP_ENV=production
EXPOSE 8000
CMD ["./pacuare3"]
