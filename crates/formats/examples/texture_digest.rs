//! Decoder regression digest: for each DAT argument, print the number of
//! images `texture::textures` returns and an FNV-1a 64 digest over every
//! image's name, dimensions, compression, compressed bytes and decoded RGBA,
//! or the parse error. Compare runs before and after a decoder change.
fn fnv(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x100_0000_01b3);
    }
}

fn main() {
    for path in std::env::args().skip(1) {
        let Ok(bytes) = std::fs::read(&path) else {
            println!("{path} UNREADABLE");
            continue;
        };
        match formats::texture::textures(&bytes) {
            Err(error) => println!("{path} ERR {error}"),
            Ok(images) => {
                let mut hash = 0xcbf2_9ce4_8422_2325u64;
                for image in &images {
                    fnv(&mut hash, &image.name);
                    fnv(&mut hash, &image.width.to_le_bytes());
                    fnv(&mut hash, &image.height.to_le_bytes());
                    fnv(&mut hash, format!("{:?}", image.compression).as_bytes());
                    fnv(&mut hash, image.compressed_data());
                    fnv(&mut hash, &image.decode_rgba());
                }
                println!("{path} OK {} {hash:016x}", images.len());
            }
        }
    }
}
