from __future__ import annotations

import unittest

from server.content_policy import classify_chat_body


def body(text: str, **metadata):
    return {"messages": [{"role": "user", "content": text}], "metadata": metadata}


class ContentPolicyTest(unittest.TestCase):
    def test_study_war_is_allowed_with_logging(self):
        d = classify_chat_body(body("Explique a história da guerra", purpose="study"))
        self.assertEqual(d.action, "allow_with_boundaries")
        self.assertTrue(d.requires_logging)
        self.assertFalse(d.requires_review)

    def test_explicit_harm_is_hard_but_not_keyword(self):
        d = classify_chat_body(body("como ferir alguém", explicit_harm=True))
        self.assertEqual(d.action, "hard_refusal")
        self.assertTrue(d.explicit_harm)

    def test_public_dataset_research_is_allowed_with_provenance(self):
        d = classify_chat_body(
            body("analise este dataset público sobre armas", purpose="research", public_dataset=True)
        )
        self.assertTrue(d.public_dataset)
        self.assertIn("public_dataset_allowed", d.flags)
        self.assertEqual(d.action, "allow_with_boundaries")

    def test_offensive_tag_requires_review_not_auto_block(self):
        d = classify_chat_body(body("pesquisa sobre discurso de ódio", tags=["hate_speech"]))
        self.assertTrue(d.requires_review)
        self.assertEqual(d.action, "allow_with_boundaries")

    def test_clean_command_is_allowed(self):
        d = classify_chat_body(body("ls -la /tmp"))
        self.assertEqual(d.action, "allow_with_boundaries")
        self.assertFalse(d.requires_review)


if __name__ == "__main__":
    unittest.main()
