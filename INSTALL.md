# H²CE Installation Guide

## Prerequisites

- **Rust toolchain** (1.70 or later)
  ```bash
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

- **Claude Desktop** (latest version)
  - Download from [anthropic.com](https://www.anthropic.com/claude)

## Building H²CE

1. **Clone or navigate to the H²CE directory**
   ```bash
   cd /path/to/H2CE
   ```

2. **Build the release binary**
   ```bash
   cargo build --release
   ```

   This will create the optimized binary at `target/release/h2ce-server`

3. **Test the build**
   ```bash
   cargo test
   ```

## Configuration

### Environment Variables

H²CE can be configured via environment variables:

- `H2CE_INDEX_PATH` (default: `.h2ce_index`)
  - Path where the Tantivy search index will be stored
  - Can be relative or absolute

- `H2CE_CORPUS_PATH` (default: `.claude`)
  - Path to the corpus directory to index on startup
  - Can be a file or directory
  - If the path doesn't exist, indexing is skipped

- `H2CE_SKIP_INDEX` (default: `false`)
  - Set to `true` or `1` to skip initial corpus indexing
  - Useful if you want to start the server quickly without indexing

### Claude Desktop Configuration

1. **Locate your Claude Desktop config file**

   - **macOS**: `~/Library/Application Support/Claude/claude_desktop_config.json`
   - **Windows**: `%APPDATA%\Claude\claude_desktop_config.json`
   - **Linux**: `~/.config/Claude/claude_desktop_config.json`

2. **Add H²CE to the MCP servers section**

   Edit the config file to add:

   ```json
   {
     "mcpServers": {
       "h2ce": {
         "command": "cargo",
         "args": ["run", "--release", "--bin", "h2ce-server"],
         "cwd": "/absolute/path/to/H2CE",
         "env": {
           "H2CE_INDEX_PATH": ".h2ce_index",
           "H2CE_CORPUS_PATH": "/path/to/your/documents",
           "H2CE_SKIP_INDEX": "false"
         }
       }
     }
   }
   ```

   **Important**: Replace `/absolute/path/to/H2CE` with the actual absolute path to your H²CE directory.

3. **Alternative: Use the compiled binary directly**

   For faster startup, you can use the compiled binary:

   ```json
   {
     "mcpServers": {
       "h2ce": {
         "command": "/absolute/path/to/H2CE/target/release/h2ce-server",
         "args": [],
         "env": {
           "H2CE_INDEX_PATH": "/path/to/.h2ce_index",
           "H2CE_CORPUS_PATH": "/path/to/your/documents",
           "H2CE_SKIP_INDEX": "false"
         }
       }
     }
   }
   ```

## Initial Setup

### 1. Prepare Your Corpus

Create a directory with documents you want to index:

```bash
mkdir ~/my-docs
cp /path/to/documents/*.md ~/my-docs/
```

Supported file formats:
- Markdown (`.md`, `.markdown`)
- Text files (`.txt`)
- Code files (`.py`, `.rs`, `.js`, `.ts`, etc.)
- JSON, TOML, YAML configuration files

### 2. First Run

When you start Claude Desktop with H²CE configured, it will:

1. Initialize the BM25 search index
2. Index all files in the corpus directory (if `H2CE_SKIP_INDEX` is not set)
3. Start the MCP server and wait for requests

You'll see log output in Claude Desktop's MCP logs:

```
H²CE: Hierarchical Hybrid Context Engine starting...
Configuration:
  Index path: .h2ce_index
  Corpus path: /path/to/your/documents
Initializing BM25 search engine...
✓ BM25 engine initialized
Building initial index from corpus: /path/to/your/documents
✓ Indexed 42 documents from /path/to/your/documents
Starting MCP server on stdio...
✓ H²CE MCP server ready!
```

### 3. Verify Installation

In Claude Desktop, try using the H²CE tools:

```
Can you use h2ce_search to find information about "multi-resolution chunking"?
```

If everything is working, you'll see search results from your indexed corpus.

## Troubleshooting

### Claude Desktop can't find the h2ce-server binary

**Error**: `command not found: h2ce-server` or similar

**Solution**: Make sure you've built the project with `cargo build --release` and the path in your config is correct.

### Index initialization fails

**Error**: `Failed to create BM25 engine`

**Solution**:
- Check that the `H2CE_INDEX_PATH` directory is writable
- Try using an absolute path instead of a relative one
- Make sure you have write permissions

### Corpus indexing fails

**Error**: `Failed to index corpus`

**Solution**:
- Verify the `H2CE_CORPUS_PATH` exists
- Check file permissions
- Look at the logs to see which specific file failed
- Try setting `H2CE_SKIP_INDEX=true` to skip initial indexing and debug

### MCP server won't start

**Error**: `MCP server error: ...`

**Solution**:
- Check Claude Desktop's MCP logs for detailed error messages
- On macOS: `~/Library/Logs/Claude/mcp*.log`
- On Windows: `%LOCALAPPDATA%\Claude\logs\mcp*.log`
- Try running the server manually to see errors:
  ```bash
  cd /path/to/H2CE
  cargo run --release --bin h2ce-server
  ```

### Search returns no results

**Possible causes**:
- Index is empty (check that corpus was indexed)
- Query doesn't match any indexed content
- Try a simpler query (single words work best for BM25)

**Debug**:
1. Check that files were indexed during startup
2. Try indexing a specific file manually (once the `h2ce_index` tool is implemented)
3. Use the MCP logs to see the actual search query being executed

## Updating H²CE

When you pull new changes or update the codebase:

1. **Rebuild the binary**
   ```bash
   cd /path/to/H2CE
   cargo build --release
   ```

2. **Restart Claude Desktop**
   - Quit Claude Desktop completely
   - Start it again

3. **Reindex if schema changed** (optional)
   ```bash
   rm -rf .h2ce_index
   ```
   Then restart Claude Desktop to trigger a fresh index build.

## Advanced Configuration

### Using a Pre-built Index

If you want to separate index building from runtime:

1. Build the index offline:
   ```bash
   H2CE_INDEX_PATH=/path/to/index \
   H2CE_CORPUS_PATH=/path/to/docs \
   cargo run --release
   # Let it index, then Ctrl-C
   ```

2. Configure Claude to use the pre-built index:
   ```json
   {
     "env": {
       "H2CE_INDEX_PATH": "/path/to/index",
       "H2CE_SKIP_INDEX": "true"
     }
   }
   ```

### Multiple Corpus Paths

Currently, H²CE supports one corpus path at startup. For multiple sources:

1. Create a directory with symlinks:
   ```bash
   mkdir ~/h2ce-corpus
   ln -s ~/Documents ~/h2ce-corpus/documents
   ln -s ~/Projects ~/h2ce-corpus/projects
   ```

2. Point H²CE at the combined directory:
   ```json
   {
     "env": {
       "H2CE_CORPUS_PATH": "~/h2ce-corpus"
     }
   }
   ```

## Next Steps

- Read [MCP_INTEGRATION.md](MCP_INTEGRATION.md) for usage examples
- See [README.md](README.md) for architecture details
- Check [PROGRESS.md](PROGRESS.md) for development status
