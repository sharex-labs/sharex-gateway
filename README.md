# ShareX Gateway (Rust) 🚀

A high-performance blockchain gateway service built with Rust for managing device wallets and transaction batches on opBNB. This service provides secure wallet generation, encrypted private key storage, and direct blockchain transaction submission for IoT devices.

## ✨ Features

### Core Features

- **Autonomous Wallet Management**: Automatic HD wallet generation for devices using BIP-39/BIP-44
- **Deterministic Wallet Cache**: Wallets are derived from the master mnemonic at startup and held only in memory
- **Blockchain Integration**: Direct transaction submission to opBNB mainnet via DeshareVault smart contract
- **Transaction Compression**: FastLZ/zlib compression achieving ~40% size reduction
- **Device Registration**: Automatic wallet creation and mapping for new devices
- **Audit Trail**: Complete logging of wallet operations and transactions
- **Pagination Support**: Efficient device listing with pagination
- **Transaction Tracking**: Full status tracking from pending to confirmed

### Security Features

- 🔒 **Deterministic Derivation**: Private keys are generated on-demand from the master mnemonic (nothing persisted on disk)
- 🔒 **Secret Minimization**: Only the mnemonic and registry CSV are required at rest
- 🔒 **HD Wallet Generation**: Secure BIP-44 derivation from master mnemonic
- 🔒 **Zero Key Exposure**: Devices never handle private keys
- 🔒 **Secure Memory Handling**: Automatic zeroization of sensitive data

### API Features

- **RESTful Endpoints**: Modern REST API with JSON responses
- **Transaction Batching**: Efficient batch upload with compression
- **Status Queries**: Real-time transaction status tracking
- **Device Management**: Complete device lifecycle management
- **Health Monitoring**: Comprehensive health check endpoints

## 🛠️ Tech Stack

- **Language**: Rust 2021 Edition
- **Web Framework**: Axum (high-performance async)
- **Blockchain**: Alloy v0.6 (opBNB/Ethereum)
- **Wallet Derivation**: BIP-39/BIP-44 with coins-bip32/coins-bip39 (in-memory cache)
- **Compression**: zlib (flate2 crate)
- **Async Runtime**: Tokio
- **Logging**: Tracing + Tracing Subscriber

## 🚀 Quick Start

### Prerequisites

- Rust 1.70+ (Install from [rustup.rs](https://rustup.rs/))
- Access to opBNB RPC endpoint
- DeshareVault smart contract address

### 1. Clone and Setup

```bash
# Navigate to the project
cd sharex-gateway/sharex-gateway-rs

# Copy environment configuration
cp .env.example .env.local

# Edit .env.local with your configuration
```

### 2. Environment Configuration

Create `.env.local` with the following variables:

```bash
# Server Configuration
API_HTTP_HOST=0.0.0.0
API_HTTP_PORT=3000
API_KEYS=key1,key2            # Optional: comma-separated API keys enforced via x-api-key header
API_LOG_DIR=data/logs          # Where execution logs are written

# Wallet Derivation
MASTER_MNEMONIC=<12-or-24-word-mnemonic>
DEVICE_REGISTRY_PATH=data/device.csv         # CSV registry mapping device IDs to derivation indices

# Blockchain Configuration
OPBNB_RPC_URL=https://opbnb-mainnet-rpc.bnbchain.org
DESHARE_CONTRACT_ADDRESS=0x...               # Your DeshareVault contract address
```

### 3. Prepare Wallet Inputs

- Provide a deterministic BIP-39 mnemonic (`MASTER_MNEMONIC`). For testing you can use the Hardhat default phrases such as `"test test ... junk"` (12 words) or `"abandon ... abandon art"` (24 words).
- Maintain `data/device.csv` with one device identifier per line. The order of the file defines the derivation index for each device (first line -> index 0, etc.).
- On startup the API derives every device wallet in-memory from the mnemonic; nothing is persisted to disk.

### 4. Build and Run

```bash
# Build all crates
cargo build --release

# Run the API server
cargo run --bin sharex-gateway-api

# Or use bacon for development with hot reload
bacon serve
```

The API will be available at `http://localhost:3000`

## 📖 API Documentation

### Merchant → Gateway → opBNB Flow

1. **Provisioning**: On startup `WalletManager::new` loads `data/device.csv`, derives wallets from `MASTER_MNEMONIC`, and keeps all key material strictly in memory.
2. **Batch submission**: The merchant server calls `POST /api/v1/transactions/batch` with raw business JSON plus the `x-api-key` header.
3. **Wallet lookup**: The Gateway verifies the `deviceId` is provisioned and pulls the associated wallet address and private key from `WalletManager`.
4. **Compression & packaging**: The handler validates `transactionData`, compresses it with zlib, and builds `TransactionBatchParams` using the provided order statistics.
5. **Signing & relay**: `BlockchainClient::upload_transaction_batch` signs inside the Gateway, sends the DeshareVault call through `OPBNB_RPC_URL`, and waits for the transaction hash.
6. **Response**: On success the Gateway updates in-memory usage stats and returns `TransactionBatchResponse` (including `transactionHash` and compression info) to the merchant server.

```mermaid
sequenceDiagram
    participant Merchant as Merchant Server
    participant Gateway as ShareX Gateway API
    participant WalletMgr as Wallet Manager
    participant Blockchain as Blockchain Client
    participant RPC as opBNB RPC
    participant Chain as opBNB Chain

    rect rgb(245,245,245)
    note over Gateway,WalletMgr: Startup provisioning
    Gateway->>WalletMgr: WalletManager::new(MASTER_MNEMONIC, device.csv)
    WalletMgr-->>Gateway: device wallets cached in memory
    end

    Merchant->>Gateway: POST /api/v1/transactions/batch
    Gateway->>WalletMgr: is_registered_device / wallet_for
    WalletMgr-->>Gateway: WalletInfo + private key
    Gateway->>Gateway: Validate JSON + zlib compress
    Gateway->>Blockchain: upload_transaction_batch(params, private key)
    Blockchain->>RPC: DeshareVault.uploadTransactionBatch
    RPC->>Chain: Execute contract call
    Chain-->>RPC: Transaction receipt (txHash)
    RPC-->>Blockchain: txHash
    Blockchain-->>Gateway: txHash
    Gateway->>WalletMgr: record_usage(deviceId)
    Gateway-->>Merchant: TransactionBatchResponse(success, txHash, batchInfo)
```

### Health Check Endpoints

- `GET /` - Welcome message with API information
- `GET /health` - Simple health check (returns 200 OK)
- `GET /health/detailed` - Detailed health information

### Wallet Management & Transaction Gateway Endpoints

#### Register Device

Registers a new device and generates an HD wallet for it.

```http
POST /api/v1/devices/register
Content-Type: application/json

{
  "deviceId": "DEVICE_001"
}
```

**Response:**
```json
{
  "success": true,
  "message": "Device registered successfully",
  "device": {
    "deviceId": "DEVICE_001",
    "walletAddress": "0x742d35Cc6634C0532925a3b844Bc9e7595f0bEb",
    "derivationIndex": 0,
    "createdAt": "2024-01-15T10:30:00Z"
  }
}
```

#### Get Device Information

Retrieves wallet information for a specific device.

```http
GET /api/v1/devices/{deviceId}
```

#### List All Devices

Lists all registered devices with pagination.

```http
GET /api/v1/devices?page=1&per_page=50
```

**Response:**
```json
{
  "success": true,
  "devices": [
    {
      "deviceId": "DEVICE_001",
      "walletAddress": "0x742d35Cc6634C0532925a3b844Bc9e7595f0bEb",
      "derivationIndex": 0,
      "createdAt": "2024-01-15T10:30:00Z",
      "lastUsedAt": "2024-01-15T11:00:00Z",
      "transactionCount": 5,
      "status": "active"
    }
  ],
  "pagination": {
    "page": 1,
    "perPage": 50,
    "total": 100,
    "totalPages": 2
  }
}
```

#### Upload Transaction Batch

Uploads a batch of transactions for a device. The gateway will:
1. Derive the device wallet from the master mnemonic
2. Compress transaction data using zlib
3. Submit to opBNB blockchain via DeshareVault contract

**Example 1: Simple Transaction**

```bash
curl -X POST http://localhost:3000/api/v1/transactions/batch \
  -H 'Content-Type: application/json' \
  -H 'x-api-key: your-api-key' \
  -d '{
    "deviceId": "DEVICE_001",
    "dateComparable": "20250131",
    "orderCount": 1,
    "totalAmount": "99.99",
    "transactionData": "{\"transactions\":[{\"id\":1,\"amount\":99.99}]}"
  }'
```

**Example 2: TanBao (Borrow Power Bank) Transaction**

```bash
curl -X POST http://localhost:3000/api/v1/transactions/batch \
  -H 'Content-Type: application/json' \
  -H 'x-api-key: your-api-key' \
  -d '{
    "deviceId": "DEVICE_001",
    "dateComparable": "20250131",
    "orderCount": 1,
    "totalAmount": "0",
    "transactionData": "{\"type\":\"tanBao\",\"cDB\":\"00000000044241501256\",\"normal\":true,\"status\":1,\"taskModel\":{\"addTime\":1761648445000,\"userId\":1043750315}}"
  }'
```

**Example 3: HuanBao (Return Power Bank) Transaction**

```bash
curl -X POST http://localhost:3000/api/v1/transactions/batch \
  -H 'Content-Type: application/json' \
  -H 'x-api-key: your-api-key' \
  -d '{
    "deviceId": "DEVICE_001",
    "dateComparable": "20250131",
    "orderCount": 1,
    "totalAmount": "0",
    "transactionData": "{\"type\":\"huanBao\",\"borrowing\":true,\"capacity\":19,\"deviceId\":125650,\"devicePosition\":\"2\"}"
  }'
```

**Example 4: Mixed Batch (Multiple Transactions)**

```bash
curl -X POST http://localhost:3000/api/v1/transactions/batch \
  -H 'Content-Type: application/json' \
  -H 'x-api-key: your-api-key' \
  -d '{
    "deviceId": "DEVICE_001",
    "dateComparable": "20250131",
    "orderCount": 2,
    "totalAmount": "0",
    "transactionData": "{\"transactions\":[{\"type\":\"tanBao\",\"timestamp\":1738301097},{\"type\":\"huanBao\",\"timestamp\":1738301098}]}"
  }'
```

**Response:**
```json
{
  "success": true,
  "transactionHash": "0xba9da49e0a22cec7085ccb30a7184c84007cd3858b1a2308da7ae13003cca299",
  "message": "Transaction batch submitted successfully",
  "batchInfo": {
    "deviceId": "DEVICE_001",
    "walletAddress": "0x78D69ACbecc70349B11eA45259E0A0ae41A07e75",
    "orderCount": 1,
    "totalAmount": "99.99",
    "dateComparable": "20250131",
    "compressionRatio": 34.95,
    "originalSize": 329,
    "compressedSize": 214
  }
}
```

**Verify on Blockchain:**
```
https://opbnb.bscscan.com/tx/0xba9da49e0a22cec7085ccb30a7184c84007cd3858b1a2308da7ae13003cca299
```

**Note:** The `transactionData` field accepts any valid JSON string. It will be compressed and stored on-chain.

## 🏗️ Project Structure

```plaintext
sharex-gateway-rs/
├── crates/
│   ├── wallet-manager/          # Wallet management crate (in-memory derivation)
│   │   ├── src/
│   │   │   ├── lib.rs          # Public API (derives wallets from mnemonic)
│   │   │   ├── device_registry.rs # CSV loader for device IDs
│   │   │   ├── generator.rs    # HD wallet generation (BIP-39/BIP-44)
│   │   │   └── models.rs       # Wallet information structs
│   ├── blockchain/              # Blockchain integration crate
│   │   └── src/
│   │       ├── lib.rs          # Public API
│   │       ├── client.rs       # opBNB RPC client
│   │       └── contracts.rs    # DeshareVault contract interface
│   ├── database/                # Legacy database layer (PostgreSQL - optional)
│   │   └── src/
│   │       ├── lib.rs          # Database connection (SeaORM)
│   │       └── models/         # Data models
│   └── services/
│       └── api/                # HTTP API service (Axum)
│           ├── src/
│           │   ├── main.rs     # Application entry point
│           │   ├── errors.rs   # Error handling
│           │   ├── docs.rs     # utoipa OpenAPI definition
│           │   └── routes/     # API route handlers
│           │       ├── mod.rs
│           │       ├── transactions.rs  # Transaction endpoints
│           │       └── devices.rs       # Device endpoints
├── PRPs/                        # Project Reference Protocols
│   └── wallet-management-transaction-gateway.md
├── data/
│   ├── device.csv              # Device registry (required)
│   └── logs/                   # Application logs
├── docker-compose.yaml         # Docker Compose configuration
├── Dockerfile                  # Multi-stage Docker build
└── README.md
```

## 🔒 Security Architecture

### Private Key Management

1. **Master Mnemonic**: Stored in environment variables, never committed to code
2. **Deterministic Derivation**: BIP-44 path `m/44'/60'/0'/0/{index}` for Ethereum/opBNB
3. **In-memory Cache**: Wallets are derived at startup and held in process memory only
4. **No Persistent Storage**: Private keys are never written to disk or an external database

### Access Control

- **Device Registry**: Only device IDs present in `data/device.csv` can derive wallets
- **API Keys**: Protected endpoints require a valid `x-api-key` header (comma-separated keys in `API_KEYS`)
- **Least Privilege**: Transactions are signed server-side; devices never receive private keys

### Network Security

- **HTTPS RPC**: All blockchain communication over HTTPS
- **No Key Exposure**: Private keys never transmitted to devices
- **Transaction Signing**: Signing happens server-side only

## 🧪 Testing

```bash
# Run all tests
cargo test --all

# Run wallet-manager tests
cargo test -p wallet-manager

# Run blockchain tests
cargo test -p blockchain

# Run tests with output
cargo test -- --nocapture

# Run specific test
cargo test test_wallet_generation
```

### Example Tests Included

- ✅ Wallet generation with known mnemonics
- ✅ Deterministic derivation batch checks
- ✅ Blockchain client construction smoke tests

## 🐳 Docker Deployment

### Prerequisites

1. Create `.env` file in the project root:

```bash
# Required environment variables
MASTER_MNEMONIC=your twelve or twenty four word mnemonic phrase here
OPBNB_RPC_URL=https://opbnb-mainnet-rpc.bnbchain.org
DESHARE_CONTRACT_ADDRESS=0x28e3889a3bc57d4421a5041e85df8b516ab683f8

# Optional: API Keys for authentication
API_KEYS=your-secure-api-key-1,your-secure-api-key-2
```

2. Ensure `data/device.csv` exists with your device IDs (one per line).

### Using Docker Compose (Recommended)

```bash
# Build and start the service
docker-compose up -d

# View logs
docker-compose logs -f api

# Stop the service
docker-compose down
```

### Manual Docker Build

```bash
# Build production image
docker build -t sharex-gateway-rs .

# Run production container
docker run -d -p 3000:3000 \
  --name sharex-gateway \
  -e API_HTTP_HOST=0.0.0.0 \
  -e API_HTTP_PORT=3000 \
  -e OPBNB_RPC_URL=https://opbnb-mainnet-rpc.bnbchain.org \
  -e DESHARE_CONTRACT_ADDRESS=0x28e3889a3bc57d4421a5041e85df8b516ab683f8 \
  -e MASTER_MNEMONIC="your twelve or twenty four word mnemonic phrase" \
  -e API_KEYS=your-api-key \
  -v $(pwd)/data/device.csv:/app/data/device.csv:ro \
  -v sharex-logs:/app/data/logs \
  sharex-gateway-rs

# Check container status
docker ps

# View logs
docker logs -f sharex-gateway

# Stop container
docker stop sharex-gateway
docker rm sharex-gateway
```

### Health Check

```bash
# Check if the service is running
curl http://localhost:3000/health

# Get detailed health information
curl http://localhost:3000/health/detailed
```

## 🔧 Configuration Details

### Chain Configuration

- **opBNB Mainnet**: Chain ID 204
- **BSC Testnet**: Chain ID 97 (for testing)
- **RPC Endpoint**: Configure via `OPBNB_RPC_URL`

### Legacy Database Configuration

The previous SQLCipher-backed storage remains in `crates/database` for reference but is no longer required to run the gateway. Feel free to reuse it for experimental persistence if needed.

### Wallet Configuration

- **Mnemonic**: 12 or 24 words (BIP-39) supplied via `MASTER_MNEMONIC`
- **Device Registry**: CSV path via `DEVICE_REGISTRY_PATH`
- **Derivation Path**: `m/44'/60'/0'/0/{index}`
- **Persistence**: Wallets derived and cached in memory only (no at-rest storage)

### API Security

- **API Keys**: Optional comma-separated list via `API_KEYS`
- **Device Provisioning**: Requests validated against the registry before wallet data is exposed

### Logging

- **Log Directory**: Configurable via `API_LOG_DIR` (defaults to `data/logs`)
- **Files**: Server writes `sharex-gateway-api.log` alongside console output

## 📊 Performance Characteristics

- **Wallet Generation**: ~10ms per device during startup (depends on registry size)
- **Compression**: ~40% size reduction for typical transaction data
- **Blockchain**: Async transaction submission with confirmation logging

## 🤝 Related Projects

This project is part of the ShareX ecosystem:

- **sharex-indexer**: TypeScript/Node.js blockchain indexer and REST API
- **evm-wallets-rs**: Rust library for EVM wallet generation
- **sharex-gateway-rs**: This project (Rust API gateway)

## 📄 License

This project is licensed under the MIT License.

## 🔗 Related Resources

- [Alloy Documentation](https://alloy.rs/)
- [Axum Documentation](https://docs.rs/axum)
- [BIP-39 Specification](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki)
- [BIP-44 Specification](https://github.com/bitcoin/bips/blob/master/bip-0044.mediawiki)
- [opBNB Documentation](https://docs.bnbchain.org/opbnb-docs/)

## 💡 Why ShareX Gateway (Rust)?

- **Performance**: Built on Rust and Tokio for maximum throughput
- **Security**: Multiple layers of encryption and secure key management
- **Scalability**: HD wallet generation supports unlimited devices
- **Reliability**: Type-safe Rust prevents entire classes of bugs
- **Efficiency**: Compression and batching reduce blockchain costs
- **Auditability**: Complete transaction and operation history

Ready to build secure blockchain gateways? Start now! 🎉
