use std::cell::RefCell;
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Resource budgets shared by parsing, template expansion, and package import.
#[derive(Clone, Copy, Debug)]
pub struct ResourceLimits {
    pub input_bytes: u64,
    pub asset_bytes: u64,
    pub html_depth: usize,
    pub html_nodes: usize,
    pub math_depth: usize,
    pub include_depth: usize,
    pub template_depth: usize,
    pub template_nodes: usize,
    pub template_iterations: u64,
    pub zip_part_bytes: u64,
    pub zip_total_bytes: u64,
    pub relationship_depth: usize,
    pub diagram_source_bytes: u64,
    pub diagram_timeout: Duration,
    pub verifier_timeout: Duration,
    pub script_timeout: Duration,
    pub script_heap_bytes: usize,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            input_bytes: 64 * 1024 * 1024,
            asset_bytes: 64 * 1024 * 1024,
            html_depth: 128,
            html_nodes: 100_000,
            math_depth: 64,
            include_depth: 16,
            template_depth: 128,
            template_nodes: 100_000,
            template_iterations: 5_000,
            zip_part_bytes: super::MAX_ZIP_PART_BYTES,
            zip_total_bytes: super::MAX_ZIP_TOTAL_BYTES,
            relationship_depth: 64,
            diagram_source_bytes: 16 * 1024 * 1024,
            diagram_timeout: Duration::from_secs(30),
            verifier_timeout: Duration::from_secs(120),
            script_timeout: Duration::from_millis(500),
            script_heap_bytes: 32 * 1024 * 1024,
        }
    }
}

impl ResourceLimits {
    /// Tighter default limits for static, untrusted input.
    pub fn untrusted() -> Self {
        Self {
            input_bytes: 8 * 1024 * 1024,
            asset_bytes: 16 * 1024 * 1024,
            html_nodes: 25_000,
            include_depth: 8,
            template_iterations: 500,
            zip_part_bytes: 16 * 1024 * 1024,
            zip_total_bytes: 128 * 1024 * 1024,
            diagram_source_bytes: 1024 * 1024,
            ..Self::default()
        }
    }

    fn restrict_untrusted(&mut self) {
        let ceiling = Self::untrusted();
        self.input_bytes = self.input_bytes.min(ceiling.input_bytes);
        self.asset_bytes = self.asset_bytes.min(ceiling.asset_bytes);
        self.html_depth = self.html_depth.min(ceiling.html_depth);
        self.html_nodes = self.html_nodes.min(ceiling.html_nodes);
        self.math_depth = self.math_depth.min(ceiling.math_depth);
        self.include_depth = self.include_depth.min(ceiling.include_depth);
        self.template_depth = self.template_depth.min(ceiling.template_depth);
        self.template_nodes = self.template_nodes.min(ceiling.template_nodes);
        self.template_iterations = self.template_iterations.min(ceiling.template_iterations);
        self.zip_part_bytes = self.zip_part_bytes.min(ceiling.zip_part_bytes);
        self.zip_total_bytes = self.zip_total_bytes.min(ceiling.zip_total_bytes);
        self.relationship_depth = self.relationship_depth.min(ceiling.relationship_depth);
        self.diagram_source_bytes = self.diagram_source_bytes.min(ceiling.diagram_source_bytes);
        self.diagram_timeout = self.diagram_timeout.min(ceiling.diagram_timeout);
        self.verifier_timeout = self.verifier_timeout.min(ceiling.verifier_timeout);
        self.script_timeout = self.script_timeout.min(ceiling.script_timeout);
        self.script_heap_bytes = self.script_heap_bytes.min(ceiling.script_heap_bytes);
    }
}

#[derive(Clone, Debug)]
pub struct SecurityPolicy {
    filesystem: bool,
    scripts: bool,
    external_diagrams: bool,
    extra_asset_roots: Vec<PathBuf>,
    network_image_references: bool,
}

impl SecurityPolicy {
    /// Local projects can run bounded templates and use explicitly configured diagram providers.
    pub fn trusted_local() -> Self {
        Self {
            filesystem: true,
            scripts: true,
            external_diagrams: true,
            extra_asset_roots: Vec::new(),
            network_image_references: false,
        }
    }

    /// Local project assets and bounded templates, with no external diagram providers.
    pub fn restricted() -> Self {
        Self {
            external_diagrams: false,
            ..Self::trusted_local()
        }
    }

    /// In-memory assets and static markup only. Run this profile in an isolated worker.
    pub fn untrusted() -> Self {
        Self {
            filesystem: false,
            scripts: false,
            ..Self::restricted()
        }
    }

    /// In-memory assets with bounded script execution in a separate script worker.
    pub fn script_worker() -> Self {
        Self {
            scripts: true,
            ..Self::untrusted()
        }
    }

    /// Return a policy copy with template scripts disabled.
    pub fn without_scripts(mut self) -> Self {
        self.scripts = false;
        self
    }

    /// Return a policy copy with external diagram providers disabled.
    pub fn without_external_diagrams(mut self) -> Self {
        self.external_diagrams = false;
        self
    }

    /// Allow HTTP(S) image references in exported SVGs for a trusted local project.
    /// The compiler itself performs no network request.
    pub fn with_network_image_references(mut self) -> std::io::Result<Self> {
        if !self.external_diagrams {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "network images require the trusted-local profile",
            ));
        }
        self.network_image_references = true;
        Ok(self)
    }

    /// Add one host-selected read-only asset root to the trusted local profile.
    pub fn with_external_asset_root(mut self, directory: PathBuf) -> std::io::Result<Self> {
        if !self.external_diagrams {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "additional asset roots require the trusted-local profile",
            ));
        }
        let directory = directory.canonicalize()?;
        if !directory.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "asset root must be a directory",
            ));
        }
        self.extra_asset_roots.push(directory);
        Ok(self)
    }
}

impl Default for SecurityPolicy {
    fn default() -> Self {
        Self::trusted_local()
    }
}

/// Options for a single synchronous compilation. Use `run` for parse, layout and export together.
#[derive(Clone, Debug, Default)]
pub struct CompileOptions {
    pub security: SecurityPolicy,
    pub limits: ResourceLimits,
    pub virtual_assets: BTreeMap<PathBuf, Arc<[u8]>>,
}

thread_local! {
    static OPTIONS: RefCell<Arc<CompileOptions>> = RefCell::new(Arc::new(CompileOptions::default()));
}

impl CompileOptions {
    /// Apply this policy on the current thread until the operation returns or unwinds.
    /// Async hosts should call it inside their synchronous worker.
    pub fn run<R>(&self, operation: impl FnOnce() -> R) -> R {
        struct Restore(Arc<CompileOptions>);
        impl Drop for Restore {
            fn drop(&mut self) {
                OPTIONS.with(|options| options.replace(Arc::clone(&self.0)));
            }
        }
        let mut active = self.clone();
        if !active.security.filesystem {
            active.limits.restrict_untrusted();
        }
        let _restore = Restore(OPTIONS.with(|options| options.replace(Arc::new(active))));
        operation()
    }
}

/// Capture options for work dispatched to another thread.
pub fn compile_options() -> Arc<CompileOptions> {
    OPTIONS.with(|options| Arc::clone(&options.borrow()))
}

pub fn limits() -> ResourceLimits {
    OPTIONS.with(|options| options.borrow().limits)
}

pub fn allows_filesystem_assets() -> bool {
    OPTIONS.with(|options| options.borrow().security.filesystem)
}

pub fn allows_scripts() -> bool {
    OPTIONS.with(|options| options.borrow().security.scripts)
}

pub fn allows_external_diagrams() -> bool {
    OPTIONS.with(|options| options.borrow().security.external_diagrams)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn external_asset_roots(options: &CompileOptions) -> impl Iterator<Item = &Path> {
    options
        .security
        .extra_asset_roots
        .iter()
        .map(PathBuf::as_path)
}

pub(super) fn allows_network_image_references() -> bool {
    OPTIONS.with(|options| options.borrow().security.network_image_references)
}
