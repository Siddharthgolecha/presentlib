use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

#[cfg(not(target_arch = "wasm32"))]
use super::policy::external_asset_roots;
use super::{compile_options, limits};

/// Read a host-selected input with a byte ceiling.
pub fn read_input(path: &Path) -> io::Result<Vec<u8>> {
    read_bounded(std::fs::File::open(path)?, limits().input_bytes)
}

/// Read a deck asset relative to a project root, including host-supplied virtual assets.
pub fn read_asset(root: Option<&Path>, path: &Path) -> io::Result<(PathBuf, Vec<u8>)> {
    read_asset_from(root, None, path)
}

/// Resolve a nested reference from the containing file's directory within the project.
pub fn read_asset_from(
    root: Option<&Path>,
    from: Option<&Path>,
    path: &Path,
) -> io::Result<(PathBuf, Vec<u8>)> {
    let options = compile_options();
    let limit = options.limits.asset_bytes;
    if let Some(key) = virtual_key(from, path)
        && let Some(bytes) = options.virtual_assets.get(&key)
    {
        if bytes.len() as u64 > limit {
            return Err(too_large());
        }
        return Ok((key, bytes.to_vec()));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if super::allows_filesystem_assets()
        && let Some(root) = root
    {
        let root = if root.as_os_str().is_empty() {
            Path::new(".")
        } else {
            root
        };
        let absolute_root = std::path::absolute(root)?;
        let candidate = from.unwrap_or(&absolute_root).join(path);
        let canonical_root = absolute_root.canonicalize()?;
        let mut failed = None;
        for dir in [absolute_root.as_path(), canonical_root.as_path()]
            .into_iter()
            .chain(external_asset_roots(&options))
        {
            if let Ok(relative) = candidate.strip_prefix(dir) {
                let handle = cap_std::fs::Dir::open_ambient_dir(dir, cap_std::ambient_authority())?;
                match open_regular(&handle, relative) {
                    Ok(file) => {
                        return Ok((candidate, read_bounded(file, limit)?));
                    }
                    Err(error) => failed = Some(error),
                }
            }
        }
        // Project-relative references may name a file in another host-approved root.
        if external_asset_roots(&options).next().is_some()
            && let Ok(canonical) = candidate.canonicalize()
        {
            for dir in external_asset_roots(&options) {
                if let Ok(relative) = canonical.strip_prefix(dir) {
                    let handle =
                        cap_std::fs::Dir::open_ambient_dir(dir, cap_std::ambient_authority())?;
                    let file = open_regular(&handle, relative)?;
                    return Ok((canonical, read_bounded(file, limit)?));
                }
            }
        }
        if let Some(error) = failed {
            return Err(error);
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = root;
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        "asset is unavailable under the compiler security policy",
    ))
}

/// Identify the origin of a virtual asset after it is loaded.
pub fn is_virtual_asset(path: &Path) -> bool {
    virtual_key(None, path).is_some_and(|key| compile_options().virtual_assets.contains_key(&key))
}

fn virtual_key(from: Option<&Path>, path: &Path) -> Option<PathBuf> {
    let mut key = PathBuf::new();
    for part in from
        .unwrap_or_else(|| Path::new(""))
        .join(path)
        .components()
    {
        match part {
            Component::Normal(part) => key.push(part),
            Component::CurDir => {}
            Component::ParentDir if key.pop() => {}
            _ => return None,
        }
    }
    (!key.as_os_str().is_empty()).then_some(key)
}

pub fn read_bounded(reader: impl Read, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(too_large());
    }
    Ok(bytes)
}

fn too_large() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "input exceeds the configured byte limit",
    )
}

/// Decode a bounded file as UTF-8 after opening it within the asset policy.
pub fn asset_text(path: &Path, bytes: Vec<u8>) -> io::Result<String> {
    String::from_utf8(bytes).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {error}", path.display()),
        )
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn open_regular(dir: &cap_std::fs::Dir, path: &Path) -> io::Result<cap_std::fs::File> {
    let mut options = cap_std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = dir.open_with(path, &options)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "asset is not a regular file",
        ));
    }
    Ok(file)
}

/// Read raster data, a raster asset, or a validated self-contained SVG.
pub fn read_image(root: Option<&Path>, src: &str) -> Option<(&'static str, Vec<u8>)> {
    use base64::Engine;
    if super::safe_raster_data_url(src) {
        let (kind, data) = src.split_once(',')?;
        let mime = match kind {
            "data:image/png;base64" => "image/png",
            "data:image/jpeg;base64" => "image/jpeg",
            "data:image/gif;base64" => "image/gif",
            "data:image/webp;base64" => "image/webp",
            _ => return None,
        };
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data)
            .ok()?;
        return Some((mime, bytes));
    }
    let (path, bytes) = read_asset(root, Path::new(src)).ok()?;
    let mime = image_mime(&path, &bytes)?;
    Some((mime, bytes))
}

/// MIME type for a supported image, validating SVG content.
pub fn image_mime(path: &Path, bytes: &[u8]) -> Option<&'static str> {
    Some(
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "svg" if super::safe_svg(std::str::from_utf8(bytes).ok()?) => "image/svg+xml",
            _ => return None,
        },
    )
}

/// Turn an authorized image into a self-contained SVG image reference.
pub fn image_data_url(root: Option<&Path>, src: &str) -> Option<String> {
    if super::policy::allows_network_image_references()
        && (src.starts_with("https://") || src.starts_with("http://"))
        && super::safe_hyperlink(src)
    {
        return Some(src.to_owned());
    }
    let (mime, bytes) = read_image(root, src)?;
    Some(format!(
        "data:{mime};base64,{}",
        crate::text::base64_encode(&bytes)
    ))
}
