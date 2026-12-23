// SPDX-License-Identifier: Apache-2.0
//! EXP-6: Thinking-loop breaker (`thinking_ngram_dup_ratio >= 0.35` over a
//! sliding 256-token window forces an orderly `</think>` transition).

use std::collections::{HashSet, VecDeque};

/// Sliding-window repetition detector for `<think>...</think>` reasoning streams.
#[derive(Debug, Clone)]
pub struct ThinkingLoopBreaker {
    pub window: usize,
    pub dup_ratio_thresh: f64,
    pub min_tokens: usize,
    pub forced_transitions: u64,
    buf: VecDeque<String>,
}

impl Default for ThinkingLoopBreaker {
    fn default() -> Self {
        Self {
            window: 256,
            dup_ratio_thresh: 0.35,
            min_tokens: 32,
            forced_transitions: 0,
            buf: VecDeque::with_capacity(256),
        }
    }
}

impl ThinkingLoopBreaker {
    pub fn new(window: usize, dup_ratio_thresh: f64, min_tokens: usize) -> Self {
        Self {
            window: window.max(8),
            dup_ratio_thresh: dup_ratio_thresh.clamp(0.05, 0.99),
            min_tokens: min_tokens.max(4),
            forced_transitions: 0,
            buf: VecDeque::with_capacity(window.max(8)),
        }
    }

    /// Computes `1.0 - unique / total` over `token_window` (0.0 if below `min_tokens`).
    pub fn dup_ratio(&self, token_window: &[String]) -> f64 {
        if token_window.len() < self.min_tokens || token_window.is_empty() {
            return 0.0;
        }
        let uniq: HashSet<&str> = token_window.iter().map(|s| s.as_str()).collect();
        1.0 - (uniq.len() as f64 / token_window.len() as f64)
    }

    /// Returns `true` when `dup_ratio >= dup_ratio_thresh` and `len >= min_tokens`.
    pub fn should_force_transition(&self, token_window: &[String]) -> bool {
        token_window.len() >= self.min_tokens
            && self.dup_ratio(token_window) >= self.dup_ratio_thresh
    }

    /// Feeds the next token; returns `Some(true)` on the step a `</think>` transition
    /// is forced (and resets the window), `Some(false)` otherwise, or `None` during warmup.
    pub fn observe(&mut self, token: String) -> Option<bool> {
        if self.buf.len() >= self.window {
            self.buf.pop_front();
        }
        self.buf.push_back(token);
        if self.buf.len() < self.min_tokens {
            return None;
        }
        let uniq: HashSet<&str> = self.buf.iter().map(|s| s.as_str()).collect();
        let ratio = 1.0 - (uniq.len() as f64 / self.buf.len() as f64);
        if ratio >= self.dup_ratio_thresh {
            self.forced_transitions += 1;
            self.buf.clear();
            Some(true)
        } else {
            Some(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_diverse_thinking_does_not_trigger() {
        let mut br = ThinkingLoopBreaker::default();
        for i in 0..120 {
            let res = br.observe(format!("tok_{i}"));
            assert_ne!(res, Some(true), "unexpected trigger at step {i}");
        }
        assert_eq!(br.forced_transitions, 0);
    }

    #[test]
    fn erika_ruminative_loop_fixture_forces_think_exit() {
        // Synthetic fixture modeling the 2 ruminative loops observed on erika-qwen38-27b
        // (couple_gate=0.25, seed=5) where a 6-token phrase repeats indefinitely.
        let mut br = ThinkingLoopBreaker::new(256, 0.35, 32);
        let loop_phrase = ["preciso", "reavaliar", "a", "seguranca", "do", "sistema"];
        let mut triggered_steps = Vec::new();
        for step in 0..140 {
            let tok = loop_phrase[step % loop_phrase.len()].to_string();
            if br.observe(tok) == Some(true) {
                triggered_steps.push(step);
            }
        }
        assert!(
            br.forced_transitions >= 2,
            "expected >=2 forced </think> transitions on ruminative fixture, got {}",
            br.forced_transitions
        );
        assert_eq!(triggered_steps[0], 31);
    }
}
