//! A directory of numbered byte ranges. A verified manifest is published last.
//! No archive-supplied path is used for filesystem lookup.

use super::{MAX_TOTAL, MIB, Vault, digest_valid, storage};
use anyhow::{Result, anyhow, ensure};
use mnemos_importers::open_file;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

const INDEX: &str = "volumes.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Volumes {
    version: u32,
    size: u64,
    part_mib: u32,
    sha256: String,
    parts: Vec<String>,
}

fn width(mib: u32) -> Result<u64> {
    ensure!(
        (1..=128).contains(&mib),
        "Choose a part size from 1 to 128 MiB"
    );
    Ok(u64::from(mib) * MIB as u64)
}

fn transfer(
    input: &mut fs::File,
    output: &mut impl Write,
    size: u64,
    whole: &mut Sha256,
) -> Result<String> {
    let mut partial = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut left = size;
    while left > 0 {
        let n = left.min(buffer.len() as u64) as usize;
        let chunk = &mut buffer[..n];
        input.read_exact(chunk)?;
        partial.update(&*chunk);
        whole.update(&*chunk);
        output.write_all(chunk)?;
        left -= n as u64;
    }
    Ok(hex::encode(partial.finalize()))
}

fn exact_end(file: &mut fs::File) -> Result<()> {
    ensure!(
        file.read(&mut [0])? == 0,
        "Unexpected trailing archive data"
    );
    Ok(())
}

impl Volumes {
    fn load(directory: &Path) -> Result<Self> {
        let mut bytes = Vec::new();
        open_file(&directory.join(INDEX))?
            .take(MIB as u64 + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= MIB, "Split manifest too large");
        let info: Self =
            serde_json::from_slice(&bytes).map_err(|_| anyhow!("Invalid split manifest"))?;
        let width = width(info.part_mib)?;
        ensure!(
            info.version == 1
                && (1..=MAX_TOTAL).contains(&info.size)
                && info.parts.len() as u64 == info.size.div_ceil(width)
                && digest_valid(&info.sha256)
                && info.parts.iter().all(|h| digest_valid(h)),
            "Invalid split manifest"
        );
        Ok(info)
    }

    fn combine(&self, directory: &Path, sink: &mut impl Write) -> Result<()> {
        let mut whole = Sha256::new();
        let mut left = self.size;
        let width = width(self.part_mib)?;
        for (i, expected) in self.parts.iter().enumerate() {
            let mut input = open_file(&directory.join(format!("part-{:04}.bin", i + 1)))?;
            let size = left.min(width);
            let digest = transfer(&mut input, sink, size, &mut whole)?;
            exact_end(&mut input)?;
            ensure!(
                &digest == expected,
                "Part {} has an invalid checksum",
                i + 1
            );
            left -= size;
        }
        ensure!(
            left == 0 && hex::encode(whole.finalize()) == self.sha256,
            "Split archive checksum mismatch"
        );
        Ok(())
    }
}

impl Vault {
    pub(crate) fn split_portable(
        &self,
        path: &Path,
        directory: &Path,
        part_mib: u32,
    ) -> Result<Value> {
        ensure!(self.password.is_some(), "Split disabled in incognito");
        let width = width(part_mib)?;
        self.verify_portable(path)?;
        let mut input = open_file(path)?;
        let size = input.metadata()?.len();
        ensure!((1..=MAX_TOTAL).contains(&size), "Invalid archive size");
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        // create() refuses every collision, including an existing empty directory.
        builder.recursive(false).create(directory)?;
        let root = directory.canonicalize()?;
        let mut whole = Sha256::new();
        let mut parts = Vec::new();
        let mut left = size;
        while left > 0 {
            let path = root.join(format!("part-{:04}.bin", parts.len() + 1));
            let mut temp = storage::output(&path)?;
            let count = left.min(width);
            parts.push(transfer(&mut input, &mut temp, count, &mut whole)?);
            storage::persist(temp, &path)?;
            left -= count;
        }
        exact_end(&mut input)?;
        let info = Volumes {
            version: 1,
            size,
            part_mib,
            sha256: hex::encode(whole.finalize()),
            parts,
        };
        info.combine(&root, &mut std::io::sink())?;
        let index = root.join(INDEX);
        let mut temp = storage::output(&index)?;
        serde_json::to_writer(&mut temp, &info)?;
        storage::persist(temp, &index)?;
        Ok(json!({"bytes":size,"parts":info.parts.len(),"sha256":info.sha256}))
    }

    pub(crate) fn join_portable(&self, directory: &Path, path: &Path) -> Result<u64> {
        ensure!(self.password.is_some(), "Join disabled in incognito");
        ensure!(
            directory.symlink_metadata()?.is_dir(),
            "Select a regular directory"
        );
        let root = directory.canonicalize()?;
        let info = Volumes::load(&root)?;
        let mut temp = storage::output(path)?;
        info.combine(&root, &mut temp)?;
        self.verify_portable(temp.path())?;
        storage::persist(temp, path)
    }
}
