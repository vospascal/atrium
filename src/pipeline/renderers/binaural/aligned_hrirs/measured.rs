//! Where the HRIRs were measured, read from the SOFA file itself.
//!
//! `sofar` answers "the response nearest this direction" but does not list
//! the directions it has. They are needed here: a response can only be
//! blended with its neighbours once it is known where they are. The file's
//! `SourcePosition` is read with libmysofa, the library `sofar` wraps, and
//! nothing else is taken from this second reading: the responses still come
//! from `sofar`, resampled and levelled as every other part of the headphone
//! render has them.

use std::ffi::CString;

use libmysofa_sys as ffi;

/// The measured directions in `path`, each a unit vector in SOFA
/// coordinates (x ahead, y to the left, z up), in the file's order. Called
/// when the HRIRs are loaded, never on the audio thread.
pub(super) fn measured_directions(path: &str) -> Result<Vec<[f32; 3]>, String> {
    let c_path = CString::new(path).map_err(|_| "the path holds a NUL byte".to_owned())?;
    let mut error = 0;
    // SAFETY: `c_path` is a valid NUL-terminated string. libmysofa returns
    // either null with an error code, or a heap-allocated HRTF this function
    // owns until `mysofa_free` below.
    let hrtf = unsafe { ffi::mysofa_load(c_path.as_ptr(), &mut error) };
    if hrtf.is_null() || error != ffi::MYSOFA_OK {
        if !hrtf.is_null() {
            // SAFETY: non-null, from `mysofa_load`, freed exactly once.
            unsafe { ffi::mysofa_free(hrtf) };
        }
        return Err(format!("libmysofa could not read it (error {error})"));
    }
    // SAFETY: `hrtf` is valid until freed. `mysofa_tocartesian` rewrites
    // `SourcePosition` in place to (x, y, z) triples, whichever coordinate
    // type the file stores; afterwards `values` points at `elements` floats.
    let directions = unsafe {
        ffi::mysofa_tocartesian(hrtf);
        let positions = &(*hrtf).SourcePosition;
        let values = std::slice::from_raw_parts(positions.values, positions.elements as usize);
        values
            .chunks_exact(3)
            .map(|triple| {
                let length =
                    (triple[0] * triple[0] + triple[1] * triple[1] + triple[2] * triple[2]).sqrt();
                [triple[0] / length, triple[1] / length, triple[2] / length]
            })
            .collect::<Vec<_>>()
    };
    // SAFETY: `hrtf` came from `mysofa_load` and `directions` holds copies.
    unsafe { ffi::mysofa_free(hrtf) };
    if directions.is_empty() || directions.iter().flatten().any(|value| !value.is_finite()) {
        return Err("it lists no usable source positions".to_owned());
    }
    Ok(directions)
}
