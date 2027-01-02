# The service behind the contact page. Build context = this folder (web/contact/):
#   docker build -t ultra-accessories-contact web/contact
# Variables: SMTP_HOST, SMTP_PORT (587), SMTP_USER, SMTP_PASS, MAIL_FROM, MAIL_TO (hello@ultra-labs.eu).
# Not root, writes nothing. Health check: GET /healthz.
FROM node:22-alpine@sha256:83d923b3c7447fd998cbada9d918d67f64efc7375a104f4ce681f0e8cd496400
ENV NODE_ENV=production
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --omit=dev --ignore-scripts --no-audit --no-fund
COPY server.mjs mail.mjs choices.mjs ./
USER node
EXPOSE 3519
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD wget -q -O /dev/null http://127.0.0.1:3519/healthz || exit 1
CMD ["node", "server.mjs"]
