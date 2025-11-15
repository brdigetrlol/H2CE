/// H²CE MCP Server Module
///
/// Implements the Model Context Protocol server for exposing multi-resolution
/// retrieval capabilities to Claude and other MCP clients.

pub mod protocol;
pub mod server;
pub mod stdio;
pub mod tools;

pub use server::McpServer;
pub use stdio::StdioHandler;
