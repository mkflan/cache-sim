#![allow(unused)]

use rand::Rng;
use std::{fmt, ops::Deref};

// The number of sets of cache lines in the cache.
const CACHE_SETS: usize = 4;

// The length of a cache line, in bytes.
const CACHE_LINE_LEN: usize = std::mem::size_of::<u128>();

// The number of offset bits in a memory address.
const OFFSET_BITS: u32 = CACHE_LINE_LEN.ilog2();

// The number of index bits.
const INDEX_BITS: u32 = CACHE_SETS.ilog2();

// The number of tag bits.
const TAG_BITS: u32 = 32 - OFFSET_BITS - INDEX_BITS;

// A 32-bit memory address.
//
// It is organized into, starting from the least significant bit:
//  - log2(CACHE_LINE_LEN) = offset bits.
//  - log2(CACHE_SETS) index bits.
//  - Tag bits, which take up the remaining bits.
#[derive(Debug, Clone, Copy)]
struct MemoryAddress(u32);

impl MemoryAddress {
    fn extract_offset(self) -> u32 {
        let mask = (1 << OFFSET_BITS) - 1;
        self.0 & mask
    }

    fn extract_index(self) -> u32 {
        let mask = (1 << INDEX_BITS) - 1;
        (self.0 >> OFFSET_BITS) & mask
    }

    fn extract_tag(self) -> u32 {
        let mask = (1 << (TAG_BITS)) - 1;
        (self.0 >> (OFFSET_BITS + INDEX_BITS)) & mask
    }
}

impl fmt::UpperHex for MemoryAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:X}", self.0)
    }
}

// A cache line.
#[derive(Default, Clone, Copy, Debug)]
struct CacheLine {
    valid: bool,
    tag: u32,
    data: u128, // 16 bytes of data
}

// The result of a single cache access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AccessOutcome {
    Hit,
    // `evicted_tag` is the tag of the block that was thrown out to make room, or `None` if the
    // line was empty. Evictions are what make cache side channels possible: one program's access
    // can remove another program's data, and the victim's next access becomes measurably slower.
    Miss { evicted_tag: Option<u32> },
}

// Running totals over all accesses.
#[derive(Default, Debug, Clone, Copy)]
struct CacheStats {
    hits: u64,
    misses: u64,
}

impl CacheStats {
    fn hit_rate(&self) -> f64 {
        let total = self.hits + self.misses;
        if total == 0 {
            0.0
        } else {
            self.hits as f64 / total as f64
        }
    }
}

// Currently, the cache is implemented as a direct-mapped cache where each memory address refers to one cache line.
// In the future, the functionality will be extended to support simulating other cache organization strategies such
// as set-associative caches.
//
// Deliberately not `Copy`: a silent copy of the cache would make writes vanish. Without `Copy`,
// passing it by value moves it, and the compiler catches accidental use afterwards.
#[derive(Default, Debug)]
struct Cache {
    lines: [CacheLine; CACHE_SETS],
    stats: CacheStats,
}

impl Cache {
    fn new() -> Self {
        Self::default()
    }

    fn extract_line(&self, idx: u32) -> CacheLine {
        self.lines[idx as usize]
    }

    // Compare the address tag and tag of corresponding cache line.
    fn compare_tags(&self, idx: u32, addr_tag: u32) -> bool {
        addr_tag == self.extract_line(idx).tag
    }

    // Look up an address without changing anything (no fill, no statistics).
    fn search_cache(&self, addr: MemoryAddress) -> Option<CacheLine> {
        let idx = addr.extract_index();
        let line = self.extract_line(idx);

        if line.valid && self.compare_tags(idx, addr.extract_tag()) {
            return Some(line);
        }

        None
    }

    // Bring the block containing `addr` into its line, replacing whatever was there.
    // Returns the tag of the evicted block, if the line held one.
    //
    // In a direct-mapped cache there is no replacement choice to make: the index picks exactly
    // one line, so the old block must go.
    //
    // No memory is modelled yet, so `data` is left untouched; hit/miss behaviour depends only on
    // `valid` and `tag`.
    fn fill_line(&mut self, addr: MemoryAddress) -> Option<u32> {
        let line = &mut self.lines[addr.extract_index() as usize];
        let evicted_tag = line.valid.then_some(line.tag);

        line.valid = true;
        line.tag = addr.extract_tag();

        evicted_tag
    }

    // Perform one memory access: look up, fill on a miss, and update the statistics.
    fn access(&mut self, addr: MemoryAddress) -> AccessOutcome {
        if self.search_cache(addr).is_some() {
            self.stats.hits += 1;
            AccessOutcome::Hit
        } else {
            self.stats.misses += 1;
            let evicted_tag = self.fill_line(addr);
            AccessOutcome::Miss { evicted_tag }
        }
    }
}

fn main() {
    let mut cache = Cache::new();
    let mut rng = rand::rng();

    // println!("Number of Cache Sets:      {}", CACHE_SETS);
    // println!("Byte Length of Cache Line: {} bytes", CACHE_LINE_LEN);
    // println!("Number of Offset Bits:     {}", OFFSET_BITS);
    // println!("Number of Index Bits:      {}", INDEX_BITS);

    // let addrs: Vec<MemoryAddress> = (0..16).map(|_| MemoryAddress(rng.next_u32())).collect();

    // for (idx, addr) in addrs.into_iter().enumerate() {
    //     println!("Address {}", idx + 1);
    //     println!("  Hex:    {:X}", addr);
    //     println!("  Binary: {:b}", addr.0);
    //     println!("    Offset Bits: {:b}", addr.extract_offset());
    //     println!("    Index Bits:  {:b}", addr.extract_index());
    //     println!("    Tag Bits:    {:b}", addr.extract_tag());
    // }

    // A small hand-written trace until the real trace format is decided.
    // 0x00 and 0x40 both map to set 0 with different tags, so they keep evicting each other.
    let trace = [0x00, 0x04, 0x40, 0x00, 0x10, 0x1C, 0x44, 0x50, 0x08];

    for raw_addr in trace {
        let addr = MemoryAddress(raw_addr);
        let outcome = cache.access(addr);
        println!(
            "0x{:08X}  set {}  tag 0x{:X}  -> {:?}",
            raw_addr,
            addr.extract_index(),
            addr.extract_tag(),
            outcome
        );
    }

    let stats = cache.stats;
    println!(
        "\nhits: {}  misses: {}  hit rate: {:.1}%",
        stats.hits,
        stats.misses,
        stats.hit_rate() * 100.0
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_fields_are_extracted_from_the_right_bits() {
        // 0b..._000011_10_0101: tag 3, index 2, offset 5.
        let addr = MemoryAddress((3 << (OFFSET_BITS + INDEX_BITS)) | (2 << OFFSET_BITS) | 5);
        assert_eq!(addr.extract_offset(), 5);
        assert_eq!(addr.extract_index(), 2);
        assert_eq!(addr.extract_tag(), 3);
    }

    #[test]
    fn empty_cache_never_hits_even_for_tag_zero() {
        let cache = Cache::new();
        assert!(cache.search_cache(MemoryAddress(0x0)).is_none());
    }

    #[test]
    fn second_access_to_same_line_hits() {
        let mut cache = Cache::new();
        assert_eq!(
            cache.access(MemoryAddress(0x00)),
            AccessOutcome::Miss { evicted_tag: None }
        );
        // Same 16-byte line, different offset.
        assert_eq!(cache.access(MemoryAddress(0x0C)), AccessOutcome::Hit);
        assert_eq!(cache.stats.hits, 1);
        assert_eq!(cache.stats.misses, 1);
    }

    #[test]
    fn conflicting_addresses_evict_each_other() {
        let mut cache = Cache::new();
        let a = MemoryAddress(0x00); // set 0, tag 0
        let b = MemoryAddress(0x40); // set 0, tag 1

        cache.access(a);
        assert_eq!(cache.access(b), AccessOutcome::Miss { evicted_tag: Some(0) });
        assert_eq!(cache.access(a), AccessOutcome::Miss { evicted_tag: Some(1) });
    }
}
