# Sovereign Meet — Private AI & Multilingual Programme

Private AI in Sovereign Meet runs as a separate, optional, **offline-only** Python + ONNX Runtime worker (`ai-worker/`). It is **disabled by default** and never calls external cloud model APIs.

## Hard Policy Gates

1. **Organisation opt-in**: `meet.organizations.inference_enabled` must be `true`.
2. **Active consent**: Participant consent must be active; revocation stops processing immediately.
3. **E2EE boundary**: Server-side transcription/translation is strictly disabled when true end-to-end encryption is active.
4. **Source vs. translation integrity**: Original source-language transcripts are always preserved separately from clearly labelled machine translations (`machine_translated: true`).

## Hardware Flexibility (ONNX Runtime)

Supports `CPUExecutionProvider`, `CUDAExecutionProvider`, `TensorrtExecutionProvider`, and `OpenVINOExecutionProvider` against locally stored, checksum-verified `.onnx` model bundles.

## Ugandan & East African Language Programme

No language is marked production-verified without licensed datasets, terminology dictionaries, and speaker-reviewed WER/CER benchmarks:

1. English (`en`)
2. Luganda (`lg`)
3. Runyankole-Rukiga (`nyn`)
4. Acholi (`ach`)
5. Ateso (`teo`)
6. Lusoga (`xog`)
7. Swahili (`sw`)
