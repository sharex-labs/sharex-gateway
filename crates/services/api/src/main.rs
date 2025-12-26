mod docs;
mod errors;
mod routes;

use crate::routes::create_routes;
use anyhow::Context;
use clap::Parser;
use std::{
    collections::HashSet,
    fs,
    net::{IpAddr, Ipv4Addr},
};
use tokio::net::TcpListener;
use tower::ServiceBuilder;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_appender::rolling;
use tracing_subscriber::prelude::*;
use tracing_subscriber::registry;

#[derive(Debug, Parser)]
struct Arguments {
    #[arg(
        long = "http.host",
        env = "API_HTTP_HOST",
        default_value_t = IpAddr::V4(Ipv4Addr::UNSPECIFIED)
    )]
    http_host: IpAddr,
    #[arg(long = "http.port", env = "API_HTTP_PORT", default_value_t = 3000)]
    http_port: u16,
}

#[derive(Clone)]
pub struct AppState {
    pub wallet_manager: std::sync::Arc<wallet_manager::WalletManager>,
    pub blockchain_client: std::sync::Arc<blockchain::BlockchainClient>,
    pub allowed_api_keys: std::sync::Arc<HashSet<String>>,
}

fn display_host(host: IpAddr) -> String {
    match host {
        IpAddr::V4(addr) if addr.is_unspecified() => "127.0.0.1".to_string(),
        IpAddr::V6(addr) if addr.is_unspecified() => "[::1]".to_string(),
        IpAddr::V6(addr) => format!("[{}]", addr),
        _ => host.to_string(),
    }
}

/// Load environment variables in priority order: .env.local > .env > system environment
fn load_environment() {
    // Try .env.local first (highest priority), then .env as fallback
    // If neither exists, system environment variables are used (default behavior)
    dotenvy::from_filename(".env.local")
        .or_else(|_| dotenvy::dotenv())
        .ok();
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load environment variables in priority order: .env.local > .env > system env
    load_environment();

    let arguments = Arguments::try_parse().context("Failed to parse the command line arguments")?;

    let log_dir = std::env::var("API_LOG_DIR").unwrap_or_else(|_| "data/logs".to_string());
    let guard = init_tracing(&log_dir).context("Failed to initialize tracing")?;
    // Leak guard to ensure writer stays alive for process lifetime.
    Box::leak(Box::new(guard));

    tracing::info!("Starting ShareX Gateway API Server");

    // Initialize wallet manager
    let master_mnemonic =
        std::env::var("MASTER_MNEMONIC").context("MASTER_MNEMONIC environment variable not set")?;
    let device_registry_path =
        std::env::var("DEVICE_REGISTRY_PATH").unwrap_or_else(|_| "data/device.csv".to_string());

    tracing::info!(
        "Initializing wallet manager using mnemonic and registry at {}",
        device_registry_path
    );
    let wallet_manager =
        wallet_manager::WalletManager::new(&master_mnemonic, &device_registry_path)
            .context("Failed to initialize wallet manager")?;

    // Initialize blockchain client
    let opbnb_rpc_url =
        std::env::var("OPBNB_RPC_URL").context("OPBNB_RPC_URL environment variable not set")?;
    let deshare_contract_address = std::env::var("DESHARE_CONTRACT_ADDRESS")
        .context("DESHARE_CONTRACT_ADDRESS environment variable not set")?;

    tracing::info!(
        "Initializing blockchain client: rpc={}, contract={}",
        opbnb_rpc_url,
        deshare_contract_address
    );
    let blockchain_client =
        blockchain::BlockchainClient::new(&opbnb_rpc_url, &deshare_contract_address)
            .context("Failed to initialize blockchain client")?;

    let allowed_api_keys: HashSet<String> = std::env::var("API_KEYS")
        .ok()
        .map(|value| {
            value
                .split(',')
                .filter_map(|key| {
                    let trimmed = key.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    if allowed_api_keys.is_empty() {
        tracing::warn!("API key enforcement disabled; no API_KEYS configured");
    } else {
        tracing::info!(
            "Loaded {} API key(s) from configuration",
            allowed_api_keys.len()
        );
    }

    let state = AppState {
        wallet_manager: std::sync::Arc::new(wallet_manager),
        blockchain_client: std::sync::Arc::new(blockchain_client),
        allowed_api_keys: std::sync::Arc::new(allowed_api_keys),
    };

    let app = create_routes(state).layer(
        ServiceBuilder::new()
            .layer(TraceLayer::new_for_http())
            .layer(CorsLayer::permissive()),
    );

    let tcp_listener = TcpListener::bind((arguments.http_host, arguments.http_port))
        .await
        .context("Failed to bind the TCP listener")?;

    tracing::info!(
        "🚀 ShareX Gateway running on http://{}:{}",
        arguments.http_host,
        arguments.http_port
    );
    tracing::info!(
        "🌐 Public bind address http://{}:{}",
        arguments.http_host,
        arguments.http_port
    );
    let display_host = display_host(arguments.http_host);
    tracing::info!(
        "📚 API documentation available at http://{}:{}/docs",
        display_host,
        arguments.http_port
    );

    axum::serve(tcp_listener, app)
        .await
        .context("Failed to start the HTTP server")?;

    Ok(())
}

fn init_tracing(log_dir: &str) -> anyhow::Result<tracing_appender::non_blocking::WorkerGuard> {
    fs::create_dir_all(log_dir)
        .with_context(|| format!("Failed to create log directory at {}", log_dir))?;

    let file_appender = rolling::never(log_dir, "sharex-gateway-api.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let stdout_layer = tracing_subscriber::fmt::layer()
        .with_target(false)
        .compact();

    let file_layer = tracing_subscriber::fmt::layer()
        .with_target(false)
        .compact()
        .with_writer(non_blocking);

    registry().with(stdout_layer).with(file_layer).init();

    Ok(guard)
}
