//! What a failed attempt does to the runtime: blocks, refusals and their clearing.

use std::collections::HashSet;

use super::*;
use jev_backend::{ErrorKind, TurnError};
use crate::application::provider_registry::BlockReason;

    #[test]
    fn a_retired_cli_blocks_the_provider_for_the_whole_session() {
        let ready = |p| Availability { provider: p, state: State::Ready, plan: None, models: None, detail: String::new(), verified: true };
        let mut rt = Runtime::for_tests(vec![ready(ProviderId::Claude), ready(ProviderId::Gemini)]);
        let mut excluded = HashSet::new();
        let err = TurnError::new(ErrorKind::Unsupported, "This client is no longer supported");
        let note = rt.react(ProviderId::Gemini, "gemini-3.8-flash", &err, &mut excluded, 1_000).unwrap();
        assert!(note.contains("Antigravity") && note.contains("trying the next model"), "{note}");
        assert_eq!(rt.blocked.get(&ProviderId::Gemini), Some(&BlockReason::Unsupported));
        rt.forget_unusable_here();
        assert_eq!(rt.blocked.get(&ProviderId::Gemini), Some(&BlockReason::Unsupported), "/new does not clear it");
        assert!(rt.render(1_000).contains("antigravity blocked this session"));
    }

    #[test]
    fn a_directory_refusal_blocks_the_provider_with_a_reason_until_new_session() {
        let ready = |p| Availability { provider: p, state: State::Ready, plan: None, models: None, detail: String::new(), verified: true };
        let mut rt = Runtime::for_tests(vec![ready(ProviderId::Claude), ready(ProviderId::Codex)]);
        let mut excluded = HashSet::new();
        let err = TurnError::new(ErrorKind::UnusableHere, "Not inside a trusted directory");
        let note = rt.react(ProviderId::Codex, "gpt-6-luna", &err, &mut excluded, 1_000).unwrap();
        assert!(note.contains("codex needs a git repository here") && note.contains("trying the next model"), "{note}");
        assert_eq!(rt.blocked.get(&ProviderId::Codex), Some(&BlockReason::UnusableHere));
        assert!(rt.cooldowns.active(ProviderId::Codex, 1_000).is_none(), "not a usage limit");
        assert!(!rt.usable(1_000).contains(catalog::find(ProviderId::Codex, "gpt-6-luna").unwrap()));
        assert!(rt.usable(1_000).contains(catalog::find(ProviderId::Claude, "claude-sonnet-5-5").unwrap()));
        assert!(rt.render(1_000).contains("codex blocked this session: needs a git repository here"), "{}", rt.render(1_000));
        rt.apply_probe(vec![ready(ProviderId::Claude), ready(ProviderId::Codex)]);
        assert_eq!(rt.blocked.get(&ProviderId::Codex), Some(&BlockReason::UnusableHere));
        rt.blocked.insert(ProviderId::Claude, BlockReason::Auth);
        rt.apply_probe(vec![ready(ProviderId::Claude), ready(ProviderId::Codex)]);
        assert_eq!(rt.blocked.len(), 1);
        rt.forget_unusable_here();
        assert!(rt.blocked.is_empty());
        assert!(rt.usable(1_000).contains(catalog::find(ProviderId::Codex, "gpt-6-luna").unwrap()));
    }

    #[test]
    fn a_failed_login_holds_until_a_refresh_sees_a_login() {
        let ready = |p| Availability { provider: p, state: State::Ready, plan: None, models: None, detail: String::new(), verified: true };
        let mut rt = Runtime::for_tests(vec![ready(ProviderId::Claude), ready(ProviderId::Codex)]);
        let mut excluded = HashSet::new();
        let err = TurnError::new(ErrorKind::Auth, "401");
        let note = rt.react(ProviderId::Codex, "gpt-6-luna", &err, &mut excluded, 1_000).unwrap();
        assert!(note.contains("log in"), "{note}");
        assert!(rt.cooldowns.active(ProviderId::Codex, 1_000).is_none());
        assert!(!rt.usable(1_000).contains(catalog::find(ProviderId::Codex, "gpt-6-luna").unwrap()));
        assert!(rt.usable(1_000).contains(catalog::find(ProviderId::Claude, "claude-sonnet-5-5").unwrap()));
        let mut not_logged = ready(ProviderId::Codex);
        not_logged.state = State::NotLoggedIn;
        rt.apply_probe(vec![ready(ProviderId::Claude), not_logged]);
        assert_eq!(rt.blocked.get(&ProviderId::Codex), Some(&BlockReason::Auth));
        rt.apply_probe(vec![ready(ProviderId::Claude), ready(ProviderId::Codex)]);
        assert!(rt.blocked.is_empty());
        assert!(!rt.usable(1_000).contains(catalog::find(ProviderId::Codex, "gpt-6-luna").unwrap()), "still held");
        rt.forgive_logins(1_001);
        assert!(rt.usable(1_000).contains(catalog::find(ProviderId::Codex, "gpt-6-luna").unwrap()));
    }

    #[test]
    fn grok_key_failure_explains_how_to_use_the_saved_login() {
        use crate::domain::funding::{Funding, Fundings};

        let grok = ProviderId::Grok;
        let mut rt = Runtime::for_tests(Vec::new());
        rt.fundings = Fundings::default().with(grok, Funding::ApiKey);
        let error = TurnError::new(ErrorKind::Auth, "401");
        let note = rt.react(grok, "grok-4.6", &error, &mut HashSet::new(), 1_000).unwrap();
        assert!(note.contains("XAI_API_KEY") && note.contains("saved Grok login"), "{note}");
        assert!(rt.render(1_000).contains("Check XAI_API_KEY"));
        assert!(rt.exclusion(grok, 1_000).unwrap().contains("Check XAI_API_KEY"));
    }

    #[test]
    fn a_second_empty_model_skips_the_whole_provider_for_the_turn() {
        let ready = |p| Availability { provider: p, state: State::Ready, plan: None, models: None, detail: String::new(), verified: true };
        let mut rt = Runtime::for_tests(vec![ready(ProviderId::Claude), ready(ProviderId::Gemini)]);
        let mut excluded = HashSet::new();
        let err = TurnError::new(ErrorKind::Empty, "empty");
        let first = rt.react(ProviderId::Gemini, "gemini-3.8-flash", &err, &mut excluded, 1_000).unwrap();
        assert!(first.contains("trying the next model"), "{first}");
        assert!(rt.usable(1_000).without(&excluded).has_provider(ProviderId::Gemini));
        let second = rt.react(ProviderId::Gemini, "gemini-4-argon", &err, &mut excluded, 1_000).unwrap();
        assert!(second.contains("skipping antigravity for this turn"), "{second}");
        assert!(!rt.usable(1_000).without(&excluded).has_provider(ProviderId::Gemini));
        assert!(rt.cooldowns.active(ProviderId::Gemini, 1_000).is_none(), "nothing lasting");
        assert!(rt.blocked.is_empty());
        assert!(rt.unusable_models.is_empty());
        assert!(rt.usable(1_000).has_provider(ProviderId::Claude), "other providers stay usable");
        assert!(rt.usable(1_000).without(&HashSet::new()).has_provider(ProviderId::Gemini), "a new turn can retry Gemini");
    }

    #[test]
    fn repeated_failures_of_one_model_do_not_skip_other_models() {
        let ready = Availability { provider: ProviderId::Gemini, state: State::Ready, plan: None, models: None, detail: String::new(), verified: true };
        let mut rt = Runtime::for_tests(vec![ready]);
        let mut excluded = HashSet::new();
        for kind in [ErrorKind::Empty, ErrorKind::Stalled] {
            let err = TurnError::new(kind, "no answer");
            let note = rt.react(ProviderId::Gemini, "gemini-3.8-flash", &err, &mut excluded, 1_000).unwrap();
            assert!(note.contains("trying the next model"), "{note}");
            assert!(rt.usable(1_000).without(&excluded).has_provider(ProviderId::Gemini));
        }
    }

    #[test]
    fn empty_and_stalled_models_share_the_per_turn_failure_limit() {
        let ready = Availability { provider: ProviderId::Gemini, state: State::Ready, plan: None, models: None, detail: String::new(), verified: true };
        let mut rt = Runtime::for_tests(vec![ready]);
        let mut excluded = HashSet::new();
        for (model, kind) in [("gemini-3.8-flash", ErrorKind::Empty), ("gemini-4-argon", ErrorKind::Stalled)] {
            let err = TurnError::new(kind, "no answer");
            rt.react(ProviderId::Gemini, model, &err, &mut excluded, 1_000);
        }
        assert!(!rt.usable(1_000).without(&excluded).has_provider(ProviderId::Gemini));
        assert!(rt.cooldowns.active(ProviderId::Gemini, 1_000).is_none());
    }
