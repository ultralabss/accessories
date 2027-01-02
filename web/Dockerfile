# The website accessories.ultralabs.app: plain files behind a small nginx.
# Build context = this folder (web/):
#   docker build -t ultra-accessories-web web
#   docker run --rm -p 127.0.0.1:3518:3518 ultra-accessories-web
# No environment variables at run time, no secrets, not root. Build args: see README.md (wishlist). Health check: GET /healthz.

# The result is plain files, so it is built on the host's own architecture and
# only the last stage is made for the target one.
FROM --platform=$BUILDPLATFORM node:22-alpine@sha256:83d923b3c7447fd998cbada9d918d67f64efc7375a104f4ce681f0e8cd496400 AS builder
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY . .
# The wishlist form is in the download page only when both are given (see README.md); they are public values.
ARG WISHLIST_API=""
ARG TURNSTILE_SITEKEY=""
ENV WISHLIST_API=$WISHLIST_API TURNSTILE_SITEKEY=$TURNSTILE_SITEKEY
RUN npm run build

FROM nginxinc/nginx-unprivileged:1.30-alpine-slim@sha256:5d8bb9437d74a600ec5dbf90c035451c724dc33eac8d3a71078f6f8612c345f6 AS runner
COPY nginx.conf /etc/nginx/nginx.conf
COPY --from=builder /app/dist /srv/web
EXPOSE 3518
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD wget -q -O /dev/null http://127.0.0.1:3518/healthz || exit 1
CMD ["nginx", "-g", "daemon off;"]
