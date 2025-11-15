# H²CE Deployment Summary

## Deployment Complete ✅

H²CE has been successfully deployed to Claude Desktop.

**Date:** October 28, 2025
**Method:** WSL binary execution (same as markovian-thinker)

---

## Configuration Added

**Location:** `C:\Users\brdig\AppData\Roaming\Claude\claude_desktop_config.json`

**Entry:**
```json
"h2ce": {
  "command": "wsl",
  "args": [
    "--user",
    "root",
    "/mnt/c/Users/brdig/Documents/DriveSync/Software/repos-pxl/mcp/workspace/H2CE/target/release/h2ce-server"
  ],
  "env": {
    "H2CE_INDEX_PATH": "/mnt/c/Users/brdig/Documents/DriveSync/Software/repos-pxl/mcp/workspace/H2CE/.h2ce_index",
    "H2CE_CORPUS_PATH": "/mnt/c/Users/brdig/Documents/DriveSync/Software/repos-pxl/mcp/workspace",
    "H2CE_SKIP_INDEX": "false"
  }
}
```

---

## Configuration Details

### Binary Location
```
/mnt/c/Users/brdig/Documents/DriveSync/Software/repos-pxl/mcp/workspace/H2CE/target/release/h2ce-server
```

**Size:** 9.3 MB
**Permissions:** Executable
**Build:** Release (optimized)

### Environment Variables

1. **H2CE_INDEX_PATH**
   - Value: `/mnt/c/Users/brdig/Documents/DriveSync/Software/repos-pxl/mcp/workspace/H2CE/.h2ce_index`
   - Purpose: Where Tantivy search index is stored
   - Created automatically on first run

2. **H2CE_CORPUS_PATH**
   - Value: `/mnt/c/Users/brdig/Documents/DriveSync/Software/repos-pxl/mcp/workspace`
   - Purpose: Documents to index on startup
   - Will index all supported files in this directory

3. **H2CE_SKIP_INDEX**
   - Value: `false`
   - Purpose: Whether to skip initial corpus indexing
   - Set to `false` to index on startup

---

## What Happens on Startup

When you restart Claude Desktop:

1. **WSL launches** the h2ce-server binary
2. **Server initializes** BM25 search engine
3. **Corpus indexing begins** (scans workspace directory)
4. **Multi-resolution chunking** processes each document:
   - L0: Extracts atomic facts
   - L1: Creates semantic paragraphs
   - L2: Generates section summaries
   - L4: Builds document envelope
5. **Index is saved** to `.h2ce_index` directory
6. **MCP server starts** listening on stdio
7. **Tools are registered** with Claude Desktop

**Expected startup time:** 5-30 seconds (depending on corpus size)

---

## Available Tools

Once Claude Desktop restarts, you'll have access to:

### 1. h2ce_search

Search your workspace with multi-resolution precision.

**Usage:**
```
Use h2ce_search to find "your query here"
```

**Parameters:**
- `query` (required): Search terms
- `top_k` (optional): Number of results (default: 10)
- `level` (optional): Resolution filter (L0/L1/L2/L4/all)

**Examples:**
```
# Basic search
Use h2ce_search to find information about "React hooks"

# With parameters
Use h2ce_search with query "authentication patterns" and top_k 5

# Filter by level
Search h2ce for "API design" at level L2 to get section summaries

# Atomic facts
Use h2ce_search at level L0 to find facts about "Docker containers"
```

### 2. h2ce_index (placeholder)

Will allow runtime document indexing in future updates.

---

## Corpus Information

**Indexed Location:** `/mnt/c/Users/brdig/Documents/DriveSync/Software/repos-pxl/mcp/workspace`

**This includes:**
- All markdown files (`.md`)
- All code files (`.py`, `.rs`, `.js`, `.ts`, etc.)
- All text files (`.txt`)
- All config files (`.json`, `.toml`, `.yaml`)
- All subdirectories recursively

**Estimated corpus:**
- H²CE project files
- Markovian-thinker project files
- Any other projects in workspace
- ~50-200 documents (estimate)

**Index size:** ~10-50 MB (depending on corpus)

---

## Testing After Restart

### Step 1: Restart Claude Desktop

1. **Quit** Claude Desktop completely (not just close window)
2. **Wait** 5 seconds
3. **Start** Claude Desktop again
4. **Wait** 30 seconds for initialization

### Step 2: Check Logs (Optional)

**Log location:**
```
C:\Users\brdig\AppData\Local\Claude\logs\mcp*.log
```

Look for:
```
H²CE: Hierarchical Hybrid Context Engine starting...
✓ BM25 engine initialized
✓ Indexed N documents from ...
✓ H²CE MCP server ready!
```

### Step 3: Test Search

Try this in Claude:

```
Can you use h2ce_search to find information about "multi-resolution chunking"?
```

**Expected result:** Search results from H²CE codebase with descriptions of the chunking system.

### Step 4: Test Different Levels

```
# Get atomic facts
Use h2ce_search at level L0 to find facts about "BM25"

# Get paragraphs
Use h2ce_search at level L1 for "semantic search"

# Get summaries
Use h2ce_search at level L2 for "retrieval architecture"

# Get documents
Use h2ce_search at level L4 to find documents about "indexing"
```

---

## Troubleshooting

### If H²CE doesn't appear as a tool:

1. **Check config syntax:** Make sure JSON is valid
2. **Verify binary path:** Run `wsl ls -la /mnt/c/Users/brdig/.../h2ce-server`
3. **Check logs:** Look in `C:\Users\brdig\AppData\Local\Claude\logs\`
4. **Try manual run:**
   ```bash
   wsl --user root /mnt/c/Users/brdig/Documents/DriveSync/Software/repos-pxl/mcp/workspace/H2CE/target/release/h2ce-server
   ```

### If indexing fails:

1. **Check permissions:** Make sure WSL can read workspace directory
2. **Check disk space:** Ensure enough space for index
3. **Try skip index:** Set `H2CE_SKIP_INDEX: "true"` temporarily
4. **Check logs:** Look for specific error messages

### If search returns no results:

1. **Verify index exists:** Look for `.h2ce_index` directory
2. **Check startup logs:** Verify documents were indexed
3. **Try simpler query:** Use single words instead of phrases
4. **Rebuild index:** Delete `.h2ce_index` and restart Claude

---

## Updating H²CE

When you make changes to H²CE code:

1. **Rebuild:**
   ```bash
   cd /mnt/c/Users/brdig/Documents/DriveSync/Software/repos-pxl/mcp/workspace/H2CE
   cargo build --release
   ```

2. **Restart Claude Desktop:** Binary path stays the same

3. **Optional: Clear index** (if schema changed):
   ```bash
   rm -rf .h2ce_index
   ```

---

## Monitoring

### Check if H²CE is running:

```bash
wsl ps aux | grep h2ce-server
```

### View real-time logs:

```bash
tail -f /mnt/c/Users/brdig/AppData/Local/Claude/logs/mcp-h2ce.log
```

### Check index size:

```bash
wsl du -sh /mnt/c/Users/brdig/Documents/DriveSync/Software/repos-pxl/mcp/workspace/H2CE/.h2ce_index
```

---

## Performance Expectations

### Indexing Speed
- **Small corpus** (10-50 files): 5-10 seconds
- **Medium corpus** (50-200 files): 10-30 seconds
- **Large corpus** (200+ files): 30-60 seconds

### Search Speed
- **Typical query:** 10-50ms
- **Complex query:** 50-100ms
- **With level filter:** 5-20ms

### Memory Usage
- **Idle:** ~50-100 MB
- **Indexing:** ~100-300 MB
- **Searching:** ~50-150 MB

---

## Next Steps

### Immediate Use

H²CE is ready to use! Try:

```
# Explore your codebase
Use h2ce_search to find "implementation patterns" in the workspace

# Find specific files
Search h2ce at level L4 to find documents about "MCP server"

# Get detailed code
Use h2ce_search at level L1 for "async function implementation"

# Extract facts
Search h2ce at level L0 for atomic facts about "error handling"
```

### Optional Enhancements

1. **Adjust corpus path** to index specific directories
2. **Add multiple H²CE instances** with different corpus paths
3. **Configure index path** to separate location
4. **Enable skip index** for faster startup (manual indexing)

### Future Development

- Runtime document indexing (h2ce_index tool)
- Semantic search with embeddings
- Entity extraction and linking
- Knowledge graph traversal
- RAPTOR tree (L3) clustering

---

## Summary

✅ **Binary compiled** and ready (9.3 MB)
✅ **Configuration added** to Claude Desktop
✅ **Environment configured** for workspace indexing
✅ **Ready to test** after Claude Desktop restart

**Status:** Deployed and ready for use!

**Next:** Restart Claude Desktop and try searching your workspace! 🚀
