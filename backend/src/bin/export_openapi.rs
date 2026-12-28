use std::process::ExitCode;

fn main() -> ExitCode {
    let doc = crewboard_api::routes::build_openapi_doc();
    match doc.to_pretty_json() {
        Ok(json) => {
            if let Some(out_path) = std::env::args().nth(1) {
                if let Err(err) = std::fs::write(&out_path, format!("{json}\n")) {
                    eprintln!("failed to write OpenAPI spec to `{out_path}`: {err}");
                    return ExitCode::FAILURE;
                }
            } else {
                println!("{json}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("failed to serialize OpenAPI spec: {err}");
            ExitCode::FAILURE
        }
    }
}
