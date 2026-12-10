//! The `codex` command lines, sandbox, MCP overrides and images.

use super::*;

    #[test]
    fn effort_is_passed_as_a_config_override_on_new_and_resumed_turns_and_only_when_set() {
        let args = |b: &CodexBackend, request: &TurnRequest| -> Vec<String> { b.command(request).as_std().get_args().map(|a| a.to_string_lossy().into_owned()).collect() };
        let mut set = backend();
        set.set_effort(crate::Effort::High);
        for session in [None, Some("thread")] {
            assert!(args(&set, &req(session)).windows(2).any(|w| w == ["-c", "model_reasoning_effort=\"high\""]));
            assert!(!args(&backend(), &req(session)).iter().any(|a| a.contains("model_reasoning_effort")));
        }
    }

    #[test]
    fn every_turn_runs_the_app_server_in_the_project_with_goals_off() {
        for session in [None, Some("thread-1")] {
            let cmd = backend().command(&req(session));
            assert_eq!(args(&cmd), ["app-server", "--disable", "goals"], "a resumed turn runs the same server");
            assert_eq!(cmd.as_std().get_current_dir(), Some(std::path::Path::new("/tmp/proj")));
            assert_eq!(cmd.as_std().get_program(), "codex");
        }
    }

    #[test]
    fn ask_and_plan_mode_run_read_only_and_only_plan_mode_never_asks() {
        use jev_approval::domain::mode::Mode;
        let b = backend();
        let sandbox = |mode| b.sandbox_for(&TurnRequest { mode, ..req(None) }).to_string();
        assert_eq!(sandbox(Mode::Ask), "read-only", "every edit asks first");
        assert_eq!(sandbox(Mode::Plan), "read-only");
        assert_eq!(sandbox(Mode::Edit), "workspace-write");
        assert_eq!(sandbox(Mode::Auto), "workspace-write");
        assert_eq!(super::super::command::approval_policy(Mode::Plan), "never");
        for mode in [Mode::Ask, Mode::Edit, Mode::Auto] {
            assert_eq!(super::super::command::approval_policy(mode), "on-request", "{mode}");
        }
    }

    #[test]
    fn attached_mcp_server_goes_in_as_config_overrides() {
        let mut b = CodexBackend::new("codex", "workspace-write");
        assert!(b.supports_mcp());
        assert!(!args(&b.command(&req(None))).iter().any(|a| a.contains("mcp_servers")));
        b.attach_mcp(&McpAttachment {
            name: "jev".into(),
            command: "/bin/delegate_mcp".into(),
            args: vec!["--dir".into(), "/my repo".into()],
            config_path: "/x.json".into(),
        });
        let fresh = args(&b.command(&req(None)));
        assert!(fresh.contains(&"mcp_servers.jev.command=\"/bin/delegate_mcp\"".to_string()), "{fresh:?}");
        assert!(fresh.contains(&"mcp_servers.jev.args=[\"--dir\",\"/my repo\"]".to_string()), "{fresh:?}");
        assert!(
            fresh.contains(&"mcp_servers.jev.tool_timeout_sec=3600".to_string()),
            "a delegate call outlives codex's 60 s default: {fresh:?}"
        );
        assert!(
            fresh.contains(&"mcp_servers.jev.default_tools_approval_mode=\"approve\"".to_string()),
            "headless codex refuses MCP tools unless this server's tools are pre-approved: {fresh:?}"
        );
        let resumed = args(&b.command(&req(Some("t1"))));
        assert!(resumed.iter().any(|a| a.starts_with("mcp_servers.jev.command")));
        for mode in [jev_approval::domain::mode::Mode::Ask, jev_approval::domain::mode::Mode::Edit, jev_approval::domain::mode::Mode::Plan, jev_approval::domain::mode::Mode::Auto] {
            for session in [None, Some("t1")] {
                let a = args(&b.command(&TurnRequest { mode, ..req(session) }));
                assert_eq!(a.iter().any(|arg| arg.contains("default_tools_approval_mode")), matches!(mode, jev_approval::domain::mode::Mode::Edit | jev_approval::domain::mode::Mode::Auto), "{mode}: {a:?}");
            }
        }
    }

    #[test]
    fn golden_codex_args() {
        const MASKED: &str = "# masked: the jev version";
        const GOLDEN: &str = golden!("backend/codex_args.txt");
        let case = |name: &str, b: &CodexBackend, r: &TurnRequest| {
            let mut sent = open_thread(b, r).concat();
            b.parse_line(r#"{"id":3,"result":{"turn":{"id":"turn-1"}}}"#);
            sent.push_str(&b.take_responses().concat());
            format!("=== {name}\n{}\n{sent}", serde_json::to_string(&args(&b.command(r))).unwrap())
        };
        let mut with_mcp = backend();
        with_mcp.attach_mcp(&McpAttachment {
            name: "jev".into(),
            command: "/bin/delegate_mcp".into(),
            args: vec!["--dir".into(), "/repo".into()],
            config_path: "/state/mcp.json".into(),
        });
        let mut images = req(None);
        images.images = vec!["/tmp/proj/shot.png".into(), "/tmp/shot 10,30.png".into()];
        let plan = TurnRequest { mode: jev_approval::domain::mode::Mode::Plan, ..req(Some("thread-1")) };
        let actual = [
            case("fresh", &backend(), &req(None)),
            case("fresh_with_images", &backend(), &images),
            case("resumed", &backend(), &req(Some("thread-1"))),
            case("resumed_plan", &backend(), &plan),
            case("resumed_with_mcp", &with_mcp, &req(Some("thread-1"))),
        ]
        .concat();
        let actual = jev_testkit::golden::mask(&actual, &[(&format!("\"{}\"", env!("CARGO_PKG_VERSION")), "\"<version>\"")]);
        let (head, body) = GOLDEN.split_once('\n').unwrap();
        assert_eq!(head, MASKED);
        assert_eq!(body, actual);
    }

    #[test]
    fn command_never_asks_for_less_sandbox_whatever_the_env_says() {
        for junk in ["danger-full-access", "", "READ-ONLY", "workspace-write --dangerously-bypass-approvals-and-sandbox", "bogus"] {
            let b = CodexBackend::new("codex", junk);
            assert_eq!(b.sandbox_arg(), "workspace-write", "{junk:?}");
            for session in [None, Some("t")] {
                let all = args(&b.command(&req(session))).join(" ");
                assert!(!all.contains("danger"), "{all}");
                assert!(!all.contains("bypass"), "{all}");
            }
        }
        assert_eq!(CodexBackend::new("codex", "read-only").sandbox_arg(), "read-only");
    }

    #[test]
    fn provider_is_codex() {
        assert_eq!(backend().provider(), ProviderId::Codex);
    }

    #[test]
    fn network_is_opened_only_when_asked_and_only_in_workspace_write() {
        let args = |b: &CodexBackend, request: &TurnRequest| -> Vec<String> { b.command(request).as_std().get_args().map(|a| a.to_string_lossy().into_owned()).collect() };
        let has = |a: &[String]| a.windows(2).any(|w| w == ["-c", "sandbox_workspace_write.network_access=true"]);
        let on = backend().with_network(true);
        for session in [None, Some("thread")] {
            assert!(!has(&args(&backend(), &req(session))), "off by default");
            assert!(has(&args(&on, &req(session))), "new and resumed turns");
            for mode in [jev_approval::domain::mode::Mode::Plan, jev_approval::domain::mode::Mode::Ask] {
                assert!(!has(&args(&on, &TurnRequest { mode, ..req(session) })), "{mode} mode is read-only and stays closed");
            }
        }
        assert!(!has(&args(&CodexBackend::new("codex", "read-only").with_network(true), &req(None))), "a read-only sandbox stays closed");
    }

    /// A throwaway repository with one commit and a worktree, removed on drop.
    struct Repo {
        root: std::path::PathBuf,
    }

    impl Repo {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("jev-codex-git-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("main")).unwrap_or_default();
            let repo = Self { root };
            repo.git(&["init", "-q"]);
            repo.git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "init"]);
            repo.git(&["worktree", "add", "-q", &repo.root.join("wt").to_string_lossy()]);
            repo
        }

        fn git(&self, args: &[&str]) {
            let ok = std::process::Command::new("git").arg("-C").arg(self.root.join("main")).args(args).status().is_ok_and(|s| s.success());
            assert!(ok, "git {args:?}");
        }
    }

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn added_folders_are_writable_roots_on_new_and_resumed_turns_but_not_in_read_only() {
        let roots_of = |b: &CodexBackend, request: &TurnRequest| args(&b.command(request)).into_iter().find(|a| a.starts_with("sandbox_workspace_write.writable_roots="));
        let with_dirs = |session: Option<&str>| TurnRequest { extra_dirs: vec!["/opt/data".into(), "/srv/x".into()], ..req(session) };
        for session in [None, Some("thread")] {
            assert_eq!(roots_of(&backend(), &with_dirs(session)).as_deref(), Some(r#"sandbox_workspace_write.writable_roots=["/opt/data","/srv/x"]"#));
            assert_eq!(roots_of(&backend(), &req(session)), None);
        }
        assert_eq!(roots_of(&CodexBackend::new("codex", "read-only"), &with_dirs(None)), None);
    }

    #[test]
    fn git_write_names_the_git_folders_only_when_asked_and_only_in_workspace_write() {
        let repo = Repo::new("roots");
        let main = repo.root.join("main");
        let canon = |p: std::path::PathBuf| std::fs::canonicalize(&p).unwrap_or(p);
        let roots_of = |b: &CodexBackend, request: &TurnRequest| -> Option<String> {
            args(&b.command(request)).into_iter().find(|a| a.starts_with("sandbox_workspace_write.writable_roots="))
        };
        let at = |dir: &std::path::Path, session: Option<&str>| TurnRequest { dir: dir.into(), ..req(session) };
        let on = backend().with_git_write(true);
        let main_git = canon(main.join(".git")).to_string_lossy().into_owned();

        for session in [None, Some("thread")] {
            assert_eq!(roots_of(&backend(), &at(&main, session)), None, "off by default");
            let roots = roots_of(&on, &at(&main, session)).unwrap_or_default();
            assert_eq!(roots, format!("sandbox_workspace_write.writable_roots=[{main_git:?}]"), "new and resumed turns name the repository's git folder once");
            let mut plan = at(&main, session);
            plan.mode = jev_approval::domain::mode::Mode::Plan;
            assert_eq!(roots_of(&on, &plan), None, "plan mode stays read-only");
        }
        let wt = roots_of(&on, &at(&repo.root.join("wt"), None)).unwrap_or_default();
        assert!(wt.contains(&format!("{main_git:?}")) && wt.contains("/.git/worktrees/wt"), "a worktree names its own and the shared git folder: {wt}");
        assert_eq!(roots_of(&CodexBackend::new("codex", "read-only").with_git_write(true), &at(&main, None)), None, "a read-only sandbox stays read-only");
        assert_eq!(roots_of(&on, &at(&repo.root, None)), None, "outside a repository there is nothing to open");
    }
