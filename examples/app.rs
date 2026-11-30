// Modified for Modbus Register Engine: crate import path and snapshot replacement.

use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

use tempfile::NamedTempFile;

use modbus_register_engine::server::context::ModbusContext;
use modbus_register_engine::server::storage::ModbusStorageFull;

#[path = "servers/tcp.rs"]
mod srv;

// put 1 to holding register 1500 to save current context to /tmp/plc1.dat
// if the file exists, context will be loaded at the next start

fn looping() {
    println!("Loop started");
    loop {
        // READ WORK MODES ETC
        let ctx = srv::CONTEXT.read().unwrap();
        let _param1 = ctx.get_holding(1000).unwrap();
        let _param2 = ctx.get_holdings_as_f32(1100).unwrap(); // ieee754 f32
        let _param3 = ctx.get_holdings_as_u32(1200).unwrap(); // u32
        let cmd = ctx.get_holding(1500).unwrap();
        drop(ctx);
        if cmd != 0 {
            println!("got command code {}", cmd);
            let mut ctx = srv::CONTEXT.write().unwrap();
            ctx.set_holding(1500, 0).unwrap();
            match cmd {
                1 => {
                    println!("saving memory context");
                    let _ = save("/tmp/plc1.dat", &ctx).map_err(|_| {
                        eprintln!("unable to save context!");
                    });
                }
                _ => println!("command not implemented"),
            }
        }
        // ==============================================
        // DO SOME JOB
        // ..........
        // WRITE RESULTS
        let mut ctx = srv::CONTEXT.write().unwrap();
        ctx.set_coil(0, true).unwrap();
        ctx.set_holdings_bulk(10, &[10, 20]).unwrap();
        ctx.set_inputs_from_f32(20, 935.77).unwrap();
    }
}

fn save(path: impl AsRef<Path>, ctx: &ModbusStorageFull) -> Result<(), Box<dyn Error>> {
    let encoded = bincode::encode_to_vec(ctx, bincode::config::standard())?;
    write_snapshot(path.as_ref(), |file| file.write_all(&encoded))?;
    Ok(())
}

fn write_snapshot(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut staged = NamedTempFile::new_in(directory)?;
    write(staged.as_file_mut())?;
    match fs::metadata(path) {
        Ok(metadata) => staged.as_file().set_permissions(metadata.permissions())?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    staged.as_file().sync_all()?;
    staged.persist(path)?;
    Ok(())
}

fn load(path: impl AsRef<Path>, ctx: &mut ModbusStorageFull) -> Result<(), Box<dyn Error>> {
    let config = bincode::config::standard();
    let mut file = File::open(path)?;
    let mut data: Vec<u8> = Vec::new();
    file.read_to_end(&mut data)?;
    let (bctx, _): (Box<ModbusStorageFull>, usize) = bincode::decode_from_slice(&data, config)?;
    *ctx = *bctx;
    Ok(())
}

fn main() {
    // read context
    let unit_id = 1;
    {
        let mut ctx = srv::CONTEXT.write().unwrap();
        let _ = load("/tmp/plc1.dat", &mut ctx).map_err(|_| {
            eprintln!("warning: no saved context");
        });
    }
    std::thread::spawn(move || {
        srv::tcpserver(unit_id, "localhost:5502");
    });
    looping();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_snapshot_write_preserves_the_last_saved_registers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plc.dat");
        let mut registers = ModbusStorageFull::new();
        registers.set_holding(1000, 411).unwrap();
        save(&path, &registers).unwrap();
        let original = fs::read(&path).unwrap();

        let result = write_snapshot(&path, |file| {
            file.write_all(&[0; 64])?;
            Err(io::Error::other("snapshot write failed"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);

        let mut restored = ModbusStorageFull::new();
        load(&path, &mut restored).unwrap();
        assert_eq!(restored.get_holding(1000).unwrap(), 411);
    }
}
