//! Details sidebar application port.

use crate::domain::DetailsSidebar;

/// Port supplying the right Details sidebar snapshot.
pub trait DetailsSource: Send + Sync {
    /// Reads the current usage, worker and changed-file summary.
    fn load_details(&self) -> DetailsSidebar;
}
