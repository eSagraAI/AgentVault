use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

/// Assets embedded at compile time so the binary is fully self-contained.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "branding/agentvault-mark.png" => {
                include_bytes!("../../../assets/branding/agentvault-mark.png")
            }
            "branding/aurora-bg.png" => {
                include_bytes!("../../../assets/branding/aurora-bg.png")
            }
            "icons/activity.svg" => include_bytes!("../../../assets/icons/activity.svg"),
            "icons/alert.svg" => include_bytes!("../../../assets/icons/alert.svg"),
            "icons/arrow-left.svg" => include_bytes!("../../../assets/icons/arrow-left.svg"),
            "icons/card.svg" => include_bytes!("../../../assets/icons/card.svg"),
            "icons/check.svg" => include_bytes!("../../../assets/icons/check.svg"),
            "icons/chevron-right.svg" => {
                include_bytes!("../../../assets/icons/chevron-right.svg")
            }
            "icons/close.svg" => include_bytes!("../../../assets/icons/close.svg"),
            "icons/copy.svg" => include_bytes!("../../../assets/icons/copy.svg"),
            "icons/edit.svg" => include_bytes!("../../../assets/icons/edit.svg"),
            "icons/eye-off.svg" => include_bytes!("../../../assets/icons/eye-off.svg"),
            "icons/eye.svg" => include_bytes!("../../../assets/icons/eye.svg"),
            "icons/globe.svg" => include_bytes!("../../../assets/icons/globe.svg"),
            "icons/grid.svg" => include_bytes!("../../../assets/icons/grid.svg"),
            "icons/identity.svg" => include_bytes!("../../../assets/icons/identity.svg"),
            "icons/key.svg" => include_bytes!("../../../assets/icons/key.svg"),
            "icons/lock.svg" => include_bytes!("../../../assets/icons/lock.svg"),
            "icons/log-out.svg" => include_bytes!("../../../assets/icons/log-out.svg"),
            "icons/note.svg" => include_bytes!("../../../assets/icons/note.svg"),
            "icons/plus.svg" => include_bytes!("../../../assets/icons/plus.svg"),
            "icons/refresh.svg" => include_bytes!("../../../assets/icons/refresh.svg"),
            "icons/search.svg" => include_bytes!("../../../assets/icons/search.svg"),
            "icons/settings.svg" => include_bytes!("../../../assets/icons/settings.svg"),
            "icons/shield.svg" => include_bytes!("../../../assets/icons/shield.svg"),
            "icons/spark.svg" => include_bytes!("../../../assets/icons/spark.svg"),
            "icons/spinner.svg" => include_bytes!("../../../assets/icons/spinner.svg"),
            "icons/star.svg" => include_bytes!("../../../assets/icons/star.svg"),
            "icons/terminal.svg" => include_bytes!("../../../assets/icons/terminal.svg"),
            "icons/trash.svg" => include_bytes!("../../../assets/icons/trash.svg"),
            "icons/win-maximize.svg" => include_bytes!("../../../assets/icons/win-maximize.svg"),
            "icons/win-minimize.svg" => include_bytes!("../../../assets/icons/win-minimize.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
