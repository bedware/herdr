use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the host cursor color currently carries a pane's OSC 12 color,
/// so terminal restore knows to put the host default back.
static HOST_CURSOR_COLOR_OVERRIDDEN: AtomicBool = AtomicBool::new(false);

const BELL_CHUNK: [u8; 64] = [b'\x07'; 64];

pub(crate) fn write_terminal_bells<W: Write>(writer: &mut W, count: u16) -> io::Result<()> {
    let full_chunks = usize::from(count) / BELL_CHUNK.len();
    let remainder = usize::from(count) % BELL_CHUNK.len();
    for _ in 0..full_chunks {
        writer.write_all(&BELL_CHUNK)?;
    }
    writer.write_all(&BELL_CHUNK[..remainder])?;
    writer.flush()
}

/// Sets the host cursor color (OSC 12) or restores the host default (OSC 112).
pub(crate) fn write_cursor_color<W: Write>(
    writer: &mut W,
    color: Option<crate::terminal_theme::RgbColor>,
) -> io::Result<()> {
    match color {
        Some(color) => write!(
            writer,
            "\x1b]12;#{:02x}{:02x}{:02x}\x07",
            color.r, color.g, color.b
        )?,
        None => writer.write_all(b"\x1b]112\x07")?,
    }
    HOST_CURSOR_COLOR_OVERRIDDEN.store(color.is_some(), Ordering::Release);
    writer.flush()
}

/// Restores the host default cursor color if a pane color is still applied.
pub(crate) fn reset_cursor_color_override<W: Write>(writer: &mut W) -> io::Result<()> {
    if HOST_CURSOR_COLOR_OVERRIDDEN.swap(false, Ordering::AcqRel) {
        writer.write_all(b"\x1b]112\x07")?;
        writer.flush()?;
    }
    Ok(())
}

pub(crate) fn write_window_title<W: Write>(writer: &mut W, title: Option<&str>) -> io::Result<()> {
    let title = title.unwrap_or("herdr");
    let safe_title = title
        .chars()
        .filter(|ch| !matches!(*ch, '\u{1b}' | '\u{7}' | '\u{9c}'))
        .collect::<String>();
    write!(writer, "\x1b]0;{safe_title}\x07")?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_exact_terminal_bell_count() {
        let mut output = Vec::new();

        write_terminal_bells(&mut output, 130).unwrap();

        assert_eq!(output, vec![b'\x07'; 130]);
    }

    #[test]
    fn cursor_color_sets_and_restores_host_default() {
        let color = crate::terminal_theme::RgbColor {
            r: 0x3c,
            g: 0x38,
            b: 0x36,
        };
        let mut output = Vec::new();
        write_cursor_color(&mut output, Some(color)).unwrap();
        assert_eq!(output, b"\x1b]12;#3c3836\x07");

        output.clear();
        reset_cursor_color_override(&mut output).unwrap();
        assert_eq!(output, b"\x1b]112\x07");
        output.clear();
        reset_cursor_color_override(&mut output).unwrap();
        assert!(output.is_empty(), "nothing left to restore");

        write_cursor_color(&mut output, None).unwrap();
        assert_eq!(output, b"\x1b]112\x07");
    }

    #[test]
    fn window_title_strips_terminators_and_defaults_to_herdr() {
        let mut output = Vec::new();
        write_window_title(&mut output, Some("herdr\x1b api\u{7}\u{9c}")).unwrap();
        assert_eq!(output, b"\x1b]0;herdr api\x07");

        output.clear();
        write_window_title(&mut output, None).unwrap();
        assert_eq!(output, b"\x1b]0;herdr\x07");
    }
}
