# H²CE Day 3-4: Multi-Resolution Chunking Implementation

## Overview
Implement the three core chunking strategies (L0, L1, L2) in `src/indexing/chunking.rs` and integrate them into the DocumentIngester to replace the simple paragraph-based chunking.

## Implementation Plan

### 1. Create Chunking Module (`src/indexing/chunking.rs`)

**L1: Semantic Paragraph Chunking** (256-512 tokens)
- Implement sentence boundary detection using unicode-segmentation
- Create sliding window similarity scoring
- Detect topic boundaries where similarity drops
- Target chunk size: 256-512 tokens
- Return coherent semantic paragraphs

**L0: Atomic Fact Extraction** (64-128 tokens)
- Split L1 paragraphs into individual sentences
- Filter for self-contained factual statements
- Target: 64-128 tokens per fact
- Preserve subject-predicate-object relationships

**L2: Section Summary Generation** (512-1024 tokens)
- Implement TextRank extractive summarization
- Use BM25 scoring to select key sentences
- Aggregate across paragraph clusters
- Target: 512-1024 token summaries

### 2. Document Parser Enhancements
- Markdown heading detection for section boundaries
- Code block extraction and handling
- Metadata extraction (title, author, date)
- Section hierarchy tracking

### 3. Integration with DocumentIngester
- Replace `simple_chunk()` with multi-resolution chunking
- Generate L0, L1, L2 chunks for each document
- Index all three levels in Tantivy
- Update position tracking for hierarchical structure

### 4. Testing
- Unit tests for each chunking strategy
- Test on .claude/ markdown files
- Verify all three levels are indexed
- Benchmark indexing performance

## Files to Modify
- `src/indexing/chunking.rs` (create, ~400 lines)
- `src/indexing/mod.rs` (update DocumentIngester, ~50 line changes)
- Add tests in chunking.rs

## Expected Outcome
- 3-level chunking operational
- .claude/ directory fully indexed at multiple resolutions
- Performance metrics documented
- Ready for Day 5 (MCP server)

## Status
- Saved: 2025-10-28
- Paused to work on arXiv paper integration
- Will resume after completing new integration task
