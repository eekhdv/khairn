use anyhow::Result;
use khairn_inference::validate_loopback_endpoint;

pub fn run(url: &str) -> Result<()> {
    match validate_loopback_endpoint(url) {
        Ok(valid) => {
            println!("ACCEPTED (loopback-only): {valid}");
            Ok(())
        }
        Err(err) => Err(anyhow::anyhow!("{err}")),
    }
}
