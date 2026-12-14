//! Sessions application port.

use crate::domain::SessionsSidebar;

/// Port supplying the left Sessions sidebar state.
pub trait SessionsSource: Send + Sync {
    /// Reads the current sessions rail snapshot.
    fn load_sidebar(&self) -> SessionsSidebar;
}
