use anyhow::{Context, Result, bail};
use image::{ImageBuffer, Rgba};
use std::cmp::{max, min};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SplitConfig {
    pub input: PathBuf,
    pub out_dir: PathBuf,
    pub parts: u32,
    pub window: u32,
    pub threshold: u8,
    pub overlap: u32,
    pub min_part_height: u32,
    pub candidates: usize,
    pub alpha: f32,
    pub beta: f32,
    pub format: Option<String>,
    pub dumb: bool,
}

/// Split an image into multiple horizontal slices.
///
/// # Errors
/// Returns an error when input/output paths are invalid, the image cannot be opened or saved,
/// or when the requested split configuration cannot produce valid cuts.
///
/// # Panics
/// Panics if the requested part index cannot fit into `u32` when constructing output filenames.
pub fn split_image(config: &SplitConfig) -> Result<()> {
    if config.parts == 0 {
        bail!("--parts must be >= 1");
    }

    fs::create_dir_all(&config.out_dir).context("creating output directory")?;

    let dyn_img = image::open(&config.input)
        .with_context(|| format!("opening {}", config.input.display()))?;
    let rgba = dyn_img.to_rgba8();
    let (_w, h) = rgba.dimensions();

    if config.parts == 1 {
        save_slice(&rgba, config, 0, h, 1, 1)?;
        return Ok(());
    }

    if h < config.parts {
        bail!("Image height {h} is too small for {} parts", config.parts);
    }

    let ext = output_ext(&config.input, config.format.as_deref());

    let cuts = if config.dumb {
        even_cuts(h, config.parts)
    } else {
        smart_cuts(&rgba, config).unwrap_or_else(|_| even_cuts(h, config.parts))
    };

    for (idx, window) in cuts.windows(2).enumerate() {
        let mut y0 = window[0];
        let mut y1 = window[1];

        if config.overlap > 0 {
            if idx != 0 {
                y0 = y0.saturating_sub(config.overlap);
            }
            if idx + 1 != cuts.len() - 1 {
                y1 = min(h, y1 + config.overlap);
            }
        }

        let slice_idx =
            u32::try_from(idx + 1).expect("part index must fit into u32 for naming consistency");
        save_slice_with_ext(&rgba, config, y0, y1, slice_idx, config.parts, &ext)?;
    }

    Ok(())
}

fn output_ext(input: &Path, forced: Option<&str>) -> String {
    if let Some(f) = forced {
        return f.trim().trim_start_matches('.').to_lowercase();
    }
    input
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)
        .filter(|s| matches!(s.as_str(), "png" | "jpg" | "jpeg" | "webp"))
        .unwrap_or_else(|| "png".to_string())
}

#[must_use]
fn even_cuts(h: u32, parts: u32) -> Vec<u32> {
    let parts_usize = usize::try_from(parts).expect("parts must fit in usize");
    let mut cuts = Vec::with_capacity(parts_usize + 1);
    cuts.push(0);
    for i in 1..parts {
        cuts.push((i * h) / parts);
    }
    cuts.push(h);
    cuts
}

/// Compute a per-row "ink score": how much non-background content exists on that row.
/// Low score => likely whitespace band => good place to cut.
#[must_use]
#[allow(clippy::cast_precision_loss)]
fn row_ink_scores(img: &ImageBuffer<Rgba<u8>, Vec<u8>>, threshold: u8) -> Vec<f32> {
    let (w, h) = img.dimensions();

    let step = max(1, w / 1000);
    let step_usize = usize::try_from(step).expect("step must fit usize");
    let samples_per_row = w.div_ceil(step) as f32;

    let mut scores = vec![0.0f32; usize::try_from(h).expect("image height must fit usize")];

    for y in 0..h {
        let mut ink = 0.0f32;
        for x in (0..w).step_by(step_usize) {
            let p = img.get_pixel(x, y);
            let sum = u16::from(p[0]) + u16::from(p[1]) + u16::from(p[2]);
            let b = u8::try_from(sum / 3).expect("channel average should always fit in u8");
            if b < threshold {
                ink += 1.0;
            }
        }
        scores[usize::try_from(y).expect("image height must fit usize")] = ink / samples_per_row;
    }

    smooth_scores(&scores, 3)
}

#[must_use]
#[allow(clippy::cast_precision_loss)]
fn smooth_scores(scores: &[f32], radius: usize) -> Vec<f32> {
    let len = scores.len();
    let mut out = vec![0.0f32; len];
    for (i, out_val) in out.iter_mut().enumerate() {
        let start = i.saturating_sub(radius);
        let end = min(len, i + radius + 1);
        let window = &scores[start..end];
        let sum: f32 = window.iter().copied().sum();
        let count = window.len() as f32;
        *out_val = sum / count.max(1.0);
    }
    out
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn build_candidates(scores: &[f32], h: u32, ideal: f32, config: &SplitConfig) -> Vec<Vec<u32>> {
    let mut candidates: Vec<Vec<u32>> = Vec::with_capacity((config.parts - 1) as usize);
    let last_row = h.saturating_sub(1);

    for i in 1..config.parts {
        let ideal_y = ((i as f32) * ideal).round() as u32;
        let window = min(config.window, last_row);
        let lo = ideal_y.saturating_sub(window);
        let hi = min(last_row, ideal_y.saturating_add(window));

        let mut rows: Vec<(f32, u32)> = (lo..=hi)
            .map(|y| {
                (
                    scores[usize::try_from(y).expect("row index fits in usize")],
                    y,
                )
            })
            .collect();

        rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        rows.truncate(config.candidates.max(5));

        let mut ys: Vec<u32> = rows.into_iter().map(|(_, y)| y).collect();
        ys.push(min(last_row, ideal_y));
        ys.sort_unstable();
        ys.dedup();

        candidates.push(ys);
    }

    candidates
}

fn validate_cuts(cuts: &[u32], min_part_height: u32) -> Result<()> {
    for (idx, window) in cuts.windows(2).enumerate() {
        if window[1] <= window[0] {
            bail!("Non-monotonic cuts");
        }
        if window[1] - window[0] < min_part_height && idx + 1 != cuts.len() - 1 && idx != 0 {
            bail!("Segment too small");
        }
    }
    Ok(())
}

fn cost(alpha: f32, beta: f32, ideal: f32, seg_h: f32, score: f32) -> f32 {
    alpha.mul_add((seg_h - ideal).abs(), beta * score)
}

#[allow(clippy::cast_precision_loss)]
fn smart_cuts(img: &ImageBuffer<Rgba<u8>, Vec<u8>>, config: &SplitConfig) -> Result<Vec<u32>> {
    let (_, h) = img.dimensions();
    let ideal = h as f32 / config.parts as f32;
    let min_part_height = config.min_part_height;
    let parts = usize::try_from(config.parts).expect("parts must fit in usize");

    let scores = row_ink_scores(img, config.threshold);

    let candidates = build_candidates(&scores, h, ideal, config);

    let inf = 1e30f32;

    let mut dp: Vec<Vec<f32>> = candidates.iter().map(|c| vec![inf; c.len()]).collect();
    let mut prev: Vec<Vec<Option<usize>>> =
        candidates.iter().map(|c| vec![None; c.len()]).collect();

    for (j, &y) in candidates[0].iter().enumerate() {
        if y >= min_part_height && y <= h.saturating_sub(min_part_height) {
            let seg_h = y as f32;
            let row_score = scores[usize::try_from(y).expect("row index fits in usize")];
            dp[0][j] = cost(config.alpha, config.beta, ideal, seg_h, row_score);
        }
    }

    for i in 1..(parts - 1) {
        for (j, &y) in candidates[i].iter().enumerate() {
            if y < min_part_height || y > h.saturating_sub(min_part_height) {
                continue;
            }
            let mut best = inf;
            let mut best_k = None;

            for (kk, &py) in candidates[i - 1].iter().enumerate() {
                if dp[i - 1][kk] >= inf * 0.5 {
                    continue;
                }
                if y <= py {
                    continue;
                }
                let seg = y - py;
                if seg < min_part_height {
                    continue;
                }
                let seg_h = seg as f32;
                let row_score = scores[usize::try_from(y).expect("row index fits in usize")];
                let seg_cost =
                    cost(config.alpha, config.beta, ideal, seg_h, row_score) + dp[i - 1][kk];
                if seg_cost < best {
                    best = seg_cost;
                    best_k = Some(kk);
                }
            }

            dp[i][j] = best;
            prev[i][j] = best_k;
        }
    }

    let last_i = parts - 2;
    let mut best_j = None;
    let mut best_cost = inf;

    for (j, &y) in candidates[last_i].iter().enumerate() {
        let base = dp[last_i][j];
        if base >= inf * 0.5 {
            continue;
        }
        let last_seg = h - y;
        if last_seg < min_part_height {
            continue;
        }
        let final_cost = base + cost(config.alpha, 0.0, ideal, last_seg as f32, 0.0);
        if final_cost < best_cost {
            best_cost = final_cost;
            best_j = Some(j);
        }
    }

    let Some(mut j) = best_j else {
        bail!("No feasible smart cut solution (try smaller --min-part-height or larger --window)");
    };

    let mut cuts_mid = vec![0u32; parts - 1];
    for i in (0..=(parts - 2)).rev() {
        let y = candidates[i][j];
        cuts_mid[i] = y;
        j = prev[i][j].unwrap_or(0);
        if i == 0 {
            break;
        }
    }

    let mut cuts = Vec::with_capacity(parts + 1);
    cuts.push(0);
    cuts.extend(cuts_mid);
    cuts.push(h);

    validate_cuts(&cuts, min_part_height).map(|()| cuts)
}

fn save_slice(
    img: &ImageBuffer<Rgba<u8>, Vec<u8>>,
    config: &SplitConfig,
    y0: u32,
    y1: u32,
    idx: u32,
    total: u32,
) -> Result<()> {
    let ext = output_ext(&config.input, config.format.as_deref());
    save_slice_with_ext(img, config, y0, y1, idx, total, &ext)
}

fn save_slice_with_ext(
    img: &ImageBuffer<Rgba<u8>, Vec<u8>>,
    config: &SplitConfig,
    y0: u32,
    y1: u32,
    idx: u32,
    total: u32,
    ext: &str,
) -> Result<()> {
    let (w, h) = img.dimensions();
    let y0 = min(y0, h);
    let y1 = min(y1, h);
    if y1 <= y0 {
        bail!("Invalid slice bounds y0={y0} y1={y1}");
    }
    let slice_h = y1 - y0;

    let view = image::imageops::crop_imm(img, 0, y0, w, slice_h).to_image();

    let stem = config
        .input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");

    let filename = format!("{stem}_part_{idx:02}_of_{total:02}.{ext}");
    let out_path = config.out_dir.join(filename);

    view.save(&out_path)
        .with_context(|| format!("saving {}", out_path.display()))?;

    Ok(())
}
