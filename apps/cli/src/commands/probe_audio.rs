use anyhow::Result;
use khairn_audio::probe_host_audio;

pub fn run() -> Result<()> {
    let topology = probe_host_audio();
    let json = serde_json::to_string_pretty(&topology)?;
    println!("{json}");
    Ok(())
}
