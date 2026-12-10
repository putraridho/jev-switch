use super::*;

#[test]
fn a_command_still_running_when_the_turn_ends_is_reported() {
    let mut acp = Acp::default();
    setup(&mut acp, Mode::Auto, None);
    acp.parse(&update(json!({"sessionUpdate":"tool_call","toolCallId":"c","name":"run_command","kind":"execute","rawInput":{"CommandLine":"npm test"}})));
    acp.parse(&update(json!({"sessionUpdate":"tool_call_update","toolCallId":"c","status":"in_progress"})));
    acp.parse(&update(json!({"sessionUpdate":"tool_call","toolCallId":"d","name":"run_command","kind":"execute","rawInput":{"CommandLine":"ls"}})));
    acp.parse(&update(json!({"sessionUpdate":"tool_call_update","toolCallId":"d","status":"completed"})));
    let end = acp.parse(&json!({"id":5,"result":{"stopReason":"end_turn"}}));
    assert!(matches!(&end[..], [Event::Hint(h), _] if h.contains("1 command was left running")), "{end:?}");
}

#[test]
fn a_call_announced_by_name_alone_gets_its_row_when_its_command_arrives() {
    let mut acp = Acp::default();
    setup(&mut acp, Mode::Auto, None);
    let first = acp.parse(&update(json!({"sessionUpdate":"tool_call","toolCallId":"c","name":"run_command","kind":"execute","status":"pending"})));
    assert!(first.is_empty(), "no row from the name alone: {first:?}");
    let later = acp.parse(&update(json!({"sessionUpdate":"tool_call_update","toolCallId":"c","rawInput":{"CommandLine":"cargo test -q"}})));
    assert_eq!(later, vec![Event::Tool("Bash cargo test -q".into())]);
    let again = acp.parse(&update(json!({"sessionUpdate":"tool_call_update","toolCallId":"c","status":"completed"})));
    assert_eq!(again, vec![Event::ToolResult { ok: true, text: String::new(), exit: None }], "one row per call, then its result");
    acp.parse(&update(json!({"sessionUpdate":"tool_call","toolCallId":"d","name":"manage_task"})));
    let ended = acp.parse(&update(json!({"sessionUpdate":"tool_call_update","toolCallId":"d","status":"completed"})));
    assert_eq!(ended, vec![Event::Tool("manage_task".into()), Event::ToolResult { ok: true, text: String::new(), exit: None }]);
    let file = acp.parse(&update(json!({"sessionUpdate":"tool_call","toolCallId":"e","name":"view_file","rawInput":{"AbsolutePath":"/p/a.rs"}})));
    assert_eq!(file, vec![Event::Tool("view_file /p/a.rs".into())]);
}

#[test]
fn an_edit_announced_by_its_title_gets_its_file_from_locations_and_its_diff() {
    let mut acp = Acp::default();
    setup(&mut acp, Mode::Auto, None);
    let first = acp.parse(&update(json!({"sessionUpdate":"tool_call","toolCallId":"e","title":"Edit","kind":"edit","status":"pending"})));
    assert!(first.is_empty(), "no row until the edit names its file: {first:?}");
    let located = acp.parse(&update(json!({"sessionUpdate":"tool_call_update","toolCallId":"e","locations":[{"path":"/w/src/a.rs","line":3}]})));
    assert_eq!(located, vec![Event::Tool("Edit /w/src/a.rs".into())]);
    let done = acp.parse(&update(json!({"sessionUpdate":"tool_call_update","toolCallId":"e","status":"completed",
        "content":[{"type":"diff","path":"/w/src/a.rs","oldText":"keep\nold","newText":"keep\nnew\nmore"}]})));
    assert_eq!(
        done,
        vec![
            Event::Edit { path: "/w/src/a.rs".into(), removed: vec!["old".into()], added: vec!["new".into(), "more".into()] },
            Event::ToolResult { ok: true, text: String::new(), exit: None },
        ]
    );
}

#[test]
fn an_edit_whose_diff_comes_first_is_named_by_the_diff() {
    let mut acp = Acp::default();
    setup(&mut acp, Mode::Auto, None);
    let row = acp.parse(&update(json!({"sessionUpdate":"tool_call","toolCallId":"e","title":"Edit","kind":"edit",
        "content":[{"type":"diff","path":"/w/b.rs","oldText":null,"newText":"x"}]})));
    assert_eq!(row, vec![Event::Tool("Edit /w/b.rs".into())]);
}

#[test]
fn a_call_that_finishes_after_a_newer_one_started_reports_no_result_on_the_wrong_row() {
    let mut acp = Acp::default();
    setup(&mut acp, Mode::Auto, None);
    acp.parse(&update(json!({"sessionUpdate":"tool_call","toolCallId":"a","name":"run_command","kind":"execute","rawInput":{"CommandLine":"cargo build"}})));
    acp.parse(&update(json!({"sessionUpdate":"tool_call","toolCallId":"b","name":"view_file","rawInput":{"AbsolutePath":"/w/a.rs"}})));
    let late = acp.parse(&update(json!({"sessionUpdate":"tool_call_update","toolCallId":"a","status":"failed"})));
    assert!(late.is_empty(), "{late:?}");
    let own = acp.parse(&update(json!({"sessionUpdate":"tool_call_update","toolCallId":"b","status":"completed"})));
    assert_eq!(own, vec![Event::ToolResult { ok: true, text: String::new(), exit: None }]);
}

#[test]
fn a_diff_leaves_out_shared_lines_as_a_line_by_line_scan_would() {
    use super::super::tool_row::tool_row_diff;
    let scan = |side: &str, other: &str| -> Vec<String> {
        let other: Vec<&str> = other.lines().collect();
        side.lines().filter(|l| !other.contains(l)).map(String::from).collect()
    };
    let texts = ["", "a", "a\nb\nb\nc", "b\na\n\nb\nd\n", "x\r\ny\nx", "c\nc\na", "\n\n\nz"];
    for old in texts {
        for new in texts {
            let call = json!({"content":[{"type":"diff","path":"/p","oldText":old,"newText":new}]});
            let (_, removed, added) = tool_row_diff(&call).unwrap();
            assert_eq!((removed, added), (scan(old, new), scan(new, old)), "{old:?} -> {new:?}");
        }
    }
}

#[test]
fn an_answer_chunk_reads_the_same_from_a_line_as_from_its_value() {
    let lines = [
        r#"{"method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"plain "}}}}"#,
        r#"{"method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"esc\n\"q\" é"}}}}"#,
        r#"{"method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":""}}}}"#,
        r#"{"method":"session/update","params":{"sessionId":"other","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"elsewhere"}}}}"#,
        r#"{"method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"image","data":"x"}}}}"#,
        r#"{"method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":7}}}}"#,
        r#"{"method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"a","text":"dup"}}}}"#,
        r#"{"method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"hmm"}}}}"#,
        r#"{"method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"tool_call","toolCallId":"c","name":"run_command","rawInput":{"CommandLine":"ls"}}}}"#,
        r#"{"method":"other/thing","id":9,"params":{"sessionId":"s","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"no"}}}}"#,
        r#"["session/update",["s",["agent_message_chunk",["text","as arrays"]]]]"#,
        r#"{"method":"session/update","params":{"sessionId":"s","update":["agent_message_chunk",{"type":"text","text":"array"}]}}"#,
        r#"not json"#,
    ];
    let (mut by_line, mut by_value) = (Acp::default(), Acp::default());
    setup(&mut by_line, Mode::Auto, None);
    setup(&mut by_value, Mode::Auto, None);
    for line in lines {
        let from_value = serde_json::from_str::<Value>(line).map(|ev| by_value.parse(&ev)).unwrap_or_default();
        assert_eq!(by_line.parse_line(line), from_value, "{line}");
        assert_eq!(by_line.drain(), by_value.drain(), "{line}");
    }
    assert_eq!(by_line.parse_line(r#"{"id":5,"result":{"stopReason":"end_turn"}}"#), by_value.parse(&json!({"id":5,"result":{"stopReason":"end_turn"}})));
}
