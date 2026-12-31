//! Outline icons on a 24 x 24 grid, from Lucide (ISC licence, see ../bar/assets/LUCIDE.txt).
pub const TRASH: &str = "M10 11v6 M14 11v6 M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6 M3 6h18 M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2";
pub const ALERT: &str = "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z M12 8v4 M12 15.9v.2";
// The shared controls look for theirs here.
pub use crate::lucide::{CHECK, CHEVRON_LEFT, CHEVRON_RIGHT};
