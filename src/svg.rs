use std::fmt::Write as _;

use crate::stats::{StackedTimeSeries, TimeSeries};

const PALETTE: &[&str] = &[
    "#2563eb", // blue
    "#ea580c", // orange
    "#16a34a", // green
    "#9333ea", // purple
    "#e11d48", // rose
    "#0891b2", // cyan
    "#ca8a04", // amber
    "#4f46e5", // indigo
    "#0d9488", // teal
    "#db2777", // pink
    "#65a30d", // lime
    "#c2410c", // rust
];

const OTHER_COLOR: &str = "#94a3b8";

const FONT_FAMILY: &str =
    "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif";

pub fn render_bar_chart(
    series: &TimeSeries,
    title: &str,
    subtitle: &str,
    y_label: &str,
    bar_color: &str,
) -> String {
    let width = 1120.0_f64;
    let height = 430.0_f64;
    let pad_left = 78.0_f64;
    let pad_right = 28.0_f64;
    let pad_top = 74.0_f64;
    let pad_bottom = 58.0_f64;
    let plot_w = width - pad_left - pad_right;
    let plot_h = height - pad_top - pad_bottom;

    let mut svg = String::with_capacity(8192);
    write_svg_header(&mut svg, width, height, title, subtitle);

    if series.labels.is_empty() {
        write_empty_state(&mut svg, pad_left, pad_top, plot_w, plot_h);
        svg.push_str("</svg>\n");
        return svg;
    }

    let max_val = series.values.iter().copied().max().unwrap_or(0);
    let (y_max, ticks) = nice_ticks(max_val, 5);

    write_y_axis(
        &mut svg, pad_left, pad_top, plot_w, plot_h, y_max, &ticks, y_label,
    );

    let n = series.values.len();
    let step = plot_w / (n as f64);
    let gap = if step >= 14.0 {
        (step * 0.22).min(18.0)
    } else if step >= 5.0 {
        step * 0.18
    } else if step >= 2.2 {
        0.6
    } else {
        0.0
    };
    let bar_w = (step - gap).max(1.0);
    let rx = if bar_w >= 8.0 {
        3.0
    } else if bar_w >= 4.0 {
        1.5
    } else {
        0.0
    };

    let show_bar_values = n <= 16;

    for (i, (&val, label)) in series.values.iter().zip(series.labels.iter()).enumerate() {
        if val == 0 {
            continue;
        }
        let x = pad_left + (i as f64) * step + (step - bar_w) / 2.0;
        let h = ((val as f64) / (y_max as f64)) * plot_h;
        let h = h.max(1.0);
        let y = pad_top + plot_h - h;

        let _ = writeln!(
            svg,
            r##"  <rect x="{x:.2}" y="{y:.2}" width="{bar_w:.2}" height="{h:.2}" rx="{rx:.1}" fill="{bar_color}"><title>{}: {}</title></rect>"##,
            escape_xml(label),
            format_commas(val)
        );

        if show_bar_values {
            let cx = x + bar_w / 2.0;
            let ty = (y - 6.0).max(pad_top + 10.0);
            let _ = writeln!(
                svg,
                r##"  <text x="{cx:.2}" y="{ty:.2}" text-anchor="middle" font-size="11" font-weight="600" fill="#334155">{}</text>"##,
                format_compact(val)
            );
        }
    }

    write_x_axis(&mut svg, pad_left, pad_top + plot_h, plot_w, &series.labels);

    svg.push_str("</svg>\n");
    svg
}

pub fn render_stacked_bar_chart(
    stacked: &StackedTimeSeries,
    title: &str,
    subtitle: &str,
    y_label: &str,
) -> String {
    let width = 1120.0_f64;
    let legend_rows = ((stacked.categories.len() as f64) / 5.0).ceil().max(1.0);
    let legend_h = legend_rows * 24.0 + 18.0;
    let height = 430.0 + legend_h;
    let pad_left = 78.0_f64;
    let pad_right = 28.0_f64;
    let pad_top = 74.0_f64;
    let pad_bottom = 52.0 + legend_h;
    let plot_w = width - pad_left - pad_right;
    let plot_h = height - pad_top - pad_bottom;

    let mut svg = String::with_capacity(16384);
    write_svg_header(&mut svg, width, height, title, subtitle);

    if stacked.labels.is_empty() || stacked.categories.is_empty() {
        write_empty_state(&mut svg, pad_left, pad_top, plot_w, plot_h);
        svg.push_str("</svg>\n");
        return svg;
    }

    let n = stacked.labels.len();
    let mut totals = vec![0u64; n];
    let mut cat_totals = vec![0u64; stacked.categories.len()];
    for (ci, row) in stacked.series.iter().enumerate() {
        for (bi, &v) in row.iter().enumerate() {
            totals[bi] += v;
            cat_totals[ci] += v;
        }
    }
    let grand_total: u64 = cat_totals.iter().sum();

    let max_val = totals.iter().copied().max().unwrap_or(0);
    let (y_max, ticks) = nice_ticks(max_val, 5);

    write_y_axis(
        &mut svg, pad_left, pad_top, plot_w, plot_h, y_max, &ticks, y_label,
    );

    let step = plot_w / (n as f64);
    let gap = if step >= 14.0 {
        (step * 0.22).min(18.0)
    } else if step >= 5.0 {
        step * 0.18
    } else if step >= 2.2 {
        0.6
    } else {
        0.0
    };
    let bar_w = (step - gap).max(1.0);

    for bi in 0..n {
        if totals[bi] == 0 {
            continue;
        }
        let x = pad_left + (bi as f64) * step + (step - bar_w) / 2.0;
        let mut cum = 0u64;
        let label = &stacked.labels[bi];

        for (ci, cat) in stacked.categories.iter().enumerate() {
            let v = stacked.series[ci][bi];
            if v == 0 {
                continue;
            }
            let y_bottom = pad_top + plot_h - ((cum as f64) / (y_max as f64)) * plot_h;
            cum += v;
            let y_top = pad_top + plot_h - ((cum as f64) / (y_max as f64)) * plot_h;
            let seg_h = (y_bottom - y_top).max(0.8);
            let color = category_color(cat, ci);

            let _ = writeln!(
                svg,
                r##"  <rect x="{x:.2}" y="{y_top:.2}" width="{bar_w:.2}" height="{seg_h:.2}" fill="{color}"><title>{} • {}: {} LOC</title></rect>"##,
                escape_xml(label),
                escape_xml(cat),
                format_commas(v)
            );
        }
    }

    let x_axis_y = pad_top + plot_h;
    write_x_axis(&mut svg, pad_left, x_axis_y, plot_w, &stacked.labels);

    // Legend below X-axis
    let legend_top = x_axis_y + 42.0;
    let cols = 5usize;
    let col_w = plot_w / (cols as f64);
    for (ci, cat) in stacked.categories.iter().enumerate() {
        let row = ci / cols;
        let col = ci % cols;
        let lx = pad_left + (col as f64) * col_w;
        let ly = legend_top + (row as f64) * 24.0;
        let color = category_color(cat, ci);
        let pct = if grand_total > 0 {
            (cat_totals[ci] as f64 / grand_total as f64) * 100.0
        } else {
            0.0
        };

        let _ = writeln!(
            svg,
            r##"  <rect x="{lx:.1}" y="{:.1}" width="12" height="12" rx="3" fill="{color}"/>"##,
            ly - 10.0
        );
        let _ = writeln!(
            svg,
            r##"  <text x="{:.1}" y="{ly:.1}" font-size="12" fill="#334155"><tspan font-weight="600">{}</tspan> <tspan fill="#64748b">{} ({:.1}%)</tspan></text>"##,
            lx + 18.0,
            escape_xml(cat),
            format_compact(cat_totals[ci]),
            pct
        );
    }

    svg.push_str("</svg>\n");
    svg
}

fn category_color(cat: &str, idx: usize) -> &'static str {
    if cat == "Other" {
        OTHER_COLOR
    } else {
        PALETTE[idx % PALETTE.len()]
    }
}

fn write_svg_header(svg: &mut String, width: f64, height: f64, title: &str, subtitle: &str) {
    let _ = writeln!(
        svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0} {height:.0}" width="{width:.0}" height="{height:.0}" role="img" aria-label="{}" style="font-family: {FONT_FAMILY};">"##,
        escape_xml(title)
    );
    let _ = writeln!(
        svg,
        r##"  <rect x="0.5" y="0.5" width="{:.1}" height="{:.1}" rx="12" fill="#ffffff" stroke="#e2e8f0" stroke-width="1"/>"##,
        width - 1.0,
        height - 1.0
    );
    let _ = writeln!(
        svg,
        r##"  <text x="28" y="34" font-size="18" font-weight="700" fill="#0f172a">{}</text>"##,
        escape_xml(title)
    );
    let _ = writeln!(
        svg,
        r##"  <text x="28" y="54" font-size="12" fill="#64748b">{}</text>"##,
        escape_xml(subtitle)
    );
}

fn write_empty_state(svg: &mut String, pad_left: f64, pad_top: f64, plot_w: f64, plot_h: f64) {
    let cx = pad_left + plot_w / 2.0;
    let cy = pad_top + plot_h / 2.0;
    let _ = writeln!(
        svg,
        r##"  <text x="{cx:.1}" y="{cy:.1}" text-anchor="middle" font-size="14" fill="#64748b">No matching commits found</text>"##
    );
}

#[allow(clippy::too_many_arguments)]
fn write_y_axis(
    svg: &mut String,
    pad_left: f64,
    pad_top: f64,
    plot_w: f64,
    plot_h: f64,
    y_max: u64,
    ticks: &[u64],
    y_label: &str,
) {
    let x1 = pad_left;
    let x2 = pad_left + plot_w;

    for &t in ticks {
        let y = pad_top + plot_h - ((t as f64) / (y_max as f64)) * plot_h;
        let stroke = if t == 0 { "#cbd5e1" } else { "#e2e8f0" };
        let dash = if t == 0 { "" } else { r#" stroke-dasharray="3,3""# };
        let _ = writeln!(
            svg,
            r##"  <line x1="{x1:.1}" y1="{y:.2}" x2="{x2:.1}" y2="{y:.2}" stroke="{stroke}" stroke-width="1"{dash}/>"##
        );
        let _ = writeln!(
            svg,
            r##"  <text x="{:.1}" y="{:.2}" text-anchor="end" font-size="11" fill="#64748b">{}</text>"##,
            pad_left - 10.0,
            y + 4.0,
            format_compact(t)
        );
    }

    // Y-axis title rotated
    let cy = pad_top + plot_h / 2.0;
    let _ = writeln!(
        svg,
        r##"  <text x="18" y="{cy:.1}" text-anchor="middle" font-size="11" font-weight="600" fill="#64748b" transform="rotate(-90 18 {cy:.1})">{}</text>"##,
        escape_xml(y_label)
    );
}

fn write_x_axis(svg: &mut String, pad_left: f64, y_axis: f64, plot_w: f64, labels: &[String]) {
    let n = labels.len();
    if n == 0 {
        return;
    }
    let step = plot_w / (n as f64);

    if n <= 16 {
        for (i, label) in labels.iter().enumerate() {
            let cx = pad_left + ((i as f64) + 0.5) * step;
            let _ = writeln!(
                svg,
                r##"  <line x1="{cx:.2}" y1="{y_axis:.1}" x2="{cx:.2}" y2="{:.1}" stroke="#cbd5e1" stroke-width="1"/>"##,
                y_axis + 5.0
            );
            let _ = writeln!(
                svg,
                r##"  <text x="{cx:.2}" y="{:.1}" text-anchor="middle" font-size="11" fill="#475569">{}</text>"##,
                y_axis + 20.0,
                escape_xml(label)
            );
        }
        return;
    }

    // Detect if labels start with YYYY- (weekly/monthly); if spanning > 2 years, tick at year boundaries.
    let mut year_boundaries: Vec<(usize, &str)> = Vec::new();
    let mut last_year = "";
    for (i, label) in labels.iter().enumerate() {
        if label.len() >= 4 {
            let yr = &label[..4];
            if yr != last_year {
                year_boundaries.push((i, yr));
                last_year = yr;
            }
        }
    }

    if year_boundaries.len() >= 3 {
        let mut last_x = -1000.0_f64;
        for (i, yr) in year_boundaries {
            let cx = pad_left + ((i as f64) + 0.5) * step;
            if cx - last_x < 42.0 {
                continue;
            }
            last_x = cx;
            let _ = writeln!(
                svg,
                r##"  <line x1="{cx:.2}" y1="{y_axis:.1}" x2="{cx:.2}" y2="{:.1}" stroke="#94a3b8" stroke-width="1"/>"##,
                y_axis + 6.0
            );
            let _ = writeln!(
                svg,
                r##"  <text x="{cx:.2}" y="{:.1}" text-anchor="middle" font-size="11" font-weight="600" fill="#475569">{}</text>"##,
                y_axis + 21.0,
                escape_xml(yr)
            );
        }
    } else {
        let max_ticks = 12usize;
        let stride = (n / max_ticks).max(1);
        for i in (0..n).step_by(stride) {
            let cx = pad_left + ((i as f64) + 0.5) * step;
            let _ = writeln!(
                svg,
                r##"  <line x1="{cx:.2}" y1="{y_axis:.1}" x2="{cx:.2}" y2="{:.1}" stroke="#cbd5e1" stroke-width="1"/>"##,
                y_axis + 5.0
            );
            let _ = writeln!(
                svg,
                r##"  <text x="{cx:.2}" y="{:.1}" text-anchor="middle" font-size="11" fill="#475569">{}</text>"##,
                y_axis + 20.0,
                escape_xml(&labels[i])
            );
        }
    }
}

fn nice_ticks(max_val: u64, target_ticks: usize) -> (u64, Vec<u64>) {
    if max_val == 0 {
        return (1, vec![0, 1]);
    }
    let raw_step = (max_val as f64) / (target_ticks as f64);
    let mag = 10.0_f64.powf(raw_step.log10().floor());
    let norm = raw_step / mag;
    let nice_norm = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 2.5 {
        2.5
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    };
    let step = (nice_norm * mag).ceil().max(1.0) as u64;
    let y_max = max_val.div_ceil(step) * step;
    let mut ticks = Vec::new();
    let mut v = 0;
    while v <= y_max {
        ticks.push(v);
        v += step;
    }
    (y_max, ticks)
}

pub fn format_compact(v: u64) -> String {
    if v >= 1_000_000 {
        let m = (v as f64) / 1_000_000.0;
        if m >= 10.0 {
            format!("{m:.1}M")
        } else {
            format!("{m:.2}M")
        }
    } else if v >= 1_000 {
        let k = (v as f64) / 1_000.0;
        if k >= 100.0 {
            format!("{k:.0}k")
        } else {
            format!("{k:.1}k")
        }
    } else {
        v.to_string()
    }
}

pub fn format_commas(v: u64) -> String {
    let s = v.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}
