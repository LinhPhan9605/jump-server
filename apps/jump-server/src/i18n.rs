//! Bilingual localization helper (Vietnamese / English) for JumpServer Desktop GUI.

use jump_core::AppLanguage;

/// Returns the Vietnamese or English string literal based on the active `AppLanguage`.
#[inline]
pub const fn tr<'a>(lang: AppLanguage, vi: &'a str, en: &'a str) -> &'a str {
    match lang {
        AppLanguage::Vi => vi,
        AppLanguage::En => en,
    }
}
