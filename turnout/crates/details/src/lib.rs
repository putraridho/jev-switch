//! Turnout details and review-changes bounded context (`domain`, `application`, `infrastructure`, `interface`).

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;

pub use domain::{DetailsSidebar, ReviewChangesModel, UsageEntry};
pub use interface::{
    render_details_pane, render_details_pane_sized, render_provider_usage, render_review_changes_center,
    render_review_changes_side,
};
