//! Which transactions of a block pay an address, from the block's own bytes. An Esplora server
//! pages an address's history from a transaction on, but does not say which transactions of the
//! address a block holds; the block does.

use ct_core::{Address, BitcoinAddressKind};
use sha2::{Digest, Sha256};

/// The script that pays `address`.
pub(super) fn script_of(address: &Address) -> Option<Vec<u8>> {
    let (kind, program) = address.bitcoin_program()?;
    let len = u8::try_from(program.len()).ok()?;
    let (before, after): (&[u8], &[u8]) = match kind {
        BitcoinAddressKind::P2pkh => (&[0x76, 0xa9, len], &[0x88, 0xac]),
        BitcoinAddressKind::P2sh => (&[0xa9, len], &[0x87]),
        BitcoinAddressKind::P2wpkh | BitcoinAddressKind::P2wsh => (&[0x00, len], &[]),
        BitcoinAddressKind::P2tr => (&[0x51, len], &[]),
        BitcoinAddressKind::OtherSegwit => return None,
    };
    Some([before, &program, after].concat())
}

struct Bytes<'a> {
    all: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let part = self.all.get(self.at..end)?;
        self.at = end;
        Some(part)
    }

    /// A count as Bitcoin writes it: one byte, or a mark and two, four or eight.
    fn count(&mut self) -> Option<usize> {
        let long = match self.take(1)?[0] {
            0xfd => 2,
            0xfe => 4,
            0xff => 8,
            n => return Some(usize::from(n)),
        };
        let mut n = [0u8; 8];
        n[..long].copy_from_slice(self.take(long)?);
        usize::try_from(u64::from_le_bytes(n)).ok()
    }

    /// Something written with its length before it.
    fn sized(&mut self) -> Option<&'a [u8]> {
        let n = self.count()?;
        self.take(n)
    }

    /// Reads one transaction: whether it pays `script`, and its id if it does.
    fn transaction(&mut self, script: &[u8]) -> Option<Option<String>> {
        let version = self.take(4)?;
        let segwit = self.all.get(self.at) == Some(&0);
        if segwit {
            self.take(2)?;
        }
        let from = self.at;
        let inputs = self.count()?;
        for _ in 0..inputs {
            self.take(36)?;
            self.sized()?;
            self.take(4)?;
        }
        let mut pays = false;
        for _ in 0..self.count()? {
            self.take(8)?;
            pays |= self.sized()? == script;
        }
        let body = &self.all[from..self.at];
        if segwit {
            for _ in 0..inputs {
                for _ in 0..self.count()? {
                    self.sized()?;
                }
            }
        }
        let locktime = self.take(4)?;
        // A transaction's id leaves its witnesses out.
        Some(pays.then(|| {
            let mut whole = Sha256::new();
            for part in [version, body, locktime] {
                whole.update(part);
            }
            let mut id = Sha256::digest(whole.finalize()).to_vec();
            id.reverse();
            hex::encode(id)
        }))
    }
}

/// The ids of the block's transactions that pay `script`, in the block's order. `None` where the
/// bytes are no whole block.
pub(super) fn paying(block: &[u8], script: &[u8]) -> Option<Vec<String>> {
    let mut b = Bytes { all: block, at: 0 };
    b.take(80)?;
    let mut ids = Vec::new();
    for _ in 0..b.count()? {
        ids.extend(b.transaction(script)?);
    }
    (b.at == block.len()).then_some(ids)
}
