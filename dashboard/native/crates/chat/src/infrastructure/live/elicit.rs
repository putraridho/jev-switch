//! MCP questions and approvals: the service's wire types turned into Chat's domain values,
//! and a domain answer turned back into the service's reply.

use jev_chat_core::ipc::{
    ChatDecision, ChatElicitationAction, ChatElicitationField, ChatElicitationPrompt, ChatElicitationReply, ChatElicitationValue, ChatFieldKind,
    ChatPermissionPrompt, ChatPermissionReply,
};

use crate::application::ports::Decision;
use crate::domain::permission::{Call, Change, Waiting};
use crate::domain::question::{Field, Form, Kind, Question, Reply};
use crate::domain::transcript::Text;

fn field(wire: &ChatElicitationField) -> Field {
    let kind = match wire.kind {
        ChatFieldKind::Text => Kind::Text,
        ChatFieldKind::Choice => Kind::Choice(wire.choices.iter().map(|c| Text::from(c.as_str())).collect()),
        ChatFieldKind::Boolean => Kind::Boolean,
        ChatFieldKind::Integer => Kind::Integer,
        ChatFieldKind::Number => Kind::Number,
    };
    Field {
        name: wire.name.as_str().into(),
        title: wire.title.as_str().into(),
        description: wire.description.as_str().into(),
        required: wire.required,
        kind,
        default: wire.default.as_str().into(),
    }
}

/// The question a server's prompt asks.
pub fn question(prompt: &ChatElicitationPrompt) -> Question {
    let form = match (&prompt.unsupported, &prompt.url) {
        (Some(why), _) => Form::Unsupported(why.as_str().into()),
        (None, Some(url)) => Form::Link(url.as_str().into()),
        (None, None) => Form::Fields(prompt.fields.iter().map(field).collect()),
    };
    Question { request_id: prompt.request_id.as_str().into(), server: prompt.server.as_str().into(), message: prompt.message.as_str().into(), form }
}

/// The service's reply to `question` for `reply`.
pub fn reply(question: &Question, reply: Reply) -> ChatElicitationReply {
    let (action, values) = match reply {
        Reply::Send(values) => (
            ChatElicitationAction::Accept,
            values.into_iter().map(|(name, value)| ChatElicitationValue { name: name.to_string(), value }).collect(),
        ),
        Reply::Decline => (ChatElicitationAction::Decline, Vec::new()),
        Reply::Cancel => (ChatElicitationAction::Cancel, Vec::new()),
    };
    ChatElicitationReply { request_id: question.request_id.to_string(), action, values }
}

/// The tools that run a shell command.
const SHELL: [&str; 6] = ["bash", "shell", "exec_command", "run_shell_command", "local_shell", "run_command"];

/// The tool call a permission prompt asks about.
pub fn waiting(prompt: &ChatPermissionPrompt) -> Waiting {
    let lines = |lines: &[String]| lines.iter().map(|l| Text::from(l.as_str())).collect();
    let call = match &prompt.edit {
        Some(edit) => Call::Edit(Change { path: edit.path.as_str().into(), removed: lines(&edit.removed), added: lines(&edit.added) }),
        None if SHELL.iter().any(|name| prompt.tool.eq_ignore_ascii_case(name)) => Call::Command(prompt.summary.as_str().into()),
        None => Call::Tool { name: prompt.tool.as_str().into(), summary: prompt.summary.as_str().into() },
    };
    Waiting {
        request_id: prompt.request_id.as_str().into(),
        call,
        always: prompt.can_always.then(|| prompt.always_label.as_deref().map(Text::from)).flatten(),
        outside: prompt.blocked_path.as_deref().map(Text::from),
    }
}

/// The service's reply to the prompt `request_id` for `decision`.
pub fn permission_reply(request_id: &str, decision: Decision) -> ChatPermissionReply {
    let decision = match decision {
        Decision::AllowOnce => ChatDecision::Allow,
        Decision::AlwaysAllow => ChatDecision::AllowAlways,
        Decision::Deny => ChatDecision::Deny,
    };
    ChatPermissionReply { request_id: request_id.to_owned(), decision }
}

#[cfg(test)]
mod tests {
    use jev_chat_core::ipc::ChatEdit;

    use super::*;

    fn prompt(fields: Vec<ChatElicitationField>, url: Option<&str>, unsupported: Option<&str>) -> ChatElicitationPrompt {
        ChatElicitationPrompt {
            request_id: "elicit_1".into(),
            server: "linear".into(),
            message: "Which team?".into(),
            fields,
            url: url.map(Into::into),
            unsupported: unsupported.map(Into::into),
        }
    }

    fn wire_field(kind: ChatFieldKind, choices: &[&str]) -> ChatElicitationField {
        ChatElicitationField {
            name: "team".into(),
            title: "Team".into(),
            description: "".into(),
            required: true,
            kind,
            choices: choices.iter().map(|c| (*c).to_owned()).collect(),
            default: "Flashboard".into(),
        }
    }

    #[test]
    fn a_form_a_link_and_an_unshowable_question_map_to_their_forms() {
        let form = question(&prompt(vec![wire_field(ChatFieldKind::Choice, &["Flashboard", "Gateway"])], None, None));
        assert_eq!(form.fields().len(), 1);
        assert_eq!(form.fields()[0].kind, Kind::Choice(vec!["Flashboard".into(), "Gateway".into()]));
        assert!(form.fields()[0].required);
        assert_eq!(question(&prompt(Vec::new(), Some("https://x.example"), None)).form, Form::Link("https://x.example".into()));
        // A question that can't be shown is only declined, whatever else it carries.
        let no = question(&prompt(vec![wire_field(ChatFieldKind::Text, &[])], Some("https://x.example"), Some("needs a browser")));
        assert_eq!(no.form, Form::Unsupported("needs a browser".into()));
        assert!(!no.answerable());
    }

    #[test]
    fn each_answer_goes_back_under_the_questions_id() {
        let q = question(&prompt(vec![wire_field(ChatFieldKind::Text, &[])], None, None));
        let sent = reply(&q, Reply::Send(vec![("team".into(), "Gateway".into())]));
        assert_eq!(sent.request_id, "elicit_1");
        assert_eq!(sent.action, ChatElicitationAction::Accept);
        assert_eq!(sent.values, vec![ChatElicitationValue { name: "team".into(), value: "Gateway".into() }]);
        assert_eq!(reply(&q, Reply::Decline).action, ChatElicitationAction::Decline);
        assert!(reply(&q, Reply::Cancel).values.is_empty());
    }

    #[test]
    fn a_permission_prompt_becomes_a_command_an_edit_or_a_tool() {
        let base = ChatPermissionPrompt {
            request_id: "perm_1".into(),
            tool: "Bash".into(),
            summary: "cargo test --quiet".into(),
            blocked_path: None,
            can_always: true,
            always_label: Some("cargo test".into()),
            edit: None,
        };
        let command = waiting(&base);
        assert_eq!(command.call, Call::Command("cargo test --quiet".into()));
        assert_eq!(command.always.as_deref(), Some("cargo test"));
        let edit = waiting(&ChatPermissionPrompt {
            tool: "Edit".into(),
            edit: Some(ChatEdit { path: "a.rs".into(), removed: vec!["x".into()], added: vec!["y".into()] }),
            ..base.clone()
        });
        assert!(matches!(edit.call, Call::Edit(Change { ref path, .. }) if &**path == "a.rs"));
        let outside = waiting(&ChatPermissionPrompt { tool: "Read".into(), blocked_path: Some("/etc/ssh/sshd_config".into()), can_always: false, ..base });
        assert!(matches!(outside.call, Call::Tool { .. }));
        assert_eq!(outside.outside.as_deref(), Some("/etc/ssh/sshd_config"));
        assert_eq!(outside.always, None);
    }

    #[test]
    fn a_decision_is_the_services_word() {
        assert_eq!(permission_reply("p", Decision::AlwaysAllow).decision, ChatDecision::AllowAlways);
        assert_eq!(permission_reply("p", Decision::Deny).decision, ChatDecision::Deny);
    }
}
