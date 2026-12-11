//! The port Settings › Phone uses: the phone server's state, pairing and the paired phones.
//! The switch and the network are ordinary settings, saved through the usage service.

use crate::domain::phone::PhoneStatus;

/// Pairing phones and listing them.
pub trait Phones {
    /// Where things stand now.
    fn status(&self) -> PhoneStatus;
    /// A number that moves whenever [`Self::status`] would answer differently (but for the
    /// countdown, which the page redraws on its own).
    fn generation(&self) -> u64;
    /// Shows a new pairing offer, replacing any open one.
    fn pair(&self);
    /// Takes the offer off screen.
    fn done(&self);
    /// Unpairs a phone: it can't answer from then on.
    fn remove(&self, id: u64);
}
