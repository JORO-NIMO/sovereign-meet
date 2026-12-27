"""Sovereign Meet — Opt-in local ONNX Runtime AI worker.

Enforces:
- Zero external cloud API calls (local model paths only).
- Fail-closed policy gate (org opt-in + active consent + non-E2EE required).
- Strict separation between source-language transcripts and clearly labelled
  machine translations.
- Measurable speaker-reviewed language evaluation programme for English and
  East African / Ugandan languages.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, Optional

SUPPORTED_PROVIDERS = (
    "CPUExecutionProvider",
    "CUDAExecutionProvider",
    "TensorrtExecutionProvider",
    "OpenVINOExecutionProvider",
)

# Priority language programme: no language may be marked 'verified' without
# speaker-reviewed WER/CER evaluation evidence.
LANGUAGE_PROGRAMME: Dict[str, str] = {
    "en": "English",
    "lg": "Luganda",
    "nyn": "Runyankole-Rukiga",
    "ach": "Acholi",
    "teo": "Ateso",
    "xog": "Lusoga",
    "sw": "Swahili",
}


class PolicyDeniedError(PermissionError):
    """Raised whenever inference policy, consent, or offline guards fail."""


@dataclass(frozen=True)
class InferencePolicy:
    org_inference_enabled: bool = False
    consent_active: bool = False
    e2ee_inaccessible: bool = False
    offline_only: bool = True

    def assert_allowed(self) -> None:
        if not self.org_inference_enabled:
            raise PolicyDeniedError("Organization has not enabled private AI")
        if not self.consent_active:
            raise PolicyDeniedError("Active participant consent is required")
        if self.e2ee_inaccessible:
            raise PolicyDeniedError("Server-side AI is disabled for E2EE meetings")


@dataclass(frozen=True)
class LanguageBenchmark:
    code: str
    wer: float
    speaker_reviewed: bool

    def is_verified(self) -> bool:
        return (
            self.code in LANGUAGE_PROGRAMME
            and self.speaker_reviewed
            and 0.0 <= self.wer <= 0.25
        )


@dataclass(frozen=True)
class TranslatedCaption:
    target_language: str
    text: str
    machine_translated: bool = True
    human_reviewed: bool = False


@dataclass
class TranscriptSegment:
    speaker_id: str
    source_language: str
    source_text: str
    translations: Dict[str, TranslatedCaption] = field(default_factory=dict)

    def add_translation(self, target_language: str, text: str) -> None:
        if target_language == self.source_language:
            raise ValueError("Translation target must differ from source language")
        self.translations[target_language] = TranslatedCaption(
            target_language=target_language,
            text=text,
            machine_translated=True,
            human_reviewed=False,
        )


def validate_local_model_path(model_path: str) -> Path:
    lowered = model_path.strip().lower()
    if lowered.startswith(("http://", "https://", "s3://", "gs://")):
        raise PolicyDeniedError("Remote model URLs are forbidden in offline mode")
    if not lowered:
        raise ValueError("Model path must not be empty")
    return Path(model_path)


class LocalInferenceWorker:
    """Orchestrates local ONNX Runtime inference under strict policy control."""

    def __init__(
        self,
        model_path: str,
        execution_provider: str = "CPUExecutionProvider",
    ) -> None:
        if execution_provider not in SUPPORTED_PROVIDERS:
            raise ValueError(f"Unsupported ONNX execution provider: {execution_provider}")
        self.model_path = validate_local_model_path(model_path)
        self.execution_provider = execution_provider
        self._benchmarks: Dict[str, LanguageBenchmark] = {}

    def register_benchmark(self, benchmark: LanguageBenchmark) -> None:
        if benchmark.code not in LANGUAGE_PROGRAMME:
            raise ValueError(f"Unknown language code: {benchmark.code}")
        self._benchmarks[benchmark.code] = benchmark

    def language_status(self, code: str) -> str:
        bm: Optional[LanguageBenchmark] = self._benchmarks.get(code)
        if bm and bm.is_verified():
            return "verified"
        return "evaluation_required"

    def process_segment(
        self,
        policy: InferencePolicy,
        speaker_id: str,
        source_language: str,
        recognized_text: str,
    ) -> TranscriptSegment:
        policy.assert_allowed()
        if source_language not in LANGUAGE_PROGRAMME:
            raise ValueError(f"Unsupported language code: {source_language}")
        return TranscriptSegment(
            speaker_id=speaker_id,
            source_language=source_language,
            source_text=recognized_text,
        )
