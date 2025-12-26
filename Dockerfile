# Build stage
FROM rust:1.82-alpine AS builder

# Install build dependencies
RUN apk add --no-cache musl-dev pkgconfig openssl-dev openssl-libs-static

# Set working directory
WORKDIR /app

# Copy Cargo files
COPY Cargo.toml Cargo.lock ./
COPY crates/ ./crates/

# Build the application
RUN cargo build --release --bin sharex-gateway-api

# Runtime stage
FROM alpine:3.19

# Install runtime dependencies (including wget for healthcheck)
RUN apk add --no-cache ca-certificates libgcc wget

# Create non-root user
RUN addgroup -g 1000 app && \
    adduser -D -s /bin/sh -u 1000 -G app app

# Create app directory and data directories
WORKDIR /app
RUN mkdir -p /app/data/logs && chown -R app:app /app/data

# Copy the binary from builder stage
COPY --from=builder /app/target/release/sharex-gateway-api ./sharex-gateway-api

# Copy data directory (device registry)
COPY --chown=app:app data/ ./data/

# Change ownership to app user
RUN chown app:app /app/sharex-gateway-api && \
    chmod +x /app/sharex-gateway-api

# Switch to non-root user
USER app

# Expose port
EXPOSE 3000

# Health check - use 127.0.0.1 instead of localhost to avoid IPv6 issues
# Increased start-period to allow wallet manager initialization
HEALTHCHECK --interval=30s --timeout=10s --start-period=15s --retries=3 \
    CMD wget --quiet --tries=1 --spider http://127.0.0.1:3000/health || exit 1

# Set default environment variables
ENV API_HTTP_HOST=0.0.0.0
ENV API_HTTP_PORT=3000
ENV API_LOG_DIR=/app/data/logs
ENV DEVICE_REGISTRY_PATH=/app/data/device.csv

# Run the application
CMD ["./sharex-gateway-api"]
