use std::io::Read;

use omnimind_sovereign_observer::decode_frame;

fn main() {
    let mut bytes = Vec::new();
    if std::io::stdin().read_to_end(&mut bytes).is_err() {
        eprintln!("failed to read stdin");
        std::process::exit(2);
    }
    match decode_frame(&bytes) {
        Ok(frame) => {
            println!("{}", frame.payload());
        }
        Err(error) => {
            eprintln!("{error:?}");
            std::process::exit(1);
        }
    }
}
