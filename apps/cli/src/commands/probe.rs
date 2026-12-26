use anyhow::Result;
use khairn_inference::probe_hardware;

pub fn run() -> Result<()> {
    let probe = probe_hardware();
    let json = serde_json::to_string_pretty(&probe)?;
    println!("{json}");
    Ok(())
}
