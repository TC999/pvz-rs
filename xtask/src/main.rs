//! xtask: build helpers (replay golden runner, resource checks).

use anyhow::Result;

fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("replay") => replay()?,
        Some("hash-replay") => hash_replay()?,
        _ => {
            println!("pvz-rs xtask");
            println!("  replay       run the deterministic replay scenario");
            println!("  hash-replay  print the FNV-1a hash of the snapshot stream");
        }
    }
    Ok(())
}

/// Run the fixed replay scenario and print every 10-tick snapshot.
fn replay() -> Result<()> {
    let sim = pvz_core::replay::run_golden_scenario();
    for snap in &sim {
        println!(
            "tick {:>4} zombies={:?} healths={:?} mowers={:?}",
            snap.tick, snap.zombie_positions, snap.zombie_healths, snap.mower_positions
        );
    }
    Ok(())
}

/// FNV-1a over the snapshot stream — a stable golden value to diff in CI.
fn hash_replay() -> Result<()> {
    let snaps = pvz_core::replay::run_golden_scenario();
    let mut hash: u64 = 0xcbf29ce484222325;
    for snap in &snaps {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&snap.tick.to_le_bytes());
        for (x, y) in &snap.zombie_positions {
            bytes.extend_from_slice(&x.to_le_bytes());
            bytes.extend_from_slice(&y.to_le_bytes());
        }
        for h in &snap.zombie_healths {
            bytes.extend_from_slice(&h.to_le_bytes());
        }
        for v in &snap.mower_positions {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        for byte in &bytes {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    println!("golden hash: {hash:016x}");
    Ok(())
}
