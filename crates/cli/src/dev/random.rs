use super::*;
use std::io::{BufReader, Read};

pub fn generate(args: &[String]) -> Result {
    let opts = Options::parse(
        args,
        &["--type", "--length", "--count", "--alphabet", "--algo"],
    )?;
    let parse = |flag, default, max| -> Result<usize> {
        opts.get(flag).map_or(Ok(default), |s| {
            s.parse::<usize>()
                .ok()
                .filter(|n| (1..=max).contains(n))
                .ok_or_else(|| invalid("Length must be 1..4096 and count 1..256"))
        })
    };
    let count = parse("--count", 1, 256)?;
    let len = parse("--length", 32, 4096)?;
    let kind = opts.get("--type").unwrap_or("alnum");
    let alphabet = match kind {
        "hex" => "0123456789abcdef",
        "digits" => "0123456789",
        "lower" => "abcdefghijklmnopqrstuvwxyz",
        "upper" => "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        "letters" => "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ",
        "alnum" => "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
        "url" => "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_",
        "password" => "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!#$%&*+-=?@^_",
        "uuid" if opts.get("--length").is_none() => "0123456789abcdef",
        _ => {
            return Err(invalid(
                "Unknown type or length specified for fixed-size UUID",
            ));
        }
    };
    check(
        opts.get("--alphabet").is_none() || opts.get("--type").is_none(),
        "Choose --type or --alphabet",
    )?;
    let chars = opts.get("--alphabet").unwrap_or(alphabet).as_bytes();
    check(
        chars.len() >= 2
            && chars.len() <= 94
            && chars
                .iter()
                .enumerate()
                .all(|(i, c)| c.is_ascii_graphic() && !chars[..i].contains(c)),
        "Use 2–94 distinct printable ASCII characters without spaces",
    )?;
    let mut rng: Box<dyn Read> = match opts.get("--algo").unwrap_or("system") {
        "system" => Box::new(BufReader::new(fs::File::open("/dev/urandom")?)),
        "openssl" => {
            // Request more bytes in batches if rejection sampling needs them.
            Box::new(OpenSslBytes::default())
        }
        _ => return Err(invalid("Expected system or openssl")),
    };
    let mut out = io::stdout().lock();
    for _ in 0..count {
        if kind == "uuid" {
            let mut bytes = [0u8; 16];
            rng.read_exact(&mut bytes)?;
            bytes[6] = (bytes[6] & 15) | 64;
            bytes[8] = (bytes[8] & 63) | 128;
            for (i, b) in bytes.iter().enumerate() {
                if matches!(i, 4 | 6 | 8 | 10) {
                    write!(out, "-")?
                }
                write!(out, "{b:02x}")?;
            }
        } else {
            let mut value = Vec::with_capacity(len);
            while value.len() < len {
                let mut b = [0];
                rng.read_exact(&mut b)?;
                let n = usize::from(b[0]);
                if n < 256 - 256 % chars.len() {
                    value.push(chars[n % chars.len()]);
                }
            }
            out.write_all(&value)?;
        }
        writeln!(out)?;
    }
    Ok(())
}

#[derive(Default)]
struct OpenSslBytes(io::Cursor<Vec<u8>>);
impl Read for OpenSslBytes {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        if self.0.position() >= self.0.get_ref().len() as u64 {
            let output = tool("openssl").args(["rand", "65536"]).output()?;
            if !output.status.success() || output.stdout.len() != 65536 {
                return Err(io::Error::other("OpenSSL random generation failed"));
            }
            self.0 = io::Cursor::new(output.stdout);
        }
        self.0.read(buf)
    }
}
