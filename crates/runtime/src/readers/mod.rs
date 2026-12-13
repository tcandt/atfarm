//! Domain readers consume bounded read-only memory, after the artifact pin is verified.
pub mod inventory;
pub mod dialog;
pub mod npcs;
pub mod roots;
pub mod skills;
pub mod tasks;
pub mod quest_history;
pub mod team;
pub mod terrain;
pub mod trade;
#[cfg(test)]
mod tests;

use atfarm_device_adb::{MemoryReadError, ProcessMemoryClient};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use tokio::sync::oneshot;

type BatchResult = Result<Vec<Option<Vec<u8>>>, MemoryReadError>;
type PendingRead = (Vec<(u64, usize)>, oneshot::Sender<BatchResult>);

#[derive(Default)]
struct ReadQueue {
    leader_active: bool,
    pending: Vec<PendingRead>,
}

pub struct RamReader<'a> {
    pub client: &'a dyn ProcessMemoryClient,
    pub serial: &'a str,
    pub pid: u32,
    pub base: u64,
    queue: Mutex<ReadQueue>,
    process_lost: AtomicU32,
}

pub fn valid_range(address: u64, size: usize) -> bool {
    size > 0 && size <= 0x20000 && address >= 0x10000
        && address.checked_add(size as u64).is_some_and(|end| end <= 0xffff0000)
}

pub fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?))
}

pub fn i32_at(bytes: &[u8], offset: usize) -> Option<i32> {
    u32_at(bytes, offset).map(|v| v as i32)
}

pub fn ptr_at(bytes: &[u8], offset: usize) -> Option<u64> {
    let ptr = u64::from(u32_at(bytes, offset)?);
    valid_range(ptr, 4).then_some(ptr)
}

pub fn capacity(bytes: &[u8], offset: usize, bound: i32) -> Option<usize> {
    let cap = i32_at(bytes, offset)?;
    (1..=bound).contains(&cap).then_some(cap as usize)
}

impl RamReader<'_> {
    pub fn new<'a>(client: &'a dyn ProcessMemoryClient, serial: &'a str, pid: u32, base: u64) -> RamReader<'a> {
        RamReader { client, serial, pid, base, queue: Mutex::new(ReadQueue::default()), process_lost: AtomicU32::new(0) }
    }

    pub fn lost_pid(&self) -> Option<u32> {
        let pid = self.process_lost.load(Ordering::Relaxed);
        (pid != 0).then_some(pid)
    }

    async fn coalesced(&self, requests: Vec<(u64, usize)>) -> BatchResult {
        let (sender, receiver) = oneshot::channel();
        let leader = {
            let mut queue = self.queue.lock().unwrap();
            queue.pending.push((requests, sender));
            let leader = !queue.leader_active;
            queue.leader_active = true;
            leader
        };
        if leader {
            loop {
            // Domain readers run concurrently, but their read-only requests share one ADB batch.
            tokio::task::yield_now().await;
            let pending = {
                let mut queue = self.queue.lock().unwrap();
                if queue.pending.is_empty() {
                    queue.leader_active = false;
                    break;
                }
                std::mem::take(&mut queue.pending)
            };
            let all: Vec<_> = pending.iter().flat_map(|(requests, _)| requests.iter().copied()).collect();
            let result = self.client.read_memory_batch(self.serial, self.pid, &all).await;
            if let Err(MemoryReadError::ProcessExited(pid)) = &result {
                self.process_lost.store(*pid, Ordering::Relaxed);
            }
            let mut offset = 0;
            for (requests, sender) in pending {
                let count = requests.len();
                let result = match &result {
                    Ok(rows) if rows.len() == all.len() => Ok(rows[offset..offset+count].to_vec()),
                    Ok(_) => Err(MemoryReadError::Transport("IntegrityError: incomplete coalesced read".into())),
                    Err(error) => Err(error.clone()),
                };
                offset += count;
                let _ = sender.send(result);
            }
            }
        }
        receiver.await.map_err(|_| MemoryReadError::Transport("RAM batch cancelled".into()))?
    }

    pub async fn batch(&self, requests: &[(u64, usize)]) -> Result<Vec<Option<Vec<u8>>>, MemoryReadError> {
        if requests.is_empty() { return Ok(Vec::new()); }
        if requests.iter().any(|&(address, size)| !valid_range(address, size)) {
            return Err(MemoryReadError::Transport("IntegrityError: RAM range rejected".into()));
        }
        // ProcessMemoryClient admits at most 16 KiB per span. Never let it silently truncate a tracker/source.
        let mut chunks = Vec::new();
        for &(address, size) in requests {
            for offset in (0..size).step_by(16_384) {
                chunks.push((address + offset as u64, (size-offset).min(16_384)));
            }
        }
        let rows = self.coalesced(chunks.clone()).await?;
        let mut cursor = 0;
        let mut output = Vec::with_capacity(requests.len());
        for &(_, size) in requests {
            let mut merged = Vec::with_capacity(size);
            let mut valid = true;
            for _ in 0..size.div_ceil(16_384) {
                match &rows[cursor] {
                    Some(bytes) if bytes.len() == chunks[cursor].1 => merged.extend_from_slice(bytes),
                    _ => valid = false,
                }
                cursor += 1;
            }
            output.push(valid.then_some(merged));
        }
        Ok(output)
    }

    pub async fn read(&self, address: u64, size: usize) -> Option<Vec<u8>> {
        self.batch(&[(address, size)]).await.ok()?.pop()?
    }
}
