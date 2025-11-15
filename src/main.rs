// H²CE: Hierarchical Hybrid Context Engine
// Main MCP server entry point

use anyhow::Result;
use tracing::Level;
use tracing_subscriber;

mod indexing;
mod retrieval;
mod assembly;
mod mcp;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging - IMPORTANT: Logs must go to stderr, not stdout!
    // MCP protocol uses stdout for JSON-RPC messages only
    tracing_subscriber::fmt()
        .with_max_level(Level::INFO)
        .with_writer(std::io::stderr) // Send logs to stderr
        .with_ansi(false) // Disable ANSI color codes for compatibility
        .init();

    // Get configuration from environment or defaults (fast)
    let index_path = std::env::var("H2CE_INDEX_PATH")
        .unwrap_or_else(|_| ".h2ce_index".to_string());

    // Create and start MCP server IMMEDIATELY
    // All indexing/corpus loading is deferred to lazy initialization on first tool call
    let mut mcp_server = mcp::McpServer::new(index_path);

    // Run server loop (blocks until EOF or error)
    // Server must respond to initialize request within ~1-2 seconds
    mcp_server.run().await?;

    Ok(())
}
