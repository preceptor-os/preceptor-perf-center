use crate::checks::ScanContext;
use crate::host::{cmdline_has_nvidia_drm, read_grub_default_cmdline};
use crate::model::{Finding, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    let grub = read_grub_default_cmdline(ctx.root()).unwrap_or_default();
    let tokens = cmdline_has_nvidia_drm(&grub);
    if ctx.nvidia_pci_10de {
        return Finding::pass(
            "perf_nvidia_pci",
            "NVIDIA PCI vendor 10de",
            "pci",
            format!("pci_10de=true grub_nvidia_drm={tokens}"),
            "PCI 10de is present. Keep nvidia_drm tokens. Presence is never taken from nvidia-smi.",
            true,
        );
    }
    if tokens {
        Finding::warn(
            "perf_nvidia_pci",
            "GRUB nvidia_drm tokens without PCI 10de",
            "pci",
            "pci_10de=false grub_nvidia_drm=true",
            "Apply strips nvidia_drm tokens when sysfs has no PCI vendor 10de. nvidia-smi is ignored.",
            true,
            Severity::Medium,
        )
    } else {
        Finding::pass(
            "perf_nvidia_pci",
            "NVIDIA PCI vendor 10de",
            "pci",
            "pci_10de=false grub_nvidia_drm=false",
            "No PCI 10de and GRUB has no nvidia_drm tokens. Presence is sysfs-only.",
            true,
        )
    }
}
