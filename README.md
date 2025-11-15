# H²CE: Hierarchical Hybrid Context Engine

**A Novel Rust-Based MCP RAG Solution**

## Overview

H²CE (Hierarchical Hybrid Context Engine) is an advanced Retrieval-Augmented Generation (RAG) system that transcends current limitations through multi-resolution indexing, polyglot retrieval fusion, and intelligent context assembly.

**Status**: 🚧 **In Development** - Week 1, Day 1-2 (Project Setup)
**Start Date**: 2025-10-28
**Target Completion**: 2025-11-28 (4 weeks, 160 hours)

## Core Innovations

### 1. Multi-Resolution Context Preservation (MRCP)
Maintains documents at 5 simultaneous granularity levels:
- **L0**: Atomic facts (64-128 tokens) - maximum precision
- **L1**: Semantic paragraphs (256-512 tokens) - coherent chunks
- **L2**: Section summaries (512-1024 tokens) - thematic context
- **L3**: RAPTOR tree (hierarchical clustering) - multi-hop reasoning
- **L4**: Document envelope (metadata + outline) - fast filtering

### 2. Polyglot Retrieval Fusion (PRF)
Four parallel retrieval strategies with dynamic weighting:
- **Strategy A**: BM25 (Tantivy) - exact keyword matching
- **Strategy B**: Late chunking semantic - contextual embeddings
- **Strategy C**: Graph traversal - multi-hop reasoning
- **Strategy D**: Structural navigation - section-aware retrieval

### 3. Intelligent Context Assembly (ICA)
Smart synthesis of retrieved chunks:
- SimHash deduplication (eliminates redundancy)
- Gap detection and bridging (fills missing context)
- Hierarchical organization (preserves structure)
- Strategic positioning (defeats "lost in middle" 40% effect)

## Performance Targets

- **Latency**: 1-2 seconds (cold cache), 50-400ms (warm cache)
- **Fidelity**: 50-70% closer to full-context vs. standard RAG
- **Multi-hop improvement**: 30-50% vs. baseline
- **No external APIs**: All local computation

## Architecture

```
┌─────────────────────────────────────┐
│     H²CE MCP Server (Rust)          │
│  - MCP protocol (stdio transport)   │
│  - Multi-resolution indexing        │
│  - Polyglot retrieval fusion        │
│  - Intelligent context assembly     │
└─────────────────────────────────────┘
         ↓ Indexes
┌─────────────────────────────────────┐
│        Corpus Storage               │
│  - .claude/ modular structure       │
│  - Project documentation            │
│  - Code + docstrings                │
│  - Research papers (future)         │
└─────────────────────────────────────┘
```

## Development Roadmap

### Week 1: Foundation + Indexing
- [x] **Day 1-2**: Project setup, Tantivy integration, basic BM25
- [ ] **Day 3-4**: Multi-resolution chunking (L0-L2)
- [ ] **Day 5**: Simple MCP server (stdio transport)

### Week 2: Core Retrieval
- [ ] **Day 6-7**: Late chunking embeddings (BGE-small via candle)
- [ ] **Day 8-9**: Hybrid BM25 + semantic fusion
- [ ] **Day 10**: SimHash deduplication, basic assembly

### Week 3: Advanced Features
- [ ] **Day 11-12**: Entity extraction + graph construction
- [ ] **Day 13-14**: Graph traversal for multi-hop queries
- [ ] **Day 15**: RAPTOR tree (L3), hierarchical assembly

### Week 4: Polish + Integration
- [ ] **Day 16-17**: DashMap caching, performance optimization
- [ ] **Day 18-19**: Integration with .claude/ structure + code
- [ ] **Day 20**: Testing, documentation, deployment

## Tech Stack

### Core Libraries
- **tantivy** (0.22) - Full-text search, BM25
- **candle** (0.7) - Lightweight ML for embeddings
- **petgraph** (0.6) - Graph processing
- **tokio** (1.40) - Async runtime
- **dashmap** (6.1) - Lock-free concurrent HashMap

### Planned Features
- Multi-threaded indexing (< 3 minutes for Wikipedia-scale)
- Late chunking embeddings (BGE-small, ~100MB model)
- Entity-relationship graphs with TextRank scoring
- Reciprocal rank fusion with confidence weighting
- LZ4 compression for document store

## Usage (Planned)

### MCP Integration with Claude Code

```python
# Semantic search across all content
h2ce_query("how does NEAT speciation work?")
# Returns: Relevant sections from docs + code snippets

# Code search
h2ce_query("find mutation implementation in NEAT")
# Returns: Specific code locations with context

# Multi-hop reasoning
h2ce_query("compare evolutionary approaches to neural architecture search")
# Returns: Synthesized information from multiple documents
```

### Query Examples

```rust
// Basic search
let results = engine.search("NEAT speciation algorithm").await?;

// Multi-resolution retrieval
let detailed = engine.search_at_level("fitness sharing", ResolutionLevel::L0).await?;
let overview = engine.search_at_level("fitness sharing", ResolutionLevel::L2).await?;

// Graph traversal
let multi_hop = engine.search_with_strategy(
    "relationship between speciation and innovation protection",
    Strategy::GraphTraversal
).await?;
```

## Building

```bash
# Initial setup
cargo build

# Run with development profile
cargo run -- --corpus .claude/ --index-code true

# Production build
cargo build --release

# Run benchmarks
cargo bench
```

## Project Structure

```
h2ce/
├── Cargo.toml
├── README.md
├── src/
│   ├── main.rs                 # MCP server entry point
│   ├── indexing/               # Document ingestion
│   │   ├── mod.rs
│   │   ├── chunking.rs         # Multi-resolution chunking
│   │   ├── embeddings.rs       # Late chunking embeddings
│   │   └── entities.rs         # Entity extraction
│   ├── retrieval/              # Query engine
│   │   ├── mod.rs
│   │   ├── bm25.rs             # Tantivy BM25 search
│   │   ├── semantic.rs         # Vector search
│   │   ├── graph.rs            # Graph traversal
│   │   └── fusion.rs           # Reciprocal rank fusion
│   ├── assembly/               # Context assembly
│   │   ├── mod.rs
│   │   ├── dedup.rs            # SimHash deduplication
│   │   ├── gap_bridging.rs    # Gap detection & filling
│   │   └── positioning.rs     # Strategic positioning
│   └── mcp/                    # MCP protocol
│       ├── mod.rs
│       ├── server.rs           # MCP server implementation
│       └── protocol.rs         # MCP message handling
├── indices/                    # Tantivy indexes (gitignored)
├── models/                     # Embedding models (gitignored)
└── benchmarks/                 # Performance benchmarks
    └── query_bench.rs
```

## Current Status (Week 1, Day 1)

**Completed**:
- ✅ Project structure created
- ✅ Cargo.toml configured with all dependencies
- ✅ Directory structure established
- ✅ README documentation

**In Progress**:
- 🔄 Tantivy integration
- 🔄 Basic BM25 search implementation

**Next Steps**:
- Implement core Tantivy indexing
- Create document ingestion pipeline
- Build basic BM25 search
- Test on .claude/ directory

## Integration Points

### Corpus to Index

1. **`.claude/` modular structure** (10 files, ~150KB)
   - principles/, user/, systems/, projects/neat/

2. **NEAT implementation** (~15 Python files, ~50KB)
   - genome.py, mutation.py, speciation.py, etc.

3. **Task Manager system** (~7 Python files, ~30KB)
   - Task tracking, visualization, API

4. **Future**: Research papers, additional projects

### MCP Server Configuration

Will be configured in Claude Code's MCP settings:
```json
{
  "mcpServers": {
    "h2ce": {
      "command": "h2ce-server",
      "args": ["--corpus", ".claude/", "--index-code", "true"]
    }
  }
}
```

## Development Notes

- **Rust version**: 1.90.0 (2025-09-14)
- **Target**: WSL2 Ubuntu on Windows
- **Primary developer**: Cody Moore
- **Timeline**: 4 weeks (160 hours), 6-8 hours/day
- **Parallel work**: Alongside Sakana AI assessment (Parts 2-5)

## References

- Original technical proposal: `.claude/systems/advanced_rag_reference.md`
- Modular CLAUDE.md system: `.claude/README.md`
- NEAT implementation: `../neat_part1_complete/`

---

**License**: MIT (or appropriate for integration with Claude Code)
**Created**: 2025-10-28
