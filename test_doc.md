# Multi-Resolution Retrieval System

This document demonstrates the hierarchical chunking approach in H²CE.

## Core Architecture

The system uses a five-level hierarchy for document representation. Each level provides different granularity for retrieval.

### L0: Atomic Facts

Atomic facts are proposition-level units. They represent single factual claims extracted from sentences.

### L1: Semantic Paragraphs

Semantic paragraphs maintain topical coherence. They range from 256-512 tokens and preserve contextual boundaries.

### L2: Section Summaries

Section summaries provide compressed representations of document sections. They use extractive summarization with TextRank.

## Implementation Details

The chunking pipeline processes documents through multiple stages. First, L0 propositions are extracted using rule-based NLP. Then, L1 paragraphs are formed through boundary detection and semantic grouping.

Finally, L2 summaries are generated using graph-based ranking. The L4 envelope provides document-level metadata and navigation.

## Benefits

Multi-resolution chunking enables precise retrieval while maintaining context. Users can navigate from high-level summaries down to atomic facts.
