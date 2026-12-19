//! CPython bindings for the native Note document and interchange adapters.
mod tree;

use note_core::{Document, Limits as Budget, Profile, Record};
use note_interop as interop;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyList, PyString};

pyo3::create_exception!(altopelago.note, NoteError, PyValueError);

fn failure(code: &str) -> PyErr {
    let err = NoteError::new_err(format!("Note: {code}"));
    Python::attach(|py| {
        if let Err(e) = err.value(py).setattr("code", code) {
            return e;
        }
        err
    })
}

fn codec(e: note_core::Error) -> PyErr {
    failure(&format!("{e:?}").to_ascii_lowercase())
}
fn exchange(e: interop::Error) -> PyErr {
    match e {
        interop::Error::Note(e) => codec(e),
        _ => failure(&format!("{e:?}").to_ascii_lowercase()),
    }
}

#[pyclass(frozen, module = "altopelago.note", get_all)]
struct Limits {
    file_bytes: usize,
    payload_bytes: usize,
    records: usize,
    list_items: usize,
    depth: usize,
}

#[pymethods]
impl Limits {
    #[new]
    #[pyo3(signature = (*, file_bytes=33554432, payload_bytes=33554432, records=250000, list_items=500000, depth=64))]
    fn new(
        file_bytes: usize,
        payload_bytes: usize,
        records: usize,
        list_items: usize,
        depth: usize,
    ) -> Self {
        Self {
            file_bytes,
            payload_bytes,
            records,
            list_items,
            depth,
        }
    }
}

fn budget(limits: Option<&Limits>) -> Budget {
    limits.map_or_else(Budget::default, |v| Budget {
        file_bytes: v.file_bytes,
        payload_bytes: v.payload_bytes,
        records: v.records,
        list_items: v.list_items,
        depth: v.depth,
    })
}

fn name(profile: Profile) -> &'static str {
    match profile {
        Profile::Performance => "performance",
        Profile::Compact => "compact",
    }
}

/// Check positional syntax only and return (profile, tree).
#[pyfunction]
#[pyo3(signature = (data, *, limits=None))]
fn decode_wire<'py>(
    py: Python<'py>,
    data: &[u8],
    limits: Option<&Limits>,
) -> PyResult<(&'static str, Bound<'py, PyList>)> {
    let doc = note_core::decode_wire(data, budget(limits)).map_err(codec)?;
    Ok((name(doc.profile), tree::project(py, &doc.root)?))
}

#[pyclass(frozen, module = "altopelago.note")]
struct Note {
    doc: Document,
    limits: Budget,
}

impl Note {
    fn created(root: Record, limits: Budget) -> Self {
        Self {
            doc: Document {
                profile: Profile::Performance,
                root,
            },
            limits,
        }
    }
}

fn source<'a>(text: &'a Bound<'_, PyString>) -> PyResult<&'a str> {
    if text.len()? > interop::MAX_BYTES {
        return Err(failure("limit"));
    }
    text.to_str().map_err(|_| failure("utf8"))
}

#[pymethods]
impl Note {
    #[staticmethod]
    #[pyo3(signature = (data, *, limits=None))]
    fn decode(data: &[u8], limits: Option<&Limits>) -> PyResult<Self> {
        let limits = budget(limits);
        let doc = note_core::decode(data, limits).map_err(codec)?;
        Ok(Self { doc, limits })
    }

    #[staticmethod]
    #[pyo3(signature = (tree, *, limits=None))]
    fn from_tree(tree: &Bound<'_, PyAny>, limits: Option<&Limits>) -> PyResult<Self> {
        let limits = budget(limits);
        let root = tree::read(tree, limits)?;
        // Validate the positional payload and all roles without requesting a file.
        note_core::encode(
            &root,
            Profile::Performance,
            Budget {
                file_bytes: usize::MAX,
                ..limits
            },
        )
        .map_err(codec)?;
        Ok(Self::created(root, limits))
    }

    #[staticmethod]
    #[pyo3(signature = (text, *, limits=None))]
    fn from_aeon(text: &Bound<'_, PyString>, limits: Option<&Limits>) -> PyResult<Self> {
        let limits = budget(limits);
        Ok(Self::created(
            interop::from_aeon(source(text)?, limits).map_err(exchange)?,
            limits,
        ))
    }

    #[staticmethod]
    #[pyo3(signature = (text, *, limits=None))]
    fn from_telex(text: &Bound<'_, PyString>, limits: Option<&Limits>) -> PyResult<Self> {
        let limits = budget(limits);
        Ok(Self::created(
            interop::from_telex(source(text)?, limits).map_err(exchange)?,
            limits,
        ))
    }

    #[staticmethod]
    #[pyo3(signature = (data, *, limits=None))]
    fn from_film(data: &[u8], limits: Option<&Limits>) -> PyResult<Self> {
        let limits = budget(limits);
        Ok(Self::created(
            interop::from_film(data, limits).map_err(exchange)?,
            limits,
        ))
    }

    #[getter]
    fn profile(&self) -> &'static str {
        name(self.doc.profile)
    }

    #[pyo3(signature = (profile=None))]
    fn encode<'py>(&self, py: Python<'py>, profile: Option<&str>) -> PyResult<Bound<'py, PyBytes>> {
        let profile = match profile {
            None => self.doc.profile,
            Some("performance") => Profile::Performance,
            Some("compact") => Profile::Compact,
            _ => return Err(failure("profile")),
        };
        let data = note_core::encode(&self.doc.root, profile, self.limits).map_err(codec)?;
        Ok(PyBytes::new(py, &data))
    }

    fn to_tree<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        tree::project(py, &self.doc.root)
    }
    fn to_aeon(&self) -> PyResult<String> {
        interop::to_aeon(&self.doc.root, self.limits).map_err(exchange)
    }
    fn to_telex(&self) -> PyResult<String> {
        interop::to_telex(&self.doc.root, self.limits).map_err(exchange)
    }
    fn to_film<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let data = interop::to_film(&self.doc.root, self.limits).map_err(exchange)?;
        Ok(PyBytes::new(py, &data))
    }
    fn __eq__(&self, other: &Self) -> bool {
        self.doc == other.doc
    }
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Note>()?;
    m.add_class::<Limits>()?;
    m.add("NoteError", m.py().get_type::<NoteError>())?;
    m.add_function(wrap_pyfunction!(decode_wire, m)?)?;
    Ok(())
}
