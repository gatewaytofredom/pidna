mod idna_core;
mod punycode;
mod simd;
mod tables;
mod unicode;

use idna_core::{ErrKind, IdnaErr};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyByteArray, PyBytes, PyDict, PyString};
use std::borrow::Cow;
use std::sync::OnceLock;

struct ErrorClasses {
    idna_error: Py<PyAny>,
    bidi_error: Py<PyAny>,
    invalid_cp: Py<PyAny>,
    invalid_ctx: Py<PyAny>,
}

static ERROR_CLASSES: OnceLock<ErrorClasses> = OnceLock::new();

#[pyfunction]
fn _register_errors(
    idna_error: Py<PyAny>,
    bidi_error: Py<PyAny>,
    invalid_cp: Py<PyAny>,
    invalid_ctx: Py<PyAny>,
) {
    let _ = ERROR_CLASSES.set(ErrorClasses {
        idna_error,
        bidi_error,
        invalid_cp,
        invalid_ctx,
    });
}

fn to_py_err(py: Python<'_>, err: IdnaErr) -> PyErr {
    if err.kind == ErrKind::ValueError {
        return PyValueError::new_err(err.msg);
    }
    if let Some(classes) = ERROR_CLASSES.get() {
        let cls = match err.kind {
            ErrKind::IdnaError => &classes.idna_error,
            ErrKind::BidiError => &classes.bidi_error,
            ErrKind::InvalidCodepoint => &classes.invalid_cp,
            ErrKind::InvalidCodepointContext => &classes.invalid_ctx,
            ErrKind::ValueError => unreachable!(),
        };
        let kwargs = PyDict::new(py);
        let _ = kwargs.set_item("code", err.code);
        let _ = kwargs.set_item("text", err.text);
        let _ = kwargs.set_item("codepoint", err.codepoint);
        let _ = kwargs.set_item("position", err.position);
        if let Ok(inst) = cls.call(py, (err.msg.clone(),), Some(&kwargs)) {
            return PyErr::from_value(inst.into_bound(py));
        }
    }
    PyValueError::new_err(err.msg)
}

fn py_str_to_cow<'a>(s: &'a Bound<'a, PyString>) -> PyResult<Cow<'a, str>> {
    match s.to_cow() {
        Ok(cow) => Ok(cow),
        Err(_) => Err(to_py_err(
            s.py(),
            IdnaErr {
                kind: ErrKind::InvalidCodepoint,
                msg: "Codepoint surrogate not allowed".to_string(),
                code: Some("disallowed_codepoint"),
                text: None,
                codepoint: None,
                position: None,
            },
        )),
    }
}

fn extract_ascii_str<'a>(
    obj: &'a Bound<'a, PyAny>,
    err_code: &'static str,
    err_msg: &'static str,
) -> PyResult<Cow<'a, str>> {
    if let Ok(s) = obj.cast::<PyString>() {
        return py_str_to_cow(s);
    }
    if let Ok(b) = obj.cast::<PyBytes>() {
        let slice = b.as_bytes();
        return std::str::from_utf8(slice)
            .ok()
            .filter(|s| s.is_ascii())
            .map(Cow::Borrowed)
            .ok_or_else(|| {
                to_py_err(
                    obj.py(),
                    IdnaErr {
                        kind: ErrKind::IdnaError,
                        msg: err_msg.to_string(),
                        code: Some(err_code),
                        text: None,
                        codepoint: None,
                        position: None,
                    },
                )
            });
    }
    if let Ok(ba) = obj.cast::<PyByteArray>() {
        // SAFETY: Python GIL / bytearray buffer is read immediately into an owned String.
        let slice = unsafe { ba.as_bytes() };
        return std::str::from_utf8(slice)
            .ok()
            .filter(|s| s.is_ascii())
            .map(|s| Cow::Owned(s.to_owned()))
            .ok_or_else(|| {
                to_py_err(
                    obj.py(),
                    IdnaErr {
                        kind: ErrKind::IdnaError,
                        msg: err_msg.to_string(),
                        code: Some(err_code),
                        text: None,
                        codepoint: None,
                        position: None,
                    },
                )
            });
    }
    Err(to_py_err(
        obj.py(),
        IdnaErr {
            kind: ErrKind::IdnaError,
            msg: err_msg.to_string(),
            code: Some(err_code),
            text: None,
            codepoint: None,
            position: None,
        },
    ))
}

fn extract_utf8_str<'a>(obj: &'a Bound<'a, PyAny>) -> PyResult<Cow<'a, str>> {
    if let Ok(s) = obj.cast::<PyString>() {
        return s.to_cow();
    }
    if let Ok(b) = obj.cast::<PyBytes>() {
        return std::str::from_utf8(b.as_bytes())
            .map(Cow::Borrowed)
            .map_err(|_| {
                to_py_err(
                    obj.py(),
                    IdnaErr {
                        kind: ErrKind::IdnaError,
                        msg: "Invalid UTF-8 in label".to_string(),
                        code: Some("invalid_utf8"),
                        text: None,
                        codepoint: None,
                        position: None,
                    },
                )
            });
    }
    if let Ok(ba) = obj.cast::<PyByteArray>() {
        // SAFETY: bytearray slice is copied into an owned String immediately.
        let slice = unsafe { ba.as_bytes() };
        return std::str::from_utf8(slice)
            .map(|s| Cow::Owned(s.to_owned()))
            .map_err(|_| {
                to_py_err(
                    obj.py(),
                    IdnaErr {
                        kind: ErrKind::IdnaError,
                        msg: "Invalid UTF-8 in label".to_string(),
                        code: Some("invalid_utf8"),
                        text: None,
                        codepoint: None,
                        position: None,
                    },
                )
            });
    }
    Err(PyTypeError::new_err("expected str, bytes, or bytearray"))
}

#[pyfunction]
fn valid_label_length(label: &Bound<'_, PyAny>) -> PyResult<bool> {
    if let Ok(s) = label.cast::<PyString>() {
        let cow = s.to_cow()?;
        return Ok(idna_core::valid_label_length_bytes(cow.chars().count()));
    }
    if let Ok(b) = label.cast::<PyBytes>() {
        return Ok(idna_core::valid_label_length_bytes(b.as_bytes().len()));
    }
    if let Ok(ba) = label.cast::<PyByteArray>() {
        return Ok(idna_core::valid_label_length_bytes(ba.len()));
    }
    Err(PyTypeError::new_err("expected str or bytes"))
}

#[pyfunction]
fn valid_string_length(domain: &Bound<'_, PyAny>, trailing_dot: bool) -> PyResult<bool> {
    if let Ok(s) = domain.cast::<PyString>() {
        let cow = s.to_cow()?;
        return Ok(idna_core::valid_string_length_bytes(
            cow.chars().count(),
            trailing_dot,
        ));
    }
    if let Ok(b) = domain.cast::<PyBytes>() {
        return Ok(idna_core::valid_string_length_bytes(
            b.as_bytes().len(),
            trailing_dot,
        ));
    }
    if let Ok(ba) = domain.cast::<PyByteArray>() {
        return Ok(idna_core::valid_string_length_bytes(ba.len(), trailing_dot));
    }
    Err(PyTypeError::new_err("expected str or bytes"))
}

#[pyfunction]
#[pyo3(signature = (label, check_ltr = false))]
fn check_bidi(py: Python<'_>, label: &Bound<'_, PyString>, check_ltr: bool) -> PyResult<bool> {
    let cow = label.to_cow()?;
    idna_core::check_bidi(&cow, check_ltr).map_err(|e| to_py_err(py, e))
}

#[pyfunction]
fn check_initial_combiner(py: Python<'_>, label: &Bound<'_, PyString>) -> PyResult<bool> {
    let cow = label.to_cow()?;
    idna_core::check_initial_combiner(&cow).map_err(|e| to_py_err(py, e))
}

#[pyfunction]
fn check_hyphen_ok(py: Python<'_>, label: &Bound<'_, PyString>) -> PyResult<bool> {
    let cow = label.to_cow()?;
    idna_core::check_hyphen_ok(&cow).map_err(|e| to_py_err(py, e))
}

#[pyfunction]
fn check_nfc(py: Python<'_>, label: &Bound<'_, PyString>) -> PyResult<()> {
    let cow = label.to_cow()?;
    idna_core::check_nfc(&cow).map_err(|e| to_py_err(py, e))
}

#[pyfunction]
fn valid_contextj(py: Python<'_>, label: &Bound<'_, PyString>, pos: usize) -> PyResult<bool> {
    let cow = label.to_cow()?;
    idna_core::valid_contextj(&cow, pos).map_err(|e| to_py_err(py, e))
}

#[pyfunction]
#[pyo3(signature = (label, pos, exception = false))]
fn valid_contexto(
    py: Python<'_>,
    label: &Bound<'_, PyString>,
    pos: usize,
    exception: bool,
) -> PyResult<bool> {
    let _ = exception;
    let cow = label.to_cow()?;
    idna_core::valid_contexto(&cow, pos).map_err(|e| to_py_err(py, e))
}

#[pyfunction]
fn check_label(py: Python<'_>, label: &Bound<'_, PyAny>) -> PyResult<()> {
    let cow = extract_utf8_str(label)?;
    idna_core::check_label(&cow).map_err(|e| to_py_err(py, e))
}

#[pyfunction]
fn alabel<'py>(py: Python<'py>, label: &Bound<'py, PyString>) -> PyResult<Bound<'py, PyBytes>> {
    let cow = label.to_cow()?;
    let out = idna_core::alabel(&cow).map_err(|e| to_py_err(py, e))?;
    Ok(PyBytes::new(py, &out))
}

#[pyfunction]
fn ulabel(py: Python<'_>, label: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(s) = label.cast::<PyString>() {
        let cow = s.to_cow()?;
        return idna_core::ulabel_str(&cow).map_err(|e| to_py_err(py, e));
    }
    if let Ok(b) = label.cast::<PyBytes>() {
        return idna_core::ulabel_bytes(b.as_bytes()).map_err(|e| to_py_err(py, e));
    }
    if let Ok(ba) = label.cast::<PyByteArray>() {
        // SAFETY: bytearray slice is copied/processed immediately under the GIL.
        let slice = unsafe { ba.as_bytes() };
        return idna_core::ulabel_bytes(slice).map_err(|e| to_py_err(py, e));
    }
    Err(PyTypeError::new_err("expected str, bytes, or bytearray"))
}

#[pyfunction]
#[pyo3(signature = (domain, std3_rules = true, transitional = false))]
fn uts46_remap(
    py: Python<'_>,
    domain: &Bound<'_, PyString>,
    std3_rules: bool,
    transitional: bool,
) -> PyResult<String> {
    if transitional {
        let warnings = py.import("warnings")?;
        let dep_warn = py.import("builtins")?.getattr("DeprecationWarning")?;
        warnings.call_method1(
            "warn",
            (
                "Transitional processing is deprecated in UTS #46 and has no effect. The transitional argument will be removed in a future version.",
                dep_warn,
                2,
            ),
        )?;
    }
    let cow = domain.to_cow()?;
    idna_core::uts46_remap(&cow, std3_rules).map_err(|e| to_py_err(py, e))
}

#[pyfunction]
#[pyo3(signature = (s, strict = false, uts46 = false, std3_rules = false, transitional = false))]
fn encode<'py>(
    py: Python<'py>,
    s: &Bound<'py, PyAny>,
    strict: bool,
    uts46: bool,
    std3_rules: bool,
    transitional: bool,
) -> PyResult<Bound<'py, PyBytes>> {
    if transitional {
        let warnings = py.import("warnings")?;
        let dep_warn = py.import("builtins")?.getattr("DeprecationWarning")?;
        warnings.call_method1(
            "warn",
            (
                "Transitional processing is deprecated in UTS #46 and has no effect. The transitional argument will be removed in a future version.",
                dep_warn,
                2,
            ),
        )?;
    }
    let cow = extract_ascii_str(
        s,
        "invalid_ascii",
        "should pass a unicode string to the function rather than a byte string.",
    )?;
    let out = idna_core::encode(&cow, strict, uts46, std3_rules).map_err(|e| to_py_err(py, e))?;
    Ok(PyBytes::new(py, &out))
}

#[pyfunction]
#[pyo3(signature = (s, strict = false, uts46 = false, std3_rules = false, display = false))]
fn decode(
    py: Python<'_>,
    s: &Bound<'_, PyAny>,
    strict: bool,
    uts46: bool,
    std3_rules: bool,
    display: bool,
) -> PyResult<String> {
    let cow = extract_ascii_str(s, "invalid_ascii", "Invalid ASCII in A-label")?;
    idna_core::decode(&cow, strict, uts46, std3_rules, display).map_err(|e| to_py_err(py, e))
}

#[pyfunction]
fn intranges_contain(int_: u64, ranges: Vec<u64>) -> bool {
    let tuple = int_ << 32;
    let pos = ranges.partition_point(|&r| r < tuple);
    if pos > 0 {
        let prev = ranges[pos - 1];
        let left = prev >> 32;
        let right = prev & 0xFFFF_FFFF;
        if left <= int_ && int_ < right {
            return true;
        }
    }
    pos < ranges.len() && (ranges[pos] >> 32) == int_
}

#[pymodule(gil_used = false)]
fn _pidna(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_register_errors, m)?)?;
    m.add_function(wrap_pyfunction!(valid_label_length, m)?)?;
    m.add_function(wrap_pyfunction!(valid_string_length, m)?)?;
    m.add_function(wrap_pyfunction!(check_bidi, m)?)?;
    m.add_function(wrap_pyfunction!(check_initial_combiner, m)?)?;
    m.add_function(wrap_pyfunction!(check_hyphen_ok, m)?)?;
    m.add_function(wrap_pyfunction!(check_nfc, m)?)?;
    m.add_function(wrap_pyfunction!(valid_contextj, m)?)?;
    m.add_function(wrap_pyfunction!(valid_contexto, m)?)?;
    m.add_function(wrap_pyfunction!(check_label, m)?)?;
    m.add_function(wrap_pyfunction!(alabel, m)?)?;
    m.add_function(wrap_pyfunction!(ulabel, m)?)?;
    m.add_function(wrap_pyfunction!(uts46_remap, m)?)?;
    m.add_function(wrap_pyfunction!(encode, m)?)?;
    m.add_function(wrap_pyfunction!(decode, m)?)?;
    m.add_function(wrap_pyfunction!(intranges_contain, m)?)?;
    Ok(())
}
