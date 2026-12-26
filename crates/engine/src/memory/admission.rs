//! Whether a photo can be decoded at all on this computer, decided once from its header before any
//! pixel is decoded (issue #4790).
//!
//! A header can claim a picture (up to the decoders' own limit of about a gigapixel) whose decode
//! needs more memory than the process can ever be given. Its allocations can't fail gracefully: the
//! first that the system refuses ends the process (an abort, not a panic, so unsaved work is lost).
//! [`admit_decode`] refuses such a photo with an error that names memory, in the main loader
//! ([`crate::files::load`]: opening, previews, thumbnails and export, in the app, the CLI,
//! automation and the web), so they report it as they report any photo that can't be read. Decodes
//! outside it are not checked: merge frames, a watermark image, map tiles, a raw's embedded preview
//! read on its own, and the mosaic-only raw decodes of DNG export, convert and denoise.
//!
//! The line is drawn so that no photo that opens today is refused, and each step is priced as the
//! loader will take it, by the loader's own choices (never a copy of them):
//! - the need is a floor, not an estimate: only buffers every decode on that path holds at once,
//!   never the working memory around them, which differs with the edit and the platform. An image
//!   is priced by its decoder ([`lightcraft_codecs::decode_floor`]: a JPEG's samples, reduced
//!   while they are read or not, beside the float picture it makes, fitted where its conversion
//!   fits it); a raw by its mosaic beside the picture it develops: the binned one where the loader
//!   bins it ([`crate::files::binned_by`], the same selector on the header's geometry), else its
//!   whole active area;
//! - what a decoder picks only once it reads the file (a HEIF file's own thumbnail, a DNG's
//!   smaller copy of its raw image) is decoded within the memory left, by the decoder's own pixel
//!   or sample limit; the step it falls back to is priced in its turn;
//! - it is compared with what the process can ever have, never with what is free now
//!   ([`Ceiling`], read once per process): the computer's memory (or its container's limit) and its
//!   swap together, at least twice the memory (swap that grows as needed, memory compression),
//!   except past a container's hard limit on memory and swap; and a hard limit on the process's
//!   address space (`ulimit -v`, a 32-bit or wasm build), which nothing can stretch.
//!
//! So a 100–200 megapixel raw, a panorama or a scan opens as before on an ordinary computer
//! (a 200 MP raw's floor is under 3 GB). What it does not catch: a photo whose floor fits but whose
//! render later needs more than the computer has (the renderer has no error channel for an
//! allocation that fails yet).

use super::total_ram;
use crate::merge::PhotoSize;

/// Bytes a pixel of a decoded picture takes (linear RGB, 32-bit float: the frame every decode ends in).
const PICTURE_BYTES: u64 = 12;
/// Bytes a raw's sensor sample takes at the least while the raw is decoded (16-bit).
const SAMPLE_BYTES: u64 = 2;

/// The most memory this process can ever have (bytes), whatever is free now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ceiling {
    /// The computer's memory, or its container's limit when smaller ([`total_ram`]; on Windows,
    /// where that is not known, the installed memory: [`lightcraft_sysmem::installed_memory`]).
    pub ram: Option<u64>,
    /// The swap beside it (Linux, Windows), which lets a process use more than the memory it has,
    /// slowly. Where it isn't known (macOS grows its swap as needed), as much again as `ram`.
    pub swap: Option<u64>,
    /// The swap a container allows (cgroup v2 `memory.swap.max`, 0: none): with `ram`, a hard cap.
    pub container_swap: Option<u64>,
    /// Memory and swap together, as a container's cgroup v1 limits them (`memory.memsw.limit_in_bytes`):
    /// a hard cap.
    pub memory_and_swap: Option<u64>,
    /// A hard limit on what the process can map: `ulimit -v` / `ulimit -d`
    /// ([`lightcraft_sysmem::address_space_limit`]), or the 4 GB a 32-bit or wasm build can address.
    pub address_space: Option<u64>,
}

impl Ceiling {
    /// This process's, read once (the computer's memory and the process's limits don't change
    /// while it runs; on macOS and FreeBSD reading them starts a process).
    pub fn of_process() -> Ceiling {
        static CEILING: std::sync::OnceLock<Ceiling> = std::sync::OnceLock::new();
        *CEILING.get_or_init(|| {
            let pointer = (usize::BITS < 64).then_some(1u64 << 32);
            let installed = lightcraft_sysmem::installed_memory();
            let container = lightcraft_sysmem::limits::cgroup_swap();
            Ceiling {
                ram: total_ram().map(|b| u64::try_from(b).unwrap_or(u64::MAX)).or(installed.map(|i| i.ram)),
                swap: installed.map(|i| i.swap),
                container_swap: container.swap,
                memory_and_swap: container.memory_and_swap,
                address_space: lightcraft_sysmem::limits::smaller(lightcraft_sysmem::address_space_limit(), pointer),
            }
        })
    }

    /// Memory and swap together: the most a decode can ever be given short of an address-space
    /// limit. At least twice the memory (so a small swap file refuses nothing that opens today),
    /// but never past a container's hard limit on memory and swap, which nothing can stretch.
    fn reachable(self) -> Option<u64> {
        let ram = self.ram?;
        let soft = ram.saturating_mul(2).max(ram.saturating_add(self.swap.unwrap_or(0)));
        let hard = lightcraft_sysmem::limits::smaller(self.memory_and_swap, self.container_swap.map(|s| ram.saturating_add(s)));
        Some(hard.map_or(soft, |h| soft.min(h)))
    }

    /// The most a decode can ever hold: [`Self::reachable`] or the address-space limit, the
    /// smaller; `u64::MAX` when neither is known.
    pub fn limit(self) -> u64 {
        lightcraft_sysmem::limits::smaller(self.reachable(), self.address_space).unwrap_or(u64::MAX)
    }
}

/// What a raw's decode holds at once, at the least (bytes): its mosaic's samples beside the
/// picture it develops: `binned`, the pixels of the binned picture where the loader bins it
/// ([`crate::files::binned_by`]; each with its clip mask byte), else its whole active area.
pub fn raw_floor(size: PhotoSize, binned: Option<u64>) -> u64 {
    let mosaic = size.samples.saturating_mul(SAMPLE_BYTES);
    let picture = match binned {
        Some(px) => px.saturating_mul(PICTURE_BYTES + 1),
        None => size.active.max(u64::from(size.width).saturating_mul(u64::from(size.height))).saturating_mul(PICTURE_BYTES),
    };
    mosaic.saturating_add(picture)
}

/// Refuse a `width × height` photo whose decode holds at least `need` bytes, more than `ceiling`
/// lets the process ever have (see the module's notes for where the line is and why), with a
/// message that names memory and the binding limit. Unknown memory refuses nothing.
pub fn admit(width: u64, height: u64, need: u64, ceiling: Ceiling) -> Result<(), String> {
    let reachable = ceiling.reachable();
    let gb = |b: u64| b as f64 / 1e9;
    let what = format!("not enough memory to open this {width} × {height} photo: it needs at least {:.1} GB", gb(need));
    match (reachable, ceiling.address_space) {
        (_, Some(limit)) if need > limit && reachable.is_none_or(|r| limit <= r) => {
            Err(format!("{what}, and LightCraft can use at most {:.1} GB here", gb(limit)))
        }
        (Some(r), _) if need > r => Err(format!("{what}, more than this computer's memory and swap together ({:.1} GB)", gb(r))),
        _ => Ok(()),
    }
}

/// [`admit`] for the raw file `bytes` developed at most `edge` px on the long side (`usize::MAX`:
/// full size), from its header ([`lightcraft_raw::probe_geometry_image`]) with the loader's own
/// binning choice. A header that can't be read admits it: the decode reports what is wrong.
pub(crate) fn admit_raw(bytes: &[u8], edge: usize, ceiling: Ceiling) -> Result<(), String> {
    let Ok(geometry) = lightcraft_raw::probe_geometry_image(bytes) else { return Ok(()) };
    let Some(size) = PhotoSize::of_raw(&geometry.info(), bytes.len() as u64) else { return Ok(()) };
    let binned = crate::files::binned_by(&geometry, edge).map(|k| {
        // `develop_binned_masked`: the default crop (the active area when smaller than a block) in k × k blocks
        let (a, c) = (geometry.active_area, geometry.crop.clipped(geometry.active_area.width, geometry.active_area.height));
        let (w, h) = if c.width < k || c.height < k { (a.width, a.height) } else { (c.width, c.height) };
        ((w / k) as u64).saturating_mul((h / k) as u64)
    });
    admit(size.width.into(), size.height.into(), raw_floor(size, binned), ceiling)
}

/// The most samples a raw's smaller copy may have to be decoded within `ceiling`
/// ([`lightcraft_raw::decode_reduced_within`]: the decoder refuses a larger one before reading
/// it, and the whole raw is then priced in its turn). Each sample is counted with a float pixel
/// of its own beside it (a copy of one sample per pixel; one of three needs less).
pub(crate) fn copy_samples(ceiling: Ceiling) -> usize {
    usize::try_from(ceiling.limit() / (SAMPLE_BYTES + PICTURE_BYTES)).unwrap_or(usize::MAX)
}

/// [`lightcraft_codecs::decode`] within `ceiling` ([`lightcraft_codecs::decode_within`]), its
/// refusal worded as [`admit`]'s.
pub(crate) fn decode_image(bytes: &[u8], opts: lightcraft_codecs::DecodeOptions, ceiling: Ceiling) -> Result<lightcraft_codecs::Decoded, String> {
    lightcraft_codecs::decode_within(bytes, opts, ceiling.limit()).map_err(|e| match e {
        lightcraft_codecs::Error::OutOfMemory { width, height, need } => admit(width, height, need, ceiling).err().unwrap_or_else(|| e.to_string()),
        e => e.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;
    const FULL: usize = usize::MAX;
    const PREVIEW: usize = 2560;

    /// A raw developed to `w` × `h` from a Bayer sensor a little larger (its masked borders).
    fn raw(w: u32, h: u32) -> PhotoSize {
        let sensor = u64::from(w + 64) * u64::from(h + 32);
        PhotoSize { samples: sensor, active: u64::from(w) * u64::from(h), whole: true, ..PhotoSize::new(w, h, 1 << 20).unwrap() }
    }

    fn ram(gb: u64) -> Ceiling {
        Ceiling { ram: Some(gb * GB), ..Ceiling::default() }
    }

    /// A 900 MP float picture: 10.8 GB.
    const HUGE: u64 = 30_000 * 30_000 * PICTURE_BYTES;

    fn admits(need: u64, ceiling: Ceiling) -> bool {
        admit(30_000, 30_000, need, ceiling).is_ok()
    }

    /// A raw's mosaic, at `w` × `h` with `cfa`, as a DNG (samples mid-grey).
    fn dng(w: usize, h: usize, cfa: lightcraft_raw::Cfa) -> Vec<u8> {
        use lightcraft_raw::*;
        let raw = RawImage {
            format: RawFormat::Dng,
            width: w,
            height: h,
            cpp: 1,
            data: RawData::U16(vec![4000; w * h]),
            cfa: Some(cfa),
            bits: 14,
            black: BlackLevel::uniform(256.0),
            white: vec![16000.0],
            active_area: Rect::new(0, 0, w, h),
            crop: Rect::new(0, 0, w, h),
            orientation: Orientation::Normal,
            color: ColorData { as_shot_neutral: Some([0.5, 1.0, 0.7]), ..Default::default() },
            wb_multipliers: None,
            linearized: false,
            pixel_aspect: 1.0,
            opcodes: OpcodeLists::default(),
            metadata: Default::default(),
            lens_metadata: Default::default(),
        };
        write_dng(&raw, &DngWriteOptions::default()).unwrap()
    }

    /// Ordinary large raws open, at full size and as a preview, on an 8 GB computer: a 200 MP
    /// raw and a 100 MP medium-format one, binned or not.
    #[test]
    fn ordinary_large_raws_are_admitted() {
        for size in [raw(17_320, 11_547), raw(11_664, 8_750)] {
            for binned in [None, Some(u64::from(size.width / 4) * u64::from(size.height / 4))] {
                assert_eq!(admit(size.width.into(), size.height.into(), raw_floor(size, binned), ram(8)), Ok(()), "{size:?} {binned:?}");
            }
        }
    }

    /// A picture whose decode alone needs more than the computer's memory and swap (at least twice
    /// its memory) is refused, with a message that names memory and what the photo needs; a larger
    /// computer, or a larger swap, opens it.
    #[test]
    fn a_picture_past_memory_and_swap_is_refused() {
        let why = admit(30_000, 30_000, HUGE, ram(4)).unwrap_err();
        assert!(why.contains("memory") && why.contains("30000 × 30000") && why.contains("10.8 GB"), "{why}");
        assert!(admits(HUGE, ram(8)), "within twice the memory");
        assert!(!admits(HUGE, Ceiling { swap: Some(2 * GB), ..ram(4) }), "a small swap");
        assert!(admits(HUGE, Ceiling { swap: Some(8 * GB), ..ram(4) }), "a large swap");
        assert!(admits(HUGE, ram(32)));
        assert!(admits(HUGE, Ceiling::default()), "unknown memory refuses nothing");
    }

    /// A container's hard limits bind, however much swap the computer has, and the allowance of
    /// twice the memory never stretches them: cgroup v1 memory and swap together, and a cgroup v2
    /// swap limit beside its memory (no swap at all: the memory alone).
    #[test]
    fn a_containers_limit_on_memory_and_swap_binds() {
        let host_swap = Ceiling { swap: Some(32 * GB), ..ram(4) };
        assert!(admits(HUGE, host_swap));
        assert!(!admits(HUGE, Ceiling { memory_and_swap: Some(6 * GB), ..host_swap }), "v1 memory and swap");
        assert!(!admits(HUGE, Ceiling { container_swap: Some(2 * GB), ..host_swap }), "v2 swap");
        assert!(admits(HUGE, Ceiling { container_swap: Some(8 * GB), ..host_swap }), "v2 swap enough");
        // a floor above a zero-swap container's memory, within twice it, with no address-space limit
        let no_swap = Ceiling { container_swap: Some(0), ..ram(8) };
        assert!(admits(HUGE, ram(8)), "twice the memory without a container");
        assert!(!admits(HUGE, no_swap), "a container without swap holds no more than its memory");
        assert!(!admits(HUGE, Ceiling { memory_and_swap: Some(8 * GB), ..ram(8) }), "v1: memory and swap of the memory alone");
    }

    /// A raw developed whole holds its mosaic beside its whole active area; a binned one only the
    /// mosaic beside the binned picture.
    #[test]
    fn a_raw_counts_what_its_development_holds() {
        let r = raw(10_000, 6_000);
        let whole = raw_floor(r, None);
        assert!(whole > r.samples * SAMPLE_BYTES + r.active * PICTURE_BYTES - 1);
        let binned = raw_floor(r, Some(2_500 * 1_500));
        assert!(binned < whole && binned > r.samples * SAMPLE_BYTES);
    }

    /// A raw preview is priced as the loader develops it, by its own binning choice on the header's
    /// geometry. X-Trans bins only by 3 (never by 2) and only down to 75 % of the edge: a preview
    /// it can't bin develops the whole picture, and is refused where only the binned one would fit,
    /// though the raw is twice as large as the preview.
    #[test]
    fn a_raw_preview_is_priced_by_the_loaders_binning() {
        let (w, h) = (600usize, 400usize);
        let bytes = dng(w, h, lightcraft_raw::Cfa::xtrans());
        let decoded = lightcraft_raw::decode(&bytes).unwrap();
        // 300 px: binned by 3 would keep 200 px, under 75 %; 256 px: binned by 3 (192 ≤ 200)
        assert_eq!(crate::files::binned_by(&decoded, 300), None);
        assert_eq!(crate::files::binned_by(&decoded, 256), Some(3));
        assert!(w / 2 >= 300 * 9 / 10, "twice the edge: 2 x 2 blocks would keep enough");
        // more than the binned picture beside the mosaic, less than the whole one
        let small = Ceiling { ram: Some(700_000), ..Ceiling::default() };
        assert!(admit_raw(&bytes, 256, small).is_ok(), "binned by 3");
        let why = admit_raw(&bytes, 300, small).unwrap_err();
        assert!(why.contains("memory"), "{why}");
        assert!(admit_raw(&bytes, FULL, small).is_err());
        // Bayer bins by 2 for the same preview
        let bayer = dng(w, h, lightcraft_raw::Cfa::bayer("RGGB").unwrap());
        assert!(admit_raw(&bayer, 300, small).is_ok());
        assert!(admit_raw(&bayer, FULL, small).is_err());
        assert!(admit_raw(&bayer, PREVIEW, ram(1)).is_ok());
    }

    /// A hard address-space limit (`ulimit -v`, a 32-bit or wasm build) is no soft line: a floor
    /// past it is refused even on a computer with plenty of memory, and the message names the limit.
    #[test]
    fn an_address_space_limit_is_a_hard_line() {
        let wasm = Ceiling { address_space: Some(1 << 32), ..Ceiling::default() };
        let why = admit(32_000, 31_000, 32_000 * 31_000 * PICTURE_BYTES, wasm).unwrap_err();
        assert!(why.contains("memory") && why.contains("4.3 GB"), "{why}");
        let limited = Ceiling { ram: Some(64 * GB), address_space: Some(4 * GB), ..Ceiling::default() };
        assert!(!admits(5 * GB, limited));
        assert!(admits(3 * GB, limited));
        assert_eq!(limited.limit(), 4 * GB);
        let tighter_ram = Ceiling { ram: Some(GB), address_space: Some(4 * GB), ..Ceiling::default() };
        let why = admit(20_000, 20_000, 3 * GB, tighter_ram).unwrap_err();
        assert!(why.contains("computer's memory"), "the binding limit is named: {why}");
        assert_eq!(Ceiling::default().limit(), u64::MAX, "unknown: no limit");
    }

    /// An image is priced by its decoder ([`lightcraft_codecs::decode_floor`]) and refused in the
    /// same words as a raw.
    #[test]
    fn an_image_is_refused_by_its_decoders_floor() {
        let img = lightcraft_raster::Rgba8::new(400, 300);
        let bytes = lightcraft_codecs::encode_png(&lightcraft_codecs::EncodeImage::rgba8(&img), &Default::default()).unwrap();
        let need = lightcraft_codecs::decode_floor(&bytes, Default::default()).unwrap();
        let small = Ceiling { ram: Some(need / 2 - 1), ..Ceiling::default() };
        let why = decode_image(&bytes, Default::default(), small).map(|_| ()).unwrap_err();
        assert!(why.contains("memory") && why.contains("400 × 300"), "{why}");
        assert!(decode_image(&bytes, Default::default(), Ceiling { ram: Some(need / 2), ..Ceiling::default() }).is_ok());
    }
}
