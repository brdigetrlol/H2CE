/// MCP Server Implementation
///
/// Implements stdio-based JSON-RPC 2.0 server for the Model Context Protocol.
/// Handles initialization, tool listing, and tool execution.

use super::protocol::*;
use super::tools;
use crate::retrieval::{BM25Engine, cache::CachedBM25Engine};
use anyhow::{Context, Result};
use serde_json::Value;
use tracing::{debug, error, info};

/// MCP Server state
pub struct McpServer {
    engine: Option<CachedBM25Engine>,
    index_path: String,
    initialized: bool,
}

impl McpServer {
    /// Create a new MCP server with lazy engine initialization
    pub fn new(index_path: String) -> Self {
        Self {
            engine: None,
            index_path,
            initialized: false,
        }
    }

    /// Get or initialize the cached BM25 engine (lazy loading)
    fn get_engine(&mut self) -> Result<&CachedBM25Engine, String> {
        if self.engine.is_none() {
            match BM25Engine::new(&self.index_path) {
                Ok(base_engine) => {
                    // Wrap with caching layer
                    let cached_engine = CachedBM25Engine::new(base_engine);
                    info!("Initialized cached BM25 engine with SimHash deduplication");
                    self.engine = Some(cached_engine);
                }
                Err(e) => {
                    error!("Failed to load BM25 engine: {}", e);
                    return Err(format!("Failed to initialize search engine: {}", e));
                }
            }
        }
        Ok(self.engine.as_ref().unwrap())
    }

    /// Run the MCP server (stdio-based JSON-RPC loop)
    pub async fn run(&mut self) -> Result<()> {
        // Create StdioHandler with separate reader/writer tasks
        // This starts reading from stdin IMMEDIATELY, before any other initialization
        let (stdio, _reader_handle) = super::stdio::StdioHandler::new();

        debug!("H2CE MCP Server starting");
        debug!("Version: {}", env!("CARGO_PKG_VERSION"));
        debug!("Waiting for initialize request...");

        loop {
            // Receive next request (non-blocking channel receive)
            let request = match stdio.recv_request().await {
                Some(req) => req,
                None => {
                    debug!("Stdio closed, server exiting");
                    break;
                }
            };

            debug!("Received request: {} (id: {:?})", request.method, request.id);

            // Check if this is a notification (no id field means notification)
            let is_notification = request.id.is_none();

            // Handle request
            let response = self.handle_request(request).await;

            // Send response only if not a notification
            if !is_notification {
                stdio.send_response(response)?;
            }
        }

        Ok(())
    }

    /// Handle a JSON-RPC request
    async fn handle_request(&mut self, request: JsonRpcRequest) -> JsonRpcResponse {
        debug!("Handling method: {}", request.method);

        // Handle notifications (no response needed)
        if request.method.starts_with("notifications/") {
            debug!("Received notification: {}", request.method);
            // Notifications don't need responses, but we still need to return something
            // Return a success response with null result (will be ignored by client)
            return JsonRpcResponse::success(None, serde_json::Value::Null);
        }

        let result = match request.method.as_str() {
            "initialize" => self.handle_initialize(request.params).await,
            "initialized" => {
                // Notification that client has finished initialization
                debug!("Client initialized");
                Ok(serde_json::json!({}))
            }
            "tools/list" => self.handle_tools_list().await,
            "tools/call" => self.handle_tools_call(request.params).await,
            _ => Err(JsonRpcError::method_not_found())
        };

        match result {
            Ok(value) => JsonRpcResponse::success(request.id, value),
            Err(error) => JsonRpcResponse::error(request.id, error),
        }
    }

    /// Handle initialize request
    async fn handle_initialize(&mut self, params: Option<Value>) -> Result<Value, JsonRpcError> {
        let init_params: InitializeParams = serde_json::from_value(
            params.unwrap_or(serde_json::json!({}))
        ).map_err(|e| {
            JsonRpcError::invalid_params(format!("Invalid initialize params: {}", e))
        })?;

        // Mark as initialized
        self.initialized = true;

        // Build response
        let result = InitializeResult {
            protocol_version: "2024-11-05".to_string(),
            capabilities: ServerCapabilities {
                tools: Some(ToolsCapability {
                    list_changed: Some(false),
                }),
                resources: Some(super::protocol::ResourcesCapability {
                    list_changed: Some(false),
                    subscribe: Some(false),
                }),
                prompts: None,
            },
            server_info: ServerInfo {
                name: "h2ce".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
        };

        serde_json::to_value(result).map_err(|e| {
            JsonRpcError::internal_error(format!("Failed to serialize initialize result: {}", e))
        })
    }

    /// Handle tools/list request
    async fn handle_tools_list(&self) -> Result<Value, JsonRpcError> {
        if !self.initialized {
            return Err(JsonRpcError::invalid_request());
        }

        let tools = tools::get_tools();
        let result = ToolsListResult { tools };

        serde_json::to_value(result).map_err(|e| {
            JsonRpcError::internal_error(format!("Failed to serialize tools list: {}", e))
        })
    }

    /// Handle tools/call request
    async fn handle_tools_call(&mut self, params: Option<Value>) -> Result<Value, JsonRpcError> {
        if !self.initialized {
            return Err(JsonRpcError::invalid_request());
        }

        let call_params: ToolsCallParams = match params {
            Some(p) => serde_json::from_value(p).map_err(|e| {
                JsonRpcError::invalid_params(format!("Invalid tools/call params: {}", e))
            })?,
            None => {
                return Err(JsonRpcError::invalid_params(
                    "Missing tools/call params".to_string(),
                ))
            }
        };

        // Get or initialize engine (lazy loading)
        let engine = match self.get_engine() {
            Ok(eng) => eng,
            Err(e) => {
                return Err(JsonRpcError::internal_error(e));
            }
        };

        // Execute tool
        match tools::handle_tool_call(call_params, engine).await {
            Ok(result) => serde_json::to_value(result).map_err(|e| {
                JsonRpcError::internal_error(format!("Failed to serialize tool result: {}", e))
            }),
            Err(e) => {
                error!("Tool execution failed: {}", e);
                Err(JsonRpcError::internal_error(format!(
                    "Tool execution failed: {}",
                    e
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_server_creation() {
        let temp_dir = TempDir::new().unwrap();
        let engine = BM25Engine::new(temp_dir.path()).unwrap();
        let server = McpServer::new(engine);

        assert!(!server.initialized);
    }

    #[tokio::test]
    async fn test_initialize_handling() {
        let temp_dir = TempDir::new().unwrap();
        let engine = BM25Engine::new(temp_dir.path()).unwrap();
        let mut server = McpServer::new(engine);

        let params = serde_json::json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {
                "name": "test-client",
                "version": "1.0.0"
            }
        });

        let result = server.handle_initialize(Some(params)).await;
        assert!(result.is_ok());
        assert!(server.initialized);
    }

    #[tokio::test]
    async fn test_tools_list_requires_init() {
        let temp_dir = TempDir::new().unwrap();
        let engine = BM25Engine::new(temp_dir.path()).unwrap();
        let server = McpServer::new(engine);

        let result = server.handle_tools_list().await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_tools_list_after_init() {
        let temp_dir = TempDir::new().unwrap();
        let engine = BM25Engine::new(temp_dir.path()).unwrap();
        let mut server = McpServer::new(engine);

        // Initialize first
        let init_params = serde_json::json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {
                "name": "test-client",
                "version": "1.0.0"
            }
        });
        server.handle_initialize(Some(init_params)).await.unwrap();

        // Now tools/list should work
        let result = server.handle_tools_list().await;
        assert!(result.is_ok());

        let tools_list: ToolsListResult = serde_json::from_value(result.unwrap()).unwrap();
        assert_eq!(tools_list.tools.len(), 2);
    }
}
