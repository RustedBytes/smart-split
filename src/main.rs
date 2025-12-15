use anyhow::Result;
use clap::Parser;
use smart_split::{SplitConfig, split_image};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "smart_split",
    about = "Smart horizontal splitter for tall screenshots",
    version
)]
struct Args {
    /// Input image (png/jpg/webp...)
    #[arg(short, long)]
    input: PathBuf,

    /// Output directory
    #[arg(short, long, default_value = "out")]
    out_dir: PathBuf,

    /// Number of parts to split into
    #[arg(short, long)]
    parts: u32,

    /// Search window (+/- pixels around each ideal cut) to look for whitespace
    #[arg(long, default_value_t = 220)]
    window: u32,

    /// Brightness threshold (0..255). Pixels darker than this count as "ink".
    /// Higher => more aggressive ink detection. For most screenshots 235..245 is good.
    #[arg(long, default_value_t = 242)]
    threshold: u8,

    /// Overlap pixels added above/below each slice (useful for reading continuity)
    #[arg(long, default_value_t = 0)]
    overlap: u32,

    /// Minimum height per part (prevents very tiny segments)
    #[arg(long, default_value_t = 200)]
    min_part_height: u32,

    /// Candidate cut lines kept per split point (higher = slower but a bit smarter)
    #[arg(long, default_value_t = 50)]
    candidates: usize,

    /// Weight for "equal-height" preference
    #[arg(long, default_value_t = 1.0)]
    alpha: f32,

    /// Weight for "whitespace cut" preference (higher = more whitespace-seeking)
    #[arg(long, default_value_t = 6.0)]
    beta: f32,

    /// Output format extension: png / jpg / webp (default: same as input or png)
    #[arg(long)]
    format: Option<String>,

    /// Disable smart cuts and just split evenly
    #[arg(long, default_value_t = false)]
    dumb: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let config = SplitConfig {
        input: args.input,
        out_dir: args.out_dir,
        parts: args.parts,
        window: args.window,
        threshold: args.threshold,
        overlap: args.overlap,
        min_part_height: args.min_part_height,
        candidates: args.candidates,
        alpha: args.alpha,
        beta: args.beta,
        format: args.format,
        dumb: args.dumb,
    };

    split_image(&config)
}
