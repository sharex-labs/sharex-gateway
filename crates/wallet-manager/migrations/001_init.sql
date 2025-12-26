-- Migration: Initial wallet management schema
-- Description: Creates tables for device wallets, transaction batches, and audit logs

-- Device Wallets Table
-- Stores encrypted wallet information mapped to device IDs
CREATE TABLE IF NOT EXISTS device_wallets (
    id TEXT PRIMARY KEY NOT NULL,
    device_id TEXT UNIQUE NOT NULL,
    wallet_address TEXT NOT NULL,
    encrypted_private_key BLOB NOT NULL,
    salt BLOB NOT NULL,
    nonce BLOB NOT NULL,
    derivation_index INTEGER NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    last_used_at TEXT,
    transaction_count INTEGER NOT NULL DEFAULT 0,
    CHECK(length(device_id) > 0),
    CHECK(length(wallet_address) = 42), -- EIP-55 address format 0x + 40 hex chars
    CHECK(derivation_index >= 0)
);

-- Index for fast device_id lookups
CREATE INDEX IF NOT EXISTS idx_device_wallets_device_id ON device_wallets(device_id);

-- Index for wallet address lookups
CREATE INDEX IF NOT EXISTS idx_device_wallets_wallet_address ON device_wallets(wallet_address);

-- Index for derivation index to ensure uniqueness and fast lookup
CREATE INDEX IF NOT EXISTS idx_device_wallets_derivation_index ON device_wallets(derivation_index);

-- Transaction Batches Table
-- Tracks transaction batches uploaded to blockchain
CREATE TABLE IF NOT EXISTS transaction_batches (
    id TEXT PRIMARY KEY NOT NULL,
    device_id TEXT NOT NULL,
    wallet_address TEXT NOT NULL,
    date_comparable TEXT NOT NULL,
    order_count INTEGER NOT NULL,
    total_amount TEXT NOT NULL,
    compressed_data BLOB NOT NULL,
    tx_hash TEXT,
    status TEXT NOT NULL DEFAULT 'Pending',
    error_message TEXT,
    created_at TEXT NOT NULL,
    submitted_at TEXT,
    confirmed_at TEXT,
    CHECK(order_count > 0),
    CHECK(length(total_amount) > 0),
    CHECK(status IN ('Pending', 'Submitted', 'Confirmed', 'Failed')),
    FOREIGN KEY (device_id) REFERENCES device_wallets(device_id)
);

-- Index for device_id lookups
CREATE INDEX IF NOT EXISTS idx_transaction_batches_device_id ON transaction_batches(device_id);

-- Index for wallet_address lookups
CREATE INDEX IF NOT EXISTS idx_transaction_batches_wallet_address ON transaction_batches(wallet_address);

-- Index for status filtering
CREATE INDEX IF NOT EXISTS idx_transaction_batches_status ON transaction_batches(status);

-- Index for tx_hash lookups
CREATE INDEX IF NOT EXISTS idx_transaction_batches_tx_hash ON transaction_batches(tx_hash);

-- Index for date filtering and sorting
CREATE INDEX IF NOT EXISTS idx_transaction_batches_created_at ON transaction_batches(created_at);

-- Audit Logs Table
-- Security audit trail for all wallet and transaction operations
CREATE TABLE IF NOT EXISTS audit_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp TEXT NOT NULL,
    operation TEXT NOT NULL,
    device_id TEXT,
    wallet_address TEXT,
    status TEXT NOT NULL,
    details TEXT,
    CHECK(length(operation) > 0),
    CHECK(status IN ('Success', 'Failure', 'Warning'))
);

-- Index for timestamp-based queries
CREATE INDEX IF NOT EXISTS idx_audit_logs_timestamp ON audit_logs(timestamp);

-- Index for device_id filtering
CREATE INDEX IF NOT EXISTS idx_audit_logs_device_id ON audit_logs(device_id);

-- Index for operation type filtering
CREATE INDEX IF NOT EXISTS idx_audit_logs_operation ON audit_logs(operation);

-- Metadata Table
-- Stores system-level metadata like next derivation index
CREATE TABLE IF NOT EXISTS metadata (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Initialize next derivation index
INSERT INTO metadata (key, value, updated_at)
VALUES ('next_derivation_index', '0', datetime('now'))
ON CONFLICT(key) DO NOTHING;

-- Initialize schema version
INSERT INTO metadata (key, value, updated_at)
VALUES ('schema_version', '1', datetime('now'))
ON CONFLICT(key) DO NOTHING;
