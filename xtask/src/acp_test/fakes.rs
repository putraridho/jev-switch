//! The fake model CLIs and the fake Jev server the acp-test needs: a minimal private port of
//! `scripts/pty_ux/fakes.py`, to be replaced by `crate::pty_ux`'s fakes when the two are integrated.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use serde_json::{json, Map, Value};

/// What the fake claude answers a plain turn with.
pub const ANSWER: &str = "FAKE ANSWER hello";

const FAKE_CLAUDE: &str = r##"#!/bin/sh
# Fake `claude`: `auth status` for the availability probe, stream-json for a turn.
# With `--input-format stream-json` (what jev-code's session uses) it speaks the host
# control protocol: the prompt is ONE JSON line on stdin, a tool that needs approval is a
# `control_request` on stdout and the answer is a `control_response` line on stdin.
# Without it the prompt is plain text until EOF, as in `claude -p`.
if [ "$1" = "auth" ]; then
  echo '{"loggedIn": true, "planTier": "pro"}'
  exit 0
fi
host=0
for arg in "$@"; do
  [ "$arg" = "--input-format" ] && host=1
done
if [ $host = 1 ]; then
  IFS= read -r prompt
  last=$(printf '%s' "$prompt" | sed 's/.*\\n//')
else
  prompt=$(cat)
  last=$(printf '%s' "$prompt" | tail -n 1)
fi
echo $$ > "$FAKE_PIDS/cli.pid"
printf '%s\n' "$@" > "$FAKE_PIDS/args.txt"
printf '%s' "$prompt" > "$FAKE_PIDS/prompt.txt"
answer="FAKE ANSWER hello"
emit() { printf '%s\n' "$1"; }
emit '{"type":"system","subtype":"init","session_id":"sess-1"}'
case "$last" in
  *approve*)
    emit '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t9","name":"Bash","input":{"command":"cargo test --quiet"}}]}}'
    if [ $host = 1 ] && grep -q 'cargo test:\*' .claude/settings.local.json 2>/dev/null; then
      answer="FAKE ALLOWED by rule"
    elif [ $host = 1 ]; then
      emit '{"type":"control_request","request_id":"req-1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"cargo test --quiet"}}}'
      IFS= read -r reply
      printf '%s\n' "$reply" > "$FAKE_PIDS/reply.json"
      case "$reply" in
        *'"behavior":"allow"'*) answer="FAKE ALLOWED" ;;
        *) answer="FAKE DENIED" ;;
      esac
    else
      emit '{"type":"system","subtype":"permission_denied","tool_name":"Bash"}'
      answer="FAKE DENIED headless"
    fi
    ;;
  *slow*)
    emit '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"a.txt"}}]}}'
    sleep 1.5
    emit '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t2","name":"Bash","input":{"command":"cargo test"}}]}}'
    sleep 1.5
    ;;
  *)
    emit '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"a.txt"}}]}}'
    emit '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"1\thello"}]}}'
    sleep 0.2
    ;;
esac
case "$last" in
  *editfail*)
    emit '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t4","name":"Write","input":{"file_path":"partial.txt"}}]}}'
    echo half > partial.txt
    emit '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t4","content":"written"}]}}'
    emit '{"type":"result","subtype":"error","is_error":true,"result":"segmentation fault"}'
    exit 0
    ;;
  *fail*)
    emit '{"type":"result","subtype":"error","is_error":true,"result":"segmentation fault"}'
    exit 0
    ;;
  *edit*)
    emit '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t3","name":"Write","input":{"file_path":"new.txt"}}]}}'
    echo hi > new.txt ;;
esac
emit "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"$answer\"}]}}"
emit "{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"$answer\",\"session_id\":\"sess-1\",\"usage\":{\"input_tokens\":10,\"cache_read_input_tokens\":5,\"cache_creation_input_tokens\":0,\"output_tokens\":3}}"
"##;

const FAKE_CODEX: &str = r##"#!/bin/sh
if [ "$1" = "login" ]; then
  echo "Logged in using ChatGPT"
  exit 0
fi
[ "$1" = "app-server" ] || exit 0
args="$FAKE_PIDS/codex-args.txt"
printf '%s\n' "$@" > "$args"
model=""
while IFS= read -r line; do
  case "$line" in
    *'"method":"initialize"'*)
      printf '%s\n' '{"id":1,"result":{"userAgent":"fake-codex"}}' ;;
    *'"method":"thread/start"'*|*'"method":"thread/resume"'*)
      case "$line" in *'"method":"thread/resume"'*) echo resume >> "$args" ;; esac
      model=$(printf '%s' "$line" | sed -n 's/.*"model":"\([^"]*\)".*/\1/p')
      printf '%s\n%s\n' "-m" "$model" >> "$args"
      printf '%s\n' '{"id":2,"result":{"thread":{"id":"thread-1"}}}' ;;
    *'"method":"turn/start"'*)
      prompt=$(printf '%s' "$line" | sed -n 's/.*"text":"\(.*\)","text_elements".*/\1/p')
      printf '%s' "$prompt" > "$FAKE_PIDS/codex-prompt.txt"
      text="FAKE CODEX ANSWER"
      printf '%s\n' '{"id":3,"result":{"turn":{"id":"turn-1","items":[],"status":"inProgress"}}}'
      printf '%s\n' "{\"method\":\"item/completed\",\"params\":{\"threadId\":\"thread-1\",\"item\":{\"id\":\"i1\",\"type\":\"agentMessage\",\"text\":\"$text\"}}}"
      printf '%s\n' '{"method":"thread/tokenUsage/updated","params":{"threadId":"thread-1","tokenUsage":{"total":{"inputTokens":10,"cachedInputTokens":0,"outputTokens":3},"last":{"inputTokens":10,"cachedInputTokens":0,"outputTokens":3}}}}'
      printf '%s\n' '{"method":"turn/completed","params":{"threadId":"thread-1","turn":{"id":"turn-1","items":[],"status":"completed"}}}' ;;
  esac
done
"##;

fn write_executable(path: &Path, body: &str) -> std::io::Result<PathBuf> {
    std::fs::write(path, body)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(path.to_path_buf())
}

/// Write the fake `claude` into `dir` and return its path.
pub fn write_claude(dir: &Path) -> std::io::Result<PathBuf> {
    write_executable(&dir.join("claude"), FAKE_CLAUDE)
}

/// Write the fake `codex` (a logged-in app-server that answers every turn) into `dir`.
pub fn write_codex(dir: &Path) -> std::io::Result<PathBuf> {
    write_executable(&dir.join("codex"), FAKE_CODEX)
}

/// The fake Jev server: answers every choice question with `explain` and every yes/no with 0.1.
/// It stops when dropped.
pub struct FakeJev {
    /// The URL jev-code is pointed at (`JEV_TYPESAFE_URL`).
    pub url: String,
    stop: Arc<AtomicBool>,
    addr: SocketAddr,
    thread: Option<JoinHandle<()>>,
}

/// The answers to a request body: choices with `explain`, yes/no questions with 0.1.
fn answers(request: &Value) -> Value {
    let mut out = Map::new();
    if let Some(questions) = request.get("questions").and_then(Value::as_object) {
        for (key, question) in questions {
            let answer = if question.get("type").and_then(Value::as_str) == Some("choice") {
                json!({"choice": "explain", "confidence": 0.9, "probabilities": {"explain": 0.9}})
            } else {
                json!({"noul": 0.1})
            };
            out.insert(key.clone(), answer);
        }
    }
    json!({ "answers": out })
}

fn serve(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
    let size = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
    while buf.len() < header_end + size {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let request: Value = serde_json::from_slice(&buf[header_end..]).unwrap_or(json!({}));
    let body = answers(&request).to_string();
    write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len())?;
    stream.flush()
}

/// Start the fake Jev on a free local port.
pub fn start_jev() -> std::io::Result<FakeJev> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let addr = listener.local_addr()?;
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let thread = std::thread::spawn(move || {
        for stream in listener.incoming() {
            if flag.load(Ordering::SeqCst) {
                break;
            }
            if let Ok(stream) = stream {
                std::thread::spawn(move || {
                    let _ = serve(stream);
                });
            }
        }
    });
    Ok(FakeJev { url: format!("http://127.0.0.1:{}/v1/systemone", addr.port()), stop, addr, thread: Some(thread) })
}

impl Drop for FakeJev {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.addr);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
