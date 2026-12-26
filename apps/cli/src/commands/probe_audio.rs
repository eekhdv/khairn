use anyhow::Result;
use khairn_audio::probe_linux_audio;

pub fn run() -> Result<()> {
    let topology = probe_linux_audio();
    let json = serde_json::to_string_pretty(&topology)?;
    println!("{json}");
    Ok(())
}
