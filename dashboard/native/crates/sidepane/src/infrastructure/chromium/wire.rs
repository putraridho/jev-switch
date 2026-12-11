//! The DevTools protocol's messages, as typed structs: the commands the page sends and the parts
//! of answers and events it reads. Nothing outside the browser adapter sees these.

use serde::{Deserialize, Serialize};

/// A command: `{"id", "method", "params"}`.
#[derive(Serialize)]
pub struct Call<'a, P: Serialize> {
    pub id: u64,
    pub method: &'a str,
    pub params: P,
}

/// A command with no parameters.
#[derive(Serialize)]
pub struct NoParams {}

/// `Page.navigate`.
#[derive(Serialize)]
pub struct Navigate<'a> {
    pub url: &'a str,
}

/// `Page.startScreencast`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screencast {
    pub format: &'static str,
    pub quality: u8,
    pub every_nth_frame: u32,
}

/// `Page.screencastFrameAck`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameAck {
    pub session_id: i64,
}

/// `Page.navigateToHistoryEntry`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub entry_id: i64,
}

/// `Input.dispatchMouseEvent`: a press, release or move with `button`, or a wheel with deltas.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mouse {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub x: f64,
    pub y: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub click_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta_x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta_y: Option<f64>,
}

/// `Input.dispatchKeyEvent`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Key<'a> {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub key: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub windows_virtual_key_code: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<&'a str>,
}

/// `Emulation.setDeviceMetricsOverride`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub width: u32,
    pub height: u32,
    pub device_scale_factor: f64,
    pub mobile: bool,
}

/// `Emulation.setTouchEmulationEnabled` and `Emulation.setEmitTouchEventsForMouse`.
#[derive(Serialize)]
pub struct Enabled {
    pub enabled: bool,
}

/// A message from the browser: an answer (`id`, `result`) or an event (`method`, `params`).
#[derive(Deserialize, Default)]
pub struct Incoming {
    pub id: Option<u64>,
    pub method: Option<String>,
    #[serde(default)]
    pub params: Params,
    #[serde(default)]
    pub result: Answer,
}

/// The fields of the events the page reads (each event fills its own).
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Params {
    /// `Page.screencastFrame`: the frame to ack, its base64 JPEG and its size.
    pub session_id: Option<i64>,
    pub data: Option<String>,
    pub metadata: Option<FrameMetadata>,
    /// `Page.frameNavigated`.
    pub frame: Option<NavigatedFrame>,
    /// `Page.navigatedWithinDocument`.
    pub url: Option<String>,
    /// `Runtime.consoleAPICalled`: "log", "error"…
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// `Log.entryAdded`.
    pub entry: Option<LogEntry>,
}

/// A screencast frame's size in CSS pixels.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameMetadata {
    pub device_width: f64,
    pub device_height: f64,
}

/// The frame a navigation landed in.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NavigatedFrame {
    /// Set for a frame inside the page; the page itself has none.
    pub parent_id: Option<String>,
    pub url: String,
    /// Set when the address didn't answer (the browser shows its error page instead).
    pub unreachable_url: Option<String>,
}

/// A browser log line.
#[derive(Deserialize)]
pub struct LogEntry {
    pub level: String,
}

/// The fields of the answers the page reads.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// `Page.navigate`: why the address didn't load.
    pub error_text: Option<String>,
    /// `Page.getNavigationHistory`.
    pub current_index: Option<i64>,
    #[serde(default)]
    pub entries: Vec<Entry>,
}

/// One step of the page's history.
#[derive(Deserialize)]
pub struct Entry {
    pub id: i64,
}

/// One of `/json/list`'s targets.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    #[serde(rename = "type")]
    pub kind: String,
    pub web_socket_debugger_url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_serialise_as_the_protocol_names_them() {
        let call = Call { id: 3, method: "Input.dispatchMouseEvent", params: Mouse { kind: "mouseWheel", x: 1.0, y: 2.0, button: None, click_count: None, delta_x: Some(0.0), delta_y: Some(-40.0) } };
        assert_eq!(serde_json::to_string(&call).unwrap(), r#"{"id":3,"method":"Input.dispatchMouseEvent","params":{"type":"mouseWheel","x":1.0,"y":2.0,"deltaX":0.0,"deltaY":-40.0}}"#);
        assert_eq!(serde_json::to_string(&Call { id: 1, method: "Page.enable", params: NoParams {} }).unwrap(), r#"{"id":1,"method":"Page.enable","params":{}}"#);
    }

    #[test]
    fn events_and_answers_read_their_fields() {
        let nav: Incoming = serde_json::from_str(r#"{"method":"Page.frameNavigated","params":{"frame":{"id":"F","url":"chrome-error://chromewebdata/","unreachableUrl":"http://localhost:5173/"},"type":"Navigation"}}"#).unwrap();
        assert_eq!(nav.params.frame.unwrap().unreachable_url.as_deref(), Some("http://localhost:5173/"));
        let answer: Incoming = serde_json::from_str(r#"{"id":7,"result":{"frameId":"F","errorText":"net::ERR_CONNECTION_REFUSED"}}"#).unwrap();
        assert_eq!((answer.id, answer.result.error_text.as_deref()), (Some(7), Some("net::ERR_CONNECTION_REFUSED")));
    }
}
