use std::env;

fn main() {
    println!("cargo::rerun-if-env-changed=DOMESTIC_TRADING");
    println!("cargo::rustc-check-cfg=cfg(domestic_trading, values(\"FULL\", \"OFF\"))");

    let domestic_trading = match env::var("DOMESTIC_TRADING") {
        Ok(mode) if matches!(mode.as_str(), "FULL" | "OFF") => mode,
        Err(env::VarError::NotPresent) => "FULL".to_owned(),
        _ => panic!("DOMESTIC_TRADING must be FULL or OFF"),
    };
    println!("cargo::rustc-cfg=domestic_trading=\"{domestic_trading}\"");
}
