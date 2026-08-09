FROM node:24-bookworm-slim AS base
WORKDIR /app

FROM base AS build

COPY package.json package-lock.json ./
RUN npm ci

COPY . .
RUN node ace build

FROM base

ENV NODE_ENV=production
# AdonisJS defaults to port 3333; matches the original app's own default port.
# Override with -e PORT=... at run time.
ENV PORT=44100

# `node ace build` compiles the app and copies package.json/package-lock.json
# plus the "metaFiles" declared in adonisrc.ts (resources/views, public) into
# ./build -- this is a self-contained copy of the app, so nothing besides it
# needs to make it into the final image.
COPY --from=build /app/build ./
RUN npm ci --omit=dev

EXPOSE 44100

CMD ["npm", "run", "start:prod"]
