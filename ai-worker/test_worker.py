import unittest

from worker import (
    InferencePolicy,
    LanguageBenchmark,
    LocalInferenceWorker,
    PolicyDeniedError,
)


class PrivateAiWorkerTests(unittest.TestCase):
    def setUp(self) -> None:
        self.worker = LocalInferenceWorker(
            model_path="/var/lib/sovereign-meet/models/whisper-small.onnx",
            execution_provider="CPUExecutionProvider",
        )

    def test_rejects_remote_model_urls(self) -> None:
        with self.assertRaises(PolicyDeniedError):
            LocalInferenceWorker("https://example.invalid/model.onnx")

    def test_fails_closed_when_disabled_or_unconsented_or_e2ee(self) -> None:
        for policy in [
            InferencePolicy(org_inference_enabled=False, consent_active=True),
            InferencePolicy(org_inference_enabled=True, consent_active=False),
            InferencePolicy(
                org_inference_enabled=True,
                consent_active=True,
                e2ee_inaccessible=True,
            ),
        ]:
            with self.assertRaises(PolicyDeniedError):
                self.worker.process_segment(policy, "user-1", "en", "hello")

    def test_separates_source_transcript_from_labelled_translation(self) -> None:
        policy = InferencePolicy(org_inference_enabled=True, consent_active=True)
        seg = self.worker.process_segment(policy, "user-1", "lg", "Oli otya")
        seg.add_translation("en", "How are you")
        self.assertEqual(seg.source_language, "lg")
        self.assertEqual(seg.source_text, "Oli otya")
        caption = seg.translations["en"]
        self.assertTrue(caption.machine_translated)
        self.assertFalse(caption.human_reviewed)
        self.assertEqual(caption.text, "How are you")

    def test_language_requires_speaker_reviewed_benchmark_to_be_verified(self) -> None:
        self.assertEqual(self.worker.language_status("lg"), "evaluation_required")
        self.worker.register_benchmark(
            LanguageBenchmark(code="lg", wer=0.18, speaker_reviewed=False)
        )
        self.assertEqual(self.worker.language_status("lg"), "evaluation_required")
        self.worker.register_benchmark(
            LanguageBenchmark(code="lg", wer=0.18, speaker_reviewed=True)
        )
        self.assertEqual(self.worker.language_status("lg"), "verified")


if __name__ == "__main__":
    unittest.main()
