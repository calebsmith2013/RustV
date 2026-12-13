// SPDX-License-Identifier: GPL-3.0-only
//! Terminal capability detection and ANSI foreground sequences. An application
//! chooses whether to emit them, even when output is redirected.
use owo_colors::{colors, Color, DynColors, OwoColorize};
use supports_color::Stream;

#[derive(Clone)]
pub struct Size {
    pub p_columns: u64,
    pub p_rows: u64,
}

pub async fn rv_size() -> Option<Size> {
    terminal_size::terminal_size().map(|(width, height)| Size {
        p_columns: u64::from(width.0),
        p_rows: u64::from(height.0),
    })
}

#[derive(Clone)]
pub struct Colors {
    pub p_basic: bool,
    pub p_palette: bool,
    pub p_truecolor: bool,
}

fn colors_for(stream: Stream) -> Colors {
    let level = supports_color::on(stream);
    Colors {
        p_basic: level.is_some_and(|c| c.has_basic),
        p_palette: level.is_some_and(|c| c.has_256),
        p_truecolor: level.is_some_and(|c| c.has_16m),
    }
}

pub async fn rv_stdout_colors() -> Colors {
    colors_for(Stream::Stdout)
}

pub async fn rv_stderr_colors() -> Colors {
    colors_for(Stream::Stderr)
}

pub async fn rv_foreground(name: String) -> Option<String> {
    let color = name.parse::<DynColors>().ok()?;
    // Owo exposes a Display wrapper for dynamic colors. Extract its prefix
    // using a marker which cannot occur in a foreground control sequence.
    let display = "|".color(color).to_string();
    display.split_once('|').map(|(prefix, _)| prefix.to_owned())
}

pub async fn rv_reset_foreground() -> String {
    colors::Default::ANSI_FG.to_owned()
}

pub async fn rv_rgb(red: u64, green: u64, blue: u64) -> Result<String, String> {
    if red.max(green).max(blue) > 255 {
        return Err("terminal color channels must be in 0..=255".into());
    }
    Ok(format!("\x1b[38;2;{red:03};{green:03};{blue:03}m"))
}
