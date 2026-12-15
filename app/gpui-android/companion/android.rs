//! Field semantics in the Android GPUI revision (which predates Apple AutoFill).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TextContentType {
    Unspecified,
    Username,
    Password,
}
impl TextContentType {
    pub fn is_secure(self) -> bool { self == Self::Password }
}
