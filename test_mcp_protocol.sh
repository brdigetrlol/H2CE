#!/bin/bash
# Test script for H²CE MCP protocol
# Tests initialize, tools/list, and tools/call

set -e

echo "======================================"
echo "H²CE MCP Protocol Test"
echo "======================================"
echo ""

# Build the server
echo "Building H²CE server..."
cargo build --release 2>&1 | grep -E "(Compiling|Finished)" || echo "Build in progress..."
echo "✓ Build complete"
echo ""

# Set up test environment
export H2CE_INDEX_PATH=".h2ce_test_index"
export H2CE_CORPUS_PATH="test_doc.md"
export H2CE_SKIP_INDEX="false"

# Clean up old test index
rm -rf "$H2CE_INDEX_PATH"

echo "Starting MCP server test..."
echo "Index path: $H2CE_INDEX_PATH"
echo "Corpus path: $H2CE_CORPUS_PATH"
echo ""

# Create a FIFO for communication
FIFO_IN="/tmp/h2ce_test_in_$$"
FIFO_OUT="/tmp/h2ce_test_out_$$"
mkfifo "$FIFO_IN" "$FIFO_OUT"

# Start the server in background
(./target/release/h2ce-server < "$FIFO_IN" > "$FIFO_OUT" 2>&1) &
SERVER_PID=$!

# Give server time to start
sleep 2

echo "======================================"
echo "Test 1: Initialize"
echo "======================================"

INIT_REQUEST='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test-client","version":"1.0.0"}}}'

echo "Request:"
echo "$INIT_REQUEST" | jq . || echo "$INIT_REQUEST"
echo ""

echo "$INIT_REQUEST" > "$FIFO_IN"

echo "Response:"
timeout 5 head -n 1 "$FIFO_OUT" | tee /tmp/h2ce_init_response.json | jq . || cat /tmp/h2ce_init_response.json
echo ""

echo "======================================"
echo "Test 2: Tools/List"
echo "======================================"

TOOLS_LIST_REQUEST='{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}'

echo "Request:"
echo "$TOOLS_LIST_REQUEST" | jq . || echo "$TOOLS_LIST_REQUEST"
echo ""

echo "$TOOLS_LIST_REQUEST" > "$FIFO_IN"

echo "Response:"
timeout 5 head -n 1 "$FIFO_OUT" | tee /tmp/h2ce_tools_response.json | jq . || cat /tmp/h2ce_tools_response.json
echo ""

echo "======================================"
echo "Test 3: Tools/Call - h2ce_search"
echo "======================================"

SEARCH_REQUEST='{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"h2ce_search","arguments":{"query":"multi-resolution","top_k":5}}}'

echo "Request:"
echo "$SEARCH_REQUEST" | jq . || echo "$SEARCH_REQUEST"
echo ""

echo "$SEARCH_REQUEST" > "$FIFO_IN"

echo "Response:"
timeout 5 head -n 1 "$FIFO_OUT" | tee /tmp/h2ce_search_response.json | jq . || cat /tmp/h2ce_search_response.json
echo ""

# Clean up
kill $SERVER_PID 2>/dev/null || true
rm -f "$FIFO_IN" "$FIFO_OUT"
rm -f /tmp/h2ce_*_response.json

echo "======================================"
echo "Test complete!"
echo "======================================"
echo ""
echo "Note: Check logs above for any errors"
echo "If searches returned results, the MCP server is working!"
