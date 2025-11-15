# H²CE Quick Start Guide

Get H²CE running with Claude Desktop in 5 minutes.

## Step 1: Build

```bash
cd /path/to/H2CE
cargo build --release
```

Wait ~1-2 minutes for compilation.

## Step 2: Find Your Claude Config

**macOS:**
```bash
open ~/Library/Application\ Support/Claude/
```

**Windows:**
```cmd
explorer %APPDATA%\Claude
```

**Linux:**
```bash
xdg-open ~/.config/Claude/
```

Look for `claude_desktop_config.json`

## Step 3: Edit Config

Add this to your `claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "h2ce": {
      "command": "/ABSOLUTE/PATH/TO/H2CE/target/release/h2ce-server",
      "args": [],
      "env": {
        "H2CE_INDEX_PATH": ".h2ce_index",
        "H2CE_CORPUS_PATH": "/path/to/your/documents"
      }
    }
  }
}
```

**Important:**
- Replace `/ABSOLUTE/PATH/TO/H2CE` with actual path
- Replace `/path/to/your/documents` with your docs folder
- Use absolute paths, not `~` or relative paths

## Step 4: Prepare Documents

Put some documents in your corpus path:

```bash
mkdir ~/my-docs
cp ~/Documents/*.md ~/my-docs/
```

Supported formats: `.md`, `.txt`, `.py`, `.rs`, `.js`, `.ts`, `.json`, `.toml`, `.yaml`

## Step 5: Restart Claude Desktop

1. Quit Claude Desktop completely
2. Start it again
3. Wait 5-10 seconds for initialization

## Step 6: Test It

In Claude, try:

```
Can you use h2ce_search to find information about "your topic"?
```

Replace "your topic" with something in your documents.

## Example Queries

```
# Basic search
Use h2ce_search to find "algorithm complexity"

# With parameters
Use h2ce_search with query "REST API" and top_k 5

# Filter by level
Search h2ce for "docker" at level L1 to get paragraphs

# Atomic facts
Use h2ce_search at level L0 to find atomic facts about "JWT tokens"

# Summaries
Search h2ce at level L2 for section summaries about "microservices"
```

## Troubleshooting

### "No results found"

- Check that your corpus path exists
- Verify files were indexed (look at Claude's MCP logs)
- Try a simpler query (single words work best)

### "Command not found"

- Make sure you ran `cargo build --release`
- Check that the path in config is absolute, not relative
- Try running manually: `/path/to/H2CE/target/release/h2ce-server`

### "MCP server error"

- Check Claude Desktop logs:
  - macOS: `~/Library/Logs/Claude/mcp*.log`
  - Windows: `%LOCALAPPDATA%\Claude\logs\mcp*.log`
- Look for error messages
- Try running server manually to see errors

### Can't find config file

Create it if it doesn't exist:

```bash
# macOS/Linux
mkdir -p ~/Library/Application\ Support/Claude/
echo '{"mcpServers":{}}' > ~/Library/Application\ Support/Claude/claude_desktop_config.json

# Then edit and add h2ce section
```

## What's Next?

- **Usage examples:** See [MCP_INTEGRATION.md](MCP_INTEGRATION.md)
- **Detailed setup:** See [INSTALL.md](INSTALL.md)
- **Architecture:** See [README.md](README.md)
- **Status:** See [PROGRESS.md](PROGRESS.md)

## Need Help?

1. Check the error logs (see Troubleshooting above)
2. Run manually to see startup errors: `cargo run --release`
3. Review documentation files
4. Check that all paths are absolute (not relative)

---

**You're done!** H²CE is now available as a tool in Claude Desktop.

Try searching your documents with multi-resolution precision! 🎯
