//! A question an MCP server asks you through the agent (an elicitation): the form it wants
//! filled in, a link it wants opened, or a question this app cannot show. Pure: the words of
//! every check live here, so the card only draws them.
//!
//! Permission rules and Auto mode never answer a question; only you do. A form's values are
//! text as typed (`true`/`false` for a switch), checked against their field before they go.

use super::transcript::Text;

/// What a server asks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Question {
    /// The request's identity, echoed in the answer.
    pub request_id: Text,
    /// The MCP server that asks ("linear").
    pub server: Text,
    /// What it asks, in its own words.
    pub message: Text,
    /// How it wants an answer.
    pub form: Form,
}

/// How a question is answered.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Form {
    /// Fields to fill in; none for a plain yes or no.
    Fields(Vec<Field>),
    /// A link to open, then confirm it was opened.
    Link(Text),
    /// A question that can't be shown here; it can only be declined. The reason is the
    /// server's.
    Unsupported(Text),
}

/// What kind of value a field takes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Free text.
    Text,
    /// One of these.
    Choice(Vec<Text>),
    /// On or off.
    Boolean,
    /// A whole number.
    Integer,
    /// Any number.
    Number,
}

/// One field of a form.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Field {
    /// The key the answer is sent under.
    pub name: Text,
    /// Its label.
    pub title: Text,
    /// Help under the label; empty when none.
    pub description: Text,
    /// Whether the question can't be sent without it.
    pub required: bool,
    /// What it takes.
    pub kind: Kind,
    /// The server's default, as text; empty when none.
    pub default: Text,
}

/// Why a value does not fit its field.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Invalid {
    /// A required field is empty.
    Missing,
    /// Not a whole number.
    NotInteger,
    /// Not a number.
    NotNumber,
    /// Not one of the choices.
    NotAChoice,
}

impl Field {
    /// The label: "Team (required)" or "Priority".
    pub fn caption(&self) -> String {
        let title = if self.title.trim().is_empty() { &self.name } else { &self.title };
        if self.required {
            format!("{title} (required)")
        } else {
            title.to_string()
        }
    }

    /// The value the field starts with: the server's default, and "false" for a switch with
    /// none.
    pub fn initial(&self) -> String {
        match (&self.kind, self.default.as_ref()) {
            (Kind::Boolean, "true") => "true".to_owned(),
            (Kind::Boolean, _) => "false".to_owned(),
            (_, default) => default.to_owned(),
        }
    }

    /// Whether `value` fits: empty is fine unless required, then it must read as the kind.
    pub fn check(&self, value: &str) -> Result<(), Invalid> {
        let value = value.trim();
        if value.is_empty() {
            return if self.required && self.kind != Kind::Boolean { Err(Invalid::Missing) } else { Ok(()) };
        }
        match &self.kind {
            Kind::Text | Kind::Boolean => Ok(()),
            Kind::Integer => value.parse::<i64>().map(|_| ()).map_err(|_| Invalid::NotInteger),
            Kind::Number => value.parse::<f64>().ok().filter(|n| n.is_finite()).map(|_| ()).ok_or(Invalid::NotNumber),
            Kind::Choice(choices) => choices.iter().any(|c| **c == *value).then_some(()).ok_or(Invalid::NotAChoice),
        }
    }

    /// The sentence for a value that does not fit: "Team is required", "Count must be a
    /// whole number".
    pub fn complaint(&self, invalid: &Invalid) -> String {
        let title = if self.title.trim().is_empty() { &self.name } else { &self.title };
        match invalid {
            Invalid::Missing => format!("{title} is required"),
            Invalid::NotInteger => format!("{title} must be a whole number"),
            Invalid::NotNumber => format!("{title} must be a number"),
            Invalid::NotAChoice => format!("{title} must be one of the choices"),
        }
    }
}

impl Question {
    /// The fields of a form; none for a link or a question that can't be shown.
    pub fn fields(&self) -> &[Field] {
        match &self.form {
            Form::Fields(fields) => fields,
            Form::Link(_) | Form::Unsupported(_) => &[],
        }
    }

    /// Whether Send can go: a form is complete, a link can be confirmed, and a question that
    /// can't be shown can only be declined.
    pub fn answerable(&self) -> bool {
        !matches!(self.form, Form::Unsupported(_))
    }

    /// The first value (in field order) that does not fit its field, as the sentence the card
    /// shows. `values` pairs with [`Question::fields`] by position.
    pub fn first_complaint(&self, values: &[String]) -> Option<String> {
        self.fields().iter().zip(values).find_map(|(field, value)| field.check(value).err().map(|invalid| field.complaint(&invalid)))
    }

    /// The label of the main button: "Send answer", or "I opened it" for a link.
    pub fn send_label(&self) -> &'static str {
        match self.form {
            Form::Link(_) => "I opened it",
            _ => "Send answer",
        }
    }

    /// The answer to put on the wire: each field's name with its trimmed value, in field
    /// order. `values` pairs with [`Question::fields`] by position.
    pub fn answer(&self, values: &[String]) -> Vec<(Text, String)> {
        self.fields().iter().zip(values).map(|(field, value)| (field.name.clone(), value.trim().to_owned())).collect()
    }
}

/// How you answered.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reply {
    /// Send the form (or confirm the link was opened): each field's name and value.
    Send(Vec<(Text, String)>),
    /// Tell the server no.
    Decline,
    /// Put the question away without answering.
    Cancel,
}

/// Why an answer did not go.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// The service would not take it: a value did not fit, or the question is no longer
    /// waiting.
    Rejected,
}

/// The line under the card after a refusal.
pub const REJECTED: &str = "That answer didn't go through. Check the fields and send it again, or decline.";

#[cfg(test)]
mod tests {
    use super::*;

    fn field(name: &str, required: bool, kind: Kind, default: &str) -> Field {
        Field { name: name.into(), title: name.to_uppercase().into(), description: "".into(), required, kind, default: default.into() }
    }

    fn form(fields: Vec<Field>) -> Question {
        Question { request_id: "q1".into(), server: "linear".into(), message: "Which team?".into(), form: Form::Fields(fields) }
    }

    #[test]
    fn a_required_field_must_be_filled_and_say_so() {
        let team = field("team", true, Kind::Text, "");
        assert_eq!(team.check("  "), Err(Invalid::Missing));
        assert_eq!(team.check("Flashboard"), Ok(()));
        assert_eq!(team.caption(), "TEAM (required)");
        assert_eq!(team.complaint(&Invalid::Missing), "TEAM is required");
        assert_eq!(field("note", false, Kind::Text, "").check(""), Ok(()));
    }

    #[test]
    fn numbers_choices_and_switches_are_checked_against_their_kind() {
        let count = field("count", false, Kind::Integer, "");
        assert_eq!(count.check("12"), Ok(()));
        assert_eq!(count.check("1.5"), Err(Invalid::NotInteger));
        let ratio = field("ratio", true, Kind::Number, "");
        assert_eq!(ratio.check("0.25"), Ok(()));
        assert_eq!(ratio.check("NaN"), Err(Invalid::NotNumber));
        assert_eq!(ratio.check("abc"), Err(Invalid::NotNumber));
        let priority = field("priority", true, Kind::Choice(vec!["High".into(), "Low".into()]), "");
        assert_eq!(priority.check("High"), Ok(()));
        assert_eq!(priority.check("Urgent"), Err(Invalid::NotAChoice));
        // A switch is never empty: off is an answer.
        assert_eq!(field("ok", true, Kind::Boolean, "").check(""), Ok(()));
    }

    #[test]
    fn fields_start_from_the_servers_default_and_switches_start_off() {
        assert_eq!(field("a", false, Kind::Text, "x").initial(), "x");
        assert_eq!(field("b", false, Kind::Boolean, "").initial(), "false");
        assert_eq!(field("b", false, Kind::Boolean, "true").initial(), "true");
    }

    #[test]
    fn the_first_misfit_in_field_order_is_the_complaint() {
        let q = form(vec![field("team", true, Kind::Text, ""), field("count", false, Kind::Integer, "")]);
        assert_eq!(q.first_complaint(&["".into(), "x".into()]).as_deref(), Some("TEAM is required"));
        assert_eq!(q.first_complaint(&["a".into(), "x".into()]).as_deref(), Some("COUNT must be a whole number"));
        assert_eq!(q.first_complaint(&["a".into(), "3".into()]), None);
        let answer = q.answer(&[" a ".into(), "3".into()]);
        assert_eq!(answer, vec![("team".into(), "a".to_owned()), ("count".into(), "3".to_owned())]);
    }

    #[test]
    fn a_link_is_confirmed_and_an_unshowable_question_only_declined() {
        let link = Question { form: Form::Link("https://x.example".into()), ..form(Vec::new()) };
        assert!(link.answerable());
        assert_eq!(link.send_label(), "I opened it");
        let no = Question { form: Form::Unsupported("needs a browser".into()), ..form(Vec::new()) };
        assert!(!no.answerable());
        assert_eq!(form(Vec::new()).send_label(), "Send answer");
    }
}
