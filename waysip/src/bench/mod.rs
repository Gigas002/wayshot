//! `--bench`: frame times while selecting, on stderr.

use std::io::{self, Write};

use libwaysip::SelectionType;

#[cfg(test)]
mod tests;

/// Writes the frame rate and frame times of `timestamps` (the compositor's, in ms) to
/// `out`. A drag's are trimmed at both ends, so starting and stopping don't count.
pub(crate) fn report(
    selection_type: SelectionType,
    timestamps: &[u32],
    out: &mut dyn Write,
) -> io::Result<()> {
    let [first, .., last] = timestamps else {
        return writeln!(out, "Bench err: no data");
    };
    let mut rel: Vec<u32> = timestamps
        .iter()
        .map(|&ts| ts.wrapping_sub(*first))
        .collect();
    let raw_duration = last.wrapping_sub(*first);

    let is_drag = matches!(
        selection_type,
        SelectionType::Area | SelectionType::DimensionsOrOutput
    );
    let trimmed_duration = if is_drag {
        let to_cut = (raw_duration % 1000) / 2;
        writeln!(out, "raw duration: {raw_duration}ms")?;
        writeln!(out, "trimming {to_cut}ms from each end")?;
        let cut_end_threshold = raw_duration.saturating_sub(to_cut);
        rel.retain(|&ts| ts >= to_cut && ts <= cut_end_threshold);
        let [new_first, .., new_last] = rel[..] else {
            return writeln!(out, "bench err: not enough frames after trim");
        };
        rel.iter_mut()
            .for_each(|ts| *ts = ts.saturating_sub(new_first));
        new_last.saturating_sub(new_first)
    } else {
        raw_duration
    };

    let frames = rel.len();
    let frametimes: Vec<u32> = rel.windows(2).map(|w| w[1].saturating_sub(w[0])).collect();
    let sum_ms: u64 = frametimes.iter().map(|&f| u64::from(f)).sum();
    let avg_ft = sum_ms as f64 / frametimes.len() as f64;
    let min_ft = frametimes.iter().min().copied().unwrap_or_default();
    let max_ft = frametimes.iter().max().copied().unwrap_or_default();
    let avg_fps = if trimmed_duration > 0 {
        frames as f64 / (f64::from(trimmed_duration) / 1000.0)
    } else {
        0.0
    };

    writeln!(out, "  avg fps       : {avg_fps:.1}")?;
    writeln!(out, "  avg frametime : {avg_ft:.2}ms")?;
    writeln!(out, "  min frametime : {min_ft}ms")?;
    writeln!(out, "  max frametime : {max_ft}ms")?;
    writeln!(out, "  latencies     : {frametimes:?}")
}
